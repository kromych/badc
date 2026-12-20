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

impl<'a> BodyChecker<'a> {
    pub(super) fn check_call_expr(
        &mut self,
        callee: &Expr,
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        // Qualified path call: `<Self as Trait>::method(args)` or `<T>::method(args)`.
        if let ExprKind::QualifiedPath {
            self_ty: qself,
            trait_path,
            trait_args,
            item,
            ty_args,
        } = &callee.kind
        {
            let req_trait = trait_path
                .as_ref()
                .and_then(|tp| self.sema.resolve_trait_path(tp, self.mod_id));
            let req_tr_gens =
                req_trait.map(|tid| self.sema.traits[tid.0 as usize].decl.generics.clone());
            let mut resolved_trait_args = Vec::new();
            let mut trait_args_had_infer = false;
            for (gidx, ga) in trait_args.iter().enumerate() {
                if req_tr_gens
                    .as_ref()
                    .is_some_and(|gs| matches!(gs.get(gidx), Some(GenericParam::Const { .. })))
                {
                    continue;
                }
                if let GenericArg::Type(te) = ga {
                    if type_expr_has_infer(te) {
                        trait_args_had_infer = true;
                        break;
                    }
                    if let Ok(t) = self.sema.resolve_type(te, self.mod_id, self.self_ty) {
                        resolved_trait_args.push(t);
                    }
                }
            }
            let mut inferred_self_recv: Option<(HirExpr, Span)> = None;
            let is_slice_infer_qself = matches!(
                &qself.kind,
                TypeExprKind::Slice(inner) if matches!(inner.kind, TypeExprKind::Infer)
            );
            if trait_path.is_none()
                && type_expr_has_infer(qself)
                && let TypeExprKind::Path {
                    segs: qsegs,
                    args: qargs,
                } = &qself.kind
                && let Some(egid) = self.sema.resolve_generic_type_path(qsegs, self.mod_id)
            {
                let (eff_gid, prefilled) =
                    self.unwrap_generic_type_alias_with_args(egid, qargs, span)?;
                let v_idx_opt = if let GenericTypeKind::Enum(ed) =
                    &self.sema.generic_types[eff_gid.0 as usize].kind
                {
                    ed.variants.iter().position(|v| v.name == *item)
                } else {
                    None
                };
                if let Some(v_idx) = v_idx_opt {
                    let eff_explicit: &[GenericArg] = if eff_gid == egid { qargs } else { &[] };
                    let alias_gid = (eff_gid != egid).then_some(egid);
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
                let mut synth_segs = qsegs.clone();
                synth_segs.push(item.clone());
                let synth_callee = Expr {
                    kind: ExprKind::Path {
                        segs: synth_segs,
                        parent_ty_args: qargs.clone(),
                        ty_args: ty_args.clone(),
                    },
                    span: callee.span,
                };
                return self.check_call_expr(&synth_callee, args, expected, span);
            }
            let ptr_infer_qself_mut = match &qself.kind {
                TypeExprKind::Ptr { mutable, inner }
                    if matches!(inner.kind, TypeExprKind::Infer) =>
                {
                    Some(*mutable)
                }
                _ => None,
            };
            let array_infer_len_expr = match &qself.kind {
                TypeExprKind::Array(inner, len_e) if matches!(inner.kind, TypeExprKind::Infer) => {
                    Some(len_e.as_ref())
                }
                _ => None,
            };
            let concrete = if let Some(len_e) = array_infer_len_expr
                && !args.is_empty()
                && let Ok((cv, _)) =
                    self.sema
                        .eval_const_expr(len_e, Some(TY_USIZE), self.mod_id, self.self_ty)
                && let Some(n) = cv.as_i128()
                && n >= 0
                && let Some(arg0_ty) = self
                    .quick_infer_expr_ty(&args[0])
                    .or_else(|| self.check_expr(&args[0], None).ok().map(|h| h.ty))
                && let Some(elem_ty) = {
                    let mut inner = self.sema.types.deref_inner(arg0_ty).unwrap_or(arg0_ty);
                    let mut found = None;
                    for _ in 0..4 {
                        match self.sema.types.get(inner).clone() {
                            TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => {
                                found = Some(elem);
                                break;
                            }
                            _ => {}
                        }
                        if let Some(ve) = self.sema.vec_elem_ty(inner) {
                            found = Some(ve);
                            break;
                        }
                        if let Some(bi) = self.sema.box_inner_ty(inner) {
                            inner = bi;
                            continue;
                        }
                        if let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                            && let Some(dt) =
                                self.sema
                                    .resolve_assoc_type(inner, Some(deref_tid), "Target")
                            && dt != inner
                        {
                            inner = dt;
                            continue;
                        }
                        break;
                    }
                    found
                } {
                self.sema.types.intern_array(elem_ty, n as u64)
            } else if is_slice_infer_qself && !args.is_empty() {
                let mut h0 = self.check_expr(&args[0], None)?;
                let mut inner = self.sema.types.deref_inner(h0.ty).unwrap_or(h0.ty);
                let mut cty = inner;
                for _ in 0..4 {
                    match self.sema.types.get(inner).clone() {
                        TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => {
                            cty = self.sema.types.intern_slice(elem);
                            break;
                        }
                        _ => {}
                    }
                    if let Some(bi) = self.sema.box_inner_ty(inner) {
                        inner = bi;
                        cty = inner;
                        continue;
                    }
                    if let Some(ve) = self.sema.vec_elem_ty(inner) {
                        cty = self.sema.types.intern_slice(ve);
                        break;
                    }
                    if let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                        && let Some(dt) =
                            self.sema
                                .resolve_assoc_type(inner, Some(deref_tid), "Target")
                        && dt != inner
                    {
                        inner = dt;
                        cty = inner;
                        continue;
                    }
                    break;
                }
                if matches!(self.sema.types.get(cty), TypeKind::Slice(_))
                    && let TypeKind::Ref { mutable, .. } = *self.sema.types.get(h0.ty)
                {
                    let target_ref = self.sema.types.intern_ref(mutable, cty);
                    if h0.ty != target_ref
                        && let Ok(coerced) = self.coerce_expr(h0.clone(), target_ref)
                    {
                        h0 = coerced;
                    }
                }
                inferred_self_recv = Some((h0, args[0].span));
                cty
            } else if let Some(ptr_mut) = ptr_infer_qself_mut
                && !args.is_empty()
            {
                let h0 = self.check_expr(&args[0], None)?;
                let pointee = self.sema.types.deref_inner(h0.ty).unwrap_or(h0.ty);
                let ptr_ty = self.sema.types.intern_ptr(ptr_mut, pointee);
                let h0_c = self.coerce_expr(h0, ptr_ty)?;
                inferred_self_recv = Some((h0_c, args[0].span));
                ptr_ty
            } else if matches!(qself.kind, TypeExprKind::Infer) {
                let mut trait_has_pin_self = false;
                let trait_has_self_param = req_trait.is_some_and(|tid| {
                    self.sema.traits[tid.0 as usize].decl.items.iter().any(|ti| {
                        let TraitItem::Fn(decl) = ti else {
                            return false;
                        };
                        if decl.name != *item {
                            return false;
                        }
                        match decl.params.first() {
                            Some(FnParam::SelfParam { .. }) => true,
                            Some(FnParam::Typed { pat, ty, .. }) => {
                                if matches!(&pat.kind, PatKind::Ident { name, .. } if name == "self")
                                {
                                    if matches!(
                                        &ty.kind,
                                        TypeExprKind::Path { segs, .. }
                                            if segs.last().map(String::as_str) == Some("Pin")
                                    ) {
                                        trait_has_pin_self = true;
                                    }
                                    true
                                } else {
                                    false
                                }
                            }
                            _ => false,
                        }
                    })
                });
                if trait_has_self_param && !args.is_empty() {
                    let h0 = self.check_expr(&args[0], None)?;
                    let pin_target = self
                        .sema
                        .pin_inner_ty(h0.ty)
                        .and_then(|p| self.sema.types.deref_inner(p).or(Some(p)));
                    let has_local_impl = |this: &Sema, cand: TypeId| {
                        req_trait.is_some_and(|tid| {
                            this.local_trait_impl_methods
                                .contains_key(&(cand, tid, item.clone()))
                        })
                    };
                    let cty = if trait_has_pin_self
                        && let Some(pt) = pin_target
                        && (has_local_impl(self.sema, pt)
                            || matches!(self.sema.types.get(pt), TypeKind::DynTrait(_))
                            || self
                                .sema
                                .find_trait_impl_method_with_trait_args(
                                    pt,
                                    item,
                                    req_trait,
                                    &resolved_trait_args,
                                )
                                .is_some())
                    {
                        pt
                    } else if has_local_impl(self.sema, h0.ty)
                        || self
                            .sema
                            .find_trait_impl_method_with_trait_args(
                                h0.ty,
                                item,
                                req_trait,
                                &resolved_trait_args,
                            )
                            .is_some()
                    {
                        h0.ty
                    } else if let Some(pt) = pin_target
                        && (has_local_impl(self.sema, pt)
                            || matches!(self.sema.types.get(pt), TypeKind::DynTrait(_))
                            || self
                                .sema
                                .find_trait_impl_method_with_trait_args(
                                    pt,
                                    item,
                                    req_trait,
                                    &resolved_trait_args,
                                )
                                .is_some())
                    {
                        pt
                    } else if let Some(inner) = self.sema.types.deref_inner(h0.ty)
                        && (has_local_impl(self.sema, inner)
                            || self
                                .sema
                                .find_trait_impl_method_with_trait_args(
                                    inner,
                                    item,
                                    req_trait,
                                    &resolved_trait_args,
                                )
                                .is_some())
                    {
                        inner
                    } else {
                        h0.ty
                    };
                    inferred_self_recv = Some((h0, args[0].span));
                    cty
                } else if let Some(exp) = expected {
                    exp
                } else {
                    self.sema.resolve_type(qself, self.mod_id, self.self_ty)?
                }
            } else {
                self.sema.resolve_type(qself, self.mod_id, self.self_ty)?
            };
            if trait_args_had_infer && let Some(tid) = req_trait {
                let tdecl = self.sema.traits[tid.0 as usize].decl.clone();
                let tmod = self.sema.traits[tid.0 as usize].mod_id;
                if let Some(tm) = tdecl.items.iter().find_map(|ti| match ti {
                    TraitItem::Fn(f) if f.name == *item => Some(f.clone()),
                    _ => None,
                }) {
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    let mut gens = tdecl.generics.clone();
                    gens.extend(tm.generics.iter().cloned());
                    for (p, a) in tm.params.iter().zip(args.iter()) {
                        if let FnParam::Typed { ty: pte, .. } = p
                            && let Some(aty) = self.quick_infer_expr_ty(a)
                        {
                            self.sema.unify_type_expr(
                                pte,
                                aty,
                                &gens,
                                &mut inf_t,
                                &mut inf_c,
                                tmod,
                                Some(concrete),
                            );
                        }
                    }
                    if let (Some(ret_te), Some(exp_ty)) = (&tm.ret, expected) {
                        self.sema.unify_type_expr(
                            ret_te,
                            exp_ty,
                            &gens,
                            &mut inf_t,
                            &mut inf_c,
                            tmod,
                            Some(concrete),
                        );
                    }
                    resolved_trait_args.clear();
                    for (gp, ga) in tdecl.generics.iter().zip(trait_args.iter()) {
                        let GenericArg::Type(te) = ga else {
                            continue;
                        };
                        if !type_expr_has_infer(te)
                            && let Ok(t) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                        {
                            resolved_trait_args.push(t);
                        } else if let GenericParam::Type { name: gname, .. } = gp
                            && let Some(&raw_t) = inf_t.get(gname)
                        {
                            let adapted = if matches!(
                                &te.kind,
                                TypeExprKind::Slice(inner) if matches!(inner.kind, TypeExprKind::Infer)
                            ) {
                                match self.sema.types.get(raw_t).clone() {
                                    TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => {
                                        self.sema.types.intern_slice(elem)
                                    }
                                    _ => raw_t,
                                }
                            } else {
                                raw_t
                            };
                            resolved_trait_args.push(adapted);
                        }
                    }
                }
            }
            if let Some(tid) = req_trait {
                let t_gens = self.sema.traits[tid.0 as usize].decl.generics.clone();
                let t_mod = self.sema.traits[tid.0 as usize].mod_id;
                for gp in t_gens.iter().skip(resolved_trait_args.len()) {
                    if let GenericParam::Type {
                        default: Some(def_te),
                        ..
                    } = gp
                        && let Ok(def_ty) = self.sema.resolve_type(def_te, t_mod, Some(concrete))
                    {
                        resolved_trait_args.push(def_ty);
                    }
                }
            }
            let call_args = if inferred_self_recv.is_some() {
                &args[1..]
            } else {
                args
            };
            if req_trait.is_none() {
                if ty_args.is_empty()
                    && args.len() == 1
                    && item == "from_bits"
                    && (concrete == TY_F32 || concrete == TY_F64)
                {
                    let int_ty = if concrete == TY_F32 { TY_U32 } else { TY_U64 };
                    let ha = self.check_expr(&args[0], Some(int_ty))?;
                    let ha = self.coerce_expr(ha, int_ty)?;
                    return Ok(HirExpr {
                        kind: HirExprKind::BuiltinFloat {
                            op: BuiltinFloatOp::FromBits,
                            lhs: Box::new(ha),
                            rhs: None,
                        },
                        ty: concrete,
                        span,
                    });
                }
                if ty_args.is_empty()
                    && args.len() == 1
                    && item == "to_bits"
                    && (concrete == TY_F32 || concrete == TY_F64)
                {
                    let int_ty = if concrete == TY_F32 { TY_U32 } else { TY_U64 };
                    let ha = self.check_expr(&args[0], Some(concrete))?;
                    let ha = self.coerce_expr(ha, concrete)?;
                    return Ok(HirExpr {
                        kind: HirExprKind::BuiltinFloat {
                            op: BuiltinFloatOp::ToBits,
                            lhs: Box::new(ha),
                            rhs: None,
                        },
                        ty: int_ty,
                        span,
                    });
                }
                if (ty_args.is_empty() || item == "to_int_unchecked")
                    && !args.is_empty()
                    && (self.sema.types.is_int(concrete) || self.sema.types.is_float(concrete))
                    && Self::is_builtin_primitive_assoc_method(item)
                    && let Ok(hrecv) = self.check_expr(&args[0], Some(concrete))
                    && let Ok(hrecv) = self.coerce_expr(hrecv, concrete)
                    && let Some(res) = self.try_builtin_primitive_method(
                        &hrecv,
                        item,
                        ty_args,
                        &args[1..],
                        expected,
                        span,
                    )?
                {
                    return Ok(res);
                }
                if matches!(self.sema.types.get(concrete), TypeKind::Ptr { .. }) && !args.is_empty()
                {
                    let (hrecv, rspan) = if let Some((h, sp)) = inferred_self_recv.take() {
                        (h, sp)
                    } else {
                        let h = self.check_expr(&args[0], Some(concrete))?;
                        (self.coerce_expr(h, concrete)?, args[0].span)
                    };
                    return self.check_method_call_on_hir(
                        hrecv,
                        rspan,
                        item,
                        ty_args,
                        &args[1..],
                        expected,
                        span,
                        0,
                    );
                }
                if matches!(
                    self.sema.types.get(concrete),
                    TypeKind::Slice(_) | TypeKind::Str | TypeKind::Array { .. }
                ) && !args.is_empty()
                    && !matches!(item.as_str(), "from" | "try_from")
                {
                    let mut hrecv = if let Some((h, _)) = inferred_self_recv.clone() {
                        h
                    } else {
                        self.check_expr(&args[0], None)?
                    };
                    while let TypeKind::Ref { inner, .. } = *self.sema.types.get(hrecv.ty)
                        && matches!(self.sema.types.get(inner), TypeKind::Ref { .. })
                    {
                        let rspan = hrecv.span;
                        hrecv = HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(hrecv),
                            },
                            ty: inner,
                            span: rspan,
                        };
                    }
                    if let Some(res) = self.try_builtin_slice_or_array_method(
                        hrecv,
                        item,
                        ty_args,
                        &args[1..],
                        expected,
                        span,
                    )? {
                        return Ok(res);
                    }
                }
                if ty_args.is_empty()
                    && let Some(fid) = self.sema.get_inherent_method(concrete, item)
                {
                    let skip_inherent_for_trait = !self.sema.subst_stack.is_empty()
                        && matches!(qself.kind, TypeExprKind::Qualified { .. })
                        && args.len() == 1
                        && self.sema.fn_sigs[fid.0 as usize].params.len() == 1
                        && self.quick_infer_expr_ty(&args[0]).is_some_and(|a0_ty| {
                            a0_ty != self.sema.fn_sigs[fid.0 as usize].params[0]
                        })
                        && self
                            .sema
                            .find_trait_impl_method(concrete, item, None)
                            .is_some();
                    if !skip_inherent_for_trait {
                        return self.call_concrete_fn(fid, args, span);
                    }
                }
                if let Some((impl_idx, impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
                    self.sema.find_generic_impl_method(concrete, item)
                {
                    let impl_generics = self.sema.generic_impls[impl_idx].block.generics.clone();
                    return self.call_generic_fn_or_method(
                        MonoFnKey::ImplMethod {
                            impl_idx,
                            method_name: item.clone(),
                        },
                        imp_mod,
                        imp_file,
                        Some(concrete),
                        &impl_generics,
                        Some(&impl_subst),
                        &fdecl,
                        &fattrs,
                        ty_args,
                        None,
                        args,
                        expected,
                        span,
                    );
                }
            }
            if matches!(self.sema.types.get(concrete), TypeKind::DynTrait(_))
                && req_trait.is_some()
                && !args.is_empty()
            {
                let h0 = if let Some((h, _)) = inferred_self_recv.clone() {
                    h
                } else {
                    self.check_expr(&args[0], None)?
                };
                if let Some((dyn_recv, dyn_ty)) = self.peel_to_dyn_ref(h0.clone())
                    && let Some(res) = self.try_emit_dyn_method_call(
                        &h0,
                        dyn_recv,
                        dyn_ty,
                        req_trait,
                        item,
                        &args[1..],
                        span,
                    )?
                {
                    return Ok(res);
                }
            }
            if let Some(tid) = req_trait
                && let Some(&fid) =
                    self.sema
                        .local_trait_impl_methods
                        .get(&(concrete, tid, item.clone()))
            {
                if let Some((h0, _)) = inferred_self_recv.clone() {
                    self.sema.ensure_rpit_fn_checked(fid)?;
                    let sig = self.sema.fn_sigs[fid.0 as usize].clone();
                    if sig.params.len() == 1 + call_args.len() {
                        let mut hargs = Vec::with_capacity(sig.params.len());
                        hargs.push(self.coerce_expr(h0, sig.params[0])?);
                        for (a, &pt) in call_args.iter().zip(sig.params.iter().skip(1)) {
                            let ha = self.check_expr(a, Some(pt))?;
                            hargs.push(self.coerce_expr(ha, pt)?);
                        }
                        return Ok(HirExpr {
                            kind: HirExprKind::CallDirect {
                                callee: fid,
                                args: hargs,
                            },
                            ty: sig.ret,
                            span,
                        });
                    }
                } else {
                    return self.call_concrete_fn(fid, args, span);
                }
            }
            let mut found_qtrait = None;
            if req_trait.is_none()
                && resolved_trait_args.is_empty()
                && let TypeExprKind::Qualified {
                    self_ty: q_self_te,
                    trait_path: Some(q_tp),
                    trait_args: q_ta,
                    assoc: q_assoc,
                    ..
                } = &qself.kind
                && let Some(q_tid) = self.sema.resolve_trait_path(q_tp, self.mod_id)
                && let Ok(q_self_ty) = self.sema.resolve_type(q_self_te, self.mod_id, self.self_ty)
            {
                let tr = &self.sema.traits[q_tid.0 as usize];
                let tr_mod = tr.mod_id;
                let tr_gens = tr.decl.generics.clone();
                let assoc_bounds = tr.decl.items.iter().find_map(|ti| match ti {
                    TraitItem::Type {
                        name,
                        trait_bound_args,
                        ..
                    } if name == q_assoc => Some(trait_bound_args.clone()),
                    _ => None,
                });
                if let Some(bounds) = assoc_bounds {
                    let mut tr_subst = SubstEnv::default();
                    let mut ti = 0usize;
                    for ga in q_ta {
                        if let GenericArg::Type(ate) = ga {
                            while ti < tr_gens.len()
                                && !matches!(tr_gens[ti], GenericParam::Type { .. })
                            {
                                ti += 1;
                            }
                            if let Some(GenericParam::Type { name, .. }) = tr_gens.get(ti)
                                && let Ok(at) =
                                    self.sema.resolve_type(ate, self.mod_id, self.self_ty)
                            {
                                tr_subst.types.insert(name.clone(), at);
                            }
                            ti += 1;
                        }
                    }
                    let pushed = !tr_subst.types.is_empty();
                    if pushed {
                        self.sema.subst_stack.push(tr_subst);
                    }
                    for (bpath, bargs) in &bounds {
                        let Some(btid) = self.sema.resolve_trait_path(bpath, tr_mod) else {
                            continue;
                        };
                        let mut rbargs = Vec::with_capacity(bargs.len());
                        let mut ok_b = true;
                        for ba in bargs {
                            if let GenericArg::Type(bte) = ba {
                                if let Ok(bt) = self.sema.resolve_type(bte, tr_mod, Some(q_self_ty))
                                {
                                    rbargs.push(bt);
                                } else {
                                    ok_b = false;
                                    break;
                                }
                            }
                        }
                        if ok_b
                            && !rbargs.is_empty()
                            && let Some(m) = self.sema.find_trait_impl_method_with_trait_args(
                                concrete,
                                item,
                                Some(btid),
                                &rbargs,
                            )
                        {
                            found_qtrait = Some(m);
                            break;
                        }
                    }
                    if pushed {
                        self.sema.subst_stack.pop();
                    }
                }
            }
            if found_qtrait.is_none() && resolved_trait_args.is_empty() && !call_args.is_empty() {
                let mut arg_tys = Vec::with_capacity(call_args.len());
                let mut all_ok = true;
                for a in call_args {
                    if let Some(at) = self.quick_infer_expr_ty(a) {
                        arg_tys.push(at);
                    } else if item == "try_from"
                        && call_args.len() == 1
                        && let TypeKind::Array { elem, .. } = *self.sema.types.get(concrete)
                        && matches!(
                            &a.kind,
                            ExprKind::Block { block: vb, .. }
                                if vb.tail.as_deref().is_some_and(|t| {
                                    is_var_path(t, "__vec_buf") || is_var_path(t, "__vec_lit")
                                })
                        )
                        && let Some(vgid) = self.sema.core_vec_gid()
                        && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                            vgid,
                            vec![MonoArg::Type(elem)],
                            a.span,
                        )
                    {
                        arg_tys.push(vty);
                    } else if let Ok(ha) = self.check_expr(a, None) {
                        arg_tys.push(ha.ty);
                    } else {
                        all_ok = false;
                        break;
                    }
                }
                if all_ok {
                    if item == "extend"
                        && arg_tys.len() == 2
                        && let Some(ii_tid) = self.sema.core_trait_id("iter", "IntoIterator")
                        && let Some(item_ty) =
                            self.sema
                                .resolve_assoc_type(arg_tys[1], Some(ii_tid), "Item")
                    {
                        found_qtrait = self.sema.find_trait_impl_method_with_trait_args(
                            concrete,
                            item,
                            req_trait,
                            &[item_ty],
                        );
                    }
                    if found_qtrait.is_none() {
                        found_qtrait = self
                            .find_assoc_trait_method_by_args(concrete, item, &arg_tys, req_trait)
                            .or_else(|| {
                                self.sema.find_trait_impl_method_with_trait_args(
                                    concrete, item, req_trait, &arg_tys,
                                )
                            });
                    }
                }
            }
            if found_qtrait.is_none() {
                found_qtrait = self.sema.find_trait_impl_method_with_trait_args(
                    concrete,
                    item,
                    req_trait,
                    &resolved_trait_args,
                );
            }
            if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = found_qtrait {
                let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
                return self.call_generic_fn_or_method(
                    MonoFnKey::TraitMethod {
                        impl_idx,
                        method_name: item.clone(),
                    },
                    fn_mod,
                    fn_file,
                    Some(concrete),
                    &impl_generics,
                    Some(&impl_subst),
                    &fdecl,
                    &fattrs,
                    ty_args,
                    inferred_self_recv,
                    call_args,
                    expected,
                    span,
                );
            }
            // Fallback for `<T as Clone>::clone(&x)` on closures, fn pointers, Copy types, or
            // structural-clone values without an explicit `impl Clone`.
            if item == "clone"
                && ty_args.is_empty()
                && (req_trait.is_none() || req_trait == self.sema.core_trait_id("clone", "Clone"))
            {
                let harg = if let Some((h0, _)) = inferred_self_recv {
                    Some(h0)
                } else if call_args.len() == 1 {
                    let ref_ty = self.sema.types.intern_ref(false, concrete);
                    Some(self.check_expr(&call_args[0], Some(ref_ty))?)
                } else {
                    None
                };
                if let Some(harg) = harg {
                    let derefed = if self.sema.types.deref_inner(harg.ty) == Some(concrete) {
                        HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(harg.clone()),
                            },
                            ty: concrete,
                            span,
                        }
                    } else if harg.ty == concrete {
                        harg.clone()
                    } else {
                        let ref_ty = self.sema.types.intern_ref(false, concrete);
                        let coerced = self.coerce_expr(harg.clone(), ref_ty)?;
                        HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(coerced),
                            },
                            ty: concrete,
                            span,
                        }
                    };
                    if !self.sema.type_needs_drop(concrete) {
                        return Ok(self.materialize_copy_clone(derefed, span));
                    }
                    return self.emit_structural_clone(harg, derefed, span);
                }
            }
            let targs_desc = if resolved_trait_args.is_empty() {
                String::new()
            } else {
                let ts: Vec<String> = resolved_trait_args
                    .iter()
                    .map(|&t| self.sema.types.type_name(t))
                    .collect();
                alloc::format!("<{}>", ts.join(", "))
            };
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "no method `{item}{targs_desc}` found for `{}`",
                    self.sema.types.type_name(concrete)
                ),
            ));
        }

        if let ExprKind::Path {
            segs,
            parent_ty_args,
            ty_args,
        } = &callee.kind
        {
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
                return Ok(HirExpr {
                    kind: HirExprKind::BuiltinFloat {
                        op: BuiltinFloatOp::FromBits,
                        lhs: Box::new(ha),
                        rhs: None,
                    },
                    ty: flt_ty,
                    span,
                });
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
                return Ok(HirExpr {
                    kind: HirExprKind::BuiltinFloat {
                        op: BuiltinFloatOp::ToBits,
                        lhs: Box::new(ha),
                        rhs: None,
                    },
                    ty: int_ty,
                    span,
                });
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
                    return Ok(HirExpr {
                        kind: HirExprKind::StrLit(self.sema.types.type_name(tid)),
                        ty: str_ref,
                        span,
                    });
                }
                if is_any_path && last == "type_name_of_val" && args.len() == 1 {
                    let ha = self.check_expr(&args[0], None)?;
                    let inner = self.sema.types.deref_inner(ha.ty).unwrap_or(ha.ty);
                    let str_ref = self.sema.types.intern_ref(false, TY_STR);
                    let name = self.sema.types.type_name(inner);
                    return Ok(HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: HirBlock {
                                stmts: vec![HirStmt::Expr { expr: ha, span }],
                                tail: Some(Box::new(HirExpr {
                                    kind: HirExprKind::StrLit(name),
                                    ty: str_ref,
                                    span,
                                })),
                                ty: str_ref,
                                span,
                            },
                        },
                        ty: str_ref,
                        span,
                    });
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
                    return Ok(HirExpr {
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
                    });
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
                        self.sema.eval_generic_type_arg(
                            &ty_args[0],
                            self.mod_id,
                            self.self_ty,
                            span,
                        )?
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
                    return Ok(HirExpr {
                        kind: HirExprKind::MakeSlice {
                            ptr: Box::new(hp),
                            len: Box::new(hl),
                        },
                        ty: ref_ty,
                        span,
                    });
                }
                if is_core_mem_or_ptr_path && last == "drop_in_place" && args.len() == 1 {
                    let arg0 = self.check_expr(&args[0], None)?;
                    let elem_ty = if ty_args.len() == 1 {
                        self.sema.eval_generic_type_arg(
                            &ty_args[0],
                            self.mod_id,
                            self.self_ty,
                            span,
                        )?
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
                        return Ok(HirExpr {
                            kind: HirExprKind::CallDirect {
                                callee: dfid,
                                args: vec![pexpr],
                            },
                            ty: TY_UNIT,
                            span,
                        });
                    }
                    return Ok(HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: HirBlock {
                                stmts: vec![HirStmt::Expr { expr: arg0, span }],
                                tail: None,
                                ty: TY_UNIT,
                                span,
                            },
                        },
                        ty: TY_UNIT,
                        span,
                    });
                }
                if last == "spin_loop"
                    && args.is_empty()
                    && ty_args.is_empty()
                    && let Some(core_mod) = self.sema.core_mod_id
                    && let Some(&hint_mod) = self.sema.modules[core_mod].submodules.get("hint")
                    && let Some(fid) = self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty)
                    && self.sema.modules[hint_mod].fns.get("spin_loop") == Some(&fid)
                {
                    return Ok(HirExpr {
                        kind: HirExprKind::AtomicOp {
                            op: HirAtomicOp::CpuRelax,
                            order: HirMemOrder::Relaxed,
                            ptr: None,
                            val: None,
                            val2: None,
                            elem_ty: TY_UNIT,
                        },
                        ty: TY_UNIT,
                        span,
                    });
                }
                if last.starts_with("__atomic_")
                    && let Some((aop, aord)) = parse_atomic_intrinsic(last)
                {
                    match aop {
                        HirAtomicOp::Fence | HirAtomicOp::CompilerFence if args.is_empty() => {
                            return Ok(HirExpr {
                                kind: HirExprKind::AtomicOp {
                                    op: aop,
                                    order: aord,
                                    ptr: None,
                                    val: None,
                                    val2: None,
                                    elem_ty: TY_UNIT,
                                },
                                ty: TY_UNIT,
                                span,
                            });
                        }
                        HirAtomicOp::Load if args.len() == 1 => {
                            let ph = self.check_expr(&args[0], None)?;
                            if let TypeKind::Ptr { inner, .. } = *self.sema.types.get(ph.ty) {
                                return Ok(HirExpr {
                                    kind: HirExprKind::AtomicOp {
                                        op: aop,
                                        order: aord,
                                        ptr: Some(Box::new(ph)),
                                        val: None,
                                        val2: None,
                                        elem_ty: inner,
                                    },
                                    ty: inner,
                                    span,
                                });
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
                                return Ok(HirExpr {
                                    kind: HirExprKind::AtomicOp {
                                        op: aop,
                                        order: aord,
                                        ptr: Some(Box::new(ph)),
                                        val: Some(Box::new(vh)),
                                        val2: None,
                                        elem_ty: inner,
                                    },
                                    ty: rty,
                                    span,
                                });
                            }
                        }
                        HirAtomicOp::Cas if args.len() == 3 => {
                            let ph = self.check_expr(&args[0], None)?;
                            if let TypeKind::Ptr { inner, .. } = *self.sema.types.get(ph.ty) {
                                let v1 = self.check_expr(&args[1], Some(inner))?;
                                let v1 = self.coerce_expr(v1, inner)?;
                                let v2 = self.check_expr(&args[2], Some(inner))?;
                                let v2 = self.coerce_expr(v2, inner)?;
                                return Ok(HirExpr {
                                    kind: HirExprKind::AtomicOp {
                                        op: aop,
                                        order: aord,
                                        ptr: Some(Box::new(ph)),
                                        val: Some(Box::new(v1)),
                                        val2: Some(Box::new(v2)),
                                        elem_ty: inner,
                                    },
                                    ty: inner,
                                    span,
                                });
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
                            ExprKind::MethodCall {
                                method,
                                ty_args: mta,
                                ..
                            } if method == "cast" && mta.is_empty()
                        ));
                    if dst_needs_expected {
                        let val_hir = self.check_expr(&args[1], None)?;
                        let elem_ty = val_hir.ty;
                        let exp_ptr = self.sema.types.intern_ptr(true, elem_ty);
                        let dst_hir = self.check_expr(&args[0], Some(exp_ptr))?;
                        let dst_hir = self.coerce_expr(dst_hir, exp_ptr)?;
                        return Ok(HirExpr {
                            kind: HirExprKind::PtrWrite {
                                dst: Box::new(dst_hir),
                                val: Box::new(val_hir),
                                unaligned,
                            },
                            ty: TY_UNIT,
                            span,
                        });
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
                        return Ok(HirExpr {
                            kind: HirExprKind::PtrWrite {
                                dst: Box::new(dst_hir),
                                val: Box::new(val_hir),
                                unaligned,
                            },
                            ty: TY_UNIT,
                            span,
                        });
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
                        return Ok(HirExpr {
                            kind: HirExprKind::BoolLit(self.sema.type_needs_drop(tid)),
                            ty: TY_BOOL,
                            span,
                        });
                    }
                    if last == "variant_count" {
                        let count = match self.sema.types.get(tid) {
                            TypeKind::Enum(e) => e.variants.len() as i128,
                            _ => 0,
                        };
                        return Ok(HirExpr {
                            kind: HirExprKind::IntLit(count),
                            ty: TY_USIZE,
                            span,
                        });
                    }
                    if last == "__is_bitwise_clone" {
                        return Ok(HirExpr {
                            kind: HirExprKind::BoolLit(self.sema.type_is_bitwise_clone(tid)),
                            ty: TY_BOOL,
                            span,
                        });
                    }
                    return Ok(HirExpr {
                        kind: if last == "size_of" {
                            HirExprKind::SizeOf(tid)
                        } else {
                            HirExprKind::AlignOf(tid)
                        },
                        ty: TY_USIZE,
                        span,
                    });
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
                            return Ok(load_vt_word(vt_ptr, field_off));
                        }
                        let vt_lid = self.alloc_local(
                            String::from("__dst_vt"),
                            TY_USIZE,
                            false,
                            false,
                            span,
                        );
                        let va_lid = self.alloc_local(
                            String::from("__dst_va"),
                            TY_USIZE,
                            false,
                            false,
                            span,
                        );
                        let mk_local = |lid| HirExpr {
                            kind: HirExprKind::Local(lid),
                            ty: TY_USIZE,
                            span,
                        };
                        let mk_let = |lid, init| HirStmt::Let {
                            pat: HirPat {
                                kind: HirPatKind::Binding {
                                    local: lid,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: TY_USIZE,
                                span,
                            },
                            init: Some(init),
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
                                    then_blk: HirBlock {
                                        stmts: Vec::new(),
                                        tail: Some(Box::new(HirExpr {
                                            kind: HirExprKind::IntLit(cap as i128),
                                            ty: TY_USIZE,
                                            span,
                                        })),
                                        ty: TY_USIZE,
                                        span,
                                    },
                                    else_expr: Some(Box::new(mk_local(rva_lid))),
                                },
                                ty: TY_USIZE,
                                span,
                            };
                            HirExpr {
                                kind: HirExprKind::Block {
                                    label_id: None,
                                    block: HirBlock {
                                        stmts: vec![mk_let(rva_lid, raw_va_expr)],
                                        tail: Some(Box::new(capped)),
                                        ty: TY_USIZE,
                                        span,
                                    },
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
                                then_blk: HirBlock {
                                    stmts: Vec::new(),
                                    tail: Some(Box::new(mk_local(va_lid))),
                                    ty: TY_USIZE,
                                    span,
                                },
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
                        return Ok(HirExpr {
                            kind: HirExprKind::Block {
                                label_id: None,
                                block: HirBlock {
                                    stmts,
                                    tail: Some(Box::new(tail)),
                                    ty: TY_USIZE,
                                    span,
                                },
                            },
                            ty: TY_USIZE,
                            span,
                        });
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
                            return Ok(tail_bytes);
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
                            return Ok(unaligned);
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
                        return Ok(HirExpr {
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
                        });
                    }
                    let target_t = if let Some(elem) = self.sema.types.fat_ptr_elem(ha.ty) {
                        elem
                    } else {
                        inner
                    };
                    return Ok(HirExpr {
                        kind: if is_size {
                            HirExprKind::SizeOf(target_t)
                        } else {
                            HirExprKind::AlignOf(target_t)
                        },
                        ty: TY_USIZE,
                        span,
                    });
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
                                RustError::new(
                                    Phase::Sema,
                                    span,
                                    "missing `core::mem::Discriminant`",
                                )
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
                                        then_blk: HirBlock {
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
                                        },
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
                                block: HirBlock {
                                    stmts: vec![HirStmt::Expr { expr: arg0, span }],
                                    tail: Some(Box::new(HirExpr {
                                        kind: HirExprKind::IntLit(0),
                                        ty: TY_U64,
                                        span,
                                    })),
                                    ty: TY_U64,
                                    span,
                                },
                            },
                            ty: TY_U64,
                            span,
                        },
                    };
                    if is_raw_val {
                        return Ok(if disc_ty == TY_U64 {
                            tag_u64
                        } else {
                            HirExpr {
                                kind: HirExprKind::Cast {
                                    expr: Box::new(tag_u64),
                                },
                                ty: disc_ty,
                                span,
                            }
                        });
                    }
                    let pd_ty = match self.sema.types.get(disc_ty) {
                        TypeKind::Struct(st) if st.fields.len() >= 2 => st.fields[1].ty,
                        _ => TY_UNIT,
                    };
                    return Ok(HirExpr {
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
                    });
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
                            HirExprKind::ConstBytes {
                                bytes: vec![0u8; sz],
                                align: al,
                                relocs: Vec::new(),
                            }
                        };
                        return Ok(HirExpr {
                            kind,
                            ty: tid,
                            span,
                        });
                    }
                }
                if is_core_mem_or_ptr_path
                    && (last == "null" || last == "null_mut")
                    && args.is_empty()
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
                        return Ok(HirExpr {
                            kind: HirExprKind::IntLit(0),
                            ty: pty,
                            span,
                        });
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
                            return Ok(ha);
                        }
                        return Ok(HirExpr {
                            kind: HirExprKind::Transmute(Box::new(ha)),
                            ty: dst,
                            span,
                        });
                    }
                }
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
                    parent_ty_args.as_slice()
                } else {
                    ty_args.as_slice()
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
                // Associated function on a turbofished generic type: `Pair::<i32, f64>::new(1, 2.0)`.
                if segs.len() >= 2
                    && !parent_ty_args.is_empty()
                    && let Some(gid) = self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                {
                    let fn_name = segs.last().unwrap();
                    let has_infer = parent_ty_args
                        .iter()
                        .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t)));
                    if has_infer {
                        let (eff_gid, prefilled) =
                            self.unwrap_generic_type_alias_with_args(gid, parent_ty_args, span)?;
                        if let Some((imp_idx, imp, fdecl, fattrs)) = self
                            .sema
                            .find_generic_impl_for_type_template(eff_gid, fn_name)
                        {
                            return self.call_uninstantiated_assoc_fn(
                                imp_idx, &imp, &fdecl, &fattrs, &prefilled, ty_args, args,
                                expected, span,
                            );
                        }
                        // Trait assoc fn on a turbofished generic type with `_`, e.g.
                        // `ContextSpecific::<_>::decode(reader)?` where `expected` supplies
                        // the concrete instantiation (possibly wrapped in `Result` / `Option`).
                        let exp_target_ty = expected.and_then(|mut cur| {
                            for _ in 0..3 {
                                if self
                                    .sema
                                    .mono_type_origin
                                    .get(&cur)
                                    .is_some_and(|&(og, _)| og == eff_gid)
                                {
                                    return Some(cur);
                                }
                                if let TypeKind::Enum(et) = self.sema.types.get(cur)
                                    && let Some(v) = et.variants.iter().find(|v| {
                                        matches!(v.name.as_str(), "Ok" | "Some")
                                            && v.fields.len() == 1
                                    })
                                {
                                    cur = v.fields[0].ty;
                                    continue;
                                }
                                break;
                            }
                            None
                        });
                        if let Some(target_ty) = exp_target_ty
                            && let Some((impl_idx, imp_subst, fdecl, fattrs, imp_mod, imp_file)) =
                                self.sema.find_trait_impl_method(target_ty, fn_name, None)
                        {
                            let impl_generics =
                                self.sema.trait_impls[impl_idx].block.generics.clone();
                            return self.call_generic_fn_or_method(
                                MonoFnKey::TraitMethod {
                                    impl_idx,
                                    method_name: fn_name.clone(),
                                },
                                imp_mod,
                                imp_file,
                                Some(target_ty),
                                &impl_generics,
                                Some(&imp_subst),
                                &fdecl,
                                &fattrs,
                                ty_args,
                                None,
                                args,
                                expected,
                                span,
                            );
                        }
                        // Fallback for trait assoc calls on a turbofished type whose only `_`
                        // appears under a raw pointer (e.g. `CFArray::<CFDictionary<CFString, *const _>>::wrap_under_create_rule`).
                        fn fill_raw_ptr_infer(te: &TypeExpr) -> TypeExpr {
                            match &te.kind {
                                TypeExprKind::Ptr { mutable, inner }
                                    if matches!(inner.kind, TypeExprKind::Infer) =>
                                {
                                    TypeExpr {
                                        kind: TypeExprKind::Ptr {
                                            mutable: *mutable,
                                            inner: Box::new(TypeExpr {
                                                kind: TypeExprKind::Path {
                                                    segs: vec![String::from("u8")],
                                                    args: Vec::new(),
                                                },
                                                span: inner.span,
                                            }),
                                        },
                                        span: te.span,
                                    }
                                }
                                TypeExprKind::Path { segs, args } => TypeExpr {
                                    kind: TypeExprKind::Path {
                                        segs: segs.clone(),
                                        args: args
                                            .iter()
                                            .map(|ga| match ga {
                                                GenericArg::Type(t) => {
                                                    GenericArg::Type(fill_raw_ptr_infer(t))
                                                }
                                                other => other.clone(),
                                            })
                                            .collect(),
                                    },
                                    span: te.span,
                                },
                                TypeExprKind::Tuple(es) => TypeExpr {
                                    kind: TypeExprKind::Tuple(
                                        es.iter().map(fill_raw_ptr_infer).collect(),
                                    ),
                                    span: te.span,
                                },
                                TypeExprKind::Ref { mutable, inner } => TypeExpr {
                                    kind: TypeExprKind::Ref {
                                        mutable: *mutable,
                                        inner: Box::new(fill_raw_ptr_infer(inner)),
                                    },
                                    span: te.span,
                                },
                                TypeExprKind::Ptr { mutable, inner } => TypeExpr {
                                    kind: TypeExprKind::Ptr {
                                        mutable: *mutable,
                                        inner: Box::new(fill_raw_ptr_infer(inner)),
                                    },
                                    span: te.span,
                                },
                                _ => te.clone(),
                            }
                        }
                        let filled_args: Vec<GenericArg> = parent_ty_args
                            .iter()
                            .map(|ga| match ga {
                                GenericArg::Type(t) => GenericArg::Type(fill_raw_ptr_infer(t)),
                                other => other.clone(),
                            })
                            .collect();
                        if !filled_args
                            .iter()
                            .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t)))
                            && let Ok(target_ty) = self.sema.instantiate_generic_type(
                                gid,
                                &filled_args,
                                self.mod_id,
                                self.self_ty,
                                callee.span,
                            )
                            && let Some((impl_idx, imp_subst, fdecl, fattrs, imp_mod, imp_file)) =
                                self.sema.find_trait_impl_method(target_ty, fn_name, None)
                        {
                            let impl_generics =
                                self.sema.trait_impls[impl_idx].block.generics.clone();
                            return self.call_generic_fn_or_method(
                                MonoFnKey::TraitMethod {
                                    impl_idx,
                                    method_name: fn_name.clone(),
                                },
                                imp_mod,
                                imp_file,
                                Some(target_ty),
                                &impl_generics,
                                Some(&imp_subst),
                                &fdecl,
                                &fattrs,
                                ty_args,
                                None,
                                args,
                                expected,
                                span,
                            );
                        }
                    } else {
                        let target_ty = self.sema.instantiate_generic_type(
                            gid,
                            parent_ty_args,
                            self.mod_id,
                            self.self_ty,
                            callee.span,
                        )?;
                        if ty_args.is_empty()
                            && let Some(fid) = self.sema.get_inherent_method(target_ty, fn_name)
                        {
                            return self.call_concrete_fn(fid, args, span);
                        }
                        if let Some((impl_idx, impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
                            self.sema.find_generic_impl_method(target_ty, fn_name)
                        {
                            let impl_generics =
                                self.sema.generic_impls[impl_idx].block.generics.clone();
                            return self.call_generic_fn_or_method(
                                MonoFnKey::ImplMethod {
                                    impl_idx,
                                    method_name: fn_name.clone(),
                                },
                                imp_mod,
                                imp_file,
                                Some(target_ty),
                                &impl_generics,
                                Some(&impl_subst),
                                &fdecl,
                                &fattrs,
                                ty_args,
                                None,
                                args,
                                expected,
                                span,
                            );
                        }
                        let mut found_turbo_trait = None;
                        let has_untyped_closure_arg = args.iter().any(|a| {
                            matches!(
                                &a.kind,
                                ExprKind::Closure { params, .. }
                                    if params
                                        .iter()
                                        .any(|p| p.ty.as_ref().is_none_or(type_expr_has_infer))
                            )
                        });
                        if !args.is_empty() && !has_untyped_closure_arg {
                            let mut arg_tys = Vec::with_capacity(args.len());
                            let mut all_ok = true;
                            for a in args {
                                if fn_name == "from"
                                    && args.len() == 1
                                    && matches!(&a.kind, ExprKind::Array(es) if es.is_empty())
                                {
                                    all_ok = false;
                                    break;
                                }
                                if let Ok(ha) = self.check_expr(a, None) {
                                    arg_tys.push(ha.ty);
                                } else {
                                    all_ok = false;
                                    break;
                                }
                            }
                            if all_ok {
                                found_turbo_trait = self
                                    .find_assoc_trait_method_by_args(
                                        target_ty, fn_name, &arg_tys, None,
                                    )
                                    .or_else(|| {
                                        self.sema.find_trait_impl_method_with_trait_args(
                                            target_ty, fn_name, None, &arg_tys,
                                        )
                                    });
                            }
                        }
                        if found_turbo_trait.is_none() {
                            found_turbo_trait =
                                self.sema.find_trait_impl_method(target_ty, fn_name, None);
                        }
                        if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) =
                            found_turbo_trait
                        {
                            let impl_generics =
                                self.sema.trait_impls[impl_idx].block.generics.clone();
                            return self.call_generic_fn_or_method(
                                MonoFnKey::TraitMethod {
                                    impl_idx,
                                    method_name: fn_name.clone(),
                                },
                                fn_mod,
                                fn_file,
                                Some(target_ty),
                                &impl_generics,
                                Some(&impl_subst),
                                &fdecl,
                                &fattrs,
                                ty_args,
                                None,
                                args,
                                expected,
                                span,
                            );
                        }
                    }
                }

                // Concrete free or associated function.
                if parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && let Some(fid) = self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty)
                {
                    let arity_ok = segs.len() < 2
                        || self.sema.fn_sigs[fid.0 as usize].params.len() == args.len()
                        || self
                            .sema
                            .resolve_type_path_or_assoc(
                                &segs[..segs.len() - 1],
                                self.mod_id,
                                self.self_ty,
                            )
                            .and_then(|ct| {
                                self.sema
                                    .find_trait_impl_method(ct, segs.last().unwrap(), None)
                            })
                            .is_none();
                    if arity_ok {
                        return self.call_concrete_fn(fid, args, span);
                    }
                }
                if parent_ty_args.is_empty()
                    && ty_args.len() == 1
                    && let Some(c_expr) = match &ty_args[0] {
                        GenericArg::Const(e) => Some(e.clone()),
                        GenericArg::Type(TypeExpr {
                            kind:
                                TypeExprKind::Path {
                                    segs: csegs,
                                    args: cargs,
                                },
                            span: csp,
                        }) if cargs.is_empty() => Some(Expr {
                            kind: ExprKind::Path {
                                segs: csegs.clone(),
                                parent_ty_args: Vec::new(),
                                ty_args: Vec::new(),
                            },
                            span: *csp,
                        }),
                        _ => None,
                    }
                    && self
                        .sema
                        .resolve_generic_fn_path(segs, self.mod_id)
                        .is_none()
                    && let Some(fid) = self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty)
                    && self.sema.fn_sigs[fid.0 as usize].params.len() == args.len() + 1
                {
                    let mut ext_args = args.to_vec();
                    ext_args.push(c_expr);
                    return self.call_concrete_fn(fid, &ext_args, span);
                }

                // Generic free function: `foo::<i32>(x)` or `foo(x)`.
                if parent_ty_args.is_empty()
                    && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                {
                    let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                    if expected.is_none()
                        && ty_args.is_empty()
                        && args.is_empty()
                        && tpl.decl.name == "empty"
                        && tpl.decl.generics.len() == 1
                        && let Some(item_ty) = self.rpit_iter_item
                        && let Some(empty_gid) = self.sema.resolve_generic_type_path(
                            &[
                                String::new(),
                                String::from("core"),
                                String::from("iter"),
                                String::from("Empty"),
                            ],
                            self.mod_id,
                        )
                        && let Ok(empty_ty) = self.sema.instantiate_generic_type_mono(
                            empty_gid,
                            vec![MonoArg::Type(item_ty)],
                            span,
                        )
                    {
                        return self.call_generic_fn_or_method(
                            MonoFnKey::Free(gfid),
                            tpl.mod_id,
                            tpl.file,
                            None,
                            &[],
                            None,
                            &tpl.decl,
                            &tpl.attrs,
                            ty_args,
                            None,
                            args,
                            Some(empty_ty),
                            span,
                        );
                    }
                    let eff_pending_targs;
                    let pass_ty_args = if expected.is_none()
                        && ty_args.is_empty()
                        && args.is_empty()
                        && tpl.decl.name == "pending"
                        && tpl.decl.generics.len() == 1
                    {
                        eff_pending_targs = vec![GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::Never,
                            span,
                        })];
                        &eff_pending_targs[..]
                    } else {
                        ty_args
                    };
                    let res = self.call_generic_fn_or_method(
                        MonoFnKey::Free(gfid),
                        tpl.mod_id,
                        tpl.file,
                        None,
                        &[],
                        None,
                        &tpl.decl,
                        &tpl.attrs,
                        pass_ty_args,
                        None,
                        args,
                        expected,
                        span,
                    );
                    if res.is_err()
                        && expected.is_none()
                        && self.expected_closure_sig.is_none()
                        && tpl.decl.name == "from_fn"
                        && args.len() == 1
                        && let Some(item_ty) = self.rpit_iter_item
                        && let Some(opt_gid) = self.sema.core_option_gid()
                        && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(item_ty)],
                            span,
                        )
                    {
                        let saved_csig = self
                            .expected_closure_sig
                            .replace((Vec::new(), Some(opt_ty)));
                        let retry = self.call_generic_fn_or_method(
                            MonoFnKey::Free(gfid),
                            tpl.mod_id,
                            tpl.file,
                            None,
                            &[],
                            None,
                            &tpl.decl,
                            &tpl.attrs,
                            pass_ty_args,
                            None,
                            args,
                            expected,
                            span,
                        );
                        self.expected_closure_sig = saved_csig;
                        return retry;
                    }
                    return res;
                }

                // Associated function on a resolved concrete or projected associated type
                // (e.g. `Self::new(...)`, `Self::Bits::from_str_radix(...)`).
                if segs.len() >= 2
                    && parent_ty_args.is_empty()
                    && let Some(parent_ty) = self.sema.resolve_type_path_or_assoc(
                        &segs[..segs.len() - 1],
                        self.mod_id,
                        self.self_ty,
                    )
                {
                    let fn_name = segs.last().unwrap();
                    if let TypeKind::DynTrait(dt) = self.sema.types.get(parent_ty).clone()
                        && !args.is_empty()
                    {
                        let h0 = self.check_expr(&args[0], None)?;
                        if let Some((dyn_recv, dyn_ty)) = self.peel_to_dyn_ref(h0.clone())
                            && let Some(res) = self.try_emit_dyn_method_call(
                                &h0,
                                dyn_recv,
                                dyn_ty,
                                Some(TraitId(dt.trait_id as u32)),
                                fn_name,
                                &args[1..],
                                span,
                            )?
                        {
                            return Ok(res);
                        }
                    }
                    // A generic type parameter `T` has no inherent methods; `T::method(...)`
                    // must resolve exclusively against trait impls even after monomorphization.
                    let is_type_param =
                        segs.len() == 2 && self.sema.lookup_subst_type(&segs[0]).is_some();
                    let is_str_trait_assoc =
                        matches!(self.sema.types.get(parent_ty), TypeKind::Str)
                            && self
                                .sema
                                .find_trait_impl_method(parent_ty, fn_name, None)
                                .is_some_and(|(_, _, fdecl, _, _, _)| {
                                    !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                                });
                    if !is_type_param
                        && !is_str_trait_assoc
                        && matches!(self.sema.types.get(parent_ty), TypeKind::Str)
                        && !args.is_empty()
                    {
                        if matches!(
                            fn_name.as_str(),
                            "from_utf8"
                                | "from_utf8_mut"
                                | "from_utf8_unchecked"
                                | "from_utf8_unchecked_mut"
                        ) && let Some(fid) = self.sema.resolve_fn_path(
                            &[
                                String::new(),
                                String::from("core"),
                                String::from("str"),
                                fn_name.clone(),
                            ],
                            self.mod_id,
                            self.self_ty,
                        ) {
                            return self.call_concrete_fn(fid, args, span);
                        }
                        let hrecv = self.check_expr(&args[0], None)?;
                        return self.check_method_call_on_hir(
                            hrecv,
                            args[0].span,
                            fn_name,
                            ty_args,
                            &args[1..],
                            expected,
                            span,
                            0,
                        );
                    }
                    if !is_type_param
                        && (ty_args.is_empty() || fn_name == "to_int_unchecked")
                        && !args.is_empty()
                        && (self.sema.types.is_int(parent_ty)
                            || self.sema.types.is_float(parent_ty))
                        && Self::is_builtin_primitive_assoc_method(fn_name)
                        && let Ok(hrecv) = self.check_expr(&args[0], Some(parent_ty))
                        && let Ok(hrecv) = self.coerce_expr(hrecv, parent_ty)
                        && let Some(res) = self.try_builtin_primitive_method(
                            &hrecv,
                            fn_name,
                            ty_args,
                            &args[1..],
                            expected,
                            span,
                        )?
                    {
                        return Ok(res);
                    }
                    if !is_type_param
                        && ty_args.is_empty()
                        && let Some(fid) = self.sema.get_inherent_method(parent_ty, fn_name)
                        && (self.sema.fn_sigs[fid.0 as usize].params.len() == args.len()
                            || self
                                .sema
                                .find_trait_impl_method(parent_ty, fn_name, None)
                                .is_none())
                    {
                        return self.call_concrete_fn(fid, args, span);
                    }
                    if !is_type_param
                        && let Some((impl_idx, impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
                            self.sema.find_generic_impl_method(parent_ty, fn_name)
                        && (fdecl.params.len() == args.len()
                            || self
                                .sema
                                .find_trait_impl_method(parent_ty, fn_name, None)
                                .is_none())
                    {
                        let impl_generics =
                            self.sema.generic_impls[impl_idx].block.generics.clone();
                        return self.call_generic_fn_or_method(
                            MonoFnKey::ImplMethod {
                                impl_idx,
                                method_name: fn_name.clone(),
                            },
                            imp_mod,
                            imp_file,
                            Some(parent_ty),
                            &impl_generics,
                            Some(&impl_subst),
                            &fdecl,
                            &fattrs,
                            ty_args,
                            None,
                            args,
                            expected,
                            span,
                        );
                    }
                    let mut found_trait_m = None;
                    let bound_tids: Vec<TraitId> = if is_type_param {
                        self.type_param_trait_bounds
                            .get(&segs[0])
                            .cloned()
                            .unwrap_or_default()
                    } else {
                        Vec::new()
                    };
                    let has_untyped_closure_arg = args.iter().any(|a| {
                        matches!(
                            &a.kind,
                            ExprKind::Closure { params, .. }
                                if params
                                    .iter()
                                    .any(|p| p.ty.as_ref().is_none_or(type_expr_has_infer))
                        )
                    });
                    if !args.is_empty() && !has_untyped_closure_arg {
                        let from_vec_hint = if fn_name == "from" && args.len() == 1 {
                            let is_vec_like = matches!(
                                &args[0].kind,
                                ExprKind::MethodCall { method, args: ma, .. }
                                    if method == "to_vec" && ma.is_empty()
                            ) || matches!(
                                &args[0].kind,
                                ExprKind::Block { block, .. }
                                    if block.tail.as_deref().is_some_and(|t| {
                                        is_var_path(t, "__v")
                                            || is_var_path(t, "__vec_lit")
                                            || is_var_path(t, "__vec_buf")
                                    })
                            ) || self.extract_unannotated_ctor_gid(&args[0])
                                == self.sema.core_vec_gid();
                            if is_vec_like
                                && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
                                && let Some(vgid) = self.sema.core_vec_gid()
                            {
                                let mut uniq: Option<TypeId> = None;
                                let mut multi = false;
                                self.sema.sync_trait_impl_index();
                                let mut cand_idxs = Vec::new();
                                if let Some(v) = self.sema.trait_impls_by_trait_head.get(&(
                                    from_tid,
                                    crate::rust::sema::ImplTargetHead::Concrete(parent_ty),
                                )) {
                                    cand_idxs.extend_from_slice(v);
                                }
                                if let Some(v) = self
                                    .sema
                                    .trait_impls_by_trait_head
                                    .get(&(from_tid, crate::rust::sema::ImplTargetHead::Unresolved))
                                {
                                    cand_idxs.extend_from_slice(v);
                                }
                                for imp_idx in cand_idxs {
                                    let imp_ref = &self.sema.trait_impls[imp_idx];
                                    let imp_rt = if let Some(rt) = imp_ref.resolved_target {
                                        Some(rt)
                                    } else if imp_ref.block.generics.is_empty() {
                                        let te = imp_ref.block.target.clone();
                                        let im = imp_ref.mod_id;
                                        let saved = core::mem::take(&mut self.sema.subst_stack);
                                        let r = self.sema.resolve_type(&te, im, None).ok();
                                        self.sema.subst_stack = saved;
                                        if let Some(rt) = r {
                                            self.sema.trait_impls[imp_idx].resolved_target =
                                                Some(rt);
                                        }
                                        r
                                    } else {
                                        None
                                    };
                                    if imp_rt != Some(parent_ty) {
                                        continue;
                                    }
                                    let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                                    let first_targ = self.sema.trait_impls[imp_idx]
                                        .block
                                        .trait_path
                                        .as_ref()
                                        .and_then(|(_, ta)| ta.first())
                                        .cloned();
                                    if let Some(GenericArg::Type(ate)) = first_targ
                                        && let Ok(at) =
                                            self.sema.resolve_type(&ate, imp_mod, Some(parent_ty))
                                        && self
                                            .sema
                                            .mono_type_origin
                                            .get(&at)
                                            .is_some_and(|(og, _)| *og == vgid)
                                    {
                                        if uniq.is_none() {
                                            uniq = Some(at);
                                        } else if uniq != Some(at) {
                                            multi = true;
                                        }
                                    }
                                }
                                if !multi { uniq } else { None }
                            } else {
                                None
                            }
                        } else {
                            None
                        };
                        let from_tuple_hint = if fn_name == "from"
                            && args.len() == 1
                            && let ExprKind::Tuple(es) = &args[0].kind
                            && !es.is_empty()
                            && es.iter().any(|e| {
                                is_untyped_int_expr(e)
                                    || super::ast_util::is_untyped_float_expr(e)
                                    || super::ast_util::expr_needs_inference_hint(e)
                                    || self.expr_has_unbound_generic_ret(e)
                            })
                            && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
                        {
                            self.sema.sync_trait_impl_index();
                            let cands =
                                self.sema.collect_trait_impl_candidates(from_tid, parent_ty);
                            let mut matched: Option<TypeId> = None;
                            let mut multi = false;
                            for imp_idx in cands {
                                let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                                let block =
                                    alloc::rc::Rc::clone(&self.sema.trait_impls[imp_idx].block);
                                let Some(GenericArg::Type(from_te)) = block
                                    .trait_path
                                    .as_ref()
                                    .and_then(|(_, targs)| targs.first())
                                else {
                                    continue;
                                };
                                if let Some(subst) = self.sema.match_impl_target(
                                    &block.generics,
                                    &block.target,
                                    parent_ty,
                                    imp_mod,
                                ) {
                                    self.sema.push_subst(subst);
                                    let resolved =
                                        self.sema.resolve_type(from_te, imp_mod, Some(parent_ty));
                                    self.sema.pop_subst();
                                    if let Ok(from_ty) = resolved
                                        && let TypeKind::Tuple(tt) =
                                            self.sema.types.get(from_ty).clone()
                                        && tt.elems.len() == es.len()
                                    {
                                        let mut compat = true;
                                        for (e, &et) in es.iter().zip(tt.elems.iter()) {
                                            if is_untyped_int_expr(e) {
                                                if !self.sema.types.is_int(et) {
                                                    compat = false;
                                                    break;
                                                }
                                            } else if super::ast_util::is_untyped_float_expr(e) {
                                                if !self.sema.types.is_float(et) {
                                                    compat = false;
                                                    break;
                                                }
                                            } else if let Some(qt) = self.quick_infer_expr_ty(e)
                                                && qt != et
                                            {
                                                compat = false;
                                                break;
                                            }
                                        }
                                        if compat {
                                            if matched.is_some_and(|m| m != from_ty) {
                                                multi = true;
                                                break;
                                            }
                                            matched = Some(from_ty);
                                        }
                                    }
                                }
                            }
                            if !multi { matched } else { None }
                        } else {
                            None
                        };
                        let from_int_hint = if fn_name == "from"
                            && args.len() == 1
                            && is_untyped_int_expr(&args[0])
                            && !self.sema.types.is_int(parent_ty)
                            && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
                        {
                            self.sema.sync_trait_impl_index();
                            let cands =
                                self.sema.collect_trait_impl_candidates(from_tid, parent_ty);
                            let mut matched: Option<TypeId> = None;
                            let mut multi = false;
                            for imp_idx in cands {
                                let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                                let block =
                                    alloc::rc::Rc::clone(&self.sema.trait_impls[imp_idx].block);
                                let Some(GenericArg::Type(from_te)) = block
                                    .trait_path
                                    .as_ref()
                                    .and_then(|(_, targs)| targs.first())
                                else {
                                    continue;
                                };
                                if let Some(subst) = self.sema.match_impl_target(
                                    &block.generics,
                                    &block.target,
                                    parent_ty,
                                    imp_mod,
                                ) {
                                    self.sema.push_subst(subst);
                                    let resolved =
                                        self.sema.resolve_type(from_te, imp_mod, Some(parent_ty));
                                    self.sema.pop_subst();
                                    if let Ok(from_ty) = resolved
                                        && self.sema.types.is_int(from_ty)
                                    {
                                        if matched.is_some_and(|m| m != from_ty) {
                                            multi = true;
                                            break;
                                        }
                                        matched = Some(from_ty);
                                    }
                                }
                            }
                            if !multi { matched } else { None }
                        } else {
                            None
                        };
                        let mut arg_tys = Vec::with_capacity(args.len());
                        let mut all_ok = true;
                        for a in args {
                            let arg_exp = if fn_name == "from"
                                && args.len() == 1
                                && is_untyped_int_expr(a)
                                && self.sema.types.is_int(parent_ty)
                            {
                                Some(parent_ty)
                            } else if from_int_hint.is_some() {
                                from_int_hint
                            } else if from_vec_hint.is_some() {
                                from_vec_hint
                            } else if from_tuple_hint.is_some() {
                                from_tuple_hint
                            } else {
                                None
                            };
                            if let Ok(ha) = self.check_expr(a, arg_exp) {
                                arg_tys.push(ha.ty);
                            } else {
                                all_ok = false;
                                break;
                            }
                        }
                        if all_ok {
                            if is_type_param
                                && let Some(bound_hints) = self
                                    .sema
                                    .subst_stack
                                    .last()
                                    .and_then(|s| s.trait_bound_args.get(&segs[0]))
                                    .cloned()
                            {
                                if !arg_tys.is_empty() {
                                    for (btid, btargs) in &bound_hints {
                                        if found_trait_m.is_some() {
                                            break;
                                        }
                                        if btargs.as_slice() == arg_tys.as_slice() {
                                            found_trait_m =
                                                self.sema.find_trait_impl_method_with_trait_args(
                                                    parent_ty,
                                                    fn_name,
                                                    Some(*btid),
                                                    btargs,
                                                );
                                        }
                                    }
                                    if found_trait_m.is_none() {
                                        for (btid, _) in &bound_hints {
                                            if found_trait_m.is_some() {
                                                break;
                                            }
                                            found_trait_m = self.find_assoc_trait_method_by_args(
                                                parent_ty,
                                                fn_name,
                                                &arg_tys,
                                                Some(*btid),
                                            );
                                        }
                                    }
                                }
                                for (btid, btargs) in bound_hints {
                                    if found_trait_m.is_some() {
                                        break;
                                    }
                                    if !btargs.is_empty() {
                                        found_trait_m =
                                            self.sema.find_trait_impl_method_with_trait_args(
                                                parent_ty,
                                                fn_name,
                                                Some(btid),
                                                &btargs,
                                            );
                                    }
                                }
                            }
                            for &btid in &bound_tids {
                                if found_trait_m.is_some() {
                                    break;
                                }
                                found_trait_m = self.find_assoc_trait_method_by_args(
                                    parent_ty,
                                    fn_name,
                                    &arg_tys,
                                    Some(btid),
                                );
                            }
                            if found_trait_m.is_none()
                                && fn_name == "from_iter"
                                && arg_tys.len() == 1
                                && let Some(fi_tid) =
                                    self.sema.core_trait_id("iter", "FromIterator")
                                && let Some(ii_tid) =
                                    self.sema.core_trait_id("iter", "IntoIterator")
                                && let Some(item_ty) =
                                    self.sema
                                        .resolve_assoc_type(arg_tys[0], Some(ii_tid), "Item")
                            {
                                found_trait_m = self.sema.find_trait_impl_method_with_trait_args(
                                    parent_ty,
                                    fn_name,
                                    Some(fi_tid),
                                    &[item_ty],
                                );
                            }
                            if found_trait_m.is_none() && arg_tys.len() >= 2 {
                                let non_self_args = &arg_tys[1..];
                                found_trait_m = if non_self_args.len() == 1 {
                                    self.find_ref_aware_trait_method(
                                        parent_ty,
                                        fn_name,
                                        non_self_args[0],
                                        false,
                                    )
                                    .filter(|c| {
                                        matches!(
                                            c.2.params.first(),
                                            Some(FnParam::SelfParam { .. })
                                        )
                                    })
                                } else {
                                    self.sema
                                        .find_trait_impl_method_with_trait_args(
                                            parent_ty,
                                            fn_name,
                                            None,
                                            non_self_args,
                                        )
                                        .filter(|c| {
                                            matches!(
                                                c.2.params.first(),
                                                Some(FnParam::SelfParam { .. })
                                            )
                                        })
                                };
                            }
                            if found_trait_m.is_none() {
                                let mut thints: Vec<(TraitId, Vec<TypeId>)> = self
                                    .ty_trait_bound_hints
                                    .get(&parent_ty)
                                    .cloned()
                                    .unwrap_or_default();
                                if let Some(shints) = self
                                    .sema
                                    .subst_stack
                                    .last()
                                    .and_then(|s| s.ty_trait_bound_args.get(&parent_ty))
                                {
                                    for h in shints {
                                        if !thints.contains(h) {
                                            thints.push(h.clone());
                                        }
                                    }
                                }
                                for (btid, bargs) in &thints {
                                    if found_trait_m.is_some() {
                                        break;
                                    }
                                    if !bargs.is_empty()
                                        && let Some(m) =
                                            self.sema.find_trait_impl_method_with_trait_args(
                                                parent_ty,
                                                fn_name,
                                                Some(*btid),
                                                bargs,
                                            )
                                    {
                                        let (m_subst, m_fdecl, m_mod) = (&m.1, &m.2, m.4);
                                        let m_params: Vec<&TypeExpr> = m_fdecl
                                            .params
                                            .iter()
                                            .filter_map(|p| match p {
                                                FnParam::Typed { ty, .. } => Some(ty),
                                                FnParam::SelfParam { .. } => None,
                                            })
                                            .collect();
                                        let params_ok = m_params.len() == arg_tys.len()
                                            && m_params.iter().zip(arg_tys.iter()).all(
                                                |(pte, &aty)| {
                                                    self.try_resolve_under(
                                                        pte,
                                                        m_mod,
                                                        Some(parent_ty),
                                                        Some(m_subst),
                                                        &BTreeMap::new(),
                                                        &BTreeMap::new(),
                                                    )
                                                    .is_none_or(|pt| pt == aty)
                                                },
                                            );
                                        if params_ok {
                                            found_trait_m = Some(m);
                                            break;
                                        }
                                    }
                                }
                            }
                            let by_args_m = if found_trait_m.is_none() {
                                self.find_assoc_trait_method_by_args(
                                    parent_ty, fn_name, &arg_tys, None,
                                )
                            } else {
                                None
                            };
                            let by_args_complete =
                                by_args_m.as_ref().is_some_and(|(imp_idx, subst, ..)| {
                                    self.sema.trait_impls[*imp_idx].block.generics.iter().all(
                                        |gp| match gp {
                                            GenericParam::Type { name, default, .. } => {
                                                subst.types.contains_key(name) || default.is_some()
                                            }
                                            GenericParam::Const { name, default, .. } => {
                                                subst.consts.contains_key(name) || default.is_some()
                                            }
                                        },
                                    )
                                });
                            if by_args_complete {
                                found_trait_m = by_args_m;
                            } else {
                                if found_trait_m.is_none()
                                    && let Some(thints) =
                                        self.ty_trait_bound_hints.get(&parent_ty).cloned()
                                {
                                    for (btid, bargs) in &thints {
                                        if found_trait_m.is_some() {
                                            break;
                                        }
                                        if !bargs.is_empty() {
                                            if bargs.len() == 1
                                                && !arg_tys.is_empty()
                                                && bargs[0] != arg_tys[0]
                                                && let Some(m) = self
                                                    .sema
                                                    .find_trait_impl_method_with_trait_args(
                                                        parent_ty,
                                                        fn_name,
                                                        Some(*btid),
                                                        &[arg_tys[0]],
                                                    )
                                            {
                                                found_trait_m = Some(m);
                                                break;
                                            }
                                            found_trait_m =
                                                self.sema.find_trait_impl_method_with_trait_args(
                                                    parent_ty,
                                                    fn_name,
                                                    Some(*btid),
                                                    bargs,
                                                );
                                        }
                                    }
                                }
                                if found_trait_m.is_none()
                                    && segs.first().map(String::as_str) == Some("Self")
                                    && let Some(self_hints) = self
                                        .sema
                                        .subst_stack
                                        .last()
                                        .and_then(|s| s.trait_bound_args.get("Self"))
                                        .cloned()
                                {
                                    for (btid, bargs) in &self_hints {
                                        if !bargs.is_empty()
                                            && let Some(m) =
                                                self.sema.find_trait_impl_method_with_trait_args(
                                                    parent_ty,
                                                    fn_name,
                                                    Some(*btid),
                                                    bargs,
                                                )
                                        {
                                            found_trait_m = Some(m);
                                            break;
                                        }
                                    }
                                }
                                if found_trait_m.is_none() {
                                    found_trait_m = by_args_m;
                                }
                            }
                            if found_trait_m.is_none() {
                                found_trait_m = self.sema.find_trait_impl_method_with_trait_args(
                                    parent_ty, fn_name, None, &arg_tys,
                                );
                            }
                        }
                    }
                    if found_trait_m.is_none()
                        && segs.first().map(String::as_str) == Some("Self")
                        && let Some(self_hints) = self
                            .sema
                            .subst_stack
                            .last()
                            .and_then(|s| s.trait_bound_args.get("Self"))
                            .cloned()
                    {
                        for (btid, bargs) in &self_hints {
                            let found_m = if !bargs.is_empty() {
                                self.sema.find_trait_impl_method_with_trait_args(
                                    parent_ty,
                                    fn_name,
                                    Some(*btid),
                                    bargs,
                                )
                            } else {
                                self.sema
                                    .find_trait_impl_method(parent_ty, fn_name, Some(*btid))
                            };
                            if let Some(m) = found_m {
                                found_trait_m = Some(m);
                                break;
                            }
                        }
                    }
                    if found_trait_m.is_none()
                        && let Some(thints) = self.ty_trait_bound_hints.get(&parent_ty).cloned()
                    {
                        for (btid, bargs) in &thints {
                            if !bargs.is_empty()
                                && let Some(m) = self.sema.find_trait_impl_method_with_trait_args(
                                    parent_ty,
                                    fn_name,
                                    Some(*btid),
                                    bargs,
                                )
                            {
                                found_trait_m = Some(m);
                                break;
                            }
                        }
                    }
                    if found_trait_m.is_none() {
                        let mut fallback_m = None;
                        for &btid in &bound_tids {
                            if let Some(m) =
                                self.sema
                                    .find_trait_impl_method(parent_ty, fn_name, Some(btid))
                            {
                                if m.2.params.len() == args.len() {
                                    found_trait_m = Some(m);
                                    break;
                                }
                                if fallback_m.is_none() {
                                    fallback_m = Some(m);
                                }
                            }
                        }
                        if found_trait_m.is_none() {
                            found_trait_m = fallback_m;
                        }
                    }
                    if found_trait_m.is_none() {
                        let in_scope: Vec<TraitId> = self.sema.modules[self.mod_id]
                            .traits
                            .values()
                            .copied()
                            .collect();
                        let mut fallback_m = None;
                        for tid in in_scope {
                            if let Some(m) =
                                self.sema
                                    .find_trait_impl_method(parent_ty, fn_name, Some(tid))
                            {
                                if m.2.params.len() == args.len() {
                                    found_trait_m = Some(m);
                                    break;
                                }
                                if fallback_m.is_none() {
                                    fallback_m = Some(m);
                                }
                            }
                        }
                        if found_trait_m.is_none() {
                            found_trait_m = fallback_m;
                        }
                    }
                    if found_trait_m.is_none() {
                        found_trait_m = self.sema.find_trait_impl_method(parent_ty, fn_name, None);
                    }
                    if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) =
                        found_trait_m
                    {
                        let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
                        return self.call_generic_fn_or_method(
                            MonoFnKey::TraitMethod {
                                impl_idx,
                                method_name: fn_name.clone(),
                            },
                            fn_mod,
                            fn_file,
                            Some(parent_ty),
                            &impl_generics,
                            Some(&impl_subst),
                            &fdecl,
                            &fattrs,
                            ty_args,
                            None,
                            args,
                            expected,
                            span,
                        );
                    }
                }

                // UFCS trait method call: `core::fmt::Display::fmt(self, f)`, `Default::default()`,
                // or turbofished trait call `Into::<T>::into(self)`.
                if segs.len() >= 2
                    && let Some(trait_id) = self
                        .sema
                        .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
                {
                    let explicit_trait_args: Vec<TypeId> = parent_ty_args
                        .iter()
                        .filter_map(|ga| match ga {
                            GenericArg::Type(te) if !type_expr_has_infer(te) => {
                                self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                            }
                            _ => None,
                        })
                        .collect();
                    let fn_name = segs.last().unwrap();
                    if args.len() == 1
                        && ((fn_name == "try_into"
                            && Some(trait_id) == self.sema.core_trait_id("convert", "TryInto"))
                            || (fn_name == "into"
                                && Some(trait_id) == self.sema.core_trait_id("convert", "Into")))
                    {
                        if !parent_ty_args.is_empty() && explicit_trait_args.len() == 1 {
                            let target_ty = explicit_trait_args[0];
                            if fn_name == "try_into" {
                                let saved_try_ok = self.try_ok_hint;
                                self.try_ok_hint = Some(target_ty);
                                let res = self.check_method_call(
                                    &args[0],
                                    fn_name,
                                    ty_args,
                                    &[],
                                    expected,
                                    span,
                                );
                                self.try_ok_hint = saved_try_ok;
                                return res;
                            }
                            return self.check_method_call(
                                &args[0],
                                fn_name,
                                ty_args,
                                &[],
                                Some(target_ty),
                                span,
                            );
                        }
                        let eff_mta = if !parent_ty_args.is_empty() {
                            parent_ty_args
                        } else {
                            ty_args
                        };
                        return self.check_method_call(
                            &args[0],
                            fn_name,
                            eff_mta,
                            &[],
                            expected,
                            span,
                        );
                    }
                    let (trait_id, trait_decl, trait_mod, tmethod) = {
                        let mut found = None;
                        let mut queue = alloc::collections::VecDeque::new();
                        let mut visited = alloc::collections::BTreeSet::new();
                        queue.push_back(trait_id);
                        while let Some(cur_tid) = queue.pop_front() {
                            if !visited.insert(cur_tid) {
                                continue;
                            }
                            let cur_decl = self.sema.traits[cur_tid.0 as usize].decl.clone();
                            let cur_mod = self.sema.traits[cur_tid.0 as usize].mod_id;
                            if let Some(fm) = cur_decl.items.iter().find_map(|it| match it {
                                TraitItem::Fn(f) if f.name == *fn_name => Some(f.clone()),
                                _ => None,
                            }) {
                                found = Some((cur_tid, cur_decl, cur_mod, Some(fm)));
                                break;
                            }
                            for st_path in &cur_decl.supertraits {
                                if let Some(stid) = self.sema.resolve_trait_path(st_path, cur_mod) {
                                    queue.push_back(stid);
                                }
                            }
                        }
                        found.unwrap_or_else(|| {
                            (
                                trait_id,
                                self.sema.traits[trait_id.0 as usize].decl.clone(),
                                self.sema.traits[trait_id.0 as usize].mod_id,
                                None,
                            )
                        })
                    };
                    let method_first_param =
                        tmethod.as_ref().and_then(|f| f.params.first().cloned());
                    let takes_ref_self = matches!(
                        method_first_param,
                        Some(FnParam::SelfParam { is_ref: true, .. })
                    );
                    let takes_no_self =
                        !matches!(method_first_param, Some(FnParam::SelfParam { .. }));
                    let mut candidate_tys: Vec<TypeId> = Vec::new();
                    let mut checked_h0_ty: Option<TypeId> = None;
                    if takes_no_self {
                        let ret_is_bare_self = tmethod.as_ref().is_none_or(|f| {
                            f.ret.as_ref().is_some_and(|rt| {
                                matches!(
                                    &rt.kind,
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1 && segs[0] == "Self" && args.is_empty()
                                )
                            })
                        });
                        if let Some(exp) = expected {
                            if ret_is_bare_self {
                                candidate_tys.push(exp);
                            }
                            if let Some(d_exp) = self.sema.types.deref_inner(exp)
                                && d_exp != exp
                                && !candidate_tys.contains(&d_exp)
                            {
                                candidate_tys.push(d_exp);
                            }
                            if let TypeKind::Enum(et) = self.sema.types.get(exp).clone() {
                                for v in &et.variants {
                                    if matches!(v.name.as_str(), "Ok" | "Some" | "Err")
                                        && v.fields.len() == 1
                                    {
                                        let ft = v.fields[0].ty;
                                        if !candidate_tys.contains(&ft) {
                                            candidate_tys.push(ft);
                                        }
                                        if let TypeKind::Tuple(tt) = self.sema.types.get(ft)
                                            && let Some(&e0) = tt.elems.first()
                                            && !candidate_tys.contains(&e0)
                                        {
                                            candidate_tys.push(e0);
                                        }
                                    }
                                }
                            }
                            if let TypeKind::Tuple(tt) = self.sema.types.get(exp)
                                && let Some(&e0) = tt.elems.first()
                                && !candidate_tys.contains(&e0)
                            {
                                candidate_tys.push(e0);
                            }
                            if !ret_is_bare_self && !candidate_tys.contains(&exp) {
                                candidate_tys.push(exp);
                            }
                        }
                        if let Some(tok) = self.try_ok_hint {
                            if !candidate_tys.contains(&tok) {
                                candidate_tys.push(tok);
                            }
                            if let TypeKind::Tuple(tt) = self.sema.types.get(tok)
                                && let Some(&e0) = tt.elems.first()
                                && !candidate_tys.contains(&e0)
                            {
                                candidate_tys.push(e0);
                            }
                        }
                        if let Some(te) = self.try_err_hint
                            && !candidate_tys.contains(&te)
                        {
                            candidate_tys.push(te);
                        }
                        if !self.is_inferring_ret && self.ret_ty != TY_UNIT {
                            if let TypeKind::Enum(et) = self.sema.types.get(self.ret_ty).clone() {
                                for v in &et.variants {
                                    if matches!(v.name.as_str(), "Err" | "Ok" | "Some")
                                        && v.fields.len() == 1
                                        && !candidate_tys.contains(&v.fields[0].ty)
                                    {
                                        candidate_tys.push(v.fields[0].ty);
                                    }
                                }
                            }
                            if !candidate_tys.contains(&self.ret_ty) {
                                candidate_tys.push(self.ret_ty);
                            }
                        }
                        if candidate_tys.is_empty() && args.is_empty() {
                            self.sema.sync_trait_impl_index();
                            let mut uniq_impl: Option<TypeId> = None;
                            let mut multi = false;
                            if let Some(idxs) = self.sema.trait_impls_by_trait.get(&trait_id) {
                                for &idx in idxs {
                                    let imp = &self.sema.trait_impls[idx];
                                    if let Some(rt) = imp.resolved_target {
                                        if uniq_impl.is_some_and(|u| u != rt) {
                                            multi = true;
                                            break;
                                        }
                                        uniq_impl = Some(rt);
                                    } else {
                                        multi = true;
                                        break;
                                    }
                                }
                            }
                            if !multi && let Some(rt) = uniq_impl {
                                candidate_tys.push(rt);
                            }
                        }
                    }
                    let first_arg_hint = match self.pending_arg0_hint.take() {
                        Some(super::PendingArgHint::Type(t)) => Some(t),
                        Some(super::PendingArgHint::IterItem(it)) => {
                            self.infer_iter_expr_hint(&args[0], it)
                        }
                        None => {
                            if fn_name == "into_iter" {
                                expected
                            } else if args.len() >= 2
                                && (is_untyped_int_expr(&args[0])
                                    || is_untyped_float_expr(&args[0]))
                                && let Some(ref fm) = tmethod
                                && let Some(FnParam::Typed { ty: p1_te, .. }) = fm.params.get(1)
                                && {
                                    let is_self_te = |te: &TypeExpr| {
                                        matches!(
                                            &te.kind,
                                            TypeExprKind::Path { segs, args }
                                                if segs.len() == 1 && segs[0] == "Self" && args.is_empty()
                                        )
                                    };
                                    is_self_te(p1_te)
                                        || matches!(
                                            &p1_te.kind,
                                            TypeExprKind::Ref { inner, .. } if is_self_te(inner)
                                        )
                                }
                                && let Some(a1_ty) = self.quick_infer_expr_ty(&args[1])
                            {
                                let self_cand = if matches!(p1_te.kind, TypeExprKind::Ref { .. }) {
                                    self.sema.types.deref_inner(a1_ty).unwrap_or(a1_ty)
                                } else {
                                    a1_ty
                                };
                                if takes_ref_self {
                                    Some(self.sema.types.intern_ref(false, self_cand))
                                } else {
                                    Some(self_cand)
                                }
                            } else {
                                None
                            }
                        }
                    };
                    let mut checked_h0: Option<HirExpr> = None;
                    let mut first_arg_err: Option<RustError> = None;
                    if let Some(first_arg) = args.first() {
                        match self.check_expr(first_arg, first_arg_hint) {
                            Ok(h0) => {
                                checked_h0_ty = Some(h0.ty);
                                checked_h0 = Some(h0.clone());
                                // Function pointers and `Copy` opaque TAIT aliases (`Erased<T>`) are
                                // `Copy + Clone`; `Clone::clone(&x)` derefs directly.
                                if fn_name == "clone"
                                    && args.len() == 1
                                    && let Some(inner) = self.sema.types.deref_inner(h0.ty)
                                    && (matches!(self.sema.types.get(inner), TypeKind::FnPtr(_))
                                        || (self.sema.opaque_alias_underlying.contains_key(&inner)
                                            && !self.sema.type_needs_drop(inner)))
                                {
                                    return Ok(HirExpr {
                                        kind: HirExprKind::Unary {
                                            op: UnaryOp::Deref,
                                            expr: Box::new(h0),
                                        },
                                        ty: inner,
                                        span,
                                    });
                                }
                                // Function pointers implement `fmt::Debug` and `fmt::Pointer` via `*const u8`.
                                if fn_name == "fmt"
                                    && args.len() == 2
                                    && let Some(inner) = self.sema.types.deref_inner(h0.ty)
                                    && matches!(self.sema.types.get(inner), TypeKind::FnPtr(_))
                                    && let Some(debug_tid) = self.sema.core_trait_id("fmt", "Debug")
                                {
                                    let ptr_u8 = self.sema.types.intern_ptr(false, TY_U8);
                                    let ref_ptr_u8 = self.sema.types.intern_ref(false, ptr_u8);
                                    if let Some((
                                        impl_idx,
                                        impl_subst,
                                        fdecl,
                                        fattrs,
                                        fn_mod,
                                        fn_file,
                                    )) = self.sema.find_trait_impl_method(
                                        ptr_u8,
                                        "fmt",
                                        Some(debug_tid),
                                    ) {
                                        let fid = self.instantiate_trait_method_direct(
                                            impl_idx, impl_subst, &fdecl, &fattrs, fn_mod, fn_file,
                                            ptr_u8, "fmt", span,
                                        )?;
                                        let f_param_ty = self.sema.fn_sigs[fid.0 as usize]
                                            .params
                                            .get(1)
                                            .copied();
                                        let h1 = self.check_expr(&args[1], f_param_ty)?;
                                        let h1 = if let Some(fp) = f_param_ty {
                                            self.coerce_expr(h1, fp)?
                                        } else {
                                            h1
                                        };
                                        let ret_ty = self.sema.fn_sigs[fid.0 as usize].ret;
                                        let tmp_lid = self.alloc_local(
                                            String::from("__fn_ptr_dbg"),
                                            ptr_u8,
                                            false,
                                            false,
                                            span,
                                        );
                                        let cast_ptr = HirExpr {
                                            kind: HirExprKind::Cast {
                                                expr: Box::new(HirExpr {
                                                    kind: HirExprKind::Unary {
                                                        op: UnaryOp::Deref,
                                                        expr: Box::new(h0),
                                                    },
                                                    ty: inner,
                                                    span,
                                                }),
                                            },
                                            ty: ptr_u8,
                                            span,
                                        };
                                        let call_expr = HirExpr {
                                            kind: HirExprKind::CallDirect {
                                                callee: fid,
                                                args: vec![
                                                    HirExpr {
                                                        kind: HirExprKind::Unary {
                                                            op: UnaryOp::AddrOf,
                                                            expr: Box::new(HirExpr {
                                                                kind: HirExprKind::Local(tmp_lid),
                                                                ty: ptr_u8,
                                                                span,
                                                            }),
                                                        },
                                                        ty: ref_ptr_u8,
                                                        span,
                                                    },
                                                    h1,
                                                ],
                                            },
                                            ty: ret_ty,
                                            span,
                                        };
                                        return Ok(HirExpr {
                                            kind: HirExprKind::Block {
                                                label_id: None,
                                                block: HirBlock {
                                                    stmts: vec![HirStmt::Let {
                                                        pat: HirPat {
                                                            kind: HirPatKind::Binding {
                                                                local: tmp_lid,
                                                                by_ref: false,
                                                                subpat: None,
                                                            },
                                                            ty: ptr_u8,
                                                            span,
                                                        },
                                                        init: Some(cast_ptr),
                                                        span,
                                                    }],
                                                    tail: Some(Box::new(call_expr)),
                                                    ty: ret_ty,
                                                    span,
                                                },
                                            },
                                            ty: ret_ty,
                                            span,
                                        });
                                    }
                                }
                                // UFCS call on a trait object, e.g. `Foo::test(a)` or `Display::fmt(a, f)`.
                                if let Some((dyn_recv, dyn_ty)) = self.peel_to_dyn_ref(h0.clone())
                                    && let Some(res) = self.try_emit_dyn_method_call(
                                        &h0,
                                        dyn_recv,
                                        dyn_ty,
                                        Some(trait_id),
                                        fn_name,
                                        &args[1..],
                                        span,
                                    )?
                                {
                                    return Ok(res);
                                }
                                let push_cand = |cands: &mut Vec<TypeId>, t: TypeId| {
                                    if !cands.contains(&t) {
                                        cands.push(t);
                                    }
                                };
                                let unwrap_pin_or_smart =
                                    |sema: &Sema, t: TypeId| -> Option<TypeId> {
                                        if let Some(inner) = sema.types.deref_inner(t) {
                                            return Some(inner);
                                        }
                                        if let Some(inner) =
                                            sema.box_inner_ty(t).or_else(|| sema.rc_inner_ty(t))
                                        {
                                            return Some(inner);
                                        }
                                        if let TypeKind::Struct(st) = sema.types.get(t)
                                            && (st.name.starts_with("Pin<")
                                                || st.name.starts_with("Box<")
                                                || st.name.starts_with("Rc<")
                                                || st.name.starts_with("Arc<")
                                                || st.name.starts_with("ManuallyDrop<"))
                                            && let Some(f0) = st.fields.first()
                                        {
                                            let pty = f0.ty;
                                            return sema.types.deref_inner(pty).or(Some(pty));
                                        }
                                        None
                                    };
                                if takes_ref_self {
                                    let mut cur = h0.ty;
                                    for _ in 0..4 {
                                        let Some(inner) = unwrap_pin_or_smart(self.sema, cur)
                                        else {
                                            break;
                                        };
                                        if inner == cur {
                                            break;
                                        }
                                        push_cand(&mut candidate_tys, inner);
                                        cur = inner;
                                    }
                                    push_cand(&mut candidate_tys, h0.ty);
                                } else {
                                    let is_typed_self = matches!(
                                        method_first_param,
                                        Some(FnParam::Typed {
                                            pat: Pat {
                                                kind: PatKind::Ident { ref name, .. },
                                                ..
                                            },
                                            ..
                                        }) if name == "self"
                                    );
                                    let mut unwrapped = Vec::new();
                                    let mut cur = h0.ty;
                                    for _ in 0..4 {
                                        let Some(inner) = unwrap_pin_or_smart(self.sema, cur)
                                        else {
                                            break;
                                        };
                                        if inner == cur {
                                            break;
                                        }
                                        unwrapped.push(inner);
                                        cur = inner;
                                    }
                                    if is_typed_self {
                                        for u in unwrapped {
                                            push_cand(&mut candidate_tys, u);
                                        }
                                        push_cand(&mut candidate_tys, h0.ty);
                                    } else {
                                        push_cand(&mut candidate_tys, h0.ty);
                                        for u in unwrapped {
                                            push_cand(&mut candidate_tys, u);
                                        }
                                    }
                                }
                            }
                            Err(e) => {
                                first_arg_err = Some(e);
                            }
                        }
                    }
                    if let Some(exp) = expected
                        && !candidate_tys.contains(&exp)
                    {
                        candidate_tys.push(exp);
                    }
                    let mut inferred_trait_args: Vec<TypeId> = explicit_trait_args.clone();
                    if let Some(tm) = &tmethod {
                        let mut self_and_gens: Vec<GenericParam> =
                            Vec::with_capacity(1 + trait_decl.generics.len() + tm.generics.len());
                        self_and_gens.push(GenericParam::Type {
                            name: String::from("Self"),
                            default: None,
                            fn_bound: None,
                            trait_bounds: Vec::new(),
                            trait_bound_args: Vec::new(),
                            assoc_bounds: Vec::new(),
                            span,
                        });
                        self_and_gens.extend(trait_decl.generics.iter().cloned());
                        self_and_gens.extend(tm.generics.iter().cloned());
                        let mut inf_types = BTreeMap::new();
                        let mut inf_consts = BTreeMap::new();
                        if !explicit_trait_args.is_empty() {
                            let mut ei = 0usize;
                            for gp in &trait_decl.generics {
                                if let GenericParam::Type { name, .. } = gp
                                    && let Some(&et) = explicit_trait_args.get(ei)
                                {
                                    inf_types.insert(name.clone(), et);
                                    ei += 1;
                                }
                            }
                        }
                        if let Some(exp) = expected
                            && let Some(ret_te) = &tm.ret
                        {
                            self.sema.unify_type_expr(
                                ret_te,
                                exp,
                                &self_and_gens,
                                &mut inf_types,
                                &mut inf_consts,
                                trait_mod,
                                None,
                            );
                        } else if expected.is_none()
                            && let Some(ok_ty) = self.try_ok_hint
                            && let Some(ret_te) = &tm.ret
                            && let TypeExprKind::Path {
                                segs: rsegs,
                                args: rargs,
                            } = &ret_te.kind
                            && let Some(GenericArg::Type(ok_te)) = rargs.first()
                            && matches!(rsegs.last().map(String::as_str), Some("Result" | "Option"))
                        {
                            self.sema.unify_type_expr(
                                ok_te,
                                ok_ty,
                                &self_and_gens,
                                &mut inf_types,
                                &mut inf_consts,
                                trait_mod,
                                None,
                            );
                        }
                        for (idx, (p, a)) in tm.params.iter().zip(args.iter()).enumerate() {
                            if let FnParam::Typed { ty: pte, .. } = p {
                                let aty = if idx == 0 {
                                    checked_h0_ty
                                } else {
                                    self.quick_infer_expr_ty(a).or_else(|| {
                                        if !inf_types.contains_key("Self")
                                            && super::ast_util::type_expr_mentions_ident(
                                                pte, "Self",
                                            )
                                        {
                                            self.check_expr(a, None).ok().map(|h| h.ty)
                                        } else {
                                            None
                                        }
                                    })
                                };
                                if let Some(aty) = aty {
                                    self.sema.unify_type_expr(
                                        pte,
                                        aty,
                                        &self_and_gens,
                                        &mut inf_types,
                                        &mut inf_consts,
                                        trait_mod,
                                        None,
                                    );
                                }
                            }
                        }
                        if !inf_types
                            .get("Self")
                            .is_some_and(|&s| self.sema.type_implements_trait(s, trait_id))
                        {
                            for gp in &trait_decl.generics {
                                if let GenericParam::Type {
                                    name, assoc_bounds, ..
                                } = gp
                                    && let Some(&g_ty) = inf_types.get(name)
                                {
                                    for (bpath, aname, ate) in assoc_bounds {
                                        if matches!(
                                            &ate.kind,
                                            TypeExprKind::Path { segs: s, args: a }
                                                if s.len() == 1 && a.is_empty() && s[0] == "Self"
                                        ) && let Some(btid) =
                                            self.sema.resolve_trait_path(bpath, trait_mod)
                                            && let Some(aty) = self.sema.resolve_assoc_type(
                                                g_ty,
                                                Some(btid),
                                                aname,
                                            )
                                        {
                                            inf_types.insert(String::from("Self"), aty);
                                            break;
                                        }
                                    }
                                    if inf_types.get("Self").is_some_and(|&s| {
                                        self.sema.type_implements_trait(s, trait_id)
                                    }) {
                                        break;
                                    }
                                }
                            }
                        }
                        if takes_no_self
                            && !inf_types
                                .get("Self")
                                .is_some_and(|&s| self.sema.type_implements_trait(s, trait_id))
                            && let Some(h0_ty) = checked_h0_ty
                        {
                            // Infer `Self` for associated-type-constrained UFCS calls like
                            // `Binding::from_raw(raw: Self::Raw)` or
                            // `Binding::from_raw_opt<T>(raw: T) where Self: Binding<Raw = T>`.
                            let assoc_req: Option<(String, TypeId)> =
                                if let Some(FnParam::Typed { ty: p0_te, .. }) = tm.params.first() {
                                    match &p0_te.kind {
                                        TypeExprKind::Path { segs: ps, args: pa }
                                            if ps.len() == 2
                                                && ps[0] == "Self"
                                                && pa.is_empty() =>
                                        {
                                            Some((ps[1].clone(), h0_ty))
                                        }
                                        TypeExprKind::Path { segs: ps, args: pa }
                                            if ps.len() == 1 && pa.is_empty() =>
                                        {
                                            let gp_name = &ps[0];
                                            tm.where_assoc_bounds.iter().find_map(
                                                |(lhs_te, _, aname, rhs_te)| {
                                                    let lhs_is_self = matches!(
                                                        &lhs_te.kind,
                                                        TypeExprKind::Path { segs, args }
                                                            if segs.len() == 1
                                                                && args.is_empty()
                                                                && segs[0] == "Self"
                                                    );
                                                    let rhs_is_gp = matches!(
                                                        &rhs_te.kind,
                                                        TypeExprKind::Path { segs, args }
                                                            if segs.len() == 1
                                                                && args.is_empty()
                                                                && segs[0] == *gp_name
                                                    );
                                                    (lhs_is_self && rhs_is_gp)
                                                        .then(|| (aname.clone(), h0_ty))
                                                },
                                            )
                                        }
                                        _ => None,
                                    }
                                } else {
                                    None
                                };
                            if let Some((assoc_name, want_assoc_ty)) = assoc_req {
                                self.sema.sync_trait_impl_index();
                                let impl_idxs = self
                                    .sema
                                    .trait_impls_by_trait
                                    .get(&trait_id)
                                    .cloned()
                                    .unwrap_or_default();
                                let mut uniq_self: Option<TypeId> = None;
                                let mut multi = false;
                                for idx in impl_idxs {
                                    let Some(rt) = self.sema.trait_impls[idx].resolved_target
                                    else {
                                        continue;
                                    };
                                    if self
                                        .sema
                                        .resolve_assoc_type(rt, Some(trait_id), &assoc_name)
                                        == Some(want_assoc_ty)
                                    {
                                        if uniq_self.is_some_and(|u| u != rt) {
                                            multi = true;
                                            break;
                                        }
                                        uniq_self = Some(rt);
                                    }
                                }
                                if !multi && let Some(rt) = uniq_self {
                                    inf_types.insert(String::from("Self"), rt);
                                }
                            }
                        }
                        if let Some(&self_cand) = inf_types.get("Self")
                            && !candidate_tys.contains(&self_cand)
                        {
                            candidate_tys.insert(0, self_cand);
                        }
                        if inferred_trait_args.is_empty() && !trait_decl.generics.is_empty() {
                            let mut def_sub = SubstEnv::default();
                            for (k, &v) in &inf_types {
                                def_sub.types.insert(k.clone(), v);
                            }
                            let self_cand = inf_types.get("Self").copied().or_else(|| {
                                candidate_tys
                                    .first()
                                    .map(|&ct| self.sema.types.deref_inner(ct).unwrap_or(ct))
                            });
                            for gp in &trait_decl.generics {
                                if let GenericParam::Type { name, default, .. } = gp {
                                    if let Some(&t) = inf_types.get(name) {
                                        inferred_trait_args.push(t);
                                    } else if let Some(def_te) = default {
                                        self.sema.push_subst(def_sub.clone());
                                        let dt = self
                                            .sema
                                            .resolve_type(def_te, trait_mod, self_cand)
                                            .ok();
                                        self.sema.pop_subst();
                                        if let Some(t) = dt {
                                            def_sub.types.insert(name.clone(), t);
                                            inferred_trait_args.push(t);
                                        } else {
                                            break;
                                        }
                                    } else {
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    if inferred_trait_args.is_empty() && !trait_decl.generics.is_empty() {
                        if let Some(first_arg) = args.first()
                            && let ExprKind::Path {
                                segs: aseg,
                                parent_ty_args: apa,
                                ty_args: ata,
                            } = &first_arg.kind
                            && aseg.len() == 1
                            && apa.is_empty()
                            && ata.is_empty()
                            && let Some(hints) = self.param_trait_bound_hints.get(&aseg[0])
                            && let Some((_, bargs)) = hints
                                .iter()
                                .find(|(bt, ba)| *bt == trait_id && !ba.is_empty())
                        {
                            inferred_trait_args = bargs.clone();
                        }
                        if inferred_trait_args.is_empty() {
                            'ty_hints: for &ct in &candidate_tys {
                                let mut cur = ct;
                                loop {
                                    if let Some(hints) = self.ty_trait_bound_hints.get(&cur)
                                        && let Some((_, bargs)) = hints
                                            .iter()
                                            .find(|(bt, ba)| *bt == trait_id && !ba.is_empty())
                                    {
                                        inferred_trait_args = bargs.clone();
                                        break 'ty_hints;
                                    }
                                    let Some(inner) = self.sema.types.deref_inner(cur) else {
                                        break;
                                    };
                                    cur = inner;
                                }
                            }
                        }
                    }
                    let search_passes: &[bool] = if inferred_trait_args.is_empty() {
                        &[false]
                    } else {
                        &[true, false]
                    };
                    for &use_targs in search_passes {
                        for &cand_ty in &candidate_tys {
                            if let Some(&fid) = self.sema.local_trait_impl_methods.get(&(
                                cand_ty,
                                trait_id,
                                fn_name.clone(),
                            )) {
                                self.sema.ensure_rpit_fn_checked(fid)?;
                                let sig = self.sema.fn_sigs[fid.0 as usize].clone();
                                if sig.params.len() == args.len() {
                                    let mut hargs = Vec::with_capacity(args.len());
                                    for (i, (a, &pt)) in
                                        args.iter().zip(sig.params.iter()).enumerate()
                                    {
                                        let ha = if i == 0
                                            && let Some(h0) = checked_h0.take()
                                        {
                                            h0
                                        } else {
                                            self.check_expr(a, Some(pt))?
                                        };
                                        hargs.push(self.coerce_expr(ha, pt)?);
                                    }
                                    return Ok(HirExpr {
                                        kind: HirExprKind::CallDirect {
                                            callee: fid,
                                            args: hargs,
                                        },
                                        ty: sig.ret,
                                        span,
                                    });
                                }
                            }
                            if matches!(self.sema.types.get(cand_ty), TypeKind::DynTrait(_))
                                && !args.is_empty()
                            {
                                let h0 = if let Some(h) = checked_h0.clone() {
                                    h
                                } else {
                                    self.check_expr(&args[0], None)?
                                };
                                if let Some((dyn_recv, dyn_ty)) = self.peel_to_dyn_ref(h0.clone())
                                    && let Some(res) = self.try_emit_dyn_method_call(
                                        &h0,
                                        dyn_recv,
                                        dyn_ty,
                                        Some(trait_id),
                                        fn_name,
                                        &args[1..],
                                        span,
                                    )?
                                {
                                    return Ok(res);
                                }
                            }
                            let found_m = if use_targs {
                                self.sema.find_trait_impl_method_with_trait_args(
                                    cand_ty,
                                    fn_name,
                                    Some(trait_id),
                                    &inferred_trait_args,
                                )
                            } else {
                                self.sema
                                    .find_trait_impl_method(cand_ty, fn_name, Some(trait_id))
                            };
                            if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) =
                                found_m
                            {
                                let impl_generics =
                                    self.sema.trait_impls[impl_idx].block.generics.clone();
                                let (self_recv, call_args) = if matches!(
                                    fdecl.params.first(),
                                    Some(FnParam::SelfParam { .. })
                                ) && let Some(h0) =
                                    checked_h0.take()
                                {
                                    (Some((h0, args[0].span)), &args[1..])
                                } else {
                                    (None, args)
                                };
                                return self.call_generic_fn_or_method(
                                    MonoFnKey::TraitMethod {
                                        impl_idx,
                                        method_name: fn_name.clone(),
                                    },
                                    fn_mod,
                                    fn_file,
                                    Some(cand_ty),
                                    &impl_generics,
                                    Some(&impl_subst),
                                    &fdecl,
                                    &fattrs,
                                    ty_args,
                                    self_recv,
                                    call_args,
                                    expected,
                                    span,
                                );
                            }
                        }
                    }
                    if let Some(err) = first_arg_err
                        && tmethod.is_some()
                    {
                        return Err(err);
                    }
                }

                // Unannotated (or partial-turbofish `T::<_, _>::f(...)`) associated function
                // on a generic type template.
                let parent_has_infer = parent_ty_args
                    .iter()
                    .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t)));
                if segs.len() >= 2
                    && (parent_ty_args.is_empty() || parent_has_infer)
                    && let Some(gid) = self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                {
                    let (eff_gid, prefilled) =
                        self.unwrap_generic_type_alias_with_args(gid, parent_ty_args, span)?;
                    let fn_name = segs.last().unwrap();
                    let mut box_dyn_iter_item: Option<TypeId> = None;
                    let eff_expected = if expected.is_none()
                        && self.sema.generic_types[eff_gid.0 as usize].name == "Box"
                        && fn_name == "into_raw"
                        && args.len() == 1
                        && let ExprKind::MethodCall {
                            receiver: coll_recv,
                            method: coll_m,
                            ty_args: coll_ta,
                            args: coll_a,
                            ..
                        } = &args[0].kind
                        && coll_m == "collect"
                        && coll_ta.is_empty()
                        && coll_a.is_empty()
                        && let Some(elem_ty) = self.infer_for_iter_elem_ty(coll_recv, false)
                    {
                        let sl = self.sema.types.intern_slice(elem_ty);
                        Some(self.sema.types.intern_ptr(true, sl))
                    } else if self.sema.generic_types[eff_gid.0 as usize].name == "Box"
                        && fn_name == "new"
                        && args.len() == 1
                        && let Some(exp) = expected
                        && let Some(box_in) = self.sema.box_inner_ty(exp)
                        && let TypeKind::DynTrait(dt) = self.sema.types.get(box_in).clone()
                        && Some(TraitId(dt.trait_id as u32))
                            == self.sema.core_trait_id("iter", "Iterator")
                        && let Some(&(_, it_ty)) =
                            dt.assoc_bindings.iter().find(|(n, _)| n == "Item")
                    {
                        box_dyn_iter_item = Some(it_ty);
                        None
                    } else if self.sema.generic_types[eff_gid.0 as usize].name == "Box"
                        && fn_name == "new"
                        && args.len() == 1
                        && let Some(exp) = expected
                        && let Some(box_in) = self.sema.box_inner_ty(exp)
                        && let TypeKind::Slice(elem_ty) = self.sema.types.get(box_in).clone()
                        && !self.sema.types.is_unsized(elem_ty)
                    {
                        let arr_len_opt = match &args[0].kind {
                            ExprKind::Array(es) => Some(es.len() as u64),
                            ExprKind::ArrayRepeat { count, .. } => self
                                .sema
                                .eval_const_expr(count, Some(TY_USIZE), self.mod_id, self.self_ty)
                                .ok()
                                .and_then(|(cv, _)| cv.as_i128())
                                .filter(|&n| n >= 0)
                                .map(|n| n as u64),
                            _ => None,
                        };
                        if let Some(n) = arr_len_opt {
                            let arr_ty = self.sema.types.intern_array(elem_ty, n);
                            self.sema
                                .instantiate_generic_type_mono(
                                    eff_gid,
                                    vec![MonoArg::Type(arr_ty)],
                                    span,
                                )
                                .ok()
                                .or(expected)
                        } else {
                            expected
                        }
                    } else {
                        expected
                    };
                    if eff_gid != gid
                        && parent_ty_args.is_empty()
                        && let Some((imp_idx, imp, fdecl, fattrs)) =
                            self.sema.find_generic_impl_for_type_template(gid, fn_name)
                    {
                        let raw_prefilled =
                            vec![None; self.sema.generic_types[gid.0 as usize].generics.len()];
                        return self.call_uninstantiated_assoc_fn(
                            imp_idx,
                            &imp,
                            &fdecl,
                            &fattrs,
                            &raw_prefilled,
                            ty_args,
                            args,
                            eff_expected,
                            span,
                        );
                    }
                    if let Some(exp_ty) = eff_expected
                        && self
                            .sema
                            .mono_type_origin
                            .get(&exp_ty)
                            .is_some_and(|&(og, _)| self.unwrap_generic_type_alias(og) == eff_gid)
                        && {
                            self.sema.sync_generic_impl_index();
                            self.sema
                                .generic_impl_by_gid_method
                                .get(&crate::rust::sema::GidNameRef(eff_gid, fn_name))
                                .is_some_and(|cands| cands.len() > 1)
                        }
                        && let Some((impl_idx, impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
                            self.sema.find_generic_impl_method(exp_ty, fn_name)
                        && fdecl.generics.is_empty()
                        && !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                        && fdecl.ret.as_ref().is_some_and(|rt| {
                            matches!(
                                &rt.kind,
                                TypeExprKind::Path { segs: rsegs, .. }
                                    if (rsegs.len() == 1 && rsegs[0] == "Self")
                                        || self
                                            .sema
                                            .resolve_generic_type_path(rsegs, imp_mod)
                                            .map(|g| self.unwrap_generic_type_alias(g))
                                            == Some(eff_gid)
                            )
                        })
                    {
                        let impl_generics =
                            self.sema.generic_impls[impl_idx].block.generics.clone();
                        return self.call_generic_fn_or_method(
                            MonoFnKey::ImplMethod {
                                impl_idx,
                                method_name: fn_name.clone(),
                            },
                            imp_mod,
                            imp_file,
                            Some(exp_ty),
                            &impl_generics,
                            Some(&impl_subst),
                            &fdecl,
                            &fattrs,
                            ty_args,
                            None,
                            args,
                            eff_expected,
                            span,
                        );
                    }
                    let mut alias_target_rhs: Option<(usize, TypeExpr, SubstEnv)> = None;
                    let alias_arg_heads: Vec<Option<GenericTypeId>> = if eff_gid != gid {
                        let mut cur_g = gid;
                        let mut last_heads = Vec::new();
                        let mut cur_subst = SubstEnv::default();
                        for _ in 0..8 {
                            let tpl = self.sema.generic_types[cur_g.0 as usize].clone();
                            let GenericTypeKind::Alias(rhs_te) = &tpl.kind else {
                                break;
                            };
                            let TypeExprKind::Path {
                                segs: asegs,
                                args: aargs,
                            } = &rhs_te.kind
                            else {
                                break;
                            };
                            let Some(next_g) =
                                self.sema.resolve_generic_type_path(asegs, tpl.mod_id)
                            else {
                                break;
                            };
                            if next_g == cur_g {
                                break;
                            }
                            last_heads = aargs
                                .iter()
                                .map(|ga| match ga {
                                    GenericArg::Type(TypeExpr {
                                        kind: TypeExprKind::Path { segs: s, .. },
                                        ..
                                    }) => self
                                        .sema
                                        .resolve_generic_type_path(s, tpl.mod_id)
                                        .map(|g| self.unwrap_generic_type_alias(g)),
                                    _ => None,
                                })
                                .collect();
                            alias_target_rhs =
                                Some((tpl.mod_id, rhs_te.clone(), cur_subst.clone()));
                            let next_gens =
                                self.sema.generic_types[next_g.0 as usize].generics.clone();
                            let mut next_subst = SubstEnv::default();
                            let saved_s = core::mem::take(&mut self.sema.subst_stack);
                            self.sema.subst_stack.push(cur_subst.clone());
                            for (ngp, aga) in next_gens.iter().zip(aargs.iter()) {
                                if let (GenericParam::Type { name: ngn, .. }, GenericArg::Type(ate)) =
                                    (ngp, aga)
                                    && let Ok(rt) = self.sema.resolve_type(ate, tpl.mod_id, None)
                                {
                                    next_subst.types.insert(ngn.clone(), rt);
                                }
                            }
                            self.sema.subst_stack = saved_s;
                            cur_subst = next_subst;
                            cur_g = next_g;
                        }
                        last_heads
                    } else {
                        Vec::new()
                    };
                    if let Some((imp_idx, imp, fdecl, fattrs)) =
                        self.sema.find_generic_impl_for_type_template_prefilled_ex(
                            eff_gid,
                            fn_name,
                            &prefilled,
                            &alias_arg_heads,
                        )
                    {
                        let mut eff_prefilled = prefilled;
                        if eff_gid != gid
                            && eff_prefilled.iter().any(Option::is_none)
                            && let Some(exp_ty) = eff_expected
                            && let Some((og, margs)) =
                                self.sema.mono_type_origin.get(&exp_ty).cloned()
                            && self.unwrap_generic_type_alias(og) == eff_gid
                            && margs.len() == eff_prefilled.len()
                        {
                            for (slot, ma) in eff_prefilled.iter_mut().zip(margs) {
                                if slot.is_none() {
                                    *slot = Some(ma);
                                }
                            }
                        }
                        if eff_expected.is_none()
                            && eff_prefilled.iter().all(Option::is_none)
                            && args.iter().any(super::expr_needs_inference_hint)
                        {
                            let tpl_gens =
                                self.sema.generic_types[eff_gid.0 as usize].generics.clone();
                            let tpl_mod = self.sema.generic_types[eff_gid.0 as usize].mod_id;
                            if !tpl_gens.is_empty()
                                && tpl_gens.len() == eff_prefilled.len()
                                && tpl_gens.iter().all(|gp| {
                                    matches!(
                                        gp,
                                        GenericParam::Type {
                                            default: Some(_),
                                            ..
                                        }
                                    )
                                })
                            {
                                let mut sub = SubstEnv::default();
                                let mut defaults = Vec::with_capacity(tpl_gens.len());
                                let mut all_def_ok = true;
                                for gp in &tpl_gens {
                                    if let GenericParam::Type {
                                        name,
                                        default: Some(def_te),
                                        ..
                                    } = gp
                                    {
                                        self.sema.push_subst(sub.clone());
                                        let rt = self.sema.resolve_type(def_te, tpl_mod, None).ok();
                                        self.sema.pop_subst();
                                        if let Some(t) = rt {
                                            sub.types.insert(name.clone(), t);
                                            defaults.push(Some(MonoArg::Type(t)));
                                        } else {
                                            all_def_ok = false;
                                            break;
                                        }
                                    } else {
                                        all_def_ok = false;
                                        break;
                                    }
                                }
                                if all_def_ok {
                                    eff_prefilled = defaults;
                                }
                            }
                        }
                        let prev_p0 = box_dyn_iter_item.map(|it| {
                            self.pending_arg0_hint
                                .replace(super::PendingArgHint::IterItem(it))
                        });
                        let prev_al_rhs = self.pending_alias_target_rhs.take();
                        self.pending_alias_target_rhs = alias_target_rhs;
                        let res = self.call_uninstantiated_assoc_fn(
                            imp_idx,
                            &imp,
                            &fdecl,
                            &fattrs,
                            &eff_prefilled,
                            ty_args,
                            args,
                            eff_expected,
                            span,
                        );
                        self.pending_alias_target_rhs = prev_al_rhs;
                        if let Some(prev) = prev_p0 {
                            self.pending_arg0_hint = prev;
                        }
                        return res;
                    }
                    // Concrete inherent impl on a specific instantiation of a generic type
                    // (e.g. `impl Map<String, Value> { pub fn new() -> Self }`).
                    if ty_args.is_empty() {
                        let arg0_ty = if fn_name == "from" {
                            args.first().and_then(|a0| self.quick_infer_expr_ty(a0))
                        } else {
                            None
                        };
                        let matching_fids: Vec<FnId> = self
                            .sema
                            .inherent_methods_by_name
                            .get(fn_name)
                            .map(|list| {
                                list.iter()
                                    .filter_map(|&(ty_id, fid)| {
                                        if self
                                            .sema
                                            .mono_type_origin
                                            .get(&ty_id)
                                            .is_some_and(|(og, _)| *og == eff_gid)
                                            && self.sema.fn_sigs[fid.0 as usize].params.len()
                                                == args.len()
                                            && (fn_name != "from"
                                                || arg0_ty.is_some_and(|at| {
                                                    at == self.sema.fn_sigs[fid.0 as usize].params
                                                        [0]
                                                }))
                                        {
                                            Some(fid)
                                        } else {
                                            None
                                        }
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        if matching_fids.len() == 1 {
                            return self.call_concrete_fn(matching_fids[0], args, span);
                        }
                    }
                    // Unique concrete trait impl on a specific instantiation of a generic type
                    // (e.g. `Vec::from_os_string(...)` via `impl ByteVec for Vec<u8>`).
                    // Only fire when there is literally one trait impl for `(eff_gid, fn_name)`
                    // total (no competing generic impls like `From<[T; N]>`).
                    {
                        self.sema.sync_trait_impl_index();
                        let cand_idxs = self
                            .sema
                            .trait_impl_by_generic_target
                            .get(&(eff_gid, fn_name.clone()))
                            .cloned()
                            .unwrap_or_default();
                        if cand_idxs.len() == 1 {
                            let ti_idx = cand_idxs[0];
                            let (rt_opt, is_concrete) = {
                                let imp = &self.sema.trait_impls[ti_idx];
                                (imp.resolved_target, imp.block.generics.is_empty())
                            };
                            if is_concrete
                                && let Some(target_ty) = rt_opt
                                && let Some((fdecl, fattrs, fn_mod, fn_file)) =
                                    self.sema.lookup_trait_impl_or_default_method(
                                        &self.sema.trait_impls[ti_idx],
                                        fn_name,
                                    )
                                && !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                                && fdecl.params.len() == args.len()
                            {
                                let impl_generics =
                                    self.sema.trait_impls[ti_idx].block.generics.clone();
                                let empty_subst = SubstEnv::default();
                                return self.call_generic_fn_or_method(
                                    MonoFnKey::TraitMethod {
                                        impl_idx: ti_idx,
                                        method_name: fn_name.clone(),
                                    },
                                    fn_mod,
                                    fn_file,
                                    Some(target_ty),
                                    &impl_generics,
                                    Some(&empty_subst),
                                    &fdecl,
                                    &fattrs,
                                    ty_args,
                                    None,
                                    args,
                                    expected,
                                    span,
                                );
                            }
                        }
                        // Generic trait impl on an uninstantiated generic type
                        // (e.g. `u8x32::from_slice(simd, slice)` via
                        // `impl<S: Simd> SimdBase<u8, S> for u8x32<S>`).
                        let mut matched_gen_ti = None;
                        let mut gen_ti_ambig = false;
                        for &ti_idx in if matches!(
                            fn_name.as_str(),
                            "from" | "try_from" | "default" | "from_iter"
                        ) {
                            &[][..]
                        } else {
                            cand_idxs.as_slice()
                        } {
                            let (imp_mod, imp_gens, imp_target) = {
                                let imp = &self.sema.trait_impls[ti_idx];
                                if imp.block.generics.is_empty() {
                                    continue;
                                }
                                (
                                    imp.mod_id,
                                    imp.block.generics.clone(),
                                    imp.block.target.clone(),
                                )
                            };
                            let Some((fdecl, fattrs, fn_mod, fn_file)) =
                                self.sema.lookup_trait_impl_or_default_method(
                                    &self.sema.trait_impls[ti_idx],
                                    fn_name,
                                )
                            else {
                                continue;
                            };
                            if matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                                || fdecl.params.len() != args.len()
                            {
                                continue;
                            }
                            let mut inf_t = BTreeMap::new();
                            let mut inf_c = BTreeMap::new();
                            if let TypeExprKind::Path { args: targs, .. } = &imp_target.kind {
                                for (ta, pf_opt) in targs.iter().zip(prefilled.iter()) {
                                    if let (GenericArg::Type(te), Some(MonoArg::Type(ty))) =
                                        (ta, pf_opt)
                                    {
                                        self.sema.unify_type_expr(
                                            te, *ty, &imp_gens, &mut inf_t, &mut inf_c, imp_mod,
                                            None,
                                        );
                                    }
                                }
                            }
                            for (a, fp) in args.iter().zip(fdecl.params.iter()) {
                                if let FnParam::Typed { ty: pte, .. } = fp
                                    && let Some(aty) = self.quick_infer_expr_ty(a)
                                {
                                    let rep =
                                        super::ast_util::replace_self_type_expr(pte, &imp_target);
                                    self.sema.unify_type_expr(
                                        &rep, aty, &imp_gens, &mut inf_t, &mut inf_c, fn_mod, None,
                                    );
                                }
                            }
                            if let Some(exp_ty) = expected
                                && let Some(ref ret_te) = fdecl.ret
                            {
                                let rep =
                                    super::ast_util::replace_self_type_expr(ret_te, &imp_target);
                                self.sema.unify_type_expr(
                                    &rep, exp_ty, &imp_gens, &mut inf_t, &mut inf_c, fn_mod, None,
                                );
                            }
                            if (!inf_t.is_empty() || !inf_c.is_empty())
                                && let Some(target_ty) = self.try_resolve_under(
                                    &imp_target,
                                    imp_mod,
                                    None,
                                    None,
                                    &inf_t,
                                    &inf_c,
                                )
                                && let Some(imp_subst) = self.sema.match_impl_target(
                                    &imp_gens,
                                    &imp_target,
                                    target_ty,
                                    imp_mod,
                                )
                            {
                                let bounds_ok = self.sema.satisfies_subst_bounds_for_self(
                                    &imp_subst,
                                    &imp_gens,
                                    imp_mod,
                                    Some(target_ty),
                                    0,
                                );
                                if !bounds_ok {
                                    continue;
                                }
                                let mut params_ok = true;
                                for (a, fp) in args.iter().zip(fdecl.params.iter()) {
                                    if let FnParam::Typed { ty: pte, .. } = fp
                                        && let Some(rpty) = self.try_resolve_under(
                                            pte,
                                            fn_mod,
                                            Some(target_ty),
                                            Some(&imp_subst),
                                            &inf_t,
                                            &inf_c,
                                        )
                                    {
                                        if let Some(aty) = self.quick_infer_expr_ty(a) {
                                            let compat = rpty == aty
                                                || match (
                                                    self.sema.types.get(rpty),
                                                    self.sema.types.get(aty),
                                                ) {
                                                    (
                                                        TypeKind::Ref {
                                                            mutable: rm,
                                                            inner: ri,
                                                        },
                                                        TypeKind::Ref {
                                                            mutable: am,
                                                            inner: ai,
                                                        },
                                                    ) if (!rm || *am) => {
                                                        ri == ai
                                                            || matches!(
                                                                (
                                                                    self.sema.types.get(*ri),
                                                                    self.sema.types.get(*ai)
                                                                ),
                                                                (
                                                                    TypeKind::Slice(re),
                                                                    TypeKind::Array { elem: ae, .. }
                                                                ) if re == ae
                                                            )
                                                            || matches!(
                                                                self.sema.types.get(*ri),
                                                                TypeKind::Slice(re) if self.sema.vec_elem_ty(*ai) == Some(*re)
                                                            )
                                                            || (*ri == TY_STR
                                                                && self.sema.is_string_ty(*ai))
                                                    }
                                                    _ => false,
                                                };
                                            if !compat {
                                                params_ok = false;
                                                break;
                                            }
                                        } else if let ExprKind::Call { callee, .. } = &a.kind
                                            && let ExprKind::Path { segs, .. } = &callee.kind
                                            && segs.last().map(String::as_str) == Some("from_fn")
                                            && !matches!(
                                                self.sema.types.get(rpty),
                                                TypeKind::Array { .. }
                                            )
                                        {
                                            params_ok = false;
                                            break;
                                        }
                                    }
                                }
                                if !params_ok {
                                    continue;
                                }
                                if matched_gen_ti.is_some() {
                                    gen_ti_ambig = true;
                                    break;
                                }
                                matched_gen_ti = Some((
                                    ti_idx, target_ty, imp_gens, imp_subst, fdecl, fattrs, fn_mod,
                                    fn_file,
                                ));
                            }
                        }
                        if !gen_ti_ambig
                            && let Some((
                                ti_idx,
                                target_ty,
                                imp_gens,
                                imp_subst,
                                fdecl,
                                fattrs,
                                fn_mod,
                                fn_file,
                            )) = matched_gen_ti
                        {
                            return self.call_generic_fn_or_method(
                                MonoFnKey::TraitMethod {
                                    impl_idx: ti_idx,
                                    method_name: fn_name.clone(),
                                },
                                fn_mod,
                                fn_file,
                                Some(target_ty),
                                &imp_gens,
                                Some(&imp_subst),
                                &fdecl,
                                &fattrs,
                                ty_args,
                                None,
                                args,
                                expected,
                                span,
                            );
                        }
                    }
                    let exp_is_dyn_smart_from = fn_name == "from"
                        && args.len() == 1
                        && expected.is_some_and(|exp| {
                            self.sema
                                .rc_inner_ty(exp)
                                .or_else(|| self.sema.box_inner_ty(exp))
                                .is_some_and(|ri| {
                                    matches!(self.sema.types.get(ri), TypeKind::DynTrait(_))
                                })
                        });
                    let cand_exp = expected.or(self.try_ok_hint).and_then(|exp| {
                        let matches_gid = |t: TypeId| {
                            self.sema.mono_type_origin.get(&t).is_some_and(|(og, _)| {
                                self.unwrap_generic_type_alias(*og) == eff_gid
                            })
                        };
                        if matches_gid(exp) {
                            return Some(exp);
                        }
                        if let Some(d) = self.sema.types.deref_inner(exp)
                            && matches_gid(d)
                        {
                            return Some(d);
                        }
                        if let TypeKind::Enum(et) = self.sema.types.get(exp).clone()
                            && let Some(v) = et.variants.iter().find(|v| {
                                matches!(v.name.as_str(), "Some" | "Ok") && v.fields.len() == 1
                            })
                        {
                            let inner_t = v.fields[0].ty;
                            if matches_gid(inner_t) {
                                return Some(inner_t);
                            }
                            if let Some(d) = self.sema.types.deref_inner(inner_t)
                                && matches_gid(d)
                            {
                                return Some(d);
                            }
                        }
                        None
                    });
                    let default_target_gid = {
                        let has_all_defs = |g: GenericTypeId| {
                            let gens = &self.sema.generic_types[g.0 as usize].generics;
                            !gens.is_empty()
                                && gens.iter().all(|gp| {
                                    matches!(
                                        gp,
                                        GenericParam::Type {
                                            default: Some(_),
                                            ..
                                        }
                                    )
                                })
                        };
                        if has_all_defs(gid) {
                            Some(gid)
                        } else if eff_gid != gid && has_all_defs(eff_gid) {
                            Some(eff_gid)
                        } else {
                            None
                        }
                    };
                    let all_params_have_defaults = default_target_gid.is_some();
                    if let Some(exp) = cand_exp {
                        let mut found_trait_m = None;
                        let has_untyped_closure_arg = args.iter().any(|a| {
                            matches!(
                                &a.kind,
                                ExprKind::Closure { params, .. }
                                    if params
                                        .iter()
                                        .any(|p| p.ty.as_ref().is_none_or(type_expr_has_infer))
                            )
                        });
                        let mut skip_untyped_from_fallback = false;
                        let mut checked_hargs_exp: Option<Vec<HirExpr>> = None;
                        if !args.is_empty() && !has_untyped_closure_arg {
                            let mut checked_hargs = Vec::with_capacity(args.len());
                            let mut arg_tys = Vec::with_capacity(args.len());
                            let mut all_ok = true;
                            for a in args {
                                if fn_name == "from"
                                    && args.len() == 1
                                    && matches!(&a.kind, ExprKind::Array(es) if es.is_empty())
                                {
                                    all_ok = false;
                                    break;
                                }
                                if let Ok(ha) = self.check_expr(a, None) {
                                    arg_tys.push(ha.ty);
                                    checked_hargs.push(ha);
                                } else {
                                    all_ok = false;
                                    break;
                                }
                            }
                            if !all_ok
                                && fn_name == "from"
                                && args.len() == 1
                                && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
                            {
                                self.sema.sync_trait_impl_index();
                                let cands = self.sema.collect_trait_impl_candidates(from_tid, exp);
                                for imp_idx in cands {
                                    let (rt, imp_mod, blk) = {
                                        let imp = &self.sema.trait_impls[imp_idx];
                                        (
                                            imp.resolved_target,
                                            imp.mod_id,
                                            alloc::rc::Rc::clone(&imp.block),
                                        )
                                    };
                                    if rt.is_some() && rt != Some(exp) {
                                        continue;
                                    }
                                    if matches!(
                                        &blk.target.kind,
                                        TypeExprKind::Path { segs, args }
                                            if segs.len() == 1 && args.is_empty()
                                    ) {
                                        continue;
                                    }
                                    let Some((_, ref targs)) = blk.trait_path else {
                                        continue;
                                    };
                                    let Some(GenericArg::Type(src_te)) = targs.first() else {
                                        continue;
                                    };
                                    let Some(sub) =
                                        self.sema.match_impl_target_with_trait_args_where(
                                            &blk.generics,
                                            &blk.target,
                                            exp,
                                            Some(from_tid),
                                            targs,
                                            &[],
                                            &blk.where_assoc_bounds,
                                            &blk.where_trait_bounds,
                                            imp_mod,
                                            true,
                                        )
                                    else {
                                        continue;
                                    };
                                    self.sema.push_subst(sub);
                                    let src_opt = self
                                        .sema
                                        .resolve_type(src_te, imp_mod, Some(exp))
                                        .ok()
                                        .or_else(|| {
                                            let TypeExprKind::Array(elem, _) = &src_te.kind else {
                                                return None;
                                            };
                                            let arr_len = match &args[0].kind {
                                                ExprKind::Array(es) => Some(es.len() as u64),
                                                ExprKind::ArrayRepeat { count, .. } => self
                                                    .sema
                                                    .eval_const_expr(
                                                        count,
                                                        Some(TY_USIZE),
                                                        self.mod_id,
                                                        self.self_ty,
                                                    )
                                                    .ok()
                                                    .and_then(|(cv, _)| cv.as_i128())
                                                    .filter(|&n| n >= 0)
                                                    .map(|n| n as u64),
                                                _ => None,
                                            }?;
                                            let elem_ty = self
                                                .sema
                                                .resolve_type(elem, imp_mod, Some(exp))
                                                .ok()?;
                                            Some(self.sema.types.intern_array(elem_ty, arr_len))
                                        });
                                    self.sema.pop_subst();
                                    if let Some(src_ty) = src_opt
                                        && src_ty != exp
                                        && let Ok(ha) = self.check_expr(&args[0], Some(src_ty))
                                    {
                                        arg_tys.clear();
                                        checked_hargs.clear();
                                        arg_tys.push(ha.ty);
                                        checked_hargs.push(ha);
                                        all_ok = true;
                                        break;
                                    }
                                }
                            }
                            if all_ok {
                                found_trait_m = self.sema.find_trait_impl_method_with_trait_args(
                                    exp, fn_name, None, &arg_tys,
                                );
                                if let Some((imp_i, _, ref fd, ..)) = found_trait_m
                                    && arg_tys.len() == fd.params.len()
                                {
                                    let imp_targs = self.sema.trait_impls[imp_i]
                                        .block
                                        .trait_path
                                        .as_ref()
                                        .map(|(_, ta)| ta.clone())
                                        .unwrap_or_default();
                                    let mut peeled_tys = arg_tys.clone();
                                    let mut any_peeled = false;
                                    for (ai, p) in fd.params.iter().enumerate() {
                                        if let FnParam::Typed { ty: pte, .. } = p
                                            && let TypeExprKind::Ref { inner: pin, .. } = &pte.kind
                                            && let TypeExprKind::Path {
                                                segs: psegs,
                                                args: pargs,
                                            } = &pin.kind
                                            && psegs.len() == 1
                                            && pargs.is_empty()
                                            && let Some(GenericArg::Type(TypeExpr {
                                                kind:
                                                    TypeExprKind::Path {
                                                        segs: tsegs,
                                                        args: tga,
                                                    },
                                                ..
                                            })) = imp_targs.get(ai)
                                            && tsegs.len() == 1
                                            && tga.is_empty()
                                            && tsegs[0] == psegs[0]
                                            && let TypeKind::Ref { inner: c_in, .. } =
                                                *self.sema.types.get(arg_tys[ai])
                                        {
                                            peeled_tys[ai] = c_in;
                                            any_peeled = true;
                                        }
                                    }
                                    if any_peeled
                                        && let Some(better) =
                                            self.sema.find_trait_impl_method_with_trait_args(
                                                exp,
                                                fn_name,
                                                None,
                                                &peeled_tys,
                                            )
                                    {
                                        found_trait_m = Some(better);
                                    }
                                }
                                if found_trait_m.is_some() {
                                    checked_hargs_exp = Some(checked_hargs);
                                }
                                if found_trait_m.is_none()
                                    && fn_name == "from"
                                    && all_params_have_defaults
                                    && parent_ty_args.is_empty()
                                {
                                    skip_untyped_from_fallback = true;
                                }
                            }
                        }
                        if found_trait_m.is_none()
                            && !skip_untyped_from_fallback
                            && !exp_is_dyn_smart_from
                        {
                            found_trait_m = self.sema.find_trait_impl_method(exp, fn_name, None);
                        }
                        if let Some((impl_idx, mut impl_subst, fdecl, fattrs, fn_mod, fn_file)) =
                            found_trait_m
                        {
                            let impl_generics =
                                self.sema.trait_impls[impl_idx].block.generics.clone();
                            if fdecl.generics.is_empty()
                                && ty_args.is_empty()
                                && let Some(checked_hargs) = checked_hargs_exp
                                && checked_hargs.len() == fdecl.params.len()
                            {
                                let imp_clone = self.sema.trait_impls[impl_idx].clone();
                                self.sema.bind_trait_impl_type_args(
                                    &imp_clone,
                                    exp,
                                    &mut impl_subst,
                                );
                                let mut mono_args = Vec::with_capacity(impl_generics.len());
                                let mut bound_all = true;
                                for gp in &impl_generics {
                                    match gp {
                                        GenericParam::Type { name, .. } => {
                                            if let Some(&tid) = impl_subst.types.get(name) {
                                                mono_args.push(MonoArg::Type(tid));
                                            } else {
                                                bound_all = false;
                                                break;
                                            }
                                        }
                                        GenericParam::Const { name, .. } => {
                                            if let Some(&(val, _)) = impl_subst.consts.get(name) {
                                                mono_args.push(MonoArg::Const(val));
                                            } else {
                                                bound_all = false;
                                                break;
                                            }
                                        }
                                    }
                                }
                                if bound_all {
                                    let fid = self.sema.instantiate_mono_fn(
                                        MonoFnKey::TraitMethod {
                                            impl_idx,
                                            method_name: fn_name.clone(),
                                        },
                                        mono_args,
                                        fn_mod,
                                        fn_file,
                                        Some(exp),
                                        &fdecl,
                                        &fattrs,
                                        impl_subst,
                                        span,
                                    )?;
                                    self.sema.ensure_rpit_fn_checked(fid)?;
                                    let ret_ty = self.sema.fn_sigs[fid.0 as usize].ret;
                                    let sig_params =
                                        self.sema.fn_sigs[fid.0 as usize].params.clone();
                                    let mut coerced_hargs = Vec::with_capacity(checked_hargs.len());
                                    for (ha, &pty) in
                                        checked_hargs.into_iter().zip(sig_params.iter())
                                    {
                                        coerced_hargs.push(self.coerce_expr(ha, pty)?);
                                    }
                                    return Ok(HirExpr {
                                        kind: HirExprKind::CallDirect {
                                            callee: fid,
                                            args: coerced_hargs,
                                        },
                                        ty: ret_ty,
                                        span,
                                    });
                                }
                            }
                            return self.call_generic_fn_or_method(
                                MonoFnKey::TraitMethod {
                                    impl_idx,
                                    method_name: fn_name.clone(),
                                },
                                fn_mod,
                                fn_file,
                                Some(exp),
                                &impl_generics,
                                Some(&impl_subst),
                                &fdecl,
                                &fattrs,
                                ty_args,
                                None,
                                args,
                                expected,
                                span,
                            );
                        }
                    }
                    // Unannotated trait associated function on a generic type template,
                    // e.g. `VecDeque::from([1, 2, 3])`, `BinaryHeap::from(v)`,
                    // `Format::default()` (all params have defaults), or
                    // `Arc::new_cyclic_builder()` with expected return type.
                    if !args.is_empty() || expected.is_some() || all_params_have_defaults {
                        let exp_matches_gid_ty = expected.filter(|&exp_ty| {
                            self.sema
                                .mono_type_origin
                                .get(&exp_ty)
                                .is_some_and(|(og, _)| {
                                    self.unwrap_generic_type_alias(*og) == eff_gid
                                })
                        });
                        let mut checked_hargs = Vec::with_capacity(args.len());
                        let mut arg_tys = Vec::with_capacity(args.len());
                        let mut all_ok = true;
                        for a in args {
                            if let Ok(ha) = self.check_expr(a, None) {
                                arg_tys.push(ha.ty);
                                checked_hargs.push(ha);
                            } else {
                                all_ok = false;
                                break;
                            }
                        }
                        if !all_ok {
                            let inferred_target_ty = exp_matches_gid_ty.or_else(|| {
                                if !parent_ty_args.is_empty() || args.len() != 1 {
                                    return None;
                                }
                                let ExprKind::MethodCall {
                                    receiver: mrecv,
                                    method: mmeth,
                                    args: margs,
                                    ..
                                } = &args[0].kind
                                else {
                                    return None;
                                };
                                if mmeth != "bitcast" || !margs.is_empty() {
                                    return None;
                                }
                                let rty = self.quick_infer_expr_ty(mrecv)?;
                                let (_, rmargs) = self.sema.mono_type_origin.get(&rty).cloned()?;
                                if rmargs.len()
                                    != self.sema.generic_types[eff_gid.0 as usize].generics.len()
                                {
                                    return None;
                                }
                                self.sema
                                    .instantiate_generic_type_mono(eff_gid, rmargs, span)
                                    .ok()
                            });
                            if let Some(target_ty) = inferred_target_ty
                                && let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) =
                                    self.sema.find_trait_impl_method(target_ty, fn_name, None)
                                && !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                                && fdecl.params.len() == args.len()
                            {
                                let impl_generics =
                                    self.sema.trait_impls[impl_idx].block.generics.clone();
                                return self.call_generic_fn_or_method(
                                    MonoFnKey::TraitMethod {
                                        impl_idx,
                                        method_name: fn_name.clone(),
                                    },
                                    fn_mod,
                                    fn_file,
                                    Some(target_ty),
                                    &impl_generics,
                                    Some(&impl_subst),
                                    &fdecl,
                                    &fattrs,
                                    ty_args,
                                    None,
                                    args,
                                    expected,
                                    span,
                                );
                            }
                        }
                        if all_ok {
                            if let Some(def_gid) = default_target_gid
                                && parent_ty_args.is_empty()
                                && !arg_tys.is_empty()
                            {
                                let tpl_gens =
                                    self.sema.generic_types[def_gid.0 as usize].generics.clone();
                                let tpl_mod = self.sema.generic_types[def_gid.0 as usize].mod_id;
                                let mut sub = SubstEnv::default();
                                let mut def_args = Vec::with_capacity(tpl_gens.len());
                                let mut def_ok = true;
                                for gp in &tpl_gens {
                                    if let GenericParam::Type {
                                        name,
                                        default: Some(def_te),
                                        ..
                                    } = gp
                                    {
                                        self.sema.push_subst(sub.clone());
                                        let rt = self.sema.resolve_type(def_te, tpl_mod, None).ok();
                                        self.sema.pop_subst();
                                        if let Some(t) = rt {
                                            sub.types.insert(name.clone(), t);
                                            def_args.push(MonoArg::Type(t));
                                        } else {
                                            def_ok = false;
                                            break;
                                        }
                                    } else {
                                        def_ok = false;
                                        break;
                                    }
                                }
                                if def_ok {
                                    let def_ty_res = self
                                        .sema
                                        .instantiate_generic_type_mono(def_gid, def_args, span);
                                    if let Ok(def_ty) = def_ty_res
                                        && let Some((
                                            impl_idx,
                                            mut impl_subst,
                                            fdecl,
                                            fattrs,
                                            fn_mod,
                                            fn_file,
                                        )) = self.sema.find_trait_impl_method_with_trait_args(
                                            def_ty, fn_name, None, &arg_tys,
                                        )
                                    {
                                        let impl_generics =
                                            self.sema.trait_impls[impl_idx].block.generics.clone();
                                        if fdecl.generics.is_empty()
                                            && ty_args.is_empty()
                                            && checked_hargs.len() == fdecl.params.len()
                                        {
                                            let imp_clone = self.sema.trait_impls[impl_idx].clone();
                                            self.sema.bind_trait_impl_type_args(
                                                &imp_clone,
                                                def_ty,
                                                &mut impl_subst,
                                            );
                                            let mut mono_args =
                                                Vec::with_capacity(impl_generics.len());
                                            let mut bound_all = true;
                                            for gp in &impl_generics {
                                                match gp {
                                                    GenericParam::Type { name, .. } => {
                                                        if let Some(&tid) =
                                                            impl_subst.types.get(name)
                                                        {
                                                            mono_args.push(MonoArg::Type(tid));
                                                        } else {
                                                            bound_all = false;
                                                            break;
                                                        }
                                                    }
                                                    GenericParam::Const { name, .. } => {
                                                        if let Some(&(val, _)) =
                                                            impl_subst.consts.get(name)
                                                        {
                                                            mono_args.push(MonoArg::Const(val));
                                                        } else {
                                                            bound_all = false;
                                                            break;
                                                        }
                                                    }
                                                }
                                            }
                                            if bound_all {
                                                let fid = self.sema.instantiate_mono_fn(
                                                    MonoFnKey::TraitMethod {
                                                        impl_idx,
                                                        method_name: fn_name.clone(),
                                                    },
                                                    mono_args,
                                                    fn_mod,
                                                    fn_file,
                                                    Some(def_ty),
                                                    &fdecl,
                                                    &fattrs,
                                                    impl_subst,
                                                    span,
                                                )?;
                                                self.sema.ensure_rpit_fn_checked(fid)?;
                                                let ret_ty = self.sema.fn_sigs[fid.0 as usize].ret;
                                                let sig_params = self.sema.fn_sigs[fid.0 as usize]
                                                    .params
                                                    .clone();
                                                let mut coerced_hargs =
                                                    Vec::with_capacity(checked_hargs.len());
                                                for (ha, &pty) in
                                                    checked_hargs.into_iter().zip(sig_params.iter())
                                                {
                                                    coerced_hargs.push(self.coerce_expr(ha, pty)?);
                                                }
                                                return Ok(HirExpr {
                                                    kind: HirExprKind::CallDirect {
                                                        callee: fid,
                                                        args: coerced_hargs,
                                                    },
                                                    ty: ret_ty,
                                                    span,
                                                });
                                            }
                                        }
                                        return self.call_generic_fn_or_method(
                                            MonoFnKey::TraitMethod {
                                                impl_idx,
                                                method_name: fn_name.clone(),
                                            },
                                            fn_mod,
                                            fn_file,
                                            Some(def_ty),
                                            &impl_generics,
                                            Some(&impl_subst),
                                            &fdecl,
                                            &fattrs,
                                            ty_args,
                                            None,
                                            args,
                                            expected,
                                            span,
                                        );
                                    }
                                }
                            }
                            self.sema.sync_trait_impl_index();
                            let cand_idxs: Vec<usize> = self
                                .sema
                                .trait_impl_by_generic_target
                                .get(&(eff_gid, String::from(fn_name)))
                                .cloned()
                                .unwrap_or_default();
                            for impl_idx in cand_idxs {
                                let imp = self.sema.trait_impls[impl_idx].clone();
                                let Some((fdecl, fattrs, fn_mod, fn_file)) =
                                    self.sema.lookup_trait_impl_or_default_method(&imp, fn_name)
                                else {
                                    continue;
                                };
                                let has_self =
                                    matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }));
                                if fdecl.params.len() != arg_tys.len()
                                    || fdecl
                                        .params
                                        .iter()
                                        .skip(1)
                                        .any(|p| matches!(p, FnParam::SelfParam { .. }))
                                {
                                    continue;
                                }
                                let mut inf_types = BTreeMap::new();
                                let mut inf_consts = BTreeMap::new();
                                let mut combined_gens = imp.block.generics.clone();
                                combined_gens.extend(fdecl.generics.iter().cloned());
                                if !parent_ty_args.is_empty()
                                    && let TypeExprKind::Path {
                                        args: imp_targs, ..
                                    } = &imp.block.target.kind
                                {
                                    for (ita, pta) in imp_targs.iter().zip(parent_ty_args.iter()) {
                                        if let (GenericArg::Type(ite), GenericArg::Type(pte)) =
                                            (ita, pta)
                                            && !type_expr_has_infer(pte)
                                            && let Ok(cty) = self.sema.resolve_type(
                                                pte,
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                        {
                                            self.sema.unify_type_expr(
                                                ite,
                                                cty,
                                                &combined_gens,
                                                &mut inf_types,
                                                &mut inf_consts,
                                                imp.mod_id,
                                                None,
                                            );
                                        }
                                    }
                                }
                                if !exp_is_dyn_smart_from
                                    && let (Some(exp_ty), Some(ret_te)) = (expected, &fdecl.ret)
                                    && !crate::rust::sema::type_expr_has_impl_trait(ret_te)
                                {
                                    let ret_replaced = super::ast_util::replace_self_type_expr(
                                        ret_te,
                                        &imp.block.target,
                                    );
                                    self.sema.unify_type_expr(
                                        &ret_replaced,
                                        exp_ty,
                                        &combined_gens,
                                        &mut inf_types,
                                        &mut inf_consts,
                                        fn_mod,
                                        None,
                                    );
                                }
                                for (p, &aty) in fdecl.params.iter().zip(arg_tys.iter()) {
                                    if let FnParam::SelfParam { is_ref, .. } = p {
                                        let self_cand = if *is_ref {
                                            self.sema.types.deref_inner(aty).unwrap_or(aty)
                                        } else {
                                            aty
                                        };
                                        self.sema.unify_type_expr(
                                            &imp.block.target,
                                            self_cand,
                                            &combined_gens,
                                            &mut inf_types,
                                            &mut inf_consts,
                                            imp.mod_id,
                                            None,
                                        );
                                    } else if let FnParam::Typed { ty: pte, .. } = p {
                                        let before = inf_types.len();
                                        self.sema.unify_type_expr(
                                            pte,
                                            aty,
                                            &combined_gens,
                                            &mut inf_types,
                                            &mut inf_consts,
                                            imp.mod_id,
                                            None,
                                        );
                                        if inf_types.len() == before
                                            && let TypeExprKind::Ref { inner: p_in, .. } = &pte.kind
                                            && let TypeKind::Ref { inner: a_in, .. } =
                                                self.sema.types.get(aty).clone()
                                            && let Some(dtid) =
                                                self.sema.core_trait_id("ops", "Deref")
                                        {
                                            let mut cur = a_in;
                                            let mut steps = 0;
                                            while steps < 4 {
                                                if let Some(dt) = self.sema.resolve_assoc_type(
                                                    cur,
                                                    Some(dtid),
                                                    "Target",
                                                ) && dt != cur
                                                {
                                                    self.sema.unify_type_expr(
                                                        p_in,
                                                        dt,
                                                        &combined_gens,
                                                        &mut inf_types,
                                                        &mut inf_consts,
                                                        imp.mod_id,
                                                        None,
                                                    );
                                                    if inf_types.len() > before {
                                                        break;
                                                    }
                                                    cur = dt;
                                                    steps += 1;
                                                } else {
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                }
                                for _ in 0..3 {
                                    let before = inf_types.len();
                                    for gp in &combined_gens {
                                        if let GenericParam::Type {
                                            name, assoc_bounds, ..
                                        } = gp
                                            && !assoc_bounds.is_empty()
                                            && let Some(&concrete_ty) = inf_types.get(name)
                                        {
                                            for (tpath, assoc_name, rhs_ty) in assoc_bounds {
                                                let req_tid =
                                                    self.sema.resolve_trait_path(tpath, imp.mod_id);
                                                if let Some(proj_ty) = self
                                                    .sema
                                                    .resolve_assoc_type(
                                                        concrete_ty,
                                                        req_tid,
                                                        assoc_name,
                                                    )
                                                    .or_else(|| {
                                                        self.sema.resolve_assoc_type(
                                                            concrete_ty,
                                                            None,
                                                            assoc_name,
                                                        )
                                                    })
                                                {
                                                    self.sema.unify_type_expr(
                                                        rhs_ty,
                                                        proj_ty,
                                                        &combined_gens,
                                                        &mut inf_types,
                                                        &mut inf_consts,
                                                        imp.mod_id,
                                                        None,
                                                    );
                                                }
                                            }
                                        }
                                    }
                                    if inf_types.len() == before {
                                        break;
                                    }
                                }
                                if !fdecl.where_assoc_bounds.is_empty()
                                    || !fdecl.where_trait_bounds.is_empty()
                                {
                                    self.propagate_where_bounds(
                                        &fdecl.where_assoc_bounds,
                                        &fdecl.where_trait_bounds,
                                        &combined_gens,
                                        imp.mod_id,
                                        None,
                                        None,
                                        &mut inf_types,
                                        &mut inf_consts,
                                        true,
                                    );
                                }
                                // Fill any remaining unbound impl type params from defaults on `eff_gid`
                                // (e.g. `S = RandomState` in `impl<K, V, S> FromIterator<(K, V)> for IndexMap<K, V, S>`).
                                if let TypeExprKind::Path {
                                    args: imp_targs, ..
                                } = &imp.block.target.kind
                                {
                                    let tpl_gens = self.sema.generic_types[eff_gid.0 as usize]
                                        .generics
                                        .clone();
                                    let tpl_mod =
                                        self.sema.generic_types[eff_gid.0 as usize].mod_id;
                                    for (ita, tgp) in imp_targs.iter().zip(tpl_gens.iter()) {
                                        if let (
                                            GenericArg::Type(TypeExpr {
                                                kind:
                                                    TypeExprKind::Path {
                                                        segs: isegs,
                                                        args: iargs,
                                                    },
                                                ..
                                            }),
                                            GenericParam::Type {
                                                default: Some(def_te),
                                                ..
                                            },
                                        ) = (ita, tgp)
                                            && isegs.len() == 1
                                            && iargs.is_empty()
                                            && !inf_types.contains_key(&isegs[0])
                                            && let Ok(def_ty) =
                                                self.sema.resolve_type(def_te, tpl_mod, None)
                                        {
                                            inf_types.insert(isegs[0].clone(), def_ty);
                                        } else if let GenericParam::Const {
                                            ty: def_cty_te,
                                            default: Some(def_ce),
                                            ..
                                        } = tgp
                                        {
                                            let cname = match ita {
                                                GenericArg::Type(TypeExpr {
                                                    kind:
                                                        TypeExprKind::Path {
                                                            segs: isegs,
                                                            args: iargs,
                                                        },
                                                    ..
                                                }) if isegs.len() == 1 && iargs.is_empty() => {
                                                    Some(isegs[0].as_str())
                                                }
                                                GenericArg::Const(Expr {
                                                    kind:
                                                        ExprKind::Path {
                                                            segs: isegs,
                                                            parent_ty_args,
                                                            ty_args: cta,
                                                        },
                                                    ..
                                                }) if isegs.len() == 1
                                                    && parent_ty_args.is_empty()
                                                    && cta.is_empty() =>
                                                {
                                                    Some(isegs[0].as_str())
                                                }
                                                _ => None,
                                            };
                                            if let Some(cn) = cname
                                                && !inf_consts.contains_key(cn)
                                                && let Ok(cty) = self
                                                    .sema
                                                    .resolve_type(def_cty_te, tpl_mod, None)
                                                && let Ok((cv, _)) = self.sema.eval_const_expr(
                                                    def_ce,
                                                    None,
                                                    tpl_mod,
                                                    Some(cty),
                                                )
                                                && let Some(val) = cv.as_i128()
                                            {
                                                inf_consts.insert(String::from(cn), (val, cty));
                                            }
                                        }
                                    }
                                }
                                let mut subst = SubstEnv::default();
                                let mut bound_all = true;
                                for gp in &imp.block.generics {
                                    match gp {
                                        GenericParam::Type { name, .. } => {
                                            if let Some(&tid) = inf_types.get(name) {
                                                subst.types.insert(name.clone(), tid);
                                            } else {
                                                bound_all = false;
                                                break;
                                            }
                                        }
                                        GenericParam::Const { name, ty, .. } => {
                                            if let Some(&(val, _)) = inf_consts.get(name) {
                                                self.sema.push_subst(subst.clone());
                                                let cty = self
                                                    .sema
                                                    .resolve_type(ty, imp.mod_id, None)
                                                    .ok();
                                                self.sema.pop_subst();
                                                if let Some(ct) = cty {
                                                    subst.consts.insert(name.clone(), (val, ct));
                                                } else {
                                                    bound_all = false;
                                                    break;
                                                }
                                            } else {
                                                bound_all = false;
                                                break;
                                            }
                                        }
                                    }
                                }
                                if !bound_all {
                                    continue;
                                }
                                let mut check_subst = subst.clone();
                                for (k, &v) in &inf_types {
                                    check_subst.types.entry(k.clone()).or_insert(v);
                                }
                                self.sema.push_subst(check_subst);
                                let target_res = self
                                    .sema
                                    .resolve_type(&imp.block.target, imp.mod_id, None)
                                    .ok();
                                let mut params_match = target_res.is_some();
                                if let Some(self_t) = target_res {
                                    for (p, &aty) in fdecl.params.iter().zip(arg_tys.iter()) {
                                        if let FnParam::SelfParam { is_ref, is_mut, .. } = p {
                                            let ok_self = if *is_ref {
                                                match self.sema.types.get(aty) {
                                                    TypeKind::Ref {
                                                        mutable: a_mut,
                                                        inner,
                                                    } => *inner == self_t && (!*is_mut || *a_mut),
                                                    _ => false,
                                                }
                                            } else {
                                                aty == self_t
                                            };
                                            if !ok_self {
                                                params_match = false;
                                                break;
                                            }
                                        } else if let FnParam::Typed { ty: pte, .. } = p
                                            && self
                                                .sema
                                                .resolve_type(pte, imp.mod_id, Some(self_t))
                                                .ok()
                                                != Some(aty)
                                        {
                                            params_match = false;
                                            break;
                                        }
                                    }
                                }
                                self.sema.pop_subst();
                                if let Some(self_t) = target_res
                                    && params_match
                                {
                                    self.sema
                                        .bind_trait_impl_type_args(&imp, self_t, &mut subst);
                                    if fdecl.generics.is_empty() && ty_args.is_empty() {
                                        let mut mono_args =
                                            Vec::with_capacity(imp.block.generics.len());
                                        for gp in &imp.block.generics {
                                            match gp {
                                                GenericParam::Type { name, .. } => {
                                                    if let Some(&tid) = subst.types.get(name) {
                                                        mono_args.push(MonoArg::Type(tid));
                                                    }
                                                }
                                                GenericParam::Const { name, .. } => {
                                                    if let Some(&(val, _)) = subst.consts.get(name)
                                                    {
                                                        mono_args.push(MonoArg::Const(val));
                                                    }
                                                }
                                            }
                                        }
                                        let fid = self.sema.instantiate_mono_fn(
                                            MonoFnKey::TraitMethod {
                                                impl_idx,
                                                method_name: fn_name.clone(),
                                            },
                                            mono_args,
                                            fn_mod,
                                            fn_file,
                                            Some(self_t),
                                            &fdecl,
                                            &fattrs,
                                            subst,
                                            span,
                                        )?;
                                        self.sema.ensure_rpit_fn_checked(fid)?;
                                        let ret_ty = self.sema.fn_sigs[fid.0 as usize].ret;
                                        let sig_params =
                                            self.sema.fn_sigs[fid.0 as usize].params.clone();
                                        let mut coerced_hargs =
                                            Vec::with_capacity(checked_hargs.len());
                                        for (ha, &pty) in
                                            checked_hargs.into_iter().zip(sig_params.iter())
                                        {
                                            coerced_hargs.push(self.coerce_expr(ha, pty)?);
                                        }
                                        return Ok(HirExpr {
                                            kind: HirExprKind::CallDirect {
                                                callee: fid,
                                                args: coerced_hargs,
                                            },
                                            ty: ret_ty,
                                            span,
                                        });
                                    }
                                    let (pass_recv, pass_args) = if has_self {
                                        (Some((checked_hargs.remove(0), args[0].span)), &args[1..])
                                    } else {
                                        (None, args)
                                    };
                                    return self.call_generic_fn_or_method(
                                        MonoFnKey::TraitMethod {
                                            impl_idx,
                                            method_name: fn_name.clone(),
                                        },
                                        fn_mod,
                                        fn_file,
                                        Some(self_t),
                                        &imp.block.generics,
                                        Some(&subst),
                                        &fdecl,
                                        &fattrs,
                                        ty_args,
                                        pass_recv,
                                        pass_args,
                                        if exp_is_dyn_smart_from {
                                            None
                                        } else {
                                            expected
                                        },
                                        span,
                                    );
                                }
                            }
                        }
                    }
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
                    inferred.push(t);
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
        } else if (matches!(
            callee.kind,
            ExprKind::Call { .. } | ExprKind::MethodCall { .. }
        ) && expected.is_some())
            || matches!(
                callee.kind,
                ExprKind::If { .. } | ExprKind::Match { .. } | ExprKind::Block { .. }
            )
        {
            let mut inferred = Vec::with_capacity(args.len());
            let mut ok = true;
            for a in args {
                if let Some(t) = self.quick_infer_expr_ty(a) {
                    inferred.push(t);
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
                    arg_tys.push(t);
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
                kind: HirExprKind::DynMethodCall {
                    receiver: Box::new(recv),
                    slot: call_slot,
                    args: hargs,
                    self_param_ty: TY_USIZE,
                    param_tys: fparams,
                    ret_ty: fret,
                },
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
                        kind: HirExprKind::DynMethodCall {
                            receiver: Box::new(dref_call),
                            slot: 0,
                            args: hargs,
                            self_param_ty: TY_USIZE,
                            param_tys: fparams,
                            ret_ty: fret,
                        },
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
            kind: HirExprKind::CallIndirect {
                callee: Box::new(hcallee),
                args: hargs,
            },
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
            kind: HirExprKind::EnumInit {
                variant_idx: v_idx,
                discriminant: disc,
                fields: hfields,
            },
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
                (GenericParam::Type { name, .. }, Some(MonoArg::Type(t))) => {
                    inf_types.insert(name.clone(), *t);
                }
                (GenericParam::Const { name, ty, .. }, Some(MonoArg::Const(v))) => {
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
                && let GenericParam::Type { name: oname, .. } = &tpl.generics[0]
                && !inf_types.contains_key(oname.as_str())
            {
                inf_types.insert(oname.clone(), ok_ty);
                saved_try_ok_enum = self.try_ok_hint.take();
            }
            if let Some(err_ty) = self.try_err_hint
                && let GenericParam::Type { name: ename, .. } = &tpl.generics[1]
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
                    && let Some(GenericParam::Type {
                        trait_bound_args, ..
                    }) = tpl.generics.iter().find(
                        |gp| matches!(gp, GenericParam::Type { name, .. } if name == &fsegs[0]),
                    )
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
                    && let GenericParam::Type { name: tname, .. } = &tpl.generics[0]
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
                            if let GenericParam::Type { assoc_bounds, .. } = &ti.block.generics[0] {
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
                    && let Some(fut_out) = self.rpit_future_output
                    && let ExprKind::Async {
                        is_move,
                        ret,
                        body,
                        capture_all_locals,
                    } = &a.kind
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
            && let Some(GenericParam::Type { name: ok_gp, .. }) = tpl.generics.first()
        {
            inf_types.entry(ok_gp.clone()).or_insert(ok_t);
        }
        if expected.is_none()
            && Some(gid) == self.sema.core_result_gid()
            && variant.name == "Ok"
            && let Some(err_t) = self.provisional_result_err
            && let Some(GenericParam::Type { name: err_gp, .. }) = tpl.generics.get(1)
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
                GenericParam::Type { name, default, .. } => {
                    !inf_types.contains_key(name) && default.is_none()
                }
                GenericParam::Const { name, default, .. } => {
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
                if let (GenericParam::Type { name, .. }, GenericArg::Type(ate)) = (gp, aa)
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
                if let (GenericParam::Type { name, .. }, GenericArg::Type(ate)) = (gp, aa)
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
            GenericParam::Type { name, default, .. } => {
                !inf_types.contains_key(name) && default.is_none()
            }
            GenericParam::Const { name, default, .. } => {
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
            kind: HirExprKind::EnumInit {
                variant_idx: v_idx,
                discriminant: disc,
                fields: hfields,
            },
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
                (GenericParam::Type { name, .. }, Some(MonoArg::Type(t))) => {
                    inf_types.insert(name.clone(), *t);
                }
                (GenericParam::Const { name, ty, .. }, Some(MonoArg::Const(v))) => {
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
                    matches!(gp, GenericParam::Type { name, .. } if !inf_types.contains_key(name))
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
                                if let ItemKind::TypeAlias { name, ty, .. } = &it.kind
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
                                if let (GenericParam::Type { name, .. }, GenericArg::Type(te)) =
                                    (gp, ta)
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
                    && let Some(GenericParam::Type {
                        trait_bound_args, ..
                    }) = tpl.generics.iter().find(
                        |gp| matches!(gp, GenericParam::Type { name, .. } if name == &fsegs[0]),
                    )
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
                    && let GenericParam::Type { name: tname, .. } = &tpl.generics[0]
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
                            if let GenericParam::Type { assoc_bounds, .. } = &ti.block.generics[0] {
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
                        |gp| matches!(gp, GenericParam::Type { name, .. } if name == &fsegs[0]),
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
            GenericParam::Type { name, default, .. } => {
                !inf_types.contains_key(name) && default.is_none()
            }
            GenericParam::Const { name, default, .. } => {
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

    fn find_assoc_trait_method_by_args(
        &mut self,
        target_ty: TypeId,
        fn_name: &str,
        arg_tys: &[TypeId],
        required_trait: Option<TraitId>,
    ) -> Option<(usize, SubstEnv, FnDecl, Vec<Attr>, usize, FileId)> {
        self.sema.sync_trait_impl_index();
        let fn_key = String::from(fn_name);
        let mut concrete_cands: Vec<usize> = self
            .sema
            .trait_impl_concrete_methods
            .get(&(target_ty, fn_key.clone()))
            .cloned()
            .unwrap_or_default();
        let mut generic_cands: Vec<usize> = Vec::new();
        if let Some(v) = self.sema.trait_impl_method_by_head.get(&(
            fn_key.clone(),
            crate::rust::sema::ImplTargetHead::Concrete(target_ty),
        )) {
            generic_cands.extend_from_slice(v);
        }
        if let Some(sh) = self.sema.secondary_head_for_ty(target_ty)
            && let Some(v) = self
                .sema
                .trait_impl_method_by_head
                .get(&(fn_key.clone(), sh))
        {
            generic_cands.extend_from_slice(v);
        }
        if let Some(v) = self
            .sema
            .trait_impl_method_by_head
            .get(&(fn_key, crate::rust::sema::ImplTargetHead::Unresolved))
        {
            generic_cands.extend_from_slice(v);
        }
        if let Some((b0, _, b2)) = self.sema.trait_impl_method_index.get(fn_name) {
            concrete_cands.extend(b0.iter().copied());
            generic_cands.extend(b2.iter().copied());
        }
        type TraitCallCandidate = (usize, SubstEnv, FnDecl, Vec<Attr>, usize, FileId);
        let mut best_match: Option<(u8, TraitCallCandidate)> = None;
        let from_tid = self.sema.core_trait_id("convert", "From");
        let try_from_tid = self.sema.core_trait_id("convert", "TryFrom");
        let default_tid = self.sema.core_trait_id("default", "Default");
        for concrete_only in [true, false] {
            let cands = if concrete_only {
                &concrete_cands
            } else {
                &generic_cands
            };
            for &idx in cands {
                let imp_ref = &self.sema.trait_impls[idx];
                if let Some(rt) = required_trait
                    && imp_ref.trait_id != Some(rt)
                {
                    continue;
                }
                let is_concrete =
                    imp_ref.resolved_target.is_some() || imp_ref.block.generics.is_empty();
                if is_concrete != concrete_only {
                    continue;
                }
                let imp_resolved = if let Some(rt) = imp_ref.resolved_target {
                    Some(rt)
                } else if imp_ref.block.generics.is_empty() {
                    let target_te = imp_ref.block.target.clone();
                    let imp_mod = imp_ref.mod_id;
                    let saved = core::mem::take(&mut self.sema.subst_stack);
                    let resolved = self.sema.resolve_type(&target_te, imp_mod, None).ok();
                    self.sema.subst_stack = saved;
                    if let Some(rt) = resolved {
                        self.sema.trait_impls[idx].resolved_target = Some(rt);
                    }
                    resolved
                } else {
                    None
                };
                let imp = self.sema.trait_impls[idx].clone();
                let mut needs_post_validate = false;
                let mut subst = if let Some(rt) = imp_resolved {
                    if rt != target_ty {
                        continue;
                    }
                    SubstEnv::default()
                } else {
                    let targs = imp
                        .block
                        .trait_path
                        .as_ref()
                        .map_or_else(Vec::new, |(_, a)| a.clone());
                    if let Some(s) = self.sema.match_impl_target_with_trait_args(
                        &imp.block.generics,
                        &imp.block.target,
                        target_ty,
                        imp.trait_id,
                        &targs,
                        &[],
                        imp.mod_id,
                    ) {
                        if !self
                            .sema
                            .satisfies_subst_bounds(&s, &imp.block.generics, imp.mod_id, 1)
                        {
                            continue;
                        }
                        s
                    } else {
                        let mut partial_t = BTreeMap::new();
                        let mut partial_c = BTreeMap::new();
                        self.sema.unify_type_expr(
                            &imp.block.target,
                            target_ty,
                            &imp.block.generics,
                            &mut partial_t,
                            &mut partial_c,
                            imp.mod_id,
                            None,
                        );
                        if let Some(rt) = self.try_resolve_under(
                            &imp.block.target,
                            imp.mod_id,
                            None,
                            None,
                            &partial_t,
                            &partial_c,
                        ) && rt != target_ty
                        {
                            continue;
                        }
                        needs_post_validate = true;
                        SubstEnv {
                            types: partial_t,
                            consts: partial_c,
                            ..SubstEnv::default()
                        }
                    }
                };
                let Some((fdecl, fattrs, fn_mod, fn_file)) =
                    self.sema.lookup_trait_impl_or_default_method(&imp, fn_name)
                else {
                    continue;
                };
                if fdecl.params.len() != arg_tys.len() {
                    continue;
                }
                let is_default_method = self.sema.trait_impl_uses_default_method(&imp, fn_name);
                let targs = imp
                    .block
                    .trait_path
                    .as_ref()
                    .map_or_else(Vec::new, |(_, a)| a.clone());
                if !needs_post_validate {
                    self.sema.bind_trait_impl_header_type_args_ex(
                        &imp.block.generics,
                        imp.trait_id,
                        &targs,
                        imp.mod_id,
                        imp.block.span,
                        target_ty,
                        &mut subst,
                        is_default_method,
                    );
                }
                let mut inf_t = subst.types.clone();
                let mut inf_c = subst.consts.clone();
                let mut all_gens = imp.block.generics.clone();
                all_gens.extend(fdecl.generics.iter().cloned());
                let mut ok = true;
                if is_default_method
                    && needs_post_validate
                    && let Some(tid) = imp.trait_id
                {
                    let tr_gens = self.sema.traits[tid.0 as usize].decl.generics.clone();
                    let mut tr_all_gens = tr_gens.clone();
                    tr_all_gens.extend(fdecl.generics.iter().cloned());
                    let mut tr_inf_t = BTreeMap::new();
                    let mut tr_inf_c = BTreeMap::new();
                    for (p, &aty) in fdecl.params.iter().zip(arg_tys.iter()) {
                        let pte = match p {
                            FnParam::Typed { ty, .. } => ty,
                            FnParam::SelfParam { is_ref, is_mut, .. } => {
                                let exp_self = if *is_ref {
                                    self.sema.types.intern_ref(*is_mut, target_ty)
                                } else {
                                    target_ty
                                };
                                let ok_self = aty == exp_self
                                    || (*is_ref
                                        && !*is_mut
                                        && self.sema.types.deref_inner(aty) == Some(target_ty));
                                if !ok_self {
                                    ok = false;
                                    break;
                                }
                                continue;
                            }
                        };
                        self.sema.unify_type_expr(
                            pte,
                            aty,
                            &tr_all_gens,
                            &mut tr_inf_t,
                            &mut tr_inf_c,
                            fn_mod,
                            Some(target_ty),
                        );
                        if let Some(rpty) = self.try_resolve_under(
                            pte,
                            fn_mod,
                            Some(target_ty),
                            None,
                            &tr_inf_t,
                            &tr_inf_c,
                        ) && rpty != aty
                        {
                            ok = false;
                            break;
                        }
                    }
                    if ok {
                        for (gp, ga) in tr_gens.iter().zip(targs.iter()) {
                            if let (
                                GenericParam::Type { name: tname, .. },
                                GenericArg::Type(imp_te),
                            ) = (gp, ga)
                                && let Some(&tt) = tr_inf_t.get(tname)
                            {
                                self.sema.unify_type_expr(
                                    imp_te,
                                    tt,
                                    &imp.block.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    imp.mod_id,
                                    Some(target_ty),
                                );
                            }
                        }
                    }
                } else {
                    for (p, &aty) in fdecl.params.iter().zip(arg_tys.iter()) {
                        let pte = match p {
                            FnParam::Typed { ty, .. } => ty,
                            FnParam::SelfParam { is_ref, is_mut, .. } => {
                                let exp_self = if *is_ref {
                                    self.sema.types.intern_ref(*is_mut, target_ty)
                                } else {
                                    target_ty
                                };
                                let ok_self = aty == exp_self
                                    || (*is_ref
                                        && !*is_mut
                                        && self.sema.types.deref_inner(aty) == Some(target_ty));
                                if !ok_self {
                                    ok = false;
                                    break;
                                }
                                continue;
                            }
                        };
                        self.sema.unify_type_expr(
                            pte,
                            aty,
                            &all_gens,
                            &mut inf_t,
                            &mut inf_c,
                            fn_mod,
                            Some(target_ty),
                        );
                        if let Some(rpty) = self.try_resolve_under(
                            pte,
                            fn_mod,
                            Some(target_ty),
                            Some(&subst),
                            &inf_t,
                            &inf_c,
                        ) {
                            if rpty != aty {
                                ok = false;
                                break;
                            }
                        } else {
                            fn pte_may_defer_resolve(te: &TypeExpr) -> bool {
                                match &te.kind {
                                    TypeExprKind::Qualified { .. }
                                    | TypeExprKind::ImplTrait { .. }
                                    | TypeExprKind::ImplFn(_)
                                    | TypeExprKind::DynTrait { .. }
                                    | TypeExprKind::Infer => true,
                                    TypeExprKind::Path { segs, args } => {
                                        (segs.first().map(String::as_str) == Some("Self")
                                            && segs.len() > 1)
                                            || args.iter().any(|ga| match ga {
                                                GenericArg::Type(t) => pte_may_defer_resolve(t),
                                                _ => false,
                                            })
                                    }
                                    TypeExprKind::Ref { inner, .. }
                                    | TypeExprKind::Ptr { inner, .. }
                                    | TypeExprKind::Slice(inner)
                                    | TypeExprKind::Array(inner, _) => pte_may_defer_resolve(inner),
                                    TypeExprKind::Tuple(es) => es.iter().any(pte_may_defer_resolve),
                                    TypeExprKind::FnPtr { params, ret, .. } => {
                                        params.iter().any(pte_may_defer_resolve)
                                            || ret.as_deref().is_some_and(pte_may_defer_resolve)
                                    }
                                    TypeExprKind::Never => false,
                                }
                            }
                            if all_gens.is_empty() || !pte_may_defer_resolve(pte) {
                                ok = false;
                                break;
                            }
                        }
                    }
                }
                if ok && !fdecl.generics.is_empty() {
                    let fn_subst = SubstEnv {
                        types: inf_t.clone(),
                        consts: inf_c.clone(),
                        ..SubstEnv::default()
                    };
                    if !self
                        .sema
                        .satisfies_subst_bounds(&fn_subst, &fdecl.generics, fn_mod, 1)
                    {
                        ok = false;
                    }
                }
                if ok && needs_post_validate {
                    let has_unbound = imp.block.generics.iter().any(|gp| match gp {
                        GenericParam::Type { name, .. } => !inf_t.contains_key(name),
                        GenericParam::Const { name, .. } => !inf_c.contains_key(name),
                    });
                    if has_unbound {
                        self.propagate_trait_bound_args(
                            &all_gens, &mut inf_t, &mut inf_c, imp.mod_id,
                        );
                        let self_hints = self
                            .sema
                            .subst_stack
                            .last()
                            .and_then(|s| s.trait_bound_args.get("Self"))
                            .cloned()
                            .unwrap_or_default();
                        for gp in &imp.block.generics {
                            let GenericParam::Type {
                                name,
                                trait_bound_args,
                                ..
                            } = gp
                            else {
                                continue;
                            };
                            let Some(&bt) = inf_t.get(name) else {
                                continue;
                            };
                            let mut hints = self
                                .ty_trait_bound_hints
                                .get(&bt)
                                .cloned()
                                .unwrap_or_default();
                            if Some(bt) == self.self_ty {
                                hints.extend(self_hints.iter().cloned());
                            }
                            for (bpath, bargs) in trait_bound_args {
                                let Some(btid) = self.sema.resolve_trait_path(bpath, imp.mod_id)
                                else {
                                    continue;
                                };
                                for (htid, hargs) in &hints {
                                    if *htid != btid || hargs.len() != bargs.len() {
                                        continue;
                                    }
                                    let compat = bargs.iter().zip(hargs.iter()).all(|(ga, &ht)| {
                                        let GenericArg::Type(te) = ga else {
                                            return true;
                                        };
                                        match self.try_resolve_under(
                                            te,
                                            imp.mod_id,
                                            Some(target_ty),
                                            Some(&subst),
                                            &inf_t,
                                            &inf_c,
                                        ) {
                                            Some(rt) => rt == ht,
                                            None => true,
                                        }
                                    });
                                    if compat {
                                        for (ga, &ht) in bargs.iter().zip(hargs.iter()) {
                                            if let GenericArg::Type(te) = ga {
                                                self.sema.unify_type_expr(
                                                    te,
                                                    ht,
                                                    &all_gens,
                                                    &mut inf_t,
                                                    &mut inf_c,
                                                    imp.mod_id,
                                                    Some(target_ty),
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    for gp in &imp.block.generics {
                        match gp {
                            GenericParam::Type { name, .. } => {
                                if let Some(&t) = inf_t.get(name) {
                                    subst.types.insert(name.clone(), t);
                                } else {
                                    ok = false;
                                    break;
                                }
                            }
                            GenericParam::Const { name, .. } => {
                                if let Some(&c) = inf_c.get(name) {
                                    subst.consts.insert(name.clone(), c);
                                } else {
                                    ok = false;
                                    break;
                                }
                            }
                        }
                    }
                    if ok {
                        let resolved_target = self.try_resolve_under(
                            &imp.block.target,
                            imp.mod_id,
                            None,
                            Some(&subst),
                            &BTreeMap::new(),
                            &BTreeMap::new(),
                        );
                        if resolved_target != Some(target_ty)
                            || !self.sema.satisfies_subst_bounds(
                                &subst,
                                &imp.block.generics,
                                imp.mod_id,
                                1,
                            )
                        {
                            ok = false;
                        } else {
                            self.sema.bind_trait_impl_header_type_args_ex(
                                &imp.block.generics,
                                imp.trait_id,
                                &targs,
                                imp.mod_id,
                                imp.block.span,
                                target_ty,
                                &mut subst,
                                is_default_method,
                            );
                        }
                    }
                }
                if ok {
                    let in_scope = imp.trait_id.is_some_and(|tid| {
                        Some(tid) == from_tid
                            || Some(tid) == try_from_tid
                            || Some(tid) == default_tid
                            || self.sema.traits[tid.0 as usize].mod_id == self.mod_id
                            || self.sema.modules[self.mod_id]
                                .traits
                                .values()
                                .any(|&t| t == tid)
                    });
                    let score: u8 = match (in_scope, fdecl.generics.is_empty(), concrete_only) {
                        (true, true, true) => 0,
                        (true, true, false) => 1,
                        (true, false, true) => 2,
                        (true, false, false) => 3,
                        (false, true, true) => 4,
                        (false, true, false) => 5,
                        (false, false, true) => 6,
                        (false, false, false) => 7,
                    };
                    if score == 0 {
                        return Some((idx, subst, fdecl, fattrs, fn_mod, fn_file));
                    }
                    if best_match.as_ref().is_none_or(|(bs, _)| score < *bs) {
                        best_match = Some((score, (idx, subst, fdecl, fattrs, fn_mod, fn_file)));
                    }
                }
            }
        }
        best_match.map(|(_, m)| m)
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
                    .any(|gp| matches!(gp, GenericParam::Type { name, .. } if name == &segs[0])))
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
