//! SSA lowering of Fortran 77/90 intrinsic functions (elemental math, bit ops,
//! character ops, inquiry intrinsics, and array transformational intrinsics).

mod inquiry;
mod scalar;
mod transform;

use crate::badc_backend::debug_info::VOID_PTR;
use alloc::vec::Vec;

use crate::badc_codegen::ir::{BinOp, FpCastKind, FpMask, LoadKind, StoreKind, ValueId};
use crate::badc_codegen::types::Ty;

use crate::fortran::hir::*;
use crate::fortran::types::*;

use super::expr::RVal;
use super::stmt::FuncIrGen;

pub(crate) fn is_intrinsic_optional_pos(kind: IntrinsicFnKind, idx: usize) -> bool {
    use IntrinsicFnKind::*;
    match kind {
        Index | Scan | Verify | Ishftc => idx == 2,
        Cmplx => idx == 1,
        Max | Min => idx >= 2,
        _ => false,
    }
}

impl<'a, 'm> FuncIrGen<'a, 'm> {
    pub(crate) fn eval_intrinsic_fn(
        &mut self,
        kind: IntrinsicFnKind,
        args: &[Option<HirExpr>],
        res_ty: &FType,
    ) -> RVal {
        use IntrinsicFnKind::*;

        // 1. Inquiry intrinsics that inspect metadata rather than element values.
        match kind {
            Allocated => return self.eval_allocated_or_associated(args, false),
            Associated => return self.eval_allocated_or_associated(args, true),
            Present => return self.eval_present(args),
            Size => return self.eval_size(args, res_ty),
            Shape => return self.eval_shape(args, res_ty),
            Lbound => return self.eval_bound(args, false, res_ty),
            Ubound => return self.eval_bound(args, true, res_ty),
            Rank => return self.eval_rank(args, res_ty),
            StorageSize => return self.eval_storage_size(args, res_ty),
            Len => return self.eval_len(args, res_ty),
            CommandArgumentCount => {
                let (argc_g, _) = self.m.ensure_argc_argv_globals();
                let p = self.m.emit_runtime_global(&mut self.b, argc_g);
                let argc = self.b.load(p, LoadKind::I64);
                let cnt = self.b.binop_imm(BinOp::Sub, argc, 1);
                return RVal::Scalar(self.clamp_min_i64(cnt, 0));
            }
            Etime => {
                let ticks = self.emit_clock_ticks();
                let tf = self.b.fp_cast(FpCastKind::IntToFp, ticks);
                let cps = if self.m.target.is_windows() {
                    1000.0f64
                } else {
                    1_000_000.0f64
                };
                let cps_i = self.b.imm(cps.to_bits() as i64);
                let cps_f = self.b.fp_cast(FpCastKind::BitsFp, cps_i);
                let secs64 = self.b.binop(BinOp::Fdiv, tf, cps_f);
                let secs32 = self.b.fp_cast(FpCastKind::F64ToF32, secs64);
                let z32 = self.f32_const(0.0);
                if let Some(Some(tarr)) = args.first()
                    && let RVal::Array {
                        desc_ptr,
                        owned_buf,
                    } = self.eval_expr(tarr)
                {
                    let base_p = self.b.load(desc_ptr, LoadKind::I64);
                    let ext_p = self
                        .b
                        .binop_imm(BinOp::Add, desc_ptr, desc_dim_extent_off(0));
                    let ext = self.b.load(ext_p, LoadKind::I64);
                    let stride_p = self
                        .b
                        .binop_imm(BinOp::Add, desc_ptr, desc_dim_stride_off(0));
                    let stride = self.b.load(stride_p, LoadKind::I64);
                    let has1 = self.b.binop_imm(BinOp::Ge, ext, 1);
                    let w1_bb = self.b.new_block();
                    let w2_chk = self.b.new_block();
                    let w2_bb = self.b.new_block();
                    let done_bb = self.b.new_block();
                    self.b.branch_nonzero(has1, w1_bb, done_bb);
                    self.b.switch_to(w1_bb);
                    self.b.store(base_p, secs32, StoreKind::F32);
                    self.b.jmp(w2_chk);
                    self.b.switch_to(w2_chk);
                    let has2 = self.b.binop_imm(BinOp::Ge, ext, 2);
                    self.b.branch_nonzero(has2, w2_bb, done_bb);
                    self.b.switch_to(w2_bb);
                    let p1 = self.b.binop(BinOp::Add, base_p, stride);
                    self.b.store(p1, z32, StoreKind::F32);
                    self.b.jmp(done_bb);
                    self.b.switch_to(done_bb);
                    if let Some(ob) = owned_buf {
                        self.emit_free_array_temp(desc_ptr, ob, &tarr.ty);
                    }
                }
                return RVal::Scalar(secs32);
            }
            CLoc => {
                if let Some(Some(e)) = args.first() {
                    return RVal::Scalar(self.eval_expr_addr_or_spill(e));
                }
                return RVal::Scalar(self.b.imm(0));
            }
            CAssociated => {
                let p1 = args
                    .first()
                    .and_then(|o| o.as_ref())
                    .map(|e| self.eval_scalar_i64(e))
                    .unwrap_or_else(|| self.b.imm(0));
                let nz = self.b.binop_imm(BinOp::Ne, p1, 0);
                if let Some(Some(e2)) = args.get(1) {
                    if let Some(p2_pres) = self.optional_arg_present_val(e2) {
                        let res_s = self.b.alloc_synthetic_local();
                        self.b.store_local(res_s, nz, StoreKind::I64);
                        self.emit_if_present(Some(p2_pres), |this| {
                            let p2 = this.eval_scalar_i64(e2);
                            let eq = this.b.binop(BinOp::Eq, p1, p2);
                            let ok = this.b.binop(BinOp::And, nz, eq);
                            this.b.store_local(res_s, ok, StoreKind::I64);
                        });
                        return RVal::Scalar(self.b.load_local(res_s, LoadKind::I64));
                    }
                    let p2 = self.eval_scalar_i64(e2);
                    let eq = self.b.binop(BinOp::Eq, p1, p2);
                    return RVal::Scalar(self.b.binop(BinOp::And, nz, eq));
                }
                return RVal::Scalar(nz);
            }
            Null => return RVal::Scalar(self.b.imm(0)),
            _ => {}
        }

        // 2. Transformational array intrinsics.
        match kind {
            Sum | Product | Maxval | Minval => {
                return self.eval_array_reduction(kind, args, res_ty);
            }
            Maxloc | Minloc => return self.eval_array_extloc(kind == Maxloc, args, res_ty),
            All | Any | Count => return self.eval_logical_reduction(kind, args, res_ty),
            DotProduct => return self.eval_dot_product(args, res_ty),
            Matmul => return self.eval_matmul(args, res_ty),
            Transpose => return self.eval_transpose(args, res_ty),
            Pack => return self.eval_pack(args, res_ty),
            Unpack => return self.eval_unpack(args, res_ty),
            Spread => return self.eval_spread(args, res_ty),
            Reshape => return self.eval_reshape(args, res_ty),
            Cshift => return self.eval_cshift(args, res_ty),
            Eoshift => return self.eval_eoshift(args, res_ty),
            Transfer => return self.eval_transfer(args, res_ty),
            _ => {}
        }

        // 3. An elemental intrinsic with an array result applies elementwise.
        if res_ty.is_array() {
            return self.eval_elemental_intrinsic(kind, args, res_ty, None);
        }

        // 4. Scalar intrinsics.
        let arg0_bt = args.first().and_then(Option::as_ref).map(|e| e.ty.base);
        let mut vals: Vec<Option<(RVal, BaseType)>> = Vec::with_capacity(args.len());
        let mut opt_pres: Vec<Option<ValueId>> = Vec::with_capacity(args.len());
        for (idx, opt) in args.iter().enumerate() {
            match opt {
                None => {
                    vals.push(None);
                    opt_pres.push(None);
                }
                Some(e) => {
                    let (rv, bt, pres) = self.eval_scalar_intrinsic_arg(kind, idx, e, arg0_bt);
                    vals.push(Some((rv, bt)));
                    opt_pres.push(pres);
                }
            }
        }
        self.apply_scalar_intrinsic_opt(kind, &vals, &opt_pres, res_ty.base)
    }

    pub(super) fn eval_optional_intrinsic_val(
        &mut self,
        kind: IntrinsicFnKind,
        pres: ValueId,
        bt: BaseType,
        arg0_bt: Option<BaseType>,
        eval_rval: impl FnOnce(&mut Self) -> RVal,
    ) -> (RVal, BaseType, Option<ValueId>) {
        use IntrinsicFnKind::*;
        match kind {
            Index | Scan | Verify => {
                let s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(s, z, StoreKind::I64);
                self.emit_if_present(Some(pres), |this| {
                    if let RVal::Scalar(v) = eval_rval(this) {
                        let b = this.b.binop_imm(BinOp::Ne, v, 0);
                        this.b.store_local(s, b, StoreKind::I64);
                    }
                });
                (
                    RVal::Scalar(self.b.load_local(s, LoadKind::I64)),
                    BaseType::LOGICAL4,
                    None,
                )
            }
            Ishftc => {
                let s = self.b.alloc_synthetic_local();
                let def_w = self.b.imm(arg0_bt.map_or(32, |b| b.kind_value() * 8));
                self.b.store_local(s, def_w, StoreKind::I64);
                self.emit_if_present(Some(pres), |this| {
                    if let RVal::Scalar(v) = eval_rval(this) {
                        let iv = this.to_i64(v, bt);
                        this.b.store_local(s, iv, StoreKind::I64);
                    }
                });
                (
                    RVal::Scalar(self.b.load_local(s, LoadKind::I64)),
                    BaseType::INT8,
                    None,
                )
            }
            Cmplx => {
                let s = self.b.alloc_synthetic_local();
                let z = self.f64_const(0.0);
                self.b.store_local(s, z, StoreKind::F64);
                self.emit_if_present(Some(pres), |this| {
                    if let RVal::Scalar(v) = eval_rval(this) {
                        let f = this.to_f64(v, bt);
                        this.b.store_local(s, f, StoreKind::F64);
                    }
                });
                (
                    RVal::Scalar(self.b.load_local(s, LoadKind::F64)),
                    BaseType::REAL8,
                    None,
                )
            }
            Max | Min => {
                if bt.is_character() {
                    let p_s = self.b.alloc_synthetic_local();
                    let l_s = self.b.alloc_synthetic_local();
                    let z = self.b.imm(0);
                    self.b.store_local(p_s, z, StoreKind::I64);
                    self.b.store_local(l_s, z, StoreKind::I64);
                    self.emit_if_present(Some(pres), |this| {
                        if let RVal::Char { ptr, len } = eval_rval(this) {
                            this.b.store_local(p_s, ptr, StoreKind::I64);
                            this.b.store_local(l_s, len, StoreKind::I64);
                        }
                    });
                    (
                        RVal::Char {
                            ptr: self.b.load_local(p_s, LoadKind::I64),
                            len: self.b.load_local(l_s, LoadKind::I64),
                        },
                        bt,
                        Some(pres),
                    )
                } else if bt.is_real() {
                    let v_s = self.b.alloc_synthetic_local();
                    let z = self.f64_const(0.0);
                    self.b.store_local(v_s, z, StoreKind::F64);
                    self.emit_if_present(Some(pres), |this| {
                        if let RVal::Scalar(v) = eval_rval(this) {
                            let f = this.to_f64(v, bt);
                            this.b.store_local(v_s, f, StoreKind::F64);
                        }
                    });
                    (
                        RVal::Scalar(self.b.load_local(v_s, LoadKind::F64)),
                        BaseType::REAL8,
                        Some(pres),
                    )
                } else {
                    let v_s = self.b.alloc_synthetic_local();
                    let z = self.b.imm(0);
                    self.b.store_local(v_s, z, StoreKind::I64);
                    self.emit_if_present(Some(pres), |this| {
                        if let RVal::Scalar(v) = eval_rval(this) {
                            let iv = this.to_i64(v, bt);
                            this.b.store_local(v_s, iv, StoreKind::I64);
                        }
                    });
                    (
                        RVal::Scalar(self.b.load_local(v_s, LoadKind::I64)),
                        BaseType::INT8,
                        Some(pres),
                    )
                }
            }
            _ => (eval_rval(self), bt, None),
        }
    }

    pub(super) fn eval_scalar_intrinsic_arg(
        &mut self,
        kind: IntrinsicFnKind,
        idx: usize,
        e: &HirExpr,
        arg0_bt: Option<BaseType>,
    ) -> (RVal, BaseType, Option<ValueId>) {
        let Some(pres) = is_intrinsic_optional_pos(kind, idx)
            .then(|| self.optional_arg_present_val(e))
            .flatten()
        else {
            return (self.eval_expr(e), e.ty.base, None);
        };
        self.eval_optional_intrinsic_val(kind, pres, e.ty.base, arg0_bt, |this| this.eval_expr(e))
    }

    pub(crate) fn eval_elemental_intrinsic(
        &mut self,
        kind: IntrinsicFnKind,
        args: &[Option<HirExpr>],
        res_ty: &FType,
        mask: Option<(ValueId, LoadKind)>,
    ) -> RVal {
        type ElemArgEval = (RVal, BaseType, bool, Option<ValueId>);
        let arg0_bt = args.first().and_then(Option::as_ref).map(|e| e.ty.base);
        let mut evald: Vec<Option<ElemArgEval>> = Vec::with_capacity(args.len());
        let mut shape_desc = None;
        let mut opt_shape_desc_slot: Option<i64> = None;
        let mut to_free_arrays: Vec<(ValueId, ValueId, FType, bool)> = Vec::new();
        for (idx, opt) in args.iter().enumerate() {
            match opt {
                None => evald.push(None),
                Some(e) if !e.ty.is_array() => {
                    let (rv, bt, pres) = self.eval_scalar_intrinsic_arg(kind, idx, e, arg0_bt);
                    evald.push(Some((rv, bt, false, pres)));
                }
                Some(e) => {
                    let opt_p = is_intrinsic_optional_pos(kind, idx)
                        .then(|| self.optional_arg_present_val(e))
                        .flatten();
                    if let Some(pres) = opt_p {
                        let desc_s = self.b.alloc_synthetic_local();
                        let own_s = self.b.alloc_synthetic_local();
                        let z = self.b.imm(0);
                        self.b.store_local(desc_s, z, StoreKind::I64);
                        self.b.store_local(own_s, z, StoreKind::I64);
                        self.emit_if_present(Some(pres), |this| {
                            let rv = if mask.is_some() {
                                this.eval_where_expr(e, mask)
                            } else {
                                this.eval_expr(e)
                            };
                            if let RVal::Array {
                                desc_ptr,
                                owned_buf,
                            } = rv
                            {
                                this.b.store_local(desc_s, desc_ptr, StoreKind::I64);
                                if let Some(ob) = owned_buf {
                                    this.b.store_local(own_s, ob, StoreKind::I64);
                                }
                            }
                        });
                        let dp = self.b.load_local(desc_s, LoadKind::I64);
                        let ob = self.b.load_local(own_s, LoadKind::I64);
                        if shape_desc.is_none() {
                            self.record_opt_shape_desc(&mut opt_shape_desc_slot, dp);
                        }
                        to_free_arrays.push((dp, ob, e.ty.clone(), true));
                        evald.push(Some((
                            RVal::Array {
                                desc_ptr: dp,
                                owned_buf: None,
                            },
                            e.ty.base,
                            true,
                            Some(pres),
                        )));
                    } else {
                        let rv = if mask.is_some() {
                            self.eval_where_expr(e, mask)
                        } else {
                            self.eval_expr(e)
                        };
                        if let RVal::Array {
                            desc_ptr,
                            owned_buf,
                        } = &rv
                        {
                            if shape_desc.is_none() {
                                shape_desc = Some(*desc_ptr);
                            }
                            if let Some(ob) = *owned_buf {
                                to_free_arrays.push((*desc_ptr, ob, e.ty.clone(), false));
                            }
                        }
                        evald.push(Some((rv, e.ty.base, true, None)));
                    }
                }
            }
        }
        if shape_desc.is_none() && opt_shape_desc_slot.is_none() && mask.is_none() {
            let flat: Vec<Option<(RVal, BaseType)>> = evald
                .iter()
                .map(|o| o.as_ref().map(|(rv, bt, _, _)| (rv.clone(), *bt)))
                .collect();
            let flat_pres: Vec<Option<ValueId>> =
                evald.iter().map(|o| o.as_ref().and_then(|t| t.3)).collect();
            return self.apply_scalar_intrinsic_opt(kind, &flat, &flat_pres, res_ty.base);
        }
        let rank = res_ty.rank();
        let sdesc = self.resolve_opt_shape_desc(
            shape_desc,
            opt_shape_desc_slot,
            mask.map(|(md, _)| md),
            rank.max(1),
        );
        let rbase = res_ty.base;
        let out_esz = if matches!(kind, IntrinsicFnKind::Max | IntrinsicFnKind::Min)
            && rbase.is_character()
        {
            let mut max_l: Option<ValueId> = None;
            for (rv, bt, _, opt_p) in evald.iter().flatten() {
                if !bt.is_character() {
                    continue;
                }
                let l = match (rv, opt_p) {
                    (RVal::Array { desc_ptr, .. }, Some(_)) => {
                        self.load_i64_if_nonnull(*desc_ptr, DESC_OFF_ELEM_SIZE)
                    }
                    (RVal::Array { desc_ptr, .. }, None) => self.load_desc_elem_size(*desc_ptr),
                    (RVal::Char { len, .. }, Some(p)) => {
                        let nz = self.b.binop_imm(BinOp::Ne, *p, 0);
                        let cl = self.clamp_min_i64(*len, 0);
                        self.b.binop(BinOp::Mul, cl, nz)
                    }
                    (RVal::Char { len, .. }, None) => self.clamp_min_i64(*len, 0),
                    _ => continue,
                };
                max_l = Some(match max_l {
                    None => l,
                    Some(prev) => self.max_i64(prev, l),
                });
            }
            max_l.unwrap_or_else(|| self.load_desc_elem_size(sdesc))
        } else if matches!(
            rbase,
            BaseType::Character(CharLen::Dynamic | CharLen::Assumed | CharLen::Deferred)
        ) {
            evald
                .iter()
                .flatten()
                .find_map(|(rv, bt, _, opt_p)| {
                    if !bt.is_character() || opt_p.is_some() {
                        return None;
                    }
                    match rv {
                        RVal::Array { desc_ptr, .. } => Some(self.load_desc_elem_size(*desc_ptr)),
                        RVal::Char { len, .. } => Some(self.clamp_min_i64(*len, 0)),
                        _ => None,
                    }
                })
                .unwrap_or_else(|| self.load_desc_elem_size(sdesc))
        } else {
            self.b.imm(self.elem_size_bytes(rbase))
        };
        let need_zero =
            mask.is_some() || self.m.hir.types.type_has_allocatable(&FType::scalar(rbase));
        let (ddesc, dbuf) = self.alloc_temp_array_like_esz(sdesc, rank, out_esz, need_zero);

        // Collect extents, output strides, optional mask strides, and per-arg array cursors.
        let base_out = self.b.load(ddesc, LoadKind::I64);
        let mut extents = Vec::with_capacity(rank);
        let mut out_strides = Vec::with_capacity(rank);
        for d in 0..rank {
            extents.push(self.desc_load_i64(ddesc, desc_dim_extent_off(d)));
            out_strides.push(self.desc_load_i64(ddesc, desc_dim_stride_off(d)));
        }
        let mut mask_strides: Vec<ValueId> = Vec::new();
        let mask_base = mask.map(|(mdesc, _)| {
            for d in 0..rank {
                mask_strides.push(self.desc_load_i64(mdesc, desc_dim_stride_off(d)));
            }
            self.b.load(mdesc, LoadKind::I64)
        });
        let mut arg_strides: Vec<Option<(ValueId, Vec<ValueId>, ValueId)>> = Vec::new();
        for opt in &evald {
            match opt {
                Some((RVal::Array { desc_ptr, .. }, _, true, opt_p)) => {
                    let bp = if opt_p.is_some() {
                        self.load_i64_if_nonnull(*desc_ptr, 0)
                    } else {
                        self.b.load(*desc_ptr, LoadKind::I64)
                    };
                    let esz = if opt_p.is_some() {
                        self.load_i64_if_nonnull(*desc_ptr, DESC_OFF_ELEM_SIZE)
                    } else {
                        self.load_desc_elem_size(*desc_ptr)
                    };
                    let mut sts = Vec::with_capacity(rank);
                    for d in 0..rank {
                        let st = if opt_p.is_some() {
                            self.load_i64_if_nonnull(*desc_ptr, desc_dim_stride_off(d))
                        } else {
                            self.desc_load_i64(*desc_ptr, desc_dim_stride_off(d))
                        };
                        sts.push(st);
                    }
                    arg_strides.push(Some((bp, sts, esz)));
                }
                _ => arg_strides.push(None),
            }
        }
        let mut loop_bases: Vec<ValueId> = alloc::vec![base_out];
        let mut loop_strides: Vec<&[ValueId]> = alloc::vec![out_strides.as_slice()];
        let mask_stream = mask.zip(mask_base).map(|((_, mlk), mb)| {
            let midx = loop_bases.len();
            loop_bases.push(mb);
            loop_strides.push(mask_strides.as_slice());
            (midx, mlk)
        });
        let mut arg_streams: Vec<Option<(usize, ValueId)>> = Vec::with_capacity(arg_strides.len());
        for st_opt in &arg_strides {
            if let Some((bp, sts, esz)) = st_opt {
                let sidx = loop_bases.len();
                loop_bases.push(*bp);
                loop_strides.push(sts.as_slice());
                arg_streams.push(Some((sidx, *esz)));
            } else {
                arg_streams.push(None);
            }
        }
        self.emit_nd_strided_loop(&extents, &loop_bases, &loop_strides, |this, ptrs| {
            let skip_bb = mask_stream.map(|(midx, mlk)| {
                let mv = this.b.load(ptrs[midx], mlk);
                let do_bb = this.b.new_block();
                let skip = this.b.new_block();
                this.b.branch_nonzero(mv, do_bb, skip);
                this.b.switch_to(do_bb);
                skip
            });
            let sp = this.save_alloca_stack();
            let mut elem_vals: Vec<Option<(RVal, BaseType)>> = Vec::with_capacity(evald.len());
            let mut elem_pres: Vec<Option<ValueId>> = Vec::with_capacity(evald.len());
            for (idx, opt) in evald.iter().enumerate() {
                match opt {
                    None => {
                        elem_vals.push(None);
                        elem_pres.push(None);
                    }
                    Some((_, bt, true, Some(pres))) => {
                        let (sidx, esz) = arg_streams[idx].expect("array arg stream");
                        let (rv, rbt, out_p) =
                            this.eval_optional_intrinsic_val(kind, *pres, *bt, arg0_bt, |t2| {
                                t2.load_rval_from_ptr(ptrs[sidx], *bt, Some(esz))
                            });
                        elem_vals.push(Some((rv, rbt)));
                        elem_pres.push(out_p);
                    }
                    Some((_, bt, true, None)) => {
                        let (sidx, esz) = arg_streams[idx].expect("array arg stream");
                        let rv = this.load_rval_from_ptr(ptrs[sidx], *bt, Some(esz));
                        elem_vals.push(Some((rv, *bt)));
                        elem_pres.push(None);
                    }
                    Some((rv, bt, false, pres)) => {
                        let borrowed = match rv {
                            RVal::Aggregate {
                                ptr, derived_id, ..
                            } => RVal::Aggregate {
                                ptr: *ptr,
                                derived_id: *derived_id,
                                owned: false,
                            },
                            _ => rv.clone(),
                        };
                        elem_vals.push(Some((borrowed, *bt)));
                        elem_pres.push(*pres);
                    }
                }
            }
            let res = this.apply_scalar_intrinsic_opt(kind, &elem_vals, &elem_pres, rbase);
            this.store_rval_to_ptr(ptrs[0], &res, rbase, Some(out_esz));
            this.emit_cleanup_scalar_rval(&res);
            this.restore_alloca_stack(sp);
            if let Some(skip) = skip_bb {
                this.b.jmp(skip);
                this.b.switch_to(skip);
            }
        });

        for (rv, _, is_arr, _) in evald.iter().flatten() {
            if !*is_arr {
                self.emit_cleanup_scalar_rval(rv);
            }
        }
        for (dp, ob, ty, nullable) in to_free_arrays {
            if nullable {
                self.emit_if_present(Some(ob), |this| {
                    this.emit_free_array_temp(dp, ob, &ty);
                });
            } else {
                self.emit_free_array_temp(dp, ob, &ty);
            }
        }
        RVal::Array {
            desc_ptr: ddesc,
            owned_buf: Some(dbuf),
        }
    }

    pub(crate) fn apply_scalar_intrinsic(
        &mut self,
        kind: IntrinsicFnKind,
        vals: &[Option<(RVal, BaseType)>],
        res_base: BaseType,
    ) -> RVal {
        self.apply_scalar_intrinsic_opt(kind, vals, &[], res_base)
    }

    pub(super) fn emit_is_finite_f64(&mut self, f: ValueId) -> ValueId {
        let diff = self.b.binop(BinOp::Fsub, f, f);
        let zero = self.f64_const(0.0);
        self.b.binop(BinOp::Feq, diff, zero)
    }

    pub(super) fn emit_frexp_f64(&mut self, f: ValueId) -> (ValueId, ValueId) {
        let exp_s = self.b.alloc_synthetic_struct(4, 4);
        let exp_p = self.b.local_addr(exp_s);
        let z32 = self.b.imm(0);
        self.b.store(exp_p, z32, StoreKind::I32);
        let frexp_b = self.m.ensure_libc_fn(
            "frexp",
            &[Ty::Double as i64, VOID_PTR],
            Ty::Double as i64,
            false,
        );
        let mut fpm = FpMask::EMPTY;
        fpm.set(0);
        let frac = self.b.call_c(frexp_b, alloc::vec![f, exp_p], fpm, true);
        let exp = self.b.load(exp_p, LoadKind::I32);
        (frac, exp)
    }

    pub(super) fn emit_ldexp_f64(&mut self, f: ValueId, e: ValueId) -> ValueId {
        let e = self.clamp_min_i64(e, -10000);
        let e = self.clamp_max_i64(e, 10000);
        let ldexp_b = self.m.ensure_libc_fn(
            "ldexp",
            &[Ty::Double as i64, Ty::Int as i64],
            Ty::Double as i64,
            false,
        );
        let mut fpm = FpMask::EMPTY;
        fpm.set(0);
        self.b.call_c(ldexp_b, alloc::vec![f, e], fpm, true)
    }

    pub(super) fn call_libm_unary(
        &mut self,
        cname: &str,
        val: ValueId,
        from: BaseType,
        res_base: BaseType,
    ) -> RVal {
        let f = self.to_f64(val, from);
        let b_idx = self
            .m
            .ensure_libc_fn(cname, &[Ty::Double as i64], Ty::Double as i64, false);
        let mut fpm = FpMask::EMPTY;
        fpm.set(0);
        let r = self.b.call_c(b_idx, alloc::vec![f], fpm, true);
        self.coerce_rval_base(RVal::Scalar(r), BaseType::REAL8, res_base)
    }

    // ---- Inquiry Intrinsics ----
}
