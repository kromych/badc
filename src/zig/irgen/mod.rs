//! Lowering concrete Zig HIR directly onto `badc::badc_codegen::Program` SSA IR.

pub mod abi;
mod addr;
pub mod dwarf;
pub mod expr;
mod float_image;
mod panic;
pub mod wide_int;

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::badc_codegen::CODE_BASE;
use crate::badc_codegen::ir::{
    AggDesc, ArgWidths, BinOp, FpMask, FunctionSsa, LoadKind, StoreKind, ValueId,
};
use crate::badc_codegen::library_fns::LibraryFn;
use crate::badc_codegen::program::{
    AliasBind, CodeReloc, DataReloc, ExportedFunction, ExternDataReloc, FunctionAlias, Program,
    SymVisibility, VariableInfo,
};
use crate::badc_codegen::program::{Binding, DylibSpec};
use crate::badc_codegen::ssa::build::{CCallee, SsaBuilder};
use crate::badc_codegen::symbol::SymbolClass;
use crate::badc_codegen::symbol::{Linkage, Symbol};
use crate::badc_codegen::target::{CallConv, StdStream, Target};
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::{UNSIGNED_BIT, void_ty};

use crate::zig::diag::ZigError;
use crate::zig::hir::*;
use crate::zig::span::LineMap;
use crate::zig::types::*;

use self::abi::{ZigReturnAbi, zig_param_agg_desc, zig_return_abi};
use self::dwarf::DwarfBuilder;

#[derive(Debug, Clone, Default)]
pub struct LowerOptions {
    pub test_mode: bool,
}

/// The program, or the errors lowering found.
pub fn lower_to_program(
    hir: &HirProgram,
    target: Target,
    opts: LowerOptions,
) -> Result<Program, Vec<ZigError>> {
    let mut ctx = ModuleIrGen::new(hir, target, opts);
    ctx.register_typedefs();
    ctx.predeclare_fns();
    ctx.layout_globals();
    ctx.place_export_aliases();
    ctx.lower_all_fns();
    if !ctx.errors.is_empty() {
        return Err(ctx.errors);
    }
    ctx.emit_entry_wrapper();
    ctx.emit_panic_fn();
    Ok(ctx.finish())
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
    pub params: Vec<AbiParam>,
    pub param_agg_descs: Vec<Option<AggDesc>>,
    pub fp_mask: FpMask,
    pub widths: ArgWidths,
    pub extra_widths: Vec<u8>,
    pub ret_abi: ZigReturnAbi,
    pub ret_is_fp: bool,
    pub ret_c5_tag: Option<i64>,
    /// The convention whose ABI row placed the parameters and the result.
    pub conv: CallConv,
}

impl AbiSig {
    /// A variadic Windows ARM64 call passes even named homogeneous
    /// aggregates as integers, or by address when larger than two words.
    fn variadic(&mut self, target: Target) {
        if matches!(target.abi_row(self.conv), Target::PeAarch64(_)) {
            for slot in &mut self.param_agg_descs {
                if let Some(desc) = slot {
                    if desc.size > 16 {
                        *slot = None;
                    } else {
                        desc.homogeneous = None;
                    }
                }
            }
        }
    }
}

/// A library a binding names: its `#pragma dylib` name and its path.
pub(crate) type Library = (&'static str, &'static str);

pub(crate) struct ModuleIrGen<'a> {
    pub(crate) hir: &'a HirProgram,
    pub(crate) target: Target,
    pub(crate) test_mode: bool,
    pub(crate) dwarf: DwarfBuilder,
    pub(crate) line_maps: Vec<LineMap>,
    /// Each function's declaration name by its link name, for DWARF.
    pub(crate) debug_names: BTreeMap<String, String>,
    pub(crate) data: Vec<u8>,
    pub(crate) data_object_starts: Vec<i64>,
    pub(crate) const_data_ranges: Vec<(i64, i64)>,
    pub(crate) data_pad_ranges: Vec<(i64, i64)>,
    pub(crate) data_align_marks: Vec<(i64, i64)>,
    pub(crate) data_align: usize,
    pub(crate) data_relocs: Vec<DataReloc>,
    pub(crate) code_relocs: Vec<CodeReloc>,
    pub(crate) tls_data: Vec<u8>,
    pub(crate) tls_data_relocs: Vec<DataReloc>,
    pub(crate) tls_code_relocs: Vec<CodeReloc>,
    pub(crate) extern_data_relocs: Vec<ExternDataReloc>,
    pub(crate) tls_extern_data_relocs: Vec<ExternDataReloc>,
    pub(crate) tls_init_size: usize,
    pub(crate) tls_align: usize,
    pub(crate) global_offsets: Vec<Option<i64>>,
    pub(crate) global_is_tls: Vec<bool>,
    pub(crate) global_sym_indices: Vec<Option<u32>>,
    /// Anonymous constants by (read-only, bytes, alignment, relocations).
    pub(crate) const_blobs: BTreeMap<(bool, Vec<u8>, usize, Vec<HirReloc>), i64>,
    pub(crate) symbols: Vec<Symbol>,
    pub(crate) fn_ent_pcs: BTreeMap<FnId, usize>,
    pub(crate) fn_abis: BTreeMap<FnId, AbiSig>,
    pub(crate) extern_fn_bindings: BTreeMap<ExternFnId, i64>,
    pub(crate) extern_fn_pcs: BTreeMap<ExternFnId, usize>,
    pub(crate) extern_fn_abis: BTreeMap<ExternFnId, AbiSig>,
    pub(crate) extern_function_imports: Vec<(usize, String)>,
    pub(crate) next_ent_pc: usize,
    pub(crate) ssa_funcs: Vec<FunctionSsa>,
    pub(crate) bindings: Vec<(Library, Binding)>,
    pub(crate) binding_map: BTreeMap<String, i64>,
    pub(crate) exports: Vec<ExportedFunction>,
    pub(crate) exported_objects: Vec<String>,
    pub(crate) function_aliases: Vec<FunctionAlias>,
    pub(crate) entry_pc: usize,
    pub(crate) panic_fn: Option<usize>,
    tag_name_tables: BTreeMap<TypeId, Option<panic::TagNameTable>>,
    pub(crate) error_name_table: Option<(i64, usize)>,
    pub(crate) variables: Vec<VariableInfo>,
    pub(crate) errors: Vec<ZigError>,
    /// The naked functions a refused check was reported in.
    pub(crate) refused_fns: alloc::collections::BTreeSet<FnId>,
}

impl<'a> ModuleIrGen<'a> {
    fn new(hir: &'a HirProgram, target: Target, opts: LowerOptions) -> Self {
        let dwarf = DwarfBuilder::from_types(&hir.types);
        let line_maps: Vec<LineMap> = hir.debug_sources.iter().map(|(_, lm)| lm.clone()).collect();
        Self {
            hir,
            target,
            test_mode: opts.test_mode,
            dwarf,
            line_maps,
            debug_names: BTreeMap::new(),
            data: vec![0u8; crate::badc_codegen::layout::DATA_GUARD],
            data_object_starts: Vec::new(),
            const_data_ranges: Vec::new(),
            data_pad_ranges: Vec::new(),
            data_align_marks: Vec::new(),
            data_align: 8,
            data_relocs: Vec::new(),
            code_relocs: Vec::new(),
            tls_data: Vec::new(),
            tls_data_relocs: Vec::new(),
            tls_code_relocs: Vec::new(),
            extern_data_relocs: Vec::new(),
            tls_extern_data_relocs: Vec::new(),
            tls_init_size: 0,
            tls_align: 8,
            global_offsets: vec![None; hir.globals.len()],
            global_is_tls: vec![false; hir.globals.len()],
            global_sym_indices: vec![None; hir.globals.len()],
            const_blobs: BTreeMap::new(),
            symbols: Vec::new(),
            fn_ent_pcs: BTreeMap::new(),
            fn_abis: BTreeMap::new(),
            extern_fn_bindings: BTreeMap::new(),
            extern_fn_pcs: BTreeMap::new(),
            extern_fn_abis: BTreeMap::new(),
            extern_function_imports: Vec::new(),
            next_ent_pc: 1,
            ssa_funcs: Vec::new(),
            bindings: Vec::new(),
            binding_map: BTreeMap::new(),
            exports: Vec::new(),
            exported_objects: Vec::new(),
            function_aliases: Vec::new(),
            entry_pc: 0,
            panic_fn: None,
            tag_name_tables: BTreeMap::new(),
            error_name_table: None,
            variables: Vec::new(),
            errors: Vec::new(),
            refused_fns: alloc::collections::BTreeSet::new(),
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
        self.intern_const_blob(true, &key, 1, &[])
    }

    pub(crate) fn ensure_c_binding(&mut self, name: &str) -> CCallee {
        self.ensure_c_binding_ex(name, false, 0, Vec::new(), None)
    }

    pub(crate) fn ensure_c_binding_typed(
        &mut self,
        name: &str,
        param_tys: &[TypeId],
        ret_ty: TypeId,
        is_variadic: bool,
    ) -> CCallee {
        let (param_tags, ret_tag) = self.c_signature(param_tys, ret_ty);
        self.ensure_c_binding_ex(name, is_variadic, param_tags.len(), param_tags, ret_tag)
    }

    fn c_signature(&self, param_tys: &[TypeId], ret_ty: TypeId) -> (Vec<i64>, Option<i64>) {
        let param_tags: Vec<i64> = param_tys
            .iter()
            .filter(|&&t| !self.hir.types.is_zero_sized(t))
            .map(|&t| c5_type_tag(&self.hir.types, t).unwrap_or(Ty::LongLong as i64))
            .collect();
        (param_tags, c5_type_tag(&self.hir.types, ret_ty))
    }

    /// The C library function `name`: its binding where the target's headers
    /// bind it, else an external function the link takes from badc's C library.
    pub(crate) fn ensure_c_binding_ex(
        &mut self,
        name: &str,
        is_variadic: bool,
        fixed_args: usize,
        param_types: Vec<i64>,
        return_type_tag: Option<i64>,
    ) -> CCallee {
        if let Some(&idx) = self.binding_map.get(name) {
            return CCallee::Binding(idx);
        }
        let Some(export) = self.target.c_library_binding(name) else {
            let pc = self.extern_import_pc(name, return_type_tag.unwrap_or(Ty::Int as i64));
            if param_types.len() != fixed_args {
                let fixed = is_variadic.then_some(fixed_args);
                return CCallee::external(pc, fixed, return_type_tag, self.target);
            }
            let ret = return_type_tag.unwrap_or_else(void_ty);
            return CCallee::prototyped(pc, &param_types, ret, is_variadic, self.target);
        };
        let sig = (is_variadic, fixed_args, param_types, return_type_tag);
        CCallee::Binding(self.push_binding((export.dylib, export.path), name, export.symbol, sig))
    }

    /// A binding of the C library's data object `name`, where the target's
    /// headers bind one: the VM resolves a reference to it as the program's
    /// link does.
    pub(crate) fn ensure_c_data_binding(&mut self, name: &str) {
        if self.binding_map.contains_key(name) {
            return;
        }
        let Some(export) = self.target.c_library_binding(name).filter(|e| e.data) else {
            return;
        };
        let library = (export.dylib, export.path);
        let idx = self.push_binding(library, name, export.symbol, (false, 0, Vec::new(), None));
        self.bindings[idx as usize].1.is_data = true;
    }

    pub(crate) fn ptr_size(&self) -> usize {
        self.target.ptr_width_bytes()
    }

    pub(crate) fn ptr_load_kind(&self) -> LoadKind {
        if self.target.is_ilp32() {
            LoadKind::U32
        } else {
            LoadKind::I64
        }
    }

    pub(crate) fn ptr_store_kind(&self) -> StoreKind {
        if self.target.is_ilp32() {
            StoreKind::I32
        } else {
            StoreKind::I64
        }
    }

    fn push_ptr_word(&self, buf: &mut Vec<u8>, val: u64) {
        let psz = self.ptr_size();
        let bytes = val.to_le_bytes();
        buf.extend_from_slice(&bytes[..psz]);
    }

    /// The external symbol of the C library's data object `name`, shared
    /// with an `extern` variable of that name.
    fn c_data_symbol(&mut self, name: &str) -> u32 {
        if !self.target.is_wasm() {
            self.ensure_c_data_binding(name);
        }
        let found = (self.symbols.iter()).position(|s| {
            !s.defined_here && s.class == SymbolClass::Glo as i64 && s.link_name() == name
        });
        if let Some(i) = found {
            return i as u32;
        }
        let psz = self.ptr_size() as i64;
        let mut sym = Symbol::named(String::from(name));
        sym.class = SymbolClass::Glo as i64;
        sym.data_byte_size = psz;
        sym.data_align = psz;
        sym.defined_here = false;
        sym.linkage = Linkage::External;
        self.symbols.push(sym);
        self.symbols.len() as u32 - 1
    }

    /// The C library's `stdout` stream.
    fn emit_c_stdout(&mut self, b: &mut SsaBuilder) -> ValueId {
        match self.target.std_stream(1) {
            StdStream::Data(name) => {
                let addr = b.imm_data_extern(self.c_data_symbol(name));
                b.load(addr, self.ptr_load_kind())
            }
            StdStream::Array { func, offset } => {
                let ret = Some(Ty::LongLong as i64);
                let bind = self.ensure_c_binding_ex(func, false, 0, Vec::new(), ret);
                let base = b.call_c(bind, Vec::new(), FpMask::EMPTY, false);
                b.binop_imm(BinOp::Add, base, offset)
            }
        }
    }

    /// The DLL of the system that `extern "name"` names, if it has the function.
    #[cfg(feature = "linker")]
    fn system_dll(&self, ef: &HirExternFn) -> Option<Library> {
        use crate::badc_backend::linker::{NativeMachine, dll_with_function};
        let machine = match self.target {
            Target::WindowsX64 => NativeMachine::X86_64,
            Target::WindowsAarch64 => NativeMachine::Aarch64,
            _ => return None,
        };
        dll_with_function(ef.extern_lib.as_deref()?, &ef.link_name, machine)
    }

    /// Only the linker knows the DLLs of the system.
    #[cfg(not(feature = "linker"))]
    fn system_dll(&self, _: &HirExternFn) -> Option<Library> {
        None
    }

    /// A binding of kernel32.dll's `name`, for a Windows target.
    pub(crate) fn ensure_kernel32_binding(
        &mut self,
        name: &str,
        params: &[TypeId],
        ret: TypeId,
    ) -> CCallee {
        if let Some(&idx) = self.binding_map.get(name) {
            return CCallee::Binding(idx);
        }
        let tag = |m: &Self, t| c5_type_tag(&m.hir.types, t);
        let tags: Vec<i64> = params
            .iter()
            .map(|&t| tag(self, t).unwrap_or(Ty::LongLong as i64))
            .collect();
        let sig = (false, tags.len(), tags, tag(self, ret));
        CCallee::Binding(self.push_binding(("kernel32", "kernel32.dll"), name, name, sig))
    }

    fn push_binding(
        &mut self,
        lib: Library,
        name: &str,
        real_symbol: &str,
        (is_variadic, fixed_args, param_types, return_type_tag): (
            bool,
            usize,
            Vec<i64>,
            Option<i64>,
        ),
    ) -> i64 {
        let (is_var, fix) = match name {
            "printf" => (true, 1),
            "fprintf" | "sprintf" => (true, 2),
            "snprintf" => (true, 3),
            _ => (is_variadic, fixed_args),
        };
        let idx = self.bindings.len() as i64;
        self.bindings.push((
            lib,
            Binding {
                is_variadic: is_var,
                prototyped: true,
                fixed_args: fix,
                return_type_tag,
                param_types,
                local_name: String::from(name),
                real_symbol: String::from(real_symbol),
                is_data: false,
            },
        ));
        self.binding_map.insert(String::from(name), idx);
        idx
    }

    pub(crate) fn alloc_const_blob(
        &mut self,
        bytes: &[u8],
        align: usize,
        relocs: &[HirReloc],
    ) -> i64 {
        self.intern_const_blob(relocs.is_empty(), bytes, align, relocs)
    }

    /// An anonymous constant: equal values share one object, as Zig interns
    /// them, so two `&[_]u8{}` or two `"a"` compare equal as pointers.
    fn intern_const_blob(
        &mut self,
        is_const: bool,
        bytes: &[u8],
        align: usize,
        relocs: &[HirReloc],
    ) -> i64 {
        let key = (is_const, bytes.to_vec(), align, relocs.to_vec());
        if let Some(&off) = self.const_blobs.get(&key) {
            return off;
        }
        let off = self.alloc_data(bytes, align, is_const);
        self.apply_hir_relocs(false, off, relocs);
        self.const_blobs.insert(key, off);
        off
    }

    /// Resolves the address slots of an object at `base_off` in the data
    /// segment, or in the TLS template when `tls`.
    pub(crate) fn apply_hir_relocs(&mut self, tls: bool, base_off: i64, relocs: &[HirReloc]) {
        for r in relocs {
            let (slot_off, value) = match r {
                HirReloc::Global {
                    offset,
                    target,
                    addend,
                } => {
                    let (slot_off, t) = (base_off + *offset as i64, target.0 as usize);
                    // A thread-local variable has no address in the data segment.
                    debug_assert!(!self.global_is_tls[t]);
                    let Some(goff) = self.global_offsets[t] else {
                        debug_assert!(self.hir.globals[t].is_extern);
                        let r = ExternDataReloc {
                            data_offset: slot_off as u64,
                            symbol_name: self.hir.globals[t].link_name.clone(),
                            addend: *addend,
                        };
                        match tls {
                            true => self.tls_extern_data_relocs.push(r),
                            false => self.extern_data_relocs.push(r),
                        }
                        continue;
                    };
                    let target_off = goff + *addend;
                    let sym = self.global_sym_indices[t];
                    self.push_data_reloc(tls, slot_off, target_off, goff, sym);
                    (slot_off, target_off as u64)
                }
                HirReloc::Bytes {
                    offset,
                    bytes,
                    align,
                    addend,
                    sub_relocs,
                } => {
                    let blob_off = self.intern_const_blob(true, bytes, *align, sub_relocs);
                    let slot_off = base_off + (*offset as i64);
                    let target_off = blob_off + *addend;
                    self.push_data_reloc(tls, slot_off, target_off, blob_off, None);
                    (slot_off, target_off as u64)
                }
                HirReloc::Fn { offset, target } => {
                    let Some(&pc) = self.fn_ent_pcs.get(target) else {
                        continue;
                    };
                    let slot_off = base_off + (*offset as i64);
                    self.push_code_reloc(tls, slot_off, pc);
                    (slot_off, (CODE_BASE + pc) as u64)
                }
                HirReloc::ExternFn { offset, target } => {
                    if let Some(&pc) = self.extern_fn_pcs.get(target) {
                        self.push_code_reloc(tls, base_off + *offset as i64, pc);
                    }
                    continue;
                }
            };
            let psz = self.ptr_size();
            let buf = if tls {
                &mut self.tls_data
            } else {
                &mut self.data
            };
            let s = slot_off as usize;
            if s + psz <= buf.len() {
                let bytes = value.to_le_bytes();
                buf[s..s + psz].copy_from_slice(&bytes[..psz]);
            }
        }
    }

    fn push_data_reloc(
        &mut self,
        tls: bool,
        slot: i64,
        target: i64,
        anchor: i64,
        sym: Option<u32>,
    ) {
        let r = DataReloc {
            data_offset: slot as u64,
            target_offset: target as u64,
            target_anchor: anchor as u64,
            target_sym: sym,
        };
        match tls {
            true => self.tls_data_relocs.push(r),
            false => self.data_relocs.push(r),
        }
    }

    fn push_code_reloc(&mut self, tls: bool, slot: i64, pc: usize) {
        let r = CodeReloc {
            data_offset: slot as u64,
            target_ent_pc: pc as u64,
            addend: 0,
        };
        match tls {
            true => self.tls_code_relocs.push(r),
            false => self.code_relocs.push(r),
        }
    }

    pub(crate) fn ensure_error_name_table(&mut self) -> (i64, usize) {
        if let Some(t) = self.error_name_table {
            return t;
        }
        let psz = self.ptr_size();
        let stride = 2 * psz;
        let count = self.hir.errors.len();
        let mut buf = Vec::with_capacity((count + 1) * stride);
        let mut str_offs = Vec::with_capacity(count + 1);
        let unknown = b"(no error)";
        let uoff = self.intern_bytes(unknown, true);
        self.push_ptr_word(&mut buf, uoff as u64);
        self.push_ptr_word(&mut buf, unknown.len() as u64);
        str_offs.push(uoff);
        for ename in &self.hir.errors {
            let soff = self.intern_bytes(ename.as_bytes(), true);
            self.push_ptr_word(&mut buf, soff as u64);
            self.push_ptr_word(&mut buf, ename.len() as u64);
            str_offs.push(soff);
        }
        let toff = self.alloc_data(&buf, psz, false);
        for (i, soff) in str_offs.into_iter().enumerate() {
            self.data_relocs.push(DataReloc {
                data_offset: (toff + (i * stride) as i64) as u64,
                target_offset: soff as u64,
                target_anchor: soff as u64,
                target_sym: None,
            });
        }
        let res = (toff, count + 1);
        self.error_name_table = Some(res);
        res
    }

    fn register_typedefs(&mut self) {
        for (tid, name, ty) in self.dwarf.typedefs_to_declare(&self.hir.types) {
            let mut sym = Symbol::named(name);
            sym.class = SymbolClass::Typedef as i64;
            ty.apply_to_symbol(&mut sym);
            self.dwarf.bind_typedef(tid, self.symbols.len() as u32);
            self.symbols.push(sym);
        }
        self.dwarf.populate_struct_fields(&self.hir.types);
    }

    fn predeclare_fns(&mut self) {
        // Assign ent_pc and ABI signature to every defined HIR function.
        for f in &self.hir.fns {
            let pc = self.alloc_ent_pc();
            self.fn_ent_pcs.insert(f.id, pc);
            let param_tys: Vec<TypeId> = f.params.iter().map(|&(_, t)| t).collect();
            let conv = codegen_conv(f.callconv);
            let mut abi = compute_abi_sig(&self.hir.types, self.target, conv, &param_tys, f.ret);
            if f.is_varargs {
                abi.variadic(self.target);
            }
            self.fn_abis.insert(f.id, abi);

            if f.name != f.link_name {
                self.debug_names.insert(f.link_name.clone(), f.name.clone());
            }
            let mut sym = Symbol::named(f.link_name.clone());
            sym.class = SymbolClass::Fun as i64;
            sym.val = pc as i64;
            sym.defined_here = true;
            sym.fn_type.params.variadic = f.is_varargs;
            sym.type_ = self.dwarf.object_type(&self.hir.types, f.ret).tag;
            sym.linkage = if f.is_exported || f.link_name == ENTRY_NAME {
                Linkage::External
            } else {
                Linkage::Internal
            };
            apply_symbol_options(&mut sym, &f.sym);
            sym.code_align = f.align.map_or(0, |a| a as u32);
            self.symbols.push(sym);
            if f.is_exported {
                self.exports.push(ExportedFunction {
                    name: f.link_name.clone(),
                    ent_pc: pc,
                });
            }
        }

        // Predeclare extern functions: bindings of the names the target's
        // headers bind to its C library, or imports the link resolves.
        for ef in &self.hir.extern_fns {
            let conv = codegen_conv(ef.callconv);
            let abi = compute_abi_sig(&self.hir.types, self.target, conv, &ef.params, ef.ret);
            self.extern_fn_abis.insert(ef.id, abi);
            let export = self.target.c_library_binding(&ef.link_name);
            let export = export.map(|e| ((e.dylib, e.path), e.symbol));
            let export = export.or_else(|| Some((self.system_dll(ef)?, ef.link_name.as_str())));
            if let Some((library, symbol)) = export {
                let bidx = match self.binding_map.get(&ef.link_name) {
                    Some(&idx) => idx,
                    None => {
                        let (params, ret) = self.c_signature(&ef.params, ef.ret);
                        let sig = (ef.is_varargs, params.len(), params, ret);
                        self.push_binding(library, &ef.link_name, symbol, sig)
                    }
                };
                self.extern_fn_bindings.insert(ef.id, bidx);
            } else if self.target.is_wasm() {
                // `extern "mod"` names the module of a Wasm import.
                let module = (ef.extern_lib.as_deref())
                    .filter(|l| !l.is_empty() && !l.eq_ignore_ascii_case("c"));
                let (params, ret) = (&ef.params, ef.ret);
                let pc =
                    self.extern_import_pc_typed(&ef.link_name, params, ret, ef.is_varargs, module);
                self.extern_fn_pcs.insert(ef.id, pc);
            } else {
                let ret = c5_type_tag(&self.hir.types, ef.ret).unwrap_or(Ty::Int as i64);
                let pc = self.extern_import_pc(&ef.link_name, ret);
                self.extern_fn_pcs.insert(ef.id, pc);
            }
            let fun = SymbolClass::Fun as i64;
            let import = (self.symbols.iter_mut())
                .find(|s| !s.defined_here && s.class == fun && s.link_name() == ef.link_name);
            if let Some(s) = import.filter(|_| ef.sym != HirSymbolOptions::default()) {
                apply_symbol_options(s, &ef.sym);
            }
        }
    }

    /// The entry the link resolves to the external function `name`, of
    /// return type tag `ret`: one per name.
    pub(crate) fn extern_import_pc(&mut self, name: &str, ret: i64) -> usize {
        if let Some(&(pc, _)) = self.extern_function_imports.iter().find(|(_, n)| n == name) {
            return pc;
        }
        let pc = self.alloc_ent_pc();
        let mut sym = Symbol::named(String::from(name));
        sym.class = SymbolClass::Fun as i64;
        sym.val = pc as i64;
        sym.defined_here = false;
        sym.linkage = Linkage::External;
        sym.type_ = ret;
        self.symbols.push(sym);
        self.extern_function_imports.push((pc, String::from(name)));
        pc
    }

    pub(crate) fn extern_import_pc_typed(
        &mut self,
        name: &str,
        params: &[TypeId],
        ret: TypeId,
        is_varargs: bool,
        wasm_import_module: Option<&str>,
    ) -> usize {
        if let Some(&(pc, _)) = self.extern_function_imports.iter().find(|(_, n)| n == name) {
            return pc;
        }
        let pc = self.alloc_ent_pc();
        let abi = compute_abi_sig(&self.hir.types, self.target, CallConv::Target, params, ret);
        let mut sym = Symbol::named(String::from(name));
        sym.class = SymbolClass::Fun as i64;
        sym.val = pc as i64;
        sym.defined_here = false;
        sym.linkage = Linkage::External;
        sym.type_ = if self.hir.types.is_zero_sized(ret) || abi.ret_abi.is_out_ptr() {
            void_ty()
        } else {
            c5_type_tag(&self.hir.types, ret).unwrap_or(Ty::Int as i64)
        };
        let mut ptags = Vec::with_capacity(params.len() + usize::from(abi.ret_abi.is_out_ptr()));
        if abi.ret_abi.is_out_ptr() {
            ptags.push((Ty::Char as i64) + (Ty::Ptr as i64));
        }
        for &p in params {
            if self.hir.types.is_zero_sized(p) {
                continue;
            }
            let tag = if self.hir.types.is_aggregate(p) {
                (Ty::Char as i64) + (Ty::Ptr as i64)
            } else {
                c5_type_tag(&self.hir.types, p).unwrap_or(Ty::LongLong as i64)
            };
            ptags.push(tag);
        }
        sym.fn_type.params.types = ptags;
        sym.fn_type.params.variadic = is_varargs;
        sym.fn_type.params.prototyped = true;
        if let Some(m) = wasm_import_module {
            sym.wasm_import_module = Some(String::from(m));
            sym.wasm_import_name = Some(String::from(name));
        }
        self.symbols.push(sym);
        self.extern_function_imports.push((pc, String::from(name)));
        pc
    }

    /// A call of the C library function `name`, of the prototype `params`
    /// and `ret`. A typed call signature (Wasm) takes each argument at its
    /// parameter's width.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn emit_c_call(
        &mut self,
        b: &mut SsaBuilder,
        name: &str,
        params: &[TypeId],
        ret: TypeId,
        args: Vec<ValueId>,
        fp_mask: FpMask,
        widths_override: Option<ArgWidths>,
    ) -> ValueId {
        let ret_is_fp = (self.hir.types.float_bits(ret)).is_some_and(|bits| bits >= 32);
        let callee = self.ensure_c_binding_typed(name, params, ret, false);
        let c = b.c_call(callee, args, fp_mask, ret_is_fp);
        let widths = widths_override.or_else(|| {
            self.target.is_wasm().then(|| {
                let mut w = ArgWidths::default();
                for (i, &p) in params.iter().enumerate() {
                    w.set(i, self.hir.types.size_of(p).clamp(1, 8) as u32);
                }
                w
            })
        });
        if let Some(w) = widths {
            b.set_call_arg_widths(c.call, w);
        }
        c.value
    }

    /// A call of the C library's variadic `name` with `args`, none of them
    /// floating-point, of `widths`, the first `fixed` named
    /// ([`Self::ensure_c_binding_ex`]).
    pub(crate) fn call_libc_variadic(
        &mut self,
        b: &mut SsaBuilder,
        name: &str,
        args: Vec<u32>,
        fixed: usize,
        widths: ArgWidths,
    ) {
        let f = self.ensure_c_binding_ex(name, true, fixed, Vec::new(), Some(Ty::Int as i64));
        let c = b.c_call(f, args, FpMask::EMPTY, false);
        b.set_call_arg_widths(c.call, widths);
    }

    /// The bytes and relocations of global `g`'s object, `sz` bytes long.
    fn global_image(g: &HirGlobal, sz: usize) -> (Vec<u8>, Vec<HirReloc>) {
        let (mut bytes, relocs) = match &g.init {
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
        (bytes, relocs)
    }

    fn global_size_align(&self, g: &HirGlobal) -> (usize, usize) {
        let sz = self.hir.types.size_of(g.ty).max(1) as usize;
        let al = (g.align.unwrap_or_else(|| self.hir.types.align_of(g.ty))).max(1);
        (sz, al as usize)
    }

    /// Places the thread-local variables in the TLS template: the
    /// initialized ones, then the zero-filled ones past `tls_init_size`,
    /// which the image writers leave to `.tbss`.
    fn layout_tls(&mut self, deferred_relocs: &mut Vec<(bool, i64, Vec<HirReloc>)>) {
        let (mut init, mut zero) = (Vec::new(), Vec::new());
        for g in self
            .hir
            .globals
            .iter()
            .filter(|g| g.is_threadlocal && !g.is_extern)
        {
            let (sz, al) = self.global_size_align(g);
            let (bytes, relocs) = Self::global_image(g, sz);
            let is_zero = relocs.is_empty() && bytes.iter().all(|&b| b == 0);
            let part = if is_zero { &mut zero } else { &mut init };
            part.push((g.id.0 as usize, al, bytes, relocs));
        }
        for (i, al, bytes, relocs) in init {
            let off = self.place_tls(i, al);
            self.tls_data.extend_from_slice(&bytes);
            if !relocs.is_empty() {
                deferred_relocs.push((true, off, relocs));
            }
        }
        // The zero-filled part starts on its largest alignment, as `.tbss`
        // does, so each variable keeps its alignment within it.
        let tail_align = zero.iter().map(|z| z.1).max().unwrap_or(1);
        self.place_tls_end(tail_align);
        self.tls_init_size = self.tls_data.len();
        for (i, al, bytes, _) in zero {
            self.place_tls(i, al);
            self.tls_data.resize(self.tls_data.len() + bytes.len(), 0);
        }
    }

    fn place_tls_end(&mut self, al: usize) {
        let aligned = self.tls_data.len().next_multiple_of(al);
        self.tls_data.resize(aligned, 0);
        self.tls_align = self.tls_align.max(al);
    }

    /// Records thread-local `i` at the template's end aligned to `al`.
    fn place_tls(&mut self, i: usize, al: usize) -> i64 {
        self.place_tls_end(al);
        let off = self.tls_data.len() as i64;
        self.global_offsets[i] = Some(off);
        self.global_is_tls[i] = true;
        off
    }

    fn layout_globals(&mut self) {
        let mut deferred_relocs: Vec<(bool, i64, Vec<HirReloc>)> = Vec::new();
        self.layout_tls(&mut deferred_relocs);
        for g in &self.hir.globals {
            let i = g.id.0 as usize;
            let (sz, mut al) = self.global_size_align(g);
            // Prefer a vector boundary for large, mutable array definitions
            // without an explicit alignment. The pointee type keeps its ABI alignment.
            if !g.is_extern
                && !g.is_threadlocal
                && !g.is_const
                && g.align.is_none()
                && sz >= 16
                && matches!(self.hir.types.get(g.ty), TypeKind::Array(_))
            {
                al = al.max(16);
            }
            if g.is_extern {
                let sym_idx = self.symbols.len() as u32;
                let mut sym = Symbol::named(g.link_name.clone());
                sym.class = SymbolClass::Glo as i64;
                sym.data_byte_size = sz as i64;
                sym.data_align = al as i64;
                sym.defined_here = false;
                sym.linkage = Linkage::External;
                sym.is_thread_local = g.is_threadlocal;
                apply_symbol_options(&mut sym, &g.sym);
                self.symbols.push(sym);
                self.global_sym_indices[i] = Some(sym_idx);
                let from_libc =
                    (g.extern_lib.as_deref()).is_some_and(|l| l.eq_ignore_ascii_case("c"));
                if from_libc {
                    self.ensure_c_data_binding(&g.link_name);
                }
                continue;
            }
            if !g.is_threadlocal {
                let (bytes, relocs) = Self::global_image(g, sz);
                let is_const = g.is_const && relocs.is_empty();
                // An anonymous constant shares the object of an equal one; its
                // relocations are applied once all globals have offsets.
                let key = (is_const, bytes, al, relocs);
                match self.const_blobs.get(&key).filter(|_| g.is_anon) {
                    Some(&off) => self.global_offsets[i] = Some(off),
                    None => {
                        let off = self.alloc_data(&key.1, al, is_const);
                        self.global_offsets[i] = Some(off);
                        if !key.3.is_empty() {
                            deferred_relocs.push((false, off, key.3.clone()));
                        }
                        if g.is_anon {
                            self.const_blobs.insert(key, off);
                        }
                    }
                }
            }
            let off = self.global_offsets[i].unwrap_or(0);
            let sym_idx = self.symbols.len() as u32;
            let is_synthetic_file = self
                .hir
                .debug_sources
                .get(g.file.0 as usize)
                .is_some_and(|(path, _)| path.starts_with('<'));
            let is_artificial = g.name.starts_with("__") || is_synthetic_file;
            let mut sym = if is_artificial {
                Symbol::named(g.link_name.clone())
            } else {
                let mut s = Symbol::named(g.name.clone());
                s.asm_name = Some(g.link_name.clone());
                s
            };
            sym.artificial = is_artificial;
            sym.binding.decl_file = g.file.0;
            if let Some(lm) = self.line_maps.get(g.file.0 as usize) {
                sym.binding.decl_line = lm.line_col(g.span.start).line as usize;
            }
            sym.class = SymbolClass::Glo as i64;
            sym.val = off;
            self.dwarf
                .object_type(&self.hir.types, g.ty)
                .apply_to_symbol(&mut sym);
            sym.binding.decl_spelling.typedef = self.dwarf.spelling_typedef(&self.hir.types, g.ty);
            sym.data_byte_size = sz as i64;
            sym.data_align = al as i64;
            sym.defined_here = true;
            sym.has_initializer = true;
            sym.is_thread_local = g.is_threadlocal;
            sym.linkage = if g.is_exported {
                Linkage::External
            } else {
                Linkage::Internal
            };
            apply_symbol_options(&mut sym, &g.sym);
            self.symbols.push(sym);
            self.global_sym_indices[i] = Some(sym_idx);
            if g.is_exported {
                self.exported_objects.push(g.link_name.clone());
            }
        }
        for (tls, off, relocs) in deferred_relocs {
            self.apply_hir_relocs(tls, off, &relocs);
        }
    }

    /// Each further name `@export` gives a definition: a symbol of its own
    /// at the definition, as Zig emits one per export.
    fn place_export_aliases(&mut self) {
        for a in &self.hir.export_aliases {
            let (mut sym, target) = match a.target {
                HirExportTarget::Fn(fid) => {
                    let pc = self.fn_ent_pcs[&fid];
                    let mut sym = Symbol::named(a.name.clone());
                    sym.class = SymbolClass::Fun as i64;
                    sym.val = pc as i64;
                    sym.defined_here = true;
                    let name = a.name.clone();
                    self.exports.push(ExportedFunction { name, ent_pc: pc });
                    (sym, Some(self.hir.fns[fid.0 as usize].link_name.clone()))
                }
                HirExportTarget::Global(gid) => {
                    let Some(t) = self.global_sym_indices[gid.0 as usize] else {
                        continue;
                    };
                    let mut sym = self.symbols[t as usize].clone();
                    sym.name = a.name.clone();
                    sym.asm_name = None;
                    sym.artificial = true;
                    self.exported_objects.push(a.name.clone());
                    (sym, None)
                }
            };
            sym.is_alias = true;
            sym.linkage = Linkage::External;
            apply_symbol_options(&mut sym, &a.sym);
            // The name is at the definition, in its section.
            sym.section_name = match a.target {
                HirExportTarget::Fn(fid) => self.hir.fns[fid.0 as usize].sym.section.clone(),
                HirExportTarget::Global(gid) => {
                    self.hir.globals[gid.0 as usize].sym.section.clone()
                }
            };
            self.symbols.push(sym);
            if let Some(target) = target {
                self.function_aliases.push(FunctionAlias {
                    name: a.name.clone(),
                    target,
                    bind: if a.sym.weak {
                        AliasBind::Weak
                    } else {
                        AliasBind::Global
                    },
                    addend: 0,
                });
            }
        }
    }

    fn lower_all_fns(&mut self) {
        // Skip the per-body walk when there are no volatile pointers.
        let types = &self.hir.types;
        let check_volatile = (0..types.len())
            .any(|i| matches!(types.get(TypeId(i as u32)), TypeKind::Pointer(p) if p.is_volatile));
        for f in &self.hir.fns {
            let ssa = expr::lower_fn(self, f, check_volatile);
            self.ssa_funcs.push(ssa);
        }
    }

    fn emit_entry_wrapper(&mut self) {
        if self.test_mode {
            self.emit_test_runner();
            return;
        }
        // The function of `std.start`, or a `main` that the program exports,
        // is the entry point itself.
        if let Some(f) = (self.hir.fns.iter()).find(|f| f.link_name == ENTRY_NAME) {
            self.entry_pc = self.fn_ent_pcs[&f.id];
            return;
        }
        let Some(entry_fid) = self.hir.entry_fn else {
            return;
        };
        let entry_f = &self.hir.fns[entry_fid.0 as usize];
        let target_pc = self.fn_ent_pcs[&entry_fid];
        let abi = self.fn_abis[&entry_fid].clone();

        let wrapper_pc = self.alloc_ent_pc();
        self.entry_pc = wrapper_pc;
        let mut sym = Symbol::named(String::from(ENTRY_NAME));
        sym.class = SymbolClass::Fun as i64;
        sym.val = wrapper_pc as i64;
        sym.defined_here = true;
        sym.linkage = Linkage::External;
        self.symbols.push(sym);

        let ptr_w = self.ptr_size() as u32;
        let mut b = SsaBuilder::with_movable_slots(wrapper_pc, 2, false, 0);
        b.set_name(String::from(ENTRY_NAME));
        let mut widths = ArgWidths::default();
        widths.set(0, 4);
        widths.set(1, ptr_w);
        b.set_param_widths(widths);
        b.set_ret_type_tag(Ty::Int as i64, self.target);

        let mut call_args = Vec::new();
        let mut call_widths = ArgWidths::default();
        let mut ret_slot = None;
        if abi.ret_abi.is_out_ptr() {
            let sz = self.hir.types.size_of(entry_f.ret).max(8) as i64;
            let al = self.hir.types.align_of(entry_f.ret).max(8) as i64;
            let slot = b.alloc_synthetic_struct(sz, al);
            call_args.push(b.local_addr(slot));
            call_widths.set(0, ptr_w);
            ret_slot = Some(slot);
        }
        let n_args = call_args.len();
        let call_v = b.call(
            target_pc,
            call_args,
            n_args,
            abi.ret_is_fp,
            abi.fp_mask,
            CallConv::Target,
        );
        b.set_call_arg_widths(call_v, call_widths);
        if let Some(tag) = abi.ret_c5_tag {
            b.set_call_ret_type_tag(call_v, Some(tag));
        }
        if let Some(os) = ret_slot
            && abi.ret_abi.is_out_ptr()
        {
            b.set_call_out_slot(call_v, os);
        }
        if let Some(desc) = abi.ret_abi.agg_desc() {
            let sz = self.hir.types.size_of(entry_f.ret).max(8) as i64;
            let al = self.hir.types.align_of(entry_f.ret).max(8) as i64;
            let slot = b.alloc_synthetic_struct(sz, al);
            let idx = b.intern_agg_desc(desc.clone());
            b.set_call_ret_agg(call_v, idx, slot);
            ret_slot = Some(slot);
        }

        let exit_code = match self.hir.types.get(entry_f.ret).clone() {
            TypeKind::Void => b.imm(0),
            TypeKind::Int { .. } => call_v,
            TypeKind::ErrorUnion { payload, .. } => {
                let err_val = if self.hir.types.is_zero_sized(payload) {
                    b.binop_imm(BinOp::And, call_v, 0xffff)
                } else {
                    let slot = ret_slot.unwrap();
                    let addr = b.local_addr(slot);
                    b.load(addr, LoadKind::U16)
                };
                let is_err = b.binop_imm(BinOp::Ne, err_val, 0);
                let bb_err = b.new_block();
                let bb_ok = b.new_block();
                b.branch_nonzero(is_err, bb_err, bb_ok);

                b.switch_to(bb_err);
                let one = b.imm(1);
                b.return_(one);

                b.switch_to(bb_ok);
                if matches!(self.hir.types.get(payload), TypeKind::Int { .. }) {
                    let slot = ret_slot.unwrap();
                    let poff = self.hir.types.error_union_payload_offset(payload) as i64;
                    let base = b.local_addr(slot);
                    let paddr = b.binop_imm(BinOp::Add, base, poff);
                    b.load(paddr, load_kind_for(&self.hir.types, payload))
                } else {
                    b.imm(0)
                }
            }
            _ => b.imm(0),
        };
        b.return_(exit_code);
        b.place_region_members();
        b.set_end_pc(wrapper_pc + 1);
        self.ssa_funcs.push(b.finish());
    }

    fn emit_test_runner(&mut self) {
        let wrapper_pc = self.alloc_ent_pc();
        self.entry_pc = wrapper_pc;
        let mut sym = Symbol::named(String::from(ENTRY_NAME));
        sym.class = SymbolClass::Fun as i64;
        sym.val = wrapper_pc as i64;
        sym.defined_here = true;
        sym.linkage = Linkage::External;
        self.symbols.push(sym);

        let total = self.hir.tests.len();

        let ptr_w = self.ptr_size() as u32;
        let mut b = SsaBuilder::with_movable_slots(wrapper_pc, 2, false, 0);
        b.set_name(String::from(ENTRY_NAME));
        let mut widths = ArgWidths::default();
        widths.set(0, 4);
        widths.set(1, ptr_w);
        b.set_param_widths(widths);
        b.set_ret_type_tag(Ty::Int as i64, self.target);

        let fail_slot = b.alloc_synthetic_local();
        let skip_slot = b.alloc_synthetic_local();
        let zero = b.imm(0);
        b.store_local(fail_slot, zero, StoreKind::I64);
        b.store_local(skip_slot, zero, StoreKind::I64);
        let skip_code = self
            .hir
            .errors
            .iter()
            .position(|e| e == "SkipZigTest")
            .map(|i| i as i64 + 1);

        let pass_fmt = self.intern_bytes(b"[PASS] %s\n", true);
        let fail_fmt = self.intern_bytes(b"[FAIL] %s (error code %u)\n", true);
        let skip_fmt = self.intern_bytes(b"[SKIP] %s\n", true);
        let summary_fmt = self.intern_bytes(b"zig tests: %lld/%lld passed, %lld skipped\n", true);

        let tests: Vec<(String, FnId)> = self
            .hir
            .tests
            .iter()
            .map(|t| (t.name.clone(), t.fn_id))
            .collect();

        for (tname, fid) in tests {
            let tpc = self.fn_ent_pcs[&fid];
            let name_off = self.intern_bytes(tname.as_bytes(), true);
            let res = b.call(tpc, Vec::new(), 0, false, FpMask::EMPTY, CallConv::Target);
            b.set_call_ret_type_tag(res, Some((Ty::Short as i64) | UNSIGNED_BIT));
            let err_code = b.binop_imm(BinOp::And, res, 0xffff);
            let is_err = b.binop_imm(BinOp::Ne, err_code, 0);
            let bb_fail = b.new_block();
            let bb_pass = b.new_block();
            let bb_next = b.new_block();
            b.branch_nonzero(is_err, bb_fail, bb_pass);

            if let Some(code) = skip_code {
                let bb_skip = b.new_block();
                let bb_real_fail = b.new_block();
                b.switch_to(bb_fail);
                let is_skip = b.binop_imm(BinOp::Eq, err_code, code);
                b.branch_nonzero(is_skip, bb_skip, bb_real_fail);
                b.switch_to(bb_skip);
                let cur_skip = b.load_local(skip_slot, LoadKind::I64);
                let next_skip = b.binop_imm(BinOp::Add, cur_skip, 1);
                b.store_local(skip_slot, next_skip, StoreKind::I64);
                let s_fmt = b.imm_data(skip_fmt);
                let s_name = b.imm_data(name_off);
                let mut sw = ArgWidths::default();
                sw.set(0, ptr_w);
                sw.set(1, ptr_w);
                self.call_libc_variadic(&mut b, "printf", vec![s_fmt, s_name], 1, sw);
                b.jmp(bb_next);
                b.switch_to(bb_real_fail);
            } else {
                b.switch_to(bb_fail);
            }
            let cur_fail = b.load_local(fail_slot, LoadKind::I64);
            let next_fail = b.binop_imm(BinOp::Add, cur_fail, 1);
            b.store_local(fail_slot, next_fail, StoreKind::I64);
            let f_fmt = b.imm_data(fail_fmt);
            let f_name = b.imm_data(name_off);
            let mut fw = ArgWidths::default();
            fw.set(0, ptr_w);
            fw.set(1, ptr_w);
            fw.set(2, 4);
            let args = vec![f_fmt, f_name, err_code];
            self.call_libc_variadic(&mut b, "printf", args, 1, fw);
            b.jmp(bb_next);

            b.switch_to(bb_pass);
            let p_fmt = b.imm_data(pass_fmt);
            let p_name = b.imm_data(name_off);
            let mut pw = ArgWidths::default();
            pw.set(0, ptr_w);
            pw.set(1, ptr_w);
            self.call_libc_variadic(&mut b, "printf", vec![p_fmt, p_name], 1, pw);
            b.jmp(bb_next);

            // The runner's lines reach `stdout` before the next test runs. A
            // walk of every stream would contend with the other programs a
            // JIT process runs.
            b.switch_to(bb_next);
            let out = self.emit_c_stdout(&mut b);
            let mut flw = ArgWidths::default();
            flw.set(0, ptr_w);
            let _ = self.emit_c_call(
                &mut b,
                "fflush",
                &[TypeId::USIZE],
                TypeId::I32,
                vec![out],
                FpMask::EMPTY,
                Some(flw),
            );
        }

        let failed = b.load_local(fail_slot, LoadKind::I64);
        let skipped = b.load_local(skip_slot, LoadKind::I64);
        let all_v = b.imm(total as i64);
        let tot_v = b.binop(BinOp::Sub, all_v, skipped);
        let passed = b.binop(BinOp::Sub, tot_v, failed);
        let s_fmt = b.imm_data(summary_fmt);
        let mut sw = ArgWidths::default();
        sw.set(0, ptr_w);
        sw.set(1, 8);
        sw.set(2, 8);
        sw.set(3, 8);
        let args = vec![s_fmt, passed, tot_v, skipped];
        self.call_libc_variadic(&mut b, "printf", args, 1, sw);

        let any_fail = b.binop_imm(BinOp::Ne, failed, 0);
        b.return_(any_fail);
        b.place_region_members();
        b.set_end_pc(wrapper_pc + 1);
        self.ssa_funcs.push(b.finish());
    }

    fn finish(self) -> Program {
        // A binding's flat index is its position across the DylibSpecs, so
        // each run of bindings into one library is a spec of its own.
        let mut dylibs: Vec<DylibSpec> = Vec::new();
        for ((name, path), binding) in self.bindings {
            match dylibs.last_mut() {
                Some(last) if last.path == path => last.bindings.push(binding),
                _ => dylibs.push(DylibSpec {
                    name: String::from(name),
                    path: String::from(path),
                    bindings: vec![binding],
                    own_header: false,
                }),
            }
        }

        let mut default_libs: Vec<String> = Vec::new();
        for ef in &self.hir.extern_fns {
            if let Some(lib) = ef.extern_lib.as_deref()
                && !lib.is_empty()
                && !lib.eq_ignore_ascii_case("c")
                && !default_libs.iter().any(|l| l == lib)
            {
                default_libs.push(String::from(lib));
            }
        }
        let source_files: Vec<String> = if self.hir.debug_sources.is_empty() {
            vec![String::from("<zig>")]
        } else {
            self.hir
                .debug_sources
                .iter()
                .map(|(n, _)| n.clone())
                .collect()
        };
        let source_path = source_files.first().cloned().unwrap_or_default();
        let entry_name = if self.entry_pc != 0 {
            Some(String::from(ENTRY_NAME))
        } else {
            None
        };

        Program {
            target: self.target,
            strict_align: false,
            data: self.data,
            file_asm: Vec::new(),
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
            frames: Default::default(),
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
            dwarf_language: crate::badc_codegen::program::DW_LANG_ZIG,
            debug_names: self.debug_names,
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
            freestanding: false,
            library_fns: LibraryFn::ALL.to_vec(),
            x86_features: crate::badc_codegen::X86Features::NONE,
            no_fp_regs: false,
            wasm_simd128: false,
            subsystem: None,
            bodies: crate::badc_codegen::ssa::bodies::Bodies::new(
                crate::badc_codegen::ssa::bodies::SsaBodies(self.ssa_funcs),
            ),
            symbols: self.symbols,
            extern_function_imports: self.extern_function_imports,
            init_funcs: Vec::new(),
            function_aliases: self.function_aliases,
        }
    }
}

/// States on `sym` the binding, visibility, and section `o` gives.
fn apply_symbol_options(sym: &mut Symbol, o: &HirSymbolOptions) {
    sym.is_weak = o.weak;
    sym.visibility = match o.visibility {
        HirVisibility::Default => None,
        HirVisibility::Hidden => Some(SymVisibility::Hidden),
        HirVisibility::Protected => Some(SymVisibility::Protected),
    };
    sym.visibility_stated = sym.visibility.is_some();
    sym.section_name = o.section.clone();
    sym.dllimport = o.dll_import;
}

/// The code generator's convention for `cc`: an x86-64 convention other
/// than the target's C one selects the other x86-64 target's ABI row.
pub(crate) fn codegen_conv(cc: CallConvKind) -> CallConv {
    match cc {
        CallConvKind::X86_64Win => CallConv::Ms,
        CallConvKind::X86_64Sysv => CallConv::SysV,
        _ => CallConv::Target,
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
    let ptr_w = target.ptr_width_bytes() as u32;
    let ptr_lk = if target.is_ilp32() {
        LoadKind::U32
    } else {
        LoadKind::I64
    };
    let ptr_sk = if target.is_ilp32() {
        StoreKind::I32
    } else {
        StoreKind::I64
    };
    let mut params = Vec::new();
    let mut param_agg_descs = Vec::new();
    let mut fp_mask = FpMask::EMPTY;
    let mut widths = ArgWidths::default();
    let mut extra_widths = Vec::new();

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
        if idx < 64 {
            widths.set(idx, bytes);
        } else {
            extra_widths.push(bytes as u8);
        }
        params.push(AbiParam {
            is_fp,
            is_f32,
            load,
            store,
        });
        param_agg_descs.push(agg_desc);
    };

    let ret_abi = zig_return_abi(types, target, ret_ty);
    if ret_abi.is_out_ptr() {
        push(false, false, ptr_lk, ptr_sk, ptr_w, None);
    }
    for &pty in param_tys {
        if types.is_zero_sized(pty) {
            continue;
        }
        if types.is_aggregate(pty) {
            let desc = zig_param_agg_desc(types, target, pty);
            push(false, false, ptr_lk, ptr_sk, ptr_w, desc);
        } else if let Some(fb) = types.float_bits(pty) {
            // An `f16` rides in the low bits of an `f32` register.
            let is_f32 = fb <= 32;
            let load = if is_f32 { LoadKind::F32 } else { LoadKind::F64 };
            let store = if is_f32 {
                StoreKind::F32
            } else {
                StoreKind::F64
            };
            push(true, is_f32, load, store, u32::from(fb / 8), None);
        } else {
            let lk = load_kind_for(types, pty);
            let sk = store_kind_for(types, pty);
            push(false, false, lk, sk, lk.bytes() as u32, None);
        }
    }

    let (ret_is_fp, ret_c5_tag) = if types.is_zero_sized(ret_ty) || ret_abi.is_out_ptr() {
        (false, Some(void_ty()))
    } else if !matches!(ret_abi, ZigReturnAbi::Scalar) {
        (false, None)
    } else if let Some(fb) = types.float_bits(ret_ty) {
        if fb <= 32 {
            (true, Some(Ty::Float as i64))
        } else {
            (true, Some(Ty::Double as i64))
        }
    } else {
        (false, c5_type_tag(types, ret_ty))
    };

    AbiSig {
        params,
        param_agg_descs,
        fp_mask,
        widths,
        extra_widths,
        ret_abi,
        ret_is_fp,
        ret_c5_tag,
        conv,
    }
}

pub(crate) fn load_kind_for(types: &TypeTable, ty: TypeId) -> LoadKind {
    match types.get(ty) {
        TypeKind::Bool => LoadKind::U8,
        TypeKind::AnyError | TypeKind::ErrorSet(_) => LoadKind::U16,
        TypeKind::Optional(c) if types.optional_null_is_zero(*c) => load_kind_for(types, *c),
        TypeKind::ErrorUnion { payload, .. } if types.is_zero_sized(*payload) => LoadKind::U16,
        TypeKind::Enum(e) => load_kind_for(types, e.backing_ty),
        TypeKind::Int { signed, bits } => match (*signed, *bits) {
            (_, 0) => LoadKind::U8,
            (true, 1..=8) => LoadKind::I8,
            (false, 1..=8) => LoadKind::U8,
            (true, 9..=16) => LoadKind::I16,
            (false, 9..=16) => LoadKind::U16,
            (true, 17..=32) => LoadKind::I32,
            (false, 17..=32) => LoadKind::U32,
            _ => LoadKind::I64,
        },
        TypeKind::Float { bits: 16 } => LoadKind::U16,
        TypeKind::Float { bits: 32 } => LoadKind::F32,
        TypeKind::Float { bits: 64 } => LoadKind::F64,
        TypeKind::Pointer(_) => {
            if types.target.is_ilp32() {
                LoadKind::U32
            } else {
                LoadKind::I64
            }
        }
        _ => LoadKind::I64,
    }
}

pub(crate) fn store_kind_for(types: &TypeTable, ty: TypeId) -> StoreKind {
    match types.get(ty) {
        TypeKind::Bool => StoreKind::I8,
        TypeKind::AnyError | TypeKind::ErrorSet(_) => StoreKind::I16,
        TypeKind::Optional(c) if types.optional_null_is_zero(*c) => store_kind_for(types, *c),
        TypeKind::ErrorUnion { payload, .. } if types.is_zero_sized(*payload) => StoreKind::I16,
        TypeKind::Enum(e) => store_kind_for(types, e.backing_ty),
        TypeKind::Int { bits, .. } => match *bits {
            0..=8 => StoreKind::I8,
            9..=16 => StoreKind::I16,
            17..=32 => StoreKind::I32,
            _ => StoreKind::I64,
        },
        TypeKind::Float { bits: 16 } => StoreKind::I16,
        TypeKind::Float { bits: 32 } => StoreKind::F32,
        TypeKind::Float { bits: 64 } => StoreKind::F64,
        TypeKind::Pointer(_) => {
            if types.target.is_ilp32() {
                StoreKind::I32
            } else {
                StoreKind::I64
            }
        }
        _ => StoreKind::I64,
    }
}

pub(crate) fn c5_type_tag(types: &TypeTable, ty: TypeId) -> Option<i64> {
    match types.get(ty) {
        TypeKind::Void | TypeKind::NoReturn => None,
        TypeKind::Bool => Some((Ty::Char as i64) | UNSIGNED_BIT),
        TypeKind::AnyError | TypeKind::ErrorSet(_) => Some((Ty::Short as i64) | UNSIGNED_BIT),
        TypeKind::Optional(c) if types.optional_null_is_zero(*c) => c5_type_tag(types, *c),
        TypeKind::ErrorUnion { payload, .. } if types.is_zero_sized(*payload) => {
            Some((Ty::Short as i64) | UNSIGNED_BIT)
        }
        TypeKind::Enum(e) => c5_type_tag(types, e.backing_ty),
        TypeKind::Int { signed, bits } => match (*signed, *bits) {
            (_, 0) => None,
            (true, 1..=8) => Some(Ty::Char as i64),
            (false, 1..=8) => Some((Ty::Char as i64) | UNSIGNED_BIT),
            (true, 9..=16) => Some(Ty::Short as i64),
            (false, 9..=16) => Some((Ty::Short as i64) | UNSIGNED_BIT),
            (true, 17..=32) => Some(Ty::Int as i64),
            (false, 17..=32) => Some((Ty::Int as i64) | UNSIGNED_BIT),
            (true, _) => Some(Ty::LongLong as i64),
            (false, _) => Some((Ty::LongLong as i64) | UNSIGNED_BIT),
        },
        TypeKind::Float { bits: 16 } => Some((Ty::Short as i64) | UNSIGNED_BIT),
        TypeKind::Float { bits: 32 } => Some(Ty::Float as i64),
        TypeKind::Float { bits: 64 } => Some(Ty::Double as i64),
        TypeKind::Pointer(_) | TypeKind::Optional(_) => Some((Ty::Char as i64) + (Ty::Ptr as i64)),
        _ => None,
    }
}

/// Windows x64 returns a 16-byte vector in xmm0, and a structure of one
/// through the hidden pointer.
#[test]
fn results_of_16_bytes_in_a_register_on_windows_x64() {
    use crate::badc_codegen::ssa::shadow::produce_ssa_funcs;
    use crate::zig::{CompileOptions, compile_source_with_options};
    let src = r#"
        const Held = extern struct { v: @Vector(4, f32) };
        const HeldInteger = extern struct { v: i128 };
        const Packed = packed struct(u128) { low: u64, high: u64 };
        export fn vector(v: @Vector(4, f32)) @Vector(4, f32) { return v; }
        export fn held(v: @Vector(4, f32)) Held { return .{ .v = v }; }
        export fn integer(v: i128) i128 { return v; }
        export fn held_integer(v: i128) HeldInteger { return .{ .v = v }; }
        export fn fields(v: Packed) Packed { return v; }
        pub fn main() void {}
    "#;
    for (target, structure) in [(Target::WindowsX64, false), (Target::LinuxX64, true)] {
        let opts = CompileOptions::default().with_target(target);
        let prog = compile_source_with_options(src, &opts).expect("compile the results");
        let funcs = produce_ssa_funcs(&prog, target, false, true).expect("lower the results");
        for (name, in_register) in [
            ("vector", true),
            ("held", structure),
            ("integer", true),
            ("held_integer", structure),
            ("fields", true),
        ] {
            let f = funcs.iter().find(|f| f.name == name).expect(name);
            assert_eq!(f.ret_agg.is_some(), in_register, "{target:?} {name}");
        }
    }
}

#[test]
fn external_calls_mark_only_the_returns_twice_callers() {
    use crate::badc_codegen::ssa::shadow::produce_ssa_funcs;
    use crate::zig::{CompileOptions, compile_source_with_options};
    for target in [Target::LinuxX64, Target::MacOSAarch64, Target::WindowsX64] {
        let opts = CompileOptions::default().with_target(target);
        let src = r#"
            extern fn setjmp(env: *anyopaque) c_int;
            extern fn vfork() c_int;
            extern fn ordinary() c_int;
            export fn save(env: *anyopaque) c_int { return setjmp(env); }
            export fn fork_child() c_int { return vfork(); }
            export fn once() c_int { return ordinary(); }
            pub fn main() void {}
        "#;
        let prog = compile_source_with_options(src, &opts).expect("compile external calls");
        for optimize in [false, true] {
            let funcs = produce_ssa_funcs(&prog, target, optimize, true).expect("lower calls");
            for (name, twice) in [("save", true), ("fork_child", true), ("once", false)] {
                let f = funcs.iter().find(|f| f.name == name).expect(name);
                assert_eq!(f.has_returns_twice_call, twice, "{target:?} {name}");
            }
        }
    }
}
