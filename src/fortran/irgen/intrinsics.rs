//! SSA lowering of Fortran 77/90 intrinsic functions (elemental math, bit ops,
//! character ops, inquiry intrinsics, and array transformational intrinsics).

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
use super::load_store_for_scalar;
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

enum OptMaskEval {
    Scalar(ValueId),
    Array {
        desc_ptr: ValueId,
        owned_buf: Option<(ValueId, bool)>,
        base: BaseType,
        nullable: bool,
    },
}

enum OptBndScalar {
    Char { ptr: ValueId, len: ValueId },
    Buf(ValueId),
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

    fn eval_optional_intrinsic_val(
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

    fn eval_scalar_intrinsic_arg(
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

    fn apply_scalar_intrinsic_opt(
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

    fn emit_is_finite_f64(&mut self, f: ValueId) -> ValueId {
        let diff = self.b.binop(BinOp::Fsub, f, f);
        let zero = self.f64_const(0.0);
        self.b.binop(BinOp::Feq, diff, zero)
    }

    fn emit_frexp_f64(&mut self, f: ValueId) -> (ValueId, ValueId) {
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

    fn emit_ldexp_f64(&mut self, f: ValueId, e: ValueId) -> ValueId {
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

    fn call_libm_unary(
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

    fn eval_allocated_or_associated(&mut self, args: &[Option<HirExpr>], is_assoc: bool) -> RVal {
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

    fn eval_associated_two_arg(&mut self, e: &HirExpr, tgt: &HirExpr) -> ValueId {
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

    fn eval_pointer_base_once(&mut self, e: &HirExpr) -> ValueId {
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

    fn eval_present(&mut self, args: &[Option<HirExpr>]) -> RVal {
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

    fn eval_len(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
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

    fn eval_size(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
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

    fn eval_shape(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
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

    fn compute_dim_bound(&mut self, lo: ValueId, ex: ValueId, is_upper: bool) -> ValueId {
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

    fn eval_bound(&mut self, args: &[Option<HirExpr>], is_upper: bool, res_ty: &FType) -> RVal {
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

    fn eval_rank(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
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

    fn eval_storage_size(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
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

    fn make_1d_desc_dyn(&mut self, buf: ValueId, count: ValueId, esz_v: ValueId) -> RVal {
        let one = self.b.imm(1);
        let dptr = self.alloc_contiguous_desc(buf, esz_v, &[(one, count)]);
        RVal::Array {
            desc_ptr: dptr,
            owned_buf: Some(buf),
        }
    }

    fn make_1d_desc(&mut self, buf: ValueId, count: ValueId, esz: i64) -> RVal {
        let esz_v = self.b.imm(esz);
        self.make_1d_desc_dyn(buf, count, esz_v)
    }

    // ---- Array Transformational Intrinsics ----

    /// Split each rank-`rank` vector in `axes` at runtime 1-based dimension `dim_v`,
    /// returning `(selected_per_axis, remaining_out_rank_per_axis)`.
    fn split_axes_along_dim(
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
    fn emit_masked_lane_loop(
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
    fn emit_dim_reduction_nd(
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

    fn eval_array_reduction(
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

    fn init_reduction_acc(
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

    fn accum_reduction_elem(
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
    fn emit_extloc_step(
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

    fn eval_array_extloc(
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

    fn eval_logical_reduction(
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

    fn eval_dot_product(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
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

    fn eval_matmul(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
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

    fn eval_transpose(&mut self, args: &[Option<HirExpr>], _res_ty: &FType) -> RVal {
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

    fn eval_pack(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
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

    fn eval_unpack(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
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

    fn eval_spread(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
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

    fn eval_reshape(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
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
    fn emit_shift_nd(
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

    fn eval_cshift(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
        self.eval_shift_common(args, res_ty, false)
    }

    fn eval_eoshift(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
        self.eval_shift_common(args, res_ty, true)
    }

    fn eval_shift_common(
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

    fn eval_transfer(&mut self, args: &[Option<HirExpr>], res_ty: &FType) -> RVal {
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
            let buf = self.emit_calloc(dst_bytes);
            let copy_sz = self.min_i64(src_bytes, dst_bytes);
            self.emit_guarded_memcpy(buf, src_ptr, copy_sz);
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
