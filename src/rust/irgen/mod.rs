//! Lowering concrete Rust HIR directly onto `badc::c5::program::Program` SSA IR.

pub mod abi;
mod alloc_fs;
mod builtins;
mod call;
mod cmp;
pub mod dwarf;
pub mod expr;
pub mod int128;
mod pat;
mod unwind;

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;

use crate::badc_codegen::ir::{AggDesc, ArgWidths, FpMask, FunctionSsa, LoadKind, StoreKind};
use crate::badc_codegen::library_fns::LibraryFn;
use crate::badc_codegen::program::{
    Binding, CodeReloc, DataReloc, DylibSpec, ExportedFunction, ExternDataReloc, Program,
    UnwindFns, VariableInfo,
};
use crate::badc_codegen::ssa::build::SsaBuilder;
use crate::badc_codegen::symbol::{Linkage, Symbol, SymbolClass};
use crate::badc_codegen::target::{CallConv, Target};
use crate::badc_codegen::types::{Ty, UNSIGNED_BIT};
use crate::badc_codegen::{CExport, CODE_BASE};

use crate::rust::ast::{BinOpKind, UnaryOp};
use crate::rust::call_kind::Abi;
use crate::rust::hir::*;
use crate::rust::span::{LineCol, Origin, Span};
use crate::rust::types::*;

use self::abi::{RustReturnAbi, rust_param_agg_desc, rust_return_abi};
use self::dwarf::DwarfBuilder;

#[derive(Debug, Clone)]
pub struct LowerOptions {
    pub runtime_checks: bool,
    pub freestanding: bool,
    pub no_fp_regs: bool,
    pub debug_info: bool,
}

impl From<&super::CompileOptions> for LowerOptions {
    fn from(opts: &super::CompileOptions) -> Self {
        Self {
            runtime_checks: opts.runtime_checks,
            freestanding: opts.freestanding,
            no_fp_regs: opts.no_fp_regs,
            debug_info: opts.debug_info,
        }
    }
}

impl Default for LowerOptions {
    fn default() -> Self {
        Self {
            runtime_checks: true,
            freestanding: false,
            no_fp_regs: false,
            debug_info: true,
        }
    }
}

pub fn prune_unreachable_bodies(hir: &mut HirProgram, freestanding: bool) -> (usize, usize) {
    let reach = compute_reachability(hir, freestanding);
    let mut kept = 0usize;
    let total = hir.fns.len();
    for f in &mut hir.fns {
        if reach.fns[f.id.0 as usize] {
            kept += 1;
        } else {
            f.body.stmts = Vec::new();
            f.body.tail = None;
            f.locals = Vec::new();
            f.cleanups = Vec::new();
            f.async_meta = None;
        }
    }
    for g in &mut hir.globals {
        if !reach.globals[g.id.0 as usize]
            && let Some(init) = g.init_mut()
        {
            *init = HirGlobalInit::Missing;
        }
    }
    (kept, total)
}

pub fn lower_to_program(hir: &HirProgram, target: Target, opts: LowerOptions) -> Program {
    let mut ctx = ModuleIrGen::new(hir, target, opts);
    if ctx.debug_info {
        ctx.dwarf.populate_struct_fields(&hir.types);
    }
    ctx.predeclare_fns();
    ctx.layout_vtables();
    ctx.layout_globals();
    ctx.emit_freestanding_alloc_fns();
    ctx.emit_frame_tables();
    ctx.lower_all_fns();
    ctx.emit_entry_wrapper();
    ctx.finish()
}

fn set_head(ssa: &mut FunctionSsa, head: &FnHead) {
    ssa.is_inline = matches!(head.inline, Inline::Hint | Inline::Always);
    ssa.is_always_inline = head.inline == Inline::Always;
    ssa.is_noinline = head.inline == Inline::Never;
    ssa.is_internal = !head.link_name.is_exported();
    ssa.section = head.link_section.clone();
}

/// The body of a function, which its lowering frees.
struct TakenBody {
    body: HirBlock,
    locals: Vec<HirLocal>,
    cleanups: Vec<HirCleanup>,
    async_meta: Option<HirAsyncMeta>,
}

type SharedBytes = (Rc<Vec<u8>>, Rc<Vec<HirReloc>>);

pub fn lower_to_program_consuming(
    hir: &mut HirProgram,
    target: Target,
    opts: LowerOptions,
) -> Program {
    let reach = compute_reachability(hir, opts.freestanding);
    for g in &mut hir.globals {
        if !reach.globals[g.id.0 as usize]
            && let Some(init) = g.init_mut()
        {
            *init = HirGlobalInit::Missing;
        }
    }
    let mut fn_bodies: Vec<Option<TakenBody>> = Vec::with_capacity(hir.fns.len());
    for f in &mut hir.fns {
        if reach.fns[f.id.0 as usize] {
            let (bty, bspan) = (f.body.ty, f.body.span);
            let body = core::mem::replace(
                &mut f.body,
                HirBlock {
                    stmts: Vec::new(),
                    tail: None,
                    ty: bty,
                    span: bspan,
                },
            );
            fn_bodies.push(Some(TakenBody {
                body,
                locals: core::mem::take(&mut f.locals),
                cleanups: core::mem::take(&mut f.cleanups),
                async_meta: f.async_meta.take(),
            }));
        } else {
            f.body.stmts = Vec::new();
            f.body.tail = None;
            f.locals = Vec::new();
            f.cleanups = Vec::new();
            f.async_meta = None;
            fn_bodies.push(None);
        }
    }
    let mut ctx = ModuleIrGen::new_with_reachability(hir, target, opts, reach);
    if ctx.debug_info {
        ctx.dwarf.populate_struct_fields(&hir.types);
    }
    ctx.predeclare_fns();
    ctx.layout_vtables();
    ctx.layout_globals();
    ctx.emit_freestanding_alloc_fns();
    ctx.emit_frame_tables();
    ctx.lower_all_fns_consuming(&mut fn_bodies);
    ctx.emit_entry_wrapper();
    ctx.finish()
}

#[derive(Debug, Clone)]
pub(crate) struct AbiParam {
    pub is_fp: bool,
    pub is_f32: bool,
    pub load: LoadKind,
    pub store: StoreKind,
}

#[derive(Debug, Clone)]
pub(crate) struct AbiSig {
    pub conv: CallConv,
    pub params: Vec<AbiParam>,
    pub param_agg_descs: Vec<Option<AggDesc>>,
    pub fp_mask: FpMask,
    pub widths: ArgWidths,
    pub ret_abi: RustReturnAbi,
    pub ret_is_fp: bool,
    pub ret_c5_tag: Option<i64>,
}

/// A symbol that a shared library exports, and the name and the path of the library.
struct Export {
    dylib: String,
    path: String,
    symbol: String,
}

impl From<CExport> for Export {
    fn from(export: CExport) -> Self {
        Self {
            dylib: String::from(export.dylib),
            path: String::from(export.path),
            symbol: String::from(export.symbol),
        }
    }
}

/// The signature of a C function.
#[derive(Clone, Copy)]
pub(crate) struct CSig<'a> {
    pub params: &'a [TypeId],
    pub ret: TypeId,
    pub is_variadic: bool,
}

/// The initialized data that a relocation is in.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Image {
    Data,
    /// The first values of the thread-local objects.
    ThreadLocal,
}

/// Alignment, bytes, and relocations.
pub(crate) type ConstBlob = (usize, Vec<u8>, Vec<HirReloc>);

pub(crate) struct ModuleIrGen<'a> {
    pub(crate) hir: &'a HirProgram,
    pub(crate) target: Target,
    pub(crate) runtime_checks: bool,
    pub(crate) freestanding: bool,
    pub(crate) no_fp_regs: bool,
    pub(crate) debug_info: bool,
    pub(crate) dwarf: DwarfBuilder,
    pub(crate) data: Vec<u8>,
    pub(crate) data_object_starts: Vec<i64>,
    pub(crate) const_data_ranges: Vec<(i64, i64)>,
    pub(crate) data_pad_ranges: Vec<(i64, i64)>,
    pub(crate) data_align_marks: Vec<(i64, i64)>,
    pub(crate) data_align: usize,
    pub(crate) data_relocs: Vec<DataReloc>,
    pub(crate) extern_data_relocs: Vec<ExternDataReloc>,
    pub(crate) code_relocs: Vec<CodeReloc>,
    pub(crate) tls_data: Vec<u8>,
    pub(crate) tls_data_relocs: Vec<DataReloc>,
    pub(crate) tls_extern_data_relocs: Vec<ExternDataReloc>,
    pub(crate) tls_code_relocs: Vec<CodeReloc>,
    pub(crate) tls_init_size: usize,
    pub(crate) tls_align: usize,
    pub(crate) global_offsets: Vec<Option<i64>>,
    pub(crate) global_is_tls: Vec<bool>,
    pub(crate) global_sym_indices: Vec<Option<u32>>,
    pub(crate) vtable_offsets: Vec<i64>,
    pub(crate) string_cache: BTreeMap<Vec<u8>, i64>,
    /// The offsets, and the symbols if there are any, of read-only data by alignment, bytes, and
    /// relocations.
    pub(crate) const_blobs: crate::hash::HashMap<ConstBlob, (i64, Option<u32>)>,
    /// The offsets of shared buffers by address and alignment, with the buffers.
    pub(crate) const_rc_blob_cache: BTreeMap<(usize, usize, usize), (i64, SharedBytes)>,
    /// The constants of type `Location` by the position that they describe.
    pub(crate) locations: BTreeMap<u32, i64>,
    /// The index of the root file of the program among the sources.
    root_file: u32,
    pub(crate) symbols: Vec<Symbol>,
    pub(crate) fn_ent_pcs: BTreeMap<FnId, usize>,
    pub(crate) fn_abis: BTreeMap<FnId, AbiSig>,
    pub(crate) extern_fn_bindings: BTreeMap<ExternFnId, i64>,
    pub(crate) extern_fn_pcs: BTreeMap<ExternFnId, usize>,
    pub(crate) extern_fn_abis: BTreeMap<ExternFnId, AbiSig>,
    pub(crate) extern_sym_pcs: BTreeMap<String, usize>,
    pub(crate) extern_function_imports: Vec<(usize, String)>,
    pub(crate) next_ent_pc: usize,
    pub(crate) ssa_funcs: Vec<FunctionSsa>,
    /// What the program takes from shared libraries, by their names and paths.
    bindings: Vec<((String, String), Binding)>,
    pub(crate) binding_map: BTreeMap<String, i64>,
    pub(crate) exports: Vec<ExportedFunction>,
    pub(crate) exported_objects: Vec<String>,
    pub(crate) init_funcs: Vec<crate::badc_codegen::program::InitFunc>,
    pub(crate) entry_pc: usize,
    pub(crate) variables: Vec<VariableInfo>,
    pub(crate) reachable_fns: Vec<bool>,
    pub(crate) reachable_externs: Vec<bool>,
    pub(crate) reachable_globals: Vec<bool>,
    pub(crate) reachable_vtables: Vec<bool>,
    pub(crate) asm_sym_fns: alloc::collections::BTreeSet<FnId>,
    pub(crate) asm_sym_globals: alloc::collections::BTreeSet<GlobalId>,
    /// The functions that a panic can leave.
    pub(crate) panicking: Vec<bool>,
    pub(crate) freestanding_alloc_pcs: Option<alloc_fs::FreestandingAllocPcs>,
    /// The entries of the tables of the frames, by the sections whose code they describe.
    frame_tables: Vec<(Option<String>, usize)>,
}

impl<'a> ModuleIrGen<'a> {
    fn new(hir: &'a HirProgram, target: Target, opts: LowerOptions) -> Self {
        let reach = compute_reachability(hir, opts.freestanding);
        Self::new_with_reachability(hir, target, opts, reach)
    }

    fn new_with_reachability(
        hir: &'a HirProgram,
        target: Target,
        opts: LowerOptions,
        reach: Reachability,
    ) -> Self {
        let dwarf = if opts.debug_info {
            DwarfBuilder::from_types(&hir.types)
        } else {
            DwarfBuilder::empty()
        };
        Self {
            hir,
            target,
            runtime_checks: opts.runtime_checks,
            freestanding: opts.freestanding,
            no_fp_regs: opts.no_fp_regs,
            debug_info: opts.debug_info,
            dwarf,
            data: vec![0u8; crate::badc_codegen::layout::DATA_GUARD],
            data_object_starts: Vec::new(),
            const_data_ranges: Vec::new(),
            data_pad_ranges: Vec::new(),
            data_align_marks: Vec::new(),
            data_align: 8,
            data_relocs: Vec::new(),
            extern_data_relocs: Vec::new(),
            code_relocs: Vec::new(),
            tls_data: Vec::new(),
            tls_data_relocs: Vec::new(),
            tls_extern_data_relocs: Vec::new(),
            tls_code_relocs: Vec::new(),
            tls_init_size: 0,
            tls_align: 8,
            global_offsets: vec![None; hir.globals.len()],
            global_is_tls: vec![false; hir.globals.len()],
            global_sym_indices: vec![None; hir.globals.len()],
            vtable_offsets: vec![0; hir.vtables.len()],
            string_cache: BTreeMap::new(),
            const_blobs: crate::hash::HashMap::default(),
            const_rc_blob_cache: BTreeMap::new(),
            locations: BTreeMap::new(),
            root_file: hir
                .sources
                .all()
                .iter()
                .position(|s| s.origin == Origin::Own)
                .unwrap_or(0) as u32,
            symbols: Vec::new(),
            fn_ent_pcs: BTreeMap::new(),
            fn_abis: BTreeMap::new(),
            extern_fn_bindings: BTreeMap::new(),
            extern_fn_pcs: BTreeMap::new(),
            extern_fn_abis: BTreeMap::new(),
            extern_sym_pcs: BTreeMap::new(),
            extern_function_imports: Vec::new(),
            next_ent_pc: 1,
            ssa_funcs: Vec::new(),
            bindings: Vec::new(),
            binding_map: BTreeMap::new(),
            exports: Vec::new(),
            exported_objects: Vec::new(),
            init_funcs: Vec::new(),
            entry_pc: 0,
            variables: Vec::new(),
            reachable_fns: reach.fns,
            reachable_externs: reach.externs,
            reachable_globals: reach.globals,
            reachable_vtables: reach.vtables,
            asm_sym_fns: reach.asm_sym_fns,
            asm_sym_globals: reach.asm_sym_globals,
            panicking: reach.panicking,
            freestanding_alloc_pcs: None,
            frame_tables: Vec::new(),
        }
    }

    pub(crate) fn alloc_ent_pc(&mut self) -> usize {
        let pc = self.next_ent_pc;
        self.next_ent_pc += 2;
        pc
    }

    pub(crate) fn alloc_data(&mut self, bytes: &[u8], align: usize, is_const: bool) -> i64 {
        let align = align.max(1);
        let cur = self.data.len();
        let aligned = cur.next_multiple_of(align);
        if aligned > cur {
            self.data_pad_ranges.push((cur as i64, aligned as i64));
            self.data.resize(aligned, 0);
        }
        let start = self.data.len() as i64;
        self.data_object_starts.push(start);
        if align > 1 {
            self.data_align_marks.push((start, align as i64));
            if align > self.data_align {
                self.data_align = align;
            }
        }
        self.data.extend_from_slice(bytes);
        if bytes.is_empty() {
            self.data.push(0);
        }
        let end = self.data.len() as i64;
        if is_const {
            self.const_data_ranges.push((start, end));
        }
        start
    }

    pub(crate) fn intern_bytes(&mut self, bytes: &[u8], nul_terminate: bool) -> i64 {
        let mut key = bytes.to_vec();
        if nul_terminate {
            key.push(0);
        }
        if let Some(&off) = self.string_cache.get(&key) {
            return off;
        }
        let off = self.alloc_data(&key, 1, true);
        self.string_cache.insert(key, off);
        off
    }

    /// The entry point `name` of the target's C library. The bundled library also declares
    /// some that no C header does.
    fn c_library_export(&self, name: &str) -> Export {
        if let Some(export) = self.target.c_library_binding(name) {
            return export.into();
        }
        let library = self.target.c_library_binding("malloc");
        let mut export = Export::from(library.expect("the C library has `malloc`"));
        export.symbol = match self.target {
            Target::MacOSAarch64 => format!("_{name}"),
            _ => String::from(name),
        };
        export
    }

    pub(crate) fn ensure_c_binding(&mut self, name: &str) -> i64 {
        let export = self.c_library_export(name);
        self.ensure_binding(export, name, None)
    }

    pub(crate) fn ensure_extern_c_fn_pc(
        &mut self,
        link_name: &str,
        ret_tag: i64,
        is_variadic: bool,
    ) -> usize {
        if let Some(&pc) = self.extern_sym_pcs.get(link_name) {
            return pc;
        }
        let placeholder_pc = self.alloc_ent_pc();
        let mut sym = Symbol::named(String::from(link_name));
        sym.class = SymbolClass::Fun as i64;
        sym.val = placeholder_pc as i64;
        sym.defined_here = false;
        sym.linkage = Linkage::External;
        sym.type_ = ret_tag;
        let mut fp = sym.fn_params();
        fp.prototyped = true;
        fp.variadic = is_variadic;
        sym.set_fn_params(fp);
        self.symbols.push(sym);
        self.extern_sym_pcs
            .insert(String::from(link_name), placeholder_pc);
        self.extern_function_imports
            .push((placeholder_pc, String::from(link_name)));
        placeholder_pc
    }

    pub(crate) fn ensure_c_binding_typed(&mut self, name: &str, sig: CSig<'_>) -> i64 {
        let export = self.c_library_export(name);
        self.ensure_binding(export, name, Some(sig))
    }

    fn ensure_binding(&mut self, export: Export, name: &str, sig: Option<CSig<'_>>) -> i64 {
        if let Some(&idx) = self.binding_map.get(name) {
            return idx;
        }
        let types = &self.hir.types;
        let params = sig.iter().flat_map(|sig| sig.params);
        let params = params.filter(|&&t| !types.is_zero_sized(t));
        let param_types: Vec<i64> = params
            .map(|&t| c5_type_tag(types, t).unwrap_or(Ty::LongLong as i64))
            .collect();
        let binding = Binding {
            is_variadic: sig.is_some_and(|sig| sig.is_variadic),
            prototyped: true,
            fixed_args: param_types.len(),
            return_type_tag: sig.and_then(|sig| c5_type_tag(types, sig.ret)),
            param_types,
            local_name: String::from(name),
            real_symbol: export.symbol,
            is_data: false,
        };
        let idx = self.bindings.len() as i64;
        self.bindings.push(((export.dylib, export.path), binding));
        self.binding_map.insert(String::from(name), idx);
        idx
    }

    /// Binds references to `name` to the object of the C library, if it has one.
    fn bind_c_library_object(&mut self, name: &str) {
        let Some(export) = self.target.c_library_binding(name).filter(|e| e.data) else {
            return;
        };
        let export = Export::from(export);
        let binding = Binding {
            is_variadic: false,
            prototyped: false,
            fixed_args: 0,
            return_type_tag: None,
            param_types: Vec::new(),
            local_name: String::from(name),
            real_symbol: export.symbol,
            is_data: true,
        };
        self.bindings.push(((export.dylib, export.path), binding));
    }

    /// The number of the file of `span` in the debug information, and the line there.
    pub(crate) fn place(&self, span: Span) -> Option<(u32, LineCol)> {
        let (index, source) = self.hir.sources.find(span.start())?;
        let index = index as u32;
        // The root file of the program is the first one.
        let file = match index.cmp(&self.root_file) {
            Ordering::Less => index + 1,
            Ordering::Equal => 0,
            Ordering::Greater => index,
        };
        Some((file, source.line_col(span.start())))
    }

    /// The constant `Location` for the start of `span`.
    pub(crate) fn location(&mut self, span: Span) -> i64 {
        if let Some(&off) = self.locations.get(&span.start()) {
            return off;
        }
        let hir = self.hir;
        let Some(ty) = hir.location_ty else {
            return 0;
        };
        let c = match hir.sources.location(span) {
            Some((source, line, column)) => {
                HirConstBytes::location(&hir.types, ty, &source.name, line, column)
            }
            None => HirConstBytes::location(&hir.types, ty, "", 0, 0),
        };
        let off = self.alloc_const_blob(&c.bytes, c.align, &c.relocs);
        self.locations.insert(span.start(), off);
        off
    }

    /// Read-only data. Equal constants have one address.
    pub(crate) fn alloc_const_blob(
        &mut self,
        bytes: &[u8],
        align: usize,
        relocs: &[HirReloc],
    ) -> i64 {
        let key = (align, bytes.to_vec(), relocs.to_vec());
        if let Some(&(off, _)) = self.const_blobs.get(&key) {
            return off;
        }
        let is_const = relocs.is_empty();
        let off = self.alloc_data(bytes, align, is_const);
        self.apply_hir_relocs(Image::Data, off, relocs);
        self.const_blobs.insert(key, (off, None));
        off
    }

    /// Writes the pointers of the object at `base` of `image`.
    pub(crate) fn apply_hir_relocs(&mut self, image: Image, base: i64, relocs: &[HirReloc]) {
        for r in relocs {
            match r {
                HirReloc::Global {
                    offset,
                    target,
                    addend,
                } => {
                    let at = base + *offset as i64;
                    let index = target.0 as usize;
                    if let Some(object) = self.global_offsets[index] {
                        let sym = self.global_sym_indices[index];
                        self.point_to_data(image, at, object, *addend, sym);
                    } else if let Some(g) = self.hir.globals.get(index)
                        && g.is_extern()
                    {
                        let reloc = ExternDataReloc {
                            data_offset: at as u64,
                            symbol_name: g.symbol(),
                            addend: *addend,
                        };
                        match image {
                            Image::Data => self.extern_data_relocs.push(reloc),
                            Image::ThreadLocal => self.tls_extern_data_relocs.push(reloc),
                        }
                    }
                }
                HirReloc::Bytes {
                    offset,
                    bytes,
                    align,
                    addend,
                    mutable: true,
                    sub_relocs,
                } => {
                    let object = self.alloc_data(bytes, *align, false);
                    self.apply_hir_relocs(Image::Data, object, sub_relocs);
                    self.point_to_data(image, base + *offset as i64, object, *addend, None);
                }
                HirReloc::Bytes {
                    offset,
                    bytes,
                    align,
                    addend,
                    mutable: false,
                    sub_relocs,
                } => {
                    let key = (
                        Rc::as_ptr(bytes) as usize,
                        Rc::as_ptr(sub_relocs) as usize,
                        *align,
                    );
                    let found = self.const_rc_blob_cache.get(&key).map(|(off, _)| *off);
                    let object = found.unwrap_or_else(|| {
                        let off = self.alloc_const_blob(bytes, *align, sub_relocs);
                        let shared = (Rc::clone(bytes), Rc::clone(sub_relocs));
                        self.const_rc_blob_cache.insert(key, (off, shared));
                        off
                    });
                    self.point_to_data(image, base + *offset as i64, object, *addend, None);
                }
                HirReloc::Fn { offset, target } => {
                    if let Some(&pc) = self.fn_ent_pcs.get(target) {
                        self.point_to_code(image, base + *offset as i64, pc);
                    }
                }
                HirReloc::ExternFn { offset, target } => {
                    if let Some(&pc) = self.extern_fn_pcs.get(target) {
                        self.point_to_code(image, base + *offset as i64, pc);
                    }
                }
                HirReloc::Vtable { offset, target } => {
                    let object = self.vtable_offsets[target.0 as usize];
                    self.point_to_data(image, base + *offset as i64, object, 0, None);
                }
            }
        }
    }

    /// The entry of a function that code refers to.
    pub(crate) fn entry_of(&self, id: FnId) -> usize {
        let entry = self.fn_ent_pcs.get(&id).copied();
        entry.unwrap_or_else(|| {
            let name = self.hir.fns[id.0 as usize].symbol();
            panic!("`{name}` is called, but was not found to be reachable")
        })
    }

    /// Writes the value of a pointer that a relocation is for.
    fn write_pointer(&mut self, image: Image, at: i64, value: u64) {
        let data = match image {
            Image::Data => &mut self.data,
            Image::ThreadLocal => &mut self.tls_data,
        };
        let at = at as usize;
        data[at..at + 8].copy_from_slice(&value.to_le_bytes());
    }

    /// Makes `at` a pointer to the byte `addend` of the object at `object` of the data.
    fn point_to_data(
        &mut self,
        image: Image,
        at: i64,
        object: i64,
        addend: i64,
        target_sym: Option<u32>,
    ) {
        let target_offset = (object + addend) as u64;
        self.write_pointer(image, at, target_offset);
        let relocs = match image {
            Image::Data => &mut self.data_relocs,
            Image::ThreadLocal => &mut self.tls_data_relocs,
        };
        relocs.push(DataReloc {
            data_offset: at as u64,
            target_offset,
            target_anchor: object as u64,
            target_sym,
        });
    }

    /// Makes `at` a pointer to the function at `pc`.
    fn point_to_code(&mut self, image: Image, at: i64, pc: usize) {
        self.write_pointer(image, at, (CODE_BASE + pc) as u64);
        let relocs = match image {
            Image::Data => &mut self.code_relocs,
            Image::ThreadLocal => &mut self.tls_code_relocs,
        };
        relocs.push(CodeReloc {
            data_offset: at as u64,
            target_ent_pc: pc as u64,
            addend: 0,
        });
    }

    fn layout_vtables(&mut self) {
        let vtables = self.hir.vtables.clone();
        for vt in &vtables {
            if !self.reachable_vtables[vt.id.0 as usize] {
                continue;
            }
            let word_count = 3 + vt.methods.len() + vt.super_vtables.len();
            let mut bytes = vec![0u8; word_count * 8];
            // Header: [drop_fn, size, align]
            let types = &self.hir.types;
            bytes[8..16].copy_from_slice(&types.size_of(vt.ty).to_le_bytes());
            bytes[16..24].copy_from_slice(&types.align_of(vt.ty).to_le_bytes());
            let has_relocs = vt.drop_fn.is_some()
                || vt.methods.iter().any(Option::is_some)
                || vt.super_vtables.iter().any(Option::is_some);
            let off = self.alloc_data(&bytes, 8, !has_relocs);
            self.vtable_offsets[vt.id.0 as usize] = off;
        }
        for vt in &vtables {
            if !self.reachable_vtables[vt.id.0 as usize] {
                continue;
            }
            let off = self.vtable_offsets[vt.id.0 as usize];
            let mut relocs = Vec::new();
            if let Some(dfid) = vt.drop_fn {
                relocs.push(HirReloc::Fn {
                    offset: 0,
                    target: dfid,
                });
            }
            for (i, m) in vt.methods.iter().enumerate() {
                if let Some(fid) = m {
                    relocs.push(HirReloc::Fn {
                        offset: (3 + i) * 8,
                        target: *fid,
                    });
                }
            }
            for (j, sv) in vt.super_vtables.iter().enumerate() {
                if let Some(svid) = sv {
                    relocs.push(HirReloc::Vtable {
                        offset: (3 + vt.methods.len() + j) * 8,
                        target: *svid,
                    });
                }
            }
            if !relocs.is_empty() {
                self.apply_hir_relocs(Image::Data, off, &relocs);
            }
        }
    }

    fn predeclare_fns(&mut self) {
        let mut exported_fn_pcs: BTreeMap<String, usize> = BTreeMap::new();
        for f in &self.hir.fns {
            if !self.reachable_fns[f.id.0 as usize] {
                continue;
            }
            let pc = self.alloc_ent_pc();
            self.fn_ent_pcs.insert(f.id, pc);
            let param_tys: Vec<TypeId> = f.params.iter().map(|&(_, t)| t).collect();
            let abi = compute_abi_sig(
                &self.hir.types,
                self.target,
                f.head.call.abi.conv(),
                &param_tys,
                f.ret,
            );
            self.fn_abis.insert(f.id, abi);

            let mut sym = Symbol::named(f.symbol());
            sym.class = SymbolClass::Fun as i64;
            sym.val = pc as i64;
            sym.defined_here = true;
            sym.type_ = if self.debug_info {
                self.dwarf.object_type(&self.hir.types, f.ret).tag
            } else {
                0
            };
            let export_fn = f.head.link_name.is_exported() || self.asm_sym_fns.contains(&f.id);
            sym.section_name = f.head.link_section.clone();
            sym.linkage = if export_fn {
                Linkage::External
            } else {
                Linkage::Internal
            };
            self.symbols.push(sym);
            if export_fn {
                exported_fn_pcs.entry(f.symbol()).or_insert(pc);
                self.exports.push(ExportedFunction {
                    name: f.symbol(),
                    ent_pc: pc,
                });
            }
        }

        self.predeclare_freestanding_alloc();
        self.predeclare_frame_tables();

        for ef in &self.hir.extern_fns {
            if !self.reachable_externs[ef.id.0 as usize] {
                continue;
            }
            let abi = compute_abi_sig(
                &self.hir.types,
                self.target,
                ef.call.abi.conv(),
                &ef.params,
                ef.ret,
            );
            self.extern_fn_abis.insert(ef.id, abi);
            if let Some(&local_pc) = exported_fn_pcs.get(ef.link_name.as_str()) {
                self.extern_fn_pcs.insert(ef.id, local_pc);
                continue;
            }
            if let Some(fs_pc) = self.freestanding_alloc_pc_for(&ef.link_name) {
                self.extern_fn_pcs.insert(ef.id, fs_pc);
                continue;
            }
            let is_system = ef.is_system && !self.freestanding;
            let dll = ef.link_lib.as_ref().filter(|_| self.target.is_windows());
            let export = match dll {
                Some(dll) if is_system => Some(Export {
                    dylib: dll.clone(),
                    path: format!("{dll}.dll"),
                    symbol: ef.link_name.clone(),
                }),
                _ if is_system && !self.target.is_windows() => {
                    Some(self.c_library_export(&ef.link_name))
                }
                _ => {
                    let known = self.target.c_library_binding(&ef.link_name);
                    known.filter(|e| !e.data).map(Export::from)
                }
            };
            if let Some(export) = export {
                let sig = CSig {
                    params: &ef.params,
                    ret: ef.ret,
                    is_variadic: ef.call.is_variadic,
                };
                let binding = self.ensure_binding(export, &ef.link_name, Some(sig));
                self.extern_fn_bindings.insert(ef.id, binding);
            } else {
                let ret_tag = c5_type_tag(&self.hir.types, ef.ret).unwrap_or(Ty::Int as i64);
                let placeholder_pc =
                    self.ensure_extern_c_fn_pc(&ef.link_name, ret_tag, ef.call.is_variadic);
                self.extern_fn_pcs.insert(ef.id, placeholder_pc);
            }
        }
    }

    fn layout_globals(&mut self) {
        let mut deferred_relocs: Vec<(Image, i64, Vec<HirReloc>)> = Vec::new();
        // Lay out globals without a custom `#[link_section]` first, then group
        // custom-section globals by section name in deterministic order so each
        // custom section occupies a single contiguous range in `data`.
        let mut order: Vec<usize> = Vec::with_capacity(self.hir.globals.len());
        let mut by_section: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (idx, g) in self.hir.globals.iter().enumerate() {
            match &g.def {
                HirGlobalDef::Here {
                    placement: Placement::Section(section),
                    ..
                } if !g.is_thread_local => by_section.entry(section).or_default().push(idx),
                _ => order.push(idx),
            }
        }
        for indices in by_section.into_values() {
            order.extend(indices);
        }
        for idx in order {
            let g = &self.hir.globals[idx];
            let i = g.id.0 as usize;
            let raw_sz = self.hir.types.size_of(g.ty) as usize;
            let sz = raw_sz.max(1);
            let al = self.hir.types.align_of(g.ty).max(1) as usize;
            let HirGlobalDef::Here {
                link_name,
                is_used,
                placement,
                init,
            } = &g.def
            else {
                let sym_idx = self.symbols.len() as u32;
                self.bind_c_library_object(&g.symbol());
                let mut sym = Symbol::named(g.symbol());
                sym.class = SymbolClass::Glo as i64;
                sym.data_byte_size = sz as i64;
                sym.data_align = al as i64;
                sym.defined_here = false;
                sym.linkage = Linkage::External;
                self.symbols.push(sym);
                self.global_sym_indices[i] = Some(sym_idx);
                continue;
            };
            if !self.reachable_globals[i] {
                continue;
            }
            let link_section = match placement {
                Placement::Section(name) => Some(name.as_str()),
                Placement::Data | Placement::Startup { .. } => None,
            };
            let is_zst_marker = !g.is_thread_local && link_section.is_some() && raw_sz == 0;
            let (mut bytes, relocs) = match init {
                HirGlobalInit::Missing => panic!("the static `{}` has no value", g.name),
                HirGlobalInit::Zero => (vec![0u8; sz], Vec::new()),
                HirGlobalInit::Bytes { bytes, relocs } => {
                    let mut b = bytes.clone();
                    if b.len() < sz {
                        b.resize(sz, 0);
                    }
                    (b, relocs.clone())
                }
            };
            if bytes.is_empty() {
                bytes.push(0);
            }
            let is_const = if let Some(sec) = link_section {
                sec.starts_with("__TEXT,") && !g.is_mut && relocs.is_empty()
            } else {
                !g.is_mut && relocs.is_empty() && !self.hir.types.has_interior_mutability(g.ty)
            };
            if let &Placement::Startup { at_exit, priority } = placement {
                let mut fn_relocs: Vec<(usize, FnId)> = relocs
                    .iter()
                    .filter_map(|r| match r {
                        HirReloc::Fn { offset, target } => Some((*offset, *target)),
                        _ => None,
                    })
                    .collect();
                fn_relocs.sort_by_key(|&(off, _)| off);
                for (_, target_fid) in fn_relocs {
                    if let Some(&pc) = self.fn_ent_pcs.get(&target_fid)
                        && let Some(hf) = self.hir.fns.get(target_fid.0 as usize)
                    {
                        self.init_funcs
                            .push(crate::badc_codegen::program::InitFunc {
                                name: hf.symbol(),
                                ent_pc: pc,
                                priority,
                                is_destructor: at_exit,
                            });
                    }
                }
            }
            if g.is_thread_local {
                let cur = self.tls_data.len();
                let aligned = cur.next_multiple_of(al);
                self.tls_data.resize(aligned, 0);
                let off = self.tls_data.len() as i64;
                self.tls_data.extend_from_slice(&bytes);
                self.tls_init_size = self.tls_data.len();
                self.tls_align = self.tls_align.max(al);
                self.global_offsets[i] = Some(off);
                self.global_is_tls[i] = true;
                deferred_relocs.push((Image::ThreadLocal, off, relocs));
            } else {
                let key = (al, bytes, relocs);
                if g.is_made
                    && let Some(&(off, symbol)) = self.const_blobs.get(&key)
                {
                    self.global_offsets[i] = Some(off);
                    self.global_sym_indices[i] = symbol;
                    continue;
                }
                let off = self.alloc_data(&key.1, al, is_const);
                self.global_offsets[i] = Some(off);
                if !key.2.is_empty() {
                    deferred_relocs.push((Image::Data, off, key.2.clone()));
                }
                if g.is_made {
                    let symbol = self.symbols.len() as u32;
                    self.const_blobs.insert(key, (off, Some(symbol)));
                }
            }
            let off = self.global_offsets[i].unwrap_or(0);
            let sym_idx = self.symbols.len() as u32;
            let mut sym = Symbol::named(g.name.clone());
            sym.asm_name = Some(g.symbol());
            if self.debug_info
                && let Some((file, at)) = self.place(g.span)
            {
                (sym.binding.decl_file, sym.binding.decl_line) = (file, at.line as usize);
            }
            sym.class = SymbolClass::Glo as i64;
            sym.val = off;
            if self.debug_info {
                self.dwarf
                    .object_type(&self.hir.types, g.ty)
                    .apply_to_symbol(&mut sym);
            }
            if is_zst_marker {
                sym.data_byte_size = 0;
                sym.reserved_data_bytes = 1;
                sym.is_zero_sized = true;
            } else {
                sym.data_byte_size = sz as i64;
            }
            sym.data_align = al as i64;
            sym.defined_here = true;
            sym.has_initializer = true;
            sym.is_thread_local = g.is_thread_local;
            sym.storage_is_const = is_const;
            sym.section_name = link_section.map(String::from);
            // The table of the functions is made from the static.
            sym.is_used = *is_used && !matches!(placement, Placement::Startup { .. });
            let export_glo = link_name.is_exported() || self.asm_sym_globals.contains(&g.id);
            sym.linkage = if export_glo {
                Linkage::External
            } else {
                Linkage::Internal
            };
            self.symbols.push(sym);
            self.global_sym_indices[i] = Some(sym_idx);
            if export_glo {
                self.exported_objects.push(g.symbol());
            }
        }
        for (image, off, relocs) in deferred_relocs {
            self.apply_hir_relocs(image, off, &relocs);
        }
    }

    fn lower_fn(&mut self, f: &HirFn) {
        let mut ssa = match self.hir.unwind {
            Some(u) if u.table == f.id => self.frame_table_fn(f),
            _ => expr::lower_fn(self, f),
        };
        set_head(&mut ssa, &f.head);
        ssa.leaves_frames = self.hir.unwind.is_some_and(|u| u.enter == f.id);
        self.ssa_funcs.push(ssa);
    }

    fn lower_all_fns(&mut self) {
        for f in &self.hir.fns {
            if self.reachable_fns[f.id.0 as usize] {
                self.lower_fn(f);
            }
        }
    }

    fn lower_all_fns_consuming(&mut self, fn_bodies: &mut [Option<TakenBody>]) {
        for (idx, body_slot) in fn_bodies.iter_mut().enumerate() {
            let Some(taken) = body_slot.take() else {
                continue;
            };
            let f = HirFn {
                body: taken.body,
                locals: taken.locals,
                cleanups: taken.cleanups,
                async_meta: taken.async_meta,
                ..self.hir.fns[idx].clone()
            };
            self.lower_fn(&f);
        }
    }

    fn emit_entry_wrapper(&mut self) {
        let Some(entry_fid) = self.hir.entry_fn else {
            return;
        };
        let entry_f = &self.hir.fns[entry_fid.0 as usize];
        let target_pc = self.fn_ent_pcs[&entry_fid];
        let abi = self.fn_abis[&entry_fid].clone();

        // If user already exported `main` via `#[no_mangle]`, point directly at it.
        if entry_f.head.link_name == LinkName::Exported("main".into()) {
            self.entry_pc = target_pc;
            return;
        }

        let wrapper_pc = self.alloc_ent_pc();
        self.entry_pc = wrapper_pc;
        let mut sym = Symbol::named(String::from("main"));
        sym.class = SymbolClass::Fun as i64;
        sym.val = wrapper_pc as i64;
        sym.defined_here = true;
        sym.linkage = Linkage::External;
        self.symbols.push(sym);

        let mut b = SsaBuilder::with_movable_slots(wrapper_pc, 2, false, 0);
        b.set_name(String::from("main"));
        let mut widths = ArgWidths::default();
        widths.set(0, 4);
        widths.set(1, 8);
        b.set_param_widths(widths);
        b.set_ret_type_tag(Ty::Int as i64, self.target);
        self.emit_capture_argc_argv(&mut b);

        let exit_code = b.call(
            target_pc,
            Vec::new(),
            0,
            false,
            abi.fp_mask,
            CallConv::Target,
        );
        b.return_(exit_code);
        b.place_region_members();
        b.set_end_pc(wrapper_pc + 1);
        self.ssa_funcs.push(b.finish());
    }

    fn emit_capture_argc_argv(&self, b: &mut SsaBuilder) {
        let Some(args) = self.hir.args else {
            return;
        };
        let [argc_off, argv_off] = args.map(|g| self.global_offsets[g.0 as usize]);
        if let Some(off) = argc_off {
            let p0 = b.param_ref(0, LoadKind::I32);
            let addr = b.imm_data(off);
            b.store(addr, p0, StoreKind::I32);
        }
        if let Some(off) = argv_off {
            let p1 = b.param_ref(1, LoadKind::I64);
            let addr = b.imm_data(off);
            b.store(addr, p1, StoreKind::I64);
        }
    }

    fn finish(mut self) -> Program {
        // The code would treat a value of the type as one without a size.
        if let Some(ty) = self.hir.types.take_asked_early() {
            let name = self.hir.types.type_name(ty);
            panic!("the size of `{name}` was used before it was known");
        }
        let unwind = self.hir.unwind.map(|u| UnwindFns {
            enter: self.entry_of(u.enter),
            resume: self.entry_of(u.resume),
            tables: self.frame_tables.iter().map(|t| t.1).collect(),
        });
        type DylibGroup = (String, String, Vec<(usize, Binding)>);
        let mut dylib_groups: Vec<DylibGroup> = Vec::new();
        for (old_idx, ((name, path), binding)) in self.bindings.into_iter().enumerate() {
            if let Some(group) = dylib_groups.iter_mut().find(|g| g.1 == path) {
                group.2.push((old_idx, binding));
            } else {
                dylib_groups.push((name, path, vec![(old_idx, binding)]));
            }
        }
        let mut remap: Vec<i64> = Vec::new();
        let mut next_idx: i64 = 0;
        let dylibs: Vec<DylibSpec> = dylib_groups
            .into_iter()
            .map(|(name, path, entries)| {
                let mut bindings = Vec::with_capacity(entries.len());
                for (old_idx, binding) in entries {
                    if old_idx >= remap.len() {
                        remap.resize(old_idx + 1, 0);
                    }
                    remap[old_idx] = next_idx;
                    next_idx += 1;
                    bindings.push(binding);
                }
                DylibSpec {
                    name,
                    path,
                    bindings,
                    own_header: false,
                }
            })
            .collect();
        if remap
            .iter()
            .enumerate()
            .any(|(i, &new_i)| new_i != i as i64)
        {
            for f in &mut self.ssa_funcs {
                for inst in &mut f.insts {
                    match inst {
                        crate::badc_codegen::ir::Inst::CallExt { binding_idx, .. }
                        | crate::badc_codegen::ir::Inst::ImmExtCode(binding_idx) => {
                            *binding_idx = remap[*binding_idx as usize];
                        }
                        _ => {}
                    }
                }
                for blk in &mut f.blocks {
                    if let crate::badc_codegen::ir::Terminator::TailExt(binding_idx) =
                        &mut blk.terminator
                    {
                        *binding_idx = remap[*binding_idx as usize];
                    }
                }
            }
        }

        let mut default_libs: Vec<String> = Vec::new();
        for ef in &self.hir.extern_fns {
            if !self.reachable_externs[ef.id.0 as usize] {
                continue;
            }
            if let Some(lib) = ef.link_lib.as_deref()
                && !lib.is_empty()
                && !lib.eq_ignore_ascii_case("c")
                && !default_libs.iter().any(|l| l == lib)
            {
                default_libs.push(String::from(lib));
            }
        }

        let source_files: Vec<String> = if self.debug_info {
            let mut sources = self.hir.sources.all();
            sources[..=self.root_file as usize].rotate_right(1);
            sources.iter().map(|s| s.name.clone()).collect()
        } else {
            vec![String::from("<rust>")]
        };
        let source_path = source_files.first().cloned().unwrap_or_default();
        let entry_name = if self.entry_pc != 0 {
            Some(String::from("main"))
        } else {
            None
        };

        let asm_comments = if self.target.is_aarch64() {
            crate::badc_codegen::asm::AsmComments::A64
        } else {
            crate::badc_codegen::asm::AsmComments::X86
        };
        let file_asm: Vec<String> = self
            .hir
            .file_asm
            .iter()
            .map(|a| crate::badc_codegen::asm::file_asm_text(&a.template, asm_comments))
            .collect();

        Program {
            target: self.target,
            data: self.data,
            file_asm,
            asm_weak_names: Vec::new(),
            asm_global_names: Vec::new(),
            asm_definitions: Default::default(),
            asm_visibility: Vec::new(),
            variant_pcs: Vec::new(),
            asm_unit: false,
            asm_file_names: Vec::new(),
            asm_idents: Vec::new(),
            data_align: self.data_align,
            image_align_error: None,
            data_ro_len: 0,
            data_relro_len: 0,
            zero_fill_len: 0,
            data_object_starts: self.data_object_starts,
            const_data_ranges: self.const_data_ranges,
            data_pad_ranges: self.data_pad_ranges,
            data_align_marks: self.data_align_marks,
            entry_pc: self.entry_pc,
            unwind,
            warnings: Vec::new(),
            diag_control: Default::default(),
            notes: Vec::new(),
            tls_data: self.tls_data,
            tls_init_size: self.tls_init_size,
            tls_zero_fill_len: 0,
            tls_align: self.tls_align,
            data_relocs: self.data_relocs,
            extern_data_relocs: self.extern_data_relocs,
            code_relocs: self.code_relocs,
            sys_trampolines: Vec::new(),
            bind_trampoline_slots: false,
            weak_refs_by_name: false,
            interposable_refs: false,
            no_plt_calls: false,
            fp_contract_fast: false,
            tls_data_relocs: self.tls_data_relocs,
            tls_extern_data_relocs: self.tls_extern_data_relocs,
            tls_code_relocs: self.tls_code_relocs,
            exports: self.exports,
            exported_objects: self.exported_objects,
            dylibs,
            dllmain_pc: None,
            source_files,
            dwarf_language: crate::badc_codegen::program::DW_LANG_RUST,
            debug_names: Default::default(),
            source_path,
            variables: self.variables,
            structs: self.dwarf.structs,
            quals: Default::default(),
            typedefs: self.dwarf.typedefs,
            prototypes: Vec::new(),
            zig_translation: String::new(),
            enums: self.dwarf.enums,
            entry_name,
            entry_pragma: None,
            default_libs,
            linker_directives: Vec::new(),
            auto_includes: Vec::new(),
            freestanding: self.freestanding,
            library_fns: LibraryFn::ALL.to_vec(),
            x86_features: crate::badc_codegen::X86Features::NONE,
            no_fp_regs: self.no_fp_regs,
            wasm_simd128: false,
            subsystem: None,
            bodies: crate::badc_codegen::ssa::bodies::Bodies::new(
                crate::badc_codegen::ssa::bodies::SsaBodies(self.ssa_funcs),
            ),
            symbols: self.symbols,
            extern_function_imports: self.extern_function_imports,
            init_funcs: self.init_funcs,
            function_aliases: Vec::new(),
        }
    }
}

pub(crate) fn compute_abi_sig(
    types: &TypeTable,
    target: Target,
    conv: CallConv,
    param_tys: &[TypeId],
    ret_ty: TypeId,
) -> AbiSig {
    let target = target.abi_row(conv);
    let mut params = Vec::new();
    let mut param_agg_descs = Vec::new();
    let mut fp_mask = FpMask::EMPTY;
    let mut widths = ArgWidths::default();

    let mut push = |is_fp: bool,
                    is_f32: bool,
                    load: LoadKind,
                    store: StoreKind,
                    bytes: u32,
                    agg_desc: Option<AggDesc>| {
        let idx = params.len();
        if is_fp {
            fp_mask.set(idx);
        }
        widths.set(idx, bytes);
        params.push(AbiParam {
            is_fp,
            is_f32,
            load,
            store,
        });
        param_agg_descs.push(agg_desc);
    };

    let abi_ret = types.unwrap_transparent_abi(ret_ty);
    let ret_abi = rust_return_abi(types, target, abi_ret);
    if ret_abi.is_out_ptr() {
        push(false, false, LoadKind::I64, StoreKind::I64, 8, None);
    }
    for &pty in param_tys {
        if types.is_zero_sized(pty) {
            continue;
        }
        let abi_pty = types.unwrap_transparent_abi(pty);
        if types.is_aggregate(abi_pty) {
            let desc = rust_param_agg_desc(types, target, abi_pty);
            push(false, false, LoadKind::I64, StoreKind::I64, 8, desc);
        } else if let Some(fk) = types.float_kind(abi_pty) {
            let is_f32 = fk == FloatKind::F32;
            let load = if is_f32 { LoadKind::F32 } else { LoadKind::F64 };
            let store = if is_f32 {
                StoreKind::F32
            } else {
                StoreKind::F64
            };
            push(true, is_f32, load, store, fk.bytes() as u32, None);
        } else {
            let lk = load_kind_for(types, abi_pty);
            let sk = store_kind_for(types, abi_pty);
            push(false, false, lk, sk, lk.bytes() as u32, None);
        }
    }

    let (ret_is_fp, ret_c5_tag) =
        if types.is_zero_sized(ret_ty) || !matches!(ret_abi, RustReturnAbi::Scalar) {
            (false, None)
        } else if let Some(fk) = types.float_kind(abi_ret) {
            if fk == FloatKind::F32 {
                (true, Some(Ty::Float as i64))
            } else {
                (true, Some(Ty::Double as i64))
            }
        } else {
            (false, c5_type_tag(types, abi_ret))
        };

    AbiSig {
        conv,
        params,
        param_agg_descs,
        fp_mask,
        widths,
        ret_abi,
        ret_is_fp,
        ret_c5_tag,
    }
}

pub(crate) fn load_kind_for(types: &TypeTable, ty: TypeId) -> LoadKind {
    match types.get(ty) {
        TypeKind::Bool => LoadKind::U8,
        TypeKind::Char => LoadKind::U32,
        TypeKind::Enum(e) => match e.scalar() {
            Some(kind) => load_kind_for(types, int_type(kind)),
            None => LoadKind::I64,
        },
        TypeKind::Int(k) => match k {
            IntKind::I8 => LoadKind::I8,
            IntKind::U8 => LoadKind::U8,
            IntKind::I16 => LoadKind::I16,
            IntKind::U16 => LoadKind::U16,
            IntKind::I32 => LoadKind::I32,
            IntKind::U32 => LoadKind::U32,
            _ => LoadKind::I64,
        },
        TypeKind::Float(FloatKind::F32) => LoadKind::F32,
        TypeKind::Float(FloatKind::F64) => LoadKind::F64,
        _ => LoadKind::I64,
    }
}

pub(crate) fn store_kind_for(types: &TypeTable, ty: TypeId) -> StoreKind {
    match types.get(ty) {
        TypeKind::Bool => StoreKind::I8,
        TypeKind::Char => StoreKind::I32,
        TypeKind::Enum(e) => match e.scalar() {
            Some(kind) => store_kind_for(types, int_type(kind)),
            None => StoreKind::I64,
        },
        TypeKind::Int(k) => match k.bits() {
            8 => StoreKind::I8,
            16 => StoreKind::I16,
            32 => StoreKind::I32,
            _ => StoreKind::I64,
        },
        TypeKind::Float(FloatKind::F32) => StoreKind::F32,
        TypeKind::Float(FloatKind::F64) => StoreKind::F64,
        _ => StoreKind::I64,
    }
}

pub(crate) fn c5_type_tag(types: &TypeTable, ty: TypeId) -> Option<i64> {
    match types.get(ty) {
        TypeKind::Unit | TypeKind::Never => None,
        TypeKind::Bool => Some((Ty::Char as i64) | UNSIGNED_BIT),
        TypeKind::Char => Some((Ty::Int as i64) | UNSIGNED_BIT),
        TypeKind::Enum(e) => c5_type_tag(types, int_type(e.scalar()?)),
        TypeKind::Int(k) => match k {
            IntKind::I8 => Some(Ty::Char as i64),
            IntKind::U8 => Some((Ty::Char as i64) | UNSIGNED_BIT),
            IntKind::I16 => Some(Ty::Short as i64),
            IntKind::U16 => Some((Ty::Short as i64) | UNSIGNED_BIT),
            IntKind::I32 => Some(Ty::Int as i64),
            IntKind::U32 => Some((Ty::Int as i64) | UNSIGNED_BIT),
            IntKind::I64 | IntKind::Isize => Some(Ty::LongLong as i64),
            IntKind::U64 | IntKind::Usize => Some((Ty::LongLong as i64) | UNSIGNED_BIT),
            IntKind::I128 | IntKind::U128 => None,
        },
        TypeKind::Float(FloatKind::F32) => Some(Ty::Float as i64),
        TypeKind::Float(FloatKind::F64) => Some(Ty::Double as i64),
        TypeKind::Ptr { .. } | TypeKind::Ref { .. } | TypeKind::FnPtr(_)
            if !types.is_fat_ptr(ty) =>
        {
            Some((Ty::LongLong as i64) | UNSIGNED_BIT)
        }
        _ => None,
    }
}

struct Reachability {
    fns: Vec<bool>,
    externs: Vec<bool>,
    globals: Vec<bool>,
    vtables: Vec<bool>,
    asm_sym_fns: alloc::collections::BTreeSet<FnId>,
    asm_sym_globals: alloc::collections::BTreeSet<GlobalId>,
    /// The functions that a panic can leave.
    panicking: Vec<bool>,
}

struct ReachState<'a> {
    hir: &'a HirProgram,
    current: FnId,
    /// The callees and their callers.
    calls: Vec<(FnId, FnId)>,
    /// The functions with a call of an unknown function.
    panicking: Vec<bool>,
    /// Whether the integer arithmetic of the current function panics on overflow.
    overflow_checks: bool,
    fns: Vec<bool>,
    externs: Vec<bool>,
    globals: Vec<bool>,
    vtables: Vec<bool>,
    asm_sym_fns: alloc::collections::BTreeSet<FnId>,
    asm_sym_globals: alloc::collections::BTreeSet<GlobalId>,
    fn_queue: Vec<FnId>,
    glo_queue: Vec<GlobalId>,
    vt_queue: Vec<VtableId>,
}

impl ReachState<'_> {
    fn mark_check(&mut self, check: Check) {
        if let Some(&id) = self.hir.checks.get(&check) {
            self.mark_call(id);
        }
    }

    fn mark_call(&mut self, callee: FnId) {
        self.calls.push((callee, self.current));
        self.mark_fn(callee);
    }

    /// Notes that the current function calls one that is not known.
    fn mark_unknown_call(&mut self, abi: Abi) {
        self.panicking[self.current.0 as usize] |= abi.unwinds();
    }

    /// The functions that a panic can leave: those that call one of them.
    fn panicking(mut self) -> Vec<bool> {
        let Some(unwind) = self.hir.unwind else {
            return self.panicking;
        };
        self.calls.sort_unstable();
        self.calls.dedup();
        self.panicking[unwind.enter.0 as usize] = true;
        let ids = (0..self.panicking.len()).filter(|&i| self.panicking[i]);
        let mut queue: Vec<FnId> = ids.map(|i| FnId(i as u32)).collect();
        while let Some(id) = queue.pop() {
            if !self.hir.fns[id.0 as usize].head.call.abi.unwinds() {
                self.panicking[id.0 as usize] = false;
                continue;
            }
            let from = self.calls.partition_point(|c| c.0 < id);
            for &(_, caller) in self.calls[from..].iter().take_while(|c| c.0 == id) {
                if !core::mem::replace(&mut self.panicking[caller.0 as usize], true) {
                    queue.push(caller);
                }
            }
        }
        self.panicking
    }

    /// Marks what reports the failures of `op`.
    fn mark_operator(&mut self, op: BinOpKind) {
        use BinOpKind as B;
        let divides = matches!(op, B::Div | B::Rem);
        if divides {
            self.mark_check(Check::zero_divisor(op));
        }
        if divides
            || self.overflow_checks && matches!(op, B::Add | B::Sub | B::Mul | B::Shl | B::Shr)
        {
            self.mark_check(Check::overflow(op));
        }
    }

    fn mark_fn(&mut self, fid: FnId) {
        let idx = fid.0 as usize;
        if idx < self.fns.len() && !self.fns[idx] {
            self.fns[idx] = true;
            self.fn_queue.push(fid);
        }
    }

    fn mark_ext(&mut self, eid: ExternFnId) {
        let idx = eid.0 as usize;
        if idx < self.externs.len() {
            self.externs[idx] = true;
        }
    }

    fn mark_glo(&mut self, gid: GlobalId) {
        let idx = gid.0 as usize;
        if idx < self.globals.len() && !self.globals[idx] {
            self.globals[idx] = true;
            self.glo_queue.push(gid);
        }
    }

    fn mark_vt(&mut self, vid: VtableId) {
        let idx = vid.0 as usize;
        if idx < self.vtables.len() && !self.vtables[idx] {
            self.vtables[idx] = true;
            self.vt_queue.push(vid);
        }
    }

    fn visit_relocs(&mut self, relocs: &[HirReloc]) {
        for r in relocs {
            match r {
                HirReloc::Fn { target, .. } => self.mark_fn(*target),
                HirReloc::ExternFn { target, .. } => self.mark_ext(*target),
                HirReloc::Global { target, .. } => self.mark_glo(*target),
                HirReloc::Bytes { sub_relocs, .. } => self.visit_relocs(sub_relocs),
                HirReloc::Vtable { target, .. } => self.mark_vt(*target),
            }
        }
    }

    fn visit_part(&mut self, part: HirPart<'_>) {
        match part {
            HirPart::Expr(e) => self.visit_expr(e),
            HirPart::Block(b) => self.visit_block(b),
            HirPart::Pat(p) => self.visit_pat(p),
        }
    }

    fn visit_block(&mut self, b: &HirBlock) {
        b.each_part(&mut |part| self.visit_part(part));
    }

    fn visit_pat(&mut self, pat: &HirPat) {
        pat.walk(&mut |p| {
            if let HirPatKind::Overloaded { deref, .. } = p.kind {
                self.mark_call(deref);
            }
        });
    }

    fn visit_expr(&mut self, e: &HirExpr) {
        match &e.kind {
            HirExprKind::Binary { op, .. } | HirExprKind::CompoundAssign { op, .. } => {
                self.mark_operator(*op);
            }
            HirExprKind::Unary {
                op: UnaryOp::Neg, ..
            } if self.overflow_checks => self.mark_check(Check::NegOverflow),
            HirExprKind::Index { .. } => self.mark_check(Check::Bounds),
            _ => {}
        }
        match &e.kind {
            HirExprKind::FnRef(fid) => self.mark_fn(*fid),
            HirExprKind::ExternFnRef(eid) => self.mark_ext(*eid),
            HirExprKind::Global(gid) => self.mark_glo(*gid),
            HirExprKind::ConstBytes(cb) => self.visit_relocs(&cb.relocs),
            HirExprKind::UnsizeToDyn { vtable, .. } => self.mark_vt(*vtable),
            HirExprKind::CallDirect { callee, .. } => self.mark_call(*callee),
            HirExprKind::CallExtern { callee, .. } => {
                self.mark_ext(*callee);
                let f = &self.hir.extern_fns[callee.0 as usize];
                self.mark_unknown_call(f.call.abi);
            }
            HirExprKind::CallIndirect(call) => {
                let ty = self.hir.types.get(call.callee.ty);
                self.mark_unknown_call(match ty {
                    TypeKind::FnPtr(f) => f.call.abi,
                    _ => Abi::RUST,
                });
            }
            HirExprKind::DynMethodCall(call) => self.mark_unknown_call(call.abi),
            HirExprKind::DropDyn(_) => self.mark_unknown_call(Abi::RUST),
            HirExprKind::Await(aw) => match aw.poll_fn {
                Some(f) => self.mark_call(f),
                None => self.mark_unknown_call(Abi::RUST),
            },
            HirExprKind::Then(t) => {
                t.held.iter().for_each(|h| self.mark_fn(h.drop_fn));
            }
            HirExprKind::InlineAsm(asm) => self.mark_asm(&asm.sym_fns, &asm.sym_globals),
            HirExprKind::NakedAsm(na) => self.mark_asm(&na.sym_fns, &na.sym_globals),
            _ => {}
        }
        e.each_part(&mut |part| self.visit_part(part));
    }

    /// What assembly refers to.
    fn mark_asm(&mut self, fns: &[FnId], globals: &[GlobalId]) {
        for &fid in fns {
            self.asm_sym_fns.insert(fid);
            self.mark_fn(fid);
        }
        for &gid in globals {
            self.asm_sym_globals.insert(gid);
            self.mark_glo(gid);
        }
    }
}

fn compute_reachability(hir: &HirProgram, freestanding: bool) -> Reachability {
    let mut st = ReachState {
        hir,
        overflow_checks: false,
        current: FnId(0),
        calls: Vec::new(),
        panicking: vec![false; hir.fns.len()],
        fns: vec![false; hir.fns.len()],
        externs: vec![false; hir.extern_fns.len()],
        globals: vec![false; hir.globals.len()],
        vtables: vec![false; hir.vtables.len()],
        asm_sym_fns: alloc::collections::BTreeSet::new(),
        asm_sym_globals: alloc::collections::BTreeSet::new(),
        fn_queue: Vec::new(),
        glo_queue: Vec::new(),
        vt_queue: Vec::new(),
    };

    let is_builtin = |span: Span| hir.sources.origin(span) == Origin::Library;

    if let Some(ef) = hir.entry_fn {
        st.mark_fn(ef);
    }
    if let Some(ph) = hir.panic_handler {
        st.mark_fn(ph);
    }
    if let Some(u) = hir.unwind {
        let fns = [u.enter, u.resume, u.cannot_unwind, u.table];
        fns.into_iter().for_each(|f| st.mark_fn(f));
    }
    if freestanding && let Some(ga) = hir.global_allocator {
        st.mark_glo(ga.global);
        st.mark_fn(ga.alloc_fn);
        st.mark_fn(ga.dealloc_fn);
    }
    for ga in &hir.file_asm {
        for &fid in &ga.sym_fns {
            st.asm_sym_fns.insert(fid);
            st.mark_fn(fid);
        }
        for &gid in &ga.sym_globals {
            st.asm_sym_globals.insert(gid);
            st.mark_glo(gid);
        }
    }
    let is_lib = hir.entry_fn.is_none() && !freestanding && hir.panic_handler.is_none();
    for f in &hir.fns {
        if f.head.link_name.is_exported() || (is_lib && !is_builtin(f.span)) {
            st.mark_fn(f.id);
        }
    }
    if is_lib {
        for vt in &hir.vtables {
            st.mark_vt(vt.id);
        }
    }
    for g in &hir.globals {
        if g.is_root() || (is_lib && !g.is_extern() && !is_builtin(g.span)) {
            st.mark_glo(g.id);
        }
    }

    while !st.fn_queue.is_empty() || !st.glo_queue.is_empty() || !st.vt_queue.is_empty() {
        while let Some(fid) = st.fn_queue.pop() {
            let hfn = &hir.fns[fid.0 as usize];
            st.current = fid;
            st.overflow_checks = hir.overflow_checked.contains(&fid);
            if let Some(meta) = &hfn.async_meta {
                st.mark_check(Check::AsyncResumed);
                st.mark_check(Check::AsyncPanicked);
                st.mark_fn(meta.drop_fn);
                for ap in &meta.await_points {
                    if let Some(df) = ap.drop_fn {
                        st.mark_call(df);
                    }
                }
            }
            hfn.blocks().for_each(|b| st.visit_block(b));
        }
        while let Some(gid) = st.glo_queue.pop() {
            if let Some(HirGlobalInit::Bytes { relocs, .. }) = hir.globals[gid.0 as usize].init() {
                st.visit_relocs(relocs);
            }
        }
        while let Some(vid) = st.vt_queue.pop() {
            let vt = &hir.vtables[vid.0 as usize];
            if let Some(df) = vt.drop_fn {
                st.mark_fn(df);
            }
            for fid in vt.methods.iter().flatten() {
                st.mark_fn(*fid);
            }
            for svid in vt.super_vtables.iter().flatten() {
                st.mark_vt(*svid);
            }
        }
    }

    let take = core::mem::take::<Vec<bool>>;
    Reachability {
        fns: take(&mut st.fns),
        externs: take(&mut st.externs),
        globals: take(&mut st.globals),
        vtables: take(&mut st.vtables),
        asm_sym_fns: core::mem::take(&mut st.asm_sym_fns),
        asm_sym_globals: core::mem::take(&mut st.asm_sym_globals),
        panicking: st.panicking(),
    }
}
