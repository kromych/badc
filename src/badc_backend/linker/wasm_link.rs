//! Built-in WebAssembly (`wasm32`) static linker.
//!
//! Links one or more [`WasmObject`]s, static `.a` archives (including
//! `--start-group`/`--end-group` and `--whole-archive`), and on-demand
//! freestanding compiler-rt helpers into a single runnable `.wasm` binary:
//!
//! - Symbol resolution: strong/weak override, duplicate-strong errors,
//!   object-local symbol isolation, hidden visibility, weak-undefined to null
//!   (or `unreachable` stub if directly called), and explicit host imports.
//! - `--gc-sections` reachability over `(obj, func)` and `(obj, data_seg)`.
//! - Type deduplication, host import merging, indirect `table 0` merging
//!   (single unique slot `>= 1` per address-taken function across all TUs),
//!   and priority-sorted cross-TU `__wasm_call_ctors` synthesis.
//! - Stack-first linear memory layout (`[0..stack_top]` -> `.rodata` ->
//!   `.data` -> `.tdata` -> `.bss`/`.tbss` with zero bytes on disk ->
//!   `$__data_end` -> 16-aligned `$__heap_base`).

#![cfg(all(feature = "std", feature = "target-wasm"))]

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet, VecDeque};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::link_err;
use super::wasm_object::{WasmObject, is_wasm_object, parse_wasm_object};
use crate::badc_backend::object::wasm::{code_section_func_spans, write_wasm_module};
use crate::badc_codegen::diag::Code;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::target::Target;
use crate::badc_codegen::wasm::abi::WasmFuncType;
use crate::badc_codegen::wasm::debug::WasmRawDwarf;
use crate::badc_codegen::wasm::encode::{
    ValType, WasmEncoder, desc, op, patch_i32_leb_padded5, patch_i64_leb_padded10,
    patch_u32_leb_padded5, patch_u64_leb_padded10,
};
use crate::badc_codegen::wasm::reloc::{WasmReloc, reloc_type, seg_flag, sym_flag, sym_kind};
use crate::badc_codegen::wasm::{
    DEFAULT_STACK_SIZE, GLOBAL_STACK_POINTER, GLOBAL_TLS_ALIGN, GLOBAL_TLS_BASE, GLOBAL_TLS_SIZE,
    WASM_PAGE_SIZE, WasmBuild, WasmDataSeg, WasmExport, WasmFunc, WasmImport, compact_active_data,
    encode_init_tls_body,
};
use crate::badc_codegen::{NativeOptions, OutputKind};

const MODULE: &str = "linker::wasm_link";

/// Global indices synthesized in every linked `.wasm` module.
const GLOBAL_DATA_END: u32 = 1;
const GLOBAL_HEAP_BASE: u32 = 2;

/// Configuration for `badc::link_wasm_objects` and [`link_wasm_items`].
#[derive(Debug, Clone)]
pub struct WasmLinkOptions {
    pub target: Target,
    pub gc_sections: bool,
    pub entry: Option<String>,
    pub no_entry: bool,
    pub exports: Vec<String>,
    pub export_all: bool,
    pub import_memory: bool,
    pub initial_memory: Option<u32>,
    pub max_memory: Option<u32>,
    pub stack_size: u32,
    pub allow_undefined: bool,
    pub pull_compiler_rt: bool,
    /// Pull bundled WASI Preview 1 libc members on demand (hosted `wasm32-wasi`
    /// without an external `--sysroot` libc).
    pub pull_wasi_libc: bool,
    /// Omit DWARF `.debug_*` custom sections from the linked module (`--strip-debug`).
    pub strip_debug: bool,
    /// Undefined symbols forced into the link (`-u <sym>`).
    pub required: Vec<String>,
    /// Emit shared linear memory, `$__tls_base` globals, and `__wasm_init_tls` (`-matomics`).
    pub shared_memory: bool,
    /// The function the startup code calls with `argc`, `argv`, and `envp`. It may take
    /// fewer of them (C17 5.1.2.2.1).
    pub program_entry: String,
}

impl Default for WasmLinkOptions {
    fn default() -> Self {
        Self {
            target: Target::Wasm32,
            gc_sections: false,
            entry: None,
            no_entry: false,
            exports: Vec::new(),
            export_all: false,
            import_memory: false,
            initial_memory: None,
            max_memory: None,
            stack_size: DEFAULT_STACK_SIZE,
            allow_undefined: false,
            pull_compiler_rt: true,
            pull_wasi_libc: false,
            strip_debug: false,
            required: Vec::new(),
            shared_memory: false,
            program_entry: String::from("main"),
        }
    }
}

/// A linked module, and the link's warnings for the driver to report.
#[derive(Debug, Clone)]
pub struct WasmLinked {
    pub module: Vec<u8>,
    pub warnings: Vec<(Code, String)>,
}

/// One pre-indexed archive member offered to [`link_wasm_items`].
#[derive(Debug, Clone)]
pub struct WasmArchiveMember {
    pub name: String,
    pub symbols: Vec<String>,
    pub bytes: Vec<u8>,
}

/// Positional input item for [`link_wasm_items`], mirroring CLI command order.
#[derive(Debug, Clone)]
pub enum WasmLinkItem {
    Object(Box<WasmObject>),
    Archive {
        path: String,
        members: Vec<WasmArchiveMember>,
        whole: bool,
    },
    Group(bool),
}

pub fn link_wasm_items(
    items: Vec<WasmLinkItem>,
    options: &WasmLinkOptions,
    runtime: &dyn LinkRuntime,
    prebuilt: Option<Vec<WasmArchiveMember>>,
) -> Result<WasmLinked, C5Error> {
    validate_options(options)?;

    // 1. Ingest objects, pull needed archive members, and pull on-demand compiler-rt.
    let (objs, on_demand_start) = collect_objects(runtime, items, options, prebuilt)?;
    let is_wasm64 = options.target.is_wasm64();
    for obj in &objs {
        if obj.is_wasm64 != is_wasm64 {
            let obj_arch = if obj.is_wasm64 { "wasm64" } else { "wasm32" };
            let tgt_arch = if is_wasm64 { "wasm64" } else { "wasm32" };
            return Err(link_err(
                Code::LINK,
                MODULE,
                &format!(
                    "`{}` targets `{obj_arch}`, incompatible with link target `{tgt_arch}`",
                    obj.source
                ),
            ));
        }
    }
    let shared_memory = options.shared_memory || objs.iter().any(|o| o.shared_memory);

    // 2. Build the global symbol table with strong/weak resolution.
    let globals = resolve_global_defs(&objs, on_demand_start)?;

    // 3. Determine link roots and run `--gc-sections` reachability.
    let liveness = compute_liveness(&objs, &globals, options)?;
    let (live_funcs, live_segs, roots) = (liveness.funcs, liveness.segs, liveness.roots);

    // 4. Collect host imports, stubs of calls, deduplicated types, and
    //    verify no live strong symbol remains undefined.
    let mut plan = build_link_plan(&objs, &globals, &live_funcs, &live_segs, &roots, options)?;

    // 5. Assign final function indices, synthesize `__wasm_call_ctors` /
    //    `__wasm_init_tls`, and merge indirect `table 0` slots.
    assign_indices_and_table(
        &objs,
        &globals,
        &live_funcs,
        &live_segs,
        &mut plan,
        shared_memory,
        options,
    )?;

    // 6. Compute stack-first linear memory layout and check page limits.
    let mem = layout_memory(&objs, &live_segs, shared_memory, options)?;

    // 7. Patch `reloc.CODE` and `reloc.DATA` entries and emit final bodies/segments.
    let (final_funcs, final_data) = patch_and_emit(
        &objs,
        &globals,
        &live_funcs,
        &live_segs,
        &plan,
        &mem,
        shared_memory,
        options,
    )?;

    // 8. Merge and relocate optional DWARF 4 custom sections (`.debug_*`).
    let raw_dwarf = merge_debug_sections(&objs, &globals, &plan, &final_funcs, options)?;

    // 9. Assemble final exports and serialize `.wasm`.
    let exports = build_final_exports(
        &objs,
        &globals,
        &live_funcs,
        &plan,
        &roots,
        shared_memory,
        options,
    );
    let build = WasmBuild {
        types: plan.types,
        imports: plan.imports,
        funcs: final_funcs,
        table_elems: plan.table_elems,
        has_indirect_call: plan.has_indirect_call,
        exports,
        data_segments: final_data,
        stack_top: mem.stack_top,
        data_end: mem.data_end,
        heap_base: mem.heap_base,
        initial_pages: mem.initial_pages,
        max_pages: mem.max_pages,
        import_memory: options.import_memory,
        is_wasm64,
        shared_memory,
        tls_base: mem.tls_base,
        tls_size: mem.tls_size,
        tls_align: mem.tls_align,
        tags: plan.tags,
        relocatable: false,
        reloc_syms: Vec::new(),
        seg_infos: Vec::new(),
        init_funcs: Vec::new(),
        global_imports: Vec::new(),
        uses_indirect_table: false,
        debug_unit: None,
        raw_dwarf,
        diagnostics: Vec::new(),
        ssa_dump: String::new(),
    };
    Ok(WasmLinked {
        module: write_wasm_module(&build),
        warnings: plan.warnings,
    })
}

fn validate_options(options: &WasmLinkOptions) -> Result<(), C5Error> {
    if let Some(im) = options.initial_memory
        && !im.is_multiple_of(WASM_PAGE_SIZE)
    {
        return Err(link_err(
            Code::LINK,
            MODULE,
            &format!("--initial-memory={im} must be a multiple of {WASM_PAGE_SIZE}"),
        ));
    }
    if let Some(mm) = options.max_memory
        && !mm.is_multiple_of(WASM_PAGE_SIZE)
    {
        return Err(link_err(
            Code::LINK,
            MODULE,
            &format!("--max-memory={mm} must be a multiple of {WASM_PAGE_SIZE}"),
        ));
    }
    if let (Some(im), Some(mm)) = (options.initial_memory, options.max_memory)
        && im > mm
    {
        return Err(link_err(
            Code::LINK,
            MODULE,
            &format!("--initial-memory={im} exceeds --max-memory={mm}"),
        ));
    }
    Ok(())
}

fn is_linker_defined_name(name: &str) -> bool {
    matches!(
        name,
        "__stack_pointer"
            | "__indirect_function_table"
            | "__data_end"
            | "__heap_base"
            | "__tls_base"
            | "__tls_size"
            | "__tls_align"
            | "__dso_handle"
            | "__memory_base"
            | "__table_base"
            | "__wasm_call_ctors"
            | "__wasm_init_tls"
            | "__c_longjmp"
    )
}

fn record_object_syms(
    obj: &WasmObject,
    defined: &mut BTreeSet<String>,
    needed: &mut BTreeSet<String>,
) {
    for sym in &obj.symbols {
        if (sym.flags & sym_flag::BINDING_LOCAL) != 0 || sym.name.is_empty() {
            continue;
        }
        if (sym.flags & sym_flag::UNDEFINED) == 0 {
            defined.insert(sym.name.clone());
            needed.remove(&sym.name);
        } else if (sym.flags & sym_flag::BINDING_WEAK) == 0
            && !is_linker_defined_name(&sym.name)
            && !defined.contains(&sym.name)
        {
            let is_explicit_host = sym.kind == sym_kind::FUNCTION
                && ((sym.flags & sym_flag::EXPLICIT_NAME) != 0
                    || obj
                        .func_imports
                        .get(sym.elem_index as usize)
                        .is_some_and(|imp| imp.module != "env"));
            if !is_explicit_host {
                needed.insert(sym.name.clone());
            }
        }
    }
}

fn collect_objects(
    runtime: &dyn LinkRuntime,
    items: Vec<WasmLinkItem>,
    options: &WasmLinkOptions,
    prebuilt: Option<Vec<WasmArchiveMember>>,
) -> Result<(Vec<WasmObject>, usize), C5Error> {
    let mut objs: Vec<WasmObject> = Vec::new();
    let mut defined: BTreeSet<String> = BTreeSet::new();
    let mut needed: BTreeSet<String> = BTreeSet::new();

    if !options.no_entry
        && let Some(ref e) = options.entry
    {
        needed.insert(e.clone());
    }
    for exp in &options.exports {
        if !is_linker_defined_name(exp) && exp != "memory" {
            needed.insert(exp.clone());
        }
    }
    for req in &options.required {
        if !is_linker_defined_name(req) && req != "memory" {
            needed.insert(req.clone());
        }
    }

    struct PendingArchive {
        path: String,
        members: Vec<WasmArchiveMember>,
        pulled: Vec<bool>,
    }

    let pull_from_archive = |ar: &mut PendingArchive,
                             objs: &mut Vec<WasmObject>,
                             defined: &mut BTreeSet<String>,
                             needed: &mut BTreeSet<String>|
     -> Result<bool, C5Error> {
        let mut any = false;
        loop {
            let mut progress = false;
            for (mi, m) in ar.members.iter().enumerate() {
                if ar.pulled[mi] {
                    continue;
                }
                if !m.symbols.iter().any(|s| needed.contains(s)) {
                    continue;
                }
                ar.pulled[mi] = true;
                if !is_wasm_object(&m.bytes) {
                    continue;
                }
                let label = format!("{}({})", ar.path, m.name);
                let obj = parse_wasm_object(&m.bytes, &label)?;
                record_object_syms(&obj, defined, needed);
                objs.push(obj);
                progress = true;
                any = true;
            }
            if !progress {
                break;
            }
        }
        Ok(any)
    };

    let mut in_group = false;
    let mut group_archives: Vec<PendingArchive> = Vec::new();

    for item in items {
        match item {
            WasmLinkItem::Object(obj) => {
                let obj = *obj;
                record_object_syms(&obj, &mut defined, &mut needed);
                objs.push(obj);
            }
            WasmLinkItem::Archive {
                path,
                members,
                whole,
            } => {
                if whole {
                    for m in members {
                        if !is_wasm_object(&m.bytes) {
                            continue;
                        }
                        let label = format!("{path}({})", m.name);
                        let obj = parse_wasm_object(&m.bytes, &label)?;
                        record_object_syms(&obj, &mut defined, &mut needed);
                        objs.push(obj);
                    }
                } else {
                    let mut ar = PendingArchive {
                        path,
                        pulled: vec![false; members.len()],
                        members,
                    };
                    pull_from_archive(&mut ar, &mut objs, &mut defined, &mut needed)?;
                    if in_group {
                        group_archives.push(ar);
                    }
                }
            }
            WasmLinkItem::Group(true) => {
                in_group = true;
                group_archives.clear();
            }
            WasmLinkItem::Group(false) => {
                if in_group {
                    loop {
                        let mut progress = false;
                        for ar in &mut group_archives {
                            if pull_from_archive(ar, &mut objs, &mut defined, &mut needed)? {
                                progress = true;
                            }
                        }
                        if !progress {
                            break;
                        }
                    }
                    group_archives.clear();
                    in_group = false;
                }
            }
        }
    }

    let on_demand_start = objs.len();
    if options.pull_wasi_libc
        && options.target.is_wasi()
        && let Some(members) = prebuilt
    {
        // Like the source pool, a precompiled runtime comes after the
        // user's inputs. Its definitions remain weak even on a rescan.
        let mut ar = PendingArchive {
            path: String::from("wasi"),
            pulled: vec![false; members.len()],
            members,
        };
        pull_from_archive(&mut ar, &mut objs, &mut defined, &mut needed)?;
    } else if options.pull_wasi_libc || options.pull_compiler_rt {
        pull_on_demand_objects(
            runtime,
            options.target,
            options.pull_wasi_libc,
            &mut objs,
            &mut defined,
            &mut needed,
        )?;
    }

    Ok((objs, on_demand_start))
}

pub trait LinkRuntime: crate::badc_codegen::wasm::Runtime {
    fn object(
        &self,
        target: Target,
        member: &super::on_demand::Member,
    ) -> Result<WasmObject, C5Error>;
}

/// Object cache for the members of one runtime on one target.
#[derive(Default)]
pub struct RuntimeObjects(core::cell::RefCell<BTreeMap<String, WasmObject>>);

impl RuntimeObjects {
    /// The object of member `m`, lowered on first use.
    pub fn object(
        &self,
        runtime: &dyn crate::badc_codegen::wasm::Runtime,
        m: &super::on_demand::Member,
        target: Target,
    ) -> Result<WasmObject, C5Error> {
        let label = if m.program.source_path.is_empty() {
            "compiler-rt"
        } else {
            m.program.source_path.as_str()
        };
        if let Some(obj) = self.0.borrow().get(label) {
            return Ok(obj.clone());
        }
        let reloc_opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            optimize: cfg!(feature = "optimizer"),
            ..Default::default()
        };
        let mut prog = m.program.clone();
        prog.weak_refs_by_name = true;
        let build = crate::badc_codegen::wasm::lower_unit(
            Some(runtime),
            crate::badc_backend::vm::run_ctfe_call,
            &prog,
            target,
            &reloc_opts,
        )?;
        let bytes = crate::badc_backend::object::wasm::write_wasm_relocatable(&build);
        let obj = parse_wasm_object(&bytes, label)?;
        self.0.borrow_mut().insert(label.to_string(), obj.clone());
        Ok(obj)
    }
}

/// Join the runtime members, and with `wasi_libc` the WASI C library
/// members, that define a name `needed` holds, as a link pulls archive
/// members.
fn pull_on_demand_objects(
    runtime: &dyn LinkRuntime,
    target: Target,
    wasi_libc: bool,
    objs: &mut Vec<WasmObject>,
    defined: &mut BTreeSet<String>,
    needed: &mut BTreeSet<String>,
) -> Result<(), C5Error> {
    if needed.is_empty() {
        return Ok(());
    }
    let wasi_libc = wasi_libc && target.is_wasi();
    if !wasi_libc
        && !needed
            .iter()
            .any(|n| n.starts_with("__") || n.ends_with('q'))
    {
        return Ok(());
    }
    let unit_target = match (target.is_wasm64(), wasi_libc) {
        (false, false) => Target::Wasm32,
        (false, true) => Target::Wasm32Wasi,
        (true, false) => Target::Wasm64,
        (true, true) => Target::Wasm64Wasi,
    };
    runtime.select(unit_target, defined, needed, &mut |m| {
        let obj = runtime.object(unit_target, m)?;
        let (mut own, mut left) = (BTreeSet::new(), BTreeSet::new());
        record_object_syms(&obj, &mut own, &mut left);
        objs.push(obj);
        Ok(left.into_iter().collect())
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GlobalDefKind {
    Func {
        obj: usize,
        func_idx: usize,
    },
    Data {
        obj: usize,
        seg_idx: usize,
        offset: u32,
    },
}

#[derive(Debug, Clone)]
struct GlobalEntry {
    kind: GlobalDefKind,
    is_weak: bool,
    is_hidden: bool,
    is_exported: bool,
    no_strip: bool,
    export_names: Vec<String>,
}

fn resolve_global_defs(
    objs: &[WasmObject],
    on_demand_start: usize,
) -> Result<BTreeMap<String, GlobalEntry>, C5Error> {
    let mut globals: BTreeMap<String, GlobalEntry> = BTreeMap::new();
    for (oi, obj) in objs.iter().enumerate() {
        let imp_count = obj.func_imports.len() as u32;
        let mut func_exports_by_idx: BTreeMap<u32, Vec<String>> = BTreeMap::new();
        for exp in &obj.exports {
            if exp.kind == desc::FUNC {
                func_exports_by_idx
                    .entry(exp.index)
                    .or_default()
                    .push(exp.name.clone());
            }
        }
        for sym in &obj.symbols {
            if (sym.flags & sym_flag::UNDEFINED) != 0
                || (sym.flags & sym_flag::BINDING_LOCAL) != 0
                || sym.name.is_empty()
            {
                continue;
            }
            let kind = match sym.kind {
                sym_kind::FUNCTION => {
                    if sym.elem_index < imp_count
                        || (sym.elem_index - imp_count) as usize >= obj.funcs.len()
                    {
                        return Err(link_err(
                            Code::MALFORMED_INPUT,
                            MODULE,
                            &format!(
                                "`{}`: defined function symbol `{}` has out-of-range index {}",
                                obj.source, sym.name, sym.elem_index
                            ),
                        ));
                    }
                    GlobalDefKind::Func {
                        obj: oi,
                        func_idx: (sym.elem_index - imp_count) as usize,
                    }
                }
                sym_kind::DATA => {
                    if (sym.data_seg as usize) >= obj.data_segments.len() {
                        return Err(link_err(
                            Code::MALFORMED_INPUT,
                            MODULE,
                            &format!(
                                "`{}`: defined data symbol `{}` references missing segment {}",
                                obj.source, sym.name, sym.data_seg
                            ),
                        ));
                    }
                    GlobalDefKind::Data {
                        obj: oi,
                        seg_idx: sym.data_seg as usize,
                        offset: sym.data_off,
                    }
                }
                _ => continue,
            };

            let export_names = if sym.kind == sym_kind::FUNCTION {
                func_exports_by_idx
                    .get(&sym.elem_index)
                    .cloned()
                    .unwrap_or_default()
            } else {
                Vec::new()
            };

            // Symbols from bundled on-demand libc/compiler-rt pools act as weak
            // fallbacks so user-defined library names override them cleanly
            // without requiring one `.o` per function.
            let is_weak = (sym.flags & sym_flag::BINDING_WEAK) != 0 || oi >= on_demand_start;
            let is_hidden = (sym.flags & sym_flag::VISIBILITY_HIDDEN) != 0;
            let is_exported = (sym.flags & sym_flag::EXPORTED) != 0 || !export_names.is_empty();
            let no_strip = (sym.flags & sym_flag::NO_STRIP) != 0 || is_exported;

            let entry = GlobalEntry {
                kind,
                is_weak,
                is_hidden,
                is_exported,
                no_strip,
                export_names,
            };

            if let Some(prev) = globals.get(&sym.name) {
                if !prev.is_weak && !is_weak {
                    let prev_obj = match prev.kind {
                        GlobalDefKind::Func { obj: po, .. }
                        | GlobalDefKind::Data { obj: po, .. } => &objs[po].source,
                    };
                    return Err(link_err(
                        Code::DUPLICATE_SYMBOL,
                        MODULE,
                        &format!(
                            "duplicate symbol `{}` (defined in `{prev_obj}` and `{}`)",
                            sym.name, obj.source
                        ),
                    ));
                }
                if prev.is_weak && !is_weak {
                    globals.insert(sym.name.clone(), entry);
                }
            } else {
                globals.insert(sym.name.clone(), entry);
            }
        }
    }
    // Compatibility with Clang `--target=wasm32-wasi` objects, which emit
    // `__main_argc_argv` or `__main_void` instead of `main`.
    if !globals.contains_key("main") {
        let alias = globals
            .get("__main_argc_argv")
            .or_else(|| globals.get("__main_void"))
            .cloned();
        if let Some(entry) = alias {
            globals.insert(String::from("main"), entry);
        }
    }
    Ok(globals)
}

#[derive(Debug, Clone)]
enum ResolvedSym {
    Func {
        obj: usize,
        func_idx: usize,
    },
    Data {
        obj: usize,
        seg_idx: usize,
        offset: u32,
    },
    ImportFunc {
        module: String,
        field: String,
        local_name: String,
        sig: WasmFuncType,
    },
    WeakUndefFunc {
        sig: WasmFuncType,
    },
    WeakUndefData,
    LinkerGlobal(u32),
    LinkerAddr(LinkerAddr),
    Event {
        name: String,
        sig: WasmFuncType,
    },
    IndirectTable,
    SynthCtors,
    SynthInitTls,
    Unresolved(String),
}

#[derive(Debug, Clone, Copy)]
enum LinkerAddr {
    DataEnd,
    HeapBase,
    TlsBase,
    TlsSize,
    TlsAlign,
    Zero,
}

fn resolve_sym_ref(
    objs: &[WasmObject],
    globals: &BTreeMap<String, GlobalEntry>,
    oi: usize,
    sym_idx: usize,
    options: &WasmLinkOptions,
) -> Result<ResolvedSym, C5Error> {
    let obj = &objs[oi];
    let sym = obj.symbols.get(sym_idx).ok_or_else(|| {
        link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!(
                "`{}`: relocation references out-of-range symbol index {sym_idx}",
                obj.source
            ),
        )
    })?;

    if sym.kind == sym_kind::GLOBAL {
        return match sym.name.as_str() {
            "__stack_pointer" => Ok(ResolvedSym::LinkerGlobal(GLOBAL_STACK_POINTER)),
            "__data_end" => Ok(ResolvedSym::LinkerGlobal(GLOBAL_DATA_END)),
            "__heap_base" => Ok(ResolvedSym::LinkerGlobal(GLOBAL_HEAP_BASE)),
            "__tls_base" => Ok(ResolvedSym::LinkerGlobal(GLOBAL_TLS_BASE)),
            "__tls_size" => Ok(ResolvedSym::LinkerGlobal(GLOBAL_TLS_SIZE)),
            "__tls_align" => Ok(ResolvedSym::LinkerGlobal(GLOBAL_TLS_ALIGN)),
            _ => Ok(ResolvedSym::Unresolved(sym.name.clone())),
        };
    }
    if sym.kind == sym_kind::TABLE {
        return Ok(ResolvedSym::IndirectTable);
    }
    if sym.kind == sym_kind::TAG {
        let imp_cnt = obj.tag_imports.len() as u32;
        let type_idx = if (sym.flags & sym_flag::UNDEFINED) != 0 {
            obj.tag_imports
                .get(sym.elem_index as usize)
                .map(|imp| imp.type_idx)
        } else {
            sym.elem_index
                .checked_sub(imp_cnt)
                .and_then(|i| obj.tags.get(i as usize).copied())
        };
        let sig = type_idx
            .and_then(|ti| obj.types.get(ti as usize).cloned())
            .ok_or_else(|| {
                link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!(
                        "`{}`: tag symbol `{}` has invalid type index",
                        obj.source, sym.name
                    ),
                )
            })?;
        return Ok(ResolvedSym::Event {
            name: sym.name.clone(),
            sig,
        });
    }

    let is_local = (sym.flags & sym_flag::BINDING_LOCAL) != 0;
    let is_undef = (sym.flags & sym_flag::UNDEFINED) != 0;
    let is_weak = (sym.flags & sym_flag::BINDING_WEAK) != 0;

    if is_local && !is_undef {
        return match sym.kind {
            sym_kind::FUNCTION => {
                let imp_count = obj.func_imports.len() as u32;
                let fi = sym.elem_index.checked_sub(imp_count).ok_or_else(|| {
                    link_err(
                        Code::MALFORMED_INPUT,
                        MODULE,
                        &format!(
                            "`{}`: local defined function index below import base",
                            obj.source
                        ),
                    )
                })? as usize;
                Ok(ResolvedSym::Func {
                    obj: oi,
                    func_idx: fi,
                })
            }
            sym_kind::DATA => Ok(ResolvedSym::Data {
                obj: oi,
                seg_idx: sym.data_seg as usize,
                offset: sym.data_off,
            }),
            _ => Ok(ResolvedSym::Unresolved(sym.name.clone())),
        };
    }

    if let Some(entry) = globals.get(&sym.name) {
        return Ok(match entry.kind {
            GlobalDefKind::Func { obj, func_idx } => ResolvedSym::Func { obj, func_idx },
            GlobalDefKind::Data {
                obj,
                seg_idx,
                offset,
            } => ResolvedSym::Data {
                obj,
                seg_idx,
                offset,
            },
        });
    }

    // Linker-defined symbols.
    match sym.name.as_str() {
        "__data_end" => return Ok(ResolvedSym::LinkerAddr(LinkerAddr::DataEnd)),
        "__heap_base" => return Ok(ResolvedSym::LinkerAddr(LinkerAddr::HeapBase)),
        "__tls_base" => return Ok(ResolvedSym::LinkerAddr(LinkerAddr::TlsBase)),
        "__tls_size" => return Ok(ResolvedSym::LinkerAddr(LinkerAddr::TlsSize)),
        "__tls_align" => return Ok(ResolvedSym::LinkerAddr(LinkerAddr::TlsAlign)),
        "__dso_handle" | "__memory_base" | "__table_base" => {
            return Ok(ResolvedSym::LinkerAddr(LinkerAddr::Zero));
        }
        "__wasm_call_ctors" => return Ok(ResolvedSym::SynthCtors),
        "__wasm_init_tls" => return Ok(ResolvedSym::SynthInitTls),
        _ => {}
    }

    if sym.kind == sym_kind::FUNCTION {
        let imp = obj
            .func_imports
            .get(sym.elem_index as usize)
            .ok_or_else(|| {
                link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!(
                        "`{}`: undefined function symbol `{}` has invalid import index {}",
                        obj.source, sym.name, sym.elem_index
                    ),
                )
            })?;
        let sig = obj
            .types
            .get(imp.type_idx as usize)
            .cloned()
            .ok_or_else(|| {
                link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!(
                        "`{}`: import `{}` has invalid type index",
                        obj.source, imp.field
                    ),
                )
            })?;
        let is_explicit = (sym.flags & sym_flag::EXPLICIT_NAME) != 0 || imp.module != "env";
        if !is_explicit && is_weak {
            return Ok(ResolvedSym::WeakUndefFunc { sig });
        }
        if is_explicit || options.allow_undefined {
            return Ok(ResolvedSym::ImportFunc {
                module: imp.module.clone(),
                field: imp.field.clone(),
                local_name: sym.name.clone(),
                sig,
            });
        }
        return Ok(ResolvedSym::Unresolved(sym.name.clone()));
    }

    if sym.kind == sym_kind::DATA {
        if is_weak || options.allow_undefined {
            return Ok(ResolvedSym::WeakUndefData);
        }
        return Ok(ResolvedSym::Unresolved(sym.name.clone()));
    }

    Ok(ResolvedSym::Unresolved(sym.name.clone()))
}

struct LinkRoots {
    entry_name: Option<String>,
    explicit_exports: Vec<String>,
}

struct Liveness {
    funcs: Vec<Vec<bool>>,
    segs: Vec<Vec<bool>>,
    roots: LinkRoots,
}

fn compute_liveness(
    objs: &[WasmObject],
    globals: &BTreeMap<String, GlobalEntry>,
    options: &WasmLinkOptions,
) -> Result<Liveness, C5Error> {
    let mut live_funcs: Vec<Vec<bool>> = objs.iter().map(|o| vec![false; o.funcs.len()]).collect();
    let mut live_segs: Vec<Vec<bool>> = objs
        .iter()
        .map(|o| vec![false; o.data_segments.len()])
        .collect();

    // Determine entry symbol.
    let entry_name = if options.no_entry {
        None
    } else if let Some(ref e) = options.entry {
        match globals.get(e) {
            Some(entry) if matches!(entry.kind, GlobalDefKind::Func { .. }) => Some(e.clone()),
            Some(_) => {
                return Err(link_err(
                    Code::LINK,
                    MODULE,
                    &format!("entry symbol `{e}` is a data object, not a function"),
                ));
            }
            None => {
                return Err(link_err(
                    Code::UNDEFINED_SYMBOL,
                    MODULE,
                    &format!("entry symbol `{e}` is not defined"),
                ));
            }
        }
    } else if options.target.is_wasi() && globals.contains_key("_start") {
        Some(String::from("_start"))
    } else if globals.contains_key("main") {
        Some(String::from("main"))
    } else {
        None
    };

    // Validate explicit `--export=<name>` entries.
    let mut explicit_exports = Vec::new();
    for exp in &options.exports {
        if exp == "memory" || is_linker_defined_name(exp) {
            explicit_exports.push(exp.clone());
            continue;
        }
        if !globals.contains_key(exp) {
            return Err(link_err(
                Code::UNDEFINED_SYMBOL,
                MODULE,
                &format!("exported symbol `{exp}` is not defined"),
            ));
        }
        explicit_exports.push(exp.clone());
    }

    if !options.gc_sections {
        // Without `--gc-sections`, keep every non-overridden function and every segment.
        let mut overridden_weak: Vec<Vec<bool>> =
            objs.iter().map(|o| vec![false; o.funcs.len()]).collect();
        for (oi, obj) in objs.iter().enumerate() {
            let imp_count = obj.func_imports.len() as u32;
            let mut has_kept_sym = vec![false; obj.funcs.len()];
            let mut has_any_sym = vec![false; obj.funcs.len()];
            for sym in &obj.symbols {
                if sym.kind != sym_kind::FUNCTION || (sym.flags & sym_flag::UNDEFINED) != 0 {
                    continue;
                }
                let Some(fi) = sym
                    .elem_index
                    .checked_sub(imp_count)
                    .map(|x| x as usize)
                    .filter(|&x| x < obj.funcs.len())
                else {
                    continue;
                };
                has_any_sym[fi] = true;
                if (sym.flags & sym_flag::BINDING_LOCAL) != 0 {
                    has_kept_sym[fi] = true;
                } else if let Some(g) = globals.get(&sym.name)
                    && g.kind
                        == (GlobalDefKind::Func {
                            obj: oi,
                            func_idx: fi,
                        })
                {
                    has_kept_sym[fi] = true;
                }
            }
            for fi in 0..obj.funcs.len() {
                if has_any_sym[fi] && !has_kept_sym[fi] {
                    overridden_weak[oi][fi] = true;
                }
            }
        }
        for (oi, obj) in objs.iter().enumerate() {
            for fi in 0..obj.funcs.len() {
                live_funcs[oi][fi] = !overridden_weak[oi][fi];
            }
            live_segs[oi].fill(true);
        }
        return Ok(Liveness {
            funcs: live_funcs,
            segs: live_segs,
            roots: LinkRoots {
                entry_name,
                explicit_exports,
            },
        });
    }

    #[derive(Clone, Copy)]
    enum Node {
        Func(usize, usize),
        Seg(usize, usize),
    }

    let mut queue: VecDeque<Node> = VecDeque::new();
    let mut mark_func = |oi: usize, fi: usize, q: &mut VecDeque<Node>| {
        if !live_funcs[oi][fi] {
            live_funcs[oi][fi] = true;
            q.push_back(Node::Func(oi, fi));
        }
    };
    let mut mark_seg = |oi: usize, si: usize, q: &mut VecDeque<Node>| {
        if !live_segs[oi][si] {
            live_segs[oi][si] = true;
            q.push_back(Node::Seg(oi, si));
        }
    };
    let mut mark_global = |name: &str, q: &mut VecDeque<Node>| {
        if let Some(entry) = globals.get(name) {
            match entry.kind {
                GlobalDefKind::Func { obj, func_idx } => mark_func(obj, func_idx, q),
                GlobalDefKind::Data { obj, seg_idx, .. } => mark_seg(obj, seg_idx, q),
            }
        }
    };

    if let Some(ref e) = entry_name {
        mark_global(e, &mut queue);
    }
    for exp in &explicit_exports {
        mark_global(exp, &mut queue);
    }
    for req in &options.required {
        mark_global(req, &mut queue);
    }
    for (name, entry) in globals {
        if entry.no_strip || entry.is_exported || (options.export_all && !entry.is_hidden) {
            mark_global(name, &mut queue);
        }
    }
    // Retention also applies to symbols outside the global map.
    for (oi, obj) in objs.iter().enumerate() {
        let imp_count = obj.func_imports.len() as u32;
        for (si, seg) in obj.data_segments.iter().enumerate() {
            if seg.seg_flags & seg_flag::RETAIN != 0 {
                mark_seg(oi, si, &mut queue);
            }
        }
        for sym in &obj.symbols {
            if sym.flags & (sym_flag::BINDING_LOCAL | sym_flag::UNDEFINED)
                != sym_flag::BINDING_LOCAL
                || sym.flags & (sym_flag::NO_STRIP | sym_flag::EXPORTED) == 0
            {
                continue;
            }
            match sym.kind {
                sym_kind::FUNCTION => {
                    mark_func(oi, (sym.elem_index - imp_count) as usize, &mut queue)
                }
                sym_kind::DATA => mark_seg(oi, sym.data_seg as usize, &mut queue),
                _ => {}
            }
        }
        for init in &obj.init_funcs {
            if let Ok(ResolvedSym::Func { obj: to, func_idx }) =
                resolve_sym_ref(objs, globals, oi, init.sym_index as usize, options)
            {
                mark_func(to, func_idx, &mut queue);
            }
        }
        for exp in &obj.exports {
            if exp.kind == desc::FUNC && exp.index >= imp_count {
                let fi = (exp.index - imp_count) as usize;
                if fi < obj.funcs.len() {
                    mark_func(oi, fi, &mut queue);
                }
            }
        }
    }

    while let Some(node) = queue.pop_front() {
        match node {
            Node::Func(oi, fi) => {
                for r in &objs[oi].funcs[fi].relocs {
                    if matches!(
                        r.kind,
                        reloc_type::TYPE_INDEX_LEB | reloc_type::TABLE_NUMBER_LEB
                    ) {
                        continue;
                    }
                    match resolve_sym_ref(objs, globals, oi, r.index as usize, options)? {
                        ResolvedSym::Func { obj, func_idx } => {
                            mark_func(obj, func_idx, &mut queue);
                        }
                        ResolvedSym::Data { obj, seg_idx, .. } => {
                            mark_seg(obj, seg_idx, &mut queue);
                        }
                        _ => {}
                    }
                }
            }
            Node::Seg(oi, si) => {
                for r in &objs[oi].data_segments[si].relocs {
                    match resolve_sym_ref(objs, globals, oi, r.index as usize, options)? {
                        ResolvedSym::Func { obj, func_idx } => {
                            mark_func(obj, func_idx, &mut queue);
                        }
                        ResolvedSym::Data { obj, seg_idx, .. } => {
                            mark_seg(obj, seg_idx, &mut queue);
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    Ok(Liveness {
        funcs: live_funcs,
        segs: live_segs,
        roots: LinkRoots {
            entry_name,
            explicit_exports,
        },
    })
}

struct LinkPlan {
    types: Vec<WasmFuncType>,
    type_map: BTreeMap<WasmFuncType, u32>,
    type_remap: BTreeMap<(usize, u32), u32>,
    imports: Vec<WasmImport>,
    import_map: BTreeMap<(String, String), u32>,
    tags: Vec<u32>,
    tag_map: BTreeMap<String, u32>,
    stubs: Vec<Stub>,
    /// The position in `stubs` by name and signature.
    stub_map: BTreeMap<(String, WasmFuncType), u32>,
    /// The position in `stubs` of what direct calls through an object's symbol reach.
    stub_calls: BTreeMap<(usize, u32), u32>,
    /// The function index of the first of `stubs`.
    stub_base: u32,
    warnings: Vec<(Code, String)>,
    func_remap: BTreeMap<(usize, usize), u32>,
    ctors_wasm_idx: Option<u32>,
    ctors_calls: Vec<(u32, usize)>,
    init_tls_wasm_idx: Option<u32>,
    table_slots: BTreeMap<u32, u32>,
    table_elems: Vec<u32>,
    has_indirect_call: bool,
    ctors_needed: bool,
}

/// A function that direct calls reach in place of one that is missing or has another signature.
struct Stub {
    name: String,
    type_idx: u32,
    body: StubBody,
}

enum StubBody {
    /// `unreachable`.
    Trap,
    /// A call of the program's entry `(object, function)` with as many of the arguments as it
    /// takes.
    Entry {
        call: WasmFuncType,
        entry: (usize, usize),
    },
}

/// The function that a direct call reaches.
struct Callee<'a> {
    sig: &'a WasmFuncType,
    source: &'a str,
    /// The definition, if the startup code calls it as the program's entry.
    entry: Option<(usize, usize)>,
}

/// The signature `obj` calls its function symbol `sym_idx` with: that of the import, or of the
/// object's own definition, which another object's can replace.
fn call_sig(obj: &WasmObject, sym_idx: usize) -> Option<&WasmFuncType> {
    let sym = (obj.symbols.get(sym_idx)).filter(|s| s.kind == sym_kind::FUNCTION)?;
    let at = sym.elem_index as usize;
    let type_idx = match obj.func_imports.get(at) {
        Some(import) => import.type_idx,
        None => obj.funcs.get(at - obj.func_imports.len())?.type_idx,
    };
    obj.types.get(type_idx as usize)
}

fn defined_sig_of(objs: &[WasmObject], oi: usize, fi: usize) -> Option<&WasmFuncType> {
    let f = objs.get(oi)?.funcs.get(fi)?;
    objs[oi].types.get(f.type_idx as usize)
}

/// Whether the startup code's call can pass what the program's entry takes: as many of the
/// arguments as the entry has parameters, in integers of any width.
fn is_entry_callable(call: &WasmFuncType, entry: &WasmFuncType) -> bool {
    let is_int = |ty: &ValType| matches!(ty, ValType::I32 | ValType::I64);
    entry.params.len() <= call.params.len()
        && call.params.iter().chain(&entry.params).all(is_int)
        && call.results == [ValType::I32]
}

impl LinkPlan {
    fn intern_type(&mut self, sig: WasmFuncType) -> u32 {
        if let Some(&idx) = self.type_map.get(&sig) {
            return idx;
        }
        let idx = self.types.len() as u32;
        self.type_map.insert(sig.clone(), idx);
        self.types.push(sig);
        idx
    }

    fn intern_import(
        &mut self,
        module: String,
        field: String,
        local_name: String,
        sig: WasmFuncType,
    ) -> Result<u32, C5Error> {
        let key = (module.clone(), field.clone());
        if let Some(&idx) = self.import_map.get(&key) {
            let existing = &self.types[self.imports[idx as usize].type_idx as usize];
            if *existing != sig {
                return Err(link_err(
                    Code::LINK,
                    MODULE,
                    &format!("conflicting WebAssembly import signature for `{module}.{field}`"),
                ));
            }
            return Ok(idx);
        }
        let type_idx = self.intern_type(sig);
        let idx = self.imports.len() as u32;
        self.import_map.insert(key, idx);
        self.imports.push(WasmImport {
            module,
            field,
            local_name,
            type_idx,
            explicit: true,
        });
        Ok(idx)
    }

    fn intern_tag(&mut self, name: String, sig: WasmFuncType) -> Result<u32, C5Error> {
        if let Some(&idx) = self.tag_map.get(&name) {
            let existing = &self.types[self.tags[idx as usize] as usize];
            if *existing != sig {
                return Err(link_err(
                    Code::LINK,
                    MODULE,
                    &format!("conflicting WebAssembly tag signature for `{name}`"),
                ));
            }
            return Ok(idx);
        }
        let type_idx = self.intern_type(sig);
        let idx = self.tags.len() as u32;
        self.tag_map.insert(name, idx);
        self.tags.push(type_idx);
        Ok(idx)
    }

    /// Have direct calls through symbol `sym` of object `oi`, whose signature is `sig`, reach
    /// a stub. Returns whether it is the first one of its name and signature.
    fn call_stub(
        &mut self,
        (oi, sym): (usize, u32),
        sig: &WasmFuncType,
        name: String,
        body: StubBody,
    ) -> bool {
        let next = self.stubs.len() as u32;
        let key = (name, sig.clone());
        let at = *self.stub_map.entry(key.clone()).or_insert(next);
        self.stub_calls.insert((oi, sym), at);
        if at == next {
            let type_idx = self.intern_type(sig.clone());
            self.stubs.push(Stub {
                name: key.0,
                type_idx,
                body,
            });
        }
        at == next
    }

    /// Compare the signature of the direct calls through symbol `sym` of object `oi`, `obj`,
    /// with that of `callee`. Where they differ the calls reach a stub that traps, with a
    /// warning, as lld has it: C leaves such a call undefined (C17 6.5.2.2p9), and WebAssembly
    /// does not have one.
    fn match_call(&mut self, (oi, obj): (usize, &WasmObject), sym: u32, callee: &Callee<'_>) {
        let own = callee.sig;
        let Some(call) = call_sig(obj, sym as usize).filter(|&call| call != own) else {
            return;
        };
        let name = &obj.symbols[sym as usize].name;
        if let Some(entry) = callee.entry.filter(|_| is_entry_callable(call, own)) {
            let call_of_entry = StubBody::Entry {
                call: call.clone(),
                entry,
            };
            let stub = format!("__wasm_call_{name}");
            self.call_stub((oi, sym), call, stub, call_of_entry);
            return;
        }
        let stub = format!("signature_mismatch:{name}");
        if self.call_stub((oi, sym), call, stub, StubBody::Trap) {
            let text = format!(
                "function signature mismatch: `{name}` is `{own}` in `{}`, and `{}` calls it as \
                 `{call}`; the call traps",
                callee.source, obj.source
            );
            self.warnings.push((Code::SIGNATURE_MISMATCH, text));
        }
    }

    fn table_slot_for(&mut self, wasm_idx: u32) -> u32 {
        if let Some(&slot) = self.table_slots.get(&wasm_idx) {
            return slot;
        }
        let slot = (self.table_elems.len() + 1) as u32;
        self.table_elems.push(wasm_idx);
        self.table_slots.insert(wasm_idx, slot);
        slot
    }
}

fn build_link_plan(
    objs: &[WasmObject],
    globals: &BTreeMap<String, GlobalEntry>,
    live_funcs: &[Vec<bool>],
    live_segs: &[Vec<bool>],
    roots: &LinkRoots,
    options: &WasmLinkOptions,
) -> Result<LinkPlan, C5Error> {
    let mut plan = LinkPlan {
        types: Vec::new(),
        type_map: BTreeMap::new(),
        type_remap: BTreeMap::new(),
        imports: Vec::new(),
        import_map: BTreeMap::new(),
        tags: Vec::new(),
        tag_map: BTreeMap::new(),
        stubs: Vec::new(),
        stub_map: BTreeMap::new(),
        stub_calls: BTreeMap::new(),
        stub_base: 0,
        warnings: Vec::new(),
        func_remap: BTreeMap::new(),
        ctors_wasm_idx: None,
        ctors_calls: Vec::new(),
        init_tls_wasm_idx: None,
        table_slots: BTreeMap::new(),
        table_elems: Vec::new(),
        has_indirect_call: false,
        ctors_needed: roots
            .explicit_exports
            .iter()
            .any(|e| e == "__wasm_call_ctors"),
    };

    // Pass 1: validate all relocs in live functions & live segments, intern
    // host imports, collect stubs of calls, and intern referenced types.
    for (oi, obj) in objs.iter().enumerate() {
        for (fi, f) in obj.funcs.iter().enumerate() {
            if !live_funcs[oi][fi] {
                continue;
            }
            let sig = obj.types.get(f.type_idx as usize).cloned().ok_or_else(|| {
                link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!(
                        "`{}`: function `{}` has invalid type index",
                        obj.source, f.name
                    ),
                )
            })?;
            let new_ty = plan.intern_type(sig);
            plan.type_remap.insert((oi, f.type_idx), new_ty);

            for r in &f.relocs {
                match r.kind {
                    reloc_type::TYPE_INDEX_LEB => {
                        let sig = obj.types.get(r.index as usize).cloned().ok_or_else(|| {
                            link_err(
                                Code::MALFORMED_INPUT,
                                MODULE,
                                &format!("`{}`: TYPE_INDEX_LEB out of bounds", obj.source),
                            )
                        })?;
                        let mapped = plan.intern_type(sig);
                        plan.type_remap.insert((oi, r.index), mapped);
                    }
                    reloc_type::TABLE_NUMBER_LEB => {
                        plan.has_indirect_call = true;
                    }
                    _ => match resolve_sym_ref(objs, globals, oi, r.index as usize, options)? {
                        ResolvedSym::Unresolved(name) => {
                            return Err(link_err(
                                Code::UNDEFINED_SYMBOL,
                                MODULE,
                                &format!(
                                    "undefined symbol `{name}` (referenced by `{}`)",
                                    obj.source
                                ),
                            ));
                        }
                        ResolvedSym::ImportFunc {
                            module,
                            field,
                            local_name,
                            sig,
                        } => {
                            plan.intern_import(module, field, local_name, sig)?;
                        }
                        ResolvedSym::WeakUndefFunc { sig }
                            if r.kind == reloc_type::FUNCTION_INDEX_LEB =>
                        {
                            let name = &obj.symbols[r.index as usize].name;
                            let stub = format!("undefined_weak:{name}");
                            plan.call_stub((oi, r.index), &sig, stub, StubBody::Trap);
                        }
                        ResolvedSym::Func { obj: to, func_idx }
                            if r.kind == reloc_type::FUNCTION_INDEX_LEB =>
                        {
                            let name = &obj.symbols[r.index as usize].name;
                            if let Some(sig) = defined_sig_of(objs, to, func_idx) {
                                let callee = Callee {
                                    sig,
                                    source: &objs[to].source,
                                    entry: (*name == options.program_entry)
                                        .then_some((to, func_idx)),
                                };
                                plan.match_call((oi, obj), r.index, &callee);
                            }
                        }
                        ResolvedSym::Event { name, sig } => {
                            plan.intern_tag(name, sig)?;
                        }
                        ResolvedSym::SynthCtors => {
                            plan.ctors_needed = true;
                            if r.kind == reloc_type::FUNCTION_INDEX_LEB {
                                let callee = Callee {
                                    sig: &WasmFuncType::VOID,
                                    source: "<linker>",
                                    entry: None,
                                };
                                plan.match_call((oi, obj), r.index, &callee);
                            }
                        }
                        _ => {}
                    },
                }
            }
        }
        for (si, seg) in obj.data_segments.iter().enumerate() {
            if !live_segs[oi][si] {
                continue;
            }
            for r in &seg.relocs {
                match resolve_sym_ref(objs, globals, oi, r.index as usize, options)? {
                    ResolvedSym::Unresolved(name) => {
                        return Err(link_err(
                            Code::UNDEFINED_SYMBOL,
                            MODULE,
                            &format!(
                                "undefined symbol `{name}` (referenced in data segment `{}` of `{}`)",
                                seg.name, obj.source
                            ),
                        ));
                    }
                    ResolvedSym::ImportFunc {
                        module,
                        field,
                        local_name,
                        sig,
                    } => {
                        plan.intern_import(module, field, local_name, sig)?;
                    }
                    ResolvedSym::SynthCtors => {
                        plan.ctors_needed = true;
                    }
                    _ => {}
                }
            }
        }
    }

    Ok(plan)
}

fn assign_indices_and_table(
    objs: &[WasmObject],
    globals: &BTreeMap<String, GlobalEntry>,
    live_funcs: &[Vec<bool>],
    live_segs: &[Vec<bool>],
    plan: &mut LinkPlan,
    shared_memory: bool,
    options: &WasmLinkOptions,
) -> Result<(), C5Error> {
    let mut next_fn_idx = plan.imports.len() as u32;
    for (oi, flags) in live_funcs.iter().enumerate() {
        for (fi, &is_live) in flags.iter().enumerate() {
            if is_live {
                plan.func_remap.insert((oi, fi), next_fn_idx);
                next_fn_idx += 1;
            }
        }
    }
    plan.stub_base = next_fn_idx;
    next_fn_idx += plan.stubs.len() as u32;

    // Gather live constructors sorted by `(priority, obj_idx, order)`.
    let mut ctors: Vec<(u32, usize, usize, u32, usize)> = Vec::new();
    for (oi, obj) in objs.iter().enumerate() {
        for (ord, init) in obj.init_funcs.iter().enumerate() {
            if let Ok(ResolvedSym::Func { obj: to, func_idx }) =
                resolve_sym_ref(objs, globals, oi, init.sym_index as usize, options)
                && let Some(&wasm_idx) = plan.func_remap.get(&(to, func_idx))
            {
                let res_cnt = objs[to]
                    .types
                    .get(objs[to].funcs[func_idx].type_idx as usize)
                    .map_or(0, |t| t.results.len());
                ctors.push((init.priority, oi, ord, wasm_idx, res_cnt));
            }
        }
    }
    ctors.sort_by_key(|&(prio, oi, ord, _, _)| (prio, oi, ord));

    if !ctors.is_empty() || plan.ctors_needed {
        plan.intern_type(WasmFuncType::VOID);
        plan.ctors_wasm_idx = Some(next_fn_idx);
        next_fn_idx += 1;
        plan.ctors_calls = ctors
            .into_iter()
            .map(|(_, _, _, widx, rcnt)| (widx, rcnt))
            .collect();
    }

    if shared_memory {
        let ptr_ty = if options.target.is_wasm64() {
            ValType::I64
        } else {
            ValType::I32
        };
        plan.intern_type(WasmFuncType {
            params: vec![ptr_ty],
            results: Vec::new(),
        });
        plan.init_tls_wasm_idx = Some(next_fn_idx);
    }

    // Assign unique indirect `table 0` slots across all live code and data.
    for (oi, obj) in objs.iter().enumerate() {
        for (fi, f) in obj.funcs.iter().enumerate() {
            if !live_funcs[oi][fi] {
                continue;
            }
            for r in &f.relocs {
                if matches!(
                    r.kind,
                    reloc_type::TABLE_INDEX_SLEB | reloc_type::TABLE_INDEX_SLEB64
                ) && let Some(widx) =
                    resolve_fn_wasm_idx(objs, globals, oi, r.index as usize, plan, options)?
                {
                    plan.table_slot_for(widx);
                }
            }
        }
        for (si, seg) in obj.data_segments.iter().enumerate() {
            if !live_segs[oi][si] {
                continue;
            }
            for r in &seg.relocs {
                if matches!(
                    r.kind,
                    reloc_type::TABLE_INDEX_I32 | reloc_type::TABLE_INDEX_I64
                ) && let Some(widx) =
                    resolve_fn_wasm_idx(objs, globals, oi, r.index as usize, plan, options)?
                {
                    plan.table_slot_for(widx);
                }
            }
        }
    }
    Ok(())
}

fn resolve_fn_wasm_idx(
    objs: &[WasmObject],
    globals: &BTreeMap<String, GlobalEntry>,
    oi: usize,
    sym_idx: usize,
    plan: &LinkPlan,
    options: &WasmLinkOptions,
) -> Result<Option<u32>, C5Error> {
    match resolve_sym_ref(objs, globals, oi, sym_idx, options)? {
        ResolvedSym::Func { obj, func_idx } => Ok(plan.func_remap.get(&(obj, func_idx)).copied()),
        ResolvedSym::ImportFunc { module, field, .. } => {
            Ok(plan.import_map.get(&(module, field)).copied())
        }
        ResolvedSym::SynthCtors => Ok(plan.ctors_wasm_idx),
        ResolvedSym::SynthInitTls => Ok(plan.init_tls_wasm_idx),
        ResolvedSym::WeakUndefFunc { .. } => Ok(None),
        _ => Ok(None),
    }
}

struct MemoryLayout {
    stack_top: u32,
    data_end: u32,
    heap_base: u32,
    tls_base: u32,
    tls_size: u32,
    tls_align: u32,
    tls_init_len: u32,
    initial_pages: u32,
    max_pages: Option<u32>,
    seg_addrs: BTreeMap<(usize, usize), u32>,
    seg_tls_offs: BTreeMap<(usize, usize), u32>,
    seg_is_bss: BTreeMap<(usize, usize), bool>,
}

/// The pages a WASI Preview 1 module addresses: its pointers are u32.
const WASI_MAX_PAGES: u32 = 1 << 16;

fn layout_memory(
    objs: &[WasmObject],
    live_segs: &[Vec<bool>],
    shared_memory: bool,
    options: &WasmLinkOptions,
) -> Result<MemoryLayout, C5Error> {
    let stack_top = options.stack_size.next_multiple_of(16);
    let mut cursor = stack_top;
    let mut seg_addrs: BTreeMap<(usize, usize), u32> = BTreeMap::new();
    let mut seg_tls_offs: BTreeMap<(usize, usize), u32> = BTreeMap::new();
    let mut seg_is_bss: BTreeMap<(usize, usize), bool> = BTreeMap::new();

    // Non-shared order: 0 = `.rodata*`, 1 = `.data*` and other initialized data,
    // 2 = `.tdata*`, 3 = `.bss*` and `.tbss*`.
    // Shared order: `.rodata*` -> `.data*` -> TLS block (`.tdata*` + `.tbss*`) -> `.bss*`.
    let mut buckets: [Vec<(usize, usize)>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    let mut tls_init: Vec<(usize, usize)> = Vec::new();
    let mut tls_bss: Vec<(usize, usize)> = Vec::new();

    for (oi, obj) in objs.iter().enumerate() {
        for (si, seg) in obj.data_segments.iter().enumerate() {
            if !live_segs[oi][si] || seg.bytes.is_empty() {
                if live_segs[oi][si] {
                    seg_addrs.insert((oi, si), cursor);
                    seg_tls_offs.insert((oi, si), 0);
                    seg_is_bss.insert((oi, si), true);
                }
                continue;
            }
            let effective_bss = !options.import_memory && seg.is_bss && seg.relocs.is_empty();
            seg_is_bss.insert((oi, si), effective_bss);
            if shared_memory && seg.is_tls {
                if effective_bss {
                    tls_bss.push((oi, si));
                } else {
                    tls_init.push((oi, si));
                }
            } else {
                let b = if effective_bss {
                    3
                } else if seg.is_tls {
                    2
                } else if seg.name == ".rodata" || seg.name.starts_with(".rodata.") {
                    0
                } else {
                    1
                };
                buckets[b].push((oi, si));
            }
        }
    }

    let place_bucket = |bucket: &[(usize, usize)],
                        cursor: &mut u32,
                        seg_addrs: &mut BTreeMap<(usize, usize), u32>|
     -> Result<(), C5Error> {
        for &(oi, si) in bucket {
            let seg = &objs[oi].data_segments[si];
            let align = 1u32 << seg.align_log2.min(16);
            let addr = cursor.next_multiple_of(align);
            seg_addrs.insert((oi, si), addr);
            *cursor = addr.checked_add(seg.bytes.len() as u32).ok_or_else(|| {
                link_err(
                    Code::LIMIT,
                    MODULE,
                    "static data exceeds 32-bit linear memory address space",
                )
            })?;
        }
        Ok(())
    };

    place_bucket(&buckets[0], &mut cursor, &mut seg_addrs)?;
    place_bucket(&buckets[1], &mut cursor, &mut seg_addrs)?;
    place_bucket(&buckets[2], &mut cursor, &mut seg_addrs)?;

    let (tls_base, tls_size, tls_align, tls_init_len) = if shared_memory {
        let mut align = 16u32;
        for &(oi, si) in tls_init.iter().chain(&tls_bss) {
            let a = 1u32 << objs[oi].data_segments[si].align_log2.min(16);
            align = align.max(a);
        }
        let base = cursor.next_multiple_of(align);
        let mut tls_off = 0u32;
        for &(oi, si) in &tls_init {
            let seg = &objs[oi].data_segments[si];
            let a = 1u32 << seg.align_log2.min(16);
            tls_off = tls_off.next_multiple_of(a);
            seg_tls_offs.insert((oi, si), tls_off);
            seg_addrs.insert((oi, si), base.wrapping_add(tls_off));
            tls_off = tls_off.checked_add(seg.bytes.len() as u32).ok_or_else(|| {
                link_err(Code::LIMIT, MODULE, "TLS data exceeds 32-bit address space")
            })?;
        }
        let init_len = tls_off;
        for &(oi, si) in &tls_bss {
            let seg = &objs[oi].data_segments[si];
            let a = 1u32 << seg.align_log2.min(16);
            tls_off = tls_off.next_multiple_of(a);
            seg_tls_offs.insert((oi, si), tls_off);
            seg_addrs.insert((oi, si), base.wrapping_add(tls_off));
            tls_off = tls_off.checked_add(seg.bytes.len() as u32).ok_or_else(|| {
                link_err(Code::LIMIT, MODULE, "TLS data exceeds 32-bit address space")
            })?;
        }
        let size = if tls_off > 0 {
            tls_off.next_multiple_of(align)
        } else {
            0
        };
        cursor = base.checked_add(size).ok_or_else(|| {
            link_err(
                Code::LIMIT,
                MODULE,
                "static data exceeds 32-bit linear memory address space",
            )
        })?;
        (base, size, align, init_len)
    } else {
        (0, 0, 0, 0)
    };

    place_bucket(&buckets[3], &mut cursor, &mut seg_addrs)?;

    let data_end = cursor;
    let heap_base = data_end.next_multiple_of(16);
    let min_pages = heap_base.div_ceil(WASM_PAGE_SIZE).max(1);
    let initial_pages = match options.initial_memory {
        Some(im) => {
            let pages = im / WASM_PAGE_SIZE;
            if pages < min_pages {
                return Err(link_err(
                    Code::LINK,
                    MODULE,
                    &format!(
                        "--initial-memory={im} is smaller than required static image ({} bytes)",
                        min_pages * WASM_PAGE_SIZE
                    ),
                ));
            }
            pages
        }
        None => min_pages,
    };
    // WASI Preview 1 takes a pointer as a u32, so a memory64 module that
    // imports it addresses 4 GiB at most.
    let wasi64 = options.target.is_wasm64() && options.target.is_wasi();
    let max_pages = options
        .max_memory
        .map(|mm| mm / WASM_PAGE_SIZE)
        .or_else(|| shared_memory.then_some(initial_pages.max(256)))
        .or(wasi64.then_some(WASI_MAX_PAGES));
    if let Some(mp) = max_pages
        && initial_pages > mp
    {
        return Err(link_err(
            Code::LINK,
            MODULE,
            &format!(
                "required initial memory ({} bytes) exceeds --max-memory={}",
                initial_pages * WASM_PAGE_SIZE,
                mp * WASM_PAGE_SIZE
            ),
        ));
    }

    Ok(MemoryLayout {
        stack_top,
        data_end,
        heap_base,
        tls_base,
        tls_size,
        tls_align,
        tls_init_len,
        initial_pages,
        max_pages,
        seg_addrs,
        seg_tls_offs,
        seg_is_bss,
    })
}

fn is_64_leb_reloc(kind: u8) -> bool {
    matches!(
        kind,
        reloc_type::MEMORY_ADDR_LEB64
            | reloc_type::MEMORY_ADDR_SLEB64
            | reloc_type::TABLE_INDEX_SLEB64
            | reloc_type::MEMORY_ADDR_TLS_SLEB64
    )
}

#[allow(clippy::too_many_arguments)]
fn patch_data_segment_bytes(
    objs: &[WasmObject],
    globals: &BTreeMap<String, GlobalEntry>,
    oi: usize,
    seg: &super::wasm_object::WasmObjDataSeg,
    plan: &LinkPlan,
    mem: &MemoryLayout,
    options: &WasmLinkOptions,
) -> Result<Vec<u8>, C5Error> {
    let mut bytes = seg.bytes.clone();
    let obj = &objs[oi];
    for r in &seg.relocs {
        let off = r.offset as usize;
        let is_64 = matches!(
            r.kind,
            reloc_type::MEMORY_ADDR_I64 | reloc_type::TABLE_INDEX_I64
        );
        let width = if is_64 { 8 } else { 4 };
        if off + width > bytes.len() {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(
                    "`{}`: data relocation at offset {off} past end of `{}`",
                    obj.source, seg.name
                ),
            ));
        }
        let val: u64 = match r.kind {
            reloc_type::MEMORY_ADDR_I32 | reloc_type::MEMORY_ADDR_I64 => {
                let addr = resolve_data_addr(objs, globals, oi, r.index as usize, mem, options)?;
                u64::from(addr).wrapping_add_signed(i64::from(r.addend))
            }
            reloc_type::TABLE_INDEX_I32 | reloc_type::TABLE_INDEX_I64 => {
                let slot = match resolve_fn_wasm_idx(
                    objs,
                    globals,
                    oi,
                    r.index as usize,
                    plan,
                    options,
                )? {
                    Some(widx) => plan.table_slots.get(&widx).copied().unwrap_or(0),
                    None => 0,
                };
                u64::from(slot)
            }
            reloc_type::GLOBAL_INDEX_I32 => {
                match resolve_sym_ref(objs, globals, oi, r.index as usize, options)? {
                    ResolvedSym::LinkerGlobal(g) => u64::from(g),
                    _ => 0,
                }
            }
            other => {
                return Err(link_err(
                    Code::RELOCATION,
                    MODULE,
                    &format!(
                        "`{}`: unsupported Wasm data relocation kind {other}",
                        obj.source
                    ),
                ));
            }
        };
        if is_64 {
            bytes[off..off + 8].copy_from_slice(&val.to_le_bytes());
        } else {
            bytes[off..off + 4].copy_from_slice(&(val as u32).to_le_bytes());
        }
    }
    Ok(bytes)
}

#[allow(clippy::too_many_arguments)]
fn patch_and_emit(
    objs: &[WasmObject],
    globals: &BTreeMap<String, GlobalEntry>,
    live_funcs: &[Vec<bool>],
    live_segs: &[Vec<bool>],
    plan: &LinkPlan,
    mem: &MemoryLayout,
    shared_memory: bool,
    options: &WasmLinkOptions,
) -> Result<(Vec<WasmFunc>, Vec<WasmDataSeg>), C5Error> {
    let mut final_funcs: Vec<WasmFunc> = Vec::new();

    for (oi, obj) in objs.iter().enumerate() {
        for (fi, f) in obj.funcs.iter().enumerate() {
            if !live_funcs[oi][fi] {
                continue;
            }
            let mut body = f.body.clone();
            for r in &f.relocs {
                let off = r.offset as usize;
                let patch_len = if is_64_leb_reloc(r.kind) { 10 } else { 5 };
                if off + patch_len > body.len() {
                    return Err(link_err(
                        Code::MALFORMED_INPUT,
                        MODULE,
                        &format!(
                            "`{}`: code relocation at offset {off} past end of `{}`",
                            obj.source, f.name
                        ),
                    ));
                }
                match r.kind {
                    reloc_type::FUNCTION_INDEX_LEB => {
                        let resolved =
                            resolve_sym_ref(objs, globals, oi, r.index as usize, options)?;
                        let widx = if let Some(&at) = plan.stub_calls.get(&(oi, r.index)) {
                            plan.stub_base + at
                        } else {
                            match resolved {
                                ResolvedSym::Func { obj, func_idx } => {
                                    *plan.func_remap.get(&(obj, func_idx)).ok_or_else(|| {
                                        link_err(
                                            Code::RELOCATION,
                                            MODULE,
                                            "missing live function remap",
                                        )
                                    })?
                                }
                                ResolvedSym::ImportFunc { module, field, .. } => {
                                    *plan.import_map.get(&(module, field)).ok_or_else(|| {
                                        link_err(
                                            Code::RELOCATION,
                                            MODULE,
                                            "missing host import remap",
                                        )
                                    })?
                                }
                                ResolvedSym::SynthCtors => plan.ctors_wasm_idx.unwrap_or(0),
                                ResolvedSym::SynthInitTls => plan.init_tls_wasm_idx.unwrap_or(0),
                                _ => {
                                    return Err(link_err(
                                        Code::RELOCATION,
                                        MODULE,
                                        &format!(
                                            "`{}`: FUNCTION_INDEX_LEB targets non-function",
                                            obj.source
                                        ),
                                    ));
                                }
                            }
                        };
                        patch_u32_leb_padded5(&mut body, off, widx);
                    }
                    reloc_type::TABLE_INDEX_SLEB | reloc_type::TABLE_INDEX_SLEB64 => {
                        let slot = match resolve_fn_wasm_idx(
                            objs,
                            globals,
                            oi,
                            r.index as usize,
                            plan,
                            options,
                        )? {
                            Some(widx) => plan.table_slots.get(&widx).copied().unwrap_or(0),
                            None => 0,
                        };
                        if r.kind == reloc_type::TABLE_INDEX_SLEB64 {
                            patch_i64_leb_padded10(&mut body, off, i64::from(slot));
                        } else {
                            patch_i32_leb_padded5(&mut body, off, slot as i32);
                        }
                    }
                    reloc_type::MEMORY_ADDR_LEB | reloc_type::MEMORY_ADDR_LEB64 => {
                        let addr =
                            resolve_data_addr(objs, globals, oi, r.index as usize, mem, options)?;
                        if r.kind == reloc_type::MEMORY_ADDR_LEB64 {
                            let val = u64::from(addr).wrapping_add_signed(i64::from(r.addend));
                            patch_u64_leb_padded10(&mut body, off, val);
                        } else {
                            let val = addr.wrapping_add_signed(r.addend);
                            patch_u32_leb_padded5(&mut body, off, val);
                        }
                    }
                    reloc_type::MEMORY_ADDR_SLEB | reloc_type::MEMORY_ADDR_SLEB64 => {
                        let addr =
                            resolve_data_addr(objs, globals, oi, r.index as usize, mem, options)?;
                        if r.kind == reloc_type::MEMORY_ADDR_SLEB64 {
                            let val = u64::from(addr).wrapping_add_signed(i64::from(r.addend));
                            patch_i64_leb_padded10(&mut body, off, val as i64);
                        } else {
                            let val = addr.wrapping_add_signed(r.addend);
                            patch_i32_leb_padded5(&mut body, off, val as i32);
                        }
                    }
                    reloc_type::MEMORY_ADDR_TLS_SLEB | reloc_type::MEMORY_ADDR_TLS_SLEB64 => {
                        let addr = if shared_memory {
                            resolve_tls_offset(objs, globals, oi, r.index as usize, mem, options)?
                        } else {
                            resolve_data_addr(objs, globals, oi, r.index as usize, mem, options)?
                        };
                        if r.kind == reloc_type::MEMORY_ADDR_TLS_SLEB64 {
                            let val = u64::from(addr).wrapping_add_signed(i64::from(r.addend));
                            patch_i64_leb_padded10(&mut body, off, val as i64);
                        } else {
                            let val = addr.wrapping_add_signed(r.addend);
                            patch_i32_leb_padded5(&mut body, off, val as i32);
                        }
                    }
                    reloc_type::TYPE_INDEX_LEB => {
                        let mapped = *plan.type_remap.get(&(oi, r.index)).ok_or_else(|| {
                            link_err(Code::RELOCATION, MODULE, "missing type remap")
                        })?;
                        patch_u32_leb_padded5(&mut body, off, mapped);
                    }
                    reloc_type::GLOBAL_INDEX_LEB => {
                        let gidx =
                            match resolve_sym_ref(objs, globals, oi, r.index as usize, options)? {
                                ResolvedSym::LinkerGlobal(g) => g,
                                _ => {
                                    return Err(link_err(
                                        Code::RELOCATION,
                                        MODULE,
                                        &format!(
                                            "`{}`: unsupported GLOBAL_INDEX_LEB target",
                                            obj.source
                                        ),
                                    ));
                                }
                            };
                        patch_u32_leb_padded5(&mut body, off, gidx);
                    }
                    reloc_type::TAG_INDEX_LEB => {
                        let tidx =
                            match resolve_sym_ref(objs, globals, oi, r.index as usize, options)? {
                                ResolvedSym::Event { name, .. } => {
                                    *plan.tag_map.get(&name).ok_or_else(|| {
                                        link_err(Code::RELOCATION, MODULE, "missing tag remap")
                                    })?
                                }
                                _ => {
                                    return Err(link_err(
                                        Code::RELOCATION,
                                        MODULE,
                                        &format!(
                                            "`{}`: unsupported TAG_INDEX_LEB target",
                                            obj.source
                                        ),
                                    ));
                                }
                            };
                        patch_u32_leb_padded5(&mut body, off, tidx);
                    }
                    reloc_type::TABLE_NUMBER_LEB => {
                        patch_u32_leb_padded5(&mut body, off, 0);
                    }
                    other => {
                        return Err(link_err(
                            Code::RELOCATION,
                            MODULE,
                            &format!(
                                "`{}`: unsupported Wasm code relocation kind {other}",
                                obj.source
                            ),
                        ));
                    }
                }
            }
            let fn_type_idx = *plan
                .type_remap
                .get(&(oi, f.type_idx))
                .ok_or_else(|| link_err(Code::RELOCATION, MODULE, "missing function type remap"))?;
            final_funcs.push(WasmFunc {
                name: f.name.clone(),
                ent_pc: usize::MAX,
                type_idx: fn_type_idx,
                locals: f.locals.clone(),
                body,
                relocs: Vec::new(),
                debug: None,
            });
        }
    }

    for stub in &plan.stubs {
        let body = match &stub.body {
            StubBody::Trap => {
                let mut enc = WasmEncoder::new();
                enc.unreachable();
                enc.into_bytes()
            }
            StubBody::Entry { call, entry } => {
                let own = defined_sig_of(objs, entry.0, entry.1);
                let (Some(own), Some(&index)) = (own, plan.func_remap.get(entry)) else {
                    let what = "missing function remap of the program's entry";
                    return Err(link_err(Code::RELOCATION, MODULE, what));
                };
                emit_entry_call_body(call, own, index)
            }
        };
        final_funcs.push(WasmFunc {
            name: stub.name.clone(),
            ent_pc: usize::MAX,
            type_idx: stub.type_idx,
            locals: Vec::new(),
            body,
            relocs: Vec::new(),
            debug: None,
        });
    }

    // Emit synthesized `__wasm_call_ctors`.
    if plan.ctors_wasm_idx.is_some() {
        let mut enc = WasmEncoder::new();
        for &(widx, res_cnt) in &plan.ctors_calls {
            enc.call(widx);
            for _ in 0..res_cnt {
                enc.drop_();
            }
        }
        let void_ty = plan.type_map.get(&WasmFuncType::VOID).copied().unwrap_or(0);
        final_funcs.push(WasmFunc {
            name: String::from("__wasm_call_ctors"),
            ent_pc: usize::MAX,
            type_idx: void_ty,
            locals: Vec::new(),
            body: enc.into_bytes(),
            relocs: Vec::new(),
            debug: None,
        });
    }

    // Emit non-BSS active data segments with patched `reloc.DATA` (and shared TLS template).
    let mut final_data: Vec<WasmDataSeg> = Vec::new();
    let mut tls_template: Vec<u8> = if shared_memory && mem.tls_init_len > 0 {
        vec![0u8; mem.tls_init_len as usize]
    } else {
        Vec::new()
    };
    for (oi, obj) in objs.iter().enumerate() {
        for (si, seg) in obj.data_segments.iter().enumerate() {
            if !live_segs[oi][si] || seg.bytes.is_empty() {
                continue;
            }
            if mem.seg_is_bss.get(&(oi, si)).copied().unwrap_or(false) {
                continue;
            }
            let bytes = patch_data_segment_bytes(objs, globals, oi, seg, plan, mem, options)?;
            if shared_memory && seg.is_tls {
                let tls_off = mem.seg_tls_offs.get(&(oi, si)).copied().unwrap_or(0) as usize;
                tls_template[tls_off..tls_off + bytes.len()].copy_from_slice(&bytes);
            } else {
                final_data.push(WasmDataSeg {
                    offset: mem.seg_addrs.get(&(oi, si)).copied().unwrap_or(0),
                    bytes,
                    passive: false,
                    relocs: Vec::new(),
                });
            }
        }
    }
    if shared_memory && mem.tls_init_len > 0 {
        final_data.push(WasmDataSeg {
            offset: mem.tls_base,
            bytes: tls_template.clone(),
            passive: false,
            relocs: Vec::new(),
        });
    }
    final_data.sort_by_key(|s| s.offset);
    if !options.import_memory {
        compact_active_data(&mut final_data);
    }
    let passive_tls_seg = if shared_memory && mem.tls_init_len > 0 {
        let idx = final_data.len() as u32;
        final_data.push(WasmDataSeg {
            offset: 0,
            bytes: tls_template,
            passive: true,
            relocs: Vec::new(),
        });
        Some((idx, mem.tls_init_len))
    } else {
        None
    };

    // Emit synthesized `__wasm_init_tls(ptr)` under `-matomics`.
    if plan.init_tls_wasm_idx.is_some() {
        let is_wasm64 = options.target.is_wasm64();
        let ptr_ty = if is_wasm64 {
            ValType::I64
        } else {
            ValType::I32
        };
        let init_ty = plan
            .type_map
            .get(&WasmFuncType {
                params: vec![ptr_ty],
                results: Vec::new(),
            })
            .copied()
            .unwrap_or(0);
        let body = encode_init_tls_body(is_wasm64, passive_tls_seg, mem.tls_size);
        final_funcs.push(WasmFunc {
            name: String::from("__wasm_init_tls"),
            ent_pc: usize::MAX,
            type_idx: init_ty,
            locals: Vec::new(),
            body,
            relocs: Vec::new(),
            debug: None,
        });
    }

    Ok((final_funcs, final_data))
}

fn resolve_tls_offset(
    objs: &[WasmObject],
    globals: &BTreeMap<String, GlobalEntry>,
    oi: usize,
    sym_idx: usize,
    mem: &MemoryLayout,
    options: &WasmLinkOptions,
) -> Result<u32, C5Error> {
    match resolve_sym_ref(objs, globals, oi, sym_idx, options)? {
        ResolvedSym::Data {
            obj,
            seg_idx,
            offset,
        } => {
            let base = mem.seg_tls_offs.get(&(obj, seg_idx)).copied().unwrap_or(0);
            Ok(base.wrapping_add(offset))
        }
        ResolvedSym::WeakUndefData => Ok(0),
        _ => Err(link_err(
            Code::RELOCATION,
            MODULE,
            &format!(
                "`{}`: TLS address relocation targets non-data symbol",
                objs[oi].source
            ),
        )),
    }
}

fn resolve_data_addr(
    objs: &[WasmObject],
    globals: &BTreeMap<String, GlobalEntry>,
    oi: usize,
    sym_idx: usize,
    mem: &MemoryLayout,
    options: &WasmLinkOptions,
) -> Result<u32, C5Error> {
    match resolve_sym_ref(objs, globals, oi, sym_idx, options)? {
        ResolvedSym::Data {
            obj,
            seg_idx,
            offset,
        } => {
            let base = mem.seg_addrs.get(&(obj, seg_idx)).copied().unwrap_or(0);
            Ok(base.wrapping_add(offset))
        }
        ResolvedSym::WeakUndefData => Ok(0),
        ResolvedSym::LinkerAddr(LinkerAddr::DataEnd) => Ok(mem.data_end),
        ResolvedSym::LinkerAddr(LinkerAddr::HeapBase) => Ok(mem.heap_base),
        ResolvedSym::LinkerAddr(LinkerAddr::TlsBase) => Ok(mem.tls_base),
        ResolvedSym::LinkerAddr(LinkerAddr::TlsSize) => Ok(mem.tls_size),
        ResolvedSym::LinkerAddr(LinkerAddr::TlsAlign) => Ok(mem.tls_align),
        ResolvedSym::LinkerAddr(LinkerAddr::Zero) => Ok(0),
        _ => Err(link_err(
            Code::RELOCATION,
            MODULE,
            &format!(
                "`{}`: memory address relocation targets non-data symbol",
                objs[oi].source
            ),
        )),
    }
}

fn build_final_exports(
    objs: &[WasmObject],
    globals: &BTreeMap<String, GlobalEntry>,
    live_funcs: &[Vec<bool>],
    plan: &LinkPlan,
    roots: &LinkRoots,
    shared_memory: bool,
    options: &WasmLinkOptions,
) -> Vec<WasmExport> {
    let mut exports = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut push = |name: String, kind: u8, index: u32| {
        if seen.insert(name.clone()) {
            exports.push(WasmExport { name, kind, index });
        }
    };

    if !options.import_memory {
        push(String::from("memory"), desc::MEMORY, 0);
    }
    push(String::from("__data_end"), desc::GLOBAL, GLOBAL_DATA_END);
    push(String::from("__heap_base"), desc::GLOBAL, GLOBAL_HEAP_BASE);
    if shared_memory {
        push(String::from("__tls_base"), desc::GLOBAL, GLOBAL_TLS_BASE);
        push(String::from("__tls_size"), desc::GLOBAL, GLOBAL_TLS_SIZE);
        push(String::from("__tls_align"), desc::GLOBAL, GLOBAL_TLS_ALIGN);
    }

    if let Some(cidx) = plan.ctors_wasm_idx {
        push(String::from("__wasm_call_ctors"), desc::FUNC, cidx);
    }
    if let Some(tidx) = plan.init_tls_wasm_idx {
        push(String::from("__wasm_init_tls"), desc::FUNC, tidx);
    }

    let lookup_global_func = |sym_name: &str| -> Option<u32> {
        let entry = globals.get(sym_name)?;
        let GlobalDefKind::Func { obj, func_idx } = entry.kind else {
            return None;
        };
        plan.func_remap.get(&(obj, func_idx)).copied()
    };

    if let Some(ref entry) = roots.entry_name
        && let Some(widx) = lookup_global_func(entry)
    {
        push(entry.clone(), desc::FUNC, widx);
    }
    for exp in &roots.explicit_exports {
        if exp == "memory" {
            push(String::from("memory"), desc::MEMORY, 0);
        } else if let Some(widx) = lookup_global_func(exp) {
            push(exp.clone(), desc::FUNC, widx);
        }
    }

    // Export symbols annotated with `__attribute__((export_name("...")))` / `#pragma export`.
    for (name, entry) in globals {
        if let GlobalDefKind::Func { obj, func_idx } = entry.kind
            && let Some(&widx) = plan.func_remap.get(&(obj, func_idx))
        {
            if !entry.export_names.is_empty() {
                for ename in &entry.export_names {
                    push(ename.clone(), desc::FUNC, widx);
                }
            } else if entry.is_exported {
                push(name.clone(), desc::FUNC, widx);
            }
            if options.export_all && !entry.is_hidden {
                push(name.clone(), desc::FUNC, widx);
            }
        }
    }

    // Export any static function carrying an explicit `.o` Export section entry.
    for (oi, obj) in objs.iter().enumerate() {
        let imp_count = obj.func_imports.len() as u32;
        for exp in &obj.exports {
            if exp.kind == desc::FUNC && exp.index >= imp_count {
                let fi = (exp.index - imp_count) as usize;
                if fi < obj.funcs.len()
                    && live_funcs[oi][fi]
                    && let Some(&widx) = plan.func_remap.get(&(oi, fi))
                {
                    push(exp.name.clone(), desc::FUNC, widx);
                }
            }
        }
    }

    exports
}

/// The startup code's call of the program's entry, of the signature `own`, at `index`: with the
/// arguments it has parameters for, and with the status 0 if it returns no integer (C17
/// 5.1.2.2.3).
fn emit_entry_call_body(call: &WasmFuncType, own: &WasmFuncType, index: u32) -> Vec<u8> {
    let mut enc = WasmEncoder::new();
    for (i, pair) in call.params.iter().zip(&own.params).enumerate() {
        enc.local_get(i as u32);
        match pair {
            (ValType::I32, ValType::I64) => enc.op(op::I64_EXTEND_I32_U),
            (ValType::I64, ValType::I32) => enc.op(op::I32_WRAP_I64),
            _ => {}
        }
    }
    enc.call(index);
    match own.results.as_slice() {
        [ValType::I32] => {}
        [ValType::I64] => enc.op(op::I32_WRAP_I64),
        others => {
            others.iter().for_each(|_| enc.drop_());
            enc.i32_const(0);
        }
    }
    enc.into_bytes()
}

fn merge_debug_sections(
    objs: &[WasmObject],
    globals: &BTreeMap<String, GlobalEntry>,
    plan: &LinkPlan,
    final_funcs: &[WasmFunc],
    options: &WasmLinkOptions,
) -> Result<Option<WasmRawDwarf>, C5Error> {
    if options.strip_debug || !objs.iter().any(|o| o.debug.is_some()) {
        return Ok(None);
    }
    let final_spans = code_section_func_spans(final_funcs);
    let import_count = plan.imports.len() as u32;
    let mut merged = WasmRawDwarf::default();

    for (oi, obj) in objs.iter().enumerate() {
        let Some(ref dbg) = obj.debug else {
            continue;
        };
        let abbrev_base = merged.debug_abbrev.len() as u32;
        let str_base = merged.debug_str.len() as u32;
        let line_base = merged.debug_line.len() as u32;
        let info_base = merged.debug_info.len() as u32;

        let mut line_bytes = dbg.debug_line.clone();
        let mut info_bytes = dbg.debug_info.clone();

        let bases = (abbrev_base, str_base, line_base, info_base);
        apply_debug_relocs(
            objs,
            globals,
            oi,
            &dbg.line_relocs,
            &mut line_bytes,
            plan,
            &final_spans,
            import_count,
            bases,
            options,
        )?;
        apply_debug_relocs(
            objs,
            globals,
            oi,
            &dbg.info_relocs,
            &mut info_bytes,
            plan,
            &final_spans,
            import_count,
            bases,
            options,
        )?;

        merged.debug_abbrev.extend_from_slice(&dbg.debug_abbrev);
        merged.debug_str.extend_from_slice(&dbg.debug_str);
        merged.debug_line.extend_from_slice(&line_bytes);
        merged.debug_info.extend_from_slice(&info_bytes);
    }
    Ok(Some(merged))
}

#[allow(clippy::too_many_arguments)]
fn apply_debug_relocs(
    objs: &[WasmObject],
    globals: &BTreeMap<String, GlobalEntry>,
    oi: usize,
    relocs: &[WasmReloc],
    buf: &mut [u8],
    plan: &LinkPlan,
    final_spans: &[(u32, u32)],
    import_count: u32,
    (abbrev_base, str_base, line_base, info_base): (u32, u32, u32, u32),
    options: &WasmLinkOptions,
) -> Result<(), C5Error> {
    let obj = &objs[oi];
    for r in relocs {
        let off = r.offset as usize;
        let width = if r.kind == reloc_type::FUNCTION_OFFSET_I64 {
            8usize
        } else {
            4usize
        };
        if off.checked_add(width).is_none_or(|end| end > buf.len()) {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(
                    "`{}`: DWARF relocation at offset {off} past end of section",
                    obj.source
                ),
            ));
        }
        match r.kind {
            reloc_type::SECTION_OFFSET_I32 => {
                let sec_base = obj
                    .symbols
                    .get(r.index as usize)
                    .map(|s| match s.name.as_str() {
                        ".debug_abbrev" => abbrev_base,
                        ".debug_str" => str_base,
                        ".debug_line" => line_base,
                        ".debug_info" => info_base,
                        _ => 0,
                    })
                    .unwrap_or(0);
                let val = sec_base.wrapping_add_signed(r.addend);
                buf[off..off + 4].copy_from_slice(&val.to_le_bytes());
            }
            reloc_type::FUNCTION_OFFSET_I32 | reloc_type::FUNCTION_OFFSET_I64 => {
                // Only relocate functions from this TU that survived GC and
                // were not overridden by a definition in another TU; emit the
                // standard DWARF tombstone (`u32::MAX` / `u64::MAX`) for discarded bodies.
                let live_low = match resolve_sym_ref(objs, globals, oi, r.index as usize, options)?
                {
                    ResolvedSym::Func {
                        obj: target_oi,
                        func_idx: target_fi,
                    } if target_oi == oi => plan
                        .func_remap
                        .get(&(target_oi, target_fi))
                        .and_then(|&widx| widx.checked_sub(import_count))
                        .and_then(|def_i| final_spans.get(def_i as usize))
                        .map(|&(low, _)| low),
                    _ => None,
                };
                if r.kind == reloc_type::FUNCTION_OFFSET_I64 {
                    let val = live_low.map_or(u64::MAX, |low| {
                        u64::from(low).wrapping_add_signed(i64::from(r.addend))
                    });
                    buf[off..off + 8].copy_from_slice(&val.to_le_bytes());
                } else {
                    let val = live_low.map_or(u32::MAX, |low| low.wrapping_add_signed(r.addend));
                    buf[off..off + 4].copy_from_slice(&val.to_le_bytes());
                }
            }
            _ => continue,
        }
    }
    Ok(())
}
