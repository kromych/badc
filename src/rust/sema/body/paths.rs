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
            let tid = self.sema.instantiate_generic_type(
                gid,
                parent_ty_args,
                self.mod_id,
                self.self_ty,
                span,
            )?;
            let last = segs.last().unwrap();
            if let Some((cv, ty)) = self.sema.resolve_generic_impl_const(tid, last) {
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
                self.resolve_type_method_as_fn_ref(tid, last, ty_args, expected, span)?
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
            && let Some((cv, cty)) =
                self.sema
                    .resolve_trait_assoc_const(ty, None, segs.last().unwrap())
        {
            return Ok(self.const_val_to_hir(&cv, cty, span));
        }
        if let Some((gid, ty)) = self.sema.resolve_static_path(segs, self.mod_id) {
            return Ok(HirExpr {
                kind: HirExprKind::Global(gid),
                ty,
                span,
            });
        }
        if let Some((enum_ty, v_idx)) =
            self.sema
                .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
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
            let enum_ty = if !parent_ty_args.is_empty() {
                self.sema.instantiate_generic_type(
                    gid,
                    parent_ty_args,
                    self.mod_id,
                    self.self_ty,
                    span,
                )?
            } else if !ty_args.is_empty() {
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
            } else if let Some(inferred) =
                self.infer_generic_tuple_ctor_ty(gid, Some(v_idx), expected, span)?
            {
                inferred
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
            let st_ty_opt = if !ty_args.is_empty() {
                Some(self.sema.instantiate_generic_type(
                    gid,
                    ty_args,
                    self.mod_id,
                    self.self_ty,
                    span,
                )?)
            } else {
                self.infer_generic_tuple_ctor_ty(gid, None, expected, span)?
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
                    self.sema.unify_type_expr(
                        rt,
                        er,
                        &tpl.decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl.mod_id,
                        None,
                    );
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
                    _ => None,
                })
                .or_else(|| self.expected_closure_sig.clone());
            if let Some((exp_params, _)) = fn_hint
                && let Some(&p0) = exp_params.first()
            {
                let mut recv_ty = p0;
                while let Some(inner) = self.sema.types.deref_inner(recv_ty) {
                    if self
                        .sema
                        .mono_type_origin
                        .get(&recv_ty)
                        .is_some_and(|(og, _)| *og == target_gid)
                    {
                        break;
                    }
                    recv_ty = inner;
                }
                if self
                    .sema
                    .mono_type_origin
                    .get(&recv_ty)
                    .is_some_and(|(og, _)| *og == target_gid)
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
        // Inherent, generic-impl, or trait method used as a function value,
        // e.g. `PathBuf::from` or `T::Token::peek`.
        if segs.len() >= 2
            && let Some(concrete) = self.sema.resolve_type_path_or_assoc(
                &segs[..segs.len() - 1],
                self.mod_id,
                self.self_ty,
            )
            && let Some(fn_ref) = self.resolve_type_method_as_fn_ref(
                concrete,
                segs.last().unwrap(),
                ty_args,
                expected,
                span,
            )?
        {
            return Ok(fn_ref);
        }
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
            if let Some(p0) = first_param_hint {
                let mut cand = p0;
                let mut matched_ty = None;
                for _ in 0..3 {
                    if let Some((og, _)) = self.sema.mono_type_origin.get(&cand)
                        && *og == gid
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
                if matched_ty.is_none() {
                    let ret_hint = self
                        .expected_closure_sig
                        .as_ref()
                        .and_then(|(_, r)| *r)
                        .or_else(|| {
                            expected.and_then(|et| match self.sema.types.get(et) {
                                TypeKind::FnPtr(fp) => Some(fp.ret),
                                _ => None,
                            })
                        });
                    if let Some(rt) = ret_hint
                        && self
                            .sema
                            .mono_type_origin
                            .get(&rt)
                            .is_some_and(|(og, _)| *og == gid)
                    {
                        matched_ty = Some(rt);
                    }
                }
                if matched_ty.is_none()
                    && segs.last().map(String::as_str) == Some("new")
                    && self.sema.generic_types[gid.0 as usize].generics.len() == 1
                    && let Ok(inst) =
                        self.sema
                            .instantiate_generic_type_mono(gid, vec![MonoArg::Type(p0)], span)
                {
                    matched_ty = Some(inst);
                }
                if let Some(concrete) = matched_ty
                    && let Some(fn_ref) = self.resolve_type_method_as_fn_ref(
                        concrete,
                        segs.last().unwrap(),
                        ty_args,
                        expected,
                        span,
                    )?
                {
                    return Ok(fn_ref);
                }
            }
        }
        Err(RustError::new(
            Phase::Sema,
            span,
            format!("unresolved identifier `{}`", segs.join("::")),
        ))
    }

    fn resolve_type_method_as_fn_ref(
        &mut self,
        concrete: TypeId,
        mname: &str,
        ty_args: &[GenericArg],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        if ty_args.is_empty()
            && let Some(&fid) = self
                .sema
                .inherent_methods
                .get(&(concrete, mname.to_string()))
        {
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
        if let Some((impl_idx, impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
            self.sema.find_generic_impl_method(concrete, mname)
            && (fdecl.generics.is_empty() || !ty_args.is_empty())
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
            if !fdecl.generics.is_empty() {
                let mut inf_types = BTreeMap::new();
                let mut inf_consts = BTreeMap::new();
                self.bind_explicit_generic_args(
                    &fdecl.generics,
                    ty_args,
                    &mut inf_types,
                    &mut inf_consts,
                    imp_mod,
                    span,
                )?;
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
        let trait_arg_hint: Vec<TypeId> = self
            .expected_closure_sig
            .as_ref()
            .map(|(ps, _)| ps.clone())
            .or_else(|| {
                expected.and_then(|et| match self.sema.types.get(et) {
                    TypeKind::FnPtr(fp) => Some(fp.params.clone()),
                    _ => None,
                })
            })
            .unwrap_or_default();
        let found = if !trait_arg_hint.is_empty() {
            self.sema
                .find_trait_impl_method_with_trait_args(concrete, mname, None, &trait_arg_hint)
                .or_else(|| self.sema.find_trait_impl_method(concrete, mname, None))
        } else {
            self.sema.find_trait_impl_method(concrete, mname, None)
        };
        if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = found
            && fdecl.generics.is_empty()
        {
            let fid = self.instantiate_trait_method_direct(
                impl_idx, impl_subst, &fdecl, &fattrs, fn_mod, fn_file, concrete, mname, span,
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
        Ok(None)
    }

    fn infer_generic_tuple_ctor_ty(
        &mut self,
        gid: GenericTypeId,
        variant_idx: Option<usize>,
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
        let (ctor_name, param_tys, body_expr) = match (variant_idx, self.sema.types.get(ty).clone())
        {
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
        let fid = if let Some(&cached) = self.sema.ctor_fn_cache.get(&(ty, variant_idx)) {
            cached
        } else {
            let fid = FnId(self.sema.fn_sigs.len() as u32);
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
            self.sema.fn_sigs.push(crate::rust::sema::FnSig {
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
            self.sema.completed_hir_fns.push(HirFn {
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
                file: self.file,
                span,
            });
            self.sema.ctor_fn_cache.insert((ty, variant_idx), fid);
            fid
        };
        let fp_ty = self.sema.types.intern_fn_ptr(FnPtrType {
            params: param_tys,
            ret: ty,
            is_c_abi: false,
            is_variadic: false,
        });
        Some(HirExpr {
            kind: HirExprKind::FnRef(fid),
            ty: fp_ty,
            span,
        })
    }

    pub(super) fn check_qualified_path_expr(
        &mut self,
        qself: &TypeExpr,
        trait_path: Option<&[String]>,
        item: &str,
        _ty_args: &[GenericArg],
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let concrete = self.sema.resolve_type(qself, self.mod_id, self.self_ty)?;
        let req_trait = trait_path.and_then(|tp| self.sema.resolve_trait_path(tp, self.mod_id));
        if let Some((cv, cty)) = self
            .sema
            .resolve_trait_assoc_const(concrete, req_trait, item)
        {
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
            && let Some(&fid) = self
                .sema
                .inherent_methods
                .get(&(concrete, String::from(item)))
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
        if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) =
            self.sema.find_trait_impl_method(concrete, item, req_trait)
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
            ConstVal::Unit | ConstVal::LocalRef { .. } => HirExpr {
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
