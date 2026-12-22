//! Call-expression dispatch and concrete/generic tuple constructor checking.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::sema::Sema;
use crate::rust::sema::generics::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::BodyChecker;
use super::ast_util::{
    is_untyped_float_expr, is_untyped_int_expr, is_untyped_num_lit, is_var_path,
    type_expr_has_infer,
};

mod builtins;
mod path_assoc;
mod path_direct;
mod path_trait;
mod qualified;

impl<'a> BodyChecker<'a> {
    pub(super) fn check_call_expr(
        &mut self,
        callee: &Expr,
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        // Qualified path call: `<Self as Trait>::method(args)` or `<T>::method(args)`.
        if let ExprKind::QualifiedPath(__qe) = &callee.kind
            && let QualifiedPathExpr {
                self_ty: qself,
                trait_path,
                trait_args,
                item,
                ty_args,
            } = __qe.as_ref()
        {
            return self.check_qualified_path_call(
                qself,
                trait_path.as_deref(),
                trait_args,
                item,
                ty_args,
                callee.span,
                args,
                expected,
                span,
            );
        }

        if let ExprKind::Path { segs, args: __pa } = &callee.kind {
            let parent_ty_args = __pa.parent_ty_args();
            let ty_args = __pa.ty_args();
            if let Some(res) = self.try_check_builtin_path_call(
                segs,
                parent_ty_args,
                ty_args,
                args,
                expected,
                span,
            )? {
                return Ok(res);
            }

            // Concrete tuple enum variant constructor: `Shape::Circle(r)` or `Some(x)`.
            if parent_ty_args.is_empty()
                && ty_args.is_empty()
                && let Some((enum_ty, v_idx)) =
                    self.sema
                        .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                && matches!(
                    self.sema.types.get(enum_ty),
                    TypeKind::Enum(en) if !en.variants[v_idx].fields.is_empty()
                )
            {
                return self.check_tuple_enum_variant_init(enum_ty, v_idx, args, span);
            }

            // Generic tuple enum variant constructor: `Option::<i32>::Some(42)`, `Option::Some(42)`, `Some(42)`.
            if let Some((gid, v_idx)) = self
                .sema
                .resolve_generic_enum_variant_path(segs, self.mod_id)
                && !matches!(
                    &self.sema.generic_types[gid.0 as usize].kind,
                    GenericTypeKind::Enum(ed) if matches!(ed.variants[v_idx].kind, StructKind::Unit)
                )
            {
                let explicit = if !parent_ty_args.is_empty() {
                    parent_ty_args
                } else {
                    ty_args
                };
                let (eff_gid, alias_gid, prefilled, eff_explicit): (
                    GenericTypeId,
                    Option<GenericTypeId>,
                    Vec<Option<MonoArg>>,
                    &[GenericArg],
                ) = if segs.len() >= 2
                    && let Some(raw_gid) = self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                    && matches!(
                        self.sema.generic_types[raw_gid.0 as usize].kind,
                        GenericTypeKind::Alias(_)
                    ) {
                    let (ug, pf) =
                        self.unwrap_generic_type_alias_with_args(raw_gid, explicit, span)?;
                    (ug, Some(raw_gid), pf, &[])
                } else {
                    (gid, None, Vec::new(), explicit)
                };
                return self.check_generic_tuple_enum_init(
                    eff_gid,
                    alias_gid,
                    v_idx,
                    eff_explicit,
                    &prefilled,
                    args,
                    expected,
                    span,
                );
            }

            // Concrete tuple struct constructor: `Pair(1, 2)`.
            if parent_ty_args.is_empty()
                && ty_args.is_empty()
                && let Some(st_ty) = self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                && matches!(self.sema.types.get(st_ty), TypeKind::Struct(s) if s.is_tuple)
            {
                return self.check_tuple_struct_init(st_ty, args, span);
            }

            // Generic tuple struct constructor: `Wrapper::<i32>(42)`, `Wrapper(42)`,
            // or through a generic type alias like `type OutlivesClause<'tcx, T> = ir::OutlivesClause<TyCtxt<'tcx>, T>`.
            if parent_ty_args.is_empty()
                && let Some(raw_gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
            {
                let (eff_gid, prefilled, eff_explicit): (
                    GenericTypeId,
                    Vec<Option<MonoArg>>,
                    &[GenericArg],
                ) = if matches!(
                    self.sema.generic_types[raw_gid.0 as usize].kind,
                    GenericTypeKind::Alias(_)
                ) {
                    let (ug, pf) =
                        self.unwrap_generic_type_alias_with_args(raw_gid, ty_args, span)?;
                    (ug, pf, &[])
                } else {
                    (raw_gid, Vec::new(), ty_args)
                };
                if matches!(
                    self.sema.generic_types[eff_gid.0 as usize].kind,
                    GenericTypeKind::Struct(StructDecl {
                        kind: StructKind::Tuple(_),
                        ..
                    })
                ) {
                    return self.check_generic_tuple_struct_init(
                        eff_gid,
                        eff_explicit,
                        &prefilled,
                        args,
                        expected,
                        span,
                    );
                }
            }

            // Direct call to defined function / associated fn (unless shadowed by a local/captured var).
            let shadowed_local = segs.len() == 1
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
                && self.has_capturable_var(&segs[0]);
            if !shadowed_local {
                if let Some(res) = self.try_check_direct_path_call(
                    segs,
                    parent_ty_args,
                    ty_args,
                    callee.span,
                    args,
                    expected,
                    span,
                )? {
                    return Ok(res);
                }
                if let Some(res) = self.try_check_ufcs_trait_call(
                    segs,
                    parent_ty_args,
                    ty_args,
                    args,
                    expected,
                    span,
                )? {
                    return Ok(res);
                }
                if let Some(res) = self.try_check_generic_assoc_path_call(
                    segs,
                    parent_ty_args,
                    ty_args,
                    args,
                    expected,
                    span,
                )? {
                    return Ok(res);
                }

                // Extern function.
                if parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && let Some(eid) = self.sema.resolve_extern_fn_path(segs, self.mod_id)
                {
                    let sig = self.sema.extern_fns[eid.0 as usize].clone();
                    if (!sig.is_variadic && args.len() != sig.params.len())
                        || (sig.is_variadic && args.len() < sig.params.len())
                    {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "extern function `{}` expects {} arguments, found {}",
                                sig.name,
                                sig.params.len(),
                                args.len()
                            ),
                        ));
                    }
                    let mut hargs = Vec::with_capacity(args.len());
                    for (i, a) in args.iter().enumerate() {
                        let pt = sig.params.get(i).copied();
                        let ha = self.check_expr(a, pt)?;
                        let ha = if let Some(t) = pt {
                            self.coerce_expr(ha, t)?
                        } else {
                            ha
                        };
                        hargs.push(ha);
                    }
                    return Ok(HirExpr {
                        kind: HirExprKind::CallExtern {
                            callee: eid,
                            args: hargs,
                        },
                        ty: sig.ret,
                        span,
                    });
                }
            }
        }

        // Indirect call through a closure, `dyn Fn`, or function pointer expression.
        // For immediately-invoked closures `(|x| ...)(arg)`, seed param types from `args`.
        let prev_csig = self.expected_closure_sig.clone();
        let adapt_nom_arg0 = |this: &Self, arg_ty: TypeId| -> TypeId {
            if args.len() == 1
                && let Some(exp_ty) = expected
                && let TypeKind::Enum(et) = this.sema.types.get(exp_ty)
                && let Some(ok_v) = et
                    .variants
                    .iter()
                    .find(|v| v.name == "Ok" && v.fields.len() == 1)
                && let TypeKind::Tuple(tt) = this.sema.types.get(ok_v.fields[0].ty)
                && tt.elems.len() == 2
            {
                let exp_i = tt.elems[0];
                if let (
                    TypeKind::Ref {
                        mutable: false,
                        inner: ai,
                    },
                    TypeKind::Ref {
                        mutable: false,
                        inner: ei,
                    },
                ) = (this.sema.types.get(arg_ty), this.sema.types.get(exp_i))
                {
                    if this.sema.is_string_ty(*ai)
                        && matches!(this.sema.types.get(*ei), TypeKind::Str)
                    {
                        return exp_i;
                    }
                    if let (Some(ve), TypeKind::Slice(se)) =
                        (this.sema.vec_elem_ty(*ai), this.sema.types.get(*ei))
                        && ve == *se
                    {
                        return exp_i;
                    }
                }
            }
            arg_ty
        };
        if let ExprKind::Closure { params, .. } = &callee.kind
            && params.len() == args.len()
            && (params
                .iter()
                .any(|p| p.ty.as_ref().is_none_or(type_expr_has_infer))
                || expected.is_some())
        {
            let mut inferred = Vec::with_capacity(args.len());
            let mut ok = true;
            for (p, a) in params.iter().zip(args.iter()) {
                if let Some(pt) = &p.ty
                    && !type_expr_has_infer(pt)
                    && let Ok(t) = self.sema.resolve_type(pt, self.mod_id, self.self_ty)
                {
                    inferred.push(t);
                } else if let Some(t) = self.quick_infer_expr_ty(a) {
                    inferred.push(adapt_nom_arg0(self, t));
                } else if is_untyped_int_expr(a) {
                    inferred.push(TY_I32);
                } else if is_untyped_float_expr(a) {
                    inferred.push(TY_F64);
                } else {
                    ok = false;
                    break;
                }
            }
            if ok {
                self.expected_closure_sig = Some((inferred, expected));
            }
        } else if (matches!(callee.kind, ExprKind::Call { .. }) && expected.is_some())
            || (matches!(callee.kind, ExprKind::MethodCall(_))
                && (expected.is_some() || !args.is_empty()))
            || matches!(
                &callee.kind,
                ExprKind::Try(inner)
                    if (matches!(inner.kind, ExprKind::MethodCall(_) | ExprKind::Call { .. })
                        && (expected.is_some() || !args.is_empty()))
            )
            || matches!(
                callee.kind,
                ExprKind::If { .. } | ExprKind::Match { .. } | ExprKind::Block { .. }
            )
        {
            let mut inferred = Vec::with_capacity(args.len());
            let mut ok = true;
            for a in args {
                if let Some(t) = self.quick_infer_expr_ty(a) {
                    inferred.push(adapt_nom_arg0(self, t));
                } else {
                    ok = false;
                    break;
                }
            }
            if ok {
                self.expected_closure_sig = Some((inferred, expected));
            }
        }
        let callee_exp = if matches!(
            callee.kind,
            ExprKind::If { .. }
                | ExprKind::Match { .. }
                | ExprKind::Block { .. }
                | ExprKind::Call { .. }
        ) && let Some(ret_ty) = expected
        {
            let mut arg_tys = Vec::with_capacity(args.len());
            let mut all_known = true;
            for a in args {
                if let Some(t) = self.quick_infer_expr_ty(a) {
                    arg_tys.push(adapt_nom_arg0(self, t));
                } else {
                    all_known = false;
                    break;
                }
            }
            all_known.then(|| {
                self.sema.types.intern_fn_ptr(FnPtrType {
                    params: arg_tys,
                    ret: ret_ty,
                    is_c_abi: false,
                    is_variadic: false,
                })
            })
        } else {
            None
        };
        let hcallee_res = self.check_expr(callee, callee_exp);
        self.expected_closure_sig = prev_csig;
        let mut hcallee = hcallee_res?;
        if let Some(box_in) = self.sema.box_inner_ty(hcallee.ty)
            && !self.sema.types.is_unsized(box_in)
        {
            let ptr_ty = self.sema.types.intern_ptr(true, box_in);
            let pexpr = HirExpr {
                kind: HirExprKind::Field {
                    base: Box::new(hcallee),
                    field_idx: 0,
                    offset: 0,
                    is_packed: false,
                },
                ty: ptr_ty,
                span: callee.span,
            };
            hcallee = HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(pexpr),
                },
                ty: box_in,
                span: callee.span,
            };
        }
        if !self.sema.closures.contains_key(&hcallee.ty)
            && let TypeKind::Struct(st) = self.sema.types.get(hcallee.ty).clone()
            && st.is_tuple
            && st.fields.len() == 1
            && {
                let mut f0 = st.fields[0].ty;
                for _ in 0..4 {
                    if let Some(d) = self
                        .sema
                        .types
                        .deref_inner(f0)
                        .or_else(|| self.sema.box_inner_ty(f0))
                        .or_else(|| self.sema.rc_inner_ty(f0))
                    {
                        f0 = d;
                    } else {
                        break;
                    }
                }
                self.sema.closures.contains_key(&f0)
                    || matches!(self.sema.types.get(f0), TypeKind::FnPtr(_))
                    || self.sema.dyn_trait_has_fn_supertrait(f0)
            }
        {
            hcallee = HirExpr {
                kind: HirExprKind::Field {
                    base: Box::new(hcallee),
                    field_idx: 0,
                    offset: st.fields[0].offset,
                    is_packed: false,
                },
                ty: st.fields[0].ty,
                span: callee.span,
            };
        }
        if let Some(res) = self.try_emit_closure_call(hcallee.clone(), args, span)? {
            return Ok(res);
        }
        if let Some((dyn_recv, dyn_ty)) = self.peel_to_dyn_ref(hcallee.clone())
            && let TypeKind::DynTrait(dt) = self.sema.types.get(dyn_ty).clone()
            && let Some((fparams, fret, is_fn_once, call_slot)) = if let Some((fp, fr)) = dt.fn_sig
            {
                Some((fp, fr, dt.name.rsplit("::").next() == Some("FnOnce"), 0))
            } else {
                self.sema
                    .dyn_trait_supertrait_fn_sig(dyn_ty)
                    .map(|(fp, fr, fo)| {
                        let slot = self
                            .sema
                            .dyn_vtable_slots(dyn_ty)
                            .iter()
                            .position(|(t, m, _)| t.is_none() && m == "call")
                            .unwrap_or(0);
                        (fp, fr, fo, slot)
                    })
            }
        {
            if args.len() != fparams.len() {
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!("expected {} arguments, found {}", fparams.len(), args.len()),
                ));
            }
            let mut hargs = Vec::with_capacity(args.len());
            for (a, &pt) in args.iter().zip(fparams.iter()) {
                let ha = self.check_expr(a, Some(pt))?;
                hargs.push(self.coerce_expr(ha, pt)?);
            }
            let recv = if is_fn_once && self.sema.box_inner_ty(hcallee.ty).is_some() {
                hcallee
            } else {
                dyn_recv
            };
            return Ok(HirExpr {
                kind: HirExprKind::DynMethodCall(Box::new(HirDynMethodCall {
                    receiver: Box::new(recv),
                    slot: call_slot,
                    args: hargs,
                    self_param_ty: TY_USIZE,
                    param_tys: fparams,
                    ret_ty: fret,
                })),
                ty: fret,
                span,
            });
        }
        while let TypeKind::Ref { inner, .. } = self.sema.types.get(hcallee.ty).clone() {
            let mut probe = inner;
            while let TypeKind::Ref { inner: ni, .. } = self.sema.types.get(probe) {
                probe = *ni;
            }
            if matches!(self.sema.types.get(probe), TypeKind::FnPtr(_)) {
                hcallee = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(hcallee),
                    },
                    ty: inner,
                    span: callee.span,
                };
            } else {
                break;
            }
        }
        if !matches!(self.sema.types.get(hcallee.ty), TypeKind::FnPtr(_))
            && let Some(rc_in) = self.sema.rc_inner_ty(hcallee.ty)
            && matches!(self.sema.types.get(rc_in), TypeKind::FnPtr(_))
        {
            let dref_call = self.check_method_call_on_hir(
                hcallee,
                callee.span,
                "deref",
                &[],
                &[],
                None,
                callee.span,
                0,
            )?;
            hcallee = HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(dref_call),
                },
                ty: rc_in,
                span: callee.span,
            };
        }
        if !matches!(self.sema.types.get(hcallee.ty), TypeKind::FnPtr(_)) {
            let mut deref_cand = self.try_call_deref_trait(hcallee.clone(), false, callee.span)?;
            if deref_cand.is_none()
                && let TypeKind::Ref { inner, .. } = self.sema.types.get(hcallee.ty).clone()
                && !matches!(
                    self.sema.types.get(inner),
                    TypeKind::FnPtr(_) | TypeKind::DynTrait(_)
                )
            {
                let derefed = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(hcallee.clone()),
                    },
                    ty: inner,
                    span: callee.span,
                };
                deref_cand = self.try_call_deref_trait(derefed, false, callee.span)?;
            }
            if let Some((dref_call, target_ty)) = deref_cand {
                if matches!(self.sema.types.get(target_ty), TypeKind::FnPtr(_)) {
                    hcallee = HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(dref_call),
                        },
                        ty: target_ty,
                        span: callee.span,
                    };
                } else if let TypeKind::DynTrait(dt) = self.sema.types.get(target_ty).clone()
                    && let Some((fparams, fret)) = dt.fn_sig
                {
                    if args.len() != fparams.len() {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!("expected {} arguments, found {}", fparams.len(), args.len()),
                        ));
                    }
                    let mut hargs = Vec::with_capacity(args.len());
                    for (a, &pt) in args.iter().zip(fparams.iter()) {
                        let ha = self.check_expr(a, Some(pt))?;
                        hargs.push(self.coerce_expr(ha, pt)?);
                    }
                    return Ok(HirExpr {
                        kind: HirExprKind::DynMethodCall(Box::new(HirDynMethodCall {
                            receiver: Box::new(dref_call),
                            slot: 0,
                            args: hargs,
                            self_param_ty: TY_USIZE,
                            param_tys: fparams,
                            ret_ty: fret,
                        })),
                        ty: fret,
                        span,
                    });
                }
            }
        }
        let TypeKind::FnPtr(fp) = self.sema.types.get(hcallee.ty).clone() else {
            return Err(RustError::new(
                Phase::Sema,
                callee.span,
                format!(
                    "expected function, found `{}`",
                    self.sema.types.type_name(hcallee.ty)
                ),
            ));
        };
        if (!fp.is_variadic && args.len() != fp.params.len())
            || (fp.is_variadic && args.len() < fp.params.len())
        {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "expected {} arguments, found {}",
                    fp.params.len(),
                    args.len()
                ),
            ));
        }
        let mut hargs = Vec::with_capacity(args.len());
        for (i, a) in args.iter().enumerate() {
            let pt = fp.params.get(i).copied();
            let ha = self.check_expr(a, pt)?;
            let ha = if let Some(t) = pt {
                self.coerce_expr(ha, t)?
            } else {
                ha
            };
            hargs.push(ha);
        }
        Ok(HirExpr {
            kind: HirExprKind::CallIndirect(Box::new(HirCallIndirect {
                callee: Box::new(hcallee),
                args: hargs,
            })),
            ty: fp.ret,
            span,
        })
    }

    fn call_concrete_fn(
        &mut self,
        fid: FnId,
        args: &[Expr],
        span: Span,
    ) -> Result<HirExpr, RustError> {
        self.sema.ensure_rpit_fn_checked(fid)?;
        let sig = self.sema.fn_sigs[fid.0 as usize].clone();
        if args.len() != sig.params.len() {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "function `{}` expects {} arguments, found {}",
                    sig.name,
                    sig.params.len(),
                    args.len()
                ),
            ));
        }
        let mut hargs = Vec::with_capacity(args.len());
        for (a, &pt) in args.iter().zip(sig.params.iter()) {
            let ha = self.check_expr(a, Some(pt))?;
            hargs.push(self.coerce_expr(ha, pt)?);
        }
        Ok(HirExpr {
            kind: HirExprKind::CallDirect {
                callee: fid,
                args: hargs,
            },
            ty: sig.ret,
            span,
        })
    }

    fn check_tuple_enum_variant_init(
        &mut self,
        enum_ty: TypeId,
        v_idx: usize,
        args: &[Expr],
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let (disc, fields, vname) = match self.sema.types.get(enum_ty) {
            TypeKind::Enum(e) => {
                let v = &e.variants[v_idx];
                (v.discriminant, v.fields.clone(), v.name.clone())
            }
            _ => unreachable!(),
        };
        if args.len() != fields.len() {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "variant `{vname}` expects {} arguments, found {}",
                    fields.len(),
                    args.len()
                ),
            ));
        }
        let mut hfields = Vec::with_capacity(args.len());
        for (i, (a, fi)) in args.iter().zip(fields.iter()).enumerate() {
            let ha = self.check_expr(a, Some(fi.ty))?;
            let ha = self.coerce_expr(ha, fi.ty)?;
            hfields.push((i, ha));
        }
        Ok(HirExpr {
            kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                variant_idx: v_idx,
                discriminant: disc,
                fields: hfields,
            })),
            ty: enum_ty,
            span,
        })
    }

    fn check_tuple_struct_init(
        &mut self,
        st_ty: TypeId,
        args: &[Expr],
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let TypeKind::Struct(s) = self.sema.types.get(st_ty).clone() else {
            unreachable!();
        };
        if args.len() != s.fields.len() {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "tuple struct `{}` expects {} arguments, found {}",
                    s.name,
                    s.fields.len(),
                    args.len()
                ),
            ));
        }
        let mut hfields = Vec::with_capacity(args.len());
        for (i, (a, fi)) in args.iter().zip(s.fields.iter()).enumerate() {
            let ha = self.check_expr(a, Some(fi.ty))?;
            let ha = self.coerce_expr(ha, fi.ty)?;
            hfields.push((i, ha));
        }
        Ok(HirExpr {
            kind: HirExprKind::StructInit { fields: hfields },
            ty: st_ty,
            span,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn check_generic_tuple_enum_init(
        &mut self,
        gid: GenericTypeId,
        alias_gid: Option<GenericTypeId>,
        v_idx: usize,
        explicit_ty_args: &[GenericArg],
        prefilled: &[Option<MonoArg>],
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let tpl = self.sema.generic_types[gid.0 as usize].clone();
        let GenericTypeKind::Enum(ed) = &tpl.kind else {
            unreachable!();
        };
        let variant = &ed.variants[v_idx];
        let StructKind::Tuple(tfs) = &variant.kind else {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!("variant `{}` is not a tuple variant", variant.name),
            ));
        };
        if args.len() != tfs.len() {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "variant `{}` expects {} arguments, found {}",
                    variant.name,
                    tfs.len(),
                    args.len()
                ),
            ));
        }

        let mut inf_types = BTreeMap::new();
        let mut inf_consts = BTreeMap::new();
        for (gp, pf) in tpl.generics.iter().zip(prefilled.iter()) {
            match (gp, pf) {
                (GenericParam::Type(__tp), Some(MonoArg::Type(t))) => {
                    let TypeGenericParam { name, .. } = __tp.as_ref();
                    inf_types.insert(name.clone(), *t);
                }
                (GenericParam::Const(__cp), Some(MonoArg::Const(v))) => {
                    let ConstGenericParam { name, ty, .. } = __cp.as_ref();
                    let cty = self
                        .sema
                        .resolve_type(ty, tpl.mod_id, None)
                        .unwrap_or(TY_USIZE);
                    inf_consts.insert(name.clone(), (*v, cty));
                }
                _ => {}
            }
        }
        self.bind_explicit_generic_args(
            &tpl.generics,
            explicit_ty_args,
            &mut inf_types,
            &mut inf_consts,
            tpl.mod_id,
            span,
        )?;
        self.seed_from_expected_generic(
            gid,
            &tpl.generics,
            expected,
            &mut inf_types,
            &mut inf_consts,
            tpl.mod_id,
        );
        let mut saved_try_ok_enum: Option<TypeId> = None;
        if Some(gid) == self.sema.core_result_gid() && tpl.generics.len() == 2 {
            if variant.name == "Ok"
                && let Some(ok_ty) = self.try_ok_hint
                && let GenericParam::Type(__tp) = &tpl.generics[0]
                && let TypeGenericParam { name: oname, .. } = __tp.as_ref()
                && !inf_types.contains_key(oname.as_str())
            {
                inf_types.insert(oname.clone(), ok_ty);
                saved_try_ok_enum = self.try_ok_hint.take();
            }
            if let Some(err_ty) = self.try_err_hint
                && let GenericParam::Type(__tp) = &tpl.generics[1]
                && let TypeGenericParam { name: ename, .. } = __tp.as_ref()
                && !inf_types.contains_key(ename.as_str())
            {
                inf_types.insert(ename.clone(), err_ty);
            }
        }

        let mut checked: Vec<Option<HirExpr>> = vec![None; args.len()];
        for pass_untyped in [false, true] {
            for (i, (a, tf)) in args.iter().zip(tfs.iter()).enumerate() {
                if is_untyped_num_lit(a) != pass_untyped {
                    continue;
                }
                let mut hint =
                    if type_expr_has_unbound_generic_param(&tf.ty, &tpl.generics, &inf_types) {
                        None
                    } else {
                        self.try_resolve_under(
                            &tf.ty,
                            tpl.mod_id,
                            None,
                            None,
                            &inf_types,
                            &inf_consts,
                        )
                    };
                // Bound-driven element hint for `struct Package<T: AsRef<[u8]>>(pub T)` called
                // with `Package(vec![0, 0])` or `Package([0, 0])`.
                if hint.is_none()
                    && let TypeExprKind::Path {
                        segs: fsegs,
                        args: fargs,
                    } = &tf.ty.kind
                    && fsegs.len() == 1
                    && fargs.is_empty()
                    && let Some(GenericParam::Type(__tp)) = tpl.generics.iter().find(
                        |gp| matches!(gp, GenericParam::Type(__tp1) if { let TypeGenericParam { name, .. } = __tp1.as_ref(); name == &fsegs[0] }),
                    ) && let TypeGenericParam {
                        trait_bound_args, ..
                    } = __tp.as_ref()
                {
                    for (tpath, targs) in trait_bound_args {
                        if tpath.last().map(String::as_str) == Some("AsRef")
                            && let Some(GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Slice(elem_te),
                                ..
                            })) = targs.first()
                            && !type_expr_has_infer(elem_te)
                            && let Ok(elem_ty) = self.sema.resolve_type(elem_te, tpl.mod_id, None)
                        {
                            match &a.kind {
                                ExprKind::Block { block, .. }
                                    if block.tail.as_deref().is_some_and(|t| {
                                        matches!(
                                            &t.kind,
                                            ExprKind::Path { segs, .. }
                                                if segs.len() == 1
                                                    && matches!(
                                                        segs[0].as_str(),
                                                        "__vec_buf" | "__vec_lit" | "__v"
                                                    )
                                        )
                                    }) =>
                                {
                                    if let Some(vgid) = self.sema.core_vec_gid()
                                        && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                                            vgid,
                                            vec![MonoArg::Type(elem_ty)],
                                            a.span,
                                        )
                                    {
                                        hint = Some(vty);
                                        break;
                                    }
                                }
                                ExprKind::Array(es) => {
                                    hint = Some(
                                        self.sema.types.intern_array(elem_ty, es.len() as u64),
                                    );
                                    break;
                                }
                                ExprKind::Unary {
                                    op: UnaryOp::AddrOf,
                                    expr: inner,
                                } if matches!(inner.kind, ExprKind::Array(_)) => {
                                    if let ExprKind::Array(es) = &inner.kind {
                                        let arr =
                                            self.sema.types.intern_array(elem_ty, es.len() as u64);
                                        hint = Some(self.sema.types.intern_ref(false, arr));
                                        break;
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                let iter_item_hint = if hint.is_none()
                    && tpl.generics.len() == 1
                    && tfs.len() == 1
                    && let GenericParam::Type(__tp) = &tpl.generics[0]
                    && let TypeGenericParam { name: tname, .. } = __tp.as_ref()
                    && matches!(&tf.ty.kind, TypeExprKind::Path { segs: s, args: pa } if s.len() == 1 && pa.is_empty() && s[0] == *tname)
                    && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
                {
                    let mut uniq: Option<TypeId> = None;
                    let mut multi = false;
                    let mut cand_ates: Vec<(TypeExpr, usize)> = Vec::new();
                    self.sema.sync_trait_impl_index();
                    if let Some(idxs) = self.sema.trait_impls_by_trait.get(&iter_tid) {
                        for &ti_idx in idxs {
                            let ti = &self.sema.trait_impls[ti_idx];
                            if ti.block.generics.len() != 1 {
                                continue;
                            }
                            let TypeExprKind::Path { segs: tsegs, .. } = &ti.block.target.kind
                            else {
                                continue;
                            };
                            if self.sema.resolve_generic_type_path(tsegs, ti.mod_id) != Some(gid) {
                                continue;
                            }
                            if let GenericParam::Type(__tp) = &ti.block.generics[0]
                                && let TypeGenericParam { assoc_bounds, .. } = __tp.as_ref()
                            {
                                for (_, aname, ate) in assoc_bounds {
                                    if aname == "Item" && !type_expr_has_infer(ate) {
                                        cand_ates.push((ate.clone(), ti.mod_id));
                                    }
                                }
                            }
                        }
                    }
                    for (ate, ti_mod) in cand_ates {
                        let saved = core::mem::take(&mut self.sema.subst_stack);
                        let resolved = self.sema.resolve_type(&ate, ti_mod, None).ok();
                        self.sema.subst_stack = saved;
                        if let Some(rt) = resolved {
                            if uniq.is_some_and(|u| u != rt) {
                                multi = true;
                            } else {
                                uniq = Some(rt);
                            }
                        }
                    }
                    if !multi { uniq } else { None }
                } else {
                    None
                };
                let clear_outer_result_prov = Some(gid) == self.sema.core_result_gid()
                    && matches!(variant.name.as_str(), "Ok" | "Err");
                let saved_prok_enum = if clear_outer_result_prov {
                    self.provisional_result_ok.take()
                } else {
                    None
                };
                let saved_proe_enum = if clear_outer_result_prov {
                    self.provisional_result_err.take()
                } else {
                    None
                };
                let saved_partial_ty = if hint.is_none()
                    && expected.is_none()
                    && self.is_inferring_ret
                    && ((Some(self.sema.unwrap_generic_type_alias(gid))
                        == self.sema.core_result_gid()
                        && variant.name == "Ok")
                        || (Some(self.sema.unwrap_generic_type_alias(gid))
                            == self.sema.core_option_gid()
                            && variant.name == "Some"))
                    && let Some((pr_mod, pr_te, pr_sub)) = self.partial_rpit_ret.clone()
                    && let (umod, exp_pr) = self.expand_type_alias_for_unify(pr_mod, pr_te)
                    && let TypeExprKind::Path {
                        segs: rsegs,
                        args: rargs,
                    } = &exp_pr.kind
                    && matches!(
                        (variant.name.as_str(), rsegs.last().map(String::as_str)),
                        ("Ok", Some("Result")) | ("Some", Some("Option"))
                    )
                    && let Some(GenericArg::Type(ok_te)) = rargs.first()
                {
                    Some(
                        self.expected_partial_ty
                            .replace((umod, ok_te.clone(), pr_sub)),
                    )
                } else {
                    None
                };
                let ha_res = if let Some(item_ty) = iter_item_hint {
                    self.check_iter_expr_with_item_hint(a, item_ty)
                } else if hint.is_none()
                    && Some(gid) == self.sema.core_result_gid()
                    && variant.name == "Ok"
                    && let Some(fut_out) = self.rpit_future_output.or(self.arg_future_output)
                    && let ExprKind::Async(__ae) = &a.kind
                    && let AsyncExpr {
                        is_move,
                        ret,
                        body,
                        capture_all_locals,
                    } = __ae.as_ref()
                {
                    self.check_async_expr_with_out(
                        *is_move,
                        ret.as_deref(),
                        body,
                        *capture_all_locals,
                        None,
                        Some(fut_out),
                        a.span,
                    )
                } else {
                    self.check_expr(a, hint)
                };
                if let Some(prev_pt) = saved_partial_ty {
                    self.expected_partial_ty = prev_pt;
                }
                if clear_outer_result_prov {
                    self.provisional_result_ok = saved_prok_enum;
                    self.provisional_result_err = saved_proe_enum;
                }
                if saved_try_ok_enum.is_some() {
                    self.try_ok_hint = saved_try_ok_enum.take();
                }
                let ha = ha_res?;
                let before_inf = inf_types.len() + inf_consts.len();
                self.sema.unify_type_expr(
                    &tf.ty,
                    ha.ty,
                    &tpl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl.mod_id,
                    None,
                );
                if inf_types.len() + inf_consts.len() == before_inf
                    && let TypeExprKind::Ref { inner: p_in, .. } = &tf.ty.kind
                    && let TypeKind::Ref { inner: a_in, .. } = self.sema.types.get(ha.ty).clone()
                {
                    let deref_tid = self.sema.core_trait_id("ops", "Deref");
                    let mut cur = a_in;
                    for _ in 0..4 {
                        let Some(dt) = self.sema.box_inner_ty(cur).or_else(|| {
                            deref_tid.and_then(|dtid| {
                                self.sema.resolve_assoc_type(cur, Some(dtid), "Target")
                            })
                        }) else {
                            break;
                        };
                        if dt == cur {
                            break;
                        }
                        self.sema.unify_type_expr(
                            p_in,
                            dt,
                            &tpl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            tpl.mod_id,
                            None,
                        );
                        if inf_types.len() + inf_consts.len() > before_inf {
                            break;
                        }
                        cur = dt;
                    }
                }
                checked[i] = Some(ha);
            }
        }
        if expected.is_none() && self.provisional_try_ret.is_some() {
            self.seed_from_expected_generic(
                gid,
                &tpl.generics,
                None,
                &mut inf_types,
                &mut inf_consts,
                tpl.mod_id,
            );
        }
        if expected.is_none()
            && Some(gid) == self.sema.core_result_gid()
            && variant.name == "Err"
            && let Some(ok_t) = self.provisional_result_ok
            && let Some(GenericParam::Type(__tp)) = tpl.generics.first()
            && let TypeGenericParam { name: ok_gp, .. } = __tp.as_ref()
        {
            inf_types.entry(ok_gp.clone()).or_insert(ok_t);
        }
        if expected.is_none()
            && Some(gid) == self.sema.core_result_gid()
            && variant.name == "Ok"
            && let Some(err_t) = self.provisional_result_err
            && let Some(GenericParam::Type(__tp)) = tpl.generics.get(1)
            && let TypeGenericParam { name: err_gp, .. } = __tp.as_ref()
        {
            inf_types.entry(err_gp.clone()).or_insert(err_t);
        }
        if expected.is_none()
            && let Some((pe_gid, prev_vidx, prev_ty)) = self.provisional_either_arm
            && pe_gid == gid
            && let GenericTypeKind::Enum(ref edecl) = tpl.kind
            && let Some(prev_var) = edecl.variants.get(prev_vidx)
            && let StructKind::Tuple(ref prev_tfs) = prev_var.kind
            && let Some(prev_tf) = prev_tfs.first()
        {
            self.sema.unify_type_expr(
                &prev_tf.ty,
                prev_ty,
                &tpl.generics,
                &mut inf_types,
                &mut inf_consts,
                tpl.mod_id,
                None,
            );
        }

        if let Some(agid) = alias_gid
            && tpl.generics.iter().any(|gp| match gp {
                GenericParam::Type(__tp) => {
                    let TypeGenericParam { name, default, .. } = __tp.as_ref();
                    !inf_types.contains_key(name) && default.is_none()
                }
                GenericParam::Const(__cp) => {
                    let ConstGenericParam { name, default, .. } = __cp.as_ref();
                    !inf_consts.contains_key(name) && default.is_none()
                }
            })
            && let GenericTypeKind::Alias(TypeExpr {
                kind: TypeExprKind::Path { args: aargs, .. },
                ..
            }) = self.sema.generic_types[agid.0 as usize].kind.clone()
        {
            let alias_tpl = self.sema.generic_types[agid.0 as usize].clone();
            let mut a_inf_t = BTreeMap::new();
            let mut a_inf_c = BTreeMap::new();
            for (gp, aa) in tpl.generics.iter().zip(aargs.iter()) {
                if let (GenericParam::Type(__tp), GenericArg::Type(ate)) = (gp, aa)
                    && let TypeGenericParam { name, .. } = __tp.as_ref()
                    && let Some(&bound_ty) = inf_types.get(name)
                {
                    self.sema.unify_type_expr(
                        ate,
                        bound_ty,
                        &alias_tpl.generics,
                        &mut a_inf_t,
                        &mut a_inf_c,
                        alias_tpl.mod_id,
                        None,
                    );
                }
            }
            for (gp, aa) in tpl.generics.iter().zip(aargs.iter()) {
                if let (GenericParam::Type(__tp), GenericArg::Type(ate)) = (gp, aa)
                    && let TypeGenericParam { name, .. } = __tp.as_ref()
                    && !inf_types.contains_key(name)
                    && let Some(rty) = self.try_resolve_under(
                        ate,
                        alias_tpl.mod_id,
                        None,
                        None,
                        &a_inf_t,
                        &a_inf_c,
                    )
                {
                    inf_types.insert(name.clone(), rty);
                }
            }
        }

        if tpl.generics.iter().any(|gp| match gp {
            GenericParam::Type(__tp) => {
                let TypeGenericParam { name, default, .. } = __tp.as_ref();
                !inf_types.contains_key(name) && default.is_none()
            }
            GenericParam::Const(__cp) => {
                let ConstGenericParam { name, default, .. } = __cp.as_ref();
                !inf_consts.contains_key(name) && default.is_none()
            }
        }) {
            for (tf, ha_opt) in tfs.iter().zip(checked.iter()) {
                if let Some(ha) = ha_opt
                    && ha.ty == TY_NEVER
                {
                    self.sema.unify_type_expr_allow_never(
                        &tf.ty,
                        ha.ty,
                        &tpl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl.mod_id,
                        None,
                    );
                }
            }
        }

        let (_, mono_args) = self.finalize_generic_bindings(
            &tpl.name,
            &tpl.generics,
            &inf_types,
            &inf_consts,
            tpl.mod_id,
            span,
        )?;
        let enum_ty = self
            .sema
            .instantiate_generic_type_mono(gid, mono_args, span)?;
        let (disc, fields) = match self.sema.types.get(enum_ty) {
            TypeKind::Enum(e) => {
                let v = &e.variants[v_idx];
                (v.discriminant, v.fields.clone())
            }
            _ => unreachable!(),
        };
        let mut hfields = Vec::with_capacity(args.len());
        for (i, (ha_opt, fi)) in checked.into_iter().zip(fields.iter()).enumerate() {
            let ha = self.coerce_expr(ha_opt.unwrap(), fi.ty)?;
            hfields.push((i, ha));
        }
        Ok(HirExpr {
            kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                variant_idx: v_idx,
                discriminant: disc,
                fields: hfields,
            })),
            ty: enum_ty,
            span,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn check_generic_tuple_struct_init(
        &mut self,
        gid: GenericTypeId,
        explicit_ty_args: &[GenericArg],
        prefilled: &[Option<MonoArg>],
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let tpl = self.sema.generic_types[gid.0 as usize].clone();
        let GenericTypeKind::Struct(sd) = &tpl.kind else {
            unreachable!();
        };
        let StructKind::Tuple(tfs) = &sd.kind else {
            unreachable!();
        };
        if args.len() != tfs.len() {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "tuple struct `{}` expects {} arguments, found {}",
                    tpl.name,
                    tfs.len(),
                    args.len()
                ),
            ));
        }

        let mut inf_types = BTreeMap::new();
        let mut inf_consts = BTreeMap::new();
        for (gp, pf) in tpl.generics.iter().zip(prefilled.iter()) {
            match (gp, pf) {
                (GenericParam::Type(__tp), Some(MonoArg::Type(t))) => {
                    let TypeGenericParam { name, .. } = __tp.as_ref();
                    inf_types.insert(name.clone(), *t);
                }
                (GenericParam::Const(__cp), Some(MonoArg::Const(v))) => {
                    let ConstGenericParam { name, ty, .. } = __cp.as_ref();
                    let cty = self
                        .sema
                        .resolve_type(ty, tpl.mod_id, None)
                        .unwrap_or(TY_USIZE);
                    inf_consts.insert(name.clone(), (*v, cty));
                }
                _ => {}
            }
        }
        self.bind_explicit_generic_args(
            &tpl.generics,
            explicit_ty_args,
            &mut inf_types,
            &mut inf_consts,
            tpl.mod_id,
            span,
        )?;
        self.seed_from_expected_generic(
            gid,
            &tpl.generics,
            expected,
            &mut inf_types,
            &mut inf_consts,
            tpl.mod_id,
        );

        let mut checked: Vec<Option<HirExpr>> = vec![None; args.len()];
        for pass_untyped in [false, true] {
            if pass_untyped
                && tpl.generics.iter().any(|gp| {
                    matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); !inf_types.contains_key(name) })
                })
            {
                let (ret_ok, ret_err) = {
                    let mut ok_t = None;
                    let mut err_t = self.provisional_result_err;
                    if let TypeKind::Enum(et) = self.sema.types.get(self.ret_ty) {
                        if let Some(v) = et
                            .variants
                            .iter()
                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                        {
                            ok_t = Some(v.fields[0].ty);
                        }
                        if err_t.is_none()
                            && let Some(v) = et
                                .variants
                                .iter()
                                .find(|v| v.name == "Err" && v.fields.len() == 1)
                        {
                            err_t = Some(v.fields[0].ty);
                        }
                    }
                    (ok_t, err_t)
                };
                if ret_ok.is_some() || ret_err.is_some() {
                    self.sema.sync_trait_impl_index();
                    let eff_gid = self.sema.unwrap_generic_type_alias(gid);
                    let mut cand_tis = Vec::new();
                    for aname in ["Error", "Value"] {
                        for head in [
                            crate::rust::sema::ImplTargetHead::Generic(eff_gid),
                            crate::rust::sema::ImplTargetHead::Unresolved,
                        ] {
                            if let Some(v) = self
                                .sema
                                .trait_impl_assoc_by_head
                                .get(&(String::from(aname), head))
                            {
                                for &ti in v {
                                    if !cand_tis.contains(&ti) {
                                        cand_tis.push(ti);
                                    }
                                }
                            }
                        }
                    }
                    for ti in cand_tis {
                        let (imp_mod, imp_gens, imp_target, assoc_items) = {
                            let imp = &self.sema.trait_impls[ti];
                            let TypeExprKind::Path {
                                segs: tsegs,
                                args: targs,
                            } = &imp.block.target.kind
                            else {
                                continue;
                            };
                            if targs.is_empty()
                                || self.sema.resolve_generic_type_path(tsegs, imp.mod_id)
                                    != Some(gid)
                            {
                                continue;
                            }
                            let mut assocs = Vec::new();
                            for it in &imp.block.items {
                                if let ItemKind::TypeAlias(__ta) = &it.kind && let TypeAliasDecl { name, ty, .. } = __ta.as_ref()
                                    && matches!(name.as_str(), "Error" | "Value")
                                {
                                    assocs.push((name.clone(), ty.clone()));
                                }
                            }
                            if assocs.is_empty() {
                                continue;
                            }
                            (
                                imp.mod_id,
                                imp.block.generics.clone(),
                                imp.block.target.clone(),
                                assocs,
                            )
                        };
                        let mut imp_inf_t = BTreeMap::new();
                        let mut imp_inf_c = BTreeMap::new();
                        for (aname, ate) in &assoc_items {
                            if aname == "Error"
                                && let Some(re) = ret_err
                            {
                                self.sema.unify_type_expr(
                                    ate,
                                    re,
                                    &imp_gens,
                                    &mut imp_inf_t,
                                    &mut imp_inf_c,
                                    imp_mod,
                                    None,
                                );
                            } else if aname == "Value"
                                && let Some(ro) = ret_ok
                            {
                                self.sema.unify_type_expr(
                                    ate,
                                    ro,
                                    &imp_gens,
                                    &mut imp_inf_t,
                                    &mut imp_inf_c,
                                    imp_mod,
                                    None,
                                );
                            }
                        }
                        if let TypeExprKind::Path { args: targs, .. } = &imp_target.kind {
                            for (gp, ta) in tpl.generics.iter().zip(targs.iter()) {
                                if let (GenericParam::Type(__tp), GenericArg::Type(te)) =
                                    (gp, ta) && let TypeGenericParam { name, .. } = __tp.as_ref()
                                    && !inf_types.contains_key(name)
                                    && let Some(rt) = self.try_resolve_under(
                                        te, imp_mod, None, None, &imp_inf_t, &imp_inf_c,
                                    )
                                {
                                    inf_types.insert(name.clone(), rt);
                                }
                            }
                        }
                    }
                }
            }
            for (i, (a, tf)) in args.iter().zip(tfs.iter()).enumerate() {
                let is_def = is_untyped_num_lit(a) || super::ast_util::expr_needs_inference_hint(a);
                if is_def != pass_untyped {
                    continue;
                }
                let mut hint =
                    if type_expr_has_unbound_generic_param(&tf.ty, &tpl.generics, &inf_types) {
                        None
                    } else {
                        self.try_resolve_under(
                            &tf.ty,
                            tpl.mod_id,
                            None,
                            None,
                            &inf_types,
                            &inf_consts,
                        )
                    };
                // Bound-driven element hint for `struct Package<T: AsRef<[u8]>>(pub T)` called
                // with `Package(vec![0, 0])` or `Package([0, 0])`.
                if hint.is_none()
                    && let TypeExprKind::Path {
                        segs: fsegs,
                        args: fargs,
                    } = &tf.ty.kind
                    && fsegs.len() == 1
                    && fargs.is_empty()
                    && let Some(GenericParam::Type(__tp)) = tpl.generics.iter().find(
                        |gp| matches!(gp, GenericParam::Type(__tp2) if { let TypeGenericParam { name, .. } = __tp2.as_ref(); name == &fsegs[0] }),
                    ) && let TypeGenericParam {
                        trait_bound_args, ..
                    } = __tp.as_ref()
                {
                    for (tpath, targs) in trait_bound_args {
                        if tpath.last().map(String::as_str) == Some("AsRef")
                            && let Some(GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Slice(elem_te),
                                ..
                            })) = targs.first()
                            && !type_expr_has_infer(elem_te)
                            && let Ok(elem_ty) = self.sema.resolve_type(elem_te, tpl.mod_id, None)
                        {
                            match &a.kind {
                                ExprKind::Block { block, .. }
                                    if block.tail.as_deref().is_some_and(|t| {
                                        matches!(
                                            &t.kind,
                                            ExprKind::Path { segs, .. }
                                                if segs.len() == 1
                                                    && matches!(
                                                        segs[0].as_str(),
                                                        "__vec_buf" | "__vec_lit" | "__v"
                                                    )
                                        )
                                    }) =>
                                {
                                    if let Some(vgid) = self.sema.core_vec_gid()
                                        && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                                            vgid,
                                            vec![MonoArg::Type(elem_ty)],
                                            a.span,
                                        )
                                    {
                                        hint = Some(vty);
                                        break;
                                    }
                                }
                                ExprKind::Array(es) => {
                                    hint = Some(
                                        self.sema.types.intern_array(elem_ty, es.len() as u64),
                                    );
                                    break;
                                }
                                ExprKind::Unary {
                                    op: UnaryOp::AddrOf,
                                    expr: inner,
                                } if matches!(inner.kind, ExprKind::Array(_)) => {
                                    if let ExprKind::Array(es) = &inner.kind {
                                        let arr =
                                            self.sema.types.intern_array(elem_ty, es.len() as u64);
                                        hint = Some(self.sema.types.intern_ref(false, arr));
                                        break;
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                let iter_item_hint = if hint.is_none()
                    && tpl.generics.len() == 1
                    && tfs.len() == 1
                    && let GenericParam::Type(__tp) = &tpl.generics[0]
                    && let TypeGenericParam { name: tname, .. } = __tp.as_ref()
                    && matches!(&tf.ty.kind, TypeExprKind::Path { segs: s, args: pa } if s.len() == 1 && pa.is_empty() && s[0] == *tname)
                    && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
                {
                    let mut uniq: Option<TypeId> = None;
                    let mut multi = false;
                    let mut cand_ates: Vec<(TypeExpr, usize)> = Vec::new();
                    self.sema.sync_trait_impl_index();
                    if let Some(idxs) = self.sema.trait_impls_by_trait.get(&iter_tid) {
                        for &ti_idx in idxs {
                            let ti = &self.sema.trait_impls[ti_idx];
                            if ti.block.generics.len() != 1 {
                                continue;
                            }
                            let TypeExprKind::Path { segs: tsegs, .. } = &ti.block.target.kind
                            else {
                                continue;
                            };
                            if self.sema.resolve_generic_type_path(tsegs, ti.mod_id) != Some(gid) {
                                continue;
                            }
                            if let GenericParam::Type(__tp) = &ti.block.generics[0]
                                && let TypeGenericParam { assoc_bounds, .. } = __tp.as_ref()
                            {
                                for (_, aname, ate) in assoc_bounds {
                                    if aname == "Item" && !type_expr_has_infer(ate) {
                                        cand_ates.push((ate.clone(), ti.mod_id));
                                    }
                                }
                            }
                        }
                    }
                    for (ate, ti_mod) in cand_ates {
                        let saved = core::mem::take(&mut self.sema.subst_stack);
                        let resolved = self.sema.resolve_type(&ate, ti_mod, None).ok();
                        self.sema.subst_stack = saved;
                        if let Some(rt) = resolved {
                            if uniq.is_some_and(|u| u != rt) {
                                multi = true;
                            } else {
                                uniq = Some(rt);
                            }
                        }
                    }
                    if !multi { uniq } else { None }
                } else {
                    None
                };
                let csig = if super::expr_is_closure_like(a) {
                    self.closure_hint_for_param(
                        &tf.ty,
                        &tpl.generics,
                        tpl.mod_id,
                        None,
                        None,
                        &inf_types,
                        &inf_consts,
                        None,
                    )
                } else {
                    None
                };
                let saved_csig = self.expected_closure_sig.take();
                if let Some(sig) = csig {
                    self.expected_closure_sig = Some(sig);
                } else if hint.is_none()
                    && tfs.len() == 1
                    && super::expr_is_closure_like(a)
                    && let Some(ref outer_sig) = saved_csig
                    && let TypeExprKind::Path {
                        segs: fsegs,
                        args: fargs,
                    } = &tf.ty.kind
                    && fsegs.len() == 1
                    && fargs.is_empty()
                    && tpl.generics.iter().any(
                        |gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &fsegs[0] }),
                    )
                    && match &a.kind {
                        ExprKind::Closure { params, .. } => params.len() == outer_sig.0.len(),
                        _ => true,
                    }
                {
                    self.expected_closure_sig = Some(outer_sig.clone());
                }
                let ha_res = if let Some(item_ty) = iter_item_hint {
                    self.check_iter_expr_with_item_hint(a, item_ty)
                } else {
                    self.check_expr(a, hint)
                };
                self.expected_closure_sig = saved_csig;
                let ha = ha_res?;
                let before_inf = inf_types.len() + inf_consts.len();
                self.sema.unify_type_expr(
                    &tf.ty,
                    ha.ty,
                    &tpl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl.mod_id,
                    None,
                );
                if inf_types.len() + inf_consts.len() == before_inf
                    && let TypeExprKind::Ref { inner: p_in, .. } = &tf.ty.kind
                    && let TypeKind::Ref { inner: a_in, .. } = self.sema.types.get(ha.ty).clone()
                {
                    let deref_tid = self.sema.core_trait_id("ops", "Deref");
                    let mut cur = a_in;
                    for _ in 0..4 {
                        let Some(dt) = self.sema.box_inner_ty(cur).or_else(|| {
                            deref_tid.and_then(|dtid| {
                                self.sema.resolve_assoc_type(cur, Some(dtid), "Target")
                            })
                        }) else {
                            break;
                        };
                        if dt == cur {
                            break;
                        }
                        self.sema.unify_type_expr(
                            p_in,
                            dt,
                            &tpl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            tpl.mod_id,
                            None,
                        );
                        if inf_types.len() + inf_consts.len() > before_inf {
                            break;
                        }
                        cur = dt;
                    }
                }
                checked[i] = Some(ha);
            }
        }
        if expected.is_none() && self.provisional_try_ret.is_some() {
            self.seed_from_expected_generic(
                gid,
                &tpl.generics,
                None,
                &mut inf_types,
                &mut inf_consts,
                tpl.mod_id,
            );
        }
        if expected.is_none()
            && let Some((pe_gid, prev_vidx, prev_ty)) = self.provisional_either_arm
            && pe_gid == gid
            && let GenericTypeKind::Enum(ref edecl) = tpl.kind
            && let Some(prev_var) = edecl.variants.get(prev_vidx)
            && let StructKind::Tuple(ref prev_tfs) = prev_var.kind
            && let Some(prev_tf) = prev_tfs.first()
        {
            self.sema.unify_type_expr(
                &prev_tf.ty,
                prev_ty,
                &tpl.generics,
                &mut inf_types,
                &mut inf_consts,
                tpl.mod_id,
                None,
            );
        }

        if tpl.generics.iter().any(|gp| match gp {
            GenericParam::Type(__tp) => {
                let TypeGenericParam { name, default, .. } = __tp.as_ref();
                !inf_types.contains_key(name) && default.is_none()
            }
            GenericParam::Const(__cp) => {
                let ConstGenericParam { name, default, .. } = __cp.as_ref();
                !inf_consts.contains_key(name) && default.is_none()
            }
        }) {
            for (tf, ha_opt) in tfs.iter().zip(checked.iter()) {
                if let Some(ha) = ha_opt
                    && ha.ty == TY_NEVER
                {
                    self.sema.unify_type_expr_allow_never(
                        &tf.ty,
                        ha.ty,
                        &tpl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl.mod_id,
                        None,
                    );
                }
            }
        }

        let (_, mono_args) = self.finalize_generic_bindings(
            &tpl.name,
            &tpl.generics,
            &inf_types,
            &inf_consts,
            tpl.mod_id,
            span,
        )?;
        let st_ty = self
            .sema
            .instantiate_generic_type_mono(gid, mono_args, span)?;
        let fields = match self.sema.types.get(st_ty) {
            TypeKind::Struct(s) => s.fields.clone(),
            _ => unreachable!(),
        };
        let mut hfields = Vec::with_capacity(args.len());
        for (i, (ha_opt, fi)) in checked.into_iter().zip(fields.iter()).enumerate() {
            let ha = self.coerce_expr(ha_opt.unwrap(), fi.ty)?;
            hfields.push((i, ha));
        }
        Ok(HirExpr {
            kind: HirExprKind::StructInit { fields: hfields },
            ty: st_ty,
            span,
        })
    }
}

pub(super) fn type_expr_has_unbound_generic_param(
    te: &TypeExpr,
    gens: &[GenericParam],
    inf_t: &BTreeMap<String, TypeId>,
) -> bool {
    match &te.kind {
        TypeExprKind::Path { segs, args } => {
            (segs.len() == 1
                && args.is_empty()
                && !inf_t.contains_key(&segs[0])
                && gens
                    .iter()
                    .any(|gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] })))
                || args.iter().any(|ga| match ga {
                    GenericArg::Type(t) => type_expr_has_unbound_generic_param(t, gens, inf_t),
                    GenericArg::Const(_) => false,
                })
        }
        TypeExprKind::Ref { inner, .. }
        | TypeExprKind::Ptr { inner, .. }
        | TypeExprKind::Slice(inner)
        | TypeExprKind::Array(inner, _) => type_expr_has_unbound_generic_param(inner, gens, inf_t),
        TypeExprKind::Tuple(es) => es
            .iter()
            .any(|e| type_expr_has_unbound_generic_param(e, gens, inf_t)),
        _ => false,
    }
}
