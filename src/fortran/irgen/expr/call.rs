//! Fortran procedure call marshaling, elemental calls, static links, and return unpacking.

use alloc::vec::Vec;

use crate::c5::codegen::CallConv;
use crate::c5::ir::{ArgWidths, BinOp, FpMask, LoadKind, StoreKind, ValueId};
use crate::c5::op::Intrinsic;

use crate::fortran::ast::SubprogramKind;
use crate::fortran::hir::*;
use crate::fortran::types::*;

use super::super::stmt::FuncIrGen;
use super::super::{RetAbi, classify_ret_abi, load_store_for_scalar, ret_uses_descriptor};
use super::array::VecSubSection;
use super::{RVal, is_null_intrinsic_expr};

impl<'a, 'm> FuncIrGen<'a, 'm> {
    pub(super) fn resolve_static_link(&mut self, pid: ProcId) -> Option<ValueId> {
        let host_pid = self.m.hir.procs[pid.0 as usize].host_proc?;
        Some(if host_pid == self.proc.id {
            self.build_static_link_for_child(pid)
        } else if let Some(sls) = self.static_link_slot {
            self.b.load_local(sls, LoadKind::I64)
        } else {
            self.b.imm(0)
        })
    }

    pub(super) fn eval_callee_addr(&mut self, callee: &HirCallee) -> ValueId {
        match callee {
            HirCallee::Proc(pid) => {
                if self.m.proc_abis[pid].static_link_slot.is_some()
                    && let Some(sl) = self.resolve_static_link(*pid)
                {
                    let (thunk_pc, sl_off) = self.m.ensure_static_link_thunk(*pid);
                    let sl_global = self.b.imm_data(sl_off);
                    self.b.store(sl_global, sl, StoreKind::I64);
                    self.b.imm_code(thunk_pc)
                } else {
                    self.b.imm_code(self.m.proc_pcs[pid])
                }
            }
            HirCallee::Extern(eid) => self.b.imm_code(self.m.extern_pcs[eid]),
            HirCallee::DummyProc(lid) => self.eval_local_addr(*lid),
            HirCallee::ProcPtr(e) => match self.eval_expr(e) {
                RVal::ProcPtr(v) | RVal::Scalar(v) => v,
                _ => self.b.imm(0),
            },
        }
    }

    /// Lower an ELEMENTAL procedure call (function or subroutine) with one or more array arguments.
    pub(crate) fn eval_elemental_call(
        &mut self,
        callee: &HirCallee,
        args: &[HirCallArg],
        res_ty: &FType,
        call_ret_is_pointer: bool,
    ) -> RVal {
        self.eval_elemental_call_masked(callee, args, res_ty, call_ret_is_pointer, None)
    }

    pub(crate) fn eval_elemental_call_masked(
        &mut self,
        callee: &HirCallee,
        args: &[HirCallArg],
        res_ty: &FType,
        call_ret_is_pointer: bool,
        mask: Option<(ValueId, LoadKind)>,
    ) -> RVal {
        if !res_ty.is_array()
            && !args
                .iter()
                .any(|a| matches!(a, HirCallArg::Expr { expr, .. } if expr.ty.is_array()))
        {
            return self.emit_call(
                callee,
                args,
                res_ty,
                false,
                call_ret_is_pointer,
                false,
                true,
            );
        }
        enum ElemArgSpec {
            Absent {
                is_char: bool,
                pass_by_value: bool,
                base: BaseType,
            },
            Array {
                base_ptr: ValueId,
                strides: Vec<ValueId>,
                base: BaseType,
                pass_by_value: bool,
                char_len: Option<ValueId>,
            },
            Scalar {
                ptr_or_val: ValueId,
                base: BaseType,
                pass_by_value: bool,
                char_len: Option<ValueId>,
            },
        }
        enum ElemOut {
            Void,
            Fixed {
                out_strides: Vec<ValueId>,
                out_esz: ValueId,
            },
            DynChar {
                total: ValueId,
                out_esz_s: i64,
                dbuf_s: i64,
                elem_idx_s: i64,
            },
        }

        enum RawElemEval {
            Absent,
            Val {
                rv: RVal,
                base: BaseType,
                is_array: bool,
                pass_by_value: bool,
            },
            OptScalar {
                ptr: ValueId,
                base: BaseType,
                char_len: Option<ValueId>,
            },
            OptArray {
                desc_slot: i64,
                base: BaseType,
                pass_by_value: bool,
            },
        }

        let is_void = res_ty.base == BaseType::Void;
        let mut shape_desc = None;
        let mut opt_shape_desc_slot: Option<i64> = None;
        let mut shape_rank = res_ty.rank();
        let mut to_free = Vec::new();
        let mut to_free_arrays: Vec<(ValueId, ValueId, FType)> = Vec::new();
        let mut to_free_scalars: Vec<(ValueId, DerivedId)> = Vec::new();
        let mut vec_writebacks: Vec<(VecSubSection, ValueId, BaseType)> = Vec::new();
        let mut raw_evals: Vec<RawElemEval> = Vec::with_capacity(args.len());
        for a in args {
            match a {
                HirCallArg::Absent { .. } => raw_evals.push(RawElemEval::Absent),
                HirCallArg::Expr {
                    expr,
                    pass_by_value,
                    is_value,
                    formal_is_opt_non_ap,
                    may_write,
                    force_copy,
                    ..
                } => {
                    if let Some((inner, target_base)) = self.opt_value_cast_inner(
                        expr,
                        *formal_is_opt_non_ap,
                        *is_value,
                        *force_copy,
                    ) {
                        if is_null_intrinsic_expr(inner) {
                            raw_evals.push(RawElemEval::Absent);
                            continue;
                        }
                        if expr.ty.is_array() {
                            if shape_rank == 0 {
                                shape_rank = expr.ty.rank();
                            }
                            let (tdesc, tbuf) = self.eval_opt_value_cast_array(inner, target_base);
                            let desc_slot = self.b.alloc_synthetic_local();
                            self.b.store_local(desc_slot, tdesc, StoreKind::I64);
                            to_free_arrays.push((tdesc, tbuf, expr.ty.clone()));
                            if shape_desc.is_none() {
                                let dp = self.b.load_local(desc_slot, LoadKind::I64);
                                self.record_opt_shape_desc(&mut opt_shape_desc_slot, dp);
                            }
                            raw_evals.push(RawElemEval::OptArray {
                                desc_slot,
                                base: expr.ty.base,
                                pass_by_value: *pass_by_value,
                            });
                            continue;
                        }
                        let ptr = self.eval_opt_value_cast_scalar(inner, target_base);
                        raw_evals.push(RawElemEval::OptScalar {
                            ptr,
                            base: expr.ty.base,
                            char_len: None,
                        });
                        continue;
                    }
                    if is_null_intrinsic_expr(expr) {
                        raw_evals.push(RawElemEval::Absent);
                        continue;
                    }
                    let opt_lid = match &expr.kind {
                        HirExprKind::Local(lid) if self.is_optional_param_local(*lid) => Some(*lid),
                        _ => None,
                    };
                    let is_ap = self.is_allocatable_or_pointer_expr(expr);
                    if !*force_copy
                        && (opt_lid.is_some() || is_ap)
                        && (expr.ty.is_array() || !*pass_by_value)
                    {
                        if expr.ty.is_array() {
                            if shape_rank == 0 {
                                shape_rank = expr.ty.rank();
                            }
                            let desc_slot = self.b.alloc_synthetic_local();
                            let z = self.b.imm(0);
                            self.b.store_local(desc_slot, z, StoreKind::I64);
                            if let Some(lid) = opt_lid {
                                let raw_p = self.eval_local_addr(lid);
                                let pres_bb = self.b.new_block();
                                let done_bb = self.b.new_block();
                                self.b.branch_nonzero(raw_p, pres_bb, done_bb);
                                self.b.switch_to(pres_bb);
                                if let RVal::Array { desc_ptr, .. } = self.eval_expr(expr) {
                                    if is_ap {
                                        let bp = self.b.load(desc_ptr, LoadKind::I64);
                                        let alloc_bb = self.b.new_block();
                                        self.b.branch_nonzero(bp, alloc_bb, done_bb);
                                        self.b.switch_to(alloc_bb);
                                    }
                                    self.b.store_local(desc_slot, desc_ptr, StoreKind::I64);
                                }
                                self.b.jmp(done_bb);
                                self.b.switch_to(done_bb);
                            } else if let RVal::Array {
                                desc_ptr,
                                owned_buf,
                            } = self.eval_expr(expr)
                            {
                                if let Some(ob) = owned_buf {
                                    to_free_arrays.push((desc_ptr, ob, expr.ty.clone()));
                                }
                                let bp = self.b.load(desc_ptr, LoadKind::I64);
                                let alloc_bb = self.b.new_block();
                                let done_bb = self.b.new_block();
                                self.b.branch_nonzero(bp, alloc_bb, done_bb);
                                self.b.switch_to(alloc_bb);
                                self.b.store_local(desc_slot, desc_ptr, StoreKind::I64);
                                self.b.jmp(done_bb);
                                self.b.switch_to(done_bb);
                            }
                            if shape_desc.is_none() {
                                let dp = self.b.load_local(desc_slot, LoadKind::I64);
                                self.record_opt_shape_desc(&mut opt_shape_desc_slot, dp);
                            }
                            raw_evals.push(RawElemEval::OptArray {
                                desc_slot,
                                base: expr.ty.base,
                                pass_by_value: *pass_by_value,
                            });
                            continue;
                        }
                        let (ptr, char_len) = if expr.ty.base.is_character() {
                            if let Some(lid) = opt_lid {
                                (
                                    self.eval_expr_addr_or_spill(expr),
                                    Some(self.eval_local_char_len(lid)),
                                )
                            } else {
                                match self.eval_expr(expr) {
                                    RVal::Char { ptr, len } => (ptr, Some(len)),
                                    _ => (self.b.imm(0), Some(self.b.imm(0))),
                                }
                            }
                        } else {
                            let (p, owned_agg) = self.eval_expr_addr_or_spill_owned(expr);
                            if let Some(oa) = owned_agg {
                                to_free_scalars.push(oa);
                            }
                            (p, None)
                        };
                        raw_evals.push(RawElemEval::OptScalar {
                            ptr,
                            base: expr.ty.base,
                            char_len,
                        });
                        continue;
                    }
                    let rv = if is_void
                        && *may_write
                        && expr.ty.is_array()
                        && let Some(vm) = self.find_vector_subscript(expr)
                        && let Some(sec) = self.prepare_vector_section(&vm, true)
                    {
                        let (ddesc, dbuf) = self.gather_vector_section_to_temp(&sec, expr.ty.base);
                        vec_writebacks.push((sec, ddesc, expr.ty.base));
                        RVal::Array {
                            desc_ptr: ddesc,
                            owned_buf: Some(dbuf),
                        }
                    } else if mask.is_some() && expr.ty.is_array() && !*may_write {
                        self.eval_where_expr(expr, mask)
                    } else {
                        self.eval_expr(expr)
                    };
                    let rv = if *force_copy {
                        match rv {
                            RVal::Array {
                                desc_ptr,
                                owned_buf: None,
                            } => {
                                let (tdesc, tbuf) = self.clone_array_to_temp(
                                    desc_ptr,
                                    expr.ty.rank(),
                                    expr.ty.base,
                                );
                                RVal::Array {
                                    desc_ptr: tdesc,
                                    owned_buf: Some(tbuf),
                                }
                            }
                            RVal::Char { ptr, len } => {
                                let cl_c = self.clamp_min_i64(len, 0);
                                let asz = self.clamp_min_i64(cl_c, 1);
                                let cbuf =
                                    self.b.intrinsic(Intrinsic::Alloca as i64, alloc::vec![asz]);
                                self.emit_guarded_memcpy(cbuf, ptr, cl_c);
                                RVal::Char {
                                    ptr: cbuf,
                                    len: cl_c,
                                }
                            }
                            RVal::Aggregate {
                                ptr,
                                derived_id,
                                owned: false,
                            } => {
                                let sz = self.m.hir.types.base_size_of(expr.ty.base).max(1) as i64;
                                let al = self.m.hir.types.base_align_of(expr.ty.base).max(1) as i64;
                                let slot = self.b.alloc_synthetic_struct(sz, al);
                                let addr = self.b.local_addr(slot);
                                let has_a = self.m.hir.types.derived_has_allocatable(derived_id);
                                if has_a {
                                    self.b.mzero(addr, sz, al as u32);
                                }
                                let src_rv = RVal::Aggregate {
                                    ptr,
                                    derived_id,
                                    owned: false,
                                };
                                self.store_rval_to_ptr(addr, &src_rv, expr.ty.base, None);
                                RVal::Aggregate {
                                    ptr: addr,
                                    derived_id,
                                    owned: true,
                                }
                            }
                            other => other,
                        }
                    } else {
                        rv
                    };
                    if let RVal::Array {
                        desc_ptr,
                        owned_buf,
                    } = &rv
                    {
                        if shape_desc.is_none() {
                            shape_desc = Some(*desc_ptr);
                            if shape_rank == 0 {
                                shape_rank = expr.ty.rank();
                            }
                        }
                        if let Some(ob) = *owned_buf {
                            to_free_arrays.push((*desc_ptr, ob, expr.ty.clone()));
                        }
                    }
                    raw_evals.push(RawElemEval::Val {
                        rv,
                        base: expr.ty.base,
                        is_array: expr.ty.is_array(),
                        pass_by_value: *pass_by_value,
                    });
                }
            }
        }
        let rank = shape_rank.max(res_ty.rank()).max(1);
        let sdesc = self.resolve_opt_shape_desc(
            shape_desc,
            opt_shape_desc_slot,
            mask.map(|(md, _)| md),
            rank,
        );
        let rbase = res_ty.base;
        let is_dyn_char = matches!(
            rbase,
            BaseType::Character(CharLen::Dynamic | CharLen::Deferred)
        );
        let ret_is_pointer = call_ret_is_pointer
            || match callee {
                HirCallee::Proc(pid) => self.m.hir.procs[pid.0 as usize].ret_is_pointer,
                HirCallee::Extern(eid) => self.m.hir.extern_procs[eid.0 as usize].ret_is_pointer,
                _ => false,
            };

        let mut extents = Vec::with_capacity(rank);
        let mut fixed_desc_buf = None;
        let (base_out, elem_out) = if is_void {
            for d in 0..rank {
                extents.push(self.desc_load_i64(sdesc, desc_dim_extent_off(d)));
            }
            (self.b.imm(0), ElemOut::Void)
        } else if is_dyn_char {
            let mut total = self.b.imm(1);
            for d in 0..rank {
                let ex = self.desc_load_i64(sdesc, desc_dim_extent_off(d));
                extents.push(ex);
                total = self.b.binop(BinOp::Mul, total, ex);
            }
            let out_esz_s = self.b.alloc_synthetic_local();
            let dbuf_s = self.b.alloc_synthetic_local();
            let elem_idx_s = self.b.alloc_synthetic_local();
            let neg1 = self.b.imm(-1);
            let z = self.b.imm(0);
            self.b.store_local(out_esz_s, neg1, StoreKind::I64);
            self.b.store_local(dbuf_s, z, StoreKind::I64);
            self.b.store_local(elem_idx_s, z, StoreKind::I64);
            (
                z,
                ElemOut::DynChar {
                    total,
                    out_esz_s,
                    dbuf_s,
                    elem_idx_s,
                },
            )
        } else {
            let (ddesc, dbuf) = self.alloc_temp_array_like(sdesc, rank, rbase, false);
            let out_esz = self.load_desc_elem_size(ddesc);
            let bo = self.b.load(ddesc, LoadKind::I64);
            let mut out_strides = Vec::with_capacity(rank);
            for d in 0..rank {
                extents.push(self.desc_load_i64(ddesc, desc_dim_extent_off(d)));
                out_strides.push(self.desc_load_i64(ddesc, desc_dim_stride_off(d)));
            }
            fixed_desc_buf = Some((ddesc, dbuf));
            (
                bo,
                ElemOut::Fixed {
                    out_strides,
                    out_esz,
                },
            )
        };

        let mut arg_specs: Vec<ElemArgSpec> = Vec::with_capacity(args.len());
        let any_array_written = is_void
            && args.iter().any(|a| {
                matches!(
                    a,
                    HirCallArg::Expr {
                        expr,
                        may_write: true,
                        ..
                    } if expr.ty.is_array()
                )
            });
        for (a, eval_item) in args.iter().zip(raw_evals) {
            match (a, eval_item) {
                (
                    HirCallArg::Absent {
                        is_char,
                        pass_by_value,
                        base,
                    },
                    _,
                ) => {
                    arg_specs.push(ElemArgSpec::Absent {
                        is_char: *is_char,
                        pass_by_value: *pass_by_value,
                        base: *base,
                    });
                }
                (
                    HirCallArg::Expr {
                        expr,
                        pass_char_len,
                        pass_by_value,
                        ..
                    },
                    RawElemEval::Absent,
                ) => {
                    arg_specs.push(ElemArgSpec::Absent {
                        is_char: *pass_char_len,
                        pass_by_value: *pass_by_value,
                        base: expr.ty.base,
                    });
                }
                (
                    HirCallArg::Expr { may_write, .. },
                    RawElemEval::OptScalar {
                        ptr,
                        base,
                        char_len,
                    },
                ) => {
                    let eff_ptr = if any_array_written && !*may_write {
                        let out_s = self.b.alloc_synthetic_local();
                        let z = self.b.imm(0);
                        self.b.store_local(out_s, z, StoreKind::I64);
                        if base.is_character() {
                            let copy_bb = self.b.new_block();
                            let done_bb = self.b.new_block();
                            self.b.branch_nonzero(ptr, copy_bb, done_bb);
                            self.b.switch_to(copy_bb);
                            let len = char_len.unwrap_or(z);
                            let alloc_sz = self.clamp_min_i64(len, 1);
                            let tmp = self.emit_malloc(alloc_sz);
                            self.emit_guarded_memcpy(tmp, ptr, len);
                            self.b.store_local(out_s, tmp, StoreKind::I64);
                            self.b.jmp(done_bb);
                            self.b.switch_to(done_bb);
                            let fin = self.b.load_local(out_s, LoadKind::I64);
                            to_free.push(fin);
                            fin
                        } else {
                            let sz = self.m.hir.types.base_size_of(base).max(8) as i64;
                            let slot = self.b.alloc_synthetic_struct(sz, 8);
                            let tmp = self.b.local_addr(slot);
                            let has_alloc = matches!(
                                base,
                                BaseType::Derived(did) if self.m.hir.types.derived_has_allocatable(did)
                            );
                            if let BaseType::Derived(did) = base
                                && has_alloc
                            {
                                self.b.mzero(tmp, sz, 8);
                                to_free_scalars.push((tmp, did));
                            }
                            let copy_bb = self.b.new_block();
                            let done_bb = self.b.new_block();
                            self.b.branch_nonzero(ptr, copy_bb, done_bb);
                            self.b.switch_to(copy_bb);
                            if has_alloc {
                                let rv = self.load_rval_from_ptr(ptr, base, None);
                                self.store_rval_to_ptr(tmp, &rv, base, None);
                            } else {
                                let copy_sz = self.m.hir.types.base_size_of(base).max(1) as i64;
                                let copy_al = self.m.hir.types.base_align_of(base).max(1) as u32;
                                self.b.mcpy(tmp, ptr, copy_sz, copy_al);
                            }
                            self.b.store_local(out_s, tmp, StoreKind::I64);
                            self.b.jmp(done_bb);
                            self.b.switch_to(done_bb);
                            self.b.load_local(out_s, LoadKind::I64)
                        }
                    } else {
                        ptr
                    };
                    arg_specs.push(ElemArgSpec::Scalar {
                        ptr_or_val: eff_ptr,
                        base,
                        pass_by_value: false,
                        char_len,
                    });
                }
                (
                    HirCallArg::Expr {
                        expr: arg_expr,
                        may_write,
                        ..
                    },
                    RawElemEval::OptArray {
                        desc_slot,
                        base,
                        pass_by_value,
                    },
                ) => {
                    let dp = self.b.load_local(desc_slot, LoadKind::I64);
                    let z = self.b.imm(0);
                    let bp_s = self.b.alloc_synthetic_local();
                    self.b.store_local(bp_s, z, StoreKind::I64);
                    let mut st_slots = Vec::with_capacity(rank);
                    for _ in 0..rank {
                        let ss = self.b.alloc_synthetic_local();
                        self.b.store_local(ss, z, StoreKind::I64);
                        st_slots.push(ss);
                    }
                    let cl_s = base.is_character().then(|| {
                        let s = self.b.alloc_synthetic_local();
                        self.b.store_local(s, z, StoreKind::I64);
                        s
                    });
                    let snap_slots = (any_array_written && !*may_write).then(|| {
                        let d_s = self.b.alloc_synthetic_local();
                        let b_s = self.b.alloc_synthetic_local();
                        self.b.store_local(d_s, z, StoreKind::I64);
                        self.b.store_local(b_s, z, StoreKind::I64);
                        (d_s, b_s)
                    });
                    let load_bb = self.b.new_block();
                    let skip_bb = self.b.new_block();
                    self.b.branch_nonzero(dp, load_bb, skip_bb);
                    self.b.switch_to(load_bb);
                    let eff_dp = if let Some((d_s, b_s)) = snap_slots {
                        let (snap_desc, snap_buf) = self.clone_array_to_temp(dp, rank, base);
                        self.b.store_local(d_s, snap_desc, StoreKind::I64);
                        self.b.store_local(b_s, snap_buf, StoreKind::I64);
                        snap_desc
                    } else {
                        dp
                    };
                    let bpv = self.b.load(eff_dp, LoadKind::I64);
                    self.b.store_local(bp_s, bpv, StoreKind::I64);
                    for (d, &ss) in st_slots.iter().enumerate() {
                        let stv = self.desc_load_i64(eff_dp, desc_dim_stride_off(d));
                        self.b.store_local(ss, stv, StoreKind::I64);
                    }
                    if let Some(cs) = cl_s {
                        let esz = self.load_desc_elem_size(eff_dp);
                        self.b.store_local(cs, esz, StoreKind::I64);
                    }
                    self.b.jmp(skip_bb);
                    self.b.switch_to(skip_bb);
                    if let Some((d_s, b_s)) = snap_slots {
                        let sd = self.b.load_local(d_s, LoadKind::I64);
                        let sb = self.b.load_local(b_s, LoadKind::I64);
                        to_free_arrays.push((sd, sb, arg_expr.ty.clone()));
                    }
                    let bp = self.b.load_local(bp_s, LoadKind::I64);
                    let sts = st_slots
                        .iter()
                        .map(|&ss| self.b.load_local(ss, LoadKind::I64))
                        .collect();
                    let cl = cl_s.map(|cs| self.b.load_local(cs, LoadKind::I64));
                    arg_specs.push(ElemArgSpec::Array {
                        base_ptr: bp,
                        strides: sts,
                        base,
                        pass_by_value,
                        char_len: cl,
                    });
                }
                (
                    HirCallArg::Expr {
                        expr: arg_expr,
                        may_write,
                        ..
                    },
                    RawElemEval::Val {
                        rv:
                            RVal::Array {
                                desc_ptr,
                                owned_buf,
                            },
                        base: bt,
                        is_array: true,
                        pass_by_value: pbv,
                    },
                ) => {
                    let eff_desc = if is_void && *may_write {
                        desc_ptr
                    } else if any_array_written && !*may_write && owned_buf.is_none() {
                        // Snapshot non-owned read-only array arguments to prevent overlapping-slice aliasing.
                        let (snap_desc, snap_buf) = self.clone_array_to_temp(desc_ptr, rank, bt);
                        to_free_arrays.push((snap_desc, snap_buf, arg_expr.ty.clone()));
                        snap_desc
                    } else {
                        desc_ptr
                    };
                    let bp = self.b.load(eff_desc, LoadKind::I64);
                    let mut sts = Vec::with_capacity(rank);
                    for d in 0..rank {
                        sts.push(self.desc_load_i64(eff_desc, desc_dim_stride_off(d)));
                    }
                    let cl = bt
                        .is_character()
                        .then(|| self.load_desc_elem_size(eff_desc));
                    arg_specs.push(ElemArgSpec::Array {
                        base_ptr: bp,
                        strides: sts,
                        base: bt,
                        pass_by_value: pbv,
                        char_len: cl,
                    });
                }
                (
                    HirCallArg::Expr {
                        may_write,
                        force_copy,
                        ..
                    },
                    RawElemEval::Val {
                        rv,
                        base: bt,
                        pass_by_value: pbv,
                        ..
                    },
                ) => {
                    if let RVal::Char { ptr, len } = rv {
                        let eff_ptr = if any_array_written && !*may_write && !*force_copy {
                            let out_s = self.b.alloc_synthetic_local();
                            let z = self.b.imm(0);
                            self.b.store_local(out_s, z, StoreKind::I64);
                            let cp_bb = self.b.new_block();
                            let done_bb = self.b.new_block();
                            self.b.branch_nonzero(ptr, cp_bb, done_bb);
                            self.b.switch_to(cp_bb);
                            let cl = self.clamp_min_i64(len, 0);
                            let alloc_sz = self.clamp_min_i64(cl, 1);
                            let tmp = self.emit_malloc(alloc_sz);
                            self.emit_guarded_memcpy(tmp, ptr, cl);
                            self.b.store_local(out_s, tmp, StoreKind::I64);
                            self.b.jmp(done_bb);
                            self.b.switch_to(done_bb);
                            let snapped = self.b.load_local(out_s, LoadKind::I64);
                            to_free.push(snapped);
                            snapped
                        } else {
                            ptr
                        };
                        arg_specs.push(ElemArgSpec::Scalar {
                            ptr_or_val: eff_ptr,
                            base: bt,
                            pass_by_value: pbv,
                            char_len: Some(len),
                        });
                    } else if pbv && bt.is_direct_abi_scalar() {
                        let v = match rv {
                            RVal::Scalar(v) => v,
                            _ => self.b.imm(0),
                        };
                        arg_specs.push(ElemArgSpec::Scalar {
                            ptr_or_val: v,
                            base: bt,
                            pass_by_value: true,
                            char_len: None,
                        });
                    } else if let RVal::Aggregate {
                        ptr,
                        derived_id,
                        owned: true,
                    } = rv
                    {
                        if self.m.hir.types.derived_has_allocatable(derived_id) {
                            to_free_scalars.push((ptr, derived_id));
                        }
                        arg_specs.push(ElemArgSpec::Scalar {
                            ptr_or_val: ptr,
                            base: bt,
                            pass_by_value: false,
                            char_len: None,
                        });
                    } else {
                        let sz = self.m.hir.types.base_size_of(bt).max(8) as i64;
                        let slot = self.b.alloc_synthetic_struct(sz, 8);
                        let p = self.b.local_addr(slot);
                        if let BaseType::Derived(did) = bt
                            && self.m.hir.types.derived_has_allocatable(did)
                        {
                            self.b.mzero(p, sz, 8);
                            to_free_scalars.push((p, did));
                        }
                        self.store_rval_to_ptr(p, &rv, bt, None);
                        arg_specs.push(ElemArgSpec::Scalar {
                            ptr_or_val: p,
                            base: bt,
                            pass_by_value: false,
                            char_len: None,
                        });
                    }
                }
            }
        }

        let static_link = match callee {
            HirCallee::Proc(pid) => self.resolve_static_link(*pid),
            _ => None,
        };

        let mut loop_bases: Vec<ValueId> = Vec::new();
        let mut loop_strides: Vec<&[ValueId]> = Vec::new();
        let out_stream = if let ElemOut::Fixed { out_strides, .. } = &elem_out {
            loop_bases.push(base_out);
            loop_strides.push(out_strides.as_slice());
            Some(0usize)
        } else {
            None
        };
        let mask_strides: Vec<ValueId> = if let Some((mdesc, _)) = mask {
            (0..rank)
                .map(|d| self.desc_load_i64(mdesc, desc_dim_stride_off(d)))
                .collect()
        } else {
            Vec::new()
        };
        let mask_stream = mask.map(|(mdesc, mlk)| {
            let idx = loop_bases.len();
            loop_bases.push(self.b.load(mdesc, LoadKind::I64));
            loop_strides.push(mask_strides.as_slice());
            (idx, mlk)
        });
        let mut arg_streams: Vec<Option<usize>> = Vec::with_capacity(arg_specs.len());
        for spec in &arg_specs {
            if let ElemArgSpec::Array {
                base_ptr, strides, ..
            } = spec
            {
                let idx = loop_bases.len();
                loop_bases.push(*base_ptr);
                loop_strides.push(strides.as_slice());
                arg_streams.push(Some(idx));
            } else {
                arg_streams.push(None);
            }
        }

        self.emit_nd_strided_loop(&extents, &loop_bases, &loop_strides, |this, ptrs| {
            let dyn_cur_idx = if let ElemOut::DynChar { elem_idx_s, .. } = elem_out {
                let cur = this.b.load_local(elem_idx_s, LoadKind::I64);
                let nxt = this.b.binop_imm(BinOp::Add, cur, 1);
                this.b.store_local(elem_idx_s, nxt, StoreKind::I64);
                Some(cur)
            } else {
                None
            };
            let mask_skip = mask_stream.map(|(mi, mlk)| {
                let mv = this.b.load(ptrs[mi], mlk);
                let do_bb = this.b.new_block();
                let skip_bb = this.b.new_block();
                this.b.branch_nonzero(mv, do_bb, skip_bb);
                this.b.switch_to(do_bb);
                skip_bb
            });
            let sp = this.save_alloca_stack();
            let cur_out = out_stream.map_or(base_out, |i| ptrs[i]);
            let scalar_ret = FType::scalar(rbase);
            let ret_abi = match callee {
                HirCallee::Proc(pid) => this.m.proc_abis[pid].ret.clone(),
                _ => classify_ret_abi(
                    this.m.target,
                    if rbase == BaseType::Void {
                        SubprogramKind::Subroutine
                    } else {
                        SubprogramKind::Function
                    },
                    &scalar_ret,
                    false,
                    ret_is_pointer,
                    false,
                ),
            };
            let mut buf = CallArgBuf::new();
            let mut ret_slot: Option<i64> = None;
            let char_direct = matches!(
                (&ret_abi, &elem_out),
                (RetAbi::CharHidden, ElemOut::Fixed { .. })
            );
            match (&ret_abi, &elem_out) {
                (RetAbi::CharHidden, ElemOut::Fixed { out_esz, .. }) => {
                    buf.push(cur_out, false, 8);
                    buf.push(*out_esz, false, 8);
                }
                (RetAbi::ComplexOutPtr { kind }, _) => {
                    let rs = this
                        .b
                        .alloc_synthetic_struct(i64::from(*kind) * 2, i64::from(*kind));
                    ret_slot = Some(rs);
                    buf.push(this.b.local_addr(rs), false, 8);
                }
                (RetAbi::HiddenPtr, _) => {
                    let sz = this.m.hir.types.base_size_of(rbase).max(16) as i64;
                    let rs = this.b.alloc_synthetic_struct(sz, 8);
                    let rp = this.b.local_addr(rs);
                    if this.m.hir.types.type_has_allocatable(&scalar_ret) {
                        this.b.mzero(rp, sz, 8);
                    }
                    ret_slot = Some(rs);
                    buf.push(rp, false, 8);
                }
                (RetAbi::ComplexRegs { kind, .. }, _) => {
                    let rs = this
                        .b
                        .alloc_synthetic_struct(i64::from(*kind) * 2, i64::from(*kind));
                    ret_slot = Some(rs);
                }
                _ => {}
            }

            for (idx, spec) in arg_specs.iter().enumerate() {
                match *spec {
                    ElemArgSpec::Absent {
                        is_char,
                        pass_by_value,
                        base,
                    } => buf.push_absent(this, is_char, pass_by_value, base),
                    ElemArgSpec::Array {
                        base,
                        pass_by_value,
                        char_len,
                        ..
                    } => {
                        let ep = ptrs[arg_streams[idx].expect("array arg stream")];
                        if pass_by_value && base.is_direct_abi_scalar() {
                            let (lk, _, is_fp, is_f32, bytes) = load_store_for_scalar(base);
                            let v = this.b.load(ep, lk);
                            let v = if is_f32 { this.b.mark_f32(v) } else { v };
                            buf.push(v, is_fp, bytes);
                        } else {
                            buf.push(ep, false, 8);
                            if let Some(cl) = char_len {
                                buf.trailing_char_lens.push(cl);
                            }
                        }
                    }
                    ElemArgSpec::Scalar {
                        ptr_or_val,
                        base,
                        pass_by_value,
                        char_len,
                    } => {
                        if pass_by_value && base.is_direct_abi_scalar() {
                            let (_, _, is_fp, _, bytes) = load_store_for_scalar(base);
                            buf.push(ptr_or_val, is_fp, bytes);
                        } else {
                            buf.push(ptr_or_val, false, 8);
                            if let Some(cl) = char_len {
                                buf.trailing_char_lens.push(cl);
                            }
                        }
                    }
                }
            }

            let res = this.dispatch_callee_call(callee, &ret_abi, ret_slot, buf, static_link);
            match &elem_out {
                ElemOut::Void => {}
                ElemOut::Fixed { out_esz, .. } => {
                    if !char_direct {
                        let rv = this.unpack_call_return(
                            res,
                            &ret_abi,
                            &scalar_ret,
                            ret_slot,
                            None,
                            ret_is_pointer,
                            false,
                            true,
                        );
                        this.store_rval_to_ptr(cur_out, &rv, rbase, Some(*out_esz));
                        this.emit_cleanup_scalar_rval(&rv);
                    }
                }
                ElemOut::DynChar {
                    total,
                    out_esz_s,
                    dbuf_s,
                    ..
                } => {
                    let rv = this.unpack_call_return(
                        res,
                        &ret_abi,
                        &scalar_ret,
                        ret_slot,
                        None,
                        ret_is_pointer,
                        false,
                        true,
                    );
                    if let RVal::Char {
                        ptr: sp_c,
                        len: sl_c,
                    } = rv
                    {
                        let cur_e = this.b.load_local(*out_esz_s, LoadKind::I64);
                        let unset = this.b.binop_imm(BinOp::Lt, cur_e, 0);
                        let init_bb = this.b.new_block();
                        let store_bb = this.b.new_block();
                        this.b.branch_nonzero(unset, init_bb, store_bb);
                        this.b.switch_to(init_bb);
                        let cl_len = this.clamp_min_i64(sl_c, 0);
                        this.b.store_local(*out_esz_s, cl_len, StoreKind::I64);
                        let nb = this.b.binop(BinOp::Mul, *total, cl_len);
                        let nbuf = this.emit_calloc(nb);
                        this.b.store_local(*dbuf_s, nbuf, StoreKind::I64);
                        this.b.jmp(store_bb);

                        this.b.switch_to(store_bb);
                        let dbuf = this.b.load_local(*dbuf_s, LoadKind::I64);
                        let esz_v = this.b.load_local(*out_esz_s, LoadKind::I64);
                        let off = this
                            .b
                            .binop(BinOp::Mul, dyn_cur_idx.expect("dyn idx"), esz_v);
                        let dst_p = this.b.binop(BinOp::Add, dbuf, off);
                        this.store_rval_to_ptr(
                            dst_p,
                            &RVal::Char {
                                ptr: sp_c,
                                len: sl_c,
                            },
                            rbase,
                            Some(esz_v),
                        );
                    }
                }
            }
            this.restore_alloca_stack(sp);
            if let Some(skip_bb) = mask_skip {
                this.b.jmp(skip_bb);
                this.b.switch_to(skip_bb);
            }
        });

        for (sec, tmp_desc, elem_base) in vec_writebacks {
            self.emit_scatter_desc_to_vector_section(sec, tmp_desc, elem_base, elem_base, mask);
        }

        for (p, did) in to_free_scalars {
            self.emit_dealloc_derived_if_nonnull(p, did);
        }
        for (d, ob, ty) in to_free_arrays {
            self.emit_free_array_temp(d, ob, &ty);
        }
        for ob in to_free {
            self.emit_free(ob);
        }
        match elem_out {
            ElemOut::Void => RVal::Scalar(self.b.imm(0)),
            ElemOut::Fixed { .. } => {
                let (ddesc, dbuf) = fixed_desc_buf.expect("fixed elemental buf");
                RVal::Array {
                    desc_ptr: ddesc,
                    owned_buf: Some(dbuf),
                }
            }
            ElemOut::DynChar {
                out_esz_s, dbuf_s, ..
            } => {
                let raw_esz = self.b.load_local(out_esz_s, LoadKind::I64);
                let fin_esz = self.clamp_min_i64(raw_esz, 0);
                let cur_buf = self.b.load_local(dbuf_s, LoadKind::I64);
                let need_alloc = self.b.binop_imm(BinOp::Eq, cur_buf, 0);
                let alloc_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(need_alloc, alloc_bb, done_bb);
                self.b.switch_to(alloc_bb);
                let one_b = self.b.imm(1);
                let empty_buf = self.emit_malloc(one_b);
                self.b.store_local(dbuf_s, empty_buf, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
                let fin_buf = self.b.load_local(dbuf_s, LoadKind::I64);
                let one = self.b.imm(1);
                let dims: Vec<(ValueId, ValueId)> = extents.iter().map(|&ex| (one, ex)).collect();
                let ddesc = self.alloc_contiguous_desc(fin_buf, fin_esz, &dims);
                RVal::Array {
                    desc_ptr: ddesc,
                    owned_buf: Some(fin_buf),
                }
            }
        }
    }

    fn dispatch_callee_call(
        &mut self,
        callee: &HirCallee,
        ret_abi: &RetAbi,
        ret_slot: Option<i64>,
        mut buf: CallArgBuf,
        static_link: Option<ValueId>,
    ) -> ValueId {
        let trailing = core::mem::take(&mut buf.trailing_char_lens);
        for cl in trailing {
            buf.push(cl, false, 8);
        }
        if let Some(sl) = static_link {
            buf.push(sl, false, 8);
        }
        let ret_is_fp = matches!(ret_abi, RetAbi::Scalar(bt) if bt.is_real());
        let n_args = buf.args.len();
        let res = match callee {
            HirCallee::Proc(pid) => {
                let pc = self.m.proc_pcs[pid];
                self.b.call(
                    pc,
                    buf.args,
                    n_args,
                    ret_is_fp,
                    buf.fp_mask,
                    CallConv::Target,
                )
            }
            HirCallee::Extern(eid) => {
                let pc = self.m.extern_pcs[eid];
                self.b.call(
                    pc,
                    buf.args,
                    n_args,
                    ret_is_fp,
                    buf.fp_mask,
                    CallConv::Target,
                )
            }
            HirCallee::DummyProc(lid) => {
                let fp = self.eval_local_addr(*lid);
                self.b.call_indirect(
                    fp,
                    buf.args,
                    false,
                    n_args,
                    ret_is_fp,
                    buf.fp_mask,
                    CallConv::Target,
                )
            }
            HirCallee::ProcPtr(e) => {
                let fp = match self.eval_expr(e) {
                    RVal::ProcPtr(v) | RVal::Scalar(v) => v,
                    _ => self.b.imm(0),
                };
                self.b.call_indirect(
                    fp,
                    buf.args,
                    false,
                    n_args,
                    ret_is_fp,
                    buf.fp_mask,
                    CallConv::Target,
                )
            }
        };
        self.b.set_call_arg_widths(res, buf.widths);
        if buf.low_word_mask != 0 {
            self.b.set_call_low_word_args(res, buf.low_word_mask);
        }
        if let RetAbi::ComplexRegs { desc, .. } = ret_abi
            && let Some(rslot) = ret_slot
        {
            let agg_idx = self.b.intern_agg_desc(desc.clone());
            self.b.set_call_ret_agg(res, agg_idx, rslot);
        } else if let RetAbi::ComplexOutPtr { .. } = ret_abi
            && let Some(rslot) = ret_slot
        {
            self.b.set_call_out_slot(res, rslot);
        }
        res
    }

    /// Marshal and emit a full Fortran procedure call (handling hidden return pointers,
    /// `COMPLEX` HFA/SSE returns, `CHARACTER` hidden result & argument lengths,
    /// copy-in/copy-out for non-contiguous array sections, `OPTIONAL` NULLs, and `CONTAINS` static link).
    /// Invoke a scalar elemental function on pre-evaluated scalar `RVal` arguments
    /// (used for lazy masked evaluation inside `WHERE`).
    pub(crate) fn emit_scalar_rval_call(
        &mut self,
        callee: &HirCallee,
        args: &[(Option<RVal>, &HirCallArg)],
        rbase: BaseType,
        ret_is_pointer: bool,
    ) -> RVal {
        let scalar_ret = FType::scalar(rbase);
        let ret_abi = match callee {
            HirCallee::Proc(pid) => self.m.proc_abis[pid].ret.clone(),
            _ => classify_ret_abi(
                self.m.target,
                SubprogramKind::Function,
                &scalar_ret,
                false,
                ret_is_pointer,
                false,
            ),
        };
        let static_link = match callee {
            HirCallee::Proc(pid) => self.resolve_static_link(*pid),
            _ => None,
        };
        let mut buf = CallArgBuf::new();
        let mut ret_slot: Option<i64> = None;
        let mut char_ret_len: Option<ValueId> = None;
        match &ret_abi {
            RetAbi::CharHidden => {
                let len = match rbase {
                    BaseType::Character(CharLen::Const(n)) => self.b.imm(n as i64),
                    _ => self.b.imm(64),
                };
                let alloc_sz = self.clamp_min_i64(len, 1);
                let rp = self
                    .b
                    .intrinsic(Intrinsic::Alloca as i64, alloc::vec![alloc_sz]);
                buf.push(rp, false, 8);
                buf.push(len, false, 8);
                char_ret_len = Some(len);
                let rs = self.b.alloc_synthetic_local();
                self.b.store_local(rs, rp, StoreKind::I64);
                ret_slot = Some(rs);
            }
            RetAbi::ComplexOutPtr { kind } => {
                let rs = self
                    .b
                    .alloc_synthetic_struct(i64::from(*kind) * 2, i64::from(*kind));
                ret_slot = Some(rs);
                buf.push(self.b.local_addr(rs), false, 8);
            }
            RetAbi::HiddenPtr => {
                let sz = self.m.hir.types.base_size_of(rbase).max(16) as i64;
                let rs = self.b.alloc_synthetic_struct(sz, 8);
                let rp = self.b.local_addr(rs);
                if self.m.hir.types.type_has_allocatable(&scalar_ret) {
                    self.b.mzero(rp, sz, 8);
                }
                ret_slot = Some(rs);
                buf.push(rp, false, 8);
            }
            RetAbi::ComplexRegs { kind, .. } => {
                let rs = self
                    .b
                    .alloc_synthetic_struct(i64::from(*kind) * 2, i64::from(*kind));
                ret_slot = Some(rs);
            }
            _ => {}
        }
        for (rv_opt, arg) in args {
            match (rv_opt, arg) {
                (
                    _,
                    HirCallArg::Absent {
                        is_char,
                        pass_by_value,
                        base,
                    },
                ) => buf.push_absent(self, *is_char, *pass_by_value, *base),
                (
                    Some(rv),
                    HirCallArg::Expr {
                        expr,
                        pass_by_value,
                        pass_char_len,
                        ..
                    },
                ) => {
                    let bt = expr.ty.base;
                    if *pass_by_value && bt.is_direct_abi_scalar() {
                        if let RVal::Scalar(v) = rv {
                            let (_, _, is_fp, _, bytes) = load_store_for_scalar(bt);
                            buf.push(*v, is_fp, bytes);
                        } else {
                            buf.push(self.b.imm(0), false, 8);
                        }
                    } else if let RVal::Char { ptr, len } = rv {
                        buf.push(*ptr, false, 8);
                        if *pass_char_len {
                            buf.trailing_char_lens.push(*len);
                        }
                    } else if let RVal::Aggregate { ptr, .. } = rv {
                        buf.push(*ptr, false, 8);
                    } else {
                        let sz = self.m.hir.types.base_size_of(bt).max(8) as i64;
                        let s = self.b.alloc_synthetic_struct(sz, 8);
                        let p = self.b.local_addr(s);
                        self.store_rval_to_ptr(p, rv, bt, None);
                        buf.push(p, false, 8);
                    }
                }
                _ => buf.push(self.b.imm(0), false, 8),
            }
        }
        let res = self.dispatch_callee_call(callee, &ret_abi, ret_slot, buf, static_link);
        self.unpack_call_return(
            res,
            &ret_abi,
            &scalar_ret,
            ret_slot,
            char_ret_len,
            ret_is_pointer,
            false,
            true,
        )
    }

    pub(super) fn save_static_link_if_internal(
        &mut self,
        expr: &HirExpr,
        saved_sl: &mut Vec<(i64, i64)>,
    ) {
        if let HirExprKind::ProcRef(HirCallee::Proc(pid)) = &expr.kind
            && self.m.hir.procs[pid.0 as usize].host_proc.is_some()
            && self.m.proc_abis[pid].static_link_slot.is_some()
        {
            let (_, sl_off) = self.m.ensure_static_link_thunk(*pid);
            let sl_g = self.b.imm_data(sl_off);
            let prev = self.b.load(sl_g, LoadKind::I64);
            let save_s = self.b.alloc_synthetic_local();
            self.b.store_local(save_s, prev, StoreKind::I64);
            saved_sl.push((sl_off, save_s));
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn emit_call(
        &mut self,
        callee: &HirCallee,
        args: &[HirCallArg],
        ret_ty: &FType,
        has_alt_returns: bool,
        call_ret_is_pointer: bool,
        call_ret_is_allocatable: bool,
        deref_scalar_ptr: bool,
    ) -> RVal {
        let kind = if ret_ty.base == BaseType::Void {
            SubprogramKind::Subroutine
        } else {
            SubprogramKind::Function
        };
        let ret_is_pointer = call_ret_is_pointer
            || match callee {
                HirCallee::Proc(pid) => self.m.hir.procs[pid.0 as usize].ret_is_pointer,
                HirCallee::Extern(eid) => self.m.hir.extern_procs[eid.0 as usize].ret_is_pointer,
                _ => false,
            };
        let ret_is_allocatable = call_ret_is_allocatable
            || match callee {
                HirCallee::Proc(pid) => self.m.hir.procs[pid.0 as usize].ret_is_allocatable,
                HirCallee::Extern(eid) => {
                    self.m.hir.extern_procs[eid.0 as usize].ret_is_allocatable
                }
                _ => false,
            };
        let ret_abi = match callee {
            HirCallee::Proc(pid) => self.m.proc_abis[pid].ret.clone(),
            _ => classify_ret_abi(
                self.m.target,
                kind,
                ret_ty,
                has_alt_returns,
                ret_is_pointer,
                ret_is_allocatable,
            ),
        };

        let mut buf = CallArgBuf::new();
        let mut temps_to_free: Vec<ValueId> = Vec::new();
        let mut array_temps_to_free: Vec<(ValueId, ValueId, usize, BaseType)> = Vec::new();
        let mut scalar_temps_to_free: Vec<(ValueId, DerivedId)> = Vec::new();
        let mut saved_sl: Vec<(i64, i64)> = Vec::new();
        // `(orig_desc, temp_desc, temp_buf, rank, base, guard_nonnull)` for copy-out after call.
        let mut copy_outs: Vec<(ValueId, ValueId, ValueId, usize, BaseType, bool)> = Vec::new();

        // 1. Leading hidden return buffer arguments.
        let mut ret_slot: Option<i64> = None;
        let mut ret_char_len: Option<ValueId> = None;
        match &ret_abi {
            RetAbi::CharHidden => {
                let len_val = match ret_ty.base {
                    BaseType::Character(CharLen::Const(n)) => self.b.imm(n as i64),
                    _ => self.b.imm(256),
                };
                let alloc_sz = self.clamp_min_i64(len_val, 1);
                let cbuf = self
                    .b
                    .intrinsic(Intrinsic::Alloca as i64, alloc::vec![alloc_sz]);
                buf.push(cbuf, false, 8);
                buf.push(len_val, false, 8);
                ret_char_len = Some(len_val);
                let ps = self.b.alloc_synthetic_local();
                self.b.store_local(ps, cbuf, StoreKind::I64);
                ret_slot = Some(ps);
            }
            RetAbi::ComplexOutPtr { kind } => {
                let s = self
                    .b
                    .alloc_synthetic_struct(i64::from(*kind) * 2, i64::from(*kind));
                let addr = self.b.local_addr(s);
                buf.push(addr, false, 8);
                ret_slot = Some(s);
            }
            RetAbi::HiddenPtr => {
                let use_desc = ret_uses_descriptor(ret_ty);
                let sz = self.m.hir.types.storage_size_of(ret_ty, use_desc).max(16) as i64;
                let al = self.m.hir.types.storage_align_of(ret_ty, use_desc).max(8) as i64;
                let s = self.b.alloc_synthetic_struct(sz, al);
                let addr = self.b.local_addr(s);
                if self.m.hir.types.type_has_allocatable(ret_ty) {
                    self.b.mzero(addr, sz, al as u32);
                }
                buf.push(addr, false, 8);
                ret_slot = Some(s);
            }
            RetAbi::ComplexRegs { kind, .. } => {
                let s = self
                    .b
                    .alloc_synthetic_struct(i64::from(*kind) * 2, i64::from(*kind));
                ret_slot = Some(s);
            }
            _ => {}
        }

        // 2. User arguments.
        for a in args {
            match a {
                HirCallArg::Absent {
                    is_char,
                    pass_by_value,
                    base,
                } => buf.push_absent(self, *is_char, *pass_by_value, *base),
                HirCallArg::Expr {
                    expr,
                    pass_by_value,
                    is_value,
                    pass_as_descriptor,
                    is_proc_arg,
                    pass_char_len,
                    formal_is_opt_non_ap,
                    formal_is_pointer,
                    formal_is_assumed_rank,
                    formal_rank,
                    may_write,
                    force_copy,
                } => {
                    if *is_proc_arg {
                        self.save_static_link_if_internal(expr, &mut saved_sl);
                        let p = match self.eval_expr(expr) {
                            RVal::ProcPtr(fp) => fp,
                            RVal::Scalar(v) => v,
                            _ => self.b.imm(0),
                        };
                        buf.push(p, false, 8);
                        continue;
                    }
                    if let Some((inner, target_base)) = self.opt_value_cast_inner(
                        expr,
                        *formal_is_opt_non_ap,
                        *is_value,
                        *force_copy,
                    ) {
                        if is_null_intrinsic_expr(inner) {
                            buf.push(self.b.imm(0), false, 8);
                            if *pass_char_len {
                                buf.trailing_char_lens.push(self.b.imm(0));
                            }
                            continue;
                        }
                        if expr.ty.is_array() {
                            let (tdesc, tbuf) = self.eval_opt_value_cast_array(inner, target_base);
                            buf.push(if *pass_as_descriptor { tdesc } else { tbuf }, false, 8);
                            temps_to_free.push(tbuf);
                            continue;
                        }
                        let ptr = self.eval_opt_value_cast_scalar(inner, target_base);
                        buf.push(ptr, false, 8);
                        continue;
                    }
                    if is_null_intrinsic_expr(expr) {
                        let mut mold_char_len = None;
                        if *pass_as_descriptor && *formal_is_pointer {
                            let fr = if *formal_rank > 0 {
                                *formal_rank
                            } else {
                                expr.ty.rank()
                            };
                            let nbytes = if fr > 0 {
                                desc_size_bytes(fr) as i64
                            } else {
                                16
                            };
                            let slot = self.b.alloc_synthetic_struct(nbytes, 8);
                            let addr = self.b.local_addr(slot);
                            self.b.mzero(addr, nbytes, 8);
                            if let HirExprKind::IntrinsicCall {
                                args: null_args, ..
                            } = &expr.kind
                                && let Some(Some(mold)) = null_args.first()
                                && mold.ty.base.is_character()
                            {
                                let cl = self.eval_descriptor_actual_char_len(mold, None, None);
                                if fr > 0 {
                                    self.desc_store_i64(addr, DESC_OFF_ELEM_SIZE, cl);
                                }
                                mold_char_len = Some(cl);
                            }
                            buf.push(addr, false, 8);
                        } else {
                            buf.push(self.b.imm(0), false, 8);
                        }
                        if *pass_char_len {
                            buf.trailing_char_lens
                                .push(mold_char_len.unwrap_or_else(|| self.b.imm(0)));
                        }
                        continue;
                    }
                    if *pass_by_value && expr.ty.is_scalar() && expr.ty.base.is_direct_abi_scalar()
                    {
                        let RVal::Scalar(v) = self.eval_expr(expr) else {
                            buf.push(self.b.imm(0), false, 8);
                            continue;
                        };
                        let (_, _, is_fp, _, bytes) = load_store_for_scalar(expr.ty.base);
                        buf.push(v, is_fp, bytes);
                        continue;
                    }
                    if *pass_as_descriptor {
                        if !*force_copy
                            && let HirExprKind::Local(lid) = &expr.kind
                            && self.is_optional_param_local(*lid)
                        {
                            let loc = &self.proc.locals[lid.0 as usize];
                            if loc.ty.is_array()
                                && !loc.ty.uses_descriptor()
                                && !loc.is_allocatable
                                && !loc.is_pointer
                            {
                                let dp_s = self.b.alloc_synthetic_local();
                                let z = self.b.imm(0);
                                self.b.store_local(dp_s, z, StoreKind::I64);
                                let raw = self.eval_local_addr(*lid);
                                let pres_bb = self.b.new_block();
                                let done_bb = self.b.new_block();
                                self.b.branch_nonzero(raw, pres_bb, done_bb);
                                self.b.switch_to(pres_bb);
                                let d = self.build_local_array_desc(*lid);
                                self.b.store_local(dp_s, d, StoreKind::I64);
                                self.b.jmp(done_bb);
                                self.b.switch_to(done_bb);
                                let dp = self.b.load_local(dp_s, LoadKind::I64);
                                buf.push(dp, false, 8);
                                if *pass_char_len {
                                    buf.trailing_char_lens.push(self.eval_local_char_len(*lid));
                                }
                                continue;
                            }
                        }
                        if expr.ty.is_array()
                            && let RVal::Array {
                                desc_ptr,
                                owned_buf,
                            } = self.eval_expr(expr)
                        {
                            let (desc_ptr, owned_buf) = if *force_copy && owned_buf.is_none() {
                                let (tdesc, tbuf) = self.clone_array_to_temp(
                                    desc_ptr,
                                    expr.ty.rank(),
                                    expr.ty.base,
                                );
                                (tdesc, Some(tbuf))
                            } else {
                                (desc_ptr, owned_buf)
                            };
                            let dp = if *formal_is_opt_non_ap
                                && self.is_allocatable_or_pointer_expr(expr)
                            {
                                let dp_s = self.b.alloc_synthetic_local();
                                let z = self.b.imm(0);
                                self.b.store_local(dp_s, z, StoreKind::I64);
                                let base_p = self.load_i64_if_nonnull(desc_ptr, 0);
                                let pres_bb = self.b.new_block();
                                let done_bb = self.b.new_block();
                                self.b.branch_nonzero(base_p, pres_bb, done_bb);
                                self.b.switch_to(pres_bb);
                                self.b.store_local(dp_s, desc_ptr, StoreKind::I64);
                                self.b.jmp(done_bb);
                                self.b.switch_to(done_bb);
                                self.b.load_local(dp_s, LoadKind::I64)
                            } else {
                                desc_ptr
                            };
                            buf.push(dp, false, 8);
                            if *pass_char_len {
                                let cl = self.eval_descriptor_actual_char_len(expr, Some(dp), None);
                                buf.trailing_char_lens.push(cl);
                            }
                            if let Some(ob) = owned_buf {
                                array_temps_to_free.push((
                                    desc_ptr,
                                    ob,
                                    expr.ty.rank(),
                                    expr.ty.base,
                                ));
                            }
                            continue;
                        }
                        if *formal_is_assumed_rank {
                            // Scalar actual passed to an assumed-rank `A(..)` dummy:
                            // wrap into a 24-byte rank-0 descriptor `{ base_ptr, elem_size, 0 }`.
                            let dslot = self.b.alloc_synthetic_struct(DESC_HEADER_BYTES as i64, 8);
                            let daddr = self.b.local_addr(dslot);
                            let z = self.b.imm(0);
                            if expr.ty.base.is_character() {
                                let (cp, cl) = match self.eval_expr(expr) {
                                    RVal::Char { ptr, len } => (ptr, len),
                                    _ => (z, z),
                                };
                                self.b.store(daddr, cp, StoreKind::I64);
                                self.desc_store_i64(daddr, DESC_OFF_ELEM_SIZE, cl);
                                self.desc_store_i64(daddr, DESC_OFF_RANK, z);
                                buf.push(daddr, false, 8);
                                if *pass_char_len {
                                    buf.trailing_char_lens.push(cl);
                                }
                            } else {
                                let (target_addr, owned_agg) =
                                    self.eval_expr_addr_or_spill_owned(expr);
                                if let Some(oa) = owned_agg {
                                    scalar_temps_to_free.push(oa);
                                }
                                let esz = self.b.imm(self.elem_size_bytes(expr.ty.base));
                                self.b.store(daddr, target_addr, StoreKind::I64);
                                self.desc_store_i64(daddr, DESC_OFF_ELEM_SIZE, esz);
                                self.desc_store_i64(daddr, DESC_OFF_RANK, z);
                                buf.push(daddr, false, 8);
                            }
                            continue;
                        }
                        let slot_layout_matches = !expr.ty.base.is_character()
                            || *pass_char_len
                            || matches!(expr.ty.base, BaseType::Character(CharLen::Deferred));
                        if self.has_allocatable_or_pointer_slot(expr) && slot_layout_matches {
                            let (p, owned_agg) = self.eval_slot_addr_owned(expr);
                            if let Some(oa) = owned_agg {
                                scalar_temps_to_free.push(oa);
                            }
                            buf.push(p, false, 8);
                            if *pass_char_len {
                                let cl = self.eval_descriptor_actual_char_len(expr, None, Some(p));
                                buf.trailing_char_lens.push(cl);
                            }
                            continue;
                        }
                        // Non-pointer scalar target (or non-pointer optional dummy) passed to
                        // `POINTER, INTENT(IN)` dummy: spill its address into a stack pointer slot.
                        let opt_pres = match &expr.kind {
                            HirExprKind::Local(lid)
                            | HirExprKind::ProcRef(HirCallee::DummyProc(lid))
                                if self.is_optional_param_local(*lid) =>
                            {
                                Some(self.opt_local_present_val(*lid))
                            }
                            _ => None,
                        };
                        let out_p_s = self.b.alloc_synthetic_local();
                        let out_l_s = (*pass_char_len).then(|| self.b.alloc_synthetic_local());
                        let z = self.b.imm(0);
                        self.b.store_local(out_p_s, z, StoreKind::I64);
                        if let Some(ls) = out_l_s {
                            self.b.store_local(ls, z, StoreKind::I64);
                        }
                        let done_bb = opt_pres.map(|pv| {
                            let pres_bb = self.b.new_block();
                            let d_bb = self.b.new_block();
                            self.b.branch_nonzero(pv, pres_bb, d_bb);
                            self.b.switch_to(pres_bb);
                            d_bb
                        });
                        if expr.ty.base == BaseType::Procedure {
                            self.save_static_link_if_internal(expr, &mut saved_sl);
                            let fp = match self.eval_expr(expr) {
                                RVal::ProcPtr(v) | RVal::Scalar(v) => v,
                                _ => self.b.imm(0),
                            };
                            let slot = self.b.alloc_synthetic_struct(8, 8);
                            let addr = self.b.local_addr(slot);
                            self.b.store(addr, fp, StoreKind::I64);
                            self.b.store_local(out_p_s, addr, StoreKind::I64);
                        } else if expr.ty.base.is_character() {
                            let (cp, cl) = match self.eval_expr(expr) {
                                RVal::Char { ptr, len } => (ptr, len),
                                _ => (self.b.imm(0), self.b.imm(0)),
                            };
                            let slot = self.b.alloc_synthetic_struct(16, 8);
                            let addr = self.b.local_addr(slot);
                            self.b.store(addr, cp, StoreKind::I64);
                            let lp = self.b.binop_imm(BinOp::Add, addr, 8);
                            self.b.store(lp, cl, StoreKind::I64);
                            self.b.store_local(out_p_s, addr, StoreKind::I64);
                            if let Some(ls) = out_l_s {
                                self.b.store_local(ls, cl, StoreKind::I64);
                            }
                        } else {
                            let (target_addr, owned_agg) = self.eval_expr_addr_or_spill_owned(expr);
                            if let Some(oa) = owned_agg {
                                scalar_temps_to_free.push(oa);
                            }
                            let slot = self.b.alloc_synthetic_struct(8, 8);
                            let addr = self.b.local_addr(slot);
                            self.b.store(addr, target_addr, StoreKind::I64);
                            self.b.store_local(out_p_s, addr, StoreKind::I64);
                        }
                        if let Some(d_bb) = done_bb {
                            self.b.jmp(d_bb);
                            self.b.switch_to(d_bb);
                        }
                        buf.push(self.b.load_local(out_p_s, LoadKind::I64), false, 8);
                        if let Some(ls) = out_l_s {
                            buf.trailing_char_lens
                                .push(self.b.load_local(ls, LoadKind::I64));
                        }
                        continue;
                    }
                    // Passing an array section, expression, or descriptor/pointer array to a
                    // non-descriptor F77 routine: copy-in to contiguous temp and copy-out on return!
                    let needs_copy_in_out = expr.ty.is_array()
                        && (*force_copy
                            || match &expr.kind {
                                HirExprKind::Local(lid) => {
                                    let loc = &self.proc.locals[lid.0 as usize];
                                    loc.ty.uses_descriptor() || loc.is_pointer
                                }
                                HirExprKind::Global(gid) => {
                                    let g = &self.m.hir.globals[gid.0 as usize];
                                    g.ty.uses_descriptor() || g.is_pointer
                                }
                                HirExprKind::Field {
                                    base,
                                    derived_id,
                                    field_idx,
                                } => {
                                    let f = &self.m.hir.types.get_derived(*derived_id).fields
                                        [*field_idx];
                                    base.ty.is_array()
                                        || !self.is_writable_array_lvalue(base)
                                        || f.ty.uses_descriptor()
                                        || f.is_pointer
                                }
                                HirExprKind::Const(_) => false,
                                _ => true,
                            });
                    if needs_copy_in_out {
                        if let HirExprKind::Local(lid) = &expr.kind
                            && self.is_optional_param_local(*lid)
                        {
                            let tbuf_s = self.b.alloc_synthetic_local();
                            let tdesc_s = self.b.alloc_synthetic_local();
                            let odesc_s = self.b.alloc_synthetic_local();
                            let clen_s = self.b.alloc_synthetic_local();
                            let z = self.b.imm(0);
                            self.b.store_local(tbuf_s, z, StoreKind::I64);
                            self.b.store_local(tdesc_s, z, StoreKind::I64);
                            self.b.store_local(odesc_s, z, StoreKind::I64);
                            self.b.store_local(clen_s, z, StoreKind::I64);
                            let raw = self.eval_local_addr(*lid);
                            let pres_bb = self.b.new_block();
                            let done_bb = self.b.new_block();
                            self.b.branch_nonzero(raw, pres_bb, done_bb);
                            self.b.switch_to(pres_bb);
                            let rank = expr.ty.rank();
                            if let RVal::Array { desc_ptr, .. } = self.eval_expr(expr) {
                                if self.is_allocatable_or_pointer_expr(expr) {
                                    let bp = self.b.load(desc_ptr, LoadKind::I64);
                                    let alloc_bb = self.b.new_block();
                                    self.b.branch_nonzero(bp, alloc_bb, done_bb);
                                    self.b.switch_to(alloc_bb);
                                }
                                let (tdesc, tbuf) =
                                    self.clone_array_to_temp(desc_ptr, rank, expr.ty.base);
                                self.b.store_local(tbuf_s, tbuf, StoreKind::I64);
                                self.b.store_local(tdesc_s, tdesc, StoreKind::I64);
                                self.b.store_local(odesc_s, desc_ptr, StoreKind::I64);
                                if expr.ty.base.is_character() {
                                    let cl = self.load_desc_elem_size(desc_ptr);
                                    self.b.store_local(clen_s, cl, StoreKind::I64);
                                }
                            }
                            self.b.jmp(done_bb);
                            self.b.switch_to(done_bb);
                            let tbuf = self.b.load_local(tbuf_s, LoadKind::I64);
                            let tdesc = self.b.load_local(tdesc_s, LoadKind::I64);
                            let odesc = self.b.load_local(odesc_s, LoadKind::I64);
                            buf.push(tbuf, false, 8);
                            if *is_value || !*may_write {
                                array_temps_to_free.push((tdesc, tbuf, rank, expr.ty.base));
                            } else {
                                copy_outs.push((odesc, tdesc, tbuf, rank, expr.ty.base, true));
                            }
                            if expr.ty.base.is_character() {
                                buf.trailing_char_lens
                                    .push(self.b.load_local(clen_s, LoadKind::I64));
                            }
                            continue;
                        }
                        let RVal::Array {
                            desc_ptr,
                            owned_buf,
                        } = self.eval_expr(expr)
                        else {
                            buf.push(self.b.imm(0), false, 8);
                            if *pass_char_len {
                                buf.trailing_char_lens.push(self.b.imm(0));
                            }
                            continue;
                        };
                        let rank = expr.ty.rank();
                        if self.is_allocatable_or_pointer_expr(expr) {
                            let tbuf_s = self.b.alloc_synthetic_local();
                            let tdesc_s = self.b.alloc_synthetic_local();
                            let clen_s = self.b.alloc_synthetic_local();
                            let z = self.b.imm(0);
                            self.b.store_local(tbuf_s, z, StoreKind::I64);
                            self.b.store_local(tdesc_s, z, StoreKind::I64);
                            self.b.store_local(clen_s, z, StoreKind::I64);
                            let bp = self.b.load(desc_ptr, LoadKind::I64);
                            let alloc_bb = self.b.new_block();
                            let done_bb = self.b.new_block();
                            self.b.branch_nonzero(bp, alloc_bb, done_bb);
                            self.b.switch_to(alloc_bb);
                            let (tdesc, tbuf) =
                                self.clone_array_to_temp(desc_ptr, rank, expr.ty.base);
                            self.b.store_local(tbuf_s, tbuf, StoreKind::I64);
                            self.b.store_local(tdesc_s, tdesc, StoreKind::I64);
                            if expr.ty.base.is_character() {
                                let cl = self.load_desc_elem_size(desc_ptr);
                                self.b.store_local(clen_s, cl, StoreKind::I64);
                            }
                            self.b.jmp(done_bb);
                            self.b.switch_to(done_bb);
                            let tbuf = self.b.load_local(tbuf_s, LoadKind::I64);
                            let tdesc = self.b.load_local(tdesc_s, LoadKind::I64);
                            buf.push(tbuf, false, 8);
                            if let Some(ob) = owned_buf {
                                array_temps_to_free.push((tdesc, tbuf, rank, expr.ty.base));
                                array_temps_to_free.push((desc_ptr, ob, rank, expr.ty.base));
                            } else if !*is_value
                                && *may_write
                                && self.is_writable_array_lvalue(expr)
                            {
                                copy_outs.push((desc_ptr, tdesc, tbuf, rank, expr.ty.base, true));
                            } else {
                                array_temps_to_free.push((tdesc, tbuf, rank, expr.ty.base));
                            }
                            if expr.ty.base.is_character() {
                                buf.trailing_char_lens
                                    .push(self.b.load_local(clen_s, LoadKind::I64));
                            }
                            continue;
                        }
                        let (tdesc, tbuf) = self.clone_array_to_temp(desc_ptr, rank, expr.ty.base);
                        buf.push(tbuf, false, 8);
                        if let Some(ob) = owned_buf {
                            array_temps_to_free.push((tdesc, tbuf, rank, expr.ty.base));
                            array_temps_to_free.push((desc_ptr, ob, rank, expr.ty.base));
                        } else if !*is_value && *may_write && self.is_writable_array_lvalue(expr) {
                            copy_outs.push((desc_ptr, tdesc, tbuf, rank, expr.ty.base, false));
                        } else {
                            array_temps_to_free.push((tdesc, tbuf, rank, expr.ty.base));
                        }
                        if expr.ty.base.is_character() {
                            buf.trailing_char_lens
                                .push(self.load_desc_elem_size(desc_ptr));
                        }
                        continue;
                    }
                    // Character argument: push char buffer ptr AND record hidden trailing length!
                    if expr.ty.base.is_character() {
                        if expr.ty.is_array() {
                            let RVal::Array {
                                desc_ptr,
                                owned_buf,
                            } = self.eval_expr(expr)
                            else {
                                buf.push(self.b.imm(0), false, 8);
                                buf.trailing_char_lens.push(self.b.imm(1));
                                continue;
                            };
                            let opt_local = matches!(
                                &expr.kind,
                                HirExprKind::Local(lid) if self.is_optional_param_local(*lid)
                            );
                            let bp = if opt_local {
                                self.load_i64_if_nonnull(desc_ptr, 0)
                            } else {
                                self.b.load(desc_ptr, LoadKind::I64)
                            };
                            buf.push(bp, false, 8);
                            let cl = if opt_local {
                                self.load_i64_if_nonnull(desc_ptr, DESC_OFF_ELEM_SIZE)
                            } else {
                                self.load_desc_elem_size(desc_ptr)
                            };
                            buf.trailing_char_lens.push(cl);
                            if let Some(ob) = owned_buf {
                                temps_to_free.push(ob);
                            }
                        } else {
                            let RVal::Char { ptr, len } = self.eval_expr(expr) else {
                                buf.push(self.b.imm(0), false, 8);
                                buf.trailing_char_lens.push(self.b.imm(0));
                                continue;
                            };
                            if *force_copy {
                                let cl_c = self.clamp_min_i64(len, 0);
                                let asz = self.clamp_min_i64(cl_c, 1);
                                let cbuf =
                                    self.b.intrinsic(Intrinsic::Alloca as i64, alloc::vec![asz]);
                                self.emit_guarded_memcpy(cbuf, ptr, cl_c);
                                buf.push(cbuf, false, 8);
                                buf.trailing_char_lens.push(cl_c);
                            } else {
                                buf.push(ptr, false, 8);
                                buf.trailing_char_lens.push(len);
                            }
                        }
                        continue;
                    }
                    // Normal Fortran pass-by-reference pointer argument.
                    if *force_copy && expr.ty.is_scalar() {
                        let rv = self.eval_expr(expr);
                        match rv {
                            RVal::Aggregate {
                                ptr,
                                derived_id,
                                owned: true,
                            } => {
                                if self.m.hir.types.derived_has_allocatable(derived_id) {
                                    scalar_temps_to_free.push((ptr, derived_id));
                                }
                                buf.push(ptr, false, 8);
                            }
                            _ => {
                                let sz = self.m.hir.types.base_size_of(expr.ty.base).max(8) as i64;
                                let al = self.m.hir.types.base_align_of(expr.ty.base).max(8) as i64;
                                let slot = self.b.alloc_synthetic_struct(sz, al);
                                let addr = self.b.local_addr(slot);
                                if let BaseType::Derived(did) = expr.ty.base
                                    && self.m.hir.types.derived_has_allocatable(did)
                                {
                                    self.b.mzero(addr, sz, al as u32);
                                    scalar_temps_to_free.push((addr, did));
                                }
                                self.store_rval_to_ptr(addr, &rv, expr.ty.base, None);
                                buf.push(addr, false, 8);
                            }
                        }
                    } else {
                        let (ptr, owned_agg) = self.eval_expr_addr_or_spill_owned(expr);
                        if let Some(oa) = owned_agg {
                            scalar_temps_to_free.push(oa);
                        }
                        buf.push(ptr, false, 8);
                    }
                }
            }
        }

        let static_link = match callee {
            HirCallee::Proc(pid) => self.resolve_static_link(*pid),
            _ => None,
        };
        let res = self.dispatch_callee_call(callee, &ret_abi, ret_slot, buf, static_link);

        // Restore saved static links for re-entrant internal procedure callbacks.
        for (sl_off, save_s) in saved_sl.into_iter().rev() {
            let prev = self.b.load_local(save_s, LoadKind::I64);
            let sl_g = self.b.imm_data(sl_off);
            self.b.store(sl_g, prev, StoreKind::I64);
        }

        // Copy-out modified elements back into non-contiguous array sections.
        for (orig_desc, temp_desc, temp_buf, rank, base, guard_nonnull) in copy_outs {
            let skip_bb = if guard_nonnull {
                let do_bb = self.b.new_block();
                let sk_bb = self.b.new_block();
                self.b.branch_nonzero(temp_buf, do_bb, sk_bb);
                self.b.switch_to(do_bb);
                Some(sk_bb)
            } else {
                None
            };
            let esz = self.load_desc_elem_size(orig_desc);
            self.emit_array_zip2(orig_desc, temp_desc, rank, |this, op, tp| {
                let rv = this.load_rval_from_ptr(tp, base, Some(esz));
                this.store_rval_to_ptr(op, &rv, base, Some(esz));
            });
            self.emit_free_array_temp_raw(temp_desc, temp_buf, rank, base);
            if let Some(sk_bb) = skip_bb {
                self.b.jmp(sk_bb);
                self.b.switch_to(sk_bb);
            }
        }
        for (p, did) in scalar_temps_to_free {
            self.emit_dealloc_derived_if_nonnull(p, did);
        }
        for (d, ob, rank, base) in array_temps_to_free {
            self.emit_free_array_temp_raw(d, ob, rank, base);
        }
        for ob in temps_to_free {
            self.emit_free(ob);
        }

        self.unpack_call_return(
            res,
            &ret_abi,
            ret_ty,
            ret_slot,
            ret_char_len,
            ret_is_pointer,
            ret_is_allocatable,
            deref_scalar_ptr,
        )
    }

    pub(crate) fn eval_descriptor_actual_char_len(
        &mut self,
        expr: &HirExpr,
        desc_ptr: Option<ValueId>,
        slot_ptr: Option<ValueId>,
    ) -> ValueId {
        if let BaseType::Character(CharLen::Const(n)) = expr.ty.base {
            return self.b.imm(n as i64);
        }
        if matches!(expr.ty.base, BaseType::Character(CharLen::Deferred)) {
            if let Some(dp) = desc_ptr {
                return self.load_i64_if_nonnull(dp, DESC_OFF_ELEM_SIZE);
            }
            let sp = slot_ptr.unwrap_or_else(|| self.eval_slot_addr(expr));
            return self.load_i64_if_nonnull(sp, 8);
        }
        if let HirExprKind::Local(lid) = &expr.kind {
            return self.eval_local_char_len(*lid);
        }
        if let Some(dp) = desc_ptr {
            return self.load_i64_if_nonnull(dp, DESC_OFF_ELEM_SIZE);
        }
        self.b.imm(self.elem_size_bytes(expr.ty.base))
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn emit_defined_assign_call_raw(
        &mut self,
        callee: &HirCallee,
        lhs_ptr: ValueId,
        lhs_char_len: Option<ValueId>,
        rhs_ptr: ValueId,
        rhs_base: BaseType,
        rhs_pass_by_value: bool,
        rhs_is_value: bool,
        rhs_is_scalar: bool,
        rhs_char_len: Option<ValueId>,
    ) {
        let mut buf = CallArgBuf::new();
        buf.push(lhs_ptr, false, 8);
        if let Some(lcl) = lhs_char_len {
            buf.trailing_char_lens.push(lcl);
        }
        let mut temp_agg_to_free: Option<(ValueId, DerivedId)> = None;
        if rhs_pass_by_value && rhs_is_scalar && rhs_base.is_direct_abi_scalar() {
            let (lk, _, is_fp, is_f32, bytes) = load_store_for_scalar(rhs_base);
            let v = self.b.load(rhs_ptr, lk);
            let v = if is_f32 { self.b.mark_f32(v) } else { v };
            buf.push(v, is_fp, bytes);
        } else if rhs_is_value && rhs_is_scalar {
            if rhs_base.is_character() {
                let rcl =
                    rhs_char_len.unwrap_or_else(|| self.b.imm(self.elem_size_bytes(rhs_base)));
                let cl_c = self.clamp_min_i64(rcl, 0);
                let out_p_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(out_p_s, z, StoreKind::I64);
                let cp_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(rhs_ptr, cp_bb, done_bb);
                self.b.switch_to(cp_bb);
                let asz = self.clamp_min_i64(cl_c, 1);
                let cbuf = self.b.intrinsic(Intrinsic::Alloca as i64, alloc::vec![asz]);
                self.emit_guarded_memcpy(cbuf, rhs_ptr, cl_c);
                self.b.store_local(out_p_s, cbuf, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
                buf.push(self.b.load_local(out_p_s, LoadKind::I64), false, 8);
                if rhs_char_len.is_some() {
                    buf.trailing_char_lens.push(cl_c);
                }
            } else {
                let sz = self.m.hir.types.base_size_of(rhs_base).max(1) as i64;
                let al = self.m.hir.types.base_align_of(rhs_base).max(1) as i64;
                let slot = self.b.alloc_synthetic_struct(sz, al);
                let addr = self.b.local_addr(slot);
                let out_p_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(out_p_s, z, StoreKind::I64);
                let cp_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(rhs_ptr, cp_bb, done_bb);
                self.b.switch_to(cp_bb);
                if matches!(
                    rhs_base,
                    BaseType::Derived(did) if self.m.hir.types.derived_has_allocatable(did)
                ) {
                    self.b.mzero(addr, sz, al as u32);
                }
                let rv = self.load_rval_from_ptr(rhs_ptr, rhs_base, None);
                self.store_rval_to_ptr(addr, &rv, rhs_base, None);
                self.b.store_local(out_p_s, addr, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
                let out_p = self.b.load_local(out_p_s, LoadKind::I64);
                if let BaseType::Derived(did) = rhs_base
                    && self.m.hir.types.derived_has_allocatable(did)
                {
                    temp_agg_to_free = Some((out_p, did));
                }
                buf.push(out_p, false, 8);
            }
        } else {
            buf.push(rhs_ptr, false, 8);
            if let Some(rcl) = rhs_char_len {
                buf.trailing_char_lens.push(rcl);
            }
        }
        let static_link = match callee {
            HirCallee::Proc(pid) => self.resolve_static_link(*pid),
            _ => None,
        };
        let _ = self.dispatch_callee_call(callee, &RetAbi::Void, None, buf, static_link);
        if let Some((p, did)) = temp_agg_to_free {
            self.emit_dealloc_derived_if_nonnull(p, did);
        }
    }

    pub(crate) fn has_allocatable_or_pointer_slot(&self, expr: &HirExpr) -> bool {
        match &expr.kind {
            HirExprKind::Local(lid) => {
                let loc = &self.proc.locals[lid.0 as usize];
                loc.is_pointer || loc.is_allocatable
            }
            HirExprKind::Global(gid) => {
                let g = &self.m.hir.globals[gid.0 as usize];
                g.is_pointer || g.is_allocatable
            }
            HirExprKind::Field {
                derived_id,
                field_idx,
                ..
            } => {
                let f = &self.m.hir.types.get_derived(*derived_id).fields[*field_idx];
                f.is_pointer || f.is_allocatable
            }
            _ => false,
        }
    }

    pub(crate) fn is_allocatable_or_pointer_expr(&self, expr: &HirExpr) -> bool {
        self.has_allocatable_or_pointer_slot(expr)
            || matches!(
                expr.kind,
                HirExprKind::Call {
                    is_elemental: false,
                    ret_is_pointer: true,
                    ..
                } | HirExprKind::Call {
                    is_elemental: false,
                    ret_is_allocatable: true,
                    ..
                }
            )
    }

    pub(super) fn is_writable_array_lvalue(&self, expr: &HirExpr) -> bool {
        match &expr.kind {
            HirExprKind::Local(_)
            | HirExprKind::Global(_)
            | HirExprKind::Call {
                is_elemental: false,
                ret_is_pointer: true,
                ..
            } => true,
            HirExprKind::Field {
                base,
                derived_id,
                field_idx,
            } => {
                self.m.hir.types.get_derived(*derived_id).fields[*field_idx].is_pointer
                    || self.is_writable_array_lvalue(base)
            }
            HirExprKind::ArrayIndex { base, .. } | HirExprKind::Substring { base, .. } => {
                self.is_writable_array_lvalue(base)
            }
            HirExprKind::ArraySection { base, subscripts } => {
                subscripts
                    .iter()
                    .all(|s| !matches!(s, HirSubscript::Vector(_)))
                    && self.is_writable_array_lvalue(base)
            }
            _ => false,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn unpack_call_return(
        &mut self,
        res: ValueId,
        ret_abi: &RetAbi,
        ret_ty: &FType,
        ret_slot: Option<i64>,
        ret_char_len: Option<ValueId>,
        ret_is_pointer: bool,
        ret_is_allocatable: bool,
        deref_scalar_ptr: bool,
    ) -> RVal {
        match ret_abi {
            RetAbi::Void => RVal::Scalar(self.b.imm(0)),
            RetAbi::AltReturnI32 => RVal::Scalar(self.b.extend(res, LoadKind::I32)),
            RetAbi::Scalar(bt) => {
                if ret_is_pointer
                    && ret_ty.is_scalar()
                    && ret_ty.base != BaseType::Procedure
                    && !matches!(
                        ret_ty.base,
                        BaseType::Character(CharLen::Deferred | CharLen::Dynamic)
                    )
                {
                    return if deref_scalar_ptr {
                        self.load_rval_from_ptr(res, ret_ty.base, None)
                    } else {
                        RVal::Scalar(res)
                    };
                }
                if ret_is_allocatable
                    && ret_ty.is_scalar()
                    && ret_ty.base != BaseType::Procedure
                    && !matches!(
                        ret_ty.base,
                        BaseType::Character(CharLen::Deferred | CharLen::Dynamic)
                    )
                {
                    if let BaseType::Character(cl) = ret_ty.base {
                        let clen = match cl {
                            CharLen::Const(n) => self.b.imm(n as i64),
                            _ => self.b.imm(0),
                        };
                        let out_p_s = self.b.alloc_synthetic_local();
                        let z = self.b.imm(0);
                        self.b.store_local(out_p_s, z, StoreKind::I64);
                        let cp_bb = self.b.new_block();
                        let done_bb = self.b.new_block();
                        self.b.branch_nonzero(res, cp_bb, done_bb);
                        self.b.switch_to(cp_bb);
                        let cl_c = self.clamp_min_i64(clen, 0);
                        let alloc_sz = self.clamp_min_i64(cl_c, 1);
                        let stack_buf = self
                            .b
                            .intrinsic(Intrinsic::Alloca as i64, alloc::vec![alloc_sz]);
                        self.emit_guarded_memcpy(stack_buf, res, cl_c);
                        self.emit_free(res);
                        self.b.store_local(out_p_s, stack_buf, StoreKind::I64);
                        self.b.jmp(done_bb);
                        self.b.switch_to(done_bb);
                        return RVal::Char {
                            ptr: self.b.load_local(out_p_s, LoadKind::I64),
                            len: clen,
                        };
                    }
                    let sz = self.m.hir.types.base_size_of(ret_ty.base).max(8) as i64;
                    let al = self.m.hir.types.base_align_of(ret_ty.base).max(8) as i64;
                    let slot = self.b.alloc_synthetic_struct(sz, al);
                    let tmp = self.b.local_addr(slot);
                    let out_p_s = self.b.alloc_synthetic_local();
                    let z = self.b.imm(0);
                    self.b.store_local(out_p_s, z, StoreKind::I64);
                    if deref_scalar_ptr && !matches!(ret_ty.base, BaseType::Derived(_)) {
                        self.b.mzero(tmp, sz, al as u32);
                    }
                    let cp_bb = self.b.new_block();
                    let done_bb = self.b.new_block();
                    self.b.branch_nonzero(res, cp_bb, done_bb);
                    self.b.switch_to(cp_bb);
                    let copy_sz = self.m.hir.types.base_size_of(ret_ty.base).max(1) as i64;
                    let copy_al = self.m.hir.types.base_align_of(ret_ty.base).max(1) as u32;
                    self.b.mcpy(tmp, res, copy_sz, copy_al);
                    self.emit_free(res);
                    self.b.store_local(out_p_s, tmp, StoreKind::I64);
                    self.b.jmp(done_bb);
                    self.b.switch_to(done_bb);
                    if let BaseType::Derived(did) = ret_ty.base {
                        return RVal::Aggregate {
                            ptr: self.b.load_local(out_p_s, LoadKind::I64),
                            derived_id: did,
                            owned: true,
                        };
                    }
                    return if deref_scalar_ptr {
                        self.load_rval_from_ptr(tmp, ret_ty.base, None)
                    } else {
                        RVal::Scalar(self.b.load_local(out_p_s, LoadKind::I64))
                    };
                }
                let v = match bt {
                    BaseType::Real(4) => self.b.mark_f32(res),
                    BaseType::Integer(1) | BaseType::Logical(1) => self.b.extend(res, LoadKind::I8),
                    BaseType::Integer(2) | BaseType::Logical(2) => {
                        self.b.extend(res, LoadKind::I16)
                    }
                    BaseType::Integer(4) | BaseType::Logical(4) => {
                        self.b.extend(res, LoadKind::I32)
                    }
                    _ => res,
                };
                RVal::Scalar(v)
            }
            RetAbi::ComplexRegs { kind, .. } | RetAbi::ComplexOutPtr { kind } => {
                let addr = self.b.local_addr(ret_slot.expect("complex ret slot"));
                self.load_rval_from_ptr(addr, BaseType::Complex(*kind), None)
            }
            RetAbi::CharHidden => {
                let buf = self
                    .b
                    .load_local(ret_slot.expect("char ret slot"), LoadKind::I64);
                let len = ret_char_len.unwrap_or_else(|| self.b.imm(1));
                RVal::Char { ptr: buf, len }
            }
            RetAbi::HiddenPtr => {
                let addr = self.b.local_addr(ret_slot.expect("hidden ret slot"));
                if ret_ty.is_array() {
                    if ret_uses_descriptor(ret_ty) {
                        if !ret_is_pointer {
                            let one = self.b.imm(1);
                            for d in 0..ret_ty.rank() {
                                self.desc_store_i64(addr, desc_dim_lower_off(d), one);
                            }
                        }
                        let own = (!ret_is_pointer).then(|| self.b.load(addr, LoadKind::I64));
                        RVal::Array {
                            desc_ptr: addr,
                            owned_buf: own,
                        }
                    } else {
                        let esz = self.b.imm(self.elem_size_bytes(ret_ty.base));
                        let one = self.b.imm(1);
                        let dims: Vec<(ValueId, ValueId)> = ret_ty
                            .array
                            .as_ref()
                            .map(|a| {
                                a.dims
                                    .iter()
                                    .map(|sd| (one, self.b.imm(sd.const_extent().unwrap_or(0))))
                                    .collect()
                            })
                            .unwrap_or_default();
                        let dptr = self.alloc_contiguous_desc(addr, esz, &dims);
                        if !ret_is_pointer
                            && let BaseType::Derived(did) = ret_ty.base
                            && self.m.hir.types.derived_has_allocatable(did)
                        {
                            let rank = ret_ty.rank();
                            let (tdesc, tbuf) = self.clone_array_to_temp(dptr, rank, ret_ty.base);
                            self.emit_array_foreach(dptr, rank, |this, ep| {
                                this.emit_dealloc_derived_components(ep, did, 0);
                            });
                            return RVal::Array {
                                desc_ptr: tdesc,
                                owned_buf: Some(tbuf),
                            };
                        }
                        RVal::Array {
                            desc_ptr: dptr,
                            owned_buf: None,
                        }
                    }
                } else if matches!(
                    ret_ty.base,
                    BaseType::Character(CharLen::Deferred | CharLen::Dynamic)
                ) {
                    let p = self.b.load(addr, LoadKind::I64);
                    let lp = self.b.binop_imm(BinOp::Add, addr, 8);
                    let l = self.b.load(lp, LoadKind::I64);
                    if ret_is_pointer {
                        RVal::Char { ptr: p, len: l }
                    } else {
                        let out_p_s = self.b.alloc_synthetic_local();
                        let out_l_s = self.b.alloc_synthetic_local();
                        let z = self.b.imm(0);
                        self.b.store_local(out_p_s, z, StoreKind::I64);
                        self.b.store_local(out_l_s, z, StoreKind::I64);
                        let cp_bb = self.b.new_block();
                        let done_bb = self.b.new_block();
                        self.b.branch_nonzero(p, cp_bb, done_bb);
                        self.b.switch_to(cp_bb);
                        let cl = self.clamp_min_i64(l, 0);
                        let alloc_sz = self.clamp_min_i64(cl, 1);
                        let stack_buf = self
                            .b
                            .intrinsic(Intrinsic::Alloca as i64, alloc::vec![alloc_sz]);
                        self.emit_guarded_memcpy(stack_buf, p, cl);
                        self.emit_free(p);
                        self.b.store_local(out_p_s, stack_buf, StoreKind::I64);
                        self.b.store_local(out_l_s, cl, StoreKind::I64);
                        self.b.jmp(done_bb);
                        self.b.switch_to(done_bb);
                        RVal::Char {
                            ptr: self.b.load_local(out_p_s, LoadKind::I64),
                            len: self.b.load_local(out_l_s, LoadKind::I64),
                        }
                    }
                } else if let BaseType::Derived(did) = ret_ty.base {
                    RVal::Aggregate {
                        ptr: addr,
                        derived_id: did,
                        owned: !ret_is_pointer,
                    }
                } else {
                    self.load_rval_from_ptr(addr, ret_ty.base, None)
                }
            }
        }
    }

    pub(super) fn opt_value_cast_inner<'e>(
        &self,
        expr: &'e HirExpr,
        formal_is_opt_non_ap: bool,
        is_value: bool,
        force_copy: bool,
    ) -> Option<(&'e HirExpr, BaseType)> {
        if !formal_is_opt_non_ap || !is_value || force_copy {
            return None;
        }
        let HirExprKind::Cast {
            expr: inner,
            target_base,
        } = &expr.kind
        else {
            return None;
        };
        let is_opt = matches!(
            &inner.kind,
            HirExprKind::Local(lid) if self.is_optional_param_local(*lid)
        );
        if is_opt || is_null_intrinsic_expr(inner) || self.is_allocatable_or_pointer_expr(inner) {
            Some((inner.as_ref(), *target_base))
        } else {
            None
        }
    }

    pub(super) fn eval_opt_value_cast_scalar(
        &mut self,
        inner: &HirExpr,
        target_base: BaseType,
    ) -> ValueId {
        let (raw_p, owned_agg) = self.eval_expr_addr_or_spill_owned(inner);
        let sz = self.m.hir.types.base_size_of(target_base).max(8) as i64;
        let al = self.m.hir.types.base_align_of(target_base).max(8) as i64;
        let spill = self.b.alloc_synthetic_struct(sz, al);
        let spill_addr = self.b.local_addr(spill);
        let out_p_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(out_p_s, z, StoreKind::I64);
        let pres_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(raw_p, pres_bb, done_bb);
        self.b.switch_to(pres_bb);
        let rv = self.load_rval_from_ptr(raw_p, inner.ty.base, None);
        let cv = self.coerce_rval_base(rv, inner.ty.base, target_base);
        self.store_rval_to_ptr(spill_addr, &cv, target_base, None);
        self.b.store_local(out_p_s, spill_addr, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        if let Some((agg_ptr, did)) = owned_agg {
            self.emit_dealloc_derived_components(agg_ptr, did, 0);
        }
        self.b.load_local(out_p_s, LoadKind::I64)
    }

    pub(super) fn eval_opt_value_cast_array(
        &mut self,
        inner: &HirExpr,
        target_base: BaseType,
    ) -> (ValueId, ValueId) {
        let tdesc_s = self.b.alloc_synthetic_local();
        let tbuf_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(tdesc_s, z, StoreKind::I64);
        self.b.store_local(tbuf_s, z, StoreKind::I64);
        let opt_lid = match &inner.kind {
            HirExprKind::Local(lid) if self.is_optional_param_local(*lid) => Some(*lid),
            _ => None,
        };
        let is_ap = self.is_allocatable_or_pointer_expr(inner);
        let done_bb = self.b.new_block();
        if let Some(lid) = opt_lid {
            let raw = self.eval_local_addr(lid);
            let pres_bb = self.b.new_block();
            self.b.branch_nonzero(raw, pres_bb, done_bb);
            self.b.switch_to(pres_bb);
        }
        if let RVal::Array {
            desc_ptr,
            owned_buf,
        } = self.eval_expr(inner)
        {
            let rank = inner.ty.rank();
            let copy_done_bb = if is_ap {
                let bp = self.b.load(desc_ptr, LoadKind::I64);
                let alloc_bb = self.b.new_block();
                let after_alloc_bb = self.b.new_block();
                self.b.branch_nonzero(bp, alloc_bb, after_alloc_bb);
                self.b.switch_to(alloc_bb);
                Some(after_alloc_bb)
            } else {
                None
            };
            let (tdesc, tbuf) = self.alloc_temp_array_like(desc_ptr, rank, target_base, false);
            let src_base = inner.ty.base;
            self.emit_array_zip2(tdesc, desc_ptr, rank, |this, dp, sp| {
                let rv = this.load_rval_from_ptr(sp, src_base, None);
                let cv = this.coerce_rval_base(rv, src_base, target_base);
                this.store_rval_to_ptr(dp, &cv, target_base, None);
            });
            self.b.store_local(tdesc_s, tdesc, StoreKind::I64);
            self.b.store_local(tbuf_s, tbuf, StoreKind::I64);
            if let Some(after_alloc_bb) = copy_done_bb {
                self.b.jmp(after_alloc_bb);
                self.b.switch_to(after_alloc_bb);
            }
            if let Some(ob) = owned_buf {
                self.emit_free_array_temp(desc_ptr, ob, &inner.ty);
            }
        }
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        (
            self.b.load_local(tdesc_s, LoadKind::I64),
            self.b.load_local(tbuf_s, LoadKind::I64),
        )
    }
}

struct CallArgBuf {
    args: Vec<ValueId>,
    fp_mask: FpMask,
    widths: ArgWidths,
    low_word_mask: u64,
    trailing_char_lens: Vec<ValueId>,
}

impl CallArgBuf {
    fn new() -> Self {
        Self {
            args: Vec::new(),
            fp_mask: FpMask::EMPTY,
            widths: ArgWidths::default(),
            low_word_mask: 0,
            trailing_char_lens: Vec::new(),
        }
    }

    fn push(&mut self, val: ValueId, is_fp: bool, bytes: u32) {
        let idx = self.args.len();
        if is_fp {
            self.fp_mask.set(idx);
        }
        self.widths.set(idx, bytes);
        if !is_fp && bytes <= 4 && idx < 64 {
            self.low_word_mask |= 1u64 << idx;
        }
        self.args.push(val);
    }

    fn push_absent(
        &mut self,
        fg: &mut FuncIrGen<'_, '_>,
        is_char: bool,
        pass_by_value: bool,
        base: BaseType,
    ) {
        if pass_by_value && base.is_real() {
            let zv = if base.kind_value() <= 4 {
                fg.f32_const(0.0)
            } else {
                fg.f64_const(0.0)
            };
            self.push(zv, true, base.kind_value() as u32);
        } else if pass_by_value {
            let (_, _, is_fp, _, bytes) = load_store_for_scalar(base);
            self.push(fg.b.imm(0), is_fp, bytes);
        } else {
            self.push(fg.b.imm(0), false, 8);
            if is_char {
                self.trailing_char_lens.push(fg.b.imm(0));
            }
        }
    }
}
