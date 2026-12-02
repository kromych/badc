//! Lowering typed C3 HIR directly onto `badc::c5::program::Program` SSA IR.

mod abi;
mod builtins;
mod expr;
mod int128;
mod stmt;
mod vec;

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::c5::codegen::ssa::build::SsaBuilder;
use crate::c5::codegen::{ArgAgg, ArgPlacement, CallConv, Target, plan_param_regs_aggs};
use crate::c5::compiler::types::UNSIGNED_BIT;
use crate::c5::ir::{AggDesc, ArgWidths, BinOp, FpMask, FunctionSsa, LoadKind, StoreKind, ValueId};
use crate::c5::op::Intrinsic;
use crate::c5::preprocessor::{Binding, DylibSpec};
use crate::c5::program::{DataReloc, ExportedFunction, Program};
use crate::c5::symbol::{Linkage, Symbol};
use crate::c5::token::{Token, Ty};

use self::abi::{C3ReturnAbi, c3_param_agg_desc, c3_return_abi};
use super::hir::{EntryKind, ExternFnInfo, FnId, GlobalId, GlobalInit, TypedFn, TypedProgram};
use super::span::LineMap;
use super::types::{TypeId, TypeKind, TypeTable};

/// Options controlling C3 SSA lowering.
#[derive(Debug, Clone)]
pub struct LowerOptions {
    pub runtime_checks: bool,
    pub test_mode: bool,
    pub debug_sources: Vec<(String, LineMap)>,
    pub primary_source_idx: usize,
}

impl Default for LowerOptions {
    fn default() -> Self {
        Self {
            runtime_checks: true,
            test_mode: false,
            debug_sources: Vec::new(),
            primary_source_idx: 0,
        }
    }
}

/// Lower a semantically analyzed C3 program into a `badc::Program`.
pub fn lower_to_program(typed: &TypedProgram, target: Target, opts: LowerOptions) -> Program {
    let mut ctx = ModuleIrGen::new(typed, target, opts);
    ctx.layout_faults();
    ctx.layout_globals();
    ctx.predeclare_symbols();
    ctx.lower_all_fns();
    ctx.emit_entry_wrapper();
    ctx.finish()
}

fn make_symbol(name: String, token: i64) -> Symbol {
    Symbol {
        name,
        token,
        ..Symbol::default()
    }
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
    pub ret_abi: C3ReturnAbi,
    pub ret_is_fp: bool,
    pub ret_c5_tag: Option<i64>,
}

pub(crate) struct ModuleIrGen<'a> {
    pub(crate) typed: &'a TypedProgram,
    pub(crate) target: Target,
    pub(crate) runtime_checks: bool,
    pub(crate) test_mode: bool,
    pub(crate) debug_sources: Vec<(String, LineMap)>,
    pub(crate) primary_source_idx: usize,
    pub(crate) data: Vec<u8>,
    pub(crate) data_object_starts: Vec<i64>,
    pub(crate) const_data_ranges: Vec<(i64, i64)>,
    pub(crate) data_pad_ranges: Vec<(i64, i64)>,
    pub(crate) data_relocs: Vec<DataReloc>,
    pub(crate) tls_data: Vec<u8>,
    pub(crate) tls_init_size: usize,
    pub(crate) global_offsets: Vec<Option<i64>>,
    pub(crate) global_is_tls: Vec<bool>,
    pub(crate) global_sym_indices: Vec<Option<u32>>,
    pub(crate) fault_offsets: Vec<i64>,
    pub(crate) string_cache: BTreeMap<Vec<u8>, i64>,
    pub(crate) symbols: Vec<Symbol>,
    pub(crate) fn_ent_pcs: BTreeMap<FnId, usize>,
    pub(crate) fn_abis: BTreeMap<FnId, AbiSig>,
    pub(crate) next_ent_pc: usize,
    pub(crate) ssa_funcs: Vec<FunctionSsa>,
    pub(crate) libc_bindings: Vec<Binding>,
    pub(crate) libm_bindings: Vec<Binding>,
    pub(crate) binding_map: BTreeMap<String, i64>,
    pub(crate) extern_fn_pcs: BTreeMap<FnId, usize>,
    pub(crate) extern_function_imports: Vec<(usize, String)>,
    pub(crate) exports: Vec<ExportedFunction>,
    pub(crate) entry_pc: usize,
}

impl<'a> ModuleIrGen<'a> {
    fn new(typed: &'a TypedProgram, target: Target, opts: LowerOptions) -> Self {
        Self {
            typed,
            target,
            runtime_checks: opts.runtime_checks,
            test_mode: opts.test_mode,
            debug_sources: opts.debug_sources,
            primary_source_idx: opts.primary_source_idx,
            data: alloc::vec![0u8; crate::c5::layout::DATA_GUARD],
            data_object_starts: Vec::new(),
            const_data_ranges: Vec::new(),
            data_pad_ranges: Vec::new(),
            data_relocs: Vec::new(),
            tls_data: Vec::new(),
            tls_init_size: 0,
            global_offsets: alloc::vec![None; typed.globals.len()],
            global_is_tls: alloc::vec![false; typed.globals.len()],
            global_sym_indices: alloc::vec![None; typed.globals.len()],
            fault_offsets: Vec::new(),
            string_cache: BTreeMap::new(),
            symbols: Vec::new(),
            fn_ent_pcs: BTreeMap::new(),
            fn_abis: BTreeMap::new(),
            next_ent_pc: 1,
            ssa_funcs: Vec::new(),
            libc_bindings: Vec::new(),
            libm_bindings: Vec::new(),
            binding_map: BTreeMap::new(),
            extern_fn_pcs: BTreeMap::new(),
            extern_function_imports: Vec::new(),
            exports: Vec::new(),
            entry_pc: 0,
        }
    }

    pub(crate) fn alloc_ent_pc(&mut self) -> usize {
        // Reserve [pc, pc+1] so every defined function has end_pc > ent_pc
        // and pc_to_native[pc_extent] never collides with the last function's ent_pc.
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

    fn layout_faults(&mut self) {
        // Each faultdef gets a unique non-zero address pointing to its name string.
        for f in &self.typed.faults {
            let off = self.intern_bytes(f.qualified.as_bytes(), true);
            self.fault_offsets.push(off);
        }
    }

    fn layout_globals(&mut self) {
        for g in &self.typed.globals {
            let i = g.id.0 as usize;
            if g.is_extern {
                let sym_idx = self.symbols.len() as u32;
                let mut sym = make_symbol(g.link_name.clone(), Token::Id as i64);
                sym.class = Token::Glo as i64;
                sym.type_ = c5_type_tag(&self.typed.types, g.ty).unwrap_or(Ty::LongLong as i64);
                sym.linkage = Linkage::External;
                sym.is_extern_decl = true;
                sym.is_thread_local = g.is_tlocal;
                self.symbols.push(sym);
                self.global_sym_indices[i] = Some(sym_idx);
                self.global_is_tls[i] = g.is_tlocal;
                continue;
            }
            let sz = self.typed.types.size_of(g.ty).max(1) as usize;
            let al = self.typed.types.align_of(g.ty).max(1) as usize;
            if g.is_tlocal {
                let cur = self.tls_data.len();
                let aligned = cur.next_multiple_of(al);
                self.tls_data.resize(aligned, 0);
                let off = self.tls_data.len() as i64;
                let mut init_bytes = alloc::vec![0u8; sz];
                if let Some(GlobalInit::Bytes(ref b)) = g.init {
                    let n = b.len().min(sz);
                    init_bytes[..n].copy_from_slice(&b[..n]);
                    self.tls_data.extend_from_slice(&init_bytes);
                    self.tls_init_size = self.tls_data.len();
                } else {
                    self.tls_data.extend_from_slice(&init_bytes);
                }
                self.global_offsets[i] = Some(off);
                self.global_is_tls[i] = true;
                continue;
            }

            let off = match &g.init {
                Some(GlobalInit::Bytes(b)) => {
                    let mut buf = alloc::vec![0u8; sz];
                    let n = b.len().min(sz);
                    buf[..n].copy_from_slice(&b[..n]);
                    self.alloc_data(&buf, al, g.is_const)
                }
                Some(GlobalInit::StringSlice(sbytes)) => {
                    let str_off = self.intern_bytes(sbytes, true);
                    let mut buf = alloc::vec![0u8; 16];
                    buf[8..16].copy_from_slice(&(sbytes.len() as u64).to_le_bytes());
                    let slice_off = self.alloc_data(&buf, 8, g.is_const);
                    self.data_relocs.push(DataReloc {
                        data_offset: slice_off as u64,
                        target_offset: str_off as u64,
                        target_anchor: str_off as u64,
                        target_sym: None,
                    });
                    slice_off
                }
                _ => {
                    let buf = alloc::vec![0u8; sz];
                    self.alloc_data(&buf, al, false)
                }
            };
            self.global_offsets[i] = Some(off);
            let sym_idx = self.symbols.len() as u32;
            let mut sym = make_symbol(g.link_name.clone(), Token::Id as i64);
            sym.class = Token::Glo as i64;
            sym.type_ = c5_type_tag(&self.typed.types, g.ty).unwrap_or(Ty::LongLong as i64);
            sym.val = off;
            sym.data_byte_size = sz as i64;
            sym.data_align = al as i64;
            sym.defined_here = true;
            sym.has_initializer = true;
            sym.linkage = if g.is_exported {
                Linkage::External
            } else {
                Linkage::Internal
            };
            self.symbols.push(sym);
            self.global_sym_indices[i] = Some(sym_idx);
        }
    }

    fn predeclare_symbols(&mut self) {
        // Assign ent_pcs and ABIs to every C3 function.
        for f in &self.typed.fns {
            let pc = self.alloc_ent_pc();
            self.fn_ent_pcs.insert(f.id, pc);
            let params: Vec<TypeId> = f
                .params
                .iter()
                .map(|lid| f.locals[lid.0 as usize].ty)
                .collect();
            let abi = compute_abi_sig(&self.typed.types, self.target, &params, f.ret);
            self.fn_abis.insert(f.id, abi);

            let mut sym = make_symbol(f.link_name.clone(), Token::Id as i64);
            sym.class = Token::Fun as i64;
            sym.val = pc as i64;
            sym.defined_here = true;
            sym.type_ = c5_type_tag(&self.typed.types, f.ret).unwrap_or(Ty::Int as i64);
            sym.linkage = if f.is_exported {
                Linkage::External
            } else {
                Linkage::Internal
            };
            sym.is_noreturn = f.is_noreturn;
            self.symbols.push(sym);
            if f.is_exported {
                self.exports.push(ExportedFunction {
                    name: f.link_name.clone(),
                    ent_pc: pc,
                });
            }
        }

        // Predeclare extern functions (either known libc/libm binding or external object symbol).
        for ef in &self.typed.extern_fns {
            let abi = compute_abi_sig(&self.typed.types, self.target, &ef.params, ef.ret);
            self.fn_abis.insert(ef.id, abi);
            if is_known_libc_fn(&ef.link_name) || is_known_libm_fn(&ef.link_name) {
                self.ensure_libc_binding(ef);
            } else {
                let placeholder_pc = self.alloc_ent_pc();
                let mut sym = make_symbol(ef.link_name.clone(), Token::Id as i64);
                sym.class = Token::Fun as i64;
                sym.val = placeholder_pc as i64;
                sym.defined_here = false;
                sym.linkage = Linkage::External;
                sym.type_ = c5_type_tag(&self.typed.types, ef.ret).unwrap_or(Ty::Int as i64);
                sym.is_noreturn = ef.is_noreturn;
                self.symbols.push(sym);
                self.extern_fn_pcs.insert(ef.id, placeholder_pc);
                self.extern_function_imports
                    .push((placeholder_pc, ef.link_name.clone()));
            }
        }
    }

    pub(crate) fn ensure_named_libc_binding(
        &mut self,
        name: &str,
        params: &[TypeId],
        ret: TypeId,
        is_variadic: bool,
    ) -> i64 {
        if let Some(&idx) = self.binding_map.get(name) {
            return idx;
        }
        let info = ExternFnInfo {
            id: FnId(u32::MAX),
            name: String::from(name),
            link_name: String::from(name),
            params: params.to_vec(),
            ret,
            is_variadic,
            is_noreturn: matches!(name, "exit" | "abort"),
        };
        self.ensure_libc_binding(&info)
    }

    pub(crate) fn ensure_libc_binding(&mut self, ef: &ExternFnInfo) -> i64 {
        if let Some(&idx) = self.binding_map.get(&ef.link_name) {
            return idx;
        }
        let real_symbol = if self.target == Target::MacOSAarch64 {
            format!("_{}", ef.link_name)
        } else {
            ef.link_name.clone()
        };
        let param_types: Vec<i64> = ef
            .params
            .iter()
            .map(|&t| c5_type_tag(&self.typed.types, t).unwrap_or(Ty::LongLong as i64))
            .collect();
        let return_type_tag = if ef.ret == TypeId::VOID {
            None
        } else {
            c5_type_tag(&self.typed.types, ef.ret)
        };
        let binding = Binding {
            is_variadic: ef.is_variadic,
            prototyped: true,
            fixed_args: param_types.len(),
            return_type_tag,
            param_types,
            local_name: ef.link_name.clone(),
            real_symbol,
            is_data: false,
        };
        let is_linux_math = matches!(self.target, Target::LinuxX64 | Target::LinuxAarch64)
            && is_known_libm_fn(&ef.link_name);
        // Flat binding indices are laid out as `[libc_bindings..., libm_bindings...]`.
        // Keep one unified list during lowering and split in `finish()` only by tracking
        // a single contiguous index space.
        let idx = if is_linux_math {
            // Reserve index in libm pool (remapped at finish via offset? Simpler:
            // keep `libc_bindings` and `libm_bindings` disjoint by emitting `libm` only
            // after `libc`? No -- indices cannot shift once emitted into CallExt!
            // So store a single list of `(is_libm, Binding)` and emit 1-binding or
            // grouped DylibSpecs preserving exact flat index order!)
            let flat = (self.libc_bindings.len() + self.libm_bindings.len()) as i64;
            self.libm_bindings.push(binding);
            flat
        } else {
            let flat = (self.libc_bindings.len() + self.libm_bindings.len()) as i64;
            self.libc_bindings.push(binding);
            flat
        };
        self.binding_map.insert(ef.link_name.clone(), idx);
        idx
    }

    fn lower_all_fns(&mut self) {
        for f in self.typed.fns.clone() {
            self.lower_fn(&f);
        }
    }

    fn lower_fn(&mut self, f: &TypedFn) {
        let ent_pc = self.fn_ent_pcs[&f.id];
        let abi = self.fn_abis[&f.id].clone();
        let mut b = SsaBuilder::new(ent_pc, abi.params.len(), false);
        b.set_name(f.link_name.clone());
        b.set_param_widths(abi.widths);
        for (i, ap) in abi.params.iter().enumerate() {
            if ap.is_fp {
                b.mark_param_fp(i);
            }
        }
        if let Some(desc) = abi.ret_abi.agg_desc() {
            let idx = b.intern_agg_desc(desc.clone());
            b.set_ret_agg(idx);
        }
        if abi.ret_abi.is_indirect() {
            let slot = b.alloc_synthetic_local();
            b.set_indirect_result_slot(slot);
        }
        b.set_ret_is_fp(abi.ret_is_fp);
        if let Some(tag) = abi.ret_c5_tag {
            b.set_ret_type_tag(tag, self.target);
        }
        let _alloca = b.alloca_init(0);

        // Allocate stack slots for every local (including parameters).
        let mut local_slots: Vec<i64> = Vec::with_capacity(f.locals.len());
        for loc in &f.locals {
            if self.typed.types.is_aggregate(loc.ty) {
                let sz = self.typed.types.size_of(loc.ty).max(1) as i64;
                let al = self.typed.types.align_of(loc.ty).max(1) as i64;
                local_slots.push(b.alloc_synthetic_struct(sz, al));
            } else {
                local_slots.push(b.alloc_synthetic_local());
            }
        }
        let shift = usize::from(abi.ret_abi.is_out_ptr());
        let ret_out_slot = if abi.ret_abi.is_out_ptr() {
            Some(b.alloc_synthetic_local())
        } else {
            None
        };

        // Register host-ABI aggregate parameters so the backend scatters them directly
        // into their body-local slots without an SSA entry copy.
        let mut param_agg_indices: Vec<Option<u32>> = alloc::vec![None; abi.params.len()];
        let mut param_local_slots: Vec<i64> = alloc::vec![0; abi.params.len()];
        let mut arg_aggs_for_plan: Vec<Option<ArgAgg>> = alloc::vec![None; abi.params.len()];
        for (p_idx, &pid) in f.params.iter().enumerate() {
            let abi_idx = shift + p_idx;
            if let Some(desc) = &abi.param_agg_descs[abi_idx] {
                arg_aggs_for_plan[abi_idx] = Some(ArgAgg::new(desc, self.target.abi()));
                param_agg_indices[abi_idx] = Some(b.intern_agg_desc(desc.clone()));
                param_local_slots[abi_idx] = local_slots[pid.0 as usize];
            }
        }
        if param_agg_indices.iter().any(Option::is_some) {
            b.set_param_aggs(param_agg_indices.clone(), param_local_slots);
        }

        // Pick up remaining incoming parameters per target ABI.
        let plan = plan_param_regs_aggs(
            abi.params.len(),
            &abi.fp_mask,
            self.target.abi(),
            &arg_aggs_for_plan,
            abi.widths,
        );
        let mut incoming: Vec<Option<ValueId>> = Vec::with_capacity(abi.params.len());
        for (i, ap) in abi.params.iter().enumerate() {
            if param_agg_indices[i].is_some() {
                incoming.push(None);
                continue;
            }
            let val = match plan.placements.get(i) {
                Some(ArgPlacement::IntReg(_)) => {
                    let rk = match ap.load {
                        k @ (LoadKind::I8 | LoadKind::I16 | LoadKind::I32) => k,
                        _ => LoadKind::I64,
                    };
                    b.param_ref(i as u32, rk)
                }
                Some(ArgPlacement::FpReg(_)) => {
                    let v = b.param_ref(i as u32, ap.load);
                    if ap.is_f32 { b.mark_f32(v) } else { v }
                }
                _ => b.load_local(2 + i as i64, ap.load),
            };
            incoming.push(Some(val));
        }

        if let Some(ro_slot) = ret_out_slot
            && let Some(val) = incoming[0]
        {
            b.store_local(ro_slot, val, StoreKind::I64);
        }
        for (p_idx, &pid) in f.params.iter().enumerate() {
            let abi_idx = shift + p_idx;
            if param_agg_indices[abi_idx].is_some() {
                continue;
            }
            let val = incoming[abi_idx].expect("incoming param");
            let pty = f.locals[pid.0 as usize].ty;
            let slot = local_slots[pid.0 as usize];
            if self.typed.types.is_aggregate(pty) {
                let dst = b.local_addr(slot);
                let sz = self.typed.types.size_of(pty) as i64;
                let al = self.typed.types.align_of(pty).max(1) as u32;
                if sz > 0 {
                    b.mcpy(dst, val, sz, al);
                }
            } else {
                let sk = abi.params[abi_idx].store;
                b.store_local(slot, val, sk);
            }
        }

        let mut fg = stmt::FuncIrGen {
            m: self,
            f,
            b,
            local_slots,
            ret_out_slot,
            ret_abi: abi.ret_abi,
            ret_ty: f.ret,
            defer_scopes: alloc::vec![Vec::new()],
            loop_targets: Vec::new(),
            terminated: false,
        };
        fg.emit_stmt_list(&f.body);
        if !fg.terminated {
            fg.emit_default_return();
        }
        fg.b.place_region_members();
        let mut func = fg.b.finish();
        func.end_pc = ent_pc + 1;
        func.is_noreturn = f.is_noreturn;
        self.ssa_funcs.push(func);
    }

    fn emit_entry_wrapper(&mut self) {
        if self.test_mode {
            self.emit_test_runner();
            return;
        }
        let Some(user_main) = self.typed.entry_fn else {
            return;
        };
        let ent_pc = self.alloc_ent_pc();
        self.entry_pc = ent_pc;

        let takes_c_args = matches!(
            self.typed.entry_kind,
            EntryKind::IntSliceArgs
                | EntryKind::VoidSliceArgs
                | EntryKind::IntCArgs
                | EntryKind::VoidCArgs
        );
        let nparams = if takes_c_args { 2 } else { 0 };
        let mut b = SsaBuilder::new(ent_pc, nparams, false);
        b.set_name(String::from("main"));
        let mut widths = ArgWidths::default();
        if takes_c_args {
            widths.set(0, 4);
            widths.set(1, 8);
        }
        b.set_param_widths(widths);
        b.set_ret_type_tag(Ty::Int as i64, self.target);
        let uses_alloca = matches!(
            self.typed.entry_kind,
            EntryKind::IntSliceArgs | EntryKind::VoidSliceArgs
        );
        let _alloca = if uses_alloca {
            let slot = b.alloc_synthetic_local();
            b.alloca_init(slot)
        } else {
            b.alloca_init(0)
        };

        let (argc_val, argv_val) = if takes_c_args {
            let plan = plan_param_regs_aggs(2, &FpMask::EMPTY, self.target.abi(), &[], widths);
            let a0 = match plan.placements.first() {
                Some(ArgPlacement::IntReg(_)) => b.param_ref(0, LoadKind::I32),
                _ => b.load_local(2, LoadKind::I32),
            };
            let a1 = match plan.placements.get(1) {
                Some(ArgPlacement::IntReg(_)) => b.param_ref(1, LoadKind::I64),
                _ => b.load_local(3, LoadKind::I64),
            };
            (Some(a0), Some(a1))
        } else {
            (None, None)
        };

        // 1. Run runtime global initializers.
        let runtime_inits: Vec<(GlobalId, TypeId, super::hir::TypedExpr)> = self
            .typed
            .globals
            .iter()
            .filter_map(|g| match &g.init {
                Some(GlobalInit::RuntimeExpr(e)) => Some((g.id, g.ty, e.clone())),
                _ => None,
            })
            .collect();
        if !runtime_inits.is_empty() {
            let dummy_fn = TypedFn {
                id: FnId(u32::MAX),
                name: String::from("__init"),
                link_name: String::from("__init"),
                params: Vec::new(),
                locals: Vec::new(),
                ret: TypeId::VOID,
                is_exported: false,
                is_noreturn: false,
                is_test: false,
                source_file: 0,
                init_priority: None,
                is_finalizer: false,
                body: Vec::new(),
                span: super::span::Span::DUMMY,
            };
            let mut fg = stmt::FuncIrGen {
                m: self,
                f: &dummy_fn,
                b,
                local_slots: Vec::new(),
                ret_out_slot: None,
                ret_abi: C3ReturnAbi::Scalar,
                ret_ty: TypeId::VOID,
                defer_scopes: alloc::vec![Vec::new()],
                loop_targets: Vec::new(),
                terminated: false,
            };
            for (gid, gty, expr) in &runtime_inits {
                let off = fg.m.global_offsets[gid.0 as usize].unwrap_or(0);
                let dst = if fg.m.global_is_tls[gid.0 as usize] {
                    fg.b.tls_addr(off)
                } else {
                    fg.b.imm_data(off)
                };
                fg.emit_store_expr_to_addr(expr, dst, *gty);
            }
            b = fg.b;
        }

        // 2. Run `@init` constructors in ascending priority order.
        let mut inits: Vec<(u32, usize)> = self
            .typed
            .fns
            .iter()
            .filter_map(|f| f.init_priority.map(|p| (p, self.fn_ent_pcs[&f.id])))
            .collect();
        inits.sort_by_key(|&(p, _)| p);
        for (_, pc) in inits {
            b.call(pc, Vec::new(), 0, false, FpMask::EMPTY, CallConv::Target);
        }

        // 3. Call user's `main`.
        let user_pc = self.fn_ent_pcs[&user_main];
        let rc = match self.typed.entry_kind {
            EntryKind::IntNoArgs => b.call(
                user_pc,
                Vec::new(),
                0,
                false,
                FpMask::EMPTY,
                CallConv::Target,
            ),
            EntryKind::VoidNoArgs => {
                b.call(
                    user_pc,
                    Vec::new(),
                    0,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                b.imm(0)
            }
            EntryKind::IntCArgs | EntryKind::VoidCArgs => {
                let args = alloc::vec![argc_val.unwrap(), argv_val.unwrap()];
                let r = b.call(user_pc, args, 2, false, FpMask::EMPTY, CallConv::Target);
                if self.typed.entry_kind == EntryKind::VoidCArgs {
                    b.imm(0)
                } else {
                    r
                }
            }
            EntryKind::IntSliceArgs | EntryKind::VoidSliceArgs => {
                let argc = argc_val.unwrap();
                let argv = argv_val.unwrap();
                let argc64 = b.extend(argc, LoadKind::I32);
                let bytes = b.binop_imm(BinOp::Mul, argc64, 16);
                let arr_ptr = b.intrinsic(Intrinsic::Alloca as i64, alloc::vec![bytes]);
                let strlen_bind = self.ensure_named_libc_binding(
                    "strlen",
                    &[TypeId::CHAR_PTR],
                    TypeId::USZ,
                    false,
                );
                let i_slot = b.alloc_synthetic_local();
                let zero = b.imm(0);
                b.store_local(i_slot, zero, StoreKind::I64);
                let cond_bb = b.new_block();
                let body_bb = b.new_block();
                let done_bb = b.new_block();
                b.jmp(cond_bb);
                b.switch_to(cond_bb);
                let iv = b.load_local(i_slot, LoadKind::I64);
                let cmp = b.binop(BinOp::Lt, iv, argc64);
                b.branch_nonzero(cmp, body_bb, done_bb);
                b.switch_to(body_bb);
                let iv2 = b.load_local(i_slot, LoadKind::I64);
                let argv_off = b.binop_imm(BinOp::Mul, iv2, 8);
                let p_cstr = b.binop(BinOp::Add, argv, argv_off);
                let cstr = b.load(p_cstr, LoadKind::I64);
                let slen = b.call_ext(strlen_bind, alloc::vec![cstr], FpMask::EMPTY, false);
                let elem_off = b.binop_imm(BinOp::Mul, iv2, 16);
                let elem_ptr = b.binop(BinOp::Add, arr_ptr, elem_off);
                b.store(elem_ptr, cstr, StoreKind::I64);
                let elem_len = b.binop_imm(BinOp::Add, elem_ptr, 8);
                b.store(elem_len, slen, StoreKind::I64);
                let next_i = b.binop_imm(BinOp::Add, iv2, 1);
                b.store_local(i_slot, next_i, StoreKind::I64);
                b.jmp(cond_bb);
                b.switch_to(done_bb);

                let slice_align = if self.target == Target::WindowsX64 {
                    16
                } else {
                    8
                };
                let slice_slot = b.alloc_synthetic_struct(16, slice_align);
                let s_addr = b.local_addr(slice_slot);
                b.store(s_addr, arr_ptr, StoreKind::I64);
                let s_len = b.binop_imm(BinOp::Add, s_addr, 8);
                b.store(s_len, argc64, StoreKind::I64);
                let r = b.call(
                    user_pc,
                    alloc::vec![s_addr],
                    1,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                if let Some(desc) = self
                    .fn_abis
                    .get(&user_main)
                    .and_then(|a| a.param_agg_descs.first())
                    .and_then(|d| d.as_ref())
                {
                    let agg_idx = b.intern_agg_desc(desc.clone());
                    b.set_call_arg_aggs(r, alloc::vec![Some(agg_idx)]);
                }
                if self.typed.entry_kind == EntryKind::VoidSliceArgs {
                    b.imm(0)
                } else {
                    r
                }
            }
            EntryKind::None => b.imm(0),
        };

        // 4. Run `@finalizer` destructors in reverse order.
        let finis: Vec<usize> = self
            .typed
            .fns
            .iter()
            .rev()
            .filter(|f| f.is_finalizer)
            .map(|f| self.fn_ent_pcs[&f.id])
            .collect();
        for pc in finis {
            b.call(pc, Vec::new(), 0, false, FpMask::EMPTY, CallConv::Target);
        }

        b.return_(rc);
        b.place_region_members();
        let mut func = b.finish();
        func.end_pc = ent_pc + 1;
        self.ssa_funcs.push(func);

        let mut sym = make_symbol(String::from("main"), Token::Id as i64);
        sym.class = Token::Fun as i64;
        sym.val = ent_pc as i64;
        sym.defined_here = true;
        sym.type_ = Ty::Int as i64;
        sym.linkage = Linkage::External;
        self.symbols.push(sym);
    }

    fn emit_test_runner(&mut self) {
        let ent_pc = self.alloc_ent_pc();
        self.entry_pc = ent_pc;
        let mut b = SsaBuilder::new(ent_pc, 0, false);
        b.set_name(String::from("main"));
        b.set_ret_type_tag(Ty::Int as i64, self.target);
        let _alloca = b.alloca_init(0);

        // 1. Runtime global initializers.
        let runtime_inits: Vec<(GlobalId, TypeId, super::hir::TypedExpr)> = self
            .typed
            .globals
            .iter()
            .filter_map(|g| match &g.init {
                Some(GlobalInit::RuntimeExpr(e)) => Some((g.id, g.ty, e.clone())),
                _ => None,
            })
            .collect();
        if !runtime_inits.is_empty() {
            let dummy_fn = TypedFn {
                id: FnId(u32::MAX),
                name: String::from("__init"),
                link_name: String::from("__init"),
                params: Vec::new(),
                locals: Vec::new(),
                ret: TypeId::VOID,
                is_exported: false,
                is_noreturn: false,
                is_test: false,
                source_file: 0,
                init_priority: None,
                is_finalizer: false,
                body: Vec::new(),
                span: super::span::Span::DUMMY,
            };
            let mut fg = stmt::FuncIrGen {
                m: self,
                f: &dummy_fn,
                b,
                local_slots: Vec::new(),
                ret_out_slot: None,
                ret_abi: C3ReturnAbi::Scalar,
                ret_ty: TypeId::VOID,
                defer_scopes: alloc::vec![Vec::new()],
                loop_targets: Vec::new(),
                terminated: false,
            };
            for (gid, gty, expr) in &runtime_inits {
                let off = fg.m.global_offsets[gid.0 as usize].unwrap_or(0);
                let dst = if fg.m.global_is_tls[gid.0 as usize] {
                    fg.b.tls_addr(off)
                } else {
                    fg.b.imm_data(off)
                };
                fg.emit_store_expr_to_addr(expr, dst, *gty);
            }
            b = fg.b;
        }

        // 2. `@init` constructors.
        let mut inits: Vec<(u32, usize)> = self
            .typed
            .fns
            .iter()
            .filter_map(|f| f.init_priority.map(|p| (p, self.fn_ent_pcs[&f.id])))
            .collect();
        inits.sort_by_key(|&(p, _)| p);
        for (_, pc) in inits {
            b.call(pc, Vec::new(), 0, false, FpMask::EMPTY, CallConv::Target);
        }

        // 3. Run every `@test` function.
        let passed_slot = b.alloc_synthetic_local();
        let failed_slot = b.alloc_synthetic_local();
        let z = b.imm(0);
        b.store_local(passed_slot, z, StoreKind::I64);
        b.store_local(failed_slot, z, StoreKind::I64);
        let printf_bind =
            self.ensure_named_libc_binding("printf", &[TypeId::CHAR_PTR], TypeId::INT, true);
        let tests: Vec<(FnId, String, TypeId)> = self
            .typed
            .fns
            .iter()
            .filter(|f| f.is_test && f.params.is_empty())
            .map(|f| (f.id, f.name.clone(), f.ret))
            .collect();

        for (fid, name, ret_ty) in tests {
            let pc = self.fn_ent_pcs[&fid];
            let ret_abi = c3_return_abi(&self.typed.types, self.target, ret_ty);
            let fault_val = if self.typed.types.is_optional(ret_ty) {
                if self.typed.types.is_aggregate(ret_ty) {
                    let sz = self.typed.types.size_of(ret_ty).max(1) as i64;
                    let al = self.typed.types.align_of(ret_ty).max(1) as i64;
                    let rslot = b.alloc_synthetic_struct(sz, al);
                    let raddr = b.local_addr(rslot);
                    if ret_abi.is_out_ptr() {
                        let c = b.call(
                            pc,
                            alloc::vec![raddr],
                            1,
                            false,
                            FpMask::EMPTY,
                            CallConv::Target,
                        );
                        b.set_call_out_slot(c, rslot);
                    } else if let Some(desc) = ret_abi.agg_desc() {
                        let ridx = b.intern_agg_desc(desc.clone());
                        let c = b.call(pc, Vec::new(), 0, false, FpMask::EMPTY, CallConv::Target);
                        b.set_call_ret_agg(c, ridx, rslot);
                    }
                    let foff = self.typed.types.optional_fault_offset(ret_ty) as i64;
                    let faddr = b.binop_imm(BinOp::Add, raddr, foff);
                    Some(b.load(faddr, LoadKind::I64))
                } else {
                    Some(b.call(pc, Vec::new(), 0, false, FpMask::EMPTY, CallConv::Target))
                }
            } else {
                b.call(pc, Vec::new(), 0, false, FpMask::EMPTY, CallConv::Target);
                None
            };

            let pass_msg = format!("PASS {name}\n");
            let pass_off = self.intern_bytes(pass_msg.as_bytes(), true);
            if let Some(fv) = fault_val {
                let fail_msg = format!("FAIL {name}\n");
                let fail_off = self.intern_bytes(fail_msg.as_bytes(), true);
                let ok_bb = b.new_block();
                let fail_bb = b.new_block();
                let next_bb = b.new_block();
                b.branch_nonzero(fv, fail_bb, ok_bb);

                b.switch_to(ok_bb);
                let p = b.load_local(passed_slot, LoadKind::I64);
                let p1 = b.binop_imm(BinOp::Add, p, 1);
                b.store_local(passed_slot, p1, StoreKind::I64);
                let pstr = b.imm_data(pass_off);
                b.call_ext(printf_bind, alloc::vec![pstr], FpMask::EMPTY, false);
                b.jmp(next_bb);

                b.switch_to(fail_bb);
                let fl = b.load_local(failed_slot, LoadKind::I64);
                let fl1 = b.binop_imm(BinOp::Add, fl, 1);
                b.store_local(failed_slot, fl1, StoreKind::I64);
                let fstr = b.imm_data(fail_off);
                b.call_ext(printf_bind, alloc::vec![fstr], FpMask::EMPTY, false);
                b.jmp(next_bb);

                b.switch_to(next_bb);
            } else {
                let p = b.load_local(passed_slot, LoadKind::I64);
                let p1 = b.binop_imm(BinOp::Add, p, 1);
                b.store_local(passed_slot, p1, StoreKind::I64);
                let pstr = b.imm_data(pass_off);
                b.call_ext(printf_bind, alloc::vec![pstr], FpMask::EMPTY, false);
            }
        }

        let summary_off = self.intern_bytes(b"c3 test: %lld passed, %lld failed\n", true);
        let sfmt = b.imm_data(summary_off);
        let p_tot = b.load_local(passed_slot, LoadKind::I64);
        let f_tot = b.load_local(failed_slot, LoadKind::I64);
        let sum_call = b.call_ext(
            printf_bind,
            alloc::vec![sfmt, p_tot, f_tot],
            FpMask::EMPTY,
            false,
        );
        let mut sw = ArgWidths::default();
        sw.set(0, 8);
        sw.set(1, 8);
        sw.set(2, 8);
        b.set_call_arg_widths(sum_call, sw);

        // 4. `@finalizer` destructors.
        let finis: Vec<usize> = self
            .typed
            .fns
            .iter()
            .rev()
            .filter(|f| f.is_finalizer)
            .map(|f| self.fn_ent_pcs[&f.id])
            .collect();
        for pc in finis {
            b.call(pc, Vec::new(), 0, false, FpMask::EMPTY, CallConv::Target);
        }

        let f_final = b.load_local(failed_slot, LoadKind::I64);
        let rc = b.binop_imm(BinOp::Ne, f_final, 0);
        b.return_(rc);
        b.place_region_members();
        let mut func = b.finish();
        func.end_pc = ent_pc + 1;
        self.ssa_funcs.push(func);

        let mut sym = make_symbol(String::from("main"), Token::Id as i64);
        sym.class = Token::Fun as i64;
        sym.val = ent_pc as i64;
        sym.defined_here = true;
        sym.type_ = Ty::Int as i64;
        sym.linkage = Linkage::External;
        self.symbols.push(sym);
    }

    fn finish(self) -> Program {
        let mut dylibs = Vec::new();
        // Preserve exact flat binding indices across libc and libm:
        // Since libc_bindings and libm_bindings may be interleaved when both are used
        // on Linux, construct per-binding DylibSpec entries only if libm is non-empty,
        // or a single libc DylibSpec when only libc is used.
        let libc_path = match self.target {
            Target::MacOSAarch64 => "/usr/lib/libSystem.B.dylib",
            Target::LinuxX64 | Target::LinuxAarch64 => "libc.so.6",
            Target::WindowsX64 | Target::WindowsAarch64 => "msvcrt.dll",
        };
        if self.libm_bindings.is_empty() {
            if !self.libc_bindings.is_empty() {
                dylibs.push(DylibSpec {
                    name: String::from("libc"),
                    path: String::from(libc_path),
                    bindings: self.libc_bindings,
                    own_header: true,
                });
            }
        } else {
            // Rebuild exact flat-index ordering from `binding_map`.
            let total = self.libc_bindings.len() + self.libm_bindings.len();
            let mut by_idx: Vec<Option<(bool, Binding)>> = alloc::vec![None; total];
            for b in self.libc_bindings {
                let idx = self.binding_map[&b.local_name] as usize;
                by_idx[idx] = Some((false, b));
            }
            for b in self.libm_bindings {
                let idx = self.binding_map[&b.local_name] as usize;
                by_idx[idx] = Some((true, b));
            }
            for item in by_idx.into_iter().flatten() {
                let (is_m, binding) = item;
                let (name, path) = if is_m {
                    ("libm", "libm.so.6")
                } else {
                    ("libc", libc_path)
                };
                if let Some(last) = dylibs.last_mut()
                    && last.path == path
                {
                    last.bindings.push(binding);
                } else {
                    dylibs.push(DylibSpec {
                        name: String::from(name),
                        path: String::from(path),
                        bindings: alloc::vec![binding],
                        own_header: true,
                    });
                }
            }
        }

        let source_files: Vec<String> = if self.debug_sources.is_empty() {
            alloc::vec![String::from("<c3>")]
        } else {
            self.debug_sources.iter().map(|(n, _)| n.clone()).collect()
        };
        let source_path = source_files
            .get(self.primary_source_idx)
            .or_else(|| source_files.first())
            .cloned()
            .unwrap_or_default();
        let entry_name = if self.entry_pc != 0 {
            Some(String::from("main"))
        } else {
            None
        };

        Program {
            target: self.target,
            data: self.data,
            file_asm: Vec::new(),
            asm_weak_names: Vec::new(),
            asm_global_names: Vec::new(),
            asm_visibility: Vec::new(),
            variant_pcs: Vec::new(),
            asm_unit: false,
            asm_file_names: Vec::new(),
            asm_idents: Vec::new(),
            data_align: 8,
            image_align_error: None,
            data_ro_len: 0,
            data_relro_len: 0,
            zero_fill_len: 0,
            data_object_starts: self.data_object_starts,
            const_data_ranges: self.const_data_ranges,
            data_pad_ranges: self.data_pad_ranges,
            data_align_marks: Vec::new(),
            entry_pc: self.entry_pc,
            warnings: Vec::new(),
            diag_control: Default::default(),
            notes: Vec::new(),
            tls_data: self.tls_data,
            tls_init_size: self.tls_init_size,
            tls_zero_fill_len: 0,
            tls_align: 8,
            data_relocs: self.data_relocs,
            extern_data_relocs: Vec::new(),
            code_relocs: Vec::new(),
            sys_trampolines: Vec::new(),
            bind_trampoline_slots: false,
            weak_refs_by_name: false,
            interposable_refs: false,
            no_plt_calls: false,
            fp_contract_fast: false,
            tls_data_relocs: Vec::new(),
            tls_extern_data_relocs: Vec::new(),
            tls_code_relocs: Vec::new(),
            exports: self.exports,
            exported_objects: Vec::new(),
            dylibs,
            dllmain_pc: None,
            source_files,
            source_path,
            variables: Vec::new(),
            structs: Vec::new(),
            typedefs: Vec::new(),
            prototypes: Vec::new(),
            enums: Vec::new(),
            entry_name,
            entry_pragma: None,
            default_libs: Vec::new(),
            linker_directives: Vec::new(),
            auto_includes: Vec::new(),
            freestanding: false,
            x86_features: crate::c5::X86Features::NONE,
            no_fp_regs: false,
            strlen_folds: false,
            subsystem: None,
            finished_functions: Vec::new(),
            symbols: self.symbols,
            synthetic_ssa_funcs: Vec::new(),
            user_ssa_funcs: self.ssa_funcs,
            extern_function_imports: self.extern_function_imports,
            init_funcs: Vec::new(),
            function_aliases: Vec::new(),
        }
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

    let ret_abi = c3_return_abi(types, target, ret_ty);
    if ret_abi.is_out_ptr() {
        push(false, false, LoadKind::I64, StoreKind::I64, 8, None);
    }
    for &pty in param_tys {
        if types.is_aggregate(pty) {
            let desc = c3_param_agg_desc(types, target, pty);
            push(false, false, LoadKind::I64, StoreKind::I64, 8, desc);
        } else if let Some(fb) = types.float_bits(pty) {
            let is_f32 = fb == 32;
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

    let (ret_is_fp, ret_c5_tag) =
        if ret_ty == TypeId::VOID || !matches!(ret_abi, C3ReturnAbi::Scalar) {
            (false, None)
        } else if let Some(fb) = types.float_bits(ret_ty) {
            if fb == 32 {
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
        ret_abi,
        ret_is_fp,
        ret_c5_tag,
    }
}

pub(crate) fn load_kind_for(types: &TypeTable, ty: TypeId) -> LoadKind {
    let ut = types.underlying_repr(ty);
    match types.get(ut).kind {
        TypeKind::Bool => LoadKind::U8,
        TypeKind::Int {
            bits: 8,
            signed: true,
        } => LoadKind::I8,
        TypeKind::Int {
            bits: 8,
            signed: false,
        } => LoadKind::U8,
        TypeKind::Int {
            bits: 16,
            signed: true,
        } => LoadKind::I16,
        TypeKind::Int {
            bits: 16,
            signed: false,
        } => LoadKind::U16,
        TypeKind::Int {
            bits: 32,
            signed: true,
        } => LoadKind::I32,
        TypeKind::Int {
            bits: 32,
            signed: false,
        } => LoadKind::U32,
        TypeKind::Float { bits: 32 } => LoadKind::F32,
        TypeKind::Float { bits: 64 } => LoadKind::F64,
        _ => LoadKind::I64,
    }
}

pub(crate) fn store_kind_for(types: &TypeTable, ty: TypeId) -> StoreKind {
    let ut = types.underlying_repr(ty);
    match types.get(ut).kind {
        TypeKind::Bool | TypeKind::Int { bits: 8, .. } => StoreKind::I8,
        TypeKind::Int { bits: 16, .. } => StoreKind::I16,
        TypeKind::Int { bits: 32, .. } => StoreKind::I32,
        TypeKind::Float { bits: 32 } => StoreKind::F32,
        TypeKind::Float { bits: 64 } => StoreKind::F64,
        _ => StoreKind::I64,
    }
}

pub(crate) fn c5_type_tag(types: &TypeTable, ty: TypeId) -> Option<i64> {
    let ut = types.underlying_repr(ty);
    match types.get(ut).kind {
        TypeKind::Void => None,
        TypeKind::Bool => Some((Ty::Char as i64) | UNSIGNED_BIT),
        TypeKind::Int {
            bits: 8,
            signed: true,
        } => Some(Ty::Char as i64),
        TypeKind::Int {
            bits: 8,
            signed: false,
        } => Some((Ty::Char as i64) | UNSIGNED_BIT),
        TypeKind::Int {
            bits: 16,
            signed: true,
        } => Some(Ty::Short as i64),
        TypeKind::Int {
            bits: 16,
            signed: false,
        } => Some((Ty::Short as i64) | UNSIGNED_BIT),
        TypeKind::Int {
            bits: 32,
            signed: true,
        } => Some(Ty::Int as i64),
        TypeKind::Int {
            bits: 32,
            signed: false,
        } => Some((Ty::Int as i64) | UNSIGNED_BIT),
        TypeKind::Int {
            bits: 64,
            signed: true,
        } => Some(Ty::LongLong as i64),
        TypeKind::Int {
            bits: 64,
            signed: false,
        } => Some((Ty::LongLong as i64) | UNSIGNED_BIT),
        TypeKind::Float { bits: 32 } => Some(Ty::Float as i64),
        TypeKind::Float { bits: 64 } => Some(Ty::Double as i64),
        TypeKind::Ptr(_) | TypeKind::FnPtr { .. } | TypeKind::Fault | TypeKind::Typeid => {
            Some((Ty::LongLong as i64) | UNSIGNED_BIT)
        }
        _ => None,
    }
}

pub(crate) fn is_known_libc_fn(name: &str) -> bool {
    matches!(
        name,
        "printf"
            | "fprintf"
            | "snprintf"
            | "sprintf"
            | "puts"
            | "putchar"
            | "getchar"
            | "fflush"
            | "fopen"
            | "fclose"
            | "fread"
            | "fwrite"
            | "fseek"
            | "ftell"
            | "fputs"
            | "malloc"
            | "calloc"
            | "realloc"
            | "free"
            | "exit"
            | "abort"
            | "getenv"
            | "memcpy"
            | "memmove"
            | "memset"
            | "memcmp"
            | "strlen"
            | "strcmp"
            | "strncmp"
            | "strcpy"
            | "strncpy"
            | "strchr"
            | "atoi"
            | "atof"
            | "strtol"
            | "strtod"
            | "qsort"
            | "abs"
            | "labs"
    )
}

pub(crate) fn is_known_libm_fn(name: &str) -> bool {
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
            | "cbrt"
            | "fabs"
            | "floor"
            | "ceil"
            | "round"
            | "trunc"
            | "fmod"
            | "hypot"
            | "sinf"
            | "cosf"
            | "tanf"
            | "expf"
            | "logf"
            | "log2f"
            | "powf"
            | "sqrtf"
            | "fabsf"
            | "floorf"
            | "ceilf"
            | "roundf"
            | "truncf"
            | "fmodf"
    )
}
