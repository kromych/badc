//! SSA lowering of Fortran 77/90 intrinsic functions (elemental math, bit ops,
//! character ops, inquiry intrinsics, and array transformational intrinsics).

mod inquiry;
mod transform;

use alloc::vec::Vec;

use crate::c5::codegen::CallConv;
use crate::c5::ir::{
    ArgWidths, BinOp, BitCountOp, FpCastKind, FpMask, LoadKind, StoreKind, ValueId,
};
use crate::c5::op::Intrinsic;
use crate::c5::token::Ty;

use crate::fortran::hir::*;
use crate::fortran::types::*;

use super::expr::RVal;
use super::runtime::{
    ensure_adjust, ensure_cexp8, ensure_clog8, ensure_csincos8, ensure_csqrt8, ensure_index,
    ensure_len_trim, ensure_scan_verify, ensure_str_cmp, ensure_str_copy,
};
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

        // 3. Elemental array lifting: if the result is an array, apply the scalar intrinsic element-wise!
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

    pub(super) fn apply_scalar_intrinsic_opt(
        &mut self,
        kind: IntrinsicFnKind,
        vals: &[Option<(RVal, BaseType)>],
        opt_pres: &[Option<ValueId>],
        res_base: BaseType,
    ) -> RVal {
        use IntrinsicFnKind::*;

        let arg0 = vals.first().and_then(|o| o.as_ref());
        let arg1 = vals.get(1).and_then(|o| o.as_ref());
        let arg2 = vals.get(2).and_then(|o| o.as_ref());

        match kind {
            Int | Real | Dble | Logical => {
                let Some((rv, bt)) = arg0 else {
                    return RVal::Scalar(self.b.imm(0));
                };
                self.coerce_rval_base(rv.clone(), *bt, res_base)
            }
            Nint => {
                let Some((RVal::Scalar(v), bt)) = arg0 else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let f = self.to_f64(*v, *bt);
                let round_b =
                    self.m
                        .ensure_libc_fn("round", &[Ty::Double as i64], Ty::Double as i64, false);
                let mut fpm = FpMask::EMPTY;
                fpm.set(0);
                let r = self.b.call_ext(round_b, alloc::vec![f], fpm, true);
                let i = self.b.fp_cast(FpCastKind::FpToInt, r);
                self.coerce_rval_base(RVal::Scalar(i), BaseType::INT8, res_base)
            }
            Floor | Ceiling => {
                let Some((RVal::Scalar(v), bt)) = arg0 else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let f = self.to_f64(*v, *bt);
                let intr = if kind == Floor {
                    Intrinsic::Floor
                } else {
                    Intrinsic::Ceil
                };
                let r = self.b.intrinsic(intr as i64, alloc::vec![f]);
                let i = self.b.fp_cast(FpCastKind::FpToInt, r);
                self.coerce_rval_base(RVal::Scalar(i), BaseType::INT8, res_base)
            }
            Aint | Anint => {
                let Some((RVal::Scalar(v), bt)) = arg0 else {
                    return RVal::Scalar(self.f64_const(0.0));
                };
                let f = self.to_f64(*v, *bt);
                let r = if kind == Aint {
                    self.b.intrinsic(Intrinsic::Trunc as i64, alloc::vec![f])
                } else {
                    let round_b = self.m.ensure_libc_fn(
                        "round",
                        &[Ty::Double as i64],
                        Ty::Double as i64,
                        false,
                    );
                    let mut fpm = FpMask::EMPTY;
                    fpm.set(0);
                    self.b.call_ext(round_b, alloc::vec![f], fpm, true)
                };
                self.coerce_rval_base(RVal::Scalar(r), BaseType::REAL8, res_base)
            }
            Cmplx => {
                let k = match res_base {
                    BaseType::Complex(k) => k,
                    _ => 4,
                };
                let (re8, im8) = match arg0 {
                    Some((RVal::Complex { re, im, kind: ck }, _)) => (
                        self.to_f64(*re, BaseType::Real(*ck)),
                        self.to_f64(*im, BaseType::Real(*ck)),
                    ),
                    Some((RVal::Scalar(v), bt)) => {
                        let r = self.to_f64(*v, *bt);
                        let i = match arg1 {
                            Some((RVal::Scalar(v2), bt2)) => self.to_f64(*v2, *bt2),
                            _ => self.f64_const(0.0),
                        };
                        (r, i)
                    }
                    _ => (self.f64_const(0.0), self.f64_const(0.0)),
                };
                if k <= 4 {
                    RVal::Complex {
                        re: self.b.fp_narrow_to_f32(re8),
                        im: self.b.fp_narrow_to_f32(im8),
                        kind: 4,
                    }
                } else {
                    RVal::Complex {
                        re: re8,
                        im: im8,
                        kind: 8,
                    }
                }
            }
            Aimag => {
                let Some((RVal::Complex { im, kind: ck, .. }, _)) = arg0 else {
                    return RVal::Scalar(self.f64_const(0.0));
                };
                self.coerce_rval_base(RVal::Scalar(*im), BaseType::Real(*ck), res_base)
            }
            Conjg => {
                let Some((RVal::Complex { re, im, kind: ck }, _)) = arg0 else {
                    return RVal::Complex {
                        re: self.f64_const(0.0),
                        im: self.f64_const(0.0),
                        kind: 8,
                    };
                };
                let nim = self.b.fneg(*im);
                let nim = if *ck <= 4 { self.b.mark_f32(nim) } else { nim };
                let c = RVal::Complex {
                    re: *re,
                    im: nim,
                    kind: *ck,
                };
                self.coerce_rval_base(c, BaseType::Complex(*ck), res_base)
            }
            Ichar => {
                let Some((RVal::Char { ptr, .. }, _)) = arg0 else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let ch = self.b.load(*ptr, LoadKind::U8);
                self.coerce_rval_base(RVal::Scalar(ch), BaseType::INT8, res_base)
            }
            Char => {
                let Some((RVal::Scalar(v), bt)) = arg0 else {
                    return RVal::Char {
                        ptr: self.b.imm(0),
                        len: self.b.imm(0),
                    };
                };
                let i = self.to_i64(*v, *bt);
                let s = self.b.alloc_synthetic_struct(1, 1);
                let p = self.b.local_addr(s);
                self.b.store(p, i, StoreKind::I8);
                RVal::Char {
                    ptr: p,
                    len: self.b.imm(1),
                }
            }
            Abs => match arg0 {
                Some((RVal::Complex { re, im, kind: ck }, _)) => {
                    let r8 = self.to_f64(*re, BaseType::Real(*ck));
                    let i8 = self.to_f64(*im, BaseType::Real(*ck));
                    let hypot_b = self.m.ensure_libc_fn(
                        "hypot",
                        &[Ty::Double as i64, Ty::Double as i64],
                        Ty::Double as i64,
                        false,
                    );
                    let mut fp2 = FpMask::EMPTY;
                    fp2.set(0);
                    fp2.set(1);
                    let mag = self.b.call_ext(hypot_b, alloc::vec![r8, i8], fp2, true);
                    self.coerce_rval_base(RVal::Scalar(mag), BaseType::REAL8, res_base)
                }
                Some((RVal::Scalar(v), bt)) if bt.is_real() => {
                    let f = self.to_f64(*v, *bt);
                    let a = self.b.intrinsic(Intrinsic::Fabs as i64, alloc::vec![f]);
                    self.coerce_rval_base(RVal::Scalar(a), BaseType::REAL8, res_base)
                }
                Some((RVal::Scalar(v), bt)) => {
                    let i = self.to_i64(*v, *bt);
                    let s = self.b.alloc_synthetic_local();
                    self.b.store_local(s, i, StoreKind::I64);
                    let neg = self.b.binop_imm(BinOp::Lt, i, 0);
                    let nb = self.b.new_block();
                    let ok = self.b.new_block();
                    self.b.branch_nonzero(neg, nb, ok);
                    self.b.switch_to(nb);
                    let ni = self.b.neg(i);
                    self.b.store_local(s, ni, StoreKind::I64);
                    self.b.jmp(ok);
                    self.b.switch_to(ok);
                    let out = self.b.load_local(s, LoadKind::I64);
                    self.coerce_rval_base(RVal::Scalar(out), BaseType::INT8, res_base)
                }
                _ => RVal::Scalar(self.b.imm(0)),
            },
            Sqrt => match arg0 {
                Some((RVal::Complex { re, im, kind: ck }, _)) => {
                    let r8 = self.to_f64(*re, BaseType::Real(*ck));
                    let i8 = self.to_f64(*im, BaseType::Real(*ck));
                    let out_s = self.b.alloc_synthetic_struct(16, 8);
                    let out_p = self.b.local_addr(out_s);
                    let pc = ensure_csqrt8(self.m);
                    let mut fp2 = FpMask::EMPTY;
                    fp2.set(0);
                    fp2.set(1);
                    self.b.call(
                        pc,
                        alloc::vec![r8, i8, out_p],
                        3,
                        false,
                        fp2,
                        CallConv::Target,
                    );
                    let res8 = self.load_rval_from_ptr(out_p, BaseType::CMPLX8, None);
                    self.coerce_rval_base(res8, BaseType::CMPLX8, res_base)
                }
                Some((RVal::Scalar(v), bt)) => {
                    if matches!(res_base, BaseType::Real(4)) {
                        let f = self.to_f32(*v, *bt);
                        let r = self.b.intrinsic(Intrinsic::Sqrtf as i64, alloc::vec![f]);
                        RVal::Scalar(self.b.mark_f32(r))
                    } else {
                        let f = self.to_f64(*v, *bt);
                        RVal::Scalar(self.b.intrinsic(Intrinsic::Sqrt as i64, alloc::vec![f]))
                    }
                }
                _ => RVal::Scalar(self.f64_const(0.0)),
            },
            Exp | Log | Sin | Cos => match arg0 {
                Some((RVal::Complex { re, im, kind: ck }, _)) => {
                    let r8 = self.to_f64(*re, BaseType::Real(*ck));
                    let i8 = self.to_f64(*im, BaseType::Real(*ck));
                    let out_s = self.b.alloc_synthetic_struct(16, 8);
                    let out_p = self.b.local_addr(out_s);
                    let pc = match kind {
                        Exp => ensure_cexp8(self.m),
                        Log => ensure_clog8(self.m),
                        Sin => ensure_csincos8(self.m, false),
                        Cos => ensure_csincos8(self.m, true),
                        _ => unreachable!(),
                    };
                    let mut fp2 = FpMask::EMPTY;
                    fp2.set(0);
                    fp2.set(1);
                    self.b.call(
                        pc,
                        alloc::vec![r8, i8, out_p],
                        3,
                        false,
                        fp2,
                        CallConv::Target,
                    );
                    let res8 = self.load_rval_from_ptr(out_p, BaseType::CMPLX8, None);
                    self.coerce_rval_base(res8, BaseType::CMPLX8, res_base)
                }
                Some((RVal::Scalar(v), bt)) => {
                    let cname = match kind {
                        Exp => "exp",
                        Log => "log",
                        Sin => "sin",
                        Cos => "cos",
                        _ => unreachable!(),
                    };
                    self.call_libm_unary(cname, *v, *bt, res_base)
                }
                _ => RVal::Scalar(self.f64_const(0.0)),
            },
            Log10 | Tan | Asin | Acos | Atan | Sinh | Cosh | Tanh | Erf | Erfc | Gamma
            | LogGamma => {
                let Some((RVal::Scalar(v), bt)) = arg0 else {
                    return RVal::Scalar(self.f64_const(0.0));
                };
                let cname = match kind {
                    Log10 => "log10",
                    Tan => "tan",
                    Asin => "asin",
                    Acos => "acos",
                    Atan => "atan",
                    Sinh => "sinh",
                    Cosh => "cosh",
                    Tanh => "tanh",
                    Erf => "erf",
                    Erfc => "erfc",
                    Gamma => "tgamma",
                    LogGamma => "lgamma",
                    _ => unreachable!(),
                };
                self.call_libm_unary(cname, *v, *bt, res_base)
            }
            Atan2 | Hypot => {
                let (Some((RVal::Scalar(v0), bt0)), Some((RVal::Scalar(v1), bt1))) = (arg0, arg1)
                else {
                    return RVal::Scalar(self.f64_const(0.0));
                };
                let f0 = self.to_f64(*v0, *bt0);
                let f1 = self.to_f64(*v1, *bt1);
                let cname = if kind == Atan2 { "atan2" } else { "hypot" };
                let b_idx = self.m.ensure_libc_fn(
                    cname,
                    &[Ty::Double as i64, Ty::Double as i64],
                    Ty::Double as i64,
                    false,
                );
                let mut fp2 = FpMask::EMPTY;
                fp2.set(0);
                fp2.set(1);
                let r = self.b.call_ext(b_idx, alloc::vec![f0, f1], fp2, true);
                self.coerce_rval_base(RVal::Scalar(r), BaseType::REAL8, res_base)
            }
            Mod | Modulo => {
                let (Some((RVal::Scalar(v0), bt0)), Some((RVal::Scalar(v1), bt1))) = (arg0, arg1)
                else {
                    return RVal::Scalar(self.b.imm(0));
                };
                if res_base.is_real() {
                    let a = self.to_f64(*v0, *bt0);
                    let p = self.to_f64(*v1, *bt1);
                    let fmod_b = self.m.ensure_libc_fn(
                        "fmod",
                        &[Ty::Double as i64, Ty::Double as i64],
                        Ty::Double as i64,
                        false,
                    );
                    let mut fp2 = FpMask::EMPTY;
                    fp2.set(0);
                    fp2.set(1);
                    let r = self.b.call_ext(fmod_b, alloc::vec![a, p], fp2, true);
                    let out = if kind == Mod {
                        r
                    } else {
                        let s = self.b.alloc_synthetic_local();
                        self.b.store_local(s, r, StoreKind::F64);
                        let z = self.f64_const(0.0);
                        let is_z = self.b.binop(BinOp::Feq, r, z);
                        let z_bb = self.b.new_block();
                        let nz_bb = self.b.new_block();
                        let fix_bb = self.b.new_block();
                        let done_bb = self.b.new_block();
                        self.b.branch_nonzero(is_z, z_bb, nz_bb);

                        self.b.switch_to(z_bb);
                        self.b.store_local(s, z, StoreKind::F64);
                        self.b.jmp(done_bb);

                        self.b.switch_to(nz_bb);
                        let rn = self.b.binop(BinOp::Flt, r, z);
                        let pn = self.b.binop(BinOp::Flt, p, z);
                        let diff = self.b.binop(BinOp::Ne, rn, pn);
                        self.b.branch_nonzero(diff, fix_bb, done_bb);

                        self.b.switch_to(fix_bb);
                        let fixed = self.b.binop(BinOp::Fadd, r, p);
                        self.b.store_local(s, fixed, StoreKind::F64);
                        self.b.jmp(done_bb);

                        self.b.switch_to(done_bb);
                        self.b.load_local(s, LoadKind::F64)
                    };
                    self.coerce_rval_base(RVal::Scalar(out), BaseType::REAL8, res_base)
                } else {
                    let a = self.to_i64(*v0, *bt0);
                    let p = self.to_i64(*v1, *bt1);
                    let s = self.b.alloc_synthetic_local();
                    let z = self.b.imm(0);
                    self.b.store_local(s, z, StoreKind::I64);
                    let is_m1 = self.b.binop_imm(BinOp::Eq, p, -1);
                    let calc_bb = self.b.new_block();
                    let ok = self.b.new_block();
                    self.b.branch_nonzero(is_m1, ok, calc_bb);
                    self.b.switch_to(calc_bb);
                    let rem = self.b.binop(BinOp::Mod, a, p);
                    self.b.store_local(s, rem, StoreKind::I64);
                    if kind == Modulo {
                        let nz = self.b.binop_imm(BinOp::Ne, rem, 0);
                        let rn = self.b.binop_imm(BinOp::Lt, rem, 0);
                        let pn = self.b.binop_imm(BinOp::Lt, p, 0);
                        let diff = self.b.binop(BinOp::Ne, rn, pn);
                        let adj = self.b.binop(BinOp::And, nz, diff);
                        let fix = self.b.new_block();
                        self.b.branch_nonzero(adj, fix, ok);
                        self.b.switch_to(fix);
                        let fixed = self.b.binop(BinOp::Add, rem, p);
                        self.b.store_local(s, fixed, StoreKind::I64);
                    }
                    self.b.jmp(ok);
                    self.b.switch_to(ok);
                    let out = self.b.load_local(s, LoadKind::I64);
                    self.coerce_rval_base(RVal::Scalar(out), BaseType::INT8, res_base)
                }
            }
            Sign => {
                let (Some((RVal::Scalar(v0), bt0)), Some((RVal::Scalar(v1), bt1))) = (arg0, arg1)
                else {
                    return RVal::Scalar(self.b.imm(0));
                };
                if res_base.is_real() {
                    let a = self.to_f64(*v0, *bt0);
                    let b = self.to_f64(*v1, *bt1);
                    let abits = self.b.fp_cast(FpCastKind::FpBits, a);
                    let bbits = self.b.fp_cast(FpCastKind::FpBits, b);
                    let mag_mask = self.b.imm(0x7fff_ffff_ffff_ffffu64 as i64);
                    let sign_mask = self.b.imm(i64::MIN);
                    let mag = self.b.binop(BinOp::And, abits, mag_mask);
                    let sgn = self.b.binop(BinOp::And, bbits, sign_mask);
                    let comb = self.b.binop(BinOp::Or, mag, sgn);
                    let r = self.b.fp_cast(FpCastKind::BitsFp, comb);
                    self.coerce_rval_base(RVal::Scalar(r), BaseType::REAL8, res_base)
                } else {
                    let a = self.to_i64(*v0, *bt0);
                    let b = self.to_i64(*v1, *bt1);
                    let s = self.b.alloc_synthetic_local();
                    // mag = |a|
                    let aneg = self.b.binop_imm(BinOp::Lt, a, 0);
                    self.b.store_local(s, a, StoreKind::I64);
                    let na_bb = self.b.new_block();
                    let chk_b = self.b.new_block();
                    self.b.branch_nonzero(aneg, na_bb, chk_b);
                    self.b.switch_to(na_bb);
                    let na = self.b.neg(a);
                    self.b.store_local(s, na, StoreKind::I64);
                    self.b.jmp(chk_b);

                    self.b.switch_to(chk_b);
                    let bneg = self.b.binop_imm(BinOp::Lt, b, 0);
                    let neg_res = self.b.new_block();
                    let done = self.b.new_block();
                    self.b.branch_nonzero(bneg, neg_res, done);
                    self.b.switch_to(neg_res);
                    let mag = self.b.load_local(s, LoadKind::I64);
                    let nmag = self.b.neg(mag);
                    self.b.store_local(s, nmag, StoreKind::I64);
                    self.b.jmp(done);
                    self.b.switch_to(done);
                    let out = self.b.load_local(s, LoadKind::I64);
                    self.coerce_rval_base(RVal::Scalar(out), BaseType::INT8, res_base)
                }
            }
            Dim => {
                let (Some((RVal::Scalar(v0), bt0)), Some((RVal::Scalar(v1), bt1))) = (arg0, arg1)
                else {
                    return RVal::Scalar(self.b.imm(0));
                };
                if res_base.is_real() {
                    let a = self.to_f64(*v0, *bt0);
                    let b = self.to_f64(*v1, *bt1);
                    let z = self.f64_const(0.0);
                    let s = self.b.alloc_synthetic_local();
                    self.b.store_local(s, z, StoreKind::F64);
                    let gt = self.b.binop(BinOp::Fgt, a, b);
                    let pos = self.b.new_block();
                    let ok = self.b.new_block();
                    self.b.branch_nonzero(gt, pos, ok);
                    self.b.switch_to(pos);
                    let d = self.b.binop(BinOp::Fsub, a, b);
                    self.b.store_local(s, d, StoreKind::F64);
                    self.b.jmp(ok);
                    self.b.switch_to(ok);
                    let out = self.b.load_local(s, LoadKind::F64);
                    self.coerce_rval_base(RVal::Scalar(out), BaseType::REAL8, res_base)
                } else {
                    let a = self.to_i64(*v0, *bt0);
                    let b = self.to_i64(*v1, *bt1);
                    let z = self.b.imm(0);
                    let s = self.b.alloc_synthetic_local();
                    self.b.store_local(s, z, StoreKind::I64);
                    let gt = self.b.binop(BinOp::Gt, a, b);
                    let pos = self.b.new_block();
                    let ok = self.b.new_block();
                    self.b.branch_nonzero(gt, pos, ok);
                    self.b.switch_to(pos);
                    let d = self.b.binop(BinOp::Sub, a, b);
                    self.b.store_local(s, d, StoreKind::I64);
                    self.b.jmp(ok);
                    self.b.switch_to(ok);
                    let out = self.b.load_local(s, LoadKind::I64);
                    self.coerce_rval_base(RVal::Scalar(out), BaseType::INT8, res_base)
                }
            }
            Dprod => {
                let (Some((RVal::Scalar(v0), bt0)), Some((RVal::Scalar(v1), bt1))) = (arg0, arg1)
                else {
                    return RVal::Scalar(self.f64_const(0.0));
                };
                let a = self.to_f64(*v0, *bt0);
                let b = self.to_f64(*v1, *bt1);
                RVal::Scalar(self.b.binop(BinOp::Fmul, a, b))
            }
            Max | Min => {
                let is_max = kind == Max;
                let mut iter = vals
                    .iter()
                    .enumerate()
                    .filter_map(|(i, o)| o.as_ref().map(|pair| (i, pair)));
                let Some((_, (first_rv, first_bt))) = iter.next() else {
                    return RVal::Scalar(self.b.imm(0));
                };
                if let RVal::Char { ptr: fp, len: fl } = first_rv {
                    let best_p_s = self.b.alloc_synthetic_local();
                    let best_l_s = self.b.alloc_synthetic_local();
                    let max_l_s = self.b.alloc_synthetic_local();
                    let fl_c = self.clamp_min_i64(*fl, 0);
                    self.b.store_local(best_p_s, *fp, StoreKind::I64);
                    self.b.store_local(best_l_s, fl_c, StoreKind::I64);
                    self.b.store_local(max_l_s, fl_c, StoreKind::I64);
                    let cmp_pc = ensure_str_cmp(self.m);
                    for (idx, (rv, _)) in iter {
                        if let RVal::Char { ptr: cp, len: cl } = rv {
                            let pres = opt_pres.get(idx).copied().flatten();
                            self.emit_if_present(pres, |this| {
                                let cl_c = this.clamp_min_i64(*cl, 0);
                                let cur_ml = this.b.load_local(max_l_s, LoadKind::I64);
                                let gt_l = this.b.binop(BinOp::Gt, cl_c, cur_ml);
                                let upd_l = this.b.new_block();
                                let cmp_bb = this.b.new_block();
                                this.b.branch_nonzero(gt_l, upd_l, cmp_bb);
                                this.b.switch_to(upd_l);
                                this.b.store_local(max_l_s, cl_c, StoreKind::I64);
                                this.b.jmp(cmp_bb);
                                this.b.switch_to(cmp_bb);

                                let bp = this.b.load_local(best_p_s, LoadKind::I64);
                                let bl = this.b.load_local(best_l_s, LoadKind::I64);
                                let d = this.b.call(
                                    cmp_pc,
                                    alloc::vec![*cp, cl_c, bp, bl],
                                    4,
                                    false,
                                    FpMask::EMPTY,
                                    CallConv::Target,
                                );
                                let take = this.b.binop_imm(
                                    if is_max { BinOp::Gt } else { BinOp::Lt },
                                    d,
                                    0,
                                );
                                let upd = this.b.new_block();
                                let nxt = this.b.new_block();
                                this.b.branch_nonzero(take, upd, nxt);
                                this.b.switch_to(upd);
                                this.b.store_local(best_p_s, *cp, StoreKind::I64);
                                this.b.store_local(best_l_s, cl_c, StoreKind::I64);
                                this.b.jmp(nxt);
                                this.b.switch_to(nxt);
                            });
                        }
                    }
                    let out_l = self.b.load_local(max_l_s, LoadKind::I64);
                    let alloc_sz = self.clamp_min_i64(out_l, 1);
                    let buf = self
                        .b
                        .intrinsic(Intrinsic::Alloca as i64, alloc::vec![alloc_sz]);
                    let bp = self.b.load_local(best_p_s, LoadKind::I64);
                    let bl = self.b.load_local(best_l_s, LoadKind::I64);
                    let cp_pc = ensure_str_copy(self.m);
                    self.b.call(
                        cp_pc,
                        alloc::vec![buf, out_l, bp, bl],
                        4,
                        false,
                        FpMask::EMPTY,
                        CallConv::Target,
                    );
                    return RVal::Char {
                        ptr: buf,
                        len: out_l,
                    };
                }
                let RVal::Scalar(first_v) = first_rv else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let acc_s = self.b.alloc_synthetic_local();
                if vals.iter().flatten().any(|(_, bt)| bt.is_real()) {
                    let f0 = self.to_f64(*first_v, *first_bt);
                    self.b.store_local(acc_s, f0, StoreKind::F64);
                    for (idx, (rv, bt)) in iter {
                        if let RVal::Scalar(v) = rv {
                            let cur = self.b.load_local(acc_s, LoadKind::F64);
                            let fv = self.to_f64(*v, *bt);
                            let ord =
                                self.b
                                    .binop(if is_max { BinOp::Fgt } else { BinOp::Flt }, fv, cur);
                            let cur_nan = self.b.binop(BinOp::Fne, cur, cur);
                            let fv_ok = self.b.binop(BinOp::Feq, fv, fv);
                            let rep_nan = self.b.binop(BinOp::And, cur_nan, fv_ok);
                            let mut take = self.b.binop(BinOp::Or, ord, rep_nan);
                            if let Some(p) = opt_pres.get(idx).copied().flatten() {
                                let p_nz = self.b.binop_imm(BinOp::Ne, p, 0);
                                take = self.b.binop(BinOp::And, take, p_nz);
                            }
                            let upd = self.b.new_block();
                            let nxt = self.b.new_block();
                            self.b.branch_nonzero(take, upd, nxt);
                            self.b.switch_to(upd);
                            self.b.store_local(acc_s, fv, StoreKind::F64);
                            self.b.jmp(nxt);
                            self.b.switch_to(nxt);
                        }
                    }
                    let out = self.b.load_local(acc_s, LoadKind::F64);
                    self.coerce_rval_base(RVal::Scalar(out), BaseType::REAL8, res_base)
                } else {
                    let i0 = self.to_i64(*first_v, *first_bt);
                    self.b.store_local(acc_s, i0, StoreKind::I64);
                    for (idx, (rv, bt)) in iter {
                        if let RVal::Scalar(v) = rv {
                            let cur = self.b.load_local(acc_s, LoadKind::I64);
                            let iv = self.to_i64(*v, *bt);
                            let mut take =
                                self.b
                                    .binop(if is_max { BinOp::Gt } else { BinOp::Lt }, iv, cur);
                            if let Some(p) = opt_pres.get(idx).copied().flatten() {
                                let p_nz = self.b.binop_imm(BinOp::Ne, p, 0);
                                take = self.b.binop(BinOp::And, take, p_nz);
                            }
                            let upd = self.b.new_block();
                            let nxt = self.b.new_block();
                            self.b.branch_nonzero(take, upd, nxt);
                            self.b.switch_to(upd);
                            self.b.store_local(acc_s, iv, StoreKind::I64);
                            self.b.jmp(nxt);
                            self.b.switch_to(nxt);
                        }
                    }
                    let out = self.b.load_local(acc_s, LoadKind::I64);
                    self.coerce_rval_base(RVal::Scalar(out), BaseType::INT8, res_base)
                }
            }
            Merge => {
                let (Some((tv, tb)), Some((fv, fb)), Some((RVal::Scalar(mv), _))) =
                    (arg0, arg1, arg2)
                else {
                    return RVal::Scalar(self.b.imm(0));
                };
                if res_base.is_character() {
                    let ptr_s = self.b.alloc_synthetic_local();
                    let len_s = self.b.alloc_synthetic_local();
                    let t_bb = self.b.new_block();
                    let f_bb = self.b.new_block();
                    let done = self.b.new_block();
                    self.b.branch_nonzero(*mv, t_bb, f_bb);
                    self.b.switch_to(t_bb);
                    let (tp, tl) = match tv {
                        RVal::Char { ptr, len } => (*ptr, *len),
                        _ => (self.b.imm(0), self.b.imm(0)),
                    };
                    self.b.store_local(ptr_s, tp, StoreKind::I64);
                    self.b.store_local(len_s, tl, StoreKind::I64);
                    self.b.jmp(done);
                    self.b.switch_to(f_bb);
                    let (fp, fl) = match fv {
                        RVal::Char { ptr, len } => (*ptr, *len),
                        _ => (self.b.imm(0), self.b.imm(0)),
                    };
                    self.b.store_local(ptr_s, fp, StoreKind::I64);
                    self.b.store_local(len_s, fl, StoreKind::I64);
                    self.b.jmp(done);
                    self.b.switch_to(done);
                    return RVal::Char {
                        ptr: self.b.load_local(ptr_s, LoadKind::I64),
                        len: self.b.load_local(len_s, LoadKind::I64),
                    };
                }
                if let (
                    RVal::Aggregate {
                        ptr: tp,
                        derived_id: did,
                        owned: t_own,
                    },
                    RVal::Aggregate {
                        ptr: fp,
                        owned: f_own,
                        ..
                    },
                ) = (tv, fv)
                {
                    let has_alloc = self.m.hir.types.derived_has_allocatable(*did);
                    if !has_alloc || (!*t_own && !*f_own) {
                        let ptr_s = self.b.alloc_synthetic_local();
                        let t_bb = self.b.new_block();
                        let f_bb = self.b.new_block();
                        let done = self.b.new_block();
                        self.b.branch_nonzero(*mv, t_bb, f_bb);
                        self.b.switch_to(t_bb);
                        self.b.store_local(ptr_s, *tp, StoreKind::I64);
                        self.b.jmp(done);
                        self.b.switch_to(f_bb);
                        self.b.store_local(ptr_s, *fp, StoreKind::I64);
                        self.b.jmp(done);
                        self.b.switch_to(done);
                        return RVal::Aggregate {
                            ptr: self.b.load_local(ptr_s, LoadKind::I64),
                            derived_id: *did,
                            owned: false,
                        };
                    }
                    if *t_own && *f_own {
                        let ptr_s = self.b.alloc_synthetic_local();
                        let t_bb = self.b.new_block();
                        let f_bb = self.b.new_block();
                        let done = self.b.new_block();
                        self.b.branch_nonzero(*mv, t_bb, f_bb);
                        self.b.switch_to(t_bb);
                        self.b.store_local(ptr_s, *tp, StoreKind::I64);
                        self.emit_cleanup_scalar_rval(fv);
                        self.b.jmp(done);
                        self.b.switch_to(f_bb);
                        self.b.store_local(ptr_s, *fp, StoreKind::I64);
                        self.emit_cleanup_scalar_rval(tv);
                        self.b.jmp(done);
                        self.b.switch_to(done);
                        return RVal::Aggregate {
                            ptr: self.b.load_local(ptr_s, LoadKind::I64),
                            derived_id: *did,
                            owned: true,
                        };
                    }
                    let sz = self
                        .m
                        .hir
                        .types
                        .base_size_of(BaseType::Derived(*did))
                        .max(8) as i64;
                    let slot = self.b.alloc_synthetic_struct(sz, 8);
                    let sp = self.b.local_addr(slot);
                    self.b.mzero(sp, sz, 8);
                    let t_bb = self.b.new_block();
                    let f_bb = self.b.new_block();
                    let done = self.b.new_block();
                    self.b.branch_nonzero(*mv, t_bb, f_bb);
                    self.b.switch_to(t_bb);
                    self.store_rval_to_ptr(sp, tv, BaseType::Derived(*did), None);
                    self.b.jmp(done);
                    self.b.switch_to(f_bb);
                    self.store_rval_to_ptr(sp, fv, BaseType::Derived(*did), None);
                    self.b.jmp(done);
                    self.b.switch_to(done);
                    self.emit_cleanup_scalar_rval(tv);
                    self.emit_cleanup_scalar_rval(fv);
                    return RVal::Aggregate {
                        ptr: sp,
                        derived_id: *did,
                        owned: true,
                    };
                }
                let sz = self.m.hir.types.base_size_of(res_base).max(16) as i64;
                let s = self.b.alloc_synthetic_struct(sz, 8);
                let sp = self.b.local_addr(s);
                let t_bb = self.b.new_block();
                let f_bb = self.b.new_block();
                let done = self.b.new_block();
                self.b.branch_nonzero(*mv, t_bb, f_bb);
                self.b.switch_to(t_bb);
                let ct = self.coerce_rval_base(tv.clone(), *tb, res_base);
                self.store_rval_to_ptr(sp, &ct, res_base, None);
                self.b.jmp(done);
                self.b.switch_to(f_bb);
                let cf = self.coerce_rval_base(fv.clone(), *fb, res_base);
                self.store_rval_to_ptr(sp, &cf, res_base, None);
                self.b.jmp(done);
                self.b.switch_to(done);
                self.load_rval_from_ptr(sp, res_base, None)
            }

            // Bit operations
            Iand | Ior | Ieor => {
                let (Some((RVal::Scalar(v0), bt0)), Some((RVal::Scalar(v1), bt1))) = (arg0, arg1)
                else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let a = self.to_i64(*v0, *bt0);
                let b = self.to_i64(*v1, *bt1);
                let op = match kind {
                    Iand => BinOp::And,
                    Ior => BinOp::Or,
                    _ => BinOp::Xor,
                };
                let r = self.b.binop(op, a, b);
                self.coerce_rval_base(RVal::Scalar(r), BaseType::INT8, res_base)
            }
            Not => {
                let Some((RVal::Scalar(v0), bt0)) = arg0 else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let a = self.to_i64(*v0, *bt0);
                let r = self.b.binop_imm(BinOp::Xor, a, -1);
                self.coerce_rval_base(RVal::Scalar(r), BaseType::INT8, res_base)
            }
            Ishft | Shiftl | Shiftr | Shifta => {
                let (Some((RVal::Scalar(v0), bt0)), Some((RVal::Scalar(v1), bt1))) = (arg0, arg1)
                else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let a = self.to_i64(*v0, *bt0);
                let sh = self.to_i64(*v1, *bt1);
                let bits = (bt0.kind_value() * 8).clamp(8, 64);
                let a_masked = if bits < 64 {
                    self.b.binop_imm(BinOp::And, a, (1i64 << bits) - 1)
                } else {
                    a
                };
                let z = self.b.imm(0);
                let r = match kind {
                    Shiftl => self.emit_guarded_shift(BinOp::Shl, a_masked, sh, bits, z),
                    Shiftr => self.emit_guarded_shift(BinOp::Shru, a_masked, sh, bits, z),
                    Shifta => {
                        let sign_fill = self.b.binop_imm(BinOp::Shr, a, 63);
                        self.emit_guarded_shift(BinOp::Shr, a, sh, bits, sign_fill)
                    }
                    Ishft => {
                        let s = self.b.alloc_synthetic_local();
                        self.b.store_local(s, z, StoreKind::I64);
                        let pos = self.b.binop_imm(BinOp::Ge, sh, 0);
                        let l_bb = self.b.new_block();
                        let r_bb = self.b.new_block();
                        let done = self.b.new_block();
                        self.b.branch_nonzero(pos, l_bb, r_bb);
                        self.b.switch_to(l_bb);
                        let lv = self.emit_guarded_shift(BinOp::Shl, a_masked, sh, bits, z);
                        self.b.store_local(s, lv, StoreKind::I64);
                        self.b.jmp(done);
                        self.b.switch_to(r_bb);
                        let nsh = self.b.neg(sh);
                        let rv = self.emit_guarded_shift(BinOp::Shru, a_masked, nsh, bits, z);
                        self.b.store_local(s, rv, StoreKind::I64);
                        self.b.jmp(done);
                        self.b.switch_to(done);
                        self.b.load_local(s, LoadKind::I64)
                    }
                    _ => unreachable!(),
                };
                self.coerce_rval_base(RVal::Scalar(r), BaseType::INT8, res_base)
            }
            Ishftc => {
                let (Some((RVal::Scalar(v0), bt0)), Some((RVal::Scalar(v1), bt1))) = (arg0, arg1)
                else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let a = self.to_i64(*v0, *bt0);
                let sh = self.to_i64(*v1, *bt1);
                let width = match arg2 {
                    Some((RVal::Scalar(v2), bt2)) => self.to_i64(*v2, *bt2),
                    _ => self.b.imm(bt0.kind_value() * 8),
                };
                let out_s = self.b.alloc_synthetic_local();
                self.b.store_local(out_s, a, StoreKind::I64);
                let valid_w = self.b.binop_imm(BinOp::Gt, width, 0);
                let do_rot = self.b.new_block();
                let done_rot = self.b.new_block();
                self.b.branch_nonzero(valid_w, do_rot, done_rot);

                self.b.switch_to(do_rot);
                // Normalize shift into [0, width).
                let rem = self.b.binop(BinOp::Mod, sh, width);
                let rem_s = self.b.alloc_synthetic_local();
                self.b.store_local(rem_s, rem, StoreKind::I64);
                let neg = self.b.binop_imm(BinOp::Lt, rem, 0);
                let fix = self.b.new_block();
                let go = self.b.new_block();
                self.b.branch_nonzero(neg, fix, go);
                self.b.switch_to(fix);
                let adj = self.b.binop(BinOp::Add, rem, width);
                self.b.store_local(rem_s, adj, StoreKind::I64);
                self.b.jmp(go);
                self.b.switch_to(go);
                let k = self.b.load_local(rem_s, LoadKind::I64);
                // When k == 0, circular shift is a no-op (also avoids shift by 64 when width == 64).
                let k_nz = self.b.binop_imm(BinOp::Ne, k, 0);
                let apply_bb = self.b.new_block();
                self.b.branch_nonzero(k_nz, apply_bb, done_rot);
                self.b.switch_to(apply_bb);
                let mask = self.emit_bitmask(width);
                let field = self.b.binop(BinOp::And, a, mask);
                let inv_k = self.b.binop(BinOp::Sub, width, k);
                let z = self.b.imm(0);
                let hi = self.emit_guarded_shift(BinOp::Shl, field, k, 64, z);
                let lo = self.emit_guarded_shift(BinOp::Shru, field, inv_k, 64, z);
                let comb = self.b.binop(BinOp::Or, hi, lo);
                let rot = self.b.binop(BinOp::And, comb, mask);
                let inv_mask = self.b.binop_imm(BinOp::Xor, mask, -1);
                let keep = self.b.binop(BinOp::And, a, inv_mask);
                let out = self.b.binop(BinOp::Or, keep, rot);
                self.b.store_local(out_s, out, StoreKind::I64);
                self.b.jmp(done_rot);

                self.b.switch_to(done_rot);
                let final_out = self.b.load_local(out_s, LoadKind::I64);
                self.coerce_rval_base(RVal::Scalar(final_out), BaseType::INT8, res_base)
            }
            Ibits => {
                let (
                    Some((RVal::Scalar(v0), bt0)),
                    Some((RVal::Scalar(v1), bt1)),
                    Some((RVal::Scalar(v2), bt2)),
                ) = (arg0, arg1, arg2)
                else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let a = self.to_i64(*v0, *bt0);
                let pos = self.to_i64(*v1, *bt1);
                let len = self.to_i64(*v2, *bt2);
                let z = self.b.imm(0);
                let shifted = self.emit_guarded_shift(BinOp::Shru, a, pos, 64, z);
                let mask = self.emit_bitmask(len);
                let out = self.b.binop(BinOp::And, shifted, mask);
                self.coerce_rval_base(RVal::Scalar(out), BaseType::INT8, res_base)
            }
            Btest | Ibset | Ibclr => {
                let (Some((RVal::Scalar(v0), bt0)), Some((RVal::Scalar(v1), bt1))) = (arg0, arg1)
                else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let a = self.to_i64(*v0, *bt0);
                let pos = self.to_i64(*v1, *bt1);
                let one = self.b.imm(1);
                let z = self.b.imm(0);
                let bit = self.emit_guarded_shift(BinOp::Shl, one, pos, 64, z);
                let out = match kind {
                    Btest => {
                        let t = self.b.binop(BinOp::And, a, bit);
                        return RVal::Scalar(self.b.binop_imm(BinOp::Ne, t, 0));
                    }
                    Ibset => self.b.binop(BinOp::Or, a, bit),
                    Ibclr => {
                        let inv = self.b.binop_imm(BinOp::Xor, bit, -1);
                        self.b.binop(BinOp::And, a, inv)
                    }
                    _ => unreachable!(),
                };
                self.coerce_rval_base(RVal::Scalar(out), BaseType::INT8, res_base)
            }
            Leadz | Trailz | Popcnt => {
                let Some((RVal::Scalar(v0), bt0)) = arg0 else {
                    return RVal::Scalar(self.b.imm(0));
                };
                // `Inst::BitCount` expects byte width (4 or 8), not bit width.
                let k = bt0.kind_value();
                let op = match kind {
                    Leadz => BitCountOp::Clz,
                    Trailz => BitCountOp::Ctz,
                    _ => BitCountOp::Popcount,
                };
                let a = self.to_i64(*v0, *bt0);
                let res = if k == 1 || k == 2 {
                    let bits = k * 8;
                    let masked = self.b.binop_imm(BinOp::And, a, (1i64 << bits) - 1);
                    match kind {
                        Leadz => {
                            let c = self.b.bit_count(BitCountOp::Clz, masked, 4);
                            self.b.binop_imm(BinOp::Sub, c, 32 - bits)
                        }
                        Trailz => {
                            let sentinel = self.b.binop_imm(BinOp::Or, masked, 1i64 << bits);
                            self.b.bit_count(BitCountOp::Ctz, sentinel, 4)
                        }
                        _ => self.b.bit_count(BitCountOp::Popcount, masked, 4),
                    }
                } else {
                    let width_bytes = if k <= 4 { 4u8 } else { 8u8 };
                    self.b.bit_count(op, a, width_bytes)
                };
                RVal::Scalar(res)
            }

            // Character intrinsics
            LenTrim => {
                let Some((RVal::Char { ptr, len }, _)) = arg0 else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let pc = ensure_len_trim(self.m);
                let n = self.b.call(
                    pc,
                    alloc::vec![*ptr, *len],
                    2,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                self.coerce_rval_base(RVal::Scalar(n), BaseType::INT8, res_base)
            }
            Trim => {
                let Some((RVal::Char { ptr, len }, _)) = arg0 else {
                    return RVal::Char {
                        ptr: self.b.imm(0),
                        len: self.b.imm(0),
                    };
                };
                let pc = ensure_len_trim(self.m);
                let n = self.b.call(
                    pc,
                    alloc::vec![*ptr, *len],
                    2,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                RVal::Char { ptr: *ptr, len: n }
            }
            Adjustl | Adjustr => {
                let Some((RVal::Char { ptr, len }, _)) = arg0 else {
                    return RVal::Char {
                        ptr: self.b.imm(0),
                        len: self.b.imm(0),
                    };
                };
                let len_cl = self.clamp_min_i64(*len, 0);
                let alloc_sz = self.clamp_min_i64(len_cl, 1);
                let buf = self
                    .b
                    .intrinsic(Intrinsic::Alloca as i64, alloc::vec![alloc_sz]);
                let pc = ensure_adjust(self.m, kind == Adjustr);
                self.b.call(
                    pc,
                    alloc::vec![buf, *ptr, len_cl],
                    3,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                RVal::Char {
                    ptr: buf,
                    len: len_cl,
                }
            }
            Index => {
                let (
                    Some((RVal::Char { ptr: sp, len: sl }, _)),
                    Some((
                        RVal::Char {
                            ptr: subp,
                            len: subl,
                        },
                        _,
                    )),
                ) = (arg0, arg1)
                else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let back = match arg2 {
                    Some((RVal::Scalar(v), _)) => self.b.binop_imm(BinOp::Ne, *v, 0),
                    _ => self.b.imm(0),
                };
                let pc = ensure_index(self.m);
                let res = self.b.call(
                    pc,
                    alloc::vec![*sp, *sl, *subp, *subl, back],
                    5,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                self.coerce_rval_base(RVal::Scalar(res), BaseType::INT8, res_base)
            }
            Scan | Verify => {
                let (
                    Some((RVal::Char { ptr: sp, len: sl }, _)),
                    Some((
                        RVal::Char {
                            ptr: setp,
                            len: setl,
                        },
                        _,
                    )),
                ) = (arg0, arg1)
                else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let back = match arg2 {
                    Some((RVal::Scalar(v), _)) => self.b.binop_imm(BinOp::Ne, *v, 0),
                    _ => self.b.imm(0),
                };
                let is_v = self.b.imm(i64::from(kind == Verify));
                let pc = ensure_scan_verify(self.m);
                let res = self.b.call(
                    pc,
                    alloc::vec![*sp, *sl, *setp, *setl, back, is_v],
                    6,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                self.coerce_rval_base(RVal::Scalar(res), BaseType::INT8, res_base)
            }
            Repeat => {
                let (Some((RVal::Char { ptr: sp, len: sl }, _)), Some((RVal::Scalar(nv), nbt))) =
                    (arg0, arg1)
                else {
                    return RVal::Char {
                        ptr: self.b.imm(0),
                        len: self.b.imm(0),
                    };
                };
                let n_raw = self.to_i64(*nv, *nbt);
                let n = self.clamp_min_i64(n_raw, 0);
                let sl_cl = self.clamp_min_i64(*sl, 0);
                let tot = self.b.binop(BinOp::Mul, sl_cl, n);
                let alloc_sz = self.clamp_min_i64(tot, 1);
                let buf = self
                    .b
                    .intrinsic(Intrinsic::Alloca as i64, alloc::vec![alloc_sz]);
                let sl_pos = self.b.binop_imm(BinOp::Gt, sl_cl, 0);
                let start_loop = self.b.new_block();
                let head = self.b.new_block();
                let bbb = self.b.new_block();
                let exit = self.b.new_block();
                self.b.branch_nonzero(sl_pos, start_loop, exit);
                self.b.switch_to(start_loop);
                let memcpy_b = self.m.ensure_libc_fn(
                    "memcpy",
                    &[
                        Ty::LongLong as i64,
                        Ty::LongLong as i64,
                        Ty::LongLong as i64,
                    ],
                    Ty::LongLong as i64,
                    false,
                );
                let i_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(i_s, z, StoreKind::I64);
                self.b.jmp(head);
                self.b.switch_to(head);
                let iv = self.b.load_local(i_s, LoadKind::I64);
                let lt = self.b.binop(BinOp::Lt, iv, n);
                self.b.branch_nonzero(lt, bbb, exit);
                self.b.switch_to(bbb);
                let off = self.b.binop(BinOp::Mul, iv, sl_cl);
                let dst = self.b.binop(BinOp::Add, buf, off);
                self.b
                    .call_ext(memcpy_b, alloc::vec![dst, *sp, sl_cl], FpMask::EMPTY, false);
                let ni = self.b.binop_imm(BinOp::Add, iv, 1);
                self.b.store_local(i_s, ni, StoreKind::I64);
                self.b.jmp(head);
                self.b.switch_to(exit);
                RVal::Char { ptr: buf, len: tot }
            }
            Lge | Lgt | Lle | Llt => {
                let (
                    Some((RVal::Char { ptr: ap, len: al }, _)),
                    Some((RVal::Char { ptr: bp, len: bl }, _)),
                ) = (arg0, arg1)
                else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let pc = ensure_str_cmp(self.m);
                let c = self.b.call(
                    pc,
                    alloc::vec![*ap, *al, *bp, *bl],
                    4,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                let bop = match kind {
                    Lge => BinOp::Ge,
                    Lgt => BinOp::Gt,
                    Lle => BinOp::Le,
                    _ => BinOp::Lt,
                };
                RVal::Scalar(self.b.binop_imm(bop, c, 0))
            }

            // IEEE-754 floating-point manipulation & classification intrinsics
            IeeeIsNan => {
                let Some((RVal::Scalar(v0), bt0)) = arg0 else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let f = self.to_f64(*v0, *bt0);
                RVal::Scalar(self.b.binop(BinOp::Fne, f, f))
            }
            IsIostatEnd => {
                let Some((RVal::Scalar(v0), _)) = arg0 else {
                    return RVal::Scalar(self.b.imm(0));
                };
                RVal::Scalar(self.b.binop_imm(BinOp::Eq, *v0, -1))
            }
            IsIostatEor => {
                let Some((RVal::Scalar(v0), _)) = arg0 else {
                    return RVal::Scalar(self.b.imm(0));
                };
                RVal::Scalar(self.b.binop_imm(BinOp::Eq, *v0, -2))
            }
            IeeeIsFinite => {
                let Some((RVal::Scalar(v0), bt0)) = arg0 else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let f = self.to_f64(*v0, *bt0);
                RVal::Scalar(self.emit_is_finite_f64(f))
            }
            IeeeValue => {
                let cls_v = match arg1 {
                    Some((RVal::Scalar(v1), bt1)) => self.to_i64(*v1, *bt1),
                    _ => self.b.imm(1),
                };
                let is_f32 = res_base == BaseType::REAL4;
                // Class codes: 0=sNaN, 1=qNaN, 2=+Inf, 3=-Inf, 4=+0, 5=-0,
                // 6=+1.0, 7=-1.0, 8=+min_subnormal, 9=-min_subnormal.
                let table: [i64; 10] = if is_f32 {
                    [
                        0x7fa0_0000u32 as i64,
                        0x7fc0_0000u32 as i64,
                        0x7f80_0000u32 as i64,
                        0xff80_0000u32 as i64,
                        0x0000_0000u32 as i64,
                        0x8000_0000u32 as i64,
                        1.0f32.to_bits() as i64,
                        (-1.0f32).to_bits() as i64,
                        0x0000_0001u32 as i64,
                        0x8000_0001u32 as i64,
                    ]
                } else {
                    [
                        0x7ff4_0000_0000_0000u64 as i64,
                        0x7ff8_0000_0000_0000u64 as i64,
                        0x7ff0_0000_0000_0000u64 as i64,
                        0xfff0_0000_0000_0000u64 as i64,
                        0x0000_0000_0000_0000u64 as i64,
                        0x8000_0000_0000_0000u64 as i64,
                        1.0f64.to_bits() as i64,
                        (-1.0f64).to_bits() as i64,
                        0x0000_0000_0000_0001u64 as i64,
                        0x8000_0000_0000_0001u64 as i64,
                    ]
                };
                let mut bytes = Vec::with_capacity(table.len() * 8);
                for &bits in &table {
                    bytes.extend_from_slice(&bits.to_le_bytes());
                }
                let tbl_off = self.m.alloc_data(&bytes, 8, true);
                let in_b = self.b.binop_imm(BinOp::Ult, cls_v, table.len() as i64);
                let idx_s = self.b.alloc_synthetic_local();
                let def_i = self.b.imm(1);
                self.b.store_local(idx_s, def_i, StoreKind::I64);
                let ok_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(in_b, ok_bb, done_bb);
                self.b.switch_to(ok_bb);
                self.b.store_local(idx_s, cls_v, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
                let idx = self.b.load_local(idx_s, LoadKind::I64);
                let base = self.b.imm_data(tbl_off);
                let byte_off = self.b.binop_imm(BinOp::Shl, idx, 3);
                let ptr = self.b.binop(BinOp::Add, base, byte_off);
                let val = if is_f32 {
                    self.b.load(ptr, LoadKind::F32)
                } else {
                    self.b.load(ptr, LoadKind::F64)
                };
                RVal::Scalar(val)
            }
            Scale => {
                let (Some((RVal::Scalar(v0), bt0)), Some((RVal::Scalar(v1), bt1))) = (arg0, arg1)
                else {
                    return RVal::Scalar(self.f64_const(0.0));
                };
                let f = self.to_f64(*v0, *bt0);
                let e = self.to_i64(*v1, *bt1);
                let r = self.emit_ldexp_f64(f, e);
                self.coerce_rval_base(RVal::Scalar(r), BaseType::REAL8, res_base)
            }
            Exponent => {
                let Some((RVal::Scalar(v0), bt0)) = arg0 else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let f = self.to_f64(*v0, *bt0);
                let res_s = self.b.alloc_synthetic_local();
                let huge_i = self.b.imm(i64::from(i32::MAX));
                self.b.store_local(res_s, huge_i, StoreKind::I64);
                let is_fin = self.emit_is_finite_f64(f);
                let fin_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(is_fin, fin_bb, done_bb);
                self.b.switch_to(fin_bb);
                let (_, exp) = self.emit_frexp_f64(f);
                self.b.store_local(res_s, exp, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
                RVal::Scalar(self.b.load_local(res_s, LoadKind::I64))
            }
            Fraction => {
                let Some((RVal::Scalar(v0), bt0)) = arg0 else {
                    return RVal::Scalar(self.f64_const(0.0));
                };
                let f = self.to_f64(*v0, *bt0);
                let res_s = self.b.alloc_synthetic_local();
                let nan_v = self.f64_const(f64::NAN);
                self.b.store_local(res_s, nan_v, StoreKind::F64);
                let is_fin = self.emit_is_finite_f64(f);
                let fin_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(is_fin, fin_bb, done_bb);
                self.b.switch_to(fin_bb);
                let (frac, _) = self.emit_frexp_f64(f);
                self.b.store_local(res_s, frac, StoreKind::F64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
                let out = self.b.load_local(res_s, LoadKind::F64);
                self.coerce_rval_base(RVal::Scalar(out), BaseType::REAL8, res_base)
            }
            SetExponent => {
                let (Some((RVal::Scalar(v0), bt0)), Some((RVal::Scalar(v1), bt1))) = (arg0, arg1)
                else {
                    return RVal::Scalar(self.f64_const(0.0));
                };
                let f = self.to_f64(*v0, *bt0);
                let i = self.to_i64(*v1, *bt1);
                let res_s = self.b.alloc_synthetic_local();
                let nan_v = self.f64_const(f64::NAN);
                self.b.store_local(res_s, nan_v, StoreKind::F64);
                let is_fin = self.emit_is_finite_f64(f);
                let fin_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(is_fin, fin_bb, done_bb);
                self.b.switch_to(fin_bb);
                let (frac, _) = self.emit_frexp_f64(f);
                let r = self.emit_ldexp_f64(frac, i);
                self.b.store_local(res_s, r, StoreKind::F64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
                let out = self.b.load_local(res_s, LoadKind::F64);
                self.coerce_rval_base(RVal::Scalar(out), BaseType::REAL8, res_base)
            }
            Nearest => {
                let (Some((RVal::Scalar(v0), bt0)), Some((RVal::Scalar(v1), bt1))) = (arg0, arg1)
                else {
                    return RVal::Scalar(self.f64_const(0.0));
                };
                let s = self.to_f64(*v1, *bt1);
                let z = self.f64_const(0.0);
                let lt = self.b.binop(BinOp::Flt, s, z);
                let nb = self.b.new_block();
                let go = self.b.new_block();
                if matches!(res_base, BaseType::Real(4)) {
                    let x = self.to_f32(*v0, *bt0);
                    let inf = self.f32_const(f32::INFINITY);
                    let ninf = self.f32_const(f32::NEG_INFINITY);
                    let dir_s = self.b.alloc_synthetic_local();
                    self.b.store_local(dir_s, inf, StoreKind::F32);
                    self.b.branch_nonzero(lt, nb, go);
                    self.b.switch_to(nb);
                    self.b.store_local(dir_s, ninf, StoreKind::F32);
                    self.b.jmp(go);
                    self.b.switch_to(go);
                    let dir = self.b.load_local(dir_s, LoadKind::F32);
                    let dir = self.b.mark_f32(dir);
                    let na_b = self.m.ensure_libc_fn(
                        "nextafterf",
                        &[Ty::Float as i64, Ty::Float as i64],
                        Ty::Float as i64,
                        false,
                    );
                    let mut fp2 = FpMask::EMPTY;
                    fp2.set(0);
                    fp2.set(1);
                    let r = self.b.call_ext(na_b, alloc::vec![x, dir], fp2, true);
                    let mut w = ArgWidths::default();
                    w.set(0, 4);
                    w.set(1, 4);
                    self.b.set_call_arg_widths(r, w);
                    let r = self.b.mark_f32(r);
                    RVal::Scalar(r)
                } else {
                    let x = self.to_f64(*v0, *bt0);
                    let inf = self.f64_const(f64::INFINITY);
                    let ninf = self.f64_const(f64::NEG_INFINITY);
                    let dir_s = self.b.alloc_synthetic_local();
                    self.b.store_local(dir_s, inf, StoreKind::F64);
                    self.b.branch_nonzero(lt, nb, go);
                    self.b.switch_to(nb);
                    self.b.store_local(dir_s, ninf, StoreKind::F64);
                    self.b.jmp(go);
                    self.b.switch_to(go);
                    let dir = self.b.load_local(dir_s, LoadKind::F64);
                    let na_b = self.m.ensure_libc_fn(
                        "nextafter",
                        &[Ty::Double as i64, Ty::Double as i64],
                        Ty::Double as i64,
                        false,
                    );
                    let mut fp2 = FpMask::EMPTY;
                    fp2.set(0);
                    fp2.set(1);
                    let r = self.b.call_ext(na_b, alloc::vec![x, dir], fp2, true);
                    self.coerce_rval_base(RVal::Scalar(r), BaseType::REAL8, res_base)
                }
            }
            Spacing | Rrspacing => {
                let Some((RVal::Scalar(v0), bt0)) = arg0 else {
                    return RVal::Scalar(self.f64_const(0.0));
                };
                let f = self.to_f64(*v0, *bt0);
                let af = self.b.intrinsic(Intrinsic::Fabs as i64, alloc::vec![f]);
                let is_r4 = matches!(res_base, BaseType::Real(4));
                let (p, emin_m1, tiny_val) = if is_r4 {
                    (24i64, -126i64, f64::from(f32::MIN_POSITIVE))
                } else {
                    (53i64, -1022i64, f64::MIN_POSITIVE)
                };
                let res_s = self.b.alloc_synthetic_local();
                let zero_res = self.f64_const(if kind == Spacing { tiny_val } else { 0.0 });
                self.b.store_local(res_s, zero_res, StoreKind::F64);
                let zero = self.f64_const(0.0);
                let is_fin = self.emit_is_finite_f64(f);
                let fin_bb = self.b.new_block();
                let nonfin_bb = self.b.new_block();
                let nz_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(is_fin, fin_bb, nonfin_bb);
                self.b.switch_to(nonfin_bb);
                let nan_v = self.f64_const(f64::NAN);
                self.b.store_local(res_s, nan_v, StoreKind::F64);
                self.b.jmp(done_bb);
                self.b.switch_to(fin_bb);
                let nz = self.b.binop(BinOp::Fne, af, zero);
                self.b.branch_nonzero(nz, nz_bb, done_bb);
                self.b.switch_to(nz_bb);
                let (_, e64) = self.emit_frexp_f64(af);
                let (base_v, sh) = if kind == Spacing {
                    let raw_sh = self.b.binop_imm(BinOp::Sub, e64, p);
                    (self.f64_const(1.0), self.clamp_min_i64(raw_sh, emin_m1))
                } else {
                    let pv = self.b.imm(p);
                    (af, self.b.binop(BinOp::Sub, pv, e64))
                };
                let r = self.emit_ldexp_f64(base_v, sh);
                self.b.store_local(res_s, r, StoreKind::F64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
                let out = self.b.load_local(res_s, LoadKind::F64);
                self.coerce_rval_base(RVal::Scalar(out), BaseType::REAL8, res_base)
            }
            _ => RVal::Scalar(self.b.imm(0)),
        }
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
            &[Ty::Double as i64, Ty::LongLong as i64],
            Ty::Double as i64,
            false,
        );
        let mut fpm = FpMask::EMPTY;
        fpm.set(0);
        let frac = self.b.call_ext(frexp_b, alloc::vec![f, exp_p], fpm, true);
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
        self.b.call_ext(ldexp_b, alloc::vec![f, e], fpm, true)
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
        let r = self.b.call_ext(b_idx, alloc::vec![f], fpm, true);
        self.coerce_rval_base(RVal::Scalar(r), BaseType::REAL8, res_base)
    }

    // ---- Inquiry Intrinsics ----
}
