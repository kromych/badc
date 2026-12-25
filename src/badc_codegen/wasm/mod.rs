//! WebAssembly (`wasm32`) SSA-to-Wasm backend (`no_std + alloc`).
//!
//! Architecture:
//! - [`encode`] -- Wasm 2.0 binary LEB128 and opcode encoder.
//! - [`abi`] -- WebAssembly Tool Conventions Basic C ABI signature lowering.
//! - [`cfg`](mod@cfg) -- Dominator-tree CFG structurization ("Beyond
//!   Relooper") plus state-dispatcher fallback for irreducible CFGs and GNU C
//!   computed gotos.
//! - [`locals`] -- local variable typing, parameter promotion, and
//!   16-byte-aligned shadow-stack frame layout.
//! - [`emit`] -- Per-instruction, arithmetic, memory, call, and intrinsic
//!   lowering onto Wasm bytecode.
//! - [`wat`] -- Structured deterministic WAT text renderer for `-S` listings
//!   and snapshots.

pub(crate) mod abi;
pub(crate) mod cfg;
pub(crate) mod debug;
pub(crate) mod emit;
pub(crate) mod encode;
pub(crate) mod locals;
pub(crate) mod reloc;
#[cfg_attr(not(any(feature = "listing", test)), allow(dead_code))]
pub(crate) mod wat;

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::badc_codegen::diag::{Code, Diagnostic, Sink};
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::ir::{FunctionSsa, Inst};
use crate::badc_codegen::program::{AliasBind, Program};
use crate::badc_codegen::symbol::Linkage;
use crate::badc_codegen::symbol::SymbolClass;
use crate::badc_codegen::target::Target;
use crate::badc_codegen::{LowerMode, NativeOptions, OutputKind, ResolvedImports};
use abi::{FuncAbi, WasmFuncType, call_abi, func_abi, scalar_tag_valtype};
use cfg::StructuredCfg;
use debug::{WasmDebugVar, WasmFuncDebug, WasmLineRow, WasmRawDwarf, WasmUnitDebug, WasmVarLoc};
use emit::{FuncEmitter, ModuleCtx, RelocState, SetjmpSite, SjLjKind, classify_sjlj_name};
use encode::{MemArg, ValType, WasmEncoder, desc};
use reloc::{
    WasmInitFunc, WasmReloc, WasmSegInfo, WasmSym, reloc_type, seg_flag, sym_flag, sym_kind,
};

/// Default shadow-stack reservation (1 MiB, matching WASI SDK default).
pub(crate) const DEFAULT_STACK_SIZE: u32 = 1_048_576;
/// WebAssembly linear memory page size (64 KiB).
pub(crate) const WASM_PAGE_SIZE: u32 = 65_536;
/// Global index of the mutable shadow-stack pointer `$__stack_pointer`.
pub(crate) const GLOBAL_STACK_POINTER: u32 = 0;
/// Global index of mutable `$__tls_base` under `-matomics`.
pub(crate) const GLOBAL_TLS_BASE: u32 = 3;
/// Global index of immutable `$__tls_size` under `-matomics`.
pub(crate) const GLOBAL_TLS_SIZE: u32 = 4;
/// Global index of immutable `$__tls_align` under `-matomics`.
pub(crate) const GLOBAL_TLS_ALIGN: u32 = 5;

/// An imported Wasm function declared in section 2 (`Import`).
#[derive(Debug, Clone)]
pub(crate) struct WasmImport {
    pub module: String,
    pub field: String,
    pub local_name: String,
    pub type_idx: u32,
    /// True when declared via explicit Wasm import attributes or `#pragma binding`.
    pub explicit: bool,
}

/// One defined Wasm function body ready for the `Code` section.
#[derive(Debug, Clone)]
pub(crate) struct WasmFunc {
    pub name: String,
    pub ent_pc: usize,
    pub type_idx: u32,
    /// Run-length encoded non-parameter locals `(count, ValType)`.
    pub locals: Vec<(u32, ValType)>,
    /// Encoded instruction stream (excluding trailing `0x0B` end byte).
    pub body: Vec<u8>,
    /// Function-body-relative relocations (populated for relocatable `.o` output).
    pub relocs: Vec<WasmReloc>,
    /// Optional `-g` DWARF metadata (source lines, variables, types).
    pub debug: Option<WasmFuncDebug>,
}

/// One Wasm module export entry (section 7).
#[derive(Debug, Clone)]
pub(crate) struct WasmExport {
    pub name: String,
    pub kind: u8,
    pub index: u32,
}

/// One active or passive linear-memory data segment (section 11).
#[derive(Debug, Clone)]
pub(crate) struct WasmDataSeg {
    pub offset: u32,
    pub bytes: Vec<u8>,
    /// True for passive segments (flags=1, initialized via `memory.init`).
    pub passive: bool,
    /// Segment-relative relocations (populated for relocatable `.o` output).
    pub relocs: Vec<WasmReloc>,
}

/// Complete lowered WebAssembly build produced from one or more optimized units.
#[derive(Debug, Clone)]
pub(crate) struct WasmBuild {
    pub types: Vec<WasmFuncType>,
    pub imports: Vec<WasmImport>,
    pub funcs: Vec<WasmFunc>,
    /// Function indices (imports + defined) placed into `table 0` starting at
    /// slot `1` (slot `0` is left null so indirect call of `NULL` traps).
    pub table_elems: Vec<u32>,
    /// True if any function emits `call_indirect`, requiring `table 0`.
    pub has_indirect_call: bool,
    pub exports: Vec<WasmExport>,
    /// Active data segments (`.rodata`/`.data` and optional `.tdata`).
    pub data_segments: Vec<WasmDataSeg>,
    /// Initial value of `$__stack_pointer` (16-aligned top of shadow stack).
    pub stack_top: u32,
    /// First byte past static data and `.bss` (`__data_end`).
    pub data_end: u32,
    /// First 16-aligned address past static data and `.bss` (`__heap_base`).
    pub heap_base: u32,
    /// Initial linear memory size in 64 KiB pages.
    pub initial_pages: u32,
    /// Optional maximum linear memory size in 64 KiB pages (`--max-memory`).
    pub max_pages: Option<u32>,
    /// Import linear memory from `env.memory` instead of defining it (`--import-memory`).
    pub import_memory: bool,
    /// True for 64-bit WebAssembly (`memory64`, `table64`, `i64` globals/addresses).
    pub is_wasm64: bool,
    /// True when `-matomics` / shared memory + `$__tls_base` are active.
    pub shared_memory: bool,
    /// Main thread's initial `$__tls_base` address (when `shared_memory` is true).
    pub tls_base: u32,
    /// Total aligned TLS block byte size (when `shared_memory` is true).
    pub tls_size: u32,
    /// TLS block alignment in bytes (when `shared_memory` is true).
    pub tls_align: u32,
    /// Exception-handling tags defined in section 13 (each entry is a `Type` index).
    pub tags: Vec<u32>,
    /// True when lowered as a relocatable `.o` (`linking` v2).
    #[allow(dead_code)]
    pub relocatable: bool,
    pub reloc_syms: Vec<WasmSym>,
    pub seg_infos: Vec<WasmSegInfo>,
    pub init_funcs: Vec<WasmInitFunc>,
    /// Ordered global imports for relocatable `.o` `(name, val_type, mutable)`.
    pub global_imports: Vec<(String, ValType, bool)>,
    pub uses_indirect_table: bool,
    /// Unit debug metadata populated when `-g` is active on single-unit / `.o` lowers.
    pub debug_unit: Option<WasmUnitDebug>,
    /// Pre-merged DWARF custom section payloads produced by `wasm_link`.
    pub raw_dwarf: Option<WasmRawDwarf>,
    /// Diagnostics produced during optimization/lowering.
    pub diagnostics: Vec<Diagnostic>,
    /// Optional SSA dump (when requested via `NativeOptions::dump_ssa`).
    pub ssa_dump: String,
}

/// Pre-indexed symbol tables for one `Program` to avoid O(F * S) linear scans.
struct UnitSymIndex<'a> {
    def_fun_by_pc: BTreeMap<usize, usize>,
    fun_by_name: BTreeMap<&'a str, usize>,
    fun_or_sys_by_name: BTreeMap<&'a str, usize>,
}

impl<'a> UnitSymIndex<'a> {
    fn build(program: &'a Program) -> Self {
        let mut def_fun_by_pc = BTreeMap::new();
        let mut fun_by_name = BTreeMap::new();
        let mut fun_or_sys_by_name = BTreeMap::new();
        for (i, s) in program.symbols.iter().enumerate() {
            let is_fun = s.is_fun_entity();
            let is_sys = s.class == SymbolClass::Sys as i64;
            if is_fun {
                let ln = s.link_name();
                fun_by_name.entry(ln).or_insert(i);
                fun_or_sys_by_name.entry(ln).or_insert(i);
                if s.defined_here && !s.is_alias {
                    def_fun_by_pc.entry(s.val as usize).or_insert(i);
                }
            } else if is_sys {
                fun_or_sys_by_name.entry(s.link_name()).or_insert(i);
            }
        }
        Self {
            def_fun_by_pc,
            fun_by_name,
            fun_or_sys_by_name,
        }
    }

    fn def_sym(
        &self,
        program: &'a Program,
        ent_pc: usize,
    ) -> Option<&'a crate::badc_codegen::symbol::Symbol> {
        self.def_fun_by_pc
            .get(&ent_pc)
            .map(|&i| &program.symbols[i])
    }
}

/// One optimized compilation unit participating in a standalone `.wasm` build.
struct UnitInput<'a> {
    program: &'a Program,
    funcs: Vec<FunctionSsa>,
    data_base: u32,
    tls_base: u32,
}

struct UnitMemLayout {
    stack_top: u32,
    main_tls_base: u32,
    tls_size: u32,
    tls_align: u32,
    data_end: u32,
    heap_base: u32,
    initial_pages: u32,
}

fn layout_units_memory<'a>(
    program: &'a Program,
    main_funcs: Vec<FunctionSsa>,
    rt_progs: &'a [Program],
    rt_funcs: Vec<Vec<FunctionSsa>>,
    relocatable: bool,
    wasm_atomics: bool,
) -> (Vec<UnitInput<'a>>, UnitMemLayout) {
    let stack_top = if relocatable { 0 } else { DEFAULT_STACK_SIZE };
    let mut cursor = stack_top;
    let mut units: Vec<UnitInput<'a>> = Vec::with_capacity(1 + rt_progs.len());
    let mut tls_rel_cursor: u32 = 0;
    let mut tls_align_all: u32 = 16;
    for (p, funcs) in core::iter::once((program, main_funcs)).chain(rt_progs.iter().zip(rt_funcs)) {
        let (data_base, tls_base) = if relocatable {
            (0, 0)
        } else {
            let data_align = (p.data_align.max(16) as u32).next_power_of_two();
            let data_base = cursor.next_multiple_of(data_align);
            let data_len = p.image_len() as u32;
            cursor = if data_len > 0 {
                data_base + data_len.next_multiple_of(16)
            } else {
                data_base
            };
            let tls_len = (p.tls_data.len() + p.tls_zero_fill_len) as u32;
            let tls_base = if wasm_atomics {
                if tls_len > 0 {
                    let ta = (p.tls_align.max(16) as u32).next_power_of_two();
                    tls_align_all = tls_align_all.max(ta);
                    let rel = tls_rel_cursor.next_multiple_of(ta);
                    tls_rel_cursor = rel + tls_len;
                    rel
                } else {
                    tls_rel_cursor
                }
            } else if tls_len > 0 {
                let tls_align = (p.tls_align.max(16) as u32).next_power_of_two();
                let base = cursor.next_multiple_of(tls_align);
                cursor = base + tls_len.next_multiple_of(16);
                base
            } else {
                cursor
            };
            (data_base, tls_base)
        };
        units.push(UnitInput {
            program: p,
            funcs,
            data_base,
            tls_base,
        });
    }

    let (main_tls_base, tls_size, tls_align) = if !relocatable && wasm_atomics {
        let sz = tls_rel_cursor.next_multiple_of(tls_align_all);
        let base = cursor.next_multiple_of(tls_align_all);
        cursor = base + sz;
        (base, sz, tls_align_all)
    } else {
        (0, 0, 1)
    };
    let data_end = cursor;
    let heap_base = data_end.next_multiple_of(16);
    let initial_pages = heap_base.div_ceil(WASM_PAGE_SIZE).max(1);
    (
        units,
        UnitMemLayout {
            stack_top,
            main_tls_base,
            tls_size,
            tls_align,
            data_end,
            heap_base,
            initial_pages,
        },
    )
}

#[allow(clippy::too_many_arguments)]
fn emit_unit_data_segments<'a>(
    ctx: &mut ModuleCtx<'a>,
    program: &'a Program,
    units: &[UnitInput<'a>],
    seg_infos: &[WasmSegInfo],
    reloc_aligns: (u32, u32),
    relocatable: bool,
    wasm_atomics: bool,
    main_tls_base: u32,
    tls_size: u32,
    wasm_funcs: &mut Vec<WasmFunc>,
) -> Result<(Vec<WasmDataSeg>, Option<u32>), C5Error> {
    if relocatable {
        ctx.unit_idx = 0;
        ctx.program = program;
        let segs =
            build_reloc_data_segments(ctx, program, &units[0].funcs, seg_infos, reloc_aligns)?;
        return Ok((segs, None));
    }
    let mut data_segments = Vec::new();
    if wasm_atomics {
        let mut tls_template: Vec<u8> = Vec::new();
        for (uid, u) in units.iter().enumerate() {
            ctx.unit_idx = uid;
            ctx.program = u.program;
            ctx.data_base = u.data_base;
            ctx.tls_base = main_tls_base + u.tls_base;
            let segs = build_data_segments(
                ctx,
                uid,
                u.program,
                &u.funcs,
                u.data_base,
                main_tls_base + u.tls_base,
                false,
            )?;
            data_segments.extend(segs);
            if !u.program.tls_data.is_empty() {
                let mut bytes = u.program.tls_data.clone();
                patch_relocs(
                    ctx,
                    uid,
                    u.program,
                    &mut bytes,
                    &u.program.tls_data_relocs,
                    &u.program.tls_code_relocs,
                    &u.program.tls_extern_data_relocs,
                    u.data_base,
                    main_tls_base + u.tls_base,
                )?;
                let dst_start = u.tls_base as usize;
                let dst_end = dst_start + bytes.len();
                if tls_template.len() < dst_end {
                    tls_template.resize(dst_end, 0);
                }
                tls_template[dst_start..dst_end].copy_from_slice(&bytes);
            }
        }
        if !tls_template.is_empty() {
            data_segments.push(WasmDataSeg {
                offset: main_tls_base,
                bytes: tls_template.clone(),
                passive: false,
                relocs: Vec::new(),
            });
        }
        compact_active_data(&mut data_segments);
        let passive_tls_seg = if !tls_template.is_empty() {
            let idx = data_segments.len() as u32;
            data_segments.push(WasmDataSeg {
                offset: 0,
                bytes: tls_template,
                passive: true,
                relocs: Vec::new(),
            });
            Some((idx, data_segments.last().unwrap().bytes.len() as u32))
        } else {
            None
        };
        let init_tls_idx = Some(synthesize_init_tls(
            ctx,
            wasm_funcs,
            passive_tls_seg,
            tls_size,
        ));
        return Ok((data_segments, init_tls_idx));
    }
    for (uid, u) in units.iter().enumerate() {
        ctx.unit_idx = uid;
        ctx.program = u.program;
        ctx.data_base = u.data_base;
        ctx.tls_base = u.tls_base;
        let segs =
            build_data_segments(ctx, uid, u.program, &u.funcs, u.data_base, u.tls_base, true)?;
        data_segments.extend(segs);
    }
    compact_active_data(&mut data_segments);
    Ok((data_segments, None))
}

/// Fresh memory starts at zero. Split after relocation and before assigning
/// the passive TLS segment its index in `memory.init`.
pub(crate) fn compact_active_data(segments: &mut Vec<WasmDataSeg>) {
    // An active segment needs at most 13 bytes of framing for a u32 offset.
    const MIN_GAP: usize = 16;
    if segments.iter().all(|s| s.bytes.len() < MIN_GAP)
        || segments.iter().any(|s| s.passive || !s.relocs.is_empty())
        || segments.windows(2).any(|pair| {
            u64::from(pair[0].offset) + pair[0].bytes.len() as u64 > u64::from(pair[1].offset)
        })
    {
        return;
    }

    // Bound the number of segments even for a repeated sparse record.
    let mut splits = 65_536usize.saturating_sub(segments.len());
    let mut out = Vec::with_capacity(segments.len());
    for mut seg in core::mem::take(segments) {
        let mut start = 0;
        let mut end = 0;
        for (i, &byte) in seg.bytes.iter().enumerate() {
            if byte == 0 {
                continue;
            }
            if i - end >= MIN_GAP && splits != 0 {
                if start < end {
                    out.push(WasmDataSeg {
                        offset: seg.offset + start as u32,
                        bytes: seg.bytes[start..end].to_vec(),
                        passive: false,
                        relocs: Vec::new(),
                    });
                    splits -= 1;
                }
                start = i;
            }
            end = i + 1;
        }
        if seg.bytes.len() - end >= MIN_GAP {
            seg.bytes.truncate(end);
        }
        if !seg.bytes.is_empty() {
            if start != 0 {
                seg.offset += start as u32;
                seg.bytes = seg.bytes[start..].to_vec();
            }
            out.push(seg);
        }
    }
    *segments = out;
}

/// Lower one compiled `Program` for `Target::Wasm32` / `Target::Wasm32Wasi`
/// into a [`WasmBuild`] ready for `object::wasm::write_wasm_module` and `wat::render`.
///
/// When `feature = "linker"` is enabled and emitting a standalone module, any
/// unresolved freestanding compiler-rt helpers (`__divti3`, `__addtf3`,
/// `__extendhfsf2`, etc.) are pulled on demand from the bundled runtime sources.
pub(crate) fn lower_unit(
    #[cfg(feature = "linker")] runtime: &dyn Runtime,
    evaluate: crate::badc_codegen::passes::ipsccp::CtfeEvaluator,
    program: &Program,
    target: Target,
    options: &NativeOptions,
) -> Result<WasmBuild, C5Error> {
    let resolved_imports = ResolvedImports::default();
    let mut sink = Sink::new(options.diag.clone(), program.diag_control.clone());
    let opt = crate::badc_codegen::ssa::pipeline::optimize_unit(
        evaluate,
        program,
        target,
        options,
        &resolved_imports,
        None,
        LowerMode::Full,
        "wasm32",
        &[],
        &mut sink,
    )?;

    let relocatable = options.output_kind == OutputKind::Relocatable && !options.listing;

    #[cfg(feature = "linker")]
    let rt_units: Vec<(Program, Vec<FunctionSsa>)> =
        if options.output_kind != OutputKind::Relocatable {
            pull_compiler_rt(runtime, evaluate, program, &opt.funcs, target, options)?
        } else {
            Vec::new()
        };
    #[cfg(not(feature = "linker"))]
    let rt_units: Vec<(Program, Vec<FunctionSsa>)> = Vec::new();

    // 1. Compute stack-first linear memory layout across unit 0 and pulled RT units.
    let mut rt_funcs: Vec<Vec<FunctionSsa>> = Vec::with_capacity(rt_units.len());
    let mut rt_progs: Vec<Program> = Vec::with_capacity(rt_units.len());
    for (p, funcs) in rt_units {
        rt_progs.push(p);
        rt_funcs.push(funcs);
    }
    let (mut units, mem) = layout_units_memory(
        program,
        opt.funcs,
        &rt_progs,
        rt_funcs,
        relocatable,
        options.wasm_atomics,
    );
    let UnitMemLayout {
        stack_top,
        main_tls_base,
        tls_size,
        tls_align,
        data_end,
        heap_base,
        initial_pages,
    } = mem;

    let mut ctx = ModuleCtx {
        target,
        wasm_tail_call: options.wasm_tail_call,
        wasm_exceptions: options.wasm_exceptions,
        wasm_atomics: options.wasm_atomics,
        relocatable,
        reloc: RelocState::default(),
        unit_idx: 0,
        program,
        types: Vec::new(),
        type_map: BTreeMap::new(),
        imports: Vec::new(),
        func_by_ent_pc: BTreeMap::new(),
        func_abis: BTreeMap::new(),
        func_by_name: BTreeMap::new(),
        import_by_binding: BTreeMap::new(),
        import_by_ent_pc: BTreeMap::new(),
        import_by_name: BTreeMap::new(),
        data_by_name: BTreeMap::new(),
        table_slots: BTreeMap::new(),
        table_elems: Vec::new(),
        has_indirect_call: false,
        data_base: units[0].data_base,
        tls_base: units[0].tls_base,
        uses_longjmp_tag: false,
        longjmp_tag_type: None,
        label_ids: BTreeMap::new(),
    };

    // Index all external data definitions across all units.
    for u in &units {
        for sym in &u.program.symbols {
            if sym.defined_here && !sym.is_extern_decl && sym.class == SymbolClass::Glo as i64 {
                let base = if sym.is_thread_local {
                    u.tls_base
                } else {
                    u.data_base
                };
                ctx.data_by_name
                    .entry(String::from(sym.link_name()))
                    .or_insert(base.wrapping_add(sym.val as u32));
            }
        }
    }

    // 2. Discover and register all referenced external imports FIRST because
    //    Wasm function indices place all imports ahead of defined functions.
    let sym_indices: Vec<UnitSymIndex<'_>> = units
        .iter()
        .map(|u| UnitSymIndex::build(u.program))
        .collect();
    let mut defined_names: BTreeSet<String> = BTreeSet::new();
    let mut defined_pcs: BTreeSet<(usize, usize)> = BTreeSet::new();
    for (uid, u) in units.iter().enumerate() {
        let sidx = &sym_indices[uid];
        for f in &u.funcs {
            defined_pcs.insert((uid, f.ent_pc));
            defined_names.insert(f.name.clone());
            if let Some(sym) = sidx.def_sym(u.program, f.ent_pc) {
                defined_names.insert(String::from(sym.link_name()));
            }
        }
        for alias in &u.program.function_aliases {
            defined_names.insert(alias.name.clone());
        }
    }

    // Precompute block reachability & instruction liveness once per function
    // so both `collect_imports` and `locals::build_layout` reuse it.
    let mut precomputed_live: Vec<Vec<Option<locals::FuncLiveness>>> = units
        .iter()
        .map(|u| {
            u.funcs
                .iter()
                .map(|f| Some(locals::FuncLiveness::compute(f)))
                .collect()
        })
        .collect();

    collect_imports(
        &mut ctx,
        &units,
        &sym_indices,
        &precomputed_live,
        &defined_pcs,
        &defined_names,
        target,
        relocatable,
    )?;

    let mut setjmp_sites_by_fn: BTreeMap<(usize, usize), Vec<SetjmpSite>> = BTreeMap::new();
    if options.wasm_exceptions {
        for (uid, u) in units.iter_mut().enumerate() {
            for (fi, f) in u.funcs.iter_mut().enumerate() {
                let sites = split_setjmp_blocks(f, u.program, &defined_pcs, &defined_names, uid);
                if !sites.is_empty() {
                    precomputed_live[uid][fi] = None;
                    setjmp_sites_by_fn.insert((uid, fi), sites);
                }
            }
        }
    }

    // 3. Assign function indices and compute FuncAbi for every defined function.
    let import_count = ctx.imports.len() as u32;
    let total_funcs: usize = units.iter().map(|u| u.funcs.len()).sum();
    let mut def_abis: Vec<(usize, usize, FuncAbi, u32)> = Vec::with_capacity(total_funcs);
    let mut next_def = 0u32;
    for (uid, u) in units.iter().enumerate() {
        let sidx = &sym_indices[uid];
        for (fi, f) in u.funcs.iter().enumerate() {
            let wasm_idx = import_count + next_def;
            next_def += 1;
            let abi = func_abi(f, target);
            let type_idx = ctx.intern_type(abi.sig.clone());
            ctx.func_by_ent_pc.insert((uid, f.ent_pc), wasm_idx);
            ctx.func_abis.insert((uid, f.ent_pc), abi.clone());
            let link_name = sidx
                .def_sym(u.program, f.ent_pc)
                .map_or(f.name.as_str(), |s| s.link_name());
            ctx.func_by_name
                .entry(String::from(link_name))
                .or_insert_with(|| (wasm_idx, abi.clone()));
            if link_name != f.name {
                ctx.func_by_name
                    .entry(f.name.clone())
                    .or_insert_with(|| (wasm_idx, abi.clone()));
            }
            def_abis.push((uid, fi, abi, type_idx));
        }
        for _ in 0..u.program.function_aliases.len() {
            for alias in &u.program.function_aliases {
                if !ctx.func_by_name.contains_key(&alias.name)
                    && let Some(entry) = ctx.func_by_name.get(&alias.target).cloned()
                {
                    ctx.func_by_name.insert(alias.name.clone(), entry);
                }
            }
        }
    }

    let (seg_infos, reloc_aligns) = if relocatable {
        populate_reloc_state(
            &mut ctx,
            program,
            &units[0].funcs,
            &def_abis,
            &sym_indices[0],
        )
    } else {
        (Vec::new(), (1, 1))
    };

    let vars_by_fn_pc: BTreeMap<u64, Vec<usize>> = if options.debug_info {
        let mut map: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
        for (vi, v) in program.variables.iter().enumerate() {
            map.entry(v.function_bc_pc).or_default().push(vi);
        }
        map
    } else {
        BTreeMap::new()
    };

    #[cfg(feature = "std")]
    let ssa_dump = if options.dump_ssa {
        let mut out = String::new();
        for f in &units[0].funcs {
            out.push_str(&format!(
                "; --- SSA dump (wasm) ent_pc={} ---\n; name={}\n",
                f.ent_pc, f.name
            ));
            out.push_str(&crate::badc_codegen::ssa::dump::dump_ssa(f, None));
        }
        out
    } else {
        String::new()
    };
    #[cfg(not(feature = "std"))]
    let ssa_dump = String::new();

    // 4. Lower every defined function body across all units.
    let mut wasm_funcs: Vec<WasmFunc> = Vec::with_capacity(total_funcs + 1);
    for (uid, fi, abi, type_idx) in &def_abis {
        let u = &units[*uid];
        let f = &u.funcs[*fi];
        ctx.unit_idx = *uid;
        ctx.program = u.program;
        ctx.data_base = u.data_base;
        ctx.tls_base = u.tls_base;

        let setjmp_sites = setjmp_sites_by_fn
            .get(&(*uid, *fi))
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let has_setjmp = !setjmp_sites.is_empty();
        let structured = cfg::structurize(f, has_setjmp);
        let block_to_id = match &structured {
            StructuredCfg::Dispatch { block_to_id, .. } => {
                for r in &f.label_data_relocs {
                    if let Some(&id) = block_to_id.get(&r.block) {
                        ctx.label_ids.insert((*uid, f.ent_pc, r.block), id);
                    }
                }
                Some(block_to_id)
            }
            StructuredCfg::Tree(_) => None,
        };
        let is_dispatch = block_to_id.is_some();
        let callee_variadic = |inst: &Inst| -> bool { is_call_variadic(inst, *uid, &ctx) };
        let layout = locals::build_layout(
            f,
            abi,
            target,
            is_dispatch,
            has_setjmp,
            options.optimize,
            precomputed_live[*uid][*fi].take(),
            &callee_variadic,
        );
        let emit_debug = options.debug_info && *uid == 0;
        let (body, decl_locals, relocs, prologue_end, line_rows) = {
            let mut emitter = FuncEmitter::new(
                &mut ctx,
                f,
                abi,
                &layout,
                block_to_id,
                setjmp_sites,
                emit_debug,
            );
            emitter.emit_function(&structured)?;
            (
                emitter.enc.into_bytes(),
                emitter.decl_locals,
                emitter.relocs,
                emitter.prologue_end,
                emitter.line_rows,
            )
        };
        let func_debug = emit_debug.then(|| {
            collect_func_debug(
                program,
                &sym_indices[0],
                vars_by_fn_pc
                    .get(&(f.ent_pc as u64))
                    .map_or(&[][..], Vec::as_slice),
                f,
                &layout,
                prologue_end,
                line_rows,
            )
        });
        wasm_funcs.push(WasmFunc {
            name: f.name.clone(),
            ent_pc: if *uid == 0 { f.ent_pc } else { usize::MAX },
            type_idx: *type_idx,
            locals: decl_locals,
            body,
            relocs,
            debug: func_debug,
        });
    }

    // 5. Constructors and destructors: record `WASM_INIT_FUNCS` in a `.o`, or
    // synthesize `__wasm_call_ctors`.
    let (ctors_idx, mut init_funcs) = if relocatable {
        let mut inits = Vec::new();
        for f in &program.init_funcs {
            if !f.is_destructor
                && let Some(&wasm_idx) = ctx.func_by_ent_pc.get(&(0, f.ent_pc))
                && let Some(&sym_index) = ctx.reloc.fn_sym_by_wasm_idx.get(&wasm_idx)
            {
                inits.push(WasmInitFunc {
                    priority: f.priority.unwrap_or(65535),
                    sym_index,
                });
            }
        }
        if target.is_wasi() {
            synthesize_wasi_dtor_reg(&mut ctx, program, &mut wasm_funcs, &mut inits);
        }
        (None, inits)
    } else {
        (
            synthesize_ctors(&mut ctx, &units, &mut wasm_funcs),
            Vec::new(),
        )
    };

    // 6. Build active static data and TLS data segments across all units.
    let (data_segments, init_tls_idx) = emit_unit_data_segments(
        &mut ctx,
        program,
        &units,
        &seg_infos,
        reloc_aligns,
        relocatable,
        options.wasm_atomics,
        main_tls_base,
        tls_size,
        &mut wasm_funcs,
    )?;

    if relocatable {
        synthesize_table_addends(&mut ctx, &mut wasm_funcs, &mut init_funcs);
    }

    // 7. Assemble module exports from unit 0.
    ctx.unit_idx = 0;
    ctx.program = program;
    let exports = if relocatable {
        build_reloc_exports(&ctx, program, &sym_indices[0], &wasm_funcs)
    } else {
        build_exports(
            &ctx,
            program,
            &sym_indices[0],
            &wasm_funcs,
            ctors_idx,
            init_tls_idx,
        )
    };

    let debug_unit = options.debug_info.then(|| {
        let files: Vec<String> = (0..program.source_files.len())
            .map(|i| String::from(program.source_file_name(i)))
            .collect();
        WasmUnitDebug {
            name: if program.source_path.is_empty() {
                String::from("<source>")
            } else {
                program.source_path.clone()
            },
            language: if program.dwarf_language != 0 {
                u16::from(program.dwarf_language)
            } else {
                0x000C
            },
            files,
        }
    });

    let tags = ctx.longjmp_tag_type.into_iter().collect();
    let shared_memory = options.wasm_atomics;
    let max_pages = (!relocatable && shared_memory).then(|| initial_pages.max(256));

    Ok(WasmBuild {
        types: ctx.types,
        imports: ctx.imports,
        funcs: wasm_funcs,
        table_elems: ctx.table_elems,
        has_indirect_call: ctx.has_indirect_call,
        exports,
        data_segments,
        stack_top,
        data_end,
        heap_base,
        initial_pages,
        max_pages,
        import_memory: false,
        is_wasm64: target.is_wasm64(),
        shared_memory,
        tls_base: main_tls_base,
        tls_size,
        tls_align,
        tags,
        relocatable,
        reloc_syms: ctx.reloc.syms,
        seg_infos,
        init_funcs,
        global_imports: ctx.reloc.global_imports,
        uses_indirect_table: ctx.reloc.uses_indirect_table,
        debug_unit,
        raw_dwarf: None,
        diagnostics: sink.diagnostics().to_vec(),
        ssa_dump,
    })
}

/// The runtime selects members in link order. The lowering reports
/// the references that each selected member leaves unresolved.
#[cfg(feature = "linker")]
pub(crate) trait Runtime {
    fn select(
        &self,
        target: Target,
        defined: &mut BTreeSet<String>,
        undefined: &mut BTreeSet<String>,
        pull: &mut dyn FnMut(&crate::badc_codegen::program::Member) -> Result<Vec<String>, C5Error>,
    ) -> Result<(), C5Error>;
}

#[cfg(feature = "linker")]
fn collect_unit_undefined(
    program: &Program,
    funcs: &[FunctionSsa],
    defined: &BTreeSet<String>,
) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let sidx = UnitSymIndex::build(program);
    let local_pcs: BTreeSet<usize> = funcs.iter().map(|f| f.ent_pc).collect();
    let extern_pc_names: BTreeMap<usize, &str> = program
        .extern_function_imports
        .iter()
        .map(|(pc, n)| (*pc, n.as_str()))
        .collect();
    let binding_syms: BTreeMap<i64, usize> = program
        .symbols
        .iter()
        .enumerate()
        .filter(|(_, s)| s.class == SymbolClass::Sys as i64)
        .map(|(i, s)| (s.val, i))
        .collect();

    let mut note = |name: &str, sym: Option<&crate::badc_codegen::symbol::Symbol>| {
        if defined.contains(name) {
            return;
        }
        if let Some(s) = sym
            && (s.is_weak || s.wasm_import_module.is_some() || s.wasm_import_name.is_some())
        {
            return;
        }
        out.insert(String::from(name));
    };

    for f in funcs {
        let (live, _) = locals::compute_live_insts(f);
        let ext_call_map: BTreeMap<u32, u32> = f.extern_call_refs.iter().copied().collect();
        let ext_code_map: BTreeMap<u32, u32> = f.extern_imm_code_refs.iter().copied().collect();
        for (vi, inst) in f.insts.iter().enumerate() {
            if !live[vi] {
                continue;
            }
            let v = vi as u32;
            match inst {
                Inst::Call { target_pc, .. } => {
                    if let Some(&si) = ext_call_map.get(&v) {
                        let s = &program.symbols[si as usize];
                        note(s.link_name(), Some(s));
                    } else if !local_pcs.contains(target_pc)
                        && let Some(&name) = extern_pc_names.get(target_pc)
                    {
                        let s = sidx.fun_by_name.get(name).map(|&i| &program.symbols[i]);
                        note(name, s);
                    }
                }
                Inst::CallExt { binding_idx, .. } => {
                    if let Some(&si) = binding_syms.get(binding_idx) {
                        let s = &program.symbols[si];
                        note(s.link_name(), Some(s));
                    }
                }
                Inst::ImmCode(ent_pc) => {
                    if let Some(&si) = ext_code_map.get(&v) {
                        let s = &program.symbols[si as usize];
                        note(s.link_name(), Some(s));
                    } else if !local_pcs.contains(ent_pc)
                        && let Some(&name) = extern_pc_names.get(ent_pc)
                    {
                        let s = sidx.fun_by_name.get(name).map(|&i| &program.symbols[i]);
                        note(name, s);
                    }
                }
                _ => {}
            }
        }
    }
    for r in program.code_relocs.iter().chain(&program.tls_code_relocs) {
        let pc = r.target_ent_pc as usize;
        if !local_pcs.contains(&pc)
            && let Some(&name) = extern_pc_names.get(&pc)
        {
            let s = sidx.fun_by_name.get(name).map(|&i| &program.symbols[i]);
            note(name, s);
        }
    }
    out
}

#[cfg(feature = "linker")]
fn pull_compiler_rt(
    runtime: &dyn Runtime,
    evaluate: crate::badc_codegen::passes::ipsccp::CtfeEvaluator,
    user: &Program,
    user_funcs: &[FunctionSsa],
    target: Target,
    options: &NativeOptions,
) -> Result<Vec<(Program, Vec<FunctionSsa>)>, C5Error> {
    let (strong, weak) = user.external_definitions();
    let mut defined: BTreeSet<String> = strong.into_iter().chain(weak).collect();
    for f in user_funcs {
        defined.insert(f.name.clone());
    }
    let mut undefined = collect_unit_undefined(user, user_funcs, &defined);
    if undefined.is_empty() {
        return Ok(Vec::new());
    }
    // Quick bail-out when no unresolved symbol could belong to freestanding compiler-rt.
    let maybe_rt = undefined
        .iter()
        .any(|n| n.starts_with("__") || n.ends_with('q'));
    if !maybe_rt {
        return Ok(Vec::new());
    }

    let mut result: Vec<(Program, Vec<FunctionSsa>)> = Vec::new();
    let mut rt_opts = options.clone();
    rt_opts.listing = false;
    rt_opts.dump_ssa = false;
    let resolved_imports = ResolvedImports::default();
    runtime.select(target, &mut defined, &mut undefined, &mut |m| {
        let mut rt_sink = Sink::new(Default::default(), m.program.diag_control.clone());
        let opt = crate::badc_codegen::ssa::pipeline::optimize_unit(
            evaluate,
            &m.program,
            target,
            &rt_opts,
            &resolved_imports,
            None,
            LowerMode::Full,
            "wasm32",
            &[],
            &mut rt_sink,
        )?;
        let own: BTreeSet<String> = m.strong.iter().chain(&m.weak).cloned().collect();
        let left = collect_unit_undefined(&m.program, &opt.funcs, &own);
        result.push((m.program.clone(), opt.funcs));
        Ok(left.into_iter().collect())
    })?;
    Ok(result)
}

fn is_call_variadic(inst: &Inst, unit_idx: usize, ctx: &ModuleCtx<'_>) -> bool {
    match inst {
        Inst::Call { target_pc, call } => {
            if let Some(abi) = ctx.func_abis.get(&(unit_idx, *target_pc)) {
                return abi.varargs_wasm_param.is_some();
            }
            call.callee_variadic || call.fixed_args < call.args.len()
        }
        Inst::CallIndirect { call, .. } => call.callee_variadic,
        Inst::CallExt { call, .. } => call.callee_variadic || call.fixed_args < call.args.len(),
        _ => false,
    }
}

fn default_import_module(_target: Target) -> &'static str {
    "env"
}

struct PendingImport {
    sig: WasmFuncType,
    sig_from_call: bool,
    unit_sym: Option<(usize, usize)>,
    bindings: Vec<(usize, i64)>,
    ext_pcs: Vec<(usize, usize)>,
}

fn split_setjmp_blocks(
    func: &mut FunctionSsa,
    program: &Program,
    defined_pcs: &BTreeSet<(usize, usize)>,
    defined_names: &BTreeSet<String>,
    uid: usize,
) -> Vec<SetjmpSite> {
    if func.blocks.is_empty() {
        return Vec::new();
    }
    let ext_call_map: BTreeMap<u32, u32> = func.extern_call_refs.iter().copied().collect();
    let extern_pc_names: BTreeMap<usize, &str> = program
        .extern_function_imports
        .iter()
        .map(|(pc, name)| (*pc, name.as_str()))
        .collect();
    let binding_syms: BTreeMap<i64, usize> = program
        .symbols
        .iter()
        .enumerate()
        .filter(|(_, s)| s.class == SymbolClass::Sys as i64)
        .map(|(i, s)| (s.val, i))
        .collect();

    let is_setjmp_inst = |v: u32, inst: &Inst| -> bool {
        let name: Option<&str> = match inst {
            Inst::Call { target_pc, .. } => {
                if defined_pcs.contains(&(uid, *target_pc)) {
                    None
                } else if let Some(&sym_i) = ext_call_map.get(&v) {
                    Some(program.symbols[sym_i as usize].link_name())
                } else {
                    extern_pc_names.get(target_pc).copied()
                }
            }
            Inst::CallExt { binding_idx, .. } => binding_syms
                .get(binding_idx)
                .map(|&si| program.symbols[si].link_name()),
            _ => None,
        };
        name.is_some_and(|n| {
            !defined_names.contains(n) && classify_sjlj_name(n) == Some(SjLjKind::Setjmp)
        })
    };

    let rpo = crate::badc_codegen::passes::layout::rpo_numbers(func);
    let mut sites = Vec::new();
    let mut next_site_id = 1u32;
    let mut b = 0usize;
    while b < func.blocks.len() {
        if b < rpo.len() && rpo[b] == usize::MAX {
            b += 1;
            continue;
        }
        let range = func.blocks[b].inst_range.clone();
        let found = range
            .clone()
            .find(|&v| is_setjmp_inst(v, &func.insts[v as usize]));
        if let Some(v) = found {
            let old_term = func.blocks[b].terminator;
            let old_term_src = func.blocks[b].term_src;
            let old_start_pc = func.blocks[b].start_pc;
            let old_low_word = func.low_word_tests.get(b).copied().unwrap_or(false);
            let resume_b = func.blocks.len() as crate::badc_codegen::ir::BlockId;

            func.blocks[b].inst_range = range.start..(v + 1);
            func.blocks[b].terminator = crate::badc_codegen::ir::Terminator::Jmp(resume_b);
            func.blocks[b].term_src = func.inst_src.get(v as usize).copied().unwrap_or_default();
            if b < func.low_word_tests.len() {
                func.low_word_tests[b] = false;
            }
            func.blocks.push(crate::badc_codegen::ir::Block {
                start_pc: old_start_pc,
                inst_range: (v + 1)..range.end,
                terminator: old_term,
                term_src: old_term_src,
            });
            if !func.low_word_tests.is_empty() {
                while func.low_word_tests.len() < resume_b as usize {
                    func.low_word_tests.push(false);
                }
                func.low_word_tests.push(old_low_word);
            }
            let old_b = b as crate::badc_codegen::ir::BlockId;
            for inst in func.insts.iter_mut() {
                if let Inst::Phi { incoming, .. } = inst {
                    for (pred, _) in incoming.iter_mut() {
                        if *pred == old_b {
                            *pred = resume_b;
                        }
                    }
                }
            }
            sites.push(SetjmpSite {
                site_id: next_site_id,
                call_val: v,
                resume_block: resume_b,
            });
            next_site_id += 1;
        }
        b += 1;
    }
    sites
}

#[allow(clippy::too_many_arguments)]
fn collect_imports(
    ctx: &mut ModuleCtx<'_>,
    units: &[UnitInput<'_>],
    sym_indices: &[UnitSymIndex<'_>],
    precomputed_live: &[Vec<Option<locals::FuncLiveness>>],
    defined_pcs: &BTreeSet<(usize, usize)>,
    defined_names: &BTreeSet<String>,
    target: Target,
    relocatable: bool,
) -> Result<(), C5Error> {
    let mut wanted_by_name: BTreeMap<String, PendingImport> = BTreeMap::new();
    let wasm_exceptions = ctx.wasm_exceptions;
    let mut sjlj_err: Option<C5Error> = None;

    let mut note_import = |name: &str,
                           sig: WasmFuncType,
                           sig_from_call: bool,
                           unit_sym: Option<(usize, usize)>,
                           binding: Option<(usize, i64)>,
                           ext_pc: Option<(usize, usize)>| {
        if defined_names.contains(name) {
            return;
        }
        if classify_sjlj_name(name).is_some() {
            if !wasm_exceptions {
                sjlj_err.get_or_insert_with(|| {
                    C5Error::hard(
                        Code::UNSUPPORTED,
                        "`setjmp`/`longjmp` on WebAssembly requires `-fwasm-exceptions`",
                    )
                });
            } else if !sig_from_call {
                sjlj_err.get_or_insert_with(|| {
                    C5Error::hard(
                        Code::UNSUPPORTED,
                        "taking the address of `setjmp`/`longjmp` is not supported on WebAssembly",
                    )
                });
            }
            return;
        }
        let entry = wanted_by_name
            .entry(String::from(name))
            .or_insert_with(|| PendingImport {
                sig: sig.clone(),
                sig_from_call,
                unit_sym,
                bindings: Vec::new(),
                ext_pcs: Vec::new(),
            });
        if sig_from_call && !entry.sig_from_call {
            entry.sig = sig;
            entry.sig_from_call = true;
        }
        if entry.unit_sym.is_none() {
            entry.unit_sym = unit_sym;
        }
        if let Some(b) = binding
            && !entry.bindings.contains(&b)
        {
            entry.bindings.push(b);
        }
        if let Some(pc) = ext_pc
            && !entry.ext_pcs.contains(&pc)
        {
            entry.ext_pcs.push(pc);
        }
    };

    for (uid, u) in units.iter().enumerate() {
        let program = u.program;
        let sidx = &sym_indices[uid];
        let extern_pc_names: BTreeMap<usize, &str> = program
            .extern_function_imports
            .iter()
            .map(|(pc, name)| (*pc, name.as_str()))
            .collect();
        let binding_syms: BTreeMap<i64, usize> = program
            .symbols
            .iter()
            .enumerate()
            .filter(|(_, s)| s.class == SymbolClass::Sys as i64)
            .map(|(i, s)| (s.val, i))
            .collect();

        for (fi, f) in u.funcs.iter().enumerate() {
            let live: &[bool] = match precomputed_live[uid][fi].as_ref() {
                Some(fl) => &fl.live,
                None => continue,
            };
            let ext_call_map: BTreeMap<u32, u32> = f.extern_call_refs.iter().copied().collect();
            let ext_code_map: BTreeMap<u32, u32> = f.extern_imm_code_refs.iter().copied().collect();
            for (vi, inst) in f.insts.iter().enumerate() {
                if !live[vi] {
                    continue;
                }
                let v = vi as u32;
                match inst {
                    Inst::Call { target_pc, call } => {
                        if let Some(&sym_i) = ext_call_map.get(&v) {
                            let sym = &program.symbols[sym_i as usize];
                            let variadic = sym.is_variadic() || call.callee_variadic;
                            let sig = call_abi(call, &f.agg_descs, target, variadic).sig;
                            note_import(
                                sym.link_name(),
                                sig,
                                true,
                                Some((uid, sym_i as usize)),
                                None,
                                Some((uid, *target_pc)),
                            );
                        } else if !defined_pcs.contains(&(uid, *target_pc))
                            && let Some(&name) = extern_pc_names.get(target_pc)
                        {
                            let sym_i = sidx.fun_by_name.get(name).copied();
                            let sym_var = sym_i.is_some_and(|i| program.symbols[i].is_variadic());
                            let variadic = sym_var || call.callee_variadic;
                            let sig = call_abi(call, &f.agg_descs, target, variadic).sig;
                            note_import(
                                name,
                                sig,
                                true,
                                sym_i.map(|i| (uid, i)),
                                None,
                                Some((uid, *target_pc)),
                            );
                        }
                    }
                    Inst::CallExt { binding_idx, call } => {
                        if let Some(&sym_i) = binding_syms.get(binding_idx) {
                            let sym = &program.symbols[sym_i];
                            let variadic = sym.is_variadic()
                                || call.callee_variadic
                                || call.fixed_args < call.args.len();
                            let sig = call_abi(call, &f.agg_descs, target, variadic).sig;
                            note_import(
                                sym.link_name(),
                                sig,
                                true,
                                Some((uid, sym_i)),
                                Some((uid, *binding_idx)),
                                None,
                            );
                        }
                    }
                    Inst::ImmCode(ent_pc) => {
                        if let Some(&sym_i) = ext_code_map.get(&v) {
                            let sym = &program.symbols[sym_i as usize];
                            if relocatable || !sym.is_weak {
                                let sig = sym_fallback_sig(sym, target);
                                note_import(
                                    sym.link_name(),
                                    sig,
                                    false,
                                    Some((uid, sym_i as usize)),
                                    None,
                                    Some((uid, *ent_pc)),
                                );
                            }
                        } else if !defined_pcs.contains(&(uid, *ent_pc))
                            && let Some(&name) = extern_pc_names.get(ent_pc)
                        {
                            let sym_i = sidx.fun_by_name.get(name).copied();
                            if relocatable || !sym_i.is_some_and(|i| program.symbols[i].is_weak) {
                                let sig = sym_i
                                    .map(|i| sym_fallback_sig(&program.symbols[i], target))
                                    .unwrap_or(WasmFuncType {
                                        params: Vec::new(),
                                        results: Vec::new(),
                                    });
                                note_import(
                                    name,
                                    sig,
                                    false,
                                    sym_i.map(|i| (uid, i)),
                                    None,
                                    Some((uid, *ent_pc)),
                                );
                            }
                        }
                    }
                    Inst::ImmExtCode(binding_idx) => {
                        if let Some(&sym_i) = binding_syms.get(binding_idx) {
                            let sym = &program.symbols[sym_i];
                            let sig = sym_fallback_sig(sym, target);
                            note_import(
                                sym.link_name(),
                                sig,
                                false,
                                Some((uid, sym_i)),
                                Some((uid, *binding_idx)),
                                None,
                            );
                        }
                    }
                    _ => {}
                }
            }
            for b in f.blocks.iter() {
                if let crate::badc_codegen::ir::Terminator::TailExt(binding_idx) = b.terminator
                    && let Some(&sym_i) = binding_syms.get(&binding_idx)
                {
                    let sym = &program.symbols[sym_i];
                    let sig = sym_fallback_sig(sym, target);
                    note_import(
                        sym.link_name(),
                        sig,
                        true,
                        Some((uid, sym_i)),
                        Some((uid, binding_idx)),
                        None,
                    );
                }
            }
        }

        for r in program.code_relocs.iter().chain(&program.tls_code_relocs) {
            let pc = r.target_ent_pc as usize;
            if let Some(&(_, binding_idx)) = program
                .sys_trampolines
                .iter()
                .find(|t| t.0 == r.target_ent_pc)
            {
                if let Some(&sym_i) = binding_syms.get(&binding_idx) {
                    let sym = &program.symbols[sym_i];
                    let sig = sym_fallback_sig(sym, target);
                    note_import(
                        sym.link_name(),
                        sig,
                        false,
                        Some((uid, sym_i)),
                        Some((uid, binding_idx)),
                        Some((uid, pc)),
                    );
                }
            } else if !defined_pcs.contains(&(uid, pc))
                && let Some(&name) = extern_pc_names.get(&pc)
            {
                let sym_i = sidx.fun_by_name.get(name).copied();
                if relocatable || !sym_i.is_some_and(|i| program.symbols[i].is_weak) {
                    let sig = sym_i
                        .map(|i| sym_fallback_sig(&program.symbols[i], target))
                        .unwrap_or(WasmFuncType {
                            params: Vec::new(),
                            results: Vec::new(),
                        });
                    note_import(
                        name,
                        sig,
                        false,
                        sym_i.map(|i| (uid, i)),
                        None,
                        Some((uid, pc)),
                    );
                }
            }
        }
        if relocatable {
            for r in program
                .extern_data_relocs
                .iter()
                .chain(&program.tls_extern_data_relocs)
            {
                if defined_names.contains(&r.symbol_name) {
                    continue;
                }
                if let Some(&sym_i) = sidx.fun_or_sys_by_name.get(r.symbol_name.as_str()) {
                    let sym = &program.symbols[sym_i];
                    let sig = sym_fallback_sig(sym, target);
                    note_import(&r.symbol_name, sig, false, Some((uid, sym_i)), None, None);
                }
            }
        }
    }

    if ctx.relocatable
        && target.is_wasi()
        && units[0].program.init_funcs.iter().any(|f| f.is_destructor)
    {
        let atexit_sig = WasmFuncType {
            params: vec![ctx.ptr_ty()],
            results: vec![encode::ValType::I32],
        };
        note_import("atexit", atexit_sig, true, None, None, None);
    }

    drop(note_import);
    if let Some(err) = sjlj_err {
        return Err(err);
    }

    let def_mod = default_import_module(target);
    for (name, pending) in wanted_by_name {
        let (owner_prog, sym) = match pending.unit_sym {
            Some((uid, si)) => (units[uid].program, Some(&units[uid].program.symbols[si])),
            None => (units[0].program, None),
        };
        let (module, field, explicit) = resolve_import_names(owner_prog, sym, &name, def_mod);
        let type_idx = ctx.intern_type(pending.sig.clone());
        let wasm_idx = ctx.imports.len() as u32;
        ctx.imports.push(WasmImport {
            module,
            field,
            local_name: name.clone(),
            type_idx,
            explicit,
        });
        ctx.import_by_name
            .insert(name, (wasm_idx, pending.sig.clone()));
        for b in pending.bindings {
            ctx.import_by_binding
                .insert(b, (wasm_idx, pending.sig.clone()));
        }
        for pc in pending.ext_pcs {
            ctx.import_by_ent_pc
                .insert(pc, (wasm_idx, pending.sig.clone()));
        }
    }
    Ok(())
}

fn resolve_import_names(
    program: &Program,
    sym: Option<&crate::badc_codegen::symbol::Symbol>,
    name: &str,
    default_module: &str,
) -> (String, String, bool) {
    if let Some(s) = sym
        && (s.wasm_import_module.is_some() || s.wasm_import_name.is_some())
    {
        let module = s
            .wasm_import_module
            .clone()
            .unwrap_or_else(|| String::from(default_module));
        let field = s
            .wasm_import_name
            .clone()
            .unwrap_or_else(|| String::from(name));
        return (module, field, true);
    }
    for d in &program.dylibs {
        for b in &d.bindings {
            if b.local_name == name {
                let module = if d.path.is_empty() {
                    String::from(default_module)
                } else {
                    d.path.clone()
                };
                return (module, b.real_symbol.clone(), true);
            }
        }
    }
    (String::from(default_module), String::from(name), false)
}

fn sym_fallback_sig(sym: &crate::badc_codegen::symbol::Symbol, target: Target) -> WasmFuncType {
    let mut params = Vec::new();
    let ptr_ty = if target.is_wasm64() {
        ValType::I64
    } else {
        ValType::I32
    };
    let is_f128_ret = crate::badc_codegen::types::is_long_double_ty(sym.type_)
        && target.long_double() == crate::badc_codegen::target::LongDoubleKind::Binary128;
    let is_void_ret = crate::badc_codegen::types::is_void_ty(sym.type_);
    let results = if is_f128_ret {
        params.push(ptr_ty);
        Vec::new()
    } else if is_void_ret {
        Vec::new()
    } else if let Some(ty) = scalar_tag_valtype(sym.type_, target) {
        vec![ty]
    } else {
        params.push(ptr_ty);
        Vec::new()
    };
    for &ty_tag in sym.params() {
        if crate::badc_codegen::types::is_long_double_ty(ty_tag)
            && target.long_double() == crate::badc_codegen::target::LongDoubleKind::Binary128
        {
            params.push(ValType::I64);
            params.push(ValType::I64);
        } else if let Some(ty) = scalar_tag_valtype(ty_tag, target) {
            params.push(ty);
        } else {
            params.push(ptr_ty);
        }
    }
    if sym.is_variadic() {
        params.push(ptr_ty);
    }
    WasmFuncType { params, results }
}

/// Adds each static initializer's offset to the function table index its
/// slot's `TABLE_INDEX_I32` / `TABLE_INDEX_I64` relocation stored. The
/// linking format gives table index relocations no addend, so this init
/// function runs at priority 0, ahead of every constructor.
fn synthesize_table_addends(
    ctx: &mut ModuleCtx<'_>,
    wasm_funcs: &mut Vec<WasmFunc>,
    inits: &mut Vec<WasmInitFunc>,
) {
    let fixups = core::mem::take(&mut ctx.reloc.table_addends);
    if fixups.is_empty() {
        return;
    }
    let is_64 = ctx.is_wasm64();
    let mut enc = WasmEncoder::new();
    let mut relocs = Vec::new();
    for (sym, slot_off, addend) in fixups {
        for _ in 0..2 {
            let (offset, kind) = if is_64 {
                (enc.i64_const_padded10(0), reloc_type::MEMORY_ADDR_SLEB64)
            } else {
                (enc.i32_const_padded5(0), reloc_type::MEMORY_ADDR_SLEB)
            };
            relocs.push(WasmReloc {
                kind,
                offset,
                index: sym,
                addend: slot_off,
            });
        }
        if is_64 {
            enc.i64_load(MemArg::new(3, 0));
            enc.i64_const(addend);
            enc.op(encode::op::I64_ADD);
            enc.i64_store(MemArg::new(3, 0));
        } else {
            enc.i32_load(MemArg::new(2, 0));
            enc.i32_const(addend as i32);
            enc.op(encode::op::I32_ADD);
            enc.i32_store(MemArg::new(2, 0));
        }
    }
    let void_ty = ctx.intern_type(WasmFuncType {
        params: Vec::new(),
        results: Vec::new(),
    });
    let name = String::from("__wasm_apply_table_addends");
    let wasm_idx = (ctx.imports.len() + wasm_funcs.len()) as u32;
    wasm_funcs.push(WasmFunc {
        name: name.clone(),
        ent_pc: usize::MAX,
        type_idx: void_ty,
        locals: Vec::new(),
        body: enc.into_bytes(),
        relocs,
        debug: None,
    });
    let sym_index = ctx.reloc.syms.len() as u32;
    ctx.reloc.syms.push(WasmSym {
        kind: sym_kind::FUNCTION,
        flags: sym_flag::BINDING_LOCAL,
        name,
        elem_index: wasm_idx,
        data_seg: 0,
        data_off: 0,
        data_size: 0,
    });
    inits.push(WasmInitFunc {
        priority: 0,
        sym_index,
    });
}

/// Registers the unit's destructors with `atexit`, in priority order, from
/// an init function, so a WASI module runs them when `exit` does.
fn synthesize_wasi_dtor_reg(
    ctx: &mut ModuleCtx<'_>,
    program: &Program,
    wasm_funcs: &mut Vec<WasmFunc>,
    inits: &mut Vec<WasmInitFunc>,
) {
    let mut dtors: Vec<(u32, usize, u32)> = Vec::new();
    for (ord, f) in program.init_funcs.iter().enumerate() {
        if f.is_destructor
            && let Some(&wasm_idx) = ctx.func_by_ent_pc.get(&(0, f.ent_pc))
            && let Some(&sym_idx) = ctx.reloc.fn_sym_by_wasm_idx.get(&wasm_idx)
        {
            dtors.push((f.priority.unwrap_or(65535), ord, sym_idx));
        }
    }
    if dtors.is_empty() {
        return;
    }
    let Some(&atexit_sym) = ctx.reloc.fn_sym_by_name.get("atexit") else {
        return;
    };
    dtors.sort_by_key(|&(prio, ord, _)| (prio, ord));

    let is_64 = ctx.is_wasm64();
    let mut enc = WasmEncoder::new();
    let mut relocs = Vec::new();
    ctx.reloc.ensure_indirect_table_sym();
    for &(_, _, dtor_sym) in &dtors {
        if is_64 {
            let check_off = enc.i64_const_padded10(0);
            relocs.push(WasmReloc {
                kind: reloc_type::TABLE_INDEX_SLEB64,
                offset: check_off,
                index: atexit_sym,
                addend: 0,
            });
            enc.i64_const(0);
            enc.op(encode::op::I64_NE);
            enc.if_(encode::BlockType::Empty);
            let arg_off = enc.i64_const_padded10(0);
            relocs.push(WasmReloc {
                kind: reloc_type::TABLE_INDEX_SLEB64,
                offset: arg_off,
                index: dtor_sym,
                addend: 0,
            });
        } else {
            let check_off = enc.i32_const_padded5(0);
            relocs.push(WasmReloc {
                kind: reloc_type::TABLE_INDEX_SLEB,
                offset: check_off,
                index: atexit_sym,
                addend: 0,
            });
            enc.if_(encode::BlockType::Empty);
            let arg_off = enc.i32_const_padded5(0);
            relocs.push(WasmReloc {
                kind: reloc_type::TABLE_INDEX_SLEB,
                offset: arg_off,
                index: dtor_sym,
                addend: 0,
            });
        }
        let call_off = enc.call_padded5(0);
        relocs.push(WasmReloc {
            kind: reloc_type::FUNCTION_INDEX_LEB,
            offset: call_off,
            index: atexit_sym,
            addend: 0,
        });
        enc.drop_();
        enc.end();
    }

    let void_ty = ctx.intern_type(WasmFuncType {
        params: Vec::new(),
        results: Vec::new(),
    });
    let wasm_idx = (ctx.imports.len() + wasm_funcs.len()) as u32;
    wasm_funcs.push(WasmFunc {
        name: String::from("__wasm_register_dtors"),
        ent_pc: usize::MAX,
        type_idx: void_ty,
        locals: Vec::new(),
        body: enc.into_bytes(),
        relocs,
        debug: None,
    });
    let sym_index = ctx.reloc.syms.len() as u32;
    ctx.reloc.syms.push(WasmSym {
        kind: sym_kind::FUNCTION,
        flags: sym_flag::BINDING_LOCAL,
        name: String::from("__wasm_register_dtors"),
        elem_index: wasm_idx,
        data_seg: 0,
        data_off: 0,
        data_size: 0,
    });
    inits.push(WasmInitFunc {
        priority: 0,
        sym_index,
    });
}

fn synthesize_ctors(
    ctx: &mut ModuleCtx<'_>,
    units: &[UnitInput<'_>],
    wasm_funcs: &mut Vec<WasmFunc>,
) -> Option<u32> {
    let mut ctors: Vec<(Option<u32>, usize, usize)> = Vec::new();
    for (uid, u) in units.iter().enumerate() {
        for f in &u.program.init_funcs {
            if !f.is_destructor {
                ctors.push((f.priority, uid, f.ent_pc));
            }
        }
    }
    if ctors.is_empty() {
        return None;
    }
    ctors.sort_by_key(|&(p, _, _)| (p.is_none(), p.unwrap_or(0)));
    let mut enc = WasmEncoder::new();
    for &(_, uid, pc) in &ctors {
        if let Some(&wasm_idx) = ctx.func_by_ent_pc.get(&(uid, pc)) {
            enc.call(wasm_idx);
            if let Some(abi) = ctx.func_abis.get(&(uid, pc)) {
                for _ in &abi.sig.results {
                    enc.drop_();
                }
            }
        }
    }
    let type_idx = ctx.intern_type(WasmFuncType {
        params: Vec::new(),
        results: Vec::new(),
    });
    let func_idx = (ctx.imports.len() + wasm_funcs.len()) as u32;
    wasm_funcs.push(WasmFunc {
        name: String::from("__wasm_call_ctors"),
        ent_pc: usize::MAX,
        type_idx,
        locals: Vec::new(),
        body: enc.into_bytes(),
        relocs: Vec::new(),
        debug: None,
    });
    Some(func_idx)
}

fn collect_func_debug(
    program: &Program,
    sidx: &UnitSymIndex<'_>,
    var_indices: &[usize],
    func: &FunctionSsa,
    layout: &locals::LocalLayout,
    prologue_end: u32,
    lines: Vec<WasmLineRow>,
) -> WasmFuncDebug {
    let sym = sidx.def_sym(program, func.ent_pc);
    let is_external = sym.is_none_or(|s| s.linkage != Linkage::Internal);
    let ret_ty_tag = sym.map_or(crate::badc_codegen::types::void_ty(), |s| s.type_);
    let (decl_file, decl_line) = lines.first().map_or((0, 0), |r| (r.file, r.line));

    let mut vars = Vec::with_capacity(var_indices.len());
    for &vi in var_indices {
        let v = &program.variables[vi];
        let loc = if let Some((idx, _)) = layout.promoted_param(v.fp_slot) {
            WasmVarLoc::Local(idx)
        } else if let (Some(fp_local), Some(offset)) =
            (layout.fp_local, layout.slot_fp_offset(func, v.fp_slot))
        {
            WasmVarLoc::FrameOffset { fp_local, offset }
        } else {
            continue;
        };
        vars.push(WasmDebugVar {
            name: v.name.clone(),
            is_param: v.is_parameter,
            file: v.decl_file as u16,
            line: v.decl_line,
            ty_tag: v.type_tag,
            loc,
        });
    }

    WasmFuncDebug {
        decl_file,
        decl_line,
        ret_ty_tag,
        is_external,
        prologue_end,
        lines,
        vars,
    }
}

fn build_data_segments(
    ctx: &mut ModuleCtx<'_>,
    unit_idx: usize,
    program: &Program,
    funcs: &[FunctionSsa],
    data_base: u32,
    tls_base: u32,
    include_tls: bool,
) -> Result<Vec<WasmDataSeg>, C5Error> {
    let mut segs = Vec::new();
    if !program.data.is_empty() {
        let mut bytes = program.data.clone();
        patch_relocs(
            ctx,
            unit_idx,
            program,
            &mut bytes,
            &program.data_relocs,
            &program.code_relocs,
            &program.extern_data_relocs,
            data_base,
            tls_base,
        )?;
        for f in funcs {
            for r in &f.label_data_relocs {
                let id = ctx
                    .label_ids
                    .get(&(unit_idx, f.ent_pc, r.block))
                    .copied()
                    .unwrap_or(0);
                let at = r.data_offset as usize;
                if ctx.is_wasm64() {
                    bytes[at..at + 8].copy_from_slice(&u64::from(id as u32).to_le_bytes());
                } else {
                    bytes[at..at + 4].copy_from_slice(&(id as u32).to_le_bytes());
                }
            }
        }
        segs.push(WasmDataSeg {
            offset: data_base,
            bytes,
            passive: false,
            relocs: Vec::new(),
        });
    }
    if include_tls && !program.tls_data.is_empty() {
        let mut bytes = program.tls_data.clone();
        patch_relocs(
            ctx,
            unit_idx,
            program,
            &mut bytes,
            &program.tls_data_relocs,
            &program.tls_code_relocs,
            &program.tls_extern_data_relocs,
            data_base,
            tls_base,
        )?;
        segs.push(WasmDataSeg {
            offset: tls_base,
            bytes,
            passive: false,
            relocs: Vec::new(),
        });
    }
    Ok(segs)
}

/// Encode the instruction stream for `__wasm_init_tls(ptr: ptr_ty)`.
#[cfg_attr(not(feature = "linker"), allow(dead_code))]
pub(crate) fn encode_init_tls_body(
    is_wasm64: bool,
    passive_tls_seg: Option<(u32, u32)>,
    tls_size: u32,
) -> Vec<u8> {
    let mut enc = WasmEncoder::new();
    enc.local_get(0);
    enc.global_set(GLOBAL_TLS_BASE);
    let init_len = if let Some((seg_idx, len)) = passive_tls_seg {
        enc.local_get(0);
        enc.i32_const(0);
        enc.i32_const(len as i32);
        enc.memory_init(seg_idx);
        len
    } else {
        0
    };
    if tls_size > init_len {
        enc.local_get(0);
        if init_len > 0 {
            if is_wasm64 {
                enc.i64_const(i64::from(init_len));
                enc.op(encode::op::I64_ADD);
            } else {
                enc.i32_const(init_len as i32);
                enc.op(encode::op::I32_ADD);
            }
        }
        enc.i32_const(0);
        if is_wasm64 {
            enc.i64_const(i64::from(tls_size - init_len));
        } else {
            enc.i32_const((tls_size - init_len) as i32);
        }
        enc.memory_fill();
    }
    enc.into_bytes()
}

fn synthesize_init_tls(
    ctx: &mut ModuleCtx<'_>,
    wasm_funcs: &mut Vec<WasmFunc>,
    passive_tls_seg: Option<(u32, u32)>,
    tls_size: u32,
) -> u32 {
    let ptr_ty = ctx.ptr_ty();
    let type_idx = ctx.intern_type(WasmFuncType {
        params: vec![ptr_ty],
        results: Vec::new(),
    });
    let body = encode_init_tls_body(ctx.is_wasm64(), passive_tls_seg, tls_size);
    let wasm_idx = (ctx.imports.len() + wasm_funcs.len()) as u32;
    wasm_funcs.push(WasmFunc {
        name: String::from("__wasm_init_tls"),
        ent_pc: usize::MAX,
        type_idx,
        locals: Vec::new(),
        body,
        relocs: Vec::new(),
        debug: None,
    });
    wasm_idx
}

#[allow(clippy::too_many_arguments)]
fn patch_relocs(
    ctx: &mut ModuleCtx<'_>,
    unit_idx: usize,
    program: &Program,
    bytes: &mut [u8],
    data_relocs: &[crate::badc_codegen::program::DataReloc],
    code_relocs: &[crate::badc_codegen::program::CodeReloc],
    extern_data_relocs: &[crate::badc_codegen::program::ExternDataReloc],
    data_base: u32,
    tls_base: u32,
) -> Result<(), C5Error> {
    let is_64 = ctx.is_wasm64();
    let write_ptr = |buf: &mut [u8], at: usize, val: u64| {
        if is_64 {
            buf[at..at + 8].copy_from_slice(&val.to_le_bytes());
        } else {
            buf[at..at + 4].copy_from_slice(&(val as u32).to_le_bytes());
        }
    };
    for r in data_relocs {
        let at = r.data_offset as usize;
        let val = u64::from(data_base).wrapping_add(r.target_offset);
        write_ptr(bytes, at, val);
    }
    for r in code_relocs {
        let at = r.data_offset as usize;
        let wasm_idx = if let Some(&(_, bi)) = program
            .sys_trampolines
            .iter()
            .find(|t| t.0 == r.target_ent_pc)
        {
            ctx.import_by_binding.get(&(unit_idx, bi)).map(|&(i, _)| i)
        } else {
            ctx.resolve_code_pc(r.target_ent_pc as usize)
        };
        let slot = match wasm_idx {
            Some(idx) => ctx.table_slot_for(idx),
            None => 0,
        };
        let val = u64::from(slot).wrapping_add_signed(r.addend);
        write_ptr(bytes, at, val);
    }
    for r in extern_data_relocs {
        let at = r.data_offset as usize;
        let addr = resolve_named_data_or_code(ctx, program, &r.symbol_name, data_base, tls_base)?;
        let val = u64::from(addr).wrapping_add_signed(r.addend);
        write_ptr(bytes, at, val);
    }
    Ok(())
}

fn resolve_named_data_or_code(
    ctx: &mut ModuleCtx<'_>,
    program: &Program,
    name: &str,
    data_base: u32,
    tls_base: u32,
) -> Result<u32, C5Error> {
    if let Some(def) = program.symbols.iter().find(|s| {
        s.defined_here
            && !s.is_extern_decl
            && s.class == SymbolClass::Glo as i64
            && s.link_name() == name
    }) {
        let base = if def.is_thread_local {
            tls_base
        } else {
            data_base
        };
        return Ok(base.wrapping_add(def.val as u32));
    }
    if let Some(&addr) = ctx.data_by_name.get(name) {
        return Ok(addr);
    }
    if let Some(&(idx, _)) = ctx.func_by_name.get(name) {
        return Ok(ctx.table_slot_for(idx));
    }
    if let Some(&(idx, _)) = ctx.import_by_name.get(name) {
        return Ok(ctx.table_slot_for(idx));
    }
    if program.weak_link_names().contains(name) {
        return Ok(0);
    }
    Err(C5Error::hard(
        Code::UNDEFINED_SYMBOL,
        format!("undefined reference to `{name}`"),
    ))
}

fn build_exports(
    ctx: &ModuleCtx<'_>,
    program: &Program,
    sidx: &UnitSymIndex<'_>,
    wasm_funcs: &[WasmFunc],
    ctors_idx: Option<u32>,
    init_tls_idx: Option<u32>,
) -> Vec<WasmExport> {
    let mut exports = vec![
        WasmExport {
            name: String::from("memory"),
            kind: desc::MEMORY,
            index: 0,
        },
        WasmExport {
            name: String::from("__data_end"),
            kind: desc::GLOBAL,
            index: 1,
        },
        WasmExport {
            name: String::from("__heap_base"),
            kind: desc::GLOBAL,
            index: 2,
        },
    ];
    if ctx.wasm_atomics {
        exports.push(WasmExport {
            name: String::from("__tls_base"),
            kind: desc::GLOBAL,
            index: GLOBAL_TLS_BASE,
        });
        exports.push(WasmExport {
            name: String::from("__tls_size"),
            kind: desc::GLOBAL,
            index: GLOBAL_TLS_SIZE,
        });
        exports.push(WasmExport {
            name: String::from("__tls_align"),
            kind: desc::GLOBAL,
            index: GLOBAL_TLS_ALIGN,
        });
    }
    let mut exported_names: BTreeSet<String> = exports.iter().map(|e| e.name.clone()).collect();
    let import_count = ctx.imports.len() as u32;

    let mut push_fn_export = |name: String, idx: u32| {
        if exported_names.insert(name.clone()) {
            exports.push(WasmExport {
                name,
                kind: desc::FUNC,
                index: idx,
            });
        }
    };

    if let Some(idx) = ctors_idx {
        push_fn_export(String::from("__wasm_call_ctors"), idx);
    }
    if let Some(idx) = init_tls_idx {
        push_fn_export(String::from("__wasm_init_tls"), idx);
    }

    for (i, wf) in wasm_funcs.iter().enumerate() {
        if wf.ent_pc == usize::MAX {
            continue;
        }
        let idx = import_count + i as u32;
        if let Some(sym) = sidx.def_sym(program, wf.ent_pc)
            && let Some(ref exp_name) = sym.wasm_export_name
        {
            push_fn_export(exp_name.clone(), idx);
        }
        if wf.name == "main" {
            push_fn_export(String::from("main"), idx);
        }
    }
    for exp in &program.exports {
        if let Some(&idx) = ctx.func_by_ent_pc.get(&(0, exp.ent_pc)) {
            push_fn_export(exp.name.clone(), idx);
        }
    }
    exports
}

fn effective_program_aligns(program: &Program) -> (u32, u32) {
    let mut d_align = (program.data_align.max(1) as u32).next_power_of_two();
    let mut t_align = (program.tls_align.max(1) as u32).next_power_of_two();
    for sym in &program.symbols {
        if sym.defined_here
            && !sym.is_extern_decl
            && sym.class == SymbolClass::Glo as i64
            && sym.data_align > 1
        {
            let a = (sym.data_align as u32).next_power_of_two();
            if sym.is_thread_local {
                t_align = t_align.max(a);
            } else {
                d_align = d_align.max(a);
            }
        }
    }
    for &(_, a) in &program.data_align_marks {
        if a > 1 {
            d_align = d_align.max((a as u32).next_power_of_two());
        }
    }
    (d_align.min(65536), t_align.min(65536))
}

fn populate_reloc_state(
    ctx: &mut ModuleCtx<'_>,
    program: &Program,
    funcs: &[FunctionSsa],
    def_abis: &[(usize, usize, FuncAbi, u32)],
    sidx: &UnitSymIndex<'_>,
) -> (Vec<WasmSegInfo>, (u32, u32)) {
    let mut seg_infos = Vec::new();
    let (data_align, tls_align) = effective_program_aligns(program);
    let data_align_log2 = data_align.trailing_zeros();
    let tls_align_log2 = tls_align.trailing_zeros();
    let bss_pad = if data_align > 1 {
        (program.data.len() as u32) % data_align
    } else {
        0
    };
    let tbss_pad = if tls_align > 1 {
        (program.tls_data.len() as u32) % tls_align
    } else {
        0
    };

    ctx.reloc.data_init_len = program.data.len() as u32;
    ctx.reloc.tls_init_len = program.tls_data.len() as u32;

    let mut seg_data = None;
    let mut seg_bss = None;
    let mut seg_tdata = None;
    let mut seg_tbss = None;

    if !program.data.is_empty() {
        let seg_idx = seg_infos.len() as u32;
        seg_data = Some(seg_idx);
        seg_infos.push(WasmSegInfo {
            name: String::from(".data"),
            align_log2: data_align_log2,
            flags: 0,
        });
        let id = ctx.reloc.syms.len() as u32;
        ctx.reloc.syms.push(WasmSym {
            kind: sym_kind::DATA,
            flags: sym_flag::BINDING_LOCAL,
            name: String::from(".Ldata_base"),
            elem_index: 0,
            data_seg: seg_idx,
            data_off: 0,
            data_size: program.data.len() as u32,
        });
        ctx.reloc.sym_data_base = Some(id);
    }
    if program.zero_fill_len > 0 {
        let seg_idx = seg_infos.len() as u32;
        seg_bss = Some(seg_idx);
        seg_infos.push(WasmSegInfo {
            name: String::from(".bss"),
            align_log2: data_align_log2,
            flags: 0,
        });
        let id = ctx.reloc.syms.len() as u32;
        ctx.reloc.syms.push(WasmSym {
            kind: sym_kind::DATA,
            flags: sym_flag::BINDING_LOCAL,
            name: String::from(".Lbss_base"),
            elem_index: 0,
            data_seg: seg_idx,
            data_off: bss_pad,
            data_size: program.zero_fill_len as u32,
        });
        ctx.reloc.sym_bss_base = Some(id);
    }
    if !program.tls_data.is_empty() {
        let seg_idx = seg_infos.len() as u32;
        seg_tdata = Some(seg_idx);
        seg_infos.push(WasmSegInfo {
            name: String::from(".tdata"),
            align_log2: tls_align_log2,
            flags: seg_flag::TLS,
        });
        let id = ctx.reloc.syms.len() as u32;
        ctx.reloc.syms.push(WasmSym {
            kind: sym_kind::DATA,
            flags: sym_flag::BINDING_LOCAL | sym_flag::TLS,
            name: String::from(".Ltdata_base"),
            elem_index: 0,
            data_seg: seg_idx,
            data_off: 0,
            data_size: program.tls_data.len() as u32,
        });
        ctx.reloc.sym_tdata_base = Some(id);
    }
    if program.tls_zero_fill_len > 0 {
        let seg_idx = seg_infos.len() as u32;
        seg_tbss = Some(seg_idx);
        seg_infos.push(WasmSegInfo {
            name: String::from(".tbss"),
            align_log2: tls_align_log2,
            flags: seg_flag::TLS,
        });
        let id = ctx.reloc.syms.len() as u32;
        ctx.reloc.syms.push(WasmSym {
            kind: sym_kind::DATA,
            flags: sym_flag::BINDING_LOCAL | sym_flag::TLS,
            name: String::from(".Ltbss_base"),
            elem_index: 0,
            data_seg: seg_idx,
            data_off: tbss_pad,
            data_size: program.tls_zero_fill_len as u32,
        });
        ctx.reloc.sym_tbss_base = Some(id);
    }

    let is_hidden = |name: &str, sym: Option<&crate::badc_codegen::symbol::Symbol>| -> bool {
        if let Some((_, vis)) = program.asm_visibility.iter().rev().find(|(n, _)| n == name) {
            return vis.is_local_to_component();
        }
        sym.and_then(|s| s.visibility)
            .is_some_and(|v| v.is_local_to_component())
    };
    let is_weak = |name: &str, sym: Option<&crate::badc_codegen::symbol::Symbol>| -> bool {
        sym.is_some_and(|s| s.is_weak) || program.asm_weak_names.iter().any(|n| n == name)
    };

    // Imported function symbols (`0..imports.len()`).
    let has_destructor = program.init_funcs.iter().any(|f| f.is_destructor);
    for (i, imp) in ctx.imports.iter().enumerate() {
        let wasm_idx = i as u32;
        let sym = sidx
            .fun_or_sys_by_name
            .get(imp.local_name.as_str())
            .map(|&si| &program.symbols[si]);
        let mut flags = sym_flag::UNDEFINED;
        if imp.explicit {
            flags |= sym_flag::EXPLICIT_NAME;
        }
        let synth_weak_atexit = imp.local_name == "atexit" && sym.is_none() && has_destructor;
        if is_weak(&imp.local_name, sym) || synth_weak_atexit {
            flags |= sym_flag::BINDING_WEAK;
        }
        if is_hidden(&imp.local_name, sym) {
            flags |= sym_flag::VISIBILITY_HIDDEN;
        }
        let sym_id = ctx.reloc.syms.len() as u32;
        ctx.reloc.syms.push(WasmSym {
            kind: sym_kind::FUNCTION,
            flags,
            name: imp.local_name.clone(),
            elem_index: wasm_idx,
            data_seg: 0,
            data_off: 0,
            data_size: 0,
        });
        ctx.reloc.fn_sym_by_wasm_idx.insert(wasm_idx, sym_id);
        ctx.reloc
            .fn_sym_by_name
            .insert(imp.local_name.clone(), sym_id);
    }

    // Defined function symbols (`imports.len()..`).
    let import_count = ctx.imports.len() as u32;
    for (def_i, &(_, fi, _, _)) in def_abis.iter().enumerate() {
        let f = &funcs[fi];
        let wasm_idx = import_count + def_i as u32;
        let sym = sidx.def_sym(program, f.ent_pc);
        let link_name = sym.map(|s| s.link_name()).unwrap_or(f.name.as_str());
        let is_local =
            sym.is_some_and(|s| s.linkage == Linkage::Internal || s.is_inline_definition);
        let mut flags = 0u32;
        if is_local {
            flags |= sym_flag::BINDING_LOCAL;
        } else {
            if is_weak(link_name, sym) {
                flags |= sym_flag::BINDING_WEAK;
            }
            if is_hidden(link_name, sym) {
                flags |= sym_flag::VISIBILITY_HIDDEN;
            }
        }
        let has_export = sym.is_some_and(|s| s.wasm_export_name.is_some())
            || program.exports.iter().any(|e| e.ent_pc == f.ent_pc);
        if has_export {
            flags |= sym_flag::EXPORTED | sym_flag::NO_STRIP;
        }
        if sym.is_some_and(|s| s.is_used) {
            flags |= sym_flag::NO_STRIP;
        }
        let sym_id = ctx.reloc.syms.len() as u32;
        ctx.reloc.syms.push(WasmSym {
            kind: sym_kind::FUNCTION,
            flags,
            name: String::from(link_name),
            elem_index: wasm_idx,
            data_seg: 0,
            data_off: 0,
            data_size: 0,
        });
        ctx.reloc.fn_sym_by_wasm_idx.insert(wasm_idx, sym_id);
        if !is_local {
            ctx.reloc
                .fn_sym_by_name
                .entry(String::from(link_name))
                .or_insert(sym_id);
        }
    }

    // Function aliases (`__attribute__((alias("target")))`).
    for alias in &program.function_aliases {
        if let Some(&(target_wasm_idx, _)) = ctx.func_by_name.get(&alias.target) {
            let sym = sidx
                .fun_by_name
                .get(alias.name.as_str())
                .map(|&si| &program.symbols[si]);
            let mut flags = match alias.bind {
                AliasBind::Local => sym_flag::BINDING_LOCAL,
                AliasBind::Weak => sym_flag::BINDING_WEAK,
                AliasBind::Global | AliasBind::Assigned => 0,
            };
            if (flags & sym_flag::BINDING_LOCAL) == 0 && is_hidden(&alias.name, sym) {
                flags |= sym_flag::VISIBILITY_HIDDEN;
            }
            let sym_id = ctx.reloc.syms.len() as u32;
            ctx.reloc.syms.push(WasmSym {
                kind: sym_kind::FUNCTION,
                flags,
                name: alias.name.clone(),
                elem_index: target_wasm_idx,
                data_seg: 0,
                data_off: 0,
                data_size: 0,
            });
            ctx.reloc.fn_sym_by_name.insert(alias.name.clone(), sym_id);
        }
    }

    // Defined data symbols (`.data`, `.bss`, `.tdata`, `.tbss`).
    let mut seen_local_data: BTreeSet<(String, u32, u32)> = BTreeSet::new();
    for sym in &program.symbols {
        if !sym.defined_here
            || sym.is_extern_decl
            || (sym.artificial && sym.linkage == Linkage::Internal)
            || sym.class != SymbolClass::Glo as i64
        {
            continue;
        }
        let link_name = sym.link_name();
        let off = sym.val as u32;
        let (seg_idx, seg_off) = if sym.is_thread_local {
            if off < ctx.reloc.tls_init_len || seg_tbss.is_none() {
                let Some(s) = seg_tdata else { continue };
                (s, off)
            } else {
                let Some(s) = seg_tbss else { continue };
                (s, tbss_pad + (off - ctx.reloc.tls_init_len))
            }
        } else if off < ctx.reloc.data_init_len || seg_bss.is_none() {
            let Some(s) = seg_data else { continue };
            (s, off)
        } else {
            let Some(s) = seg_bss else { continue };
            (s, bss_pad + (off - ctx.reloc.data_init_len))
        };
        let is_local = sym.linkage == Linkage::Internal || sym.owner_ent_pc.is_some();
        if !is_local && ctx.reloc.data_sym_by_name.contains_key(link_name) {
            continue;
        }
        if is_local && !seen_local_data.insert((String::from(link_name), seg_idx, seg_off)) {
            continue;
        }
        let mut flags = 0u32;
        if is_local {
            flags |= sym_flag::BINDING_LOCAL;
        } else {
            if is_weak(link_name, Some(sym)) {
                flags |= sym_flag::BINDING_WEAK;
            }
            if is_hidden(link_name, Some(sym)) {
                flags |= sym_flag::VISIBILITY_HIDDEN;
            }
        }
        if sym.is_thread_local {
            flags |= sym_flag::TLS;
        }
        if sym.is_used {
            flags |= sym_flag::NO_STRIP;
        }
        if program.exported_objects.iter().any(|n| n == link_name) {
            flags |= sym_flag::EXPORTED | sym_flag::NO_STRIP;
        }
        let data_size = if sym.data_byte_size > 0 {
            (sym.data_byte_size + sym.fam_init_bytes) as u32
        } else {
            0
        };
        let sym_id = ctx.reloc.syms.len() as u32;
        ctx.reloc.syms.push(WasmSym {
            kind: sym_kind::DATA,
            flags,
            name: String::from(link_name),
            elem_index: 0,
            data_seg: seg_idx,
            data_off: seg_off,
            data_size,
        });
        if !is_local {
            ctx.reloc
                .data_sym_by_name
                .insert(String::from(link_name), sym_id);
        }
    }

    (seg_infos, (data_align, tls_align))
}

fn build_reloc_data_segments(
    ctx: &mut ModuleCtx<'_>,
    program: &Program,
    funcs: &[FunctionSsa],
    seg_infos: &[WasmSegInfo],
    (data_align, tls_align): (u32, u32),
) -> Result<Vec<WasmDataSeg>, C5Error> {
    let mut segs = Vec::with_capacity(seg_infos.len());
    let mut cum_off = 0u32;
    let mut seg_i = 0usize;

    let mut next_offset = |len: u32, seg_idx: usize| -> u32 {
        let align = 1u32 << seg_infos[seg_idx].align_log2.min(16);
        let off = cum_off.next_multiple_of(align);
        cum_off = off + len;
        off
    };

    if !program.data.is_empty() {
        let mut bytes = program.data.clone();
        let relocs = collect_reloc_data_entries(
            ctx,
            program,
            &mut bytes,
            &program.data_relocs,
            &program.code_relocs,
            &program.extern_data_relocs,
            false,
        )?;
        for f in funcs {
            for r in &f.label_data_relocs {
                let id = ctx
                    .label_ids
                    .get(&(0, f.ent_pc, r.block))
                    .copied()
                    .unwrap_or(0);
                let at = r.data_offset as usize;
                if ctx.is_wasm64() {
                    bytes[at..at + 8].copy_from_slice(&u64::from(id as u32).to_le_bytes());
                } else {
                    bytes[at..at + 4].copy_from_slice(&(id as u32).to_le_bytes());
                }
            }
        }
        let off = next_offset(bytes.len() as u32, seg_i);
        seg_i += 1;
        segs.push(WasmDataSeg {
            offset: off,
            bytes,
            passive: false,
            relocs,
        });
    }
    let bss_pad = if data_align > 1 {
        (program.data.len() as u32) % data_align
    } else {
        0
    };
    let tbss_pad = if tls_align > 1 {
        (program.tls_data.len() as u32) % tls_align
    } else {
        0
    };
    if program.zero_fill_len > 0 {
        let len = bss_pad as usize + program.zero_fill_len;
        let off = next_offset(len as u32, seg_i);
        seg_i += 1;
        segs.push(WasmDataSeg {
            offset: off,
            bytes: vec![0u8; len],
            passive: false,
            relocs: Vec::new(),
        });
    }
    if !program.tls_data.is_empty() {
        let mut bytes = program.tls_data.clone();
        let relocs = collect_reloc_data_entries(
            ctx,
            program,
            &mut bytes,
            &program.tls_data_relocs,
            &program.tls_code_relocs,
            &program.tls_extern_data_relocs,
            true,
        )?;
        let off = next_offset(bytes.len() as u32, seg_i);
        seg_i += 1;
        segs.push(WasmDataSeg {
            offset: off,
            bytes,
            passive: false,
            relocs,
        });
    }
    if program.tls_zero_fill_len > 0 {
        let len = tbss_pad as usize + program.tls_zero_fill_len;
        let off = next_offset(len as u32, seg_i);
        let _ = seg_i;
        segs.push(WasmDataSeg {
            offset: off,
            bytes: vec![0u8; len],
            passive: false,
            relocs: Vec::new(),
        });
    }
    Ok(segs)
}

fn collect_reloc_data_entries(
    ctx: &mut ModuleCtx<'_>,
    program: &Program,
    bytes: &mut [u8],
    data_relocs: &[crate::badc_codegen::program::DataReloc],
    code_relocs: &[crate::badc_codegen::program::CodeReloc],
    extern_data_relocs: &[crate::badc_codegen::program::ExternDataReloc],
    is_tls: bool,
) -> Result<Vec<WasmReloc>, C5Error> {
    let is_64 = ctx.is_wasm64();
    let ptr_width = if is_64 { 8 } else { 4 };
    let (mem_kind, table_kind) = if is_64 {
        (reloc_type::MEMORY_ADDR_I64, reloc_type::TABLE_INDEX_I64)
    } else {
        (reloc_type::MEMORY_ADDR_I32, reloc_type::TABLE_INDEX_I32)
    };
    let mut out = Vec::new();
    for r in data_relocs {
        let at = r.data_offset as usize;
        bytes[at..at + ptr_width].fill(0);
        let weak_sym = r.target_sym.and_then(|si| {
            let sym = program.symbols.get(si as usize)?;
            if sym.is_weak && sym.linkage != Linkage::Internal {
                ctx.reloc.data_sym_by_name.get(sym.link_name()).copied()
            } else {
                None
            }
        });
        if let Some(sym_idx) = weak_sym {
            let addend = (r.target_offset as i64 - r.target_anchor as i64) as i32;
            out.push(WasmReloc {
                kind: mem_kind,
                offset: at as u32,
                index: sym_idx,
                addend,
            });
        } else if let Some((sym_idx, addend)) = ctx.reloc.local_data_target_anchored(
            r.target_anchor as u32,
            r.target_offset as i64,
            false,
        ) {
            out.push(WasmReloc {
                kind: mem_kind,
                offset: at as u32,
                index: sym_idx,
                addend,
            });
        }
    }
    for r in code_relocs {
        let at = r.data_offset as usize;
        bytes[at..at + ptr_width].fill(0);
        let wasm_idx = if let Some(&(_, bi)) = program
            .sys_trampolines
            .iter()
            .find(|t| t.0 == r.target_ent_pc)
        {
            ctx.import_by_binding.get(&(0, bi)).map(|&(i, _)| i)
        } else {
            ctx.resolve_code_pc(r.target_ent_pc as usize)
        };
        if let Some(idx) = wasm_idx {
            let _ = ctx.reloc.ensure_indirect_table_sym();
            let sym_idx = (ctx.code_pc_symbol(r.target_ent_pc as usize))
                .unwrap_or_else(|| ctx.reloc.fn_sym_by_wasm_idx[&idx]);
            out.push(WasmReloc {
                kind: table_kind,
                offset: at as u32,
                index: sym_idx,
                addend: 0,
            });
            note_table_addend(ctx, at as u32, is_tls, r.addend)?;
        }
    }
    for r in extern_data_relocs {
        let at = r.data_offset as usize;
        bytes[at..at + ptr_width].fill(0);
        if let Some(&fn_sym) = ctx.reloc.fn_sym_by_name.get(&r.symbol_name) {
            let _ = ctx.reloc.ensure_indirect_table_sym();
            out.push(WasmReloc {
                kind: table_kind,
                offset: at as u32,
                index: fn_sym,
                addend: 0,
            });
            note_table_addend(ctx, at as u32, is_tls, r.addend)?;
        } else {
            let sym = program
                .symbols
                .iter()
                .find(|s| s.link_name() == r.symbol_name);
            let is_weak = sym.is_some_and(|s| s.is_weak)
                || program.asm_weak_names.iter().any(|n| n == &r.symbol_name);
            let is_tls = sym.is_some_and(|s| s.is_thread_local);
            let sym_idx = ctx
                .reloc
                .ensure_undef_data_sym(&r.symbol_name, is_weak, is_tls);
            out.push(WasmReloc {
                kind: mem_kind,
                offset: at as u32,
                index: sym_idx,
                addend: r.addend as i32,
            });
        }
    }
    out.sort_by_key(|r| r.offset);
    Ok(out)
}

/// Records a data slot that holds a function's table index plus `addend`
/// (`(char *)&fn + N`). Table index relocations carry no addend in the
/// linking format, so `synthesize_table_addends` adds it at startup; a
/// thread-local slot under `-matomics` is copied per thread from a passive
/// segment that startup code cannot patch.
fn note_table_addend(
    ctx: &mut ModuleCtx<'_>,
    slot: u32,
    is_tls: bool,
    addend: i64,
) -> Result<(), C5Error> {
    if addend == 0 {
        return Ok(());
    }
    if is_tls && ctx.wasm_atomics {
        return Err(C5Error::hard(
            Code::UNSUPPORTED,
            "a thread-local initializer holding a function address plus an offset \
             is not supported in a WebAssembly object with `-matomics`",
        ));
    }
    if let Some((sym, sym_addend)) = ctx.reloc.local_data_target(slot, is_tls) {
        ctx.reloc.table_addends.push((sym, sym_addend, addend));
    }
    Ok(())
}

fn build_reloc_exports(
    ctx: &ModuleCtx<'_>,
    program: &Program,
    sidx: &UnitSymIndex<'_>,
    wasm_funcs: &[WasmFunc],
) -> Vec<WasmExport> {
    let mut exports = Vec::new();
    let mut seen = BTreeSet::new();
    let import_count = ctx.imports.len() as u32;
    for (i, wf) in wasm_funcs.iter().enumerate() {
        if wf.ent_pc == usize::MAX {
            continue;
        }
        let idx = import_count + i as u32;
        if let Some(sym) = sidx.def_sym(program, wf.ent_pc)
            && let Some(ref exp_name) = sym.wasm_export_name
            && seen.insert(exp_name.clone())
        {
            exports.push(WasmExport {
                name: exp_name.clone(),
                kind: desc::FUNC,
                index: idx,
            });
        }
    }
    for exp in &program.exports {
        if let Some(&idx) = ctx.func_by_ent_pc.get(&(0, exp.ent_pc))
            && seen.insert(exp.name.clone())
        {
            exports.push(WasmExport {
                name: exp.name.clone(),
                kind: desc::FUNC,
                index: idx,
            });
        }
    }
    exports
}
