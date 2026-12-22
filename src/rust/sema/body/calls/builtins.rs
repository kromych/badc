//! Builtin path-call lowering (`from_bits`, `size_of`, `transmute`, atomics, and intrinsics).

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn try_check_builtin_path_call(
        &mut self,
        segs: &[String],
        parent_ty_args: &[GenericArg],
        ty_args: &[GenericArg],
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        // Builtin `f32::from_bits(x)` / `f64::from_bits(x)` / `Self::from_bits(x)`.
        if segs.len() == 2
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && args.len() == 1
            && segs[1] == "from_bits"
            && let Some((int_ty, flt_ty)) = match segs[0].as_str() {
                "f32" => Some((TY_U32, TY_F32)),
                "f64" => Some((TY_U64, TY_F64)),
                "Self" => match self.self_ty {
                    Some(TY_F32) => Some((TY_U32, TY_F32)),
                    Some(TY_F64) => Some((TY_U64, TY_F64)),
                    _ => None,
                },
                _ => None,
            }
        {
            let ha = self.check_expr(&args[0], Some(int_ty))?;
            let ha = self.coerce_expr(ha, int_ty)?;
            return Ok(Some(HirExpr {
                kind: HirExprKind::BuiltinFloat {
                    op: BuiltinFloatOp::FromBits,
                    lhs: Box::new(ha),
                    rhs: None,
                },
                ty: flt_ty,
                span,
            }));
        }
        if segs.len() == 2
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && args.len() == 1
            && segs[1] == "to_bits"
            && let Some((int_ty, flt_ty)) = match segs[0].as_str() {
                "f32" => Some((TY_U32, TY_F32)),
                "f64" => Some((TY_U64, TY_F64)),
                "Self" => match self.self_ty {
                    Some(TY_F32) => Some((TY_U32, TY_F32)),
                    Some(TY_F64) => Some((TY_U64, TY_F64)),
                    _ => None,
                },
                _ => None,
            }
        {
            let ha = self.check_expr(&args[0], Some(flt_ty))?;
            let ha = self.coerce_expr(ha, flt_ty)?;
            return Ok(Some(HirExpr {
                kind: HirExprKind::BuiltinFloat {
                    op: BuiltinFloatOp::ToBits,
                    lhs: Box::new(ha),
                    rhs: None,
                },
                ty: int_ty,
                span,
            }));
        }

        // Builtin `size_of::<T>()` / `align_of::<T>()` / `needs_drop::<T>()` /
        // `zeroed::<T>()` / `null::<T>()` / `null_mut::<T>()` / `size_of_val(&x)` /
        // `align_of_val(&x)` / `transmute` / `transmute_copy`.
        if let Some(last) = segs.last()
            && parent_ty_args.is_empty()
        {
            let is_any_path = segs.len() == 1
                || segs
                    .iter()
                    .rev()
                    .skip(1)
                    .any(|s| s == "any" || s == "intrinsics");
            if is_any_path && last == "type_name" && ty_args.len() == 1 && args.is_empty() {
                let tid = self.sema.eval_generic_type_arg(
                    &ty_args[0],
                    self.mod_id,
                    self.self_ty,
                    span,
                )?;
                let str_ref = self.sema.types.intern_ref(false, TY_STR);
                return Ok(Some(HirExpr {
                    kind: HirExprKind::StrLit(self.sema.types.type_name(tid)),
                    ty: str_ref,
                    span,
                }));
            }
            if is_any_path && last == "type_name_of_val" && args.len() == 1 {
                let ha = self.check_expr(&args[0], None)?;
                let inner = self.sema.types.deref_inner(ha.ty).unwrap_or(ha.ty);
                let str_ref = self.sema.types.intern_ref(false, TY_STR);
                let name = self.sema.types.type_name(inner);
                return Ok(Some(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: Box::new(HirBlock {
                            stmts: vec![HirStmt::Expr { expr: ha, span }],
                            tail: Some(Box::new(HirExpr {
                                kind: HirExprKind::StrLit(name),
                                ty: str_ref,
                                span,
                            })),
                            ty: str_ref,
                            span,
                        }),
                    },
                    ty: str_ref,
                    span,
                }));
            }
            if segs.len() >= 2
                && segs[segs.len() - 2] == "TypeId"
                && last == "of"
                && ty_args.len() == 1
                && args.is_empty()
                && let Some(type_id_ty) = self.sema.resolve_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("any"),
                        String::from("TypeId"),
                    ],
                    self.mod_id,
                    None,
                )
            {
                let tid = self.sema.eval_generic_type_arg(
                    &ty_args[0],
                    self.mod_id,
                    self.self_ty,
                    span,
                )?;
                return Ok(Some(HirExpr {
                    kind: HirExprKind::StructInit {
                        fields: vec![(
                            0,
                            HirExpr {
                                kind: HirExprKind::IntLit(i128::from(tid.0)),
                                ty: TY_U64,
                                span,
                            },
                        )],
                    },
                    ty: type_id_ty,
                    span,
                }));
            }
            let is_user_from_raw_parts = segs.len() == 1
                && (last == "from_raw_parts" || last == "from_raw_parts_mut")
                && (self
                    .sema
                    .resolve_generic_fn_path(segs, self.mod_id)
                    .is_some_and(|gfid| {
                        !self
                            .sema
                            .is_in_core_module(self.sema.generic_fns[gfid.0 as usize].mod_id)
                    })
                    || self
                        .sema
                        .resolve_fn_path(segs, self.mod_id, self.self_ty)
                        .is_some_and(|fid| {
                            !self.sema.fn_sigs[fid.0 as usize]
                                .link_name
                                .starts_with("__rs_core__")
                        }));
            let is_core_mem_or_ptr_path = (segs.len() == 1 && !is_user_from_raw_parts)
                || segs
                    .iter()
                    .rev()
                    .skip(1)
                    .any(|s| s == "mem" || s == "ptr" || s == "intrinsics" || s == "slice");
            if is_core_mem_or_ptr_path
                && (last == "from_raw_parts" || last == "from_raw_parts_mut")
                && args.len() == 2
            {
                let mutable = last == "from_raw_parts_mut";
                let exp_ptr = if ty_args.len() == 1 {
                    self.sema
                        .eval_generic_type_arg(&ty_args[0], self.mod_id, self.self_ty, span)
                        .ok()
                        .map(|el| self.sema.types.intern_ptr(mutable, el))
                } else {
                    expected.and_then(|e| {
                        let sl = self.sema.types.deref_inner(e)?;
                        if let TypeKind::Slice(el) = self.sema.types.get(sl) {
                            Some(self.sema.types.intern_ptr(mutable, *el))
                        } else {
                            None
                        }
                    })
                };
                let hp = self.check_expr(&args[0], exp_ptr)?;
                let hl = self.check_expr(&args[1], Some(TY_USIZE))?;
                let hl = self.coerce_expr(hl, TY_USIZE)?;
                let elem_ty = if ty_args.len() == 1 {
                    self.sema
                        .eval_generic_type_arg(&ty_args[0], self.mod_id, self.self_ty, span)?
                } else if let Some(inner) = self.sema.types.deref_inner(hp.ty) {
                    inner
                } else {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        "from_raw_parts requires a pointer first argument",
                    ));
                };
                let sl_ty = self.sema.types.intern_slice(elem_ty);
                let ref_ty = self.sema.types.intern_ref(mutable, sl_ty);
                return Ok(Some(HirExpr {
                    kind: HirExprKind::MakeSlice {
                        ptr: Box::new(hp),
                        len: Box::new(hl),
                    },
                    ty: ref_ty,
                    span,
                }));
            }
            if is_core_mem_or_ptr_path && last == "drop_in_place" && args.len() == 1 {
                let arg0 = self.check_expr(&args[0], None)?;
                let elem_ty = if ty_args.len() == 1 {
                    self.sema
                        .eval_generic_type_arg(&ty_args[0], self.mod_id, self.self_ty, span)?
                } else if let Some(inner) = self.sema.types.deref_inner(arg0.ty) {
                    inner
                } else {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        "drop_in_place requires a pointer argument",
                    ));
                };
                if let Some(dfid) = self.sema.get_or_create_drop_glue(elem_ty, span)? {
                    let ptr_ty = self.sema.types.intern_ptr(true, elem_ty);
                    let pexpr = if arg0.ty == ptr_ty {
                        arg0
                    } else {
                        HirExpr {
                            kind: HirExprKind::Cast {
                                expr: Box::new(arg0),
                            },
                            ty: ptr_ty,
                            span,
                        }
                    };
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::CallDirect {
                            callee: dfid,
                            args: vec![pexpr],
                        },
                        ty: TY_UNIT,
                        span,
                    }));
                }
                return Ok(Some(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: Box::new(HirBlock {
                            stmts: vec![HirStmt::Expr { expr: arg0, span }],
                            tail: None,
                            ty: TY_UNIT,
                            span,
                        }),
                    },
                    ty: TY_UNIT,
                    span,
                }));
            }
            if last == "spin_loop"
                && args.is_empty()
                && ty_args.is_empty()
                && let Some(core_mod) = self.sema.core_mod_id
                && let Some(&hint_mod) = self.sema.modules[core_mod].submodules.get("hint")
                && let Some(fid) = self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty)
                && self.sema.modules[hint_mod].fns.get("spin_loop") == Some(&fid)
            {
                return Ok(Some(HirExpr {
                    kind: HirExprKind::AtomicOp(Box::new(HirAtomicOpExpr {
                        op: HirAtomicOp::CpuRelax,
                        order: HirMemOrder::Relaxed,
                        ptr: None,
                        val: None,
                        val2: None,
                        elem_ty: TY_UNIT,
                    })),
                    ty: TY_UNIT,
                    span,
                }));
            }
            if last.starts_with("__atomic_")
                && let Some((aop, aord)) = parse_atomic_intrinsic(last)
            {
                match aop {
                    HirAtomicOp::Fence | HirAtomicOp::CompilerFence if args.is_empty() => {
                        return Ok(Some(HirExpr {
                            kind: HirExprKind::AtomicOp(Box::new(HirAtomicOpExpr {
                                op: aop,
                                order: aord,
                                ptr: None,
                                val: None,
                                val2: None,
                                elem_ty: TY_UNIT,
                            })),
                            ty: TY_UNIT,
                            span,
                        }));
                    }
                    HirAtomicOp::Load if args.len() == 1 => {
                        let ph = self.check_expr(&args[0], None)?;
                        if let TypeKind::Ptr { inner, .. } = *self.sema.types.get(ph.ty) {
                            return Ok(Some(HirExpr {
                                kind: HirExprKind::AtomicOp(Box::new(HirAtomicOpExpr {
                                    op: aop,
                                    order: aord,
                                    ptr: Some(Box::new(ph)),
                                    val: None,
                                    val2: None,
                                    elem_ty: inner,
                                })),
                                ty: inner,
                                span,
                            }));
                        }
                    }
                    HirAtomicOp::Store
                    | HirAtomicOp::Xchg
                    | HirAtomicOp::Add
                    | HirAtomicOp::Sub
                    | HirAtomicOp::And
                    | HirAtomicOp::Or
                    | HirAtomicOp::Xor
                        if args.len() == 2 =>
                    {
                        let ph = self.check_expr(&args[0], None)?;
                        if let TypeKind::Ptr { inner, .. } = *self.sema.types.get(ph.ty) {
                            let vh = self.check_expr(&args[1], Some(inner))?;
                            let vh = self.coerce_expr(vh, inner)?;
                            let rty = if aop == HirAtomicOp::Store {
                                TY_UNIT
                            } else {
                                inner
                            };
                            return Ok(Some(HirExpr {
                                kind: HirExprKind::AtomicOp(Box::new(HirAtomicOpExpr {
                                    op: aop,
                                    order: aord,
                                    ptr: Some(Box::new(ph)),
                                    val: Some(Box::new(vh)),
                                    val2: None,
                                    elem_ty: inner,
                                })),
                                ty: rty,
                                span,
                            }));
                        }
                    }
                    HirAtomicOp::Cas if args.len() == 3 => {
                        let ph = self.check_expr(&args[0], None)?;
                        if let TypeKind::Ptr { inner, .. } = *self.sema.types.get(ph.ty) {
                            let v1 = self.check_expr(&args[1], Some(inner))?;
                            let v1 = self.coerce_expr(v1, inner)?;
                            let v2 = self.check_expr(&args[2], Some(inner))?;
                            let v2 = self.coerce_expr(v2, inner)?;
                            return Ok(Some(HirExpr {
                                kind: HirExprKind::AtomicOp(Box::new(HirAtomicOpExpr {
                                    op: aop,
                                    order: aord,
                                    ptr: Some(Box::new(ph)),
                                    val: Some(Box::new(v1)),
                                    val2: Some(Box::new(v2)),
                                    elem_ty: inner,
                                })),
                                ty: inner,
                                span,
                            }));
                        }
                    }
                    _ => {}
                }
            }
            if (last == "write" || last == "write_unaligned" || last == "write_volatile")
                && args.len() == 2
                && ty_args.len() <= 1
                && let Some(core_mod) = self.sema.core_mod_id
                && let Some(&ptr_mod) = self.sema.modules[core_mod].submodules.get("ptr")
                && let Some(gid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                && self.sema.generic_fns[gid.0 as usize].mod_id == ptr_mod
            {
                let unaligned = last == "write_unaligned";
                let dst_needs_expected = ty_args.is_empty()
                    && (matches!(
                        &args[0].kind,
                        ExprKind::Cast { ty, .. } if type_expr_has_infer(ty)
                    ) || matches!(
                        &args[0].kind,
                        ExprKind::MethodCall(__mc) if { let MethodCallExpr {
                            method,
                            ty_args: mta,
                            ..
                        } = __mc.as_ref(); method == "cast" && mta.is_empty() }));
                if dst_needs_expected {
                    let val_hir = self.check_expr(&args[1], None)?;
                    let elem_ty = val_hir.ty;
                    let exp_ptr = self.sema.types.intern_ptr(true, elem_ty);
                    let dst_hir = self.check_expr(&args[0], Some(exp_ptr))?;
                    let dst_hir = self.coerce_expr(dst_hir, exp_ptr)?;
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::PtrWrite {
                            dst: Box::new(dst_hir),
                            val: Box::new(val_hir),
                            unaligned,
                        },
                        ty: TY_UNIT,
                        span,
                    }));
                }
                let exp_dst = if ty_args.len() == 1 {
                    let elem = self.sema.eval_generic_type_arg(
                        &ty_args[0],
                        self.mod_id,
                        self.self_ty,
                        span,
                    )?;
                    Some((elem, self.sema.types.intern_ptr(true, elem)))
                } else {
                    None
                };
                let dst_hir = self.check_expr(&args[0], exp_dst.map(|(_, p)| p))?;
                let dst_hir = if let Some((_, p)) = exp_dst {
                    self.coerce_expr(dst_hir, p)?
                } else {
                    dst_hir
                };
                let elem_ty = if let Some((el, _)) = exp_dst {
                    Some(el)
                } else if let TypeKind::Ptr { inner, .. } = *self.sema.types.get(dst_hir.ty) {
                    Some(inner)
                } else {
                    None
                };
                if let Some(el) = elem_ty {
                    let val_hir = self.check_expr(&args[1], Some(el))?;
                    let val_hir = self.coerce_expr(val_hir, el)?;
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::PtrWrite {
                            dst: Box::new(dst_hir),
                            val: Box::new(val_hir),
                            unaligned,
                        },
                        ty: TY_UNIT,
                        span,
                    }));
                }
            }
            if is_core_mem_or_ptr_path
                && (last == "size_of"
                    || last == "align_of"
                    || last == "needs_drop"
                    || last == "variant_count"
                    || last == "__is_bitwise_clone")
                && ty_args.len() == 1
                && args.is_empty()
            {
                let tid = self.sema.eval_generic_type_arg(
                    &ty_args[0],
                    self.mod_id,
                    self.self_ty,
                    span,
                )?;
                if last == "needs_drop" {
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::BoolLit(self.sema.type_needs_drop(tid)),
                        ty: TY_BOOL,
                        span,
                    }));
                }
                if last == "variant_count" {
                    let count = match self.sema.types.get(tid) {
                        TypeKind::Enum(e) => e.variants.len() as i128,
                        _ => 0,
                    };
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::IntLit(count),
                        ty: TY_USIZE,
                        span,
                    }));
                }
                if last == "__is_bitwise_clone" {
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::BoolLit(self.sema.type_is_bitwise_clone(tid)),
                        ty: TY_BOOL,
                        span,
                    }));
                }
                return Ok(Some(HirExpr {
                    kind: if last == "size_of" {
                        HirExprKind::SizeOf(tid)
                    } else {
                        HirExprKind::AlignOf(tid)
                    },
                    ty: TY_USIZE,
                    span,
                }));
            }
            if is_core_mem_or_ptr_path
                && matches!(
                    last.as_str(),
                    "size_of_val" | "align_of_val" | "size_of_val_raw" | "align_of_val_raw"
                )
                && args.len() == 1
            {
                let is_size = matches!(last.as_str(), "size_of_val" | "size_of_val_raw");
                let is_raw = matches!(last.as_str(), "size_of_val_raw" | "align_of_val_raw");
                let explicit_target = if let Some(GenericArg::Type(te)) = ty_args.first()
                    && !type_expr_has_infer(te)
                {
                    self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                } else {
                    None
                };
                let arg_expected = explicit_target.map(|t| {
                    if is_raw {
                        self.sema.types.intern_ptr(false, t)
                    } else {
                        self.sema.types.intern_ref(false, t)
                    }
                });
                let mut ha = self.check_expr(&args[0], arg_expected)?;
                if let Some(exp_ty) = arg_expected
                    && ha.ty != exp_ty
                {
                    ha = self.coerce_expr(ha, exp_ty)?;
                } else if let Some(GenericArg::Type(te)) = ty_args.first()
                    && type_expr_has_infer(te)
                    && !is_raw
                    && let Some(cur_inner) = self.sema.types.deref_inner(ha.ty)
                {
                    // e.g. `size_of_val::<Ack<_>>(&y)` where `y: Box<Ack<[u8]>>`
                    let mut cur = cur_inner;
                    for _ in 0..4 {
                        if self.resolve_partial_type_expr(te, cur).ok() == Some(cur) {
                            if cur != cur_inner {
                                let tgt = self.sema.types.intern_ref(false, cur);
                                if let Ok(coerced) = self.coerce_expr(ha.clone(), tgt) {
                                    ha = coerced;
                                }
                            }
                            break;
                        }
                        let next = self
                            .sema
                            .box_inner_ty(cur)
                            .or_else(|| self.sema.rc_inner_ty(cur))
                            .or_else(|| {
                                self.sema.core_trait_id("ops", "Deref").and_then(|dt| {
                                    self.sema.resolve_assoc_type(cur, Some(dt), "Target")
                                })
                            });
                        if let Some(nt) = next
                            && nt != cur
                        {
                            cur = nt;
                        } else {
                            break;
                        }
                    }
                }
                let inner = self.sema.types.deref_inner(ha.ty).unwrap_or(ha.ty);
                if let Some((prefix_size, prefix_align, packed_cap)) =
                    self.sema.types.dst_dyn_tail_layout(inner)
                {
                    let ptr_usize_ty = self.sema.types.intern_ptr(false, TY_USIZE);
                    let load_vt_word = |vt_expr: HirExpr, field_off: i128| -> HirExpr {
                        let addr_usize = HirExpr {
                            kind: HirExprKind::Binary {
                                op: BinOpKind::Add,
                                lhs: Box::new(vt_expr),
                                rhs: Box::new(HirExpr {
                                    kind: HirExprKind::IntLit(field_off),
                                    ty: TY_USIZE,
                                    span,
                                }),
                            },
                            ty: TY_USIZE,
                            span,
                        };
                        let ptr_e = HirExpr {
                            kind: HirExprKind::Cast {
                                expr: Box::new(addr_usize),
                            },
                            ty: ptr_usize_ty,
                            span,
                        };
                        HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(ptr_e),
                            },
                            ty: TY_USIZE,
                            span,
                        }
                    };
                    let vt_ptr = HirExpr {
                        kind: HirExprKind::SliceLen(Box::new(ha)),
                        ty: TY_USIZE,
                        span,
                    };
                    if prefix_size == 0 && prefix_align <= 1 && packed_cap.is_none() {
                        let field_off = if is_size { 8i128 } else { 16i128 };
                        return Ok(Some(load_vt_word(vt_ptr, field_off)));
                    }
                    let vt_lid =
                        self.alloc_local(String::from("__dst_vt"), TY_USIZE, false, false, span);
                    let va_lid =
                        self.alloc_local(String::from("__dst_va"), TY_USIZE, false, false, span);
                    let mk_local = |lid| HirExpr {
                        kind: HirExprKind::Local(lid),
                        ty: TY_USIZE,
                        span,
                    };
                    let mk_let = |lid, init| HirStmt::Let {
                        pat: Box::new(HirPat {
                            kind: HirPatKind::Binding {
                                local: lid,
                                by_ref: false,
                                subpat: None,
                            },
                            ty: TY_USIZE,
                            span,
                        }),
                        init: Some(Box::new(init)),
                        span,
                    };
                    let raw_va_expr = load_vt_word(mk_local(vt_lid), 16);
                    let eff_va_init = if let Some(cap) = packed_cap {
                        let rva_lid = self.alloc_local(
                            String::from("__dst_rva"),
                            TY_USIZE,
                            false,
                            false,
                            span,
                        );
                        let capped = HirExpr {
                            kind: HirExprKind::If {
                                cond: Box::new(HirExpr {
                                    kind: HirExprKind::Binary {
                                        op: BinOpKind::Gt,
                                        lhs: Box::new(mk_local(rva_lid)),
                                        rhs: Box::new(HirExpr {
                                            kind: HirExprKind::IntLit(cap as i128),
                                            ty: TY_USIZE,
                                            span,
                                        }),
                                    },
                                    ty: TY_BOOL,
                                    span,
                                }),
                                then_blk: Box::new(HirBlock {
                                    stmts: Vec::new(),
                                    tail: Some(Box::new(HirExpr {
                                        kind: HirExprKind::IntLit(cap as i128),
                                        ty: TY_USIZE,
                                        span,
                                    })),
                                    ty: TY_USIZE,
                                    span,
                                }),
                                else_expr: Some(Box::new(mk_local(rva_lid))),
                            },
                            ty: TY_USIZE,
                            span,
                        };
                        HirExpr {
                            kind: HirExprKind::Block {
                                label_id: None,
                                block: Box::new(HirBlock {
                                    stmts: vec![mk_let(rva_lid, raw_va_expr)],
                                    tail: Some(Box::new(capped)),
                                    ty: TY_USIZE,
                                    span,
                                }),
                            },
                            ty: TY_USIZE,
                            span,
                        }
                    } else {
                        raw_va_expr
                    };
                    let dyn_align_expr = HirExpr {
                        kind: HirExprKind::If {
                            cond: Box::new(HirExpr {
                                kind: HirExprKind::Binary {
                                    op: BinOpKind::Gt,
                                    lhs: Box::new(mk_local(va_lid)),
                                    rhs: Box::new(HirExpr {
                                        kind: HirExprKind::IntLit(prefix_align as i128),
                                        ty: TY_USIZE,
                                        span,
                                    }),
                                },
                                ty: TY_BOOL,
                                span,
                            }),
                            then_blk: Box::new(HirBlock {
                                stmts: Vec::new(),
                                tail: Some(Box::new(mk_local(va_lid))),
                                ty: TY_USIZE,
                                span,
                            }),
                            else_expr: Some(Box::new(HirExpr {
                                kind: HirExprKind::IntLit(prefix_align as i128),
                                ty: TY_USIZE,
                                span,
                            })),
                        },
                        ty: TY_USIZE,
                        span,
                    };
                    let mut stmts = vec![mk_let(vt_lid, vt_ptr), mk_let(va_lid, eff_va_init)];
                    let tail = if !is_size {
                        dyn_align_expr
                    } else {
                        let da_lid = self.alloc_local(
                            String::from("__dst_da"),
                            TY_USIZE,
                            false,
                            false,
                            span,
                        );
                        let vs_lid = self.alloc_local(
                            String::from("__dst_vs"),
                            TY_USIZE,
                            false,
                            false,
                            span,
                        );
                        stmts.push(mk_let(da_lid, dyn_align_expr));
                        stmts.push(mk_let(vs_lid, load_vt_word(mk_local(vt_lid), 8)));
                        let align_up_expr = |val: HirExpr, align: HirExpr| -> HirExpr {
                            let mask = HirExpr {
                                kind: HirExprKind::Binary {
                                    op: BinOpKind::Sub,
                                    lhs: Box::new(align),
                                    rhs: Box::new(HirExpr {
                                        kind: HirExprKind::IntLit(1),
                                        ty: TY_USIZE,
                                        span,
                                    }),
                                },
                                ty: TY_USIZE,
                                span,
                            };
                            let added = HirExpr {
                                kind: HirExprKind::Binary {
                                    op: BinOpKind::Add,
                                    lhs: Box::new(val),
                                    rhs: Box::new(mask.clone()),
                                },
                                ty: TY_USIZE,
                                span,
                            };
                            let not_mask = HirExpr {
                                kind: HirExprKind::Unary {
                                    op: UnaryOp::Not,
                                    expr: Box::new(mask),
                                },
                                ty: TY_USIZE,
                                span,
                            };
                            HirExpr {
                                kind: HirExprKind::Binary {
                                    op: BinOpKind::BitAnd,
                                    lhs: Box::new(added),
                                    rhs: Box::new(not_mask),
                                },
                                ty: TY_USIZE,
                                span,
                            }
                        };
                        let tail_off = align_up_expr(
                            HirExpr {
                                kind: HirExprKind::IntLit(prefix_size as i128),
                                ty: TY_USIZE,
                                span,
                            },
                            mk_local(va_lid),
                        );
                        let unaligned_total = HirExpr {
                            kind: HirExprKind::Binary {
                                op: BinOpKind::Add,
                                lhs: Box::new(tail_off),
                                rhs: Box::new(mk_local(vs_lid)),
                            },
                            ty: TY_USIZE,
                            span,
                        };
                        align_up_expr(unaligned_total, mk_local(da_lid))
                    };
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: Box::new(HirBlock {
                                stmts,
                                tail: Some(Box::new(tail)),
                                ty: TY_USIZE,
                                span,
                            }),
                        },
                        ty: TY_USIZE,
                        span,
                    }));
                }
                if is_size
                    && let Some((prefix_off, elem, outer_align)) =
                        self.sema.types.dst_slice_tail_layout(inner)
                {
                    let len_e = HirExpr {
                        kind: HirExprKind::SliceLen(Box::new(ha)),
                        ty: TY_USIZE,
                        span,
                    };
                    let tail_bytes = HirExpr {
                        kind: HirExprKind::Binary {
                            op: BinOpKind::Mul,
                            lhs: Box::new(len_e),
                            rhs: Box::new(HirExpr {
                                kind: HirExprKind::SizeOf(elem),
                                ty: TY_USIZE,
                                span,
                            }),
                        },
                        ty: TY_USIZE,
                        span,
                    };
                    if prefix_off == 0 && outer_align <= 1 {
                        return Ok(Some(tail_bytes));
                    }
                    let unaligned = if prefix_off == 0 {
                        tail_bytes
                    } else {
                        HirExpr {
                            kind: HirExprKind::Binary {
                                op: BinOpKind::Add,
                                lhs: Box::new(HirExpr {
                                    kind: HirExprKind::IntLit(prefix_off as i128),
                                    ty: TY_USIZE,
                                    span,
                                }),
                                rhs: Box::new(tail_bytes),
                            },
                            ty: TY_USIZE,
                            span,
                        }
                    };
                    if outer_align <= 1 || prefix_off == 0 {
                        return Ok(Some(unaligned));
                    }
                    let mask_u64 = outer_align - 1;
                    let bumped = HirExpr {
                        kind: HirExprKind::Binary {
                            op: BinOpKind::Add,
                            lhs: Box::new(unaligned),
                            rhs: Box::new(HirExpr {
                                kind: HirExprKind::IntLit(mask_u64 as i128),
                                ty: TY_USIZE,
                                span,
                            }),
                        },
                        ty: TY_USIZE,
                        span,
                    };
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Binary {
                            op: BinOpKind::BitAnd,
                            lhs: Box::new(bumped),
                            rhs: Box::new(HirExpr {
                                kind: HirExprKind::IntLit((!mask_u64) as i128),
                                ty: TY_USIZE,
                                span,
                            }),
                        },
                        ty: TY_USIZE,
                        span,
                    }));
                }
                let target_t = if let Some(elem) = self.sema.types.fat_ptr_elem(ha.ty) {
                    elem
                } else {
                    inner
                };
                return Ok(Some(HirExpr {
                    kind: if is_size {
                        HirExprKind::SizeOf(target_t)
                    } else {
                        HirExprKind::AlignOf(target_t)
                    },
                    ty: TY_USIZE,
                    span,
                }));
            }
            if is_core_mem_or_ptr_path
                && (last == "discriminant" || last == "discriminant_value")
                && args.len() == 1
            {
                let is_raw_val = last == "discriminant_value";
                let arg0 = self.check_expr(&args[0], None)?;
                let inner_ty = self.sema.types.deref_inner(arg0.ty).unwrap_or(arg0.ty);
                let disc_ty = if is_raw_val {
                    expected
                        .filter(|&e| self.sema.types.is_int(e))
                        .unwrap_or(TY_ISIZE)
                } else {
                    let disc_gid = self
                        .sema
                        .resolve_generic_type_path(
                            &[
                                String::new(),
                                String::from("core"),
                                String::from("mem"),
                                String::from("Discriminant"),
                            ],
                            self.mod_id,
                        )
                        .ok_or_else(|| {
                            RustError::new(Phase::Sema, span, "missing `core::mem::Discriminant`")
                        })?;
                    self.sema.instantiate_generic_type_mono(
                        disc_gid,
                        vec![MonoArg::Type(inner_ty)],
                        span,
                    )?
                };
                let tag_u64 = match self.sema.types.get(inner_ty).clone() {
                    TypeKind::Enum(et) => {
                        if let Some(niche) = et.niche {
                            let base_ptr = if niche.niche_offset == 0 {
                                arg0
                            } else {
                                let byte_ptr_ty = self.sema.types.intern_ptr(false, TY_U8);
                                let as_u8 = HirExpr {
                                    kind: HirExprKind::Cast {
                                        expr: Box::new(arg0),
                                    },
                                    ty: byte_ptr_ty,
                                    span,
                                };
                                HirExpr {
                                    kind: HirExprKind::Binary {
                                        op: BinOpKind::Add,
                                        lhs: Box::new(as_u8),
                                        rhs: Box::new(HirExpr {
                                            kind: HirExprKind::IntLit(i128::from(
                                                niche.niche_offset,
                                            )),
                                            ty: TY_USIZE,
                                            span,
                                        }),
                                    },
                                    ty: byte_ptr_ty,
                                    span,
                                }
                            };
                            let ptr_ty = self.sema.types.intern_ptr(false, niche.niche_ty);
                            let cast_ptr = HirExpr {
                                kind: HirExprKind::Cast {
                                    expr: Box::new(base_ptr),
                                },
                                ty: ptr_ty,
                                span,
                            };
                            let loaded = HirExpr {
                                kind: HirExprKind::Unary {
                                    op: UnaryOp::Deref,
                                    expr: Box::new(cast_ptr),
                                },
                                ty: niche.niche_ty,
                                span,
                            };
                            let is_none = HirExpr {
                                kind: HirExprKind::Binary {
                                    op: BinOpKind::Eq,
                                    lhs: Box::new(loaded),
                                    rhs: Box::new(HirExpr {
                                        kind: HirExprKind::IntLit(niche.niche_val),
                                        ty: niche.niche_ty,
                                        span,
                                    }),
                                },
                                ty: TY_BOOL,
                                span,
                            };
                            HirExpr {
                                kind: HirExprKind::If {
                                    cond: Box::new(is_none),
                                    then_blk: Box::new(HirBlock {
                                        stmts: Vec::new(),
                                        tail: Some(Box::new(HirExpr {
                                            kind: HirExprKind::IntLit(
                                                et.variants[niche.none_idx].discriminant,
                                            ),
                                            ty: TY_U64,
                                            span,
                                        })),
                                        ty: TY_U64,
                                        span,
                                    }),
                                    else_expr: Some(Box::new(HirExpr {
                                        kind: HirExprKind::IntLit(
                                            et.variants[niche.some_idx].discriminant,
                                        ),
                                        ty: TY_U64,
                                        span,
                                    })),
                                },
                                ty: TY_U64,
                                span,
                            }
                        } else if et.tag_ty == TY_UNIT {
                            HirExpr {
                                kind: HirExprKind::IntLit(
                                    et.variants.first().map_or(0, |v| v.discriminant),
                                ),
                                ty: TY_U64,
                                span,
                            }
                        } else {
                            let tag_ty = et.tag_ty;
                            let ptr_ty = self.sema.types.intern_ptr(false, tag_ty);
                            let cast_ptr = HirExpr {
                                kind: HirExprKind::Cast {
                                    expr: Box::new(arg0),
                                },
                                ty: ptr_ty,
                                span,
                            };
                            let loaded_tag = HirExpr {
                                kind: HirExprKind::Unary {
                                    op: UnaryOp::Deref,
                                    expr: Box::new(cast_ptr),
                                },
                                ty: tag_ty,
                                span,
                            };
                            HirExpr {
                                kind: HirExprKind::Cast {
                                    expr: Box::new(loaded_tag),
                                },
                                ty: TY_U64,
                                span,
                            }
                        }
                    }
                    _ => HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: Box::new(HirBlock {
                                stmts: vec![HirStmt::Expr { expr: arg0, span }],
                                tail: Some(Box::new(HirExpr {
                                    kind: HirExprKind::IntLit(0),
                                    ty: TY_U64,
                                    span,
                                })),
                                ty: TY_U64,
                                span,
                            }),
                        },
                        ty: TY_U64,
                        span,
                    },
                };
                if is_raw_val {
                    return Ok(Some(if disc_ty == TY_U64 {
                        tag_u64
                    } else {
                        HirExpr {
                            kind: HirExprKind::Cast {
                                expr: Box::new(tag_u64),
                            },
                            ty: disc_ty,
                            span,
                        }
                    }));
                }
                let pd_ty = match self.sema.types.get(disc_ty) {
                    TypeKind::Struct(st) if st.fields.len() >= 2 => st.fields[1].ty,
                    _ => TY_UNIT,
                };
                return Ok(Some(HirExpr {
                    kind: HirExprKind::StructInit {
                        fields: vec![
                            (0, tag_u64),
                            (
                                1,
                                HirExpr {
                                    kind: HirExprKind::StructInit { fields: Vec::new() },
                                    ty: pd_ty,
                                    span,
                                },
                            ),
                        ],
                    },
                    ty: disc_ty,
                    span,
                }));
            }
            if is_core_mem_or_ptr_path
                && matches!(last.as_str(), "zeroed" | "conjure_zst")
                && args.is_empty()
            {
                let tid = if ty_args.len() == 1 {
                    Some(self.sema.eval_generic_type_arg(
                        &ty_args[0],
                        self.mod_id,
                        self.self_ty,
                        span,
                    )?)
                } else {
                    expected
                };
                if let Some(tid) = tid {
                    let sz = self.sema.types.size_of(tid) as usize;
                    let al = self.sema.types.align_of(tid).max(1) as usize;
                    let kind = if sz == 0 {
                        HirExprKind::Unit
                    } else if self.sema.types.is_int(tid)
                        || matches!(
                            self.sema.types.get(tid),
                            TypeKind::Ptr { .. } | TypeKind::Ref { .. } | TypeKind::FnPtr(_)
                        ) && !self.sema.types.is_fat_ptr(tid)
                    {
                        HirExprKind::IntLit(0)
                    } else if tid == TY_BOOL {
                        HirExprKind::BoolLit(false)
                    } else if tid == TY_CHAR {
                        HirExprKind::CharLit(0)
                    } else if self.sema.types.is_float(tid) {
                        HirExprKind::FloatLit(0.0)
                    } else {
                        HirExprKind::ConstBytes(Box::new(HirConstBytes {
                            bytes: vec![0u8; sz],
                            align: al,
                            relocs: Vec::new(),
                        }))
                    };
                    return Ok(Some(HirExpr {
                        kind,
                        ty: tid,
                        span,
                    }));
                }
            }
            if is_core_mem_or_ptr_path && (last == "null" || last == "null_mut") && args.is_empty()
            {
                let inner = if ty_args.len() == 1 {
                    Some(self.sema.eval_generic_type_arg(
                        &ty_args[0],
                        self.mod_id,
                        self.self_ty,
                        span,
                    )?)
                } else {
                    expected.and_then(|e| self.sema.types.deref_inner(e))
                };
                if let Some(inner) = inner {
                    let pty = self.sema.types.intern_ptr(last == "null_mut", inner);
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::IntLit(0),
                        ty: pty,
                        span,
                    }));
                }
            }
            if is_core_mem_or_ptr_path && last == "transmute" && args.len() == 1 {
                let (src_hint, dst_ty) = match ty_args.len() {
                    2 => {
                        let s = if matches!(
                            &ty_args[0],
                            GenericArg::Type(te) if type_expr_has_infer(te)
                        ) {
                            None
                        } else {
                            Some(self.sema.eval_generic_type_arg(
                                &ty_args[0],
                                self.mod_id,
                                self.self_ty,
                                span,
                            )?)
                        };
                        let d = if let GenericArg::Type(te) = &ty_args[1]
                            && type_expr_has_infer(te)
                        {
                            expected.and_then(|exp| {
                                self.resolve_partial_type_expr(te, exp).ok().or(Some(exp))
                            })
                        } else {
                            Some(self.sema.eval_generic_type_arg(
                                &ty_args[1],
                                self.mod_id,
                                self.self_ty,
                                span,
                            )?)
                        };
                        (s, d)
                    }
                    0 => (None, expected),
                    _ => (None, None),
                };
                if let Some(dst) = dst_ty {
                    let ha = self.check_expr(&args[0], src_hint)?;
                    let ha = if let Some(s) = src_hint {
                        self.coerce_expr(ha, s)?
                    } else {
                        ha
                    };
                    if ha.ty == dst {
                        return Ok(Some(ha));
                    }
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Transmute(Box::new(ha)),
                        ty: dst,
                        span,
                    }));
                }
            }
        }
        Ok(None)
    }
}

fn parse_atomic_intrinsic(name: &str) -> Option<(HirAtomicOp, HirMemOrder)> {
    if name == "__atomic_compiler_fence" {
        return Some((HirAtomicOp::CompilerFence, HirMemOrder::SeqCst));
    }
    let rest = name.strip_prefix("__atomic_")?;
    let (op_s, ord_s) = rest.rsplit_once('_')?;
    let ord = match ord_s {
        "relaxed" => HirMemOrder::Relaxed,
        "acquire" => HirMemOrder::Acquire,
        "release" => HirMemOrder::Release,
        "acqrel" => HirMemOrder::AcqRel,
        "seqcst" => HirMemOrder::SeqCst,
        _ => return None,
    };
    let op = match op_s {
        "load" => HirAtomicOp::Load,
        "store" => HirAtomicOp::Store,
        "xchg" => HirAtomicOp::Xchg,
        "add" => HirAtomicOp::Add,
        "sub" => HirAtomicOp::Sub,
        "and" => HirAtomicOp::And,
        "or" => HirAtomicOp::Or,
        "xor" => HirAtomicOp::Xor,
        "cas" => HirAtomicOp::Cas,
        "fence" => HirAtomicOp::Fence,
        _ => return None,
    };
    Some((op, ord))
}
