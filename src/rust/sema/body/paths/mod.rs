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
use crate::rust::names;
use crate::rust::sema::generics::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::BodyChecker;

mod resolve;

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
            if let Some(exp_ty) = expected
                && let Some((lid, _)) = self.lookup_local(name)
                && self.deferred_empty_vecs.get(&lid).is_some_and(|d| {
                    d.resolved_ty.is_none() && Some(d.container_gid) == self.sema.core_option_gid()
                })
                && self
                    .sema
                    .mono_type_origin
                    .get(&exp_ty)
                    .is_some_and(|(og, _)| Some(*og) == self.sema.core_option_gid())
            {
                let init_ast = self.deferred_empty_vecs[&lid].init_expr.clone();
                let real_init = self.check_expr(&init_ast, Some(exp_ty))?;
                self.locals[lid.0 as usize].ty = exp_ty;
                if let Some(d) = self.deferred_empty_vecs.get_mut(&lid) {
                    d.resolved_ty = Some(exp_ty);
                    d.resolved_init = Some(real_init);
                }
            }
            if let Some(access) = self.emit_var_access(name, span) {
                return Ok(access);
            }
            if let Some(item) = names::item_path(segs) {
                return self.check_path_expr(&item, parent_ty_args, ty_args, expected, span);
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
                return Ok(self.sema.const_val_to_hir(&cv, ty, span));
            }
            if let TypeKind::Enum(e) = self.sema.types.get(tid).clone()
                && let Some(v_idx) = e.variants.iter().position(|v| v.name == *last)
            {
                let v = &e.variants[v_idx];
                if v.has_ctor() {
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
                    kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                        variant_idx: v_idx,
                        discriminant: v.discriminant,
                        fields: Vec::new(),
                    })),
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
            return Ok(self.sema.const_val_to_hir(&cv, ty, span));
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
                        return Ok(self.sema.const_val_to_hir(&cv, cty, span));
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
                        return Ok(self.sema.const_val_to_hir(&cv, cty, span));
                    }
                }
            }
            if let Some((cv, cty)) =
                self.sema
                    .resolve_trait_assoc_const_in_mod(ty, cname, expected, self.mod_id)
            {
                return Ok(self.sema.const_val_to_hir(&cv, cty, span));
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
                return Ok(self.sema.const_val_to_hir(&cv, cty, span));
            }
            // Type-parameter-independent associated const on an uninstantiated generic type
            // (e.g. `CoroutineArgs::RESERVED_VARIANTS` where `impl<I> CoroutineArgs<I> { const RESERVED_VARIANTS: usize = 3; }`).
            let cname = segs.last().unwrap();
            self.sema.sync_generic_impl_index();
            let found_const = {
                let mut found = None;
                if let Some(cands) = self.sema.generic_impl_const_index.get(cname) {
                    for &(imp_idx, item_idx) in cands {
                        let imp = &self.sema.generic_impls[imp_idx];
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
                        if let Some(Item {
                            kind: ItemKind::Const(cdecl),
                            ..
                        }) = imp.block.items.get(item_idx)
                        {
                            found = Some((imp.mod_id, cdecl.ty.clone(), cdecl.init.clone()));
                            break;
                        }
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
                    return Ok(self.sema.const_val_to_hir(&cv, cty, span));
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
                    return Ok(self.sema.const_val_to_hir(&cv, cty, span));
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
                    return Ok(self.sema.const_val_to_hir(&cv, cty, span));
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
            let (disc, nfields, has_ctor, vname) = match self.sema.types.get(enum_ty) {
                TypeKind::Enum(e) => {
                    let v = &e.variants[v_idx];
                    (v.discriminant, v.fields.len(), v.has_ctor(), v.name.clone())
                }
                _ => unreachable!(),
            };
            if has_ctor {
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
                kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                    variant_idx: v_idx,
                    discriminant: disc,
                    fields: Vec::new(),
                })),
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
            } else if (eff_ty_args.is_empty() || eff_has_infer)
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
                        GenericParam::Type(__tp)
                            if let TypeGenericParam {
                                default: Some(def_te),
                                ..
                            } = __tp.as_ref() =>
                        {
                            if let Ok(dt) = self.sema.resolve_type(def_te, tpl_mod, None) {
                                margs.push(MonoArg::Type(dt));
                            } else {
                                all_ok = false;
                                break;
                            }
                        }
                        GenericParam::Const(__cp)
                            if let ConstGenericParam {
                                ty: def_cty_te,
                                default: Some(def_ce),
                                ..
                            } = __cp.as_ref() =>
                        {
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
            let (disc, nfields, has_ctor, vname) = match self.sema.types.get(enum_ty) {
                TypeKind::Enum(e) => {
                    let v = &e.variants[v_idx];
                    (v.discriminant, v.fields.len(), v.has_ctor(), v.name.clone())
                }
                _ => unreachable!(),
            };
            if has_ctor {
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
                kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                    variant_idx: v_idx,
                    discriminant: disc,
                    fields: Vec::new(),
                })),
                ty: enum_ty,
                span,
            });
        }
        // Unit struct literal or tuple-struct constructor fn value.
        if let Some(st_ty) = self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
            && let TypeKind::Struct(s) = self.sema.types.get(st_ty).clone()
        {
            if s.fields.is_empty() && !s.is_tuple {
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
            if let Some(hint) = self.solved_hint(self.current_expr_key)
                && hint.span == span
            {
                for (k, &v) in &hint.generic_types {
                    if tpl
                        .decl
                        .generics
                        .iter()
                        .any(|gp| matches!(gp, GenericParam::Type(tp) if tp.name == *k))
                    {
                        inf_types.entry(k.clone()).or_insert(v);
                    }
                }
                for (k, &v) in &hint.generic_consts {
                    if tpl
                        .decl
                        .generics
                        .iter()
                        .any(|gp| matches!(gp, GenericParam::Const(cp) if cp.name == *k))
                    {
                        inf_consts.entry(k.clone()).or_insert(v);
                    }
                }
            }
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
                let method_takes_self = self
                    .sema
                    .find_generic_impl_for_type_template(target_gid, mname)
                    .is_some_and(|(_, _, fd, _)| {
                        matches!(fd.params.first(), Some(FnParam::SelfParam { .. }))
                    });
                let mut recv_cands = Vec::new();
                if method_takes_self {
                    if let Some(&p0) = exp_params.first() {
                        recv_cands.push(p0);
                    }
                    if let Some(rt) = exp_ret {
                        recv_cands.push(rt);
                    }
                } else {
                    if let Some(rt) = exp_ret {
                        recv_cands.push(rt);
                    }
                    if let Some(&p0) = exp_params.first() {
                        recv_cands.push(p0);
                    }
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
                    && let Some(hir) = self.resolve_type_method_as_fn_ref(
                        recv_ty,
                        mname,
                        ty_args,
                        expected,
                        false,
                        &[],
                        span,
                    )?
                {
                    return Ok(hir);
                }
                if let Some(recv_ty) = matched_recv
                    && !(mname == "new"
                        && !exp_params.is_empty()
                        && self
                            .sema
                            .box_inner_ty(recv_ty)
                            .is_some_and(|bi| self.sema.types.is_unsized(bi)))
                    && let Some((imp_idx, imp_subst, fdecl, fattrs, fn_mod)) =
                        self.sema.find_generic_impl_method(recv_ty, mname)
                    && fdecl.generics.is_empty()
                {
                    let impl_generics = self.sema.generic_impls[imp_idx].block.generics.clone();
                    let mut mono_args = Vec::with_capacity(impl_generics.len());
                    for gp in &impl_generics {
                        match gp {
                            GenericParam::Type(__tp) => {
                                let TypeGenericParam { name, .. } = __tp.as_ref();
                                if let Some(&tid) = imp_subst.types.get(name) {
                                    mono_args.push(MonoArg::Type(tid));
                                }
                            }
                            GenericParam::Const(__cp) => {
                                let ConstGenericParam { name, .. } = __cp.as_ref();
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
                    } else if let Some(ret_err_ty) = self.try_err_hint.or_else(|| {
                        if self.is_inferring_ret {
                            return None;
                        }
                        if let TypeKind::Enum(ret_et) = self.sema.types.get(self.ret_ty) {
                            ret_et
                                .variants
                                .iter()
                                .find(|v| v.name == "Err" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty)
                        } else {
                            None
                        }
                    }) {
                        if self
                            .sema
                            .mono_type_origin
                            .get(&ret_err_ty)
                            .is_some_and(|(og, _)| self.unwrap_generic_type_alias(*og) == gid)
                        {
                            matched_ty = Some(ret_err_ty);
                        } else if let Some(from_tid) = self.sema.core_trait_id("convert", "From") {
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
                                let TypeExprKind::Path { segs: fsegs, .. } = &from_src_te.kind
                                else {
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
                                ItemKind::TypeAlias(__ta)
                                    if let TypeAliasDecl { name, ty, .. } = __ta.as_ref()
                                        && name == "Item" =>
                                {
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
                                GenericParam::Type(__tp) => {
                                    let TypeGenericParam { name, .. } = __tp.as_ref();
                                    Some(name.as_str())
                                }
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
                    let mut uniq_concrete: Option<TypeId> = None;
                    let mut multi_concrete = false;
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
                        let Some((fdecl, _, fn_mod)) =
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
                        let is_concrete_cand = imp_resolved.is_some()
                            || !matches!(
                                &p0_te.kind,
                                TypeExprKind::Path { segs: ps, args: pa }
                                    if ps.len() == 1
                                        && pa.is_empty()
                                        && (imp_gens.iter().any(|gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &ps[0] }))
                                            || fdecl.generics.iter().any(|gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &ps[0] })))
                            );
                        let cand_ty = if let Some(rt) = imp_resolved {
                            (self.sema.resolve_type(p0_te, fn_mod, Some(rt)).ok() == Some(p0))
                                .then_some(rt)
                        } else {
                            let mut all_gens = imp_gens.clone();
                            for gp in &fdecl.generics {
                                let gname = match gp {
                                    GenericParam::Const(__cp) => {
                                        let ConstGenericParam { name, .. } = __cp.as_ref();
                                        name
                                    }
                                    GenericParam::Type(__tp) => {
                                        let TypeGenericParam { name, .. } = __tp.as_ref();
                                        name
                                    }
                                };
                                if !all_gens.iter().any(|eg| match eg {
                                    GenericParam::Const(__cp) => {
                                        let ConstGenericParam { name, .. } = __cp.as_ref();
                                        name == gname
                                    }
                                    GenericParam::Type(__tp) => {
                                        let TypeGenericParam { name, .. } = __tp.as_ref();
                                        name == gname
                                    }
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
                                if let GenericParam::Type(__tp) = gp
                                    && let TypeGenericParam {
                                        name, assoc_bounds, ..
                                    } = __tp.as_ref()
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
                            if is_concrete_cand {
                                if uniq_concrete.is_some_and(|prev| prev != ct) {
                                    multi_concrete = true;
                                } else {
                                    uniq_concrete = Some(ct);
                                }
                            }
                            if uniq_target.is_some_and(|prev| prev != ct) {
                                multi_target = true;
                            } else {
                                uniq_target = Some(ct);
                            }
                        }
                    }
                    if !multi_concrete && let Some(ct) = uniq_concrete {
                        matched_ty = Some(ct);
                    } else if !multi_target && let Some(ct) = uniq_target {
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
                        kind: ExprKind::MethodCall(Box::new(MethodCallExpr {
                            receiver: Box::new(Expr {
                                kind: ExprKind::Path {
                                    segs: vec![String::from("__into_v")],
                                    args: PathArgs::EMPTY,
                                },
                                span,
                            }),
                            method: mname.clone(),
                            span,
                            ty_args: if mname == "try_into" {
                                parent_ty_args.to_vec()
                            } else {
                                Vec::new()
                            },
                            args: Vec::new(),
                        })),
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
                        let mut sig_gens = vec![GenericParam::Type(Box::new(TypeGenericParam {
                            name: String::from("Self"),
                            default: None,
                            trait_bounds: Vec::new(),
                            trait_bound_args: Vec::new(),
                            assoc_bounds: Vec::new(),
                            fn_bound: None,
                            span: tf.span,
                        }))];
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
                            if let GenericParam::Type(__tp) = gp
                                && let TypeGenericParam { name, .. } = __tp.as_ref()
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
                                args: PathArgs::EMPTY,
                            },
                            span,
                        };
                        let call_args: Vec<Expr> = (1..ps.len())
                            .map(|pi| Expr {
                                kind: ExprKind::Path {
                                    segs: vec![format!("__dyn_p{pi}")],
                                    args: PathArgs::EMPTY,
                                },
                                span,
                            })
                            .collect();
                        let body_e = Expr {
                            kind: ExprKind::MethodCall(Box::new(MethodCallExpr {
                                receiver: Box::new(recv_e),
                                method: mname.clone(),
                                span,
                                ty_args: ty_args.to_vec(),
                                args: call_args,
                            })),
                            span,
                        };
                        let cl_e = Expr {
                            kind: ExprKind::Closure {
                                attrs: ThinVec::default(),
                                is_move: false,
                                params: p_params.into(),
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
                    if let Some((impl_idx, mut impl_subst, fdecl, fattrs, fn_mod)) = found {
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
                                && let Some(GenericParam::Type(__tp)) = fdecl.generics.first()
                                && let TypeGenericParam { name: bname, .. } = __tp.as_ref()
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
                            impl_idx, impl_subst, &fdecl, &fattrs, fn_mod, cand, mname, span,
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
            self.sema.sync_generic_impl_index();
            let const_cands = self
                .sema
                .generic_impl_const_index
                .get(last)
                .cloned()
                .unwrap_or_default();
            for (imp_idx, item_idx) in const_cands {
                let imp = self.sema.generic_impls[imp_idx].clone();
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
                let Some(Item {
                    kind: ItemKind::Const(cdecl),
                    ..
                }) = imp.block.items.get(item_idx)
                else {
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
                    return Ok(self.sema.const_val_to_hir(&cv, cty, span));
                }
            }
        }
        Err(RustError::new(
            Phase::Sema,
            span,
            format!("unresolved identifier `{}`", segs.join("::")),
        ))
    }
}
