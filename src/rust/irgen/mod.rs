//! Lowering concrete Rust HIR directly onto `badc::c5::program::Program` SSA IR.

pub mod abi;
mod builtins;
mod call;
mod cmp;
pub mod dwarf;
pub mod expr;
pub mod int128;
mod matching;
mod switch;
mod unwind;

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;

use crate::badc_codegen::abi_classify::{FlatField, ScalarKind};
use crate::badc_codegen::ir::{
    AggDesc, ArgWidths, FpMask, FunctionSsa, LoadKind, OnFrames, StoreKind,
};
use crate::badc_codegen::library_fns::LibraryFn;
use crate::badc_codegen::program::{
    Binding, CodeReloc, DataReloc, DylibSpec, ExportedFunction, ExternDataReloc, FrameTables,
    Program, VariableInfo,
};
use crate::badc_codegen::ssa::build::{CCallee, SsaBuilder};
use crate::badc_codegen::symbol::{Linkage, Symbol, SymbolClass};
use crate::badc_codegen::target::{CallConv, Target};
use crate::badc_codegen::types::{Ty, UNSIGNED_BIT, void_ty};
use crate::badc_codegen::{CExport, CODE_BASE};

use crate::rust::ast::{BinOpKind, UnaryOp};
use crate::rust::call_kind::Abi;
use crate::rust::hir::*;
use crate::rust::span::{LineCol, Origin, Place, SourceMap, Span};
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
    ctx.emit_frame_tables();
    ctx.lower_all_fns_consuming(&mut fn_bodies);
    ctx.emit_entry_wrapper();
    ctx.finish()
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct AbiParam {
    pub is_fp: bool,
    pub is_f32: bool,
    pub load: LoadKind,
    pub store: StoreKind,
}

impl AbiParam {
    fn integer(kind: FixedInt) -> Self {
        Self {
            is_fp: false,
            is_f32: false,
            load: load_int(kind),
            store: store_int(kind),
        }
    }

    fn float(kind: FloatKind) -> Self {
        let (load, store) = match kind {
            FloatKind::F32 => (LoadKind::F32, StoreKind::F32),
            FloatKind::F64 => (LoadKind::F64, StoreKind::F64),
        };
        Self {
            is_fp: true,
            is_f32: kind == FloatKind::F32,
            load,
            store,
        }
    }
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

/// The words of a vtable: the destructor, the size, the alignment, and then the methods.
pub(crate) const VTABLE_SIZE: u64 = 1;
pub(crate) const VTABLE_ALIGN: u64 = 2;
pub(crate) const VTABLE_HEAD: u64 = 3;

/// The initialized data that a relocation is in.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Image {
    Data,
    /// The first values of the thread-local objects.
    ThreadLocal,
}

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
    /// The offsets of objects, and their symbols if they have any. Equal constants are one.
    objects: crate::hash::HashMap<Rc<HirObject>, (i64, Option<u32>)>,
    /// The offsets of objects by the address, and the objects, which keeps it theirs.
    object_places: crate::hash::HashMap<*const HirObject, (i64, Rc<HirObject>)>,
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
    /// The entries of the tables of the frames, by the sections whose code they describe.
    frame_tables: Vec<(Option<String>, usize)>,
}

/// The number of the root file of the program among all files.
fn root_file(sources: &SourceMap) -> u32 {
    let all = sources.all();
    let own = all.iter().find(|s| s.origin == Origin::Own);
    let root = own.and_then(|s| sources.file(s.start));
    root.map_or(0, |(number, _)| number as u32)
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
            objects: crate::hash::HashMap::default(),
            object_places: crate::hash::HashMap::default(),
            locations: BTreeMap::new(),
            root_file: root_file(&hir.sources),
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

    /// The function `name` of the C library.
    pub(crate) fn c_function(&mut self, name: &str, sig: CSig<'_>) -> CCallee {
        if self.target.is_wasm() {
            let (params, ret) = self.wasm_signature(sig);
            let pc = self.wasm_import(name, None, (&params, ret, sig.is_variadic));
            return CCallee::prototyped(pc, &params, ret, sig.is_variadic, self.target);
        }
        if let Some(export) = self.target.c_library_binding(name) {
            return CCallee::Binding(self.ensure_binding(export.into(), name, Some(sig)));
        }
        let ret = c5_type_tag(&self.hir.types, sig.ret);
        let pc = self.ensure_extern_c_fn_pc(name, ret.unwrap_or_else(void_ty), sig.is_variadic);
        let fixed = sig.is_variadic.then_some(sig.params.len());
        CCallee::external(pc, fixed, ret, self.target)
    }

    /// The types of C with the parameters and the result that a function of WebAssembly has for
    /// the signature.
    fn wasm_signature(&self, sig: CSig<'_>) -> (Vec<i64>, i64) {
        let types = &self.hir.types;
        let abi = compute_abi_sig(types, self.target, Abi::C, sig.params, sig.ret);
        let scalar = |field: &FlatField| match (field.kind, field.size) {
            (ScalarKind::F32, _) => vec![Ty::Float as i64],
            (ScalarKind::F64, _) => vec![Ty::Double as i64],
            (_, 16) => vec![Ty::LongLong as i64; 2],
            (_, 8) => vec![Ty::LongLong as i64],
            _ => vec![Ty::Int as i64],
        };
        let params = abi.params.iter().zip(&abi.param_agg_descs);
        let params = params.flat_map(|(param, desc)| match (desc, param.load) {
            (Some(desc), _) => desc.fields.iter().flat_map(scalar).collect(),
            (None, LoadKind::F32) => vec![Ty::Float as i64],
            (None, LoadKind::F64) => vec![Ty::Double as i64],
            (None, LoadKind::I64) => vec![Ty::LongLong as i64],
            (None, _) => vec![Ty::Int as i64],
        });
        let ret = match (&abi.ret_abi, abi.ret_c5_tag) {
            (RustReturnAbi::Regs(desc), _) => scalar(&desc.fields[0])[0],
            (_, tag) => tag.unwrap_or_else(void_ty),
        };
        (params.collect(), ret)
    }

    /// The entry of a function that the link or, if it has the module `module`, the host gives a
    /// WebAssembly program. One symbol has one module.
    fn wasm_import(
        &mut self,
        symbol: &str,
        module: Option<&str>,
        (params, ret, is_variadic): (&[i64], i64, bool),
    ) -> usize {
        let name = module.map_or(String::from(symbol), |m| format!("{m}${symbol}"));
        let is_new = !self.extern_sym_pcs.contains_key(&name);
        let pc = self.ensure_extern_c_fn_pc(&name, ret, is_variadic);
        if let (true, Some(sym)) = (is_new, self.symbols.last_mut()) {
            sym.fn_type.params.types = params.to_vec();
            if let Some(module) = module {
                sym.wasm_import_module = Some(String::from(module));
                sym.wasm_import_name = Some(String::from(symbol));
            }
        }
        pc
    }

    /// The function `name` of the system's C library, which no header declares.
    fn undeclared_export(&self, name: &str) -> Export {
        let library = self.target.c_library_binding("malloc");
        let mut export = Export::from(library.expect("the C library has `malloc`"));
        export.symbol = match self.target {
            Target::MacOSAarch64 => format!("_{name}"),
            _ => String::from(name),
        };
        export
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

    /// The place of `expr` for the debug information: that of the method's name in a call.
    pub(crate) fn method_place(&self, expr: &HirExpr) -> Span {
        use HirExprKind::{CallDirect, CallExtern, DynMethodCall};
        let is_call = matches!(
            expr.kind,
            CallDirect { .. } | CallExtern { .. } | DynMethodCall(_)
        );
        let method = is_call.then(|| self.hir.method_places.get(&expr.span));
        method.flatten().copied().unwrap_or(expr.span)
    }

    /// The number of the file of `span` in the debug information, and the line there.
    pub(crate) fn place(&self, span: Span) -> Option<(u32, LineCol)> {
        let (index, at) = self.hir.sources.file(span.start())?;
        let index = index as u32;
        // The root file of the program is the first one.
        let file = match index.cmp(&self.root_file) {
            Ordering::Less => index + 1,
            Ordering::Equal => 0,
            Ordering::Greater => index,
        };
        Some((file, at))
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
            Some(Place { file, at }) => HirObject::location(&hir.types, ty, &file, at.line, at.col),
            None => HirObject::location(&hir.types, ty, "", 0, 0),
        };
        let off = self.place_of_object(&c);
        self.locations.insert(span.start(), off);
        off
    }

    /// The offset of an object in the data.
    pub(crate) fn place_of_object(&mut self, object: &Rc<HirObject>) -> i64 {
        let key = Rc::as_ptr(object);
        if let Some(&(off, _)) = self.object_places.get(&key) {
            return off;
        }
        let found = self.objects.get(object).map(|&(off, _)| off);
        let off = found.unwrap_or_else(|| {
            let HirData {
                bytes, addresses, ..
            } = &object.data;
            let is_const = !object.is_mutable && addresses.is_empty();
            // It can have the place of a string literal.
            let off = match is_const && object.align == 1 && !bytes.is_empty() {
                true => self.intern_bytes(bytes, false),
                false => self.alloc_data(bytes, object.align, is_const),
            };
            self.objects.insert(Rc::clone(object), (off, None));
            self.write_addresses(Image::Data, off, addresses);
            off
        });
        self.object_places.insert(key, (off, Rc::clone(object)));
        off
    }

    /// Writes the addresses in the object at `base` of `image`.
    fn write_addresses(&mut self, image: Image, base: i64, addresses: &[(usize, HirAddress)]) {
        for (offset, address) in addresses {
            let at = base + *offset as i64;
            match address {
                HirAddress::Global { id, addend } => {
                    let index = id.0 as usize;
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
                HirAddress::Object { object, addend } => {
                    let object = self.place_of_object(object);
                    self.point_to_data(image, at, object, *addend, None);
                }
                HirAddress::Fn(id) => {
                    if let Some(&pc) = self.fn_ent_pcs.get(id) {
                        self.point_to_code(image, at, pc);
                    }
                }
                HirAddress::ExternFn(id) => {
                    if let Some(&pc) = self.extern_fn_pcs.get(id) {
                        self.point_to_code(image, at, pc);
                    }
                }
                HirAddress::Vtable(id) => {
                    let object = self.vtable_offsets[id.0 as usize];
                    self.point_to_data(image, at, object, 0, None);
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
        let size = self.hir.types.word().bytes() as usize;
        data[at as usize..][..size].copy_from_slice(&value.to_le_bytes()[..size]);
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
        let word = self.hir.types.word().bytes() as usize;
        for vt in &vtables {
            if !self.reachable_vtables[vt.id.0 as usize] {
                continue;
            }
            let others = vt.methods.len() + vt.super_vtables.len();
            let mut bytes = vec![0u8; (VTABLE_HEAD as usize + others) * word];
            let types = &self.hir.types;
            for (at, value) in [
                (VTABLE_SIZE, types.size_of(vt.ty)),
                (VTABLE_ALIGN, types.align_of(vt.ty)),
            ] {
                let place = &mut bytes[at as usize * word..][..word];
                place.copy_from_slice(&value.to_le_bytes()[..word]);
            }
            // The symbol makes it a constant object, of which a section can hold just one.
            let off = self.alloc_data(&bytes, word, false);
            self.vtable_offsets[vt.id.0 as usize] = off;
            let mut sym = Symbol::named(format!("vtable.{}", vt.id.0));
            sym.class = SymbolClass::Glo as i64;
            sym.val = off;
            sym.data_byte_size = bytes.len() as i64;
            sym.data_align = word as i64;
            sym.defined_here = true;
            sym.has_initializer = true;
            sym.storage_is_const = true;
            sym.linkage = Linkage::Internal;
            self.symbols.push(sym);
        }
        for vt in &vtables {
            if !self.reachable_vtables[vt.id.0 as usize] {
                continue;
            }
            let off = self.vtable_offsets[vt.id.0 as usize];
            let function = |f: Option<FnId>| f.map(HirAddress::Fn);
            let methods = vt.methods.iter().map(|&m| function(m));
            let supers = vt.super_vtables.iter().map(|&v| v.map(HirAddress::Vtable));
            let words = methods.chain(supers).zip(VTABLE_HEAD as usize..);
            let words = core::iter::once((function(vt.drop_fn), 0)).chain(words);
            let addresses = words.filter_map(|(address, i)| Some((i * word, address?)));
            let addresses: Vec<_> = addresses.collect();
            self.write_addresses(Image::Data, off, &addresses);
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
                f.head.call.abi,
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

        self.predeclare_frame_tables();

        for ef in &self.hir.extern_fns {
            if !self.reachable_externs[ef.id.0 as usize] {
                continue;
            }
            let abi = compute_abi_sig(
                &self.hir.types,
                self.target,
                ef.call.abi,
                &ef.params,
                ef.ret,
            );
            self.extern_fn_abis.insert(ef.id, abi);
            let sig = CSig {
                params: &ef.params,
                ret: ef.ret,
                is_variadic: ef.call.is_variadic,
            };
            // The host has the functions of a module, whatever the program defines.
            let module = ef.import.wasm_module.as_deref();
            if module.is_none()
                && let Some(&local_pc) = exported_fn_pcs.get(ef.import.symbol.as_str())
            {
                self.extern_fn_pcs.insert(ef.id, local_pc);
                continue;
            }
            if self.target.is_wasm() {
                let (params, ret) = self.wasm_signature(sig);
                let sig = (&params[..], ret, sig.is_variadic);
                let pc = self.wasm_import(&ef.import.symbol, module, sig);
                self.extern_fn_pcs.insert(ef.id, pc);
                continue;
            }
            // The bundled library names the one of the system that has a function without a
            // declaration in C. Any other function is left to the link.
            let library = ef.import.library.as_ref();
            let library = library.filter(|_| ef.is_system && !self.freestanding);
            let library = library.map(|library| library.name.as_str());
            let symbol = &ef.import.symbol;
            let known = self.target.c_library_binding(symbol).filter(|e| !e.data);
            let export = match (library, known) {
                (Some(dll), _) if self.target.is_windows() => Some(Export {
                    dylib: String::from(dll),
                    path: format!("{dll}.dll"),
                    symbol: symbol.clone(),
                }),
                (_, Some(known)) => Some(Export::from(known)),
                (Some("c"), None) => Some(self.undeclared_export(symbol)),
                _ => None,
            };
            if let Some(export) = export {
                let binding = self.ensure_binding(export, &ef.import.symbol, Some(sig));
                self.extern_fn_bindings.insert(ef.id, binding);
            } else {
                let ret_tag = c5_type_tag(&self.hir.types, ef.ret).unwrap_or(Ty::Int as i64);
                let placeholder_pc =
                    self.ensure_extern_c_fn_pc(&ef.import.symbol, ret_tag, ef.call.is_variadic);
                self.extern_fn_pcs.insert(ef.id, placeholder_pc);
            }
        }
    }

    fn layout_globals(&mut self) {
        let mut to_write: Vec<(Image, i64, Rc<HirObject>)> = Vec::new();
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
            let object = match init {
                HirGlobalInit::Missing => panic!("the static `{}` has no value", g.name),
                HirGlobalInit::Zero => HirObject::fixed(&self.hir.types, g.ty, HirData::zero(sz)),
                HirGlobalInit::Value(object) => Rc::clone(object),
            };
            let HirData {
                bytes, addresses, ..
            } = &object.data;
            let is_const = if let Some(sec) = link_section {
                sec.starts_with("__TEXT,") && !g.is_mut && addresses.is_empty()
            } else {
                !g.is_mut && addresses.is_empty() && !self.hir.types.has_interior_mutability(g.ty)
            };
            if let &Placement::Startup { at_exit, priority } = placement {
                for (_, address) in addresses {
                    if let HirAddress::Fn(id) = address
                        && let Some(&pc) = self.fn_ent_pcs.get(id)
                        && let Some(hf) = self.hir.fns.get(id.0 as usize)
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
                self.tls_data.extend_from_slice(bytes);
                self.tls_init_size = self.tls_data.len();
                self.tls_align = self.tls_align.max(al);
                self.global_offsets[i] = Some(off);
                self.global_is_tls[i] = true;
                to_write.push((Image::ThreadLocal, off, object));
            } else {
                if g.is_made
                    && let Some(&(off, symbol)) = self.objects.get(&object)
                {
                    self.global_offsets[i] = Some(off);
                    self.global_sym_indices[i] = symbol;
                    continue;
                }
                let off = self.alloc_data(bytes, al, is_const);
                self.global_offsets[i] = Some(off);
                if !addresses.is_empty() {
                    to_write.push((Image::Data, off, Rc::clone(&object)));
                }
                if g.is_made {
                    let symbol = self.symbols.len() as u32;
                    self.objects.insert(object, (off, Some(symbol)));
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
        for (image, off, object) in to_write {
            self.write_addresses(image, off, &object.data.addresses);
        }
    }

    fn lower_fn(&mut self, f: &HirFn) {
        let frames = self.hir.frames.as_ref();
        let mut ssa = match frames {
            Some(frames) if frames.table == f.id => self.frame_table_fn(f),
            _ => expr::lower_fn(self, f),
        };
        set_head(&mut ssa, &f.head);
        ssa.on_frames = match self.hir.unwind {
            Some(u) if u.enter == f.id => OnFrames::Leaves,
            _ if frames.is_some_and(|frames| frames.save == f.id) => OnFrames::Finds,
            _ => OnFrames::Nothing,
        };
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
        widths.set(1, self.hir.types.word().bytes() as u32);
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
            let address = self.hir.types.word().unsigned();
            let p1 = b.param_ref(1, load_int(address));
            let addr = b.imm_data(off);
            b.store(addr, p1, store_int(address));
        }
    }

    fn finish(mut self) -> Program {
        // The code would treat a value of the type as one without a size.
        if let Some(ty) = self.hir.types.take_asked_early() {
            let name = self.hir.types.type_name(ty);
            panic!("the size of `{name}` was used before it was known");
        }
        let names = self.hir.frames.iter().flat_map(|frames| &frames.names);
        let names = names.filter(|(id, _)| self.reachable_fns[id.0 as usize]);
        let frames = FrameTables {
            tables: self.frame_tables.iter().map(|t| t.1).collect(),
            names: names
                .map(|(&id, name)| (self.entry_of(id), name.clone()))
                .collect(),
        };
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
            if let Some(lib) = ef
                .import
                .library
                .as_ref()
                .map(|library| library.name.as_str())
                && !lib.is_empty()
                && !lib.eq_ignore_ascii_case("c")
                && !default_libs.iter().any(|l| l == lib)
            {
                default_libs.push(String::from(lib));
            }
        }

        let source_files: Vec<String> = if self.debug_info {
            let mut files = self.hir.sources.files();
            files[..=self.root_file as usize].rotate_right(1);
            files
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
            frames,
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
    abi: Abi,
    param_tys: &[TypeId],
    ret_ty: TypeId,
) -> AbiSig {
    let conv = abi.conv();
    let target = target.abi_row(conv);
    let mut params = Vec::new();
    let mut param_agg_descs = Vec::new();
    let mut fp_mask = FpMask::EMPTY;
    let mut widths = ArgWidths::default();

    let mut push = |param: AbiParam, agg_desc: Option<AggDesc>| {
        let idx = params.len();
        if param.is_fp {
            fp_mask.set(idx);
        }
        widths.set(idx, param.load.bytes() as u32);
        params.push(param);
        param_agg_descs.push(agg_desc);
    };

    let abi_ret = types.unwrap_transparent_abi(ret_ty);
    let ret_abi = rust_return_abi(types, target, abi, abi_ret);
    let address = AbiParam::integer(types.word().unsigned());
    if ret_abi.is_out_ptr() {
        push(address, None);
    }
    for &pty in param_tys {
        if types.is_zero_sized(pty) {
            continue;
        }
        let abi_pty = types.unwrap_transparent_abi(pty);
        if types.is_aggregate(abi_pty) {
            push(address, rust_param_agg_desc(types, target, abi, abi_pty));
        } else if let Some(fk) = types.float_kind(abi_pty) {
            push(AbiParam::float(fk), None);
        } else {
            push(AbiParam::integer(register_int(types, abi_pty)), None);
        }
    }

    let (ret_is_fp, ret_c5_tag) =
        if types.is_zero_sized(ret_ty) || !matches!(ret_abi, RustReturnAbi::Scalar) {
            // The type of a function of WebAssembly tells that it has no result.
            (false, target.is_wasm().then(void_ty))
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

/// How a register gets an integer from memory. One of 128 bits has two registers.
pub(crate) fn load_int(kind: FixedInt) -> LoadKind {
    match kind {
        FixedInt::I8 => LoadKind::I8,
        FixedInt::U8 => LoadKind::U8,
        FixedInt::I16 => LoadKind::I16,
        FixedInt::U16 => LoadKind::U16,
        FixedInt::I32 => LoadKind::I32,
        FixedInt::U32 => LoadKind::U32,
        FixedInt::I64 | FixedInt::U64 | FixedInt::I128 | FixedInt::U128 => LoadKind::I64,
    }
}

/// How memory gets an integer from a register.
pub(crate) fn store_int(kind: FixedInt) -> StoreKind {
    match kind.bits() {
        8 => StoreKind::I8,
        16 => StoreKind::I16,
        32 => StoreKind::I32,
        _ => StoreKind::I64,
    }
}

/// The integer that a register holds for a value of the type, unless that is a floating-point
/// number. A value in memory has its address there.
pub(crate) fn register_int(types: &TypeTable, ty: TypeId) -> FixedInt {
    match types.get(ty) {
        TypeKind::Bool => FixedInt::U8,
        TypeKind::Char => FixedInt::U32,
        TypeKind::Int(k) => k.fixed(types.word()),
        TypeKind::Enum(e) => e.scalar().unwrap_or(types.word().unsigned()),
        _ => types.word().unsigned(),
    }
}

pub(crate) fn load_kind_for(types: &TypeTable, ty: TypeId) -> LoadKind {
    match types.float_kind(ty) {
        Some(FloatKind::F32) => LoadKind::F32,
        Some(FloatKind::F64) => LoadKind::F64,
        None => load_int(register_int(types, ty)),
    }
}

pub(crate) fn store_kind_for(types: &TypeTable, ty: TypeId) -> StoreKind {
    match types.float_kind(ty) {
        Some(FloatKind::F32) => StoreKind::F32,
        Some(FloatKind::F64) => StoreKind::F64,
        None => store_int(register_int(types, ty)),
    }
}

/// The type of C with the values of the integer type, unless that has 128 bits.
fn c_int_tag(kind: FixedInt) -> Option<i64> {
    let ty = match kind.bits() {
        8 => Ty::Char,
        16 => Ty::Short,
        32 => Ty::Int,
        64 => Ty::LongLong,
        _ => return None,
    };
    let sign = if kind.signed() { 0 } else { UNSIGNED_BIT };
    Some(ty as i64 | sign)
}

pub(crate) fn c5_type_tag(types: &TypeTable, ty: TypeId) -> Option<i64> {
    match types.get(ty) {
        TypeKind::Unit | TypeKind::Never => None,
        TypeKind::Enum(e) => c_int_tag(e.scalar()?),
        TypeKind::Bool | TypeKind::Char | TypeKind::Int(_) => c_int_tag(register_int(types, ty)),
        TypeKind::Float(FloatKind::F32) => Some(Ty::Float as i64),
        TypeKind::Float(FloatKind::F64) => Some(Ty::Double as i64),
        TypeKind::Ptr { .. } | TypeKind::Ref { .. } | TypeKind::FnPtr(_)
            if !types.is_fat_ptr(ty) =>
        {
            c_int_tag(types.word().unsigned())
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

    fn visit_data(&mut self, data: &HirData) {
        data.each_address(&mut |address| match address {
            HirAddress::Fn(id) => self.mark_fn(*id),
            HirAddress::ExternFn(id) => self.mark_ext(*id),
            HirAddress::Global { id, .. } => self.mark_glo(*id),
            HirAddress::Vtable(id) => self.mark_vt(*id),
            HirAddress::Object { .. } => {}
        });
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
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr,
            } if self.overflow_checks => {
                if matches!(self.hir.types.get(expr.ty), TypeKind::Ptr { .. }) {
                    for check in [Check::Misaligned, Check::NullAccess, Check::NullReference] {
                        self.mark_check(check);
                    }
                }
            }
            HirExprKind::Transmute(_) if self.overflow_checks => {
                self.mark_check(Check::InvalidEnum);
            }
            HirExprKind::Index { .. } => self.mark_check(Check::Bounds),
            _ => {}
        }
        match &e.kind {
            HirExprKind::FnRef(fid) => self.mark_fn(*fid),
            HirExprKind::ExternFnRef(eid) => self.mark_ext(*eid),
            HirExprKind::Global(gid) => self.mark_glo(*gid),
            HirExprKind::Value(object) => self.visit_data(&object.data),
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
            HirExprKind::Await(aw) => self.mark_call(aw.poll_fn),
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
        let fns = [u.enter, u.resume, u.cannot_unwind];
        fns.into_iter().for_each(|f| st.mark_fn(f));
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
            if let Some(HirGlobalInit::Value(object)) = hir.globals[gid.0 as usize].init() {
                st.visit_data(&object.data);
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
