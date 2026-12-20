//! Path, qualified-path, associated-method-ref, and constant-value-to-HIR lowering.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::sema::const_eval::ConstVal;
use crate::rust::sema::generics::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::BodyChecker;

impl<'a> BodyChecker<'a> {
    pub(super) fn check_path_expr(
        &mut self,
        segs: &[String],
        parent_ty_args: &[GenericArg],
        ty_args: &[GenericArg],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        if segs.len() == 1 && parent_ty_args.is_empty() && ty_args.is_empty() {
            let name = &segs[0];
            if let Some(access) = self.emit_var_access(name, span) {
                return Ok(access);
            }
            if let Some((cv, ty)) = self.lookup_local_const(name) {
                return Ok(self.const_val_to_hir(&cv, ty, span));
            }
        }
        // Associated const or unit variant on explicit generic type:
        // `ArrayBuf::<i32, 8>::CAP` or `Option::<i32>::None`.
        if !parent_ty_args.is_empty()
            && segs.len() >= 2
            && let Some(gid) = self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
        {
            let has_infer_parent = parent_ty_args.iter().any(
                |ga| matches!(ga, GenericArg::Type(t) if super::ast_util::type_expr_has_infer(t)),
            );
            let tid = if has_infer_parent {
                let eff_gid = self.unwrap_generic_type_alias(gid);
                let mut hint_tid: Option<TypeId> = None;
                let mut cands = Vec::new();
                if let Some(et) = expected {
                    cands.push(et);
                    if let TypeKind::FnPtr(fp) = self.sema.types.get(et).clone() {
                        cands.push(fp.ret);
                    }
                }
                if let Some(tok) = self.try_ok_hint {
                    cands.push(tok);
                }
                for cand in cands {
                    let inner = match self.sema.types.get(cand) {
                        TypeKind::Enum(en) => en
                            .variants
                            .iter()
                            .find(|v| {
                                matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1
                            })
                            .map(|v| v.fields[0].ty)
                            .unwrap_or(cand),
                        _ => cand,
                    };
                    if self
                        .sema
                        .mono_type_origin
                        .get(&inner)
                        .is_some_and(|(og, _)| self.unwrap_generic_type_alias(*og) == eff_gid)
                    {
                        hint_tid = Some(inner);
                        break;
                    }
                }
                if let Some(ht) = hint_tid {
                    ht
                } else {
                    self.sema.instantiate_generic_type(
                        gid,
                        parent_ty_args,
                        self.mod_id,
                        self.self_ty,
                        span,
                    )?
                }
            } else {
                self.sema.instantiate_generic_type(
                    gid,
                    parent_ty_args,
                    self.mod_id,
                    self.self_ty,
                    span,
                )?
            };
            let last = segs.last().unwrap();
            if let Some((cv, ty)) =
                self.sema
                    .resolve_trait_assoc_const_in_mod(tid, last, expected, self.mod_id)
            {
                return Ok(self.const_val_to_hir(&cv, ty, span));
            }
            if let TypeKind::Enum(e) = self.sema.types.get(tid).clone()
                && let Some(v_idx) = e.variants.iter().position(|v| v.name == *last)
            {
                let v = &e.variants[v_idx];
                if !v.fields.is_empty() {
                    if let Some(ctor_fn) = self.synthesize_tuple_ctor_fn(tid, Some(v_idx), span) {
                        return Ok(ctor_fn);
                    }
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "enum variant `{}` requires {} fields",
                            v.name,
                            v.fields.len()
                        ),
                    ));
                }
                return Ok(HirExpr {
                    kind: HirExprKind::EnumInit {
                        variant_idx: v_idx,
                        discriminant: v.discriminant,
                        fields: Vec::new(),
                    },
                    ty: tid,
                    span,
                });
            }
            if let Some(fn_ref) =
                self.resolve_type_method_as_fn_ref(tid, last, ty_args, expected, false, &[], span)?
            {
                return Ok(fn_ref);
            }
        }
        if let Some((cv, ty)) = self
            .sema
            .resolve_const_path(segs, self.mod_id, self.self_ty)
        {
            return Ok(self.const_val_to_hir(&cv, ty, span));
        }
        // Associated const on a concrete, `Self`, or associated type (inherent, generic impl, or trait impl).
        if segs.len() >= 2
            && let Some(ty) = self.sema.resolve_type_path_or_assoc(
                &segs[..segs.len() - 1],
                self.mod_id,
                self.self_ty,
            )
        {
            let cname = segs.last().unwrap();
            if segs.len() == 2
                && let Some(shints) = self
                    .sema
                    .subst_stack
                    .last()
                    .and_then(|s| s.trait_bound_args.get(&segs[0]))
                    .cloned()
            {
                for (btid, bargs) in &shints {
                    if !bargs.is_empty()
                        && let Some((cv, cty)) = self.sema.resolve_trait_assoc_const_with_args(
                            ty,
                            Some(*btid),
                            bargs,
                            cname,
                            expected,
                        )
                    {
                        return Ok(self.const_val_to_hir(&cv, cty, span));
                    }
                }
            }
            if let Some(thints) = self.ty_trait_bound_hints.get(&ty).cloned() {
                for (btid, bargs) in &thints {
                    if !bargs.is_empty()
                        && let Some((cv, cty)) = self.sema.resolve_trait_assoc_const_with_args(
                            ty,
                            Some(*btid),
                            bargs,
                            cname,
                            expected,
                        )
                    {
                        return Ok(self.const_val_to_hir(&cv, cty, span));
                    }
                }
            }
            if let Some((cv, cty)) =
                self.sema
                    .resolve_trait_assoc_const_in_mod(ty, cname, expected, self.mod_id)
            {
                return Ok(self.const_val_to_hir(&cv, cty, span));
            }
        }
        // Associated const on an uninstantiated generic type (e.g. `ri16::MIN_SELF`
        // where the instantiation comes from `expected` or `Self`).
        if segs.len() >= 2
            && parent_ty_args.is_empty()
            && let Some(gid) = self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
        {
            let eff_gid = self.unwrap_generic_type_alias(gid);
            let cand_ty = expected
                .filter(|exp| {
                    self.sema
                        .mono_type_origin
                        .get(exp)
                        .is_some_and(|(og, _)| *og == eff_gid)
                })
                .or_else(|| {
                    self.self_ty.filter(|st| {
                        self.sema
                            .mono_type_origin
                            .get(st)
                            .is_some_and(|(og, _)| *og == eff_gid)
                    })
                })
                .or_else(|| {
                    self.sema
                        .instantiate_generic_type(gid, &[], self.mod_id, self.self_ty, span)
                        .ok()
                });
            if let Some(ty) = cand_ty
                && let Some((cv, cty)) = self.sema.resolve_trait_assoc_const_in_mod(
                    ty,
                    segs.last().unwrap(),
                    expected,
                    self.mod_id,
                )
            {
                return Ok(self.const_val_to_hir(&cv, cty, span));
            }
            // Type-parameter-independent associated const on an uninstantiated generic type
            // (e.g. `CoroutineArgs::RESERVED_VARIANTS` where `impl<I> CoroutineArgs<I> { const RESERVED_VARIANTS: usize = 3; }`).
            let cname = segs.last().unwrap();
            let found_const = {
                let mut found = None;
                for imp in &self.sema.generic_impls {
                    let TypeExprKind::Path { segs: tsegs, .. } = &imp.block.target.kind else {
                        continue;
                    };
                    if self
                        .sema
                        .resolve_generic_type_path(tsegs, imp.mod_id)
                        .map(|g| self.sema.unwrap_generic_type_alias(g))
                        != Some(eff_gid)
                    {
                        continue;
                    }
                    for it in &imp.block.items {
                        if let ItemKind::Const(cdecl) = &it.kind
                            && cdecl.name == *cname
                        {
                            found = Some((imp.mod_id, cdecl.ty.clone(), cdecl.init.clone()));
                            break;
                        }
                    }
                    if found.is_some() {
                        break;
                    }
                }
                found
            };
            if let Some((imp_mod, cty_te, cinit)) = found_const {
                let saved = core::mem::take(&mut self.sema.subst_stack);
                let res = self
                    .sema
                    .resolve_type(&cty_te, imp_mod, None)
                    .and_then(|cty| {
                        self.sema
                            .eval_const_expr(&cinit, Some(cty), imp_mod, None)
                            .map(|(cv, _)| (cv, cty))
                    });
                self.sema.subst_stack = saved;
                if let Ok((cv, cty)) = res {
                    return Ok(self.const_val_to_hir(&cv, cty, span));
                }
            }
            // Associated const from a concrete trait impl targeting a specific instantiation of
            // `eff_gid` (e.g. `#[extension(pub trait CoroutineArgsExt)] impl ty::CoroutineArgs<TyCtxt>
            // { const RESERVED_VARIANTS: usize = 3; }` accessed as `CoroutineArgs::RESERVED_VARIANTS`).
            self.sema.sync_trait_impl_index();
            let trait_cands = self
                .sema
                .trait_impl_const_index
                .get(cname.as_str())
                .map(|(non_blanket, _)| non_blanket.clone())
                .unwrap_or_default();
            for imp_idx in trait_cands {
                let target_ty = {
                    let imp = &self.sema.trait_impls[imp_idx];
                    if let Some(rt) = imp.resolved_target {
                        Some(rt)
                    } else if imp.block.generics.is_empty() {
                        let imp_mod = imp.mod_id;
                        let target_te = imp.block.target.clone();
                        let saved = core::mem::take(&mut self.sema.subst_stack);
                        let rt = self.sema.resolve_type(&target_te, imp_mod, None).ok();
                        self.sema.subst_stack = saved;
                        rt
                    } else {
                        None
                    }
                };
                if let Some(rt) = target_ty
                    && self
                        .sema
                        .mono_type_origin
                        .get(&rt)
                        .is_some_and(|(og, _)| self.sema.unwrap_generic_type_alias(*og) == eff_gid)
                    && let Some((cv, cty)) =
                        self.sema
                            .resolve_trait_assoc_const_in_mod(rt, cname, expected, self.mod_id)
                {
                    return Ok(self.const_val_to_hir(&cv, cty, span));
                }
            }
        }
        // Associated const accessed via trait path (e.g. `BitFlagNum::ONE` where `Self`
        // comes from `expected` or `self.self_ty`).
        if segs.len() >= 2
            && parent_ty_args.is_empty()
            && let Some(tid) = self
                .sema
                .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
        {
            let cname = segs.last().unwrap();
            for cand_ty in [expected, self.self_ty].into_iter().flatten() {
                if let Some((cv, cty)) = self.sema.resolve_trait_assoc_const_with_args(
                    cand_ty,
                    Some(tid),
                    &[],
                    cname,
                    expected,
                ) {
                    return Ok(self.const_val_to_hir(&cv, cty, span));
                }
            }
        }
        if let Some((gid, ty)) = self.sema.resolve_static_path(segs, self.mod_id) {
            return Ok(HirExpr {
                kind: HirExprKind::Global(gid),
                ty,
                span,
            });
        }
        if let Some((enum_ty, v_idx)) = self
            .sema
            .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
            .or_else(|| {
                if segs.len() >= 3
                    && let Some(et) = self.sema.resolve_type_path_or_assoc(
                        &segs[..segs.len() - 1],
                        self.mod_id,
                        self.self_ty,
                    )
                    && let TypeKind::Enum(e) = self.sema.types.get(et)
                    && let Some(idx) = e
                        .variants
                        .iter()
                        .position(|v| v.name == *segs.last().unwrap())
                {
                    Some((et, idx))
                } else {
                    None
                }
            })
        {
            let (disc, nfields, vname) = match self.sema.types.get(enum_ty) {
                TypeKind::Enum(e) => {
                    let v = &e.variants[v_idx];
                    (v.discriminant, v.fields.len(), v.name.clone())
                }
                _ => unreachable!(),
            };
            if nfields > 0 {
                if let Some(ctor_fn) = self.synthesize_tuple_ctor_fn(enum_ty, Some(v_idx), span) {
                    return Ok(ctor_fn);
                }
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!("enum variant `{vname}` requires {nfields} fields"),
                ));
            }
            return Ok(HirExpr {
                kind: HirExprKind::EnumInit {
                    variant_idx: v_idx,
                    discriminant: disc,
                    fields: Vec::new(),
                },
                ty: enum_ty,
                span,
            });
        }
        // Generic enum unit variant (or tuple-variant constructor fn value): `Option::None`, `Some`, `Ok`.
        if let Some((gid, v_idx)) = self
            .sema
            .resolve_generic_enum_variant_path(segs, self.mod_id)
        {
            let eff_ty_args = if !parent_ty_args.is_empty() {
                parent_ty_args
            } else {
                ty_args
            };
            let eff_has_infer = eff_ty_args
                .iter()
                .any(|ga| matches!(ga, GenericArg::Type(te) if super::type_expr_has_infer(te)));
            let enum_ty = if !eff_ty_args.is_empty() && !eff_has_infer {
                self.sema.instantiate_generic_type(
                    gid,
                    eff_ty_args,
                    self.mod_id,
                    self.self_ty,
                    span,
                )?
            } else if !eff_ty_args.is_empty()
                && let Some(inferred) =
                    self.infer_generic_tuple_ctor_ty(gid, Some(v_idx), eff_ty_args, expected, span)?
            {
                inferred
            } else if eff_ty_args.is_empty()
                && let Some(exp) = expected
                && self
                    .sema
                    .mono_type_origin
                    .get(&exp)
                    .is_some_and(|(og, _)| *og == gid)
            {
                exp
            } else if let Some(inferred) =
                self.infer_generic_tuple_ctor_ty(gid, Some(v_idx), eff_ty_args, expected, span)?
            {
                inferred
            } else if eff_ty_args.is_empty()
                && expected.is_none()
                && let Some(item_ty) = self.rpit_iter_item
                && self
                    .sema
                    .mono_type_origin
                    .get(&item_ty)
                    .is_some_and(|(og, _)| *og == gid)
                && self
                    .expected_closure_sig
                    .as_ref()
                    .is_some_and(|(cparams, _)| {
                        matches!(
                            self.sema.types.get(item_ty),
                            TypeKind::Enum(e)
                                if e.variants.get(v_idx).is_some_and(|v| {
                                    v.fields.len() == cparams.len()
                                        && v.fields
                                            .iter()
                                            .zip(cparams.iter())
                                            .all(|(f, &cpt)| cpt == f.ty)
                                })
                        )
                    })
            {
                item_ty
            } else if let Some(defaulted) = {
                let tpl_gens = self.sema.generic_types[gid.0 as usize].generics.clone();
                let tpl_mod = self.sema.generic_types[gid.0 as usize].mod_id;
                let mut margs = Vec::with_capacity(tpl_gens.len());
                let mut all_ok = !tpl_gens.is_empty();
                for gp in &tpl_gens {
                    match gp {
                        GenericParam::Type {
                            default: Some(def_te),
                            ..
                        } => {
                            if let Ok(dt) = self.sema.resolve_type(def_te, tpl_mod, None) {
                                margs.push(MonoArg::Type(dt));
                            } else {
                                all_ok = false;
                                break;
                            }
                        }
                        GenericParam::Const {
                            ty: def_cty_te,
                            default: Some(def_ce),
                            ..
                        } => {
                            if let Ok(cty) = self.sema.resolve_type(def_cty_te, tpl_mod, None)
                                && let Ok((cv, _)) =
                                    self.sema.eval_const_expr(def_ce, Some(cty), tpl_mod, None)
                                && let Some(v) = cv.as_i128()
                            {
                                margs.push(MonoArg::Const(v));
                            } else {
                                all_ok = false;
                                break;
                            }
                        }
                        _ => {
                            all_ok = false;
                            break;
                        }
                    }
                }
                if all_ok {
                    self.sema
                        .instantiate_generic_type_mono(gid, margs, span)
                        .ok()
                } else {
                    None
                }
            } {
                defaulted
            } else {
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "type annotations needed for generic enum variant `{}`",
                        segs.join("::")
                    ),
                ));
            };
            let (disc, nfields, vname) = match self.sema.types.get(enum_ty) {
                TypeKind::Enum(e) => {
                    let v = &e.variants[v_idx];
                    (v.discriminant, v.fields.len(), v.name.clone())
                }
                _ => unreachable!(),
            };
            if nfields > 0 {
                if let Some(ctor_fn) = self.synthesize_tuple_ctor_fn(enum_ty, Some(v_idx), span) {
                    return Ok(ctor_fn);
                }
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!("enum variant `{vname}` requires {nfields} fields"),
                ));
            }
            return Ok(HirExpr {
                kind: HirExprKind::EnumInit {
                    variant_idx: v_idx,
                    discriminant: disc,
                    fields: Vec::new(),
                },
                ty: enum_ty,
                span,
            });
        }
        // Unit struct literal or tuple-struct constructor fn value.
        if let Some(st_ty) = self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
            && let TypeKind::Struct(s) = self.sema.types.get(st_ty).clone()
        {
            if s.fields.is_empty() {
                return Ok(HirExpr {
                    kind: HirExprKind::StructInit { fields: Vec::new() },
                    ty: st_ty,
                    span,
                });
            }
            if s.is_tuple
                && let Some(ctor_fn) = self.synthesize_tuple_ctor_fn(st_ty, None, span)
            {
                return Ok(ctor_fn);
            }
        }
        if let Some(gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
            && matches!(
                self.sema.generic_types[gid.0 as usize].kind,
                GenericTypeKind::Struct(StructDecl {
                    kind: StructKind::Tuple(_),
                    ..
                })
            )
        {
            let ta_has_infer = ty_args
                .iter()
                .any(|ga| matches!(ga, GenericArg::Type(te) if super::type_expr_has_infer(te)));
            let st_ty_opt = if !ty_args.is_empty() && !ta_has_infer {
                Some(self.sema.instantiate_generic_type(
                    gid,
                    ty_args,
                    self.mod_id,
                    self.self_ty,
                    span,
                )?)
            } else {
                self.infer_generic_tuple_ctor_ty(gid, None, ty_args, expected, span)?
            };
            if let Some(st_ty) = st_ty_opt
                && let Some(ctor_fn) = self.synthesize_tuple_ctor_fn(st_ty, None, span)
            {
                return Ok(ctor_fn);
            }
        }
        if let Some(gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
            && matches!(
                self.sema.generic_types[gid.0 as usize].kind,
                GenericTypeKind::Struct(StructDecl {
                    kind: StructKind::Unit,
                    ..
                })
            )
        {
            let st_ty = if !ty_args.is_empty() {
                self.sema
                    .instantiate_generic_type(gid, ty_args, self.mod_id, self.self_ty, span)?
            } else if let Some(exp) = expected
                && self
                    .sema
                    .mono_type_origin
                    .get(&exp)
                    .is_some_and(|(og, _)| *og == gid)
            {
                exp
            } else {
                self.sema
                    .instantiate_generic_type(gid, &[], self.mod_id, self.self_ty, span)?
            };
            return Ok(HirExpr {
                kind: HirExprKind::StructInit { fields: Vec::new() },
                ty: st_ty,
                span,
            });
        }
        if let Some(fid) = self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty) {
            self.sema.ensure_rpit_fn_checked(fid)?;
            let f = &self.sema.fn_sigs[fid.0 as usize];
            let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                params: f.params.clone(),
                ret: f.ret,
                is_c_abi: f.is_c_abi,
                is_variadic: false,
            });
            return Ok(HirExpr {
                kind: HirExprKind::FnRef(fid),
                ty: fp_ty,
                span,
            });
        }
        // Monomorphized function pointer value: `let f = identity::<i32>;` or `let f: fn(i32) -> i32 = identity;`.
        if let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) {
            let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
            let mut inf_types = BTreeMap::new();
            let mut inf_consts = BTreeMap::new();
            self.bind_explicit_generic_args(
                &tpl.decl.generics,
                ty_args,
                &mut inf_types,
                &mut inf_consts,
                tpl.mod_id,
                span,
            )?;
            let fn_hint: Option<(Vec<TypeId>, Option<TypeId>)> = expected
                .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                    TypeKind::FnPtr(fp) => Some((fp.params.clone(), Some(fp.ret))),
                    TypeKind::DynTrait(dt) => {
                        dt.fn_sig.as_ref().map(|(ps, r)| (ps.clone(), Some(*r)))
                    }
                    _ => None,
                })
                .or_else(|| self.expected_closure_sig.clone());
            if let Some((exp_params, exp_ret)) = fn_hint {
                let typed_params: Vec<&TypeExpr> = tpl
                    .decl
                    .params
                    .iter()
                    .filter_map(|p| match p {
                        FnParam::Typed { ty, .. } => Some(ty),
                        _ => None,
                    })
                    .collect();
                for (pt, &ct) in typed_params.iter().zip(exp_params.iter()) {
                    self.sema.unify_type_expr(
                        pt,
                        ct,
                        &tpl.decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl.mod_id,
                        None,
                    );
                }
                if let (Some(rt), Some(er)) = (&tpl.decl.ret, exp_ret) {
                    let (unify_mod, exp_rt) =
                        self.expand_type_alias_for_unify(tpl.mod_id, rt.clone());
                    self.sema.unify_type_expr(
                        &exp_rt,
                        er,
                        &tpl.decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl.mod_id,
                        None,
                    );
                    if inf_types.is_empty() && inf_consts.is_empty() && unify_mod != tpl.mod_id {
                        self.sema.unify_type_expr(
                            &exp_rt,
                            er,
                            &tpl.decl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            unify_mod,
                            None,
                        );
                    }
                    if inf_types.is_empty() && inf_consts.is_empty() {
                        let (ret_inner_te, exp_inner_ty) = if let TypeKind::Enum(et) =
                            self.sema.types.get(er).clone()
                            && let Some(ok_v) = et.variants.iter().find(|v| {
                                (v.name == "Ok" || v.name == "Some") && v.fields.len() == 1
                            })
                            && let TypeExprKind::Path { args: rargs, .. } = &exp_rt.kind
                            && let Some(GenericArg::Type(ok_te)) = rargs.first()
                        {
                            (ok_te, ok_v.fields[0].ty)
                        } else {
                            (&exp_rt, er)
                        };
                        if let Some(exp_elem) = self.sema.vec_elem_ty(exp_inner_ty)
                            && let TypeExprKind::Path { args: cargs, .. } = &ret_inner_te.kind
                            && let Some(GenericArg::Type(elem_te)) = cargs.first()
                        {
                            self.sema.unify_type_expr(
                                elem_te,
                                exp_elem,
                                &tpl.decl.generics,
                                &mut inf_types,
                                &mut inf_consts,
                                tpl.mod_id,
                                None,
                            );
                        }
                    }
                }
            }
            if let Some((pr_mod, pr_te, pr_sub)) = self.expected_closure_partial_ret.clone()
                && let Some(rt) = &tpl.decl.ret
                && let TypeExprKind::Path {
                    segs: pr_segs,
                    args: pr_args,
                } = &pr_te.kind
                && let Some(pr_last) = pr_segs.last().map(String::as_str)
            {
                let (exp_mod, exp_rt) = self.expand_type_alias_for_unify(tpl.mod_id, rt.clone());
                if let TypeExprKind::Path {
                    segs: rsegs,
                    args: rargs,
                } = &exp_rt.kind
                    && rsegs.last().map(String::as_str) == Some(pr_last)
                    && rargs.len() == pr_args.len()
                {
                    for (ra, pa) in rargs.iter().zip(pr_args.iter()) {
                        if let (GenericArg::Type(rte), GenericArg::Type(pte)) = (ra, pa)
                            && !super::ast_util::type_expr_has_infer(pte)
                        {
                            let resolved = if let Some(ref s) = pr_sub {
                                self.sema.push_subst(s.clone());
                                let r = self.sema.resolve_type(pte, pr_mod, self.self_ty).ok();
                                self.sema.pop_subst();
                                r
                            } else {
                                self.sema.resolve_type(pte, pr_mod, self.self_ty).ok()
                            };
                            if let Some(concrete_ty) = resolved {
                                self.sema.unify_type_expr(
                                    rte,
                                    concrete_ty,
                                    &tpl.decl.generics,
                                    &mut inf_types,
                                    &mut inf_consts,
                                    exp_mod,
                                    None,
                                );
                            }
                        }
                    }
                }
            }
            if let Some(sub_ty) = self.layer_subscriber_hint
                && tpl.decl.generics.len() == 1
                && let GenericParam::Type { name, .. } = &tpl.decl.generics[0]
                && !inf_types.contains_key(name)
            {
                inf_types.insert(name.clone(), sub_ty);
            }
            self.seed_nom_parser_generics(&tpl.decl, tpl.mod_id, &mut inf_types);
            let (subst, mono_args) = self.finalize_generic_bindings(
                &tpl.name,
                &tpl.decl.generics,
                &inf_types,
                &inf_consts,
                tpl.mod_id,
                span,
            )?;
            let fid = self.sema.instantiate_mono_fn(
                MonoFnKey::Free(gfid),
                mono_args,
                tpl.mod_id,
                tpl.file,
                None,
                &tpl.decl,
                &tpl.attrs,
                subst,
                span,
            )?;
            self.sema.ensure_rpit_fn_checked(fid)?;
            let f = &self.sema.fn_sigs[fid.0 as usize];
            let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                params: f.params.clone(),
                ret: f.ret,
                is_c_abi: f.is_c_abi,
                is_variadic: false,
            });
            return Ok(HirExpr {
                kind: HirExprKind::FnRef(fid),
                ty: fp_ty,
                span,
            });
        }
        // Generic-type inherent method used as a function value (e.g. `.map(Bucket::key)`).
        if segs.len() >= 2
            && let Some(raw_gid) = self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
        {
            let target_gid = self.unwrap_generic_type_alias(raw_gid);
            let mname = segs.last().unwrap();
            let fn_hint: Option<(Vec<TypeId>, Option<TypeId>)> = expected
                .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                    TypeKind::FnPtr(fp) => Some((fp.params.clone(), Some(fp.ret))),
                    TypeKind::DynTrait(dt) => {
                        dt.fn_sig.as_ref().map(|(ps, r)| (ps.clone(), Some(*r)))
                    }
                    _ => None,
                })
                .or_else(|| self.expected_closure_sig.clone());
            if let Some((exp_params, exp_ret)) = fn_hint {
                let mut recv_cands = Vec::new();
                if let Some(&p0) = exp_params.first() {
                    recv_cands.push(p0);
                }
                if let Some(rt) = exp_ret {
                    recv_cands.push(rt);
                }
                let matched_recv = recv_cands.into_iter().find_map(|mut cur| {
                    while let Some(inner) = self.sema.types.deref_inner(cur) {
                        if self
                            .sema
                            .mono_type_origin
                            .get(&cur)
                            .is_some_and(|(og, _)| *og == target_gid)
                        {
                            break;
                        }
                        cur = inner;
                    }
                    self.sema
                        .mono_type_origin
                        .get(&cur)
                        .is_some_and(|(og, _)| *og == target_gid)
                        .then_some(cur)
                });
                if let Some(recv_ty) = matched_recv
                    && !(mname == "new"
                        && !exp_params.is_empty()
                        && self
                            .sema
                            .box_inner_ty(recv_ty)
                            .is_some_and(|bi| self.sema.types.is_unsized(bi)))
                    && let Some((imp_idx, imp_subst, fdecl, fattrs, fn_mod, fn_file)) =
                        self.sema.find_generic_impl_method(recv_ty, mname)
                    && fdecl.generics.is_empty()
                {
                    let impl_generics = self.sema.generic_impls[imp_idx].block.generics.clone();
                    let mut mono_args = Vec::with_capacity(impl_generics.len());
                    for gp in &impl_generics {
                        match gp {
                            GenericParam::Type { name, .. } => {
                                if let Some(&tid) = imp_subst.types.get(name) {
                                    mono_args.push(MonoArg::Type(tid));
                                }
                            }
                            GenericParam::Const { name, .. } => {
                                if let Some(&(val, _)) = imp_subst.consts.get(name) {
                                    mono_args.push(MonoArg::Const(val));
                                }
                            }
                        }
                    }
                    if mono_args.len() == impl_generics.len()
                        && let Ok(fid) = self.sema.instantiate_mono_fn(
                            MonoFnKey::ImplMethod {
                                impl_idx: imp_idx,
                                method_name: mname.clone(),
                            },
                            mono_args,
                            fn_mod,
                            fn_file,
                            Some(recv_ty),
                            &fdecl,
                            &fattrs,
                            imp_subst,
                            span,
                        )
                    {
                        self.sema.ensure_rpit_fn_checked(fid)?;
                        let f = &self.sema.fn_sigs[fid.0 as usize];
                        let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                            params: f.params.clone(),
                            ret: f.ret,
                            is_c_abi: f.is_c_abi,
                            is_variadic: false,
                        });
                        return Ok(HirExpr {
                            kind: HirExprKind::FnRef(fid),
                            ty: fp_ty,
                            span,
                        });
                    }
                }
            }
        }
        if let Some(eid) = self.sema.resolve_extern_fn_path(segs, self.mod_id) {
            let ef = &self.sema.extern_fns[eid.0 as usize];
            let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                params: ef.params.clone(),
                ret: ef.ret,
                is_c_abi: true,
                is_variadic: ef.is_variadic,
            });
            return Ok(HirExpr {
                kind: HirExprKind::ExternFnRef(eid),
                ty: fp_ty,
                span,
            });
        }
        // Primitive `str::<method>` used as a function value (e.g. `str::as_bytes`, `str::parse::<u32>`).
        if segs.len() == 2 && segs[0] == "str" && parent_ty_args.is_empty() {
            let core_str_segs = [
                String::new(),
                String::from("core"),
                String::from("str"),
                segs[1].clone(),
            ];
            if ty_args.is_empty()
                && let Some(fid) = self.sema.resolve_fn_path(&core_str_segs, self.mod_id, None)
            {
                let f = &self.sema.fn_sigs[fid.0 as usize];
                let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                    params: f.params.clone(),
                    ret: f.ret,
                    is_c_abi: f.is_c_abi,
                    is_variadic: false,
                });
                return Ok(HirExpr {
                    kind: HirExprKind::FnRef(fid),
                    ty: fp_ty,
                    span,
                });
            }
            if self
                .sema
                .resolve_generic_fn_path(&core_str_segs, self.mod_id)
                .is_some()
            {
                return self.check_path_expr(&core_str_segs, &[], ty_args, expected, span);
            }
        }
        // Inherent, generic-impl, or trait method used as a function value,
        // e.g. `PathBuf::from` or `T::Token::peek`.
        if segs.len() >= 2
            && let Some(concrete) = self.sema.resolve_type_path_or_assoc(
                &segs[..segs.len() - 1],
                self.mod_id,
                self.self_ty,
            )
            && {
                let prefer_trait = segs.len() == 2
                    && self
                        .sema
                        .subst_stack
                        .iter()
                        .rev()
                        .any(|s| s.types.contains_key(&segs[0]));
                let bound_traits: Vec<TraitId> = if prefer_trait {
                    self.type_param_trait_bounds
                        .get(&segs[0])
                        .cloned()
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                if let Some(fn_ref) = self.resolve_type_method_as_fn_ref(
                    concrete,
                    segs.last().unwrap(),
                    ty_args,
                    expected,
                    prefer_trait,
                    &bound_traits,
                    span,
                )? {
                    return Ok(fn_ref);
                }
                false
            }
        {}
        // Method on an un-turbofished generic type used as a function value,
        // e.g. `.map(Box::as_ref)`, `.map(Box::as_mut)`, `.map(Vec::len)`.
        if segs.len() >= 2
            && parent_ty_args.is_empty()
            && let Some(gid) = self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
        {
            let first_param_hint = self
                .expected_closure_sig
                .as_ref()
                .and_then(|(ps, _)| ps.first().copied())
                .or_else(|| {
                    expected.and_then(|et| match self.sema.types.get(et) {
                        TypeKind::FnPtr(fp) => fp.params.first().copied(),
                        _ => None,
                    })
                });
            let prefer_ret = matches!(segs.last().map(String::as_str), Some("from" | "try_from"));
            let mut matched_ty = None;
            let try_ret_hint = |this: &Self| -> Option<TypeId> {
                let ret_hint = this
                    .expected_closure_sig
                    .as_ref()
                    .and_then(|(_, r)| *r)
                    .or_else(|| {
                        expected.and_then(|et| match this.sema.types.get(et) {
                            TypeKind::FnPtr(fp) => Some(fp.ret),
                            _ => None,
                        })
                    });
                let rt = ret_hint?;
                let rt_inner = this.sema.types.deref_inner(rt).unwrap_or(rt);
                let eff_gid = this.unwrap_generic_type_alias(gid);
                if this
                    .sema
                    .mono_type_origin
                    .get(&rt_inner)
                    .is_some_and(|(og, _)| this.unwrap_generic_type_alias(*og) == eff_gid)
                {
                    return Some(rt_inner);
                }
                if let TypeKind::Enum(et) = this.sema.types.get(rt_inner).clone()
                    && let Some(v) = et
                        .variants
                        .iter()
                        .find(|v| matches!(v.name.as_str(), "Some" | "Ok") && v.fields.len() == 1)
                {
                    let inner = this
                        .sema
                        .types
                        .deref_inner(v.fields[0].ty)
                        .unwrap_or(v.fields[0].ty);
                    if this
                        .sema
                        .mono_type_origin
                        .get(&inner)
                        .is_some_and(|(og, _)| this.unwrap_generic_type_alias(*og) == eff_gid)
                    {
                        return Some(inner);
                    }
                }
                None
            };
            if prefer_ret {
                let ret_cand = try_ret_hint(self);
                let reject_unsized_box_new = segs.last().map(String::as_str) == Some("new")
                    && first_param_hint.is_some()
                    && ret_cand.is_some_and(|mt| {
                        self.sema
                            .box_inner_ty(mt)
                            .is_some_and(|bi| self.sema.types.is_unsized(bi))
                    });
                if !reject_unsized_box_new {
                    matched_ty = ret_cand;
                }
            }
            if matched_ty.is_none()
                && let Some(p0) = first_param_hint
            {
                let mut cand = p0;
                let eff_gid = self.unwrap_generic_type_alias(gid);
                for _ in 0..3 {
                    if let Some((og, _)) = self.sema.mono_type_origin.get(&cand)
                        && self.unwrap_generic_type_alias(*og) == eff_gid
                    {
                        matched_ty = Some(cand);
                        break;
                    }
                    if let Some(inner) = self.sema.types.deref_inner(cand) {
                        cand = inner;
                    } else {
                        break;
                    }
                }
            }
            if matched_ty.is_none() {
                let ret_cand = try_ret_hint(self);
                let reject_unsized_box_new = segs.last().map(String::as_str) == Some("new")
                    && first_param_hint.is_some()
                    && ret_cand.is_some_and(|mt| {
                        self.sema
                            .box_inner_ty(mt)
                            .is_some_and(|bi| self.sema.types.is_unsized(bi))
                    });
                if !reject_unsized_box_new {
                    matched_ty = ret_cand;
                }
            }
            if let Some(p0) = first_param_hint {
                if matched_ty.is_none()
                    && let Some((_, imp, fdecl, _)) = self
                        .sema
                        .find_generic_impl_for_type_template(gid, segs.last().unwrap())
                    && let Some(FnParam::Typed { ty: p0_te, .. }) = fdecl.params.first()
                {
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        p0_te,
                        p0,
                        &imp.block.generics,
                        &mut inf_t,
                        &mut inf_c,
                        imp.mod_id,
                        None,
                    );
                    if let Some(inst) = self.try_resolve_under(
                        &imp.block.target,
                        imp.mod_id,
                        None,
                        None,
                        &inf_t,
                        &inf_c,
                    ) {
                        matched_ty = Some(inst);
                    } else if let TypeKind::Enum(ret_et) = self.sema.types.get(self.ret_ty).clone()
                        && let Some(err_v) = ret_et
                            .variants
                            .iter()
                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                        && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
                    {
                        let ret_err_ty = err_v.fields[0].ty;
                        let from_idxs = self
                            .sema
                            .trait_impls_by_trait
                            .get(&from_tid)
                            .cloned()
                            .unwrap_or_default();
                        for idx in from_idxs {
                            let fimp = self.sema.trait_impls[idx].clone();
                            let Some((_, ref ftargs)) = fimp.block.trait_path else {
                                continue;
                            };
                            let Some(GenericArg::Type(from_src_te)) = ftargs.first() else {
                                continue;
                            };
                            let TypeExprKind::Path { segs: fsegs, .. } = &from_src_te.kind else {
                                continue;
                            };
                            let Some(src_gid) =
                                self.sema.resolve_generic_type_path(fsegs, fimp.mod_id)
                            else {
                                continue;
                            };
                            if self.unwrap_generic_type_alias(src_gid) != gid {
                                continue;
                            }
                            if let Some(fsub) = self.sema.match_impl_target(
                                &fimp.block.generics,
                                &fimp.block.target,
                                ret_err_ty,
                                fimp.mod_id,
                            ) {
                                self.sema.push_subst(fsub);
                                let cand = self
                                    .sema
                                    .resolve_type(from_src_te, fimp.mod_id, Some(ret_err_ty))
                                    .ok();
                                self.sema.pop_subst();
                                if let Some(cty) = cand {
                                    matched_ty = Some(cty);
                                    break;
                                }
                            }
                        }
                    }
                }
                if matched_ty.is_none()
                    && let Some(iter_item) = self.rpit_iter_item
                    && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
                {
                    // Reverse-infer generic iterator constructor from RPIT `Iterator<Item = ...>`
                    // (e.g. `-> Option<impl Iterator<Item = Result<CrlDistributionPoint, Error>>>`
                    // with `.map(DerIterator::new)` where `impl<T> Iterator for DerIterator<T> { type Item = Result<T, Error>; }`).
                    self.sema.sync_trait_impl_index();
                    let eff_gid = self.unwrap_generic_type_alias(gid);
                    let idxs = self
                        .sema
                        .trait_impls_by_trait
                        .get(&iter_tid)
                        .cloned()
                        .unwrap_or_default();
                    for ti_idx in idxs {
                        let (imp_mod, imp_gens, imp_target, item_te_opt) = {
                            let imp = &self.sema.trait_impls[ti_idx];
                            let ite = imp.block.items.iter().find_map(|it| match &it.kind {
                                ItemKind::TypeAlias { name, ty, .. } if name == "Item" => {
                                    Some(ty.clone())
                                }
                                _ => None,
                            });
                            (
                                imp.mod_id,
                                imp.block.generics.clone(),
                                imp.block.target.clone(),
                                ite,
                            )
                        };
                        let Some(item_te) = item_te_opt else {
                            continue;
                        };
                        let target_matches = match &imp_target.kind {
                            TypeExprKind::Path { segs: tsegs, .. } => self
                                .sema
                                .resolve_generic_type_path(tsegs, imp_mod)
                                .is_some_and(|g| self.unwrap_generic_type_alias(g) == eff_gid),
                            _ => false,
                        };
                        if !target_matches {
                            continue;
                        }
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        self.sema.unify_type_expr(
                            &item_te, iter_item, &imp_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                        );
                        if (!inf_t.is_empty() || !inf_c.is_empty())
                            && let Some(inst) = self.try_resolve_under(
                                &imp_target,
                                imp_mod,
                                None,
                                None,
                                &inf_t,
                                &inf_c,
                            )
                        {
                            matched_ty = Some(inst);
                            break;
                        }
                    }
                }
                if matched_ty.is_none()
                    && segs.last().map(String::as_str) == Some("new")
                    && self.sema.generic_types[gid.0 as usize].generics.len() == 1
                    && {
                        let eff_gid = self.unwrap_generic_type_alias(gid);
                        let gparam_name =
                            match &self.sema.generic_types[eff_gid.0 as usize].generics[0] {
                                GenericParam::Type { name, .. } => Some(name.as_str()),
                                _ => None,
                            };
                        match self
                            .sema
                            .find_generic_impl_for_type_template(eff_gid, "new")
                        {
                            Some((_, _, fdecl, _)) => gparam_name.is_some_and(|gn| {
                                fdecl.params.first().is_some_and(|fp| match fp {
                                    FnParam::Typed { ty, .. } => {
                                        super::ast_util::type_expr_mentions_ident(ty, gn)
                                    }
                                    _ => false,
                                })
                            }),
                            None => true,
                        }
                    }
                    && let Ok(inst) =
                        self.sema
                            .instantiate_generic_type_mono(gid, vec![MonoArg::Type(p0)], span)
                {
                    matched_ty = Some(inst);
                }
                if matched_ty.is_none() {
                    // Trait impl on a generic type template used as a function value,
                    // e.g. `.and_then(BitLength::from_byte_len)` where
                    // `impl FromByteLen<u64> for BitLength<u64>`.
                    self.sema.sync_trait_impl_index();
                    let eff_gid = self.unwrap_generic_type_alias(gid);
                    let mname_s = segs.last().unwrap().clone();
                    let cand_idxs = self
                        .sema
                        .trait_impl_by_generic_target
                        .get(&(eff_gid, mname_s.clone()))
                        .cloned()
                        .unwrap_or_default();
                    let mut uniq_target: Option<TypeId> = None;
                    let mut multi_target = false;
                    for ti_idx in cand_idxs {
                        let (imp_resolved, imp_gens, imp_target, imp_mod) = {
                            let imp = &self.sema.trait_impls[ti_idx];
                            (
                                imp.resolved_target,
                                imp.block.generics.clone(),
                                imp.block.target.clone(),
                                imp.mod_id,
                            )
                        };
                        let Some((fdecl, _, fn_mod, _)) =
                            self.sema.lookup_trait_impl_or_default_method(
                                &self.sema.trait_impls[ti_idx],
                                &mname_s,
                            )
                        else {
                            continue;
                        };
                        let Some(FnParam::Typed { ty: p0_te, .. }) = fdecl.params.first() else {
                            continue;
                        };
                        if fdecl.params.len() != 1 {
                            continue;
                        }
                        let cand_ty = if let Some(rt) = imp_resolved {
                            (self.sema.resolve_type(p0_te, fn_mod, Some(rt)).ok() == Some(p0))
                                .then_some(rt)
                        } else {
                            let mut all_gens = imp_gens.clone();
                            for gp in &fdecl.generics {
                                let gname = match gp {
                                    GenericParam::Type { name, .. }
                                    | GenericParam::Const { name, .. } => name,
                                };
                                if !all_gens.iter().any(|eg| match eg {
                                    GenericParam::Type { name, .. }
                                    | GenericParam::Const { name, .. } => name == gname,
                                }) {
                                    all_gens.push(gp.clone());
                                }
                            }
                            let mut inf_t = BTreeMap::new();
                            let mut inf_c = BTreeMap::new();
                            self.sema.unify_type_expr(
                                p0_te, p0, &all_gens, &mut inf_t, &mut inf_c, fn_mod, None,
                            );
                            for gp in &all_gens {
                                if let GenericParam::Type {
                                    name, assoc_bounds, ..
                                } = gp
                                    && let Some(&bt) = inf_t.get(name)
                                {
                                    for (bp, aname, rhs_te) in assoc_bounds {
                                        if let Some(btid) = self.sema.resolve_trait_path(bp, fn_mod)
                                            && let Some(aval) =
                                                self.sema.resolve_assoc_type(bt, Some(btid), aname)
                                        {
                                            self.sema.unify_type_expr(
                                                rhs_te, aval, &all_gens, &mut inf_t, &mut inf_c,
                                                fn_mod, None,
                                            );
                                        }
                                    }
                                }
                            }
                            self.try_resolve_under(&imp_target, imp_mod, None, None, &inf_t, &inf_c)
                        };
                        if let Some(ct) = cand_ty {
                            if uniq_target.is_some_and(|prev| prev != ct) {
                                multi_target = true;
                                break;
                            }
                            uniq_target = Some(ct);
                        }
                    }
                    if !multi_target && let Some(ct) = uniq_target {
                        matched_ty = Some(ct);
                    }
                }
            }
            if let Some(concrete) = matched_ty
                && let Some(fn_ref) = self.resolve_type_method_as_fn_ref(
                    concrete,
                    segs.last().unwrap(),
                    ty_args,
                    expected,
                    false,
                    &[],
                    span,
                )?
            {
                return Ok(fn_ref);
            }
        }
        // Trait method used as a function value, e.g. `Iterator::next`, `Clone::clone`,
        // `Into::<[_; 2]>::into`.
        if segs.len() >= 2
            && let Some(trait_id) = self
                .sema
                .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
        {
            let mname = segs.last().unwrap();
            let fn_hint = self
                .expected_closure_sig
                .as_ref()
                .map(|(ps, r)| (ps.clone(), *r))
                .or_else(|| {
                    expected.and_then(|et| {
                        let inner_et = self.sema.types.deref_inner(et).unwrap_or(et);
                        match self.sema.types.get(inner_et) {
                            TypeKind::FnPtr(fp) => Some((fp.params.clone(), Some(fp.ret))),
                            TypeKind::DynTrait(dt) => {
                                dt.fn_sig.as_ref().map(|(ps, r)| (ps.clone(), Some(*r)))
                            }
                            _ => None,
                        }
                    })
                });
            if let Some((ps, r)) = fn_hint {
                if ((Some(trait_id) == self.sema.core_trait_id("convert", "Into")
                    && mname == "into")
                    || (Some(trait_id) == self.sema.core_trait_id("convert", "TryInto")
                        && mname == "try_into"))
                    && ps.len() == 1
                    && !parent_ty_args.iter().any(
                        |ga| matches!(ga, GenericArg::Type(te) if super::type_expr_has_infer(te)),
                    )
                {
                    let explicit_target = parent_ty_args.first().and_then(|ga| match ga {
                        GenericArg::Type(te) => {
                            self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                        }
                        _ => None,
                    });
                    let eff_ret = if mname == "into" {
                        explicit_target.or(r)
                    } else {
                        r
                    };
                    let p_param = ClosureParam {
                        pat: Pat {
                            kind: PatKind::Ident {
                                name: String::from("__into_v"),
                                is_mut: false,
                                by_ref: false,
                                subpat: None,
                            },
                            span,
                        },
                        ty: None,
                        span,
                    };
                    let body_e = Expr {
                        kind: ExprKind::MethodCall {
                            receiver: Box::new(Expr {
                                kind: ExprKind::Path {
                                    segs: vec![String::from("__into_v")],
                                    parent_ty_args: Vec::new(),
                                    ty_args: Vec::new(),
                                },
                                span,
                            }),
                            method: mname.clone(),
                            ty_args: if mname == "try_into" {
                                parent_ty_args.to_vec()
                            } else {
                                Vec::new()
                            },
                            args: Vec::new(),
                        },
                        span,
                    };
                    let prev_csig = self.expected_closure_sig.take();
                    self.expected_closure_sig = Some((ps.clone(), eff_ret));
                    let cl_res =
                        self.check_closure_expr(false, &[p_param], None, &body_e, expected, span);
                    self.expected_closure_sig = prev_csig;
                    if let Ok(hcl) = cl_res {
                        return Ok(hcl);
                    }
                }
                let (takes_no_self, sig_self_cand, sig_trait_args) = {
                    let tr = self.sema.traits[trait_id.0 as usize].clone();
                    let tf_opt = tr.decl.items.iter().find_map(|it| match it {
                        TraitItem::Fn(f) if f.name == *mname => Some(f.clone()),
                        _ => None,
                    });
                    if let Some(tf) = tf_opt {
                        let no_self = !matches!(tf.params.first(), Some(FnParam::SelfParam { .. }));
                        let mut sig_gens = vec![GenericParam::Type {
                            name: String::from("Self"),
                            default: None,
                            trait_bounds: Vec::new(),
                            trait_bound_args: Vec::new(),
                            assoc_bounds: Vec::new(),
                            fn_bound: None,
                            span: tf.span,
                        }];
                        sig_gens.extend(tr.decl.generics.iter().cloned());
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        for (fp, &hp) in tf.params.iter().zip(ps.iter()) {
                            match fp {
                                FnParam::Typed { ty, .. } => {
                                    self.sema.unify_type_expr(
                                        ty, hp, &sig_gens, &mut inf_t, &mut inf_c, tr.mod_id, None,
                                    );
                                }
                                FnParam::SelfParam { is_ref, .. } => {
                                    let st = if *is_ref {
                                        self.sema.types.deref_inner(hp).unwrap_or(hp)
                                    } else {
                                        hp
                                    };
                                    inf_t.entry(String::from("Self")).or_insert(st);
                                }
                            }
                        }
                        if let (Some(ret_te), Some(hr)) = (&tf.ret, r) {
                            let (u_mod, exp_ret) =
                                self.expand_type_alias_for_unify(tr.mod_id, ret_te.clone());
                            self.sema.unify_type_expr(
                                &exp_ret, hr, &sig_gens, &mut inf_t, &mut inf_c, u_mod, None,
                            );
                        }
                        let mut targs = Vec::new();
                        for gp in &tr.decl.generics {
                            if let GenericParam::Type { name, .. } = gp
                                && let Some(&t) = inf_t.get(name)
                            {
                                targs.push(t);
                            }
                        }
                        (no_self, inf_t.get("Self").copied(), targs)
                    } else {
                        (false, None, Vec::new())
                    }
                };
                let mut cands: Vec<(TypeId, bool)> = Vec::new();
                let push_cand = |cands: &mut Vec<(TypeId, bool)>, ty: TypeId, derefed: bool| {
                    if !cands.iter().any(|(c, d)| *c == ty && *d == derefed) {
                        cands.push((ty, derefed));
                    }
                };
                if let Some(sc) = sig_self_cand {
                    push_cand(&mut cands, sc, false);
                }
                for &ta in &sig_trait_args {
                    push_cand(&mut cands, ta, false);
                }
                if takes_no_self {
                    if let Some(rt) = r {
                        push_cand(&mut cands, rt, false);
                        if let TypeKind::Enum(et) = self.sema.types.get(rt).clone()
                            && let Some(v) = et.variants.iter().find(|v| {
                                matches!(v.name.as_str(), "Some" | "Ok") && v.fields.len() == 1
                            })
                        {
                            push_cand(&mut cands, v.fields[0].ty, false);
                        }
                    }
                    if let Some(te) = self.try_err_hint {
                        push_cand(&mut cands, te, false);
                    }
                    if !self.is_inferring_ret
                        && let TypeKind::Enum(ret_et) = self.sema.types.get(self.ret_ty).clone()
                        && let Some(ev) = ret_et
                            .variants
                            .iter()
                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                    {
                        push_cand(&mut cands, ev.fields[0].ty, false);
                    }
                    if let Some(st) = self.self_ty {
                        push_cand(&mut cands, st, false);
                    }
                }
                if let Some(&p0) = ps.first() {
                    push_cand(&mut cands, p0, false);
                    if let Some(inner) = self.sema.types.deref_inner(p0)
                        && inner != p0
                    {
                        push_cand(&mut cands, inner, true);
                    }
                }
                if let Some(rt) = r {
                    push_cand(&mut cands, rt, false);
                }
                for (cand, derefed_p0) in cands {
                    if let TypeKind::DynTrait(_) = self.sema.types.get(cand).clone()
                        && !ps.is_empty()
                        && self
                            .sema
                            .dyn_vtable_slots(cand)
                            .iter()
                            .any(|(st, mn, _)| *st == Some(trait_id) && mn == mname)
                    {
                        let p_params: Vec<ClosureParam> = (0..ps.len())
                            .map(|pi| ClosureParam {
                                pat: Pat {
                                    kind: PatKind::Ident {
                                        name: format!("__dyn_p{pi}"),
                                        is_mut: false,
                                        by_ref: false,
                                        subpat: None,
                                    },
                                    span,
                                },
                                ty: None,
                                span,
                            })
                            .collect();
                        let recv_e = Expr {
                            kind: ExprKind::Path {
                                segs: vec![String::from("__dyn_p0")],
                                parent_ty_args: Vec::new(),
                                ty_args: Vec::new(),
                            },
                            span,
                        };
                        let call_args: Vec<Expr> = (1..ps.len())
                            .map(|pi| Expr {
                                kind: ExprKind::Path {
                                    segs: vec![format!("__dyn_p{pi}")],
                                    parent_ty_args: Vec::new(),
                                    ty_args: Vec::new(),
                                },
                                span,
                            })
                            .collect();
                        let body_e = Expr {
                            kind: ExprKind::MethodCall {
                                receiver: Box::new(recv_e),
                                method: mname.clone(),
                                ty_args: ty_args.to_vec(),
                                args: call_args,
                            },
                            span,
                        };
                        let cl_e = Expr {
                            kind: ExprKind::Closure {
                                is_move: false,
                                params: p_params,
                                ret: None,
                                body: Box::new(body_e),
                            },
                            span,
                        };
                        let prev_csig = self.expected_closure_sig.take();
                        self.expected_closure_sig = Some((ps.clone(), r));
                        let cl_res = self.check_expr(&cl_e, expected);
                        self.expected_closure_sig = prev_csig;
                        if let Ok(hcl) = cl_res {
                            return Ok(hcl);
                        }
                    }
                    let mut explicit_targs: Vec<TypeId> = Vec::new();
                    let mut targs_ok = true;
                    let cand_elem_hint = match self.sema.types.get(cand) {
                        TypeKind::Tuple(tt) if !tt.elems.is_empty() => Some(tt.elems[0]),
                        TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => Some(*elem),
                        _ => Some(cand),
                    };
                    for ga in parent_ty_args {
                        if let GenericArg::Type(te) = ga {
                            let resolved = match &te.kind {
                                TypeExprKind::Array(elem_te, len_expr)
                                    if matches!(elem_te.kind, TypeExprKind::Infer) =>
                                {
                                    if let Some(ce) = cand_elem_hint
                                        && let Ok((cv, _)) = self.sema.eval_const_expr(
                                            len_expr,
                                            Some(TY_USIZE),
                                            self.mod_id,
                                            self.self_ty,
                                        )
                                        && let Some(n) = cv.as_i128()
                                        && n >= 0
                                    {
                                        Some(self.sema.types.intern_array(ce, n as u64))
                                    } else {
                                        None
                                    }
                                }
                                _ => self.sema.resolve_type(te, self.mod_id, self.self_ty).ok(),
                            };
                            if let Some(rt) = resolved {
                                explicit_targs.push(rt);
                            } else {
                                targs_ok = false;
                                break;
                            }
                        }
                    }
                    if !targs_ok {
                        continue;
                    }
                    let found = if !explicit_targs.is_empty() {
                        self.sema.find_trait_impl_method_with_trait_args(
                            cand,
                            mname,
                            Some(trait_id),
                            &explicit_targs,
                        )
                    } else if !sig_trait_args.is_empty() {
                        self.sema
                            .find_trait_impl_method_with_trait_args(
                                cand,
                                mname,
                                Some(trait_id),
                                &sig_trait_args,
                            )
                            .or_else(|| {
                                self.sema
                                    .find_trait_impl_method(cand, mname, Some(trait_id))
                            })
                    } else if ps.len() >= 2 {
                        self.sema
                            .find_trait_impl_method_with_trait_args(
                                cand,
                                mname,
                                Some(trait_id),
                                &ps[1..],
                            )
                            .or_else(|| {
                                self.sema
                                    .find_trait_impl_method(cand, mname, Some(trait_id))
                            })
                    } else if let Some(rt) = r {
                        let ref_ret_inner = self.sema.types.deref_inner(rt).filter(|_| {
                            matches!(
                                mname.as_str(),
                                "as_ref" | "as_mut" | "borrow" | "borrow_mut"
                            )
                        });
                        let by_inner = ref_ret_inner.and_then(|ri| {
                            self.sema.find_trait_impl_method_with_trait_args(
                                cand,
                                mname,
                                Some(trait_id),
                                &[ri],
                            )
                        });
                        by_inner
                            .or_else(|| {
                                self.sema.find_trait_impl_method_with_trait_args(
                                    cand,
                                    mname,
                                    Some(trait_id),
                                    &[rt],
                                )
                            })
                            .or_else(|| {
                                self.sema
                                    .find_trait_impl_method(cand, mname, Some(trait_id))
                            })
                    } else if mname == "into"
                        && let Some(err_hint) = self.try_err_hint.or_else(|| {
                            (!self.is_inferring_ret)
                                .then(|| match self.sema.types.get(self.ret_ty) {
                                    TypeKind::Enum(ret_et) => ret_et
                                        .variants
                                        .iter()
                                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                                        .map(|v| v.fields[0].ty),
                                    _ => None,
                                })
                                .flatten()
                        })
                    {
                        self.sema
                            .find_trait_impl_method_with_trait_args(
                                cand,
                                mname,
                                Some(trait_id),
                                &[err_hint],
                            )
                            .or_else(|| {
                                self.sema
                                    .find_trait_impl_method(cand, mname, Some(trait_id))
                            })
                    } else {
                        self.sema
                            .find_trait_impl_method(cand, mname, Some(trait_id))
                    };
                    if let Some((impl_idx, mut impl_subst, fdecl, fattrs, fn_mod, fn_file)) = found
                    {
                        if derefed_p0
                            && matches!(
                                fdecl.params.first(),
                                Some(FnParam::SelfParam { is_ref: false, .. })
                            )
                        {
                            continue;
                        }
                        if !derefed_p0
                            && matches!(
                                fdecl.params.first(),
                                Some(FnParam::SelfParam { is_ref: true, .. })
                            )
                        {
                            continue;
                        }
                        if !fdecl.generics.is_empty() {
                            let mut inf_t: BTreeMap<String, TypeId> = BTreeMap::new();
                            let mut inf_c: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
                            if !ty_args.is_empty() {
                                let _ = self.bind_explicit_generic_args(
                                    &fdecl.generics,
                                    ty_args,
                                    &mut inf_t,
                                    &mut inf_c,
                                    fn_mod,
                                    span,
                                );
                            }
                            // Fill partial turbofish `_` in `Iterator::collect::<Result<Vec<T>, _>>`
                            // from `<cand as Iterator>::Item`.
                            if mname == "collect"
                                && ty_args.len() == 1
                                && let Some(GenericParam::Type { name: bname, .. }) =
                                    fdecl.generics.first()
                                && !inf_t.contains_key(bname)
                                && let GenericArg::Type(coll_te) = &ty_args[0]
                                && super::ast_util::type_expr_has_infer(coll_te)
                                && let Some(item_ty) =
                                    self.sema.resolve_assoc_type(cand, Some(trait_id), "Item")
                            {
                                fn fill_collect_partial(
                                    this: &mut BodyChecker<'_>,
                                    te: &TypeExpr,
                                    item_ty: TypeId,
                                    span: Span,
                                ) -> Option<TypeId> {
                                    if matches!(te.kind, TypeExprKind::Infer) {
                                        return Some(item_ty);
                                    }
                                    if !super::ast_util::type_expr_has_infer(te) {
                                        return this
                                            .sema
                                            .resolve_type(te, this.mod_id, this.self_ty)
                                            .ok();
                                    }
                                    let TypeExprKind::Path { segs, args } = &te.kind else {
                                        return None;
                                    };
                                    let gid = this
                                        .sema
                                        .resolve_generic_type_path(segs, this.mod_id)
                                        .map(|g| this.unwrap_generic_type_alias(g))?;
                                    if Some(gid) == this.sema.core_result_gid()
                                        && args.len() == 2
                                        && let (GenericArg::Type(ok_te), GenericArg::Type(err_te)) =
                                            (&args[0], &args[1])
                                        && let TypeKind::Enum(iet) =
                                            this.sema.types.get(item_ty).clone()
                                        && let Some(iok) = iet
                                            .variants
                                            .iter()
                                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                            .map(|v| v.fields[0].ty)
                                        && let Some(ierr) = iet
                                            .variants
                                            .iter()
                                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                                            .map(|v| v.fields[0].ty)
                                    {
                                        let ok_ty = fill_collect_partial(this, ok_te, iok, span)?;
                                        let err_ty =
                                            fill_collect_partial(this, err_te, ierr, span)?;
                                        return this
                                            .sema
                                            .instantiate_generic_type_mono(
                                                gid,
                                                vec![MonoArg::Type(ok_ty), MonoArg::Type(err_ty)],
                                                span,
                                            )
                                            .ok();
                                    }
                                    if Some(gid) == this.sema.core_option_gid()
                                        && args.len() == 1
                                        && let GenericArg::Type(inner_te) = &args[0]
                                        && let TypeKind::Enum(iet) =
                                            this.sema.types.get(item_ty).clone()
                                        && let Some(isome) = iet
                                            .variants
                                            .iter()
                                            .find(|v| v.name == "Some" && v.fields.len() == 1)
                                            .map(|v| v.fields[0].ty)
                                    {
                                        let some_ty =
                                            fill_collect_partial(this, inner_te, isome, span)?;
                                        return this
                                            .sema
                                            .instantiate_generic_type_mono(
                                                gid,
                                                vec![MonoArg::Type(some_ty)],
                                                span,
                                            )
                                            .ok();
                                    }
                                    if args.len() == 1
                                        && let GenericArg::Type(elem_te) = &args[0]
                                    {
                                        let elem_ty =
                                            fill_collect_partial(this, elem_te, item_ty, span)?;
                                        return this
                                            .sema
                                            .instantiate_generic_type_mono(
                                                gid,
                                                vec![MonoArg::Type(elem_ty)],
                                                span,
                                            )
                                            .ok();
                                    }
                                    None
                                }
                                if let Some(resolved_b) =
                                    fill_collect_partial(self, coll_te, item_ty, span)
                                {
                                    inf_t.insert(bname.clone(), resolved_b);
                                }
                            }
                            self.sema.push_subst(impl_subst.clone());
                            for (p, &hp) in fdecl.params.iter().zip(ps.iter()) {
                                if let FnParam::Typed { ty: pte, .. } = p {
                                    self.sema.unify_type_expr(
                                        pte,
                                        hp,
                                        &fdecl.generics,
                                        &mut inf_t,
                                        &mut inf_c,
                                        fn_mod,
                                        Some(cand),
                                    );
                                }
                            }
                            if let (Some(ret_te), Some(hr)) = (&fdecl.ret, r.or(self.try_err_hint))
                            {
                                self.sema.unify_type_expr(
                                    ret_te,
                                    hr,
                                    &fdecl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    fn_mod,
                                    Some(cand),
                                );
                            }
                            self.sema.pop_subst();
                            let Ok((sub, _)) = self.finalize_generic_bindings(
                                &fdecl.name,
                                &fdecl.generics,
                                &inf_t,
                                &inf_c,
                                fn_mod,
                                span,
                            ) else {
                                continue;
                            };
                            for (k, v) in sub.types {
                                impl_subst.types.insert(k, v);
                            }
                            for (k, v) in sub.consts {
                                impl_subst.consts.insert(k, v);
                            }
                        }
                        let fid = self.instantiate_trait_method_direct(
                            impl_idx, impl_subst, &fdecl, &fattrs, fn_mod, fn_file, cand, mname,
                            span,
                        )?;
                        self.sema.ensure_rpit_fn_checked(fid)?;
                        let f = &self.sema.fn_sigs[fid.0 as usize];
                        if !ps.is_empty()
                            && f.params.len() == ps.len()
                            && f.params[0] != ps[0]
                            && self.sema.types.deref_inner(ps[0]) != Some(f.params[0])
                            && self.sema.types.deref_inner(f.params[0]) != Some(ps[0])
                        {
                            continue;
                        }
                        let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                            params: f.params.clone(),
                            ret: f.ret,
                            is_c_abi: f.is_c_abi,
                            is_variadic: false,
                        });
                        return Ok(HirExpr {
                            kind: HirExprKind::FnRef(fid),
                            ty: fp_ty,
                            span,
                        });
                    }
                }
            }
        }
        // Generic impl associated const without explicit parent type args
        // (e.g. `::enumflags2::BitFlags::CONST_TOKEN` where `expected` gives `ConstToken<T, N>`).
        if segs.len() >= 2
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some(gid) = self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
        {
            let last = segs.last().unwrap();
            let unwrapped_gid = self.unwrap_generic_type_alias(gid);
            let imps = self.sema.generic_impls.clone();
            for imp in &imps {
                let TypeExprKind::Path {
                    segs: tsegs,
                    args: targs,
                } = &imp.block.target.kind
                else {
                    continue;
                };
                let Some(igid) = self.sema.resolve_generic_type_path(tsegs, imp.mod_id) else {
                    continue;
                };
                if self.unwrap_generic_type_alias(igid) != unwrapped_gid {
                    continue;
                }
                let Some(cdecl) = imp.block.items.iter().find_map(|it| match &it.kind {
                    ItemKind::Const(c) if c.name == *last => Some(c),
                    _ => None,
                }) else {
                    continue;
                };
                let mut inf_types = BTreeMap::new();
                let mut inf_consts = BTreeMap::new();
                self.sema.unify_type_expr(
                    &cdecl.ty,
                    exp_ty,
                    &imp.block.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    imp.mod_id,
                    None,
                );
                if inf_types.is_empty() && inf_consts.is_empty() {
                    continue;
                }
                let sub = SubstEnv {
                    types: inf_types,
                    consts: inf_consts,
                    ..SubstEnv::default()
                };
                self.sema.push_subst(sub);
                let resolved = self
                    .sema
                    .instantiate_generic_type(gid, targs, imp.mod_id, None, span);
                self.sema.pop_subst();
                if let Ok(owner_ty) = resolved
                    && let Some((cv, cty)) = self.sema.resolve_generic_impl_const(owner_ty, last)
                {
                    return Ok(self.const_val_to_hir(&cv, cty, span));
                }
            }
        }
        Err(RustError::new(
            Phase::Sema,
            span,
            format!("unresolved identifier `{}`", segs.join("::")),
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_type_method_as_fn_ref(
        &mut self,
        concrete: TypeId,
        mname: &str,
        ty_args: &[GenericArg],
        expected: Option<TypeId>,
        prefer_trait: bool,
        bound_traits: &[TraitId],
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        let fn_hint = self
            .expected_closure_sig
            .as_ref()
            .map(|(ps, r)| (ps.clone(), *r))
            .or_else(|| {
                expected.and_then(|et| match self.sema.types.get(et) {
                    TypeKind::FnPtr(fp) => Some((fp.params.clone(), Some(fp.ret))),
                    _ => None,
                })
            });
        let try_trait = |this: &mut Self| -> Result<Option<HirExpr>, RustError> {
            let trait_arg_hint: Vec<TypeId> = fn_hint
                .as_ref()
                .map(|(ps, _)| ps.clone())
                .unwrap_or_default();
            // When `fn_hint` specifies concrete param/return types (e.g. `Ident::parse_any`
            // across multi-version `syn 1.0 / 2.0 / 3.0`), match against all trait impls on
            // `concrete` and prefer the impl whose resolved signature matches `fn_hint`.
            let mut found = None;
            if let Some(thints) = this.ty_trait_bound_hints.get(&concrete).cloned() {
                for (btid, bargs) in &thints {
                    if !bargs.is_empty()
                        && this.sema.traits[btid.0 as usize]
                            .decl
                            .items
                            .iter()
                            .any(|it| matches!(it, TraitItem::Fn(f) if f.name == mname))
                        && let Some(m) = this.sema.find_trait_impl_method_with_trait_args(
                            concrete,
                            mname,
                            Some(*btid),
                            bargs,
                        )
                    {
                        found = Some(m);
                        break;
                    }
                }
            }
            if found.is_none() && !bound_traits.is_empty() {
                for &btid in bound_traits {
                    if this.sema.traits[btid.0 as usize]
                        .decl
                        .items
                        .iter()
                        .any(|it| matches!(it, TraitItem::Fn(f) if f.name == mname))
                        && let Some(m) =
                            this.sema
                                .find_trait_impl_method(concrete, mname, Some(btid))
                    {
                        found = Some(m);
                        break;
                    }
                }
            }
            if found.is_none()
                && let Some((ref hint_ps, hint_r)) = fn_hint
                && !hint_ps.is_empty()
            {
                this.sema.sync_trait_impl_index();
                let mut cand_idxs = this
                    .sema
                    .trait_impl_concrete_methods
                    .get(&(concrete, String::from(mname)))
                    .cloned()
                    .unwrap_or_default();
                let (p0, p1, p2) = this
                    .sema
                    .trait_impl_method_index
                    .get(mname)
                    .cloned()
                    .unwrap_or_default();
                cand_idxs.extend(p0);
                cand_idxs.extend(p1);
                cand_idxs.extend(p2);
                let cur_crate = this.sema.modules[this.mod_id].crate_root;
                let mut scope_tids: Vec<TraitId> = Vec::new();
                let mut cm = Some(this.mod_id);
                while let Some(mid) = cm {
                    for &tid in this.sema.modules[mid].traits.values() {
                        if !scope_tids.contains(&tid) {
                            scope_tids.push(tid);
                        }
                    }
                    cm = this.sema.modules[mid].parent;
                }
                cand_idxs.sort_by_key(|&idx| {
                    let imp = &this.sema.trait_impls[idx];
                    if let Some(tid) = imp.trait_id {
                        if scope_tids.contains(&tid) {
                            0u8
                        } else if this.sema.modules[this.sema.traits[tid.0 as usize].mod_id]
                            .crate_root
                            == cur_crate
                        {
                            1u8
                        } else {
                            2u8
                        }
                    } else {
                        2u8
                    }
                });
                for idx in cand_idxs {
                    let (imp_gens, imp_target, imp_tid, imp_targs, imp_mod, resolved_t) = {
                        let imp = &this.sema.trait_impls[idx];
                        (
                            imp.block.generics.clone(),
                            imp.block.target.clone(),
                            imp.trait_id,
                            imp.block
                                .trait_path
                                .as_ref()
                                .map_or_else(Vec::new, |(_, a)| a.clone()),
                            imp.mod_id,
                            imp.resolved_target,
                        )
                    };
                    if let Some(rt) = resolved_t
                        && rt != concrete
                    {
                        continue;
                    }
                    let Some(subst) = this
                        .sema
                        .match_impl_target_with_trait_args(
                            &imp_gens,
                            &imp_target,
                            concrete,
                            imp_tid,
                            &imp_targs,
                            &[],
                            imp_mod,
                        )
                        .or_else(|| {
                            let hr = hint_r?;
                            if imp_targs.len() != 1 {
                                return None;
                            }
                            this.sema.match_impl_target_with_trait_args(
                                &imp_gens,
                                &imp_target,
                                concrete,
                                imp_tid,
                                &imp_targs,
                                &[hr],
                                imp_mod,
                            )
                        })
                    else {
                        continue;
                    };
                    if !this
                        .sema
                        .satisfies_subst_bounds(&subst, &imp_gens, imp_mod, 1)
                    {
                        continue;
                    }
                    let Some((fdecl, fattrs, fn_mod, fn_file)) = this
                        .sema
                        .lookup_trait_impl_or_default_method(&this.sema.trait_impls[idx], mname)
                    else {
                        continue;
                    };
                    if !fdecl.generics.is_empty() || fdecl.params.len() != hint_ps.len() {
                        continue;
                    }
                    let saved_s = core::mem::take(&mut this.sema.subst_stack);
                    this.sema.push_subst(subst.clone());
                    let mut sig_ok = true;
                    for (p, &hp) in fdecl.params.iter().zip(hint_ps.iter()) {
                        let resolved_p = match p {
                            FnParam::SelfParam { is_ref, is_mut, .. } => {
                                if *is_ref {
                                    Some(this.sema.types.intern_ref(*is_mut, concrete))
                                } else {
                                    Some(concrete)
                                }
                            }
                            FnParam::Typed { ty, .. } => {
                                this.sema.resolve_type(ty, fn_mod, Some(concrete)).ok()
                            }
                        };
                        if resolved_p != Some(hp) {
                            sig_ok = false;
                            break;
                        }
                    }
                    if sig_ok
                        && let Some(hr) = hint_r
                        && let Some(ref rt) = fdecl.ret
                        && this.sema.resolve_type(rt, fn_mod, Some(concrete)).ok() != Some(hr)
                    {
                        sig_ok = false;
                    }
                    this.sema.subst_stack = saved_s;
                    if sig_ok {
                        found = Some((idx, subst, fdecl, fattrs, fn_mod, fn_file));
                        break;
                    }
                }
            }
            if found.is_none() && !bound_traits.is_empty() {
                for &btid in bound_traits {
                    if this.sema.traits[btid.0 as usize]
                        .decl
                        .items
                        .iter()
                        .any(|it| matches!(it, TraitItem::Fn(f) if f.name == mname))
                        && let Some(m) =
                            this.sema
                                .find_trait_impl_method(concrete, mname, Some(btid))
                    {
                        found = Some(m);
                        break;
                    }
                }
            }
            if found.is_none() {
                let in_scope: Vec<TraitId> = this.sema.modules[this.mod_id]
                    .traits
                    .values()
                    .copied()
                    .collect();
                for tid in in_scope {
                    let cand = if !trait_arg_hint.is_empty() {
                        this.sema
                            .find_trait_impl_method_with_trait_args(
                                concrete,
                                mname,
                                Some(tid),
                                &trait_arg_hint,
                            )
                            .or_else(|| {
                                this.sema.find_trait_impl_method(concrete, mname, Some(tid))
                            })
                    } else {
                        this.sema.find_trait_impl_method(concrete, mname, Some(tid))
                    };
                    if let Some(m) = cand {
                        found = Some(m);
                        break;
                    }
                }
            }
            if found.is_none() {
                let my_crate = this.sema.modules[this.mod_id].crate_root;
                let same_crate_traits: Vec<TraitId> = (0..this.sema.traits.len())
                    .filter(|&ti| {
                        let tr = &this.sema.traits[ti];
                        this.sema.modules[tr.mod_id].crate_root == my_crate
                            && tr
                                .decl
                                .items
                                .iter()
                                .any(|it| matches!(it, TraitItem::Fn(f) if f.name == mname))
                    })
                    .map(|ti| TraitId(ti as u32))
                    .collect();
                for tid in same_crate_traits {
                    let cand = if !trait_arg_hint.is_empty() {
                        this.sema
                            .find_trait_impl_method_with_trait_args(
                                concrete,
                                mname,
                                Some(tid),
                                &trait_arg_hint,
                            )
                            .or_else(|| {
                                this.sema.find_trait_impl_method(concrete, mname, Some(tid))
                            })
                    } else {
                        this.sema.find_trait_impl_method(concrete, mname, Some(tid))
                    };
                    if let Some(m) = cand {
                        found = Some(m);
                        break;
                    }
                }
            }
            if found.is_none() {
                found = if !trait_arg_hint.is_empty() {
                    this.sema
                        .find_trait_impl_method_with_trait_args(
                            concrete,
                            mname,
                            None,
                            &trait_arg_hint,
                        )
                        .or_else(|| this.sema.find_trait_impl_method(concrete, mname, None))
                } else {
                    this.sema.find_trait_impl_method(concrete, mname, None)
                };
            }
            if let Some((impl_idx, mut impl_subst, fdecl, fattrs, fn_mod, fn_file)) = found {
                let mut ready = fdecl.generics.is_empty();
                if !ready {
                    let mut inf_t: BTreeMap<String, TypeId> = BTreeMap::new();
                    let mut inf_c: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
                    if !ty_args.is_empty() {
                        let _ = this.bind_explicit_generic_args(
                            &fdecl.generics,
                            ty_args,
                            &mut inf_t,
                            &mut inf_c,
                            fn_mod,
                            span,
                        );
                    }
                    if let Some((ref hint_ps, hint_r)) = fn_hint {
                        this.sema.push_subst(impl_subst.clone());
                        for (p, &hp) in fdecl.params.iter().zip(hint_ps.iter()) {
                            if let FnParam::Typed { ty: pte, .. } = p {
                                this.sema.unify_type_expr(
                                    pte,
                                    hp,
                                    &fdecl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    fn_mod,
                                    Some(concrete),
                                );
                            }
                        }
                        if let (Some(ret_te), Some(hr)) = (&fdecl.ret, hint_r) {
                            this.sema.unify_type_expr(
                                ret_te,
                                hr,
                                &fdecl.generics,
                                &mut inf_t,
                                &mut inf_c,
                                fn_mod,
                                Some(concrete),
                            );
                        }
                        this.sema.pop_subst();
                    }
                    if let Ok((sub, _)) = this.finalize_generic_bindings(
                        &fdecl.name,
                        &fdecl.generics,
                        &inf_t,
                        &inf_c,
                        fn_mod,
                        span,
                    ) {
                        for (k, v) in sub.types {
                            impl_subst.types.insert(k, v);
                        }
                        for (k, v) in sub.consts {
                            impl_subst.consts.insert(k, v);
                        }
                        ready = true;
                    }
                }
                if ready {
                    let fid = this.instantiate_trait_method_direct(
                        impl_idx, impl_subst, &fdecl, &fattrs, fn_mod, fn_file, concrete, mname,
                        span,
                    )?;
                    this.sema.ensure_rpit_fn_checked(fid)?;
                    let f = &this.sema.fn_sigs[fid.0 as usize];
                    let fp_ty = this.sema.types.intern_fn_ptr(FnPtrType {
                        params: f.params.clone(),
                        ret: f.ret,
                        is_c_abi: f.is_c_abi,
                        is_variadic: false,
                    });
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::FnRef(fid),
                        ty: fp_ty,
                        span,
                    }));
                }
            }
            Ok(None)
        };
        if prefer_trait && let Some(res) = try_trait(self)? {
            return Ok(Some(res));
        }
        if ty_args.is_empty() && self.sema.types.is_int(concrete) {
            let builtin_sig: Option<(Vec<TypeId>, TypeId)> = match mname {
                "wrapping_add" | "wrapping_sub" | "wrapping_mul" | "wrapping_div"
                | "wrapping_rem" | "saturating_add" | "saturating_sub" | "saturating_mul"
                | "saturating_div" | "min" | "max" => Some((vec![concrete, concrete], concrete)),
                "rotate_left" | "rotate_right" | "unbounded_shl" | "unbounded_shr" => {
                    Some((vec![concrete, TY_U32], concrete))
                }
                "wrapping_neg" | "abs" | "swap_bytes" => Some((vec![concrete], concrete)),
                "count_ones" | "leading_zeros" | "trailing_zeros" => Some((vec![concrete], TY_U32)),
                "overflowing_add"
                | "overflowing_sub"
                | "overflowing_mul"
                | "overflowing_div"
                | "overflowing_rem"
                | "overflowing_div_euclid"
                | "overflowing_rem_euclid" => Some((
                    vec![concrete, concrete],
                    self.sema.types.intern_tuple(vec![concrete, TY_BOOL]),
                )),
                "overflowing_shl" | "overflowing_shr" => Some((
                    vec![concrete, TY_U32],
                    self.sema.types.intern_tuple(vec![concrete, TY_BOOL]),
                )),
                "overflowing_neg" => Some((
                    vec![concrete],
                    self.sema.types.intern_tuple(vec![concrete, TY_BOOL]),
                )),
                "to_le_bytes" | "to_be_bytes" | "to_ne_bytes" => {
                    let nb = self.sema.types.size_of(concrete);
                    Some((vec![concrete], self.sema.types.intern_array(TY_U8, nb)))
                }
                "checked_add" | "checked_sub" | "checked_mul" | "checked_div" | "checked_rem" => {
                    self.sema
                        .core_option_gid()
                        .and_then(|og| {
                            self.sema
                                .instantiate_generic_type_mono(
                                    og,
                                    vec![MonoArg::Type(concrete)],
                                    span,
                                )
                                .ok()
                        })
                        .map(|ot| (vec![concrete, concrete], ot))
                }
                _ => None,
            };
            if let Some((ps, ret_ty)) = builtin_sig {
                let fid = FnId(self.sema.fn_sigs.len() as u32);
                let wname = format!("__prim_fn_{}_{mname}_{}", concrete.0, fid.0);
                self.sema.fn_sigs.push(crate::rust::sema::FnSig {
                    name: wname.clone(),
                    link_name: format!("__rs_{wname}"),
                    is_exported: false,
                    is_c_abi: false,
                    is_inline: true,
                    is_always_inline: false,
                    is_noinline: false,
                    is_cold: false,
                    self_param: None,
                    params: ps.clone(),
                    ret: ret_ty,
                    rpit_sig: None,
                    is_rpit: false,
                    needs_rpit_body: false,
                });
                let mut fn_params = Vec::with_capacity(ps.len());
                let mut call_args = Vec::new();
                for idx in 0..ps.len() {
                    let pn = format!("__a{idx}");
                    fn_params.push(FnParam::Typed {
                        pat: Pat {
                            kind: PatKind::Ident {
                                is_mut: false,
                                by_ref: false,
                                name: pn.clone(),
                                subpat: None,
                            },
                            span,
                        },
                        ty: TypeExpr {
                            kind: TypeExprKind::Infer,
                            span,
                        },
                        span,
                    });
                    if idx > 0 {
                        call_args.push(Expr {
                            kind: ExprKind::Path {
                                segs: vec![pn],
                                parent_ty_args: Vec::new(),
                                ty_args: Vec::new(),
                            },
                            span,
                        });
                    }
                }
                let body_expr = Expr {
                    kind: ExprKind::MethodCall {
                        receiver: Box::new(Expr {
                            kind: ExprKind::Path {
                                segs: vec![String::from("__a0")],
                                parent_ty_args: Vec::new(),
                                ty_args: Vec::new(),
                            },
                            span,
                        }),
                        method: String::from(mname),
                        ty_args: Vec::new(),
                        args: call_args,
                    },
                    span,
                };
                self.sema
                    .mono_worklist
                    .push_back(crate::rust::sema::PendingFn {
                        mod_id: self.mod_id,
                        file: self.file,
                        self_ty: None,
                        impl_trait_id: self.impl_trait_id,
                        fn_id: fid,
                        decl: FnDecl {
                            name: wname,
                            generics: Vec::new(),
                            where_assoc_bounds: Vec::new(),
                            where_trait_bounds: Vec::new(),
                            is_unsafe: false,
                            is_const: false,
                            abi: None,
                            params: fn_params,
                            is_variadic: false,
                            ret: None,
                            body: Some(alloc::rc::Rc::new(Block {
                                stmts: Vec::new(),
                                tail: Some(Box::new(body_expr)),
                                span,
                            })),
                            span,
                        },
                        subst: None,
                        enclosing_generics: Vec::new(),
                    });
                let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                    params: ps,
                    ret: ret_ty,
                    is_c_abi: false,
                    is_variadic: false,
                });
                return Ok(Some(HirExpr {
                    kind: HirExprKind::FnRef(fid),
                    ty: fp_ty,
                    span,
                }));
            }
        }
        if ty_args.is_empty()
            && let Some(fid) = self.sema.get_inherent_method(concrete, mname)
        {
            self.sema.ensure_rpit_fn_checked(fid)?;
            let f = &self.sema.fn_sigs[fid.0 as usize];
            let hint_ok = fn_hint.as_ref().is_none_or(|(ps, _)| {
                ps.is_empty()
                    || (ps.len() == f.params.len()
                        && if f.self_param.is_none() {
                            ps.iter().zip(f.params.iter()).all(|(&hp, &fp)| {
                                hp == fp
                                    || self.sema.types.deref_inner(hp) == Some(fp)
                                    || self.sema.types.deref_inner(fp) == Some(hp)
                            })
                        } else {
                            ps[0] == f.params[0]
                                || self.sema.types.deref_inner(ps[0]) == Some(concrete)
                        })
            });
            if hint_ok {
                let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                    params: f.params.clone(),
                    ret: f.ret,
                    is_c_abi: f.is_c_abi,
                    is_variadic: false,
                });
                return Ok(Some(HirExpr {
                    kind: HirExprKind::FnRef(fid),
                    ty: fp_ty,
                    span,
                }));
            }
        }
        if let Some((impl_idx, impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
            self.sema.find_generic_impl_method(concrete, mname)
        {
            let impl_generics = self.sema.generic_impls[impl_idx].block.generics.clone();
            let mut full_subst = impl_subst.clone();
            let mut mono_args = Vec::with_capacity(impl_generics.len() + fdecl.generics.len());
            for gp in &impl_generics {
                match gp {
                    GenericParam::Type { name, .. } => {
                        if let Some(&tid) = impl_subst.types.get(name) {
                            mono_args.push(MonoArg::Type(tid));
                        }
                    }
                    GenericParam::Const { name, .. } => {
                        if let Some(&(val, _)) = impl_subst.consts.get(name) {
                            mono_args.push(MonoArg::Const(val));
                        }
                    }
                }
            }
            let self_compat = fn_hint.as_ref().is_none_or(|(ps, _)| {
                if ps.is_empty() {
                    return true;
                }
                if ps.len() != fdecl.params.len() {
                    return false;
                }
                match fdecl.params.first() {
                    Some(FnParam::SelfParam { is_ref: true, .. }) => {
                        self.sema.types.deref_inner(ps[0]) == Some(concrete)
                    }
                    Some(FnParam::SelfParam { is_ref: false, .. }) => ps[0] == concrete,
                    Some(FnParam::Typed { .. }) => {
                        self.sema.push_subst(impl_subst.clone());
                        let ok = fdecl.params.iter().zip(ps.iter()).all(|(p, &hp)| {
                            let FnParam::Typed { ty, .. } = p else {
                                return true;
                            };
                            if !fdecl.generics.is_empty() {
                                return true;
                            }
                            self.sema
                                .resolve_type(ty, imp_mod, Some(concrete))
                                .ok()
                                .is_none_or(|fp| {
                                    hp == fp
                                        || self.sema.types.deref_inner(hp) == Some(fp)
                                        || self.sema.types.deref_inner(fp) == Some(hp)
                                })
                        });
                        self.sema.pop_subst();
                        ok
                    }
                    _ => true,
                }
            });
            let mut fn_ready = self_compat;
            if fn_ready && !fdecl.generics.is_empty() {
                let mut inf_types = BTreeMap::new();
                let mut inf_consts = BTreeMap::new();
                if !ty_args.is_empty() {
                    self.bind_explicit_generic_args(
                        &fdecl.generics,
                        ty_args,
                        &mut inf_types,
                        &mut inf_consts,
                        imp_mod,
                        span,
                    )?;
                } else if let Some((ps, r)) = &fn_hint {
                    let typed_params: Vec<&TypeExpr> = fdecl
                        .params
                        .iter()
                        .filter_map(|p| match p {
                            FnParam::Typed { ty, .. } => Some(ty),
                            _ => None,
                        })
                        .collect();
                    let skip_self = usize::from(matches!(
                        fdecl.params.first(),
                        Some(FnParam::SelfParam { .. })
                    ));
                    self.sema.push_subst(impl_subst.clone());
                    for (pte, &pt) in typed_params.iter().zip(ps.iter().skip(skip_self)) {
                        self.sema.unify_type_expr(
                            pte,
                            pt,
                            &fdecl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            imp_mod,
                            Some(concrete),
                        );
                    }
                    if let (Some(ret_te), Some(rt)) = (&fdecl.ret, *r) {
                        let (unify_mod, exp_rt) =
                            self.expand_type_alias_for_unify(imp_mod, ret_te.clone());
                        self.sema.unify_type_expr(
                            &exp_rt,
                            rt,
                            &fdecl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            unify_mod,
                            Some(concrete),
                        );
                    } else if r.is_none()
                        && let Some(ok_ty) = self.provisional_result_ok
                        && let Some(ret_te) = &fdecl.ret
                    {
                        let (unify_mod, exp_rt) =
                            self.expand_type_alias_for_unify(imp_mod, ret_te.clone());
                        if let TypeExprKind::Path { segs, args: rargs } = &exp_rt.kind
                            && rargs.len() == 2
                            && let GenericArg::Type(ok_te) = &rargs[0]
                            && self
                                .sema
                                .resolve_generic_type_path(segs, unify_mod)
                                .map(|g| self.unwrap_generic_type_alias(g))
                                == self.sema.core_result_gid()
                        {
                            self.sema.unify_type_expr(
                                ok_te,
                                ok_ty,
                                &fdecl.generics,
                                &mut inf_types,
                                &mut inf_consts,
                                unify_mod,
                                Some(concrete),
                            );
                        }
                    }
                    // Infer dependent generic type parameters from associated-type bounds
                    // (e.g. `CommandSet::new<I, T, S>(input: I) where I: IntoIterator<Item = T>, T: IntoIterator<Item = S>`).
                    for _ in 0..4 {
                        let before = inf_types.len() + inf_consts.len();
                        for gp in &fdecl.generics {
                            if let GenericParam::Type {
                                name: gname,
                                assoc_bounds,
                                ..
                            } = gp
                                && let Some(&lhs_ty) = inf_types.get(gname)
                            {
                                for (tpath, aname, rhs_te) in assoc_bounds {
                                    let btid = self.sema.resolve_trait_path(tpath, imp_mod);
                                    if let Some(actual) =
                                        self.sema.resolve_assoc_type(lhs_ty, btid, aname)
                                    {
                                        self.sema.unify_type_expr(
                                            rhs_te,
                                            actual,
                                            &fdecl.generics,
                                            &mut inf_types,
                                            &mut inf_consts,
                                            imp_mod,
                                            Some(concrete),
                                        );
                                    }
                                }
                            }
                        }
                        for (lhs_te, tpath, aname, rhs_te) in &fdecl.where_assoc_bounds {
                            let mut partial = impl_subst.clone();
                            for (k, &v) in &inf_types {
                                partial.types.insert(k.clone(), v);
                            }
                            for (k, &v) in &inf_consts {
                                partial.consts.insert(k.clone(), v);
                            }
                            self.sema.push_subst(partial);
                            let lhs_opt =
                                self.sema.resolve_type(lhs_te, imp_mod, Some(concrete)).ok();
                            self.sema.pop_subst();
                            if let Some(lhs_ty) = lhs_opt {
                                let btid = self.sema.resolve_trait_path(tpath, imp_mod);
                                if let Some(actual) =
                                    self.sema.resolve_assoc_type(lhs_ty, btid, aname)
                                {
                                    self.sema.unify_type_expr(
                                        rhs_te,
                                        actual,
                                        &fdecl.generics,
                                        &mut inf_types,
                                        &mut inf_consts,
                                        imp_mod,
                                        Some(concrete),
                                    );
                                }
                            }
                        }
                        if inf_types.len() + inf_consts.len() == before {
                            break;
                        }
                    }
                    self.sema.pop_subst();
                }
                if let Some(from_tid) = self.sema.core_trait_id("convert", "From") {
                    for gp in &fdecl.generics {
                        if let GenericParam::Type {
                            name,
                            trait_bound_args,
                            ..
                        } = gp
                            && !inf_types.contains_key(name)
                        {
                            let src_te_opt = trait_bound_args
                                .iter()
                                .find_map(|(bp, ba)| {
                                    (bp.last().map(String::as_str) == Some("From"))
                                        .then(|| match ba.first() {
                                            Some(GenericArg::Type(t)) => Some(t.clone()),
                                            _ => None,
                                        })
                                        .flatten()
                                })
                                .or_else(|| {
                                    fdecl.where_trait_bounds.iter().find_map(|(lhs, bp, ba)| {
                                        (bp.last().map(String::as_str) == Some("From")
                                            && matches!(
                                                &lhs.kind,
                                                TypeExprKind::Path { segs, args }
                                                    if segs.len() == 1
                                                        && args.is_empty()
                                                        && &segs[0] == name
                                            ))
                                        .then(|| match ba.first() {
                                            Some(GenericArg::Type(t)) => Some(t.clone()),
                                            _ => None,
                                        })
                                        .flatten()
                                    })
                                });
                            if let Some(src_te) = src_te_opt {
                                self.sema.push_subst(impl_subst.clone());
                                let src_opt = self
                                    .sema
                                    .resolve_type(&src_te, imp_mod, Some(concrete))
                                    .ok();
                                self.sema.pop_subst();
                                if let Some(src_ty) = src_opt {
                                    self.sema.sync_trait_impl_index();
                                    let idxs = self
                                        .sema
                                        .trait_impls_by_trait
                                        .get(&from_tid)
                                        .cloned()
                                        .unwrap_or_default();
                                    let mut uniq: Option<TypeId> = None;
                                    let mut multi = false;
                                    for ti_idx in idxs {
                                        let (rt, timod, blk) = {
                                            let ti = &self.sema.trait_impls[ti_idx];
                                            (
                                                ti.resolved_target,
                                                ti.mod_id,
                                                alloc::rc::Rc::clone(&ti.block),
                                            )
                                        };
                                        let Some(target_ty) = rt else {
                                            continue;
                                        };
                                        if target_ty == src_ty {
                                            continue;
                                        }
                                        if let Some((_, ref targs)) = blk.trait_path
                                            && let Some(GenericArg::Type(ite)) = targs.first()
                                            && self
                                                .sema
                                                .resolve_type(ite, timod, Some(target_ty))
                                                .ok()
                                                == Some(src_ty)
                                        {
                                            if uniq.is_some_and(|p| p != target_ty) {
                                                multi = true;
                                                break;
                                            }
                                            uniq = Some(target_ty);
                                        }
                                    }
                                    if !multi && let Some(t) = uniq {
                                        inf_types.insert(name.clone(), t);
                                    }
                                }
                            }
                        }
                    }
                }
                fn_ready = fdecl.generics.iter().all(|gp| match gp {
                    GenericParam::Type { name, default, .. } => {
                        inf_types.contains_key(name) || default.is_some()
                    }
                    GenericParam::Const { name, default, .. } => {
                        inf_consts.contains_key(name) || default.is_some()
                    }
                });
                if fn_ready {
                    let (fn_subst, fn_mono_args) = self.finalize_generic_bindings(
                        &fdecl.name,
                        &fdecl.generics,
                        &inf_types,
                        &inf_consts,
                        imp_mod,
                        span,
                    )?;
                    for (k, v) in fn_subst.types {
                        full_subst.types.insert(k, v);
                    }
                    for (k, v) in fn_subst.consts {
                        full_subst.consts.insert(k, v);
                    }
                    mono_args.extend(fn_mono_args);
                }
            }
            if fn_ready {
                let fid = self.sema.instantiate_mono_fn(
                    MonoFnKey::ImplMethod {
                        impl_idx,
                        method_name: mname.to_string(),
                    },
                    mono_args,
                    imp_mod,
                    imp_file,
                    Some(concrete),
                    &fdecl,
                    &fattrs,
                    full_subst,
                    span,
                )?;
                self.sema.ensure_rpit_fn_checked(fid)?;
                let f = &self.sema.fn_sigs[fid.0 as usize];
                let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                    params: f.params.clone(),
                    ret: f.ret,
                    is_c_abi: f.is_c_abi,
                    is_variadic: false,
                });
                return Ok(Some(HirExpr {
                    kind: HirExprKind::FnRef(fid),
                    ty: fp_ty,
                    span,
                }));
            }
        }
        if !prefer_trait {
            return try_trait(self);
        }
        Ok(None)
    }

    fn infer_generic_tuple_ctor_ty(
        &mut self,
        gid: GenericTypeId,
        variant_idx: Option<usize>,
        explicit_args: &[GenericArg],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<Option<TypeId>, RustError> {
        let fn_hint: Option<(Vec<TypeId>, Option<TypeId>)> = expected
            .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                TypeKind::FnPtr(fp) => Some((fp.params.clone(), Some(fp.ret))),
                _ => None,
            })
            .or_else(|| self.expected_closure_sig.clone());
        let Some((exp_params, exp_ret)) = fn_hint else {
            return Ok(None);
        };
        let tpl = self.sema.generic_types[gid.0 as usize].clone();
        let field_tes: Vec<TypeExpr> = match (variant_idx, &tpl.kind) {
            (Some(v_idx), GenericTypeKind::Enum(ed)) => match &ed.variants[v_idx].kind {
                StructKind::Tuple(tfs) => tfs.iter().map(|f| f.ty.clone()).collect(),
                _ => return Ok(None),
            },
            (None, GenericTypeKind::Struct(sd)) => match &sd.kind {
                StructKind::Tuple(tfs) => tfs.iter().map(|f| f.ty.clone()).collect(),
                _ => return Ok(None),
            },
            _ => return Ok(None),
        };
        if field_tes.is_empty() {
            return Ok(None);
        }
        let mut inf_types = BTreeMap::new();
        let mut inf_consts = BTreeMap::new();
        if !explicit_args.is_empty() {
            self.bind_explicit_generic_args(
                &tpl.generics,
                explicit_args,
                &mut inf_types,
                &mut inf_consts,
                tpl.mod_id,
                span,
            )?;
        }
        if let Some(ret_ty) = exp_ret {
            self.seed_from_expected_generic(
                gid,
                &tpl.generics,
                Some(ret_ty),
                &mut inf_types,
                &mut inf_consts,
                tpl.mod_id,
            );
        }
        for (fte, &pt) in field_tes.iter().zip(exp_params.iter()) {
            self.sema.unify_type_expr(
                fte,
                pt,
                &tpl.generics,
                &mut inf_types,
                &mut inf_consts,
                tpl.mod_id,
                None,
            );
        }
        if self.sema.core_result_gid() == Some(self.unwrap_generic_type_alias(gid))
            && tpl.generics.len() == 2
        {
            if let GenericParam::Type { name: t_name, .. } = &tpl.generics[0]
                && !inf_types.contains_key(t_name)
                && let Some(ok_ty) = self.provisional_result_ok.or(self.try_ok_hint)
            {
                inf_types.insert(t_name.clone(), ok_ty);
            }
            if let GenericParam::Type { name: e_name, .. } = &tpl.generics[1]
                && !inf_types.contains_key(e_name)
                && let Some(err_ty) = self.provisional_result_err.or(self.try_err_hint)
            {
                inf_types.insert(e_name.clone(), err_ty);
            }
        }
        let Ok((_, mono_args)) = self.finalize_generic_bindings(
            &tpl.name,
            &tpl.generics,
            &inf_types,
            &inf_consts,
            tpl.mod_id,
            span,
        ) else {
            return Ok(None);
        };
        let ty = self
            .sema
            .instantiate_generic_type_mono(gid, mono_args, span)?;
        Ok(Some(ty))
    }

    fn synthesize_tuple_ctor_fn(
        &mut self,
        ty: TypeId,
        variant_idx: Option<usize>,
        span: Span,
    ) -> Option<HirExpr> {
        let (fid, fp_ty) =
            self.sema
                .synthesize_tuple_ctor_fn_id(ty, variant_idx, self.file, span)?;
        Some(HirExpr {
            kind: HirExprKind::FnRef(fid),
            ty: fp_ty,
            span,
        })
    }
}

impl crate::rust::sema::Sema {
    pub(crate) fn synthesize_tuple_ctor_fn_id(
        &mut self,
        ty: TypeId,
        variant_idx: Option<usize>,
        file: FileId,
        span: Span,
    ) -> Option<(FnId, TypeId)> {
        let (ctor_name, param_tys, body_expr) = match (variant_idx, self.types.get(ty).clone()) {
            (Some(v_idx), TypeKind::Enum(e)) => {
                let v = &e.variants[v_idx];
                if !v.is_tuple || v.fields.is_empty() {
                    return None;
                }
                let ptys: Vec<TypeId> = v.fields.iter().map(|f| f.ty).collect();
                let fields = (0..ptys.len())
                    .map(|i| {
                        (
                            i,
                            HirExpr {
                                kind: HirExprKind::Local(LocalId(i as u32)),
                                ty: ptys[i],
                                span,
                            },
                        )
                    })
                    .collect();
                (
                    format!("{}::{}", e.name, v.name),
                    ptys,
                    HirExpr {
                        kind: HirExprKind::EnumInit {
                            variant_idx: v_idx,
                            discriminant: v.discriminant,
                            fields,
                        },
                        ty,
                        span,
                    },
                )
            }
            (None, TypeKind::Struct(s)) => {
                if !s.is_tuple || s.fields.is_empty() {
                    return None;
                }
                let ptys: Vec<TypeId> = s.fields.iter().map(|f| f.ty).collect();
                let fields = (0..ptys.len())
                    .map(|i| {
                        (
                            i,
                            HirExpr {
                                kind: HirExprKind::Local(LocalId(i as u32)),
                                ty: ptys[i],
                                span,
                            },
                        )
                    })
                    .collect();
                (
                    s.name.clone(),
                    ptys,
                    HirExpr {
                        kind: HirExprKind::StructInit { fields },
                        ty,
                        span,
                    },
                )
            }
            _ => return None,
        };
        let fid = if let Some(&cached) = self.ctor_fn_cache.get(&(ty, variant_idx)) {
            cached
        } else {
            let fid = FnId(self.fn_sigs.len() as u32);
            let link_name = format!("__rs_ctor_fn_{}", fid.0);
            let mut locals = Vec::with_capacity(param_tys.len());
            let mut params = Vec::with_capacity(param_tys.len());
            for (i, &pt) in param_tys.iter().enumerate() {
                let lid = LocalId(i as u32);
                locals.push(HirLocal {
                    id: lid,
                    name: format!("__{i}"),
                    ty: pt,
                    is_mut: false,
                    is_param: true,
                    span,
                });
                params.push((lid, pt));
            }
            self.fn_sigs.push(crate::rust::sema::FnSig {
                name: ctor_name.clone(),
                link_name: link_name.clone(),
                is_exported: false,
                is_c_abi: false,
                is_inline: true,
                is_always_inline: false,
                is_noinline: false,
                is_cold: false,
                self_param: None,
                params: param_tys.clone(),
                ret: ty,
                rpit_sig: None,
                is_rpit: false,
                needs_rpit_body: false,
            });
            self.completed_hir_fns.push(HirFn {
                id: fid,
                name: ctor_name,
                link_name,
                is_exported: false,
                is_c_abi: false,
                is_inline: true,
                is_always_inline: false,
                is_noinline: false,
                is_cold: false,
                params,
                ret: ty,
                locals,
                body: HirBlock {
                    stmts: Vec::new(),
                    tail: Some(Box::new(body_expr)),
                    ty,
                    span,
                },
                async_meta: None,
                file,
                span,
            });
            self.ctor_fn_cache.insert((ty, variant_idx), fid);
            fid
        };
        let fp_ty = self.types.intern_fn_ptr(FnPtrType {
            params: param_tys,
            ret: ty,
            is_c_abi: false,
            is_variadic: false,
        });
        Some((fid, fp_ty))
    }
}

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn check_qualified_path_expr(
        &mut self,
        qself: &TypeExpr,
        trait_path: Option<&[String]>,
        trait_args: &[GenericArg],
        item: &str,
        _ty_args: &[GenericArg],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let fn_hint = self
            .expected_closure_sig
            .as_ref()
            .map(|(ps, r)| (ps.clone(), *r))
            .or_else(|| {
                expected.and_then(|et| match self.sema.types.get(et) {
                    TypeKind::FnPtr(fp) => Some((fp.params.clone(), Some(fp.ret))),
                    _ => None,
                })
            });
        let concrete = if super::type_expr_has_infer(qself)
            && let Some((ref exp_ps, _)) = fn_hint
            && let Some(&p0) = exp_ps.first()
        {
            let p0_base = self.sema.types.deref_inner(p0).unwrap_or(p0);
            self.resolve_partial_type_expr(qself, p0_base)
                .or_else(|_| self.resolve_partial_type_expr(qself, p0))?
        } else {
            self.sema.resolve_type(qself, self.mod_id, self.self_ty)?
        };
        let req_trait = trait_path.and_then(|tp| self.sema.resolve_trait_path(tp, self.mod_id));
        let mut resolved_targs = Vec::new();
        for ga in trait_args {
            if let GenericArg::Type(te) = ga
                && let Ok(t) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
            {
                resolved_targs.push(t);
            }
        }
        if let Some((cv, cty)) = self.sema.resolve_trait_assoc_const_with_args(
            concrete,
            req_trait,
            &resolved_targs,
            item,
            None,
        ) {
            return Ok(self.const_val_to_hir(&cv, cty, span));
        }
        if req_trait.is_none()
            && let TypeKind::Enum(e) = self.sema.types.get(concrete).clone()
            && let Some(v_idx) = e.variants.iter().position(|v| v.name == item)
        {
            let v = &e.variants[v_idx];
            if v.fields.is_empty() {
                return Ok(HirExpr {
                    kind: HirExprKind::EnumInit {
                        variant_idx: v_idx,
                        discriminant: v.discriminant,
                        fields: Vec::new(),
                    },
                    ty: concrete,
                    span,
                });
            }
        }
        if req_trait.is_none()
            && let TypeKind::Slice(elem) = self.sema.types.get(concrete).clone()
            && let Some(cm) = self.sema.core_mod_id
            && let Some(&smod) = self.sema.modules[cm].submodules.get("slice")
            && let Some(&gfid) = self.sema.modules[smod].generic_fns.get(item)
        {
            let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
            if tpl.decl.generics.len() == 1
                && let GenericParam::Type { name: gname, .. } = &tpl.decl.generics[0]
            {
                let mut subst = SubstEnv::default();
                subst.types.insert(gname.clone(), elem);
                let fid = self.sema.instantiate_mono_fn(
                    MonoFnKey::Free(gfid),
                    vec![MonoArg::Type(elem)],
                    tpl.mod_id,
                    tpl.file,
                    None,
                    &tpl.decl,
                    &tpl.attrs,
                    subst,
                    span,
                )?;
                let f = &self.sema.fn_sigs[fid.0 as usize];
                let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                    params: f.params.clone(),
                    ret: f.ret,
                    is_c_abi: f.is_c_abi,
                    is_variadic: false,
                });
                return Ok(HirExpr {
                    kind: HirExprKind::FnRef(fid),
                    ty: fp_ty,
                    span,
                });
            }
        }
        let prefer_trait_over_inherent = matches!(qself.kind, TypeExprKind::Qualified { .. });
        let bound_hint_match =
            self.ty_trait_bound_hints
                .get(&concrete)
                .cloned()
                .and_then(|thints| {
                    thints.into_iter().find_map(|(btid, bargs)| {
                        if !bargs.is_empty()
                            && req_trait.is_none_or(|rt| rt == btid)
                            && self.sema.traits[btid.0 as usize]
                                .decl
                                .items
                                .iter()
                                .any(|it| matches!(it, TraitItem::Fn(f) if f.name == item))
                        {
                            self.sema.find_trait_impl_method_with_trait_args(
                                concrete,
                                item,
                                Some(btid),
                                &bargs,
                            )
                        } else {
                            None
                        }
                    })
                });
        let trait_method_match = if prefer_trait_over_inherent {
            bound_hint_match.or_else(|| {
                if let Some(rt) = req_trait {
                    if !resolved_targs.is_empty() {
                        self.sema
                            .find_trait_impl_method_with_trait_args(
                                concrete,
                                item,
                                Some(rt),
                                &resolved_targs,
                            )
                            .or_else(|| self.sema.find_trait_impl_method(concrete, item, Some(rt)))
                    } else {
                        self.sema.find_trait_impl_method(concrete, item, Some(rt))
                    }
                } else {
                    let in_scope: Vec<TraitId> = self.sema.modules[self.mod_id]
                        .traits
                        .values()
                        .copied()
                        .collect();
                    let my_crate = self.sema.modules[self.mod_id].crate_root;
                    in_scope
                        .into_iter()
                        .find_map(|tid| {
                            self.sema
                                .find_trait_impl_method(concrete, item, Some(tid))
                                .filter(|(_, _, fdecl, _, _, _)| fdecl.generics.is_empty())
                        })
                        .or_else(|| {
                            let same_crate: Vec<TraitId> = (0..self.sema.traits.len())
                                .filter(|&ti| {
                                    let tr = &self.sema.traits[ti];
                                    self.sema.modules[tr.mod_id].crate_root == my_crate
                                        && tr.decl.items.iter().any(
                                            |it| matches!(it, TraitItem::Fn(f) if f.name == item),
                                        )
                                })
                                .map(|ti| TraitId(ti as u32))
                                .collect();
                            same_crate.into_iter().find_map(|tid| {
                                self.sema
                                    .find_trait_impl_method(concrete, item, Some(tid))
                                    .filter(|(_, _, fdecl, _, _, _)| fdecl.generics.is_empty())
                            })
                        })
                        .or_else(|| self.sema.find_trait_impl_method(concrete, item, None))
                }
            })
        } else {
            None
        };
        if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = trait_method_match
            && fdecl.generics.is_empty()
        {
            let fid = self.instantiate_trait_method_direct(
                impl_idx, impl_subst, &fdecl, &fattrs, fn_mod, fn_file, concrete, item, span,
            )?;
            self.sema.ensure_rpit_fn_checked(fid)?;
            let f = &self.sema.fn_sigs[fid.0 as usize];
            let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                params: f.params.clone(),
                ret: f.ret,
                is_c_abi: f.is_c_abi,
                is_variadic: false,
            });
            return Ok(HirExpr {
                kind: HirExprKind::FnRef(fid),
                ty: fp_ty,
                span,
            });
        }
        if req_trait.is_none()
            && let Some(fid) = self.sema.get_inherent_method(concrete, item)
        {
            self.sema.ensure_rpit_fn_checked(fid)?;
            let f = &self.sema.fn_sigs[fid.0 as usize];
            let hint_ok = fn_hint.as_ref().is_none_or(|(ps, _)| {
                ps.is_empty()
                    || (ps.len() == f.params.len()
                        && if f.self_param.is_none() {
                            ps.iter().zip(f.params.iter()).all(|(&hp, &fp)| {
                                hp == fp
                                    || self.sema.types.deref_inner(hp) == Some(fp)
                                    || self.sema.types.deref_inner(fp) == Some(hp)
                            })
                        } else {
                            ps[0] == f.params[0]
                                || self.sema.types.deref_inner(ps[0]) == Some(concrete)
                        })
            });
            if hint_ok {
                let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                    params: f.params.clone(),
                    ret: f.ret,
                    is_c_abi: f.is_c_abi,
                    is_variadic: false,
                });
                return Ok(HirExpr {
                    kind: HirExprKind::FnRef(fid),
                    ty: fp_ty,
                    span,
                });
            }
        }
        if req_trait.is_none()
            && let Some((imp_idx, imp_subst, fdecl, fattrs, fn_mod, fn_file)) =
                self.sema.find_generic_impl_method(concrete, item)
            && fdecl.generics.is_empty()
        {
            let impl_generics = self.sema.generic_impls[imp_idx].block.generics.clone();
            let mut mono_args = Vec::with_capacity(impl_generics.len());
            for gp in &impl_generics {
                match gp {
                    GenericParam::Type { name, .. } => {
                        if let Some(&tid) = imp_subst.types.get(name) {
                            mono_args.push(MonoArg::Type(tid));
                        }
                    }
                    GenericParam::Const { name, .. } => {
                        if let Some(&(val, _)) = imp_subst.consts.get(name) {
                            mono_args.push(MonoArg::Const(val));
                        }
                    }
                }
            }
            if mono_args.len() == impl_generics.len()
                && let Ok(fid) = self.sema.instantiate_mono_fn(
                    MonoFnKey::ImplMethod {
                        impl_idx: imp_idx,
                        method_name: String::from(item),
                    },
                    mono_args,
                    fn_mod,
                    fn_file,
                    Some(concrete),
                    &fdecl,
                    &fattrs,
                    imp_subst,
                    span,
                )
            {
                self.sema.ensure_rpit_fn_checked(fid)?;
                let f = &self.sema.fn_sigs[fid.0 as usize];
                let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                    params: f.params.clone(),
                    ret: f.ret,
                    is_c_abi: f.is_c_abi,
                    is_variadic: false,
                });
                return Ok(HirExpr {
                    kind: HirExprKind::FnRef(fid),
                    ty: fp_ty,
                    span,
                });
            }
        }
        if let Some((impl_idx, mut impl_subst, fdecl, fattrs, fn_mod, fn_file)) = self
            .ty_trait_bound_hints
            .get(&concrete)
            .cloned()
            .and_then(|thints| {
                thints.into_iter().find_map(|(btid, bargs)| {
                    if !bargs.is_empty()
                        && req_trait.is_none_or(|rt| rt == btid)
                        && self.sema.traits[btid.0 as usize]
                            .decl
                            .items
                            .iter()
                            .any(|it| matches!(it, TraitItem::Fn(f) if f.name == item))
                    {
                        self.sema.find_trait_impl_method_with_trait_args(
                            concrete,
                            item,
                            Some(btid),
                            &bargs,
                        )
                    } else {
                        None
                    }
                })
            })
            .or_else(|| {
                if !resolved_targs.is_empty() {
                    self.sema.find_trait_impl_method_with_trait_args(
                        concrete,
                        item,
                        req_trait,
                        &resolved_targs,
                    )
                } else {
                    None
                }
            })
            .or_else(|| self.sema.find_trait_impl_method(concrete, item, req_trait))
        {
            if let Some((ref exp_ps, exp_ret)) = fn_hint {
                let impl_gens = self.sema.trait_impls[impl_idx].block.generics.clone();
                let has_unbound_impl_gp = impl_gens.iter().any(|gp| match gp {
                    GenericParam::Type { name, .. } => !impl_subst.types.contains_key(name),
                    GenericParam::Const { name, .. } => !impl_subst.consts.contains_key(name),
                });
                if has_unbound_impl_gp {
                    let mut inf_t = impl_subst.types.clone();
                    let mut inf_c = impl_subst.consts.clone();
                    for (fp, &ep) in fdecl.params.iter().zip(exp_ps.iter()) {
                        if let FnParam::Typed { ty: pte, .. } = fp {
                            self.sema.unify_type_expr(
                                pte,
                                ep,
                                &impl_gens,
                                &mut inf_t,
                                &mut inf_c,
                                fn_mod,
                                Some(concrete),
                            );
                        }
                    }
                    if let (Some(ret_te), Some(er)) = (&fdecl.ret, exp_ret) {
                        self.sema.unify_type_expr(
                            ret_te,
                            er,
                            &impl_gens,
                            &mut inf_t,
                            &mut inf_c,
                            fn_mod,
                            Some(concrete),
                        );
                    }
                    impl_subst.types = inf_t;
                    impl_subst.consts = inf_c;
                }
            }
            if fdecl.generics.is_empty() {
                let fid = self.instantiate_trait_method_direct(
                    impl_idx, impl_subst, &fdecl, &fattrs, fn_mod, fn_file, concrete, item, span,
                )?;
                self.sema.ensure_rpit_fn_checked(fid)?;
                let f = &self.sema.fn_sigs[fid.0 as usize];
                let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                    params: f.params.clone(),
                    ret: f.ret,
                    is_c_abi: f.is_c_abi,
                    is_variadic: false,
                });
                return Ok(HirExpr {
                    kind: HirExprKind::FnRef(fid),
                    ty: fp_ty,
                    span,
                });
            }
            if let Some((ref exp_ps, exp_ret)) = fn_hint {
                let mut inf_t: BTreeMap<String, TypeId> = BTreeMap::new();
                let mut inf_c: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
                self.sema.push_subst(impl_subst.clone());
                for (fp, &ep) in fdecl.params.iter().zip(exp_ps.iter()) {
                    if let FnParam::Typed { ty: pte, .. } = fp {
                        self.sema.unify_type_expr(
                            pte,
                            ep,
                            &fdecl.generics,
                            &mut inf_t,
                            &mut inf_c,
                            fn_mod,
                            Some(concrete),
                        );
                    }
                }
                if let (Some(ret_te), Some(er)) = (&fdecl.ret, exp_ret) {
                    self.sema.unify_type_expr(
                        ret_te,
                        er,
                        &fdecl.generics,
                        &mut inf_t,
                        &mut inf_c,
                        fn_mod,
                        Some(concrete),
                    );
                }
                self.sema.pop_subst();
                let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
                let mut merged = impl_subst.clone();
                let mut mono_args = Vec::with_capacity(impl_generics.len() + fdecl.generics.len());
                let mut all_bound = true;
                for gp in &impl_generics {
                    match gp {
                        GenericParam::Type { name, .. } => {
                            if let Some(&t) = impl_subst.types.get(name) {
                                mono_args.push(MonoArg::Type(t));
                            } else {
                                all_bound = false;
                            }
                        }
                        GenericParam::Const { name, .. } => {
                            if let Some(&(v, _)) = impl_subst.consts.get(name) {
                                mono_args.push(MonoArg::Const(v));
                            } else {
                                all_bound = false;
                            }
                        }
                    }
                }
                for gp in &fdecl.generics {
                    match gp {
                        GenericParam::Type { name, .. } => {
                            if let Some(&t) = inf_t.get(name) {
                                merged.types.insert(name.clone(), t);
                                mono_args.push(MonoArg::Type(t));
                            } else {
                                all_bound = false;
                            }
                        }
                        GenericParam::Const { name, .. } => {
                            if let Some(&(v, cty)) = inf_c.get(name) {
                                merged.consts.insert(name.clone(), (v, cty));
                                mono_args.push(MonoArg::Const(v));
                            } else {
                                all_bound = false;
                            }
                        }
                    }
                }
                if all_bound
                    && let Ok(fid) = self.sema.instantiate_mono_fn(
                        MonoFnKey::TraitMethod {
                            impl_idx,
                            method_name: String::from(item),
                        },
                        mono_args,
                        fn_mod,
                        fn_file,
                        Some(concrete),
                        &fdecl,
                        &fattrs,
                        merged,
                        span,
                    )
                {
                    self.sema.ensure_rpit_fn_checked(fid)?;
                    let f = &self.sema.fn_sigs[fid.0 as usize];
                    let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
                        params: f.params.clone(),
                        ret: f.ret,
                        is_c_abi: f.is_c_abi,
                        is_variadic: false,
                    });
                    return Ok(HirExpr {
                        kind: HirExprKind::FnRef(fid),
                        ty: fp_ty,
                        span,
                    });
                }
            }
        }
        if trait_path.is_none()
            && matches!(
                self.sema.types.get(concrete),
                TypeKind::Slice(_) | TypeKind::Str
            )
            && matches!(item, "as_ptr" | "as_mut_ptr" | "len" | "is_empty")
        {
            let is_mut = item == "as_mut_ptr";
            let param_ty = self.sema.types.intern_ref(is_mut, concrete);
            let p_param = ClosureParam {
                pat: Pat {
                    kind: PatKind::Ident {
                        name: String::from("__sl_p0"),
                        is_mut: false,
                        by_ref: false,
                        subpat: None,
                    },
                    span,
                },
                ty: None,
                span,
            };
            let body_e = Expr {
                kind: ExprKind::MethodCall {
                    receiver: Box::new(Expr {
                        kind: ExprKind::Path {
                            segs: vec![String::from("__sl_p0")],
                            parent_ty_args: Vec::new(),
                            ty_args: Vec::new(),
                        },
                        span,
                    }),
                    method: String::from(item),
                    ty_args: Vec::new(),
                    args: Vec::new(),
                },
                span,
            };
            let prev_csig = self.expected_closure_sig.take();
            self.expected_closure_sig = Some((vec![param_ty], None));
            let res = self.check_closure_expr(false, &[p_param], None, &body_e, None, span);
            self.expected_closure_sig = prev_csig;
            return res;
        }
        Err(RustError::new(
            Phase::Sema,
            span,
            format!(
                "unresolved qualified item `{}::{item}`",
                self.sema.types.type_name(concrete)
            ),
        ))
    }

    pub(super) fn const_val_to_hir(&self, cv: &ConstVal, ty: TypeId, span: Span) -> HirExpr {
        match cv {
            ConstVal::Unit | ConstVal::UntypedNone | ConstVal::LocalRef { .. } => HirExpr {
                kind: HirExprKind::Unit,
                ty,
                span,
            },
            ConstVal::Int(v) => HirExpr {
                kind: HirExprKind::IntLit(*v),
                ty,
                span,
            },
            ConstVal::Float(f) => HirExpr {
                kind: HirExprKind::FloatLit(*f),
                ty,
                span,
            },
            ConstVal::Bool(b) => HirExpr {
                kind: HirExprKind::BoolLit(*b),
                ty,
                span,
            },
            ConstVal::Char(c) => HirExpr {
                kind: HirExprKind::CharLit(*c),
                ty,
                span,
            },
            ConstVal::Str(s) => HirExpr {
                kind: HirExprKind::StrLit(s.clone()),
                ty,
                span,
            },
            ConstVal::Bytes(b) => HirExpr {
                kind: HirExprKind::ByteStrLit(b.clone()),
                ty,
                span,
            },
            ConstVal::CStr(b) => HirExpr {
                kind: HirExprKind::CStrLit(b.clone()),
                ty,
                span,
            },
            ConstVal::FnRef(fid) => HirExpr {
                kind: HirExprKind::FnRef(*fid),
                ty,
                span,
            },
            ConstVal::ExternFnRef(eid) => HirExpr {
                kind: HirExprKind::ExternFnRef(*eid),
                ty,
                span,
            },
            ConstVal::DeferredGlobal(gid) => HirExpr {
                kind: HirExprKind::Global(*gid),
                ty,
                span,
            },
            ConstVal::GlobalRef(gid) => HirExpr {
                kind: HirExprKind::Global(*gid),
                ty,
                span,
            },
            ConstVal::Aggregate { bytes, relocs, .. } => HirExpr {
                kind: HirExprKind::ConstBytes {
                    bytes: bytes.clone(),
                    align: self.sema.types.align_of(ty).max(1) as usize,
                    relocs: relocs.clone(),
                },
                ty,
                span,
            },
        }
    }
}
