//! SSA lowering of Fortran inquiry intrinsics (`ALLOCATED`, `ASSOCIATED`, `PRESENT`,
//! `LEN`, `SIZE`, `SHAPE`, `LBOUND`, `UBOUND`, `RANK`, `STORAGE_SIZE`).

use crate::badc_codegen::ir::{BinOp, LoadKind, StoreKind, ValueId};

use crate::fortran::hir::*;
use crate::fortran::types::*;

use super::super::expr::RVal;
use super::super::load_store_for_scalar;
use super::super::stmt::FuncIrGen;

pub(super) enum OptBndScalar {
    Char { ptr: ValueId, len: ValueId },
    Buf(ValueId),
}

impl<'a, 'm> FuncIrGen<'a, 'm> {
    pub(super) fn eval_allocated_or_associated(
        &mut self,
        args: &[Option<HirExpr>],
        is_assoc: bool,
    ) -> RVal {
        let Some(Some(e)) = args.first() else {
            return RVal::Scalar(self.b.imm(0));
        };
        if is_assoc && let Some(Some(tgt)) = args.get(1) {
            let opt_tgt_lid = match &Self::unwrap_opt_cast(tgt).kind {
                HirExprKind::Local(lid) | HirExprKind::ProcRef(HirCallee::DummyProc(lid))
                    if self.is_optional_param_local(*lid) =>
                {
                    Some(*lid)
                }
                _ => None,
            };
            if let Some(lid) = opt_tgt_lid {
                let pres = self.opt_local_present_val(lid);
                let res_s = self.b.alloc_synthetic_local();
                let p_bb = self.b.new_block();
                let a_bb = self.b.new_block();
                let d_bb = self.b.new_block();
                self.b.branch_nonzero(pres, p_bb, a_bb);
                self.b.switch_to(p_bb);
                let v2 = self.eval_associated_two_arg(e, tgt);
                self.b.store_local(res_s, v2, StoreKind::I64);
                self.b.jmp(d_bb);
                self.b.switch_to(a_bb);
                let base_p = self.eval_pointer_base_once(e);
                let v1 = self.b.binop_imm(BinOp::Ne, base_p, 0);
                self.b.store_local(res_s, v1, StoreKind::I64);
                self.b.jmp(d_bb);
                self.b.switch_to(d_bb);
                return RVal::Scalar(self.b.load_local(res_s, LoadKind::I64));
            }
            return RVal::Scalar(self.eval_associated_two_arg(e, tgt));
        }
        let base_p = self.eval_pointer_base_once(e);
        RVal::Scalar(self.b.binop_imm(BinOp::Ne, base_p, 0))
    }

    pub(super) fn eval_associated_two_arg(&mut self, e: &HirExpr, tgt: &HirExpr) -> ValueId {
        if e.ty.is_array() && tgt.ty.is_array() {
            let (p_desc, p_own, p_own_agg) = if matches!(
                e.kind,
                HirExprKind::Call {
                    ret_is_pointer: true,
                    ..
                }
            ) {
                let RVal::Array {
                    desc_ptr,
                    owned_buf,
                } = self.eval_expr(e)
                else {
                    return self.b.imm(0);
                };
                (desc_ptr, owned_buf, None)
            } else {
                let (slot, own_agg) = self.eval_slot_addr_owned(e);
                (slot, None, own_agg)
            };
            let RVal::Array {
                desc_ptr: t_desc,
                owned_buf: t_own,
            } = self.eval_expr(tgt)
            else {
                if let Some(ob) = p_own {
                    self.emit_free_array_temp(p_desc, ob, &e.ty);
                }
                if let Some((op, odid)) = p_own_agg {
                    self.emit_dealloc_derived_components(op, odid, 0);
                }
                return self.b.imm(0);
            };
            let p_base = self.b.load(p_desc, LoadKind::I64);
            let t_base = self.b.load(t_desc, LoadKind::I64);
            let mut ok = self.b.binop_imm(BinOp::Ne, p_base, 0);
            let same_base = self.b.binop(BinOp::Eq, p_base, t_base);
            ok = self.b.binop(BinOp::And, ok, same_base);
            let p_esz = self.load_desc_elem_size(p_desc);
            let t_esz = self.load_desc_elem_size(t_desc);
            let same_esz = self.b.binop(BinOp::Eq, p_esz, t_esz);
            let pos_esz = self.b.binop_imm(BinOp::Gt, p_esz, 0);
            ok = self.b.binop(BinOp::And, ok, same_esz);
            ok = self.b.binop(BinOp::And, ok, pos_esz);
            let rank = e.ty.rank();
            if rank != tgt.ty.rank() {
                if let Some(ob) = p_own {
                    self.emit_free_array_temp(p_desc, ob, &e.ty);
                }
                if let Some((op, odid)) = p_own_agg {
                    self.emit_dealloc_derived_components(op, odid, 0);
                }
                if let Some(ob) = t_own {
                    self.emit_free_array_temp(t_desc, ob, &tgt.ty);
                }
                return self.b.imm(0);
            }
            for d in 0..rank {
                let pe = self.desc_load_i64(p_desc, desc_dim_extent_off(d));
                let te = self.desc_load_i64(t_desc, desc_dim_extent_off(d));
                let ps = self.desc_load_i64(p_desc, desc_dim_stride_off(d));
                let ts = self.desc_load_i64(t_desc, desc_dim_stride_off(d));
                let pos = self.b.binop_imm(BinOp::Gt, pe, 0);
                let eq_e = self.b.binop(BinOp::Eq, pe, te);
                let le1 = self.b.binop_imm(BinOp::Le, pe, 1);
                let eq_s = self.b.binop(BinOp::Eq, ps, ts);
                let st_ok = self.b.binop(BinOp::Or, le1, eq_s);
                ok = self.b.binop(BinOp::And, ok, pos);
                ok = self.b.binop(BinOp::And, ok, eq_e);
                ok = self.b.binop(BinOp::And, ok, st_ok);
            }
            if let Some(ob) = p_own {
                self.emit_free_array_temp(p_desc, ob, &e.ty);
            }
            if let Some((op, odid)) = p_own_agg {
                self.emit_dealloc_derived_components(op, odid, 0);
            }
            if let Some(ob) = t_own {
                self.emit_free_array_temp(t_desc, ob, &tgt.ty);
            }
            return ok;
        }
        if e.ty.base.is_character() && tgt.ty.base.is_character() {
            let (p_ptr, p_len) = match self.eval_expr(e) {
                RVal::Char { ptr, len } => (ptr, len),
                _ => (self.b.imm(0), self.b.imm(0)),
            };
            let (t_ptr, t_len) = match self.eval_expr(tgt) {
                RVal::Char { ptr, len } => (ptr, len),
                _ => (self.b.imm(0), self.b.imm(0)),
            };
            let nz = self.b.binop_imm(BinOp::Ne, p_ptr, 0);
            let eq_p = self.b.binop(BinOp::Eq, p_ptr, t_ptr);
            let eq_l = self.b.binop(BinOp::Eq, p_len, t_len);
            let pos_p = self.b.binop_imm(BinOp::Gt, p_len, 0);
            let a1 = self.b.binop(BinOp::And, nz, eq_p);
            let a2 = self.b.binop(BinOp::And, eq_l, pos_p);
            return self.b.binop(BinOp::And, a1, a2);
        }
        let base_p = self.eval_pointer_base_once(e);
        let tp = if tgt.ty.is_array() {
            if let RVal::Array {
                desc_ptr,
                owned_buf,
            } = self.eval_expr(tgt)
            {
                let b = self.b.load(desc_ptr, LoadKind::I64);
                if let Some(ob) = owned_buf {
                    self.emit_free_array_temp(desc_ptr, ob, &tgt.ty);
                }
                b
            } else {
                self.eval_lvalue_ptr(tgt)
            }
        } else if tgt.ty.base == BaseType::Procedure {
            match self.eval_expr(tgt) {
                RVal::ProcPtr(fp) | RVal::Scalar(fp) => fp,
                _ => self.b.imm(0),
            }
        } else {
            self.eval_lvalue_ptr(tgt)
        };
        let nz = self.b.binop_imm(BinOp::Ne, base_p, 0);
        let eq = self.b.binop(BinOp::Eq, base_p, tp);
        self.b.binop(BinOp::And, nz, eq)
    }

    pub(super) fn eval_pointer_base_once(&mut self, e: &HirExpr) -> ValueId {
        if matches!(
            e.kind,
            HirExprKind::Call {
                ret_is_pointer: true,
                ..
            }
        ) {
            if e.ty.is_array() {
                if let RVal::Array { desc_ptr, .. } = self.eval_expr(e) {
                    self.b.load(desc_ptr, LoadKind::I64)
                } else {
                    self.b.imm(0)
                }
            } else if matches!(
                e.ty.base,
                BaseType::Character(CharLen::Deferred | CharLen::Dynamic)
            ) {
                if let RVal::Char { ptr, .. } = self.eval_expr(e) {
                    ptr
                } else {
                    self.b.imm(0)
                }
            } else {
                self.eval_lvalue_ptr(e)
            }
        } else {
            let (ptr_loc, own_agg) = self.eval_slot_addr_owned(e);
            let res = self.b.load(ptr_loc, LoadKind::I64);
            if let Some((op, odid)) = own_agg {
                self.emit_dealloc_derived_components(op, odid, 0);
            }
            res
        }
    }

    pub(super) fn eval_present(&mut self, args: &[Option<HirExpr>]) -> RVal {
        let Some(Some(arg)) = args.first() else {
            return RVal::Scalar(self.b.imm(1));
        };
        let lid = match &Self::unwrap_opt_cast(arg).kind {
            HirExprKind::Local(lid) | HirExprKind::ProcRef(HirCallee::DummyProc(lid)) => *lid,
            _ => return RVal::Scalar(self.b.imm(1)),
        };
        let p = self.opt_local_present_val(lid);
        RVal::Scalar(self.b.binop_imm(BinOp::Ne, p, 0))
    }

    pub(super) fn eval_len(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
        let Some(Some(e)) = args.first() else {
            return RVal::Scalar(self.b.imm(0));
        };
        let raw = if let BaseType::Character(CharLen::Const(n)) = e.ty.base {
            self.b.imm(n as i64)
        } else if let HirExprKind::Local(lid) = &e.kind {
            self.eval_local_char_len(*lid)
        } else if e.ty.is_array()
            && let RVal::Array {
                desc_ptr,
                owned_buf,
            } = self.eval_expr(e)
        {
            let esz = self.load_desc_elem_size(desc_ptr);
            if let Some(ob) = owned_buf {
                self.emit_free(ob);
            }
            esz
        } else if let RVal::Char { len, .. } = self.eval_expr(e) {
            len
        } else {
            self.b.imm(0)
        };
        self.coerce_rval_base(RVal::Scalar(raw), BaseType::INT8, res_ty.base)
    }

    pub(super) fn eval_size(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
        let Some(Some(arr_e)) = args.first() else {
            return RVal::Scalar(self.b.imm(0));
        };
        let RVal::Array {
            desc_ptr,
            owned_buf,
        } = self.eval_expr(arr_e)
        else {
            return RVal::Scalar(self.b.imm(1));
        };
        let rank = arr_e.ty.rank();
        let is_assumed_rank = arr_e.ty.is_assumed_rank();
        let compute_total = |this: &mut Self| {
            if is_assumed_rank {
                let rk = this.desc_load_i64(desc_ptr, DESC_OFF_RANK);
                let tot_s = this.b.alloc_synthetic_local();
                let idx_s = this.b.alloc_synthetic_local();
                let one = this.b.imm(1);
                let zero = this.b.imm(0);
                this.b.store_local(tot_s, one, StoreKind::I64);
                this.b.store_local(idx_s, zero, StoreKind::I64);
                let hdr_bb = this.b.new_block();
                let body_bb = this.b.new_block();
                let exit_bb = this.b.new_block();
                this.b.jmp(hdr_bb);
                this.b.switch_to(hdr_bb);
                let iv = this.b.load_local(idx_s, LoadKind::I64);
                let cond = this.b.binop(BinOp::Lt, iv, rk);
                this.b.branch_nonzero(cond, body_bb, exit_bb);
                this.b.switch_to(body_bb);
                let d_scaled = this.b.binop_imm(BinOp::Mul, iv, DESC_DIM_BYTES as i64);
                let off = this
                    .b
                    .binop_imm(BinOp::Add, d_scaled, DESC_HEADER_BYTES as i64 + 8);
                let ep = this.b.binop(BinOp::Add, desc_ptr, off);
                let ex = this.b.load(ep, LoadKind::I64);
                let cur = this.b.load_local(tot_s, LoadKind::I64);
                let nxt_tot = this.b.binop(BinOp::Mul, cur, ex);
                this.b.store_local(tot_s, nxt_tot, StoreKind::I64);
                let nxt_i = this.b.binop_imm(BinOp::Add, iv, 1);
                this.b.store_local(idx_s, nxt_i, StoreKind::I64);
                this.b.jmp(hdr_bb);
                this.b.switch_to(exit_bb);
                return this.b.load_local(tot_s, LoadKind::I64);
            }
            let mut total = this.b.imm(1);
            for d in 0..rank {
                let p = this
                    .b
                    .binop_imm(BinOp::Add, desc_ptr, desc_dim_extent_off(d));
                let ex = this.b.load(p, LoadKind::I64);
                total = this.b.binop(BinOp::Mul, total, ex);
            }
            total
        };
        let compute_dim = |this: &mut Self, dim_e: &HirExpr| {
            let d = this.eval_scalar_i64(dim_e);
            let d0 = this.b.binop_imm(BinOp::Sub, d, 1);
            let d_scaled = this.b.binop_imm(BinOp::Mul, d0, DESC_DIM_BYTES as i64);
            let off = this
                .b
                .binop_imm(BinOp::Add, d_scaled, DESC_HEADER_BYTES as i64 + 8);
            let p = this.b.binop(BinOp::Add, desc_ptr, off);
            this.b.load(p, LoadKind::I64)
        };
        let res = if let Some(Some(dim_e)) = args.get(1) {
            if let Some(pres) = self.optional_arg_present_val(dim_e) {
                let res_s = self.b.alloc_synthetic_local();
                let p_bb = self.b.new_block();
                let a_bb = self.b.new_block();
                let d_bb = self.b.new_block();
                self.b.branch_nonzero(pres, p_bb, a_bb);
                self.b.switch_to(p_bb);
                let dv = compute_dim(self, dim_e);
                self.b.store_local(res_s, dv, StoreKind::I64);
                self.b.jmp(d_bb);
                self.b.switch_to(a_bb);
                let tv = compute_total(self);
                self.b.store_local(res_s, tv, StoreKind::I64);
                self.b.jmp(d_bb);
                self.b.switch_to(d_bb);
                self.b.load_local(res_s, LoadKind::I64)
            } else {
                compute_dim(self, dim_e)
            }
        } else {
            compute_total(self)
        };
        if let Some(ob) = owned_buf {
            self.emit_free_array_temp(desc_ptr, ob, &arr_e.ty);
        }
        self.coerce_rval_base(RVal::Scalar(res), BaseType::INT8, res_ty.base)
    }

    pub(super) fn eval_shape(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
        let Some(Some(arr_e)) = args.first() else {
            return RVal::Scalar(self.b.imm(0));
        };
        let esz = self.m.hir.types.base_size_of(res_ty.base).max(1) as i64;
        if arr_e.ty.is_scalar() {
            let rv = self.eval_expr(arr_e);
            self.emit_cleanup_scalar_rval(&rv);
            let esz_v = self.b.imm(esz);
            let buf = self.emit_malloc(esz_v);
            let z = self.b.imm(0);
            return self.make_1d_desc(buf, z, esz);
        }
        let rank = arr_e.ty.rank();
        let RVal::Array {
            desc_ptr,
            owned_buf,
        } = self.eval_expr(arr_e)
        else {
            return RVal::Scalar(self.b.imm(0));
        };
        let (_, sk, _, _, _) = load_store_for_scalar(res_ty.base);
        if arr_e.ty.is_assumed_rank() {
            let rk = self.desc_load_i64(desc_ptr, DESC_OFF_RANK);
            let alloc_cnt = self.clamp_min_i64(rk, 1);
            let nbytes = self.b.binop_imm(BinOp::Mul, alloc_cnt, esz);
            let buf = self.emit_malloc(nbytes);
            let idx_s = self.b.alloc_synthetic_local();
            let zero = self.b.imm(0);
            self.b.store_local(idx_s, zero, StoreKind::I64);
            let hdr_bb = self.b.new_block();
            let body_bb = self.b.new_block();
            let exit_bb = self.b.new_block();
            self.b.jmp(hdr_bb);
            self.b.switch_to(hdr_bb);
            let iv = self.b.load_local(idx_s, LoadKind::I64);
            let cond = self.b.binop(BinOp::Lt, iv, rk);
            self.b.branch_nonzero(cond, body_bb, exit_bb);
            self.b.switch_to(body_bb);
            let d_scaled = self.b.binop_imm(BinOp::Mul, iv, DESC_DIM_BYTES as i64);
            let off = self
                .b
                .binop_imm(BinOp::Add, d_scaled, DESC_HEADER_BYTES as i64 + 8);
            let ep = self.b.binop(BinOp::Add, desc_ptr, off);
            let ex = self.b.load(ep, LoadKind::I64);
            let boff = self.b.binop_imm(BinOp::Mul, iv, esz);
            let dp = self.b.binop(BinOp::Add, buf, boff);
            self.b.store(dp, ex, sk);
            let nxt_i = self.b.binop_imm(BinOp::Add, iv, 1);
            self.b.store_local(idx_s, nxt_i, StoreKind::I64);
            self.b.jmp(hdr_bb);
            self.b.switch_to(exit_bb);
            if let Some(ob) = owned_buf {
                self.emit_free_array_temp(desc_ptr, ob, &arr_e.ty);
            }
            return self.make_1d_desc(buf, rk, esz);
        }
        let nbytes = self.b.imm((rank.max(1) as i64) * esz);
        let buf = self.emit_malloc(nbytes);
        for d in 0..rank {
            let ex = self.desc_load_i64(desc_ptr, desc_dim_extent_off(d));
            let dp = self.b.binop_imm(BinOp::Add, buf, (d as i64) * esz);
            self.b.store(dp, ex, sk);
        }
        if let Some(ob) = owned_buf {
            self.emit_free_array_temp(desc_ptr, ob, &arr_e.ty);
        }
        let rk_v = self.b.imm(rank as i64);
        self.make_1d_desc(buf, rk_v, esz)
    }

    pub(super) fn compute_dim_bound(
        &mut self,
        lo: ValueId,
        ex: ValueId,
        is_upper: bool,
    ) -> ValueId {
        let out_s = self.b.alloc_synthetic_local();
        let empty_val = self.b.imm(if is_upper { 0 } else { 1 });
        self.b.store_local(out_s, empty_val, StoreKind::I64);
        let non_empty = self.b.binop_imm(BinOp::Gt, ex, 0);
        let nz_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(non_empty, nz_bb, done_bb);
        self.b.switch_to(nz_bb);
        let v = if is_upper {
            let s = self.b.binop(BinOp::Add, lo, ex);
            self.b.binop_imm(BinOp::Sub, s, 1)
        } else {
            lo
        };
        self.b.store_local(out_s, v, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        self.b.load_local(out_s, LoadKind::I64)
    }

    pub(super) fn eval_bound(
        &mut self,
        args: &[Option<HirExpr>],
        is_upper: bool,
        res_ty: &FType,
    ) -> RVal {
        let Some(Some(arr_e)) = args.first() else {
            return RVal::Scalar(self.b.imm(1));
        };
        let RVal::Array {
            desc_ptr,
            owned_buf,
        } = self.eval_expr(arr_e)
        else {
            return RVal::Scalar(self.b.imm(1));
        };
        let rank = arr_e.ty.rank();
        let force_one_lower = matches!(arr_e.kind, HirExprKind::Call { .. });
        let is_assumed_size = !is_upper
            && !force_one_lower
            && arr_e
                .ty
                .array
                .as_ref()
                .is_some_and(|a| a.kind == ArrayKind::AssumedSize);
        if let Some(Some(dim_e)) = args.get(1) {
            let d = self.eval_scalar_i64(dim_e);
            let d0 = self.b.binop_imm(BinOp::Sub, d, 1);
            let d_scaled = self.b.binop_imm(BinOp::Mul, d0, DESC_DIM_BYTES as i64);
            let dim_base = self
                .b
                .binop_imm(BinOp::Add, d_scaled, DESC_HEADER_BYTES as i64);
            let lo_p = self.b.binop(BinOp::Add, desc_ptr, dim_base);
            let lo = if force_one_lower {
                self.b.imm(1)
            } else {
                self.b.load(lo_p, LoadKind::I64)
            };
            let ex_p = self.b.binop_imm(BinOp::Add, lo_p, 8);
            let ex = self.b.load(ex_p, LoadKind::I64);
            let eff_ex = if is_assumed_size {
                let is_last = self.b.binop_imm(BinOp::Eq, d, rank as i64);
                self.b.binop(BinOp::Or, ex, is_last)
            } else {
                ex
            };
            let out = self.compute_dim_bound(lo, eff_ex, is_upper);
            if let Some(ob) = owned_buf {
                self.emit_free_array_temp(desc_ptr, ob, &arr_e.ty);
            }
            return self.coerce_rval_base(RVal::Scalar(out), BaseType::INT8, res_ty.base);
        }
        let esz = self.m.hir.types.base_size_of(res_ty.base).max(1) as i64;
        let (_, sk, _, _, _) = load_store_for_scalar(res_ty.base);
        if arr_e.ty.is_assumed_rank() {
            let rk = self.desc_load_i64(desc_ptr, DESC_OFF_RANK);
            let alloc_cnt = self.clamp_min_i64(rk, 1);
            let nb = self.b.binop_imm(BinOp::Mul, alloc_cnt, esz);
            let buf = self.emit_malloc(nb);
            let idx_s = self.b.alloc_synthetic_local();
            let zero = self.b.imm(0);
            self.b.store_local(idx_s, zero, StoreKind::I64);
            let hdr_bb = self.b.new_block();
            let body_bb = self.b.new_block();
            let exit_bb = self.b.new_block();
            self.b.jmp(hdr_bb);
            self.b.switch_to(hdr_bb);
            let iv = self.b.load_local(idx_s, LoadKind::I64);
            let cond = self.b.binop(BinOp::Lt, iv, rk);
            self.b.branch_nonzero(cond, body_bb, exit_bb);
            self.b.switch_to(body_bb);
            let d_scaled = self.b.binop_imm(BinOp::Mul, iv, DESC_DIM_BYTES as i64);
            let dim_base = self
                .b
                .binop_imm(BinOp::Add, d_scaled, DESC_HEADER_BYTES as i64);
            let lo_p = self.b.binop(BinOp::Add, desc_ptr, dim_base);
            let lo = self.b.load(lo_p, LoadKind::I64);
            let ex_p = self.b.binop_imm(BinOp::Add, lo_p, 8);
            let ex = self.b.load(ex_p, LoadKind::I64);
            let val = self.compute_dim_bound(lo, ex, is_upper);
            let boff = self.b.binop_imm(BinOp::Mul, iv, esz);
            let dp = self.b.binop(BinOp::Add, buf, boff);
            self.b.store(dp, val, sk);
            let nxt_i = self.b.binop_imm(BinOp::Add, iv, 1);
            self.b.store_local(idx_s, nxt_i, StoreKind::I64);
            self.b.jmp(hdr_bb);
            self.b.switch_to(exit_bb);
            if let Some(ob) = owned_buf {
                self.emit_free_array_temp(desc_ptr, ob, &arr_e.ty);
            }
            return self.make_1d_desc(buf, rk, esz);
        }
        let nb = self.b.imm((rank.max(1) as i64) * esz);
        let buf = self.emit_malloc(nb);
        for d in 0..rank {
            let lo = if force_one_lower {
                self.b.imm(1)
            } else {
                self.desc_load_i64(desc_ptr, desc_dim_lower_off(d))
            };
            let val = if is_assumed_size && d + 1 == rank {
                lo
            } else {
                let ex = self.desc_load_i64(desc_ptr, desc_dim_extent_off(d));
                self.compute_dim_bound(lo, ex, is_upper)
            };
            let dp = self.b.binop_imm(BinOp::Add, buf, (d as i64) * esz);
            self.b.store(dp, val, sk);
        }
        if let Some(ob) = owned_buf {
            self.emit_free_array_temp(desc_ptr, ob, &arr_e.ty);
        }
        let rk_v = self.b.imm(rank as i64);
        self.make_1d_desc(buf, rk_v, esz)
    }

    pub(super) fn eval_rank(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
        let Some(Some(a)) = args.first() else {
            return RVal::Scalar(self.b.imm(0));
        };
        let raw = if a.ty.is_assumed_rank() {
            if let RVal::Array {
                desc_ptr,
                owned_buf,
            } = self.eval_expr(a)
            {
                let rk = self.desc_load_i64(desc_ptr, DESC_OFF_RANK);
                if let Some(ob) = owned_buf {
                    self.emit_free_array_temp(desc_ptr, ob, &a.ty);
                }
                rk
            } else {
                self.b.imm(0)
            }
        } else {
            self.b.imm(a.ty.rank() as i64)
        };
        self.coerce_rval_base(RVal::Scalar(raw), BaseType::INT8, res_ty.base)
    }

    pub(super) fn eval_storage_size(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
        let Some(Some(a)) = args.first() else {
            return RVal::Scalar(self.b.imm(0));
        };
        let bits = if a.ty.base.is_character() {
            let RVal::Scalar(bytes) = self.eval_len(args, &FType::scalar(BaseType::INT8)) else {
                return RVal::Scalar(self.b.imm(0));
            };
            self.b.binop_imm(BinOp::Mul, bytes, 8)
        } else {
            let bytes = self.m.hir.types.base_size_of(a.ty.base) as i64;
            self.b.imm(bytes.saturating_mul(8))
        };
        self.coerce_rval_base(RVal::Scalar(bits), BaseType::INT8, res_ty.base)
    }
}
