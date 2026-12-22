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

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::c5::CODE_BASE;
use crate::c5::codegen::ssa::build::SsaBuilder;
use crate::c5::codegen::{CallConv, Target};
use crate::c5::compiler::types::UNSIGNED_BIT;
use crate::c5::ir::{AggDesc, ArgWidths, BinOp, FpMask, FunctionSsa, LoadKind, StoreKind, ValueId};
use crate::c5::preprocessor::{Binding, DylibSpec};
use crate::c5::program::{
    CodeReloc, DataReloc, ExportedFunction, ExternDataReloc, Program, VariableInfo,
};
use crate::c5::symbol::{Linkage, Symbol};
use crate::c5::token::{Token, Ty};

use crate::rust::hir::*;
use crate::rust::span::LineMap;
use crate::rust::types::*;

use self::abi::{RustReturnAbi, rust_param_agg_desc, rust_return_abi};
use self::dwarf::DwarfBuilder;

#[derive(Debug, Clone)]
pub struct LowerOptions {
    pub runtime_checks: bool,
    pub test_mode: bool,
    pub freestanding: bool,
    pub no_fp_regs: bool,
    pub debug_info: bool,
}

impl Default for LowerOptions {
    fn default() -> Self {
        Self {
            runtime_checks: true,
            test_mode: false,
            freestanding: false,
            no_fp_regs: false,
            debug_info: true,
        }
    }
}

pub fn prune_unreachable_bodies(
    hir: &mut HirProgram,
    test_mode: bool,
    freestanding: bool,
) -> (usize, usize) {
    let reach = compute_reachability(hir, test_mode, freestanding);
    let mut kept = 0usize;
    let total = hir.fns.len();
    for f in &mut hir.fns {
        if reach.fns[f.id.0 as usize] {
            kept += 1;
        } else {
            f.body.stmts = Vec::new();
            f.body.tail = None;
            f.locals = Vec::new();
            f.async_meta = None;
        }
    }
    for g in &mut hir.globals {
        if !g.is_extern && !reach.globals[g.id.0 as usize] {
            g.init = HirGlobalInit::Zero;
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
    ctx.lower_all_fns();
    ctx.emit_entry_wrapper();
    ctx.finish()
}

type ConsumedFnBody = (HirBlock, Vec<HirLocal>, Option<HirAsyncMeta>);

pub fn lower_to_program_consuming(
    hir: &mut HirProgram,
    target: Target,
    opts: LowerOptions,
) -> Program {
    let reach = compute_reachability(hir, opts.test_mode, opts.freestanding);
    if !opts.debug_info {
        hir.debug_sources = Vec::new();
    }
    for g in &mut hir.globals {
        if !g.is_extern && !reach.globals[g.id.0 as usize] {
            g.init = HirGlobalInit::Zero;
        }
    }
    let mut fn_bodies: Vec<Option<ConsumedFnBody>> = Vec::with_capacity(hir.fns.len());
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
            let locals = core::mem::take(&mut f.locals);
            let async_meta = f.async_meta.take();
            fn_bodies.push(Some((body, locals, async_meta)));
        } else {
            f.body.stmts = Vec::new();
            f.body.tail = None;
            f.locals = Vec::new();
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
    pub params: Vec<AbiParam>,
    pub param_agg_descs: Vec<Option<AggDesc>>,
    pub fp_mask: FpMask,
    pub widths: ArgWidths,
    pub ret_abi: RustReturnAbi,
    pub ret_is_fp: bool,
    pub ret_c5_tag: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CLibrary {
    C,
    Math,
}

impl CLibrary {
    pub(crate) fn name_and_path(self, target: Target) -> (&'static str, &'static str) {
        match (self, target) {
            (_, Target::MacOSAarch64) => ("libc", "/usr/lib/libSystem.B.dylib"),
            (CLibrary::C, Target::LinuxX64 | Target::LinuxAarch64) => ("libc", "libc.so.6"),
            (CLibrary::Math, Target::LinuxX64 | Target::LinuxAarch64) => ("libm", "libm.so.6"),
            (CLibrary::C, Target::WindowsX64 | Target::WindowsAarch64) => ("libc", "msvcrt.dll"),
            (CLibrary::Math, Target::WindowsX64 | Target::WindowsAarch64) => {
                ("ucrtbase", "ucrtbase.dll")
            }
        }
    }
}

pub(crate) struct ModuleIrGen<'a> {
    pub(crate) hir: &'a HirProgram,
    pub(crate) target: Target,
    pub(crate) runtime_checks: bool,
    pub(crate) test_mode: bool,
    pub(crate) freestanding: bool,
    pub(crate) no_fp_regs: bool,
    pub(crate) debug_info: bool,
    pub(crate) dwarf: DwarfBuilder,
    pub(crate) line_maps: Vec<LineMap>,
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
    pub(crate) tls_init_size: usize,
    pub(crate) tls_align: usize,
    pub(crate) global_offsets: Vec<Option<i64>>,
    pub(crate) global_is_tls: Vec<bool>,
    pub(crate) global_sym_indices: Vec<Option<u32>>,
    pub(crate) vtable_offsets: Vec<i64>,
    pub(crate) string_cache: BTreeMap<Vec<u8>, i64>,
    pub(crate) const_blob_cache: BTreeMap<(Vec<u8>, usize), i64>,
    pub(crate) const_rc_blob_cache: BTreeMap<(usize, usize, usize), i64>,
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
    pub(crate) bindings: Vec<(CLibrary, Binding)>,
    pub(crate) binding_map: BTreeMap<String, i64>,
    pub(crate) exports: Vec<ExportedFunction>,
    pub(crate) exported_objects: Vec<String>,
    pub(crate) init_funcs: Vec<crate::c5::program::InitFunc>,
    pub(crate) entry_pc: usize,
    pub(crate) variables: Vec<VariableInfo>,
    pub(crate) eq_helper_pcs: BTreeMap<TypeId, usize>,
    pub(crate) pending_eq_helpers: Vec<(TypeId, usize)>,
    pub(crate) reachable_fns: Vec<bool>,
    pub(crate) reachable_externs: Vec<bool>,
    pub(crate) reachable_globals: Vec<bool>,
    pub(crate) reachable_vtables: Vec<bool>,
    pub(crate) asm_sym_fns: alloc::collections::BTreeSet<FnId>,
    pub(crate) asm_sym_globals: alloc::collections::BTreeSet<GlobalId>,
    pub(crate) try_unwind_ent_pc: Option<usize>,
    pub(crate) freestanding_alloc_pcs: Option<alloc_fs::FreestandingAllocPcs>,
}

impl<'a> ModuleIrGen<'a> {
    fn new(hir: &'a HirProgram, target: Target, opts: LowerOptions) -> Self {
        let reach = compute_reachability(hir, opts.test_mode, opts.freestanding);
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
        let line_maps: Vec<LineMap> = if opts.debug_info {
            hir.debug_sources.iter().map(|(_, lm)| lm.clone()).collect()
        } else {
            Vec::new()
        };
        Self {
            hir,
            target,
            runtime_checks: opts.runtime_checks,
            test_mode: opts.test_mode,
            freestanding: opts.freestanding,
            no_fp_regs: opts.no_fp_regs,
            debug_info: opts.debug_info,
            dwarf,
            line_maps,
            data: vec![0u8; crate::c5::layout::DATA_GUARD],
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
            tls_init_size: 0,
            tls_align: 8,
            global_offsets: vec![None; hir.globals.len()],
            global_is_tls: vec![false; hir.globals.len()],
            global_sym_indices: vec![None; hir.globals.len()],
            vtable_offsets: vec![0; hir.vtables.len()],
            string_cache: BTreeMap::new(),
            const_blob_cache: BTreeMap::new(),
            const_rc_blob_cache: BTreeMap::new(),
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
            eq_helper_pcs: BTreeMap::new(),
            pending_eq_helpers: Vec::new(),
            reachable_fns: reach.fns,
            reachable_externs: reach.externs,
            reachable_globals: reach.globals,
            reachable_vtables: reach.vtables,
            asm_sym_fns: reach.asm_sym_fns,
            asm_sym_globals: reach.asm_sym_globals,
            try_unwind_ent_pc: None,
            freestanding_alloc_pcs: None,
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

    pub(crate) fn ensure_c_binding(&mut self, name: &str) -> i64 {
        self.ensure_c_binding_ex(name, false, 0, Vec::new(), None)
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
        let mut sym = make_symbol(String::from(link_name), Token::Id as i64);
        sym.class = Token::Fun as i64;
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

    pub(crate) fn ensure_c_binding_typed(
        &mut self,
        name: &str,
        param_tys: &[TypeId],
        ret_ty: TypeId,
        is_variadic: bool,
    ) -> i64 {
        let param_tags: Vec<i64> = param_tys
            .iter()
            .filter(|&&t| !self.hir.types.is_zero_sized(t))
            .map(|&t| c5_type_tag(&self.hir.types, t).unwrap_or(Ty::LongLong as i64))
            .collect();
        let ret_tag = c5_type_tag(&self.hir.types, ret_ty);
        self.ensure_c_binding_ex(name, is_variadic, param_tags.len(), param_tags, ret_tag)
    }

    pub(crate) fn ensure_c_binding_ex(
        &mut self,
        name: &str,
        is_variadic: bool,
        fixed_args: usize,
        param_types: Vec<i64>,
        return_type_tag: Option<i64>,
    ) -> i64 {
        if let Some(&idx) = self.binding_map.get(name) {
            return idx;
        }
        let (lib, export_sym) = c_library_binding(self.target, name);
        let real_symbol = if self.target == Target::MacOSAarch64 {
            format!("_{export_sym}")
        } else {
            String::from(export_sym)
        };
        let (is_var, fix) = match name {
            "printf" => (true, 1),
            "fprintf" | "sprintf" | "fcntl" | "ioctl" | "open" => (true, 2),
            "snprintf" | "_snprintf" | "openat" => (true, 3),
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
                real_symbol,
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
        let is_const = relocs.is_empty();
        let off = self.alloc_data(bytes, align, is_const);
        self.apply_hir_relocs(off, relocs);
        off
    }

    pub(crate) fn apply_hir_relocs(&mut self, base_off: i64, relocs: &[HirReloc]) {
        for r in relocs {
            match r {
                HirReloc::Global {
                    offset,
                    target,
                    addend,
                } => {
                    let slot_off = base_off + (*offset as i64);
                    if let Some(goff) = self.global_offsets[target.0 as usize] {
                        let target_off = goff + *addend;
                        let s = slot_off as usize;
                        if s + 8 <= self.data.len() {
                            self.data[s..s + 8].copy_from_slice(&(target_off as u64).to_le_bytes());
                        }
                        self.data_relocs.push(DataReloc {
                            data_offset: slot_off as u64,
                            target_offset: target_off as u64,
                            target_anchor: goff as u64,
                            target_sym: self.global_sym_indices[target.0 as usize],
                        });
                    } else if let Some(g) = self.hir.globals.get(target.0 as usize)
                        && g.is_extern
                    {
                        self.extern_data_relocs.push(ExternDataReloc {
                            data_offset: slot_off as u64,
                            symbol_name: g.link_name.clone(),
                            addend: *addend,
                        });
                    }
                }
                HirReloc::Bytes {
                    offset,
                    bytes,
                    align,
                    addend,
                    mutable,
                    sub_relocs,
                } => {
                    let blob_off = if !mutable {
                        let rc_key = (
                            Rc::as_ptr(bytes) as usize,
                            Rc::as_ptr(sub_relocs) as usize,
                            *align,
                        );
                        if let Some(&off) = self.const_rc_blob_cache.get(&rc_key) {
                            off
                        } else if sub_relocs.is_empty() {
                            let key = (bytes.as_ref().clone(), *align);
                            let off = if let Some(&off) = self.const_blob_cache.get(&key) {
                                off
                            } else {
                                let off = self.alloc_data(bytes, *align, true);
                                self.const_blob_cache.insert(key, off);
                                off
                            };
                            self.const_rc_blob_cache.insert(rc_key, off);
                            off
                        } else {
                            let off = self.alloc_data(bytes, *align, false);
                            self.const_rc_blob_cache.insert(rc_key, off);
                            self.apply_hir_relocs(off, sub_relocs);
                            off
                        }
                    } else {
                        let off = self.alloc_data(bytes, *align, false);
                        self.apply_hir_relocs(off, sub_relocs);
                        off
                    };
                    let slot_off = base_off + (*offset as i64);
                    let target_off = blob_off + *addend;
                    let s = slot_off as usize;
                    if s + 8 <= self.data.len() {
                        self.data[s..s + 8].copy_from_slice(&(target_off as u64).to_le_bytes());
                    }
                    self.data_relocs.push(DataReloc {
                        data_offset: slot_off as u64,
                        target_offset: target_off as u64,
                        target_anchor: blob_off as u64,
                        target_sym: None,
                    });
                }
                HirReloc::Fn { offset, target } => {
                    if let Some(&pc) = self.fn_ent_pcs.get(target) {
                        let slot_off = base_off + (*offset as i64);
                        let s = slot_off as usize;
                        if s + 8 <= self.data.len() {
                            self.data[s..s + 8]
                                .copy_from_slice(&((CODE_BASE + pc) as u64).to_le_bytes());
                        }
                        self.code_relocs.push(CodeReloc {
                            data_offset: slot_off as u64,
                            target_ent_pc: pc as u64,
                            addend: 0,
                        });
                    }
                }
                HirReloc::ExternFn { offset, target } => {
                    if let Some(&pc) = self.extern_fn_pcs.get(target) {
                        let slot_off = base_off + *offset as i64;
                        self.code_relocs.push(CodeReloc {
                            data_offset: slot_off as u64,
                            target_ent_pc: pc as u64,
                            addend: 0,
                        });
                    }
                }
                HirReloc::Vtable { offset, target } => {
                    let vt_off = self.vtable_offsets[target.0 as usize];
                    let slot_off = base_off + (*offset as i64);
                    let s = slot_off as usize;
                    if s + 8 <= self.data.len() {
                        self.data[s..s + 8].copy_from_slice(&(vt_off as u64).to_le_bytes());
                    }
                    self.data_relocs.push(DataReloc {
                        data_offset: slot_off as u64,
                        target_offset: vt_off as u64,
                        target_anchor: vt_off as u64,
                        target_sym: None,
                    });
                }
            }
        }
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
            bytes[8..16].copy_from_slice(&vt.size.to_le_bytes());
            bytes[16..24].copy_from_slice(&vt.align.to_le_bytes());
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
                self.apply_hir_relocs(off, &relocs);
            }
        }
    }

    fn predeclare_fns(&mut self) {
        let mut exported_fn_pcs: BTreeMap<&str, usize> = BTreeMap::new();
        for f in &self.hir.fns {
            if !self.reachable_fns[f.id.0 as usize] {
                continue;
            }
            let pc = self.alloc_ent_pc();
            self.fn_ent_pcs.insert(f.id, pc);
            if f.name == "__badc_try_unwind" {
                self.try_unwind_ent_pc = Some(pc);
            }
            let param_tys: Vec<TypeId> = f.params.iter().map(|&(_, t)| t).collect();
            let abi = compute_abi_sig(&self.hir.types, self.target, &param_tys, f.ret);
            self.fn_abis.insert(f.id, abi);

            let mut sym = make_symbol(f.link_name.clone(), Token::Id as i64);
            sym.class = Token::Fun as i64;
            sym.val = pc as i64;
            sym.defined_here = true;
            sym.type_ = if self.debug_info {
                self.dwarf.object_type(&self.hir.types, f.ret).tag
            } else {
                0
            };
            let export_fn = f.is_exported || self.asm_sym_fns.contains(&f.id);
            sym.linkage = if export_fn {
                Linkage::External
            } else {
                Linkage::Internal
            };
            self.symbols.push(sym);
            if export_fn {
                exported_fn_pcs.entry(f.link_name.as_str()).or_insert(pc);
                self.exports.push(ExportedFunction {
                    name: f.link_name.clone(),
                    ent_pc: pc,
                });
            }
        }

        self.predeclare_freestanding_alloc();

        for ef in &self.hir.extern_fns {
            if !self.reachable_externs[ef.id.0 as usize] {
                continue;
            }
            if self.target == Target::WindowsAarch64
                && matches!(
                    ef.link_name.as_str(),
                    "__c5_aarch64_setjmp" | "__c5_aarch64_longjmp"
                )
            {
                continue;
            }
            let abi = compute_abi_sig(&self.hir.types, self.target, &ef.params, ef.ret);
            self.extern_fn_abis.insert(ef.id, abi);
            if let Some(&local_pc) = exported_fn_pcs.get(ef.link_name.as_str()) {
                self.extern_fn_pcs.insert(ef.id, local_pc);
                continue;
            }
            if let Some(fs_pc) = self.freestanding_alloc_pc_for(&ef.link_name) {
                self.extern_fn_pcs.insert(ef.id, fs_pc);
                continue;
            }
            if is_known_libc_fn(self.target, &ef.link_name) || is_known_libm_fn(&ef.link_name) {
                let bidx =
                    self.ensure_c_binding_typed(&ef.link_name, &ef.params, ef.ret, ef.is_variadic);
                self.extern_fn_bindings.insert(ef.id, bidx);
            } else {
                let ret_tag = c5_type_tag(&self.hir.types, ef.ret).unwrap_or(Ty::Int as i64);
                let placeholder_pc =
                    self.ensure_extern_c_fn_pc(&ef.link_name, ret_tag, ef.is_variadic);
                self.extern_fn_pcs.insert(ef.id, placeholder_pc);
            }
        }
    }

    fn layout_globals(&mut self) {
        let mut deferred_relocs: Vec<(i64, Vec<HirReloc>)> = Vec::new();
        // Lay out globals without a custom `#[link_section]` first, then group
        // custom-section globals by section name in deterministic order so each
        // custom section occupies a single contiguous range in `data`.
        let mut order: Vec<usize> = Vec::with_capacity(self.hir.globals.len());
        let mut by_section: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (idx, g) in self.hir.globals.iter().enumerate() {
            if !g.is_extern
                && !g.is_thread_local
                && let Some(sec) = g.link_section.as_deref()
            {
                by_section.entry(sec).or_default().push(idx);
            } else {
                order.push(idx);
            }
        }
        for indices in by_section.into_values() {
            order.extend(indices);
        }
        for idx in order {
            let g = &self.hir.globals[idx];
            let i = g.id.0 as usize;
            if !g.is_extern && !self.reachable_globals[i] {
                continue;
            }
            let raw_sz = self.hir.types.size_of(g.ty) as usize;
            let is_zst_marker =
                !g.is_extern && !g.is_thread_local && g.link_section.is_some() && raw_sz == 0;
            let sz = raw_sz.max(1);
            let al = self.hir.types.align_of(g.ty).max(1) as usize;
            if g.is_extern {
                let sym_idx = self.symbols.len() as u32;
                let mut sym = make_symbol(g.link_name.clone(), Token::Id as i64);
                sym.class = Token::Glo as i64;
                sym.data_byte_size = sz as i64;
                sym.data_align = al as i64;
                sym.defined_here = false;
                sym.linkage = Linkage::External;
                self.symbols.push(sym);
                self.global_sym_indices[i] = Some(sym_idx);
                continue;
            }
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
            let is_const = if let Some(sec) = g.link_section.as_deref() {
                sec.starts_with("__TEXT,") && !g.is_mut && relocs.is_empty()
            } else {
                !g.is_mut && relocs.is_empty() && !self.hir.types.has_interior_mutability(g.ty)
            };
            let init_fini_kind = (!g.is_thread_local)
                .then(|| {
                    g.link_section
                        .as_deref()
                        .and_then(classify_init_fini_section)
                })
                .flatten();
            if let Some((is_destructor, priority)) = init_fini_kind {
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
                        self.init_funcs.push(crate::c5::program::InitFunc {
                            name: hf.link_name.clone(),
                            ent_pc: pc,
                            priority,
                            is_destructor,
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
            } else {
                let off = self.alloc_data(&bytes, al, is_const);
                self.global_offsets[i] = Some(off);
                if !relocs.is_empty() {
                    deferred_relocs.push((off, relocs));
                }
            }
            let off = self.global_offsets[i].unwrap_or(0);
            let sym_idx = self.symbols.len() as u32;
            let mut sym = make_symbol(g.name.clone(), Token::Id as i64);
            sym.asm_name = Some(g.link_name.clone());
            sym.binding.decl_file = g.file.0;
            if let Some(lm) = self.line_maps.get(g.file.0 as usize) {
                sym.binding.decl_line = lm.line_col(g.span.start).line as usize;
            }
            sym.class = Token::Glo as i64;
            sym.val = off;
            if self.debug_info {
                self.dwarf
                    .object_type(&self.hir.types, g.ty)
                    .apply_to_symbol(&mut sym);
            }
            if is_zst_marker {
                sym.data_byte_size = 0;
                sym.reserved_data_bytes = 1;
                sym.is_zero_sized_marker = true;
            } else {
                sym.data_byte_size = sz as i64;
            }
            sym.data_align = al as i64;
            sym.defined_here = true;
            sym.has_initializer = true;
            sym.is_thread_local = g.is_thread_local;
            sym.storage_is_const = is_const;
            sym.section_name = if init_fini_kind.is_some() {
                None
            } else {
                g.link_section.clone()
            };
            let export_glo = g.is_exported || self.asm_sym_globals.contains(&g.id);
            sym.linkage = if export_glo {
                Linkage::External
            } else {
                Linkage::Internal
            };
            self.symbols.push(sym);
            self.global_sym_indices[i] = Some(sym_idx);
            if export_glo {
                self.exported_objects.push(g.link_name.clone());
            }
        }
        for (off, relocs) in deferred_relocs {
            self.apply_hir_relocs(off, &relocs);
        }
    }

    pub(crate) fn get_or_declare_eq_helper(&mut self, ty: TypeId) -> usize {
        if let Some(&pc) = self.eq_helper_pcs.get(&ty) {
            return pc;
        }
        let pc = self.alloc_ent_pc();
        let name = format!("__rust_eq_ty_{}", ty.0);
        let mut sym = make_symbol(name, Token::Id as i64);
        sym.class = Token::Fun as i64;
        sym.val = pc as i64;
        sym.defined_here = true;
        sym.linkage = Linkage::Internal;
        self.symbols.push(sym);
        self.eq_helper_pcs.insert(ty, pc);
        self.pending_eq_helpers.push((ty, pc));
        pc
    }

    fn lower_all_fns(&mut self) {
        for f in &self.hir.fns {
            if !self.reachable_fns[f.id.0 as usize] {
                continue;
            }
            let mut ssa = expr::lower_fn(self, f);
            ssa.is_inline = f.is_inline;
            ssa.is_always_inline = f.is_always_inline;
            ssa.is_noinline = f.is_noinline;
            ssa.is_internal = !f.is_exported;
            self.ssa_funcs.push(ssa);
        }
        while let Some((ty, pc)) = self.pending_eq_helpers.pop() {
            let mut ssa = cmp::lower_eq_helper(self, ty, pc);
            ssa.is_internal = true;
            self.ssa_funcs.push(ssa);
        }
    }

    fn lower_all_fns_consuming(&mut self, fn_bodies: &mut [Option<ConsumedFnBody>]) {
        for (idx, body_slot) in fn_bodies.iter_mut().enumerate() {
            let Some((body, locals, async_meta)) = body_slot.take() else {
                continue;
            };
            let mut tmp = self.hir.fns[idx].clone();
            tmp.body = body;
            tmp.locals = locals;
            tmp.async_meta = async_meta;
            let mut ssa = expr::lower_fn(self, &tmp);
            ssa.is_inline = tmp.is_inline;
            ssa.is_always_inline = tmp.is_always_inline;
            ssa.is_noinline = tmp.is_noinline;
            ssa.is_internal = !tmp.is_exported;
            self.ssa_funcs.push(ssa);
        }
        while let Some((ty, pc)) = self.pending_eq_helpers.pop() {
            let mut ssa = cmp::lower_eq_helper(self, ty, pc);
            ssa.is_internal = true;
            self.ssa_funcs.push(ssa);
        }
    }

    fn emit_entry_wrapper(&mut self) {
        if self.test_mode {
            self.emit_test_runner();
            return;
        }
        let Some(entry_fid) = self.hir.entry_fn else {
            return;
        };
        let entry_f = &self.hir.fns[entry_fid.0 as usize];
        let target_pc = self.fn_ent_pcs[&entry_fid];
        let abi = self.fn_abis[&entry_fid].clone();

        // If user already exported `main` via `#[no_mangle]`, point directly at it.
        if entry_f.link_name == "main" {
            self.entry_pc = target_pc;
            return;
        }

        let wrapper_pc = self.alloc_ent_pc();
        self.entry_pc = wrapper_pc;
        let mut sym = make_symbol(String::from("main"), Token::Id as i64);
        sym.class = Token::Fun as i64;
        sym.val = wrapper_pc as i64;
        sym.defined_here = true;
        sym.linkage = Linkage::External;
        self.symbols.push(sym);

        let mut b = SsaBuilder::new(wrapper_pc, 2, false);
        b.set_name(String::from("main"));
        let mut widths = ArgWidths::default();
        widths.set(0, 4);
        widths.set(1, 8);
        b.set_param_widths(widths);
        b.set_ret_type_tag(Ty::Int as i64, self.target);
        self.emit_capture_argc_argv(&mut b);

        let mut call_args = Vec::new();
        let mut call_widths = ArgWidths::default();
        let mut ret_slot: Option<i64> = None;
        if abi.ret_abi.is_out_ptr() {
            let sz = self.hir.types.size_of(entry_f.ret).max(1) as i64;
            let al = self.hir.types.align_of(entry_f.ret).max(1) as i64;
            let slot = b.alloc_synthetic_struct(sz, al);
            call_args.push(b.local_addr(slot));
            call_widths.set(0, 8);
            ret_slot = Some(slot);
        }
        let fixed_count = call_args.len();
        let call_v = b.call(
            target_pc,
            call_args,
            fixed_count,
            abi.ret_is_fp,
            abi.fp_mask,
            CallConv::Target,
        );
        b.set_call_arg_widths(call_v, call_widths);
        if let Some(desc) = abi.ret_abi.agg_desc() {
            let sz = self.hir.types.size_of(entry_f.ret).max(1) as i64;
            let al = self.hir.types.align_of(entry_f.ret).max(1) as i64;
            let slot = b.alloc_synthetic_struct(sz, al);
            let idx = b.intern_agg_desc(desc.clone());
            b.set_call_ret_agg(call_v, idx, slot);
            ret_slot = Some(slot);
        }
        let exit_code = if self.hir.types.is_int(entry_f.ret) {
            call_v
        } else if let TypeKind::Enum(et) = self.hir.types.get(entry_f.ret).clone()
            && et.variants.len() == 2
            && et.variants[0].name == "Ok"
            && et.variants[1].name == "Err"
        {
            self.emit_result_is_err(&mut b, &et, ret_slot, call_v)
        } else if let TypeKind::Struct(st) = self.hir.types.get(entry_f.ret).clone()
            && st.name == "ExitCode"
            && st.fields.len() == 1
            && st.fields[0].ty == TY_U8
        {
            if let Some(slot) = ret_slot {
                let addr = b.local_addr(slot);
                b.load(addr, LoadKind::U8)
            } else {
                b.binop_imm(BinOp::And, call_v, 0xff)
            }
        } else {
            b.imm(0)
        };
        b.return_(exit_code);
        b.place_region_members();
        b.set_end_pc(wrapper_pc + 1);
        self.ssa_funcs.push(b.finish());
    }

    fn emit_result_is_err(
        &self,
        b: &mut SsaBuilder,
        et: &EnumType,
        ret_slot: Option<i64>,
        call_v: ValueId,
    ) -> ValueId {
        if let Some(niche) = et.niche {
            let is_none = if let Some(slot) = ret_slot {
                let addr = b.local_addr(slot);
                let naddr = if niche.niche_offset == 0 {
                    addr
                } else {
                    b.binop_imm(BinOp::Add, addr, niche.niche_offset as i64)
                };
                if matches!(
                    self.hir.types.int_kind(niche.niche_ty),
                    Some(IntKind::I128 | IntKind::U128)
                ) {
                    let lo = b.load(naddr, LoadKind::I64);
                    let hi_addr = b.binop_imm(BinOp::Add, naddr, 8);
                    let hi = b.load(hi_addr, LoadKind::I64);
                    let both = b.binop(BinOp::Or, lo, hi);
                    b.binop_imm(BinOp::Eq, both, 0)
                } else {
                    let raw = b.load(naddr, load_kind_for(&self.hir.types, niche.niche_ty));
                    b.binop_imm(BinOp::Eq, raw, niche.niche_val as i64)
                }
            } else {
                let raw = match self.hir.types.int_kind(niche.niche_ty) {
                    Some(IntKind::I8) => b.extend(call_v, LoadKind::I8),
                    Some(IntKind::I16) => b.extend(call_v, LoadKind::I16),
                    Some(IntKind::I32) => b.extend(call_v, LoadKind::I32),
                    Some(IntKind::U8) => b.binop_imm(BinOp::And, call_v, 0xff),
                    Some(IntKind::U16) => b.binop_imm(BinOp::And, call_v, 0xffff),
                    Some(IntKind::U32) => b.binop_imm(BinOp::And, call_v, 0xffff_ffff),
                    _ => call_v,
                };
                b.binop_imm(BinOp::Eq, raw, niche.niche_val as i64)
            };
            if niche.none_idx == 0 {
                b.binop_imm(BinOp::Eq, is_none, 0)
            } else {
                is_none
            }
        } else {
            let tag_val = if !et.has_payload {
                call_v
            } else if let Some(slot) = ret_slot {
                let addr = b.local_addr(slot);
                b.load(addr, load_kind_for(&self.hir.types, et.tag_ty))
            } else {
                call_v
            };
            let ok_disc = b.imm(et.variants[0].discriminant as i64);
            b.binop(BinOp::Ne, tag_val, ok_disc)
        }
    }

    fn emit_capture_argc_argv(&self, b: &mut SsaBuilder) {
        let mut argc_off = None;
        let mut argv_off = None;
        for (i, g) in self.hir.globals.iter().enumerate() {
            if g.link_name == "__badc_rs_argc" {
                argc_off = self.global_offsets[i];
            } else if g.link_name == "__badc_rs_argv" {
                argv_off = self.global_offsets[i];
            }
        }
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

    fn emit_test_runner(&mut self) {
        let wrapper_pc = self.alloc_ent_pc();
        self.entry_pc = wrapper_pc;
        let mut sym = make_symbol(String::from("main"), Token::Id as i64);
        sym.class = Token::Fun as i64;
        sym.val = wrapper_pc as i64;
        sym.defined_here = true;
        sym.linkage = Linkage::External;
        self.symbols.push(sym);

        let printf_bind = self.ensure_c_binding("printf");
        let fflush_bind = self.ensure_c_binding("fflush");
        let strcmp_bind = self.ensure_c_binding("strcmp");
        let strstr_bind = self.ensure_c_binding("strstr");

        let tests: Vec<(String, FnId, bool, bool)> = self
            .hir
            .tests
            .iter()
            .map(|t| (t.name.clone(), t.fn_id, t.should_panic, t.ignored))
            .collect();

        let use_fork = !self.target.is_windows() && tests.iter().any(|t| t.2 && !t.3);
        let fork_binds = if use_fork {
            Some((
                self.ensure_c_binding("fork"),
                self.ensure_c_binding("waitpid"),
                self.ensure_c_binding("_exit"),
            ))
        } else {
            None
        };
        let use_win_spawn = self.target.is_windows() && tests.iter().any(|t| t.2 && !t.3);
        let win_spawn_binds = if use_win_spawn {
            Some((
                self.ensure_c_binding("GetModuleFileNameA"),
                self.ensure_c_binding("CreateProcessA"),
                self.ensure_c_binding("WaitForSingleObject"),
                self.ensure_c_binding("GetExitCodeProcess"),
                self.ensure_c_binding("CloseHandle"),
                self.ensure_c_binding("sprintf"),
                self.ensure_c_binding("memset"),
            ))
        } else {
            None
        };

        let mut b = SsaBuilder::new(wrapper_pc, 2, false);
        b.set_name(String::from("main"));
        let mut widths = ArgWidths::default();
        widths.set(0, 4);
        widths.set(1, 8);
        b.set_param_widths(widths);
        b.set_ret_type_tag(Ty::Int as i64, self.target);
        self.emit_capture_argc_argv(&mut b);

        let ok_fmt = self.intern_bytes(b"test %s ... ok\n", true);
        let ok_panic_fmt = self.intern_bytes(b"test %s - should panic ... ok\n", true);
        let ign_fmt = self.intern_bytes(b"test %s ... ignored\n", true);
        let fail_fmt = self.intern_bytes(b"test %s ... FAILED\n", true);
        let fail_panic_fmt = self.intern_bytes(b"test %s - should panic ... FAILED\n", true);
        let sum_fmt = self.intern_bytes(b"test result: ok. %lld passed\n", true);
        let exact_flag_off = self.intern_bytes(b"--exact", true);
        let sp_flag_off = if use_win_spawn {
            self.intern_bytes(b"--__badc_sp", true)
        } else {
            0
        };
        let sp_cmd_fmt = if use_win_spawn {
            self.intern_bytes(b"\"%s\" --__badc_sp %s", true)
        } else {
            0
        };

        let argc_slot = b.alloc_synthetic_local();
        let argv_slot = b.alloc_synthetic_local();
        let filter_slot = b.alloc_synthetic_local();
        let exact_slot = b.alloc_synthetic_local();
        let passed_slot = b.alloc_synthetic_local();
        let idx_slot = b.alloc_synthetic_local();
        let sp_child_slot = if use_win_spawn {
            Some(b.alloc_synthetic_local())
        } else {
            None
        };

        let p_argc = b.param_ref(0, LoadKind::I32);
        let p_argc64 = b.extend(p_argc, LoadKind::I32);
        b.store_local(argc_slot, p_argc64, StoreKind::I64);
        let p_argv = b.param_ref(1, LoadKind::I64);
        b.store_local(argv_slot, p_argv, StoreKind::I64);
        let init0 = b.imm(0);
        b.store_local(filter_slot, init0, StoreKind::I64);
        b.store_local(exact_slot, init0, StoreKind::I64);
        b.store_local(passed_slot, init0, StoreKind::I64);
        if let Some(sps) = sp_child_slot {
            b.store_local(sps, init0, StoreKind::I64);
        }
        let init1 = b.imm(1);
        b.store_local(idx_slot, init1, StoreKind::I64);

        let bb_arg_hdr = b.new_block();
        let bb_arg_body = b.new_block();
        let bb_arg_exact = b.new_block();
        let bb_arg_nonexact = b.new_block();
        let bb_arg_set_filter = b.new_block();
        let bb_arg_step = b.new_block();
        let bb_arg_done = b.new_block();

        if let Some(sps) = sp_child_slot {
            let bb_sp_chk = b.new_block();
            let bb_sp_set = b.new_block();
            let ac0 = b.load_local(argc_slot, LoadKind::I64);
            let ge3 = b.binop_imm(BinOp::Ge, ac0, 3);
            b.branch_nonzero(ge3, bb_sp_chk, bb_arg_hdr);

            b.switch_to(bb_sp_chk);
            let av0 = b.load_local(argv_slot, LoadKind::I64);
            let a1_ptr = b.binop_imm(BinOp::Add, av0, 8);
            let a1 = b.load(a1_ptr, LoadKind::I64);
            let sp_lit = b.imm_data(sp_flag_off);
            let mut spw = ArgWidths::default();
            spw.set(0, 8);
            spw.set(1, 8);
            let sp_cmp = b.call_ext(strcmp_bind, vec![a1, sp_lit], FpMask::EMPTY, false);
            b.set_call_arg_widths(sp_cmp, spw);
            let sp_cmp32 = b.extend(sp_cmp, LoadKind::I32);
            let is_sp = b.binop_imm(BinOp::Eq, sp_cmp32, 0);
            b.branch_nonzero(is_sp, bb_sp_set, bb_arg_hdr);

            b.switch_to(bb_sp_set);
            let av1 = b.load_local(argv_slot, LoadKind::I64);
            let a2_ptr = b.binop_imm(BinOp::Add, av1, 16);
            let a2 = b.load(a2_ptr, LoadKind::I64);
            b.store_local(sps, a2, StoreKind::I64);
            b.jmp(bb_arg_done);
        } else {
            b.jmp(bb_arg_hdr);
        }

        b.switch_to(bb_arg_hdr);
        let cur_idx = b.load_local(idx_slot, LoadKind::I64);
        let cur_argc = b.load_local(argc_slot, LoadKind::I64);
        let has_more = b.binop(BinOp::Lt, cur_idx, cur_argc);
        b.branch_nonzero(has_more, bb_arg_body, bb_arg_done);

        b.switch_to(bb_arg_body);
        let cur_argv = b.load_local(argv_slot, LoadKind::I64);
        let idx_b = b.load_local(idx_slot, LoadKind::I64);
        let byte_off = b.binop_imm(BinOp::Shl, idx_b, 3);
        let arg_elem_ptr = b.binop(BinOp::Add, cur_argv, byte_off);
        let arg_ptr = b.load(arg_elem_ptr, LoadKind::I64);
        let exact_lit = b.imm_data(exact_flag_off);
        let mut cw2 = ArgWidths::default();
        cw2.set(0, 8);
        cw2.set(1, 8);
        let cmp_ex = b.call_ext(strcmp_bind, vec![arg_ptr, exact_lit], FpMask::EMPTY, false);
        b.set_call_arg_widths(cmp_ex, cw2);
        let cmp_ex32 = b.extend(cmp_ex, LoadKind::I32);
        let is_exact_arg = b.binop_imm(BinOp::Eq, cmp_ex32, 0);
        b.branch_nonzero(is_exact_arg, bb_arg_exact, bb_arg_nonexact);

        b.switch_to(bb_arg_exact);
        let one_v = b.imm(1);
        b.store_local(exact_slot, one_v, StoreKind::I64);
        b.jmp(bb_arg_step);

        b.switch_to(bb_arg_nonexact);
        let cur_flt = b.load_local(filter_slot, LoadKind::I64);
        let flt_unset = b.binop_imm(BinOp::Eq, cur_flt, 0);
        let first_ch = b.load(arg_ptr, LoadKind::U8);
        let not_dash = b.binop_imm(BinOp::Ne, first_ch, b'-' as i64);
        let take_flt = b.binop(BinOp::And, flt_unset, not_dash);
        b.branch_nonzero(take_flt, bb_arg_set_filter, bb_arg_step);

        b.switch_to(bb_arg_set_filter);
        b.store_local(filter_slot, arg_ptr, StoreKind::I64);
        b.jmp(bb_arg_step);

        b.switch_to(bb_arg_step);
        let cur_idx2 = b.load_local(idx_slot, LoadKind::I64);
        let next_idx = b.binop_imm(BinOp::Add, cur_idx2, 1);
        b.store_local(idx_slot, next_idx, StoreKind::I64);
        b.jmp(bb_arg_hdr);

        b.switch_to(bb_arg_done);

        let emit_print_and_flush = |b: &mut SsaBuilder, fmt_off: i64, name_off: i64| {
            let f_ptr = b.imm_data(fmt_off);
            let n_ptr = b.imm_data(name_off);
            let mut w = ArgWidths::default();
            w.set(0, 8);
            w.set(1, 8);
            let c = b.call_ext(printf_bind, vec![f_ptr, n_ptr], FpMask::EMPTY, false);
            b.set_call_arg_widths(c, w);
            b.set_call_variadic(c, 1);
            let zero = b.imm(0);
            let mut fw = ArgWidths::default();
            fw.set(0, 8);
            let cf = b.call_ext(fflush_bind, vec![zero], FpMask::EMPTY, false);
            b.set_call_arg_widths(cf, fw);
        };

        for (tname, fid, should_panic, ignored) in tests {
            let name_off = self.intern_bytes(tname.as_bytes(), true);
            let bb_chk_flt = b.new_block();
            let bb_chk_exact = b.new_block();
            let bb_chk_sub = b.new_block();
            let bb_run = b.new_block();
            let bb_after = b.new_block();

            if let Some(sps) = sp_child_slot {
                let bb_normal_flt = b.new_block();
                let sp_v = b.load_local(sps, LoadKind::I64);
                let in_sp = b.binop_imm(BinOp::Ne, sp_v, 0);
                if should_panic && !ignored {
                    let bb_sp_match = b.new_block();
                    let bb_sp_exec = b.new_block();
                    b.branch_nonzero(in_sp, bb_sp_match, bb_normal_flt);

                    b.switch_to(bb_sp_match);
                    let tn_sp = b.imm_data(name_off);
                    let sp_v2 = b.load_local(sps, LoadKind::I64);
                    let mut w2 = ArgWidths::default();
                    w2.set(0, 8);
                    w2.set(1, 8);
                    let cmp_sp = b.call_ext(strcmp_bind, vec![tn_sp, sp_v2], FpMask::EMPTY, false);
                    b.set_call_arg_widths(cmp_sp, w2);
                    let cmp_sp32 = b.extend(cmp_sp, LoadKind::I32);
                    let sp_ok = b.binop_imm(BinOp::Eq, cmp_sp32, 0);
                    b.branch_nonzero(sp_ok, bb_sp_exec, bb_after);

                    b.switch_to(bb_sp_exec);
                    let tpc_sp = self.fn_ent_pcs[&fid];
                    let abi_sp = self.fn_abis[&fid].clone();
                    let ret_ty_sp = self
                        .hir
                        .fns
                        .iter()
                        .find(|f| f.id == fid)
                        .map(|f| f.ret)
                        .unwrap_or(TY_UNIT);
                    let mut sp_args = Vec::new();
                    let mut sp_widths = ArgWidths::default();
                    if abi_sp.ret_abi.is_out_ptr() {
                        let sz = self.hir.types.size_of(ret_ty_sp).max(1) as i64;
                        let al = self.hir.types.align_of(ret_ty_sp).max(1) as i64;
                        let slot = b.alloc_synthetic_struct(sz, al);
                        sp_args.push(b.local_addr(slot));
                        sp_widths.set(0, 8);
                    }
                    let fc = sp_args.len();
                    let cv = b.call(
                        tpc_sp,
                        sp_args,
                        fc,
                        abi_sp.ret_is_fp,
                        abi_sp.fp_mask,
                        CallConv::Target,
                    );
                    b.set_call_arg_widths(cv, sp_widths);
                    let zret = b.imm(0);
                    b.return_(zret);
                } else {
                    b.branch_nonzero(in_sp, bb_after, bb_normal_flt);
                }
                b.switch_to(bb_normal_flt);
            }

            let flt_v = b.load_local(filter_slot, LoadKind::I64);
            let has_flt = b.binop_imm(BinOp::Ne, flt_v, 0);
            b.branch_nonzero(has_flt, bb_chk_flt, bb_run);

            b.switch_to(bb_chk_flt);
            let ex_v = b.load_local(exact_slot, LoadKind::I64);
            b.branch_nonzero(ex_v, bb_chk_exact, bb_chk_sub);

            b.switch_to(bb_chk_exact);
            let tn_ptr1 = b.imm_data(name_off);
            let flt_v1 = b.load_local(filter_slot, LoadKind::I64);
            let mut w2 = ArgWidths::default();
            w2.set(0, 8);
            w2.set(1, 8);
            let ceq = b.call_ext(strcmp_bind, vec![tn_ptr1, flt_v1], FpMask::EMPTY, false);
            b.set_call_arg_widths(ceq, w2);
            let ceq32 = b.extend(ceq, LoadKind::I32);
            let exact_ok = b.binop_imm(BinOp::Eq, ceq32, 0);
            b.branch_nonzero(exact_ok, bb_run, bb_after);

            b.switch_to(bb_chk_sub);
            let tn_ptr2 = b.imm_data(name_off);
            let flt_v2 = b.load_local(filter_slot, LoadKind::I64);
            let sub_p = b.call_ext(strstr_bind, vec![tn_ptr2, flt_v2], FpMask::EMPTY, false);
            b.set_call_arg_widths(sub_p, w2);
            let sub_ok = b.binop_imm(BinOp::Ne, sub_p, 0);
            b.branch_nonzero(sub_ok, bb_run, bb_after);

            b.switch_to(bb_run);
            if ignored {
                emit_print_and_flush(&mut b, ign_fmt, name_off);
                b.jmp(bb_after);
                b.switch_to(bb_after);
                continue;
            }
            let cur_p = b.load_local(passed_slot, LoadKind::I64);
            let inc_p = b.binop_imm(BinOp::Add, cur_p, 1);
            b.store_local(passed_slot, inc_p, StoreKind::I64);

            let tpc = self.fn_ent_pcs[&fid];
            let abi = self.fn_abis[&fid].clone();
            let ret_ty = self
                .hir
                .fns
                .iter()
                .find(|f| f.id == fid)
                .map(|f| f.ret)
                .unwrap_or(TY_UNIT);
            let emit_test_call = |b: &mut SsaBuilder| -> Option<ValueId> {
                let mut call_args = Vec::new();
                let mut call_widths = ArgWidths::default();
                let mut ret_slot: Option<i64> = None;
                if abi.ret_abi.is_out_ptr() {
                    let sz = self.hir.types.size_of(ret_ty).max(1) as i64;
                    let al = self.hir.types.align_of(ret_ty).max(1) as i64;
                    let slot = b.alloc_synthetic_struct(sz, al);
                    call_args.push(b.local_addr(slot));
                    call_widths.set(0, 8);
                    ret_slot = Some(slot);
                }
                let fixed_count = call_args.len();
                let call_v = b.call(
                    tpc,
                    call_args,
                    fixed_count,
                    abi.ret_is_fp,
                    abi.fp_mask,
                    CallConv::Target,
                );
                b.set_call_arg_widths(call_v, call_widths);
                if let Some(desc) = abi.ret_abi.agg_desc() {
                    let sz = self.hir.types.size_of(ret_ty).max(1) as i64;
                    let al = self.hir.types.align_of(ret_ty).max(1) as i64;
                    let slot = b.alloc_synthetic_struct(sz, al);
                    let idx = b.intern_agg_desc(desc.clone());
                    b.set_call_ret_agg(call_v, idx, slot);
                    ret_slot = Some(slot);
                }
                if let TypeKind::Enum(et) = self.hir.types.get(ret_ty).clone()
                    && et.variants.len() == 2
                    && et.variants[0].name == "Ok"
                    && et.variants[1].name == "Err"
                {
                    Some(self.emit_result_is_err(b, &et, ret_slot, call_v))
                } else {
                    None
                }
            };

            if should_panic && let Some((fork_bind, waitpid_bind, exit_bind)) = fork_binds {
                let zero = b.imm(0);
                let mut fw = ArgWidths::default();
                fw.set(0, 8);
                let cf = b.call_ext(fflush_bind, vec![zero], FpMask::EMPTY, false);
                b.set_call_arg_widths(cf, fw);

                let pid = b.call_ext(fork_bind, Vec::new(), FpMask::EMPTY, false);
                let is_child = b.binop_imm(BinOp::Eq, pid, 0);
                let bb_child = b.new_block();
                let bb_parent = b.new_block();
                let bb_ok = b.new_block();
                let bb_fail = b.new_block();
                b.branch_nonzero(is_child, bb_child, bb_parent);

                b.switch_to(bb_child);
                let _ = emit_test_call(&mut b);
                let z0 = b.imm(0);
                let mut ew = ArgWidths::default();
                ew.set(0, 4);
                let ce = b.call_ext(exit_bind, vec![z0], FpMask::EMPTY, false);
                b.set_call_arg_widths(ce, ew);
                let r0 = b.imm(0);
                b.return_(r0);

                b.switch_to(bb_parent);
                let status_slot = b.alloc_synthetic_local();
                let sz0 = b.imm(0);
                b.store_local(status_slot, sz0, StoreKind::I32);
                let st_addr = b.local_addr(status_slot);
                let opt0 = b.imm(0);
                let mut ww = ArgWidths::default();
                ww.set(0, 4);
                ww.set(1, 8);
                ww.set(2, 4);
                let cw = b.call_ext(waitpid_bind, vec![pid, st_addr, opt0], FpMask::EMPTY, false);
                b.set_call_arg_widths(cw, ww);
                let status = b.load_local(status_slot, LoadKind::I32);
                let did_panic = b.binop_imm(BinOp::Ne, status, 0);
                b.branch_nonzero(did_panic, bb_ok, bb_fail);

                b.switch_to(bb_fail);
                emit_print_and_flush(&mut b, fail_panic_fmt, name_off);
                let one = b.imm(1);
                b.return_(one);

                b.switch_to(bb_ok);
                emit_print_and_flush(&mut b, ok_panic_fmt, name_off);
                b.jmp(bb_after);

                b.switch_to(bb_after);
                continue;
            }

            if should_panic
                && let Some((
                    get_mod_bind,
                    create_proc_bind,
                    wait_bind,
                    get_exit_bind,
                    close_bind,
                    sprintf_bind,
                    memset_bind,
                )) = win_spawn_binds
            {
                let zero = b.imm(0);
                let mut fw = ArgWidths::default();
                fw.set(0, 8);
                let cf = b.call_ext(fflush_bind, vec![zero], FpMask::EMPTY, false);
                b.set_call_arg_widths(cf, fw);

                let exe_slot = b.alloc_synthetic_struct(512, 8);
                let cmd_slot = b.alloc_synthetic_struct(1024, 8);
                let si_slot = b.alloc_synthetic_struct(104, 8);
                let pi_slot = b.alloc_synthetic_struct(24, 8);
                let code_slot = b.alloc_synthetic_local();

                let exe_addr = b.local_addr(exe_slot);
                let mut gmw = ArgWidths::default();
                gmw.set(0, 8);
                gmw.set(1, 8);
                gmw.set(2, 4);
                let z0 = b.imm(0);
                let sz512 = b.imm(512);
                let gm = b.call_ext(
                    get_mod_bind,
                    vec![z0, exe_addr, sz512],
                    FpMask::EMPTY,
                    false,
                );
                b.set_call_arg_widths(gm, gmw);

                let cmd_addr = b.local_addr(cmd_slot);
                let fmt_p = b.imm_data(sp_cmd_fmt);
                let exe_addr2 = b.local_addr(exe_slot);
                let tn_p = b.imm_data(name_off);
                let mut sw = ArgWidths::default();
                sw.set(0, 8);
                sw.set(1, 8);
                sw.set(2, 8);
                sw.set(3, 8);
                let spc = b.call_ext(
                    sprintf_bind,
                    vec![cmd_addr, fmt_p, exe_addr2, tn_p],
                    FpMask::EMPTY,
                    false,
                );
                b.set_call_arg_widths(spc, sw);
                b.set_call_variadic(spc, 2);

                let mut mw = ArgWidths::default();
                mw.set(0, 8);
                mw.set(1, 4);
                mw.set(2, 8);
                let si_addr = b.local_addr(si_slot);
                let z1 = b.imm(0);
                let sz104 = b.imm(104);
                let ms1 = b.call_ext(memset_bind, vec![si_addr, z1, sz104], FpMask::EMPTY, false);
                b.set_call_arg_widths(ms1, mw);
                let si_addr2 = b.local_addr(si_slot);
                let cb104 = b.imm(104);
                b.store(si_addr2, cb104, StoreKind::I32);

                let pi_addr = b.local_addr(pi_slot);
                let z2 = b.imm(0);
                let sz24 = b.imm(24);
                let ms2 = b.call_ext(memset_bind, vec![pi_addr, z2, sz24], FpMask::EMPTY, false);
                b.set_call_arg_widths(ms2, mw);

                let z3 = b.imm(0);
                b.store_local(code_slot, z3, StoreKind::I32);

                let exe_addr3 = b.local_addr(exe_slot);
                let cmd_addr2 = b.local_addr(cmd_slot);
                let si_addr3 = b.local_addr(si_slot);
                let pi_addr2 = b.local_addr(pi_slot);
                let z_p = b.imm(0);
                let z_i = b.imm(0);
                let mut cpw = ArgWidths::default();
                cpw.set(0, 8);
                cpw.set(1, 8);
                cpw.set(2, 8);
                cpw.set(3, 8);
                cpw.set(4, 4);
                cpw.set(5, 4);
                cpw.set(6, 8);
                cpw.set(7, 8);
                cpw.set(8, 8);
                cpw.set(9, 8);
                let cp_ok = b.call_ext(
                    create_proc_bind,
                    vec![
                        exe_addr3, cmd_addr2, z_p, z_p, z_i, z_i, z_p, z_p, si_addr3, pi_addr2,
                    ],
                    FpMask::EMPTY,
                    false,
                );
                b.set_call_arg_widths(cp_ok, cpw);
                let cp_ok32 = b.extend(cp_ok, LoadKind::I32);
                let spawned = b.binop_imm(BinOp::Ne, cp_ok32, 0);

                let bb_wait = b.new_block();
                let bb_ok = b.new_block();
                let bb_fail = b.new_block();
                b.branch_nonzero(spawned, bb_wait, bb_fail);

                b.switch_to(bb_wait);
                let pi_p = b.local_addr(pi_slot);
                let hproc = b.load(pi_p, LoadKind::I64);
                let pi_t = b.binop_imm(BinOp::Add, pi_p, 8);
                let hthread = b.load(pi_t, LoadKind::I64);
                let inf = b.imm(-1);
                let mut ww = ArgWidths::default();
                ww.set(0, 8);
                ww.set(1, 4);
                let wcall = b.call_ext(wait_bind, vec![hproc, inf], FpMask::EMPTY, false);
                b.set_call_arg_widths(wcall, ww);

                let code_addr = b.local_addr(code_slot);
                let mut ew = ArgWidths::default();
                ew.set(0, 8);
                ew.set(1, 8);
                let ge = b.call_ext(get_exit_bind, vec![hproc, code_addr], FpMask::EMPTY, false);
                b.set_call_arg_widths(ge, ew);

                let mut clw = ArgWidths::default();
                clw.set(0, 8);
                let cl1 = b.call_ext(close_bind, vec![hthread], FpMask::EMPTY, false);
                b.set_call_arg_widths(cl1, clw);
                let cl2 = b.call_ext(close_bind, vec![hproc], FpMask::EMPTY, false);
                b.set_call_arg_widths(cl2, clw);

                let exit_code = b.load_local(code_slot, LoadKind::I32);
                let did_panic = b.binop_imm(BinOp::Ne, exit_code, 0);
                b.branch_nonzero(did_panic, bb_ok, bb_fail);

                b.switch_to(bb_fail);
                emit_print_and_flush(&mut b, fail_panic_fmt, name_off);
                let one = b.imm(1);
                b.return_(one);

                b.switch_to(bb_ok);
                emit_print_and_flush(&mut b, ok_panic_fmt, name_off);
                b.jmp(bb_after);

                b.switch_to(bb_after);
                continue;
            }

            if let Some(is_err) = emit_test_call(&mut b) {
                let bb_fail = b.new_block();
                let bb_ok = b.new_block();
                b.branch_nonzero(is_err, bb_fail, bb_ok);

                b.switch_to(bb_fail);
                emit_print_and_flush(&mut b, fail_fmt, name_off);
                let one = b.imm(1);
                b.return_(one);

                b.switch_to(bb_ok);
            }
            emit_print_and_flush(&mut b, ok_fmt, name_off);
            b.jmp(bb_after);
            b.switch_to(bb_after);
        }

        let tot_v = b.load_local(passed_slot, LoadKind::I64);
        let s_ptr = b.imm_data(sum_fmt);
        let mut sw = ArgWidths::default();
        sw.set(0, 8);
        sw.set(1, 8);
        let cs = b.call_ext(printf_bind, vec![s_ptr, tot_v], FpMask::EMPTY, false);
        b.set_call_arg_widths(cs, sw);
        b.set_call_variadic(cs, 1);

        let z = b.imm(0);
        b.return_(z);
        b.place_region_members();
        b.set_end_pc(wrapper_pc + 1);
        self.ssa_funcs.push(b.finish());
    }

    fn finish(mut self) -> Program {
        type DylibGroup = (&'static str, &'static str, Vec<(usize, Binding)>);
        let mut dylib_groups: Vec<DylibGroup> = Vec::new();
        for (old_idx, (lib, binding)) in self.bindings.into_iter().enumerate() {
            let (name, path) = lib.name_and_path(self.target);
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
                    name: String::from(name),
                    path: String::from(path),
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
                        crate::c5::ir::Inst::CallExt { binding_idx, .. }
                        | crate::c5::ir::Inst::ImmExtCode(binding_idx) => {
                            *binding_idx = remap[*binding_idx as usize];
                        }
                        _ => {}
                    }
                }
                for blk in &mut f.blocks {
                    if let crate::c5::ir::Terminator::TailExt(binding_idx) = &mut blk.terminator {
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

        let source_files: Vec<String> = if self.hir.debug_sources.is_empty() {
            vec![String::from("<rust>")]
        } else {
            self.hir
                .debug_sources
                .iter()
                .map(|(n, _)| n.clone())
                .collect()
        };
        let source_path = source_files.first().cloned().unwrap_or_default();
        let entry_name = if self.entry_pc != 0 {
            Some(String::from("main"))
        } else {
            None
        };

        let asm_comments = if self.target.is_aarch64() {
            crate::c5::asm::AsmComments::A64
        } else {
            crate::c5::asm::AsmComments::X86
        };
        let file_asm: Vec<String> = self
            .hir
            .file_asm
            .iter()
            .map(|a| crate::c5::asm::prepare_file_asm_text(&a.template, asm_comments).text)
            .collect();

        Program {
            target: self.target,
            data: self.data,
            file_asm,
            asm_weak_names: Vec::new(),
            asm_global_names: Vec::new(),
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
            tls_extern_data_relocs: Vec::new(),
            tls_code_relocs: Vec::new(),
            exports: self.exports,
            exported_objects: self.exported_objects,
            dylibs,
            dllmain_pc: None,
            source_files,
            source_path,
            variables: self.variables,
            structs: self.dwarf.structs,
            typedefs: self.dwarf.typedefs,
            prototypes: Vec::new(),
            enums: self.dwarf.enums,
            entry_name,
            entry_pragma: None,
            default_libs,
            linker_directives: Vec::new(),
            auto_includes: Vec::new(),
            freestanding: self.freestanding,
            x86_features: crate::c5::X86Features::NONE,
            no_fp_regs: self.no_fp_regs,
            strlen_folds: false,
            subsystem: None,
            finished_functions: Vec::new(),
            symbols: self.symbols,
            synthetic_ssa_funcs: Vec::new(),
            user_ssa_funcs: self.ssa_funcs,
            extern_function_imports: self.extern_function_imports,
            init_funcs: self.init_funcs,
            function_aliases: Vec::new(),
        }
    }
}

fn classify_init_fini_section(sec: &str) -> Option<(bool, Option<u32>)> {
    if sec.contains("__mod_init_func") {
        return Some((false, None));
    }
    if sec.contains("__mod_term_func") {
        return Some((true, None));
    }
    if sec == ".init_array" || sec == ".ctors" {
        return Some((false, None));
    }
    if let Some(rest) = sec.strip_prefix(".init_array.") {
        return Some((false, rest.parse::<u32>().ok()));
    }
    if sec == ".fini_array" || sec == ".dtors" {
        return Some((true, None));
    }
    if let Some(rest) = sec.strip_prefix(".fini_array.") {
        return Some((true, rest.parse::<u32>().ok()));
    }
    if sec.starts_with(".CRT$XC") || sec.starts_with(".CRT$XI") {
        return Some((false, None));
    }
    if sec.starts_with(".CRT$XP") || sec.starts_with(".CRT$XT") {
        return Some((true, None));
    }
    None
}

fn make_symbol(name: String, token: i64) -> Symbol {
    Symbol {
        name,
        token,
        ..Symbol::default()
    }
}

pub(crate) fn compute_abi_sig(
    types: &TypeTable,
    target: Target,
    param_tys: &[TypeId],
    ret_ty: TypeId,
) -> AbiSig {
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
        TypeKind::Enum(e) => {
            if let Some(niche) = e.niche {
                load_kind_for(types, niche.niche_ty)
            } else {
                load_kind_for(types, e.tag_ty)
            }
        }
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
        TypeKind::Enum(e) => {
            if let Some(niche) = e.niche {
                store_kind_for(types, niche.niche_ty)
            } else {
                store_kind_for(types, e.tag_ty)
            }
        }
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
        TypeKind::Enum(e) if !e.has_payload => c5_type_tag(types, e.tag_ty),
        TypeKind::Enum(e) if e.niche.is_some_and(|n| n.is_scalar(types, e.size)) => {
            c5_type_tag(types, e.niche.unwrap().niche_ty)
        }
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

fn c_library_binding(target: Target, name: &str) -> (CLibrary, &str) {
    if !is_known_libm_fn(name) {
        return (CLibrary::C, name);
    }
    match target {
        Target::MacOSAarch64 => (CLibrary::C, name),
        Target::LinuxX64 | Target::LinuxAarch64 => (CLibrary::Math, name),
        Target::WindowsX64 | Target::WindowsAarch64 => match name {
            "acos" | "asin" | "atan" | "atan2" | "ceil" | "cos" | "cosh" | "exp" | "fabs"
            | "floor" | "fmod" | "ldexp" | "log" | "log10" | "modf" | "sin" | "sinh" | "sqrt"
            | "tan" | "tanh" => (CLibrary::C, name),
            _ => (CLibrary::Math, name),
        },
    }
}

fn is_known_libm_fn(name: &str) -> bool {
    matches!(
        name,
        "sin"
            | "cos"
            | "tan"
            | "asin"
            | "acos"
            | "atan"
            | "atan2"
            | "sinh"
            | "cosh"
            | "tanh"
            | "exp"
            | "exp2"
            | "log"
            | "log2"
            | "log10"
            | "pow"
            | "sqrt"
            | "fabs"
            | "floor"
            | "ceil"
            | "round"
            | "trunc"
            | "fmod"
            | "hypot"
            | "fma"
            | "sinf"
            | "cosf"
            | "tanf"
            | "expf"
            | "logf"
            | "powf"
            | "sqrtf"
            | "fabsf"
            | "floorf"
            | "ceilf"
            | "roundf"
            | "truncf"
            | "fmodf"
            | "fmaf"
    )
}

fn is_known_libc_fn(target: Target, name: &str) -> bool {
    let is_c_std = matches!(
        name,
        "malloc"
            | "calloc"
            | "realloc"
            | "free"
            | "memcpy"
            | "memmove"
            | "memset"
            | "memcmp"
            | "memchr"
            | "strlen"
            | "strcmp"
            | "_snprintf"
            | "puts"
            | "putchar"
            | "fflush"
            | "fopen"
            | "fclose"
            | "fread"
            | "fwrite"
            | "fseek"
            | "ftell"
            | "exit"
            | "_exit"
            | "abort"
            | "getenv"
            | "time"
            | "clock"
            | "rand"
            | "srand"
            | "strtod"
            | "strtof"
            | "strtol"
            | "strtoul"
            | "remove"
            | "system"
    );
    if is_c_std {
        return true;
    }
    if !target.is_windows() {
        return matches!(
            name,
            "printf"
                | "fprintf"
                | "snprintf"
                | "sprintf"
                | "open"
                | "close"
                | "read"
                | "write"
                | "lseek"
                | "isatty"
                | "unlink"
                | "setenv"
                | "unsetenv"
                | "getcwd"
                | "access"
                | "mkdir"
                | "getpid"
                | "usleep"
                | "sched_yield"
                | "sysconf"
                | "posix_memalign"
                | "__error"
                | "__errno_location"
                | "pthread_self"
                | "pthread_key_create"
                | "pthread_getspecific"
                | "pthread_setspecific"
                | "pthread_attr_init"
                | "pthread_attr_destroy"
                | "pthread_attr_setstacksize"
                | "pthread_create"
                | "pthread_join"
                | "pthread_detach"
                | "getrlimit64"
                | "setrlimit64"
                | "getifaddrs"
                | "freeifaddrs"
        );
    }
    false
}

struct Reachability {
    fns: Vec<bool>,
    externs: Vec<bool>,
    globals: Vec<bool>,
    vtables: Vec<bool>,
    asm_sym_fns: alloc::collections::BTreeSet<FnId>,
    asm_sym_globals: alloc::collections::BTreeSet<GlobalId>,
}

struct ReachState {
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

impl ReachState {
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

    fn visit_block(&mut self, blk: &crate::rust::hir::HirBlock) {
        for st in &blk.stmts {
            match st {
                crate::rust::hir::HirStmt::Let { init, .. } => {
                    if let Some(e) = init {
                        self.visit_expr(e);
                    }
                }
                crate::rust::hir::HirStmt::Expr { expr, .. } => self.visit_expr(expr),
                crate::rust::hir::HirStmt::StorageDead { .. } => {}
            }
        }
        if let Some(t) = &blk.tail {
            self.visit_expr(t);
        }
    }

    fn visit_expr(&mut self, e: &crate::rust::hir::HirExpr) {
        use crate::rust::hir::HirExprKind;
        match &e.kind {
            HirExprKind::FnRef(fid) => self.mark_fn(*fid),
            HirExprKind::ExternFnRef(eid) => self.mark_ext(*eid),
            HirExprKind::Global(gid) => self.mark_glo(*gid),
            HirExprKind::ConstBytes(cb) => self.visit_relocs(&cb.relocs),
            HirExprKind::Block { block, .. } | HirExprKind::Loop { body: block, .. } => {
                self.visit_block(block);
            }
            HirExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                self.visit_expr(cond);
                self.visit_block(then_blk);
                if let Some(ee) = else_expr {
                    self.visit_expr(ee);
                }
            }
            HirExprKind::Match(m) => {
                self.visit_expr(&m.scrutinee);
                for a in &m.arms {
                    if let Some(g) = &a.guard {
                        self.visit_expr(g);
                    }
                    self.visit_expr(&a.body);
                }
            }
            HirExprKind::Break { value, .. } | HirExprKind::Return { value } => {
                if let Some(v) = value {
                    self.visit_expr(v);
                }
            }
            HirExprKind::UnsizeToDyn { expr, vtable } => {
                self.mark_vt(*vtable);
                self.visit_expr(expr);
            }
            HirExprKind::Unary { expr, .. }
            | HirExprKind::Cast { expr }
            | HirExprKind::DynUpcast { expr, .. }
            | HirExprKind::Transmute(expr)
            | HirExprKind::UnionInit { value: expr, .. }
            | HirExprKind::ArrayRepeat { value: expr, .. }
            | HirExprKind::Field { base: expr, .. }
            | HirExprKind::UnionField { base: expr, .. }
            | HirExprKind::ArrayToSlice {
                array_ptr: expr, ..
            }
            | HirExprKind::DropBoxDyn { ptr: expr, .. }
            | HirExprKind::SliceLen(expr)
            | HirExprKind::SlicePtr(expr) => self.visit_expr(expr),
            HirExprKind::Binary { lhs, rhs, .. }
            | HirExprKind::Assign { lhs, rhs }
            | HirExprKind::CompoundAssign { lhs, rhs, .. }
            | HirExprKind::Index {
                base: lhs,
                index: rhs,
            }
            | HirExprKind::MakeSlice { ptr: lhs, len: rhs }
            | HirExprKind::PtrWrite {
                dst: lhs, val: rhs, ..
            } => {
                self.visit_expr(lhs);
                self.visit_expr(rhs);
            }
            HirExprKind::AssertEq(ae) => {
                self.visit_expr(&ae.lhs);
                self.visit_expr(&ae.rhs);
            }
            HirExprKind::AtomicOp(ao) => {
                if let Some(p) = &ao.ptr {
                    self.visit_expr(p);
                }
                if let Some(v) = &ao.val {
                    self.visit_expr(v);
                }
                if let Some(v2) = &ao.val2 {
                    self.visit_expr(v2);
                }
            }
            HirExprKind::CallDirect { callee, args } => {
                self.mark_fn(*callee);
                for a in args {
                    self.visit_expr(a);
                }
            }
            HirExprKind::CallExtern { callee, args } => {
                self.mark_ext(*callee);
                for a in args {
                    self.visit_expr(a);
                }
            }
            HirExprKind::CallIndirect(ci) => {
                self.visit_expr(&ci.callee);
                for a in &ci.args {
                    self.visit_expr(a);
                }
            }
            HirExprKind::DynMethodCall(dmc) => {
                self.visit_expr(&dmc.receiver);
                for a in &dmc.args {
                    self.visit_expr(a);
                }
            }
            HirExprKind::StructInit { fields } => {
                for (_, fe) in fields {
                    self.visit_expr(fe);
                }
            }
            HirExprKind::EnumInit(ei) => {
                for (_, fe) in &ei.fields {
                    self.visit_expr(fe);
                }
            }
            HirExprKind::TupleInit(es) | HirExprKind::ArrayInit(es) => {
                for x in es {
                    self.visit_expr(x);
                }
            }
            HirExprKind::FormatPrint(fp) => {
                for x in &fp.args {
                    self.visit_expr(x);
                }
            }
            HirExprKind::Panic(p) => {
                for x in &p.args {
                    self.visit_expr(x);
                }
            }
            HirExprKind::Slice {
                base, start, end, ..
            } => {
                self.visit_expr(base);
                if let Some(s) = start {
                    self.visit_expr(s);
                }
                if let Some(en) = end {
                    self.visit_expr(en);
                }
            }
            HirExprKind::BuiltinInt { lhs, rhs, .. }
            | HirExprKind::BuiltinFloat { lhs, rhs, .. } => {
                self.visit_expr(lhs);
                if let Some(r) = rhs {
                    self.visit_expr(r);
                }
            }
            HirExprKind::Await(aw) => {
                self.visit_expr(&aw.into_fut);
                if let Some(fid) = &aw.poll_fn {
                    self.mark_fn(*fid);
                }
            }
            HirExprKind::InlineAsm(asm) => {
                for op in &asm.operands {
                    match op {
                        HirAsmOperand::In { expr, .. } => self.visit_expr(expr),
                        HirAsmOperand::Out { place: Some(p), .. } => self.visit_expr(p),
                        HirAsmOperand::Out { place: None, .. } => {}
                        HirAsmOperand::InOut {
                            in_expr, out_place, ..
                        } => {
                            self.visit_expr(in_expr);
                            if let Some(p) = out_place {
                                self.visit_expr(p);
                            }
                        }
                    }
                }
                for blk in &asm.labels {
                    self.visit_block(blk);
                }
                for &fid in &asm.sym_fns {
                    self.asm_sym_fns.insert(fid);
                    self.mark_fn(fid);
                }
                for &gid in &asm.sym_globals {
                    self.asm_sym_globals.insert(gid);
                    self.mark_glo(gid);
                }
            }
            HirExprKind::NakedAsm(na) => {
                for &fid in &na.sym_fns {
                    self.asm_sym_fns.insert(fid);
                    self.mark_fn(fid);
                }
                for &gid in &na.sym_globals {
                    self.asm_sym_globals.insert(gid);
                    self.mark_glo(gid);
                }
            }
            HirExprKind::Unit
            | HirExprKind::IntLit(_)
            | HirExprKind::FloatLit(_)
            | HirExprKind::BoolLit(_)
            | HirExprKind::CharLit(_)
            | HirExprKind::SizeOf(_)
            | HirExprKind::AlignOf(_)
            | HirExprKind::StrLit(_)
            | HirExprKind::ByteStrLit(_)
            | HirExprKind::CStrLit(_)
            | HirExprKind::Local(_)
            | HirExprKind::Continue { .. } => {}
        }
    }
}

fn compute_reachability(hir: &HirProgram, test_mode: bool, freestanding: bool) -> Reachability {
    let mut st = ReachState {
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

    let is_builtin_file = |fid: crate::rust::FileId| -> bool {
        hir.debug_sources
            .get(fid.0 as usize)
            .is_some_and(|(name, _)| name == "<core>" || name == "<std>")
    };

    if let Some(ef) = hir.entry_fn {
        st.mark_fn(ef);
    }
    if test_mode {
        for t in &hir.tests {
            st.mark_fn(t.fn_id);
        }
    }
    if let Some(ph) = hir.panic_handler {
        st.mark_fn(ph);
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
    let is_lib =
        hir.entry_fn.is_none() && !test_mode && !freestanding && hir.panic_handler.is_none();
    for f in &hir.fns {
        if f.is_exported || (is_lib && !is_builtin_file(f.file)) {
            st.mark_fn(f.id);
        }
    }
    if is_lib {
        for vt in &hir.vtables {
            st.mark_vt(vt.id);
        }
    }
    for g in &hir.globals {
        if g.is_exported
            || g.is_used
            || g.link_section.is_some()
            || (is_lib && !is_builtin_file(g.file))
        {
            st.mark_glo(g.id);
        }
    }

    while !st.fn_queue.is_empty() || !st.glo_queue.is_empty() || !st.vt_queue.is_empty() {
        while let Some(fid) = st.fn_queue.pop() {
            let hfn = &hir.fns[fid.0 as usize];
            if let Some(meta) = &hfn.async_meta {
                st.mark_fn(meta.drop_fn);
                for ap in &meta.await_points {
                    if let Some(df) = ap.drop_fn {
                        st.mark_fn(df);
                    }
                }
            }
            st.visit_block(&hfn.body);
        }
        while let Some(gid) = st.glo_queue.pop() {
            if let HirGlobalInit::Bytes { relocs, .. } = &hir.globals[gid.0 as usize].init {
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

    Reachability {
        fns: st.fns,
        externs: st.externs,
        globals: st.globals,
        vtables: st.vtables,
        asm_sym_fns: st.asm_sym_fns,
        asm_sym_globals: st.asm_sym_globals,
    }
}
