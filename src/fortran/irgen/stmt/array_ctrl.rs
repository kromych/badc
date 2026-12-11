//! Array control constructs: `WHERE`, `FORALL`, implied-DO loops, and lazy `WHERE` fusion.

use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use crate::c5::codegen::CallConv;
use crate::c5::ir::{BinOp, FpMask, LoadKind, StoreKind, ValueId};

use crate::fortran::hir::*;
use crate::fortran::types::*;

use super::super::expr::{RVal, VecSubMatch, is_null_intrinsic_expr};
use super::super::load_store_for_scalar;
use super::super::runtime::ensure_str_copy;
use super::assign::ScalarSnapClean;
use super::{FuncIrGen, collect_hir_expr_local_refs};

impl<'a, 'm> FuncIrGen<'a, 'm> {
    pub(super) fn lower_where(
        &mut self,
        mask: &HirExpr,
        then_body: &[HirStmt],
        else_wheres: &[(Option<HirExpr>, Vec<HirStmt>)],
    ) {
        self.lower_where_nested(mask, then_body, else_wheres, None);
    }

    pub(crate) fn eval_where_expr(
        &mut self,
        expr: &HirExpr,
        mask: Option<(ValueId, LoadKind)>,
    ) -> RVal {
        if let Some((mdesc, mlk)) = mask {
            if let HirExprKind::Call {
                callee,
                args,
                is_elemental: true,
                ret_is_pointer,
                ..
            } = &expr.kind
            {
                return self.eval_elemental_call_masked(
                    callee,
                    args,
                    &expr.ty,
                    *ret_is_pointer,
                    mask,
                );
            }
            if expr.ty.is_array()
                && self.is_lazy_where_expr(expr, expr.ty.rank())
                && !matches!(
                    expr.ty.base,
                    BaseType::Character(CharLen::Dynamic | CharLen::Assumed | CharLen::Deferred)
                )
            {
                let rank = expr.ty.rank();
                let lbase = expr.ty.base;
                let (tdesc, tbuf) = self.alloc_temp_array_like(
                    mdesc,
                    rank,
                    lbase,
                    self.m.hir.types.type_has_allocatable(&expr.ty),
                );
                let l_esz = self.load_desc_elem_size(tdesc);
                self.lower_masked_lazy_rhs(tdesc, lbase, l_esz, expr, mdesc, mlk, rank);
                return RVal::Array {
                    desc_ptr: tdesc,
                    owned_buf: Some(tbuf),
                };
            }
            if expr.ty.is_array()
                && let HirExprKind::IntrinsicCall { kind, args, .. } = &expr.kind
                && is_elemental_where_intrinsic(*kind)
            {
                return self.eval_elemental_intrinsic(*kind, args, &expr.ty, mask);
            }
            if expr.ty.is_array()
                && let HirExprKind::Binary { op, lhs, rhs } = &expr.kind
            {
                return self.eval_array_binary(op, lhs, rhs, &expr.ty, mask);
            }
        }
        self.eval_expr(expr)
    }

    pub(super) fn lower_where_nested(
        &mut self,
        mask: &HirExpr,
        then_body: &[HirStmt],
        else_wheres: &[(Option<HirExpr>, Vec<HirStmt>)],
        outer_mask: Option<(ValueId, BaseType)>,
    ) {
        let rank = mask.ty.rank();
        // Compute effective active mask for the WHERE branch (intersected with any outer WHERE mask).
        // Under an outer control mask, evaluate lazy mask expressions only on active elements.
        let (mask_desc, mask_buf) = if let Some((om_desc, om_base)) = outer_mask
            && self.is_lazy_where_expr(mask, rank)
        {
            let (md, mb) = self.alloc_zero_temp_array(om_desc, rank, BaseType::LOGICAL4);
            let (om_lk, _, _, _, _) = load_store_for_scalar(om_base);
            let log4_esz = self.b.imm(4);
            self.lower_masked_lazy_rhs(
                md,
                BaseType::LOGICAL4,
                log4_esz,
                mask,
                om_desc,
                om_lk,
                rank,
            );
            (md, mb)
        } else {
            let om_arg = outer_mask.map(|(om_desc, om_base)| {
                let (om_lk, _, _, _, _) = load_store_for_scalar(om_base);
                (om_desc, om_lk)
            });
            let RVal::Array {
                desc_ptr: mdesc,
                owned_buf: mown,
            } = self.eval_where_expr(mask, om_arg)
            else {
                return;
            };
            let mbase = mask.ty.base;
            let (mlk, _, _, _, _) = load_store_for_scalar(mbase);
            let (md, mb) = self.alloc_zero_temp_array(mdesc, rank, BaseType::LOGICAL4);
            if let Some((om_desc, om_base)) = outer_mask {
                let (om_lk, _, _, _, _) = load_store_for_scalar(om_base);
                self.emit_array_zip3(md, mdesc, om_desc, rank, |this, dptr, mptr, optr| {
                    let mv = this.b.load(mptr, mlk);
                    let ov = this.b.load(optr, om_lk);
                    let mb = this.b.binop_imm(BinOp::Ne, mv, 0);
                    let ob = this.b.binop_imm(BinOp::Ne, ov, 0);
                    let both = this.b.binop(BinOp::And, mb, ob);
                    this.b.store(dptr, both, StoreKind::I32);
                });
            } else {
                self.emit_array_zip2(md, mdesc, rank, |this, dptr, mptr| {
                    let mv = this.b.load(mptr, mlk);
                    let mb = this.b.binop_imm(BinOp::Ne, mv, 0);
                    this.b.store(dptr, mb, StoreKind::I32);
                });
            }
            if let Some(ob) = mown {
                self.emit_free(ob);
            }
            (md, mb)
        };

        // Track elements already matched by an earlier branch of this WHERE construct.
        let (done_desc, done_buf) = self.alloc_zero_temp_array(mask_desc, rank, BaseType::LOGICAL4);

        for s in then_body {
            self.lower_masked_stmt(s, mask_desc, BaseType::LOGICAL4, rank);
        }
        // Mark WHERE-branch elements as done ONCE after the entire branch (even if empty).
        self.emit_array_zip2(done_desc, mask_desc, rank, |this, dptr, mptr| {
            let mv = this.b.load(mptr, LoadKind::I32);
            let dv = this.b.load(dptr, LoadKind::I32);
            let comb = this.b.binop(BinOp::Or, dv, mv);
            this.b.store(dptr, comb, StoreKind::I32);
        });

        for (ew_mask, ew_body) in else_wheres {
            let (eff_desc, eff_buf) =
                self.alloc_zero_temp_array(mask_desc, rank, BaseType::LOGICAL4);
            let mut apply_outer_mask = true;
            if let Some(em) = ew_mask {
                let is_lazy = self.is_lazy_where_expr(em, rank);
                let is_elem_call = matches!(
                    em.kind,
                    HirExprKind::Call {
                        is_elemental: true,
                        ..
                    }
                );
                if is_lazy || is_elem_call {
                    let (pend_desc, pend_buf) =
                        self.alloc_zero_temp_array(mask_desc, rank, BaseType::LOGICAL4);
                    if let Some((om_desc, om_base)) = outer_mask {
                        let (om_lk, _, _, _, _) = load_store_for_scalar(om_base);
                        self.emit_array_zip3(
                            pend_desc,
                            done_desc,
                            om_desc,
                            rank,
                            |this, outp, dp, optr| {
                                let dv = this.b.load(dp, LoadKind::I32);
                                let ov = this.b.load(optr, om_lk);
                                let not_d = this.b.binop_imm(BinOp::Eq, dv, 0);
                                let ob = this.b.binop_imm(BinOp::Ne, ov, 0);
                                let pend = this.b.binop(BinOp::And, not_d, ob);
                                this.b.store(outp, pend, StoreKind::I32);
                            },
                        );
                    } else {
                        self.emit_array_zip2(pend_desc, done_desc, rank, |this, outp, dp| {
                            let dv = this.b.load(dp, LoadKind::I32);
                            let not_d = this.b.binop_imm(BinOp::Eq, dv, 0);
                            this.b.store(outp, not_d, StoreKind::I32);
                        });
                    }
                    if is_lazy {
                        let log4_esz = self.b.imm(4);
                        self.lower_masked_lazy_rhs(
                            eff_desc,
                            BaseType::LOGICAL4,
                            log4_esz,
                            em,
                            pend_desc,
                            LoadKind::I32,
                            rank,
                        );
                    } else if let RVal::Array {
                        desc_ptr: ed,
                        owned_buf: eo,
                    } = self.eval_where_expr(em, Some((pend_desc, LoadKind::I32)))
                    {
                        let (elk, _, _, _, _) = load_store_for_scalar(em.ty.base);
                        self.emit_array_zip3(
                            eff_desc,
                            ed,
                            pend_desc,
                            rank,
                            |this, outp, ep, pp| {
                                let ev = this.b.load(ep, elk);
                                let pv = this.b.load(pp, LoadKind::I32);
                                let eb = this.b.binop_imm(BinOp::Ne, ev, 0);
                                let take = this.b.binop(BinOp::And, eb, pv);
                                this.b.store(outp, take, StoreKind::I32);
                            },
                        );
                        if let Some(ob) = eo {
                            self.emit_free(ob);
                        }
                    }
                    self.emit_free(pend_buf);
                    apply_outer_mask = false;
                } else {
                    let RVal::Array {
                        desc_ptr: ed,
                        owned_buf: eo,
                    } = self.eval_expr(em)
                    else {
                        self.emit_free(eff_buf);
                        continue;
                    };
                    let (elk, _, _, _, _) = load_store_for_scalar(em.ty.base);
                    self.emit_array_zip3(eff_desc, ed, done_desc, rank, |this, outp, ep, dp| {
                        let ev = this.b.load(ep, elk);
                        let dv = this.b.load(dp, LoadKind::I32);
                        let eb = this.b.binop_imm(BinOp::Ne, ev, 0);
                        let not_d = this.b.binop_imm(BinOp::Eq, dv, 0);
                        let take = this.b.binop(BinOp::And, eb, not_d);
                        this.b.store(outp, take, StoreKind::I32);
                    });
                    if let Some(ob) = eo {
                        self.emit_free(ob);
                    }
                }
            } else {
                self.emit_array_zip2(eff_desc, done_desc, rank, |this, outp, dp| {
                    let dv = this.b.load(dp, LoadKind::I32);
                    let not_d = this.b.binop_imm(BinOp::Eq, dv, 0);
                    this.b.store(outp, not_d, StoreKind::I32);
                });
            }
            if apply_outer_mask && let Some((om_desc, om_base)) = outer_mask {
                let (om_lk, _, _, _, _) = load_store_for_scalar(om_base);
                self.emit_array_zip2(eff_desc, om_desc, rank, |this, outp, optr| {
                    let cur = this.b.load(outp, LoadKind::I32);
                    let ov = this.b.load(optr, om_lk);
                    let ob = this.b.binop_imm(BinOp::Ne, ov, 0);
                    let both = this.b.binop(BinOp::And, cur, ob);
                    this.b.store(outp, both, StoreKind::I32);
                });
            }

            for s in ew_body {
                self.lower_masked_stmt(s, eff_desc, BaseType::LOGICAL4, rank);
            }
            self.emit_array_zip2(done_desc, eff_desc, rank, |this, dptr, ep| {
                let ev = this.b.load(ep, LoadKind::I32);
                let dv = this.b.load(dptr, LoadKind::I32);
                let comb = this.b.binop(BinOp::Or, dv, ev);
                this.b.store(dptr, comb, StoreKind::I32);
            });
            self.emit_free(eff_buf);
        }
        self.emit_free(mask_buf);
        self.emit_free(done_buf);
    }

    pub(super) fn lower_masked_stmt(
        &mut self,
        stmt: &HirStmt,
        mask_desc: ValueId,
        mask_base: BaseType,
        rank: usize,
    ) {
        if let HirStmtKind::Where {
            mask,
            then_body,
            else_wheres,
        } = &stmt.kind
        {
            self.lower_where_nested(mask, then_body, else_wheres, Some((mask_desc, mask_base)));
            return;
        }
        let (mlk, _, _, _, _) = load_store_for_scalar(mask_base);
        if let HirStmtKind::Call {
            callee,
            args,
            is_elemental: true,
            ..
        } = &stmt.kind
        {
            self.eval_elemental_call_masked(
                callee,
                args,
                &FType::scalar(BaseType::Void),
                false,
                Some((mask_desc, mlk)),
            );
            return;
        }
        let HirStmtKind::Assign { lhs, rhs } = &stmt.kind else {
            return;
        };
        let lbase = lhs.ty.base;

        // Vector-subscripted LHS inside WHERE: scatter masked elements directly into base.
        if let Some(vm) = self.find_vector_subscript(lhs) {
            if rhs.ty.is_scalar() {
                let m_esz = self.load_desc_elem_size(mask_desc);
                let m_cur_s = self.b.alloc_synthetic_local();
                let m_base_p = self.b.load(mask_desc, LoadKind::I64);
                self.b.store_local(m_cur_s, m_base_p, StoreKind::I64);
                let rv_raw = self.eval_expr(rhs);
                let rv = self.coerce_rval_base(rv_raw, rhs.ty.base, lbase);
                let (rv, rv_clean) = self.snapshot_scalar_rval(rv);
                let Some(sec) = self.prepare_vector_section(&vm, true) else {
                    self.cleanup_scalar_snap(rv_clean);
                    return;
                };
                let l_esz = sec.esz;
                self.emit_vector_section_loop(&sec.dims, sec.base_ptr, |this, lptr| {
                    let mp = this.b.load_local(m_cur_s, LoadKind::I64);
                    let mv = this.b.load(mp, mlk);
                    let nmp = this.b.binop(BinOp::Add, mp, m_esz);
                    this.b.store_local(m_cur_s, nmp, StoreKind::I64);
                    let do_bb = this.b.new_block();
                    let skip_bb = this.b.new_block();
                    this.b.branch_nonzero(mv, do_bb, skip_bb);
                    this.b.switch_to(do_bb);
                    this.store_rval_to_ptr(lptr, &rv, lbase, Some(l_esz));
                    this.b.jmp(skip_bb);
                    this.b.switch_to(skip_bb);
                });
                self.free_vector_section(sec);
                self.cleanup_scalar_snap(rv_clean);
            } else if self.is_lazy_where_expr(rhs, rank) {
                let Some(sec) = self.prepare_vector_section(&vm, true) else {
                    return;
                };
                let l_esz = sec.esz;
                let (tdesc, tbuf) = self.alloc_temp_array_like_esz(
                    mask_desc,
                    rank,
                    l_esz,
                    self.m.hir.types.type_has_allocatable(&lhs.ty),
                );
                self.lower_masked_lazy_rhs(tdesc, lbase, l_esz, rhs, mask_desc, mlk, rank);
                self.emit_scatter_desc_to_vector_section(
                    sec,
                    tdesc,
                    lbase,
                    lbase,
                    Some((mask_desc, mlk)),
                );
                self.emit_free_array_temp(tdesc, tbuf, &lhs.ty);
            } else {
                let RVal::Array {
                    desc_ptr: rdesc,
                    owned_buf: rown,
                } = self.eval_where_expr(rhs, Some((mask_desc, mlk)))
                else {
                    return;
                };
                let rbase = rhs.ty.base;
                let (src_desc, tmp) = if let Some(ob) = rown {
                    (rdesc, ob)
                } else {
                    self.clone_array_to_temp(rdesc, rank, rbase)
                };
                if let Some(sec) = self.prepare_vector_section(&vm, true) {
                    self.emit_scatter_desc_to_vector_section(
                        sec,
                        src_desc,
                        rbase,
                        lbase,
                        Some((mask_desc, mlk)),
                    );
                }
                self.emit_free_array_temp(src_desc, tmp, &rhs.ty);
            }
            return;
        }

        let RVal::Array {
            desc_ptr: ldesc,
            owned_buf: lown,
        } = self.eval_expr(lhs)
        else {
            return;
        };
        let l_esz = self.load_desc_elem_size(ldesc);

        if rhs.ty.is_scalar() {
            let rv_raw = self.eval_expr(rhs);
            let rv = self.coerce_rval_base(rv_raw, rhs.ty.base, lbase);
            let (rv, rv_clean) = self.snapshot_scalar_rval(rv);
            self.emit_array_zip2(ldesc, mask_desc, rank, |this, lptr, mptr| {
                let mv = this.b.load(mptr, mlk);
                let do_bb = this.b.new_block();
                let skip_bb = this.b.new_block();
                this.b.branch_nonzero(mv, do_bb, skip_bb);
                this.b.switch_to(do_bb);
                this.store_rval_to_ptr(lptr, &rv, lbase, Some(l_esz));
                this.b.jmp(skip_bb);
                this.b.switch_to(skip_bb);
            });
            self.cleanup_scalar_snap(rv_clean);
        } else if self.is_lazy_where_expr(rhs, rank) {
            self.lower_masked_lazy_rhs(ldesc, lbase, l_esz, rhs, mask_desc, mlk, rank);
        } else {
            let RVal::Array {
                desc_ptr: rdesc,
                owned_buf: rown,
            } = self.eval_where_expr(rhs, Some((mask_desc, mlk)))
            else {
                if let Some(ob) = lown {
                    self.emit_free_array_temp(ldesc, ob, &lhs.ty);
                }
                return;
            };
            let rbase = rhs.ty.base;
            let r_esz = self.load_desc_elem_size(rdesc);
            let (src_desc, tmp) = if rown.is_none() {
                let (td, tb) = self.clone_array_to_temp(rdesc, rank, rbase);
                (td, Some(tb))
            } else {
                (rdesc, None)
            };
            self.emit_array_zip3(
                ldesc,
                src_desc,
                mask_desc,
                rank,
                |this, lptr, rptr, mptr| {
                    let mv = this.b.load(mptr, mlk);
                    let do_bb = this.b.new_block();
                    let skip_bb = this.b.new_block();
                    this.b.branch_nonzero(mv, do_bb, skip_bb);
                    this.b.switch_to(do_bb);
                    let rv = this.load_rval_from_ptr(rptr, rbase, Some(r_esz));
                    let rv = this.coerce_rval_base(rv, rbase, lbase);
                    this.store_rval_to_ptr(lptr, &rv, lbase, Some(l_esz));
                    this.b.jmp(skip_bb);
                    this.b.switch_to(skip_bb);
                },
            );
            if let Some(tb) = tmp {
                self.emit_free_array_temp(src_desc, tb, &rhs.ty);
            }
            if let Some(ob) = rown {
                self.emit_free_array_temp(rdesc, ob, &rhs.ty);
            }
        }
        if let Some(ob) = lown {
            self.emit_free_array_temp(ldesc, ob, &lhs.ty);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn lower_masked_lazy_rhs(
        &mut self,
        ldesc: ValueId,
        lbase: BaseType,
        l_esz: ValueId,
        rhs: &HirExpr,
        mask_desc: ValueId,
        mlk: LoadKind,
        rank: usize,
    ) {
        enum LazyLeaf {
            Scalar(RVal),
            Array {
                base_ptr: ValueId,
                strides: Vec<ValueId>,
                esz: ValueId,
                base: BaseType,
            },
        }
        let mut leaf_exprs: Vec<&HirExpr> = Vec::new();
        self.collect_lazy_leaves(rhs, rank, &mut leaf_exprs);

        let mut leaves: Vec<LazyLeaf> = Vec::with_capacity(leaf_exprs.len());
        let mut to_free_arrays: Vec<(ValueId, ValueId, FType)> = Vec::new();
        let mut scalar_cleans: Vec<ScalarSnapClean> = Vec::new();
        for le in leaf_exprs {
            if le.ty.is_array() {
                if let RVal::Array {
                    desc_ptr,
                    owned_buf,
                } = self.eval_where_expr(le, Some((mask_desc, mlk)))
                {
                    let (src_desc, owned) = if let Some(ob) = owned_buf {
                        (desc_ptr, ob)
                    } else {
                        self.clone_array_to_temp(desc_ptr, rank, le.ty.base)
                    };
                    to_free_arrays.push((src_desc, owned, le.ty.clone()));
                    let bp = self.b.load(src_desc, LoadKind::I64);
                    let esz = self.load_desc_elem_size(src_desc);
                    let strides: Vec<ValueId> = (0..rank)
                        .map(|d| self.desc_load_i64(src_desc, desc_dim_stride_off(d)))
                        .collect();
                    leaves.push(LazyLeaf::Array {
                        base_ptr: bp,
                        strides,
                        esz,
                        base: le.ty.base,
                    });
                } else {
                    leaves.push(LazyLeaf::Scalar(RVal::Scalar(self.b.imm(0))));
                }
            } else {
                let raw_rv = self.eval_expr(le);
                let (rv, rv_clean) = self.snapshot_scalar_rval(raw_rv);
                scalar_cleans.push(rv_clean);
                leaves.push(LazyLeaf::Scalar(rv));
            }
        }

        let l_base_p = self.b.load(ldesc, LoadKind::I64);
        let m_base_p = self.b.load(mask_desc, LoadKind::I64);
        let extents: Vec<ValueId> = (0..rank)
            .map(|d| self.desc_load_i64(ldesc, desc_dim_extent_off(d)))
            .collect();
        let l_strides: Vec<ValueId> = (0..rank)
            .map(|d| self.desc_load_i64(ldesc, desc_dim_stride_off(d)))
            .collect();
        let m_strides: Vec<ValueId> = (0..rank)
            .map(|d| self.desc_load_i64(mask_desc, desc_dim_stride_off(d)))
            .collect();

        fn eval_tree(
            this: &mut FuncIrGen<'_, '_>,
            e: &HirExpr,
            rank: usize,
            leaves: &[LazyLeaf],
            cur_ptrs: &[Option<ValueId>],
            cursor: &mut usize,
        ) -> RVal {
            if !this.is_lazy_where_expr(e, rank) {
                let idx = *cursor;
                *cursor += 1;
                return match &leaves[idx] {
                    LazyLeaf::Scalar(rv) => rv.clone(),
                    LazyLeaf::Array { esz, base, .. } => {
                        let p = cur_ptrs[idx].expect("array leaf ptr");
                        this.load_rval_from_ptr(p, *base, Some(*esz))
                    }
                };
            }
            match &e.kind {
                HirExprKind::Cast {
                    expr: inner,
                    target_base,
                } => {
                    let v = eval_tree(this, inner, rank, leaves, cur_ptrs, cursor);
                    this.coerce_rval_base(v, inner.ty.base, *target_base)
                }
                HirExprKind::Unary { op, expr: inner } => {
                    let v = eval_tree(this, inner, rank, leaves, cur_ptrs, cursor);
                    this.eval_scalar_unary(op, v, inner.ty.base)
                }
                HirExprKind::Binary { op, lhs, rhs } => {
                    let lv = eval_tree(this, lhs, rank, leaves, cur_ptrs, cursor);
                    let rv = eval_tree(this, rhs, rank, leaves, cur_ptrs, cursor);
                    this.apply_scalar_binary(op, lv, lhs.ty.base, rv, rhs.ty.base, e.ty.base)
                }
                HirExprKind::IntrinsicCall { kind, args, .. } => {
                    let vals: Vec<Option<(RVal, BaseType)>> = args
                        .iter()
                        .map(|a| {
                            a.as_ref().map(|ae| {
                                (
                                    eval_tree(this, ae, rank, leaves, cur_ptrs, cursor),
                                    ae.ty.base,
                                )
                            })
                        })
                        .collect();
                    this.apply_scalar_intrinsic(*kind, &vals, e.ty.base)
                }
                HirExprKind::Call {
                    callee,
                    args,
                    is_elemental: true,
                    ret_is_pointer,
                    ..
                } => {
                    let mut eval_args: Vec<(Option<RVal>, &HirCallArg)> =
                        Vec::with_capacity(args.len());
                    for a in args {
                        match a {
                            HirCallArg::Absent { .. } => eval_args.push((None, a)),
                            HirCallArg::Expr { expr: ae, .. } => {
                                let v = eval_tree(this, ae, rank, leaves, cur_ptrs, cursor);
                                eval_args.push((Some(v), a));
                            }
                        }
                    }
                    let res =
                        this.emit_scalar_rval_call(callee, &eval_args, e.ty.base, *ret_is_pointer);
                    for (rv_opt, _) in &eval_args {
                        if let Some(rv) = rv_opt {
                            this.emit_cleanup_scalar_rval(rv);
                        }
                    }
                    res
                }
                _ => RVal::Scalar(this.b.imm(0)),
            }
        }

        if rank > 0 {
            let mut loop_bases: Vec<ValueId> = alloc::vec![l_base_p, m_base_p];
            let mut loop_strides: Vec<&[ValueId]> =
                alloc::vec![l_strides.as_slice(), m_strides.as_slice()];
            let mut leaf_streams: Vec<Option<usize>> = Vec::with_capacity(leaves.len());
            for lf in &leaves {
                if let LazyLeaf::Array {
                    base_ptr, strides, ..
                } = lf
                {
                    let idx = loop_bases.len();
                    loop_bases.push(*base_ptr);
                    loop_strides.push(strides.as_slice());
                    leaf_streams.push(Some(idx));
                } else {
                    leaf_streams.push(None);
                }
            }
            self.emit_nd_strided_loop(&extents, &loop_bases, &loop_strides, |this, ptrs| {
                let clp = ptrs[0];
                let cmp = ptrs[1];
                let cptrs: Vec<Option<ValueId>> =
                    leaf_streams.iter().map(|os| os.map(|i| ptrs[i])).collect();
                let mv = this.b.load(cmp, mlk);
                let do_bb = this.b.new_block();
                let skip_bb = this.b.new_block();
                this.b.branch_nonzero(mv, do_bb, skip_bb);
                this.b.switch_to(do_bb);
                let sp = this.save_alloca_stack();
                let mut cur = 0usize;
                let rv = eval_tree(this, rhs, rank, &leaves, &cptrs, &mut cur);
                let rv = this.coerce_rval_base(rv, rhs.ty.base, lbase);
                this.store_rval_to_ptr(clp, &rv, lbase, Some(l_esz));
                this.emit_cleanup_scalar_rval(&rv);
                this.restore_alloca_stack(sp);
                this.b.jmp(skip_bb);
                this.b.switch_to(skip_bb);
            });
        }
        for (d, ob, ty) in to_free_arrays {
            self.emit_free_array_temp(d, ob, &ty);
        }
        for sc in scalar_cleans {
            self.cleanup_scalar_snap(sc);
        }
    }

    pub(crate) fn emit_implied_do_loop(
        &mut self,
        var: LocalId,
        start: &HirExpr,
        end: &HirExpr,
        step: Option<&HirExpr>,
        mut body: impl FnMut(&mut Self),
    ) {
        let s_val = self.eval_scalar_i64(start);
        let e_val = self.eval_scalar_i64(end);
        let st_val = step
            .map(|e| self.eval_scalar_i64(e))
            .unwrap_or_else(|| self.b.imm(1));
        let trip_slot = self.b.alloc_synthetic_local();
        let step_slot = self.b.alloc_synthetic_local();
        self.b.store_local(step_slot, st_val, StoreKind::I64);
        let trips = self.emit_trip_count_i64(s_val, e_val, st_val);
        self.b.store_local(trip_slot, trips, StoreKind::I64);
        self.store_local_i64(var, s_val);

        let loop_bb = self.b.new_block();
        let body_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.jmp(loop_bb);

        self.b.switch_to(loop_bb);
        let t = self.b.load_local(trip_slot, LoadKind::I64);
        let nz = self.b.binop_imm(BinOp::Ne, t, 0);
        self.b.branch_nonzero(nz, body_bb, done_bb);

        self.b.switch_to(body_bb);
        let bsp = self.save_alloca_stack();
        body(self);
        self.restore_alloca_stack(bsp);
        let cur = self.load_local_i64(var);
        let st = self.b.load_local(step_slot, LoadKind::I64);
        let next = self.b.binop(BinOp::Add, cur, st);
        self.store_local_i64(var, next);
        let t2 = self.b.load_local(trip_slot, LoadKind::I64);
        let nt = self.b.binop_imm(BinOp::Sub, t2, 1);
        self.b.store_local(trip_slot, nt, StoreKind::I64);
        self.b.jmp(loop_bb);

        self.b.switch_to(done_bb);
    }

    pub(super) fn lower_forall(
        &mut self,
        headers: &[HirForallTriplet],
        mask: Option<&HirExpr>,
        body: &[HirStmt],
    ) {
        // ISO Fortran 95/2003 7.5.4.2: evaluate all header bounds and optional mask once,
        // then each FORALL assignment evaluates RHS across the active index space before storing.
        let (eval_triplets, total_iters) = self.eval_forall_triplets(headers);
        let mask_buf = mask.map(|m| {
            let mbuf = self.emit_malloc(total_iters);
            let m_idx_s = self.b.alloc_synthetic_local();
            let z = self.b.imm(0);
            self.b.store_local(m_idx_s, z, StoreKind::I64);
            emit_nested_action(self, &eval_triplets, None, &mut |this| {
                let sp = this.save_alloca_stack();
                let cond = this.eval_cond_bool(m);
                this.restore_alloca_stack(sp);
                let mi = this.b.load_local(m_idx_s, LoadKind::I64);
                let mp = this.b.binop(BinOp::Add, mbuf, mi);
                this.b.store(mp, cond, StoreKind::I8);
                let nmi = this.b.binop_imm(BinOp::Add, mi, 1);
                this.b.store_local(m_idx_s, nmi, StoreKind::I64);
            });
            mbuf
        });
        let space = ForallSpace::Rect {
            triplets: &eval_triplets,
            mask_buf,
        };
        self.lower_forall_body(&space, total_iters, body);
        if let Some(mbuf) = mask_buf {
            self.emit_free(mbuf);
        }
    }

    fn eval_forall_triplets(
        &mut self,
        headers: &[HirForallTriplet],
    ) -> (Vec<EvalTriplet>, ValueId) {
        let mut total_iters = self.b.imm(1);
        let mut eval_triplets = Vec::with_capacity(headers.len());
        for h in headers {
            let s = self.eval_scalar_i64(&h.start);
            let e = self.eval_scalar_i64(&h.end);
            let st = h
                .step
                .as_ref()
                .map(|x| self.eval_scalar_i64(x))
                .unwrap_or_else(|| self.b.imm(1));
            let tc = self.emit_trip_count_i64(s, e, st);
            let start_s = self.b.alloc_synthetic_local();
            let step_s = self.b.alloc_synthetic_local();
            let trips_s = self.b.alloc_synthetic_local();
            self.b.store_local(start_s, s, StoreKind::I64);
            self.b.store_local(step_s, st, StoreKind::I64);
            self.b.store_local(trips_s, tc, StoreKind::I64);
            eval_triplets.push(EvalTriplet {
                var: h.var,
                start_s,
                step_s,
                trips_s,
            });
            total_iters = self.b.binop(BinOp::Mul, total_iters, tc);
        }
        (eval_triplets, total_iters)
    }

    fn load_snap_triplets(
        &mut self,
        inner_trips_buf: ValueId,
        oi: ValueId,
        h2: &[HirForallTriplet],
    ) -> (Vec<EvalTriplet>, ValueId) {
        let stride_rec = (h2.len() * 24) as i64;
        let base_off = self.b.binop_imm(BinOp::Mul, oi, stride_rec);
        let rec_p = self.b.binop(BinOp::Add, inner_trips_buf, base_off);
        let mut out = Vec::with_capacity(h2.len());
        let mut itot = self.b.imm(1);
        for (d, h) in h2.iter().enumerate() {
            let p0 = self.b.binop_imm(BinOp::Add, rec_p, (d * 24) as i64);
            let p1 = self.b.binop_imm(BinOp::Add, p0, 8);
            let p2 = self.b.binop_imm(BinOp::Add, p0, 16);
            let s = self.b.load(p0, LoadKind::I64);
            let st = self.b.load(p1, LoadKind::I64);
            let tc = self.b.load(p2, LoadKind::I64);
            let start_s = self.b.alloc_synthetic_local();
            let step_s = self.b.alloc_synthetic_local();
            let trips_s = self.b.alloc_synthetic_local();
            self.b.store_local(start_s, s, StoreKind::I64);
            self.b.store_local(step_s, st, StoreKind::I64);
            self.b.store_local(trips_s, tc, StoreKind::I64);
            out.push(EvalTriplet {
                var: h.var,
                start_s,
                step_s,
                trips_s,
            });
            itot = self.b.binop(BinOp::Mul, itot, tc);
        }
        (out, itot)
    }

    pub(super) fn lower_forall_scalar_assign(
        &mut self,
        lhs: &HirExpr,
        rhs: &HirExpr,
        max_iters: ValueId,
        run_gather: impl FnOnce(&mut Self, &mut dyn FnMut(&mut Self)),
    ) {
        let lbase = lhs.ty.base;
        let raw_esz = self.m.hir.types.base_size_of(lbase) as i64;
        let esz = raw_esz.max(1);
        let esz_v = self.b.imm(esz);
        let alloc_lhs = self.is_expr_allocatable(lhs) && lbase != BaseType::Procedure;
        let ptr_bytes = self.b.binop_imm(BinOp::Mul, max_iters, 8);
        let val_bytes = self.b.binop(BinOp::Mul, max_iters, esz_v);
        let ptrs_buf = self.emit_malloc(ptr_bytes);
        let vals_buf = self.emit_alloc_buf(val_bytes, lbase);
        let cnt_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(cnt_s, z, StoreKind::I64);
        let clen = lbase.is_character().then(|| self.b.imm(raw_esz));

        let mut gather_one = |this: &mut Self| {
            let sp = this.save_alloca_stack();
            let rv = this.eval_expr(rhs);
            let rv = this.coerce_rval_base(rv, rhs.ty.base, lbase);
            let lp = if alloc_lhs {
                this.eval_slot_addr(lhs)
            } else if lbase.is_character() {
                match this.eval_expr(lhs) {
                    RVal::Char { ptr, .. } => ptr,
                    _ => this.b.imm(0),
                }
            } else {
                this.eval_lvalue_ptr(lhs)
            };
            let idx = this.b.load_local(cnt_s, LoadKind::I64);
            let poff = this.b.binop_imm(BinOp::Mul, idx, 8);
            let pslot = this.b.binop(BinOp::Add, ptrs_buf, poff);
            this.b.store(pslot, lp, StoreKind::I64);
            let voff = this.b.binop(BinOp::Mul, idx, esz_v);
            let vslot = this.b.binop(BinOp::Add, vals_buf, voff);
            this.store_rval_to_ptr(vslot, &rv, lbase, clen);
            this.emit_cleanup_scalar_rval(&rv);
            let ni = this.b.binop_imm(BinOp::Add, idx, 1);
            this.b.store_local(cnt_s, ni, StoreKind::I64);
            this.restore_alloca_stack(sp);
        };
        run_gather(self, &mut gather_one);

        let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
        let alloc_esz = self.b.imm(esz.max(8));
        emit_scatter_loop(self, total_cnt, |this, kv| {
            let poff = this.b.binop_imm(BinOp::Mul, kv, 8);
            let pslot = this.b.binop(BinOp::Add, ptrs_buf, poff);
            let raw_dst = this.b.load(pslot, LoadKind::I64);
            let dst = if alloc_lhs {
                this.ensure_alloc_ptr_at_slot(raw_dst, alloc_esz)
            } else {
                raw_dst
            };
            let voff = this.b.binop(BinOp::Mul, kv, esz_v);
            let vslot = this.b.binop(BinOp::Add, vals_buf, voff);
            let rv = this.load_rval_from_ptr(vslot, lbase, clen);
            this.store_rval_to_ptr(dst, &rv, lbase, clen);
        });

        self.emit_free(ptrs_buf);
        self.emit_free_flat_derived_buf(vals_buf, total_cnt, lbase);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn fill_forall_where_temp_rhs(
        &mut self,
        tdesc: ValueId,
        lbase: BaseType,
        l_esz: ValueId,
        rhs: &HirExpr,
        mdesc: ValueId,
        mlk: LoadKind,
        rank: usize,
    ) {
        if rhs.ty.is_scalar() {
            let rv = self.eval_expr(rhs);
            let rv = self.coerce_rval_base(rv, rhs.ty.base, lbase);
            self.emit_array_zip2(tdesc, mdesc, rank, |t2, lp, mp| {
                let mv = t2.b.load(mp, mlk);
                let d_bb = t2.b.new_block();
                let s_bb = t2.b.new_block();
                t2.b.branch_nonzero(mv, d_bb, s_bb);
                t2.b.switch_to(d_bb);
                t2.store_rval_to_ptr(lp, &rv, lbase, Some(l_esz));
                t2.b.jmp(s_bb);
                t2.b.switch_to(s_bb);
            });
            self.emit_cleanup_scalar_rval(&rv);
        } else if self.is_lazy_where_expr(rhs, rank) {
            self.lower_masked_lazy_rhs(tdesc, lbase, l_esz, rhs, mdesc, mlk, rank);
        } else if let RVal::Array {
            desc_ptr: rdesc,
            owned_buf: rown,
        } = self.eval_where_expr(rhs, Some((mdesc, mlk)))
        {
            let rbase = rhs.ty.base;
            let r_esz = self.load_desc_elem_size(rdesc);
            self.emit_array_zip3(tdesc, rdesc, mdesc, rank, |t2, lp, rp, mp| {
                let mv = t2.b.load(mp, mlk);
                let d_bb = t2.b.new_block();
                let s_bb = t2.b.new_block();
                t2.b.branch_nonzero(mv, d_bb, s_bb);
                t2.b.switch_to(d_bb);
                let rv = t2.load_rval_from_ptr(rp, rbase, Some(r_esz));
                let rv = t2.coerce_rval_base(rv, rbase, lbase);
                t2.store_rval_to_ptr(lp, &rv, lbase, Some(l_esz));
                t2.b.jmp(s_bb);
                t2.b.switch_to(s_bb);
            });
            if let Some(ob) = rown {
                self.emit_free_array_temp(rdesc, ob, &rhs.ty);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_forall_where_nested(
        &mut self,
        space: &ForallSpace<'_>,
        total_iters: ValueId,
        wm: &HirExpr,
        then_body: &[HirStmt],
        else_wheres: &[(Option<HirExpr>, Vec<HirStmt>)],
        outer_descs: Option<ValueId>,
    ) {
        let rank = wm.ty.rank();
        let mbase = wm.ty.base;
        let (mlk, _, _, _, _) = load_store_for_scalar(mbase);
        let dsz = desc_size_bytes(rank) as i64;
        let descs_bytes = self.b.binop_imm(BinOp::Mul, total_iters, dsz);
        let cur_descs = self.emit_malloc(descs_bytes);
        let rem_descs = self.emit_malloc(descs_bytes);
        let wcnt_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(wcnt_s, z, StoreKind::I64);
        emit_forall_space_action(self, space, &mut |this| {
            let sp = this.save_alloca_stack();
            let k = this.b.load_local(wcnt_s, LoadKind::I64);
            let off = this.b.binop_imm(BinOp::Mul, k, dsz);
            let outer_md = outer_descs.map(|od| this.b.binop(BinOp::Add, od, off));
            let pair = if let Some(omd) = outer_md
                && this.is_lazy_where_expr(wm, rank)
            {
                let (cd, _) = this.alloc_zero_temp_array(omd, rank, BaseType::LOGICAL4);
                let (rd, _) = this.alloc_zero_temp_array(omd, rank, BaseType::LOGICAL4);
                let log4_esz = this.b.imm(4);
                this.lower_masked_lazy_rhs(
                    cd,
                    BaseType::LOGICAL4,
                    log4_esz,
                    wm,
                    omd,
                    LoadKind::I32,
                    rank,
                );
                this.emit_array_zip3(cd, rd, omd, rank, |t2, cp, rp, op| {
                    let cv = t2.b.load(cp, LoadKind::I32);
                    let ov = t2.b.load(op, LoadKind::I32);
                    let cb = t2.b.binop_imm(BinOp::Ne, cv, 0);
                    let not_c = t2.b.binop_imm(BinOp::Eq, cv, 0);
                    let ob = t2.b.binop_imm(BinOp::Ne, ov, 0);
                    let rem = t2.b.binop(BinOp::And, ob, not_c);
                    t2.b.store(cp, cb, StoreKind::I32);
                    t2.b.store(rp, rem, StoreKind::I32);
                });
                Some((cd, rd))
            } else {
                let om_arg = outer_md.map(|omd| (omd, LoadKind::I32));
                if let RVal::Array {
                    desc_ptr: md,
                    owned_buf: mo,
                } = this.eval_where_expr(wm, om_arg)
                {
                    let (cd, _) = this.alloc_zero_temp_array(md, rank, BaseType::LOGICAL4);
                    let (rd, _) = this.alloc_zero_temp_array(md, rank, BaseType::LOGICAL4);
                    if let Some(omd) = outer_md {
                        this.emit_array_zip3(cd, md, omd, rank, |t2, cp, mp, op| {
                            let mv = t2.b.load(mp, mlk);
                            let ov = t2.b.load(op, LoadKind::I32);
                            let mb = t2.b.binop_imm(BinOp::Ne, mv, 0);
                            let ob = t2.b.binop_imm(BinOp::Ne, ov, 0);
                            let both = t2.b.binop(BinOp::And, mb, ob);
                            t2.b.store(cp, both, StoreKind::I32);
                        });
                        this.emit_array_zip3(rd, cd, omd, rank, |t2, rp, cp, op| {
                            let cv = t2.b.load(cp, LoadKind::I32);
                            let ov = t2.b.load(op, LoadKind::I32);
                            let not_c = t2.b.binop_imm(BinOp::Eq, cv, 0);
                            let ob = t2.b.binop_imm(BinOp::Ne, ov, 0);
                            let rem = t2.b.binop(BinOp::And, ob, not_c);
                            t2.b.store(rp, rem, StoreKind::I32);
                        });
                    } else {
                        this.emit_array_zip3(cd, rd, md, rank, |t2, cp, rp, mp| {
                            let mv = t2.b.load(mp, mlk);
                            let mb = t2.b.binop_imm(BinOp::Ne, mv, 0);
                            let not_m = t2.b.binop_imm(BinOp::Eq, mv, 0);
                            t2.b.store(cp, mb, StoreKind::I32);
                            t2.b.store(rp, not_m, StoreKind::I32);
                        });
                    }
                    if let Some(ob) = mo {
                        this.emit_free(ob);
                    }
                    Some((cd, rd))
                } else {
                    None
                }
            };
            if let Some((cd, rd)) = pair {
                let cdst = this.b.binop(BinOp::Add, cur_descs, off);
                let rdst = this.b.binop(BinOp::Add, rem_descs, off);
                this.b.mcpy(cdst, cd, dsz, 8);
                this.b.mcpy(rdst, rd, dsz, 8);
                let nk = this.b.binop_imm(BinOp::Add, k, 1);
                this.b.store_local(wcnt_s, nk, StoreKind::I64);
            }
            this.restore_alloca_stack(sp);
        });
        let total_w = self.b.load_local(wcnt_s, LoadKind::I64);

        self.lower_forall_where_branch_stmts(space, total_iters, cur_descs, rank, then_body);

        for (ew_mask, ew_body) in else_wheres {
            let ek_s = self.b.alloc_synthetic_local();
            self.b.store_local(ek_s, z, StoreKind::I64);
            emit_forall_space_action(self, space, &mut |this| {
                let sp = this.save_alloca_stack();
                let k = this.b.load_local(ek_s, LoadKind::I64);
                let off = this.b.binop_imm(BinOp::Mul, k, dsz);
                let cur_md = this.b.binop(BinOp::Add, cur_descs, off);
                let rem_md = this.b.binop(BinOp::Add, rem_descs, off);
                if let Some(em) = ew_mask {
                    if this.is_lazy_where_expr(em, rank) {
                        this.emit_array_foreach(cur_md, rank, |t2, cp| {
                            let z0 = t2.b.imm(0);
                            t2.b.store(cp, z0, StoreKind::I32);
                        });
                        let log4_esz = this.b.imm(4);
                        this.lower_masked_lazy_rhs(
                            cur_md,
                            BaseType::LOGICAL4,
                            log4_esz,
                            em,
                            rem_md,
                            LoadKind::I32,
                            rank,
                        );
                    } else if let RVal::Array {
                        desc_ptr: ed,
                        owned_buf: eo,
                    } = this.eval_where_expr(em, Some((rem_md, LoadKind::I32)))
                    {
                        let (elk, _, _, _, _) = load_store_for_scalar(em.ty.base);
                        this.emit_array_zip3(cur_md, ed, rem_md, rank, |t2, cp, ep, rp| {
                            let ev = t2.b.load(ep, elk);
                            let rv = t2.b.load(rp, LoadKind::I32);
                            let eb = t2.b.binop_imm(BinOp::Ne, ev, 0);
                            let take = t2.b.binop(BinOp::And, eb, rv);
                            t2.b.store(cp, take, StoreKind::I32);
                        });
                        if let Some(ob) = eo {
                            this.emit_free(ob);
                        }
                    } else {
                        this.emit_array_foreach(cur_md, rank, |t2, cp| {
                            let z0 = t2.b.imm(0);
                            t2.b.store(cp, z0, StoreKind::I32);
                        });
                    }
                    this.emit_array_zip2(rem_md, cur_md, rank, |t2, rp, cp| {
                        let rv = t2.b.load(rp, LoadKind::I32);
                        let cv = t2.b.load(cp, LoadKind::I32);
                        let not_c = t2.b.binop_imm(BinOp::Eq, cv, 0);
                        let nr = t2.b.binop(BinOp::And, rv, not_c);
                        t2.b.store(rp, nr, StoreKind::I32);
                    });
                } else {
                    this.emit_array_zip2(cur_md, rem_md, rank, |t2, cp, rp| {
                        let rv = t2.b.load(rp, LoadKind::I32);
                        t2.b.store(cp, rv, StoreKind::I32);
                        let z0 = t2.b.imm(0);
                        t2.b.store(rp, z0, StoreKind::I32);
                    });
                }
                let nk = this.b.binop_imm(BinOp::Add, k, 1);
                this.b.store_local(ek_s, nk, StoreKind::I64);
                this.restore_alloca_stack(sp);
            });

            self.lower_forall_where_branch_stmts(space, total_iters, cur_descs, rank, ew_body);
        }

        emit_scatter_loop(self, total_w, |this, kv| {
            let moff = this.b.binop_imm(BinOp::Mul, kv, dsz);
            let cd = this.b.binop(BinOp::Add, cur_descs, moff);
            let rd = this.b.binop(BinOp::Add, rem_descs, moff);
            let cb = this.b.load(cd, LoadKind::I64);
            let rb = this.b.load(rd, LoadKind::I64);
            this.emit_free(cb);
            this.emit_free(rb);
        });
        self.emit_free(cur_descs);
        self.emit_free(rem_descs);
    }

    pub(super) fn materialize_vector_section_ptrs(
        &mut self,
        vm: &VecSubMatch<'_>,
    ) -> Option<(ValueId, ValueId, ValueId)> {
        let sec = self.prepare_vector_section(vm, false)?;
        let mut n_k = self.b.imm(1);
        for dim in &sec.dims {
            n_k = self.b.binop(BinOp::Mul, n_k, dim.ext());
        }
        let pbytes = self.b.binop_imm(BinOp::Mul, n_k, 8);
        let ptrs_k = self.emit_malloc(pbytes);
        let j_s = self.b.alloc_synthetic_local();
        let z0 = self.b.imm(0);
        self.b.store_local(j_s, z0, StoreKind::I64);
        let l_esz = sec.esz;
        self.emit_vector_section_loop(&sec.dims, sec.base_ptr, |t, elem_ptr| {
            let j = t.b.load_local(j_s, LoadKind::I64);
            let off = t.b.binop_imm(BinOp::Mul, j, 8);
            let slot = t.b.binop(BinOp::Add, ptrs_k, off);
            t.b.store(slot, elem_ptr, StoreKind::I64);
            let nj = t.b.binop_imm(BinOp::Add, j, 1);
            t.b.store_local(j_s, nj, StoreKind::I64);
        });
        self.free_vector_section(sec);
        Some((ptrs_k, n_k, l_esz))
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_forall_where_branch_stmts(
        &mut self,
        space: &ForallSpace<'_>,
        total_iters: ValueId,
        cur_descs: ValueId,
        rank: usize,
        stmts: &[HirStmt],
    ) {
        let dsz = desc_size_bytes(rank) as i64;
        let z = self.b.imm(0);
        for wst in stmts {
            if let HirStmtKind::Assign { lhs, rhs } = &wst.kind
                && lhs.ty.is_array()
                && lhs.ty.rank() == rank
            {
                let lbase = lhs.ty.base;
                if let Some(vm) = self.find_vector_subscript(lhs) {
                    let rec_sz = 24 + dsz;
                    let recs_bytes = self.b.binop_imm(BinOp::Mul, total_iters, rec_sz);
                    let recs = self.emit_malloc(recs_bytes);
                    let rcnt_s = self.b.alloc_synthetic_local();
                    self.b.store_local(rcnt_s, z, StoreKind::I64);
                    emit_forall_space_action(self, space, &mut |this| {
                        let sp = this.save_alloca_stack();
                        let k = this.b.load_local(rcnt_s, LoadKind::I64);
                        let moff = this.b.binop_imm(BinOp::Mul, k, dsz);
                        let mdesc = this.b.binop(BinOp::Add, cur_descs, moff);
                        let Some((ptrs_k, n_k, l_esz)) = this.materialize_vector_section_ptrs(&vm)
                        else {
                            this.restore_alloca_stack(sp);
                            return;
                        };

                        let (tdesc, _tbuf) = this.alloc_temp_array_like_esz(
                            mdesc,
                            rank,
                            l_esz,
                            this.m.hir.types.type_has_allocatable(&lhs.ty),
                        );
                        this.fill_forall_where_temp_rhs(
                            tdesc,
                            lbase,
                            l_esz,
                            rhs,
                            mdesc,
                            LoadKind::I32,
                            rank,
                        );
                        let roff = this.b.binop_imm(BinOp::Mul, k, rec_sz);
                        let r0 = this.b.binop(BinOp::Add, recs, roff);
                        let r1 = this.b.binop_imm(BinOp::Add, r0, 8);
                        let r2 = this.b.binop_imm(BinOp::Add, r0, 16);
                        let r3 = this.b.binop_imm(BinOp::Add, r0, 24);
                        this.b.store(r0, ptrs_k, StoreKind::I64);
                        this.b.store(r1, n_k, StoreKind::I64);
                        this.b.store(r2, l_esz, StoreKind::I64);
                        this.b.mcpy(r3, tdesc, dsz, 8);
                        let nk = this.b.binop_imm(BinOp::Add, k, 1);
                        this.b.store_local(rcnt_s, nk, StoreKind::I64);
                        this.restore_alloca_stack(sp);
                    });
                    let rcnt = self.b.load_local(rcnt_s, LoadKind::I64);
                    emit_scatter_loop(self, rcnt, |this, kv| {
                        let moff = this.b.binop_imm(BinOp::Mul, kv, dsz);
                        let mdesc = this.b.binop(BinOp::Add, cur_descs, moff);
                        let mbase = this.b.load(mdesc, LoadKind::I64);
                        let roff = this.b.binop_imm(BinOp::Mul, kv, rec_sz);
                        let r0 = this.b.binop(BinOp::Add, recs, roff);
                        let r1 = this.b.binop_imm(BinOp::Add, r0, 8);
                        let r2 = this.b.binop_imm(BinOp::Add, r0, 16);
                        let tdesc = this.b.binop_imm(BinOp::Add, r0, 24);
                        let ptrs_k = this.b.load(r0, LoadKind::I64);
                        let n_k = this.b.load(r1, LoadKind::I64);
                        let l_esz = this.b.load(r2, LoadKind::I64);
                        let tbase = this.b.load(tdesc, LoadKind::I64);
                        emit_scatter_loop(this, n_k, |t2, jv| {
                            let mo = t2.b.binop_imm(BinOp::Mul, jv, 4);
                            let mp = t2.b.binop(BinOp::Add, mbase, mo);
                            let mv = t2.b.load(mp, LoadKind::I32);
                            let d_bb = t2.b.new_block();
                            let s_bb = t2.b.new_block();
                            t2.b.branch_nonzero(mv, d_bb, s_bb);
                            t2.b.switch_to(d_bb);
                            let po = t2.b.binop_imm(BinOp::Mul, jv, 8);
                            let ps = t2.b.binop(BinOp::Add, ptrs_k, po);
                            let dst = t2.b.load(ps, LoadKind::I64);
                            let to = t2.b.binop(BinOp::Mul, jv, l_esz);
                            let rp = t2.b.binop(BinOp::Add, tbase, to);
                            let rv = t2.load_rval_from_ptr(rp, lbase, Some(l_esz));
                            t2.store_rval_to_ptr(dst, &rv, lbase, Some(l_esz));
                            t2.b.jmp(s_bb);
                            t2.b.switch_to(s_bb);
                        });
                        this.emit_free_array_temp(tdesc, tbase, &lhs.ty);
                        this.emit_free(ptrs_k);
                    });
                    self.emit_free(recs);
                    continue;
                }

                let rec_sz = dsz * 2;
                let recs_bytes = self.b.binop_imm(BinOp::Mul, total_iters, rec_sz);
                let recs = self.emit_malloc(recs_bytes);
                let rcnt_s = self.b.alloc_synthetic_local();
                self.b.store_local(rcnt_s, z, StoreKind::I64);
                emit_forall_space_action(self, space, &mut |this| {
                    let sp = this.save_alloca_stack();
                    let k = this.b.load_local(rcnt_s, LoadKind::I64);
                    let moff = this.b.binop_imm(BinOp::Mul, k, dsz);
                    let mdesc = this.b.binop(BinOp::Add, cur_descs, moff);
                    if let RVal::Array {
                        desc_ptr: ldesc,
                        owned_buf: lown,
                    } = this.eval_expr(lhs)
                    {
                        let l_esz = this.load_desc_elem_size(ldesc);
                        let (tdesc, _tbuf) = this.alloc_temp_array_like_esz(
                            ldesc,
                            rank,
                            l_esz,
                            this.m.hir.types.type_has_allocatable(&lhs.ty),
                        );
                        this.fill_forall_where_temp_rhs(
                            tdesc,
                            lbase,
                            l_esz,
                            rhs,
                            mdesc,
                            LoadKind::I32,
                            rank,
                        );
                        let roff = this.b.binop_imm(BinOp::Mul, k, rec_sz);
                        let slot0 = this.b.binop(BinOp::Add, recs, roff);
                        let slot1 = this.b.binop_imm(BinOp::Add, slot0, dsz);
                        this.b.mcpy(slot0, ldesc, dsz, 8);
                        this.b.mcpy(slot1, tdesc, dsz, 8);
                        if let Some(ob) = lown {
                            this.emit_free_array_temp(ldesc, ob, &lhs.ty);
                        }
                        let nk = this.b.binop_imm(BinOp::Add, k, 1);
                        this.b.store_local(rcnt_s, nk, StoreKind::I64);
                    }
                    this.restore_alloca_stack(sp);
                });
                let rcnt = self.b.load_local(rcnt_s, LoadKind::I64);
                emit_scatter_loop(self, rcnt, |this, kv| {
                    let moff = this.b.binop_imm(BinOp::Mul, kv, dsz);
                    let mdesc = this.b.binop(BinOp::Add, cur_descs, moff);
                    let roff = this.b.binop_imm(BinOp::Mul, kv, rec_sz);
                    let ldesc = this.b.binop(BinOp::Add, recs, roff);
                    let tdesc = this.b.binop_imm(BinOp::Add, ldesc, dsz);
                    let l_esz = this.load_desc_elem_size(ldesc);
                    this.emit_array_zip3(ldesc, tdesc, mdesc, rank, |t2, lp, rp, mp| {
                        let mv = t2.b.load(mp, LoadKind::I32);
                        let d_bb = t2.b.new_block();
                        let s_bb = t2.b.new_block();
                        t2.b.branch_nonzero(mv, d_bb, s_bb);
                        t2.b.switch_to(d_bb);
                        let rv = t2.load_rval_from_ptr(rp, lbase, Some(l_esz));
                        t2.store_rval_to_ptr(lp, &rv, lbase, Some(l_esz));
                        t2.b.jmp(s_bb);
                        t2.b.switch_to(s_bb);
                    });
                    let tb = this.b.load(tdesc, LoadKind::I64);
                    this.emit_free_array_temp(tdesc, tb, &lhs.ty);
                });
                self.emit_free(recs);
            } else if let HirStmtKind::Where {
                mask: inner_m,
                then_body: inner_then,
                else_wheres: inner_ew,
            } = &wst.kind
                && inner_m.ty.rank() == rank
            {
                self.lower_forall_where_nested(
                    space,
                    total_iters,
                    inner_m,
                    inner_then,
                    inner_ew,
                    Some(cur_descs),
                );
            } else if let HirStmtKind::Call {
                callee,
                args,
                is_elemental: true,
                ..
            } = &wst.kind
                && args.len() == 2
            {
                self.lower_forall_defined_assign(
                    space,
                    total_iters,
                    callee,
                    args,
                    true,
                    Some((cur_descs, rank)),
                );
            } else {
                let rcnt_s = self.b.alloc_synthetic_local();
                self.b.store_local(rcnt_s, z, StoreKind::I64);
                emit_forall_space_action(self, space, &mut |this| {
                    let sp = this.save_alloca_stack();
                    let k = this.b.load_local(rcnt_s, LoadKind::I64);
                    let moff = this.b.binop_imm(BinOp::Mul, k, dsz);
                    let mdesc = this.b.binop(BinOp::Add, cur_descs, moff);
                    this.lower_masked_stmt(wst, mdesc, BaseType::LOGICAL4, rank);
                    let nk = this.b.binop_imm(BinOp::Add, k, 1);
                    this.b.store_local(rcnt_s, nk, StoreKind::I64);
                    this.restore_alloca_stack(sp);
                });
            }
        }
    }

    fn lower_forall_defined_assign(
        &mut self,
        space: &ForallSpace<'_>,
        total_iters: ValueId,
        callee: &HirCallee,
        args: &[HirCallArg],
        is_elemental: bool,
        mask_descs: Option<(ValueId, usize)>,
    ) {
        let [
            HirCallArg::Expr {
                expr: lhs,
                pass_as_descriptor: l_pad,
                pass_char_len: l_pcl,
                ..
            },
            HirCallArg::Expr {
                expr: rhs,
                pass_by_value: r_pbv,
                is_value: r_iv,
                pass_as_descriptor: r_pad,
                pass_char_len: r_pcl,
                force_copy: r_fc,
                formal_is_opt_non_ap: r_opt_non_ap,
                formal_is_pointer: r_fptr,
                ..
            },
        ] = args
        else {
            return;
        };
        let rbase = rhs.ty.base;
        let z = self.b.imm(0);
        let rhs_is_null = is_null_intrinsic_expr(rhs);
        let rhs_is_ap = self.is_allocatable_or_pointer_expr(rhs);
        let rhs_opt_pres = if !*r_fc
            && let HirExprKind::Local(lid) = &rhs.kind
            && self.is_optional_param_local(*lid)
        {
            Some(self.opt_local_present_val(*lid))
        } else {
            None
        };

        // Case 1: elemental array defined assignment (with optional WHERE mask).
        if lhs.ty.is_array() && (is_elemental || mask_descs.is_some()) {
            let rank = lhs.ty.rank();
            let dsz = desc_size_bytes(rank) as i64;
            let lhs_vec = self.find_vector_subscript(lhs);
            let lhs_rec_sz: i64 = if lhs_vec.is_some() { 24 } else { dsz };
            let rhs_rec_sz: i64 = if rhs.ty.is_array() {
                dsz + 8
            } else if rbase.is_character() {
                16
            } else {
                8
            };
            let rec_sz = lhs_rec_sz + rhs_rec_sz;
            let recs_bytes = self.b.binop_imm(BinOp::Mul, total_iters, rec_sz);
            let recs = self.emit_malloc(recs_bytes);
            let val_esz = self.m.hir.types.base_size_of(rbase).max(1) as i64;
            let vals_buf = (rhs.ty.is_scalar() && !rbase.is_character()).then(|| {
                let vb = self.b.binop_imm(BinOp::Mul, total_iters, val_esz);
                self.emit_alloc_buf(vb, rbase)
            });
            let cnt_s = self.b.alloc_synthetic_local();
            self.b.store_local(cnt_s, z, StoreKind::I64);

            emit_forall_space_action(self, space, &mut |this| {
                let sp = this.save_alloca_stack();
                let k = this.b.load_local(cnt_s, LoadKind::I64);
                let roff = this.b.binop_imm(BinOp::Mul, k, rec_sz);
                let slot0 = this.b.binop(BinOp::Add, recs, roff);
                let slot1 = this.b.binop_imm(BinOp::Add, slot0, lhs_rec_sz);

                let vec_ptrs_to_abort = if let Some(ref vm) = lhs_vec {
                    let Some((ptrs_k, n_k, l_esz)) = this.materialize_vector_section_ptrs(vm)
                    else {
                        this.restore_alloca_stack(sp);
                        return;
                    };
                    let p1 = this.b.binop_imm(BinOp::Add, slot0, 8);
                    let p2 = this.b.binop_imm(BinOp::Add, slot0, 16);
                    this.b.store(slot0, ptrs_k, StoreKind::I64);
                    this.b.store(p1, n_k, StoreKind::I64);
                    this.b.store(p2, l_esz, StoreKind::I64);
                    Some(ptrs_k)
                } else {
                    let RVal::Array {
                        desc_ptr: ldesc,
                        owned_buf: lown,
                    } = this.eval_expr(lhs)
                    else {
                        this.restore_alloca_stack(sp);
                        return;
                    };
                    this.b.mcpy(slot0, ldesc, dsz, 8);
                    if let Some(ob) = lown {
                        this.emit_free_array_temp(ldesc, ob, &lhs.ty);
                    }
                    None
                };

                if rhs.ty.is_array() {
                    let rbuf_p = this.b.binop_imm(BinOp::Add, slot1, dsz);
                    this.b.mzero(slot1, dsz, 8);
                    this.b.store(rbuf_p, z, StoreKind::I64);
                    if !rhs_is_null {
                        let opt_done_bb = rhs_opt_pres.map(|pv| {
                            let pres_bb = this.b.new_block();
                            let done_bb = this.b.new_block();
                            this.b.branch_nonzero(pv, pres_bb, done_bb);
                            this.b.switch_to(pres_bb);
                            done_bb
                        });
                        let eval_r = if let Some((cd, _)) = mask_descs {
                            let moff = this.b.binop_imm(BinOp::Mul, k, dsz);
                            let mdesc = this.b.binop(BinOp::Add, cd, moff);
                            this.eval_where_expr(rhs, Some((mdesc, LoadKind::I32)))
                        } else {
                            this.eval_expr(rhs)
                        };
                        let RVal::Array {
                            desc_ptr: rdesc,
                            owned_buf: rown,
                        } = eval_r
                        else {
                            if let Some(vp) = vec_ptrs_to_abort {
                                this.emit_free(vp);
                            }
                            this.restore_alloca_stack(sp);
                            return;
                        };
                        if rhs_is_ap {
                            let bp = this.b.load(rdesc, LoadKind::I64);
                            let alloc_bb = this.b.new_block();
                            let done_bb = this.b.new_block();
                            this.b.branch_nonzero(bp, alloc_bb, done_bb);
                            this.b.switch_to(alloc_bb);
                            let (tdesc, tbuf) = if let Some(ob) = rown {
                                (rdesc, ob)
                            } else {
                                this.clone_array_to_temp(rdesc, rank, rbase)
                            };
                            this.b.mcpy(slot1, tdesc, dsz, 8);
                            this.b.store(rbuf_p, tbuf, StoreKind::I64);
                            this.b.jmp(done_bb);
                            this.b.switch_to(done_bb);
                        } else {
                            let (tdesc, tbuf) = if let Some(ob) = rown {
                                (rdesc, ob)
                            } else {
                                this.clone_array_to_temp(rdesc, rank, rbase)
                            };
                            this.b.mcpy(slot1, tdesc, dsz, 8);
                            this.b.store(rbuf_p, tbuf, StoreKind::I64);
                        }
                        if let Some(done_bb) = opt_done_bb {
                            this.b.jmp(done_bb);
                            this.b.switch_to(done_bb);
                        }
                    }
                } else if rbase.is_character() {
                    let r1 = this.b.binop_imm(BinOp::Add, slot1, 8);
                    this.b.store(slot1, z, StoreKind::I64);
                    this.b.store(r1, z, StoreKind::I64);
                    if !rhs_is_null {
                        let opt_done_bb = rhs_opt_pres.map(|pv| {
                            let pres_bb = this.b.new_block();
                            let done_bb = this.b.new_block();
                            this.b.branch_nonzero(pv, pres_bb, done_bb);
                            this.b.switch_to(pres_bb);
                            done_bb
                        });
                        let Some((tbuf, sl_c)) = this.eval_char_rhs_to_heap(rhs) else {
                            if let Some(vp) = vec_ptrs_to_abort {
                                this.emit_free(vp);
                            }
                            this.restore_alloca_stack(sp);
                            return;
                        };
                        this.b.store(slot1, tbuf, StoreKind::I64);
                        this.b.store(r1, sl_c, StoreKind::I64);
                        if let Some(done_bb) = opt_done_bb {
                            this.b.jmp(done_bb);
                            this.b.switch_to(done_bb);
                        }
                    }
                } else if let Some(vbuf) = vals_buf {
                    this.b.store(slot1, z, StoreKind::I64);
                    let voff = this.b.binop_imm(BinOp::Mul, k, val_esz);
                    let vptr = this.b.binop(BinOp::Add, vbuf, voff);
                    if !rhs_is_null {
                        let opt_done_bb = rhs_opt_pres.map(|pv| {
                            let pres_bb = this.b.new_block();
                            let done_bb = this.b.new_block();
                            this.b.branch_nonzero(pv, pres_bb, done_bb);
                            this.b.switch_to(pres_bb);
                            done_bb
                        });
                        if rhs_is_ap {
                            let (p, own_b) = this.eval_expr_addr_or_spill_owned(rhs);
                            let copy_bb = this.b.new_block();
                            let done_bb = this.b.new_block();
                            this.b.branch_nonzero(p, copy_bb, done_bb);
                            this.b.switch_to(copy_bb);
                            let rv = this.load_rval_from_ptr(p, rbase, None);
                            this.store_rval_to_ptr(vptr, &rv, rbase, None);
                            let one = this.b.imm(1);
                            this.b.store(slot1, one, StoreKind::I64);
                            this.b.jmp(done_bb);
                            this.b.switch_to(done_bb);
                            if let Some((op, odid)) = own_b {
                                this.emit_dealloc_derived_if_nonnull(op, odid);
                            }
                        } else {
                            let rv = this.eval_expr(rhs);
                            this.store_rval_to_ptr(vptr, &rv, rbase, None);
                            this.emit_cleanup_scalar_rval(&rv);
                            let one = this.b.imm(1);
                            this.b.store(slot1, one, StoreKind::I64);
                        }
                        if let Some(done_bb) = opt_done_bb {
                            this.b.jmp(done_bb);
                            this.b.switch_to(done_bb);
                        }
                    }
                }

                let nk = this.b.binop_imm(BinOp::Add, k, 1);
                this.b.store_local(cnt_s, nk, StoreKind::I64);
                this.restore_alloca_stack(sp);
            });

            let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
            emit_scatter_loop(self, total_cnt, |this, kv| {
                let roff = this.b.binop_imm(BinOp::Mul, kv, rec_sz);
                let slot0 = this.b.binop(BinOp::Add, recs, roff);
                let slot1 = this.b.binop_imm(BinOp::Add, slot0, lhs_rec_sz);
                let mdesc_opt = mask_descs.map(|(cd, _)| {
                    let moff = this.b.binop_imm(BinOp::Mul, kv, dsz);
                    this.b.binop(BinOp::Add, cd, moff)
                });
                let (s_rp, s_rcl) = if rhs.ty.is_scalar() {
                    if rbase.is_character() {
                        let p = this.b.load(slot1, LoadKind::I64);
                        let lp = this.b.binop_imm(BinOp::Add, slot1, 8);
                        let l = this.b.load(lp, LoadKind::I64);
                        (p, (*r_pcl).then_some(l))
                    } else {
                        let pres = this.b.load(slot1, LoadKind::I64);
                        let voff = this.b.binop_imm(BinOp::Mul, kv, val_esz);
                        let p = this.b.binop(BinOp::Add, vals_buf.unwrap(), voff);
                        let eff_p = this.b.binop(BinOp::Mul, p, pres);
                        (eff_p, None)
                    }
                } else {
                    (z, None)
                };

                if lhs_vec.is_some() {
                    let ptrs_k = this.b.load(slot0, LoadKind::I64);
                    let p1 = this.b.binop_imm(BinOp::Add, slot0, 8);
                    let p2 = this.b.binop_imm(BinOp::Add, slot0, 16);
                    let n_k = this.b.load(p1, LoadKind::I64);
                    let l_esz = this.b.load(p2, LoadKind::I64);
                    let lcl = (*l_pcl).then_some(l_esz);
                    let j_s = this.b.alloc_synthetic_local();
                    this.b.store_local(j_s, z, StoreKind::I64);
                    if rhs.ty.is_array() {
                        let r_esz = this.load_desc_elem_size(slot1);
                        let rcl = (*r_pcl).then_some(r_esz);
                        let r_bp = this.b.load(slot1, LoadKind::I64);
                        let pres_bb = this.b.new_block();
                        let abs_bb = this.b.new_block();
                        let done_vec_bb = this.b.new_block();
                        this.b.branch_nonzero(r_bp, pres_bb, abs_bb);
                        this.b.switch_to(pres_bb);
                        if let Some(mdesc) = mdesc_opt {
                            this.emit_array_zip2(slot1, mdesc, rank, |t2, rp, mp| {
                                let j = t2.b.load_local(j_s, LoadKind::I64);
                                let nj = t2.b.binop_imm(BinOp::Add, j, 1);
                                t2.b.store_local(j_s, nj, StoreKind::I64);
                                let mv = t2.b.load(mp, LoadKind::I32);
                                let d_bb = t2.b.new_block();
                                let s_bb = t2.b.new_block();
                                t2.b.branch_nonzero(mv, d_bb, s_bb);
                                t2.b.switch_to(d_bb);
                                let sp = t2.save_alloca_stack();
                                let joff = t2.b.binop_imm(BinOp::Shl, j, 3);
                                let lpp = t2.b.binop(BinOp::Add, ptrs_k, joff);
                                let lp = t2.b.load(lpp, LoadKind::I64);
                                t2.emit_defined_assign_call_raw(
                                    callee, lp, lcl, rp, rbase, *r_pbv, *r_iv, true, rcl,
                                );
                                t2.restore_alloca_stack(sp);
                                t2.b.jmp(s_bb);
                                t2.b.switch_to(s_bb);
                            });
                        } else {
                            this.emit_array_foreach(slot1, rank, |t2, rp| {
                                let sp = t2.save_alloca_stack();
                                let j = t2.b.load_local(j_s, LoadKind::I64);
                                let nj = t2.b.binop_imm(BinOp::Add, j, 1);
                                t2.b.store_local(j_s, nj, StoreKind::I64);
                                let joff = t2.b.binop_imm(BinOp::Shl, j, 3);
                                let lpp = t2.b.binop(BinOp::Add, ptrs_k, joff);
                                let lp = t2.b.load(lpp, LoadKind::I64);
                                t2.emit_defined_assign_call_raw(
                                    callee, lp, lcl, rp, rbase, *r_pbv, *r_iv, true, rcl,
                                );
                                t2.restore_alloca_stack(sp);
                            });
                        }
                        this.b.jmp(done_vec_bb);
                        this.b.switch_to(abs_bb);
                        let abs_rcl = (*r_pcl).then_some(z);
                        if let Some(mdesc) = mdesc_opt {
                            this.emit_array_foreach(mdesc, rank, |t2, mp| {
                                let j = t2.b.load_local(j_s, LoadKind::I64);
                                let nj = t2.b.binop_imm(BinOp::Add, j, 1);
                                t2.b.store_local(j_s, nj, StoreKind::I64);
                                let mv = t2.b.load(mp, LoadKind::I32);
                                let d_bb = t2.b.new_block();
                                let s_bb = t2.b.new_block();
                                t2.b.branch_nonzero(mv, d_bb, s_bb);
                                t2.b.switch_to(d_bb);
                                let sp = t2.save_alloca_stack();
                                let joff = t2.b.binop_imm(BinOp::Shl, j, 3);
                                let lpp = t2.b.binop(BinOp::Add, ptrs_k, joff);
                                let lp = t2.b.load(lpp, LoadKind::I64);
                                t2.emit_defined_assign_call_raw(
                                    callee, lp, lcl, z, rbase, *r_pbv, *r_iv, true, abs_rcl,
                                );
                                t2.restore_alloca_stack(sp);
                                t2.b.jmp(s_bb);
                                t2.b.switch_to(s_bb);
                            });
                        } else {
                            emit_scatter_loop(this, n_k, |t2, jv| {
                                let sp = t2.save_alloca_stack();
                                let joff = t2.b.binop_imm(BinOp::Shl, jv, 3);
                                let lpp = t2.b.binop(BinOp::Add, ptrs_k, joff);
                                let lp = t2.b.load(lpp, LoadKind::I64);
                                t2.emit_defined_assign_call_raw(
                                    callee, lp, lcl, z, rbase, *r_pbv, *r_iv, true, abs_rcl,
                                );
                                t2.restore_alloca_stack(sp);
                            });
                        }
                        this.b.jmp(done_vec_bb);
                        this.b.switch_to(done_vec_bb);
                    } else if let Some(mdesc) = mdesc_opt {
                        this.emit_array_foreach(mdesc, rank, |t2, mp| {
                            let j = t2.b.load_local(j_s, LoadKind::I64);
                            let nj = t2.b.binop_imm(BinOp::Add, j, 1);
                            t2.b.store_local(j_s, nj, StoreKind::I64);
                            let mv = t2.b.load(mp, LoadKind::I32);
                            let d_bb = t2.b.new_block();
                            let s_bb = t2.b.new_block();
                            t2.b.branch_nonzero(mv, d_bb, s_bb);
                            t2.b.switch_to(d_bb);
                            let sp = t2.save_alloca_stack();
                            let joff = t2.b.binop_imm(BinOp::Shl, j, 3);
                            let lpp = t2.b.binop(BinOp::Add, ptrs_k, joff);
                            let lp = t2.b.load(lpp, LoadKind::I64);
                            t2.emit_defined_assign_call_raw(
                                callee, lp, lcl, s_rp, rbase, *r_pbv, *r_iv, true, s_rcl,
                            );
                            t2.restore_alloca_stack(sp);
                            t2.b.jmp(s_bb);
                            t2.b.switch_to(s_bb);
                        });
                    } else {
                        emit_scatter_loop(this, n_k, |t2, jv| {
                            let sp = t2.save_alloca_stack();
                            let joff = t2.b.binop_imm(BinOp::Shl, jv, 3);
                            let lpp = t2.b.binop(BinOp::Add, ptrs_k, joff);
                            let lp = t2.b.load(lpp, LoadKind::I64);
                            t2.emit_defined_assign_call_raw(
                                callee, lp, lcl, s_rp, rbase, *r_pbv, *r_iv, true, s_rcl,
                            );
                            t2.restore_alloca_stack(sp);
                        });
                    }
                    this.emit_free(ptrs_k);
                } else {
                    let l_esz = this.load_desc_elem_size(slot0);
                    let lcl = (*l_pcl).then_some(l_esz);
                    if rhs.ty.is_array() {
                        let r_esz = this.load_desc_elem_size(slot1);
                        let rcl = (*r_pcl).then_some(r_esz);
                        if let Some(mdesc) = mdesc_opt {
                            this.emit_array_zip3(slot0, slot1, mdesc, rank, |t2, lp, rp, mp| {
                                let mv = t2.b.load(mp, LoadKind::I32);
                                let d_bb = t2.b.new_block();
                                let s_bb = t2.b.new_block();
                                t2.b.branch_nonzero(mv, d_bb, s_bb);
                                t2.b.switch_to(d_bb);
                                let sp = t2.save_alloca_stack();
                                t2.emit_defined_assign_call_raw(
                                    callee, lp, lcl, rp, rbase, *r_pbv, *r_iv, true, rcl,
                                );
                                t2.restore_alloca_stack(sp);
                                t2.b.jmp(s_bb);
                                t2.b.switch_to(s_bb);
                            });
                        } else {
                            this.emit_array_zip2(slot0, slot1, rank, |t2, lp, rp| {
                                let sp = t2.save_alloca_stack();
                                t2.emit_defined_assign_call_raw(
                                    callee, lp, lcl, rp, rbase, *r_pbv, *r_iv, true, rcl,
                                );
                                t2.restore_alloca_stack(sp);
                            });
                        }
                    } else if let Some(mdesc) = mdesc_opt {
                        this.emit_array_zip2(slot0, mdesc, rank, |t2, lp, mp| {
                            let mv = t2.b.load(mp, LoadKind::I32);
                            let d_bb = t2.b.new_block();
                            let s_bb = t2.b.new_block();
                            t2.b.branch_nonzero(mv, d_bb, s_bb);
                            t2.b.switch_to(d_bb);
                            let sp = t2.save_alloca_stack();
                            t2.emit_defined_assign_call_raw(
                                callee, lp, lcl, s_rp, rbase, *r_pbv, *r_iv, true, s_rcl,
                            );
                            t2.restore_alloca_stack(sp);
                            t2.b.jmp(s_bb);
                            t2.b.switch_to(s_bb);
                        });
                    } else {
                        this.emit_array_foreach(slot0, rank, |t2, lp| {
                            let sp = t2.save_alloca_stack();
                            t2.emit_defined_assign_call_raw(
                                callee, lp, lcl, s_rp, rbase, *r_pbv, *r_iv, true, s_rcl,
                            );
                            t2.restore_alloca_stack(sp);
                        });
                    }
                }

                if rhs.ty.is_array() {
                    let rbuf_p = this.b.binop_imm(BinOp::Add, slot1, dsz);
                    let tb = this.b.load(rbuf_p, LoadKind::I64);
                    let free_bb = this.b.new_block();
                    let done_bb = this.b.new_block();
                    this.b.branch_nonzero(tb, free_bb, done_bb);
                    this.b.switch_to(free_bb);
                    this.emit_free_array_temp(slot1, tb, &rhs.ty);
                    this.b.jmp(done_bb);
                    this.b.switch_to(done_bb);
                } else if rbase.is_character() {
                    let tb = this.b.load(slot1, LoadKind::I64);
                    this.emit_free(tb);
                } else if let BaseType::Derived(did) = rbase
                    && this.m.hir.types.derived_has_allocatable(did)
                {
                    this.emit_dealloc_derived_if_nonnull(s_rp, did);
                }
            });
            self.emit_free(recs);
            if let Some(vbuf) = vals_buf {
                self.emit_free(vbuf);
            }
            return;
        }

        // Case 2: general non-elemental (or scalar elemental) defined assignment in FORALL.
        let lhs_is_arr = lhs.ty.is_array();
        let rhs_is_arr = rhs.ty.is_array();
        let lrank = lhs.ty.rank();
        let rrank = rhs.ty.rank();
        let lbase = lhs.ty.base;
        let ldsz = if lhs_is_arr {
            desc_size_bytes(lrank) as i64
        } else {
            0
        };
        let rdsz = if rhs_is_arr {
            desc_size_bytes(rrank) as i64
        } else {
            0
        };
        let lhs_is_slot = *l_pad && self.has_allocatable_or_pointer_slot(lhs);
        let lhs_rec_sz: i64 = if !lhs_is_arr {
            16
        } else if lhs_is_slot {
            8
        } else {
            ldsz
        };
        let rhs_rec_sz: i64 = if rhs_is_arr { rdsz + 8 } else { 16 };
        let rec_sz = lhs_rec_sz + rhs_rec_sz;
        let recs_bytes = self.b.binop_imm(BinOp::Mul, total_iters, rec_sz);
        let recs = self.emit_malloc(recs_bytes);
        let val_esz = self.m.hir.types.base_size_of(rbase).max(1) as i64;
        let vals_buf = (!rhs_is_arr && !rbase.is_character()).then(|| {
            let vb = self.b.binop_imm(BinOp::Mul, total_iters, val_esz);
            self.emit_alloc_buf(vb, rbase)
        });
        let cnt_s = self.b.alloc_synthetic_local();
        self.b.store_local(cnt_s, z, StoreKind::I64);

        emit_forall_space_action(self, space, &mut |this| {
            let sp = this.save_alloca_stack();
            let k = this.b.load_local(cnt_s, LoadKind::I64);
            let roff = this.b.binop_imm(BinOp::Mul, k, rec_sz);
            let slot0 = this.b.binop(BinOp::Add, recs, roff);
            let slot1 = this.b.binop_imm(BinOp::Add, slot0, lhs_rec_sz);

            if !lhs_is_arr {
                let (lp, lcl) = if lhs_is_slot {
                    let p = this.eval_slot_addr(lhs);
                    let cl = if *l_pcl {
                        this.eval_descriptor_actual_char_len(lhs, None, Some(p))
                    } else {
                        z
                    };
                    (p, cl)
                } else if lbase.is_character() {
                    let RVal::Char { ptr, len } = this.eval_expr(lhs) else {
                        this.restore_alloca_stack(sp);
                        return;
                    };
                    (ptr, len)
                } else {
                    (this.eval_lvalue_ptr(lhs), z)
                };
                this.b.store(slot0, lp, StoreKind::I64);
                let l1 = this.b.binop_imm(BinOp::Add, slot0, 8);
                this.b.store(l1, lcl, StoreKind::I64);
            } else if lhs_is_slot {
                let p = this.eval_slot_addr(lhs);
                this.b.store(slot0, p, StoreKind::I64);
            } else {
                let RVal::Array {
                    desc_ptr: ldesc, ..
                } = this.eval_expr(lhs)
                else {
                    this.restore_alloca_stack(sp);
                    return;
                };
                this.b.mcpy(slot0, ldesc, ldsz, 8);
            }

            if rhs_is_arr {
                let rbuf_p = this.b.binop_imm(BinOp::Add, slot1, rdsz);
                this.b.mzero(slot1, rdsz, 8);
                this.b.store(rbuf_p, z, StoreKind::I64);
                if rhs_is_null {
                    if *r_pad {
                        let cl = if let HirExprKind::IntrinsicCall { args: na, .. } = &rhs.kind
                            && let Some(Some(mold)) = na.first()
                            && mold.ty.base.is_character()
                        {
                            this.eval_descriptor_actual_char_len(mold, None, None)
                        } else {
                            this.b.imm(this.elem_size_bytes(rbase))
                        };
                        this.desc_store_i64(slot1, DESC_OFF_ELEM_SIZE, cl);
                    }
                } else {
                    let opt_done_bb = rhs_opt_pres.map(|pv| {
                        let pres_bb = this.b.new_block();
                        let done_bb = this.b.new_block();
                        this.b.branch_nonzero(pv, pres_bb, done_bb);
                        this.b.switch_to(pres_bb);
                        done_bb
                    });
                    let RVal::Array {
                        desc_ptr: rdesc,
                        owned_buf: rown,
                    } = this.eval_expr(rhs)
                    else {
                        this.restore_alloca_stack(sp);
                        return;
                    };
                    if rhs_is_ap {
                        if *r_pad {
                            let esz_v =
                                this.eval_descriptor_actual_char_len(rhs, Some(rdesc), None);
                            this.desc_store_i64(slot1, DESC_OFF_ELEM_SIZE, esz_v);
                        }
                        let bp = this.b.load(rdesc, LoadKind::I64);
                        let alloc_bb = this.b.new_block();
                        let done_bb = this.b.new_block();
                        this.b.branch_nonzero(bp, alloc_bb, done_bb);
                        this.b.switch_to(alloc_bb);
                        let (tdesc, tbuf) = if !*r_pad {
                            let cloned = this.clone_array_to_temp(rdesc, rrank, rbase);
                            if let Some(ob) = rown {
                                this.emit_free_array_temp(rdesc, ob, &rhs.ty);
                            }
                            cloned
                        } else if let Some(ob) = rown {
                            (rdesc, ob)
                        } else {
                            this.clone_array_to_temp_preserve_lbounds(rdesc, rrank, rbase)
                        };
                        this.b.mcpy(slot1, tdesc, rdsz, 8);
                        this.b.store(rbuf_p, tbuf, StoreKind::I64);
                        this.b.jmp(done_bb);
                        this.b.switch_to(done_bb);
                    } else {
                        let (tdesc, tbuf) = if !*r_pad {
                            let cloned = this.clone_array_to_temp(rdesc, rrank, rbase);
                            if let Some(ob) = rown {
                                this.emit_free_array_temp(rdesc, ob, &rhs.ty);
                            }
                            cloned
                        } else if let Some(ob) = rown {
                            (rdesc, ob)
                        } else {
                            this.clone_array_to_temp_preserve_lbounds(rdesc, rrank, rbase)
                        };
                        this.b.mcpy(slot1, tdesc, rdsz, 8);
                        this.b.store(rbuf_p, tbuf, StoreKind::I64);
                    }
                    if let Some(done_bb) = opt_done_bb {
                        this.b.jmp(done_bb);
                        this.b.switch_to(done_bb);
                    }
                }
            } else if rbase.is_character() {
                let r1 = this.b.binop_imm(BinOp::Add, slot1, 8);
                this.b.store(slot1, z, StoreKind::I64);
                this.b.store(r1, z, StoreKind::I64);
                if rhs_is_null {
                    let cl = if let HirExprKind::IntrinsicCall { args: na, .. } = &rhs.kind
                        && let Some(Some(mold)) = na.first()
                        && mold.ty.base.is_character()
                    {
                        this.eval_descriptor_actual_char_len(mold, None, None)
                    } else {
                        z
                    };
                    this.b.store(r1, cl, StoreKind::I64);
                } else {
                    let opt_done_bb = rhs_opt_pres.map(|pv| {
                        let pres_bb = this.b.new_block();
                        let done_bb = this.b.new_block();
                        this.b.branch_nonzero(pv, pres_bb, done_bb);
                        this.b.switch_to(pres_bb);
                        done_bb
                    });
                    let Some((tb, sl)) = this.eval_char_rhs_to_heap(rhs) else {
                        this.restore_alloca_stack(sp);
                        return;
                    };
                    this.b.store(slot1, tb, StoreKind::I64);
                    this.b.store(r1, sl, StoreKind::I64);
                    if let Some(done_bb) = opt_done_bb {
                        this.b.jmp(done_bb);
                        this.b.switch_to(done_bb);
                    }
                }
            } else if let Some(vbuf) = vals_buf {
                let r1 = this.b.binop_imm(BinOp::Add, slot1, 8);
                this.b.store(slot1, z, StoreKind::I64);
                this.b.store(r1, z, StoreKind::I64);
                let voff = this.b.binop_imm(BinOp::Mul, k, val_esz);
                let vptr = this.b.binop(BinOp::Add, vbuf, voff);
                if !rhs_is_null {
                    let opt_done_bb = rhs_opt_pres.map(|pv| {
                        let pres_bb = this.b.new_block();
                        let done_bb = this.b.new_block();
                        this.b.branch_nonzero(pv, pres_bb, done_bb);
                        this.b.switch_to(pres_bb);
                        done_bb
                    });
                    if rhs_is_ap {
                        let (p, own_b) = this.eval_expr_addr_or_spill_owned(rhs);
                        let copy_bb = this.b.new_block();
                        let done_bb = this.b.new_block();
                        this.b.branch_nonzero(p, copy_bb, done_bb);
                        this.b.switch_to(copy_bb);
                        let rv = this.load_rval_from_ptr(p, rbase, None);
                        this.store_rval_to_ptr(vptr, &rv, rbase, None);
                        let one = this.b.imm(1);
                        this.b.store(slot1, one, StoreKind::I64);
                        this.b.jmp(done_bb);
                        this.b.switch_to(done_bb);
                        if let Some((op, odid)) = own_b {
                            this.emit_dealloc_derived_if_nonnull(op, odid);
                        }
                    } else {
                        let rv = this.eval_expr(rhs);
                        this.store_rval_to_ptr(vptr, &rv, rbase, None);
                        this.emit_cleanup_scalar_rval(&rv);
                        let one = this.b.imm(1);
                        this.b.store(slot1, one, StoreKind::I64);
                    }
                    if let Some(done_bb) = opt_done_bb {
                        this.b.jmp(done_bb);
                        this.b.switch_to(done_bb);
                    }
                }
            }

            let nk = this.b.binop_imm(BinOp::Add, k, 1);
            this.b.store_local(cnt_s, nk, StoreKind::I64);
            this.restore_alloca_stack(sp);
        });

        let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
        emit_scatter_loop(self, total_cnt, |this, kv| {
            let sp = this.save_alloca_stack();
            let roff = this.b.binop_imm(BinOp::Mul, kv, rec_sz);
            let slot0 = this.b.binop(BinOp::Add, recs, roff);
            let slot1 = this.b.binop_imm(BinOp::Add, slot0, lhs_rec_sz);

            let mut lhs_copyback: Option<(ValueId, ValueId, ValueId)> = None;
            let (lp, lcl) = if !lhs_is_arr {
                let p = this.b.load(slot0, LoadKind::I64);
                let l1 = this.b.binop_imm(BinOp::Add, slot0, 8);
                let cl = this.b.load(l1, LoadKind::I64);
                (p, (*l_pcl).then_some(cl))
            } else if lhs_is_slot {
                let dp = this.b.load(slot0, LoadKind::I64);
                (
                    dp,
                    (*l_pcl).then(|| this.eval_descriptor_actual_char_len(lhs, Some(dp), None)),
                )
            } else if *l_pad {
                (slot0, (*l_pcl).then(|| this.load_desc_elem_size(slot0)))
            } else {
                let (cdesc, cbuf) = this.clone_array_to_temp(slot0, lrank, lbase);
                lhs_copyback = Some((slot0, cdesc, cbuf));
                (cbuf, (*l_pcl).then(|| this.load_desc_elem_size(slot0)))
            };

            let (rp, rcl, scalar_vptr, scalar_present) = if rhs_is_arr {
                let p = if *r_pad {
                    if rhs_is_null && !*r_fptr {
                        z
                    } else if *r_opt_non_ap && (rhs_is_ap || rhs_is_null) {
                        let bp = this.b.load(slot1, LoadKind::I64);
                        let nz = this.b.binop_imm(BinOp::Ne, bp, 0);
                        this.b.binop(BinOp::Mul, slot1, nz)
                    } else {
                        slot1
                    }
                } else {
                    this.b.load(slot1, LoadKind::I64)
                };
                (p, (*r_pcl).then(|| this.load_desc_elem_size(slot1)), z, z)
            } else if rbase.is_character() {
                let p = this.b.load(slot1, LoadKind::I64);
                let r1 = this.b.binop_imm(BinOp::Add, slot1, 8);
                let l = this.b.load(r1, LoadKind::I64);
                let rp_arg = if *r_pad {
                    if rhs_is_null && !*r_fptr {
                        z
                    } else {
                        let s = this.b.alloc_synthetic_struct(16, 8);
                        let a = this.b.local_addr(s);
                        this.b.store(a, p, StoreKind::I64);
                        let lp2 = this.b.binop_imm(BinOp::Add, a, 8);
                        this.b.store(lp2, l, StoreKind::I64);
                        a
                    }
                } else {
                    p
                };
                (rp_arg, (*r_pcl).then_some(l), p, p)
            } else {
                let pres = this.b.load(slot1, LoadKind::I64);
                let voff = this.b.binop_imm(BinOp::Mul, kv, val_esz);
                let vptr = this.b.binop(BinOp::Add, vals_buf.unwrap(), voff);
                let eff_p = this.b.binop(BinOp::Mul, vptr, pres);
                let rp_arg = if *r_pad {
                    if rhs_is_null && !*r_fptr {
                        z
                    } else {
                        let s = this.b.alloc_synthetic_struct(16, 8);
                        let a = this.b.local_addr(s);
                        this.b.store(a, eff_p, StoreKind::I64);
                        let lp2 = this.b.binop_imm(BinOp::Add, a, 8);
                        this.b.store(lp2, z, StoreKind::I64);
                        a
                    }
                } else {
                    eff_p
                };
                (rp_arg, None, vptr, pres)
            };

            let rp = if let Some(pv) = rhs_opt_pres {
                let opt_nz = this.b.binop_imm(BinOp::Ne, pv, 0);
                this.b.binop(BinOp::Mul, rp, opt_nz)
            } else {
                rp
            };

            this.emit_defined_assign_call_raw(
                callee,
                lp,
                lcl,
                rp,
                rbase,
                *r_pbv,
                *r_iv,
                !rhs_is_arr,
                rcl,
            );

            if let Some((dst_desc, cdesc, cbuf)) = lhs_copyback {
                let l_esz = lbase
                    .is_character()
                    .then(|| this.load_desc_elem_size(dst_desc));
                this.emit_array_zip2(dst_desc, cdesc, lrank, |t2, dp, cp| {
                    let rv = t2.load_rval_from_ptr(cp, lbase, l_esz);
                    t2.store_rval_to_ptr(dp, &rv, lbase, l_esz);
                });
                this.emit_free_array_temp(cdesc, cbuf, &lhs.ty);
            }

            if rhs_is_arr {
                let rbuf_p = this.b.binop_imm(BinOp::Add, slot1, rdsz);
                let tb = this.b.load(rbuf_p, LoadKind::I64);
                let free_bb = this.b.new_block();
                let done_bb = this.b.new_block();
                this.b.branch_nonzero(tb, free_bb, done_bb);
                this.b.switch_to(free_bb);
                this.emit_free_array_temp(slot1, tb, &rhs.ty);
                this.b.jmp(done_bb);
                this.b.switch_to(done_bb);
            } else if rbase.is_character() {
                let free_bb = this.b.new_block();
                let done_bb = this.b.new_block();
                this.b.branch_nonzero(scalar_vptr, free_bb, done_bb);
                this.b.switch_to(free_bb);
                this.emit_free(scalar_vptr);
                this.b.jmp(done_bb);
                this.b.switch_to(done_bb);
            } else if let BaseType::Derived(did) = rbase
                && this.m.hir.types.derived_has_allocatable(did)
            {
                let free_bb = this.b.new_block();
                let done_bb = this.b.new_block();
                this.b.branch_nonzero(scalar_present, free_bb, done_bb);
                this.b.switch_to(free_bb);
                this.emit_dealloc_derived_components(scalar_vptr, did, 0);
                this.b.jmp(done_bb);
                this.b.switch_to(done_bb);
            }
            this.restore_alloca_stack(sp);
        });
        self.emit_free(recs);
        if let Some(vbuf) = vals_buf {
            self.emit_free(vbuf);
        }
    }

    pub(super) fn clone_array_to_temp_preserve_lbounds(
        &mut self,
        src_desc: ValueId,
        rank: usize,
        base: BaseType,
    ) -> (ValueId, ValueId) {
        let cloned = self.clone_array_to_temp(src_desc, rank, base);
        for d in 0..rank {
            let lo = self.desc_load_i64(src_desc, desc_dim_lower_off(d));
            self.desc_store_i64(cloned.0, desc_dim_lower_off(d), lo);
        }
        cloned
    }

    pub(super) fn eval_char_rhs_to_heap(&mut self, rhs: &HirExpr) -> Option<(ValueId, ValueId)> {
        let RVal::Char {
            ptr: sp_r,
            len: sl_r,
        } = self.eval_expr(rhs)
        else {
            return None;
        };
        let sl_c = self.clamp_min_i64(sl_r, 0);
        let out_p_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(out_p_s, z, StoreKind::I64);
        let cp_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(sp_r, cp_bb, done_bb);
        self.b.switch_to(cp_bb);
        let tsz = self.b.binop_imm(BinOp::Add, sl_c, 1);
        let tbuf = self.emit_malloc(tsz);
        let cp_pc = ensure_str_copy(self.m);
        self.b.call(
            cp_pc,
            alloc::vec![tbuf, sl_c, sp_r, sl_c],
            4,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        self.b.store_local(out_p_s, tbuf, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        Some((self.b.load_local(out_p_s, LoadKind::I64), sl_c))
    }

    fn lower_forall_body(
        &mut self,
        space: &ForallSpace<'_>,
        total_iters: ValueId,
        body: &[HirStmt],
    ) {
        for st in body {
            if let HirStmtKind::Assign { lhs, rhs } = &st.kind
                && lhs.ty.is_scalar()
                && !matches!(
                    lhs.ty.base,
                    BaseType::Character(CharLen::Dynamic | CharLen::Assumed | CharLen::Deferred)
                )
            {
                self.lower_forall_scalar_assign(lhs, rhs, total_iters, |this, step| {
                    emit_forall_space_action(this, space, step);
                });
            } else if let HirStmtKind::Assign { lhs, rhs } = &st.kind
                && lhs.ty.is_scalar()
                && matches!(
                    lhs.ty.base,
                    BaseType::Character(CharLen::Dynamic | CharLen::Assumed | CharLen::Deferred)
                )
            {
                let is_def_alloc = matches!(lhs.ty.base, BaseType::Character(CharLen::Deferred))
                    && self.is_expr_allocatable(lhs);
                let is_dyn_alloc = !is_def_alloc && self.is_expr_allocatable(lhs);
                let rec_bytes = self.b.binop_imm(BinOp::Mul, total_iters, 32);
                let recs_buf = self.emit_malloc(rec_bytes);
                let cnt_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(cnt_s, z, StoreKind::I64);
                let cp_pc = ensure_str_copy(self.m);

                emit_forall_space_action(self, space, &mut |this| {
                    let sp = this.save_alloca_stack();
                    let Some((tbuf, sl_c)) = this.eval_char_rhs_to_heap(rhs) else {
                        this.restore_alloca_stack(sp);
                        return;
                    };
                    let (d0, d1) = if is_def_alloc {
                        (this.eval_slot_addr(lhs), this.b.imm(0))
                    } else if is_dyn_alloc {
                        let dl = match &lhs.kind {
                            HirExprKind::Local(lid) => this.eval_local_char_len(*lid),
                            _ => this.b.imm(1),
                        };
                        (this.eval_slot_addr(lhs), dl)
                    } else {
                        match this.eval_expr(lhs) {
                            RVal::Char { ptr, len } => (ptr, len),
                            _ => (this.b.imm(0), this.b.imm(0)),
                        }
                    };
                    let idx = this.b.load_local(cnt_s, LoadKind::I64);
                    let off = this.b.binop_imm(BinOp::Mul, idx, 32);
                    let r0 = this.b.binop(BinOp::Add, recs_buf, off);
                    let r1 = this.b.binop_imm(BinOp::Add, r0, 8);
                    let r2 = this.b.binop_imm(BinOp::Add, r0, 16);
                    let r3 = this.b.binop_imm(BinOp::Add, r0, 24);
                    this.b.store(r0, d0, StoreKind::I64);
                    this.b.store(r1, d1, StoreKind::I64);
                    this.b.store(r2, tbuf, StoreKind::I64);
                    this.b.store(r3, sl_c, StoreKind::I64);
                    let ni = this.b.binop_imm(BinOp::Add, idx, 1);
                    this.b.store_local(cnt_s, ni, StoreKind::I64);
                    this.restore_alloca_stack(sp);
                });

                let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
                emit_scatter_loop(self, total_cnt, |this, kv| {
                    let off = this.b.binop_imm(BinOp::Mul, kv, 32);
                    let r0 = this.b.binop(BinOp::Add, recs_buf, off);
                    let r1 = this.b.binop_imm(BinOp::Add, r0, 8);
                    let r2 = this.b.binop_imm(BinOp::Add, r0, 16);
                    let r3 = this.b.binop_imm(BinOp::Add, r0, 24);
                    let d0 = this.b.load(r0, LoadKind::I64);
                    let d1 = this.b.load(r1, LoadKind::I64);
                    let tbuf = this.b.load(r2, LoadKind::I64);
                    let sl_c = this.b.load(r3, LoadKind::I64);
                    if is_def_alloc {
                        let old_p = this.b.load(d0, LoadKind::I64);
                        let lp = this.b.binop_imm(BinOp::Add, d0, 8);
                        let old_len = this.b.load(lp, LoadKind::I64);
                        let has_old = this.b.binop_imm(BinOp::Ne, old_p, 0);
                        let eq_len = this.b.binop(BinOp::Eq, old_len, sl_c);
                        let reuse = this.b.binop(BinOp::And, has_old, eq_len);
                        let reuse_bb = this.b.new_block();
                        let replace_bb = this.b.new_block();
                        let done_bb = this.b.new_block();
                        this.b.branch_nonzero(reuse, reuse_bb, replace_bb);
                        this.b.switch_to(reuse_bb);
                        this.b.call(
                            cp_pc,
                            alloc::vec![old_p, sl_c, tbuf, sl_c],
                            4,
                            false,
                            FpMask::EMPTY,
                            CallConv::Target,
                        );
                        this.emit_free(tbuf);
                        this.b.jmp(done_bb);
                        this.b.switch_to(replace_bb);
                        this.emit_free(old_p);
                        this.b.store(d0, tbuf, StoreKind::I64);
                        this.b.store(lp, sl_c, StoreKind::I64);
                        this.b.jmp(done_bb);
                        this.b.switch_to(done_bb);
                    } else {
                        let dst = if is_dyn_alloc {
                            let asz = this.clamp_min_i64(d1, 1);
                            this.ensure_alloc_ptr_at_slot(d0, asz)
                        } else {
                            d0
                        };
                        this.b.call(
                            cp_pc,
                            alloc::vec![dst, d1, tbuf, sl_c],
                            4,
                            false,
                            FpMask::EMPTY,
                            CallConv::Target,
                        );
                        this.emit_free(tbuf);
                    }
                });
                self.emit_free(recs_buf);
            } else if let HirStmtKind::Assign { lhs, rhs } = &st.kind
                && lhs.ty.is_array()
                && self.is_expr_allocatable(lhs)
                && rhs.ty.is_array()
            {
                let rank = lhs.ty.rank();
                let dsz = desc_size_bytes(rank) as i64;
                let ptr_bytes = self.b.binop_imm(BinOp::Mul, total_iters, 8);
                let desc_bytes = self.b.binop_imm(BinOp::Mul, total_iters, dsz);
                let lhs_slots_buf = self.emit_malloc(ptr_bytes);
                let new_descs_buf = self.emit_malloc(desc_bytes);
                let cnt_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(cnt_s, z, StoreKind::I64);

                let eff_rhs = Self::unwrap_outer_assign_cast(rhs, lhs.ty.base);
                emit_forall_space_action(self, space, &mut |this| {
                    let sp = this.save_alloca_stack();
                    let lhs_desc = this.eval_slot_addr(lhs);
                    let RVal::Array {
                        desc_ptr: rdesc,
                        owned_buf: rown,
                    } = this.eval_expr(eff_rhs)
                    else {
                        this.restore_alloca_stack(sp);
                        return;
                    };
                    let new_desc = this.build_reallocated_desc(
                        lhs,
                        lhs_desc,
                        rdesc,
                        eff_rhs.ty.base,
                        matches!(eff_rhs.kind, HirExprKind::Call { .. }),
                    );
                    let idx = this.b.load_local(cnt_s, LoadKind::I64);
                    let poff = this.b.binop_imm(BinOp::Mul, idx, 8);
                    let pslot = this.b.binop(BinOp::Add, lhs_slots_buf, poff);
                    this.b.store(pslot, lhs_desc, StoreKind::I64);
                    let doff = this.b.binop_imm(BinOp::Mul, idx, dsz);
                    let dslot = this.b.binop(BinOp::Add, new_descs_buf, doff);
                    this.b.mcpy(dslot, new_desc, dsz, 8);
                    let ni = this.b.binop_imm(BinOp::Add, idx, 1);
                    this.b.store_local(cnt_s, ni, StoreKind::I64);
                    if let Some(ob) = rown {
                        this.emit_free_array_temp(rdesc, ob, &eff_rhs.ty);
                    }
                    this.restore_alloca_stack(sp);
                });

                let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
                emit_scatter_loop(self, total_cnt, |this, kv| {
                    let poff = this.b.binop_imm(BinOp::Mul, kv, 8);
                    let pslot = this.b.binop(BinOp::Add, lhs_slots_buf, poff);
                    let lhs_desc = this.b.load(pslot, LoadKind::I64);
                    let doff = this.b.binop_imm(BinOp::Mul, kv, dsz);
                    let new_desc = this.b.binop(BinOp::Add, new_descs_buf, doff);
                    this.commit_reallocated_desc(lhs_desc, new_desc, &lhs.ty);
                });
                self.emit_free(lhs_slots_buf);
                self.emit_free(new_descs_buf);
            } else if let HirStmtKind::Assign { lhs, rhs } = &st.kind
                && lhs.ty.is_array()
                && self.is_expr_allocatable(lhs)
                && rhs.ty.is_scalar()
                && matches!(lhs.ty.base, BaseType::Character(CharLen::Deferred))
            {
                let rank = lhs.ty.rank();
                let lbase = lhs.ty.base;
                let rec_bytes = self.b.binop_imm(BinOp::Mul, total_iters, 24);
                let recs_buf = self.emit_malloc(rec_bytes);
                let cnt_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(cnt_s, z, StoreKind::I64);

                emit_forall_space_action(self, space, &mut |this| {
                    let sp = this.save_alloca_stack();
                    let lhs_desc = this.eval_slot_addr(lhs);
                    let Some((tbuf, sl_c)) = this.eval_char_rhs_to_heap(rhs) else {
                        this.restore_alloca_stack(sp);
                        return;
                    };
                    let idx = this.b.load_local(cnt_s, LoadKind::I64);
                    let roff = this.b.binop_imm(BinOp::Mul, idx, 24);
                    let r0 = this.b.binop(BinOp::Add, recs_buf, roff);
                    let r1 = this.b.binop_imm(BinOp::Add, r0, 8);
                    let r2 = this.b.binop_imm(BinOp::Add, r0, 16);
                    this.b.store(r0, lhs_desc, StoreKind::I64);
                    this.b.store(r1, tbuf, StoreKind::I64);
                    this.b.store(r2, sl_c, StoreKind::I64);
                    let ni = this.b.binop_imm(BinOp::Add, idx, 1);
                    this.b.store_local(cnt_s, ni, StoreKind::I64);
                    this.restore_alloca_stack(sp);
                });

                let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
                emit_scatter_loop(self, total_cnt, |this, kv| {
                    let roff = this.b.binop_imm(BinOp::Mul, kv, 24);
                    let r0 = this.b.binop(BinOp::Add, recs_buf, roff);
                    let r1 = this.b.binop_imm(BinOp::Add, r0, 8);
                    let r2 = this.b.binop_imm(BinOp::Add, r0, 16);
                    let lhs_desc = this.b.load(r0, LoadKind::I64);
                    let tbuf = this.b.load(r1, LoadKind::I64);
                    let sl_c = this.b.load(r2, LoadKind::I64);
                    this.emit_realloc_deferred_char_array_broadcast(
                        lhs_desc, rank, lbase, tbuf, sl_c,
                    );
                    this.emit_free(tbuf);
                });
                self.emit_free(recs_buf);
            } else if let HirStmtKind::Assign { lhs, rhs } = &st.kind
                && lhs.ty.is_array()
                && let Some(vm) = self.find_vector_subscript(lhs)
            {
                let lbase = lhs.ty.base;
                let rbase = rhs.ty.base;
                let rec_bytes = self.b.binop_imm(BinOp::Mul, total_iters, 40);
                let recs_buf = self.emit_malloc(rec_bytes);
                let val_esz = self.m.hir.types.base_size_of(lbase).max(1) as i64;
                let vals_buf = (rhs.ty.is_scalar() && !rbase.is_character()).then(|| {
                    let vb = self.b.binop_imm(BinOp::Mul, total_iters, val_esz);
                    self.emit_alloc_buf(vb, lbase)
                });
                let is_scalar_char = rhs.ty.is_scalar() && rbase.is_character();
                let cnt_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(cnt_s, z, StoreKind::I64);

                emit_forall_space_action(self, space, &mut |this| {
                    let sp = this.save_alloca_stack();
                    let Some((ptrs_k, n_k, l_esz)) = this.materialize_vector_section_ptrs(&vm)
                    else {
                        this.restore_alloca_stack(sp);
                        return;
                    };

                    let idx = this.b.load_local(cnt_s, LoadKind::I64);
                    let (r_buf, r_sz) = if rhs.ty.is_array() {
                        let RVal::Array {
                            desc_ptr: rdesc,
                            owned_buf: rown,
                        } = this.eval_expr(rhs)
                        else {
                            this.emit_free(ptrs_k);
                            this.restore_alloca_stack(sp);
                            return;
                        };
                        let (src_d, tmp_buf) =
                            this.clone_array_to_temp(rdesc, rhs.ty.rank(), rbase);
                        let r_esz = this.load_desc_elem_size(src_d);
                        if let Some(ob) = rown {
                            this.emit_free_array_temp(rdesc, ob, &rhs.ty);
                        }
                        (tmp_buf, r_esz)
                    } else if is_scalar_char {
                        let Some(pair) = this.eval_char_rhs_to_heap(rhs) else {
                            this.emit_free(ptrs_k);
                            this.restore_alloca_stack(sp);
                            return;
                        };
                        pair
                    } else {
                        let rv = this.eval_expr(rhs);
                        let rv = this.coerce_rval_base(rv, rbase, lbase);
                        let voff = this.b.binop_imm(BinOp::Mul, idx, val_esz);
                        let vslot = this.b.binop(BinOp::Add, vals_buf.expect("vals"), voff);
                        this.store_rval_to_ptr(vslot, &rv, lbase, None);
                        this.emit_cleanup_scalar_rval(&rv);
                        (this.b.imm(0), this.b.imm(0))
                    };

                    let roff = this.b.binop_imm(BinOp::Mul, idx, 40);
                    let r0 = this.b.binop(BinOp::Add, recs_buf, roff);
                    let r1 = this.b.binop_imm(BinOp::Add, r0, 8);
                    let r2 = this.b.binop_imm(BinOp::Add, r0, 16);
                    let r3 = this.b.binop_imm(BinOp::Add, r0, 24);
                    let r4 = this.b.binop_imm(BinOp::Add, r0, 32);
                    this.b.store(r0, ptrs_k, StoreKind::I64);
                    this.b.store(r1, n_k, StoreKind::I64);
                    this.b.store(r2, l_esz, StoreKind::I64);
                    this.b.store(r3, r_buf, StoreKind::I64);
                    this.b.store(r4, r_sz, StoreKind::I64);
                    let ni = this.b.binop_imm(BinOp::Add, idx, 1);
                    this.b.store_local(cnt_s, ni, StoreKind::I64);
                    this.restore_alloca_stack(sp);
                });

                let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
                emit_scatter_loop(self, total_cnt, |this, kv| {
                    let roff = this.b.binop_imm(BinOp::Mul, kv, 40);
                    let r0 = this.b.binop(BinOp::Add, recs_buf, roff);
                    let r1 = this.b.binop_imm(BinOp::Add, r0, 8);
                    let r2 = this.b.binop_imm(BinOp::Add, r0, 16);
                    let r3 = this.b.binop_imm(BinOp::Add, r0, 24);
                    let r4 = this.b.binop_imm(BinOp::Add, r0, 32);
                    let ptrs_k = this.b.load(r0, LoadKind::I64);
                    let n_k = this.b.load(r1, LoadKind::I64);
                    let l_esz = this.b.load(r2, LoadKind::I64);
                    let r_buf = this.b.load(r3, LoadKind::I64);
                    let r_sz = this.b.load(r4, LoadKind::I64);
                    if rhs.ty.is_array() {
                        emit_scatter_loop(this, n_k, |t, jv| {
                            let po = t.b.binop_imm(BinOp::Mul, jv, 8);
                            let ps = t.b.binop(BinOp::Add, ptrs_k, po);
                            let dst = t.b.load(ps, LoadKind::I64);
                            let ro = t.b.binop(BinOp::Mul, jv, r_sz);
                            let rp = t.b.binop(BinOp::Add, r_buf, ro);
                            let rv = t.load_rval_from_ptr(rp, rbase, Some(r_sz));
                            let rv = t.coerce_rval_base(rv, rbase, lbase);
                            t.store_rval_to_ptr(dst, &rv, lbase, Some(l_esz));
                        });
                        this.emit_free_flat_derived_buf(r_buf, n_k, rbase);
                    } else if is_scalar_char {
                        let rv = RVal::Char {
                            ptr: r_buf,
                            len: r_sz,
                        };
                        emit_scatter_loop(this, n_k, |t, jv| {
                            let po = t.b.binop_imm(BinOp::Mul, jv, 8);
                            let ps = t.b.binop(BinOp::Add, ptrs_k, po);
                            let dst = t.b.load(ps, LoadKind::I64);
                            t.store_rval_to_ptr(dst, &rv, lbase, Some(l_esz));
                        });
                        this.emit_free(r_buf);
                    } else {
                        let voff = this.b.binop_imm(BinOp::Mul, kv, val_esz);
                        let vslot = this.b.binop(BinOp::Add, vals_buf.expect("vals"), voff);
                        let rv = this.load_rval_from_ptr(vslot, lbase, None);
                        emit_scatter_loop(this, n_k, |t, jv| {
                            let po = t.b.binop_imm(BinOp::Mul, jv, 8);
                            let ps = t.b.binop(BinOp::Add, ptrs_k, po);
                            let dst = t.b.load(ps, LoadKind::I64);
                            t.store_rval_to_ptr(dst, &rv, lbase, Some(l_esz));
                        });
                    }
                    this.emit_free(ptrs_k);
                });
                if let Some(vb) = vals_buf {
                    self.emit_free_flat_derived_buf(vb, total_cnt, lbase);
                }
                self.emit_free(recs_buf);
            } else if let HirStmtKind::Assign { lhs, rhs } = &st.kind
                && lhs.ty.is_array()
            {
                let rank = lhs.ty.rank();
                let lbase = lhs.ty.base;
                let rbase = rhs.ty.base;
                let dsz = desc_size_bytes(rank) as i64;
                let lhs_bytes = self.b.binop_imm(BinOp::Mul, total_iters, dsz);
                let lhs_descs_buf = self.emit_malloc(lhs_bytes);
                let cnt_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(cnt_s, z, StoreKind::I64);

                if rhs.ty.is_array() {
                    let rhs_descs_buf = self.emit_malloc(lhs_bytes);
                    let buf_bytes = self.b.binop_imm(BinOp::Mul, total_iters, 8);
                    let rhs_bufs_buf = self.emit_malloc(buf_bytes);
                    emit_forall_space_action(self, space, &mut |this| {
                        let sp = this.save_alloca_stack();
                        let RVal::Array {
                            desc_ptr: ldesc,
                            owned_buf: lown,
                        } = this.eval_expr(lhs)
                        else {
                            this.restore_alloca_stack(sp);
                            return;
                        };
                        let RVal::Array {
                            desc_ptr: rdesc,
                            owned_buf: rown,
                        } = this.eval_expr(rhs)
                        else {
                            if let Some(ob) = lown {
                                this.emit_free_array_temp(ldesc, ob, &lhs.ty);
                            }
                            this.restore_alloca_stack(sp);
                            return;
                        };
                        let (src_d, src_b) = if let Some(ob) = rown {
                            (rdesc, ob)
                        } else {
                            this.clone_array_to_temp(rdesc, rank, rbase)
                        };
                        let idx = this.b.load_local(cnt_s, LoadKind::I64);
                        let doff = this.b.binop_imm(BinOp::Mul, idx, dsz);
                        let ld_slot = this.b.binop(BinOp::Add, lhs_descs_buf, doff);
                        let rd_slot = this.b.binop(BinOp::Add, rhs_descs_buf, doff);
                        this.b.mcpy(ld_slot, ldesc, dsz, 8);
                        this.b.mcpy(rd_slot, src_d, dsz, 8);
                        let boff = this.b.binop_imm(BinOp::Mul, idx, 8);
                        let bp_slot = this.b.binop(BinOp::Add, rhs_bufs_buf, boff);
                        this.b.store(bp_slot, src_b, StoreKind::I64);
                        let ni = this.b.binop_imm(BinOp::Add, idx, 1);
                        this.b.store_local(cnt_s, ni, StoreKind::I64);
                        if let Some(ob) = lown {
                            this.emit_free_array_temp(ldesc, ob, &lhs.ty);
                        }
                        this.restore_alloca_stack(sp);
                    });

                    let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
                    emit_scatter_loop(self, total_cnt, |this, kv| {
                        let doff = this.b.binop_imm(BinOp::Mul, kv, dsz);
                        let ldesc = this.b.binop(BinOp::Add, lhs_descs_buf, doff);
                        let rdesc = this.b.binop(BinOp::Add, rhs_descs_buf, doff);
                        let boff = this.b.binop_imm(BinOp::Mul, kv, 8);
                        let bp_slot = this.b.binop(BinOp::Add, rhs_bufs_buf, boff);
                        let rbuf = this.b.load(bp_slot, LoadKind::I64);
                        let l_esz = this.load_desc_elem_size(ldesc);
                        let r_esz = this.load_desc_elem_size(rdesc);
                        this.emit_array_zip2(ldesc, rdesc, rank, |t, lp, rp| {
                            let rv = t.load_rval_from_ptr(rp, rbase, Some(r_esz));
                            let rv = t.coerce_rval_base(rv, rbase, lbase);
                            t.store_rval_to_ptr(lp, &rv, lbase, Some(l_esz));
                        });
                        this.emit_free_array_temp(rdesc, rbuf, &rhs.ty);
                    });
                    self.emit_free(rhs_descs_buf);
                    self.emit_free(rhs_bufs_buf);
                } else if rbase.is_character() {
                    let pair_bytes = self.b.binop_imm(BinOp::Mul, total_iters, 16);
                    let rhs_chars_buf = self.emit_malloc(pair_bytes);
                    emit_forall_space_action(self, space, &mut |this| {
                        let sp = this.save_alloca_stack();
                        let RVal::Array {
                            desc_ptr: ldesc,
                            owned_buf: lown,
                        } = this.eval_expr(lhs)
                        else {
                            this.restore_alloca_stack(sp);
                            return;
                        };
                        let Some((tbuf, sl_c)) = this.eval_char_rhs_to_heap(rhs) else {
                            if let Some(ob) = lown {
                                this.emit_free(ob);
                            }
                            this.restore_alloca_stack(sp);
                            return;
                        };
                        let idx = this.b.load_local(cnt_s, LoadKind::I64);
                        let doff = this.b.binop_imm(BinOp::Mul, idx, dsz);
                        let ld_slot = this.b.binop(BinOp::Add, lhs_descs_buf, doff);
                        this.b.mcpy(ld_slot, ldesc, dsz, 8);
                        let poff = this.b.binop_imm(BinOp::Mul, idx, 16);
                        let p0 = this.b.binop(BinOp::Add, rhs_chars_buf, poff);
                        let p1 = this.b.binop_imm(BinOp::Add, p0, 8);
                        this.b.store(p0, tbuf, StoreKind::I64);
                        this.b.store(p1, sl_c, StoreKind::I64);
                        let ni = this.b.binop_imm(BinOp::Add, idx, 1);
                        this.b.store_local(cnt_s, ni, StoreKind::I64);
                        if let Some(ob) = lown {
                            this.emit_free(ob);
                        }
                        this.restore_alloca_stack(sp);
                    });

                    let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
                    emit_scatter_loop(self, total_cnt, |this, kv| {
                        let doff = this.b.binop_imm(BinOp::Mul, kv, dsz);
                        let ldesc = this.b.binop(BinOp::Add, lhs_descs_buf, doff);
                        let poff = this.b.binop_imm(BinOp::Mul, kv, 16);
                        let p0 = this.b.binop(BinOp::Add, rhs_chars_buf, poff);
                        let p1 = this.b.binop_imm(BinOp::Add, p0, 8);
                        let tbuf = this.b.load(p0, LoadKind::I64);
                        let sl_c = this.b.load(p1, LoadKind::I64);
                        let l_esz = this.load_desc_elem_size(ldesc);
                        let rv = RVal::Char {
                            ptr: tbuf,
                            len: sl_c,
                        };
                        this.emit_array_foreach(ldesc, rank, |t, lp| {
                            t.store_rval_to_ptr(lp, &rv, lbase, Some(l_esz));
                        });
                        this.emit_free(tbuf);
                    });
                    self.emit_free(rhs_chars_buf);
                } else {
                    let r_esz = self.m.hir.types.base_size_of(lbase).max(1) as i64;
                    let val_bytes = self.b.binop_imm(BinOp::Mul, total_iters, r_esz);
                    let vals_buf = self.emit_alloc_buf(val_bytes, lbase);
                    emit_forall_space_action(self, space, &mut |this| {
                        let sp = this.save_alloca_stack();
                        let RVal::Array {
                            desc_ptr: ldesc,
                            owned_buf: lown,
                        } = this.eval_expr(lhs)
                        else {
                            this.restore_alloca_stack(sp);
                            return;
                        };
                        let rv = this.eval_expr(rhs);
                        let rv = this.coerce_rval_base(rv, rbase, lbase);
                        let idx = this.b.load_local(cnt_s, LoadKind::I64);
                        let doff = this.b.binop_imm(BinOp::Mul, idx, dsz);
                        let ld_slot = this.b.binop(BinOp::Add, lhs_descs_buf, doff);
                        this.b.mcpy(ld_slot, ldesc, dsz, 8);
                        let voff = this.b.binop_imm(BinOp::Mul, idx, r_esz);
                        let vslot = this.b.binop(BinOp::Add, vals_buf, voff);
                        this.store_rval_to_ptr(vslot, &rv, lbase, None);
                        this.emit_cleanup_scalar_rval(&rv);
                        let ni = this.b.binop_imm(BinOp::Add, idx, 1);
                        this.b.store_local(cnt_s, ni, StoreKind::I64);
                        if let Some(ob) = lown {
                            this.emit_free_array_temp(ldesc, ob, &lhs.ty);
                        }
                        this.restore_alloca_stack(sp);
                    });

                    let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
                    emit_scatter_loop(self, total_cnt, |this, kv| {
                        let doff = this.b.binop_imm(BinOp::Mul, kv, dsz);
                        let ldesc = this.b.binop(BinOp::Add, lhs_descs_buf, doff);
                        let voff = this.b.binop_imm(BinOp::Mul, kv, r_esz);
                        let vslot = this.b.binop(BinOp::Add, vals_buf, voff);
                        let rv = this.load_rval_from_ptr(vslot, lbase, None);
                        let l_esz = this.load_desc_elem_size(ldesc);
                        this.emit_array_foreach(ldesc, rank, |t, lp| {
                            t.store_rval_to_ptr(lp, &rv, lbase, Some(l_esz));
                        });
                    });
                    self.emit_free_flat_derived_buf(vals_buf, total_cnt, lbase);
                }
                self.emit_free(lhs_descs_buf);
            } else if let HirStmtKind::PointerAssign { lhs, rhs } = &st.kind {
                let payload_sz: i64 = if lhs.ty.is_array() {
                    desc_size_bytes(lhs.ty.rank()) as i64
                } else if matches!(lhs.ty.base, BaseType::Character(CharLen::Deferred)) {
                    16
                } else {
                    8
                };
                let ptr_bytes = self.b.binop_imm(BinOp::Mul, total_iters, 8);
                let val_bytes = self.b.binop_imm(BinOp::Mul, total_iters, payload_sz);
                let ptrs_buf = self.emit_malloc(ptr_bytes);
                let vals_buf = self.emit_malloc(val_bytes);
                let cnt_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(cnt_s, z, StoreKind::I64);

                emit_forall_space_action(self, space, &mut |this| {
                    let sp = this.save_alloca_stack();
                    let lp = this.eval_slot_addr(lhs);
                    let idx = this.b.load_local(cnt_s, LoadKind::I64);
                    let poff = this.b.binop_imm(BinOp::Mul, idx, 8);
                    let pslot = this.b.binop(BinOp::Add, ptrs_buf, poff);
                    this.b.store(pslot, lp, StoreKind::I64);
                    let voff = this.b.binop_imm(BinOp::Mul, idx, payload_sz);
                    let vslot = this.b.binop(BinOp::Add, vals_buf, voff);
                    this.store_pointer_target(vslot, &lhs.ty, rhs, true);
                    let ni = this.b.binop_imm(BinOp::Add, idx, 1);
                    this.b.store_local(cnt_s, ni, StoreKind::I64);
                    this.restore_alloca_stack(sp);
                });

                let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
                emit_scatter_loop(self, total_cnt, |this, kv| {
                    let poff = this.b.binop_imm(BinOp::Mul, kv, 8);
                    let pslot = this.b.binop(BinOp::Add, ptrs_buf, poff);
                    let dst = this.b.load(pslot, LoadKind::I64);
                    let voff = this.b.binop_imm(BinOp::Mul, kv, payload_sz);
                    let vslot = this.b.binop(BinOp::Add, vals_buf, voff);
                    this.b.mcpy(dst, vslot, payload_sz, 8);
                });
                self.emit_free(ptrs_buf);
                self.emit_free(vals_buf);
            } else if let HirStmtKind::Forall {
                headers: h2,
                mask: m2,
                body: b2,
            } = &st.kind
            {
                let mut outer_vars = BTreeSet::new();
                collect_forall_space_vars(space, &mut outer_vars);
                let dep_on_outer = h2.iter().any(|h| {
                    hir_expr_mentions_any_local(&h.start, &outer_vars)
                        || hir_expr_mentions_any_local(&h.end, &outer_vars)
                        || h.step
                            .as_ref()
                            .is_some_and(|e| hir_expr_mentions_any_local(e, &outer_vars))
                });
                if !dep_on_outer
                    && let ForallSpace::Rect {
                        triplets: eval_triplets,
                        mask_buf,
                    } = *space
                {
                    let (inner_triplets, inner_total) = self.eval_forall_triplets(h2);
                    let comb_total = self.b.binop(BinOp::Mul, total_iters, inner_total);
                    let comb_mask = if mask_buf.is_some() || m2.is_some() {
                        let cmbuf = self.emit_malloc(comb_total);
                        let cm_idx_s = self.b.alloc_synthetic_local();
                        let om_idx_s = self.b.alloc_synthetic_local();
                        let z = self.b.imm(0);
                        self.b.store_local(cm_idx_s, z, StoreKind::I64);
                        self.b.store_local(om_idx_s, z, StoreKind::I64);
                        emit_nested_action(self, eval_triplets, None, &mut |this| {
                            let outer_ok = if let Some(ombuf) = mask_buf {
                                let oi = this.b.load_local(om_idx_s, LoadKind::I64);
                                let noi = this.b.binop_imm(BinOp::Add, oi, 1);
                                this.b.store_local(om_idx_s, noi, StoreKind::I64);
                                let op = this.b.binop(BinOp::Add, ombuf, oi);
                                this.b.load(op, LoadKind::U8)
                            } else {
                                this.b.imm(1)
                            };
                            emit_nested_action(this, &inner_triplets, None, &mut |this2| {
                                let ci = this2.b.load_local(cm_idx_s, LoadKind::I64);
                                let cp = this2.b.binop(BinOp::Add, cmbuf, ci);
                                let nci = this2.b.binop_imm(BinOp::Add, ci, 1);
                                this2.b.store_local(cm_idx_s, nci, StoreKind::I64);
                                let z0 = this2.b.imm(0);
                                this2.b.store(cp, z0, StoreKind::I8);
                                let chk_bb = this2.b.new_block();
                                let done_bb = this2.b.new_block();
                                this2.b.branch_nonzero(outer_ok, chk_bb, done_bb);
                                this2.b.switch_to(chk_bb);
                                let cond = if let Some(im) = m2 {
                                    let sp = this2.save_alloca_stack();
                                    let c = this2.eval_cond_bool(im);
                                    this2.restore_alloca_stack(sp);
                                    c
                                } else {
                                    this2.b.imm(1)
                                };
                                this2.b.store(cp, cond, StoreKind::I8);
                                this2.b.jmp(done_bb);
                                this2.b.switch_to(done_bb);
                            });
                        });
                        Some(cmbuf)
                    } else {
                        None
                    };
                    let mut comb_triplets =
                        Vec::with_capacity(eval_triplets.len() + inner_triplets.len());
                    comb_triplets.extend_from_slice(eval_triplets);
                    comb_triplets.extend_from_slice(&inner_triplets);
                    let comb_space = ForallSpace::Rect {
                        triplets: &comb_triplets,
                        mask_buf: comb_mask,
                    };
                    self.lower_forall_body(&comb_space, comb_total, b2);
                    if let Some(cmbuf) = comb_mask {
                        self.emit_free(cmbuf);
                    }
                } else {
                    // Triangular (or nested-inside-triangular) FORALL: snapshot all inner triplet
                    // bounds and any inner mask ONCE before executing `b2` via `ForallSpace::Tri`.
                    let z = self.b.imm(0);
                    let stride_rec = (h2.len() * 24) as i64;
                    let trips_bytes = self.b.binop_imm(BinOp::Mul, total_iters, stride_rec);
                    let inner_trips_buf = self.emit_malloc(trips_bytes);
                    let oi_s = self.b.alloc_synthetic_local();
                    let tri_total_s = self.b.alloc_synthetic_local();
                    self.b.store_local(oi_s, z, StoreKind::I64);
                    self.b.store_local(tri_total_s, z, StoreKind::I64);
                    emit_forall_space_action(self, space, &mut |this| {
                        let sp = this.save_alloca_stack();
                        let oi = this.b.load_local(oi_s, LoadKind::I64);
                        let base_off = this.b.binop_imm(BinOp::Mul, oi, stride_rec);
                        let rec_p = this.b.binop(BinOp::Add, inner_trips_buf, base_off);
                        let mut itot = this.b.imm(1);
                        for (d, h) in h2.iter().enumerate() {
                            let s = this.eval_scalar_i64(&h.start);
                            let e = this.eval_scalar_i64(&h.end);
                            let st = h
                                .step
                                .as_ref()
                                .map(|x| this.eval_scalar_i64(x))
                                .unwrap_or_else(|| this.b.imm(1));
                            let tc = this.emit_trip_count_i64(s, e, st);
                            let p0 = this.b.binop_imm(BinOp::Add, rec_p, (d * 24) as i64);
                            let p1 = this.b.binop_imm(BinOp::Add, p0, 8);
                            let p2 = this.b.binop_imm(BinOp::Add, p0, 16);
                            this.b.store(p0, s, StoreKind::I64);
                            this.b.store(p1, st, StoreKind::I64);
                            this.b.store(p2, tc, StoreKind::I64);
                            itot = this.b.binop(BinOp::Mul, itot, tc);
                        }
                        let cur = this.b.load_local(tri_total_s, LoadKind::I64);
                        let next = this.b.binop(BinOp::Add, cur, itot);
                        this.b.store_local(tri_total_s, next, StoreKind::I64);
                        let noi = this.b.binop_imm(BinOp::Add, oi, 1);
                        this.b.store_local(oi_s, noi, StoreKind::I64);
                        this.restore_alloca_stack(sp);
                    });
                    let tri_total = self.b.load_local(tri_total_s, LoadKind::I64);

                    let tri_mask_buf = m2.as_ref().map(|im| {
                        let tmb = self.emit_malloc(tri_total);
                        let tm_idx_s = self.b.alloc_synthetic_local();
                        let m_oi_s = self.b.alloc_synthetic_local();
                        self.b.store_local(tm_idx_s, z, StoreKind::I64);
                        self.b.store_local(m_oi_s, z, StoreKind::I64);
                        emit_forall_space_action(self, space, &mut |this| {
                            let oi = this.b.load_local(m_oi_s, LoadKind::I64);
                            let noi = this.b.binop_imm(BinOp::Add, oi, 1);
                            this.b.store_local(m_oi_s, noi, StoreKind::I64);
                            let (itrips, _) = this.load_snap_triplets(inner_trips_buf, oi, h2);
                            emit_nested_action(this, &itrips, None, &mut |this2| {
                                let sp = this2.save_alloca_stack();
                                let c = this2.eval_cond_bool(im);
                                this2.restore_alloca_stack(sp);
                                let ti = this2.b.load_local(tm_idx_s, LoadKind::I64);
                                let tp = this2.b.binop(BinOp::Add, tmb, ti);
                                this2.b.store(tp, c, StoreKind::I8);
                                let nti = this2.b.binop_imm(BinOp::Add, ti, 1);
                                this2.b.store_local(tm_idx_s, nti, StoreKind::I64);
                            });
                        });
                        tmb
                    });

                    let tri_space = ForallSpace::Tri {
                        outer: space,
                        inner_trips_buf,
                        inner_headers: h2,
                        tri_mask_buf,
                    };
                    self.lower_forall_body(&tri_space, tri_total, b2);
                    if let Some(tmb) = tri_mask_buf {
                        self.emit_free(tmb);
                    }
                    self.emit_free(inner_trips_buf);
                }
            } else if let HirStmtKind::Where {
                mask: wm,
                then_body,
                else_wheres,
            } = &st.kind
            {
                self.lower_forall_where_nested(
                    space,
                    total_iters,
                    wm,
                    then_body,
                    else_wheres,
                    None,
                );
            } else if let HirStmtKind::Call {
                callee,
                args,
                is_elemental,
                ..
            } = &st.kind
                && args.len() == 2
            {
                self.lower_forall_defined_assign(
                    space,
                    total_iters,
                    callee,
                    args,
                    *is_elemental,
                    None,
                );
            } else {
                emit_forall_space_action(self, space, &mut |this| {
                    this.lower_stmt(st);
                });
            }
        }
    }

    pub(super) fn is_lazy_where_expr(&self, e: &HirExpr, rank: usize) -> bool {
        if e.ty.is_scalar() || e.ty.rank() != rank {
            return false;
        }
        match &e.kind {
            HirExprKind::Cast { .. } | HirExprKind::Unary { .. } | HirExprKind::Binary { .. } => {
                true
            }
            HirExprKind::IntrinsicCall { kind, args, .. } => {
                is_elemental_where_intrinsic(*kind)
                    && args.iter().enumerate().all(|(i, a)| {
                        a.as_ref().is_none_or(|ae| {
                            (ae.ty.is_scalar() || ae.ty.rank() == rank)
                                && !(super::super::intrinsics::is_intrinsic_optional_pos(*kind, i)
                                    && self.expr_may_be_absent(ae))
                        })
                    })
            }
            HirExprKind::Call {
                is_elemental: true,
                args,
                ..
            } => {
                !matches!(e.ty.base, BaseType::Character(CharLen::Assumed))
                    && args.iter().all(|a| match a {
                        HirCallArg::Absent { .. } => true,
                        HirCallArg::Expr {
                            expr,
                            is_value,
                            pass_as_descriptor,
                            is_proc_arg,
                            formal_is_opt_non_ap,
                            force_copy,
                            ..
                        } => {
                            let eff = match &expr.kind {
                                HirExprKind::Cast { expr: inner, .. }
                                    if *formal_is_opt_non_ap && *is_value && !*force_copy =>
                                {
                                    inner.as_ref()
                                }
                                _ => expr,
                            };
                            let is_opt = matches!(
                                &eff.kind,
                                HirExprKind::Local(lid) if self.is_optional_param_local(*lid)
                            );
                            !is_opt
                                && !self.is_allocatable_or_pointer_expr(eff)
                                && !super::super::expr::is_null_intrinsic_expr(eff)
                                && !pass_as_descriptor
                                && !is_proc_arg
                                && (expr.ty.is_scalar() || expr.ty.rank() == rank)
                        }
                    })
            }
            _ => false,
        }
    }

    pub(super) fn collect_lazy_leaves<'b>(
        &self,
        e: &'b HirExpr,
        rank: usize,
        out: &mut Vec<&'b HirExpr>,
    ) {
        if !self.is_lazy_where_expr(e, rank) {
            out.push(e);
            return;
        }
        match &e.kind {
            HirExprKind::Cast { expr: inner, .. } | HirExprKind::Unary { expr: inner, .. } => {
                self.collect_lazy_leaves(inner, rank, out);
            }
            HirExprKind::Binary { lhs, rhs, .. } => {
                self.collect_lazy_leaves(lhs, rank, out);
                self.collect_lazy_leaves(rhs, rank, out);
            }
            HirExprKind::IntrinsicCall { args, .. } => {
                for ae in args.iter().flatten() {
                    self.collect_lazy_leaves(ae, rank, out);
                }
            }
            HirExprKind::Call {
                is_elemental: true,
                args,
                ..
            } => {
                for a in args {
                    if let HirCallArg::Expr { expr: ae, .. } = a {
                        self.collect_lazy_leaves(ae, rank, out);
                    }
                }
            }
            _ => out.push(e),
        }
    }
}

fn is_elemental_where_intrinsic(kind: IntrinsicFnKind) -> bool {
    use IntrinsicFnKind::*;
    !matches!(
        kind,
        Sum | Product
            | Maxval
            | Minval
            | Maxloc
            | Minloc
            | All
            | Any
            | Count
            | DotProduct
            | Matmul
            | Transpose
            | Pack
            | Unpack
            | Spread
            | Reshape
            | Cshift
            | Eoshift
            | Transfer
            | Size
            | Shape
            | Lbound
            | Ubound
            | Allocated
            | Associated
            | Present
            | Len
            | Trim
            | Repeat
            | Null
            | CLoc
            | CAssociated
            | CommandArgumentCount
            | Etime
    )
}

#[derive(Clone, Copy)]
struct EvalTriplet {
    var: LocalId,
    start_s: i64,
    step_s: i64,
    trips_s: i64,
}

enum ForallSpace<'a> {
    Rect {
        triplets: &'a [EvalTriplet],
        mask_buf: Option<ValueId>,
    },
    Tri {
        outer: &'a ForallSpace<'a>,
        inner_trips_buf: ValueId,
        inner_headers: &'a [HirForallTriplet],
        tri_mask_buf: Option<ValueId>,
    },
}

fn collect_forall_space_vars(space: &ForallSpace<'_>, out: &mut BTreeSet<LocalId>) {
    match space {
        ForallSpace::Rect { triplets, .. } => {
            for t in *triplets {
                out.insert(t.var);
            }
        }
        ForallSpace::Tri {
            outer,
            inner_headers,
            ..
        } => {
            collect_forall_space_vars(outer, out);
            for h in *inner_headers {
                out.insert(h.var);
            }
        }
    }
}

fn emit_forall_space_action<'a, 'm>(
    this: &mut FuncIrGen<'a, 'm>,
    space: &ForallSpace<'_>,
    action: &mut dyn FnMut(&mut FuncIrGen<'a, 'm>),
) {
    match space {
        ForallSpace::Rect { triplets, mask_buf } => {
            let mask_state = mask_buf.map(|mbuf| {
                let s = this.b.alloc_synthetic_local();
                let z = this.b.imm(0);
                this.b.store_local(s, z, StoreKind::I64);
                (mbuf, s)
            });
            emit_nested_action(this, triplets, mask_state, action);
        }
        ForallSpace::Tri {
            outer,
            inner_trips_buf,
            inner_headers,
            tri_mask_buf,
        } => {
            let z = this.b.imm(0);
            let oi_s = this.b.alloc_synthetic_local();
            this.b.store_local(oi_s, z, StoreKind::I64);
            let inner_ms = tri_mask_buf.map(|tmb| {
                let s = this.b.alloc_synthetic_local();
                this.b.store_local(s, z, StoreKind::I64);
                (tmb, s)
            });
            emit_forall_space_action(this, outer, &mut |t1| {
                let oi = t1.b.load_local(oi_s, LoadKind::I64);
                let noi = t1.b.binop_imm(BinOp::Add, oi, 1);
                t1.b.store_local(oi_s, noi, StoreKind::I64);
                let (itrips, _) = t1.load_snap_triplets(*inner_trips_buf, oi, inner_headers);
                emit_nested_action(t1, &itrips, inner_ms, action);
            });
        }
    }
}

fn emit_nested_action<'a, 'm>(
    this: &mut FuncIrGen<'a, 'm>,
    triplets: &[EvalTriplet],
    mask_state: Option<(ValueId, i64)>,
    action: &mut dyn FnMut(&mut FuncIrGen<'a, 'm>),
) {
    if let Some((first, rest)) = triplets.split_first() {
        let s_val = this.b.load_local(first.start_s, LoadKind::I64);
        let trips = this.b.load_local(first.trips_s, LoadKind::I64);
        let rem_slot = this.b.alloc_synthetic_local();
        this.b.store_local(rem_slot, trips, StoreKind::I64);
        this.store_local_i64(first.var, s_val);

        let loop_bb = this.b.new_block();
        let body_bb = this.b.new_block();
        let done_bb = this.b.new_block();
        this.b.jmp(loop_bb);

        this.b.switch_to(loop_bb);
        let t = this.b.load_local(rem_slot, LoadKind::I64);
        let nz = this.b.binop_imm(BinOp::Ne, t, 0);
        this.b.branch_nonzero(nz, body_bb, done_bb);

        this.b.switch_to(body_bb);
        this.terminated = false;
        emit_nested_action(this, rest, mask_state, action);
        let cur = this.load_local_i64(first.var);
        let st = this.b.load_local(first.step_s, LoadKind::I64);
        let next = this.b.binop(BinOp::Add, cur, st);
        this.store_local_i64(first.var, next);
        let t2 = this.b.load_local(rem_slot, LoadKind::I64);
        let nt = this.b.binop_imm(BinOp::Sub, t2, 1);
        this.b.store_local(rem_slot, nt, StoreKind::I64);
        this.b.jmp(loop_bb);

        this.b.switch_to(done_bb);
        this.terminated = false;
    } else if let Some((mbuf, midx_s)) = mask_state {
        let mi = this.b.load_local(midx_s, LoadKind::I64);
        let nmi = this.b.binop_imm(BinOp::Add, mi, 1);
        this.b.store_local(midx_s, nmi, StoreKind::I64);
        let mp = this.b.binop(BinOp::Add, mbuf, mi);
        let cond = this.b.load(mp, LoadKind::U8);
        let do_bb = this.b.new_block();
        let skip_bb = this.b.new_block();
        this.b.branch_nonzero(cond, do_bb, skip_bb);
        this.b.switch_to(do_bb);
        this.terminated = false;
        action(this);
        if !this.terminated {
            this.b.jmp(skip_bb);
        }
        this.b.switch_to(skip_bb);
        this.terminated = false;
    } else {
        action(this);
    }
}

pub(super) fn emit_scatter_loop(
    this: &mut FuncIrGen<'_, '_>,
    total_cnt: ValueId,
    mut body: impl FnMut(&mut FuncIrGen<'_, '_>, ValueId),
) {
    let k_s = this.b.alloc_synthetic_local();
    let z = this.b.imm(0);
    this.b.store_local(k_s, z, StoreKind::I64);
    let head = this.b.new_block();
    let bbb = this.b.new_block();
    let exit = this.b.new_block();
    this.b.jmp(head);
    this.b.switch_to(head);
    let kv = this.b.load_local(k_s, LoadKind::I64);
    let lt = this.b.binop(BinOp::Lt, kv, total_cnt);
    this.b.branch_nonzero(lt, bbb, exit);
    this.b.switch_to(bbb);
    body(this, kv);
    let nk = this.b.binop_imm(BinOp::Add, kv, 1);
    this.b.store_local(k_s, nk, StoreKind::I64);
    this.b.jmp(head);
    this.b.switch_to(exit);
}

fn hir_expr_mentions_any_local(e: &HirExpr, locals: &BTreeSet<LocalId>) -> bool {
    let mut refs = Vec::new();
    collect_hir_expr_local_refs(e, &mut refs);
    refs.iter().any(|lid| locals.contains(lid))
}
