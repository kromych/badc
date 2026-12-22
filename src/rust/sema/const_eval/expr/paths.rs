//! Path and qualified-path constant expression evaluation.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::super::{ConstVal, decode_const_val, encode_enum_tag_or_niche};
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::HirReloc;
use crate::rust::sema::Sema;
use crate::rust::types::*;

impl Sema {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn eval_const_path_expr(
        &mut self,
        expr: &Expr,
        segs: &[String],
        parent_ty_args: &[GenericArg],
        ty_args: &[GenericArg],
        expected_ty: Option<TypeId>,
        mod_id: usize,
        self_ty: Option<TypeId>,
    ) -> Result<(ConstVal, TypeId), RustError> {
        // Associated const on a generic type with turbofish, e.g. `ArrayBuf::<i32, 8>::CAP`.
        if !parent_ty_args.is_empty()
            && segs.len() >= 2
            && let Some(gid) = self.resolve_generic_type_path(&segs[..segs.len() - 1], mod_id)
        {
            let tid =
                self.instantiate_generic_type(gid, parent_ty_args, mod_id, self_ty, expr.span)?;
            let last = segs.last().unwrap();
            if let Some(cv) = self.resolve_generic_impl_const(tid, last) {
                return Ok(cv);
            }
            if let Some(cv) = self.resolve_trait_assoc_const_in_mod(tid, last, expected_ty, mod_id)
            {
                return Ok(cv);
            }
            if let TypeKind::Enum(e) = self.types.get(tid).clone()
                && let Some(v_idx) = e.variants.iter().position(|v| v.name == *last)
            {
                let v = &e.variants[v_idx];
                if v.fields.is_empty() {
                    if !e.has_payload {
                        return Ok((ConstVal::Int(v.discriminant), tid));
                    }
                    if !self.is_const_layout_known(tid) {
                        return Err(RustError::new(
                            Phase::Sema,
                            expr.span,
                            "type layout not yet resolved",
                        ));
                    }
                    let mut bytes = vec![0u8; e.size as usize];
                    let mut relocs = Vec::new();
                    encode_enum_tag_or_niche(&self.types, &e, v_idx, 0, &mut bytes, &mut relocs);
                    return Ok((ConstVal::Aggregate { bytes, relocs }, tid));
                }
            }
        }
        // Check const-fn local variables first.
        if segs.len() == 1
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && let Some((lv, lty)) = self.lookup_const_local(&segs[0])
        {
            if matches!(lv, ConstVal::UntypedNone)
                && let Some(exp) = expected_ty
                && let TypeKind::Enum(e) = self.types.get(exp).clone()
                && let Some(v_idx) = e
                    .variants
                    .iter()
                    .position(|v| v.name == "None" && v.fields.is_empty())
            {
                if !e.has_payload {
                    return Ok((ConstVal::Int(e.variants[v_idx].discriminant), exp));
                }
                if !self.is_const_layout_known(exp) {
                    return Err(RustError::new(
                        Phase::Sema,
                        expr.span,
                        "type layout not yet resolved",
                    ));
                }
                let mut bytes = vec![0u8; e.size as usize];
                let mut relocs = Vec::new();
                encode_enum_tag_or_niche(&self.types, &e, v_idx, 0, &mut bytes, &mut relocs);
                return Ok((ConstVal::Aggregate { bytes, relocs }, exp));
            }
            if let Some(exp) = expected_ty {
                return self.coerce_const_unsized(lv, lty, exp, expr.span);
            }
            return Ok((lv, lty));
        }
        // Builtin `size_of::<T>()` / `align_of::<T>()` is handled in Call;
        // here resolve consts, enum unit variants, functions, and statics.
        if let Some((cv, ty)) = self.resolve_const_path(segs, mod_id, self_ty) {
            return Ok((cv, ty));
        }
        if !self.layouts_resolved
            && !self.pending_consts.is_empty()
            && let Some((cv, ty)) = self.try_eval_pending_const_path(segs, mod_id)
        {
            return Ok((cv, ty));
        }
        if segs.len() >= 2
            && let Some(ty) =
                self.resolve_type_path_or_assoc(&segs[..segs.len() - 1], mod_id, self_ty)
        {
            let last = segs.last().unwrap();
            if let Some(cv) = self.resolve_generic_impl_const(ty, last) {
                return Ok(cv);
            }
            if segs.len() == 2
                && let Some(hints) = self
                    .subst_stack
                    .last()
                    .and_then(|s| s.trait_bound_args.get(&segs[0]))
                    .cloned()
            {
                for (btid, btargs) in hints {
                    if let Some(cv) = self.resolve_trait_assoc_const_with_args(
                        ty,
                        Some(btid),
                        &btargs,
                        last,
                        expected_ty,
                    ) {
                        return Ok(cv);
                    }
                }
            }
            if segs.len() == 3
                && let Some(hints) = self
                    .subst_stack
                    .last()
                    .and_then(|s| s.trait_bound_args.get(&segs[0]))
                    .cloned()
            {
                for (btid, btargs) in hints {
                    let tr = self.traits[btid.0 as usize].clone();
                    let assoc_bounds = tr.decl.items.iter().find_map(|it| match it {
                        TraitItem::Type {
                            name,
                            trait_bound_args,
                            ..
                        } if name == &segs[1] => Some(trait_bound_args.clone()),
                        _ => None,
                    });
                    if let Some(abounds) = assoc_bounds {
                        let mut tr_subst = self.subst_stack.last().cloned().unwrap_or_default();
                        let mut ti = 0usize;
                        for gp in &tr.decl.generics {
                            if let GenericParam::Type(__tp) = gp
                                && let TypeGenericParam { name, .. } = __tp.as_ref()
                            {
                                if let Some(&at) = btargs.get(ti) {
                                    tr_subst.types.insert(name.clone(), at);
                                }
                                ti += 1;
                            }
                        }
                        self.push_subst(tr_subst);
                        let mut resolved_assoc_hints = Vec::new();
                        for (abpath, abargs) in &abounds {
                            if let Some(abtid) = self.resolve_trait_path(abpath, tr.mod_id) {
                                let mut rargs = Vec::new();
                                let mut ok = true;
                                for ga in abargs {
                                    if let GenericArg::Type(te) = ga {
                                        if let Ok(rt) = self.resolve_type(te, tr.mod_id, self_ty) {
                                            rargs.push(rt);
                                        } else {
                                            ok = false;
                                            break;
                                        }
                                    }
                                }
                                if ok {
                                    resolved_assoc_hints.push((abtid, rargs));
                                }
                            }
                        }
                        self.pop_subst();
                        for (abtid, abargs) in resolved_assoc_hints {
                            if let Some(cv) = self.resolve_trait_assoc_const_with_args(
                                ty,
                                Some(abtid),
                                &abargs,
                                last,
                                expected_ty,
                            ) {
                                return Ok(cv);
                            }
                        }
                    }
                }
            }
            if let Some(cv) = self.resolve_trait_assoc_const_in_mod(ty, last, expected_ty, mod_id) {
                return Ok(cv);
            }
        }
        if parent_ty_args.is_empty()
            && segs.len() >= 2
            && let Some(gid) = self.resolve_generic_type_path(&segs[..segs.len() - 1], mod_id)
        {
            let tid_opt = expected_ty
                .filter(|exp| {
                    self.mono_type_origin
                        .get(exp)
                        .is_some_and(|(og, _)| *og == gid)
                })
                .or_else(|| {
                    self.instantiate_generic_type(gid, &[], mod_id, self_ty, expr.span)
                        .ok()
                })
                .or_else(|| {
                    let exp = expected_ty?;
                    let last = segs.last().unwrap();
                    let unwrapped_gid = self.unwrap_generic_type_alias(gid);
                    let imps = self.generic_impls.clone();
                    for imp in &imps {
                        let TypeExprKind::Path {
                            segs: tsegs,
                            args: targs,
                        } = &imp.block.target.kind
                        else {
                            continue;
                        };
                        let Some(igid) = self.resolve_generic_type_path(tsegs, imp.mod_id) else {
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
                        self.unify_type_expr(
                            &cdecl.ty,
                            exp,
                            &imp.block.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            imp.mod_id,
                            None,
                        );
                        if inf_types.is_empty() && inf_consts.is_empty() {
                            continue;
                        }
                        let sub = crate::rust::sema::generics::SubstEnv {
                            types: inf_types,
                            consts: inf_consts,
                            ..crate::rust::sema::generics::SubstEnv::default()
                        };
                        self.push_subst(sub);
                        let resolved =
                            self.instantiate_generic_type(gid, targs, imp.mod_id, None, expr.span);
                        self.pop_subst();
                        if let Ok(tid) = resolved {
                            return Some(tid);
                        }
                    }
                    None
                });
            if let Some(tid) = tid_opt {
                let last = segs.last().unwrap();
                if let Some(cv) = self.get_inherent_const(tid, last).cloned() {
                    return Ok(cv);
                }
                if let Some(cv) = self.resolve_generic_impl_const(tid, last) {
                    return Ok(cv);
                }
                if let Some(cv) =
                    self.resolve_trait_assoc_const_in_mod(tid, last, expected_ty, mod_id)
                {
                    return Ok(cv);
                }
            } else {
                // Unique inherent const on a specialized instantiation of a generic type
                // (e.g. `DateTime::UNIX_EPOCH` defined on `impl DateTime<Utc>`).
                let last = segs.last().unwrap();
                if let Some(cv) = self.lookup_unique_gid_inherent_const(gid, last) {
                    return Ok(cv);
                }
            }
        }
        if let Some((enum_ty, v_idx)) = self.resolve_enum_variant_path(segs, mod_id, self_ty) {
            let e = match self.types.get(enum_ty).clone() {
                TypeKind::Enum(e) => e,
                _ => unreachable!(),
            };
            let v = &e.variants[v_idx];
            if !v.fields.is_empty() {
                if v.is_tuple
                    && let Some(exp) = expected_ty
                    && matches!(self.types.get(exp), TypeKind::FnPtr(_))
                    && let Some((fid, fp_ty)) = self.synthesize_tuple_ctor_fn_id(
                        enum_ty,
                        Some(v_idx),
                        crate::rust::FileId(0),
                        expr.span,
                    )
                    && fp_ty == exp
                {
                    return Ok((ConstVal::FnRef(fid), exp));
                }
                return Err(RustError::new(
                    Phase::Sema,
                    expr.span,
                    format!("enum variant `{}::{}` requires fields", e.name, v.name),
                ));
            }
            if !e.has_payload {
                return Ok((ConstVal::Int(v.discriminant), enum_ty));
            }
            if !self.is_const_layout_known(enum_ty) {
                return Err(RustError::new(
                    Phase::Sema,
                    expr.span,
                    "type layout not yet resolved",
                ));
            }
            let mut bytes = vec![0u8; e.size as usize];
            let mut relocs = Vec::new();
            encode_enum_tag_or_niche(&self.types, &e, v_idx, 0, &mut bytes, &mut relocs);
            return Ok((ConstVal::Aggregate { bytes, relocs }, enum_ty));
        }
        if let Some((gid, gty)) = self.resolve_static_path(segs, mod_id) {
            if let Some(cv) = self.static_vals.get(&gid).cloned() {
                let resolved_ty = if gty == TY_UNIT {
                    self.globals.get(gid.0 as usize).map_or(gty, |g| g.ty)
                } else {
                    gty
                };
                return Ok((cv, resolved_ty));
            }
            if let Some(ps) = self
                .pending_statics
                .iter()
                .find(|p| p.global_id == gid)
                .cloned()
                && !ps.is_extern
                && let Some(init_expr) = &ps.decl.init
                && let Ok(ty) = self.resolve_type(&ps.decl.ty, ps.mod_id, None)
                && let Ok((cv, _)) = self.eval_const_expr(init_expr, Some(ty), ps.mod_id, None)
            {
                self.static_vals.insert(gid, cv.clone());
                if let Some(g) = self.globals.get_mut(gid.0 as usize) {
                    g.ty = ty;
                }
                return Ok((cv, ty));
            }
        }
        // Generic unit struct with explicit turbofish, e.g. `ConstU32::<3>`.
        if !ty_args.is_empty()
            && let Some(gid) = self.resolve_generic_type_path(segs, mod_id)
        {
            let tid = self.instantiate_generic_type(gid, ty_args, mod_id, self_ty, expr.span)?;
            if let TypeKind::Struct(st) = self.types.get(tid)
                && st.fields.is_empty()
            {
                return Ok((
                    ConstVal::Aggregate {
                        bytes: Vec::new(),
                        relocs: Vec::new(),
                    },
                    tid,
                ));
            }
        }
        // Unit enum variant or ZST unit struct guided by `expected_ty` (e.g. `None`, `UnsafeEnum::VariantSafe`, `PhantomData`).
        if let Some(exp) = expected_ty
            && let Some(last) = segs.last()
        {
            match self.types.get(exp).clone() {
                TypeKind::Enum(e) => {
                    let enum_matches = segs.len() == 1
                        || segs[segs.len() - 2] == e.name
                        || self.mono_type_origin.get(&exp).is_some_and(|(gid, _)| {
                            self.generic_types[gid.0 as usize].name == segs[segs.len() - 2]
                        });
                    if enum_matches
                        && let Some(v_idx) = e
                            .variants
                            .iter()
                            .position(|v| v.name == *last && v.fields.is_empty())
                    {
                        if !e.has_payload {
                            return Ok((ConstVal::Int(e.variants[v_idx].discriminant), exp));
                        }
                        if !self.is_const_layout_known(exp) {
                            return Err(RustError::new(
                                Phase::Sema,
                                expr.span,
                                "type layout not yet resolved",
                            ));
                        }
                        let mut bytes = vec![0u8; e.size as usize];
                        let mut relocs = Vec::new();
                        encode_enum_tag_or_niche(
                            &self.types,
                            &e,
                            v_idx,
                            0,
                            &mut bytes,
                            &mut relocs,
                        );
                        return Ok((ConstVal::Aggregate { bytes, relocs }, exp));
                    }
                }
                TypeKind::Struct(s) if s.fields.is_empty() => {
                    let st_matches = *last == s.name
                        || self.mono_type_origin.get(&exp).is_some_and(|(gid, _)| {
                            self.generic_types[gid.0 as usize].name == *last
                        });
                    if st_matches {
                        return Ok((
                            ConstVal::Aggregate {
                                bytes: Vec::new(),
                                relocs: Vec::new(),
                            },
                            exp,
                        ));
                    }
                }
                _ => {}
            }
        }
        // Unannotated `None` inside a `const fn` (e.g. `let mut script = None;`).
        if expected_ty.is_none()
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && segs.last().map(String::as_str) == Some("None")
            && (segs.len() == 1
                || segs.get(segs.len().wrapping_sub(2)).map(String::as_str) == Some("Option"))
        {
            return Ok((ConstVal::UntypedNone, TY_UNIT));
        }
        if let Some(tid) = self.resolve_type_path(segs, mod_id, self_ty)
            && ((self.layouts_resolved
                && matches!(self.types.get(tid), TypeKind::Struct(s) if s.fields.is_empty()))
                || (!self.layouts_resolved && self.is_pending_unit_struct(tid)))
        {
            return Ok((
                ConstVal::Aggregate {
                    bytes: Vec::new(),
                    relocs: Vec::new(),
                },
                tid,
            ));
        }
        if let Some(gid) = self.resolve_generic_type_path(segs, mod_id)
            && matches!(
                &self.generic_types[gid.0 as usize].kind,
                crate::rust::sema::generics::GenericTypeKind::Struct(sd)
                    if matches!(sd.kind, StructKind::Unit)
            )
            && let Ok(tid) = self.instantiate_generic_type(gid, ty_args, mod_id, self_ty, expr.span)
        {
            return Ok((
                ConstVal::Aggregate {
                    bytes: Vec::new(),
                    relocs: Vec::new(),
                },
                tid,
            ));
        }
        if segs.last().map(String::as_str) == Some("PhantomData") {
            let pt = expected_ty.unwrap_or(TY_UNIT);
            return Ok((
                ConstVal::Aggregate {
                    bytes: Vec::new(),
                    relocs: Vec::new(),
                },
                pt,
            ));
        }
        if let Some(fid) = self.resolve_fn_path(segs, mod_id, self_ty) {
            let f = &self.fn_sigs[fid.0 as usize];
            let fp_ty = self.types.intern_fn_ptr(FnPtrType {
                params: f.params.clone(),
                ret: f.ret,
                is_c_abi: f.is_c_abi,
                is_variadic: false,
            });
            return Ok((ConstVal::FnRef(fid), fp_ty));
        }
        if let Some(eid) = self.resolve_extern_fn_path(segs, mod_id) {
            let ef = &self.extern_fns[eid.0 as usize];
            let fp_ty = self.types.intern_fn_ptr(FnPtrType {
                params: ef.params.clone(),
                ret: ef.ret,
                is_c_abi: true,
                is_variadic: ef.is_variadic,
            });
            return Ok((ConstVal::ExternFnRef(eid), fp_ty));
        }
        // Tuple enum variant or tuple struct constructor used as a `fn(...) -> ...` value
        // in const/static context (e.g. `const CREATE: fn(Span) -> AttributeKind = AttributeKind::NonExhaustive;`).
        if let Some(exp) = expected_ty
            && let TypeKind::FnPtr(fp) = self.types.get(exp).clone()
        {
            if let Some((enum_ty, v_idx)) = self.resolve_enum_variant_path(segs, mod_id, self_ty)
                && let Some((fid, fp_ty)) = self.synthesize_tuple_ctor_fn_id(
                    enum_ty,
                    Some(v_idx),
                    crate::rust::FileId(0),
                    expr.span,
                )
                && fp_ty == exp
            {
                return Ok((ConstVal::FnRef(fid), exp));
            }
            if let Some(st_ty) = self.resolve_type_path(segs, mod_id, self_ty)
                && let Some((fid, fp_ty)) =
                    self.synthesize_tuple_ctor_fn_id(st_ty, None, crate::rust::FileId(0), expr.span)
                && fp_ty == exp
            {
                return Ok((ConstVal::FnRef(fid), exp));
            }
            if segs.len() >= 2
                && let Some((egid, v_idx)) = self.resolve_generic_enum_variant_path(segs, mod_id)
                && let Some(orig_gid) = self.mono_type_origin.get(&fp.ret).map(|(g, _)| *g)
                && self.unwrap_generic_type_alias(egid) == orig_gid
                && let Some((fid, fp_ty)) = self.synthesize_tuple_ctor_fn_id(
                    fp.ret,
                    Some(v_idx),
                    crate::rust::FileId(0),
                    expr.span,
                )
                && fp_ty == exp
            {
                return Ok((ConstVal::FnRef(fid), exp));
            }
            if let Some(sgid) = self.resolve_generic_type_path(segs, mod_id)
                && let Some(orig_gid) = self.mono_type_origin.get(&fp.ret).map(|(g, _)| *g)
                && self.unwrap_generic_type_alias(sgid) == orig_gid
                && let Some((fid, fp_ty)) = self.synthesize_tuple_ctor_fn_id(
                    fp.ret,
                    None,
                    crate::rust::FileId(0),
                    expr.span,
                )
                && fp_ty == exp
            {
                return Ok((ConstVal::FnRef(fid), exp));
            }
        }
        // Trait method or associated function passed as a `fn(...) -> ...` value in
        // const/static context (e.g. `static X: Lazy<T> = Lazy::new(Default::default)`).
        if segs.len() >= 2
            && let Some(exp) = expected_ty
            && let TypeKind::FnPtr(fp) = self.types.get(exp).clone()
            && let Some(trait_id) = self.resolve_trait_path(&segs[..segs.len() - 1], mod_id)
        {
            let mname = segs.last().unwrap();
            let mut cands = Vec::new();
            if fp.params.is_empty() {
                cands.push(fp.ret);
            } else {
                cands.push(fp.params[0]);
                if let Some(inner) = self.types.deref_inner(fp.params[0]) {
                    cands.push(inner);
                }
                cands.push(fp.ret);
            }
            for cand in cands {
                if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) =
                    self.find_trait_impl_method(cand, mname, Some(trait_id))
                    && fdecl.generics.is_empty()
                {
                    let impl_generics = self.trait_impls[impl_idx].block.generics.clone();
                    let mut mono_args = Vec::with_capacity(impl_generics.len());
                    for gp in &impl_generics {
                        match gp {
                            GenericParam::Type(__tp) => {
                                let TypeGenericParam { name, .. } = __tp.as_ref();
                                if let Some(&tid) = impl_subst.types.get(name) {
                                    mono_args.push(crate::rust::sema::generics::MonoArg::Type(tid));
                                }
                            }
                            GenericParam::Const(__cp) => {
                                let ConstGenericParam { name, .. } = __cp.as_ref();
                                if let Some(&(val, _)) = impl_subst.consts.get(name) {
                                    mono_args
                                        .push(crate::rust::sema::generics::MonoArg::Const(val));
                                }
                            }
                        }
                    }
                    let fid = self.instantiate_mono_fn(
                        crate::rust::sema::generics::MonoFnKey::TraitMethod {
                            impl_idx,
                            method_name: mname.clone(),
                        },
                        mono_args,
                        fn_mod,
                        fn_file,
                        Some(cand),
                        &fdecl,
                        &fattrs,
                        impl_subst,
                        expr.span,
                    )?;
                    return Ok((ConstVal::FnRef(fid), exp));
                }
            }
        }
        // Generic-impl associated function item passed as a `fn(...) -> ...` value in
        // const/static context (e.g. `RawWakerVTable::new(Self::clone_waker, ...)` or
        // `WorkerBuilder::new::<T>`).
        if segs.len() >= 2
            && let Some(parent_ty) =
                self.resolve_type_path_or_assoc(&segs[..segs.len() - 1], mod_id, self_ty)
            && let Some((impl_idx, mut impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
                self.find_generic_impl_method(parent_ty, segs.last().unwrap())
            && (fdecl.generics.is_empty() || !ty_args.is_empty())
        {
            let impl_generics = self.generic_impls[impl_idx].block.generics.clone();
            let mut mono_args = Vec::with_capacity(impl_generics.len() + fdecl.generics.len());
            for gp in &impl_generics {
                match gp {
                    GenericParam::Type(__tp) => {
                        let TypeGenericParam { name, .. } = __tp.as_ref();
                        if let Some(&tid) = impl_subst.types.get(name) {
                            mono_args.push(crate::rust::sema::generics::MonoArg::Type(tid));
                        }
                    }
                    GenericParam::Const(__cp) => {
                        let ConstGenericParam { name, .. } = __cp.as_ref();
                        if let Some(&(val, _)) = impl_subst.consts.get(name) {
                            mono_args.push(crate::rust::sema::generics::MonoArg::Const(val));
                        }
                    }
                }
            }
            let mut fn_args_ok = true;
            if !fdecl.generics.is_empty() {
                let mut ti = 0usize;
                for gp in &fdecl.generics {
                    match gp {
                        GenericParam::Type(__tp) => {
                            let TypeGenericParam { name, default, .. } = __tp.as_ref();
                            let resolved = match ty_args.get(ti) {
                                Some(GenericArg::Type(te)) => {
                                    ti += 1;
                                    self.resolve_type(te, mod_id, self_ty).ok()
                                }
                                None => default.as_ref().and_then(|d| {
                                    self.resolve_type(d, imp_mod, Some(parent_ty)).ok()
                                }),
                                _ => None,
                            };
                            if let Some(tid) = resolved {
                                impl_subst.types.insert(name.clone(), tid);
                                mono_args.push(crate::rust::sema::generics::MonoArg::Type(tid));
                            } else {
                                fn_args_ok = false;
                                break;
                            }
                        }
                        GenericParam::Const(__cp) => {
                            let ConstGenericParam {
                                name, ty, default, ..
                            } = __cp.as_ref();
                            let cty = match self.resolve_type(ty, imp_mod, Some(parent_ty)) {
                                Ok(c) => c,
                                Err(_) => {
                                    fn_args_ok = false;
                                    break;
                                }
                            };
                            let resolved = match ty_args.get(ti) {
                                Some(ga @ GenericArg::Const(_)) => {
                                    ti += 1;
                                    self.eval_generic_const_arg(ga, cty, mod_id, self_ty, expr.span)
                                        .ok()
                                }
                                None => default.as_ref().and_then(|de| {
                                    self.eval_const_expr(de, Some(cty), imp_mod, Some(parent_ty))
                                        .ok()
                                        .and_then(|(cv, _)| cv.as_i128())
                                }),
                                _ => None,
                            };
                            if let Some(val) = resolved {
                                impl_subst.consts.insert(name.clone(), (val, cty));
                                mono_args.push(crate::rust::sema::generics::MonoArg::Const(val));
                            } else {
                                fn_args_ok = false;
                                break;
                            }
                        }
                    }
                }
            }
            if fn_args_ok {
                let fid = self.instantiate_mono_fn(
                    crate::rust::sema::generics::MonoFnKey::ImplMethod {
                        impl_idx,
                        method_name: segs.last().unwrap().clone(),
                    },
                    mono_args,
                    imp_mod,
                    imp_file,
                    Some(parent_ty),
                    &fdecl,
                    &fattrs,
                    impl_subst,
                    expr.span,
                )?;
                let f = &self.fn_sigs[fid.0 as usize];
                let fp_ty = self.types.intern_fn_ptr(FnPtrType {
                    params: f.params.clone(),
                    ret: f.ret,
                    is_c_abi: f.is_c_abi,
                    is_variadic: false,
                });
                return Ok((ConstVal::FnRef(fid), fp_ty));
            }
        }
        // Trait associated function referenced as a function pointer in const/static
        // context (e.g. `A::relative_path`, `A::url` inside `const fn erase<A: ArtifactId>`).
        if segs.len() >= 2
            && let Some(parent_ty) =
                self.resolve_type_path_or_assoc(&segs[..segs.len() - 1], mod_id, self_ty)
        {
            let mname = segs.last().unwrap();
            let bound_tids: Vec<(crate::rust::sema::TraitId, Vec<TypeId>)> = if segs.len() == 2 {
                self.subst_stack
                    .last()
                    .and_then(|s| s.trait_bound_args.get(&segs[0]))
                    .cloned()
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            let found_tm = bound_tids
                .iter()
                .find_map(|(btid, bargs)| {
                    self.find_trait_impl_method_with_trait_args(
                        parent_ty,
                        mname,
                        Some(*btid),
                        bargs,
                    )
                })
                .or_else(|| self.find_trait_impl_method(parent_ty, mname, None));
            if let Some((impl_idx, mut impl_subst, fdecl, fattrs, imp_mod, imp_file)) = found_tm
                && (fdecl.generics.is_empty() || !ty_args.is_empty())
            {
                let impl_generics = self.trait_impls[impl_idx].block.generics.clone();
                let mut mono_args = Vec::with_capacity(impl_generics.len() + fdecl.generics.len());
                for gp in &impl_generics {
                    match gp {
                        GenericParam::Type(__tp) => {
                            let TypeGenericParam { name, .. } = __tp.as_ref();
                            if let Some(&tid) = impl_subst.types.get(name) {
                                mono_args.push(crate::rust::sema::generics::MonoArg::Type(tid));
                            }
                        }
                        GenericParam::Const(__cp) => {
                            let ConstGenericParam { name, .. } = __cp.as_ref();
                            if let Some(&(val, _)) = impl_subst.consts.get(name) {
                                mono_args.push(crate::rust::sema::generics::MonoArg::Const(val));
                            }
                        }
                    }
                }
                let mut fn_args_ok = true;
                if !fdecl.generics.is_empty() {
                    let mut ti = 0usize;
                    for gp in &fdecl.generics {
                        match gp {
                            GenericParam::Type(__tp) => {
                                let TypeGenericParam { name, default, .. } = __tp.as_ref();
                                let resolved = match ty_args.get(ti) {
                                    Some(GenericArg::Type(te)) => {
                                        ti += 1;
                                        self.resolve_type(te, mod_id, self_ty).ok()
                                    }
                                    None => default.as_ref().and_then(|d| {
                                        self.resolve_type(d, imp_mod, Some(parent_ty)).ok()
                                    }),
                                    _ => None,
                                };
                                if let Some(tid) = resolved {
                                    impl_subst.types.insert(name.clone(), tid);
                                    mono_args.push(crate::rust::sema::generics::MonoArg::Type(tid));
                                } else {
                                    fn_args_ok = false;
                                    break;
                                }
                            }
                            GenericParam::Const(__cp) => {
                                let ConstGenericParam {
                                    name, ty, default, ..
                                } = __cp.as_ref();
                                let Ok(cty) = self.resolve_type(ty, imp_mod, Some(parent_ty))
                                else {
                                    fn_args_ok = false;
                                    break;
                                };
                                let resolved = match ty_args.get(ti) {
                                    Some(ga @ GenericArg::Const(_)) => {
                                        ti += 1;
                                        self.eval_generic_const_arg(
                                            ga, cty, mod_id, self_ty, expr.span,
                                        )
                                        .ok()
                                    }
                                    None => default.as_ref().and_then(|de| {
                                        self.eval_const_expr(
                                            de,
                                            Some(cty),
                                            imp_mod,
                                            Some(parent_ty),
                                        )
                                        .ok()
                                        .and_then(|(cv, _)| cv.as_i128())
                                    }),
                                    _ => None,
                                };
                                if let Some(val) = resolved {
                                    impl_subst.consts.insert(name.clone(), (val, cty));
                                    mono_args
                                        .push(crate::rust::sema::generics::MonoArg::Const(val));
                                } else {
                                    fn_args_ok = false;
                                    break;
                                }
                            }
                        }
                    }
                }
                if fn_args_ok {
                    let fid = self.instantiate_mono_fn(
                        crate::rust::sema::generics::MonoFnKey::TraitMethod {
                            impl_idx,
                            method_name: mname.clone(),
                        },
                        mono_args,
                        imp_mod,
                        imp_file,
                        Some(parent_ty),
                        &fdecl,
                        &fattrs,
                        impl_subst,
                        expr.span,
                    )?;
                    let f = &self.fn_sigs[fid.0 as usize];
                    let fp_ty = self.types.intern_fn_ptr(FnPtrType {
                        params: f.params.clone(),
                        ret: f.ret,
                        is_c_abi: f.is_c_abi,
                        is_variadic: false,
                    });
                    return Ok((ConstVal::FnRef(fid), fp_ty));
                }
            }
        }
        // Generic function item referenced as a function pointer in const/static context
        // (e.g. `__arc_waker_clone::<W>`, `write_field_dyn::<T, R, E>`).
        if let Some(gfid) = self.resolve_generic_fn_path(segs, mod_id) {
            let tpl = self.generic_fns[gfid.0 as usize].clone();
            let mut inf_types = alloc::collections::BTreeMap::new();
            let mut inf_consts = alloc::collections::BTreeMap::new();
            for (gp, ga) in tpl.decl.generics.iter().zip(ty_args.iter()) {
                match gp {
                    GenericParam::Type(__tp) => {
                        let TypeGenericParam { name, .. } = __tp.as_ref();
                        if let GenericArg::Type(te) = ga
                            && matches!(te.kind, TypeExprKind::Infer)
                        {
                            continue;
                        }
                        if let Ok(tid) = self.eval_generic_type_arg(ga, mod_id, self_ty, expr.span)
                        {
                            inf_types.insert(name.clone(), tid);
                        }
                    }
                    GenericParam::Const(__cp) => {
                        let ConstGenericParam { name, ty, .. } = __cp.as_ref();
                        if let Ok(cty) = self.resolve_type(ty, tpl.mod_id, None)
                            && let Ok(val) =
                                self.eval_generic_const_arg(ga, cty, mod_id, self_ty, expr.span)
                        {
                            inf_consts.insert(name.clone(), (val, cty));
                        }
                    }
                }
            }
            if let Some(exp) = expected_ty
                && let TypeKind::FnPtr(fp) = self.types.get(exp).clone()
            {
                for (p, &pt) in tpl.decl.params.iter().zip(fp.params.iter()) {
                    if let FnParam::Typed { ty, .. } = p {
                        self.unify_type_expr(
                            ty,
                            pt,
                            &tpl.decl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            tpl.mod_id,
                            None,
                        );
                    }
                }
                if let Some(ret_te) = &tpl.decl.ret {
                    self.unify_type_expr(
                        ret_te,
                        fp.ret,
                        &tpl.decl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl.mod_id,
                        None,
                    );
                }
            }
            let mut fn_subst = crate::rust::sema::generics::SubstEnv::default();
            let mut mono_args = Vec::with_capacity(tpl.decl.generics.len());
            let mut all_bound = true;
            for gp in &tpl.decl.generics {
                match gp {
                    GenericParam::Type(__tp) => {
                        let TypeGenericParam { name, default, .. } = __tp.as_ref();
                        if let Some(&tid) = inf_types.get(name) {
                            fn_subst.types.insert(name.clone(), tid);
                            mono_args.push(crate::rust::sema::generics::MonoArg::Type(tid));
                        } else if let Some(dte) = default {
                            self.push_subst(fn_subst.clone());
                            let r = self.resolve_type(dte, tpl.mod_id, None);
                            self.pop_subst();
                            if let Ok(tid) = r {
                                fn_subst.types.insert(name.clone(), tid);
                                mono_args.push(crate::rust::sema::generics::MonoArg::Type(tid));
                            } else {
                                all_bound = false;
                                break;
                            }
                        } else {
                            all_bound = false;
                            break;
                        }
                    }
                    GenericParam::Const(__cp) => {
                        let ConstGenericParam { name, .. } = __cp.as_ref();
                        if let Some(&(val, cty)) = inf_consts.get(name) {
                            fn_subst.consts.insert(name.clone(), (val, cty));
                            mono_args.push(crate::rust::sema::generics::MonoArg::Const(val));
                        } else {
                            all_bound = false;
                            break;
                        }
                    }
                }
            }
            if all_bound {
                self.bind_generic_trait_bound_args(
                    &tpl.decl.generics,
                    tpl.mod_id,
                    None,
                    &mut fn_subst,
                );
            }
            if all_bound
                && let Ok(fid) = self.instantiate_mono_fn(
                    crate::rust::sema::generics::MonoFnKey::Free(gfid),
                    mono_args,
                    tpl.mod_id,
                    tpl.file,
                    None,
                    &tpl.decl,
                    &tpl.attrs,
                    fn_subst,
                    expr.span,
                )
            {
                let f = &self.fn_sigs[fid.0 as usize];
                let fp_ty = self.types.intern_fn_ptr(FnPtrType {
                    params: f.params.clone(),
                    ret: f.ret,
                    is_c_abi: f.is_c_abi,
                    is_variadic: false,
                });
                return Ok((ConstVal::FnRef(fid), fp_ty));
            }
        }
        // Associated function on an unspecialized generic type inferred from an
        // expected `fn(...) -> ...` type (e.g. `LazyLock::new(Vec::new)`).
        if segs.len() >= 2
            && let Some(exp) = expected_ty
            && let TypeKind::FnPtr(fp) = self.types.get(exp).clone()
            && let Some(mut gid) = self.resolve_generic_type_path(&segs[..segs.len() - 1], mod_id)
        {
            for _ in 0..8 {
                let tpl = &self.generic_types[gid.0 as usize];
                if let crate::rust::sema::generics::GenericTypeKind::Alias(TypeExpr {
                    kind: TypeExprKind::Path { segs: asegs, .. },
                    ..
                }) = &tpl.kind
                {
                    let amod = tpl.mod_id;
                    let asegs = asegs.clone();
                    if let Some(next_gid) = self.resolve_generic_type_path(&asegs, amod) {
                        gid = next_gid;
                        continue;
                    }
                }
                break;
            }
            let mut parent_ty = None;
            for cand in core::iter::once(fp.ret).chain(fp.params.iter().copied()) {
                let base = self.types.deref_inner(cand).unwrap_or(cand);
                if self
                    .mono_type_origin
                    .get(&base)
                    .is_some_and(|(og, _)| *og == gid)
                {
                    parent_ty = Some(base);
                    break;
                }
            }
            if let Some(parent_ty) = parent_ty
                && let Some((impl_idx, mut impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
                    self.find_generic_impl_method(parent_ty, segs.last().unwrap())
            {
                let impl_generics = self.generic_impls[impl_idx].block.generics.clone();
                let mut mono_args = Vec::with_capacity(impl_generics.len() + fdecl.generics.len());
                let mut all_ok = true;
                for gp in &impl_generics {
                    match gp {
                        GenericParam::Type(__tp) => {
                            let TypeGenericParam { name, .. } = __tp.as_ref();
                            if let Some(&tid) = impl_subst.types.get(name) {
                                mono_args.push(crate::rust::sema::generics::MonoArg::Type(tid));
                            } else {
                                all_ok = false;
                            }
                        }
                        GenericParam::Const(__cp) => {
                            let ConstGenericParam { name, .. } = __cp.as_ref();
                            if let Some(&(val, _)) = impl_subst.consts.get(name) {
                                mono_args.push(crate::rust::sema::generics::MonoArg::Const(val));
                            } else {
                                all_ok = false;
                            }
                        }
                    }
                }
                if all_ok && !fdecl.generics.is_empty() {
                    let mut inf_types = impl_subst.types.clone();
                    let mut inf_consts = impl_subst.consts.clone();
                    for (p, &pt) in fdecl.params.iter().zip(fp.params.iter()) {
                        if let FnParam::Typed { ty, .. } = p {
                            self.unify_type_expr(
                                ty,
                                pt,
                                &fdecl.generics,
                                &mut inf_types,
                                &mut inf_consts,
                                imp_mod,
                                Some(parent_ty),
                            );
                        }
                    }
                    if let Some(ret_te) = &fdecl.ret {
                        self.unify_type_expr(
                            ret_te,
                            fp.ret,
                            &fdecl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            imp_mod,
                            Some(parent_ty),
                        );
                    }
                    for gp in &fdecl.generics {
                        match gp {
                            GenericParam::Type(__tp) => {
                                let TypeGenericParam { name, .. } = __tp.as_ref();
                                if let Some(&tid) = inf_types.get(name) {
                                    impl_subst.types.insert(name.clone(), tid);
                                    mono_args.push(crate::rust::sema::generics::MonoArg::Type(tid));
                                } else {
                                    all_ok = false;
                                    break;
                                }
                            }
                            GenericParam::Const(__cp) => {
                                let ConstGenericParam { name, .. } = __cp.as_ref();
                                if let Some(&(val, cty)) = inf_consts.get(name) {
                                    impl_subst.consts.insert(name.clone(), (val, cty));
                                    mono_args
                                        .push(crate::rust::sema::generics::MonoArg::Const(val));
                                } else {
                                    all_ok = false;
                                    break;
                                }
                            }
                        }
                    }
                }
                if all_ok
                    && let Ok(fid) = self.instantiate_mono_fn(
                        crate::rust::sema::generics::MonoFnKey::ImplMethod {
                            impl_idx,
                            method_name: segs.last().unwrap().clone(),
                        },
                        mono_args,
                        imp_mod,
                        imp_file,
                        Some(parent_ty),
                        &fdecl,
                        &fattrs,
                        impl_subst,
                        expr.span,
                    )
                {
                    let f = &self.fn_sigs[fid.0 as usize];
                    let fp_ty = self.types.intern_fn_ptr(FnPtrType {
                        params: f.params.clone(),
                        ret: f.ret,
                        is_c_abi: f.is_c_abi,
                        is_variadic: false,
                    });
                    return Ok((ConstVal::FnRef(fid), fp_ty));
                }
            }
        }
        Err(RustError::new(
            Phase::Sema,
            expr.span,
            format!("cannot evaluate `{}` in constant context", segs.join("::")),
        ))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn eval_const_qualified_path_expr(
        &mut self,
        expr: &Expr,
        qself: &TypeExpr,
        trait_path: &Option<Vec<String>>,
        trait_args: &[GenericArg],
        item: &str,
        expected_ty: Option<TypeId>,
        mod_id: usize,
        self_ty: Option<TypeId>,
    ) -> Result<(ConstVal, TypeId), RustError> {
        let concrete = self.resolve_type(qself, mod_id, self_ty)?;
        let req_trait = trait_path
            .as_ref()
            .and_then(|tp| self.resolve_trait_path(tp, mod_id));
        let mut resolved_targs = Vec::new();
        for ga in trait_args {
            if let GenericArg::Type(te) = ga
                && let Ok(t) = self.resolve_type(te, mod_id, self_ty)
            {
                resolved_targs.push(t);
            }
        }
        if req_trait.is_none()
            && resolved_targs.is_empty()
            && let Some(ty_hints) = self
                .subst_stack
                .last()
                .and_then(|s| s.ty_trait_bound_args.get(&concrete))
                .cloned()
        {
            for (btid, bargs) in ty_hints {
                if let Some(cv) = self.resolve_trait_assoc_const_with_args(
                    concrete,
                    Some(btid),
                    &bargs,
                    item,
                    expected_ty,
                ) {
                    return Ok(cv);
                }
            }
        }
        if let Some(cv) = self.resolve_trait_assoc_const_with_args(
            concrete,
            req_trait,
            &resolved_targs,
            item,
            expected_ty,
        ) {
            return Ok(cv);
        }
        if let Some((impl_idx, impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
            self.find_trait_impl_method_with_trait_args(concrete, item, req_trait, &resolved_targs)
            && fdecl.generics.is_empty()
        {
            let impl_generics = self.trait_impls[impl_idx].block.generics.clone();
            let mut mono_args = Vec::with_capacity(impl_generics.len());
            for gp in &impl_generics {
                match gp {
                    GenericParam::Type(__tp) => {
                        let TypeGenericParam { name, .. } = __tp.as_ref();
                        if let Some(&tid) = impl_subst.types.get(name) {
                            mono_args.push(crate::rust::sema::generics::MonoArg::Type(tid));
                        }
                    }
                    GenericParam::Const(__cp) => {
                        let ConstGenericParam { name, .. } = __cp.as_ref();
                        if let Some(&(val, _)) = impl_subst.consts.get(name) {
                            mono_args.push(crate::rust::sema::generics::MonoArg::Const(val));
                        }
                    }
                }
            }
            let fid = self.instantiate_mono_fn(
                crate::rust::sema::generics::MonoFnKey::TraitMethod {
                    impl_idx,
                    method_name: String::from(item),
                },
                mono_args,
                imp_mod,
                imp_file,
                Some(concrete),
                &fdecl,
                &fattrs,
                impl_subst,
                expr.span,
            )?;
            let f = &self.fn_sigs[fid.0 as usize];
            let fp_ty = self.types.intern_fn_ptr(FnPtrType {
                params: f.params.clone(),
                ret: f.ret,
                is_c_abi: f.is_c_abi,
                is_variadic: false,
            });
            return Ok((ConstVal::FnRef(fid), fp_ty));
        }
        Err(RustError::new(
            Phase::Sema,
            expr.span,
            format!(
                "cannot evaluate qualified path `{}::{item}` in constant context",
                self.types.type_name(concrete)
            ),
        ))
    }

    /// On-demand evaluation of a pending module `const` (needed when enum discriminants
    /// reference module consts before the main `resolve_consts` pass runs, e.g. `flate2`).
    pub(super) fn try_eval_pending_const_path(
        &mut self,
        segs: &[String],
        mod_id: usize,
    ) -> Option<(ConstVal, TypeId)> {
        if segs.is_empty() || self.const_env.len() >= super::super::MAX_CONST_DEPTH {
            return None;
        }
        let name = segs.last()?.as_str();
        let mut search_mods: Vec<usize> = Vec::new();
        if segs.len() == 1 {
            let mut cur = Some(mod_id);
            while let Some(m) = cur {
                search_mods.push(m);
                cur = self.modules[m].parent;
            }
        } else {
            let target_mod = self.resolve_module_path(&segs[..segs.len() - 1], mod_id)?;
            search_mods.push(target_mod);
            for &sub in self.modules[target_mod].submodules.values() {
                search_mods.push(sub);
            }
        }
        let found = self.pending_consts.iter().find(|pc| {
            pc.self_ty.is_none() && pc.decl.name == name && search_mods.contains(&pc.mod_id)
        })?;
        let pc_mod = found.mod_id;
        let pc_decl = found.decl.clone();
        let cty = self.resolve_type(&pc_decl.ty, pc_mod, None).ok()?;
        self.const_env.push(BTreeMap::new());
        let eval_res = self.eval_const_expr(&pc_decl.init, Some(cty), pc_mod, None);
        self.pop_const_frame();
        let (cv, _) = eval_res.ok()?;
        self.modules[pc_mod]
            .consts
            .insert(pc_decl.name.clone(), (cv.clone(), cty));
        Some((cv, cty))
    }

    pub(super) fn pending_const_array_len(
        &mut self,
        segs: &[String],
        mod_id: usize,
    ) -> Option<u64> {
        if segs.is_empty() || self.pending_consts.is_empty() {
            return None;
        }
        let name = segs.last()?.as_str();
        let mut search_mods: Vec<usize> = Vec::new();
        if segs.len() == 1 {
            let mut cur = Some(mod_id);
            while let Some(m) = cur {
                search_mods.push(m);
                cur = self.modules[m].parent;
            }
        } else {
            let target_mod = self.resolve_module_path(&segs[..segs.len() - 1], mod_id)?;
            search_mods.push(target_mod);
            for &sub in self.modules[target_mod].submodules.values() {
                search_mods.push(sub);
            }
        }
        let found = self.pending_consts.iter().find(|pc| {
            pc.self_ty.is_none() && pc.decl.name == name && search_mods.contains(&pc.mod_id)
        })?;
        let pc_mod = found.mod_id;
        let init = found.decl.init.clone();
        let inner = match &init.kind {
            ExprKind::Unary {
                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                expr,
            } => expr.as_ref(),
            _ => &init,
        };
        match &inner.kind {
            ExprKind::Array(elems) => Some(elems.len() as u64),
            ExprKind::ArrayRepeat { count, .. } => {
                let (v, _) = self
                    .eval_const_expr(count, Some(TY_USIZE), pc_mod, None)
                    .ok()?;
                match v {
                    ConstVal::Int(n) if n >= 0 => Some(n as u64),
                    _ => None,
                }
            }
            ExprKind::StrLit(s) => Some(s.len() as u64),
            ExprKind::ByteStrLit(b) => Some(b.len() as u64),
            _ => None,
        }
    }

    pub(super) fn resolve_borrowed_const_path(
        &self,
        segs: &[String],
        mod_id: usize,
        self_ty: Option<TypeId>,
    ) -> Option<(&ConstVal, TypeId)> {
        if segs.len() == 1
            && let Some(hit) = self
                .const_env
                .iter()
                .rev()
                .find_map(|f| f.get(&segs[0]).map(|(v, t)| (v, *t)))
        {
            return Some(hit);
        }
        if let Some(hit) = self.resolve_const_path_ref(segs, mod_id, self_ty) {
            return Some(hit);
        }
        let (gid, gty) = self.resolve_static_path(segs, mod_id)?;
        let v = self.static_vals.get(&gid)?;
        Some((v, gty))
    }

    /// Zero-clone projection for `base.f1.f2` and `TABLE[i].f1.f2` on borrowed
    /// local, `const`, or `static` aggregates/arrays/slices, decoding only the
    /// final leaf field instead of allocating and dropping intermediate structs.
    pub(super) fn try_eval_const_field_borrowed(
        &mut self,
        base: &Expr,
        field: &FieldName,
        mod_id: usize,
        self_ty: Option<TypeId>,
        span: crate::rust::Span,
    ) -> Result<Option<(ConstVal, TypeId)>, RustError> {
        let mut fields: Vec<&FieldName> = alloc::vec![field];
        let mut cur = base;
        while let ExprKind::Field {
            base: inner,
            field: f,
        } = &cur.kind
        {
            fields.push(f);
            cur = inner;
        }
        // Resolve the root `(bytes, relocs, base_off, root_ty)` without cloning.
        let (arr_idx, root_segs): (Option<usize>, &[String]) = match &cur.kind {
            ExprKind::Path { segs, args: __pa } if __pa.ty_args().is_empty() => {
                (None, segs.as_slice())
            }
            ExprKind::Index {
                base: arr_expr,
                index,
            } => {
                let ExprKind::Path { segs, args: __pa } = &arr_expr.kind else {
                    return Ok(None);
                };
                let ty_args = __pa.ty_args();
                if !ty_args.is_empty() {
                    return Ok(None);
                }
                let (iv, _) = self.eval_const_expr(index, Some(TY_USIZE), mod_id, self_ty)?;
                let idx = iv.as_i128().unwrap_or(-1);
                if idx < 0 {
                    return Err(RustError::new(
                        Phase::Sema,
                        index.span,
                        "negative index in constant expression",
                    ));
                }
                (Some(idx as usize), segs.as_slice())
            }
            _ => return Ok(None),
        };
        let Some((mut bv_ref, mut bty)) =
            self.resolve_borrowed_const_path(root_segs, mod_id, self_ty)
        else {
            return Ok(None);
        };
        // Follow thin `LocalRef` indirections without cloning.
        let mut depth = 0;
        while let ConstVal::LocalRef { frame, name, .. } = bv_ref {
            if depth >= 8 || self.types.is_fat_ptr(bty) {
                return Ok(None);
            }
            depth += 1;
            let Some((lv, lty)) = self.const_env.get(*frame).and_then(|f| f.get(name)) else {
                return Ok(None);
            };
            bv_ref = lv;
            bty = *lty;
        }
        let (bytes, relocs, mut total_off, mut cur_ty): (&[u8], &[HirReloc], usize, TypeId) =
            if let Some(idx) = arr_idx {
                let inner_ty = match self.types.get(bty) {
                    TypeKind::Ref { inner, .. } => *inner,
                    _ => bty,
                };
                match self.types.get(inner_ty) {
                    TypeKind::Slice(et) => {
                        let et = *et;
                        let ConstVal::Aggregate { bytes, relocs } = bv_ref else {
                            return Ok(None);
                        };
                        if bytes.len() < 16 {
                            return Ok(None);
                        }
                        let mut lb = [0u8; 8];
                        lb.copy_from_slice(&bytes[8..16]);
                        let len = u64::from_le_bytes(lb) as usize;
                        let Some(HirReloc::Bytes {
                            bytes: rb,
                            addend,
                            sub_relocs,
                            ..
                        }) = relocs.first()
                        else {
                            return Ok(None);
                        };
                        let esz = self.types.size_of(et) as usize;
                        let base_off = (*addend).max(0) as usize;
                        let elem_off = base_off + idx * esz;
                        if idx >= len || elem_off + esz > rb.len() {
                            return Err(RustError::new(
                                Phase::Sema,
                                span,
                                "slice index out of bounds in constant",
                            ));
                        }
                        (rb.as_slice(), sub_relocs.as_slice(), elem_off, et)
                    }
                    TypeKind::Array { elem, len } => {
                        if matches!(
                            self.types.get(bty),
                            TypeKind::Ref { .. } | TypeKind::Ptr { .. }
                        ) {
                            return Ok(None);
                        }
                        let elem = *elem;
                        let len = *len as usize;
                        let ConstVal::Aggregate { bytes, relocs } = bv_ref else {
                            return Ok(None);
                        };
                        let esz = self.types.size_of(elem) as usize;
                        if idx >= len || (idx + 1) * esz > bytes.len() {
                            return Err(RustError::new(
                                Phase::Sema,
                                span,
                                "array index out of bounds in constant",
                            ));
                        }
                        (bytes.as_slice(), relocs.as_slice(), idx * esz, elem)
                    }
                    _ => return Ok(None),
                }
            } else if let TypeKind::Ref { inner, .. } | TypeKind::Ptr { inner, .. } =
                self.types.get(bty)
            {
                let inner = *inner;
                if self.types.is_fat_ptr(bty) {
                    return Ok(None);
                }
                let ConstVal::Aggregate { relocs, .. } = bv_ref else {
                    return Ok(None);
                };
                let Some(HirReloc::Bytes {
                    bytes: rb,
                    addend,
                    sub_relocs,
                    ..
                }) = relocs.first()
                else {
                    return Ok(None);
                };
                (
                    rb.as_slice(),
                    sub_relocs.as_slice(),
                    (*addend).max(0) as usize,
                    inner,
                )
            } else {
                let ConstVal::Aggregate { bytes, relocs } = bv_ref else {
                    return Ok(None);
                };
                (bytes.as_slice(), relocs.as_slice(), 0usize, bty)
            };
        for f in fields.iter().rev() {
            match self.types.get(cur_ty) {
                TypeKind::Struct(st) => {
                    let fi = match f {
                        FieldName::Named(n) => st.fields.iter().find(|fi| fi.name == *n),
                        FieldName::Index(i) => {
                            let s = format!("{i}");
                            st.fields.iter().find(|fi| fi.name == s)
                        }
                    };
                    let Some(fi) = fi else {
                        return Ok(None);
                    };
                    total_off += fi.offset as usize;
                    cur_ty = fi.ty;
                }
                TypeKind::Union(ut) => {
                    let FieldName::Named(n) = f else {
                        return Ok(None);
                    };
                    let Some(fi) = ut.fields.iter().find(|fi| fi.name == *n) else {
                        return Ok(None);
                    };
                    cur_ty = fi.ty;
                }
                TypeKind::Tuple(tt) => {
                    let FieldName::Index(i) = f else {
                        return Ok(None);
                    };
                    let idx = *i as usize;
                    if idx >= tt.elems.len() {
                        return Ok(None);
                    }
                    total_off += tt.offsets[idx] as usize;
                    cur_ty = tt.elems[idx];
                }
                _ => return Ok(None),
            }
        }
        let fv = decode_const_val(&self.types, cur_ty, total_off, bytes, relocs);
        Ok(Some((fv, cur_ty)))
    }
}
