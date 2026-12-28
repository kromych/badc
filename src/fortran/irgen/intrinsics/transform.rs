//! SSA lowering of Fortran transformational array intrinsics (reductions, `MINLOC`/`MAXLOC`,
//! `DOT_PRODUCT`, `MATMUL`, `TRANSPOSE`, `PACK`/`UNPACK`, `SPREAD`, `RESHAPE`, shifts, `TRANSFER`).

use alloc::vec::Vec;

use crate::badc_codegen::ir::{BinOp, FpMask, LoadKind, StoreKind, ValueId};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::target::CallConv;

use crate::fortran::hir::*;
use crate::fortran::types::*;

use super::super::expr::RVal;
use super::super::load_store_for_scalar;
use super::super::runtime::ensure_str_cmp;
use super::super::stmt::FuncIrGen;
use super::inquiry::OptBndScalar;

enum OptMaskEval {
    Scalar(ValueId),
    Array {
        desc_ptr: ValueId,
        owned_buf: Option<(ValueId, bool)>,
        base: BaseType,
        nullable: bool,
    },
}

impl<'a, 'm> FuncIrGen<'a, 'm> {
    pub(super) fn make_1d_desc_dyn(
        &mut self,
        buf: ValueId,
        count: ValueId,
        esz_v: ValueId,
    ) -> RVal {
        let one = self.b.imm(1);
        let dptr = self.alloc_contiguous_desc(buf, esz_v, &[(one, count)]);
        RVal::Array {
            desc_ptr: dptr,
            owned_buf: Some(buf),
        }
    }

    pub(super) fn make_1d_desc(&mut self, buf: ValueId, count: ValueId, esz: i64) -> RVal {
        let esz_v = self.b.imm(esz);
        self.make_1d_desc_dyn(buf, count, esz_v)
    }

    // ---- Array Transformational Intrinsics ----

    /// Split each rank-`rank` vector in `axes` at runtime 1-based dimension `dim_v`,
    /// returning `(selected_per_axis, remaining_out_rank_per_axis)`.
    pub(super) fn split_axes_along_dim(
        &mut self,
        rank: usize,
        dim_v: ValueId,
        axes: &[&[ValueId]],
    ) -> (Vec<ValueId>, Vec<Vec<ValueId>>) {
        let out_rank = rank - 1;
        let m = axes.len();
        let lane_slots: Vec<i64> = (0..m).map(|_| self.b.alloc_synthetic_local()).collect();
        let out_slots: Vec<Vec<i64>> = (0..m)
            .map(|_| {
                (0..out_rank)
                    .map(|_| self.b.alloc_synthetic_local())
                    .collect()
            })
            .collect();
        let run_bb = self.b.new_block();
        for k in 0..rank {
            let case_bb = self.b.new_block();
            let next_bb = (k + 1 < rank).then(|| self.b.new_block());
            if let Some(nb) = next_bb {
                let is_k = self.b.binop_imm(BinOp::Eq, dim_v, (k + 1) as i64);
                self.b.branch_nonzero(is_k, case_bb, nb);
            } else {
                self.b.jmp(case_bb);
            }
            self.b.switch_to(case_bb);
            for a in 0..m {
                self.b
                    .store_local(lane_slots[a], axes[a][k], StoreKind::I64);
                for (j, &os) in out_slots[a].iter().enumerate() {
                    let src_d = if j < k { j } else { j + 1 };
                    self.b.store_local(os, axes[a][src_d], StoreKind::I64);
                }
            }
            self.b.jmp(run_bb);
            if let Some(nb) = next_bb {
                self.b.switch_to(nb);
            }
        }
        self.b.switch_to(run_bb);
        let lane_vals = lane_slots
            .iter()
            .map(|&s| self.b.load_local(s, LoadKind::I64))
            .collect();
        let out_vals = out_slots
            .iter()
            .map(|row| {
                row.iter()
                    .map(|&s| self.b.load_local(s, LoadKind::I64))
                    .collect()
            })
            .collect();
        (lane_vals, out_vals)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn emit_masked_lane_loop(
        &mut self,
        red_ext: ValueId,
        a_base: ValueId,
        a_red_st: ValueId,
        scalar_mask: Option<ValueId>,
        mask_lane: Option<(ValueId, ValueId, LoadKind, bool)>,
        mut on_elem: impl FnMut(&mut Self, ValueId, ValueId),
    ) {
        let skip_after = scalar_mask.map(|mv| {
            let do_bb = self.b.new_block();
            let skip_bb = self.b.new_block();
            self.b.branch_nonzero(mv, do_bb, skip_bb);
            self.b.switch_to(do_bb);
            skip_bb
        });
        let ri_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(ri_s, z, StoreKind::I64);
        let head = self.b.new_block();
        let body = self.b.new_block();
        let exit = self.b.new_block();
        self.b.jmp(head);
        self.b.switch_to(head);
        let ri = self.b.load_local(ri_s, LoadKind::I64);
        let rlt = self.b.binop(BinOp::Lt, ri, red_ext);
        self.b.branch_nonzero(rlt, body, exit);
        self.b.switch_to(body);
        let aoff = self.b.binop(BinOp::Mul, ri, a_red_st);
        let ep = self.b.binop(BinOp::Add, a_base, aoff);
        if let Some((mb, mrs, mlk, m_nullable)) = mask_lane {
            let mv = if m_nullable {
                let mv_s = self.b.alloc_synthetic_local();
                let one = self.b.imm(1);
                self.b.store_local(mv_s, one, StoreKind::I64);
                self.emit_if_present(Some(mb), |this| {
                    let moff = this.b.binop(BinOp::Mul, ri, mrs);
                    let mp = this.b.binop(BinOp::Add, mb, moff);
                    let v = this.b.load(mp, mlk);
                    this.b.store_local(mv_s, v, StoreKind::I64);
                });
                self.b.load_local(mv_s, LoadKind::I64)
            } else {
                let moff = self.b.binop(BinOp::Mul, ri, mrs);
                let mp = self.b.binop(BinOp::Add, mb, moff);
                self.b.load(mp, mlk)
            };
            let step_bb = self.b.new_block();
            let skip_bb = self.b.new_block();
            self.b.branch_nonzero(mv, step_bb, skip_bb);
            self.b.switch_to(step_bb);
            on_elem(self, ri, ep);
            self.b.jmp(skip_bb);
            self.b.switch_to(skip_bb);
        } else {
            on_elem(self, ri, ep);
        }
        let nri = self.b.binop_imm(BinOp::Add, ri, 1);
        self.b.store_local(ri_s, nri, StoreKind::I64);
        self.b.jmp(head);
        self.b.switch_to(exit);
        if let Some(skip_bb) = skip_after {
            self.b.jmp(skip_bb);
            self.b.switch_to(skip_bb);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn emit_dim_reduction_nd(
        &mut self,
        adesc: ValueId,
        mdesc: Option<(ValueId, bool)>,
        rank: usize,
        dim_v: ValueId,
        out_esz_v: ValueId,
        mut reduce_slice: impl FnMut(
            &mut Self,
            ValueId,
            ValueId,
            ValueId,
            Option<ValueId>,
            Option<ValueId>,
            ValueId,
        ),
    ) -> (ValueId, ValueId) {
        let out_rank = rank - 1;
        let abase = self.b.load(adesc, LoadKind::I64);
        let mbase = mdesc.map(|(md, nullable)| {
            if nullable {
                self.load_i64_if_nonnull(md, 0)
            } else {
                self.b.load(md, LoadKind::I64)
            }
        });
        let a_exts: Vec<ValueId> = (0..rank)
            .map(|d| self.desc_load_i64(adesc, desc_dim_extent_off(d)))
            .collect();
        let a_sts: Vec<ValueId> = (0..rank)
            .map(|d| self.desc_load_i64(adesc, desc_dim_stride_off(d)))
            .collect();
        let m_sts: Option<Vec<ValueId>> = mdesc.map(|(md, nullable)| {
            (0..rank)
                .map(|d| {
                    if nullable {
                        self.load_i64_if_nonnull(md, desc_dim_stride_off(d))
                    } else {
                        self.desc_load_i64(md, desc_dim_stride_off(d))
                    }
                })
                .collect()
        });
        let mut axes: Vec<&[ValueId]> = alloc::vec![&a_exts, &a_sts];
        if let Some(ref ms) = m_sts {
            axes.push(ms);
        }
        let (lane, rem) = self.split_axes_along_dim(rank, dim_v, &axes);
        let (red_ext, a_red_st) = (lane[0], lane[1]);
        let m_red_st = lane.get(2).copied();
        let (out_exts, a_out_sts) = (&rem[0], &rem[1]);
        let m_out_sts = rem.get(2);

        let dslot = self
            .b
            .alloc_synthetic_struct(desc_size_bytes(out_rank) as i64, 8);
        let ddesc = self.b.local_addr(dslot);
        let one = self.b.imm(1);
        let dim_pairs: Vec<(ValueId, ValueId)> = out_exts.iter().map(|&ex| (one, ex)).collect();
        let total = self.init_contiguous_desc(ddesc, None, out_esz_v, &dim_pairs);
        let nbytes = self.b.binop(BinOp::Mul, total, out_esz_v);
        let buf = self.emit_malloc(nbytes);
        self.b.store(ddesc, buf, StoreKind::I64);
        let d_sts: Vec<ValueId> = (0..out_rank)
            .map(|d| self.desc_load_i64(ddesc, desc_dim_stride_off(d)))
            .collect();

        let mut bases = alloc::vec![buf, abase];
        let mut strides: Vec<&[ValueId]> = alloc::vec![&d_sts, a_out_sts];
        if let (Some(mb), Some(ms)) = (mbase, m_out_sts) {
            bases.push(mb);
            strides.push(ms);
        }
        self.emit_nd_strided_loop(out_exts, &bases, &strides, |this, ptrs| {
            reduce_slice(
                this,
                ptrs[0],
                ptrs[1],
                a_red_st,
                ptrs.get(2).copied(),
                m_red_st,
                red_ext,
            );
        });
        (ddesc, buf)
    }

    fn eval_optional_mask(&mut self, mask_arg: Option<&HirExpr>) -> Option<OptMaskEval> {
        let me = mask_arg?;
        if me.ty.is_scalar() {
            if let Some(pres) = self.optional_arg_present_val(me) {
                let s = self.b.alloc_synthetic_local();
                let one = self.b.imm(1);
                self.b.store_local(s, one, StoreKind::I64);
                self.emit_if_present(Some(pres), |this| {
                    let v = this.eval_cond_bool(me);
                    this.b.store_local(s, v, StoreKind::I64);
                });
                return Some(OptMaskEval::Scalar(self.b.load_local(s, LoadKind::I64)));
            }
            return Some(OptMaskEval::Scalar(self.eval_cond_bool(me)));
        }
        if let Some(pres) = self.optional_arg_present_val(me) {
            let desc_s = self.b.alloc_synthetic_local();
            let own_s = self.b.alloc_synthetic_local();
            let z = self.b.imm(0);
            self.b.store_local(desc_s, z, StoreKind::I64);
            self.b.store_local(own_s, z, StoreKind::I64);
            self.emit_if_present(Some(pres), |this| {
                if let RVal::Array {
                    desc_ptr,
                    owned_buf,
                } = this.eval_expr(me)
                {
                    this.b.store_local(desc_s, desc_ptr, StoreKind::I64);
                    if let Some(ob) = owned_buf {
                        this.b.store_local(own_s, ob, StoreKind::I64);
                    }
                }
            });
            return Some(OptMaskEval::Array {
                desc_ptr: self.b.load_local(desc_s, LoadKind::I64),
                owned_buf: Some((self.b.load_local(own_s, LoadKind::I64), true)),
                base: me.ty.base,
                nullable: true,
            });
        }
        match self.eval_expr(me) {
            RVal::Array {
                desc_ptr,
                owned_buf,
            } => Some(OptMaskEval::Array {
                desc_ptr,
                owned_buf: owned_buf.map(|ob| (ob, false)),
                base: me.ty.base,
                nullable: false,
            }),
            RVal::Scalar(v) => Some(OptMaskEval::Scalar(v)),
            _ => None,
        }
    }

    fn free_optional_mask(&mut self, mask: Option<OptMaskEval>) {
        if let Some(OptMaskEval::Array {
            owned_buf: Some((ob, nullable)),
            ..
        }) = mask
        {
            if nullable {
                self.emit_if_present(Some(ob), |this| this.emit_free(ob));
            } else {
                self.emit_free(ob);
            }
        }
    }

    fn emit_opt_masked_array_loop(
        &mut self,
        adesc: ValueId,
        rank: usize,
        mask_eval: &Option<OptMaskEval>,
        scalar_mask: Option<ValueId>,
        mut on_active: impl FnMut(&mut Self, ValueId),
        mut on_after: impl FnMut(&mut Self),
    ) {
        match mask_eval {
            Some(OptMaskEval::Array {
                desc_ptr: mdesc,
                base: mb,
                nullable,
                ..
            }) => {
                let (mlk, _, _, _, _) = load_store_for_scalar(*mb);
                let run_zip = |this: &mut Self,
                               on_a: &mut dyn FnMut(&mut Self, ValueId),
                               on_e: &mut dyn FnMut(&mut Self)| {
                    this.emit_array_zip2(adesc, *mdesc, rank, |t2, aptr, mptr| {
                        let mv = t2.b.load(mptr, mlk);
                        let do_bb = t2.b.new_block();
                        let skip_bb = t2.b.new_block();
                        t2.b.branch_nonzero(mv, do_bb, skip_bb);
                        t2.b.switch_to(do_bb);
                        on_a(t2, aptr);
                        t2.b.jmp(skip_bb);
                        t2.b.switch_to(skip_bb);
                        on_e(t2);
                    });
                };
                if *nullable {
                    let m_bb = self.b.new_block();
                    let u_bb = self.b.new_block();
                    let d_bb = self.b.new_block();
                    self.b.branch_nonzero(*mdesc, m_bb, u_bb);
                    self.b.switch_to(m_bb);
                    run_zip(self, &mut on_active, &mut on_after);
                    self.b.jmp(d_bb);
                    self.b.switch_to(u_bb);
                    self.emit_array_foreach(adesc, rank, |t2, aptr| {
                        on_active(t2, aptr);
                        on_after(t2);
                    });
                    self.b.jmp(d_bb);
                    self.b.switch_to(d_bb);
                } else {
                    run_zip(self, &mut on_active, &mut on_after);
                }
            }
            _ => {
                let skip_after = scalar_mask.map(|mv| {
                    let do_bb = self.b.new_block();
                    let skip_bb = self.b.new_block();
                    self.b.branch_nonzero(mv, do_bb, skip_bb);
                    self.b.switch_to(do_bb);
                    skip_bb
                });
                self.emit_array_foreach(adesc, rank, |t2, aptr| {
                    on_active(t2, aptr);
                    on_after(t2);
                });
                if let Some(skip_bb) = skip_after {
                    self.b.jmp(skip_bb);
                    self.b.switch_to(skip_bb);
                }
            }
        }
    }

    pub(super) fn eval_array_reduction(
        &mut self,
        kind: IntrinsicFnKind,
        args: &[Option<HirExpr>],
        res_ty: &FType,
    ) -> RVal {
        let Some(Some(arr_e)) = args.first() else {
            return RVal::Scalar(self.b.imm(0));
        };
        let RVal::Array {
            desc_ptr: adesc,
            owned_buf: aown,
        } = self.eval_expr(arr_e)
        else {
            return RVal::Scalar(self.b.imm(0));
        };
        let rank = arr_e.ty.rank();
        let bt = arr_e.ty.base;
        let mask_eval = self.eval_optional_mask(args.get(2).and_then(Option::as_ref));
        let scalar_mask = match &mask_eval {
            Some(OptMaskEval::Scalar(mv)) => Some(*mv),
            _ => None,
        };

        let char_esz = bt.is_character().then(|| self.load_desc_elem_size(adesc));

        // Full reduction to scalar (no DIM, or rank == 1).
        if args.get(1).and_then(|o| o.as_ref()).is_none() || rank <= 1 {
            let acc_ptr = if let Some(esz) = char_esz {
                let alloc_sz = self.clamp_min_i64(esz, 1);
                self.b
                    .intrinsic(Intrinsic::Alloca as i64, alloc::vec![alloc_sz])
            } else {
                let acc_slot = self
                    .b
                    .alloc_synthetic_struct(self.m.hir.types.base_size_of(bt).max(16) as i64, 8);
                self.b.local_addr(acc_slot)
            };
            self.init_reduction_acc(acc_ptr, kind, bt, char_esz);
            let has_s = (matches!(kind, IntrinsicFnKind::Maxval | IntrinsicFnKind::Minval)
                && bt.is_real())
            .then(|| {
                let s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(s, z, StoreKind::I64);
                s
            });

            self.emit_opt_masked_array_loop(
                adesc,
                rank,
                &mask_eval,
                scalar_mask,
                |this, aptr| {
                    this.accum_reduction_elem(acc_ptr, aptr, kind, bt, char_esz, has_s);
                },
                |_| {},
            );
            self.free_optional_mask(mask_eval);
            if let Some(ob) = aown {
                self.emit_free(ob);
            }
            return if let Some(esz) = char_esz {
                RVal::Char {
                    ptr: acc_ptr,
                    len: esz,
                }
            } else {
                self.load_rval_from_ptr(acc_ptr, bt, None)
            };
        }

        // Arbitrary-rank DIM reduction (`rank >= 2` -> `rank - 1`).
        let dim_v = self.eval_scalar_i64(args[1].as_ref().expect("dim"));
        let out_esz = char_esz.unwrap_or_else(|| self.b.imm(self.elem_size_bytes(res_ty.base)));
        let (mdesc_opt, mlk_opt) = match &mask_eval {
            Some(OptMaskEval::Array {
                desc_ptr,
                base: mb,
                nullable,
                ..
            }) => {
                let (mlk, _, _, _, _) = load_store_for_scalar(*mb);
                (Some((*desc_ptr, *nullable)), Some((mlk, *nullable)))
            }
            _ => (None, None),
        };
        let lane_has_s = (matches!(kind, IntrinsicFnKind::Maxval | IntrinsicFnKind::Minval)
            && bt.is_real())
        .then(|| self.b.alloc_synthetic_local());
        let (ddesc, buf) = self.emit_dim_reduction_nd(
            adesc,
            mdesc_opt,
            rank,
            dim_v,
            out_esz,
            |this, dptr, a_base, a_red_st, m_base_opt, m_red_st_opt, red_ext| {
                this.init_reduction_acc(dptr, kind, bt, char_esz);
                if let Some(hs) = lane_has_s {
                    let z = this.b.imm(0);
                    this.b.store_local(hs, z, StoreKind::I64);
                }
                let mask_lane = match (m_base_opt, m_red_st_opt, mlk_opt) {
                    (Some(mb), Some(mrs), Some((mlk, nullable))) => Some((mb, mrs, mlk, nullable)),
                    _ => None,
                };
                this.emit_masked_lane_loop(
                    red_ext,
                    a_base,
                    a_red_st,
                    scalar_mask,
                    mask_lane,
                    |t, _, ep| t.accum_reduction_elem(dptr, ep, kind, bt, char_esz, lane_has_s),
                );
            },
        );
        self.free_optional_mask(mask_eval);
        if let Some(ob) = aown {
            self.emit_free(ob);
        }
        RVal::Array {
            desc_ptr: ddesc,
            owned_buf: Some(buf),
        }
    }

    pub(super) fn init_reduction_acc(
        &mut self,
        ptr: ValueId,
        kind: IntrinsicFnKind,
        bt: BaseType,
        char_esz: Option<ValueId>,
    ) {
        use IntrinsicFnKind::*;
        if let Some(esz) = char_esz {
            let fill = if kind == Maxval { 0 } else { 0xFF };
            self.emit_guarded_memset(ptr, fill, esz);
            return;
        }
        let init = match (kind, bt) {
            (Sum, BaseType::Integer(_)) => RVal::Scalar(self.b.imm(0)),
            (Sum, BaseType::Real(4)) => RVal::Scalar(self.f32_const(0.0)),
            (Sum, BaseType::Real(8)) => RVal::Scalar(self.f64_const(0.0)),
            (Sum, BaseType::Complex(4)) => RVal::Complex {
                re: self.f32_const(0.0),
                im: self.f32_const(0.0),
                kind: 4,
            },
            (Sum, BaseType::Complex(8)) => RVal::Complex {
                re: self.f64_const(0.0),
                im: self.f64_const(0.0),
                kind: 8,
            },
            (Product, BaseType::Integer(_)) => RVal::Scalar(self.b.imm(1)),
            (Product, BaseType::Real(4)) => RVal::Scalar(self.f32_const(1.0)),
            (Product, BaseType::Real(8)) => RVal::Scalar(self.f64_const(1.0)),
            (Product, BaseType::Complex(4)) => RVal::Complex {
                re: self.f32_const(1.0),
                im: self.f32_const(0.0),
                kind: 4,
            },
            (Product, BaseType::Complex(8)) => RVal::Complex {
                re: self.f64_const(1.0),
                im: self.f64_const(0.0),
                kind: 8,
            },
            (Maxval, BaseType::Integer(1)) => RVal::Scalar(self.b.imm(i64::from(i8::MIN))),
            (Maxval, BaseType::Integer(2)) => RVal::Scalar(self.b.imm(i64::from(i16::MIN))),
            (Maxval, BaseType::Integer(4)) => RVal::Scalar(self.b.imm(i64::from(i32::MIN))),
            (Maxval, BaseType::Integer(_)) => RVal::Scalar(self.b.imm(i64::MIN)),
            (Maxval, BaseType::Real(4)) => RVal::Scalar(self.f32_const(-f32::MAX)),
            (Maxval, BaseType::Real(8)) => RVal::Scalar(self.f64_const(-f64::MAX)),
            (Minval, BaseType::Integer(1)) => RVal::Scalar(self.b.imm(i64::from(i8::MAX))),
            (Minval, BaseType::Integer(2)) => RVal::Scalar(self.b.imm(i64::from(i16::MAX))),
            (Minval, BaseType::Integer(4)) => RVal::Scalar(self.b.imm(i64::from(i32::MAX))),
            (Minval, BaseType::Integer(_)) => RVal::Scalar(self.b.imm(i64::MAX)),
            (Minval, BaseType::Real(4)) => RVal::Scalar(self.f32_const(f32::MAX)),
            (Minval, BaseType::Real(8)) => RVal::Scalar(self.f64_const(f64::MAX)),
            _ => RVal::Scalar(self.b.imm(0)),
        };
        self.store_rval_to_ptr(ptr, &init, bt, None);
    }

    pub(super) fn accum_reduction_elem(
        &mut self,
        acc_ptr: ValueId,
        elem_ptr: ValueId,
        kind: IntrinsicFnKind,
        bt: BaseType,
        char_esz: Option<ValueId>,
        has_s: Option<i64>,
    ) {
        use IntrinsicFnKind::*;
        if let Some(esz) = char_esz {
            let cmp_pc = ensure_str_cmp(self.m);
            let d = self.b.call(
                cmp_pc,
                alloc::vec![elem_ptr, esz, acc_ptr, esz],
                4,
                false,
                FpMask::EMPTY,
                CallConv::Target,
            );
            let take = self
                .b
                .binop_imm(if kind == Maxval { BinOp::Gt } else { BinOp::Lt }, d, 0);
            let upd = self.b.new_block();
            let done = self.b.new_block();
            self.b.branch_nonzero(take, upd, done);
            self.b.switch_to(upd);
            self.emit_guarded_memcpy(acc_ptr, elem_ptr, esz);
            self.b.jmp(done);
            self.b.switch_to(done);
            return;
        }
        let elem = self.load_rval_from_ptr(elem_ptr, bt, None);
        if let Some(hs) = has_s {
            let seen = self.b.load_local(hs, LoadKind::I64);
            let first_bb = self.b.new_block();
            let cmp_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            self.b.branch_nonzero(seen, cmp_bb, first_bb);

            self.b.switch_to(first_bb);
            let one = self.b.imm(1);
            self.b.store_local(hs, one, StoreKind::I64);
            self.store_rval_to_ptr(acc_ptr, &elem, bt, None);
            self.b.jmp(done_bb);

            self.b.switch_to(cmp_bb);
            let acc = self.load_rval_from_ptr(acc_ptr, bt, None);
            let next = match kind {
                Maxval => {
                    self.apply_scalar_intrinsic(Max, &[Some((acc, bt)), Some((elem, bt))], bt)
                }
                Minval => {
                    self.apply_scalar_intrinsic(Min, &[Some((acc, bt)), Some((elem, bt))], bt)
                }
                _ => acc,
            };
            self.store_rval_to_ptr(acc_ptr, &next, bt, None);
            self.b.jmp(done_bb);

            self.b.switch_to(done_bb);
            return;
        }
        let acc = self.load_rval_from_ptr(acc_ptr, bt, None);
        let next = match kind {
            Sum => {
                self.apply_scalar_binary(&crate::fortran::ast::BinaryOp::Add, acc, bt, elem, bt, bt)
            }
            Product => {
                self.apply_scalar_binary(&crate::fortran::ast::BinaryOp::Mul, acc, bt, elem, bt, bt)
            }
            Maxval => self.apply_scalar_intrinsic(Max, &[Some((acc, bt)), Some((elem, bt))], bt),
            Minval => self.apply_scalar_intrinsic(Min, &[Some((acc, bt)), Some((elem, bt))], bt),
            _ => acc,
        };
        self.store_rval_to_ptr(acc_ptr, &next, bt, None);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn emit_extloc_step(
        &mut self,
        ep: ValueId,
        bt: BaseType,
        char_esz: Option<ValueId>,
        is_max: bool,
        back_v: Option<ValueId>,
        has_s: i64,
        best_s: i64,
        best_idx_s: i64,
        cur_idx: ValueId,
    ) {
        if let Some(esz) = char_esz {
            let has = self.b.load_local(has_s, LoadKind::I64);
            let first_bb = self.b.new_block();
            let cmp_bb = self.b.new_block();
            let upd_bb = self.b.new_block();
            let next_bb = self.b.new_block();
            self.b.branch_zero(has, first_bb, cmp_bb);
            self.b.switch_to(first_bb);
            let one = self.b.imm(1);
            self.b.store_local(has_s, one, StoreKind::I64);
            self.b.store_local(best_s, ep, StoreKind::I64);
            self.b.store_local(best_idx_s, cur_idx, StoreKind::I64);
            self.b.jmp(next_bb);
            self.b.switch_to(cmp_bb);
            let bp = self.b.load_local(best_s, LoadKind::I64);
            let cmp_pc = ensure_str_cmp(self.m);
            let d = self.b.call(
                cmp_pc,
                alloc::vec![ep, esz, bp, esz],
                4,
                false,
                FpMask::EMPTY,
                CallConv::Target,
            );
            let strict = self
                .b
                .binop_imm(if is_max { BinOp::Gt } else { BinOp::Lt }, d, 0);
            let better = if let Some(bk) = back_v {
                let eq = self.b.binop_imm(BinOp::Eq, d, 0);
                let tie = self.b.binop(BinOp::And, bk, eq);
                self.b.binop(BinOp::Or, strict, tie)
            } else {
                strict
            };
            self.b.branch_nonzero(better, upd_bb, next_bb);
            self.b.switch_to(upd_bb);
            self.b.store_local(best_s, ep, StoreKind::I64);
            self.b.store_local(best_idx_s, cur_idx, StoreKind::I64);
            self.b.jmp(next_bb);
            self.b.switch_to(next_bb);
            return;
        }
        let rv = self.load_rval_from_ptr(ep, bt, None);
        let RVal::Scalar(v) = rv else { return };
        let has = self.b.load_local(has_s, LoadKind::I64);
        let (val, lk, sk, strict_op, eq_op) = if bt.is_real() {
            (
                self.to_f64(v, bt),
                LoadKind::F64,
                StoreKind::F64,
                if is_max { BinOp::Fgt } else { BinOp::Flt },
                BinOp::Feq,
            )
        } else {
            (
                self.to_i64(v, bt),
                LoadKind::I64,
                StoreKind::I64,
                if is_max { BinOp::Gt } else { BinOp::Lt },
                BinOp::Eq,
            )
        };
        let first_bb = self.b.new_block();
        let cmp_bb = self.b.new_block();
        let upd_bb = self.b.new_block();
        let next_bb = self.b.new_block();
        self.b.branch_zero(has, first_bb, cmp_bb);
        self.b.switch_to(first_bb);
        let one = self.b.imm(1);
        self.b.store_local(has_s, one, StoreKind::I64);
        self.b.store_local(best_s, val, sk);
        self.b.store_local(best_idx_s, cur_idx, StoreKind::I64);
        self.b.jmp(next_bb);
        self.b.switch_to(cmp_bb);
        let bv = self.b.load_local(best_s, lk);
        let strict = if bt.is_real() {
            let ord = self.b.binop(strict_op, val, bv);
            let bv_nan = self.b.binop(BinOp::Fne, bv, bv);
            let val_ok = self.b.binop(BinOp::Feq, val, val);
            let rep_nan = self.b.binop(BinOp::And, bv_nan, val_ok);
            self.b.binop(BinOp::Or, ord, rep_nan)
        } else {
            self.b.binop(strict_op, val, bv)
        };
        let better = if let Some(bk) = back_v {
            let eq = self.b.binop(eq_op, val, bv);
            let tie = self.b.binop(BinOp::And, bk, eq);
            self.b.binop(BinOp::Or, strict, tie)
        } else {
            strict
        };
        self.b.branch_nonzero(better, upd_bb, next_bb);
        self.b.switch_to(upd_bb);
        self.b.store_local(best_s, val, sk);
        self.b.store_local(best_idx_s, cur_idx, StoreKind::I64);
        self.b.jmp(next_bb);
        self.b.switch_to(next_bb);
    }

    pub(super) fn eval_array_extloc(
        &mut self,
        is_max: bool,
        args: &[Option<HirExpr>],
        res_ty: &FType,
    ) -> RVal {
        let Some(Some(arr_e)) = args.first() else {
            return RVal::Scalar(self.b.imm(1));
        };
        let RVal::Array {
            desc_ptr: adesc,
            owned_buf: aown,
        } = self.eval_expr(arr_e)
        else {
            return RVal::Scalar(self.b.imm(1));
        };
        let rank = arr_e.ty.rank();
        let bt = arr_e.ty.base;
        let char_esz = bt.is_character().then(|| self.load_desc_elem_size(adesc));
        let mask_eval = self.eval_optional_mask(args.get(2).and_then(Option::as_ref));
        let scalar_mask = match &mask_eval {
            Some(OptMaskEval::Scalar(mv)) => Some(*mv),
            _ => None,
        };
        let back_v = args.get(4).and_then(|o| o.as_ref()).map(|be| {
            if let Some(pres) = self.optional_arg_present_val(be) {
                let bs = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(bs, z, StoreKind::I64);
                self.emit_if_present(Some(pres), |this| {
                    let v = this.eval_cond_bool(be);
                    this.b.store_local(bs, v, StoreKind::I64);
                });
                self.b.load_local(bs, LoadKind::I64)
            } else {
                self.eval_cond_bool(be)
            }
        });

        // Arbitrary-rank DIM extloc (`rank >= 2` -> `rank - 1` integer array).
        if let Some(Some(dim_e)) = args.get(1)
            && rank >= 2
        {
            let dim_v = self.eval_scalar_i64(dim_e);
            let out_esz = self
                .b
                .imm(self.m.hir.types.base_size_of(res_ty.base).max(1) as i64);
            let (_, out_sk, _, _, _) = load_store_for_scalar(res_ty.base);
            let (mdesc_opt, mlk_opt) = match &mask_eval {
                Some(OptMaskEval::Array {
                    desc_ptr,
                    base: mb,
                    nullable,
                    ..
                }) => {
                    let (mlk, _, _, _, _) = load_store_for_scalar(*mb);
                    (Some((*desc_ptr, *nullable)), Some((mlk, *nullable)))
                }
                _ => (None, None),
            };
            let (ddesc, buf) = self.emit_dim_reduction_nd(
                adesc,
                mdesc_opt,
                rank,
                dim_v,
                out_esz,
                |this, dptr, a_base, a_red_st, m_base_opt, m_red_st_opt, red_ext| {
                    let has_s = this.b.alloc_synthetic_local();
                    let best_s = this.b.alloc_synthetic_local();
                    let best_idx_s = this.b.alloc_synthetic_local();
                    let z = this.b.imm(0);
                    this.b.store_local(has_s, z, StoreKind::I64);
                    this.b.store_local(best_idx_s, z, StoreKind::I64);
                    let mask_lane = match (m_base_opt, m_red_st_opt, mlk_opt) {
                        (Some(mb), Some(mrs), Some((mlk, nullable))) => {
                            Some((mb, mrs, mlk, nullable))
                        }
                        _ => None,
                    };
                    this.emit_masked_lane_loop(
                        red_ext,
                        a_base,
                        a_red_st,
                        scalar_mask,
                        mask_lane,
                        |t, ri, ep| {
                            t.emit_extloc_step(
                                ep, bt, char_esz, is_max, back_v, has_s, best_s, best_idx_s, ri,
                            );
                        },
                    );
                    let has_any = this.b.load_local(has_s, LoadKind::I64);
                    let best_i = this.b.load_local(best_idx_s, LoadKind::I64);
                    let one_based = this.b.binop_imm(BinOp::Add, best_i, 1);
                    let out = this.b.binop(BinOp::Mul, one_based, has_any);
                    this.b.store(dptr, out, out_sk);
                },
            );
            self.free_optional_mask(mask_eval);
            if let Some(ob) = aown {
                self.emit_free(ob);
            }
            return RVal::Array {
                desc_ptr: ddesc,
                owned_buf: Some(buf),
            };
        }

        let best_s = self.b.alloc_synthetic_local();
        let has_s = self.b.alloc_synthetic_local();
        let flat_s = self.b.alloc_synthetic_local();
        let best_flat_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(has_s, z, StoreKind::I64);
        self.b.store_local(flat_s, z, StoreKind::I64);
        self.b.store_local(best_flat_s, z, StoreKind::I64);

        self.emit_opt_masked_array_loop(
            adesc,
            rank,
            &mask_eval,
            scalar_mask,
            |this, ep| {
                let cur_idx = this.b.load_local(flat_s, LoadKind::I64);
                this.emit_extloc_step(
                    ep,
                    bt,
                    char_esz,
                    is_max,
                    back_v,
                    has_s,
                    best_s,
                    best_flat_s,
                    cur_idx,
                );
            },
            |this| {
                let cur_idx = this.b.load_local(flat_s, LoadKind::I64);
                let nf = this.b.binop_imm(BinOp::Add, cur_idx, 1);
                this.b.store_local(flat_s, nf, StoreKind::I64);
            },
        );
        self.free_optional_mask(mask_eval);

        // Decompose 0-based column-major `best_flat` into 1-based coordinates `[i_0, i_1, ...]`.
        let rem_init = self.b.load_local(best_flat_s, LoadKind::I64);
        let has_any = self.b.load_local(has_s, LoadKind::I64);
        if res_ty.is_scalar() {
            let one_based = self.b.binop_imm(BinOp::Add, rem_init, 1);
            let out = self.b.binop(BinOp::Mul, one_based, has_any);
            if let Some(ob) = aown {
                self.emit_free(ob);
            }
            return self.coerce_rval_base(RVal::Scalar(out), BaseType::INT8, res_ty.base);
        }
        let esz = self.m.hir.types.base_size_of(res_ty.base).max(1) as i64;
        let nb = self.b.imm((rank.max(1) as i64) * esz);
        let buf = self.emit_calloc(nb);
        let (_, sk, _, _, _) = load_store_for_scalar(res_ty.base);
        let decomp_bb = self.b.new_block();
        let after_bb = self.b.new_block();
        self.b.branch_nonzero(has_any, decomp_bb, after_bb);
        self.b.switch_to(decomp_bb);
        let mut rem = rem_init;
        for d in 0..rank {
            let ex = self.desc_load_i64(adesc, desc_dim_extent_off(d));
            let coord = if d + 1 < rank {
                let c = self.b.binop(BinOp::Modu, rem, ex);
                rem = self.b.binop(BinOp::Divu, rem, ex);
                c
            } else {
                rem
            };
            let coord1 = self.b.binop_imm(BinOp::Add, coord, 1);
            let dp = self.b.binop_imm(BinOp::Add, buf, (d as i64) * esz);
            self.b.store(dp, coord1, sk);
        }
        self.b.jmp(after_bb);
        self.b.switch_to(after_bb);
        if let Some(ob) = aown {
            self.emit_free(ob);
        }
        let rk_v = self.b.imm(rank as i64);
        self.make_1d_desc(buf, rk_v, esz)
    }

    pub(super) fn eval_logical_reduction(
        &mut self,
        kind: IntrinsicFnKind,
        args: &[Option<HirExpr>],
        res_ty: &FType,
    ) -> RVal {
        use IntrinsicFnKind::*;
        let Some(Some(mask_e)) = args.first() else {
            return RVal::Scalar(self.b.imm(0));
        };
        let RVal::Array {
            desc_ptr,
            owned_buf,
        } = self.eval_expr(mask_e)
        else {
            return RVal::Scalar(self.b.imm(0));
        };
        let rank = mask_e.ty.rank();
        let (mlk, _, _, _, _) = load_store_for_scalar(mask_e.ty.base);
        if let Some(Some(dim_e)) = args.get(1)
            && rank >= 2
        {
            let dim_v = self.eval_scalar_i64(dim_e);
            let out_esz = self
                .b
                .imm(self.m.hir.types.base_size_of(res_ty.base).max(1) as i64);
            let (_, out_sk, _, _, _) = load_store_for_scalar(res_ty.base);
            let (ddesc, buf) = self.emit_dim_reduction_nd(
                desc_ptr,
                None,
                rank,
                dim_v,
                out_esz,
                |this, dptr, a_base, a_red_st, _, _, red_ext| {
                    let acc_s = this.b.alloc_synthetic_local();
                    let init = this.b.imm(i64::from(kind == All));
                    this.b.store_local(acc_s, init, StoreKind::I64);
                    this.emit_masked_lane_loop(
                        red_ext,
                        a_base,
                        a_red_st,
                        None,
                        None,
                        |t, _, mp| {
                            let v = t.b.load(mp, mlk);
                            let bval = t.b.binop_imm(BinOp::Ne, v, 0);
                            let cur = t.b.load_local(acc_s, LoadKind::I64);
                            let nxt = match kind {
                                All => t.b.binop(BinOp::And, cur, bval),
                                Any => t.b.binop(BinOp::Or, cur, bval),
                                Count => t.b.binop(BinOp::Add, cur, bval),
                                _ => cur,
                            };
                            t.b.store_local(acc_s, nxt, StoreKind::I64);
                        },
                    );
                    let fin = this.b.load_local(acc_s, LoadKind::I64);
                    this.b.store(dptr, fin, out_sk);
                },
            );
            if let Some(ob) = owned_buf {
                self.emit_free(ob);
            }
            return RVal::Array {
                desc_ptr: ddesc,
                owned_buf: Some(buf),
            };
        }

        let acc_s = self.b.alloc_synthetic_local();
        let init = self.b.imm(i64::from(kind == All));
        self.b.store_local(acc_s, init, StoreKind::I64);
        self.emit_array_foreach(desc_ptr, rank, |this, mp| {
            let v = this.b.load(mp, mlk);
            let bval = this.b.binop_imm(BinOp::Ne, v, 0);
            let cur = this.b.load_local(acc_s, LoadKind::I64);
            let nxt = match kind {
                All => this.b.binop(BinOp::And, cur, bval),
                Any => this.b.binop(BinOp::Or, cur, bval),
                Count => this.b.binop(BinOp::Add, cur, bval),
                _ => cur,
            };
            this.b.store_local(acc_s, nxt, StoreKind::I64);
        });
        if let Some(ob) = owned_buf {
            self.emit_free(ob);
        }
        let fin = self.b.load_local(acc_s, LoadKind::I64);
        self.coerce_rval_base(RVal::Scalar(fin), BaseType::INT8, res_ty.base)
    }

    pub(super) fn eval_dot_product(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
        let (Some(Some(ae)), Some(Some(be))) = (args.first(), args.get(1)) else {
            return RVal::Scalar(self.b.imm(0));
        };
        let RVal::Array {
            desc_ptr: adesc,
            owned_buf: aown,
        } = self.eval_expr(ae)
        else {
            return RVal::Scalar(self.b.imm(0));
        };
        let RVal::Array {
            desc_ptr: bdesc,
            owned_buf: bown,
        } = self.eval_expr(be)
        else {
            if let Some(ob) = aown {
                self.emit_free(ob);
            }
            return RVal::Scalar(self.b.imm(0));
        };
        let rb = res_ty.base;
        let ab = ae.ty.base;
        let bb = be.ty.base;
        let acc_slot = self
            .b
            .alloc_synthetic_struct(self.m.hir.types.base_size_of(rb).max(16) as i64, 8);
        let acc_ptr = self.b.local_addr(acc_slot);
        self.init_reduction_acc(acc_ptr, IntrinsicFnKind::Sum, rb, None);

        self.emit_array_zip2(adesc, bdesc, 1, |this, ap, bp| {
            let av = this.load_rval_from_ptr(ap, ab, None);
            let av = if let RVal::Complex { re, im, kind } = av {
                let nim = this.b.fneg(im);
                let nim = if kind <= 4 { this.b.mark_f32(nim) } else { nim };
                RVal::Complex { re, im: nim, kind }
            } else {
                av
            };
            let bv = this.load_rval_from_ptr(bp, bb, None);
            let acc = this.load_rval_from_ptr(acc_ptr, rb, None);
            let next = if rb.is_logical() {
                let prod = this.apply_scalar_binary(
                    &crate::fortran::ast::BinaryOp::And,
                    av,
                    ab,
                    bv,
                    bb,
                    rb,
                );
                this.apply_scalar_binary(&crate::fortran::ast::BinaryOp::Or, acc, rb, prod, rb, rb)
            } else {
                let prod = this.apply_scalar_binary(
                    &crate::fortran::ast::BinaryOp::Mul,
                    av,
                    ab,
                    bv,
                    bb,
                    rb,
                );
                this.apply_scalar_binary(&crate::fortran::ast::BinaryOp::Add, acc, rb, prod, rb, rb)
            };
            this.store_rval_to_ptr(acc_ptr, &next, rb, None);
        });
        if let Some(ob) = aown {
            self.emit_free(ob);
        }
        if let Some(ob) = bown {
            self.emit_free(ob);
        }
        self.load_rval_from_ptr(acc_ptr, rb, None)
    }

    pub(super) fn eval_matmul(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
        let (Some(Some(ae)), Some(Some(be))) = (args.first(), args.get(1)) else {
            return RVal::Scalar(self.b.imm(0));
        };
        let ra = ae.ty.rank();
        let rb_rank = be.ty.rank();
        if !matches!((ra, rb_rank), (2, 2) | (2, 1) | (1, 2)) {
            return RVal::Scalar(self.b.imm(0));
        }
        let RVal::Array {
            desc_ptr: adesc,
            owned_buf: aown,
        } = self.eval_expr(ae)
        else {
            return RVal::Scalar(self.b.imm(0));
        };
        let RVal::Array {
            desc_ptr: bdesc,
            owned_buf: bown,
        } = self.eval_expr(be)
        else {
            if let Some(ob) = aown {
                self.emit_free(ob);
            }
            return RVal::Scalar(self.b.imm(0));
        };

        let ab = ae.ty.base;
        let bb = be.ty.base;
        let res_b = res_ty.base;
        let esz = self.m.hir.types.base_size_of(res_b).max(1) as i64;
        let abase = self.b.load(adesc, LoadKind::I64);
        let bbase = self.b.load(bdesc, LoadKind::I64);

        let one = self.b.imm(1);
        let z = self.b.imm(0);
        let (m_ext, k_ext, n_ext, sa_i, sa_k, sb_k, sb_j) = if ra == 2 && rb_rank == 2 {
            (
                self.desc_load_i64(adesc, desc_dim_extent_off(0)),
                self.desc_load_i64(adesc, desc_dim_extent_off(1)),
                self.desc_load_i64(bdesc, desc_dim_extent_off(1)),
                self.desc_load_i64(adesc, desc_dim_stride_off(0)),
                self.desc_load_i64(adesc, desc_dim_stride_off(1)),
                self.desc_load_i64(bdesc, desc_dim_stride_off(0)),
                self.desc_load_i64(bdesc, desc_dim_stride_off(1)),
            )
        } else if ra == 2 && rb_rank == 1 {
            (
                self.desc_load_i64(adesc, desc_dim_extent_off(0)),
                self.desc_load_i64(adesc, desc_dim_extent_off(1)),
                one,
                self.desc_load_i64(adesc, desc_dim_stride_off(0)),
                self.desc_load_i64(adesc, desc_dim_stride_off(1)),
                self.desc_load_i64(bdesc, desc_dim_stride_off(0)),
                z,
            )
        } else {
            (
                one,
                self.desc_load_i64(adesc, desc_dim_extent_off(0)),
                self.desc_load_i64(bdesc, desc_dim_extent_off(1)),
                z,
                self.desc_load_i64(adesc, desc_dim_stride_off(0)),
                self.desc_load_i64(bdesc, desc_dim_stride_off(0)),
                self.desc_load_i64(bdesc, desc_dim_stride_off(1)),
            )
        };

        let total = self.b.binop(BinOp::Mul, m_ext, n_ext);
        let esz_v = self.b.imm(esz);
        let nbytes = self.b.binop(BinOp::Mul, total, esz_v);
        let buf = self.emit_malloc(nbytes);

        let j_s = self.b.alloc_synthetic_local();
        let i_s = self.b.alloc_synthetic_local();
        let k_s = self.b.alloc_synthetic_local();
        self.b.store_local(j_s, z, StoreKind::I64);
        let j_head = self.b.new_block();
        let j_body = self.b.new_block();
        let i_head = self.b.new_block();
        let i_body = self.b.new_block();
        let k_head = self.b.new_block();
        let k_body = self.b.new_block();
        let i_next = self.b.new_block();
        let j_next = self.b.new_block();
        let done = self.b.new_block();
        self.b.jmp(j_head);

        self.b.switch_to(j_head);
        let jv = self.b.load_local(j_s, LoadKind::I64);
        let jlt = self.b.binop(BinOp::Lt, jv, n_ext);
        self.b.branch_nonzero(jlt, j_body, done);

        self.b.switch_to(j_body);
        self.b.store_local(i_s, z, StoreKind::I64);
        self.b.jmp(i_head);

        self.b.switch_to(i_head);
        let iv = self.b.load_local(i_s, LoadKind::I64);
        let ilt = self.b.binop(BinOp::Lt, iv, m_ext);
        self.b.branch_nonzero(ilt, i_body, j_next);

        self.b.switch_to(i_body);
        let jv_c = self.b.load_local(j_s, LoadKind::I64);
        let jm = self.b.binop(BinOp::Mul, jv_c, m_ext);
        let c_idx = self.b.binop(BinOp::Add, iv, jm);
        let c_off = self.b.binop(BinOp::Mul, c_idx, esz_v);
        let c_ptr = self.b.binop(BinOp::Add, buf, c_off);
        self.init_reduction_acc(c_ptr, IntrinsicFnKind::Sum, res_b, None);
        self.b.store_local(k_s, z, StoreKind::I64);
        self.b.jmp(k_head);

        self.b.switch_to(k_head);
        let kv = self.b.load_local(k_s, LoadKind::I64);
        let klt = self.b.binop(BinOp::Lt, kv, k_ext);
        self.b.branch_nonzero(klt, k_body, i_next);

        self.b.switch_to(k_body);
        let iv_k = self.b.load_local(i_s, LoadKind::I64);
        let jv_k = self.b.load_local(j_s, LoadKind::I64);
        let a_o1 = self.b.binop(BinOp::Mul, iv_k, sa_i);
        let a_o2 = self.b.binop(BinOp::Mul, kv, sa_k);
        let a_off = self.b.binop(BinOp::Add, a_o1, a_o2);
        let a_ptr = self.b.binop(BinOp::Add, abase, a_off);
        let b_o1 = self.b.binop(BinOp::Mul, kv, sb_k);
        let b_o2 = self.b.binop(BinOp::Mul, jv_k, sb_j);
        let b_off = self.b.binop(BinOp::Add, b_o1, b_o2);
        let b_ptr = self.b.binop(BinOp::Add, bbase, b_off);
        let av = self.load_rval_from_ptr(a_ptr, ab, None);
        let bv = self.load_rval_from_ptr(b_ptr, bb, None);
        let acc = self.load_rval_from_ptr(c_ptr, res_b, None);
        let sum = if res_b.is_logical() {
            let prod = self.apply_scalar_binary(
                &crate::fortran::ast::BinaryOp::And,
                av,
                ab,
                bv,
                bb,
                res_b,
            );
            self.apply_scalar_binary(
                &crate::fortran::ast::BinaryOp::Or,
                acc,
                res_b,
                prod,
                res_b,
                res_b,
            )
        } else {
            let prod = self.apply_scalar_binary(
                &crate::fortran::ast::BinaryOp::Mul,
                av,
                ab,
                bv,
                bb,
                res_b,
            );
            self.apply_scalar_binary(
                &crate::fortran::ast::BinaryOp::Add,
                acc,
                res_b,
                prod,
                res_b,
                res_b,
            )
        };
        self.store_rval_to_ptr(c_ptr, &sum, res_b, None);
        let nk = self.b.binop_imm(BinOp::Add, kv, 1);
        self.b.store_local(k_s, nk, StoreKind::I64);
        self.b.jmp(k_head);

        self.b.switch_to(i_next);
        let ni = self.b.binop_imm(BinOp::Add, iv, 1);
        self.b.store_local(i_s, ni, StoreKind::I64);
        self.b.jmp(i_head);

        self.b.switch_to(j_next);
        let nj = self.b.binop_imm(BinOp::Add, jv, 1);
        self.b.store_local(j_s, nj, StoreKind::I64);
        self.b.jmp(j_head);

        self.b.switch_to(done);
        if let Some(ob) = aown {
            self.emit_free(ob);
        }
        if let Some(ob) = bown {
            self.emit_free(ob);
        }

        if ra == 2 && rb_rank == 2 {
            let dptr = self.alloc_contiguous_desc(buf, esz_v, &[(one, m_ext), (one, n_ext)]);
            RVal::Array {
                desc_ptr: dptr,
                owned_buf: Some(buf),
            }
        } else {
            let out_n = if ra == 2 { m_ext } else { n_ext };
            self.make_1d_desc(buf, out_n, esz)
        }
    }

    pub(super) fn eval_transpose(&mut self, args: &[Option<HirExpr>], _res_ty: &FType) -> RVal {
        let Some(Some(ae)) = args.first() else {
            return RVal::Scalar(self.b.imm(0));
        };
        if ae.ty.rank() != 2 {
            return RVal::Scalar(self.b.imm(0));
        }
        let RVal::Array {
            desc_ptr: adesc,
            owned_buf,
        } = self.eval_expr(ae)
        else {
            return RVal::Scalar(self.b.imm(0));
        };
        let dslot = self.b.alloc_synthetic_struct(desc_size_bytes(2) as i64, 8);
        let ndesc = self.b.local_addr(dslot);
        let one = self.b.imm(1);
        let two = self.b.imm(2);
        let bp = self.b.load(adesc, LoadKind::I64);
        let esz = self.load_desc_elem_size(adesc);
        let ex0 = self.desc_load_i64(adesc, desc_dim_extent_off(0));
        let st0 = self.desc_load_i64(adesc, desc_dim_stride_off(0));
        let ex1 = self.desc_load_i64(adesc, desc_dim_extent_off(1));
        let st1 = self.desc_load_i64(adesc, desc_dim_stride_off(1));
        self.b.store(ndesc, bp, StoreKind::I64);
        self.desc_store_i64(ndesc, DESC_OFF_ELEM_SIZE, esz);
        self.desc_store_i64(ndesc, DESC_OFF_RANK, two);
        self.desc_store_i64(ndesc, desc_dim_lower_off(0), one);
        self.desc_store_i64(ndesc, desc_dim_extent_off(0), ex1);
        self.desc_store_i64(ndesc, desc_dim_stride_off(0), st1);
        self.desc_store_i64(ndesc, desc_dim_lower_off(1), one);
        self.desc_store_i64(ndesc, desc_dim_extent_off(1), ex0);
        self.desc_store_i64(ndesc, desc_dim_stride_off(1), st0);
        let (tdesc, tbuf) = self.clone_array_to_temp(ndesc, 2, ae.ty.base);
        if let Some(ob) = owned_buf {
            self.emit_free_array_temp(adesc, ob, &ae.ty);
        }
        RVal::Array {
            desc_ptr: tdesc,
            owned_buf: Some(tbuf),
        }
    }

    pub(super) fn eval_pack(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
        let (Some(Some(ae)), Some(Some(me))) = (args.first(), args.get(1)) else {
            return RVal::Scalar(self.b.imm(0));
        };
        let RVal::Array {
            desc_ptr: adesc,
            owned_buf: aown,
        } = self.eval_expr(ae)
        else {
            return RVal::Scalar(self.b.imm(0));
        };
        let rank = ae.ty.rank();
        let bt = res_ty.base;
        let esz_v = self.load_desc_elem_size(adesc);

        let mut total = self.b.imm(1);
        for d in 0..rank {
            let ex = self.desc_load_i64(adesc, desc_dim_extent_off(d));
            total = self.b.binop(BinOp::Mul, total, ex);
        }

        let vec_eval = args.get(2).and_then(|o| o.as_ref()).and_then(|ve| {
            if let Some(pres) = self.optional_arg_present_val(ve) {
                let vd_s = self.b.alloc_synthetic_local();
                let vo_s = self.b.alloc_synthetic_local();
                let ve_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(vd_s, z, StoreKind::I64);
                self.b.store_local(vo_s, z, StoreKind::I64);
                self.b.store_local(ve_s, z, StoreKind::I64);
                self.emit_if_present(Some(pres), |this| {
                    if let RVal::Array {
                        desc_ptr,
                        owned_buf,
                    } = this.eval_expr(ve)
                    {
                        this.b.store_local(vd_s, desc_ptr, StoreKind::I64);
                        let vext = this.desc_load_i64(desc_ptr, desc_dim_extent_off(0));
                        this.b.store_local(ve_s, vext, StoreKind::I64);
                        if let Some(ob) = owned_buf {
                            this.b.store_local(vo_s, ob, StoreKind::I64);
                        }
                    }
                });
                Some((
                    self.b.load_local(vd_s, LoadKind::I64),
                    Some((self.b.load_local(vo_s, LoadKind::I64), true)),
                    self.b.load_local(ve_s, LoadKind::I64),
                    ve.ty.clone(),
                    true,
                ))
            } else if let RVal::Array {
                desc_ptr,
                owned_buf,
            } = self.eval_expr(ve)
            {
                let vext = self.desc_load_i64(desc_ptr, desc_dim_extent_off(0));
                Some((
                    desc_ptr,
                    owned_buf.map(|ob| (ob, false)),
                    vext,
                    ve.ty.clone(),
                    false,
                ))
            } else {
                None
            }
        });
        let alloc_cnt = if let Some((_, _, vext, _, _)) = &vec_eval {
            self.max_i64(total, *vext)
        } else {
            total
        };
        let nbytes = self.b.binop(BinOp::Mul, alloc_cnt, esz_v);
        let buf = self.emit_alloc_buf(nbytes, bt);
        let cnt_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(cnt_s, z, StoreKind::I64);

        if me.ty.is_array() {
            let RVal::Array {
                desc_ptr: mdesc,
                owned_buf: mown,
            } = self.eval_expr(me)
            else {
                if let Some((vdesc, Some((vob, vnull)), _, ref vty, _)) = vec_eval {
                    if vnull {
                        self.emit_if_present(Some(vob), |this| {
                            this.emit_free_array_temp(vdesc, vob, vty);
                        });
                    } else {
                        self.emit_free_array_temp(vdesc, vob, vty);
                    }
                }
                if let Some(ob) = aown {
                    self.emit_free_array_temp(adesc, ob, &ae.ty);
                }
                return self.make_1d_desc_dyn(buf, z, esz_v);
            };
            let (mlk, _, _, _, _) = load_store_for_scalar(me.ty.base);
            self.emit_array_zip2(adesc, mdesc, rank, |this, ap, mp| {
                let mv = this.b.load(mp, mlk);
                let take = this.b.new_block();
                let skip = this.b.new_block();
                this.b.branch_nonzero(mv, take, skip);
                this.b.switch_to(take);
                let rv = this.load_rval_from_ptr(ap, bt, Some(esz_v));
                let idx = this.b.load_local(cnt_s, LoadKind::I64);
                let doff = this.b.binop(BinOp::Mul, idx, esz_v);
                let dp = this.b.binop(BinOp::Add, buf, doff);
                this.store_rval_to_ptr(dp, &rv, bt, Some(esz_v));
                let ni = this.b.binop_imm(BinOp::Add, idx, 1);
                this.b.store_local(cnt_s, ni, StoreKind::I64);
                this.b.jmp(skip);
                this.b.switch_to(skip);
            });
            if let Some(ob) = mown {
                self.emit_free(ob);
            }
        } else {
            let cond = self.eval_cond_bool(me);
            let do_bb = self.b.new_block();
            let done = self.b.new_block();
            self.b.branch_nonzero(cond, do_bb, done);
            self.b.switch_to(do_bb);
            self.emit_array_foreach(adesc, rank, |this, ap| {
                let rv = this.load_rval_from_ptr(ap, bt, Some(esz_v));
                let idx = this.b.load_local(cnt_s, LoadKind::I64);
                let doff = this.b.binop(BinOp::Mul, idx, esz_v);
                let dp = this.b.binop(BinOp::Add, buf, doff);
                this.store_rval_to_ptr(dp, &rv, bt, Some(esz_v));
                let ni = this.b.binop_imm(BinOp::Add, idx, 1);
                this.b.store_local(cnt_s, ni, StoreKind::I64);
            });
            self.b.jmp(done);
            self.b.switch_to(done);
        }

        if let Some((vdesc, vown, vext, ref vty, vnull)) = vec_eval {
            let vpres = vnull.then_some(vdesc);
            self.emit_if_present(vpres, |this| {
                let vbt = vty.base;
                let vbase = this.b.load(vdesc, LoadKind::I64);
                let vst = this.desc_load_i64(vdesc, desc_dim_stride_off(0));
                let vesz = this.load_desc_elem_size(vdesc);
                let head = this.b.new_block();
                let body = this.b.new_block();
                let done = this.b.new_block();
                this.b.jmp(head);
                this.b.switch_to(head);
                let idx = this.b.load_local(cnt_s, LoadKind::I64);
                let lt = this.b.binop(BinOp::Lt, idx, vext);
                this.b.branch_nonzero(lt, body, done);
                this.b.switch_to(body);
                let voff = this.b.binop(BinOp::Mul, idx, vst);
                let vp = this.b.binop(BinOp::Add, vbase, voff);
                let rv = this.load_rval_from_ptr(vp, vbt, Some(vesz));
                let rv = this.coerce_rval_base(rv, vbt, bt);
                let doff = this.b.binop(BinOp::Mul, idx, esz_v);
                let dp = this.b.binop(BinOp::Add, buf, doff);
                this.store_rval_to_ptr(dp, &rv, bt, Some(esz_v));
                let ni = this.b.binop_imm(BinOp::Add, idx, 1);
                this.b.store_local(cnt_s, ni, StoreKind::I64);
                this.b.jmp(head);
                this.b.switch_to(done);
                if let Some((ob, onull)) = vown {
                    if onull {
                        this.emit_if_present(Some(ob), |t2| {
                            t2.emit_free_array_temp(vdesc, ob, vty);
                        });
                    } else {
                        this.emit_free_array_temp(vdesc, ob, vty);
                    }
                }
            });
        }
        if let Some(ob) = aown {
            self.emit_free_array_temp(adesc, ob, &ae.ty);
        }
        let cnt = self.b.load_local(cnt_s, LoadKind::I64);
        self.make_1d_desc_dyn(buf, cnt, esz_v)
    }

    pub(super) fn eval_unpack(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
        let (Some(Some(ve)), Some(Some(me)), Some(Some(fe))) =
            (args.first(), args.get(1), args.get(2))
        else {
            return RVal::Scalar(self.b.imm(0));
        };
        let RVal::Array {
            desc_ptr: vdesc,
            owned_buf: vown,
        } = self.eval_expr(ve)
        else {
            return RVal::Scalar(self.b.imm(0));
        };
        let RVal::Array {
            desc_ptr: mdesc,
            owned_buf: mown,
        } = self.eval_expr(me)
        else {
            if let Some(ob) = vown {
                self.emit_free_array_temp(vdesc, ob, &ve.ty);
            }
            return RVal::Scalar(self.b.imm(0));
        };
        let rank = me.ty.rank();
        let bt = res_ty.base;
        let esz_v = self.load_desc_elem_size(vdesc);
        let need_zero = self.m.hir.types.type_has_allocatable(&FType::scalar(bt));
        let (ddesc, dbuf) = self.alloc_temp_array_like_esz(mdesc, rank, esz_v, need_zero);
        let (mlk, _, _, _, _) = load_store_for_scalar(me.ty.base);
        let vbase = self.b.load(vdesc, LoadKind::I64);
        let vst = self.desc_load_i64(vdesc, desc_dim_stride_off(0));
        let vi_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(vi_s, z, StoreKind::I64);
        let f_base = fe.ty.base;
        let f_scalar = (!fe.ty.is_array()).then(|| {
            let rv = self.eval_expr(fe);
            self.coerce_rval_base(rv, f_base, bt)
        });
        let f_arr = fe.ty.is_array().then(|| self.eval_expr(fe));

        #[allow(clippy::too_many_arguments)]
        fn emit_unpack_elem(
            this: &mut FuncIrGen<'_, '_>,
            dp: ValueId,
            mp: ValueId,
            mlk: LoadKind,
            vi_s: i64,
            vbase: ValueId,
            vst: ValueId,
            bt: BaseType,
            esz_v: ValueId,
            on_false: impl FnOnce(&mut FuncIrGen<'_, '_>, ValueId),
        ) {
            let mv = this.b.load(mp, mlk);
            let t_bb = this.b.new_block();
            let f_bb = this.b.new_block();
            let ok = this.b.new_block();
            this.b.branch_nonzero(mv, t_bb, f_bb);
            this.b.switch_to(t_bb);
            let vi = this.b.load_local(vi_s, LoadKind::I64);
            let voff = this.b.binop(BinOp::Mul, vi, vst);
            let vp = this.b.binop(BinOp::Add, vbase, voff);
            let rv = this.load_rval_from_ptr(vp, bt, Some(esz_v));
            this.store_rval_to_ptr(dp, &rv, bt, Some(esz_v));
            let nvi = this.b.binop_imm(BinOp::Add, vi, 1);
            this.b.store_local(vi_s, nvi, StoreKind::I64);
            this.b.jmp(ok);
            this.b.switch_to(f_bb);
            on_false(this, dp);
            this.b.jmp(ok);
            this.b.switch_to(ok);
        }

        if let Some(RVal::Array {
            desc_ptr: fdesc, ..
        }) = f_arr
        {
            let f_esz = self.load_desc_elem_size(fdesc);
            self.emit_array_zip3(ddesc, mdesc, fdesc, rank, |this, dp, mp, fp| {
                emit_unpack_elem(this, dp, mp, mlk, vi_s, vbase, vst, bt, esz_v, |t, d| {
                    let frv = t.load_rval_from_ptr(fp, f_base, Some(f_esz));
                    let frv = t.coerce_rval_base(frv, f_base, bt);
                    t.store_rval_to_ptr(d, &frv, bt, Some(esz_v));
                });
            });
        } else if let Some(fs) = f_scalar {
            self.emit_array_zip2(ddesc, mdesc, rank, |this, dp, mp| {
                emit_unpack_elem(this, dp, mp, mlk, vi_s, vbase, vst, bt, esz_v, |t, d| {
                    t.store_rval_to_ptr(d, &fs, bt, Some(esz_v));
                });
            });
            self.emit_cleanup_scalar_rval(&fs);
        }
        if let Some(RVal::Array {
            desc_ptr: fdesc,
            owned_buf: Some(fb),
        }) = f_arr
        {
            self.emit_free_array_temp(fdesc, fb, &fe.ty);
        }
        if let Some(ob) = vown {
            self.emit_free_array_temp(vdesc, ob, &ve.ty);
        }
        if let Some(ob) = mown {
            self.emit_free(ob);
        }
        RVal::Array {
            desc_ptr: ddesc,
            owned_buf: Some(dbuf),
        }
    }

    pub(super) fn eval_spread(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
        let (Some(Some(se)), Some(Some(de)), Some(Some(ne))) =
            (args.first(), args.get(1), args.get(2))
        else {
            return RVal::Scalar(self.b.imm(0));
        };
        let ncopies_raw = self.eval_scalar_i64(ne);
        let ncopies = self.clamp_min_i64(ncopies_raw, 0);
        let bt = res_ty.base;
        if se.ty.is_scalar() {
            let sv = self.eval_expr(se);
            let esz_v = if let RVal::Char { len, .. } = sv {
                self.clamp_min_i64(len, 0)
            } else {
                self.b.imm(self.m.hir.types.base_size_of(bt).max(1) as i64)
            };
            let nb = self.b.binop(BinOp::Mul, ncopies, esz_v);
            let buf = self.emit_alloc_buf(nb, bt);
            let d = self.make_1d_desc_dyn(buf, ncopies, esz_v);
            if let RVal::Array { desc_ptr, .. } = d {
                self.emit_array_foreach(desc_ptr, 1, |this, p| {
                    this.store_rval_to_ptr(p, &sv, bt, Some(esz_v));
                });
            }
            self.emit_cleanup_scalar_rval(&sv);
            return d;
        }
        let RVal::Array {
            desc_ptr: sdesc,
            owned_buf: sown,
        } = self.eval_expr(se)
        else {
            return RVal::Scalar(self.b.imm(0));
        };
        let src_rank = se.ty.rank();
        let out_rank = src_rank + 1;
        let esz_v = self.load_desc_elem_size(sdesc);
        let sbase = self.b.load(sdesc, LoadKind::I64);
        let s_exts: Vec<ValueId> = (0..src_rank)
            .map(|d| self.desc_load_i64(sdesc, desc_dim_extent_off(d)))
            .collect();
        let s_sts: Vec<ValueId> = (0..src_rank)
            .map(|d| self.desc_load_i64(sdesc, desc_dim_stride_off(d)))
            .collect();
        let dim = self.eval_scalar_i64(de);

        let out_ext_s: Vec<i64> = (0..out_rank)
            .map(|_| self.b.alloc_synthetic_local())
            .collect();
        let view_st_s: Vec<i64> = (0..out_rank)
            .map(|_| self.b.alloc_synthetic_local())
            .collect();
        let go_bb = self.b.new_block();
        let z = self.b.imm(0);
        for k in 0..out_rank {
            let case_bb = self.b.new_block();
            let next_bb = (k + 1 < out_rank).then(|| self.b.new_block());
            if let Some(nb) = next_bb {
                let is_k = self.b.binop_imm(BinOp::Eq, dim, (k + 1) as i64);
                self.b.branch_nonzero(is_k, case_bb, nb);
            } else {
                self.b.jmp(case_bb);
            }
            self.b.switch_to(case_bb);
            for j in 0..out_rank {
                if j == k {
                    self.b.store_local(out_ext_s[j], ncopies, StoreKind::I64);
                    self.b.store_local(view_st_s[j], z, StoreKind::I64);
                } else {
                    let sd = if j < k { j } else { j - 1 };
                    self.b.store_local(out_ext_s[j], s_exts[sd], StoreKind::I64);
                    self.b.store_local(view_st_s[j], s_sts[sd], StoreKind::I64);
                }
            }
            self.b.jmp(go_bb);
            if let Some(nb) = next_bb {
                self.b.switch_to(nb);
            }
        }

        self.b.switch_to(go_bb);
        let one = self.b.imm(1);
        let out_exts: Vec<ValueId> = out_ext_s
            .iter()
            .map(|&s| self.b.load_local(s, LoadKind::I64))
            .collect();
        let view_sts: Vec<ValueId> = view_st_s
            .iter()
            .map(|&s| self.b.load_local(s, LoadKind::I64))
            .collect();

        let dslot = self
            .b
            .alloc_synthetic_struct(desc_size_bytes(out_rank) as i64, 8);
        let ddesc = self.b.local_addr(dslot);
        let dim_pairs: Vec<(ValueId, ValueId)> = out_exts.iter().map(|&ex| (one, ex)).collect();
        let total = self.init_contiguous_desc(ddesc, None, esz_v, &dim_pairs);
        let nb = self.b.binop(BinOp::Mul, total, esz_v);
        let buf = self.emit_alloc_buf(nb, bt);
        self.b.store(ddesc, buf, StoreKind::I64);

        let vslot = self
            .b
            .alloc_synthetic_struct(desc_size_bytes(out_rank) as i64, 8);
        let vdesc = self.b.local_addr(vslot);
        let rk_v = self.b.imm(out_rank as i64);
        self.b.store(vdesc, sbase, StoreKind::I64);
        self.desc_store_i64(vdesc, DESC_OFF_ELEM_SIZE, esz_v);
        self.desc_store_i64(vdesc, DESC_OFF_RANK, rk_v);
        for d in 0..out_rank {
            self.desc_store_i64(vdesc, desc_dim_lower_off(d), one);
            self.desc_store_i64(vdesc, desc_dim_extent_off(d), out_exts[d]);
            self.desc_store_i64(vdesc, desc_dim_stride_off(d), view_sts[d]);
        }

        self.emit_array_zip2(ddesc, vdesc, out_rank, |this, dp, sp| {
            let rv = this.load_rval_from_ptr(sp, bt, Some(esz_v));
            this.store_rval_to_ptr(dp, &rv, bt, Some(esz_v));
        });
        if let Some(ob) = sown {
            self.emit_free_array_temp(sdesc, ob, &se.ty);
        }
        RVal::Array {
            desc_ptr: ddesc,
            owned_buf: Some(buf),
        }
    }

    pub(super) fn eval_reshape(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
        let (Some(Some(se)), Some(Some(she))) = (args.first(), args.get(1)) else {
            return RVal::Scalar(self.b.imm(0));
        };
        let RVal::Array {
            desc_ptr: sdesc,
            owned_buf: sown,
        } = self.eval_expr(se)
        else {
            return RVal::Scalar(self.b.imm(0));
        };
        let RVal::Array {
            desc_ptr: shdesc,
            owned_buf: sh_own,
        } = self.eval_expr(she)
        else {
            if let Some(ob) = sown {
                self.emit_free_array_temp(sdesc, ob, &se.ty);
            }
            return RVal::Scalar(self.b.imm(0));
        };
        let out_rank = res_ty.rank().max(1);
        let bt = res_ty.base;
        let esz_v = self.load_desc_elem_size(sdesc);

        let sh_base = self.b.load(shdesc, LoadKind::I64);
        let sh_st = self.desc_load_i64(shdesc, desc_dim_stride_off(0));
        let (sh_lk, _, _, _, _) = load_store_for_scalar(she.ty.base);
        let mut dims = Vec::with_capacity(out_rank);
        let mut total = self.b.imm(1);
        for d in 0..out_rank {
            let d_off = self.b.binop_imm(BinOp::Mul, sh_st, d as i64);
            let p = self.b.binop(BinOp::Add, sh_base, d_off);
            let raw = self.b.load(p, sh_lk);
            let ex_raw = self.to_i64(raw, she.ty.base);
            let ex = self.clamp_min_i64(ex_raw, 0);
            dims.push(ex);
            total = self.b.binop(BinOp::Mul, total, ex);
        }
        let nb = self.b.binop(BinOp::Mul, total, esz_v);
        let flat_buf = self.emit_calloc(nb);
        let pos_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(pos_s, z, StoreKind::I64);

        self.emit_array_foreach(sdesc, se.ty.rank(), |this, sp| {
            let idx = this.b.load_local(pos_s, LoadKind::I64);
            let ok = this.b.binop(BinOp::Lt, idx, total);
            let cp = this.b.new_block();
            let skip = this.b.new_block();
            this.b.branch_nonzero(ok, cp, skip);
            this.b.switch_to(cp);
            let rv = this.load_rval_from_ptr(sp, bt, Some(esz_v));
            let doff = this.b.binop(BinOp::Mul, idx, esz_v);
            let dp = this.b.binop(BinOp::Add, flat_buf, doff);
            this.store_rval_to_ptr(dp, &rv, bt, Some(esz_v));
            let ni = this.b.binop_imm(BinOp::Add, idx, 1);
            this.b.store_local(pos_s, ni, StoreKind::I64);
            this.b.jmp(skip);
            this.b.switch_to(skip);
        });

        if let Some(Some(pe)) = args.get(2) {
            let p_pres = self.optional_arg_present_val(pe);
            self.emit_if_present(p_pres, |this| {
                if let RVal::Array {
                    desc_ptr: pdesc,
                    owned_buf: pown,
                } = this.eval_expr(pe)
                {
                    let p_esz = this.load_desc_elem_size(pdesc);
                    let p_bt = pe.ty.base;
                    let p_rank = pe.ty.rank();
                    let mut pad_total = this.b.imm(1);
                    for d in 0..p_rank {
                        let pex = this.desc_load_i64(pdesc, desc_dim_extent_off(d));
                        pad_total = this.b.binop(BinOp::Mul, pad_total, pex);
                    }
                    let has_pad = this.b.binop_imm(BinOp::Gt, pad_total, 0);
                    let pad_head = this.b.new_block();
                    let pad_body = this.b.new_block();
                    let pad_done = this.b.new_block();
                    this.b.branch_nonzero(has_pad, pad_head, pad_done);
                    this.b.switch_to(pad_head);
                    let cur_pos = this.b.load_local(pos_s, LoadKind::I64);
                    let need_more = this.b.binop(BinOp::Lt, cur_pos, total);
                    this.b.branch_nonzero(need_more, pad_body, pad_done);
                    this.b.switch_to(pad_body);
                    this.emit_array_foreach(pdesc, p_rank, |t2, pp| {
                        let idx = t2.b.load_local(pos_s, LoadKind::I64);
                        let ok = t2.b.binop(BinOp::Lt, idx, total);
                        let cp = t2.b.new_block();
                        let skip = t2.b.new_block();
                        t2.b.branch_nonzero(ok, cp, skip);
                        t2.b.switch_to(cp);
                        let rv = t2.load_rval_from_ptr(pp, p_bt, Some(p_esz));
                        let rv = t2.coerce_rval_base(rv, p_bt, bt);
                        let doff = t2.b.binop(BinOp::Mul, idx, esz_v);
                        let dp = t2.b.binop(BinOp::Add, flat_buf, doff);
                        t2.store_rval_to_ptr(dp, &rv, bt, Some(esz_v));
                        let ni = t2.b.binop_imm(BinOp::Add, idx, 1);
                        t2.b.store_local(pos_s, ni, StoreKind::I64);
                        t2.b.jmp(skip);
                        t2.b.switch_to(skip);
                    });
                    this.b.jmp(pad_head);
                    this.b.switch_to(pad_done);
                    if let Some(ob) = pown {
                        this.emit_free_array_temp(pdesc, ob, &pe.ty);
                    }
                }
            });
        }

        let one = self.b.imm(1);
        let dim_pairs: Vec<(ValueId, ValueId)> = dims.iter().map(|&ex| (one, ex)).collect();

        let result = if let Some(Some(oe)) = args.get(3) {
            let o_pres = self.optional_arg_present_val(oe);
            let res_desc_s = self.b.alloc_synthetic_local();
            let res_buf_s = self.b.alloc_synthetic_local();
            let dptr_def = self.alloc_contiguous_desc(flat_buf, esz_v, &dim_pairs);
            self.b.store_local(res_desc_s, dptr_def, StoreKind::I64);
            self.b.store_local(res_buf_s, flat_buf, StoreKind::I64);
            self.emit_if_present(o_pres, |this| {
                if let RVal::Array {
                    desc_ptr: odesc,
                    owned_buf: oown,
                } = this.eval_expr(oe)
                {
                    let buf = this.emit_alloc_buf(nb, bt);
                    let ddesc = this.alloc_contiguous_desc(buf, esz_v, &dim_pairs);
                    let out_strides: Vec<ValueId> = (0..out_rank)
                        .map(|d| this.desc_load_i64(ddesc, desc_dim_stride_off(d)))
                        .collect();
                    let dims_slot = this.b.alloc_synthetic_struct((out_rank * 8) as i64, 8);
                    let dims_arr = this.b.local_addr(dims_slot);
                    let sts_slot = this.b.alloc_synthetic_struct((out_rank * 8) as i64, 8);
                    let sts_arr = this.b.local_addr(sts_slot);
                    for d in 0..out_rank {
                        let dp = this.b.binop_imm(BinOp::Add, dims_arr, (d * 8) as i64);
                        this.b.store(dp, dims[d], StoreKind::I64);
                        let sp = this.b.binop_imm(BinOp::Add, sts_arr, (d * 8) as i64);
                        this.b.store(sp, out_strides[d], StoreKind::I64);
                    }

                    let fill_slot = this
                        .b
                        .alloc_synthetic_struct(desc_size_bytes(out_rank) as i64, 8);
                    let fill_desc = this.b.local_addr(fill_slot);
                    let rk_v = this.b.imm(out_rank as i64);
                    this.b.store(fill_desc, buf, StoreKind::I64);
                    this.desc_store_i64(fill_desc, DESC_OFF_ELEM_SIZE, esz_v);
                    this.desc_store_i64(fill_desc, DESC_OFF_RANK, rk_v);

                    let obase = this.b.load(odesc, LoadKind::I64);
                    let ost = this.desc_load_i64(odesc, desc_dim_stride_off(0));
                    let (olk, _, _, _, _) = load_store_for_scalar(oe.ty.base);
                    for p in 0..out_rank {
                        let poff = this.b.binop_imm(BinOp::Mul, ost, p as i64);
                        let op = this.b.binop(BinOp::Add, obase, poff);
                        let oraw = this.b.load(op, olk);
                        let o1 = this.to_i64(oraw, oe.ty.base);
                        let o0_raw = this.b.binop_imm(BinOp::Sub, o1, 1);
                        let o0_lo = this.clamp_min_i64(o0_raw, 0);
                        let o0 = this.clamp_max_i64(o0_lo, (out_rank - 1) as i64);
                        let byte_off = this.b.binop_imm(BinOp::Shl, o0, 3);
                        let f_ext_p = this.b.binop(BinOp::Add, dims_arr, byte_off);
                        let f_st_p = this.b.binop(BinOp::Add, sts_arr, byte_off);
                        let f_ext = this.b.load(f_ext_p, LoadKind::I64);
                        let f_st = this.b.load(f_st_p, LoadKind::I64);
                        this.desc_store_i64(fill_desc, desc_dim_lower_off(p), one);
                        this.desc_store_i64(fill_desc, desc_dim_extent_off(p), f_ext);
                        this.desc_store_i64(fill_desc, desc_dim_stride_off(p), f_st);
                    }
                    if let Some(ob) = oown {
                        this.emit_free(ob);
                    }

                    let fi_s = this.b.alloc_synthetic_local();
                    this.b.store_local(fi_s, z, StoreKind::I64);
                    this.emit_array_foreach(fill_desc, out_rank, |t2, dp| {
                        let fi = t2.b.load_local(fi_s, LoadKind::I64);
                        let soff = t2.b.binop(BinOp::Mul, fi, esz_v);
                        let sp = t2.b.binop(BinOp::Add, flat_buf, soff);
                        let rv = t2.load_rval_from_ptr(sp, bt, Some(esz_v));
                        t2.store_rval_to_ptr(dp, &rv, bt, Some(esz_v));
                        let nfi = t2.b.binop_imm(BinOp::Add, fi, 1);
                        t2.b.store_local(fi_s, nfi, StoreKind::I64);
                    });
                    this.emit_free_flat_derived_buf(flat_buf, total, bt);
                    this.b.store_local(res_desc_s, ddesc, StoreKind::I64);
                    this.b.store_local(res_buf_s, buf, StoreKind::I64);
                }
            });
            RVal::Array {
                desc_ptr: self.b.load_local(res_desc_s, LoadKind::I64),
                owned_buf: Some(self.b.load_local(res_buf_s, LoadKind::I64)),
            }
        } else {
            let dptr = self.alloc_contiguous_desc(flat_buf, esz_v, &dim_pairs);
            RVal::Array {
                desc_ptr: dptr,
                owned_buf: Some(flat_buf),
            }
        };

        if let Some(ob) = sown {
            self.emit_free_array_temp(sdesc, ob, &se.ty);
        }
        if let Some(ob) = sh_own {
            self.emit_free(ob);
        }
        result
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn emit_shift_nd(
        &mut self,
        adesc: ValueId,
        ddesc: ValueId,
        sdesc: Option<ValueId>,
        bdesc: Option<(ValueId, bool)>,
        rank: usize,
        dim_v: ValueId,
        mut on_lane: impl FnMut(
            &mut Self,
            ValueId,
            ValueId,
            ValueId,
            ValueId,
            Option<ValueId>,
            Option<ValueId>,
            ValueId,
        ),
    ) {
        let abase = self.b.load(adesc, LoadKind::I64);
        let dbase = self.b.load(ddesc, LoadKind::I64);
        let sbase = sdesc.map(|sd| self.b.load(sd, LoadKind::I64));
        let bbase = bdesc.map(|(bd, nullable)| {
            if nullable {
                self.load_i64_if_nonnull(bd, 0)
            } else {
                self.b.load(bd, LoadKind::I64)
            }
        });
        if rank <= 1 {
            let n = self.desc_load_i64(adesc, desc_dim_extent_off(0));
            let ast = self.desc_load_i64(adesc, desc_dim_stride_off(0));
            let dst = self.desc_load_i64(ddesc, desc_dim_stride_off(0));
            on_lane(self, dbase, dst, abase, ast, sbase, bbase, n);
            return;
        }
        let out_rank = rank - 1;
        let a_exts: Vec<ValueId> = (0..rank)
            .map(|d| self.desc_load_i64(adesc, desc_dim_extent_off(d)))
            .collect();
        let a_sts: Vec<ValueId> = (0..rank)
            .map(|d| self.desc_load_i64(adesc, desc_dim_stride_off(d)))
            .collect();
        let d_sts: Vec<ValueId> = (0..rank)
            .map(|d| self.desc_load_i64(ddesc, desc_dim_stride_off(d)))
            .collect();
        let s_sts: Option<Vec<ValueId>> = sdesc.map(|sd| {
            (0..out_rank)
                .map(|d| self.desc_load_i64(sd, desc_dim_stride_off(d)))
                .collect()
        });
        let b_sts: Option<Vec<ValueId>> = bdesc.map(|(bd, nullable)| {
            (0..out_rank)
                .map(|d| {
                    if nullable {
                        self.load_i64_if_nonnull(bd, desc_dim_stride_off(d))
                    } else {
                        self.desc_load_i64(bd, desc_dim_stride_off(d))
                    }
                })
                .collect()
        });
        let (lane, rem) = self.split_axes_along_dim(rank, dim_v, &[&a_exts, &a_sts, &d_sts]);
        let (lane_ext, a_lane_st, d_lane_st) = (lane[0], lane[1], lane[2]);
        let (out_exts, a_out_sts, d_out_sts) = (&rem[0], &rem[1], &rem[2]);

        let mut bases = alloc::vec![dbase, abase];
        let mut strides: Vec<&[ValueId]> = alloc::vec![d_out_sts, a_out_sts];
        let s_idx = if let (Some(sb), Some(ss)) = (sbase, &s_sts) {
            bases.push(sb);
            strides.push(ss);
            Some(bases.len() - 1)
        } else {
            None
        };
        let b_idx = if let (Some(bb), Some(bs)) = (bbase, &b_sts) {
            bases.push(bb);
            strides.push(bs);
            Some(bases.len() - 1)
        } else {
            None
        };
        self.emit_nd_strided_loop(out_exts, &bases, &strides, |this, ptrs| {
            on_lane(
                this,
                ptrs[0],
                d_lane_st,
                ptrs[1],
                a_lane_st,
                s_idx.map(|i| ptrs[i]),
                b_idx.map(|i| ptrs[i]),
                lane_ext,
            );
        });
    }

    pub(super) fn eval_cshift(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
        self.eval_shift_common(args, res_ty, false)
    }

    pub(super) fn eval_eoshift(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
        self.eval_shift_common(args, res_ty, true)
    }

    pub(super) fn eval_shift_common(
        &mut self,
        args: &[Option<HirExpr>],
        res_ty: &FType,
        is_eoshift: bool,
    ) -> RVal {
        let (Some(Some(ae)), Some(Some(she))) = (args.first(), args.get(1)) else {
            return RVal::Scalar(self.b.imm(0));
        };
        let RVal::Array {
            desc_ptr: adesc,
            owned_buf: aown,
        } = self.eval_expr(ae)
        else {
            return RVal::Scalar(self.b.imm(0));
        };
        let rank = ae.ty.rank();
        let bt = res_ty.base;
        let esz_v = self.load_desc_elem_size(adesc);
        let (sdesc, sown, sh_scalar) = if she.ty.is_array() {
            match self.eval_expr(she) {
                RVal::Array {
                    desc_ptr,
                    owned_buf,
                } => (Some(desc_ptr), owned_buf, None),
                _ => (None, None, Some(self.b.imm(0))),
            }
        } else {
            (None, None, Some(self.eval_scalar_i64(she)))
        };
        let (sh_lk, _, _, _, _) = load_store_for_scalar(she.ty.base);
        let sh_base = she.ty.base;

        let mut bdesc: Option<(ValueId, bool)> = None;
        let mut bown: Option<(ValueId, bool)> = None;
        let mut b_esz = None;
        let mut b_base = bt;
        let mut bnd_scalar = None;
        let mut bnd_opt_scalar: Option<(ValueId, OptBndScalar)> = None;
        let mut bnd_ty = None;
        if is_eoshift && let Some(Some(be)) = args.get(2) {
            b_base = be.ty.base;
            bnd_ty = Some(be.ty.clone());
            let b_pres = self.optional_arg_present_val(be);
            if be.ty.is_array() {
                if let Some(pres) = b_pres {
                    let bd_s = self.b.alloc_synthetic_local();
                    let bo_s = self.b.alloc_synthetic_local();
                    let be_s = self.b.alloc_synthetic_local();
                    let z = self.b.imm(0);
                    self.b.store_local(bd_s, z, StoreKind::I64);
                    self.b.store_local(bo_s, z, StoreKind::I64);
                    self.b.store_local(be_s, z, StoreKind::I64);
                    self.emit_if_present(Some(pres), |this| {
                        if let RVal::Array {
                            desc_ptr,
                            owned_buf,
                        } = this.eval_expr(be)
                        {
                            let bes = this.load_desc_elem_size(desc_ptr);
                            this.b.store_local(bd_s, desc_ptr, StoreKind::I64);
                            this.b.store_local(be_s, bes, StoreKind::I64);
                            if let Some(ob) = owned_buf {
                                this.b.store_local(bo_s, ob, StoreKind::I64);
                            }
                        }
                    });
                    b_esz = Some(self.b.load_local(be_s, LoadKind::I64));
                    bdesc = Some((self.b.load_local(bd_s, LoadKind::I64), true));
                    bown = Some((self.b.load_local(bo_s, LoadKind::I64), true));
                } else if let RVal::Array {
                    desc_ptr,
                    owned_buf,
                } = self.eval_expr(be)
                {
                    b_esz = Some(self.load_desc_elem_size(desc_ptr));
                    bdesc = Some((desc_ptr, false));
                    bown = owned_buf.map(|ob| (ob, false));
                }
            } else if let Some(pres) = b_pres {
                if bt.is_character() {
                    let bp_s = self.b.alloc_synthetic_local();
                    let bl_s = self.b.alloc_synthetic_local();
                    let z = self.b.imm(0);
                    self.b.store_local(bp_s, z, StoreKind::I64);
                    self.b.store_local(bl_s, z, StoreKind::I64);
                    self.emit_if_present(Some(pres), |this| {
                        if let RVal::Char { ptr, len } = this.eval_expr(be) {
                            this.b.store_local(bp_s, ptr, StoreKind::I64);
                            this.b.store_local(bl_s, len, StoreKind::I64);
                        }
                    });
                    bnd_opt_scalar = Some((
                        pres,
                        OptBndScalar::Char {
                            ptr: self.b.load_local(bp_s, LoadKind::I64),
                            len: self.b.load_local(bl_s, LoadKind::I64),
                        },
                    ));
                } else {
                    let bsz = self.elem_size_bytes(bt).max(16);
                    let bslot = self.b.alloc_synthetic_struct(bsz, 8);
                    let bptr = self.b.local_addr(bslot);
                    self.b.mzero(bptr, bsz, 8);
                    self.emit_if_present(Some(pres), |this| {
                        let rv = this.eval_expr(be);
                        let rv = this.coerce_rval_base(rv, be.ty.base, bt);
                        this.store_rval_to_ptr(bptr, &rv, bt, None);
                        this.emit_cleanup_scalar_rval(&rv);
                    });
                    bnd_opt_scalar = Some((pres, OptBndScalar::Buf(bptr)));
                }
            } else {
                let rv = self.eval_expr(be);
                bnd_scalar = Some(self.coerce_rval_base(rv, be.ty.base, bt));
            }
        }
        let dim_arg_idx = if is_eoshift { 3 } else { 2 };
        let dim_v = args
            .get(dim_arg_idx)
            .and_then(|o| o.as_ref())
            .map(|de| {
                if let Some(pres) = self.optional_arg_present_val(de) {
                    let ds = self.b.alloc_synthetic_local();
                    let one = self.b.imm(1);
                    self.b.store_local(ds, one, StoreKind::I64);
                    self.emit_if_present(Some(pres), |this| {
                        let v = this.eval_scalar_i64(de);
                        this.b.store_local(ds, v, StoreKind::I64);
                    });
                    self.b.load_local(ds, LoadKind::I64)
                } else {
                    self.eval_scalar_i64(de)
                }
            })
            .unwrap_or_else(|| self.b.imm(1));
        let need_zero = is_eoshift || self.m.hir.types.type_has_allocatable(&FType::scalar(bt));
        let (ddesc, dbuf) = self.alloc_temp_array_like_esz(adesc, rank, esz_v, need_zero);
        let b_arr_nullable = bdesc.is_some_and(|(_, n)| n);

        self.emit_shift_nd(
            adesc,
            ddesc,
            sdesc,
            bdesc,
            rank,
            dim_v,
            |this, dbase, dst, abase, ast, sp_opt, bp_opt, n| {
                let sh = if let Some(sp) = sp_opt {
                    let raw = this.b.load(sp, sh_lk);
                    this.to_i64(raw, sh_base)
                } else {
                    sh_scalar.unwrap_or_else(|| this.b.imm(0))
                };
                let i_s = this.b.alloc_synthetic_local();
                let z = this.b.imm(0);
                this.b.store_local(i_s, z, StoreKind::I64);
                let head = this.b.new_block();
                let body = this.b.new_block();
                let done = this.b.new_block();
                this.b.jmp(head);
                this.b.switch_to(head);
                let iv = this.b.load_local(i_s, LoadKind::I64);
                let lt = this.b.binop(BinOp::Lt, iv, n);
                this.b.branch_nonzero(lt, body, done);
                this.b.switch_to(body);
                let doff = this.b.binop(BinOp::Mul, iv, dst);
                let dp = this.b.binop(BinOp::Add, dbase, doff);
                if is_eoshift {
                    let sidx = this.b.binop(BinOp::Add, iv, sh);
                    let ge0 = this.b.binop_imm(BinOp::Ge, sidx, 0);
                    let ltn = this.b.binop(BinOp::Lt, sidx, n);
                    let in_b = this.b.binop(BinOp::And, ge0, ltn);
                    let copy_bb = this.b.new_block();
                    let bnd_bb = this.b.new_block();
                    let next_bb = this.b.new_block();
                    this.b.branch_nonzero(in_b, copy_bb, bnd_bb);
                    this.b.switch_to(copy_bb);
                    let soff = this.b.binop(BinOp::Mul, sidx, ast);
                    let sp = this.b.binop(BinOp::Add, abase, soff);
                    let rv = this.load_rval_from_ptr(sp, bt, Some(esz_v));
                    this.store_rval_to_ptr(dp, &rv, bt, Some(esz_v));
                    this.b.jmp(next_bb);
                    this.b.switch_to(bnd_bb);
                    if let Some(bp) = bp_opt {
                        if b_arr_nullable {
                            let use_b = this.b.new_block();
                            let def_b = this.b.new_block();
                            this.b.branch_nonzero(bp, use_b, def_b);
                            this.b.switch_to(use_b);
                            let bv = this.load_rval_from_ptr(bp, b_base, b_esz);
                            let bv = this.coerce_rval_base(bv, b_base, bt);
                            this.store_rval_to_ptr(dp, &bv, bt, Some(esz_v));
                            this.b.jmp(next_bb);
                            this.b.switch_to(def_b);
                            if bt.is_character() {
                                this.emit_guarded_memset(dp, i64::from(b' '), esz_v);
                            }
                        } else {
                            let bv = this.load_rval_from_ptr(bp, b_base, b_esz);
                            let bv = this.coerce_rval_base(bv, b_base, bt);
                            this.store_rval_to_ptr(dp, &bv, bt, Some(esz_v));
                        }
                    } else if let Some((bpres, ref obnd)) = bnd_opt_scalar {
                        let use_b = this.b.new_block();
                        let def_b = this.b.new_block();
                        this.b.branch_nonzero(bpres, use_b, def_b);
                        this.b.switch_to(use_b);
                        match obnd {
                            OptBndScalar::Char { ptr, len } => {
                                let rv = RVal::Char {
                                    ptr: *ptr,
                                    len: *len,
                                };
                                this.store_rval_to_ptr(dp, &rv, bt, Some(esz_v));
                            }
                            OptBndScalar::Buf(bptr) => {
                                let rv = this.load_rval_from_ptr(*bptr, bt, None);
                                this.store_rval_to_ptr(dp, &rv, bt, Some(esz_v));
                            }
                        }
                        this.b.jmp(next_bb);
                        this.b.switch_to(def_b);
                        if bt.is_character() {
                            this.emit_guarded_memset(dp, i64::from(b' '), esz_v);
                        }
                    } else if let Some(ref bv) = bnd_scalar {
                        this.store_rval_to_ptr(dp, bv, bt, Some(esz_v));
                    } else if bt.is_character() {
                        this.emit_guarded_memset(dp, i64::from(b' '), esz_v);
                    }
                    this.b.jmp(next_bb);
                    this.b.switch_to(next_bb);
                } else {
                    let sh_m = this.b.binop(BinOp::Mod, sh, n);
                    let sum1 = this.b.binop(BinOp::Add, iv, sh_m);
                    let sum2 = this.b.binop(BinOp::Add, sum1, n);
                    let sidx = this.b.binop(BinOp::Mod, sum2, n);
                    let soff = this.b.binop(BinOp::Mul, sidx, ast);
                    let sp = this.b.binop(BinOp::Add, abase, soff);
                    let rv = this.load_rval_from_ptr(sp, bt, Some(esz_v));
                    this.store_rval_to_ptr(dp, &rv, bt, Some(esz_v));
                }
                let ni = this.b.binop_imm(BinOp::Add, iv, 1);
                this.b.store_local(i_s, ni, StoreKind::I64);
                this.b.jmp(head);
                this.b.switch_to(done);
            },
        );
        if let Some((bpres, OptBndScalar::Buf(bptr))) = bnd_opt_scalar
            && let BaseType::Derived(did) = bt
            && self.m.hir.types.type_has_allocatable(&FType::scalar(bt))
        {
            self.emit_if_present(Some(bpres), |this| {
                this.emit_dealloc_derived_components(bptr, did, 0);
            });
        }
        if let Some(ref bs) = bnd_scalar {
            self.emit_cleanup_scalar_rval(bs);
        }
        if let (Some((bd, _)), Some((ob, onull)), Some(ref bty)) = (bdesc, bown, bnd_ty) {
            if onull {
                self.emit_if_present(Some(ob), |this| {
                    this.emit_free_array_temp(bd, ob, bty);
                });
            } else {
                self.emit_free_array_temp(bd, ob, bty);
            }
        }
        if let Some(ob) = sown {
            self.emit_free(ob);
        }
        if let Some(ob) = aown {
            self.emit_free_array_temp(adesc, ob, &ae.ty);
        }
        RVal::Array {
            desc_ptr: ddesc,
            owned_buf: Some(dbuf),
        }
    }

    pub(super) fn eval_transfer(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
        let Some(Some(src_e)) = args.first() else {
            return RVal::Scalar(self.b.imm(0));
        };
        let (src_ptr, src_bytes, src_temp, src_owned_agg) = if src_e.ty.is_array() {
            let RVal::Array {
                desc_ptr: sdesc,
                owned_buf: sown,
            } = self.eval_expr(src_e)
            else {
                return RVal::Scalar(self.b.imm(0));
            };
            let s_esz = self.load_desc_elem_size(sdesc);
            let mut s_total = self.b.imm(1);
            for d in 0..src_e.ty.rank() {
                let ex = self.desc_load_i64(sdesc, desc_dim_extent_off(d));
                s_total = self.b.binop(BinOp::Mul, s_total, ex);
            }
            let s_bytes = self.b.binop(BinOp::Mul, s_total, s_esz);
            if sown.is_none() && !self.needs_copy_in_out(src_e, false) {
                // The array lies in one piece.
                (self.b.load(sdesc, LoadKind::I64), s_bytes, None, None)
            } else {
                let sbuf = self.emit_malloc(s_bytes);
                let off_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(off_s, z, StoreKind::I64);
                self.emit_array_foreach(sdesc, src_e.ty.rank(), |this, sp| {
                    let off = this.b.load_local(off_s, LoadKind::I64);
                    let dp = this.b.binop(BinOp::Add, sbuf, off);
                    this.emit_guarded_memcpy(dp, sp, s_esz);
                    let noff = this.b.binop(BinOp::Add, off, s_esz);
                    this.b.store_local(off_s, noff, StoreKind::I64);
                });
                if let Some(ob) = sown {
                    self.emit_free_array_temp(sdesc, ob, &src_e.ty);
                }
                (sbuf, s_bytes, Some(sbuf), None)
            }
        } else if src_e.ty.base.is_character() {
            let RVal::Char { ptr, len } = self.eval_expr(src_e) else {
                return RVal::Scalar(self.b.imm(0));
            };
            (ptr, self.clamp_min_i64(len, 0), None, None)
        } else {
            let (p, owned_agg) = self.eval_expr_addr_or_spill_owned(src_e);
            let sz = self
                .b
                .imm(self.m.hir.types.base_size_of(src_e.ty.base).max(1) as i64);
            (p, sz, None, owned_agg)
        };

        let dst_esz = if matches!(
            res_ty.base,
            BaseType::Character(CharLen::Dynamic | CharLen::Assumed | CharLen::Deferred)
        ) {
            if let Some(Some(me)) = args.get(1) {
                match self.eval_expr(me) {
                    RVal::Array {
                        desc_ptr,
                        owned_buf,
                    } => {
                        let e = self.eval_descriptor_actual_char_len(me, Some(desc_ptr), None);
                        if let Some(ob) = owned_buf {
                            self.emit_free_array_temp(desc_ptr, ob, &me.ty);
                        }
                        self.clamp_min_i64(e, 0)
                    }
                    RVal::Char { len, .. } => self.clamp_min_i64(len, 0),
                    _ => self.b.imm(1),
                }
            } else {
                self.b.imm(1)
            }
        } else {
            self.b.imm(self.elem_size_bytes(res_ty.base))
        };

        let res = if res_ty.is_array() {
            let calc_def_cnt = |this: &mut Self| -> ValueId {
                let cnt_s = this.b.alloc_synthetic_local();
                let z = this.b.imm(0);
                this.b.store_local(cnt_s, z, StoreKind::I64);
                let has_esz = this.b.binop_imm(BinOp::Gt, dst_esz, 0);
                let calc_bb = this.b.new_block();
                let done_bb = this.b.new_block();
                this.b.branch_nonzero(has_esz, calc_bb, done_bb);
                this.b.switch_to(calc_bb);
                let esz_m1 = this.b.binop_imm(BinOp::Sub, dst_esz, 1);
                let num = this.b.binop(BinOp::Add, src_bytes, esz_m1);
                let q = this.b.binop(BinOp::Div, num, dst_esz);
                this.b.store_local(cnt_s, q, StoreKind::I64);
                this.b.jmp(done_bb);
                this.b.switch_to(done_bb);
                this.b.load_local(cnt_s, LoadKind::I64)
            };
            let out_cnt = if let Some(Some(sz_e)) = args.get(2) {
                if let Some(pres) = self.optional_arg_present_val(sz_e) {
                    let cnt_s = self.b.alloc_synthetic_local();
                    let def_c = calc_def_cnt(self);
                    self.b.store_local(cnt_s, def_c, StoreKind::I64);
                    self.emit_if_present(Some(pres), |this| {
                        let raw = this.eval_scalar_i64(sz_e);
                        let cl = this.clamp_min_i64(raw, 0);
                        this.b.store_local(cnt_s, cl, StoreKind::I64);
                    });
                    self.b.load_local(cnt_s, LoadKind::I64)
                } else {
                    let raw = self.eval_scalar_i64(sz_e);
                    self.clamp_min_i64(raw, 0)
                }
            } else {
                calc_def_cnt(self)
            };
            let dst_bytes = self.b.binop(BinOp::Mul, out_cnt, dst_esz);
            let buf = self.emit_malloc(dst_bytes);
            let copy_sz = self.min_i64(src_bytes, dst_bytes);
            self.emit_guarded_memcpy(buf, src_ptr, copy_sz);
            let rest = self.b.binop(BinOp::Add, buf, copy_sz);
            let rest_sz = self.b.binop(BinOp::Sub, dst_bytes, copy_sz);
            self.emit_guarded_memset(rest, 0, rest_sz);
            self.make_1d_desc_dyn(buf, out_cnt, dst_esz)
        } else if res_ty.base.is_character() {
            let alloc_sz = self.clamp_min_i64(dst_esz, 1);
            let dst_ptr = self
                .b
                .intrinsic(Intrinsic::Alloca as i64, alloc::vec![alloc_sz]);
            self.emit_guarded_memset(dst_ptr, 0, alloc_sz);
            let copy_sz = self.min_i64(src_bytes, dst_esz);
            self.emit_guarded_memcpy(dst_ptr, src_ptr, copy_sz);
            RVal::Char {
                ptr: dst_ptr,
                len: dst_esz,
            }
        } else {
            let dst_sz = self.m.hir.types.base_size_of(res_ty.base).max(8) as i64;
            let slot = self.b.alloc_synthetic_struct(dst_sz, 8);
            let dst_ptr = self.b.local_addr(slot);
            self.b.mzero(dst_ptr, dst_sz, 8);
            let copy_sz = self.min_i64(src_bytes, dst_esz);
            self.emit_guarded_memcpy(dst_ptr, src_ptr, copy_sz);
            self.load_rval_from_ptr(dst_ptr, res_ty.base, None)
        };
        if let Some(sb) = src_temp {
            self.emit_free(sb);
        }
        if let Some((ptr, did)) = src_owned_agg
            && self.m.hir.types.derived_has_allocatable(did)
        {
            self.emit_dealloc_derived_components(ptr, did, 0);
        }
        res
    }
}
