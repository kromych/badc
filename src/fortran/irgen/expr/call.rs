//! Fortran procedure call marshaling, elemental calls, static links, and return unpacking.

use alloc::vec::Vec;

use crate::Target;
use crate::badc_codegen::aggregate::AggArg;
use crate::badc_codegen::ir::{ArgWidths, BinOp, FpMask, LoadKind, StoreKind, ValueId};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::ssa::build::SsaBuilder;
use crate::badc_codegen::target::CallConv;

use crate::fortran::ast::SubprogramKind;
use crate::fortran::hir::*;
use crate::fortran::types::*;

use super::super::stmt::FuncIrGen;
use super::super::{
    RetAbi, agg_arg_width, classify_ret_abi, load_store_for_scalar_on, ret_tag_for_abi,
    ret_uses_descriptor,
};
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
                false,
            );
        }
        let is_void = res_ty.base == BaseType::Void;
        let mut st = ElemCallState {
            shape_desc: None,
            opt_shape_desc_slot: None,
            shape_rank: res_ty.rank(),
            to_free: Vec::new(),
            to_free_arrays: Vec::new(),
            to_free_scalars: Vec::new(),
            vec_writebacks: Vec::new(),
        };
        let mut raw_evals: Vec<RawElemEval> = Vec::with_capacity(args.len());
        for a in args {
            let raw = self.eval_elemental_raw_arg(a, is_void, mask, &mut st);
            raw_evals.push(raw);
        }
        let rank = st.shape_rank.max(res_ty.rank()).max(1);
        let sdesc = self.resolve_opt_shape_desc(
            st.shape_desc,
            st.opt_shape_desc_slot,
            mask.map(|(md, _)| md),
            rank,
        );
        let rbase = res_ty.base;
        let ret_is_pointer = call_ret_is_pointer
            || match callee {
                HirCallee::Proc(pid) => self.m.hir.procs[pid.0 as usize].ret_is_pointer,
                HirCallee::Extern(eid) => self.m.hir.extern_procs[eid.0 as usize].ret_is_pointer,
                _ => false,
            };
        let (base_out, elem_out, extents) = self.alloc_elemental_out(sdesc, rank, rbase, is_void);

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
        for (a, raw) in args.iter().zip(raw_evals) {
            let spec = self.elemental_arg_spec(a, raw, rank, is_void, any_array_written, &mut st);
            arg_specs.push(spec);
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

        let ctx = ElemLoopCtx {
            callee,
            out: &elem_out,
            base_out,
            out_stream,
            mask_stream,
            arg_specs: &arg_specs,
            arg_streams: &arg_streams,
            rbase,
            ret_is_pointer,
            static_link,
        };
        self.emit_nd_strided_loop(&extents, &loop_bases, &loop_strides, |this, ptrs| {
            this.emit_elemental_element_call(&ctx, ptrs);
        });

        for (sec, tmp_desc, elem_base) in st.vec_writebacks {
            self.emit_scatter_desc_to_vector_section(sec, tmp_desc, elem_base, elem_base, mask);
        }

        for (p, did) in st.to_free_scalars {
            self.emit_dealloc_derived_if_nonnull(p, did);
        }
        for (d, ob, ty) in st.to_free_arrays {
            self.emit_free_array_temp(d, ob, &ty);
        }
        for ob in st.to_free {
            self.emit_free(ob);
        }
        self.finish_elemental_result(elem_out, &extents)
    }

    /// Evaluate one actual argument of an elemental call ahead of the element loop.
    fn eval_elemental_raw_arg(
        &mut self,
        a: &HirCallArg,
        is_void: bool,
        mask: Option<(ValueId, LoadKind)>,
        st: &mut ElemCallState,
    ) -> RawElemEval {
        let HirCallArg::Expr {
            expr,
            pass_by_value,
            is_value,
            formal_is_opt_non_ap,
            may_write,
            force_copy,
            ..
        } = a
        else {
            return RawElemEval::Absent;
        };
        if let Some((inner, target_base)) =
            self.opt_value_cast_inner(expr, *formal_is_opt_non_ap, *is_value, *force_copy)
        {
            if is_null_intrinsic_expr(inner) {
                return RawElemEval::Absent;
            }
            if expr.ty.is_array() {
                if st.shape_rank == 0 {
                    st.shape_rank = expr.ty.rank();
                }
                let (tdesc, tbuf) = self.eval_opt_value_cast_array(inner, target_base);
                let desc_slot = self.b.alloc_synthetic_local();
                self.b.store_local(desc_slot, tdesc, StoreKind::I64);
                st.to_free_arrays.push((tdesc, tbuf, expr.ty.clone()));
                if st.shape_desc.is_none() {
                    let dp = self.b.load_local(desc_slot, LoadKind::I64);
                    self.record_opt_shape_desc(&mut st.opt_shape_desc_slot, dp);
                }
                return RawElemEval::OptArray {
                    desc_slot,
                    base: expr.ty.base,
                    pass_by_value: *pass_by_value,
                };
            }
            let ptr = self.eval_opt_value_cast_scalar(inner, target_base);
            return RawElemEval::OptScalar {
                ptr,
                base: expr.ty.base,
                char_len: None,
            };
        }
        if is_null_intrinsic_expr(expr) {
            return RawElemEval::Absent;
        }
        let opt_lid = match &expr.kind {
            HirExprKind::Local(lid) if self.is_optional_param_local(*lid) => Some(*lid),
            _ => None,
        };
        let is_ap = self.is_allocatable_or_pointer_expr(expr);
        if !*force_copy && (opt_lid.is_some() || is_ap) && (expr.ty.is_array() || !*pass_by_value) {
            return self.eval_elemental_opt_arg(expr, opt_lid, is_ap, *pass_by_value, st);
        }
        let rv = if is_void
            && *may_write
            && expr.ty.is_array()
            && let Some(vm) = self.find_vector_subscript(expr)
            && let Some(sec) = self.prepare_vector_section(&vm, true)
        {
            let (ddesc, dbuf) = self.gather_vector_section_to_temp(&sec, expr.ty.base);
            st.vec_writebacks.push((sec, ddesc, expr.ty.base));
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
            self.force_copy_elemental_rval(rv, expr)
        } else {
            rv
        };
        if let RVal::Array {
            desc_ptr,
            owned_buf,
        } = &rv
        {
            if st.shape_desc.is_none() {
                st.shape_desc = Some(*desc_ptr);
                if st.shape_rank == 0 {
                    st.shape_rank = expr.ty.rank();
                }
            }
            if let Some(ob) = *owned_buf {
                st.to_free_arrays.push((*desc_ptr, ob, expr.ty.clone()));
            }
        }
        RawElemEval::Val {
            rv,
            base: expr.ty.base,
            is_array: expr.ty.is_array(),
            pass_by_value: *pass_by_value,
        }
    }

    /// Evaluate an `OPTIONAL` dummy or an allocatable/pointer actual of an elemental call.
    /// An absent or unallocated array leaves a null descriptor in its slot.
    fn eval_elemental_opt_arg(
        &mut self,
        expr: &HirExpr,
        opt_lid: Option<LocalId>,
        is_ap: bool,
        pass_by_value: bool,
        st: &mut ElemCallState,
    ) -> RawElemEval {
        if expr.ty.is_array() {
            if st.shape_rank == 0 {
                st.shape_rank = expr.ty.rank();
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
                    st.to_free_arrays.push((desc_ptr, ob, expr.ty.clone()));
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
            if st.shape_desc.is_none() {
                let dp = self.b.load_local(desc_slot, LoadKind::I64);
                self.record_opt_shape_desc(&mut st.opt_shape_desc_slot, dp);
            }
            return RawElemEval::OptArray {
                desc_slot,
                base: expr.ty.base,
                pass_by_value,
            };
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
                st.to_free_scalars.push(oa);
            }
            (p, None)
        };
        RawElemEval::OptScalar {
            ptr,
            base: expr.ty.base,
            char_len,
        }
    }

    /// Copy a borrowed actual of a `force_copy` elemental argument into a temporary.
    fn force_copy_elemental_rval(&mut self, rv: RVal, expr: &HirExpr) -> RVal {
        match rv {
            RVal::Array {
                desc_ptr,
                owned_buf: None,
            } => {
                let (tdesc, tbuf) =
                    self.clone_array_to_temp(desc_ptr, expr.ty.rank(), expr.ty.base);
                RVal::Array {
                    desc_ptr: tdesc,
                    owned_buf: Some(tbuf),
                }
            }
            RVal::Char { ptr, len } => {
                let cl_c = self.clamp_min_i64(len, 0);
                let asz = self.clamp_min_i64(cl_c, 1);
                let cbuf = self.b.intrinsic(Intrinsic::Alloca as i64, alloc::vec![asz]);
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
    }

    /// Element access of one elemental argument. When a written array argument may overlap,
    /// read-only operands are snapshotted first.
    fn elemental_arg_spec(
        &mut self,
        a: &HirCallArg,
        raw: RawElemEval,
        rank: usize,
        is_void: bool,
        any_array_written: bool,
        st: &mut ElemCallState,
    ) -> ElemArgSpec {
        match (a, raw) {
            (
                HirCallArg::Absent {
                    is_char,
                    pass_by_value,
                    base,
                },
                _,
            ) => ElemArgSpec::Absent {
                is_char: *is_char,
                pass_by_value: *pass_by_value,
                base: *base,
            },
            (
                HirCallArg::Expr {
                    expr,
                    pass_char_len,
                    pass_by_value,
                    ..
                },
                RawElemEval::Absent,
            ) => ElemArgSpec::Absent {
                is_char: *pass_char_len,
                pass_by_value: *pass_by_value,
                base: expr.ty.base,
            },
            (
                HirCallArg::Expr { may_write, .. },
                RawElemEval::OptScalar {
                    ptr,
                    base,
                    char_len,
                },
            ) => {
                let eff_ptr = if any_array_written && !*may_write {
                    self.snapshot_elemental_opt_scalar(ptr, base, char_len, st)
                } else {
                    ptr
                };
                ElemArgSpec::Scalar {
                    ptr_or_val: eff_ptr,
                    base,
                    pass_by_value: false,
                    char_len,
                }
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
                let snap = any_array_written && !*may_write;
                let (bp, sts, cl) =
                    self.elemental_opt_array_parts(&arg_expr.ty, desc_slot, base, rank, snap, st);
                ElemArgSpec::Array {
                    base_ptr: bp,
                    strides: sts,
                    base,
                    pass_by_value,
                    char_len: cl,
                }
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
                    st.to_free_arrays
                        .push((snap_desc, snap_buf, arg_expr.ty.clone()));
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
                ElemArgSpec::Array {
                    base_ptr: bp,
                    strides: sts,
                    base: bt,
                    pass_by_value: pbv,
                    char_len: cl,
                }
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
                let snap_char = any_array_written && !*may_write && !*force_copy;
                self.elemental_scalar_val_spec(rv, bt, pbv, snap_char, st)
            }
        }
    }

    /// Copy a possibly absent read-only `OPTIONAL` scalar into a temporary; returns its address,
    /// null when absent.
    fn snapshot_elemental_opt_scalar(
        &mut self,
        ptr: ValueId,
        base: BaseType,
        char_len: Option<ValueId>,
        st: &mut ElemCallState,
    ) -> ValueId {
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
            st.to_free.push(fin);
            return fin;
        }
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
            st.to_free_scalars.push((tmp, did));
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

    /// Base pointer, strides, and `CHARACTER` length of a possibly absent array argument,
    /// all zero when its descriptor slot is null. `snap` copies the array first.
    fn elemental_opt_array_parts(
        &mut self,
        arg_ty: &FType,
        desc_slot: i64,
        base: BaseType,
        rank: usize,
        snap: bool,
        st: &mut ElemCallState,
    ) -> (ValueId, Vec<ValueId>, Option<ValueId>) {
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
        let snap_slots = snap.then(|| {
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
            st.to_free_arrays.push((sd, sb, arg_ty.clone()));
        }
        let bp = self.b.load_local(bp_s, LoadKind::I64);
        let sts = st_slots
            .iter()
            .map(|&ss| self.b.load_local(ss, LoadKind::I64))
            .collect();
        let cl = cl_s.map(|cs| self.b.load_local(cs, LoadKind::I64));
        (bp, sts, cl)
    }

    /// Element access of a scalar elemental argument, broadcast to every element.
    /// `snap_char` copies a `CHARACTER` value that a written array argument may overlap.
    fn elemental_scalar_val_spec(
        &mut self,
        rv: RVal,
        bt: BaseType,
        pbv: bool,
        snap_char: bool,
        st: &mut ElemCallState,
    ) -> ElemArgSpec {
        if let RVal::Char { ptr, len } = rv {
            let eff_ptr = if snap_char {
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
                st.to_free.push(snapped);
                snapped
            } else {
                ptr
            };
            ElemArgSpec::Scalar {
                ptr_or_val: eff_ptr,
                base: bt,
                pass_by_value: pbv,
                char_len: Some(len),
            }
        } else if pbv && bt.is_direct_abi_scalar() {
            let v = match rv {
                RVal::Scalar(v) => v,
                _ => self.b.imm(0),
            };
            ElemArgSpec::Scalar {
                ptr_or_val: v,
                base: bt,
                pass_by_value: true,
                char_len: None,
            }
        } else if let RVal::Aggregate {
            ptr,
            derived_id,
            owned: true,
        } = rv
        {
            if self.m.hir.types.derived_has_allocatable(derived_id) {
                st.to_free_scalars.push((ptr, derived_id));
            }
            ElemArgSpec::Scalar {
                ptr_or_val: ptr,
                base: bt,
                pass_by_value: false,
                char_len: None,
            }
        } else {
            let sz = self.m.hir.types.base_size_of(bt).max(8) as i64;
            let slot = self.b.alloc_synthetic_struct(sz, 8);
            let p = self.b.local_addr(slot);
            if let BaseType::Derived(did) = bt
                && self.m.hir.types.derived_has_allocatable(did)
            {
                self.b.mzero(p, sz, 8);
                st.to_free_scalars.push((p, did));
            }
            self.store_rval_to_ptr(p, &rv, bt, None);
            ElemArgSpec::Scalar {
                ptr_or_val: p,
                base: bt,
                pass_by_value: false,
                char_len: None,
            }
        }
    }

    /// Result storage of an elemental call: the output base pointer, the output kind, and the
    /// loop extents.
    fn alloc_elemental_out(
        &mut self,
        sdesc: ValueId,
        rank: usize,
        rbase: BaseType,
        is_void: bool,
    ) -> (ValueId, ElemOut, Vec<ValueId>) {
        let is_dyn_char = matches!(
            rbase,
            BaseType::Character(CharLen::Dynamic | CharLen::Deferred)
        );
        let mut extents = Vec::with_capacity(rank);
        if is_void {
            for d in 0..rank {
                extents.push(self.desc_load_i64(sdesc, desc_dim_extent_off(d)));
            }
            return (self.b.imm(0), ElemOut::Void, extents);
        }
        if is_dyn_char {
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
            let out = ElemOut::DynChar {
                total,
                out_esz_s,
                dbuf_s,
                elem_idx_s,
            };
            return (z, out, extents);
        }
        let (ddesc, dbuf) = self.alloc_temp_array_like(sdesc, rank, rbase, false);
        let out_esz = self.load_desc_elem_size(ddesc);
        let bo = self.b.load(ddesc, LoadKind::I64);
        let mut out_strides = Vec::with_capacity(rank);
        for d in 0..rank {
            extents.push(self.desc_load_i64(ddesc, desc_dim_extent_off(d)));
            out_strides.push(self.desc_load_i64(ddesc, desc_dim_stride_off(d)));
        }
        let out = ElemOut::Fixed {
            desc: ddesc,
            buf: dbuf,
            out_strides,
            out_esz,
        };
        (bo, out, extents)
    }

    /// Call the elemental procedure for the element the loop pointers `ptrs` address.
    fn emit_elemental_element_call(&mut self, ctx: &ElemLoopCtx<'_>, ptrs: &[ValueId]) {
        let rbase = ctx.rbase;
        let dyn_cur_idx = if let ElemOut::DynChar { elem_idx_s, .. } = *ctx.out {
            let cur = self.b.load_local(elem_idx_s, LoadKind::I64);
            let nxt = self.b.binop_imm(BinOp::Add, cur, 1);
            self.b.store_local(elem_idx_s, nxt, StoreKind::I64);
            Some(cur)
        } else {
            None
        };
        let mask_skip = ctx.mask_stream.map(|(mi, mlk)| {
            let mv = self.b.load(ptrs[mi], mlk);
            let do_bb = self.b.new_block();
            let skip_bb = self.b.new_block();
            self.b.branch_nonzero(mv, do_bb, skip_bb);
            self.b.switch_to(do_bb);
            skip_bb
        });
        let sp = self.save_alloca_stack();
        let cur_out = ctx.out_stream.map_or(ctx.base_out, |i| ptrs[i]);
        let scalar_ret = FType::scalar(rbase);
        let ret_abi = match ctx.callee {
            HirCallee::Proc(pid) => self.m.proc_abis[pid].ret.clone(),
            _ => classify_ret_abi(
                self.m.target,
                if rbase == BaseType::Void {
                    SubprogramKind::Subroutine
                } else {
                    SubprogramKind::Function
                },
                &scalar_ret,
                false,
                ctx.ret_is_pointer,
                false,
            ),
        };
        let mut buf = CallArgBuf::new(self.m.ptr_size());
        let mut ret_slot: Option<i64> = None;
        let char_direct = matches!(
            (&ret_abi, ctx.out),
            (RetAbi::CharHidden, ElemOut::Fixed { .. })
        );
        match (&ret_abi, ctx.out) {
            (RetAbi::CharHidden, ElemOut::Fixed { out_esz, .. }) => {
                buf.push_ptr(cur_out);
                buf.push(*out_esz, false, 8);
            }
            (RetAbi::ComplexOutPtr { kind }, _) => {
                let rs = self
                    .b
                    .alloc_synthetic_struct(i64::from(*kind) * 2, i64::from(*kind));
                ret_slot = Some(rs);
                buf.push_ptr(self.b.local_addr(rs));
            }
            (RetAbi::HiddenPtr, _) => {
                let sz = self.m.hir.types.base_size_of(rbase).max(16) as i64;
                let rs = self.b.alloc_synthetic_struct(sz, 8);
                let rp = self.b.local_addr(rs);
                if self.m.hir.types.type_has_allocatable(&scalar_ret) {
                    self.b.mzero(rp, sz, 8);
                }
                ret_slot = Some(rs);
                buf.push_ptr(rp);
            }
            (RetAbi::ComplexRegs { kind, .. }, _) => {
                let rs = self
                    .b
                    .alloc_synthetic_struct(i64::from(*kind) * 2, i64::from(*kind));
                ret_slot = Some(rs);
            }
            (RetAbi::CStruct { .. }, _) => {
                ret_slot = Some(self.c_struct_ret_slot(rbase, &ret_abi, &mut buf));
            }
            _ => {}
        }

        for (idx, spec) in ctx.arg_specs.iter().enumerate() {
            match *spec {
                ElemArgSpec::Absent {
                    is_char,
                    pass_by_value,
                    base,
                } => buf.push_absent(self, is_char, pass_by_value, base),
                ElemArgSpec::Array {
                    base,
                    pass_by_value,
                    char_len,
                    ..
                } => {
                    let ep = ptrs[ctx.arg_streams[idx].expect("array arg stream")];
                    if pass_by_value && base.is_direct_abi_scalar() {
                        let (lk, _, is_fp, is_f32, bytes) =
                            load_store_for_scalar_on(base, self.m.target);
                        let v = self.b.load(ep, lk);
                        let v = if is_f32 { self.b.mark_f32(v) } else { v };
                        buf.push(v, is_fp, bytes);
                    } else {
                        buf.push_ptr(ep);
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
                        let (_, _, is_fp, _, bytes) = load_store_for_scalar_on(base, self.m.target);
                        buf.push(ptr_or_val, is_fp, bytes);
                    } else {
                        buf.push_ptr(ptr_or_val);
                        if let Some(cl) = char_len {
                            buf.trailing_char_lens.push(cl);
                        }
                    }
                }
            }
        }

        let res = self.dispatch_callee_call(ctx.callee, &ret_abi, ret_slot, buf, ctx.static_link);
        match ctx.out {
            ElemOut::Void => {}
            ElemOut::Fixed { out_esz, .. } => {
                if !char_direct {
                    let rv = self.unpack_call_return(
                        res,
                        &ret_abi,
                        &scalar_ret,
                        ret_slot,
                        None,
                        ctx.ret_is_pointer,
                        false,
                        true,
                    );
                    self.store_rval_to_ptr(cur_out, &rv, rbase, Some(*out_esz));
                    self.emit_cleanup_scalar_rval(&rv);
                }
            }
            ElemOut::DynChar {
                total,
                out_esz_s,
                dbuf_s,
                ..
            } => {
                let rv = self.unpack_call_return(
                    res,
                    &ret_abi,
                    &scalar_ret,
                    ret_slot,
                    None,
                    ctx.ret_is_pointer,
                    false,
                    true,
                );
                if let RVal::Char {
                    ptr: sp_c,
                    len: sl_c,
                } = rv
                {
                    let cur_e = self.b.load_local(*out_esz_s, LoadKind::I64);
                    let unset = self.b.binop_imm(BinOp::Lt, cur_e, 0);
                    let init_bb = self.b.new_block();
                    let store_bb = self.b.new_block();
                    self.b.branch_nonzero(unset, init_bb, store_bb);
                    self.b.switch_to(init_bb);
                    let cl_len = self.clamp_min_i64(sl_c, 0);
                    self.b.store_local(*out_esz_s, cl_len, StoreKind::I64);
                    let nb = self.b.binop(BinOp::Mul, *total, cl_len);
                    let nbuf = self.emit_calloc(nb);
                    self.b.store_local(*dbuf_s, nbuf, StoreKind::I64);
                    self.b.jmp(store_bb);

                    self.b.switch_to(store_bb);
                    let dbuf = self.b.load_local(*dbuf_s, LoadKind::I64);
                    let esz_v = self.b.load_local(*out_esz_s, LoadKind::I64);
                    let off = self
                        .b
                        .binop(BinOp::Mul, dyn_cur_idx.expect("dyn idx"), esz_v);
                    let dst_p = self.b.binop(BinOp::Add, dbuf, off);
                    self.store_rval_to_ptr(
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
        self.restore_alloca_stack(sp);
        if let Some(skip_bb) = mask_skip {
            self.b.jmp(skip_bb);
            self.b.switch_to(skip_bb);
        }
    }

    /// The value of an elemental call after its element loop.
    fn finish_elemental_result(&mut self, out: ElemOut, extents: &[ValueId]) -> RVal {
        match out {
            ElemOut::Void => RVal::Scalar(self.b.imm(0)),
            ElemOut::Fixed { desc, buf, .. } => RVal::Array {
                desc_ptr: desc,
                owned_buf: Some(buf),
            },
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
            buf.push_ptr(sl);
        }
        let ret_is_fp = matches!(ret_abi, RetAbi::Scalar(bt) if bt.is_real());
        let n_args = buf.args.len();
        let res = match callee {
            HirCallee::Proc(pid) => {
                let pc = self.m.proc_pcs[pid];
                self.b.call(
                    pc,
                    core::mem::take(&mut buf.args),
                    n_args,
                    ret_is_fp,
                    buf.fp_mask.clone(),
                    CallConv::Target,
                )
            }
            HirCallee::Extern(eid) => {
                let pc = self.m.extern_pcs[eid];
                self.b.call(
                    pc,
                    core::mem::take(&mut buf.args),
                    n_args,
                    ret_is_fp,
                    buf.fp_mask.clone(),
                    CallConv::Target,
                )
            }
            HirCallee::DummyProc(lid) => {
                let fp = self.eval_local_addr(*lid);
                self.b.call_indirect(
                    fp,
                    core::mem::take(&mut buf.args),
                    false,
                    n_args,
                    ret_is_fp,
                    buf.fp_mask.clone(),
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
                    core::mem::take(&mut buf.args),
                    false,
                    n_args,
                    ret_is_fp,
                    buf.fp_mask.clone(),
                    CallConv::Target,
                )
            }
        };
        annotate_call(&mut self.b, res, buf, ret_abi, ret_slot, self.m.target);
        res
    }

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
        let mut buf = CallArgBuf::new(self.m.ptr_size());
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
                buf.push_ptr(rp);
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
                buf.push_ptr(self.b.local_addr(rs));
            }
            RetAbi::HiddenPtr => {
                let sz = self.m.hir.types.base_size_of(rbase).max(16) as i64;
                let rs = self.b.alloc_synthetic_struct(sz, 8);
                let rp = self.b.local_addr(rs);
                if self.m.hir.types.type_has_allocatable(&scalar_ret) {
                    self.b.mzero(rp, sz, 8);
                }
                ret_slot = Some(rs);
                buf.push_ptr(rp);
            }
            RetAbi::ComplexRegs { kind, .. } => {
                let rs = self
                    .b
                    .alloc_synthetic_struct(i64::from(*kind) * 2, i64::from(*kind));
                ret_slot = Some(rs);
            }
            RetAbi::CStruct { .. } => {
                ret_slot = Some(self.c_struct_ret_slot(rbase, &ret_abi, &mut buf));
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
                        let (_, _, is_fp, _, bytes) = load_store_for_scalar_on(bt, self.m.target);
                        if let RVal::Scalar(v) = rv {
                            buf.push(*v, is_fp, bytes);
                        } else {
                            buf.push(self.b.imm(0), is_fp, bytes);
                        }
                    } else if let RVal::Char { ptr, len } = rv {
                        buf.push_ptr(*ptr);
                        if *pass_char_len {
                            buf.trailing_char_lens.push(*len);
                        }
                    } else if let RVal::Aggregate { ptr, .. } = rv {
                        buf.push_ptr(*ptr);
                    } else {
                        let sz = self.m.hir.types.base_size_of(bt).max(8) as i64;
                        let s = self.b.alloc_synthetic_struct(sz, 8);
                        let p = self.b.local_addr(s);
                        self.store_rval_to_ptr(p, rv, bt, None);
                        buf.push_ptr(p);
                    }
                }
                _ => buf.push_ptr(self.b.imm(0)),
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

    /// Marshal and emit a full Fortran procedure call (handling hidden return pointers,
    /// `COMPLEX` HFA/SSE returns, `CHARACTER` hidden result & argument lengths,
    /// copy-in/copy-out for non-contiguous array sections, `OPTIONAL` NULLs, and `CONTAINS` static link).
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
        bind_c: bool,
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
            _ => self.m.ret_abi(
                kind,
                ret_ty,
                has_alt_returns,
                ret_is_pointer,
                ret_is_allocatable,
                bind_c,
            ),
        };

        let mut cm = CallMarshal {
            buf: CallArgBuf::new(self.m.ptr_size()),
            temps_to_free: Vec::new(),
            array_temps_to_free: Vec::new(),
            scalar_temps_to_free: Vec::new(),
            saved_sl: Vec::new(),
            copy_outs: Vec::new(),
        };

        // 1. Leading hidden return buffer arguments.
        let (ret_slot, ret_char_len) = self.push_hidden_ret_args(&ret_abi, ret_ty, &mut cm.buf);

        // 2. User arguments.
        for a in args {
            self.push_call_arg(a, &mut cm);
        }

        let CallMarshal {
            buf,
            temps_to_free,
            array_temps_to_free,
            scalar_temps_to_free,
            saved_sl,
            copy_outs,
        } = cm;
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

    /// Push the hidden result arguments that precede the actual arguments of a call.
    /// Returns the result slot and the `CHARACTER` result length.
    fn push_hidden_ret_args(
        &mut self,
        ret_abi: &RetAbi,
        ret_ty: &FType,
        buf: &mut CallArgBuf,
    ) -> (Option<i64>, Option<ValueId>) {
        let mut ret_slot: Option<i64> = None;
        let mut ret_char_len: Option<ValueId> = None;
        match ret_abi {
            RetAbi::CharHidden => {
                let len_val = match ret_ty.base {
                    BaseType::Character(CharLen::Const(n)) => self.b.imm(n as i64),
                    _ => self.b.imm(256),
                };
                let alloc_sz = self.clamp_min_i64(len_val, 1);
                let cbuf = self
                    .b
                    .intrinsic(Intrinsic::Alloca as i64, alloc::vec![alloc_sz]);
                buf.push_ptr(cbuf);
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
                buf.push_ptr(addr);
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
                buf.push_ptr(addr);
                ret_slot = Some(s);
            }
            RetAbi::ComplexRegs { kind, .. } => {
                let s = self
                    .b
                    .alloc_synthetic_struct(i64::from(*kind) * 2, i64::from(*kind));
                ret_slot = Some(s);
            }
            RetAbi::CStruct { .. } => {
                ret_slot = Some(self.c_struct_ret_slot(ret_ty.base, ret_abi, buf));
            }
            _ => {}
        }
        (ret_slot, ret_char_len)
    }

    /// Marshal one actual argument of `emit_call`.
    fn push_call_arg(&mut self, a: &HirCallArg, cm: &mut CallMarshal) {
        match a {
            HirCallArg::Absent {
                is_char,
                pass_by_value,
                base,
            } => cm.buf.push_absent(self, *is_char, *pass_by_value, *base),
            HirCallArg::Expr {
                expr,
                pass_by_value,
                c_struct,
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
                    self.save_static_link_if_internal(expr, &mut cm.saved_sl);
                    let p = match self.eval_expr(expr) {
                        RVal::ProcPtr(fp) => fp,
                        RVal::Scalar(v) => v,
                        _ => self.b.imm(0),
                    };
                    cm.buf.push_ptr(p);
                    return;
                }
                if let Some((inner, target_base)) =
                    self.opt_value_cast_inner(expr, *formal_is_opt_non_ap, *is_value, *force_copy)
                {
                    if is_null_intrinsic_expr(inner) {
                        cm.buf.push_ptr(self.b.imm(0));
                        if *pass_char_len {
                            cm.buf.trailing_char_lens.push(self.b.imm(0));
                        }
                        return;
                    }
                    if expr.ty.is_array() {
                        let (tdesc, tbuf) = self.eval_opt_value_cast_array(inner, target_base);
                        cm.buf
                            .push_ptr(if *pass_as_descriptor { tdesc } else { tbuf });
                        cm.temps_to_free.push(tbuf);
                        return;
                    }
                    let ptr = self.eval_opt_value_cast_scalar(inner, target_base);
                    cm.buf.push_ptr(ptr);
                    return;
                }
                if is_null_intrinsic_expr(expr) {
                    self.push_null_call_arg(
                        expr,
                        *pass_as_descriptor,
                        *formal_is_pointer,
                        *formal_rank,
                        *pass_char_len,
                        &mut cm.buf,
                    );
                    return;
                }
                if *pass_by_value && expr.ty.is_scalar() && expr.ty.base.is_direct_abi_scalar() {
                    let (_, _, is_fp, _, bytes) =
                        load_store_for_scalar_on(expr.ty.base, self.m.target);
                    let RVal::Scalar(v) = self.eval_expr(expr) else {
                        cm.buf.push(self.b.imm(0), is_fp, bytes);
                        return;
                    };
                    cm.buf.push(v, is_fp, bytes);
                    return;
                }
                if *c_struct {
                    self.push_c_struct_arg(expr, cm);
                    return;
                }
                if *pass_as_descriptor {
                    self.push_descriptor_arg(
                        expr,
                        *force_copy,
                        *pass_char_len,
                        *formal_is_opt_non_ap,
                        *formal_is_assumed_rank,
                        cm,
                    );
                    return;
                }
                if self.needs_copy_in_out(expr, *force_copy) {
                    self.push_copy_in_out_arg(expr, *is_value, *may_write, *pass_char_len, cm);
                    return;
                }
                if expr.ty.base.is_character() {
                    self.push_char_arg(expr, *force_copy, cm);
                    return;
                }
                self.push_by_ref_arg(expr, *force_copy, cm);
            }
        }
    }

    /// Push a `NULL()` actual: a zeroed descriptor for a descriptor `POINTER` dummy, a null
    /// address otherwise.
    fn push_null_call_arg(
        &mut self,
        expr: &HirExpr,
        pass_as_descriptor: bool,
        formal_is_pointer: bool,
        formal_rank: usize,
        pass_char_len: bool,
        buf: &mut CallArgBuf,
    ) {
        let mut mold_char_len = None;
        if pass_as_descriptor && formal_is_pointer {
            let fr = if formal_rank > 0 {
                formal_rank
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
            buf.push_ptr(addr);
        } else {
            buf.push_ptr(self.b.imm(0));
        }
        if pass_char_len {
            buf.trailing_char_lens
                .push(mold_char_len.unwrap_or_else(|| self.b.imm(0)));
        }
    }

    /// Push an actual for a dummy passed by descriptor or by pointer slot.
    fn push_descriptor_arg(
        &mut self,
        expr: &HirExpr,
        force_copy: bool,
        pass_char_len: bool,
        formal_is_opt_non_ap: bool,
        formal_is_assumed_rank: bool,
        cm: &mut CallMarshal,
    ) {
        if !force_copy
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
                cm.buf.push_ptr(dp);
                if pass_char_len {
                    cm.buf
                        .trailing_char_lens
                        .push(self.eval_local_char_len(*lid));
                }
                return;
            }
        }
        if expr.ty.is_array()
            && let RVal::Array {
                desc_ptr,
                owned_buf,
            } = self.eval_expr(expr)
        {
            let (desc_ptr, owned_buf) = if force_copy && owned_buf.is_none() {
                let (tdesc, tbuf) =
                    self.clone_array_to_temp(desc_ptr, expr.ty.rank(), expr.ty.base);
                (tdesc, Some(tbuf))
            } else {
                (desc_ptr, owned_buf)
            };
            let dp = if formal_is_opt_non_ap && self.is_allocatable_or_pointer_expr(expr) {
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
            cm.buf.push_ptr(dp);
            if pass_char_len {
                let cl = self.eval_descriptor_actual_char_len(expr, Some(dp), None);
                cm.buf.trailing_char_lens.push(cl);
            }
            if let Some(ob) = owned_buf {
                cm.array_temps_to_free
                    .push((desc_ptr, ob, expr.ty.rank(), expr.ty.base));
            }
            return;
        }
        if formal_is_assumed_rank {
            self.push_assumed_rank_scalar(expr, pass_char_len, cm);
            return;
        }
        let slot_layout_matches = !expr.ty.base.is_character()
            || pass_char_len
            || matches!(expr.ty.base, BaseType::Character(CharLen::Deferred));
        if self.has_allocatable_or_pointer_slot(expr) && slot_layout_matches {
            let (p, owned_agg) = self.eval_slot_addr_owned(expr);
            if let Some(oa) = owned_agg {
                cm.scalar_temps_to_free.push(oa);
            }
            cm.buf.push_ptr(p);
            if pass_char_len {
                let cl = self.eval_descriptor_actual_char_len(expr, None, Some(p));
                cm.buf.trailing_char_lens.push(cl);
            }
            return;
        }
        self.push_spilled_pointer_target(expr, pass_char_len, cm);
    }

    /// Scalar actual passed to an assumed-rank `A(..)` dummy:
    /// wrap into a 24-byte rank-0 descriptor `{ base_ptr, elem_size, 0 }`.
    fn push_assumed_rank_scalar(
        &mut self,
        expr: &HirExpr,
        pass_char_len: bool,
        cm: &mut CallMarshal,
    ) {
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
            cm.buf.push_ptr(daddr);
            if pass_char_len {
                cm.buf.trailing_char_lens.push(cl);
            }
        } else {
            let (target_addr, owned_agg) = self.eval_expr_addr_or_spill_owned(expr);
            if let Some(oa) = owned_agg {
                cm.scalar_temps_to_free.push(oa);
            }
            let esz = self.b.imm(self.elem_size_bytes(expr.ty.base));
            self.b.store(daddr, target_addr, StoreKind::I64);
            self.desc_store_i64(daddr, DESC_OFF_ELEM_SIZE, esz);
            self.desc_store_i64(daddr, DESC_OFF_RANK, z);
            cm.buf.push_ptr(daddr);
        }
    }

    /// Non-pointer scalar target (or non-pointer optional dummy) passed to
    /// `POINTER, INTENT(IN)` dummy: spill its address into a stack pointer slot.
    fn push_spilled_pointer_target(
        &mut self,
        expr: &HirExpr,
        pass_char_len: bool,
        cm: &mut CallMarshal,
    ) {
        let opt_pres = match &expr.kind {
            HirExprKind::Local(lid) | HirExprKind::ProcRef(HirCallee::DummyProc(lid))
                if self.is_optional_param_local(*lid) =>
            {
                Some(self.opt_local_present_val(*lid))
            }
            _ => None,
        };
        let out_p_s = self.b.alloc_synthetic_local();
        let out_l_s = pass_char_len.then(|| self.b.alloc_synthetic_local());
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
            self.save_static_link_if_internal(expr, &mut cm.saved_sl);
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
                cm.scalar_temps_to_free.push(oa);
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
        cm.buf.push_ptr(self.b.load_local(out_p_s, LoadKind::I64));
        if let Some(ls) = out_l_s {
            cm.buf
                .trailing_char_lens
                .push(self.b.load_local(ls, LoadKind::I64));
        }
    }

    /// Whether an array actual for a non-descriptor dummy goes through a contiguous temporary:
    /// an array section, an expression, or a descriptor or pointer array.
    pub(in crate::fortran::irgen) fn needs_copy_in_out(
        &self,
        expr: &HirExpr,
        force_copy: bool,
    ) -> bool {
        expr.ty.is_array()
            && (force_copy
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
                        let f = &self.m.hir.types.get_derived(*derived_id).fields[*field_idx];
                        base.ty.is_array()
                            || !self.is_writable_array_lvalue(base)
                            || f.ty.uses_descriptor()
                            || f.is_pointer
                    }
                    HirExprKind::Const(_) => false,
                    _ => true,
                })
    }

    /// Copy an array actual into a contiguous temporary, push its buffer, and record the
    /// copy-out or the release that follows the call.
    fn push_copy_in_out_arg(
        &mut self,
        expr: &HirExpr,
        is_value: bool,
        may_write: bool,
        pass_char_len: bool,
        cm: &mut CallMarshal,
    ) {
        if let HirExprKind::Local(lid) = &expr.kind
            && self.is_optional_param_local(*lid)
        {
            self.push_opt_local_copy_in_out(expr, *lid, is_value, may_write, cm);
            return;
        }
        let RVal::Array {
            desc_ptr,
            owned_buf,
        } = self.eval_expr(expr)
        else {
            cm.buf.push_ptr(self.b.imm(0));
            if pass_char_len {
                cm.buf.trailing_char_lens.push(self.b.imm(0));
            }
            return;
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
            let (tdesc, tbuf) = self.clone_array_to_temp(desc_ptr, rank, expr.ty.base);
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
            cm.buf.push_ptr(tbuf);
            if let Some(ob) = owned_buf {
                cm.array_temps_to_free
                    .push((tdesc, tbuf, rank, expr.ty.base));
                cm.array_temps_to_free
                    .push((desc_ptr, ob, rank, expr.ty.base));
            } else if !is_value && may_write && self.is_writable_array_lvalue(expr) {
                cm.copy_outs
                    .push((desc_ptr, tdesc, tbuf, rank, expr.ty.base, true));
            } else {
                cm.array_temps_to_free
                    .push((tdesc, tbuf, rank, expr.ty.base));
            }
            if expr.ty.base.is_character() {
                cm.buf
                    .trailing_char_lens
                    .push(self.b.load_local(clen_s, LoadKind::I64));
            }
            return;
        }
        let (tdesc, tbuf) = self.clone_array_to_temp(desc_ptr, rank, expr.ty.base);
        cm.buf.push_ptr(tbuf);
        if let Some(ob) = owned_buf {
            cm.array_temps_to_free
                .push((tdesc, tbuf, rank, expr.ty.base));
            cm.array_temps_to_free
                .push((desc_ptr, ob, rank, expr.ty.base));
        } else if !is_value && may_write && self.is_writable_array_lvalue(expr) {
            cm.copy_outs
                .push((desc_ptr, tdesc, tbuf, rank, expr.ty.base, false));
        } else {
            cm.array_temps_to_free
                .push((tdesc, tbuf, rank, expr.ty.base));
        }
        if expr.ty.base.is_character() {
            cm.buf
                .trailing_char_lens
                .push(self.load_desc_elem_size(desc_ptr));
        }
    }

    /// Copy-in/copy-out of an `OPTIONAL` array dummy; an absent or unallocated array passes
    /// a null buffer and skips the copy-out.
    fn push_opt_local_copy_in_out(
        &mut self,
        expr: &HirExpr,
        lid: LocalId,
        is_value: bool,
        may_write: bool,
        cm: &mut CallMarshal,
    ) {
        let tbuf_s = self.b.alloc_synthetic_local();
        let tdesc_s = self.b.alloc_synthetic_local();
        let odesc_s = self.b.alloc_synthetic_local();
        let clen_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(tbuf_s, z, StoreKind::I64);
        self.b.store_local(tdesc_s, z, StoreKind::I64);
        self.b.store_local(odesc_s, z, StoreKind::I64);
        self.b.store_local(clen_s, z, StoreKind::I64);
        let raw = self.eval_local_addr(lid);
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
            let (tdesc, tbuf) = self.clone_array_to_temp(desc_ptr, rank, expr.ty.base);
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
        cm.buf.push_ptr(tbuf);
        if is_value || !may_write {
            cm.array_temps_to_free
                .push((tdesc, tbuf, rank, expr.ty.base));
        } else {
            cm.copy_outs
                .push((odesc, tdesc, tbuf, rank, expr.ty.base, true));
        }
        if expr.ty.base.is_character() {
            cm.buf
                .trailing_char_lens
                .push(self.b.load_local(clen_s, LoadKind::I64));
        }
    }

    /// Push a `CHARACTER` actual by address and record its hidden trailing length.
    fn push_char_arg(&mut self, expr: &HirExpr, force_copy: bool, cm: &mut CallMarshal) {
        if expr.ty.is_array() {
            let RVal::Array {
                desc_ptr,
                owned_buf,
            } = self.eval_expr(expr)
            else {
                cm.buf.push_ptr(self.b.imm(0));
                cm.buf.trailing_char_lens.push(self.b.imm(1));
                return;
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
            cm.buf.push_ptr(bp);
            let cl = if opt_local {
                self.load_i64_if_nonnull(desc_ptr, DESC_OFF_ELEM_SIZE)
            } else {
                self.load_desc_elem_size(desc_ptr)
            };
            cm.buf.trailing_char_lens.push(cl);
            if let Some(ob) = owned_buf {
                cm.temps_to_free.push(ob);
            }
            return;
        }
        let RVal::Char { ptr, len } = self.eval_expr(expr) else {
            cm.buf.push_ptr(self.b.imm(0));
            cm.buf.trailing_char_lens.push(self.b.imm(0));
            return;
        };
        if force_copy {
            let cl_c = self.clamp_min_i64(len, 0);
            let asz = self.clamp_min_i64(cl_c, 1);
            let cbuf = self.b.intrinsic(Intrinsic::Alloca as i64, alloc::vec![asz]);
            self.emit_guarded_memcpy(cbuf, ptr, cl_c);
            cm.buf.push_ptr(cbuf);
            cm.buf.trailing_char_lens.push(cl_c);
        } else {
            cm.buf.push_ptr(ptr);
            cm.buf.trailing_char_lens.push(len);
        }
    }

    /// Push the address of an actual passed by reference; `force_copy` passes a copy.
    /// The result slot of a call returning a structure of `base` as C does, its address
    /// pushed first when the convention passes one.
    fn c_struct_ret_slot(&mut self, base: BaseType, ret_abi: &RetAbi, buf: &mut CallArgBuf) -> i64 {
        let types = &self.m.hir.types;
        let (mut sz, mut al) = (types.base_size_of(base), types.base_align_of(base));
        if let Some(d) = ret_abi.agg_desc() {
            (sz, al) = (sz.max(u64::from(d.size)), al.max(u64::from(d.align)));
        }
        let s = self
            .b
            .alloc_synthetic_struct(sz.max(1) as i64, al.max(1) as i64);
        if ret_abi.takes_out_ptr() {
            buf.push_ptr(self.b.local_addr(s));
        }
        s
    }

    /// Push `expr`, the actual of a dummy C passes as a structure: as its bytes, or as the
    /// address of a copy the callee owns, aligned to 16 under the Microsoft x64 convention.
    fn push_c_struct_arg(&mut self, expr: &HirExpr, cm: &mut CallMarshal) {
        let (ptr, owned_agg) = self.eval_expr_addr_or_spill_owned(expr);
        if let Some(oa) = owned_agg {
            cm.scalar_temps_to_free.push(oa);
        }
        self.push_c_struct(ptr, expr.ty.base, &mut cm.buf);
    }

    /// Push the value of `base` at `ptr` as C passes the structure it is.
    fn push_c_struct(&mut self, ptr: ValueId, base: BaseType, buf: &mut CallArgBuf) {
        let target = self.m.target;
        let agg = self.m.c_struct_arg(base);
        let width = agg_arg_width(&agg, target);
        match agg {
            AggArg::Bytes(desc) => {
                let idx = self.b.intern_agg_desc(desc);
                buf.push_agg(ptr, idx, width);
            }
            AggArg::Copy => {
                let sz = self.m.hir.types.base_size_of(base).max(1) as i64;
                let al = self.m.hir.types.base_align_of(base).max(1) as u32;
                let win64 = matches!(target.abi_row(CallConv::Target), Target::PeX64(_));
                let copy_al = if win64 { al.max(16) } else { al };
                let slot = self.b.alloc_synthetic_struct(sz, i64::from(copy_al));
                let dst = self.b.local_addr(slot);
                self.b.mcpy(dst, ptr, sz, al);
                buf.push_ptr(dst);
            }
            AggArg::Bits | AggArg::Address => buf.push_ptr(ptr),
        }
    }

    fn push_by_ref_arg(&mut self, expr: &HirExpr, force_copy: bool, cm: &mut CallMarshal) {
        if force_copy && expr.ty.is_scalar() {
            let rv = self.eval_expr(expr);
            match rv {
                RVal::Aggregate {
                    ptr,
                    derived_id,
                    owned: true,
                } => {
                    if self.m.hir.types.derived_has_allocatable(derived_id) {
                        cm.scalar_temps_to_free.push((ptr, derived_id));
                    }
                    cm.buf.push_ptr(ptr);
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
                        cm.scalar_temps_to_free.push((addr, did));
                    }
                    self.store_rval_to_ptr(addr, &rv, expr.ty.base, None);
                    cm.buf.push_ptr(addr);
                }
            }
        } else {
            let (ptr, owned_agg) = self.eval_expr_addr_or_spill_owned(expr);
            if let Some(oa) = owned_agg {
                cm.scalar_temps_to_free.push(oa);
            }
            cm.buf.push_ptr(ptr);
        }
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
        rhs_c_struct: bool,
        rhs_is_value: bool,
        rhs_is_scalar: bool,
        rhs_char_len: Option<ValueId>,
    ) {
        let mut buf = CallArgBuf::new(self.m.ptr_size());
        buf.push_ptr(lhs_ptr);
        if let Some(lcl) = lhs_char_len {
            buf.trailing_char_lens.push(lcl);
        }
        let mut temp_agg_to_free: Option<(ValueId, DerivedId)> = None;
        if rhs_c_struct && rhs_is_scalar {
            self.push_c_struct(rhs_ptr, rhs_base, &mut buf);
        } else if rhs_pass_by_value && rhs_is_scalar && rhs_base.is_direct_abi_scalar() {
            let (lk, _, is_fp, is_f32, bytes) = load_store_for_scalar_on(rhs_base, self.m.target);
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
                buf.push_ptr(self.b.load_local(out_p_s, LoadKind::I64));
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
                buf.push_ptr(out_p);
            }
        } else {
            buf.push_ptr(rhs_ptr);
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
            RetAbi::CStruct { .. } => {
                let addr = self.b.local_addr(ret_slot.expect("structure ret slot"));
                self.load_rval_from_ptr(addr, ret_ty.base, None)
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

/// Element access of one argument inside the loop of an elemental call.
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

/// Result storage of an elemental call.
enum ElemOut {
    Void,
    /// A temporary array whose element size is known before the loop.
    Fixed {
        desc: ValueId,
        buf: ValueId,
        out_strides: Vec<ValueId>,
        out_esz: ValueId,
    },
    /// A `CHARACTER` array whose length is taken from the first element result.
    DynChar {
        total: ValueId,
        out_esz_s: i64,
        dbuf_s: i64,
        elem_idx_s: i64,
    },
}

/// An elemental call argument as evaluated ahead of the element loop.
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

/// The shape source and the temporaries an elemental call collects from its arguments.
struct ElemCallState {
    shape_desc: Option<ValueId>,
    opt_shape_desc_slot: Option<i64>,
    shape_rank: usize,
    to_free: Vec<ValueId>,
    to_free_arrays: Vec<(ValueId, ValueId, FType)>,
    to_free_scalars: Vec<(ValueId, DerivedId)>,
    vec_writebacks: Vec<(VecSubSection, ValueId, BaseType)>,
}

/// Loop-invariant inputs of the per-element call of an elemental call.
struct ElemLoopCtx<'c> {
    callee: &'c HirCallee,
    out: &'c ElemOut,
    base_out: ValueId,
    out_stream: Option<usize>,
    mask_stream: Option<(usize, LoadKind)>,
    arg_specs: &'c [ElemArgSpec],
    arg_streams: &'c [Option<usize>],
    rbase: BaseType,
    ret_is_pointer: bool,
    static_link: Option<ValueId>,
}

/// The argument list of one `emit_call` and the cleanup that follows the call.
struct CallMarshal {
    buf: CallArgBuf,
    temps_to_free: Vec<ValueId>,
    array_temps_to_free: Vec<(ValueId, ValueId, usize, BaseType)>,
    scalar_temps_to_free: Vec<(ValueId, DerivedId)>,
    saved_sl: Vec<(i64, i64)>,
    /// `(orig_desc, temp_desc, temp_buf, rank, base, guard_nonnull)` for copy-out after call.
    copy_outs: Vec<(ValueId, ValueId, ValueId, usize, BaseType, bool)>,
}

/// Record on call `res` its argument widths and the return convention `ret_abi`, whose
/// aggregate or out-pointer result goes to `ret_slot`.
fn annotate_call(
    b: &mut SsaBuilder,
    res: ValueId,
    buf: CallArgBuf,
    ret_abi: &RetAbi,
    ret_slot: Option<i64>,
    target: Target,
) {
    b.set_call_arg_widths(res, buf.widths);
    if !buf.extra_widths.is_empty() {
        b.set_call_extra_arg_widths(res, buf.extra_widths);
    }
    b.set_call_ret_type_tag(res, Some(ret_tag_for_abi(ret_abi, target)));
    if buf.low_word_mask != 0 {
        b.set_call_low_word_args(res, buf.low_word_mask);
    }
    if !buf.arg_aggs.is_empty() {
        b.set_call_arg_aggs(res, buf.arg_aggs);
    }
    if let Some(desc) = ret_abi.agg_desc()
        && let Some(rslot) = ret_slot
    {
        let agg_idx = b.intern_agg_desc(desc.clone());
        b.set_call_ret_agg(res, agg_idx, rslot);
    } else if ret_abi.takes_out_ptr()
        && let Some(rslot) = ret_slot
    {
        // A forwarded result has no local. CharHidden's slot only holds
        // the address of a dynamically allocated character buffer.
        b.set_call_out_slot(res, rslot);
    }
}

/// Call the procedure at `pc` with the words of `buf`, which hold any hidden result words.
pub(crate) fn call_direct(
    b: &mut SsaBuilder,
    pc: usize,
    mut buf: CallArgBuf,
    ret_abi: &RetAbi,
    ret_slot: Option<i64>,
    target: Target,
) -> ValueId {
    let ret_is_fp = matches!(ret_abi, RetAbi::Scalar(bt) if bt.is_real());
    let n_args = buf.args.len();
    let res = b.call(
        pc,
        core::mem::take(&mut buf.args),
        n_args,
        ret_is_fp,
        buf.fp_mask.clone(),
        CallConv::Target,
    );
    annotate_call(b, res, buf, ret_abi, ret_slot, target);
    res
}

pub(crate) struct CallArgBuf {
    ptr_bytes: u32,
    args: Vec<ValueId>,
    fp_mask: FpMask,
    widths: ArgWidths,
    extra_widths: Vec<u8>,
    low_word_mask: u64,
    trailing_char_lens: Vec<ValueId>,
    /// Per argument, the interned layout of a structure passed as its bytes; empty if none.
    arg_aggs: Vec<Option<u32>>,
}

impl CallArgBuf {
    pub(crate) fn new(ptr_bytes: u32) -> Self {
        Self {
            ptr_bytes,
            args: Vec::new(),
            fp_mask: FpMask::EMPTY,
            widths: ArgWidths::default(),
            extra_widths: Vec::new(),
            low_word_mask: 0,
            trailing_char_lens: Vec::new(),
            arg_aggs: Default::default(),
        }
    }

    pub(crate) fn push(&mut self, val: ValueId, is_fp: bool, bytes: u32) {
        let idx = self.args.len();
        if is_fp {
            self.fp_mask.set(idx);
        }
        if idx < 64 {
            self.widths.set(idx, bytes);
            if !is_fp && bytes <= 4 {
                self.low_word_mask |= 1u64 << idx;
            }
        } else {
            self.extra_widths.push(bytes as u8);
        }
        self.args.push(val);
        if !self.arg_aggs.is_empty() {
            self.arg_aggs.push(None);
        }
    }

    /// Push the structure at `addr`, passed as its bytes with the layout `desc` interns.
    fn push_agg(&mut self, addr: ValueId, desc: u32, bytes: u32) {
        self.push(addr, false, bytes);
        self.arg_aggs.resize(self.args.len(), None);
        self.arg_aggs[self.args.len() - 1] = Some(desc);
    }

    fn push_ptr(&mut self, val: ValueId) {
        self.push(val, false, self.ptr_bytes);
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
            let (_, _, is_fp, _, bytes) = load_store_for_scalar_on(base, fg.m.target);
            self.push(fg.b.imm(0), is_fp, bytes);
        } else {
            self.push_ptr(fg.b.imm(0));
            if is_char {
                self.trailing_char_lens.push(fg.b.imm(0));
            }
        }
    }
}
