//! Bidirectional hint inference for locals, collections, channels, destructuring, and closures.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::RustError;
use crate::rust::sema::generics::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::BodyChecker;
use super::ast_util::{
    expr_mentions_ident, is_dotdot_expr, is_untyped_float_expr, is_untyped_int_expr, is_var_path,
    pat_binds_name, stmts_have_var_and_method, type_expr_has_infer,
};

impl<'a> BodyChecker<'a> {
    pub(in crate::rust::sema) fn resolve_partial_type_expr(
        &mut self,
        te: &TypeExpr,
        actual: TypeId,
    ) -> Result<TypeId, RustError> {
        match &te.kind {
            TypeExprKind::Infer => Ok(actual),
            TypeExprKind::Ref { mutable, inner } => match self.sema.types.get(actual).clone() {
                TypeKind::Ref { inner: act_in, .. } => {
                    let elem_ty = match (&inner.kind, self.sema.types.get(act_in).clone()) {
                        (TypeExprKind::Slice(sl_el), TypeKind::Array { elem, .. }) => {
                            let el = self.resolve_partial_type_expr(sl_el, elem)?;
                            self.sema.types.intern_slice(el)
                        }
                        (TypeExprKind::Slice(sl_el), TypeKind::Slice(elem)) => {
                            let el = self.resolve_partial_type_expr(sl_el, elem)?;
                            self.sema.types.intern_slice(el)
                        }
                        (TypeExprKind::Slice(sl_el), TypeKind::Ref { inner: r_in, .. })
                            if matches!(
                                self.sema.types.get(r_in),
                                TypeKind::Slice(_) | TypeKind::Array { .. }
                            ) =>
                        {
                            let elem = match *self.sema.types.get(r_in) {
                                TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => e,
                                _ => unreachable!(),
                            };
                            let el = self.resolve_partial_type_expr(sl_el, elem)?;
                            self.sema.types.intern_slice(el)
                        }
                        (TypeExprKind::Slice(sl_el), _)
                            if self.sema.vec_elem_ty(act_in).is_some() =>
                        {
                            let elem = self.sema.vec_elem_ty(act_in).unwrap();
                            let el = self.resolve_partial_type_expr(sl_el, elem)?;
                            self.sema.types.intern_slice(el)
                        }
                        _ => match self.resolve_partial_type_expr(inner, act_in) {
                            Ok(t) => t,
                            Err(first_err) => {
                                let deref_tid = self.sema.core_trait_id("ops", "Deref");
                                let mut cur = act_in;
                                let mut resolved = None;
                                for _ in 0..4 {
                                    let next = self
                                        .sema
                                        .box_inner_ty(cur)
                                        .or_else(|| self.sema.rc_inner_ty(cur))
                                        .or_else(|| {
                                            deref_tid.and_then(|dtid| {
                                                self.sema.resolve_assoc_type(
                                                    cur,
                                                    Some(dtid),
                                                    "Target",
                                                )
                                            })
                                        });
                                    let Some(nt) = next else {
                                        break;
                                    };
                                    if nt == cur {
                                        break;
                                    }
                                    cur = nt;
                                    if let Ok(t) = self.resolve_partial_type_expr(inner, cur) {
                                        resolved = Some(t);
                                        break;
                                    }
                                }
                                match resolved {
                                    Some(t) => t,
                                    None => return Err(first_err),
                                }
                            }
                        },
                    };
                    Ok(self.sema.types.intern_ref(*mutable, elem_ty))
                }
                _ => {
                    let elem_ty = self.resolve_partial_type_expr(inner, actual)?;
                    Ok(self.sema.types.intern_ref(*mutable, elem_ty))
                }
            },
            TypeExprKind::Ptr { mutable, inner } => {
                let inner_act = self.sema.types.deref_inner(actual).unwrap_or(actual);
                let elem_ty = match (&inner.kind, self.sema.types.get(inner_act).clone()) {
                    (TypeExprKind::Slice(sl_el), TypeKind::Array { elem, .. }) => {
                        let el = self.resolve_partial_type_expr(sl_el, elem)?;
                        self.sema.types.intern_slice(el)
                    }
                    (TypeExprKind::Slice(sl_el), TypeKind::Slice(elem)) => {
                        let el = self.resolve_partial_type_expr(sl_el, elem)?;
                        self.sema.types.intern_slice(el)
                    }
                    _ => self.resolve_partial_type_expr(inner, inner_act)?,
                };
                Ok(self.sema.types.intern_ptr(*mutable, elem_ty))
            }
            TypeExprKind::Slice(el) => {
                let act_el = match self.sema.types.get(actual).clone() {
                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => e,
                    _ => actual,
                };
                let resolved_el = self.resolve_partial_type_expr(el, act_el)?;
                Ok(self.sema.types.intern_slice(resolved_el))
            }
            TypeExprKind::Array(el, len_expr) => {
                let (act_el, act_len) = match self.sema.types.get(actual).clone() {
                    TypeKind::Array { elem, len } => (elem, len),
                    TypeKind::Slice(elem) => (elem, 0),
                    TypeKind::Ref { inner, .. } => match self.sema.types.get(inner).clone() {
                        TypeKind::Array { elem, len } => (elem, len),
                        TypeKind::Slice(elem) => (elem, 0),
                        _ => (actual, 0),
                    },
                    _ => (actual, 0),
                };
                let resolved_el = self.resolve_partial_type_expr(el, act_el)?;
                let len = if matches!(len_expr.kind, ExprKind::Path { ref segs, .. } if segs.as_slice() == ["_"])
                {
                    act_len
                } else {
                    let (cv, _) = self.sema.eval_const_expr(
                        len_expr,
                        Some(TY_USIZE),
                        self.mod_id,
                        self.self_ty,
                    )?;
                    cv.as_i128().unwrap_or(act_len as i128) as u64
                };
                Ok(self.sema.types.intern_array(resolved_el, len))
            }
            TypeExprKind::Tuple(es) => {
                if let TypeKind::Tuple(tt) = self.sema.types.get(actual).clone()
                    && tt.elems.len() == es.len()
                {
                    let mut out = Vec::with_capacity(es.len());
                    for (e, &ae) in es.iter().zip(tt.elems.iter()) {
                        out.push(self.resolve_partial_type_expr(e, ae)?);
                    }
                    return Ok(self.sema.types.intern_tuple(out));
                }
                self.sema.resolve_type(te, self.mod_id, self.self_ty)
            }
            TypeExprKind::Path { segs, args } if !args.is_empty() => {
                if let Some(raw_gid) = self.sema.resolve_generic_type_path(segs, self.mod_id) {
                    let gid = self.unwrap_generic_type_alias(raw_gid);
                    if let Some((og, orig_margs)) = self.sema.mono_type_origin.get(&actual).cloned()
                        && og == gid
                    {
                        let tpl_len = self.sema.generic_types[gid.0 as usize].generics.len();
                        if args.len() <= orig_margs.len() && raw_gid == gid {
                            let mut merged = orig_margs.clone();
                            let mut changed = false;
                            for (i, ga) in args.iter().enumerate() {
                                if let (GenericArg::Type(ate), &MonoArg::Type(at)) =
                                    (ga, &merged[i])
                                    && !matches!(ate.kind, TypeExprKind::Infer)
                                {
                                    let resolved_arg = self.resolve_partial_type_expr(ate, at)?;
                                    if resolved_arg != at {
                                        merged[i] = MonoArg::Type(resolved_arg);
                                        changed = true;
                                    }
                                }
                            }
                            if changed && merged.len() == tpl_len {
                                return self
                                    .sema
                                    .instantiate_generic_type_mono(gid, merged, te.span);
                            }
                        }
                        return Ok(actual);
                    }
                }
                self.sema.resolve_type(te, self.mod_id, self.self_ty)
            }
            TypeExprKind::FnPtr {
                params,
                ret,
                abi,
                is_variadic,
            } => {
                let sig_opt = if let Some(cinfo) = self.sema.closures.get(&actual) {
                    Some((cinfo.params.clone(), cinfo.ret))
                } else {
                    match self.sema.types.get(actual).clone() {
                        TypeKind::FnPtr(fp) => Some((fp.params, fp.ret)),
                        TypeKind::DynTrait(dt) => dt.fn_sig,
                        _ => None,
                    }
                };
                if let Some((act_params, act_ret)) = sig_opt
                    && act_params.len() == params.len()
                {
                    let mut out_p = Vec::with_capacity(params.len());
                    for (p, &ap) in params.iter().zip(act_params.iter()) {
                        out_p.push(self.resolve_partial_type_expr(p, ap)?);
                    }
                    let out_r = match ret {
                        Some(r) => self.resolve_partial_type_expr(r, act_ret)?,
                        None => TY_UNIT,
                    };
                    return Ok(self.sema.types.intern_fn_ptr(FnPtrType {
                        params: out_p,
                        ret: out_r,
                        is_c_abi: abi.as_deref().is_some_and(|a| {
                            matches!(a, "C" | "C-unwind" | "system" | "system-unwind")
                        }),
                        is_variadic: *is_variadic,
                    }));
                }
                self.sema.resolve_type(te, self.mod_id, self.self_ty)
            }
            TypeExprKind::DynTrait {
                path,
                fn_bound: Some(fb),
                ..
            } => {
                let sig_opt = if let Some(cinfo) = self.sema.closures.get(&actual) {
                    Some((cinfo.params.clone(), cinfo.ret))
                } else {
                    match self.sema.types.get(actual).clone() {
                        TypeKind::FnPtr(fp) => Some((fp.params, fp.ret)),
                        TypeKind::DynTrait(dt) => dt.fn_sig,
                        _ => None,
                    }
                };
                if let Some((act_params, act_ret)) = sig_opt
                    && act_params.len() == fb.params.len()
                {
                    let mut out_p = Vec::with_capacity(fb.params.len());
                    for (p, &ap) in fb.params.iter().zip(act_params.iter()) {
                        out_p.push(self.resolve_partial_type_expr(p, ap)?);
                    }
                    let out_r = match &fb.ret {
                        Some(r) => self.resolve_partial_type_expr(r, act_ret)?,
                        None => TY_UNIT,
                    };
                    return Ok(self.sema.types.intern_dyn_trait(DynTraitType {
                        trait_id: usize::MAX,
                        name: path.join("::"),
                        type_args: Vec::new(),
                        assoc_bindings: Vec::new(),
                        fn_sig: Some((out_p, out_r)),
                    }));
                }
                self.sema.resolve_type(te, self.mod_id, self.self_ty)
            }
            TypeExprKind::DynTrait {
                path,
                args,
                assoc_bindings,
                fn_bound: None,
            } => {
                let tid_opt = self.sema.resolve_trait_path(path, self.mod_id);
                let trait_id = tid_opt.map(|tid| tid.0 as usize).unwrap_or(usize::MAX - 1);
                let mut type_args = Vec::new();
                for (i, ga) in args.iter().enumerate() {
                    if let GenericArg::Type(ate) = ga {
                        let act_arg = match self.sema.types.get(actual).clone() {
                            TypeKind::DynTrait(dt) => dt.type_args.get(i).copied(),
                            _ => None,
                        };
                        let resolved = if let Some(aa) = act_arg {
                            self.resolve_partial_type_expr(ate, aa)?
                        } else {
                            self.sema.resolve_type(ate, self.mod_id, self.self_ty)?
                        };
                        type_args.push(resolved);
                    }
                }
                let mut resolved_assoc = Vec::with_capacity(assoc_bindings.len());
                let mut all_assoc_ok = true;
                for (aname, ate) in assoc_bindings {
                    let act_assoc = match self.sema.types.get(actual).clone() {
                        TypeKind::DynTrait(dt) => dt
                            .assoc_bindings
                            .iter()
                            .find(|(n, _)| n == aname)
                            .map(|(_, t)| *t),
                        _ => self.sema.resolve_assoc_type(actual, tid_opt, aname),
                    };
                    if let Some(aa) = act_assoc {
                        let rt = self.resolve_partial_type_expr(ate, aa)?;
                        resolved_assoc.push((aname.clone(), rt));
                    } else if !type_expr_has_infer(ate) {
                        let rt = self.sema.resolve_type(ate, self.mod_id, self.self_ty)?;
                        resolved_assoc.push((aname.clone(), rt));
                    } else {
                        all_assoc_ok = false;
                        break;
                    }
                }
                if all_assoc_ok {
                    return Ok(self.sema.types.intern_dyn_trait(DynTraitType {
                        trait_id,
                        name: path.join("::"),
                        type_args,
                        assoc_bindings: resolved_assoc,
                        fn_sig: None,
                    }));
                }
                self.sema.resolve_type(te, self.mod_id, self.self_ty)
            }
            _ => self.sema.resolve_type(te, self.mod_id, self.self_ty),
        }
    }

    pub(super) fn partial_type_seed_hint(
        &mut self,
        te: &TypeExpr,
        fallback: Option<TypeId>,
    ) -> Option<TypeId> {
        if !type_expr_has_infer(te) {
            return self.sema.resolve_type(te, self.mod_id, self.self_ty).ok();
        }
        fallback
    }

    pub(super) fn infer_partial_collection_block_hint(
        &mut self,
        pt: &TypeExpr,
        init: &Expr,
    ) -> Option<TypeId> {
        let TypeExprKind::Path { segs, args } = &pt.kind else {
            return None;
        };
        if matches!(
            init.kind,
            ExprKind::If { .. } | ExprKind::IfLet { .. } | ExprKind::Match { .. }
        ) && args.len() == 1
            && matches!(&args[0], GenericArg::Type(te) if type_expr_has_infer(te))
            && let Some(raw_gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
        {
            // Infer `let attrs: Vec<_> = if cond { a.iter().map(...).collect() } else { ... };`
            // by extracting the `Iterator::Item` type from any branch ending in `.collect()`.
            fn find_collect_recv(e: &Expr) -> Option<&Expr> {
                match &e.kind {
                    ExprKind::MethodCall {
                        receiver,
                        method,
                        args,
                        ty_args,
                    } if method == "collect" && args.is_empty() && ty_args.is_empty() => {
                        Some(receiver)
                    }
                    ExprKind::Block { block, .. } => {
                        block.tail.as_deref().and_then(find_collect_recv)
                    }
                    ExprKind::If {
                        then_blk,
                        else_expr,
                        ..
                    }
                    | ExprKind::IfLet {
                        then_blk,
                        else_expr,
                        ..
                    } => then_blk
                        .tail
                        .as_deref()
                        .and_then(find_collect_recv)
                        .or_else(|| else_expr.as_deref().and_then(find_collect_recv)),
                    ExprKind::Match { arms, .. } => {
                        arms.iter().find_map(|a| find_collect_recv(&a.body))
                    }
                    _ => None,
                }
            }
            if let Some(recv) = find_collect_recv(init)
                && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
            {
                let item_ty_opt = self
                    .quick_infer_expr_ty(recv)
                    .and_then(|iter_ty| {
                        self.sema
                            .resolve_assoc_type(iter_ty, Some(iter_tid), "Item")
                    })
                    .or_else(|| {
                        let ExprKind::MethodCall {
                            receiver: map_base,
                            method: mm,
                            args: margs,
                            ..
                        } = &recv.kind
                        else {
                            return None;
                        };
                        if mm != "map" || margs.len() != 1 {
                            return None;
                        }
                        let ExprKind::Closure {
                            params: cparams,
                            body: cbody,
                            ..
                        } = &margs[0].kind
                        else {
                            return None;
                        };
                        if cparams.len() != 1 {
                            return None;
                        }
                        let base_iter = self.quick_infer_expr_ty(map_base)?;
                        let base_item =
                            self.sema
                                .resolve_assoc_type(base_iter, Some(iter_tid), "Item")?;
                        let mark = self.hint_env.len();
                        self.push_pat_hint_bindings(&cparams[0].pat, base_item, "");
                        let out = self.quick_infer_expr_ty(cbody);
                        self.hint_env.truncate(mark);
                        out
                    });
                if let Some(item_ty) = item_ty_opt
                    && !self.sema.types.is_unsized(item_ty)
                {
                    let gid = self.unwrap_generic_type_alias(raw_gid);
                    if let Ok(cty) = self.sema.instantiate_generic_type_mono(
                        gid,
                        vec![MonoArg::Type(item_ty)],
                        init.span,
                    ) {
                        return Some(cty);
                    }
                }
            }
        }
        let ExprKind::Block { block, .. } = &init.kind else {
            return None;
        };
        let tail = block.tail.as_deref()?;
        let ExprKind::Path {
            segs: tsegs,
            parent_ty_args,
            ty_args,
        } = &tail.kind
        else {
            return None;
        };
        if tsegs.len() != 1 || !parent_ty_args.is_empty() || !ty_args.is_empty() {
            return None;
        }
        let vname = tsegs[0].as_str();
        let raw_gid = self.sema.resolve_generic_type_path(segs, self.mod_id)?;
        let gid = self.unwrap_generic_type_alias(raw_gid);
        let tpl = self.sema.generic_types[gid.0 as usize].clone();
        let mut inf_types = BTreeMap::new();
        let mut inf_consts = BTreeMap::new();
        for (gp, ga) in tpl.generics.iter().zip(args.iter()) {
            if let (GenericParam::Type { name, .. }, GenericArg::Type(ate)) = (gp, ga)
                && !type_expr_has_infer(ate)
                && let Ok(ct) = self.sema.resolve_type(ate, self.mod_id, self.self_ty)
            {
                inf_types.insert(name.clone(), ct);
            }
        }
        // Infer missing type params from inherent method calls on `vname` inside `block.stmts`.
        let mut impl_methods: Vec<(Vec<GenericParam>, usize, String, Vec<TypeExpr>)> = Vec::new();
        self.sema.sync_generic_impl_index();
        let cand_gis = self
            .sema
            .generic_impls_by_gid
            .get(&gid)
            .cloned()
            .unwrap_or_default();
        for idx in cand_gis {
            let imp = &self.sema.generic_impls[idx];
            if let TypeExprKind::Path { segs: isegs, .. } = &imp.block.target.kind
                && self.sema.resolve_generic_type_path(isegs, imp.mod_id) == Some(gid)
            {
                for it in &imp.block.items {
                    if let ItemKind::Fn(f) = &it.kind
                        && f.generics.is_empty()
                        && matches!(f.params.first(), Some(FnParam::SelfParam { .. }))
                    {
                        let ptes: Vec<TypeExpr> = f
                            .params
                            .iter()
                            .skip(1)
                            .filter_map(|p| match p {
                                FnParam::Typed { ty, .. } => Some(ty.clone()),
                                _ => None,
                            })
                            .collect();
                        impl_methods.push((
                            imp.block.generics.clone(),
                            imp.mod_id,
                            f.name.clone(),
                            ptes,
                        ));
                    }
                }
            }
        }
        for st in &block.stmts {
            let StmtKind::Expr { expr: se, .. } = &st.kind else {
                continue;
            };
            let ExprKind::MethodCall {
                receiver,
                method,
                args: margs,
                ..
            } = &se.kind
            else {
                continue;
            };
            if !is_var_path(receiver, vname) {
                continue;
            }
            for (igens, imod, mname, ptes) in &impl_methods {
                if mname != method || ptes.len() != margs.len() {
                    continue;
                }
                for (pte, ma) in ptes.iter().zip(margs.iter()) {
                    if let Some(at) = self.quick_infer_expr_ty_ex(ma, true) {
                        self.sema.unify_type_expr(
                            pte,
                            at,
                            igens,
                            &mut inf_types,
                            &mut inf_consts,
                            *imod,
                            None,
                        );
                    }
                }
            }
        }
        let (_, mono_args) = self
            .finalize_generic_bindings(
                &tpl.name,
                &tpl.generics,
                &inf_types,
                &inf_consts,
                tpl.mod_id,
                init.span,
            )
            .ok()?;
        self.sema
            .instantiate_generic_type_mono(gid, mono_args, init.span)
            .ok()
    }

    pub(super) fn infer_partial_vec_struct_hint(
        &mut self,
        pa_segs: &[String],
        pa_args: &[GenericArg],
        ie: &Expr,
        rem: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        let vgid = self.sema.core_vec_gid()?;
        let pa_gid = self
            .sema
            .resolve_generic_type_path(pa_segs, self.mod_id)
            .map(|g| self.unwrap_generic_type_alias(g))?;
        if pa_gid != vgid || pa_args.len() != 1 {
            return None;
        }
        let GenericArg::Type(TypeExpr {
            kind:
                TypeExprKind::Path {
                    segs: isegs,
                    args: iargs,
                },
            ..
        }) = &pa_args[0]
        else {
            return None;
        };
        if !iargs
            .iter()
            .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t)))
        {
            return None;
        }
        let raw_sgid = self.sema.resolve_generic_type_path(isegs, self.mod_id)?;
        let sgid = self.unwrap_generic_type_alias(raw_sgid);
        let stpl = self.sema.generic_types[sgid.0 as usize].clone();
        let crate::rust::sema::generics::GenericTypeKind::Struct(sdecl) = &stpl.kind else {
            return None;
        };
        let StructKind::Named(sfields) = &sdecl.kind else {
            return None;
        };
        // Extract the pushed `StructLit` from a `vec![Struct { ... }]` block.
        let ExprKind::Block { block: vblk, .. } = &ie.kind else {
            return None;
        };
        if !vblk.tail.as_deref().is_some_and(|t| {
            is_var_path(t, "__v") || is_var_path(t, "__vec_lit") || is_var_path(t, "__vec_buf")
        }) {
            return None;
        }
        let slit_fields = vblk.stmts.iter().find_map(|st| {
            let StmtKind::Expr { expr: se, .. } = &st.kind else {
                return None;
            };
            let ExprKind::MethodCall { method, args, .. } = &se.kind else {
                return None;
            };
            if method == "push"
                && args.len() == 1
                && let ExprKind::StructLit { fields, .. } = &args[0].kind
            {
                Some(fields)
            } else {
                None
            }
        })?;
        let mut inf_types = BTreeMap::new();
        let mut inf_consts = BTreeMap::new();
        for (gp, ga) in stpl.generics.iter().zip(iargs.iter()) {
            if let (GenericParam::Type { name, .. }, GenericArg::Type(te)) = (gp, ga)
                && !type_expr_has_infer(te)
                && let Ok(t) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
            {
                inf_types.insert(name.clone(), t);
            }
        }
        let mut known_fields: Vec<(String, TypeId)> = Vec::new();
        let mut none_opt_fields: Vec<(String, TypeExpr)> = Vec::new();
        for (fname, fexpr) in slit_fields {
            let Some(fd) = sfields.iter().find(|f| &f.name == fname) else {
                continue;
            };
            if super::ast_util::is_bare_none_path(fexpr) {
                if let TypeExprKind::Path {
                    segs: fsegs,
                    args: fargs,
                } = &fd.ty.kind
                    && fsegs.last().map(String::as_str) == Some("Option")
                    && fargs.len() == 1
                    && let GenericArg::Type(inner_te) = &fargs[0]
                {
                    none_opt_fields.push((fname.clone(), inner_te.clone()));
                }
                continue;
            }
            if let Some(fty) = self.quick_infer_expr_ty_ex(fexpr, true) {
                known_fields.push((fname.clone(), fty));
                self.sema.unify_type_expr(
                    &fd.ty,
                    fty,
                    &stpl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    stpl.mod_id,
                    None,
                );
            }
        }
        if !none_opt_fields.is_empty() {
            fn find_opt_field_val(
                this: &mut BodyChecker<'_>,
                fname: &str,
                e: &Expr,
            ) -> Option<TypeId> {
                match &e.kind {
                    ExprKind::MethodCall {
                        receiver,
                        method,
                        args,
                        ..
                    } => {
                        if matches!(method.as_str(), "get_or_insert" | "insert" | "replace")
                            && args.len() == 1
                            && (is_var_path(receiver, fname)
                                || matches!(
                                    &receiver.kind,
                                    ExprKind::Field {
                                        field: FieldName::Named(fnm),
                                        ..
                                    } if fnm == fname
                                ))
                            && let Some(t) = this.quick_infer_expr_ty_ex(&args[0], true)
                            && !this.sema.types.is_unsized(t)
                        {
                            return Some(t);
                        }
                        find_opt_field_val(this, fname, receiver).or_else(|| {
                            args.iter().find_map(|a| find_opt_field_val(this, fname, a))
                        })
                    }
                    ExprKind::Assign { lhs, rhs } => {
                        let lhs_match = is_var_path(lhs, fname)
                            || matches!(
                                &lhs.kind,
                                ExprKind::Unary { op: UnaryOp::Deref, expr: inner }
                                    if is_var_path(inner, fname)
                            )
                            || matches!(
                                &lhs.kind,
                                ExprKind::Field { field: FieldName::Named(fnm), .. }
                                    if fnm == fname
                            );
                        if lhs_match
                            && let ExprKind::Call { callee, args } = &rhs.kind
                            && args.len() == 1
                            && let ExprKind::Path { segs, .. } = &callee.kind
                            && segs.last().map(String::as_str) == Some("Some")
                            && let Some(t) = this.quick_infer_expr_ty_ex(&args[0], true)
                            && !this.sema.types.is_unsized(t)
                        {
                            return Some(t);
                        }
                        find_opt_field_val(this, fname, rhs)
                    }
                    ExprKind::Block { block, .. }
                    | ExprKind::Loop { body: block, .. }
                    | ExprKind::While { body: block, .. }
                    | ExprKind::WhileLet { body: block, .. }
                    | ExprKind::For { body: block, .. } => {
                        find_opt_field_val_stmts(this, fname, &block.stmts, block.tail.as_deref())
                    }
                    ExprKind::If {
                        cond,
                        then_blk,
                        else_expr,
                    } => find_opt_field_val(this, fname, cond)
                        .or_else(|| {
                            find_opt_field_val_stmts(
                                this,
                                fname,
                                &then_blk.stmts,
                                then_blk.tail.as_deref(),
                            )
                        })
                        .or_else(|| {
                            else_expr
                                .as_deref()
                                .and_then(|ee| find_opt_field_val(this, fname, ee))
                        }),
                    ExprKind::IfLet {
                        scrutinee,
                        then_blk,
                        else_expr,
                        ..
                    } => find_opt_field_val(this, fname, scrutinee)
                        .or_else(|| {
                            find_opt_field_val_stmts(
                                this,
                                fname,
                                &then_blk.stmts,
                                then_blk.tail.as_deref(),
                            )
                        })
                        .or_else(|| {
                            else_expr
                                .as_deref()
                                .and_then(|ee| find_opt_field_val(this, fname, ee))
                        }),
                    ExprKind::Match { scrutinee, arms } => {
                        find_opt_field_val(this, fname, scrutinee).or_else(|| {
                            arms.iter()
                                .find_map(|a| find_opt_field_val(this, fname, &a.body))
                        })
                    }
                    ExprKind::Call { callee, args } => find_opt_field_val(this, fname, callee)
                        .or_else(|| args.iter().find_map(|a| find_opt_field_val(this, fname, a))),
                    _ => None,
                }
            }
            fn find_opt_field_val_stmts(
                this: &mut BodyChecker<'_>,
                fname: &str,
                stmts: &[Stmt],
                tail: Option<&Expr>,
            ) -> Option<TypeId> {
                for st in stmts {
                    match &st.kind {
                        StmtKind::Let { init: Some(ie), .. } => {
                            if let Some(t) = find_opt_field_val(this, fname, ie) {
                                return Some(t);
                            }
                        }
                        StmtKind::Expr { expr, .. } => {
                            if let Some(t) = find_opt_field_val(this, fname, expr) {
                                return Some(t);
                            }
                        }
                        _ => {}
                    }
                }
                tail.and_then(|t| find_opt_field_val(this, fname, t))
            }
            let mark = self.hint_env.len();
            for (kname, kty) in &known_fields {
                self.hint_env.push((kname.clone(), Some(*kty)));
            }
            for (fname, inner_te) in &none_opt_fields {
                if let Some(val_ty) = find_opt_field_val_stmts(self, fname, rem, tail) {
                    self.sema.unify_type_expr(
                        inner_te,
                        val_ty,
                        &stpl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        stpl.mod_id,
                        None,
                    );
                }
            }
            self.hint_env.truncate(mark);
        }
        let (_, smono) = self
            .finalize_generic_bindings(
                &stpl.name,
                &stpl.generics,
                &inf_types,
                &inf_consts,
                stpl.mod_id,
                ie.span,
            )
            .ok()?;
        let elem_ty = self
            .sema
            .instantiate_generic_type_mono(sgid, smono, ie.span)
            .ok()?;
        self.sema
            .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(elem_ty)], ie.span)
            .ok()
    }

    pub(in crate::rust::sema) fn infer_partial_closure_param_from_body(
        &mut self,
        name: &str,
        te: &TypeExpr,
        body: &Expr,
    ) -> Option<TypeId> {
        let mut ref_muts: Vec<bool> = Vec::new();
        let mut inner_te = te;
        while let TypeExprKind::Ref { mutable, inner } = &inner_te.kind {
            ref_muts.push(*mutable);
            inner_te = inner.as_ref();
        }
        let TypeExprKind::Path { segs, args } = &inner_te.kind else {
            return None;
        };
        let raw_gid = self.sema.resolve_generic_type_path(segs, self.mod_id)?;
        let gid = self.unwrap_generic_type_alias(raw_gid);
        let tpl = self.sema.generic_types[gid.0 as usize].clone();
        let mut inf_types = BTreeMap::new();
        let mut inf_consts = BTreeMap::new();
        for (gp, ga) in tpl.generics.iter().zip(args.iter()) {
            if let (GenericParam::Type { name: gname, .. }, GenericArg::Type(ate)) = (gp, ga)
                && !type_expr_has_infer(ate)
                && let Ok(ct) = self.sema.resolve_type(ate, self.mod_id, self.self_ty)
            {
                inf_types.insert(gname.clone(), ct);
            }
        }
        if let crate::rust::sema::generics::GenericTypeKind::Enum(ed) = &tpl.kind
            && let ExprKind::Match { scrutinee, arms } = &body.kind
            && is_var_path(scrutinee, name)
        {
            for arm in arms {
                if let PatKind::TupleStruct { path, elems, .. } = &arm.pat.kind
                    && let Some(vname) = path.last()
                    && let Some(var) = ed.variants.iter().find(|v| v.name == *vname)
                    && let StructKind::Tuple(tfs) = &var.kind
                    && tfs.len() == elems.len()
                {
                    for (ep, tf) in elems.iter().zip(tfs.iter()) {
                        if let PatKind::Ident {
                            name: bname,
                            subpat: None,
                            ..
                        } = &ep.kind
                            && let Some(bt) = self.scan_expr_for_var_hint(bname, &arm.body)
                        {
                            self.sema.unify_type_expr(
                                &tf.ty,
                                bt,
                                &tpl.generics,
                                &mut inf_types,
                                &mut inf_consts,
                                tpl.mod_id,
                                None,
                            );
                        }
                    }
                }
            }
            if tpl.generics.iter().all(|gp| match gp {
                GenericParam::Type { name: gn, .. } => inf_types.contains_key(gn),
                GenericParam::Const { name: gn, .. } => inf_consts.contains_key(gn),
            }) {
                let mut margs = Vec::with_capacity(tpl.generics.len());
                for gp in &tpl.generics {
                    match gp {
                        GenericParam::Type { name: gn, .. } => {
                            margs.push(MonoArg::Type(inf_types[gn]));
                        }
                        GenericParam::Const { name: gn, .. } => {
                            margs.push(MonoArg::Const(inf_consts[gn].0));
                        }
                    }
                }
                if let Ok(mut ty) = self.sema.instantiate_generic_type_mono(gid, margs, te.span) {
                    for &m in ref_muts.iter().rev() {
                        ty = self.sema.types.intern_ref(m, ty);
                    }
                    return Some(ty);
                }
            }
        }
        let mut impl_methods: Vec<(Vec<GenericParam>, usize, String, Vec<TypeExpr>)> = Vec::new();
        self.sema.sync_generic_impl_index();
        let cand_gis = self
            .sema
            .generic_impls_by_gid
            .get(&gid)
            .cloned()
            .unwrap_or_default();
        for idx in cand_gis {
            let imp = &self.sema.generic_impls[idx];
            if let TypeExprKind::Path { segs: isegs, .. } = &imp.block.target.kind
                && self
                    .sema
                    .resolve_generic_type_path(isegs, imp.mod_id)
                    .map(|g| self.unwrap_generic_type_alias(g))
                    == Some(gid)
            {
                for it in &imp.block.items {
                    if let ItemKind::Fn(f) = &it.kind
                        && f.generics.is_empty()
                        && matches!(f.params.first(), Some(FnParam::SelfParam { .. }))
                    {
                        let ptes: Vec<TypeExpr> = f
                            .params
                            .iter()
                            .skip(1)
                            .filter_map(|p| match p {
                                FnParam::Typed { ty, .. } => Some(ty.clone()),
                                _ => None,
                            })
                            .collect();
                        impl_methods.push((
                            imp.block.generics.clone(),
                            imp.mod_id,
                            f.name.clone(),
                            ptes,
                        ));
                    }
                }
            }
        }
        if impl_methods.is_empty() {
            return None;
        }
        #[allow(clippy::too_many_arguments)]
        fn scan_expr_calls(
            this: &mut BodyChecker<'_>,
            var: &str,
            e: &Expr,
            impl_methods: &[(Vec<GenericParam>, usize, String, Vec<TypeExpr>)],
            inf_types: &mut BTreeMap<String, TypeId>,
            inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
        ) {
            match &e.kind {
                ExprKind::MethodCall {
                    receiver,
                    method,
                    args: margs,
                    ..
                } => {
                    if is_var_path(receiver, var) {
                        for (igens, imod, mname, ptes) in impl_methods {
                            if mname != method || ptes.len() != margs.len() {
                                continue;
                            }
                            for (pte, ma) in ptes.iter().zip(margs.iter()) {
                                if let Some(at) = this.quick_infer_expr_ty_ex(ma, true) {
                                    this.sema.unify_type_expr(
                                        pte, at, igens, inf_types, inf_consts, *imod, None,
                                    );
                                }
                            }
                        }
                    }
                    scan_expr_calls(this, var, receiver, impl_methods, inf_types, inf_consts);
                    for a in margs {
                        scan_expr_calls(this, var, a, impl_methods, inf_types, inf_consts);
                    }
                }
                ExprKind::Block { block, .. }
                | ExprKind::Loop { body: block, .. }
                | ExprKind::While { body: block, .. } => {
                    scan_stmts_calls(
                        this,
                        var,
                        &block.stmts,
                        block.tail.as_deref(),
                        impl_methods,
                        inf_types,
                        inf_consts,
                    );
                }
                ExprKind::For {
                    pat, iter, body, ..
                } => {
                    scan_expr_calls(this, var, iter, impl_methods, inf_types, inf_consts);
                    let mark = this.hint_env.len();
                    if let Some(et) = this.infer_for_iter_elem_ty(iter, true) {
                        this.push_pat_hint_bindings(pat, et, var);
                    }
                    scan_stmts_calls(
                        this,
                        var,
                        &body.stmts,
                        body.tail.as_deref(),
                        impl_methods,
                        inf_types,
                        inf_consts,
                    );
                    this.hint_env.truncate(mark);
                }
                ExprKind::Match { scrutinee, arms } => {
                    scan_expr_calls(this, var, scrutinee, impl_methods, inf_types, inf_consts);
                    let sty = this.quick_infer_expr_ty_ex(scrutinee, true);
                    for arm in arms {
                        let mark = this.hint_env.len();
                        if let Some(st) = sty {
                            this.push_pat_hint_bindings(&arm.pat, st, var);
                        }
                        if let Some(g) = &arm.guard {
                            scan_expr_calls(this, var, g, impl_methods, inf_types, inf_consts);
                        }
                        scan_expr_calls(this, var, &arm.body, impl_methods, inf_types, inf_consts);
                        this.hint_env.truncate(mark);
                    }
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => {
                    scan_expr_calls(this, var, cond, impl_methods, inf_types, inf_consts);
                    let mark = this.hint_env.len();
                    this.push_cond_let_bindings(cond, var);
                    scan_stmts_calls(
                        this,
                        var,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        impl_methods,
                        inf_types,
                        inf_consts,
                    );
                    this.hint_env.truncate(mark);
                    if let Some(ee) = else_expr {
                        scan_expr_calls(this, var, ee, impl_methods, inf_types, inf_consts);
                    }
                }
                ExprKind::IfLet {
                    pat,
                    scrutinee,
                    then_blk,
                    else_expr,
                } => {
                    scan_expr_calls(this, var, scrutinee, impl_methods, inf_types, inf_consts);
                    let mark = this.hint_env.len();
                    if let Some(st) = this.quick_infer_expr_ty_ex(scrutinee, true) {
                        this.push_pat_hint_bindings(pat, st, var);
                    }
                    scan_stmts_calls(
                        this,
                        var,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        impl_methods,
                        inf_types,
                        inf_consts,
                    );
                    this.hint_env.truncate(mark);
                    if let Some(ee) = else_expr {
                        scan_expr_calls(this, var, ee, impl_methods, inf_types, inf_consts);
                    }
                }
                ExprKind::WhileLet {
                    pat,
                    scrutinee,
                    body,
                    ..
                } => {
                    scan_expr_calls(this, var, scrutinee, impl_methods, inf_types, inf_consts);
                    let mark = this.hint_env.len();
                    if let Some(st) = this.quick_infer_expr_ty_ex(scrutinee, true) {
                        this.push_pat_hint_bindings(pat, st, var);
                    }
                    scan_stmts_calls(
                        this,
                        var,
                        &body.stmts,
                        body.tail.as_deref(),
                        impl_methods,
                        inf_types,
                        inf_consts,
                    );
                    this.hint_env.truncate(mark);
                }
                ExprKind::Call { callee, args } => {
                    scan_expr_calls(this, var, callee, impl_methods, inf_types, inf_consts);
                    for a in args {
                        scan_expr_calls(this, var, a, impl_methods, inf_types, inf_consts);
                    }
                }
                ExprKind::Binary { lhs, rhs, .. } | ExprKind::Assign { lhs, rhs } => {
                    scan_expr_calls(this, var, lhs, impl_methods, inf_types, inf_consts);
                    scan_expr_calls(this, var, rhs, impl_methods, inf_types, inf_consts);
                }
                ExprKind::Unary { expr: inner, .. } | ExprKind::Try(inner) => {
                    scan_expr_calls(this, var, inner, impl_methods, inf_types, inf_consts);
                }
                _ => {}
            }
        }
        #[allow(clippy::too_many_arguments)]
        fn scan_stmts_calls(
            this: &mut BodyChecker<'_>,
            var: &str,
            stmts: &[Stmt],
            tail: Option<&Expr>,
            impl_methods: &[(Vec<GenericParam>, usize, String, Vec<TypeExpr>)],
            inf_types: &mut BTreeMap<String, TypeId>,
            inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
        ) {
            let mark = this.hint_env.len();
            for st in stmts {
                match &st.kind {
                    StmtKind::Let { pat, ty, init, .. } => {
                        if let Some(ie) = init {
                            scan_expr_calls(this, var, ie, impl_methods, inf_types, inf_consts);
                            let bty = ty
                                .as_ref()
                                .filter(|te| !type_expr_has_infer(te))
                                .and_then(|te| {
                                    this.sema.resolve_type(te, this.mod_id, this.self_ty).ok()
                                })
                                .or_else(|| this.quick_infer_expr_ty_ex(ie, true));
                            if let Some(bt) = bty {
                                this.push_pat_hint_bindings(pat, bt, var);
                            }
                        }
                        if pat_binds_name(pat, var) {
                            break;
                        }
                    }
                    StmtKind::Expr { expr, .. } => {
                        scan_expr_calls(this, var, expr, impl_methods, inf_types, inf_consts);
                    }
                    StmtKind::Item(_) => {}
                }
            }
            if let Some(t) = tail {
                scan_expr_calls(this, var, t, impl_methods, inf_types, inf_consts);
            }
            this.hint_env.truncate(mark);
        }
        scan_expr_calls(
            self,
            name,
            body,
            &impl_methods,
            &mut inf_types,
            &mut inf_consts,
        );
        if raw_gid != gid {
            let raw_tpl = self.sema.generic_types[raw_gid.0 as usize].clone();
            if let crate::rust::sema::generics::GenericTypeKind::Alias(TypeExpr {
                kind: TypeExprKind::Path { args: aargs, .. },
                ..
            }) = &raw_tpl.kind
            {
                for (gp, ga) in tpl.generics.iter().zip(aargs.iter()) {
                    if let (GenericParam::Type { name: gname, .. }, GenericArg::Type(ate)) =
                        (gp, ga)
                        && !inf_types.contains_key(gname)
                        && let Ok(ct) = self.sema.resolve_type(ate, raw_tpl.mod_id, None)
                    {
                        inf_types.insert(gname.clone(), ct);
                    }
                }
            }
        }
        let tpl_mod = tpl.mod_id;
        for (idx, gp) in tpl.generics.iter().enumerate() {
            if let GenericParam::Type {
                name: gname,
                default,
                ..
            } = gp
                && !inf_types.contains_key(gname)
            {
                let def_ty = default
                    .as_ref()
                    .and_then(|d| self.sema.resolve_type(d, tpl_mod, None).ok())
                    .or_else(|| {
                        if idx == 1 && matches!(tpl.name.as_str(), "IndexSet" | "HashSet") {
                            self.sema.resolve_type_path(
                                &[
                                    String::new(),
                                    String::from("core"),
                                    String::from("hash"),
                                    String::from("RandomState"),
                                ],
                                self.mod_id,
                                None,
                            )
                        } else {
                            None
                        }
                    });
                if let Some(dt) = def_ty {
                    inf_types.insert(gname.clone(), dt);
                }
            }
        }
        let (_, mono_args) = self
            .finalize_generic_bindings(
                &tpl.name,
                &tpl.generics,
                &inf_types,
                &inf_consts,
                tpl.mod_id,
                te.span,
            )
            .ok()?;
        let mut conc = self
            .sema
            .instantiate_generic_type_mono(gid, mono_args, te.span)
            .ok()?;
        for &m in ref_muts.iter().rev() {
            conc = self.sema.types.intern_ref(m, conc);
        }
        if raw_gid == gid {
            Some(conc)
        } else {
            self.resolve_partial_type_expr(te, conc).ok().or(Some(conc))
        }
    }

    pub(super) fn infer_partial_collect_map_ret_hint(
        &mut self,
        pt: &TypeExpr,
        inner_item_ty: TypeId,
        closure: &Expr,
    ) -> Option<TypeId> {
        let TypeExprKind::Path { segs, args } = &pt.kind else {
            return None;
        };
        let ExprKind::Closure {
            params: cparams,
            body: cbody,
            ..
        } = &closure.kind
        else {
            return None;
        };
        if cparams.len() != 1 {
            return None;
        }
        let raw_gid = self.sema.resolve_generic_type_path(segs, self.mod_id)?;
        let gid = self.unwrap_generic_type_alias(raw_gid);
        let fi_tid = self.sema.core_trait_id("iter", "FromIterator")?;
        self.sema.sync_trait_impl_index();
        let mut cand_idxs = Vec::new();
        for head in [
            crate::rust::sema::ImplTargetHead::Generic(gid),
            crate::rust::sema::ImplTargetHead::Unresolved,
        ] {
            if let Some(v) = self.sema.trait_impls_by_trait_head.get(&(fi_tid, head)) {
                cand_idxs.extend_from_slice(v);
            }
        }
        for idx in cand_idxs {
            let imp_mod = self.sema.trait_impls[idx].mod_id;
            let imp_block = self.sema.trait_impls[idx].block.clone();
            let TypeExprKind::Path {
                segs: tsegs,
                args: targs,
            } = &imp_block.target.kind
            else {
                continue;
            };
            let Some(imp_raw_gid) = self.sema.resolve_generic_type_path(tsegs, imp_mod) else {
                continue;
            };
            if self.unwrap_generic_type_alias(imp_raw_gid) != gid {
                continue;
            }
            let Some((_, ref fi_targs)) = imp_block.trait_path else {
                continue;
            };
            let Some(GenericArg::Type(elem_te)) = fi_targs.first() else {
                continue;
            };
            let mut subst = SubstEnv::default();
            for (ta, pa) in targs.iter().zip(args.iter()) {
                if let (
                    GenericArg::Type(TypeExpr {
                        kind:
                            TypeExprKind::Path {
                                segs: tps,
                                args: tpa,
                            },
                        ..
                    }),
                    GenericArg::Type(pte),
                ) = (ta, pa)
                    && tps.len() == 1
                    && tpa.is_empty()
                    && !type_expr_has_infer(pte)
                    && let Ok(ct) = self.sema.resolve_type(pte, self.mod_id, self.self_ty)
                {
                    subst.types.insert(tps[0].clone(), ct);
                }
            }
            if subst.types.is_empty() {
                continue;
            }
            self.sema.push_subst(subst);
            let direct = self.sema.resolve_type(elem_te, imp_mod, None).ok();
            if direct.is_some() {
                self.sema.pop_subst();
                return direct;
            }
            let mut body_expr = cbody.as_ref();
            while let ExprKind::Block { block, .. } = &body_expr.kind {
                if block.stmts.is_empty()
                    && let Some(tail) = &block.tail
                {
                    body_expr = tail;
                } else {
                    break;
                }
            }
            let tup_res = if let (TypeExprKind::Tuple(te_elems), ExprKind::Tuple(be_elems)) =
                (&elem_te.kind, &body_expr.kind)
                && te_elems.len() == be_elems.len()
            {
                let env_mark = self.hint_env.len();
                self.push_pat_hint_bindings(&cparams[0].pat, inner_item_ty, "");
                let mut resolved = Vec::with_capacity(te_elems.len());
                let mut all_ok = true;
                for (te, be) in te_elems.iter().zip(be_elems.iter()) {
                    if let Ok(t) = self.sema.resolve_type(te, imp_mod, None) {
                        resolved.push(t);
                    } else if let Some(t) = self.quick_infer_expr_ty(be) {
                        resolved.push(t);
                    } else {
                        all_ok = false;
                        break;
                    }
                }
                self.hint_env.truncate(env_mark);
                if all_ok {
                    Some(self.sema.types.intern_tuple(resolved))
                } else {
                    None
                }
            } else {
                None
            };
            self.sema.pop_subst();
            if tup_res.is_some() {
                return tup_res;
            }
        }
        None
    }

    pub(super) fn infer_partial_collect_empty_array_hint(
        &mut self,
        pt: &TypeExpr,
        map_recv: &Expr,
        closure: &Expr,
    ) -> Option<TypeId> {
        let (is_enum, into_iter_expr) = match &map_recv.kind {
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "enumerate" && args.is_empty() => (true, receiver.as_ref()),
            _ => (false, map_recv),
        };
        let ExprKind::MethodCall {
            receiver: arr_expr,
            method: ii_m,
            args: ii_args,
            ..
        } = &into_iter_expr.kind
        else {
            return None;
        };
        if ii_m != "into_iter"
            || !ii_args.is_empty()
            || !matches!(&arr_expr.kind, ExprKind::Array(es) if es.is_empty())
        {
            return None;
        }
        let ExprKind::Closure {
            params: cparams,
            body: cbody,
            ..
        } = &closure.kind
        else {
            return None;
        };
        if cparams.len() != 1 {
            return None;
        }
        let elem_var: &str = if is_enum {
            let PatKind::Tuple { elems, .. } = &cparams[0].pat.kind else {
                return None;
            };
            if elems.len() != 2 {
                return None;
            }
            match &elems[1].kind {
                PatKind::Ident {
                    name, subpat: None, ..
                } => name.as_str(),
                _ => return None,
            }
        } else {
            match &cparams[0].pat.kind {
                PatKind::Ident {
                    name, subpat: None, ..
                } => name.as_str(),
                _ => return None,
            }
        };
        let TypeExprKind::Path { segs, args } = &pt.kind else {
            return None;
        };
        let raw_gid = self.sema.resolve_generic_type_path(segs, self.mod_id)?;
        let gid = self.unwrap_generic_type_alias(raw_gid);
        let fi_tid = self.sema.core_trait_id("iter", "FromIterator")?;
        let mut inferred_elem: Option<TypeId> = None;
        self.sema.sync_trait_impl_index();
        let mut cand_idxs = Vec::new();
        for head in [
            crate::rust::sema::ImplTargetHead::Generic(gid),
            crate::rust::sema::ImplTargetHead::Unresolved,
        ] {
            if let Some(v) = self.sema.trait_impls_by_trait_head.get(&(fi_tid, head)) {
                cand_idxs.extend_from_slice(v);
            }
        }
        for idx in cand_idxs {
            let imp_mod = self.sema.trait_impls[idx].mod_id;
            let imp_block = self.sema.trait_impls[idx].block.clone();
            let TypeExprKind::Path {
                segs: tsegs,
                args: targs,
            } = &imp_block.target.kind
            else {
                continue;
            };
            let Some(imp_raw_gid) = self.sema.resolve_generic_type_path(tsegs, imp_mod) else {
                continue;
            };
            if self.unwrap_generic_type_alias(imp_raw_gid) != gid {
                continue;
            }
            let Some((_, ref fi_targs)) = imp_block.trait_path else {
                continue;
            };
            let Some(GenericArg::Type(elem_te)) = fi_targs.first() else {
                continue;
            };
            let mut subst = SubstEnv::default();
            for (ta, pa) in targs.iter().zip(args.iter()) {
                if let (
                    GenericArg::Type(TypeExpr {
                        kind:
                            TypeExprKind::Path {
                                segs: tps,
                                args: tpa,
                            },
                        ..
                    }),
                    GenericArg::Type(pte),
                ) = (ta, pa)
                    && tps.len() == 1
                    && tpa.is_empty()
                    && !type_expr_has_infer(pte)
                    && let Ok(ct) = self.sema.resolve_type(pte, self.mod_id, self.self_ty)
                {
                    subst.types.insert(tps[0].clone(), ct);
                }
            }
            if subst.types.is_empty() {
                continue;
            }
            self.sema.push_subst(subst);
            let mut body_expr = cbody.as_ref();
            while let ExprKind::Block { block, .. } = &body_expr.kind {
                if block.stmts.is_empty()
                    && let Some(tail) = &block.tail
                {
                    body_expr = tail;
                } else {
                    break;
                }
            }
            if let Ok(direct_t) = self.sema.resolve_type(elem_te, imp_mod, None)
                && let Some(t) = self.unwrap_var_use(body_expr, elem_var, direct_t)
            {
                inferred_elem = Some(t);
            } else if let (TypeExprKind::Tuple(te_elems), ExprKind::Tuple(be_elems)) =
                (&elem_te.kind, &body_expr.kind)
                && te_elems.len() == be_elems.len()
            {
                for (te, be) in te_elems.iter().zip(be_elems.iter()) {
                    if let Ok(ct) = self.sema.resolve_type(te, imp_mod, None)
                        && let Some(t) = self.unwrap_var_use(be, elem_var, ct)
                    {
                        inferred_elem = Some(t);
                        break;
                    }
                }
            }
            self.sema.pop_subst();
            if inferred_elem.is_some() {
                break;
            }
        }
        let elem_ty = inferred_elem?;
        let arr_iter_gid = self.sema.resolve_generic_type_path(
            &[
                String::new(),
                String::from("core"),
                String::from("array"),
                String::from("IntoIter"),
            ],
            self.mod_id,
        )?;
        let arr_iter_ty = self
            .sema
            .instantiate_generic_type_mono(
                arr_iter_gid,
                vec![MonoArg::Type(elem_ty), MonoArg::Const(0)],
                map_recv.span,
            )
            .ok()?;
        if is_enum {
            let enum_gid = self.sema.resolve_generic_type_path(
                &[
                    String::new(),
                    String::from("core"),
                    String::from("iter"),
                    String::from("Enumerate"),
                ],
                self.mod_id,
            )?;
            self.sema
                .instantiate_generic_type_mono(
                    enum_gid,
                    vec![MonoArg::Type(arr_iter_ty)],
                    map_recv.span,
                )
                .ok()
        } else {
            Some(arr_iter_ty)
        }
    }

    pub(super) fn infer_partial_into_target_ty(
        &mut self,
        pt: &TypeExpr,
        src_ty: TypeId,
    ) -> Option<TypeId> {
        let TypeExprKind::Path { segs, args } = &pt.kind else {
            return None;
        };
        let raw_gid = self.sema.resolve_generic_type_path(segs, self.mod_id)?;
        let gid = self.unwrap_generic_type_alias(raw_gid);
        let from_tid = self.sema.core_trait_id("convert", "From")?;
        let tpl_gens = self.sema.generic_types[gid.0 as usize].generics.clone();
        let tpl_mod = self.sema.generic_types[gid.0 as usize].mod_id;
        self.sema.sync_trait_impl_index();
        let mut cand_idxs = Vec::new();
        for head in [
            crate::rust::sema::ImplTargetHead::Generic(gid),
            crate::rust::sema::ImplTargetHead::Unresolved,
        ] {
            if let Some(v) = self.sema.trait_impls_by_trait_head.get(&(from_tid, head)) {
                cand_idxs.extend_from_slice(v);
            }
        }
        for idx in cand_idxs {
            let imp_mod = self.sema.trait_impls[idx].mod_id;
            let imp_block = self.sema.trait_impls[idx].block.clone();
            let TypeExprKind::Path {
                segs: tsegs,
                args: targs,
            } = &imp_block.target.kind
            else {
                continue;
            };
            let Some(imp_raw_gid) = self.sema.resolve_generic_type_path(tsegs, imp_mod) else {
                continue;
            };
            if self.unwrap_generic_type_alias(imp_raw_gid) != gid {
                continue;
            }
            let Some((_, ref from_targs)) = imp_block.trait_path else {
                continue;
            };
            let Some(GenericArg::Type(from_te)) = from_targs.first() else {
                continue;
            };
            let mut inf_types = BTreeMap::new();
            let mut inf_consts = BTreeMap::new();
            for (ta, pa) in targs.iter().zip(args.iter()) {
                if let (GenericArg::Type(ite), GenericArg::Type(pte)) = (ta, pa)
                    && !type_expr_has_infer(pte)
                    && let Ok(ct) = self.sema.resolve_type(pte, self.mod_id, self.self_ty)
                {
                    self.sema.unify_type_expr(
                        ite,
                        ct,
                        &imp_block.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        imp_mod,
                        None,
                    );
                }
            }
            self.sema.unify_type_expr(
                from_te,
                src_ty,
                &imp_block.generics,
                &mut inf_types,
                &mut inf_consts,
                imp_mod,
                None,
            );
            for (ta, tgp) in targs.iter().zip(tpl_gens.iter()) {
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
                ) = (ta, tgp)
                    && isegs.len() == 1
                    && iargs.is_empty()
                    && !inf_types.contains_key(&isegs[0])
                    && let Ok(def_ty) = self.sema.resolve_type(def_te, tpl_mod, None)
                {
                    inf_types.insert(isegs[0].clone(), def_ty);
                }
            }
            if let Some(resolved_from) =
                self.try_resolve_under(from_te, imp_mod, None, None, &inf_types, &inf_consts)
                && resolved_from == src_ty
                && let Some(target_ty) = self.try_resolve_under(
                    &imp_block.target,
                    imp_mod,
                    None,
                    None,
                    &inf_types,
                    &inf_consts,
                )
            {
                return Some(target_ty);
            }
        }
        None
    }

    pub(super) fn infer_iter_next_hint(
        &mut self,
        name: &str,
        init: &Expr,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        let ExprKind::MethodCall {
            receiver,
            method,
            ty_args,
            args,
        } = &init.kind
        else {
            return None;
        };
        if !ty_args.is_empty() || !args.is_empty() {
            return None;
        }
        let rty = self.quick_infer_expr_ty_ex(receiver, true)?;
        let (_, imp_subst, fdecl, _, fn_mod, _) =
            self.sema
                .find_trait_impl_method_ex(rty, method, None, &[], true)?;
        if fdecl.generics.len() != 1 {
            return None;
        }
        let GenericParam::Type { name: gname, .. } = &fdecl.generics[0] else {
            return None;
        };
        let ret_te = fdecl.ret.as_ref()?;
        let is_next_call = |e: &Expr| -> bool {
            matches!(
                &e.kind,
                ExprKind::MethodCall { receiver: mr, method: mm, args: ma, .. }
                    if mm == "next" && ma.is_empty() && is_var_path(mr, name)
            )
        };
        let mut next_opt_ty: Option<TypeId> = None;
        let scan_expr_next = |this: &mut Self, e: &Expr| -> Option<TypeId> {
            match &e.kind {
                ExprKind::AssertEq { lhs, rhs, .. }
                | ExprKind::Binary {
                    op: BinOpKind::Eq | BinOpKind::Ne,
                    lhs,
                    rhs,
                } => {
                    if is_next_call(lhs) {
                        this.quick_infer_expr_ty_ex(rhs, true)
                    } else if is_next_call(rhs) {
                        this.quick_infer_expr_ty_ex(lhs, true)
                    } else {
                        None
                    }
                }
                _ => None,
            }
        };
        for st in rem_stmts {
            if let StmtKind::Expr { expr: se, .. } = &st.kind
                && let Some(t) = scan_expr_next(self, se)
            {
                next_opt_ty = Some(t);
                break;
            }
        }
        if next_opt_ty.is_none()
            && let Some(te) = tail
        {
            next_opt_ty = scan_expr_next(self, te);
        }
        let opt_ty = next_opt_ty?;
        let item_ty = match self.sema.types.get(opt_ty) {
            TypeKind::Enum(et) => et
                .variants
                .iter()
                .find(|v| v.name == "Some" && v.fields.len() == 1)
                .map(|v| v.fields[0].ty),
            _ => None,
        }?;
        let mut inf_types = BTreeMap::new();
        inf_types.insert(gname.clone(), item_ty);
        self.try_resolve_under(
            ret_te,
            fn_mod,
            Some(rty),
            Some(&imp_subst),
            &inf_types,
            &BTreeMap::new(),
        )
    }

    pub(super) fn extract_collect_item_ty(
        &mut self,
        expected: TypeId,
        span: Span,
    ) -> Option<TypeId> {
        if let Some(et) = self.sema.vec_elem_ty(expected) {
            return Some(et);
        }
        if let Some((gid, margs)) = self.sema.mono_type_origin.get(&expected).cloned() {
            let eff = self.unwrap_generic_type_alias(gid);
            if Some(eff) == self.sema.core_result_gid()
                && let (Some(MonoArg::Type(ok_ty)), Some(MonoArg::Type(err_ty))) =
                    (margs.first(), margs.get(1))
                && let Some(inner_item) = self.extract_collect_item_ty(*ok_ty, span)
            {
                return self
                    .sema
                    .instantiate_generic_type_mono(
                        eff,
                        vec![MonoArg::Type(inner_item), MonoArg::Type(*err_ty)],
                        span,
                    )
                    .ok();
            }
            if Some(eff) == self.sema.core_option_gid()
                && let Some(MonoArg::Type(some_ty)) = margs.first()
                && let Some(inner_item) = self.extract_collect_item_ty(*some_ty, span)
            {
                return self
                    .sema
                    .instantiate_generic_type_mono(eff, vec![MonoArg::Type(inner_item)], span)
                    .ok();
            }
            match self.sema.generic_types[eff.0 as usize].name.as_str() {
                "HashMap" | "BTreeMap" | "IndexMap" => {
                    if let (Some(MonoArg::Type(k)), Some(MonoArg::Type(v))) =
                        (margs.first(), margs.get(1))
                    {
                        return Some(self.sema.types.intern_tuple(vec![*k, *v]));
                    }
                }
                "HashSet" | "BTreeSet" | "VecDeque" | "BinaryHeap" | "IndexSet" | "UnordSet" => {
                    if let Some(MonoArg::Type(e)) = margs.first() {
                        return Some(*e);
                    }
                }
                _ => {}
            }
        }
        let inner = self
            .sema
            .box_inner_ty(expected)
            .or_else(|| self.sema.types.deref_inner(expected))
            .unwrap_or(expected);
        if let TypeKind::Slice(e) = *self.sema.types.get(inner) {
            return Some(e);
        }
        None
    }

    fn unwrap_iter_collect_item_use(
        &mut self,
        expr: &Expr,
        name: &str,
        expected: TypeId,
    ) -> Option<TypeId> {
        if !expr_mentions_ident(expr, name) {
            return None;
        }
        fn is_iter_chain_containing(e: &Expr, name: &str) -> bool {
            if is_var_path(e, name) {
                return true;
            }
            match &e.kind {
                ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr,
                } => is_iter_chain_containing(expr, name),
                ExprKind::MethodCall {
                    receiver,
                    method,
                    args,
                    ..
                } if method == "chain" && args.len() == 1 => {
                    is_iter_chain_containing(receiver, name)
                        || is_iter_chain_containing(&args[0], name)
                }
                ExprKind::MethodCall {
                    receiver, method, ..
                } if matches!(
                    method.as_str(),
                    "clone"
                        | "into_iter"
                        | "iter"
                        | "rev"
                        | "filter"
                        | "take"
                        | "skip"
                        | "inspect"
                        | "peekable"
                        | "fuse"
                        | "cycle"
                        | "step_by"
                        | "collect"
                ) =>
                {
                    is_iter_chain_containing(receiver, name)
                }
                _ => false,
            }
        }
        match &expr.kind {
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "collect"
                && args.is_empty()
                && is_iter_chain_containing(receiver, name) =>
            {
                self.extract_collect_item_ty(expected, expr.span)
            }
            ExprKind::Try(inner) => {
                let mut wrapped = None;
                if let Some((rgid, rmargs)) = self.sema.mono_type_origin.get(&self.ret_ty).cloned()
                {
                    let eff = self.unwrap_generic_type_alias(rgid);
                    if Some(eff) == self.sema.core_result_gid()
                        && let Some(MonoArg::Type(err_ty)) = rmargs.get(1)
                    {
                        wrapped = self
                            .sema
                            .instantiate_generic_type_mono(
                                eff,
                                vec![MonoArg::Type(expected), MonoArg::Type(*err_ty)],
                                expr.span,
                            )
                            .ok();
                    } else if Some(eff) == self.sema.core_option_gid() {
                        wrapped = self
                            .sema
                            .instantiate_generic_type_mono(
                                eff,
                                vec![MonoArg::Type(expected)],
                                expr.span,
                            )
                            .ok();
                    }
                }
                wrapped.and_then(|w| self.unwrap_iter_collect_item_use(inner, name, w))
            }
            ExprKind::Call { callee, args } if args.len() == 1 => {
                if let ExprKind::Path { segs, .. } = &callee.kind {
                    let last = segs.last().map(String::as_str);
                    if let TypeKind::Enum(et) = self.sema.types.get(expected).clone()
                        && let Some(v) = et
                            .variants
                            .iter()
                            .find(|v| Some(v.name.as_str()) == last && v.fields.len() == 1)
                    {
                        return self.unwrap_iter_collect_item_use(&args[0], name, v.fields[0].ty);
                    }
                    if let TypeKind::Struct(st) = self.sema.types.get(expected).clone()
                        && st.fields.len() == 1
                    {
                        return self.unwrap_iter_collect_item_use(&args[0], name, st.fields[0].ty);
                    }
                }
                None
            }
            ExprKind::StructLit { fields, .. } => {
                if let TypeKind::Struct(st) = self.sema.types.get(expected).clone() {
                    for (fname, fval) in fields {
                        if expr_mentions_ident(fval, name)
                            && let Some(sf) = st.fields.iter().find(|f| f.name == *fname)
                            && let Some(t) = self.unwrap_iter_collect_item_use(fval, name, sf.ty)
                        {
                            return Some(t);
                        }
                    }
                }
                None
            }
            ExprKind::Tuple(es) => {
                if let TypeKind::Tuple(tt) = self.sema.types.get(expected).clone()
                    && tt.elems.len() == es.len()
                {
                    for (e, &ty) in es.iter().zip(tt.elems.iter()) {
                        if let Some(t) = self.unwrap_iter_collect_item_use(e, name, ty) {
                            return Some(t);
                        }
                    }
                }
                None
            }
            ExprKind::Block { block, .. } => block
                .tail
                .as_deref()
                .and_then(|te| self.unwrap_iter_collect_item_use(te, name, expected)),
            _ => None,
        }
    }

    pub(super) fn infer_iter_item_hint_from_uses(
        &mut self,
        name: &str,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
    ) -> Option<TypeId> {
        let env_mark = self.hint_env.len();
        let mut found = None;
        for (st_idx, st) in rem_stmts.iter().enumerate() {
            match &st.kind {
                StmtKind::Expr { expr, .. } => {
                    if let Some(t) = self.scan_expr_for_iter_item_use(name, expr) {
                        found = Some(t);
                        break;
                    }
                }
                StmtKind::Let {
                    pat,
                    ty,
                    init: Some(ie),
                    ..
                } => {
                    let ann = ty
                        .as_ref()
                        .filter(|te| !type_expr_has_infer(te))
                        .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok())
                        .or_else(|| {
                            if expr_mentions_ident(ie, name)
                                && let PatKind::Ident {
                                    name: vname,
                                    subpat: None,
                                    ..
                                } = &pat.kind
                                && vname != name
                            {
                                let prev_tgid = self.hint_target_gid;
                                if let Some(TypeExpr {
                                    kind: TypeExprKind::Path { segs, .. },
                                    ..
                                }) = ty
                                    && let Some(raw_g) =
                                        self.sema.resolve_generic_type_path(segs, self.mod_id)
                                {
                                    self.hint_target_gid =
                                        Some(self.unwrap_generic_type_alias(raw_g));
                                }
                                let r = self.infer_local_hint(
                                    vname,
                                    &rem_stmts[st_idx + 1..],
                                    tail,
                                    block_expected,
                                );
                                self.hint_target_gid = prev_tgid;
                                r
                            } else {
                                None
                            }
                        });
                    if let Some(at) = ann
                        && let Some(t) = self.unwrap_iter_collect_item_use(ie, name, at)
                    {
                        found = Some(t);
                        break;
                    }
                    if let Some(t) = self.scan_expr_for_iter_item_use(name, ie) {
                        found = Some(t);
                        break;
                    }
                    if pat_binds_name(pat, name) {
                        break;
                    }
                    let bty = ann.or_else(|| self.quick_infer_expr_ty(ie)).or_else(|| {
                        if let PatKind::Ident {
                            name: vname,
                            subpat: None,
                            ..
                        } = &pat.kind
                        {
                            self.infer_local_hint(
                                vname,
                                &rem_stmts[st_idx + 1..],
                                tail,
                                block_expected,
                            )
                        } else {
                            None
                        }
                    });
                    if let Some(bt) = bty {
                        self.push_pat_hint_bindings(pat, bt, name);
                    }
                }
                StmtKind::Let { pat, .. } => {
                    if pat_binds_name(pat, name) {
                        break;
                    }
                }
                StmtKind::Item(_) => {}
            }
        }
        if found.is_none()
            && let (Some(te), Some(exp)) = (tail, block_expected)
        {
            found = self.unwrap_iter_collect_item_use(te, name, exp);
        }
        if found.is_none() {
            found = tail.and_then(|te| self.scan_expr_for_iter_item_use(name, te));
        }
        self.hint_env.truncate(env_mark);
        found
    }

    fn scan_expr_for_iter_item_use(&mut self, name: &str, expr: &Expr) -> Option<TypeId> {
        let is_next_call = |e: &Expr| -> bool {
            matches!(
                &e.kind,
                ExprKind::MethodCall { receiver, method, args, .. }
                    if method == "next" && args.is_empty() && is_var_path(receiver, name)
            )
        };
        let is_next_unwrap = |e: &Expr| -> bool {
            matches!(
                &e.kind,
                ExprKind::MethodCall { receiver, method, .. }
                    if matches!(method.as_str(), "unwrap" | "expect") && is_next_call(receiver)
            )
        };
        match &expr.kind {
            ExprKind::Assign { lhs, rhs } => {
                let mut cur = rhs.as_ref();
                let mut unwraps = 0usize;
                let mut saw_res = false;
                loop {
                    match &cur.kind {
                        ExprKind::Try(inner) => {
                            unwraps += 1;
                            cur = inner;
                        }
                        ExprKind::MethodCall {
                            receiver, method, ..
                        } if matches!(
                            method.as_str(),
                            "ok_or" | "ok_or_else" | "map_err" | "context" | "with_context"
                        ) =>
                        {
                            if method == "map_err" {
                                saw_res = true;
                            }
                            cur = receiver;
                        }
                        ExprKind::MethodCall {
                            receiver, method, ..
                        } if matches!(method.as_str(), "unwrap" | "expect") => {
                            unwraps += 1;
                            cur = receiver;
                        }
                        _ => break,
                    }
                }
                if is_next_call(cur)
                    && unwraps >= 1
                    && let Some(lt) = self.quick_infer_expr_ty(lhs)
                {
                    if (unwraps >= 2 || saw_res)
                        && let Some(rgid) = self.sema.core_result_gid()
                        && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                            rgid,
                            vec![MonoArg::Type(lt), MonoArg::Type(TY_UNIT)],
                            expr.span,
                        )
                    {
                        return Some(rt);
                    }
                    return Some(lt);
                }
                self.scan_expr_for_iter_item_use(name, lhs)
                    .or_else(|| self.scan_expr_for_iter_item_use(name, rhs))
            }
            ExprKind::AssertEq { lhs, rhs, .. }
            | ExprKind::Binary {
                op: BinOpKind::Eq | BinOpKind::Ne,
                lhs,
                rhs,
            } => {
                if is_next_unwrap(lhs)
                    && let Some(t) = self.quick_infer_expr_ty_ex(rhs, true)
                {
                    return Some(t);
                }
                if is_next_unwrap(rhs)
                    && let Some(t) = self.quick_infer_expr_ty_ex(lhs, true)
                {
                    return Some(t);
                }
                if is_next_call(lhs)
                    && let Some(ot) = self.quick_infer_expr_ty_ex(rhs, true)
                    && let TypeKind::Enum(et) = self.sema.types.get(ot)
                    && let Some(sv) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Some" && v.fields.len() == 1)
                {
                    return Some(sv.fields[0].ty);
                }
                if is_next_call(rhs)
                    && let Some(ot) = self.quick_infer_expr_ty_ex(lhs, true)
                    && let TypeKind::Enum(et) = self.sema.types.get(ot)
                    && let Some(sv) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Some" && v.fields.len() == 1)
                {
                    return Some(sv.fields[0].ty);
                }
                self.scan_expr_for_iter_item_use(name, lhs)
                    .or_else(|| self.scan_expr_for_iter_item_use(name, rhs))
            }
            ExprKind::Return { value: Some(inner) } => self
                .unwrap_iter_collect_item_use(inner, name, self.ret_ty)
                .or_else(|| self.scan_expr_for_iter_item_use(name, inner)),
            ExprKind::Try(inner) | ExprKind::Unary { expr: inner, .. } => {
                self.scan_expr_for_iter_item_use(name, inner)
            }
            ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                self.infer_iter_item_hint_from_uses(name, &block.stmts, block.tail.as_deref(), None)
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => self
                .scan_expr_for_iter_item_use(name, cond)
                .or_else(|| {
                    self.infer_iter_item_hint_from_uses(
                        name,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        None,
                    )
                })
                .or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_for_iter_item_use(name, e))
                }),
            ExprKind::While { cond, body, .. } => {
                self.scan_expr_for_iter_item_use(name, cond).or_else(|| {
                    self.infer_iter_item_hint_from_uses(
                        name,
                        &body.stmts,
                        body.tail.as_deref(),
                        None,
                    )
                })
            }
            ExprKind::WhileLet {
                pat,
                scrutinee,
                body,
                ..
            } => {
                if is_next_call(scrutinee)
                    && let PatKind::TupleStruct { path, elems, .. } = &pat.kind
                    && elems.len() == 1
                    && path.last().map(String::as_str) == Some("Some")
                    && let PatKind::Ident {
                        name: bname,
                        subpat: None,
                        ..
                    } = &elems[0].kind
                    && bname != name
                    && let Some(item_ty) =
                        self.scan_stmts_for_var_hint(bname, &body.stmts, body.tail.as_deref(), None)
                {
                    return Some(item_ty);
                }
                self.scan_expr_for_iter_item_use(name, scrutinee)
                    .or_else(|| {
                        if pat_binds_name(pat, name) {
                            return None;
                        }
                        self.infer_iter_item_hint_from_uses(
                            name,
                            &body.stmts,
                            body.tail.as_deref(),
                            None,
                        )
                    })
            }
            ExprKind::For {
                pat, iter, body, ..
            } => {
                if is_var_path(iter, name)
                    && let PatKind::Ident {
                        name: bname,
                        subpat: None,
                        ..
                    } = &pat.kind
                    && bname != name
                    && let Some(item_ty) =
                        self.scan_stmts_for_var_hint(bname, &body.stmts, body.tail.as_deref(), None)
                {
                    return Some(item_ty);
                }
                if pat_binds_name(pat, name) {
                    return None;
                }
                let mark = self.hint_env.len();
                let elem_ty = self.infer_for_iter_elem_ty(iter, false).or_else(|| {
                    if let ExprKind::Range {
                        start: Some(lo),
                        end: Some(hi),
                        ..
                    } = &iter.kind
                        && is_untyped_int_expr(lo)
                        && is_untyped_int_expr(hi)
                    {
                        Some(TY_I32)
                    } else {
                        None
                    }
                });
                if let Some(et) = elem_ty {
                    self.push_pat_hint_bindings(pat, et, name);
                }
                let res = self.infer_iter_item_hint_from_uses(
                    name,
                    &body.stmts,
                    body.tail.as_deref(),
                    None,
                );
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::Match { scrutinee, arms } => {
                if let Some(t) = self.scan_expr_for_iter_item_use(name, scrutinee) {
                    return Some(t);
                }
                let sty = self.quick_infer_expr_ty(scrutinee);
                for a in arms {
                    if pat_binds_name(&a.pat, name) {
                        continue;
                    }
                    let mark = self.hint_env.len();
                    if let Some(st) = sty {
                        self.push_pat_hint_bindings(&a.pat, st, name);
                    }
                    let res = self.scan_expr_for_iter_item_use(name, &a.body);
                    self.hint_env.truncate(mark);
                    if res.is_some() {
                        return res;
                    }
                }
                None
            }
            ExprKind::MethodCall {
                receiver,
                method,
                ty_args,
                args,
                ..
            } => {
                if method == "collect"
                    && args.is_empty()
                    && ty_args.len() == 1
                    && is_var_path(receiver, name)
                    && let GenericArg::Type(te) = &ty_args[0]
                    && !type_expr_has_infer(te)
                    && let Ok(cty) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                    && let Some(item_ty) = self.extract_collect_item_ty(cty, expr.span)
                {
                    return Some(item_ty);
                }
                fn is_iter_chain_of(e: &Expr, name: &str) -> bool {
                    if is_var_path(e, name) {
                        return true;
                    }
                    match &e.kind {
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr,
                        } => is_iter_chain_of(expr, name),
                        ExprKind::MethodCall {
                            receiver,
                            method,
                            args,
                            ..
                        } if method == "chain" && args.len() == 1 => {
                            is_iter_chain_of(receiver, name) || is_iter_chain_of(&args[0], name)
                        }
                        ExprKind::MethodCall {
                            receiver, method, ..
                        } if matches!(
                            method.as_str(),
                            "clone"
                                | "into_iter"
                                | "iter"
                                | "rev"
                                | "filter"
                                | "take"
                                | "skip"
                                | "inspect"
                                | "peekable"
                                | "fuse"
                                | "cycle"
                                | "step_by"
                        ) =>
                        {
                            is_iter_chain_of(receiver, name)
                        }
                        _ => false,
                    }
                }
                if method == "chain" && args.len() == 1 {
                    if is_iter_chain_of(&args[0], name)
                        && let Some(ih) = self
                            .rpit_iter_item
                            .or_else(|| self.infer_for_iter_elem_ty(receiver, false))
                    {
                        return Some(ih);
                    }
                    if is_iter_chain_of(receiver, name)
                        && let Some(ih) = self
                            .rpit_iter_item
                            .or_else(|| self.infer_for_iter_elem_ty(&args[0], false))
                    {
                        return Some(ih);
                    }
                }
                if is_iter_chain_of(receiver, name) {
                    let is_ref_elem = matches!(
                        method.as_str(),
                        "find" | "filter" | "min_by_key" | "max_by_key" | "inspect"
                    );
                    let closure_and_param = if method == "fold" && args.len() == 2 {
                        Some((&args[1], 1usize))
                    } else if matches!(
                        method.as_str(),
                        "find"
                            | "filter"
                            | "any"
                            | "all"
                            | "min_by_key"
                            | "max_by_key"
                            | "map"
                            | "flat_map"
                            | "filter_map"
                            | "for_each"
                            | "position"
                    ) && args.len() == 1
                    {
                        Some((&args[0], 0usize))
                    } else {
                        None
                    };
                    if let Some((carg, pidx)) = closure_and_param
                        && let ExprKind::Closure {
                            params: cparams,
                            body: cbody,
                            ..
                        } = &carg.kind
                        && let Some(cp) = cparams.get(pidx)
                        && let Some(pname) = match &cp.pat.kind {
                            PatKind::Ident { name: pn, .. } => Some(pn.as_str()),
                            PatKind::Ref { inner, .. } => match &inner.kind {
                                PatKind::Ident { name: pn, .. } => Some(pn.as_str()),
                                _ => None,
                            },
                            _ => None,
                        }
                        && let Some(raw_ht) = self.scan_expr_for_var_hint(pname, cbody)
                    {
                        let ht = if is_ref_elem {
                            self.sema.types.deref_inner(raw_ht).unwrap_or(raw_ht)
                        } else {
                            raw_ht
                        };
                        if !self.sema.types.is_unsized(ht) {
                            return Some(ht);
                        }
                    }
                }
                // Check if `name` is passed as an arg to a method whose param has an
                // `IntoIterator<Item = T>` or `Iterator<Item = T>` bound (e.g.
                // `ocx.register_obligations(obligations)`).
                if let Some(arg_idx) = args.iter().position(|a| is_iter_chain_of(a, name))
                    && let Some(rty) = self.quick_infer_expr_ty(receiver)
                {
                    let deref_tid = self.sema.core_trait_id("ops", "Deref");
                    let mut cur_rty = rty;
                    let mut found_m = None;
                    let mut resolved_rty = rty;
                    for _ in 0..5 {
                        let base_rty = self.sema.types.deref_inner(cur_rty).unwrap_or(cur_rty);
                        if let Some(m) = self
                            .sema
                            .find_generic_impl_method(base_rty, method)
                            .map(|(_, isub, fd, _, fmod, _)| (isub, fd, fmod))
                            .or_else(|| {
                                self.sema
                                    .find_trait_impl_method(base_rty, method, None)
                                    .map(|(_, isub, fd, _, fmod, _)| (isub, fd, fmod))
                            })
                        {
                            found_m = Some(m);
                            resolved_rty = base_rty;
                            break;
                        }
                        let next = self
                            .sema
                            .box_inner_ty(base_rty)
                            .or_else(|| self.sema.rc_inner_ty(base_rty))
                            .or_else(|| {
                                deref_tid.and_then(|dtid| {
                                    self.sema.resolve_assoc_type(base_rty, Some(dtid), "Target")
                                })
                            });
                        let Some(nt) = next else {
                            break;
                        };
                        if nt == cur_rty || nt == base_rty {
                            break;
                        }
                        cur_rty = nt;
                    }
                    if let Some((isub, fd, fmod)) = found_m
                        && !(method == "extend" && self.sema.is_string_ty(resolved_rty))
                        && let Some(FnParam::Typed { ty: pte, .. }) = fd.params.get(arg_idx + 1)
                        && let Some(item_te) = match &pte.kind {
                            TypeExprKind::ImplTrait { assoc_bounds, .. } => {
                                assoc_bounds.iter().find_map(|(bp, an, ate)| {
                                    (an == "Item"
                                        && matches!(
                                            bp.last().map(String::as_str),
                                            Some("IntoIterator" | "Iterator")
                                        ))
                                    .then(|| ate.clone())
                                })
                            }
                            TypeExprKind::Path {
                                segs: psegs,
                                args: pargs,
                            } if psegs.len() == 1 && pargs.is_empty() => {
                                fd.generics.iter().find_map(|gp| match gp {
                                    GenericParam::Type {
                                        name: gname,
                                        assoc_bounds,
                                        ..
                                    } if *gname == psegs[0] => {
                                        assoc_bounds.iter().find_map(|(bp, an, ate)| {
                                            (an == "Item"
                                                && matches!(
                                                    bp.last().map(String::as_str),
                                                    Some("IntoIterator" | "Iterator")
                                                ))
                                            .then(|| ate.clone())
                                        })
                                    }
                                    _ => None,
                                })
                            }
                            _ => None,
                        }
                        && let Some(item_ty) = self.try_resolve_under(
                            &item_te,
                            fmod,
                            Some(resolved_rty),
                            Some(&isub),
                            &BTreeMap::new(),
                            &BTreeMap::new(),
                        )
                        && !self.sema.types.is_unsized(item_ty)
                    {
                        return Some(item_ty);
                    }
                }
                self.scan_expr_for_iter_item_use(name, receiver)
                    .or_else(|| {
                        args.iter()
                            .find_map(|a| self.scan_expr_for_iter_item_use(name, a))
                    })
            }
            ExprKind::Call { callee, args } => {
                if let Some(arg_idx) = args.iter().position(|a| is_var_path(a, name))
                    && let ExprKind::Path { segs, .. } = &callee.kind
                {
                    let found_fn = if let Some(gfid) =
                        self.sema.resolve_generic_fn_path(segs, self.mod_id)
                    {
                        let gf = &self.sema.generic_fns[gfid.0 as usize];
                        Some((gf.decl.clone(), gf.mod_id, None, None))
                    } else if segs.len() >= 2
                        && let Some(pty) = self.sema.resolve_type_path(
                            &segs[..segs.len() - 1],
                            self.mod_id,
                            self.self_ty,
                        )
                        && let Some((_, isub, fd, _, fmod, _)) = self
                            .sema
                            .find_generic_impl_method(pty, segs.last().unwrap())
                            .or_else(|| {
                                self.sema
                                    .find_trait_impl_method(pty, segs.last().unwrap(), None)
                            })
                    {
                        Some((fd, fmod, Some(pty), Some(isub)))
                    } else {
                        None
                    };
                    if let Some((fd, fmod, fn_self, isub)) = found_fn
                        && let Some(FnParam::Typed { ty: pte, .. }) = fd.params.get(arg_idx)
                        && let Some(item_te) = match &pte.kind {
                            TypeExprKind::ImplTrait { assoc_bounds, .. } => {
                                assoc_bounds.iter().find_map(|(bp, an, ate)| {
                                    (an == "Item"
                                        && matches!(
                                            bp.last().map(String::as_str),
                                            Some("IntoIterator" | "Iterator")
                                        ))
                                    .then(|| ate.clone())
                                })
                            }
                            TypeExprKind::Path {
                                segs: psegs,
                                args: pargs,
                            } if psegs.len() == 1 && pargs.is_empty() => {
                                fd.generics.iter().find_map(|gp| match gp {
                                    GenericParam::Type {
                                        name: gname,
                                        assoc_bounds,
                                        ..
                                    } if *gname == psegs[0] => {
                                        assoc_bounds.iter().find_map(|(bp, an, ate)| {
                                            (an == "Item"
                                                && matches!(
                                                    bp.last().map(String::as_str),
                                                    Some("IntoIterator" | "Iterator")
                                                ))
                                            .then(|| ate.clone())
                                        })
                                    }
                                    _ => None,
                                })
                            }
                            _ => None,
                        }
                        && let Some(item_ty) = self.try_resolve_under(
                            &item_te,
                            fmod,
                            fn_self,
                            isub.as_ref(),
                            &BTreeMap::new(),
                            &BTreeMap::new(),
                        )
                        && !self.sema.types.is_unsized(item_ty)
                    {
                        return Some(item_ty);
                    }
                }
                self.scan_expr_for_iter_item_use(name, callee).or_else(|| {
                    args.iter()
                        .find_map(|a| self.scan_expr_for_iter_item_use(name, a))
                })
            }
            ExprKind::Closure { params, body, .. } => {
                if params.iter().any(|p| pat_binds_name(&p.pat, name)) {
                    return None;
                }
                let mark = self.hint_env.len();
                for p in params {
                    if let Some(te) = &p.ty
                        && !type_expr_has_infer(te)
                        && let Ok(pty) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                    {
                        self.push_pat_hint_bindings(&p.pat, pty, name);
                    }
                }
                let res = self.scan_expr_for_iter_item_use(name, body);
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::StructLit { fields, base, .. } => fields
                .iter()
                .find_map(|(_, fval)| self.scan_expr_for_iter_item_use(name, fval))
                .or_else(|| {
                    base.as_deref()
                        .and_then(|b| self.scan_expr_for_iter_item_use(name, b))
                }),
            _ => None,
        }
    }

    pub(in crate::rust::sema) fn infer_local_hint(
        &mut self,
        name: &str,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
    ) -> Option<TypeId> {
        self.scan_stmts_for_var_hint(name, rem_stmts, tail, block_expected)
    }

    pub(super) fn infer_unwrap_ret_hint(
        &mut self,
        name: &str,
        init: &Expr,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
    ) -> Option<TypeId> {
        let ExprKind::Call { callee, .. } = &init.kind else {
            return None;
        };
        let ExprKind::Path {
            segs,
            parent_ty_args,
            ty_args,
        } = &callee.kind
        else {
            return None;
        };
        if !parent_ty_args.is_empty() || !ty_args.is_empty() {
            return None;
        }
        let gfid = self.sema.resolve_generic_fn_path(segs, self.mod_id)?;
        let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
        let ret_te = tpl.decl.ret.as_ref()?;
        let TypeExprKind::Path {
            segs: rsegs,
            args: rargs,
        } = &ret_te.kind
        else {
            return None;
        };
        let rgid = self.sema.resolve_generic_type_path(rsegs, tpl.mod_id)?;
        let res_gid = self.sema.core_result_gid()?;
        if self.unwrap_generic_type_alias(rgid) != res_gid || rargs.len() != 2 {
            return None;
        }
        let GenericArg::Type(err_te) = &rargs[1] else {
            return None;
        };
        let err_ty = self.sema.resolve_type(err_te, tpl.mod_id, None).ok()?;
        let is_unwrap_of = |e: &Expr| -> bool {
            matches!(
                &e.kind,
                ExprKind::MethodCall { receiver, method, .. }
                    if matches!(method.as_str(), "unwrap" | "expect")
                        && is_var_path(receiver, name)
            )
        };
        let mut inner_exp: Option<TypeId> = None;
        if let (Some(te), Some(exp)) = (tail, block_expected)
            && is_unwrap_of(te)
        {
            inner_exp = Some(exp);
        }
        if inner_exp.is_none() && !self.is_inferring_ret {
            for st in rem_stmts {
                if let StmtKind::Expr {
                    expr:
                        Expr {
                            kind: ExprKind::Return { value: Some(v) },
                            ..
                        },
                    ..
                } = &st.kind
                    && is_unwrap_of(v)
                {
                    inner_exp = Some(self.ret_ty);
                    break;
                }
            }
        }
        let ok_ty = inner_exp?;
        self.sema
            .instantiate_generic_type_mono(
                res_gid,
                vec![MonoArg::Type(ok_ty), MonoArg::Type(err_ty)],
                init.span,
            )
            .ok()
    }

    pub(super) fn infer_pat_hint_from_block(
        &mut self,
        pat: &Pat,
        stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        let prev = self.in_pat_hint_scan;
        self.in_pat_hint_scan = true;
        let res = self.infer_pat_hint_from_block_inner(pat, stmts, tail);
        self.in_pat_hint_scan = prev;
        res
    }

    fn infer_pat_hint_from_block_inner(
        &mut self,
        pat: &Pat,
        stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        match &pat.kind {
            PatKind::Ident {
                name, subpat: None, ..
            } => self.infer_local_hint(name, stmts, tail, None),
            PatKind::Ref { inner, .. } => self.infer_pat_hint_from_block(inner, stmts, tail),
            PatKind::Tuple {
                elems: ps,
                rest_pos: None,
            } if !ps.is_empty() => {
                let mut raw = Vec::with_capacity(ps.len());
                let mut any_found = false;
                for p in ps {
                    let h = self.infer_pat_hint_from_block(p, stmts, tail);
                    if h.is_some() {
                        any_found = true;
                    }
                    raw.push(h);
                }
                if !any_found {
                    return None;
                }
                let elems: Vec<TypeId> = raw.into_iter().map(|h| h.unwrap_or(TY_I32)).collect();
                Some(self.sema.types.intern_tuple(elems))
            }
            PatKind::TupleStruct {
                path,
                elems: ps,
                rest_pos: None,
            } if !ps.is_empty() => {
                let gid = self.sema.resolve_generic_type_path(path, self.mod_id)?;
                let tpl = self.sema.generic_types[gid.0 as usize].clone();
                let crate::rust::sema::generics::GenericTypeKind::Struct(sd) = &tpl.kind else {
                    return None;
                };
                let StructKind::Tuple(tfs) = &sd.kind else {
                    return None;
                };
                if tfs.len() != ps.len() {
                    return None;
                }
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                for (p, f) in ps.iter().zip(tfs.iter()) {
                    if let Some(ht) = self.infer_pat_hint_from_block(p, stmts, tail) {
                        self.sema.unify_type_expr(
                            &f.ty,
                            ht,
                            &tpl.generics,
                            &mut inf_t,
                            &mut inf_c,
                            tpl.mod_id,
                            None,
                        );
                    }
                }
                let (_, margs) = self
                    .finalize_generic_bindings(
                        &tpl.name,
                        &tpl.generics,
                        &inf_t,
                        &inf_c,
                        tpl.mod_id,
                        pat.span,
                    )
                    .ok()?;
                self.sema
                    .instantiate_generic_type_mono(gid, margs, pat.span)
                    .ok()
            }
            _ => None,
        }
    }

    pub(super) fn adapt_pat_hint_to_expr(&mut self, hint: TypeId, expr: &Expr) -> Option<TypeId> {
        if is_untyped_int_expr(expr) {
            return self.sema.types.is_int(hint).then_some(hint);
        }
        if is_untyped_float_expr(expr) {
            return self.sema.types.is_float(hint).then_some(hint);
        }
        match &expr.kind {
            ExprKind::Range {
                start,
                end,
                inclusive,
            } => {
                let elem = self
                    .sema
                    .vec_elem_ty(hint)
                    .or_else(|| self.sema.types.is_int(hint).then_some(hint))?;
                let rname = match (start.is_some(), end.is_some(), *inclusive) {
                    (true, true, false) => "Range",
                    (true, true, true) => "RangeInclusive",
                    (true, false, false) => "RangeFrom",
                    (false, true, false) => "RangeTo",
                    (false, true, true) => "RangeToInclusive",
                    _ => return None,
                };
                let gid = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("ops"),
                        String::from(rname),
                    ],
                    self.mod_id,
                )?;
                self.sema
                    .instantiate_generic_type_mono(gid, vec![MonoArg::Type(elem)], expr.span)
                    .ok()
            }
            ExprKind::Tuple(es) => {
                let TypeKind::Tuple(ts) = self.sema.types.get(hint).clone() else {
                    return None;
                };
                if es.len() != ts.elems.len() {
                    return None;
                }
                let mut out = Vec::with_capacity(es.len());
                for (e, &t) in es.iter().zip(ts.elems.iter()) {
                    out.push(self.adapt_pat_hint_to_expr(t, e)?);
                }
                Some(self.sema.types.intern_tuple(out))
            }
            _ => {
                if !super::ast_util::expr_needs_inference_hint(expr) {
                    self.quick_infer_expr_ty(expr).or(Some(hint))
                } else {
                    Some(hint)
                }
            }
        }
    }

    fn is_var_or_guard_path(mut e: &Expr, var: &str) -> bool {
        loop {
            if is_var_path(e, var) {
                return true;
            }
            match &e.kind {
                ExprKind::Unary {
                    op: UnaryOp::Deref | UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr: inner,
                } => e = inner,
                ExprKind::MethodCall {
                    receiver,
                    method,
                    args,
                    ..
                } if args.is_empty()
                    && matches!(
                        method.as_str(),
                        "lock"
                            | "try_lock"
                            | "read"
                            | "write"
                            | "borrow"
                            | "borrow_mut"
                            | "get_mut"
                            | "as_mut"
                            | "as_ref"
                            | "unwrap"
                            | "deref"
                            | "deref_mut"
                            | "clone"
                    ) =>
                {
                    e = receiver;
                }
                ExprKind::MethodCall {
                    receiver,
                    method,
                    args,
                    ..
                } if args.len() == 1 && method == "expect" => {
                    e = receiver;
                }
                _ => return false,
            }
        }
    }

    fn scan_stmts_for_iter_find_elem_ty(
        &mut self,
        var: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        let mut check_expr = |e: &Expr| -> Option<TypeId> {
            let ExprKind::IfLet {
                pat,
                scrutinee: scrut,
                then_blk,
                ..
            } = &e.kind
            else {
                return None;
            };
            let PatKind::TupleStruct { path, elems, .. } = &pat.kind else {
                return None;
            };
            if path.last().map(String::as_str) != Some("Some") || elems.len() != 1 {
                return None;
            }
            let PatKind::Ident {
                name: elem_name,
                subpat: None,
                ..
            } = &elems[0].kind
            else {
                return None;
            };
            let is_ref_iter = match &scrut.kind {
                ExprKind::MethodCall {
                    receiver, method, ..
                } if matches!(method.as_str(), "find" | "next" | "last" | "min" | "max") => {
                    if let ExprKind::MethodCall {
                        receiver: inner,
                        method: im,
                        args: iargs,
                        ..
                    } = &receiver.kind
                        && iargs.is_empty()
                        && Self::is_var_or_guard_path(inner, var)
                    {
                        match im.as_str() {
                            "iter" | "iter_mut" => Some(true),
                            "into_iter" => Some(false),
                            _ => None,
                        }
                    } else {
                        None
                    }
                }
                ExprKind::MethodCall {
                    receiver,
                    method,
                    args,
                    ..
                } if args.is_empty()
                    && matches!(method.as_str(), "first" | "last" | "first_mut" | "last_mut")
                    && Self::is_var_or_guard_path(receiver.as_ref(), var) =>
                {
                    Some(true)
                }
                _ => None,
            }?;
            let raw =
                self.infer_local_hint(elem_name, &then_blk.stmts, then_blk.tail.as_deref(), None)?;
            if is_ref_iter {
                Some(self.sema.types.deref_inner(raw).unwrap_or(raw))
            } else {
                Some(raw)
            }
        };
        for st in stmts {
            if let StmtKind::Expr { expr, .. } = &st.kind
                && let Some(t) = check_expr(expr)
            {
                return Some(t);
            }
        }
        tail.and_then(check_expr)
    }

    pub(super) fn scan_stmts_for_method_args(
        &mut self,
        var: &str,
        methods: &[&str],
        arity: usize,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
    ) -> Option<Vec<TypeId>> {
        if !stmts_have_var_and_method(stmts, tail, var, methods) {
            return None;
        }
        self.scan_stmts_for_method_args_inner(var, methods, arity, None, stmts, tail, default_nums)
    }

    #[allow(clippy::too_many_arguments)]
    fn scan_stmts_for_single_method_arg(
        &mut self,
        var: &str,
        method: &str,
        arity: usize,
        arg_idx: usize,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
    ) -> Option<TypeId> {
        let methods = [method];
        if !stmts_have_var_and_method(stmts, tail, var, &methods) {
            return None;
        }
        self.scan_stmts_for_method_args_inner(
            var,
            &methods,
            arity,
            Some(arg_idx),
            stmts,
            tail,
            default_nums,
        )
        .and_then(|v| v.into_iter().next())
    }

    #[allow(clippy::too_many_arguments)]
    fn scan_stmts_for_method_args_inner(
        &mut self,
        var: &str,
        methods: &[&str],
        arity: usize,
        only_arg: Option<usize>,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
    ) -> Option<Vec<TypeId>> {
        let env_mark = self.hint_env.len();
        let mut found = None;
        for (si, st) in stmts.iter().enumerate() {
            match &st.kind {
                StmtKind::Let {
                    pat,
                    ty,
                    init,
                    else_blk,
                } => {
                    if let Some(ie) = init
                        && let Some(ts) = self.scan_expr_for_method_args(
                            var,
                            methods,
                            arity,
                            only_arg,
                            ie,
                            default_nums,
                        )
                    {
                        found = Some(ts);
                        break;
                    }
                    if methods.contains(&"insert")
                        && arity == 2
                        && only_arg.is_none()
                        && self.ctor_hint_depth < 4
                        && let Some(ie) = init
                        && let ExprKind::MethodCall {
                            receiver: or_recv,
                            method: or_m,
                            args: or_args,
                            ..
                        } = &ie.kind
                        && or_m == "or_insert_with"
                        && or_args.len() == 1
                        && let ExprKind::MethodCall {
                            receiver: entry_recv,
                            method: entry_m,
                            args: entry_args,
                            ..
                        } = &or_recv.kind
                        && entry_m == "entry"
                        && entry_args.len() == 1
                        && is_var_path(entry_recv, var)
                        && let ExprKind::Closure {
                            params: cparams,
                            body: cbody,
                            ..
                        } = &or_args[0].kind
                        && cparams.is_empty()
                        && let Some(kt) = self.quick_infer_expr_ty_ex(&entry_args[0], default_nums)
                    {
                        let inner_pat = match &pat.kind {
                            PatKind::Ref { inner, .. } => inner.as_ref(),
                            _ => pat,
                        };
                        let (c_stmts, c_tail) = match &cbody.kind {
                            ExprKind::Block { block, .. } => {
                                (block.stmts.as_slice(), block.tail.as_deref())
                            }
                            _ => (&[][..], Some(cbody.as_ref())),
                        };
                        if let PatKind::Tuple {
                            elems: pat_elems, ..
                        } = &inner_pat.kind
                            && let Some(Expr {
                                kind: ExprKind::Tuple(val_elems),
                                ..
                            }) = c_tail
                            && pat_elems.len() == val_elems.len()
                            && !pat_elems.is_empty()
                        {
                            let cmark = self.hint_env.len();
                            for cst in c_stmts {
                                if let StmtKind::Let {
                                    pat: cpat,
                                    ty: cty,
                                    init: cinit,
                                    ..
                                } = &cst.kind
                                {
                                    let bt = cty
                                        .as_ref()
                                        .filter(|te| !type_expr_has_infer(te))
                                        .and_then(|te| {
                                            self.sema
                                                .resolve_type(te, self.mod_id, self.self_ty)
                                                .ok()
                                        })
                                        .or_else(|| {
                                            cinit.as_ref().and_then(|cie| {
                                                self.quick_infer_expr_ty_ex(cie, default_nums)
                                            })
                                        });
                                    if let Some(bt) = bt {
                                        self.push_pat_hint_bindings(cpat, bt, var);
                                    }
                                }
                            }
                            let mut vt_elems = Vec::with_capacity(val_elems.len());
                            let mut all_ok = true;
                            for (pel, vel) in pat_elems.iter().zip(val_elems.iter()) {
                                let et =
                                    self.quick_infer_expr_ty_ex(vel, default_nums).or_else(|| {
                                        let PatKind::Ident {
                                            name: bname,
                                            subpat: None,
                                            ..
                                        } = &pel.kind
                                        else {
                                            return None;
                                        };
                                        self.ctor_hint_depth += 1;
                                        let h = self.infer_collection_ctor_hint(
                                            bname,
                                            vel,
                                            &stmts[si + 1..],
                                            tail,
                                            None,
                                            default_nums,
                                        );
                                        self.ctor_hint_depth -= 1;
                                        h
                                    });
                                if let Some(et) = et {
                                    vt_elems.push(et);
                                } else {
                                    all_ok = false;
                                    break;
                                }
                            }
                            self.hint_env.truncate(cmark);
                            if all_ok {
                                found = Some(vec![kt, self.sema.types.intern_tuple(vt_elems)]);
                                break;
                            }
                        }
                    }
                    if let Some(eb) = else_blk
                        && let Some(ts) = self.scan_stmts_for_method_args_inner(
                            var,
                            methods,
                            arity,
                            only_arg,
                            &eb.stmts,
                            eb.tail.as_deref(),
                            default_nums,
                        )
                    {
                        found = Some(ts);
                        break;
                    }
                    let is_var_clone_init = |ie: &Expr| -> bool {
                        if Self::is_var_or_guard_path(ie, var) {
                            return true;
                        }
                        match &ie.kind {
                            ExprKind::Call { callee, args } if args.len() == 1 => {
                                matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, .. }
                                        if segs.last().map(String::as_str) == Some("clone")
                                ) && Self::is_var_or_guard_path(&args[0], var)
                            }
                            _ => false,
                        }
                    };
                    if pat_binds_name(pat, var) {
                        if init.as_ref().is_some_and(is_var_clone_init) {
                            continue;
                        }
                        break;
                    }
                    if let PatKind::Ident {
                        name: bname,
                        subpat: None,
                        ..
                    } = &pat.kind
                        && bname != var
                        && init.as_ref().is_some_and(is_var_clone_init)
                        && let Some(ts) = self.scan_stmts_for_method_args_inner(
                            bname,
                            methods,
                            arity,
                            only_arg,
                            &stmts[si + 1..],
                            tail,
                            default_nums,
                        )
                    {
                        found = Some(ts);
                        break;
                    }
                    if methods.contains(&"insert")
                        && arity == 2
                        && only_arg.is_none()
                        && let Some(Expr {
                            kind:
                                ExprKind::MethodCall {
                                    receiver: or_recv,
                                    method: or_m,
                                    args: or_args,
                                    ..
                                },
                            ..
                        }) = init
                        && or_m == "or_default"
                        && or_args.is_empty()
                        && let ExprKind::MethodCall {
                            receiver: entry_recv,
                            method: entry_m,
                            args: entry_args,
                            ..
                        } = &or_recv.kind
                        && entry_m == "entry"
                        && entry_args.len() == 1
                        && Self::is_var_or_guard_path(entry_recv, var)
                        && let Some(kt) = self.quick_infer_expr_ty_ex(&entry_args[0], default_nums)
                    {
                        if let Some(ann_resolved) = ty
                            .as_ref()
                            .filter(|te| !type_expr_has_infer(te))
                            .and_then(|te| {
                                self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                            })
                        {
                            let vt = self
                                .sema
                                .types
                                .deref_inner(ann_resolved)
                                .unwrap_or(ann_resolved);
                            found = Some(vec![kt, vt]);
                            break;
                        }
                        if self.ctor_hint_depth < 4
                            && let PatKind::Ident {
                                name: entry_var,
                                subpat: None,
                                ..
                            } = &pat.kind
                            && let Some(vgid) = self.sema.core_vec_gid()
                        {
                            self.ctor_hint_depth += 1;
                            let pushed = self.scan_stmts_for_method_args_inner(
                                entry_var,
                                &["push", "push_back", "push_front"],
                                1,
                                None,
                                &stmts[si + 1..],
                                tail,
                                default_nums,
                            );
                            self.ctor_hint_depth -= 1;
                            if let Some(pargs) = pushed
                                && pargs.len() == 1
                                && !self.sema.types.is_unsized(pargs[0])
                                && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                                    vgid,
                                    vec![MonoArg::Type(pargs[0])],
                                    st.span,
                                )
                            {
                                found = Some(vec![kt, vt]);
                                break;
                            }
                        }
                    }
                    // `let v = map.entry(k).or_insert(0); if *v >= LIMIT { ... }` where `0` is untyped
                    // and `v`'s dereferenced use determines the map value integer type.
                    if methods.contains(&"insert")
                        && arity == 2
                        && only_arg.is_none()
                        && let PatKind::Ident {
                            name: entry_var,
                            subpat: None,
                            ..
                        } = &pat.kind
                        && let Some(Expr {
                            kind:
                                ExprKind::MethodCall {
                                    receiver: or_recv,
                                    method: or_m,
                                    args: or_args,
                                    ..
                                },
                            ..
                        }) = init
                        && or_m == "or_insert"
                        && or_args.len() == 1
                        && (is_untyped_int_expr(&or_args[0]) || is_untyped_float_expr(&or_args[0]))
                        && let ExprKind::MethodCall {
                            receiver: entry_recv,
                            method: entry_m,
                            args: entry_args,
                            ..
                        } = &or_recv.kind
                        && entry_m == "entry"
                        && entry_args.len() == 1
                        && Self::is_var_or_guard_path(entry_recv, var)
                        && let Some(kt) = self.quick_infer_expr_ty_ex(&entry_args[0], default_nums)
                        && let Some(raw_vt) =
                            self.infer_local_hint(entry_var, &stmts[si + 1..], tail, None)
                    {
                        let vt = self.sema.types.deref_inner(raw_vt).unwrap_or(raw_vt);
                        if (is_untyped_int_expr(&or_args[0]) && self.sema.types.is_int(vt))
                            || (is_untyped_float_expr(&or_args[0]) && self.sema.types.is_float(vt))
                        {
                            found = Some(vec![kt, vt]);
                            break;
                        }
                    }
                    // `let entry = map.entry(k).or_insert((a, vec![])); entry.1.push(x);`
                    if methods.contains(&"insert")
                        && arity == 2
                        && only_arg.is_none()
                        && let PatKind::Ident {
                            name: entry_var,
                            subpat: None,
                            ..
                        } = &pat.kind
                        && let Some(Expr {
                            kind:
                                ExprKind::MethodCall {
                                    receiver: or_recv,
                                    method: or_m,
                                    args: or_args,
                                    ..
                                },
                            ..
                        }) = init
                        && or_m == "or_insert"
                        && or_args.len() == 1
                        && let ExprKind::Tuple(tup_es) = &or_args[0].kind
                        && !tup_es.is_empty()
                        && let ExprKind::MethodCall {
                            receiver: entry_recv,
                            method: entry_m,
                            args: entry_args,
                            ..
                        } = &or_recv.kind
                        && entry_m == "entry"
                        && entry_args.len() == 1
                        && Self::is_var_or_guard_path(entry_recv, var)
                        && let Some(kt) = self.quick_infer_expr_ty_ex(&entry_args[0], default_nums)
                    {
                        let mut vt_elems = Vec::with_capacity(tup_es.len());
                        let mut all_ok = true;
                        for (ti, te) in tup_es.iter().enumerate() {
                            if let Some(t) = self.quick_infer_expr_ty_ex(te, default_nums) {
                                vt_elems.push(t);
                                continue;
                            }
                            let is_empty_vec = self.extract_unannotated_ctor_gid(te)
                                == self.sema.core_vec_gid()
                                || matches!(
                                    &te.kind,
                                    ExprKind::Block { block, .. }
                                        if block.tail.as_deref().is_some_and(|t| {
                                            is_var_path(t, "__v")
                                                || is_var_path(t, "__vec_lit")
                                                || is_var_path(t, "__vec_buf")
                                        })
                                );
                            let mut pushed_ty = None;
                            if is_empty_vec {
                                for rst in &stmts[si + 1..] {
                                    if let StmtKind::Expr { expr: re, .. } = &rst.kind
                                        && let ExprKind::MethodCall {
                                            receiver: push_r,
                                            method: push_m,
                                            args: push_args,
                                            ..
                                        } = &re.kind
                                        && push_m == "push"
                                        && push_args.len() == 1
                                        && let ExprKind::Field {
                                            base: fb,
                                            field: FieldName::Index(fi),
                                        } = &push_r.kind
                                        && *fi as usize == ti
                                        && is_var_path(fb, entry_var)
                                        && let Some(et) =
                                            self.quick_infer_expr_ty_ex(&push_args[0], default_nums)
                                        && !self.sema.types.is_unsized(et)
                                        && let Some(vgid) = self.sema.core_vec_gid()
                                        && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                                            vgid,
                                            vec![MonoArg::Type(et)],
                                            te.span,
                                        )
                                    {
                                        pushed_ty = Some(vt);
                                        break;
                                    }
                                }
                            }
                            if let Some(vt) = pushed_ty {
                                vt_elems.push(vt);
                            } else {
                                all_ok = false;
                                break;
                            }
                        }
                        if all_ok {
                            let vt = self.sema.types.intern_tuple(vt_elems);
                            found = Some(vec![kt, vt]);
                            break;
                        }
                    }
                    let ann = ty
                        .as_ref()
                        .filter(|te| !type_expr_has_infer(te))
                        .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok());
                    let inferred = ann
                        .or_else(|| {
                            init.as_ref()
                                .and_then(|ie| self.quick_infer_expr_ty_ex(ie, default_nums))
                        })
                        .or_else(|| {
                            if !default_nums
                                && let PatKind::Ident {
                                    name: bname,
                                    subpat: None,
                                    ..
                                } = &pat.kind
                                && bname != var
                                && let Some(ie) = init
                                && is_untyped_int_expr(ie)
                            {
                                self.infer_local_hint(bname, &stmts[si + 1..], tail, None)
                                    .filter(|&t| self.sema.types.is_int(t))
                            } else {
                                None
                            }
                        })
                        .or_else(|| {
                            if self.ctor_hint_depth < 3
                                && let PatKind::Ident {
                                    name: bname,
                                    subpat: None,
                                    ..
                                } = &pat.kind
                                && bname != var
                                && let Some(ie) = init
                            {
                                self.ctor_hint_depth += 1;
                                let h = self
                                    .infer_collection_ctor_hint(
                                        bname,
                                        ie,
                                        &stmts[si + 1..],
                                        tail,
                                        None,
                                        default_nums,
                                    )
                                    .or_else(|| {
                                        if self.ctor_hint_depth == 1 {
                                            let prev_tgid = self.hint_target_gid;
                                            let mut inner_ie = ie;
                                            while let ExprKind::Block { block: b, .. } =
                                                &inner_ie.kind
                                            {
                                                if b.stmts.is_empty()
                                                    && let Some(t) = b.tail.as_deref()
                                                {
                                                    inner_ie = t;
                                                } else {
                                                    break;
                                                }
                                            }
                                            self.hint_target_gid = match &inner_ie.kind {
                                                ExprKind::Call { callee, .. } => {
                                                    if let ExprKind::Path { segs, .. } =
                                                        &callee.kind
                                                        && segs.len() >= 2
                                                    {
                                                        self.sema
                                                            .resolve_generic_type_path(
                                                                &segs[..segs.len() - 1],
                                                                self.mod_id,
                                                            )
                                                            .map(|g| {
                                                                self.unwrap_generic_type_alias(g)
                                                            })
                                                    } else {
                                                        None
                                                    }
                                                }
                                                _ => None,
                                            };
                                            let r = self.infer_local_hint(
                                                bname,
                                                &stmts[si + 1..],
                                                tail,
                                                None,
                                            );
                                            self.hint_target_gid = prev_tgid;
                                            r
                                        } else {
                                            None
                                        }
                                    });
                                self.ctor_hint_depth -= 1;
                                h
                            } else {
                                None
                            }
                        })
                        .or_else(|| {
                            let ie = init.as_ref()?;
                            let ExprKind::Block { block: vb, .. } = &ie.kind else {
                                return None;
                            };
                            let vname = match vb.tail.as_deref().map(|t| &t.kind) {
                                Some(ExprKind::Path { segs, .. })
                                    if segs.len() == 1
                                        && matches!(
                                            segs[0].as_str(),
                                            "__v" | "__vec_lit" | "__vec_buf"
                                        ) =>
                                {
                                    segs[0].as_str()
                                }
                                _ => return None,
                            };
                            let tup_es = vb.stmts.iter().find_map(|vst| {
                                if let StmtKind::Expr {
                                    expr:
                                        Expr {
                                            kind:
                                                ExprKind::MethodCall {
                                                    receiver,
                                                    method,
                                                    args: margs,
                                                    ..
                                                },
                                            ..
                                        },
                                    ..
                                } = &vst.kind
                                    && method == "push"
                                    && margs.len() == 1
                                    && is_var_path(receiver, vname)
                                    && let ExprKind::Tuple(es) = &margs[0].kind
                                    && !es.is_empty()
                                {
                                    Some(es)
                                } else {
                                    None
                                }
                            })?;
                            let mut slots = Vec::with_capacity(tup_es.len());
                            let mut any_concrete = false;
                            for e in tup_es {
                                if let Some(t) = self.quick_infer_expr_ty_ex(e, default_nums) {
                                    slots.push(t);
                                    any_concrete = true;
                                } else {
                                    slots.push(TY_NEVER);
                                }
                            }
                            if !any_concrete {
                                return None;
                            }
                            let tup_ty = self.sema.types.intern_tuple(slots);
                            let vgid = self.sema.core_vec_gid()?;
                            self.sema
                                .instantiate_generic_type_mono(
                                    vgid,
                                    vec![MonoArg::Type(tup_ty)],
                                    ie.span,
                                )
                                .ok()
                        })
                        .or_else(|| {
                            let ie = init.as_ref()?;
                            let is_iter_adapter = match &ie.kind {
                                ExprKind::MethodCall { method, .. } => matches!(
                                    method.as_str(),
                                    "filter"
                                        | "map"
                                        | "flat_map"
                                        | "filter_map"
                                        | "skip"
                                        | "take"
                                        | "step_by"
                                        | "peekable"
                                        | "fuse"
                                        | "inspect"
                                        | "rev"
                                        | "enumerate"
                                        | "zip"
                                        | "chain"
                                        | "cloned"
                                        | "copied"
                                ),
                                ExprKind::Call { callee, .. } => matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, .. }
                                        if matches!(
                                            segs.last().map(String::as_str),
                                            Some("zip" | "once" | "repeat")
                                        )
                                ),
                                _ => false,
                            };
                            if !is_iter_adapter {
                                return None;
                            }
                            let elem_ty = self.infer_for_iter_elem_ty(ie, false)?;
                            if self.sema.types.is_unsized(elem_ty) {
                                return None;
                            }
                            let empty_gid = self.sema.resolve_generic_type_path(
                                &[
                                    String::new(),
                                    String::from("core"),
                                    String::from("iter"),
                                    String::from("Empty"),
                                ],
                                self.mod_id,
                            )?;
                            self.sema
                                .instantiate_generic_type_mono(
                                    empty_gid,
                                    vec![MonoArg::Type(elem_ty)],
                                    ie.span,
                                )
                                .ok()
                        });
                    if let Some(bty) = inferred {
                        self.push_pat_hint_bindings(pat, bty, var);
                    } else {
                        fn shadow_pat(p: &Pat, skip: &str, out: &mut super::HintEnv) {
                            match &p.kind {
                                PatKind::Ident {
                                    name: bn, subpat, ..
                                } => {
                                    if bn != skip {
                                        out.push((bn.clone(), None));
                                    }
                                    if let Some(sp) = subpat {
                                        shadow_pat(sp, skip, out);
                                    }
                                }
                                PatKind::Tuple { elems, .. }
                                | PatKind::TupleStruct { elems, .. } => {
                                    for e in elems {
                                        shadow_pat(e, skip, out);
                                    }
                                }
                                PatKind::Struct { fields, .. } => {
                                    for f in fields {
                                        shadow_pat(&f.pat, skip, out);
                                    }
                                }
                                PatKind::Ref { inner, .. } => shadow_pat(inner, skip, out),
                                PatKind::Or(ps) => {
                                    if let Some(first) = ps.first() {
                                        shadow_pat(first, skip, out);
                                    }
                                }
                                _ => {}
                            }
                        }
                        shadow_pat(pat, var, &mut self.hint_env);
                    }
                }
                StmtKind::Expr { expr, .. } => {
                    if let ExprKind::Assign { lhs, rhs } = &expr.kind
                        && let ExprKind::Path {
                            segs,
                            parent_ty_args,
                            ty_args,
                        } = &lhs.kind
                        && segs.len() == 1
                        && parent_ty_args.is_empty()
                        && ty_args.is_empty()
                        && segs[0] != var
                        && let Some(rty) = self.quick_infer_expr_ty_ex(rhs, default_nums)
                    {
                        self.hint_env.push((segs[0].clone(), Some(rty)));
                    }
                    if let Some(ts) = self.scan_expr_for_method_args(
                        var,
                        methods,
                        arity,
                        only_arg,
                        expr,
                        default_nums,
                    ) {
                        found = Some(ts);
                        break;
                    }
                }
                _ => {}
            }
        }
        if found.is_none()
            && let Some(te) = tail
        {
            found = self.scan_expr_for_method_args(var, methods, arity, only_arg, te, default_nums);
        }
        self.hint_env.truncate(env_mark);
        found
    }

    #[allow(clippy::too_many_arguments)]
    fn scan_expr_for_method_args(
        &mut self,
        var: &str,
        methods: &[&str],
        arity: usize,
        only_arg: Option<usize>,
        expr: &Expr,
        default_nums: bool,
    ) -> Option<Vec<TypeId>> {
        match &expr.kind {
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } => {
                if methods.contains(&"insert")
                    && arity == 2
                    && only_arg.is_none()
                    && method == "push"
                    && args.len() == 1
                    && let ExprKind::MethodCall {
                        receiver: or_recv,
                        method: or_m,
                        args: or_args,
                        ..
                    } = &receiver.kind
                    && matches!(or_m.as_str(), "or_insert" | "or_insert_with" | "or_default")
                    && let ExprKind::MethodCall {
                        receiver: entry_recv,
                        method: entry_m,
                        args: entry_args,
                        ..
                    } = &or_recv.kind
                    && entry_m == "entry"
                    && entry_args.len() == 1
                    && Self::is_var_or_guard_path(entry_recv, var)
                {
                    let is_vec_init = or_m == "or_default"
                        || (or_m == "or_insert"
                            && or_args.len() == 1
                            && (self.extract_unannotated_ctor_gid(&or_args[0])
                                == self.sema.core_vec_gid()
                                || matches!(
                                    &or_args[0].kind,
                                    ExprKind::Block { block, .. }
                                        if block.tail.as_deref().is_some_and(|t| {
                                            is_var_path(t, "__v")
                                                || is_var_path(t, "__vec_lit")
                                                || is_var_path(t, "__vec_buf")
                                        })
                                )))
                        || (or_m == "or_insert_with"
                            && or_args.len() == 1
                            && match &or_args[0].kind {
                                ExprKind::Path { segs, .. } => {
                                    segs.len() >= 2
                                        && segs[segs.len() - 2] == "Vec"
                                        && matches!(
                                            segs.last().map(String::as_str),
                                            Some("new" | "default")
                                        )
                                }
                                ExprKind::Closure { params, body, .. } if params.is_empty() => {
                                    self.extract_unannotated_ctor_gid(body)
                                        == self.sema.core_vec_gid()
                                }
                                _ => false,
                            });
                    if is_vec_init
                        && let Some(kt) = self.quick_infer_expr_ty_ex(&entry_args[0], default_nums)
                        && let Some(et) = self.quick_infer_expr_ty_ex(&args[0], default_nums)
                        && !self.sema.types.is_unsized(et)
                        && let Some(vgid) = self.sema.core_vec_gid()
                        && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                            vgid,
                            vec![MonoArg::Type(et)],
                            args[0].span,
                        )
                    {
                        return Some(vec![kt, vt]);
                    }
                }
                if methods.contains(&"insert")
                    && arity == 2
                    && only_arg.is_none()
                    && matches!(method.as_str(), "or_insert" | "or_insert_with")
                    && args.len() == 1
                    && let ExprKind::MethodCall {
                        receiver: entry_recv,
                        method: entry_m,
                        args: entry_args,
                        ..
                    } = &receiver.kind
                    && entry_m == "entry"
                    && entry_args.len() == 1
                    && Self::is_var_or_guard_path(entry_recv, var)
                {
                    let val_expr = if method == "or_insert_with" {
                        if let ExprKind::Closure {
                            params,
                            body: cbody,
                            ..
                        } = &args[0].kind
                            && params.is_empty()
                        {
                            Some(cbody.as_ref())
                        } else {
                            None
                        }
                    } else {
                        Some(&args[0])
                    };
                    if let Some(ve) = val_expr
                        && let Some(kt) = self.quick_infer_expr_ty_ex(&entry_args[0], default_nums)
                        && let Some(vt) = self.quick_infer_expr_ty_ex(ve, default_nums)
                    {
                        return Some(vec![kt, vt]);
                    }
                }
                if methods.contains(&method.as_str())
                    && args.len() == arity
                    && Self::is_var_or_guard_path(receiver, var)
                {
                    if let Some(idx) = only_arg {
                        if let Some(t) = self.quick_infer_expr_ty_ex(&args[idx], default_nums) {
                            return Some(vec![t]);
                        }
                    } else {
                        let mut out = Vec::with_capacity(arity);
                        let mut ok = true;
                        for a in args {
                            if let Some(t) = self.quick_infer_expr_ty_ex(a, default_nums) {
                                out.push(t);
                            } else {
                                ok = false;
                                break;
                            }
                        }
                        if ok {
                            return Some(out);
                        }
                    }
                }
                if let Some(ts) = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    receiver,
                    default_nums,
                ) {
                    return Some(ts);
                }
                for (arg_i, a) in args.iter().enumerate() {
                    let inner_closure = match &a.kind {
                        ExprKind::Closure { params, body, .. } => Some((params, body)),
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr,
                        } => match &expr.kind {
                            ExprKind::Closure { params, body, .. } => Some((params, body)),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some((cparams, cbody)) = inner_closure
                        && !cparams.is_empty()
                    {
                        if !expr_mentions_ident(cbody, var) {
                            continue;
                        }
                        let mut param_tys: Vec<Option<TypeId>> = vec![None; cparams.len()];
                        if let Some(rty) = self.quick_infer_expr_ty_ex(receiver, default_nums) {
                            let mut rinner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                            let mut found_gm = self.sema.find_generic_impl_method(rinner, method);
                            if found_gm.is_none() {
                                found_gm = self
                                    .sema
                                    .find_trait_impl_method(rinner, method, None)
                                    .or_else(|| {
                                        self.sema.find_trait_impl_method(rty, method, None)
                                    });
                            }
                            if found_gm.is_none()
                                && let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                            {
                                for _ in 0..3 {
                                    let Some(dt) = self.sema.resolve_assoc_type(
                                        rinner,
                                        Some(deref_tid),
                                        "Target",
                                    ) else {
                                        break;
                                    };
                                    if dt == rinner {
                                        break;
                                    }
                                    rinner = dt;
                                    found_gm = self
                                        .sema
                                        .find_generic_impl_method(rinner, method)
                                        .or_else(|| {
                                            self.sema.find_trait_impl_method(rinner, method, None)
                                        });
                                    if found_gm.is_some() {
                                        break;
                                    }
                                }
                            }
                            if let Some((_, impl_subst, fdecl, _, imp_mod, _)) = found_gm
                                && let Some(FnParam::Typed { ty: fpte, .. }) =
                                    fdecl.params.get(arg_i + 1)
                            {
                                let fb_opt: Option<Vec<TypeExpr>> = match &fpte.kind {
                                    TypeExprKind::ImplFn(fb) => Some(fb.params.clone()),
                                    TypeExprKind::Path {
                                        segs: fsegs,
                                        args: fargs,
                                    } if fsegs.len() == 1 && fargs.is_empty() => {
                                        fdecl.generics.iter().find_map(|gp| match gp {
                                            GenericParam::Type {
                                                name,
                                                fn_bound: Some(fb),
                                                ..
                                            } if name == &fsegs[0] => Some(fb.params.clone()),
                                            _ => None,
                                        })
                                    }
                                    TypeExprKind::Ref { inner, .. } => match &inner.kind {
                                        TypeExprKind::DynTrait {
                                            fn_bound: Some(fb), ..
                                        } => Some(fb.params.clone()),
                                        TypeExprKind::Path {
                                            segs: fsegs,
                                            args: fargs,
                                        } if fsegs.len() == 1 && fargs.is_empty() => {
                                            fdecl.generics.iter().find_map(|gp| match gp {
                                                GenericParam::Type {
                                                    name,
                                                    fn_bound: Some(fb),
                                                    ..
                                                } if name == &fsegs[0] => Some(fb.params.clone()),
                                                _ => None,
                                            })
                                        }
                                        _ => None,
                                    },
                                    TypeExprKind::FnPtr { params: fp_ps, .. } => {
                                        Some(fp_ps.clone())
                                    }
                                    _ => None,
                                };
                                if let Some(fb_ps) = fb_opt
                                    && fb_ps.len() == cparams.len()
                                {
                                    self.sema.push_subst(impl_subst);
                                    for (pi, pte) in fb_ps.iter().enumerate() {
                                        if let Ok(pt) =
                                            self.sema.resolve_type(pte, imp_mod, Some(rinner))
                                        {
                                            param_tys[pi] = Some(pt);
                                        }
                                    }
                                    self.sema.pop_subst();
                                }
                            } else if let Some(fid) = self.sema.get_inherent_method(rinner, method)
                                && let Some(&pt) =
                                    self.sema.fn_sigs[fid.0 as usize].params.get(arg_i + 1)
                            {
                                let inner_pt = self.sema.types.deref_inner(pt).unwrap_or(pt);
                                let fn_ps = match self.sema.types.get(inner_pt).clone() {
                                    TypeKind::DynTrait(dt) => dt.fn_sig.map(|(ps, _)| ps),
                                    TypeKind::FnPtr(fp) => Some(fp.params),
                                    _ => None,
                                };
                                if let Some(fps) = fn_ps
                                    && fps.len() == cparams.len()
                                {
                                    for (pi, &fpt) in fps.iter().enumerate() {
                                        param_tys[pi] = Some(fpt);
                                    }
                                }
                            }
                            if cparams.len() == 1 && param_tys[0].is_none() {
                                param_tys[0] = if matches!(method.as_str(), "retain" | "retain_mut")
                                {
                                    self.sema.vec_elem_ty(rinner).map(|et| {
                                        self.sema.types.intern_ref(method == "retain_mut", et)
                                    })
                                } else if let TypeKind::Enum(et) =
                                    self.sema.types.get(rinner).clone()
                                    && let Some(v) = et.variants.iter().find(|v| {
                                        matches!(v.name.as_str(), "Some" | "Ok")
                                            && v.fields.len() == 1
                                    })
                                {
                                    Some(v.fields[0].ty)
                                } else {
                                    None
                                };
                            }
                        }
                        if cparams.len() == 1
                            && param_tys[0].is_none()
                            && let Some(ie) = self.infer_for_iter_elem_ty(receiver, default_nums)
                        {
                            param_tys[0] = if matches!(
                                method.as_str(),
                                "filter" | "find" | "min_by_key" | "max_by_key" | "inspect"
                            ) {
                                Some(self.sema.types.intern_ref(false, ie))
                            } else {
                                Some(ie)
                            };
                        }
                        let mark = self.hint_env.len();
                        for (cp, pt_opt) in cparams.iter().zip(param_tys) {
                            let pt = pt_opt.or_else(|| {
                                cp.ty
                                    .as_ref()
                                    .filter(|te| !type_expr_has_infer(te))
                                    .and_then(|te| {
                                        self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                    })
                            });
                            if let Some(pt) = pt {
                                self.push_pat_hint_bindings(&cp.pat, pt, var);
                            }
                        }
                        let res = self.scan_expr_for_method_args(
                            var,
                            methods,
                            arity,
                            only_arg,
                            cbody,
                            default_nums,
                        );
                        self.hint_env.truncate(mark);
                        if res.is_some() {
                            return res;
                        }
                        continue;
                    }
                    if let Some(ts) = self.scan_expr_for_method_args(
                        var,
                        methods,
                        arity,
                        only_arg,
                        a,
                        default_nums,
                    ) {
                        return Some(ts);
                    }
                }
                None
            }
            ExprKind::Call { callee, args } => {
                if let Some(ts) = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    callee,
                    default_nums,
                ) {
                    return Some(ts);
                }
                let callee_params: Option<Vec<TypeId>> =
                    if let ExprKind::Path { segs, .. } = &callee.kind {
                        self.sema
                            .resolve_fn_path(segs, self.mod_id, self.self_ty)
                            .map(|fid| self.sema.fn_sigs[fid.0 as usize].params.clone())
                    } else {
                        None
                    };
                for (arg_i, a) in args.iter().enumerate() {
                    let inner_closure = match &a.kind {
                        ExprKind::Closure { params, body, .. } => Some((params, body)),
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr,
                        } => match &expr.kind {
                            ExprKind::Closure { params, body, .. } => Some((params, body)),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some((cparams, cbody)) = inner_closure
                        && let Some(ref cpts) = callee_params
                        && let Some(&pt) = cpts.get(arg_i)
                    {
                        let inner_pt = self.sema.types.deref_inner(pt).unwrap_or(pt);
                        let fn_ps: Option<Vec<TypeId>> = match self.sema.types.get(inner_pt).clone()
                        {
                            TypeKind::DynTrait(dt) => dt.fn_sig.map(|(ps, _)| ps),
                            TypeKind::FnPtr(fp) => Some(fp.params),
                            _ => None,
                        };
                        if let Some(fps) = fn_ps
                            && fps.len() == cparams.len()
                        {
                            let mark = self.hint_env.len();
                            for (cp, &fpt) in cparams.iter().zip(fps.iter()) {
                                self.push_pat_hint_bindings(&cp.pat, fpt, var);
                            }
                            let res = self.scan_expr_for_method_args(
                                var,
                                methods,
                                arity,
                                only_arg,
                                cbody,
                                default_nums,
                            );
                            self.hint_env.truncate(mark);
                            if res.is_some() {
                                return res;
                            }
                            continue;
                        }
                    }
                    if let Some(ts) = self.scan_expr_for_method_args(
                        var,
                        methods,
                        arity,
                        only_arg,
                        a,
                        default_nums,
                    ) {
                        return Some(ts);
                    }
                }
                None
            }
            ExprKind::Block { block, .. }
            | ExprKind::Loop { body: block, .. }
            | ExprKind::Async { body: block, .. } => self.scan_stmts_for_method_args_inner(
                var,
                methods,
                arity,
                only_arg,
                &block.stmts,
                block.tail.as_deref(),
                default_nums,
            ),
            ExprKind::Closure { params, body, .. } => {
                if params.iter().any(|cp| pat_binds_name(&cp.pat, var)) {
                    return None;
                }
                let mark = self.hint_env.len();
                for p in params {
                    let pt = p
                        .ty
                        .as_ref()
                        .filter(|te| !type_expr_has_infer(te))
                        .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok())
                        .or_else(|| {
                            if let PatKind::Ident {
                                name: pname,
                                subpat: None,
                                ..
                            } = &p.pat.kind
                                && pname != var
                                && self.ctor_hint_depth < 4
                            {
                                self.ctor_hint_depth += 1;
                                let h = self.scan_expr_for_var_hint(pname, body);
                                self.ctor_hint_depth -= 1;
                                h
                            } else {
                                None
                            }
                        });
                    if let Some(pt) = pt {
                        self.push_pat_hint_bindings(&p.pat, pt, var);
                    } else {
                        self.push_pat_shadow_none(&p.pat, var);
                    }
                }
                let res = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    body,
                    default_nums,
                );
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                if let Some(ts) = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    cond,
                    default_nums,
                ) {
                    return Some(ts);
                }
                let mark = self.hint_env.len();
                self.push_cond_let_bindings(cond, var);
                let res = self.scan_stmts_for_method_args_inner(
                    var,
                    methods,
                    arity,
                    only_arg,
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    default_nums,
                );
                self.hint_env.truncate(mark);
                res.or_else(|| {
                    else_expr.as_deref().and_then(|e| {
                        self.scan_expr_for_method_args(
                            var,
                            methods,
                            arity,
                            only_arg,
                            e,
                            default_nums,
                        )
                    })
                })
            }
            ExprKind::While { cond, body, .. } => {
                if let Some(ts) = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    cond,
                    default_nums,
                ) {
                    return Some(ts);
                }
                let mark = self.hint_env.len();
                self.push_cond_let_bindings(cond, var);
                let res = self.scan_stmts_for_method_args_inner(
                    var,
                    methods,
                    arity,
                    only_arg,
                    &body.stmts,
                    body.tail.as_deref(),
                    default_nums,
                );
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::IfLet {
                pat,
                scrutinee,
                then_blk,
                else_expr,
            } => {
                if let Some(ts) = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    scrutinee,
                    default_nums,
                ) {
                    return Some(ts);
                }
                let res = if stmts_have_var_and_method(
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    var,
                    methods,
                ) {
                    let mark = self.hint_env.len();
                    if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                        self.push_pat_hint_bindings(pat, sty, var);
                    } else {
                        let mut pnames = alloc::collections::BTreeSet::new();
                        super::super::closures::collect_pat_bindings(pat, &mut pnames);
                        for pn in pnames {
                            if pn != var {
                                self.hint_env.push((pn, None));
                            }
                        }
                    }
                    let r = self.scan_stmts_for_method_args_inner(
                        var,
                        methods,
                        arity,
                        only_arg,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        default_nums,
                    );
                    self.hint_env.truncate(mark);
                    r
                } else {
                    None
                };
                res.or_else(|| {
                    else_expr.as_deref().and_then(|e| {
                        self.scan_expr_for_method_args(
                            var,
                            methods,
                            arity,
                            only_arg,
                            e,
                            default_nums,
                        )
                    })
                })
            }
            ExprKind::WhileLet {
                pat,
                scrutinee,
                body,
                ..
            } => {
                if let Some(ts) = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    scrutinee,
                    default_nums,
                ) {
                    return Some(ts);
                }
                if !stmts_have_var_and_method(&body.stmts, body.tail.as_deref(), var, methods) {
                    return None;
                }
                let mark = self.hint_env.len();
                if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                    self.push_pat_hint_bindings(pat, sty, var);
                } else {
                    let mut pnames = alloc::collections::BTreeSet::new();
                    super::super::closures::collect_pat_bindings(pat, &mut pnames);
                    for pn in pnames {
                        if pn != var {
                            self.hint_env.push((pn, None));
                        }
                    }
                }
                let res = self.scan_stmts_for_method_args_inner(
                    var,
                    methods,
                    arity,
                    only_arg,
                    &body.stmts,
                    body.tail.as_deref(),
                    default_nums,
                );
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::For {
                pat, iter, body, ..
            } => {
                if let Some(ts) = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    iter,
                    default_nums,
                ) {
                    return Some(ts);
                }
                if !stmts_have_var_and_method(&body.stmts, body.tail.as_deref(), var, methods) {
                    return None;
                }
                let mark = self.hint_env.len();
                let iter_elem = self.infer_for_iter_elem_ty(iter, default_nums);
                if let Some(et) = iter_elem {
                    self.push_pat_hint_bindings(pat, et, var);
                } else {
                    self.push_pat_shadow_none(pat, var);
                }
                let res = self.scan_stmts_for_method_args_inner(
                    var,
                    methods,
                    arity,
                    only_arg,
                    &body.stmts,
                    body.tail.as_deref(),
                    default_nums,
                );
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::Match { scrutinee, arms } => {
                if methods.contains(&"insert")
                    && arity == 2
                    && (only_arg.is_none() || only_arg == Some(1))
                    && let ExprKind::MethodCall {
                        receiver: entry_recv,
                        method: entry_m,
                        args: entry_args,
                        ..
                    } = &scrutinee.kind
                    && entry_m == "entry"
                    && entry_args.len() == 1
                    && Self::is_var_or_guard_path(entry_recv, var)
                {
                    let kt_opt = if only_arg.is_none() {
                        self.quick_infer_expr_ty_ex(&entry_args[0], default_nums)
                    } else {
                        None
                    };
                    if only_arg == Some(1) || kt_opt.is_some() {
                        for a in arms {
                            if let PatKind::TupleStruct { path, elems, .. } = &a.pat.kind
                                && path.last().map(String::as_str) == Some("Vacant")
                                && elems.len() == 1
                                && let PatKind::Ident {
                                    name: ename,
                                    subpat: None,
                                    ..
                                } = &elems[0].kind
                                && let Some(vs) = self.scan_expr_for_method_args(
                                    ename,
                                    &["insert"],
                                    1,
                                    Some(0),
                                    &a.body,
                                    default_nums,
                                )
                                && let Some(&vt) = vs.first()
                            {
                                if only_arg == Some(1) {
                                    return Some(vec![vt]);
                                }
                                if let Some(kt) = kt_opt {
                                    return Some(vec![kt, vt]);
                                }
                            }
                        }
                    }
                }
                if let Some(ts) = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    scrutinee,
                    default_nums,
                ) {
                    return Some(ts);
                }
                let mut sty: Option<Option<TypeId>> = None;
                for a in arms {
                    if !expr_mentions_ident(&a.body, var) {
                        continue;
                    }
                    let st_opt = *sty.get_or_insert_with(|| self.quick_infer_expr_ty(scrutinee));
                    let mark = self.hint_env.len();
                    if let Some(st) = st_opt {
                        self.push_pat_hint_bindings(&a.pat, st, var);
                    }
                    let res = self.scan_expr_for_method_args(
                        var,
                        methods,
                        arity,
                        only_arg,
                        &a.body,
                        default_nums,
                    );
                    self.hint_env.truncate(mark);
                    if res.is_some() {
                        return res;
                    }
                }
                None
            }
            ExprKind::Unary { expr: e, .. }
            | ExprKind::Try(e)
            | ExprKind::Cast { expr: e, .. }
            | ExprKind::Field { base: e, .. } => {
                self.scan_expr_for_method_args(var, methods, arity, only_arg, e, default_nums)
            }
            ExprKind::Binary {
                op: BinOpKind::LogAnd,
                lhs,
                rhs,
            } => {
                if let Some(ts) =
                    self.scan_expr_for_method_args(var, methods, arity, only_arg, lhs, default_nums)
                {
                    return Some(ts);
                }
                let mark = self.hint_env.len();
                self.push_cond_let_bindings(lhs, var);
                let res = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    rhs,
                    default_nums,
                );
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::Binary { lhs, rhs, .. }
            | ExprKind::AssertEq { lhs, rhs, .. }
            | ExprKind::Assign { lhs, rhs }
            | ExprKind::CompoundAssign { lhs, rhs, .. }
            | ExprKind::Index {
                base: lhs,
                index: rhs,
            } => self
                .scan_expr_for_method_args(var, methods, arity, only_arg, lhs, default_nums)
                .or_else(|| {
                    self.scan_expr_for_method_args(var, methods, arity, only_arg, rhs, default_nums)
                }),
            ExprKind::Tuple(es) | ExprKind::Array(es) => {
                for e in es {
                    if let Some(ts) = self.scan_expr_for_method_args(
                        var,
                        methods,
                        arity,
                        only_arg,
                        e,
                        default_nums,
                    ) {
                        return Some(ts);
                    }
                }
                None
            }
            _ => None,
        }
    }

    fn scan_stmts_for_extend_elem_ty(
        &mut self,
        var: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
    ) -> Option<TypeId> {
        if !stmts_have_var_and_method(stmts, tail, var, &["extend", "extend_from_slice"]) {
            return None;
        }
        self.scan_stmts_for_extend_elem_ty_inner(var, stmts, tail, default_nums)
    }

    fn scan_stmts_for_extend_elem_ty_inner(
        &mut self,
        var: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
    ) -> Option<TypeId> {
        let saved_hints = self.hint_env.len();
        let mut res = None;
        for st in stmts {
            match &st.kind {
                StmtKind::Let { pat, ty, init, .. } => {
                    if let Some(ie) = init
                        && let Some(t) = self.scan_expr_for_extend_elem_ty(var, ie, default_nums)
                    {
                        res = Some(t);
                        break;
                    }
                    if pat_binds_name(pat, var) {
                        break;
                    }
                    let bty = ty
                        .as_ref()
                        .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok())
                        .or_else(|| {
                            init.as_ref()
                                .and_then(|ie| self.quick_infer_expr_ty_ex(ie, default_nums))
                        })
                        .or_else(|| {
                            let ie = init.as_ref()?;
                            let item_ty = self.infer_for_iter_elem_ty(ie, default_nums)?;
                            let empty_gid = self.sema.resolve_generic_type_path(
                                &[
                                    String::new(),
                                    String::from("core"),
                                    String::from("iter"),
                                    String::from("Empty"),
                                ],
                                self.mod_id,
                            )?;
                            self.sema
                                .instantiate_generic_type_mono(
                                    empty_gid,
                                    vec![MonoArg::Type(item_ty)],
                                    ie.span,
                                )
                                .ok()
                        });
                    if let Some(bt) = bty {
                        self.push_pat_hint_bindings(pat, bt, var);
                    } else {
                        fn shadow_pat_none(p: &Pat, skip: &str, out: &mut super::HintEnv) {
                            match &p.kind {
                                PatKind::Ident {
                                    name: bn, subpat, ..
                                } => {
                                    if bn != skip {
                                        out.push((bn.clone(), None));
                                    }
                                    if let Some(sp) = subpat {
                                        shadow_pat_none(sp, skip, out);
                                    }
                                }
                                PatKind::Tuple { elems, .. }
                                | PatKind::TupleStruct { elems, .. } => {
                                    for e in elems {
                                        shadow_pat_none(e, skip, out);
                                    }
                                }
                                PatKind::Struct { fields, .. } => {
                                    for f in fields {
                                        shadow_pat_none(&f.pat, skip, out);
                                    }
                                }
                                PatKind::Ref { inner, .. } => shadow_pat_none(inner, skip, out),
                                PatKind::Or(ps) => {
                                    if let Some(first) = ps.first() {
                                        shadow_pat_none(first, skip, out);
                                    }
                                }
                                _ => {}
                            }
                        }
                        shadow_pat_none(pat, var, &mut self.hint_env);
                    }
                }
                StmtKind::Expr { expr, .. } => {
                    if let Some(t) = self.scan_expr_for_extend_elem_ty(var, expr, default_nums) {
                        res = Some(t);
                        break;
                    }
                }
                _ => {}
            }
        }
        if res.is_none() {
            res = tail.and_then(|t| self.scan_expr_for_extend_elem_ty(var, t, default_nums));
        }
        self.hint_env.truncate(saved_hints);
        res
    }

    fn scan_expr_for_extend_elem_ty(
        &mut self,
        var: &str,
        expr: &Expr,
        default_nums: bool,
    ) -> Option<TypeId> {
        match &expr.kind {
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "extend" && args.len() == 1 && is_var_path(receiver, var) => {
                self.infer_for_iter_elem_ty(&args[0], default_nums)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "extend_from_slice" && args.len() == 1 && is_var_path(receiver, var) => {
                let aty = self.quick_infer_expr_ty_ex(&args[0], default_nums)?;
                let inner = match self.sema.types.get(aty) {
                    TypeKind::Ref { inner, .. } => *inner,
                    _ => aty,
                };
                match self.sema.types.get(inner) {
                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                    _ => self.sema.vec_elem_ty(inner),
                }
            }
            ExprKind::Block { block, .. }
            | ExprKind::Loop { body: block, .. }
            | ExprKind::While { body: block, .. }
            | ExprKind::WhileLet { body: block, .. } => self.scan_stmts_for_extend_elem_ty_inner(
                var,
                &block.stmts,
                block.tail.as_deref(),
                default_nums,
            ),
            ExprKind::For {
                pat, iter, body, ..
            } => {
                let mark = self.hint_env.len();
                if let Some(elem_ty) = self.infer_for_iter_elem_ty(iter, default_nums) {
                    self.push_pat_hint_bindings(pat, elem_ty, var);
                }
                let res = self.scan_stmts_for_extend_elem_ty_inner(
                    var,
                    &body.stmts,
                    body.tail.as_deref(),
                    default_nums,
                );
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::If {
                then_blk,
                else_expr,
                ..
            } => self
                .scan_stmts_for_extend_elem_ty_inner(
                    var,
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    default_nums,
                )
                .or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_for_extend_elem_ty(var, e, default_nums))
                }),
            ExprKind::IfLet {
                pat,
                scrutinee,
                then_blk,
                else_expr,
            } => {
                let mark = self.hint_env.len();
                if let Some(sty) = self.quick_infer_expr_ty_ex(scrutinee, default_nums) {
                    self.push_pat_hint_bindings(pat, sty, var);
                } else {
                    fn push_self_typed_pat(this: &mut BodyChecker<'_>, p: &Pat, skip_name: &str) {
                        match &p.kind {
                            PatKind::Struct { path, .. } => {
                                if let Some(ty) = this
                                    .sema
                                    .resolve_enum_variant_path(path, this.mod_id, this.self_ty)
                                    .map(|(ety, _)| ety)
                                    .or_else(|| {
                                        this.sema.resolve_type_path(path, this.mod_id, this.self_ty)
                                    })
                                {
                                    this.push_pat_hint_bindings(p, ty, skip_name);
                                }
                            }
                            PatKind::TupleStruct { elems, .. } | PatKind::Tuple { elems, .. } => {
                                for ep in elems {
                                    push_self_typed_pat(this, ep, skip_name);
                                }
                            }
                            PatKind::Ref { inner, .. } => {
                                push_self_typed_pat(this, inner, skip_name);
                            }
                            PatKind::Ident {
                                subpat: Some(sp), ..
                            } => {
                                push_self_typed_pat(this, sp, skip_name);
                            }
                            _ => {}
                        }
                    }
                    push_self_typed_pat(self, pat, var);
                }
                let then_res = self.scan_stmts_for_extend_elem_ty_inner(
                    var,
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    default_nums,
                );
                self.hint_env.truncate(mark);
                then_res.or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_for_extend_elem_ty(var, e, default_nums))
                })
            }
            ExprKind::Match { arms, .. } => arms
                .iter()
                .find_map(|a| self.scan_expr_for_extend_elem_ty(var, &a.body, default_nums)),
            ExprKind::Closure { params, body, .. } => {
                if params.iter().any(|cp| pat_binds_name(&cp.pat, var)) {
                    return None;
                }
                let mark = self.hint_env.len();
                for cp in params {
                    if let Some(pte) = cp.ty.as_ref().filter(|te| !type_expr_has_infer(te))
                        && let Ok(pt) = self.sema.resolve_type(pte, self.mod_id, self.self_ty)
                    {
                        self.push_pat_hint_bindings(&cp.pat, pt, var);
                    } else {
                        self.push_pat_shadow_none(&cp.pat, var);
                    }
                }
                let res = self.scan_expr_for_extend_elem_ty(var, body, default_nums);
                self.hint_env.truncate(mark);
                res
            }
            _ => None,
        }
    }

    fn disambiguate_extend_ref_elem(
        &mut self,
        name: &str,
        et: TypeId,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
    ) -> TypeId {
        let TypeKind::Ref {
            mutable: false,
            inner,
        } = self.sema.types.get(et).clone()
        else {
            return et;
        };
        if self.sema.type_needs_drop(inner) {
            return et;
        }
        fn expr_has_extend_on(var: &str, e: &Expr) -> bool {
            match &e.kind {
                ExprKind::MethodCall {
                    receiver,
                    method,
                    args,
                    ..
                } if method == "extend" && args.len() == 1 && is_var_path(receiver, var) => true,
                ExprKind::Block { block, .. }
                | ExprKind::Loop { body: block, .. }
                | ExprKind::While { body: block, .. }
                | ExprKind::WhileLet { body: block, .. }
                | ExprKind::For { body: block, .. }
                | ExprKind::Async { body: block, .. } => block_has_extend_on(var, block),
                ExprKind::If {
                    then_blk,
                    else_expr,
                    ..
                }
                | ExprKind::IfLet {
                    then_blk,
                    else_expr,
                    ..
                } => {
                    block_has_extend_on(var, then_blk)
                        || else_expr
                            .as_deref()
                            .is_some_and(|ee| expr_has_extend_on(var, ee))
                }
                ExprKind::Match { arms, .. } => {
                    arms.iter().any(|a| expr_has_extend_on(var, &a.body))
                }
                _ => false,
            }
        }
        fn block_has_extend_on(var: &str, b: &Block) -> bool {
            b.stmts.iter().any(|s| match &s.kind {
                StmtKind::Expr { expr, .. } => expr_has_extend_on(var, expr),
                StmtKind::Let { init, .. } => {
                    init.as_ref().is_some_and(|ie| expr_has_extend_on(var, ie))
                }
                StmtKind::Item(_) => false,
            }) || b
                .tail
                .as_deref()
                .is_some_and(|t| expr_has_extend_on(var, t))
        }
        let non_extend_stmts: Vec<Stmt> = rem_stmts
            .iter()
            .filter(|st| !match &st.kind {
                StmtKind::Expr { expr, .. } => expr_has_extend_on(name, expr),
                StmtKind::Let { init, .. } => {
                    init.as_ref().is_some_and(|ie| expr_has_extend_on(name, ie))
                }
                StmtKind::Item(_) => false,
            })
            .cloned()
            .collect();
        if let Some(vh) =
            self.scan_stmts_for_var_hint(name, &non_extend_stmts, tail, block_expected)
        {
            let elem_from_vh = self.sema.vec_elem_ty(vh).or_else(|| {
                match self
                    .sema
                    .types
                    .get(self.sema.types.deref_inner(vh).unwrap_or(vh))
                {
                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                    _ => None,
                }
            });
            if elem_from_vh == Some(inner) {
                return inner;
            }
        }
        if self.sema.types.is_int(inner) {
            let is_u8 = inner == TY_U8;
            fn has_untyped_int_elem_call(var: &str, is_u8: bool, e: &Expr) -> bool {
                match &e.kind {
                    ExprKind::MethodCall {
                        receiver,
                        method,
                        args,
                        ..
                    } => {
                        if is_var_path(receiver, var) {
                            let matched = match (method.as_str(), args.len()) {
                                ("resize", 2) => is_untyped_int_expr(&args[1]),
                                ("push" | "push_back" | "push_front", 1) => {
                                    is_untyped_int_expr(&args[0])
                                }
                                ("get" | "get_mut" | "drain", 1)
                                    if is_u8 && matches!(args[0].kind, ExprKind::Range { .. }) =>
                                {
                                    true
                                }
                                _ => false,
                            };
                            if matched {
                                return true;
                            }
                        }
                        has_untyped_int_elem_call(var, is_u8, receiver)
                            || args
                                .iter()
                                .any(|a| has_untyped_int_elem_call(var, is_u8, a))
                    }
                    ExprKind::Try(inner_e) | ExprKind::Unary { expr: inner_e, .. } => {
                        has_untyped_int_elem_call(var, is_u8, inner_e)
                    }
                    ExprKind::Block { block, .. }
                    | ExprKind::Loop { body: block, .. }
                    | ExprKind::While { body: block, .. }
                    | ExprKind::WhileLet { body: block, .. }
                    | ExprKind::For { body: block, .. } => {
                        block_has_int_elem_call(var, is_u8, block)
                    }
                    ExprKind::If {
                        cond,
                        then_blk,
                        else_expr,
                        ..
                    } => {
                        has_untyped_int_elem_call(var, is_u8, cond)
                            || block_has_int_elem_call(var, is_u8, then_blk)
                            || else_expr
                                .as_deref()
                                .is_some_and(|ee| has_untyped_int_elem_call(var, is_u8, ee))
                    }
                    ExprKind::IfLet {
                        scrutinee,
                        then_blk,
                        else_expr,
                        ..
                    } => {
                        has_untyped_int_elem_call(var, is_u8, scrutinee)
                            || block_has_int_elem_call(var, is_u8, then_blk)
                            || else_expr
                                .as_deref()
                                .is_some_and(|ee| has_untyped_int_elem_call(var, is_u8, ee))
                    }
                    _ => false,
                }
            }
            fn block_has_int_elem_call(var: &str, is_u8: bool, b: &Block) -> bool {
                b.stmts.iter().any(|s| match &s.kind {
                    StmtKind::Expr { expr, .. } => has_untyped_int_elem_call(var, is_u8, expr),
                    StmtKind::Let { init, .. } => init
                        .as_ref()
                        .is_some_and(|ie| has_untyped_int_elem_call(var, is_u8, ie)),
                    StmtKind::Item(_) => false,
                }) || b
                    .tail
                    .as_deref()
                    .is_some_and(|t| has_untyped_int_elem_call(var, is_u8, t))
            }
            let found_int_call = rem_stmts.iter().any(|s| match &s.kind {
                StmtKind::Expr { expr, .. } => has_untyped_int_elem_call(name, is_u8, expr),
                StmtKind::Let { init, .. } => init
                    .as_ref()
                    .is_some_and(|ie| has_untyped_int_elem_call(name, is_u8, ie)),
                StmtKind::Item(_) => false,
            }) || tail
                .is_some_and(|t| has_untyped_int_elem_call(name, is_u8, t));
            if found_int_call {
                return inner;
            }
        }
        et
    }

    fn scan_stmts_for_into_iter_inspect_elem(
        &mut self,
        var: &str,
        gid: GenericTypeId,
        stmts: &[Stmt],
    ) -> Option<TypeId> {
        let ii_tid = self.sema.core_trait_id("iter", "IntoIterator")?;
        let mut key_ty_opt: Option<(TypeId, usize)> = None;
        self.sema.sync_trait_impl_index();
        let ii_idxs = self
            .sema
            .trait_impls_by_trait
            .get(&ii_tid)
            .cloned()
            .unwrap_or_default();
        for ti_idx in ii_idxs {
            if self.sema.trait_impls[ti_idx].block.generics.len() != 1 {
                continue;
            }
            let ti_mod = self.sema.trait_impls[ti_idx].mod_id;
            let GenericParam::Type { name: tname, .. } =
                self.sema.trait_impls[ti_idx].block.generics[0].clone()
            else {
                continue;
            };
            let target_base = match &self.sema.trait_impls[ti_idx].block.target.kind {
                TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                _ => &self.sema.trait_impls[ti_idx].block.target,
            };
            let TypeExprKind::Path { segs, .. } = &target_base.kind else {
                continue;
            };
            if self.sema.resolve_generic_type_path(segs, ti_mod) != Some(gid) {
                continue;
            }
            let key_te_opt = self.sema.trait_impls[ti_idx].block.items.iter().find_map(|it| {
                if let ItemKind::TypeAlias { name, ty, .. } = &it.kind
                    && name == "Item"
                    && let TypeExprKind::Tuple(elems) = &ty.kind
                    && elems.len() == 2
                {
                    let is_t = |te: &TypeExpr| -> bool {
                        let inner = match &te.kind {
                            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                            _ => te,
                        };
                        matches!(&inner.kind, TypeExprKind::Path { segs: s, args: a } if s.len() == 1 && a.is_empty() && s[0] == tname)
                    };
                    if is_t(&elems[1]) && !type_expr_has_infer(&elems[0]) {
                        return Some(elems[0].clone());
                    }
                }
                None
            });
            if let Some(kte) = key_te_opt {
                let saved = core::mem::take(&mut self.sema.subst_stack);
                let kt = self.sema.resolve_type(&kte, ti_mod, None).ok();
                self.sema.subst_stack = saved;
                if let Some(k) = kt {
                    key_ty_opt = Some((k, 0));
                    break;
                }
            }
        }
        let (key_ty, key_idx) = key_ty_opt?;
        let val_idx = 1 - key_idx;
        fn find_inspect_closure<'b>(
            var: &str,
            e: &'b Expr,
        ) -> Option<(&'b [ClosureParam], &'b Expr)> {
            if let ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } = &e.kind
            {
                if matches!(method.as_str(), "inspect" | "for_each" | "filter" | "map")
                    && args.len() == 1
                    && let ExprKind::Closure { params, body, .. } = &args[0].kind
                    && params.len() == 1
                {
                    let mut cur = receiver.as_ref();
                    while let ExprKind::MethodCall {
                        receiver: r,
                        method: m,
                        ..
                    } = &cur.kind
                    {
                        if matches!(
                            m.as_str(),
                            "into_iter" | "iter" | "iter_mut" | "rev" | "take" | "skip"
                        ) && is_var_path(r, var)
                        {
                            return Some((params.as_slice(), body.as_ref()));
                        }
                        cur = r.as_ref();
                    }
                }
                return find_inspect_closure(var, receiver);
            }
            None
        }
        for st in stmts {
            let e_opt = match &st.kind {
                StmtKind::Let { init, .. } => init.as_ref(),
                StmtKind::Expr { expr, .. } => Some(expr),
                _ => None,
            };
            let Some(e) = e_opt else { continue };
            if let Some((params, body)) = find_inspect_closure(var, e) {
                let inner_pat = match &params[0].pat.kind {
                    PatKind::Ref { inner, .. } => inner.as_ref(),
                    _ => &params[0].pat,
                };
                if let PatKind::Tuple { elems, .. } = &inner_pat.kind
                    && elems.len() == 2
                    && let PatKind::Ident {
                        name: vname,
                        subpat: None,
                        ..
                    } = &elems[val_idx].kind
                {
                    let mark = self.hint_env.len();
                    self.push_pat_hint_bindings(&elems[key_idx], key_ty, vname);
                    let res = self.scan_expr_for_var_hint(vname, body);
                    self.hint_env.truncate(mark);
                    if let Some(vt) = res {
                        return Some(self.sema.types.deref_inner(vt).unwrap_or(vt));
                    }
                }
            }
        }
        None
    }

    fn scan_stmts_for_entry_or_index_elem(
        &mut self,
        var: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
    ) -> Option<TypeId> {
        for (i, st) in stmts.iter().enumerate() {
            match &st.kind {
                StmtKind::Let {
                    pat:
                        Pat {
                            kind:
                                PatKind::Ident {
                                    name: ename,
                                    subpat: None,
                                    ..
                                },
                            ..
                        },
                    init:
                        Some(Expr {
                            kind:
                                ExprKind::MethodCall {
                                    receiver, method, ..
                                },
                            ..
                        }),
                    ..
                } if is_var_path(receiver, var) && method.contains("entry") => {
                    if let Some(ts) = self.scan_stmts_for_method_args(
                        ename,
                        &["insert"],
                        1,
                        &stmts[i + 1..],
                        tail,
                        default_nums,
                    ) {
                        return Some(ts[0]);
                    }
                }
                StmtKind::Expr { expr, .. } => match &expr.kind {
                    ExprKind::Block { block, .. } => {
                        if let Some(t) = self.scan_stmts_for_entry_or_index_elem(
                            var,
                            &block.stmts,
                            block.tail.as_deref(),
                            default_nums,
                        ) {
                            return Some(t);
                        }
                    }
                    ExprKind::AssertEq { lhs, rhs, .. }
                    | ExprKind::Binary {
                        op: BinOpKind::Eq | BinOpKind::Ne,
                        lhs,
                        rhs,
                    } => {
                        let val_opt = match (&lhs.kind, &rhs.kind) {
                            (ExprKind::Index { base, .. }, _) if is_var_path(base, var) => {
                                Some(rhs.as_ref())
                            }
                            (_, ExprKind::Index { base, .. }) if is_var_path(base, var) => {
                                Some(lhs.as_ref())
                            }
                            _ => None,
                        };
                        if let Some(ve) = val_opt
                            && let Some(vt) = self.quick_infer_expr_ty_ex(ve, default_nums)
                        {
                            return Some(vt);
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        None
    }

    fn infer_smallvec_partial_tuple_push(
        &mut self,
        name: &str,
        rem_stmts: &[Stmt],
        default_nums: bool,
        _span: Span,
    ) -> Option<TypeId> {
        fn collect_push_tuples<'b>(name: &str, stmts: &'b [Stmt], out: &mut Vec<&'b [Expr]>) {
            fn walk_expr<'b>(name: &str, e: &'b Expr, out: &mut Vec<&'b [Expr]>) {
                match &e.kind {
                    ExprKind::MethodCall {
                        receiver,
                        method,
                        args,
                        ..
                    } if method == "push" && args.len() == 1 && is_var_path(receiver, name) => {
                        if let ExprKind::Tuple(es) = &args[0].kind {
                            out.push(es.as_slice());
                        }
                    }
                    ExprKind::Block { block, .. }
                    | ExprKind::Loop { body: block, .. }
                    | ExprKind::While { body: block, .. }
                    | ExprKind::WhileLet { body: block, .. }
                    | ExprKind::For { body: block, .. } => {
                        collect_push_tuples(name, &block.stmts, out);
                        if let Some(t) = block.tail.as_deref() {
                            walk_expr(name, t, out);
                        }
                    }
                    ExprKind::If {
                        then_blk,
                        else_expr,
                        ..
                    }
                    | ExprKind::IfLet {
                        then_blk,
                        else_expr,
                        ..
                    } => {
                        collect_push_tuples(name, &then_blk.stmts, out);
                        if let Some(t) = then_blk.tail.as_deref() {
                            walk_expr(name, t, out);
                        }
                        if let Some(ee) = else_expr.as_deref() {
                            walk_expr(name, ee, out);
                        }
                    }
                    ExprKind::Match { arms, .. } => {
                        for a in arms {
                            walk_expr(name, &a.body, out);
                        }
                    }
                    _ => {}
                }
            }
            for st in stmts {
                match &st.kind {
                    StmtKind::Expr { expr, .. } => walk_expr(name, expr, out),
                    StmtKind::Let { init: Some(ie), .. } => walk_expr(name, ie, out),
                    _ => {}
                }
            }
        }
        let mut pushed_tuples = Vec::new();
        collect_push_tuples(name, rem_stmts, &mut pushed_tuples);
        let first_tup = pushed_tuples.first()?;
        if first_tup.len() < 2 {
            return None;
        }
        let mut slots: Vec<Option<TypeId>> = vec![None; first_tup.len()];
        for tup in &pushed_tuples {
            if tup.len() != slots.len() {
                continue;
            }
            for (slot, e) in slots.iter_mut().zip(tup.iter()) {
                if slot.is_none()
                    && !super::ast_util::is_bare_none_path(e)
                    && let Some(t) = self.quick_infer_expr_ty_ex(e, default_nums)
                {
                    *slot = Some(t);
                }
            }
        }
        if slots.iter().all(Option::is_some) {
            return Some(
                self.sema
                    .types
                    .intern_tuple(slots.into_iter().map(Option::unwrap).collect()),
            );
        }
        if slots.iter().all(Option::is_none) {
            return None;
        }
        let prov_elems: Vec<TypeId> = slots.iter().map(|s| s.unwrap_or(TY_UNIT)).collect();
        let prov_tup = self.sema.types.intern_tuple(prov_elems);
        let prov_ref = self.sema.types.intern_ref(true, prov_tup);
        for st in rem_stmts {
            let StmtKind::Expr { expr, .. } = &st.kind else {
                continue;
            };
            let ExprKind::For {
                pat, iter, body, ..
            } = &expr.kind
            else {
                continue;
            };
            let iter_is_var = match &iter.kind {
                ExprKind::MethodCall {
                    receiver,
                    method,
                    args,
                    ..
                } if args.is_empty()
                    && matches!(method.as_str(), "iter_mut" | "iter" | "into_iter")
                    && is_var_path(receiver, name) =>
                {
                    true
                }
                ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr: inner,
                } if is_var_path(inner, name) => true,
                _ => false,
            };
            if !iter_is_var {
                continue;
            }
            let PatKind::Ident {
                name: loop_var,
                subpat: None,
                ..
            } = &pat.kind
            else {
                continue;
            };
            let mark = self.hint_env.len();
            self.hint_env.push((loop_var.clone(), Some(prov_ref)));
            for bst in &body.stmts {
                if let StmtKind::Expr {
                    expr:
                        Expr {
                            kind: ExprKind::Assign { lhs, rhs },
                            ..
                        },
                    ..
                } = &bst.kind
                    && let ExprKind::Field {
                        base,
                        field: FieldName::Index(fidx),
                    } = &lhs.kind
                    && is_var_path(base, loop_var)
                    && let idx = *fidx as usize
                    && idx < slots.len()
                    && slots[idx].is_none()
                    && let Some(rt) = self.quick_infer_expr_ty_ex(rhs, default_nums)
                {
                    slots[idx] = Some(rt);
                }
            }
            self.hint_env.truncate(mark);
        }
        if slots.iter().all(Option::is_some) {
            return Some(
                self.sema
                    .types
                    .intern_tuple(slots.into_iter().map(Option::unwrap).collect()),
            );
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::rust::sema) fn infer_collection_ctor_hint(
        &mut self,
        name: &str,
        init: &Expr,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
        default_nums: bool,
    ) -> Option<TypeId> {
        if let ExprKind::Try(inner) = &init.kind {
            return self.infer_collection_ctor_hint(
                name,
                inner,
                rem_stmts,
                tail,
                block_expected,
                default_nums,
            );
        }
        if let ExprKind::MethodCall {
            receiver: inner,
            method,
            args,
            ty_args,
        } = &init.kind
            && args.is_empty()
            && ty_args.is_empty()
            && matches!(method.as_str(), "panic_on_oom" | "unwrap" | "expect")
            && let Some(h) = self.infer_collection_ctor_hint(
                name,
                inner,
                rem_stmts,
                tail,
                block_expected,
                default_nums,
            )
        {
            return Some(h);
        }
        if let ExprKind::Block { block, .. } = &init.kind
            && let Some(btail) = block.tail.as_deref()
            && let Some(h) = self.infer_collection_ctor_hint(
                name,
                btail,
                rem_stmts,
                tail,
                block_expected,
                default_nums,
            )
        {
            return Some(h);
        }
        if let ExprKind::Match { scrutinee, arms } = &init.kind {
            let unwraps_ok_or_some = arms.iter().any(|a| {
                matches!(
                    &a.pat.kind,
                    PatKind::TupleStruct { path, elems, .. }
                        if elems.len() == 1
                            && matches!(path.last().map(String::as_str), Some("Ok" | "Some"))
                            && matches!(
                                &elems[0].kind,
                                PatKind::Ident { name: bn, subpat: None, .. }
                                    if is_var_path(&a.body, bn)
                            )
                )
            });
            if unwraps_ok_or_some
                && let Some(h) = self.infer_collection_ctor_hint(
                    name,
                    scrutinee,
                    rem_stmts,
                    tail,
                    block_expected,
                    default_nums,
                )
            {
                return Some(h);
            }
            for a in arms {
                let abody = match &a.body.kind {
                    ExprKind::Block { block, .. } => block.tail.as_deref().unwrap_or(&a.body),
                    _ => &a.body,
                };
                if let ExprKind::Call { callee, args } = &abody.kind
                    && args.is_empty()
                    && let ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args,
                    } = &callee.kind
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && segs.len() >= 2
                    && segs[segs.len() - 2] == "Vec"
                    && segs[segs.len() - 1] == "new"
                    && let Some(vgid) = self.sema.core_vec_gid()
                {
                    if let Some(vh) = self.infer_collection_ctor_hint(
                        name,
                        abody,
                        rem_stmts,
                        tail,
                        block_expected,
                        default_nums,
                    ) {
                        return Some(vh);
                    }
                    if self.ctor_hint_depth < 4 {
                        self.ctor_hint_depth += 1;
                        let sh =
                            self.scan_stmts_for_var_hint(name, rem_stmts, tail, block_expected);
                        self.ctor_hint_depth -= 1;
                        if let Some(st) = sh {
                            let inner = self.sema.types.deref_inner(st).unwrap_or(st);
                            if let TypeKind::Slice(el) = *self.sema.types.get(inner)
                                && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                                    vgid,
                                    vec![MonoArg::Type(el)],
                                    init.span,
                                )
                            {
                                return Some(vt);
                            }
                        }
                    }
                }
            }
            if self.ctor_hint_depth < 4
                && arms.iter().any(|a| {
                    let abody = match &a.body.kind {
                        ExprKind::Block { block, .. } => block.tail.as_deref().unwrap_or(&a.body),
                        _ => &a.body,
                    };
                    matches!(
                        &abody.kind,
                        ExprKind::Call { callee, .. }
                            if matches!(
                                &callee.kind,
                                ExprKind::Path { segs, parent_ty_args, ty_args }
                                    if parent_ty_args.is_empty()
                                        && ty_args.is_empty()
                                        && segs.len() >= 2
                                        && self.sema.resolve_generic_enum_variant_path(segs, self.mod_id).is_some()
                            )
                    )
                })
            {
                self.ctor_hint_depth += 1;
                let sh = self.scan_stmts_for_var_hint(name, rem_stmts, tail, block_expected);
                self.ctor_hint_depth -= 1;
                if let Some(st) = sh {
                    return Some(st);
                }
            }
        }
        if let ExprKind::Unary {
            op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
            expr: inner,
        } = &init.kind
        {
            return self
                .infer_collection_ctor_hint(name, inner, rem_stmts, tail, None, default_nums)
                .map(|t| {
                    self.sema
                        .types
                        .intern_ref(matches!(op, UnaryOp::AddrOfMut), t)
                });
        }
        if let ExprKind::MethodCall {
            receiver,
            method,
            ty_args: mta,
            args: margs,
        } = &init.kind
            && method == "pipe"
            && mta.is_empty()
            && margs.len() == 1
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } = &margs[0].kind
            && segs.len() >= 2
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
        {
            if segs[segs.len() - 2] == "ManuallyDrop"
                && segs.last().map(String::as_str) == Some("new")
            {
                if let Some(inner_ty) = self.infer_collection_ctor_hint(
                    name,
                    receiver,
                    rem_stmts,
                    tail,
                    block_expected,
                    default_nums,
                ) && let Some(md_gid) = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("mem"),
                        String::from("ManuallyDrop"),
                    ],
                    self.mod_id,
                ) {
                    return self
                        .sema
                        .instantiate_generic_type_mono(
                            md_gid,
                            vec![MonoArg::Type(inner_ty)],
                            init.span,
                        )
                        .ok();
                }
                return None;
            }
            let synth_call = Expr {
                kind: ExprKind::Call {
                    callee: Box::new(margs[0].clone()),
                    args: vec![receiver.as_ref().clone()],
                },
                span: init.span,
            };
            return self.infer_collection_ctor_hint(
                name,
                &synth_call,
                rem_stmts,
                tail,
                block_expected,
                default_nums,
            );
        }
        if let ExprKind::If {
            then_blk,
            else_expr: Some(ee),
            ..
        } = &init.kind
        {
            let is_default_call = |e: &Expr| -> bool {
                let inner = match &e.kind {
                    ExprKind::Block { block, .. } => block.tail.as_deref().unwrap_or(e),
                    _ => e,
                };
                matches!(
                    &inner.kind,
                    ExprKind::Call { callee, args }
                        if args.is_empty()
                            && matches!(
                                &callee.kind,
                                ExprKind::Path { segs, parent_ty_args, ty_args }
                                    if parent_ty_args.is_empty()
                                        && ty_args.is_empty()
                                        && segs.last().map(String::as_str) == Some("default")
                            )
                )
            };
            if let Some(tt) = then_blk.tail.as_deref()
                && is_default_call(ee)
                && let Some(h) = self.infer_collection_ctor_hint(
                    name,
                    tt,
                    rem_stmts,
                    tail,
                    block_expected,
                    default_nums,
                )
            {
                return Some(h);
            }
            if let Some(tt) = then_blk.tail.as_deref()
                && is_default_call(tt)
                && let Some(h) = self.infer_collection_ctor_hint(
                    name,
                    ee,
                    rem_stmts,
                    tail,
                    block_expected,
                    default_nums,
                )
            {
                return Some(h);
            }
        }
        if let ExprKind::Block { block, .. } = &init.kind
            && block
                .tail
                .as_deref()
                .is_some_and(|t| is_var_path(t, "__vec_buf"))
            && let Some(val_init) = block.stmts.iter().find_map(|st| match &st.kind {
                StmtKind::Let {
                    pat:
                        Pat {
                            kind: PatKind::Ident { name: vn, .. },
                            ..
                        },
                    init: Some(vi),
                    ..
                } if vn == "__vec_val" => Some(vi),
                StmtKind::Expr {
                    expr:
                        Expr {
                            kind: ExprKind::If { then_blk, .. },
                            ..
                        },
                    ..
                } => then_blk.stmts.iter().find_map(|ist| match &ist.kind {
                    StmtKind::Let {
                        pat:
                            Pat {
                                kind: PatKind::Ident { name: vn, .. },
                                ..
                            },
                        init: Some(vi),
                        ..
                    } if vn == "__vec_val" => Some(vi),
                    _ => None,
                }),
                _ => None,
            })
            && let Some(elem_ty) =
                self.scan_stmts_for_indexed_elem_ty(name, val_init, rem_stmts, tail, default_nums)
            && !self.sema.types.is_unsized(elem_ty)
            && let Some(vgid) = self.sema.core_vec_gid()
            && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                vgid,
                vec![MonoArg::Type(elem_ty)],
                init.span,
            )
        {
            return Some(vty);
        }
        if let ExprKind::Block { block, .. } = &init.kind
            && let Some(vname) = match block.tail.as_deref().map(|t| &t.kind) {
                Some(ExprKind::Path { segs, .. })
                    if segs.len() == 1
                        && matches!(segs[0].as_str(), "__v" | "__vec_lit" | "__vec_buf") =>
                {
                    Some(segs[0].as_str())
                }
                _ => None,
            }
            && let Some(tup_es) = block.stmts.iter().find_map(|st| {
                if let StmtKind::Expr {
                    expr:
                        Expr {
                            kind:
                                ExprKind::MethodCall {
                                    receiver,
                                    method,
                                    args: margs,
                                    ..
                                },
                            ..
                        },
                    ..
                } = &st.kind
                    && method == "push"
                    && margs.len() == 1
                    && is_var_path(receiver, vname)
                    && let ExprKind::Tuple(es) = &margs[0].kind
                    && !es.is_empty()
                {
                    Some(es)
                } else {
                    None
                }
            })
        {
            let mut slot_tys: Vec<Option<TypeId>> = Vec::with_capacity(tup_es.len());
            let mut missing = 0usize;
            for e in tup_es {
                if !super::expr_needs_inference_hint(e)
                    && let Some(t) = self.quick_infer_expr_ty_ex(e, default_nums)
                {
                    slot_tys.push(Some(t));
                } else {
                    slot_tys.push(None);
                    missing += 1;
                }
            }
            if missing > 0 && missing < tup_es.len() {
                for st in rem_stmts {
                    let StmtKind::Expr { expr: se, .. } = &st.kind else {
                        continue;
                    };
                    if let ExprKind::WhileLet {
                        pat,
                        scrutinee,
                        body,
                        ..
                    } = &se.kind
                        && let ExprKind::MethodCall {
                            receiver: srecv,
                            method: smeth,
                            args: sargs,
                            ..
                        } = &scrutinee.kind
                        && is_var_path(srecv, name)
                        && matches!(smeth.as_str(), "pop" | "pop_front" | "pop_back")
                        && sargs.is_empty()
                        && let PatKind::TupleStruct {
                            path: spath,
                            elems: selems,
                            ..
                        } = &pat.kind
                        && spath.last().map(String::as_str) == Some("Some")
                        && selems.len() == 1
                        && let PatKind::Tuple {
                            elems: pelems,
                            rest_pos: None,
                        } = &selems[0].kind
                        && pelems.len() == tup_es.len()
                    {
                        let mark = self.hint_env.len();
                        for (pi, st_opt) in slot_tys.iter().enumerate() {
                            if let Some(st_ty) = *st_opt {
                                self.push_pat_hint_bindings(&pelems[pi], st_ty, name);
                            }
                        }
                        for pi in 0..tup_es.len() {
                            if slot_tys[pi].is_none()
                                && let PatKind::Ident {
                                    name: sname,
                                    subpat: None,
                                    ..
                                } = &pelems[pi].kind
                                && self.ctor_hint_depth < 4
                            {
                                self.ctor_hint_depth += 1;
                                let inf = self.infer_collection_ctor_hint(
                                    sname,
                                    &tup_es[pi],
                                    &body.stmts,
                                    body.tail.as_deref(),
                                    None,
                                    default_nums,
                                );
                                self.ctor_hint_depth -= 1;
                                if let Some(t) = inf {
                                    slot_tys[pi] = Some(t);
                                }
                            }
                        }
                        self.hint_env.truncate(mark);
                        if slot_tys.iter().all(Option::is_some) {
                            let elems: Vec<TypeId> =
                                slot_tys.into_iter().map(Option::unwrap).collect();
                            let tup_ty = self.sema.types.intern_tuple(elems);
                            if let Some(vgid) = self.sema.core_vec_gid()
                                && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                                    vgid,
                                    vec![MonoArg::Type(tup_ty)],
                                    init.span,
                                )
                            {
                                return Some(vty);
                            }
                        }
                        break;
                    }
                }
            }
        }
        if let ExprKind::Path {
            segs,
            parent_ty_args,
            ty_args,
        } = &init.kind
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && segs.len() >= 2
            && let Some((egid, _)) = self
                .sema
                .resolve_generic_enum_variant_path(segs, self.mod_id)
            && self.ctor_hint_depth < 4
        {
            let prev_tgid = self.hint_target_gid.replace(egid);
            self.ctor_hint_depth += 1;
            let h = self.scan_stmts_for_var_hint(name, rem_stmts, tail, block_expected);
            self.ctor_hint_depth -= 1;
            self.hint_target_gid = prev_tgid;
            if let Some(t) = h {
                return Some(t);
            }
        }
        if let ExprKind::MethodCall {
            receiver,
            method,
            ty_args,
            ..
        } = &init.kind
            && ty_args.is_empty()
            && self.ctor_hint_depth < 4
            && let Some(raw_rty) = self.quick_infer_expr_ty(receiver)
        {
            let rty = self.sema.types.deref_inner(raw_rty).unwrap_or(raw_rty);
            let ret_gid = self
                .sema
                .find_generic_impl_method(rty, method)
                .or_else(|| self.sema.find_trait_impl_method(rty, method, None))
                .and_then(|(_, _, fdecl, _, fn_mod, _)| {
                    if fdecl.generics.is_empty() {
                        return None;
                    }
                    let TypeExprKind::Path { segs, .. } = &fdecl.ret.as_ref()?.kind else {
                        return None;
                    };
                    self.sema.resolve_generic_type_path(segs, fn_mod)
                });
            if let Some(rgid) = ret_gid {
                let prev_tgid = self.hint_target_gid.replace(rgid);
                self.ctor_hint_depth += 1;
                let h = self.scan_stmts_for_var_hint(name, rem_stmts, tail, block_expected);
                self.ctor_hint_depth -= 1;
                self.hint_target_gid = prev_tgid;
                if let Some(t) = h {
                    return Some(t);
                }
            }
        }
        let ExprKind::Call {
            callee,
            args: call_args,
        } = &init.kind
        else {
            return None;
        };
        let ExprKind::Path {
            segs,
            parent_ty_args,
            ty_args,
        } = &callee.kind
        else {
            return None;
        };
        let parent_has_infer = parent_ty_args
            .iter()
            .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t)));
        if segs.len() >= 2
            && segs.last().map(String::as_str) == Some("new")
            && matches!(
                segs[segs.len() - 2].as_str(),
                "Arc"
                    | "Rc"
                    | "Box"
                    | "Mutex"
                    | "RwLock"
                    | "RefCell"
                    | "Cell"
                    | "UnsafeCell"
                    | "Cursor"
            )
            && (parent_ty_args.is_empty() || parent_has_infer)
            && ty_args.is_empty()
            && call_args.len() == 1
            && self.ctor_hint_depth < 6
            && let Some(gid) = self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
            && {
                let gparams = &self.sema.generic_types[gid.0 as usize].generics;
                gparams.len() == 1 && matches!(gparams[0], GenericParam::Type { .. })
            }
        {
            let peeled_expected = block_expected.and_then(|exp| {
                if let Some((og, margs)) = self.sema.mono_type_origin.get(&exp)
                    && *og == gid
                    && let Some(MonoArg::Type(inner_t)) = margs.first()
                {
                    Some(*inner_t)
                } else {
                    None
                }
            });
            let inner_block_expected = peeled_expected.or(block_expected);
            self.ctor_hint_depth += 1;
            let inner_hint = self
                .infer_collection_ctor_hint(
                    name,
                    &call_args[0],
                    rem_stmts,
                    tail,
                    inner_block_expected,
                    default_nums,
                )
                .or_else(|| {
                    if matches!(
                        &call_args[0].kind,
                        ExprKind::Path { segs: ns, parent_ty_args: np, ty_args: nt }
                            if np.is_empty()
                                && nt.is_empty()
                                && ns.last().map(String::as_str) == Some("None")
                    ) && let Some(ogid) = self.sema.core_option_gid()
                    {
                        self.infer_wrapped_none_option_ty(
                            name,
                            ogid,
                            rem_stmts,
                            tail,
                            block_expected,
                            init.span,
                        )
                    } else if let ExprKind::ArrayRepeat { value, count } = &call_args[0].kind
                        && (is_untyped_int_expr(value)
                            || super::ast_util::is_untyped_float_expr(value)
                            || self.expr_has_unbound_generic_ret(value))
                        && let Ok((cv, _)) = self.sema.eval_const_expr(
                            count,
                            Some(TY_USIZE),
                            self.mod_id,
                            self.self_ty,
                        )
                        && let Some(n) = cv.as_i128().filter(|&n| n >= 0)
                    {
                        let prev_ps = core::mem::replace(&mut self.hint_prefer_slice, true);
                        let raw_h = self.scan_stmts_for_var_hint(name, rem_stmts, tail, None);
                        self.hint_prefer_slice = prev_ps;
                        raw_h.and_then(|ht| {
                            let base = self.sema.types.deref_inner(ht).unwrap_or(ht);
                            let elem = match *self.sema.types.get(base) {
                                TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => e,
                                _ => return None,
                            };
                            (!self.sema.types.is_unsized(elem))
                                .then(|| self.sema.types.intern_array(elem, n as u64))
                        })
                    } else if let ExprKind::Call {
                        callee: ev_callee,
                        args: ev_args,
                    } = &call_args[0].kind
                        && let ExprKind::Path {
                            segs: ev_segs,
                            parent_ty_args: ev_pta,
                            ty_args: ev_ta,
                        } = &ev_callee.kind
                        && ev_pta.is_empty()
                        && ev_ta.is_empty()
                        && let Some((egid, init_vidx)) = self
                            .sema
                            .resolve_generic_enum_variant_path(ev_segs, self.mod_id)
                        && let tpl = self.sema.generic_types[egid.0 as usize].clone()
                        && let crate::rust::sema::generics::GenericTypeKind::Enum(ref ed) = tpl.kind
                    {
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        if let Some(iv) = ed.variants.get(init_vidx)
                            && let StructKind::Tuple(ref ftes) = iv.kind
                        {
                            for (ft, fa) in ftes.iter().zip(ev_args.iter()) {
                                if let Some(at) = self.quick_infer_expr_ty(fa) {
                                    self.sema.unify_type_expr(
                                        &ft.ty,
                                        at,
                                        &tpl.generics,
                                        &mut inf_t,
                                        &mut inf_c,
                                        tpl.mod_id,
                                        None,
                                    );
                                }
                            }
                        }
                        let is_into_inner_of = |e: &Expr| -> bool {
                            matches!(
                                &e.kind,
                                ExprKind::MethodCall { receiver, method, args, ty_args }
                                    if method == "into_inner"
                                        && args.is_empty()
                                        && ty_args.is_empty()
                                        && is_var_path(receiver, name)
                            )
                        };
                        let match_arms_and_exp: Option<(&[MatchArm], Option<TypeId>)> = rem_stmts
                            .iter()
                            .find_map(|st| match &st.kind {
                                StmtKind::Expr {
                                    expr:
                                        Expr {
                                            kind: ExprKind::Match { scrutinee, arms },
                                            ..
                                        },
                                    ..
                                } if is_into_inner_of(scrutinee) => Some((arms.as_slice(), None)),
                                _ => None,
                            })
                            .or_else(|| {
                                tail.and_then(|te| match &te.kind {
                                    ExprKind::Match { scrutinee, arms }
                                        if is_into_inner_of(scrutinee) =>
                                    {
                                        Some((arms.as_slice(), block_expected))
                                    }
                                    _ => None,
                                })
                            });
                        if let Some((arms, m_exp)) = match_arms_and_exp {
                            let eff_exp = m_exp.or((!self.is_inferring_ret).then_some(self.ret_ty));
                            for arm in arms {
                                let PatKind::TupleStruct {
                                    path: apath,
                                    elems: aelems,
                                    ..
                                } = &arm.pat.kind
                                else {
                                    continue;
                                };
                                let Some(vname) = apath.last() else {
                                    continue;
                                };
                                let Some(vdecl) = ed.variants.iter().find(|v| v.name == *vname)
                                else {
                                    continue;
                                };
                                let StructKind::Tuple(ref ftes) = vdecl.kind else {
                                    continue;
                                };
                                for (ft, pe) in ftes.iter().zip(aelems.iter()) {
                                    let PatKind::Ident {
                                        name: bname,
                                        subpat: None,
                                        ..
                                    } = &pe.kind
                                    else {
                                        continue;
                                    };
                                    let mut arm_tail = &arm.body;
                                    while let ExprKind::Block { block: ab, .. } = &arm_tail.kind {
                                        if let Some(t) = ab.tail.as_deref() {
                                            arm_tail = t;
                                        } else {
                                            break;
                                        }
                                    }
                                    let bound_ty = eff_exp
                                        .and_then(|et| self.unwrap_var_use(arm_tail, bname, et))
                                        .or_else(|| self.scan_expr_for_var_hint(bname, &arm.body));
                                    if let Some(bt) = bound_ty {
                                        self.sema.unify_type_expr(
                                            &ft.ty,
                                            bt,
                                            &tpl.generics,
                                            &mut inf_t,
                                            &mut inf_c,
                                            tpl.mod_id,
                                            None,
                                        );
                                    }
                                }
                            }
                        }
                        self.finalize_generic_bindings(
                            &tpl.name,
                            &tpl.generics,
                            &inf_t,
                            &inf_c,
                            tpl.mod_id,
                            init.span,
                        )
                        .ok()
                        .and_then(|(_, margs)| {
                            self.sema
                                .instantiate_generic_type_mono(egid, margs, init.span)
                                .ok()
                        })
                    } else {
                        None
                    }
                })
                .or_else(|| {
                    if segs[segs.len() - 2] == "Cursor"
                        && let ExprKind::Call {
                            callee: inner_c,
                            args: inner_a,
                        } = &call_args[0].kind
                        && inner_a.len() <= 1
                        && let ExprKind::Path {
                            segs: isegs,
                            parent_ty_args: ipa,
                            ty_args: ita,
                        } = &inner_c.kind
                        && ipa.is_empty()
                        && ita.is_empty()
                        && isegs.len() >= 2
                        && isegs[isegs.len() - 2] == "Vec"
                        && matches!(
                            isegs.last().map(String::as_str),
                            Some("new" | "with_capacity")
                        )
                        && self.scan_stmts_for_io_byte_buf_use(name, rem_stmts, tail)
                        && let Some(vgid) = self.sema.core_vec_gid()
                    {
                        self.sema
                            .instantiate_generic_type_mono(
                                vgid,
                                vec![MonoArg::Type(TY_U8)],
                                call_args[0].span,
                            )
                            .ok()
                    } else {
                        None
                    }
                })
                .or_else(|| {
                    let exp = inner_block_expected?;
                    let te = tail?;
                    fn expr_extracts_alias(e: &Expr, aliases: &[(String, bool)]) -> Option<bool> {
                        if let ExprKind::Path {
                            segs,
                            parent_ty_args,
                            ty_args,
                        } = &e.kind
                            && segs.len() == 1
                            && parent_ty_args.is_empty()
                            && ty_args.is_empty()
                        {
                            return aliases.iter().find(|(a, _)| a == &segs[0]).map(|(_, u)| *u);
                        }
                        match &e.kind {
                            ExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: operand,
                            }
                            | ExprKind::Try(operand) => {
                                expr_extracts_alias(operand, aliases).map(|_| true)
                            }
                            ExprKind::MethodCall {
                                receiver, method, ..
                            } if matches!(
                                method.as_str(),
                                "lock"
                                    | "try_lock"
                                    | "read"
                                    | "try_read"
                                    | "write"
                                    | "try_write"
                                    | "borrow"
                                    | "try_borrow"
                                    | "borrow_mut"
                                    | "try_borrow_mut"
                                    | "into_inner"
                                    | "get"
                                    | "take"
                                    | "unwrap"
                                    | "expect"
                                    | "clone"
                                    | "to_vec"
                                    | "to_owned"
                                    | "as_ref"
                                    | "as_mut"
                                    | "deref"
                                    | "deref_mut"
                            ) =>
                            {
                                expr_extracts_alias(receiver, aliases).map(|_| true)
                            }
                            ExprKind::Block { block, .. } if block.stmts.is_empty() => block
                                .tail
                                .as_deref()
                                .and_then(|t| expr_extracts_alias(t, aliases)),
                            _ => None,
                        }
                    }
                    let mut aliases: Vec<(String, bool)> = vec![(name.to_string(), false)];
                    for st in rem_stmts {
                        if let StmtKind::Let {
                            pat:
                                Pat {
                                    kind:
                                        PatKind::Ident {
                                            name: bname,
                                            subpat: None,
                                            ..
                                        },
                                    ..
                                },
                            init: Some(bi),
                            ..
                        } = &st.kind
                        {
                            if let Some(u) = expr_extracts_alias(bi, &aliases) {
                                aliases.retain(|(a, _)| a != bname);
                                aliases.push((bname.clone(), u));
                            } else {
                                aliases.retain(|(a, _)| a != bname);
                            }
                        }
                    }
                    let unwrapped = expr_extracts_alias(te, &aliases)?;
                    if !unwrapped && peeled_expected.is_none() {
                        return None;
                    }
                    let inner_arg = &call_args[0];
                    let is_untyped_int =
                        matches!(&inner_arg.kind, ExprKind::IntLit { suffix: None, .. })
                            || matches!(
                                &inner_arg.kind,
                                ExprKind::Unary {
                                    op: UnaryOp::Neg,
                                    expr: operand,
                                } if matches!(operand.kind, ExprKind::IntLit { suffix: None, .. })
                            );
                    if is_untyped_int && self.sema.types.is_int(exp) {
                        return Some(exp);
                    }
                    let is_untyped_float =
                        matches!(&inner_arg.kind, ExprKind::FloatLit { suffix: None, .. })
                            || matches!(
                                &inner_arg.kind,
                                ExprKind::Unary {
                                    op: UnaryOp::Neg,
                                    expr: operand,
                                } if matches!(operand.kind, ExprKind::FloatLit { suffix: None, .. })
                            );
                    if is_untyped_float && self.sema.types.is_float(exp) {
                        return Some(exp);
                    }
                    if let ExprKind::Call {
                        callee: inner_c,
                        args: inner_a,
                    } = &inner_arg.kind
                        && inner_a.len() <= 1
                        && let ExprKind::Path {
                            segs: isegs,
                            parent_ty_args: ipa,
                            ty_args: ita,
                        } = &inner_c.kind
                        && ipa.is_empty()
                        && ita.is_empty()
                        && isegs.len() >= 2
                        && matches!(
                            isegs.last().map(String::as_str),
                            Some("new" | "with_capacity" | "default")
                        )
                        && let Some(raw_igid) = self
                            .sema
                            .resolve_generic_type_path(&isegs[..isegs.len() - 1], self.mod_id)
                        && self
                            .sema
                            .mono_type_origin
                            .get(&exp)
                            .is_some_and(|(og, _)| *og == self.unwrap_generic_type_alias(raw_igid))
                    {
                        return Some(exp);
                    }
                    None
                });
            self.ctor_hint_depth -= 1;
            if let Some(inner_ty) = inner_hint
                && let Ok(wrapped_ty) = self.sema.instantiate_generic_type_mono(
                    gid,
                    vec![MonoArg::Type(inner_ty)],
                    init.span,
                )
            {
                return Some(wrapped_ty);
            }
        }
        if segs.len() >= 2
            && segs.last().map(String::as_str) == Some("new")
            && segs[segs.len() - 2] == "Wrap"
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && call_args.len() == 1
            && let Some(exp) = block_expected
            && let Some(mut t) = tail
        {
            while let ExprKind::Block { block: b, .. } = &t.kind {
                if b.stmts.is_empty()
                    && let Some(bt) = b.tail.as_deref()
                {
                    t = bt;
                } else {
                    break;
                }
            }
            if let ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } = &t.kind
                && matches!(method.as_str(), "transmute_ref" | "transmute_mut")
                && args.is_empty()
                && is_var_path(receiver, name)
                && let Some(src_ty) = self.quick_infer_expr_ty_ex(&call_args[0], default_nums)
                && let Some(gid) = self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                && let Ok(wrap_ty) = self.sema.instantiate_generic_type_mono(
                    self.unwrap_generic_type_alias(gid),
                    vec![MonoArg::Type(src_ty), MonoArg::Type(exp)],
                    init.span,
                )
            {
                return Some(wrap_ty);
            }
        }
        if segs.len() == 1
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && let Some(exp) = block_expected
            && let Some(t) = tail
            && let ExprKind::Field { base, field } = &t.kind
            && is_var_path(base, name)
            && let Some(gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
        {
            let eff_gid = self.unwrap_generic_type_alias(gid);
            let tpl = self.sema.generic_types[eff_gid.0 as usize].clone();
            let field_te_opt = match (&tpl.kind, field) {
                (GenericTypeKind::Struct(sd), FieldName::Index(idx)) => match &sd.kind {
                    StructKind::Tuple(tfs) => tfs.get(*idx as usize).map(|f| f.ty.clone()),
                    _ => None,
                },
                (GenericTypeKind::Struct(sd), FieldName::Named(fnm)) => match &sd.kind {
                    StructKind::Named(nfs) => {
                        nfs.iter().find(|f| f.name == *fnm).map(|f| f.ty.clone())
                    }
                    _ => None,
                },
                _ => None,
            };
            if let Some(fte) = field_te_opt {
                let mut inf_types: BTreeMap<String, TypeId> = BTreeMap::new();
                let mut inf_consts: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
                self.sema.unify_type_expr(
                    &fte,
                    exp,
                    &tpl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl.mod_id,
                    None,
                );
                if let Ok((_, margs)) = self.finalize_generic_bindings(
                    &tpl.name,
                    &tpl.generics,
                    &inf_types,
                    &inf_consts,
                    tpl.mod_id,
                    init.span,
                ) && let Ok(st_ty) = self
                    .sema
                    .instantiate_generic_type_mono(eff_gid, margs, init.span)
                {
                    return Some(st_ty);
                }
            }
        }
        if segs.len() == 1
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && call_args.len() == 1
            && let Some((egid, _)) = self
                .sema
                .resolve_generic_enum_variant_path(segs, self.mod_id)
        {
            let tpl = self.sema.generic_types[egid.0 as usize].clone();
            if tpl.generics.len() == 2
                && let GenericTypeKind::Enum(ed) = &tpl.kind
            {
                let mut inf_types: BTreeMap<String, TypeId> = BTreeMap::new();
                let mut inf_consts: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
                let mut apply_variant = |this: &mut Self, vname: &str, varg: &Expr| -> bool {
                    let Some(var_def) = ed.variants.iter().find(|v| v.name == vname) else {
                        return false;
                    };
                    let StructKind::Tuple(fte_list) = &var_def.kind else {
                        return false;
                    };
                    if fte_list.len() != 1 {
                        return false;
                    }
                    if let Some(aty) = this.quick_infer_expr_ty_ex(varg, default_nums) {
                        this.sema.unify_type_expr(
                            &fte_list[0].ty,
                            aty,
                            &tpl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            tpl.mod_id,
                            None,
                        );
                        return true;
                    }
                    false
                };
                apply_variant(self, &segs[0], &call_args[0]);
                for st in rem_stmts {
                    let StmtKind::Expr { expr, .. } = &st.kind else {
                        continue;
                    };
                    let other_opt = match &expr.kind {
                        ExprKind::AssertEq { lhs, rhs, .. }
                        | ExprKind::Binary {
                            op: BinOpKind::Eq | BinOpKind::Ne,
                            lhs,
                            rhs,
                        } => {
                            if is_var_path(lhs, name) {
                                Some(rhs.as_ref())
                            } else if is_var_path(rhs, name) {
                                Some(lhs.as_ref())
                            } else {
                                None
                            }
                        }
                        ExprKind::Assign { lhs, rhs } if is_var_path(lhs, name) => {
                            Some(rhs.as_ref())
                        }
                        _ => None,
                    };
                    if let Some(Expr {
                        kind:
                            ExprKind::Call {
                                callee: oc,
                                args: oa,
                            },
                        ..
                    }) = other_opt
                        && oa.len() == 1
                        && let ExprKind::Path {
                            segs: osegs,
                            parent_ty_args: op,
                            ty_args: ot,
                        } = &oc.kind
                        && op.is_empty()
                        && ot.is_empty()
                        && let Some(ov) = osegs.last()
                    {
                        apply_variant(self, ov, &oa[0]);
                    }
                }
                if inf_types.len() == 2
                    && let (
                        GenericParam::Type { name: g0, .. },
                        GenericParam::Type { name: g1, .. },
                    ) = (&tpl.generics[0], &tpl.generics[1])
                    && let (Some(&t0), Some(&t1)) =
                        (inf_types.get(g0.as_str()), inf_types.get(g1.as_str()))
                {
                    return self
                        .sema
                        .instantiate_generic_type_mono(
                            egid,
                            vec![MonoArg::Type(t0), MonoArg::Type(t1)],
                            init.span,
                        )
                        .ok();
                }
            }
            return None;
        }
        if segs.len() < 2
            || (!parent_ty_args.is_empty() && !parent_has_infer)
            || !ty_args.is_empty()
        {
            return None;
        }
        let ctor = segs.last()?.as_str();
        let raw_gid = self
            .sema
            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
            .or_else(|| {
                (ctor == "default")
                    .then_some(self.hint_target_gid)
                    .flatten()
            })?;
        let mut gid = raw_gid;
        for _ in 0..4 {
            let tpl = &self.sema.generic_types[gid.0 as usize];
            if let crate::rust::sema::generics::GenericTypeKind::Alias(TypeExpr {
                kind: TypeExprKind::Path { segs: asegs, .. },
                ..
            }) = &tpl.kind
                && let Some(next_gid) = self.sema.resolve_generic_type_path(asegs, tpl.mod_id)
            {
                gid = next_gid;
            } else {
                break;
            }
        }
        let partial_smallvec_len: Option<u64> = if parent_has_infer && parent_ty_args.len() == 1 {
            if let GenericArg::Type(pte) = &parent_ty_args[0]
                && let TypeExprKind::Array(elem_te, len_expr) = &pte.kind
                && type_expr_has_infer(elem_te)
                && let Ok((cv, _)) =
                    self.sema
                        .eval_const_expr(len_expr, Some(TY_USIZE), self.mod_id, self.self_ty)
                && let Some(n) = cv.as_i128()
                && n >= 0
            {
                Some(n as u64)
            } else {
                None
            }
        } else if ctor == "default" {
            self.hint_partial_array_len
        } else {
            None
        };
        if let Some(n) = partial_smallvec_len
            && let Some(elem) = self
                .scan_stmts_for_method_args(name, &["push"], 1, rem_stmts, tail, default_nums)
                .map(|ts| ts[0])
                .or_else(|| {
                    self.scan_stmts_for_method_args(
                        name,
                        &["extend_from_slice"],
                        1,
                        rem_stmts,
                        tail,
                        default_nums,
                    )
                    .and_then(|ts| {
                        let inner = self.sema.types.deref_inner(ts[0]).unwrap_or(ts[0]);
                        match *self.sema.types.get(inner) {
                            TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(e),
                            _ => self.sema.vec_elem_ty(inner),
                        }
                    })
                })
                .or_else(|| self.scan_stmts_for_extend_elem_ty(name, rem_stmts, tail, default_nums))
                .or_else(|| {
                    self.infer_smallvec_partial_tuple_push(name, rem_stmts, default_nums, init.span)
                })
        {
            let arr_ty = self.sema.types.intern_array(elem, n);
            return self
                .sema
                .instantiate_generic_type_mono(gid, vec![MonoArg::Type(arr_ty)], init.span)
                .ok();
        }
        if parent_has_infer && parent_ty_args.len() == 1 {
            if let GenericArg::Type(pte) = &parent_ty_args[0] {
                // `TomlSink::<Option<_>>::new(...)` / `TomlSink::<Vec<_>>::new(...)`:
                // infer inner arg from `.into_inner()` usage in `rem_stmts` / `tail`.
                if let TypeExprKind::Path {
                    segs: psegs,
                    args: pargs,
                } = &pte.kind
                    && pargs.len() == 1
                    && let Some(inner_res) =
                        self.infer_into_inner_usage_ty(name, rem_stmts, tail, block_expected)
                    && let Some(outer_gid) = self.sema.resolve_generic_type_path(psegs, self.mod_id)
                    && self
                        .sema
                        .mono_type_origin
                        .get(&inner_res)
                        .is_some_and(|(og, _)| *og == outer_gid)
                {
                    return self
                        .sema
                        .instantiate_generic_type_mono(
                            gid,
                            vec![MonoArg::Type(inner_res)],
                            init.span,
                        )
                        .ok();
                }
            }
            return None;
        }
        if parent_has_infer && parent_ty_args.len() >= 2 {
            // `let mut v = ContextIterWrapper::<ConstructorVec<_>, _>::default(); foo(ctx, ..., &mut v);`
            // where `foo`'s param has bound `Extend<ElemTy>` and `ctx: &mut C`.
            if ctor == "default"
                && let Some(extend_tid) = self.sema.core_trait_id("iter", "Extend")
            {
                fn find_extend_elem_in_expr(
                    this: &mut BodyChecker<'_>,
                    vname: &str,
                    extend_tid: TraitId,
                    e: &Expr,
                ) -> Option<(TypeId, Option<TypeId>)> {
                    match &e.kind {
                        ExprKind::Call { callee, args } => {
                            for (ai, a) in args.iter().enumerate() {
                                let is_v = is_var_path(a, vname)
                                    || matches!(
                                        &a.kind,
                                        ExprKind::Unary {
                                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                            expr: inner,
                                        } if is_var_path(inner, vname)
                                    );
                                if is_v
                                    && let ExprKind::Path { segs, .. } = &callee.kind
                                    && let Some(gfid) =
                                        this.sema.resolve_generic_fn_path(segs, this.mod_id)
                                {
                                    let gf = this.sema.generic_fns[gfid.0 as usize].clone();
                                    let mut p_idx = 0usize;
                                    for p in &gf.decl.params {
                                        let FnParam::Typed { ty: pte, .. } = p else {
                                            continue;
                                        };
                                        if p_idx == ai {
                                            let inner_p = match &pte.kind {
                                                TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                                                _ => pte,
                                            };
                                            if let TypeExprKind::Path { segs: ps, args: pa } =
                                                &inner_p.kind
                                                && ps.len() == 1
                                                && pa.is_empty()
                                            {
                                                let pname = &ps[0];
                                                for gp in &gf.decl.generics {
                                                    if let GenericParam::Type {
                                                        name,
                                                        trait_bound_args,
                                                        ..
                                                    } = gp
                                                        && name == pname
                                                    {
                                                        for (bp, bargs) in trait_bound_args {
                                                            if this
                                                                .sema
                                                                .resolve_trait_path(bp, gf.mod_id)
                                                                == Some(extend_tid)
                                                                && let Some(GenericArg::Type(ete)) =
                                                                    bargs.first()
                                                                && let Ok(et) =
                                                                    this.sema.resolve_type(
                                                                        ete, gf.mod_id, None,
                                                                    )
                                                            {
                                                                let ctx_ty = (ai > 0)
                                                                    .then(|| {
                                                                        this.quick_infer_expr_ty(
                                                                            &args[0],
                                                                        )
                                                                        .map(|ct| {
                                                                            this.sema
                                                                                .types
                                                                                .deref_inner(ct)
                                                                                .unwrap_or(ct)
                                                                        })
                                                                    })
                                                                    .flatten();
                                                                return Some((et, ctx_ty));
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                            break;
                                        }
                                        p_idx += 1;
                                    }
                                }
                            }
                            args.iter()
                                .find_map(|a| find_extend_elem_in_expr(this, vname, extend_tid, a))
                        }
                        ExprKind::Block { block, .. }
                        | ExprKind::Loop { body: block, .. }
                        | ExprKind::While { body: block, .. }
                        | ExprKind::WhileLet { body: block, .. }
                        | ExprKind::For { body: block, .. } => {
                            for st in &block.stmts {
                                if let StmtKind::Expr { expr, .. } = &st.kind
                                    && let Some(t) =
                                        find_extend_elem_in_expr(this, vname, extend_tid, expr)
                                {
                                    return Some(t);
                                }
                            }
                            block
                                .tail
                                .as_deref()
                                .and_then(|t| find_extend_elem_in_expr(this, vname, extend_tid, t))
                        }
                        _ => None,
                    }
                }
                let mut found_elem: Option<(TypeId, Option<TypeId>)> = None;
                for st in rem_stmts {
                    if let StmtKind::Expr { expr, .. } = &st.kind
                        && let Some(et) = find_extend_elem_in_expr(self, name, extend_tid, expr)
                    {
                        found_elem = Some(et);
                        break;
                    }
                }
                if found_elem.is_none()
                    && let Some(t) = tail
                {
                    found_elem = find_extend_elem_in_expr(self, name, extend_tid, t);
                }
                if let Some((elem_ty, ctx_ty)) = found_elem {
                    fn fill_infer_with_ty(
                        this: &mut BodyChecker<'_>,
                        te: &TypeExpr,
                        elem_ty: TypeId,
                        span: Span,
                    ) -> Option<TypeId> {
                        match &te.kind {
                            TypeExprKind::Infer => Some(elem_ty),
                            TypeExprKind::Path { segs, args } if !args.is_empty() => {
                                let g = this.sema.resolve_generic_type_path(segs, this.mod_id)?;
                                let mut margs = Vec::with_capacity(args.len());
                                for ga in args {
                                    if let GenericArg::Type(t) = ga {
                                        margs.push(MonoArg::Type(fill_infer_with_ty(
                                            this, t, elem_ty, span,
                                        )?));
                                    } else {
                                        return None;
                                    }
                                }
                                this.sema.instantiate_generic_type_mono(g, margs, span).ok()
                            }
                            _ => this.sema.resolve_type(te, this.mod_id, this.self_ty).ok(),
                        }
                    }
                    let inst_gid = if raw_gid != gid
                        && self.sema.generic_types[raw_gid.0 as usize].generics.len()
                            == parent_ty_args.len()
                    {
                        raw_gid
                    } else {
                        gid
                    };
                    let mut margs = Vec::with_capacity(parent_ty_args.len());
                    let mut all_ok = true;
                    for (ai, ga) in parent_ty_args.iter().enumerate() {
                        let slot_fill = if ai == 1
                            && let Some(ct) = ctx_ty
                            && matches!(
                                ga,
                                GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Infer,
                                    ..
                                })
                            ) {
                            ct
                        } else {
                            elem_ty
                        };
                        if let GenericArg::Type(te) = ga
                            && let Some(rt) = fill_infer_with_ty(self, te, slot_fill, init.span)
                        {
                            margs.push(MonoArg::Type(rt));
                        } else {
                            all_ok = false;
                            break;
                        }
                    }
                    if all_ok
                        && let Ok(cty) = self
                            .sema
                            .instantiate_generic_type_mono(inst_gid, margs, init.span)
                    {
                        return Some(cty);
                    }
                }
            }
            // `ArrayVec::<_, 96>::new()` -> infer the `_` element type from `.push(elem)`.
            let infer_positions: Vec<usize> = parent_ty_args
                .iter()
                .enumerate()
                .filter_map(|(i, ga)| {
                    matches!(ga, GenericArg::Type(te) if matches!(te.kind, TypeExprKind::Infer))
                        .then_some(i)
                })
                .collect();
            if infer_positions.len() == 1
                && let Some(elem) = self
                    .scan_stmts_for_method_args(
                        name,
                        &["push", "try_push"],
                        1,
                        rem_stmts,
                        tail,
                        default_nums,
                    )
                    .map(|ts| ts[0])
            {
                let inst_gid = if raw_gid != gid
                    && self.sema.generic_types[raw_gid.0 as usize].generics.len()
                        == parent_ty_args.len()
                {
                    raw_gid
                } else {
                    gid
                };
                let tpl_gens = self.sema.generic_types[inst_gid.0 as usize]
                    .generics
                    .clone();
                let mut margs = Vec::with_capacity(parent_ty_args.len());
                let mut ok = true;
                for (i, ga) in parent_ty_args.iter().enumerate() {
                    if i == infer_positions[0] {
                        margs.push(MonoArg::Type(elem));
                        continue;
                    }
                    match (ga, tpl_gens.get(i)) {
                        (
                            GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs, args },
                                span: te_span,
                            }),
                            Some(GenericParam::Const { ty, .. }),
                        ) if args.is_empty() => {
                            let cty = self
                                .sema
                                .resolve_type(ty, self.mod_id, self.self_ty)
                                .unwrap_or(TY_USIZE);
                            let cv_opt = if segs.len() == 1
                                && let Some((cv, _)) = self.lookup_local_const(&segs[0])
                            {
                                Some(cv)
                            } else {
                                let synth = Expr {
                                    kind: ExprKind::Path {
                                        segs: segs.clone(),
                                        parent_ty_args: Vec::new(),
                                        ty_args: Vec::new(),
                                    },
                                    span: *te_span,
                                };
                                self.sema
                                    .eval_const_expr(&synth, Some(cty), self.mod_id, self.self_ty)
                                    .ok()
                                    .map(|(cv, _)| cv)
                            };
                            if let Some(cv) = cv_opt
                                && let Some(v) = cv.as_i128()
                            {
                                margs.push(MonoArg::Const(v));
                            } else {
                                ok = false;
                                break;
                            }
                        }
                        (GenericArg::Type(te), _) if !type_expr_has_infer(te) => {
                            if let Ok(rt) = self.sema.resolve_type(te, self.mod_id, self.self_ty) {
                                margs.push(MonoArg::Type(rt));
                            } else {
                                ok = false;
                                break;
                            }
                        }
                        (GenericArg::Const(ce), gp_opt) => {
                            let cty = match gp_opt {
                                Some(GenericParam::Const { ty, .. }) => self
                                    .sema
                                    .resolve_type(ty, self.mod_id, self.self_ty)
                                    .unwrap_or(TY_USIZE),
                                _ => TY_USIZE,
                            };
                            if let Ok((cv, _)) =
                                self.sema
                                    .eval_const_expr(ce, Some(cty), self.mod_id, self.self_ty)
                                && let Some(v) = cv.as_i128()
                            {
                                margs.push(MonoArg::Const(v));
                            } else {
                                ok = false;
                                break;
                            }
                        }
                        _ => {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    return self
                        .sema
                        .instantiate_generic_type_mono(inst_gid, margs, init.span)
                        .ok();
                }
            }
            if !parent_ty_args
                .iter()
                .all(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t)))
            {
                return None;
            }
        }
        fn tail_returns_var(e: &Expr, name: &str) -> bool {
            if is_var_path(e, name) {
                return true;
            }
            match &e.kind {
                ExprKind::Block { block, .. } => block
                    .tail
                    .as_deref()
                    .is_some_and(|t| tail_returns_var(t, name)),
                ExprKind::If {
                    then_blk,
                    else_expr,
                    ..
                }
                | ExprKind::IfLet {
                    then_blk,
                    else_expr,
                    ..
                } => {
                    then_blk
                        .tail
                        .as_deref()
                        .is_some_and(|t| tail_returns_var(t, name))
                        || else_expr
                            .as_deref()
                            .is_some_and(|ee| tail_returns_var(ee, name))
                }
                ExprKind::Match { arms, .. } => {
                    arms.iter().any(|a| tail_returns_var(&a.body, name))
                }
                _ => false,
            }
        }
        if let Some(exp_ty) = block_expected
            && tail.is_some_and(|t| tail_returns_var(t, name))
            && self
                .sema
                .mono_type_origin
                .get(&exp_ty)
                .is_some_and(|(og, _)| *og == gid)
        {
            return Some(exp_ty);
        }
        let raw_name = self.sema.generic_types[raw_gid.0 as usize].name.clone();
        let raw_arity = self.sema.generic_types[raw_gid.0 as usize].generics.len();
        if matches!(ctor, "new" | "with_capacity")
            && raw_name == "FuturesUnordered"
            && raw_arity == 1
            && let Some(elem) = self
                .scan_stmts_for_method_args(name, &["push"], 1, rem_stmts, tail, default_nums)
                .map(|ts| ts[0])
        {
            return self
                .sema
                .instantiate_generic_type_mono(raw_gid, vec![MonoArg::Type(elem)], init.span)
                .ok();
        }
        let type_name = self.sema.generic_types[gid.0 as usize].name.clone();
        let type_arity = self.sema.generic_types[gid.0 as usize].generics.len();
        if matches!(
            type_name.as_str(),
            "IndexVec" | "PrimaryMap" | "TryPrimaryMap" | "SecondaryMap"
        ) && type_arity == 2
            && matches!(
                ctor,
                "new"
                    | "with_capacity"
                    | "with_default"
                    | "default"
                    | "from_elem"
                    | "from_elem_n"
                    | "from_fn_n"
                    | "from_raw"
            )
        {
            let mut idx_ty: Option<TypeId> = match parent_ty_args.first() {
                Some(GenericArg::Type(te)) if !type_expr_has_infer(te) => {
                    self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                }
                _ => self.hint_partial_idx_ty,
            };
            if ctor == "from_elem"
                && call_args.len() == 2
                && let Some(u_ty) = self.quick_infer_expr_ty_ex(&call_args[1], default_nums)
            {
                let deref_tid = self.sema.core_trait_id("ops", "Deref");
                let mut cur = u_ty;
                for _ in 0..6 {
                    if let Some((ugid, uargs)) = self.sema.mono_type_origin.get(&cur)
                        && matches!(
                            self.sema.generic_types[ugid.0 as usize].name.as_str(),
                            "IndexVec" | "IndexSlice"
                        )
                        && let Some(MonoArg::Type(it)) = uargs.first()
                    {
                        idx_ty = Some(*it);
                        break;
                    }
                    let next = self
                        .sema
                        .types
                        .deref_inner(cur)
                        .or_else(|| self.sema.box_inner_ty(cur))
                        .or_else(|| {
                            deref_tid.and_then(|dtid| {
                                self.sema.resolve_assoc_type(cur, Some(dtid), "Target")
                            })
                        });
                    let Some(nt) = next else { break };
                    if nt == cur {
                        break;
                    }
                    cur = nt;
                }
            }
            if idx_ty.is_none()
                && ctor == "from_fn_n"
                && call_args.len() == 2
                && let ExprKind::Closure { params, .. } = &call_args[0].kind
                && params.len() == 1
                && let Some(pty) = &params[0].ty
                && !type_expr_has_infer(pty)
            {
                idx_ty = self.sema.resolve_type(pty, self.mod_id, self.self_ty).ok();
            }
            if idx_ty.is_none() {
                idx_ty = self.scan_stmts_for_index_key_ty(name, rem_stmts, tail, default_nums);
            }
            let elem_ty: Option<TypeId> = if matches!(ctor, "from_elem" | "from_elem_n")
                && call_args.len() == 2
            {
                let direct = if !super::expr_needs_inference_hint(&call_args[0]) {
                    self.quick_infer_expr_ty_ex(&call_args[0], default_nums)
                } else {
                    None
                };
                direct.or_else(|| {
                    self.scan_stmts_for_indexed_elem_ty(
                        name,
                        &call_args[0],
                        rem_stmts,
                        tail,
                        default_nums,
                    )
                })
            } else if ctor == "with_default" && call_args.len() == 1 {
                let direct = if !super::expr_needs_inference_hint(&call_args[0])
                    && !is_untyped_int_expr(&call_args[0])
                    && !is_untyped_float_expr(&call_args[0])
                {
                    self.quick_infer_expr_ty_ex(&call_args[0], default_nums)
                } else {
                    None
                };
                direct
                    .or_else(|| {
                        self.scan_stmts_for_indexed_elem_ty(
                            name,
                            &call_args[0],
                            rem_stmts,
                            tail,
                            default_nums,
                        )
                    })
                    .or_else(|| self.quick_infer_expr_ty_ex(&call_args[0], default_nums))
            } else if ctor == "from_fn_n" && call_args.len() == 2 {
                if let ExprKind::Path { segs: fsegs, .. } = &call_args[0].kind
                    && fsegs.last().map(String::as_str) == Some("identity")
                {
                    idx_ty
                } else if let ExprKind::Closure { params, body, .. } = &call_args[0].kind
                    && params.len() == 1
                    && let Some(it) = idx_ty
                {
                    let mark = self.hint_env.len();
                    self.push_pat_hint_bindings(&params[0].pat, it, name);
                    let r = self.quick_infer_expr_ty_ex(body, default_nums).or_else(|| {
                        // Nested `IndexVec::from_fn_n(|bb| IndexVec::from_elem_n(v, n), ...)`:
                        // infer inner index & elem types from `name[i0][i1]` usage.
                        let ExprKind::Call {
                            callee: ic,
                            args: ia,
                        } = &body.kind
                        else {
                            return None;
                        };
                        let ExprKind::Path {
                            segs: isegs,
                            parent_ty_args: ipta,
                            ty_args: ita,
                        } = &ic.kind
                        else {
                            return None;
                        };
                        if isegs.len() < 2
                            || !ipta.is_empty()
                            || !ita.is_empty()
                            || ia.len() != 2
                            || !matches!(
                                isegs.last().map(String::as_str),
                                Some("from_elem" | "from_elem_n")
                            )
                        {
                            return None;
                        }
                        let igid = self
                            .sema
                            .resolve_generic_type_path(&isegs[..isegs.len() - 1], self.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))?;
                        if self.sema.generic_types[igid.0 as usize].name != "IndexVec" {
                            return None;
                        }
                        let inner_elem_direct = (!super::expr_needs_inference_hint(&ia[0])
                            && !is_untyped_int_expr(&ia[0])
                            && !is_untyped_float_expr(&ia[0]))
                        .then(|| self.quick_infer_expr_ty_ex(&ia[0], default_nums))
                        .flatten();
                        let mut inner_idx: Option<TypeId> = None;
                        let mut inner_val: Option<TypeId> = inner_elem_direct;
                        fn scan_dbl_expr(
                            this: &mut BodyChecker<'_>,
                            name: &str,
                            e: &Expr,
                            default_nums: bool,
                            inner_idx: &mut Option<TypeId>,
                            inner_val: &mut Option<TypeId>,
                        ) {
                            match &e.kind {
                                ExprKind::Index { base, index } => {
                                    if let ExprKind::Index { base: b0, .. } = &base.kind
                                        && is_var_path(b0, name)
                                        && inner_idx.is_none()
                                    {
                                        *inner_idx =
                                            this.quick_infer_expr_ty_ex(index, default_nums);
                                    }
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        base,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        index,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                }
                                ExprKind::Assign { lhs, rhs }
                                | ExprKind::CompoundAssign { lhs, rhs, .. } => {
                                    if let ExprKind::Index { base, index } = &lhs.kind
                                        && let ExprKind::Index { base: b0, .. } = &base.kind
                                        && is_var_path(b0, name)
                                    {
                                        if inner_idx.is_none() {
                                            *inner_idx =
                                                this.quick_infer_expr_ty_ex(index, default_nums);
                                        }
                                        if inner_val.is_none()
                                            && !super::expr_needs_inference_hint(rhs)
                                        {
                                            *inner_val =
                                                this.quick_infer_expr_ty_ex(rhs, default_nums);
                                        }
                                    }
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        lhs,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        rhs,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                }
                                ExprKind::Binary { lhs, rhs, .. } => {
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        lhs,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        rhs,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                }
                                ExprKind::Unary { expr: x, .. }
                                | ExprKind::Try(x)
                                | ExprKind::Cast { expr: x, .. }
                                | ExprKind::Field { base: x, .. }
                                | ExprKind::Return { value: Some(x) }
                                | ExprKind::Break { value: Some(x), .. } => {
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        x,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                }
                                ExprKind::Call { callee, args } => {
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        callee,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    for a in args {
                                        scan_dbl_expr(
                                            this,
                                            name,
                                            a,
                                            default_nums,
                                            inner_idx,
                                            inner_val,
                                        );
                                    }
                                }
                                ExprKind::MethodCall { receiver, args, .. } => {
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        receiver,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    for a in args {
                                        scan_dbl_expr(
                                            this,
                                            name,
                                            a,
                                            default_nums,
                                            inner_idx,
                                            inner_val,
                                        );
                                    }
                                }
                                ExprKind::Block { block, .. }
                                | ExprKind::Loop { body: block, .. } => {
                                    scan_dbl_stmts(
                                        this,
                                        name,
                                        &block.stmts,
                                        block.tail.as_deref(),
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                }
                                ExprKind::If {
                                    cond,
                                    then_blk,
                                    else_expr,
                                } => {
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        cond,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    scan_dbl_stmts(
                                        this,
                                        name,
                                        &then_blk.stmts,
                                        then_blk.tail.as_deref(),
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    if let Some(ee) = else_expr {
                                        scan_dbl_expr(
                                            this,
                                            name,
                                            ee,
                                            default_nums,
                                            inner_idx,
                                            inner_val,
                                        );
                                    }
                                }
                                ExprKind::IfLet {
                                    pat,
                                    scrutinee,
                                    then_blk,
                                    else_expr,
                                } => {
                                    let m = this.hint_env.len();
                                    if let Some(st) =
                                        this.quick_infer_expr_ty_ex(scrutinee, default_nums)
                                    {
                                        this.push_pat_hint_bindings(pat, st, name);
                                    }
                                    scan_dbl_stmts(
                                        this,
                                        name,
                                        &then_blk.stmts,
                                        then_blk.tail.as_deref(),
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    this.hint_env.truncate(m);
                                    if let Some(ee) = else_expr {
                                        scan_dbl_expr(
                                            this,
                                            name,
                                            ee,
                                            default_nums,
                                            inner_idx,
                                            inner_val,
                                        );
                                    }
                                }
                                ExprKind::While { cond, body, .. } => {
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        cond,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    scan_dbl_stmts(
                                        this,
                                        name,
                                        &body.stmts,
                                        body.tail.as_deref(),
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                }
                                ExprKind::WhileLet {
                                    pat,
                                    scrutinee,
                                    body,
                                    ..
                                } => {
                                    let m = this.hint_env.len();
                                    if let Some(st) =
                                        this.quick_infer_expr_ty_ex(scrutinee, default_nums)
                                    {
                                        this.push_pat_hint_bindings(pat, st, name);
                                    }
                                    scan_dbl_stmts(
                                        this,
                                        name,
                                        &body.stmts,
                                        body.tail.as_deref(),
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    this.hint_env.truncate(m);
                                }
                                ExprKind::For {
                                    pat, iter, body, ..
                                } => {
                                    let m = this.hint_env.len();
                                    if let Some(et) =
                                        this.infer_for_iter_elem_ty(iter, default_nums)
                                    {
                                        this.push_pat_hint_bindings(pat, et, name);
                                    }
                                    scan_dbl_stmts(
                                        this,
                                        name,
                                        &body.stmts,
                                        body.tail.as_deref(),
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    this.hint_env.truncate(m);
                                }
                                ExprKind::Match { scrutinee, arms } => {
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        scrutinee,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                    let sty = this.quick_infer_expr_ty_ex(scrutinee, default_nums);
                                    for a in arms {
                                        let m = this.hint_env.len();
                                        let pat_ty = match &a.pat.kind {
                                            PatKind::TupleStruct { path, .. }
                                            | PatKind::Struct { path, .. } => this
                                                .sema
                                                .resolve_enum_variant_path(
                                                    path,
                                                    this.mod_id,
                                                    this.self_ty,
                                                )
                                                .map(|(ety, _)| ety)
                                                .or_else(|| {
                                                    this.sema.resolve_type_path(
                                                        path,
                                                        this.mod_id,
                                                        this.self_ty,
                                                    )
                                                }),
                                            _ => None,
                                        };
                                        let eff_st = match (sty, pat_ty) {
                                            (Some(st), Some(pt))
                                                if this
                                                    .sema
                                                    .types
                                                    .deref_inner(st)
                                                    .unwrap_or(st)
                                                    != pt =>
                                            {
                                                Some(pt)
                                            }
                                            (Some(st), _) => Some(st),
                                            (None, Some(pt)) => Some(pt),
                                            (None, None) => None,
                                        };
                                        if let Some(st) = eff_st {
                                            this.push_pat_hint_bindings(&a.pat, st, name);
                                        }
                                        scan_dbl_expr(
                                            this,
                                            name,
                                            &a.body,
                                            default_nums,
                                            inner_idx,
                                            inner_val,
                                        );
                                        this.hint_env.truncate(m);
                                    }
                                }
                                ExprKind::Closure { body, .. } => {
                                    scan_dbl_expr(
                                        this,
                                        name,
                                        body,
                                        default_nums,
                                        inner_idx,
                                        inner_val,
                                    );
                                }
                                ExprKind::Tuple(es) | ExprKind::Array(es) => {
                                    for x in es {
                                        scan_dbl_expr(
                                            this,
                                            name,
                                            x,
                                            default_nums,
                                            inner_idx,
                                            inner_val,
                                        );
                                    }
                                }
                                _ => {}
                            }
                        }
                        fn scan_dbl_stmts(
                            this: &mut BodyChecker<'_>,
                            name: &str,
                            stmts: &[Stmt],
                            tail: Option<&Expr>,
                            default_nums: bool,
                            inner_idx: &mut Option<TypeId>,
                            inner_val: &mut Option<TypeId>,
                        ) {
                            let m = this.hint_env.len();
                            for st in stmts {
                                match &st.kind {
                                    StmtKind::Expr { expr, .. } => {
                                        scan_dbl_expr(
                                            this,
                                            name,
                                            expr,
                                            default_nums,
                                            inner_idx,
                                            inner_val,
                                        );
                                    }
                                    StmtKind::Let {
                                        pat,
                                        ty,
                                        init,
                                        else_blk,
                                    } => {
                                        if let Some(ie) = init {
                                            scan_dbl_expr(
                                                this,
                                                name,
                                                ie,
                                                default_nums,
                                                inner_idx,
                                                inner_val,
                                            );
                                        }
                                        if let Some(eb) = else_blk {
                                            scan_dbl_stmts(
                                                this,
                                                name,
                                                &eb.stmts,
                                                eb.tail.as_deref(),
                                                default_nums,
                                                inner_idx,
                                                inner_val,
                                            );
                                        }
                                        let bty = ty
                                            .as_ref()
                                            .filter(|te| !type_expr_has_infer(te))
                                            .and_then(|te| {
                                                this.sema
                                                    .resolve_type(te, this.mod_id, this.self_ty)
                                                    .ok()
                                            })
                                            .or_else(|| {
                                                init.as_ref().and_then(|ie| {
                                                    this.quick_infer_expr_ty_ex(ie, default_nums)
                                                })
                                            });
                                        if let Some(bt) = bty {
                                            this.push_pat_hint_bindings(pat, bt, name);
                                        }
                                    }
                                    StmtKind::Item(_) => {}
                                }
                                if inner_idx.is_some() && inner_val.is_some() {
                                    break;
                                }
                            }
                            if (inner_idx.is_none() || inner_val.is_none())
                                && let Some(t) = tail
                            {
                                scan_dbl_expr(this, name, t, default_nums, inner_idx, inner_val);
                            }
                            this.hint_env.truncate(m);
                        }
                        scan_dbl_stmts(
                            self,
                            name,
                            rem_stmts,
                            tail,
                            default_nums,
                            &mut inner_idx,
                            &mut inner_val,
                        );
                        if inner_val.is_none() && default_nums {
                            if is_untyped_int_expr(&ia[0]) {
                                inner_val = Some(TY_I32);
                            } else if is_untyped_float_expr(&ia[0]) {
                                inner_val = Some(TY_F64);
                            }
                        }
                        let (i_idx, i_val) = (inner_idx?, inner_val?);
                        self.sema
                            .instantiate_generic_type_mono(
                                igid,
                                vec![MonoArg::Type(i_idx), MonoArg::Type(i_val)],
                                body.span,
                            )
                            .ok()
                    });
                    self.hint_env.truncate(mark);
                    r
                } else {
                    None
                }
            } else if ctor == "from_raw" && call_args.len() == 1 {
                self.quick_infer_expr_ty_ex(&call_args[0], default_nums)
                    .and_then(|vt| self.sema.vec_elem_ty(vt))
            } else {
                self.scan_stmts_for_method_args(name, &["push"], 1, rem_stmts, tail, default_nums)
                    .map(|ts| ts[0])
                    .or_else(|| {
                        // `IndexVec<I, Option<T>>::insert(&mut self, index: I, value: T)`:
                        // infer `Option<val_ty>` even when `index` depends on `name.next_index()`.
                        fn find_insert_val(
                            this: &mut BodyChecker<'_>,
                            name: &str,
                            stmts: &[Stmt],
                            tail: Option<&Expr>,
                            default_nums: bool,
                            idx_out: &mut Option<TypeId>,
                        ) -> Option<TypeId> {
                            fn in_e(
                                this: &mut BodyChecker<'_>,
                                name: &str,
                                e: &Expr,
                                default_nums: bool,
                                idx_out: &mut Option<TypeId>,
                            ) -> Option<TypeId> {
                                match &e.kind {
                                    ExprKind::MethodCall {
                                        receiver,
                                        method,
                                        args,
                                        ..
                                    } if method == "insert"
                                        && args.len() == 2
                                        && is_var_path(receiver, name) =>
                                    {
                                        if idx_out.is_none() {
                                            *idx_out =
                                                this.quick_infer_expr_ty_ex(&args[0], default_nums);
                                        }
                                        this.quick_infer_expr_ty_ex(&args[1], default_nums)
                                    }
                                    ExprKind::Block { block, .. }
                                    | ExprKind::Loop { body: block, .. }
                                    | ExprKind::While { body: block, .. }
                                    | ExprKind::WhileLet { body: block, .. }
                                    | ExprKind::For { body: block, .. } => find_insert_val(
                                        this,
                                        name,
                                        &block.stmts,
                                        block.tail.as_deref(),
                                        default_nums,
                                        idx_out,
                                    ),
                                    ExprKind::If {
                                        then_blk,
                                        else_expr,
                                        ..
                                    }
                                    | ExprKind::IfLet {
                                        then_blk,
                                        else_expr,
                                        ..
                                    } => find_insert_val(
                                        this,
                                        name,
                                        &then_blk.stmts,
                                        then_blk.tail.as_deref(),
                                        default_nums,
                                        idx_out,
                                    )
                                    .or_else(|| {
                                        else_expr.as_deref().and_then(|ee| {
                                            in_e(this, name, ee, default_nums, idx_out)
                                        })
                                    }),
                                    ExprKind::Match { arms, .. } => arms.iter().find_map(|a| {
                                        in_e(this, name, &a.body, default_nums, idx_out)
                                    }),
                                    _ => None,
                                }
                            }
                            for st in stmts {
                                let e_opt = match &st.kind {
                                    StmtKind::Expr { expr, .. } => Some(expr),
                                    StmtKind::Let { init: Some(ie), .. } => Some(ie),
                                    _ => None,
                                };
                                if let Some(e) = e_opt
                                    && let Some(vt) = in_e(this, name, e, default_nums, idx_out)
                                {
                                    return Some(vt);
                                }
                            }
                            tail.and_then(|t| in_e(this, name, t, default_nums, idx_out))
                        }
                        let val_ty = find_insert_val(
                            self,
                            name,
                            rem_stmts,
                            tail,
                            default_nums,
                            &mut idx_ty,
                        )?;
                        let ogid = self.sema.core_option_gid()?;
                        self.sema
                            .instantiate_generic_type_mono(
                                ogid,
                                vec![MonoArg::Type(val_ty)],
                                init.span,
                            )
                            .ok()
                    })
            };
            if let (Some(it), Some(et)) = (idx_ty, elem_ty)
                && !self.sema.types.is_unsized(it)
                && !self.sema.types.is_unsized(et)
            {
                return self
                    .sema
                    .instantiate_generic_type_mono(
                        gid,
                        vec![MonoArg::Type(it), MonoArg::Type(et)],
                        init.span,
                    )
                    .ok();
            }
        }
        if matches!(
            ctor,
            "new"
                | "with_capacity"
                | "with_hasher"
                | "with_capacity_and_hasher"
                | "default"
                | "new_empty"
                | "empty"
        ) {
            match type_name.as_str() {
                "CFMutableArray" if type_arity == 1 && ctor == "empty" => {
                    if let Some(ins_args) = self.scan_stmts_for_method_args(
                        name,
                        &["insert"],
                        2,
                        rem_stmts,
                        tail,
                        default_nums,
                    ) {
                        let elem = self
                            .sema
                            .types
                            .deref_inner(ins_args[1])
                            .unwrap_or(ins_args[1]);
                        if let Ok(arr_ty) = self.sema.instantiate_generic_type_mono(
                            gid,
                            vec![MonoArg::Type(elem)],
                            init.span,
                        ) {
                            if let Some(ret_gid) = self
                                .sema
                                .find_generic_impl_for_type_template(gid, "empty")
                                .and_then(|(_, imp, fdecl, _)| {
                                    let TypeExprKind::Path { segs: rsegs, .. } =
                                        &fdecl.ret.as_ref()?.kind
                                    else {
                                        return None;
                                    };
                                    self.sema.resolve_generic_type_path(rsegs, imp.mod_id)
                                })
                                && let Ok(wrapped) = self.sema.instantiate_generic_type_mono(
                                    ret_gid,
                                    vec![MonoArg::Type(arr_ty)],
                                    init.span,
                                )
                            {
                                return Some(wrapped);
                            }
                            return Some(arr_ty);
                        }
                    }
                }
                "Vec" | "TryVec" | "BinaryHeap" | "FuturesUnordered" if type_arity == 1 => {
                    if let Some(elem) = self
                        .scan_stmts_for_method_args(
                            name,
                            &["push"],
                            1,
                            rem_stmts,
                            tail,
                            default_nums,
                        )
                        .map(|ts| ts[0])
                        .filter(|&e| !self.sema.types.is_unsized(e))
                        .or_else(|| {
                            self.infer_generic_enum_from_push_args(
                                name,
                                &["push"],
                                rem_stmts,
                                default_nums,
                                init.span,
                            )
                        })
                        .or_else(|| {
                            let et = self.scan_stmts_for_extend_elem_ty(
                                name,
                                rem_stmts,
                                tail,
                                default_nums,
                            )?;
                            Some(self.disambiguate_extend_ref_elem(
                                name,
                                et,
                                rem_stmts,
                                tail,
                                block_expected,
                            ))
                        })
                        .or_else(|| self.scan_stmts_for_iter_find_elem_ty(name, rem_stmts, tail))
                        .or_else(|| self.scan_stmts_for_iter_param_item_ty(name, rem_stmts, tail))
                        .or_else(|| {
                            fn is_var_or_borrowed_slice(e: &Expr, var: &str) -> bool {
                                if is_var_path(e, var) {
                                    return true;
                                }
                                match &e.kind {
                                    ExprKind::Unary {
                                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::Deref,
                                        expr,
                                    } => is_var_or_borrowed_slice(expr, var),
                                    ExprKind::MethodCall {
                                        receiver,
                                        method,
                                        args,
                                        ..
                                    } if args.is_empty()
                                        && matches!(
                                            method.as_str(),
                                            "borrow"
                                                | "borrow_mut"
                                                | "lock"
                                                | "read"
                                                | "write"
                                                | "unwrap"
                                                | "expect"
                                                | "as_slice"
                                                | "as_mut_slice"
                                                | "as_ref"
                                                | "deref"
                                        ) =>
                                    {
                                        is_var_or_borrowed_slice(receiver, var)
                                    }
                                    _ => false,
                                }
                            }
                            fn slice_elem_from_other(
                                this: &mut BodyChecker<'_>,
                                other: &Expr,
                                default_nums: bool,
                            ) -> Option<TypeId> {
                                if let Some(t) = this.quick_infer_expr_ty_ex(other, default_nums) {
                                    let inner = this.sema.types.deref_inner(t).unwrap_or(t);
                                    match this.sema.types.get(inner) {
                                        TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => {
                                            return Some(*e);
                                        }
                                        _ => {
                                            if let Some(e) = this.sema.vec_elem_ty(inner) {
                                                return Some(e);
                                            }
                                        }
                                    }
                                }
                                let unwrapped = match &other.kind {
                                    ExprKind::Unary {
                                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                        expr,
                                    } => expr.as_ref(),
                                    _ => other,
                                };
                                if let ExprKind::Array(es) = &unwrapped.kind
                                    && let Some(first) = es.first()
                                {
                                    return this.quick_infer_expr_ty_ex(first, default_nums);
                                }
                                None
                            }
                            for st in rem_stmts {
                                if let StmtKind::Expr { expr, .. } = &st.kind
                                    && let ExprKind::AssertEq { lhs, rhs, .. }
                                    | ExprKind::Binary {
                                        op: BinOpKind::Eq | BinOpKind::Ne,
                                        lhs,
                                        rhs,
                                    } = &expr.kind
                                {
                                    if is_var_or_borrowed_slice(lhs, name)
                                        && let Some(et) =
                                            slice_elem_from_other(self, rhs, default_nums)
                                        && !self.sema.types.is_unsized(et)
                                    {
                                        return Some(et);
                                    }
                                    if is_var_or_borrowed_slice(rhs, name)
                                        && let Some(et) =
                                            slice_elem_from_other(self, lhs, default_nums)
                                        && !self.sema.types.is_unsized(et)
                                    {
                                        return Some(et);
                                    }
                                }
                            }
                            None
                        })
                        .or_else(|| {
                            // `let mut f = |ty: ValType, vec: &mut TryVec<_>| { vec.push(ty)?; ... }; ... f(p, &mut var)`
                            let mut local_closures: Vec<(&str, &[ClosureParam], &Expr)> =
                                Vec::new();
                            for st in rem_stmts {
                                if let StmtKind::Let {
                                    pat:
                                        Pat {
                                            kind:
                                                PatKind::Ident {
                                                    name: cname,
                                                    subpat: None,
                                                    ..
                                                },
                                            ..
                                        },
                                    init:
                                        Some(Expr {
                                            kind: ExprKind::Closure { params, body, .. },
                                            ..
                                        }),
                                    ..
                                } = &st.kind
                                {
                                    local_closures.push((
                                        cname.as_str(),
                                        params.as_slice(),
                                        body.as_ref(),
                                    ));
                                }
                            }
                            if local_closures.is_empty() {
                                return None;
                            }
                            fn find_closure_call_slot(
                                e: &Expr,
                                cname: &str,
                                var: &str,
                            ) -> Option<usize> {
                                match &e.kind {
                                    ExprKind::Call { callee, args } => {
                                        if is_var_path(callee, cname) {
                                            for (idx, a) in args.iter().enumerate() {
                                                let inner = match &a.kind {
                                                    ExprKind::Unary {
                                                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                                        expr,
                                                    } => expr.as_ref(),
                                                    _ => a,
                                                };
                                                if is_var_path(inner, var) {
                                                    return Some(idx);
                                                }
                                            }
                                        }
                                        find_closure_call_slot(callee, cname, var).or_else(|| {
                                            args.iter()
                                                .find_map(|a| find_closure_call_slot(a, cname, var))
                                        })
                                    }
                                    ExprKind::MethodCall { receiver, args, .. } => {
                                        find_closure_call_slot(receiver, cname, var).or_else(|| {
                                            args.iter()
                                                .find_map(|a| find_closure_call_slot(a, cname, var))
                                        })
                                    }
                                    ExprKind::Closure { body, .. }
                                    | ExprKind::Try(body)
                                    | ExprKind::Unary { expr: body, .. }
                                    | ExprKind::Field { base: body, .. } => {
                                        find_closure_call_slot(body, cname, var)
                                    }
                                    ExprKind::Block { block, .. } => block
                                        .stmts
                                        .iter()
                                        .find_map(|s| match &s.kind {
                                            StmtKind::Let { init: Some(ie), .. }
                                            | StmtKind::Expr { expr: ie, .. } => {
                                                find_closure_call_slot(ie, cname, var)
                                            }
                                            _ => None,
                                        })
                                        .or_else(|| {
                                            block
                                                .tail
                                                .as_deref()
                                                .and_then(|t| find_closure_call_slot(t, cname, var))
                                        }),
                                    _ => None,
                                }
                            }
                            for (cname, cparams, cbody) in local_closures {
                                let slot_opt = rem_stmts
                                    .iter()
                                    .find_map(|s| match &s.kind {
                                        StmtKind::Let { init: Some(ie), .. }
                                        | StmtKind::Expr { expr: ie, .. } => {
                                            find_closure_call_slot(ie, cname, name)
                                        }
                                        _ => None,
                                    })
                                    .or_else(|| {
                                        tail.and_then(|t| find_closure_call_slot(t, cname, name))
                                    });
                                let Some(slot) = slot_opt else {
                                    continue;
                                };
                                let Some(cp) = cparams.get(slot) else {
                                    continue;
                                };
                                let PatKind::Ident {
                                    name: param_var,
                                    subpat: None,
                                    ..
                                } = &cp.pat.kind
                                else {
                                    continue;
                                };
                                let mark = self.hint_env.len();
                                for other_cp in cparams {
                                    if let Some(te) = &other_cp.ty
                                        && !super::type_expr_has_infer(te)
                                        && let Ok(rt) =
                                            self.sema.resolve_type(te, self.mod_id, self.self_ty)
                                    {
                                        self.push_pat_hint_bindings(&other_cp.pat, rt, param_var);
                                    }
                                }
                                let found = self
                                    .scan_stmts_for_method_args(
                                        param_var,
                                        &["push"],
                                        1,
                                        &[],
                                        Some(cbody),
                                        default_nums,
                                    )
                                    .map(|ts| ts[0])
                                    .filter(|&e| !self.sema.types.is_unsized(e));
                                self.hint_env.truncate(mark);
                                if found.is_some() {
                                    return found;
                                }
                            }
                            None
                        })
                        .or_else(|| {
                            // Nested `Vec<Vec<T>>`: `v.push(Vec::new()); v[i].push(elem);`.
                            let vgid = self.sema.core_vec_gid()?;
                            fn scan_idx_push(
                                this: &mut BodyChecker<'_>,
                                name: &str,
                                e: &Expr,
                                default_nums: bool,
                            ) -> Option<TypeId> {
                                match &e.kind {
                                    ExprKind::MethodCall {
                                        receiver,
                                        method,
                                        args,
                                        ..
                                    } => {
                                        if method == "push"
                                            && args.len() == 1
                                            && let ExprKind::Index { base, .. } = &receiver.kind
                                            && is_var_path(base, name)
                                            && let Some(t) =
                                                this.quick_infer_expr_ty_ex(&args[0], default_nums)
                                            && !this.sema.types.is_unsized(t)
                                        {
                                            return Some(t);
                                        }
                                        scan_idx_push(this, name, receiver, default_nums).or_else(
                                            || {
                                                args.iter().find_map(|a| {
                                                    scan_idx_push(this, name, a, default_nums)
                                                })
                                            },
                                        )
                                    }
                                    ExprKind::Block { block, .. }
                                    | ExprKind::Loop { body: block, .. }
                                    | ExprKind::While { body: block, .. }
                                    | ExprKind::WhileLet { body: block, .. }
                                    | ExprKind::For { body: block, .. } => scan_idx_push_stmts(
                                        this,
                                        name,
                                        &block.stmts,
                                        block.tail.as_deref(),
                                        default_nums,
                                    ),
                                    ExprKind::If {
                                        then_blk,
                                        else_expr,
                                        ..
                                    }
                                    | ExprKind::IfLet {
                                        then_blk,
                                        else_expr,
                                        ..
                                    } => scan_idx_push_stmts(
                                        this,
                                        name,
                                        &then_blk.stmts,
                                        then_blk.tail.as_deref(),
                                        default_nums,
                                    )
                                    .or_else(|| {
                                        else_expr.as_deref().and_then(|ee| {
                                            scan_idx_push(this, name, ee, default_nums)
                                        })
                                    }),
                                    ExprKind::Match { arms, .. } => arms.iter().find_map(|a| {
                                        scan_idx_push(this, name, &a.body, default_nums)
                                    }),
                                    _ => None,
                                }
                            }
                            fn scan_idx_push_stmts(
                                this: &mut BodyChecker<'_>,
                                name: &str,
                                stmts: &[Stmt],
                                tail: Option<&Expr>,
                                default_nums: bool,
                            ) -> Option<TypeId> {
                                let mark = this.hint_env.len();
                                let mut found = None;
                                for st in stmts {
                                    match &st.kind {
                                        StmtKind::Let { pat, ty, init, .. } => {
                                            if let Some(ie) = init {
                                                if let Some(t) =
                                                    scan_idx_push(this, name, ie, default_nums)
                                                {
                                                    found = Some(t);
                                                    break;
                                                }
                                                let bty = ty
                                                    .as_ref()
                                                    .filter(|te| !type_expr_has_infer(te))
                                                    .and_then(|te| {
                                                        this.sema
                                                            .resolve_type(
                                                                te,
                                                                this.mod_id,
                                                                this.self_ty,
                                                            )
                                                            .ok()
                                                    })
                                                    .or_else(|| {
                                                        this.quick_infer_expr_ty_ex(
                                                            ie,
                                                            default_nums,
                                                        )
                                                    });
                                                if let Some(bt) = bty {
                                                    this.push_pat_hint_bindings(pat, bt, name);
                                                }
                                            }
                                            if pat_binds_name(pat, name) {
                                                break;
                                            }
                                        }
                                        StmtKind::Expr { expr, .. } => {
                                            if let Some(t) =
                                                scan_idx_push(this, name, expr, default_nums)
                                            {
                                                found = Some(t);
                                                break;
                                            }
                                        }
                                        StmtKind::Item(_) => {}
                                    }
                                }
                                if found.is_none()
                                    && let Some(t) = tail
                                {
                                    found = scan_idx_push(this, name, t, default_nums);
                                }
                                this.hint_env.truncate(mark);
                                found
                            }
                            let inner_elem =
                                scan_idx_push_stmts(self, name, rem_stmts, tail, default_nums)?;
                            self.sema
                                .instantiate_generic_type_mono(
                                    vgid,
                                    vec![MonoArg::Type(inner_elem)],
                                    init.span,
                                )
                                .ok()
                        })
                        .filter(|&e| !self.sema.types.is_unsized(e))
                    {
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                gid,
                                vec![MonoArg::Type(elem)],
                                init.span,
                            )
                            .ok();
                    }
                }
                "OnceCell" | "OnceLock" if type_arity == 1 => {
                    fn scan_once_init(
                        this: &mut BodyChecker<'_>,
                        name: &str,
                        e: &Expr,
                        default_nums: bool,
                    ) -> Option<TypeId> {
                        match &e.kind {
                            ExprKind::MethodCall {
                                receiver,
                                method,
                                args,
                                ..
                            } => {
                                if matches!(method.as_str(), "get_or_init" | "get_mut_or_init")
                                    && args.len() == 1
                                    && is_var_path(receiver, name)
                                    && let ExprKind::Closure { body, .. } = &args[0].kind
                                    && let Some(t) = this.quick_infer_expr_ty_ex(body, default_nums)
                                    && !this.sema.types.is_unsized(t)
                                {
                                    return Some(t);
                                }
                                if method == "set"
                                    && args.len() == 1
                                    && is_var_path(receiver, name)
                                    && let Some(t) =
                                        this.quick_infer_expr_ty_ex(&args[0], default_nums)
                                    && !this.sema.types.is_unsized(t)
                                {
                                    return Some(t);
                                }
                                scan_once_init(this, name, receiver, default_nums).or_else(|| {
                                    args.iter()
                                        .find_map(|a| scan_once_init(this, name, a, default_nums))
                                })
                            }
                            ExprKind::Closure { body, .. }
                            | ExprKind::Unary { expr: body, .. }
                            | ExprKind::Try(body) => scan_once_init(this, name, body, default_nums),
                            ExprKind::Binary { lhs, rhs, .. } | ExprKind::Assign { lhs, rhs } => {
                                scan_once_init(this, name, lhs, default_nums)
                                    .or_else(|| scan_once_init(this, name, rhs, default_nums))
                            }
                            ExprKind::Block { block, .. }
                            | ExprKind::Loop { body: block, .. }
                            | ExprKind::While { body: block, .. }
                            | ExprKind::WhileLet { body: block, .. }
                            | ExprKind::For { body: block, .. } => scan_once_init_stmts(
                                this,
                                name,
                                &block.stmts,
                                block.tail.as_deref(),
                                default_nums,
                            ),
                            ExprKind::If {
                                cond,
                                then_blk,
                                else_expr,
                                ..
                            } => scan_once_init(this, name, cond, default_nums)
                                .or_else(|| {
                                    scan_once_init_stmts(
                                        this,
                                        name,
                                        &then_blk.stmts,
                                        then_blk.tail.as_deref(),
                                        default_nums,
                                    )
                                })
                                .or_else(|| {
                                    else_expr
                                        .as_deref()
                                        .and_then(|ee| scan_once_init(this, name, ee, default_nums))
                                }),
                            ExprKind::IfLet {
                                scrutinee,
                                then_blk,
                                else_expr,
                                ..
                            } => scan_once_init(this, name, scrutinee, default_nums)
                                .or_else(|| {
                                    scan_once_init_stmts(
                                        this,
                                        name,
                                        &then_blk.stmts,
                                        then_blk.tail.as_deref(),
                                        default_nums,
                                    )
                                })
                                .or_else(|| {
                                    else_expr
                                        .as_deref()
                                        .and_then(|ee| scan_once_init(this, name, ee, default_nums))
                                }),
                            ExprKind::Match { scrutinee, arms } => {
                                scan_once_init(this, name, scrutinee, default_nums).or_else(|| {
                                    arms.iter().find_map(|a| {
                                        scan_once_init(this, name, &a.body, default_nums)
                                    })
                                })
                            }
                            ExprKind::Call { callee, args } => {
                                scan_once_init(this, name, callee, default_nums).or_else(|| {
                                    args.iter()
                                        .find_map(|a| scan_once_init(this, name, a, default_nums))
                                })
                            }
                            _ => None,
                        }
                    }
                    fn scan_once_init_stmts(
                        this: &mut BodyChecker<'_>,
                        name: &str,
                        stmts: &[Stmt],
                        tail: Option<&Expr>,
                        default_nums: bool,
                    ) -> Option<TypeId> {
                        for st in stmts {
                            match &st.kind {
                                StmtKind::Let { pat, init, .. } => {
                                    if let Some(ie) = init
                                        && let Some(t) =
                                            scan_once_init(this, name, ie, default_nums)
                                    {
                                        return Some(t);
                                    }
                                    if pat_binds_name(pat, name) {
                                        return None;
                                    }
                                }
                                StmtKind::Expr { expr, .. } => {
                                    if let Some(t) = scan_once_init(this, name, expr, default_nums)
                                    {
                                        return Some(t);
                                    }
                                }
                                StmtKind::Item(_) => {}
                            }
                        }
                        tail.and_then(|t| scan_once_init(this, name, t, default_nums))
                    }
                    if let Some(elem) =
                        scan_once_init_stmts(self, name, rem_stmts, tail, default_nums)
                    {
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                gid,
                                vec![MonoArg::Type(elem)],
                                init.span,
                            )
                            .ok();
                    }
                }
                "VecDeque" | "LinkedList" => {
                    let elem = self
                        .scan_stmts_for_method_args(
                            name,
                            &["push_back", "push_front"],
                            1,
                            rem_stmts,
                            tail,
                            default_nums,
                        )
                        .map(|ts| ts[0])
                        .filter(|&e| !self.sema.types.is_unsized(e))
                        .or_else(|| {
                            self.scan_stmts_for_single_method_arg(
                                name,
                                "resize",
                                2,
                                1,
                                rem_stmts,
                                tail,
                                default_nums,
                            )
                        })
                        .or_else(|| {
                            self.infer_generic_enum_from_push_args(
                                name,
                                &["push_back", "push_front"],
                                rem_stmts,
                                default_nums,
                                init.span,
                            )
                        })
                        .or_else(|| {
                            let et = self.scan_stmts_for_extend_elem_ty(
                                name,
                                rem_stmts,
                                tail,
                                default_nums,
                            )?;
                            Some(self.disambiguate_extend_ref_elem(
                                name,
                                et,
                                rem_stmts,
                                tail,
                                block_expected,
                            ))
                        })
                        .or_else(|| self.scan_stmts_for_iter_find_elem_ty(name, rem_stmts, tail))
                        .or_else(|| self.scan_stmts_for_iter_param_item_ty(name, rem_stmts, tail))
                        .or_else(|| {
                            fn is_var_or_borrowed_slice(e: &Expr, var: &str) -> bool {
                                if is_var_path(e, var) {
                                    return true;
                                }
                                match &e.kind {
                                    ExprKind::Unary {
                                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::Deref,
                                        expr,
                                    } => is_var_or_borrowed_slice(expr, var),
                                    ExprKind::MethodCall {
                                        receiver,
                                        method,
                                        args,
                                        ..
                                    } if args.is_empty()
                                        && matches!(
                                            method.as_str(),
                                            "borrow"
                                                | "borrow_mut"
                                                | "lock"
                                                | "read"
                                                | "write"
                                                | "unwrap"
                                                | "expect"
                                                | "as_slice"
                                                | "as_mut_slice"
                                                | "as_ref"
                                                | "deref"
                                        ) =>
                                    {
                                        is_var_or_borrowed_slice(receiver, var)
                                    }
                                    _ => false,
                                }
                            }
                            fn slice_elem_from_other(
                                this: &mut BodyChecker<'_>,
                                other: &Expr,
                                default_nums: bool,
                            ) -> Option<TypeId> {
                                if let Some(t) = this.quick_infer_expr_ty_ex(other, default_nums) {
                                    let inner = this.sema.types.deref_inner(t).unwrap_or(t);
                                    match this.sema.types.get(inner) {
                                        TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => {
                                            return Some(*e);
                                        }
                                        _ => {
                                            if let Some(e) = this.sema.vec_elem_ty(inner) {
                                                return Some(e);
                                            }
                                        }
                                    }
                                }
                                let unwrapped = match &other.kind {
                                    ExprKind::Unary {
                                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                        expr,
                                    } => expr.as_ref(),
                                    _ => other,
                                };
                                if let ExprKind::Array(es) = &unwrapped.kind
                                    && let Some(first) = es.first()
                                {
                                    return this.quick_infer_expr_ty_ex(first, default_nums);
                                }
                                None
                            }
                            for st in rem_stmts {
                                if let StmtKind::Expr { expr, .. } = &st.kind
                                    && let ExprKind::AssertEq { lhs, rhs, .. }
                                    | ExprKind::Binary {
                                        op: BinOpKind::Eq | BinOpKind::Ne,
                                        lhs,
                                        rhs,
                                    } = &expr.kind
                                {
                                    if is_var_or_borrowed_slice(lhs, name)
                                        && let Some(et) =
                                            slice_elem_from_other(self, rhs, default_nums)
                                        && !self.sema.types.is_unsized(et)
                                    {
                                        return Some(et);
                                    }
                                    if is_var_or_borrowed_slice(rhs, name)
                                        && let Some(et) =
                                            slice_elem_from_other(self, lhs, default_nums)
                                        && !self.sema.types.is_unsized(et)
                                    {
                                        return Some(et);
                                    }
                                }
                            }
                            None
                        })
                        .or_else(|| {
                            // `let mut f = |ty: ValType, vec: &mut TryVec<_>| { vec.push(ty)?; ... }; ... f(p, &mut var)`
                            let mut local_closures: Vec<(&str, &[ClosureParam], &Expr)> =
                                Vec::new();
                            for st in rem_stmts {
                                if let StmtKind::Let {
                                    pat:
                                        Pat {
                                            kind:
                                                PatKind::Ident {
                                                    name: cname,
                                                    subpat: None,
                                                    ..
                                                },
                                            ..
                                        },
                                    init:
                                        Some(Expr {
                                            kind: ExprKind::Closure { params, body, .. },
                                            ..
                                        }),
                                    ..
                                } = &st.kind
                                {
                                    local_closures.push((
                                        cname.as_str(),
                                        params.as_slice(),
                                        body.as_ref(),
                                    ));
                                }
                            }
                            if local_closures.is_empty() {
                                return None;
                            }
                            fn find_closure_call_slot(
                                e: &Expr,
                                cname: &str,
                                var: &str,
                            ) -> Option<usize> {
                                match &e.kind {
                                    ExprKind::Call { callee, args } => {
                                        if is_var_path(callee, cname) {
                                            for (idx, a) in args.iter().enumerate() {
                                                let inner = match &a.kind {
                                                    ExprKind::Unary {
                                                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                                        expr,
                                                    } => expr.as_ref(),
                                                    _ => a,
                                                };
                                                if is_var_path(inner, var) {
                                                    return Some(idx);
                                                }
                                            }
                                        }
                                        find_closure_call_slot(callee, cname, var).or_else(|| {
                                            args.iter()
                                                .find_map(|a| find_closure_call_slot(a, cname, var))
                                        })
                                    }
                                    ExprKind::MethodCall { receiver, args, .. } => {
                                        find_closure_call_slot(receiver, cname, var).or_else(|| {
                                            args.iter()
                                                .find_map(|a| find_closure_call_slot(a, cname, var))
                                        })
                                    }
                                    ExprKind::Closure { body, .. }
                                    | ExprKind::Try(body)
                                    | ExprKind::Unary { expr: body, .. }
                                    | ExprKind::Field { base: body, .. } => {
                                        find_closure_call_slot(body, cname, var)
                                    }
                                    ExprKind::Block { block, .. } => block
                                        .stmts
                                        .iter()
                                        .find_map(|s| match &s.kind {
                                            StmtKind::Let { init: Some(ie), .. }
                                            | StmtKind::Expr { expr: ie, .. } => {
                                                find_closure_call_slot(ie, cname, var)
                                            }
                                            _ => None,
                                        })
                                        .or_else(|| {
                                            block
                                                .tail
                                                .as_deref()
                                                .and_then(|t| find_closure_call_slot(t, cname, var))
                                        }),
                                    _ => None,
                                }
                            }
                            for (cname, cparams, cbody) in local_closures {
                                let slot_opt = rem_stmts
                                    .iter()
                                    .find_map(|s| match &s.kind {
                                        StmtKind::Let { init: Some(ie), .. }
                                        | StmtKind::Expr { expr: ie, .. } => {
                                            find_closure_call_slot(ie, cname, name)
                                        }
                                        _ => None,
                                    })
                                    .or_else(|| {
                                        tail.and_then(|t| find_closure_call_slot(t, cname, name))
                                    });
                                let Some(slot) = slot_opt else {
                                    continue;
                                };
                                let Some(cp) = cparams.get(slot) else {
                                    continue;
                                };
                                let PatKind::Ident {
                                    name: param_var,
                                    subpat: None,
                                    ..
                                } = &cp.pat.kind
                                else {
                                    continue;
                                };
                                let mark = self.hint_env.len();
                                for other_cp in cparams {
                                    if let Some(te) = &other_cp.ty
                                        && !super::type_expr_has_infer(te)
                                        && let Ok(rt) =
                                            self.sema.resolve_type(te, self.mod_id, self.self_ty)
                                    {
                                        self.push_pat_hint_bindings(&other_cp.pat, rt, param_var);
                                    }
                                }
                                let found = self
                                    .scan_stmts_for_method_args(
                                        param_var,
                                        &["push"],
                                        1,
                                        &[],
                                        Some(cbody),
                                        default_nums,
                                    )
                                    .map(|ts| ts[0])
                                    .filter(|&e| !self.sema.types.is_unsized(e));
                                self.hint_env.truncate(mark);
                                if found.is_some() {
                                    return found;
                                }
                            }
                            None
                        })
                        .filter(|&e| !self.sema.types.is_unsized(e))?;
                    return self
                        .sema
                        .instantiate_generic_type_mono(gid, vec![MonoArg::Type(elem)], init.span)
                        .ok();
                }
                "HashSet" | "IndexSet" | "UnordSet" | "MixedBitSet" | "DenseBitSet"
                | "ChunkedBitSet" => {
                    let elem = self
                        .scan_stmts_for_method_args(
                            name,
                            &[
                                "insert",
                                "insert_full",
                                "insert_sorted",
                                "insert_unique_unchecked",
                                "replace",
                                "replace_full",
                            ],
                            1,
                            rem_stmts,
                            tail,
                            default_nums,
                        )
                        .map(|ts| ts[0])
                        .or_else(|| {
                            let ms = ["shift_insert", "insert_before"];
                            if !stmts_have_var_and_method(rem_stmts, tail, name, &ms) {
                                return None;
                            }
                            self.scan_stmts_for_method_args_inner(
                                name,
                                &ms,
                                2,
                                Some(1),
                                rem_stmts,
                                tail,
                                default_nums,
                            )
                            .map(|ts| ts[0])
                        })
                        .or_else(|| {
                            self.scan_stmts_for_extend_elem_ty(name, rem_stmts, tail, default_nums)
                                .map(|et| {
                                    let inner = match self.sema.types.get(et) {
                                        TypeKind::Ref {
                                            mutable: false,
                                            inner,
                                        } if !self.sema.types.is_unsized(*inner) => Some(*inner),
                                        _ => None,
                                    };
                                    if let Some(i) = inner
                                        && !self.sema.type_is_non_copy_for_capture(i)
                                    {
                                        i
                                    } else {
                                        et
                                    }
                                })
                        })?;
                    if raw_gid != gid
                        && raw_arity == 1
                        && let Ok(t) = self.sema.instantiate_generic_type_mono(
                            raw_gid,
                            vec![MonoArg::Type(elem)],
                            init.span,
                        )
                    {
                        return Some(t);
                    }
                    let mut margs = vec![MonoArg::Type(elem)];
                    let g_params = self.sema.generic_types[gid.0 as usize].generics.clone();
                    let g_mod = self.sema.generic_types[gid.0 as usize].mod_id;
                    for (idx, gp) in g_params.iter().enumerate().skip(1) {
                        let def_ty = match gp {
                            GenericParam::Type {
                                default: Some(d), ..
                            } => self.sema.resolve_type(d, g_mod, None).ok(),
                            _ => None,
                        }
                        .or_else(|| {
                            if idx == 1 {
                                self.sema.resolve_type_path(
                                    &[
                                        String::new(),
                                        String::from("core"),
                                        String::from("hash"),
                                        String::from("RandomState"),
                                    ],
                                    self.mod_id,
                                    None,
                                )
                            } else {
                                None
                            }
                        })?;
                        margs.push(MonoArg::Type(def_ty));
                    }
                    return self
                        .sema
                        .instantiate_generic_type_mono(gid, margs, init.span)
                        .ok();
                }
                "BTreeSet" => {
                    let elem = self
                        .scan_stmts_for_method_args(
                            name,
                            &["insert"],
                            1,
                            rem_stmts,
                            tail,
                            default_nums,
                        )
                        .map(|ts| ts[0])
                        .or_else(|| {
                            self.scan_stmts_for_extend_elem_ty(name, rem_stmts, tail, default_nums)
                                .map(|et| {
                                    let inner = match self.sema.types.get(et) {
                                        TypeKind::Ref {
                                            mutable: false,
                                            inner,
                                        } if !self.sema.types.is_unsized(*inner) => Some(*inner),
                                        _ => None,
                                    };
                                    if let Some(i) = inner
                                        && !self.sema.type_is_non_copy_for_capture(i)
                                    {
                                        i
                                    } else {
                                        et
                                    }
                                })
                        })
                        .or_else(|| {
                            self.scan_stmts_for_method_args(
                                name,
                                &["contains", "remove", "take"],
                                1,
                                rem_stmts,
                                tail,
                                default_nums,
                            )
                            .and_then(|ts| {
                                let inner = self.sema.types.deref_inner(ts[0])?;
                                (!self.sema.types.is_unsized(inner)).then_some(inner)
                            })
                        })
                        .or_else(|| {
                            // `set.append(&mut arr.into())` / `set.append(&mut other_set)`
                            fn scan_append_e(
                                this: &mut BodyChecker<'_>,
                                var: &str,
                                e: &Expr,
                                default_nums: bool,
                            ) -> Option<TypeId> {
                                match &e.kind {
                                    ExprKind::MethodCall {
                                        receiver,
                                        method,
                                        args,
                                        ..
                                    } if method == "append"
                                        && args.len() == 1
                                        && is_var_path(receiver, var) =>
                                    {
                                        let mut arg = &args[0];
                                        if let ExprKind::Unary {
                                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                            expr: inner,
                                        } = &arg.kind
                                        {
                                            arg = inner;
                                        }
                                        if let ExprKind::MethodCall {
                                            receiver: src,
                                            method: m,
                                            args: margs,
                                            ..
                                        } = &arg.kind
                                            && m == "into"
                                            && margs.is_empty()
                                        {
                                            let st =
                                                this.quick_infer_expr_ty_ex(src, default_nums)?;
                                            let inner =
                                                this.sema.types.deref_inner(st).unwrap_or(st);
                                            return match this.sema.types.get(inner) {
                                                TypeKind::Array { elem, .. }
                                                | TypeKind::Slice(elem) => Some(*elem),
                                                _ => this.sema.vec_elem_ty(inner),
                                            };
                                        }
                                        let st = this.quick_infer_expr_ty_ex(arg, default_nums)?;
                                        let inner = this.sema.types.deref_inner(st).unwrap_or(st);
                                        this.sema.mono_type_origin.get(&inner).and_then(
                                            |(_, ma)| match ma.first() {
                                                Some(MonoArg::Type(t)) => Some(*t),
                                                _ => None,
                                            },
                                        )
                                    }
                                    ExprKind::Block { block, .. }
                                    | ExprKind::Loop { body: block, .. }
                                    | ExprKind::While { body: block, .. }
                                    | ExprKind::WhileLet { body: block, .. }
                                    | ExprKind::For { body: block, .. } => scan_append_s(
                                        this,
                                        var,
                                        &block.stmts,
                                        block.tail.as_deref(),
                                        default_nums,
                                    ),
                                    ExprKind::If {
                                        then_blk,
                                        else_expr,
                                        ..
                                    }
                                    | ExprKind::IfLet {
                                        then_blk,
                                        else_expr,
                                        ..
                                    } => scan_append_s(
                                        this,
                                        var,
                                        &then_blk.stmts,
                                        then_blk.tail.as_deref(),
                                        default_nums,
                                    )
                                    .or_else(|| {
                                        else_expr.as_deref().and_then(|ee| {
                                            scan_append_e(this, var, ee, default_nums)
                                        })
                                    }),
                                    ExprKind::Match { arms, .. } => arms.iter().find_map(|a| {
                                        scan_append_e(this, var, &a.body, default_nums)
                                    }),
                                    _ => None,
                                }
                            }
                            fn scan_append_s(
                                this: &mut BodyChecker<'_>,
                                var: &str,
                                stmts: &[Stmt],
                                tail: Option<&Expr>,
                                default_nums: bool,
                            ) -> Option<TypeId> {
                                for st in stmts {
                                    match &st.kind {
                                        StmtKind::Expr { expr, .. } => {
                                            if let Some(t) =
                                                scan_append_e(this, var, expr, default_nums)
                                            {
                                                return Some(t);
                                            }
                                        }
                                        StmtKind::Let { pat, init, .. } => {
                                            if let Some(ie) = init
                                                && let Some(t) =
                                                    scan_append_e(this, var, ie, default_nums)
                                            {
                                                return Some(t);
                                            }
                                            if super::ast_util::pat_binds_name(pat, var) {
                                                return None;
                                            }
                                        }
                                        StmtKind::Item(_) => {}
                                    }
                                }
                                tail.and_then(|t| scan_append_e(this, var, t, default_nums))
                            }
                            scan_append_s(self, name, rem_stmts, tail, default_nums)
                        })?;
                    return self
                        .sema
                        .instantiate_generic_type_mono(gid, vec![MonoArg::Type(elem)], init.span)
                        .ok();
                }
                "HashMap" | "BTreeMap" | "IndexMap" | "UnordMap" => {
                    let kv = self
                        .scan_stmts_for_method_args(
                            name,
                            &[
                                "insert",
                                "insert_full",
                                "insert_sorted",
                                "insert_unique_unchecked",
                            ],
                            2,
                            rem_stmts,
                            tail,
                            default_nums,
                        )
                        .map(|ts| (ts[0], ts[1]))
                        .or_else(|| {
                            self.scan_stmts_for_method_args(
                                name,
                                &["shift_insert", "insert_before"],
                                3,
                                rem_stmts,
                                tail,
                                default_nums,
                            )
                            .map(|ts| (ts[1], ts[2]))
                        })
                        .or_else(|| {
                            let k = self
                                .scan_stmts_for_single_method_arg(
                                    name,
                                    "insert",
                                    2,
                                    0,
                                    rem_stmts,
                                    tail,
                                    default_nums,
                                )
                                .or_else(|| {
                                    self.infer_generic_enum_from_push_args(
                                        name,
                                        &["entry", "insert"],
                                        rem_stmts,
                                        default_nums,
                                        init.span,
                                    )
                                })?;
                            let v = self.scan_stmts_for_single_method_arg(
                                name,
                                "insert",
                                2,
                                1,
                                rem_stmts,
                                tail,
                                default_nums,
                            )?;
                            Some((k, v))
                        })
                        .or_else(|| {
                            let et = self.scan_stmts_for_extend_elem_ty(
                                name,
                                rem_stmts,
                                tail,
                                default_nums,
                            )?;
                            let pair = match self.sema.types.get(et) {
                                TypeKind::Tuple(tt) if tt.elems.len() == 2 => {
                                    Some((tt.elems[0], tt.elems[1]))
                                }
                                _ => None,
                            };
                            if let Some((e0, e1)) = pair {
                                let mut peel = |t: TypeId| {
                                    let inner = match self.sema.types.get(t) {
                                        TypeKind::Ref {
                                            mutable: false,
                                            inner,
                                        } if !self.sema.types.is_unsized(*inner) => Some(*inner),
                                        _ => None,
                                    };
                                    if let Some(i) = inner
                                        && !self.sema.type_is_non_copy_for_capture(i)
                                    {
                                        i
                                    } else {
                                        t
                                    }
                                };
                                Some((peel(e0), peel(e1)))
                            } else {
                                None
                            }
                        })
                        .or_else(|| {
                            // `map.entry(k).or_default().push(v)` -> `(K, Vec<V>)`,
                            // nested `map.entry(k1).or_default().entry(k2).or_default().push(v)` ->
                            // `(K1, Map<K2, Vec<V>>)`, and
                            // `map.entry(k).or_insert_with(Coll::default).insert(v)` -> `(K, Coll<V>)`.
                            fn instantiate_map_with_defaults(
                                this: &mut BodyChecker<'_>,
                                map_gid: GenericTypeId,
                                kt: TypeId,
                                vt: TypeId,
                                span: Span,
                            ) -> Option<TypeId> {
                                let mut margs = vec![MonoArg::Type(kt), MonoArg::Type(vt)];
                                let g_params =
                                    this.sema.generic_types[map_gid.0 as usize].generics.clone();
                                let g_mod = this.sema.generic_types[map_gid.0 as usize].mod_id;
                                for gp in g_params.iter().skip(2) {
                                    if let GenericParam::Type {
                                        default: Some(d), ..
                                    } = gp
                                        && let Ok(dt) = this.sema.resolve_type(d, g_mod, None)
                                    {
                                        margs.push(MonoArg::Type(dt));
                                    }
                                }
                                this.sema
                                    .instantiate_generic_type_mono(map_gid, margs, span)
                                    .ok()
                            }
                            fn scan_entry_push(
                                this: &mut BodyChecker<'_>,
                                map_gid: GenericTypeId,
                                name: &str,
                                e: &Expr,
                                default_nums: bool,
                            ) -> Option<(TypeId, TypeId)> {
                                match &e.kind {
                                    ExprKind::MethodCall {
                                        receiver,
                                        method,
                                        args,
                                        ..
                                    } => {
                                        // Peel 1+ nested `.entry(k_i).or_default()` chains ending
                                        // at `name`, followed by `.push(v)` or `.insert(k, v)`.
                                        if (method == "push" && args.len() == 1)
                                            || (method == "insert" && args.len() == 2)
                                        {
                                            let mut keys_rev: Vec<TypeId> = Vec::new();
                                            let mut cur = receiver.as_ref();
                                            let mut ok_chain = false;
                                            while let ExprKind::MethodCall {
                                                receiver: od_recv,
                                                method: od_m,
                                                args: od_args,
                                                ..
                                            } = &cur.kind
                                                && ((od_m == "or_default" && od_args.is_empty())
                                                    || (od_m == "or_insert"
                                                        && od_args.len() == 1
                                                        && this
                                                            .extract_unannotated_ctor_gid(
                                                                &od_args[0],
                                                            )
                                                            .is_some()))
                                                && let ExprKind::MethodCall {
                                                    receiver: ent_recv,
                                                    method: ent_m,
                                                    args: ent_args,
                                                    ..
                                                } = &od_recv.kind
                                                && ent_m == "entry"
                                                && ent_args.len() == 1
                                            {
                                                let Some(kt) = this
                                                    .quick_infer_expr_ty_ex(
                                                        &ent_args[0],
                                                        default_nums,
                                                    )
                                                    .filter(|&t| !this.sema.types.is_unsized(t))
                                                else {
                                                    break;
                                                };
                                                keys_rev.push(kt);
                                                if is_var_path(ent_recv, name) {
                                                    ok_chain = true;
                                                    break;
                                                }
                                                cur = ent_recv;
                                            }
                                            if ok_chain && !keys_rev.is_empty() {
                                                let leaf_val = if method == "push" {
                                                    this.quick_infer_expr_ty_ex(
                                                        &args[0],
                                                        default_nums,
                                                    )
                                                    .filter(|&vt| !this.sema.types.is_unsized(vt))
                                                    .and_then(|vt| {
                                                        let vgid = this.sema.core_vec_gid()?;
                                                        this.sema
                                                            .instantiate_generic_type_mono(
                                                                vgid,
                                                                vec![MonoArg::Type(vt)],
                                                                e.span,
                                                            )
                                                            .ok()
                                                    })
                                                } else {
                                                    let lk = this
                                                        .quick_infer_expr_ty_ex(
                                                            &args[0],
                                                            default_nums,
                                                        )
                                                        .filter(|&t| {
                                                            !this.sema.types.is_unsized(t)
                                                        });
                                                    let lv = this
                                                        .quick_infer_expr_ty_ex(
                                                            &args[1],
                                                            default_nums,
                                                        )
                                                        .filter(|&t| {
                                                            !this.sema.types.is_unsized(t)
                                                        });
                                                    match (lk, lv) {
                                                        (Some(kt), Some(vt)) => {
                                                            instantiate_map_with_defaults(
                                                                this, map_gid, kt, vt, e.span,
                                                            )
                                                        }
                                                        _ => None,
                                                    }
                                                };
                                                if let Some(mut cur_v) = leaf_val {
                                                    let mut all_ok = true;
                                                    for &inner_k in &keys_rev[..keys_rev.len() - 1]
                                                    {
                                                        if let Some(mty) =
                                                            instantiate_map_with_defaults(
                                                                this, map_gid, inner_k, cur_v,
                                                                e.span,
                                                            )
                                                        {
                                                            cur_v = mty;
                                                        } else {
                                                            all_ok = false;
                                                            break;
                                                        }
                                                    }
                                                    if all_ok {
                                                        return Some((
                                                            *keys_rev.last().unwrap(),
                                                            cur_v,
                                                        ));
                                                    }
                                                }
                                            }
                                        }
                                        if matches!(method.as_str(), "push" | "insert")
                                            && args.len() == 1
                                            && let ExprKind::MethodCall {
                                                receiver: od_recv,
                                                method: od_m,
                                                args: od_args,
                                                ..
                                            } = &receiver.kind
                                            && let ExprKind::MethodCall {
                                                receiver: ent_recv,
                                                method: ent_m,
                                                args: ent_args,
                                                ..
                                            } = &od_recv.kind
                                            && ent_m == "entry"
                                            && ent_args.len() == 1
                                            && is_var_path(ent_recv, name)
                                            && let Some(kt) = this
                                                .quick_infer_expr_ty_ex(&ent_args[0], default_nums)
                                            && let Some(vt) =
                                                this.quick_infer_expr_ty_ex(&args[0], default_nums)
                                            && !this.sema.types.is_unsized(kt)
                                            && !this.sema.types.is_unsized(vt)
                                        {
                                            if method == "push"
                                                && od_m == "or_default"
                                                && od_args.is_empty()
                                                && let Some(vgid) = this.sema.core_vec_gid()
                                                && let Ok(vec_t) =
                                                    this.sema.instantiate_generic_type_mono(
                                                        vgid,
                                                        vec![MonoArg::Type(vt)],
                                                        e.span,
                                                    )
                                            {
                                                return Some((kt, vec_t));
                                            }
                                            if od_m == "or_insert_with"
                                                && od_args.len() == 1
                                                && let Some(coll_segs) = match &od_args[0].kind {
                                                    ExprKind::Path {
                                                        segs,
                                                        parent_ty_args,
                                                        ty_args,
                                                    } if segs.len() >= 2
                                                        && parent_ty_args.is_empty()
                                                        && ty_args.is_empty()
                                                        && matches!(
                                                            segs.last().map(String::as_str),
                                                            Some("default" | "new")
                                                        ) =>
                                                    {
                                                        Some(&segs[..segs.len() - 1])
                                                    }
                                                    ExprKind::Closure { params, body, .. }
                                                        if params.is_empty() =>
                                                    {
                                                        if let ExprKind::Call {
                                                            callee,
                                                            args: cargs,
                                                        } = &body.kind
                                                            && cargs.is_empty()
                                                            && let ExprKind::Path {
                                                                segs,
                                                                parent_ty_args,
                                                                ty_args,
                                                            } = &callee.kind
                                                            && segs.len() >= 2
                                                            && parent_ty_args.is_empty()
                                                            && ty_args.is_empty()
                                                            && matches!(
                                                                segs.last().map(String::as_str),
                                                                Some("default" | "new")
                                                            )
                                                        {
                                                            Some(&segs[..segs.len() - 1])
                                                        } else {
                                                            None
                                                        }
                                                    }
                                                    _ => None,
                                                }
                                                && let Some(cgid) =
                                                    this.sema.resolve_generic_type_path(
                                                        coll_segs,
                                                        this.mod_id,
                                                    )
                                                && let Some(coll_t) = this
                                                    .instantiate_collect_container(cgid, vt, e.span)
                                            {
                                                return Some((kt, coll_t));
                                            }
                                        }
                                        scan_entry_push(this, map_gid, name, receiver, default_nums)
                                            .or_else(|| {
                                                args.iter().find_map(|a| {
                                                    scan_entry_push(
                                                        this,
                                                        map_gid,
                                                        name,
                                                        a,
                                                        default_nums,
                                                    )
                                                })
                                            })
                                    }
                                    ExprKind::Closure { params, body, .. } => {
                                        let mark = this.hint_env.len();
                                        for cp in params {
                                            if let Some(te) = &cp.ty
                                                && !type_expr_has_infer(te)
                                                && let Ok(pt) = this.sema.resolve_type(
                                                    te,
                                                    this.mod_id,
                                                    this.self_ty,
                                                )
                                            {
                                                this.push_pat_hint_bindings(&cp.pat, pt, name);
                                            }
                                        }
                                        let r = scan_entry_push(
                                            this,
                                            map_gid,
                                            name,
                                            body,
                                            default_nums,
                                        );
                                        this.hint_env.truncate(mark);
                                        r
                                    }
                                    ExprKind::Unary { expr: body, .. } | ExprKind::Try(body) => {
                                        scan_entry_push(this, map_gid, name, body, default_nums)
                                    }
                                    ExprKind::Call { callee, args } => {
                                        scan_entry_push(this, map_gid, name, callee, default_nums)
                                            .or_else(|| {
                                                args.iter().find_map(|a| {
                                                    scan_entry_push(
                                                        this,
                                                        map_gid,
                                                        name,
                                                        a,
                                                        default_nums,
                                                    )
                                                })
                                            })
                                    }
                                    ExprKind::Block { block, .. }
                                    | ExprKind::Loop { body: block, .. }
                                    | ExprKind::While { body: block, .. }
                                    | ExprKind::WhileLet { body: block, .. } => {
                                        scan_entry_push_stmts(
                                            this,
                                            map_gid,
                                            name,
                                            &block.stmts,
                                            block.tail.as_deref(),
                                            default_nums,
                                        )
                                    }
                                    ExprKind::For {
                                        pat, iter, body, ..
                                    } => {
                                        let mark = this.hint_env.len();
                                        if let Some(it) = this.infer_for_iter_elem_ty(iter, false) {
                                            this.push_pat_hint_bindings(pat, it, name);
                                        }
                                        let r = scan_entry_push_stmts(
                                            this,
                                            map_gid,
                                            name,
                                            &body.stmts,
                                            body.tail.as_deref(),
                                            default_nums,
                                        );
                                        this.hint_env.truncate(mark);
                                        r
                                    }
                                    ExprKind::If {
                                        cond,
                                        then_blk,
                                        else_expr,
                                    } => {
                                        let mark = this.hint_env.len();
                                        this.push_cond_let_bindings(cond, name);
                                        let r = scan_entry_push_stmts(
                                            this,
                                            map_gid,
                                            name,
                                            &then_blk.stmts,
                                            then_blk.tail.as_deref(),
                                            default_nums,
                                        );
                                        this.hint_env.truncate(mark);
                                        r.or_else(|| {
                                            else_expr.as_deref().and_then(|ee| {
                                                scan_entry_push(
                                                    this,
                                                    map_gid,
                                                    name,
                                                    ee,
                                                    default_nums,
                                                )
                                            })
                                        })
                                    }
                                    ExprKind::IfLet {
                                        pat,
                                        scrutinee,
                                        then_blk,
                                        else_expr,
                                    } => {
                                        let mark = this.hint_env.len();
                                        if let Some(sty) =
                                            this.quick_infer_expr_ty_ex(scrutinee, default_nums)
                                        {
                                            this.push_pat_hint_bindings(pat, sty, name);
                                        }
                                        let r = scan_entry_push_stmts(
                                            this,
                                            map_gid,
                                            name,
                                            &then_blk.stmts,
                                            then_blk.tail.as_deref(),
                                            default_nums,
                                        );
                                        this.hint_env.truncate(mark);
                                        r.or_else(|| {
                                            else_expr.as_deref().and_then(|ee| {
                                                scan_entry_push(
                                                    this,
                                                    map_gid,
                                                    name,
                                                    ee,
                                                    default_nums,
                                                )
                                            })
                                        })
                                    }
                                    ExprKind::Match { scrutinee, arms } => {
                                        if let ExprKind::MethodCall {
                                            receiver: erecv,
                                            method: em,
                                            args: eargs,
                                            ..
                                        } = &scrutinee.kind
                                            && em == "entry"
                                            && eargs.len() == 1
                                            && is_var_path(erecv, name)
                                            && let Some(kt) = this
                                                .quick_infer_expr_ty_ex(&eargs[0], default_nums)
                                                .filter(|&t| !this.sema.types.is_unsized(t))
                                        {
                                            for a in arms {
                                                if let PatKind::TupleStruct {
                                                    path,
                                                    elems,
                                                    ..
                                                } = &a.pat.kind
                                                    && path.last().map(String::as_str)
                                                        == Some("Vacant")
                                                    && elems.len() == 1
                                                    && let PatKind::Ident {
                                                        name: vname,
                                                        subpat: None,
                                                        ..
                                                    } = &elems[0].kind
                                                {
                                                    let dummy_stmts: &[Stmt] = &[];
                                                    if let Some(vt) = this
                                                        .scan_stmts_for_method_args(
                                                            vname,
                                                            &["insert"],
                                                            1,
                                                            dummy_stmts,
                                                            Some(&a.body),
                                                            default_nums,
                                                        )
                                                        .map(|ts| ts[0])
                                                        .filter(|&t| !this.sema.types.is_unsized(t))
                                                    {
                                                        return Some((kt, vt));
                                                    }
                                                }
                                            }
                                        }
                                        let sty =
                                            this.quick_infer_expr_ty_ex(scrutinee, default_nums);
                                        for a in arms {
                                            let mark = this.hint_env.len();
                                            if let Some(st) = sty {
                                                this.push_pat_hint_bindings(&a.pat, st, name);
                                            }
                                            let r = scan_entry_push(
                                                this,
                                                map_gid,
                                                name,
                                                &a.body,
                                                default_nums,
                                            );
                                            this.hint_env.truncate(mark);
                                            if r.is_some() {
                                                return r;
                                            }
                                        }
                                        None
                                    }
                                    _ => None,
                                }
                            }
                            fn extract_empty_coll_gid(
                                this: &BodyChecker<'_>,
                                e: &Expr,
                            ) -> Option<GenericTypeId> {
                                if let ExprKind::Call { callee, args } = &e.kind
                                    && args.is_empty()
                                    && let ExprKind::Path {
                                        segs,
                                        parent_ty_args,
                                        ty_args,
                                    } = &callee.kind
                                    && segs.len() >= 2
                                    && parent_ty_args.is_empty()
                                    && ty_args.is_empty()
                                    && matches!(
                                        segs.last().map(String::as_str),
                                        Some("default" | "new")
                                    )
                                {
                                    return this.sema.resolve_generic_type_path(
                                        &segs[..segs.len() - 1],
                                        this.mod_id,
                                    );
                                }
                                None
                            }
                            fn extract_tuple_coll_gids(
                                this: &BodyChecker<'_>,
                                e: &Expr,
                            ) -> Option<Vec<GenericTypeId>> {
                                let body = match &e.kind {
                                    ExprKind::Closure { params, body, .. } if params.is_empty() => {
                                        let mut cur = body.as_ref();
                                        while let ExprKind::Block { block, .. } = &cur.kind {
                                            if let Some(t) = block.tail.as_deref() {
                                                cur = t;
                                            } else {
                                                break;
                                            }
                                        }
                                        cur
                                    }
                                    _ => return None,
                                };
                                let ExprKind::Tuple(elems) = &body.kind else {
                                    return None;
                                };
                                if elems.is_empty() {
                                    return None;
                                }
                                let mut gids = Vec::with_capacity(elems.len());
                                for el in elems {
                                    gids.push(extract_empty_coll_gid(this, el)?);
                                }
                                Some(gids)
                            }
                            fn scan_entry_push_stmts(
                                this: &mut BodyChecker<'_>,
                                map_gid: GenericTypeId,
                                name: &str,
                                stmts: &[Stmt],
                                tail: Option<&Expr>,
                                default_nums: bool,
                            ) -> Option<(TypeId, TypeId)> {
                                type PendingEntryTuple = (
                                    String,
                                    TypeId,
                                    Vec<GenericTypeId>,
                                    Vec<Option<TypeId>>,
                                    Span,
                                );
                                let mark = this.hint_env.len();
                                let mut pending_entry: Option<(String, TypeId)> = None;
                                let mut pending_tuple: Option<PendingEntryTuple> = None;
                                let mut pending_single: Option<(String, TypeId, GenericTypeId, Span)> = None;
                                fn extract_single_coll_gid(
                                    this: &BodyChecker<'_>,
                                    arg: &Expr,
                                ) -> Option<GenericTypeId> {
                                    let inner = match &arg.kind {
                                        ExprKind::Closure { params, body, .. }
                                            if params.is_empty() =>
                                        {
                                            match &body.kind {
                                                ExprKind::Call { callee, args } if args.is_empty() => {
                                                    callee.as_ref()
                                                }
                                                _ => return None,
                                            }
                                        }
                                        _ => arg,
                                    };
                                    let ExprKind::Path {
                                        segs,
                                        parent_ty_args,
                                        ty_args,
                                    } = &inner.kind
                                    else {
                                        return None;
                                    };
                                    if !parent_ty_args.is_empty()
                                        || !ty_args.is_empty()
                                        || segs.len() < 2
                                        || !matches!(
                                            segs.last().map(String::as_str),
                                            Some("new" | "default")
                                        )
                                    {
                                        return None;
                                    }
                                    let raw_gid = this.sema.resolve_generic_type_path(
                                        &segs[..segs.len() - 1],
                                        this.mod_id,
                                    )?;
                                    let gid = this.unwrap_generic_type_alias(raw_gid);
                                    let gname = this.sema.generic_types[gid.0 as usize].name.as_str();
                                    matches!(gname, "Vec" | "VecDeque" | "HashSet" | "BTreeSet")
                                        .then_some(gid)
                                }
                                fn find_single_coll_push(
                                    this: &mut BodyChecker<'_>,
                                    vname: &str,
                                    e: &Expr,
                                    default_nums: bool,
                                ) -> Option<TypeId> {
                                    match &e.kind {
                                        ExprKind::MethodCall {
                                            receiver,
                                            method,
                                            args,
                                            ..
                                        } if matches!(
                                            method.as_str(),
                                            "push" | "push_back" | "push_front" | "insert"
                                        ) && args.len() == 1
                                            && is_var_path(receiver, vname) =>
                                        {
                                            this.quick_infer_expr_ty_ex(&args[0], default_nums)
                                                .filter(|&et| !this.sema.types.is_unsized(et))
                                        }
                                        ExprKind::If {
                                            then_blk,
                                            else_expr,
                                            ..
                                        }
                                        | ExprKind::IfLet {
                                            then_blk,
                                            else_expr,
                                            ..
                                        } => then_blk
                                            .stmts
                                            .iter()
                                            .find_map(|s| match &s.kind {
                                                StmtKind::Expr { expr, .. } => {
                                                    find_single_coll_push(
                                                        this,
                                                        vname,
                                                        expr,
                                                        default_nums,
                                                    )
                                                }
                                                _ => None,
                                            })
                                            .or_else(|| {
                                                then_blk.tail.as_deref().and_then(|t| {
                                                    find_single_coll_push(
                                                        this,
                                                        vname,
                                                        t,
                                                        default_nums,
                                                    )
                                                })
                                            })
                                            .or_else(|| {
                                                else_expr.as_deref().and_then(|ee| {
                                                    find_single_coll_push(
                                                        this,
                                                        vname,
                                                        ee,
                                                        default_nums,
                                                    )
                                                })
                                            }),
                                        ExprKind::Block { block, .. } => block
                                            .stmts
                                            .iter()
                                            .find_map(|s| match &s.kind {
                                                StmtKind::Expr { expr, .. } => {
                                                    find_single_coll_push(
                                                        this,
                                                        vname,
                                                        expr,
                                                        default_nums,
                                                    )
                                                }
                                                _ => None,
                                            })
                                            .or_else(|| {
                                                block.tail.as_deref().and_then(|t| {
                                                    find_single_coll_push(
                                                        this,
                                                        vname,
                                                        t,
                                                        default_nums,
                                                    )
                                                })
                                            }),
                                        _ => None,
                                    }
                                }
                                for st in stmts {
                                    match &st.kind {
                                        StmtKind::Let { pat, ty, init, .. } => {
                                            if let Some(ie) = init
                                                && let Some(r) = scan_entry_push(
                                                    this,
                                                    map_gid,
                                                    name,
                                                    ie,
                                                    default_nums,
                                                )
                                            {
                                                this.hint_env.truncate(mark);
                                                return Some(r);
                                            }
                                            if let Some(ie) = init
                                                && let PatKind::Ident {
                                                    name: bname,
                                                    subpat: None,
                                                    ..
                                                } = &pat.kind
                                                && let ExprKind::MethodCall {
                                                    receiver,
                                                    method,
                                                    args,
                                                    ..
                                                } = &ie.kind
                                            {
                                                if method == "entry"
                                                    && args.len() == 1
                                                    && is_var_path(receiver, name)
                                                    && let Some(kt) = this.quick_infer_expr_ty_ex(
                                                        &args[0],
                                                        default_nums,
                                                    )
                                                    && !this.sema.types.is_unsized(kt)
                                                {
                                                    pending_entry = Some((bname.clone(), kt));
                                                } else if method == "or_insert_with"
                                                    && args.len() == 1
                                                    && let Some(gids) =
                                                        extract_tuple_coll_gids(this, &args[0])
                                                {
                                                    let kt_opt = pending_entry
                                                        .as_ref()
                                                        .and_then(|(en, kt)| {
                                                            is_var_path(receiver, en).then_some(*kt)
                                                        })
                                                        .or_else(|| {
                                                            if let ExprKind::MethodCall {
                                                                receiver: er,
                                                                method: em,
                                                                args: ea,
                                                                ..
                                                            } = &receiver.kind
                                                                && em == "entry"
                                                                && ea.len() == 1
                                                                && is_var_path(er, name)
                                                            {
                                                                this.quick_infer_expr_ty_ex(
                                                                    &ea[0],
                                                                    default_nums,
                                                                )
                                                                .filter(|&kt| {
                                                                    !this.sema.types.is_unsized(kt)
                                                                })
                                                            } else {
                                                                None
                                                            }
                                                        });
                                                    if let Some(kt) = kt_opt {
                                                        let slots = vec![None; gids.len()];
                                                        pending_tuple = Some((
                                                            bname.clone(),
                                                            kt,
                                                            gids,
                                                            slots,
                                                            ie.span,
                                                        ));
                                                    }
                                                } else if method == "or_insert_with"
                                                    && args.len() == 1
                                                    && let Some(cgid) =
                                                        extract_single_coll_gid(this, &args[0])
                                                {
                                                    let kt_opt = pending_entry
                                                        .as_ref()
                                                        .and_then(|(en, kt)| {
                                                            is_var_path(receiver, en).then_some(*kt)
                                                        })
                                                        .or_else(|| {
                                                            if let ExprKind::MethodCall {
                                                                receiver: er,
                                                                method: em,
                                                                args: ea,
                                                                ..
                                                            } = &receiver.kind
                                                                && em == "entry"
                                                                && ea.len() == 1
                                                                && is_var_path(er, name)
                                                            {
                                                                this.quick_infer_expr_ty_ex(
                                                                    &ea[0],
                                                                    default_nums,
                                                                )
                                                                .filter(|&kt| {
                                                                    !this.sema.types.is_unsized(kt)
                                                                })
                                                            } else {
                                                                None
                                                            }
                                                        });
                                                    if let Some(kt) = kt_opt {
                                                        pending_single = Some((
                                                            bname.clone(),
                                                            kt,
                                                            cgid,
                                                            ie.span,
                                                        ));
                                                    }
                                                }
                                            }
                                            if let Some(bty) = ty
                                                .as_ref()
                                                .filter(|t| !type_expr_has_infer(t))
                                                .and_then(|t| {
                                                    this.sema
                                                        .resolve_type(t, this.mod_id, this.self_ty)
                                                        .ok()
                                                })
                                                .or_else(|| {
                                                    init.as_ref().and_then(|ie| {
                                                        this.quick_infer_expr_ty_ex(
                                                            ie,
                                                            default_nums,
                                                        )
                                                    })
                                                })
                                            {
                                                this.push_pat_hint_bindings(pat, bty, name);
                                            }
                                        }
                                        StmtKind::Expr { expr, .. } => {
                                            if let Some((ref vname, kt, cgid, espan)) =
                                                pending_single
                                                && let Some(et) = find_single_coll_push(
                                                    this,
                                                    vname,
                                                    expr,
                                                    default_nums,
                                                )
                                                && let Some(ct) = this
                                                    .instantiate_collect_container(cgid, et, espan)
                                            {
                                                this.hint_env.truncate(mark);
                                                return Some((kt, ct));
                                            }
                                            if let Some((
                                                ref vname,
                                                kt,
                                                ref gids,
                                                ref mut slots,
                                                espan,
                                            )) = pending_tuple
                                                && let ExprKind::MethodCall {
                                                    receiver,
                                                    method,
                                                    args,
                                                    ..
                                                } = &expr.kind
                                                && matches!(method.as_str(), "insert" | "push")
                                                && args.len() == 1
                                                && let ExprKind::Field {
                                                    base,
                                                    field: FieldName::Index(fidx),
                                                } = &receiver.kind
                                                && is_var_path(base, vname)
                                                && (*fidx as usize) < slots.len()
                                                && slots[*fidx as usize].is_none()
                                                && let Some(et) = this
                                                    .quick_infer_expr_ty_ex(&args[0], default_nums)
                                                && !this.sema.types.is_unsized(et)
                                            {
                                                slots[*fidx as usize] = Some(et);
                                                if slots.iter().all(Option::is_some) {
                                                    let mut coll_tys =
                                                        Vec::with_capacity(gids.len());
                                                    let mut all_ok = true;
                                                    for (&cgid, et_opt) in
                                                        gids.iter().zip(slots.iter())
                                                    {
                                                        if let Some(ct) = this
                                                            .instantiate_collect_container(
                                                                cgid,
                                                                et_opt.unwrap(),
                                                                espan,
                                                            )
                                                        {
                                                            coll_tys.push(ct);
                                                        } else {
                                                            all_ok = false;
                                                            break;
                                                        }
                                                    }
                                                    if all_ok {
                                                        let tup_ty =
                                                            this.sema.types.intern_tuple(coll_tys);
                                                        this.hint_env.truncate(mark);
                                                        return Some((kt, tup_ty));
                                                    }
                                                }
                                            }
                                            if let Some(r) = scan_entry_push(
                                                this,
                                                map_gid,
                                                name,
                                                expr,
                                                default_nums,
                                            ) {
                                                this.hint_env.truncate(mark);
                                                return Some(r);
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                                let r = tail.and_then(|t| {
                                    if let Some((ref vname, kt, cgid, espan)) = pending_single
                                        && let Some(et) =
                                            find_single_coll_push(this, vname, t, default_nums)
                                        && let Some(ct) =
                                            this.instantiate_collect_container(cgid, et, espan)
                                    {
                                        return Some((kt, ct));
                                    }
                                    scan_entry_push(this, map_gid, name, t, default_nums)
                                });
                                this.hint_env.truncate(mark);
                                r
                            }
                            scan_entry_push_stmts(self, gid, name, rem_stmts, tail, default_nums)
                        })
                        .or_else(|| {
                            // `map.entry(k).or_insert(0)` where value is an untyped int literal
                            // and `map[k]` is later used in a typed int context (e.g. `if c { map[k] - 1 } else { u64_val }`).
                            if default_nums {
                                return None;
                            }
                            fn find_entry_untyped_int_key(
                                this: &mut BodyChecker<'_>,
                                name: &str,
                                e: &Expr,
                            ) -> Option<TypeId> {
                                match &e.kind {
                                    ExprKind::MethodCall {
                                        receiver,
                                        method,
                                        args,
                                        ..
                                    } => {
                                        if method == "or_insert"
                                            && args.len() == 1
                                            && is_untyped_int_expr(&args[0])
                                            && let ExprKind::MethodCall {
                                                receiver: er,
                                                method: em,
                                                args: ea,
                                                ..
                                            } = &receiver.kind
                                            && em == "entry"
                                            && ea.len() == 1
                                            && is_var_path(er, name)
                                            && let Some(kt) =
                                                this.quick_infer_expr_ty_ex(&ea[0], false)
                                            && !this.sema.types.is_unsized(kt)
                                        {
                                            return Some(kt);
                                        }
                                        find_entry_untyped_int_key(this, name, receiver).or_else(
                                            || {
                                                args.iter().find_map(|a| {
                                                    find_entry_untyped_int_key(this, name, a)
                                                })
                                            },
                                        )
                                    }
                                    ExprKind::Unary { expr: sub, .. } | ExprKind::Try(sub) => {
                                        find_entry_untyped_int_key(this, name, sub)
                                    }
                                    ExprKind::CompoundAssign { lhs, rhs, .. }
                                    | ExprKind::Assign { lhs, rhs }
                                    | ExprKind::Binary { lhs, rhs, .. } => {
                                        find_entry_untyped_int_key(this, name, lhs)
                                            .or_else(|| find_entry_untyped_int_key(this, name, rhs))
                                    }
                                    ExprKind::Block { block, .. }
                                    | ExprKind::Loop { body: block, .. }
                                    | ExprKind::While { body: block, .. }
                                    | ExprKind::WhileLet { body: block, .. } => find_key_stmts(
                                        this,
                                        name,
                                        &block.stmts,
                                        block.tail.as_deref(),
                                    ),
                                    ExprKind::For {
                                        pat, iter, body, ..
                                    } => {
                                        let mark = this.hint_env.len();
                                        if let Some(it) = this.infer_for_iter_elem_ty(iter, false) {
                                            this.push_pat_hint_bindings(pat, it, name);
                                        }
                                        let r = find_key_stmts(
                                            this,
                                            name,
                                            &body.stmts,
                                            body.tail.as_deref(),
                                        );
                                        this.hint_env.truncate(mark);
                                        r
                                    }
                                    ExprKind::If {
                                        then_blk,
                                        else_expr,
                                        ..
                                    }
                                    | ExprKind::IfLet {
                                        then_blk,
                                        else_expr,
                                        ..
                                    } => find_key_stmts(
                                        this,
                                        name,
                                        &then_blk.stmts,
                                        then_blk.tail.as_deref(),
                                    )
                                    .or_else(|| {
                                        else_expr.as_deref().and_then(|ee| {
                                            find_entry_untyped_int_key(this, name, ee)
                                        })
                                    }),
                                    _ => None,
                                }
                            }
                            fn find_key_stmts(
                                this: &mut BodyChecker<'_>,
                                name: &str,
                                stmts: &[Stmt],
                                tail: Option<&Expr>,
                            ) -> Option<TypeId> {
                                for st in stmts {
                                    match &st.kind {
                                        StmtKind::Expr { expr, .. } => {
                                            if let Some(k) =
                                                find_entry_untyped_int_key(this, name, expr)
                                            {
                                                return Some(k);
                                            }
                                        }
                                        StmtKind::Let { init: Some(ie), .. } => {
                                            if let Some(k) =
                                                find_entry_untyped_int_key(this, name, ie)
                                            {
                                                return Some(k);
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                                tail.and_then(|t| find_entry_untyped_int_key(this, name, t))
                            }
                            fn expr_indexes_var(e: &Expr, name: &str) -> bool {
                                match &e.kind {
                                    ExprKind::Index { base, .. } => is_var_path(base, name),
                                    ExprKind::Binary { lhs, rhs, .. } => {
                                        expr_indexes_var(lhs, name) || expr_indexes_var(rhs, name)
                                    }
                                    ExprKind::Unary { expr: sub, .. } => {
                                        expr_indexes_var(sub, name)
                                    }
                                    ExprKind::Block { block, .. } => block
                                        .tail
                                        .as_deref()
                                        .is_some_and(|t| expr_indexes_var(t, name)),
                                    _ => false,
                                }
                            }
                            fn find_indexed_int_val(
                                this: &mut BodyChecker<'_>,
                                name: &str,
                                e: &Expr,
                            ) -> Option<TypeId> {
                                match &e.kind {
                                    ExprKind::If {
                                        then_blk,
                                        else_expr: Some(ee),
                                        ..
                                    }
                                    | ExprKind::IfLet {
                                        then_blk,
                                        else_expr: Some(ee),
                                        ..
                                    } => {
                                        if then_blk
                                            .tail
                                            .as_deref()
                                            .is_some_and(|t| expr_indexes_var(t, name))
                                            && !expr_indexes_var(ee, name)
                                            && let Some(vt) = this.quick_infer_expr_ty_ex(ee, false)
                                            && this.sema.types.is_int(vt)
                                        {
                                            return Some(vt);
                                        }
                                        if expr_indexes_var(ee, name)
                                            && let Some(tt) = then_blk.tail.as_deref()
                                            && !expr_indexes_var(tt, name)
                                            && let Some(vt) = this.quick_infer_expr_ty_ex(tt, false)
                                            && this.sema.types.is_int(vt)
                                        {
                                            return Some(vt);
                                        }
                                        find_val_stmts(
                                            this,
                                            name,
                                            &then_blk.stmts,
                                            then_blk.tail.as_deref(),
                                        )
                                        .or_else(|| find_indexed_int_val(this, name, ee))
                                    }
                                    ExprKind::Block { block, .. }
                                    | ExprKind::Loop { body: block, .. }
                                    | ExprKind::While { body: block, .. }
                                    | ExprKind::WhileLet { body: block, .. } => find_val_stmts(
                                        this,
                                        name,
                                        &block.stmts,
                                        block.tail.as_deref(),
                                    ),
                                    ExprKind::For {
                                        pat, iter, body, ..
                                    } => {
                                        let mark = this.hint_env.len();
                                        if let Some(it) = this.infer_for_iter_elem_ty(iter, false) {
                                            this.push_pat_hint_bindings(pat, it, name);
                                        }
                                        let r = find_val_stmts(
                                            this,
                                            name,
                                            &body.stmts,
                                            body.tail.as_deref(),
                                        );
                                        this.hint_env.truncate(mark);
                                        r
                                    }
                                    _ => None,
                                }
                            }
                            fn find_val_stmts(
                                this: &mut BodyChecker<'_>,
                                name: &str,
                                stmts: &[Stmt],
                                tail: Option<&Expr>,
                            ) -> Option<TypeId> {
                                for st in stmts {
                                    match &st.kind {
                                        StmtKind::Expr { expr, .. } => {
                                            if let Some(v) = find_indexed_int_val(this, name, expr)
                                            {
                                                return Some(v);
                                            }
                                        }
                                        StmtKind::Let { init: Some(ie), .. } => {
                                            if let Some(v) = find_indexed_int_val(this, name, ie) {
                                                return Some(v);
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                                tail.and_then(|t| find_indexed_int_val(this, name, t))
                            }
                            let kt = find_key_stmts(self, name, rem_stmts, tail)?;
                            let vt = self
                                .hint_partial_val_ty
                                .or_else(|| find_val_stmts(self, name, rem_stmts, tail))?;
                            Some((kt, vt))
                        })
                        .or_else(|| {
                            // Infer `(K, V)` from `for (k, v) in map` (combined with partial
                            // `insert(k_expr, v_expr)` args when one side is e.g. `x.into()`).
                            fn scan_for_map_kv(
                                this: &mut BodyChecker<'_>,
                                name: &str,
                                stmts: &[Stmt],
                                tail: Option<&Expr>,
                                k_out: &mut Option<TypeId>,
                                v_out: &mut Option<TypeId>,
                            ) {
                                fn visit_expr(
                                    this: &mut BodyChecker<'_>,
                                    name: &str,
                                    e: &Expr,
                                    k_out: &mut Option<TypeId>,
                                    v_out: &mut Option<TypeId>,
                                ) {
                                    if k_out.is_some() && v_out.is_some() {
                                        return;
                                    }
                                    match &e.kind {
                                        ExprKind::For { pat, iter, body, .. } => {
                                            let iter_is_map = is_var_path(iter, name)
                                                || matches!(
                                                    &iter.kind,
                                                    ExprKind::MethodCall { receiver, method, args, .. }
                                                        if method == "into_iter"
                                                            && args.is_empty()
                                                            && is_var_path(receiver, name)
                                                );
                                            if iter_is_map
                                                && let PatKind::Tuple { elems, .. } = &pat.kind
                                                && elems.len() == 2
                                            {
                                                if k_out.is_none()
                                                    && let PatKind::Ident {
                                                        name: kn,
                                                        subpat: None,
                                                        ..
                                                    } = &elems[0].kind
                                                {
                                                    let prev_tgid = this.hint_target_gid.take();
                                                    *k_out = this
                                                        .scan_stmts_for_var_hint(
                                                            kn,
                                                            &body.stmts,
                                                            body.tail.as_deref(),
                                                            None,
                                                        )
                                                        .filter(|&t| !this.sema.types.is_unsized(t));
                                                    this.hint_target_gid = prev_tgid;
                                                }
                                                if v_out.is_none()
                                                    && let PatKind::Ident {
                                                        name: vn,
                                                        subpat: None,
                                                        ..
                                                    } = &elems[1].kind
                                                {
                                                    let prev_tgid = this.hint_target_gid.take();
                                                    *v_out = this
                                                        .scan_stmts_for_var_hint(
                                                            vn,
                                                            &body.stmts,
                                                            body.tail.as_deref(),
                                                            None,
                                                        )
                                                        .filter(|&t| !this.sema.types.is_unsized(t));
                                                    this.hint_target_gid = prev_tgid;
                                                }
                                            } else if !pat_binds_name(pat, name) {
                                                scan_for_map_kv(
                                                    this,
                                                    name,
                                                    &body.stmts,
                                                    body.tail.as_deref(),
                                                    k_out,
                                                    v_out,
                                                );
                                            }
                                        }
                                        ExprKind::Block { block, .. }
                                        | ExprKind::Loop { body: block, .. }
                                        | ExprKind::While { body: block, .. }
                                        | ExprKind::WhileLet { body: block, .. } => {
                                            scan_for_map_kv(
                                                this,
                                                name,
                                                &block.stmts,
                                                block.tail.as_deref(),
                                                k_out,
                                                v_out,
                                            );
                                        }
                                        ExprKind::If {
                                            then_blk,
                                            else_expr,
                                            ..
                                        }
                                        | ExprKind::IfLet {
                                            then_blk,
                                            else_expr,
                                            ..
                                        } => {
                                            scan_for_map_kv(
                                                this,
                                                name,
                                                &then_blk.stmts,
                                                then_blk.tail.as_deref(),
                                                k_out,
                                                v_out,
                                            );
                                            if let Some(ee) = else_expr {
                                                visit_expr(this, name, ee, k_out, v_out);
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                                for st in stmts {
                                    match &st.kind {
                                        StmtKind::Expr { expr, .. } => {
                                            visit_expr(this, name, expr, k_out, v_out);
                                        }
                                        StmtKind::Let { pat, init, .. } => {
                                            if let Some(ie) = init {
                                                visit_expr(this, name, ie, k_out, v_out);
                                            }
                                            if pat_binds_name(pat, name) {
                                                return;
                                            }
                                        }
                                        _ => {}
                                    }
                                    if k_out.is_some() && v_out.is_some() {
                                        return;
                                    }
                                }
                                if let Some(t) = tail {
                                    visit_expr(this, name, t, k_out, v_out);
                                }
                            }
                            let mut k_ty = self.scan_stmts_for_single_method_arg(
                                name,
                                "insert",
                                2,
                                0,
                                rem_stmts,
                                tail,
                                default_nums,
                            );
                            let mut v_ty = self.scan_stmts_for_single_method_arg(
                                name,
                                "insert",
                                2,
                                1,
                                rem_stmts,
                                tail,
                                default_nums,
                            );
                            if k_ty.is_none() || v_ty.is_none() {
                                scan_for_map_kv(self, name, rem_stmts, tail, &mut k_ty, &mut v_ty);
                            }
                            Some((k_ty?, v_ty?))
                        })?;
                    if raw_gid != gid
                        && raw_arity == 2
                        && let Ok(t) = self.sema.instantiate_generic_type_mono(
                            raw_gid,
                            vec![MonoArg::Type(kv.0), MonoArg::Type(kv.1)],
                            init.span,
                        )
                    {
                        return Some(t);
                    }
                    let mut margs = vec![MonoArg::Type(kv.0), MonoArg::Type(kv.1)];
                    let g_params = self.sema.generic_types[gid.0 as usize].generics.clone();
                    let g_mod = self.sema.generic_types[gid.0 as usize].mod_id;
                    let explicit_hasher_ty =
                        if matches!(ctor, "with_hasher" | "with_capacity_and_hasher")
                            && let Some(harg) = call_args.last()
                        {
                            self.quick_infer_expr_ty_ex(harg, default_nums)
                        } else {
                            None
                        };
                    for (idx, gp) in g_params.iter().enumerate().skip(2) {
                        let def_ty = if idx == 2 && explicit_hasher_ty.is_some() {
                            explicit_hasher_ty
                        } else {
                            match gp {
                                GenericParam::Type {
                                    default: Some(d), ..
                                } => self.sema.resolve_type(d, g_mod, None).ok(),
                                _ => None,
                            }
                            .or_else(|| {
                                if idx == 2 {
                                    self.sema.resolve_type_path(
                                        &[
                                            String::new(),
                                            String::from("core"),
                                            String::from("hash"),
                                            String::from("RandomState"),
                                        ],
                                        self.mod_id,
                                        None,
                                    )
                                } else {
                                    None
                                }
                            })
                        }?;
                        margs.push(MonoArg::Type(def_ty));
                    }
                    return self
                        .sema
                        .instantiate_generic_type_mono(gid, margs, init.span)
                        .ok();
                }
                "RawTable" => {
                    let val_ty = self
                        .scan_stmts_for_single_method_arg(
                            name,
                            "insert",
                            3,
                            1,
                            rem_stmts,
                            tail,
                            default_nums,
                        )
                        .or_else(|| {
                            self.scan_stmts_for_single_method_arg(
                                name,
                                "insert",
                                3,
                                2,
                                rem_stmts,
                                tail,
                                default_nums,
                            )
                            .and_then(|ht| {
                                let p0 = self
                                    .sema
                                    .closures
                                    .get(&ht)
                                    .and_then(|ci| ci.params.first().copied())
                                    .or_else(|| match self.sema.types.get(ht) {
                                        TypeKind::FnPtr(fp) => fp.params.first().copied(),
                                        _ => None,
                                    })?;
                                Some(self.sema.types.deref_inner(p0).unwrap_or(p0))
                            })
                        })?;
                    let mut margs = vec![MonoArg::Type(val_ty)];
                    let g_params = self.sema.generic_types[gid.0 as usize].generics.clone();
                    let g_mod = self.sema.generic_types[gid.0 as usize].mod_id;
                    for gp in g_params.iter().skip(1) {
                        if let GenericParam::Type {
                            default: Some(d), ..
                        } = gp
                            && let Ok(dt) = self.sema.resolve_type(d, g_mod, None)
                        {
                            margs.push(MonoArg::Type(dt));
                        }
                    }
                    if margs.len() == g_params.len() {
                        return self
                            .sema
                            .instantiate_generic_type_mono(gid, margs, init.span)
                            .ok();
                    }
                }
                "Punctuated" => {
                    let t_ty = self
                        .scan_stmts_for_single_method_arg(
                            name,
                            "push_value",
                            1,
                            0,
                            rem_stmts,
                            tail,
                            default_nums,
                        )
                        .or_else(|| {
                            self.scan_stmts_for_single_method_arg(
                                name,
                                "push",
                                1,
                                0,
                                rem_stmts,
                                tail,
                                default_nums,
                            )
                        });
                    let p_ty = self.scan_stmts_for_single_method_arg(
                        name,
                        "push_punct",
                        1,
                        0,
                        rem_stmts,
                        tail,
                        default_nums,
                    );
                    if let (Some(tt), Some(pt)) = (t_ty, p_ty) {
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                gid,
                                vec![MonoArg::Type(tt), MonoArg::Type(pt)],
                                init.span,
                            )
                            .ok();
                    }
                }
                _ => {
                    // Generic 1-param empty collection fallback (e.g. `FlatSet::new()`,
                    // `FlatSet::with_capacity(n)`). Exclude value wrappers like `ManuallyDrop::new(x)`.
                    let is_empty_ctor = (ctor == "new" && call_args.is_empty())
                        || (matches!(ctor, "with_capacity" | "new_empty") && call_args.len() == 1);
                    if is_empty_ctor
                        && type_name != "SmallVec"
                        && self.sema.generic_types[gid.0 as usize].generics.len() == 1
                        && matches!(
                            self.sema.generic_types[gid.0 as usize].generics[0],
                            GenericParam::Type { .. }
                        )
                    {
                        let mut elem = None;
                        for mname in ["insert", "push"] {
                            if let Some(ts) = self.scan_stmts_for_method_args(
                                name,
                                &[mname],
                                1,
                                rem_stmts,
                                tail,
                                default_nums,
                            ) {
                                let raw_arg = ts[0];
                                let unified = self
                                    .sema
                                    .find_generic_impl_for_type_template(gid, mname)
                                    .and_then(|(_, imp, fdecl, _)| {
                                        let FnParam::Typed { ty: pte, .. } = fdecl.params.get(1)?
                                        else {
                                            return None;
                                        };
                                        let mut inf_t = BTreeMap::new();
                                        let mut inf_c = BTreeMap::new();
                                        let mut all_g = imp.block.generics.clone();
                                        all_g.extend(fdecl.generics.iter().cloned());
                                        self.sema.unify_type_expr(
                                            pte, raw_arg, &all_g, &mut inf_t, &mut inf_c,
                                            imp.mod_id, None,
                                        );
                                        let TypeExprKind::Path { args: targs, .. } =
                                            &imp.block.target.kind
                                        else {
                                            return None;
                                        };
                                        let GenericArg::Type(t0) = targs.first()? else {
                                            return None;
                                        };
                                        self.try_resolve_under(
                                            t0, imp.mod_id, None, None, &inf_t, &inf_c,
                                        )
                                    });
                                elem = Some(unified.unwrap_or(raw_arg));
                                break;
                            }
                        }
                        let elem = elem
                            .or_else(|| {
                                self.scan_stmts_for_extend_elem_ty(
                                    name,
                                    rem_stmts,
                                    tail,
                                    default_nums,
                                )
                            })
                            .or_else(|| {
                                self.scan_stmts_for_entry_or_index_elem(
                                    name,
                                    rem_stmts,
                                    tail,
                                    default_nums,
                                )
                            })
                            .or_else(|| {
                                self.scan_stmts_for_into_iter_inspect_elem(name, gid, rem_stmts)
                            })
                            .or_else(|| {
                                // Scan inherent methods on `name` OR a `&mut name` alias (e.g.
                                // `let pm = match ... { _ => &mut int_parallel_moves }; pm.add(..., Some(*vreg))`).
                                fn expr_borrows_var(e: &Expr, vname: &str) -> bool {
                                    match &e.kind {
                                        ExprKind::Unary {
                                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                            expr: inner,
                                        } => is_var_path(inner, vname),
                                        ExprKind::Match { arms, .. } => {
                                            arms.iter().any(|a| expr_borrows_var(&a.body, vname))
                                        }
                                        ExprKind::If {
                                            then_blk,
                                            else_expr,
                                            ..
                                        }
                                        | ExprKind::IfLet {
                                            then_blk,
                                            else_expr,
                                            ..
                                        } => {
                                            then_blk
                                                .tail
                                                .as_deref()
                                                .is_some_and(|t| expr_borrows_var(t, vname))
                                                || else_expr
                                                    .as_deref()
                                                    .is_some_and(|el| expr_borrows_var(el, vname))
                                        }
                                        ExprKind::Block { block, .. } => block
                                            .tail
                                            .as_deref()
                                            .is_some_and(|t| expr_borrows_var(t, vname)),
                                        _ => false,
                                    }
                                }
                                fn scan_alias_method_stmts(
                                    this: &mut BodyChecker<'_>,
                                    gid: GenericTypeId,
                                    names: &mut Vec<String>,
                                    stmts: &[Stmt],
                                    tail: Option<&Expr>,
                                    default_nums: bool,
                                ) -> Option<TypeId> {
                                    let mark = this.hint_env.len();
                                    let nlen = names.len();
                                    let mut found = None;
                                    for st in stmts {
                                        match &st.kind {
                                            StmtKind::Let { pat, init, .. } => {
                                                if let Some(ie) = init {
                                                    if let PatKind::Ident {
                                                        name: aname,
                                                        subpat: None,
                                                        ..
                                                    } = &pat.kind
                                                        && names
                                                            .iter()
                                                            .any(|n| expr_borrows_var(ie, n))
                                                        && !names.iter().any(|n| n == aname)
                                                    {
                                                        names.push(aname.clone());
                                                    }
                                                    if let Some(t) = scan_alias_method_expr(
                                                        this,
                                                        gid,
                                                        names,
                                                        ie,
                                                        default_nums,
                                                    ) {
                                                        found = Some(t);
                                                        break;
                                                    }
                                                    if let Some(lt) = this
                                                        .quick_infer_expr_ty_ex(ie, default_nums)
                                                    {
                                                        this.push_pat_hint_bindings(pat, lt, "");
                                                    }
                                                }
                                            }
                                            StmtKind::Expr { expr, .. } => {
                                                if let Some(t) = scan_alias_method_expr(
                                                    this,
                                                    gid,
                                                    names,
                                                    expr,
                                                    default_nums,
                                                ) {
                                                    found = Some(t);
                                                    break;
                                                }
                                            }
                                            StmtKind::Item(_) => {}
                                        }
                                    }
                                    if found.is_none()
                                        && let Some(t) = tail
                                    {
                                        found = scan_alias_method_expr(
                                            this,
                                            gid,
                                            names,
                                            t,
                                            default_nums,
                                        );
                                    }
                                    names.truncate(nlen);
                                    this.hint_env.truncate(mark);
                                    found
                                }
                                fn scan_alias_method_expr(
                                    this: &mut BodyChecker<'_>,
                                    gid: GenericTypeId,
                                    names: &mut Vec<String>,
                                    e: &Expr,
                                    default_nums: bool,
                                ) -> Option<TypeId> {
                                    match &e.kind {
                                        ExprKind::MethodCall {
                                            receiver,
                                            method,
                                            args,
                                            ..
                                        } => {
                                            if !args.is_empty()
                                                && names.iter().any(|n| is_var_path(receiver, n))
                                                && let Some((_, imp, fdecl, _)) =
                                                    this.sema.find_generic_impl_for_type_template(
                                                        gid, method,
                                                    )
                                                && fdecl.params.len() == args.len() + 1
                                            {
                                                let mut inf_t = BTreeMap::new();
                                                let mut inf_c = BTreeMap::new();
                                                let mut all_g = imp.block.generics.clone();
                                                all_g.extend(fdecl.generics.iter().cloned());
                                                for (p, a) in
                                                    fdecl.params.iter().skip(1).zip(args.iter())
                                                {
                                                    if let FnParam::Typed { ty: pte, .. } = p
                                                        && let Some(at) = this
                                                            .quick_infer_expr_ty_ex(a, default_nums)
                                                    {
                                                        this.sema.unify_type_expr(
                                                            pte, at, &all_g, &mut inf_t,
                                                            &mut inf_c, imp.mod_id, None,
                                                        );
                                                    }
                                                }
                                                if let TypeExprKind::Path { args: targs, .. } =
                                                    &imp.block.target.kind
                                                    && let Some(GenericArg::Type(t0)) =
                                                        targs.first()
                                                    && let Some(rt) = this.try_resolve_under(
                                                        t0, imp.mod_id, None, None, &inf_t, &inf_c,
                                                    )
                                                {
                                                    return Some(rt);
                                                }
                                            }
                                            None
                                        }
                                        ExprKind::For {
                                            pat, iter, body, ..
                                        } => {
                                            let mark = this.hint_env.len();
                                            if let Some(et) =
                                                this.infer_for_iter_elem_ty(iter, default_nums)
                                            {
                                                this.push_pat_hint_bindings(pat, et, "");
                                            }
                                            let r = scan_alias_method_stmts(
                                                this,
                                                gid,
                                                names,
                                                &body.stmts,
                                                body.tail.as_deref(),
                                                default_nums,
                                            );
                                            this.hint_env.truncate(mark);
                                            r
                                        }
                                        ExprKind::Block { block, .. }
                                        | ExprKind::Loop { body: block, .. }
                                        | ExprKind::While { body: block, .. }
                                        | ExprKind::WhileLet { body: block, .. } => {
                                            scan_alias_method_stmts(
                                                this,
                                                gid,
                                                names,
                                                &block.stmts,
                                                block.tail.as_deref(),
                                                default_nums,
                                            )
                                        }
                                        ExprKind::If {
                                            then_blk,
                                            else_expr,
                                            ..
                                        }
                                        | ExprKind::IfLet {
                                            then_blk,
                                            else_expr,
                                            ..
                                        } => scan_alias_method_stmts(
                                            this,
                                            gid,
                                            names,
                                            &then_blk.stmts,
                                            then_blk.tail.as_deref(),
                                            default_nums,
                                        )
                                        .or_else(|| {
                                            else_expr.as_deref().and_then(|el| {
                                                scan_alias_method_expr(
                                                    this,
                                                    gid,
                                                    names,
                                                    el,
                                                    default_nums,
                                                )
                                            })
                                        }),
                                        _ => None,
                                    }
                                }
                                let mut names = vec![String::from(name)];
                                scan_alias_method_stmts(
                                    self,
                                    gid,
                                    &mut names,
                                    rem_stmts,
                                    tail,
                                    default_nums,
                                )
                            });
                        if let Some(et) = elem
                            && !self.sema.types.is_unsized(et)
                        {
                            return self
                                .sema
                                .instantiate_generic_type_mono(
                                    gid,
                                    vec![MonoArg::Type(et)],
                                    init.span,
                                )
                                .ok();
                        }
                    }
                }
            }
        }
        // Generic builder fallback: if `tail` is `name.finisher()` expecting `exp`, match
        // inherent methods on `gid` whose return type unifies with `exp` (e.g. `ArrayBuilder::take`).
        if let (Some(te), Some(exp)) = (tail, block_expected)
            && let ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } = &te.kind
            && args.is_empty()
            && is_var_path(receiver, name)
        {
            self.sema.sync_generic_impl_index();
            let cand_gis = self
                .sema
                .generic_impls_by_gid
                .get(&gid)
                .cloned()
                .unwrap_or_default();
            for idx in cand_gis {
                let imp_mod = self.sema.generic_impls[idx].mod_id;
                let fdecl_opt = self.sema.generic_impls[idx]
                    .block
                    .items
                    .iter()
                    .find_map(|it| match &it.kind {
                        ItemKind::Fn(f)
                            if f.name == *method
                                && f.generics.is_empty()
                                && f.params.len() == 1
                                && matches!(f.params.first(), Some(FnParam::SelfParam { .. })) =>
                        {
                            Some(f.ret.clone())
                        }
                        _ => None,
                    });
                let Some(Some(ret_te)) = fdecl_opt else {
                    continue;
                };
                let imp_gens = self.sema.generic_impls[idx].block.generics.clone();
                let imp_target = self.sema.generic_impls[idx].block.target.clone();
                let mut inf_types = BTreeMap::new();
                let mut inf_consts = BTreeMap::new();
                self.sema.unify_type_expr(
                    &ret_te,
                    exp,
                    &imp_gens,
                    &mut inf_types,
                    &mut inf_consts,
                    imp_mod,
                    None,
                );
                if let Some(recv_ty) = self.try_resolve_under(
                    &imp_target,
                    imp_mod,
                    None,
                    None,
                    &inf_types,
                    &inf_consts,
                ) {
                    return Some(recv_ty);
                }
            }
        }
        // Generic fallback for any 1-type-parameter container/wrapper (e.g. `Attr::none`,
        // `VecAttr::none`, `OnceCell::new` + `get_or_init`): inspect inherent methods whose
        // parameter has type `T`, `Option<T>`, or `F: FnOnce() -> T` / `Result<T, _>`.
        if self.sema.generic_types[gid.0 as usize].generics.len() == 1
            && matches!(
                self.sema.generic_types[gid.0 as usize].generics[0],
                GenericParam::Type { .. }
            )
        {
            #[derive(Copy, Clone)]
            enum ArgExtract {
                Direct,
                OptionInner,
                FnRet,
                FnRetResultOk,
            }
            struct FnParamSpec {
                mname: String,
                arity: usize,
                arg_idx: usize,
                fixed_idx: usize,
                fixed_te: TypeExpr,
                imp_mod: usize,
                t_idx: usize,
                t_is_ref: bool,
            }
            let mut method_specs: Vec<(String, usize, usize, ArgExtract)> = Vec::new();
            let mut fn_param_specs: Vec<FnParamSpec> = Vec::new();
            self.sema.sync_generic_impl_index();
            let cand_gis = self
                .sema
                .generic_impls_by_gid
                .get(&gid)
                .cloned()
                .unwrap_or_default();
            for idx in cand_gis {
                let imp = &self.sema.generic_impls[idx];
                if imp.block.generics.len() != 1 {
                    continue;
                }
                let GenericParam::Type { name: tname, .. } = &imp.block.generics[0] else {
                    continue;
                };
                for it in &imp.block.items {
                    if let ItemKind::Fn(f) = &it.kind
                        && matches!(f.params.first(), Some(FnParam::SelfParam { .. }))
                    {
                        let arity = f.params.len() - 1;
                        for (arg_idx, p) in f.params.iter().skip(1).enumerate() {
                            if let FnParam::Typed { ty, .. } = p {
                                match &ty.kind {
                                    TypeExprKind::Path {
                                        segs: psegs,
                                        args: pargs,
                                    } if psegs.len() == 1
                                        && pargs.is_empty()
                                        && psegs[0] == *tname =>
                                    {
                                        method_specs.push((
                                            f.name.clone(),
                                            arity,
                                            arg_idx,
                                            ArgExtract::Direct,
                                        ));
                                    }
                                    TypeExprKind::Path {
                                        segs: psegs,
                                        args: pargs,
                                    } if psegs.len() == 1 && pargs.is_empty() => {
                                        if let Some(fb) =
                                            f.generics.iter().find_map(|gp| match gp {
                                                GenericParam::Type {
                                                    name: fn_p,
                                                    fn_bound: Some(fb),
                                                    ..
                                                } if fn_p == &psegs[0] => Some(fb),
                                                _ => None,
                                            })
                                        {
                                            if let Some(ret_te) = fb.ret.as_deref() {
                                                match &ret_te.kind {
                                                    TypeExprKind::Path {
                                                        segs: rsegs,
                                                        args: rargs,
                                                    } if rsegs.len() == 1
                                                        && rargs.is_empty()
                                                        && rsegs[0] == *tname =>
                                                    {
                                                        method_specs.push((
                                                            f.name.clone(),
                                                            arity,
                                                            arg_idx,
                                                            ArgExtract::FnRet,
                                                        ));
                                                    }
                                                    TypeExprKind::Path {
                                                        segs: rsegs,
                                                        args: rargs,
                                                    } if rsegs.last().map(String::as_str)
                                                        == Some("Result")
                                                        && !rargs.is_empty()
                                                        && matches!(
                                                            &rargs[0],
                                                            GenericArg::Type(TypeExpr {
                                                                kind: TypeExprKind::Path { segs: isegs, args: iargs },
                                                                ..
                                                            }) if isegs.len() == 1 && iargs.is_empty() && isegs[0] == *tname
                                                        ) =>
                                                    {
                                                        method_specs.push((
                                                            f.name.clone(),
                                                            arity,
                                                            arg_idx,
                                                            ArgExtract::FnRetResultOk,
                                                        ));
                                                    }
                                                    _ => {}
                                                }
                                            }
                                            if fb.params.len() == 2 {
                                                let match_t = |te: &TypeExpr| -> Option<bool> {
                                                    match &te.kind {
                                                        TypeExprKind::Ref { inner, .. } => {
                                                            matches!(&inner.kind, TypeExprKind::Path { segs: s, args: a } if s.len() == 1 && a.is_empty() && s[0] == *tname).then_some(true)
                                                        }
                                                        TypeExprKind::Path { segs: s, args: a }
                                                            if s.len() == 1
                                                                && a.is_empty()
                                                                && s[0] == *tname =>
                                                        {
                                                            Some(false)
                                                        }
                                                        _ => None,
                                                    }
                                                };
                                                if let Some(is_ref) = match_t(&fb.params[1])
                                                    && !type_expr_has_infer(&fb.params[0])
                                                {
                                                    fn_param_specs.push(FnParamSpec {
                                                        mname: f.name.clone(),
                                                        arity,
                                                        arg_idx,
                                                        fixed_idx: 0,
                                                        fixed_te: fb.params[0].clone(),
                                                        imp_mod: imp.mod_id,
                                                        t_idx: 1,
                                                        t_is_ref: is_ref,
                                                    });
                                                } else if let Some(is_ref) = match_t(&fb.params[0])
                                                    && !type_expr_has_infer(&fb.params[1])
                                                {
                                                    fn_param_specs.push(FnParamSpec {
                                                        mname: f.name.clone(),
                                                        arity,
                                                        arg_idx,
                                                        fixed_idx: 1,
                                                        fixed_te: fb.params[1].clone(),
                                                        imp_mod: imp.mod_id,
                                                        t_idx: 0,
                                                        t_is_ref: is_ref,
                                                    });
                                                }
                                            }
                                        }
                                    }
                                    TypeExprKind::Path {
                                        segs: psegs,
                                        args: pargs,
                                    } if psegs.last().map(String::as_str) == Some("Option")
                                        && pargs.len() == 1
                                        && matches!(
                                            &pargs[0],
                                            GenericArg::Type(TypeExpr {
                                                kind: TypeExprKind::Path { segs: isegs, args: iargs },
                                                ..
                                            }) if isegs.len() == 1 && iargs.is_empty() && isegs[0] == *tname
                                        ) =>
                                    {
                                        method_specs.push((
                                            f.name.clone(),
                                            arity,
                                            arg_idx,
                                            ArgExtract::OptionInner,
                                        ));
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            }
            for FnParamSpec {
                mname,
                arity,
                arg_idx,
                fixed_idx,
                fixed_te,
                imp_mod,
                t_idx,
                t_is_ref,
            } in fn_param_specs
            {
                let Ok(fixed_ty) = self.sema.resolve_type(&fixed_te, imp_mod, None) else {
                    continue;
                };
                for st in rem_stmts {
                    let StmtKind::Expr { expr, .. } = &st.kind else {
                        continue;
                    };
                    if let ExprKind::MethodCall {
                        receiver,
                        method,
                        args,
                        ..
                    } = &expr.kind
                        && is_var_path(receiver, name)
                        && *method == mname
                        && args.len() == arity
                        && let ExprKind::Closure { params, body, .. } = &args[arg_idx].kind
                        && params.len() == 2
                        && let PatKind::Ident {
                            name: t_pname,
                            subpat: None,
                            ..
                        } = &params[t_idx].pat.kind
                    {
                        let mark = self.hint_env.len();
                        self.push_pat_hint_bindings(&params[fixed_idx].pat, fixed_ty, t_pname);
                        let raw = self.scan_expr_for_var_hint(t_pname, body);
                        self.hint_env.truncate(mark);
                        if let Some(rt) = raw {
                            let elem_t = if t_is_ref {
                                self.sema.types.deref_inner(rt).unwrap_or(rt)
                            } else {
                                rt
                            };
                            if !self.sema.types.is_unsized(elem_t)
                                && let Ok(inst) = self.sema.instantiate_generic_type_mono(
                                    gid,
                                    vec![MonoArg::Type(elem_t)],
                                    init.span,
                                )
                            {
                                return Some(inst);
                            }
                        }
                    }
                }
            }
            for (mname, arity, arg_idx, extract) in method_specs {
                if let Some(mut t) = self.scan_stmts_for_single_method_arg(
                    name,
                    &mname,
                    arity,
                    arg_idx,
                    rem_stmts,
                    tail,
                    default_nums,
                ) {
                    match extract {
                        ArgExtract::Direct => {}
                        ArgExtract::OptionInner => {
                            let Some(inner) = (match self.sema.types.get(t) {
                                TypeKind::Enum(et) => et
                                    .variants
                                    .iter()
                                    .find(|v| v.name == "Some" && v.fields.len() == 1)
                                    .map(|v| v.fields[0].ty),
                                _ => None,
                            }) else {
                                continue;
                            };
                            t = inner;
                        }
                        ArgExtract::FnRet => {
                            let TypeKind::FnPtr(fp) = self.sema.types.get(t) else {
                                continue;
                            };
                            if fp.ret == TY_NEVER {
                                continue;
                            }
                            t = fp.ret;
                        }
                        ArgExtract::FnRetResultOk => {
                            let TypeKind::FnPtr(fp) = self.sema.types.get(t) else {
                                continue;
                            };
                            if fp.ret == TY_NEVER {
                                continue;
                            }
                            let Some(ok_ty) = (match self.sema.types.get(fp.ret) {
                                TypeKind::Enum(et) => et
                                    .variants
                                    .iter()
                                    .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                    .map(|v| v.fields[0].ty),
                                _ => None,
                            }) else {
                                continue;
                            };
                            t = ok_ty;
                        }
                    }
                    if self.sema.types.is_unsized(t) {
                        continue;
                    }
                    return self
                        .sema
                        .instantiate_generic_type_mono(gid, vec![MonoArg::Type(t)], init.span)
                        .ok();
                }
            }
            // Method return -> `if let Enum::Variant(v) = out { return Err(v); }` or local hint
            // (e.g. `let mut fulfill_cx = FulfillmentCtxt::new(at.infcx); let errors = fulfill_cx.try_evaluate_obligations(...); if let TraitErrors::HasErrors(errors) = errors { return Err(errors); }`).
            for (ri, rst) in rem_stmts.iter().enumerate() {
                if let StmtKind::Let {
                    pat: rpat,
                    init:
                        Some(Expr {
                            kind:
                                ExprKind::MethodCall {
                                    receiver: rrecv,
                                    method: rmeth,
                                    ..
                                },
                            ..
                        }),
                    ..
                } = &rst.kind
                    && is_var_path(rrecv, name)
                    && let PatKind::Ident {
                        name: out_var,
                        subpat: None,
                        ..
                    } = &rpat.kind
                {
                    let post = &rem_stmts[ri + 1..];
                    let mut out_ty = self.infer_local_hint(out_var, post, tail, block_expected);
                    if out_ty.is_none() {
                        for pst in post {
                            if let StmtKind::Expr {
                                expr:
                                    Expr {
                                        kind:
                                            ExprKind::IfLet {
                                                pat: ilpat,
                                                scrutinee,
                                                then_blk,
                                                ..
                                            },
                                        ..
                                    },
                                ..
                            } = &pst.kind
                                && is_var_path(scrutinee, out_var)
                                && let PatKind::TupleStruct {
                                    path: vpath,
                                    elems: velems,
                                    ..
                                } = &ilpat.kind
                                && let Some((egid, vidx)) = self
                                    .sema
                                    .resolve_generic_enum_variant_path(vpath, self.mod_id)
                            {
                                let tpl = self.sema.generic_types[egid.0 as usize].clone();
                                if let crate::rust::sema::generics::GenericTypeKind::Enum(ed) =
                                    &tpl.kind
                                    && let Some(vdecl) = ed.variants.get(vidx)
                                    && let StructKind::Tuple(tfs) = &vdecl.kind
                                    && tfs.len() == velems.len()
                                {
                                    let mut inf_t = BTreeMap::new();
                                    let mut inf_c = BTreeMap::new();
                                    for (vf, ve) in tfs.iter().zip(velems.iter()) {
                                        if let PatKind::Ident {
                                            name: vn,
                                            subpat: None,
                                            ..
                                        } = &ve.kind
                                            && let Some(vt) = self.infer_local_hint(
                                                vn,
                                                &then_blk.stmts,
                                                then_blk.tail.as_deref(),
                                                None,
                                            )
                                        {
                                            self.sema.unify_type_expr(
                                                &vf.ty,
                                                vt,
                                                &tpl.generics,
                                                &mut inf_t,
                                                &mut inf_c,
                                                tpl.mod_id,
                                                None,
                                            );
                                        }
                                    }
                                    let mut margs = Vec::with_capacity(tpl.generics.len());
                                    let mut all_bound = true;
                                    for gp in &tpl.generics {
                                        match gp {
                                            GenericParam::Type { name: gn, .. } => {
                                                if let Some(&ty) = inf_t.get(gn) {
                                                    margs.push(MonoArg::Type(ty));
                                                } else {
                                                    all_bound = false;
                                                    break;
                                                }
                                            }
                                            GenericParam::Const { name: gn, .. } => {
                                                if let Some(&(v, _)) = inf_c.get(gn) {
                                                    margs.push(MonoArg::Const(v));
                                                } else {
                                                    all_bound = false;
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                    if all_bound
                                        && let Ok(ety) = self
                                            .sema
                                            .instantiate_generic_type_mono(egid, margs, init.span)
                                    {
                                        out_ty = Some(ety);
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    if let Some(oty) = out_ty
                        && !self.sema.types.is_unsized(oty)
                    {
                        // Search generic inherent impls and trait impls on `gid` for `rmeth`.
                        let cand_gis2 = self
                            .sema
                            .generic_impls_by_gid
                            .get(&gid)
                            .cloned()
                            .unwrap_or_default();
                        for idx in cand_gis2 {
                            let imp_block = self.sema.generic_impls[idx].block.clone();
                            let imp_mod = self.sema.generic_impls[idx].mod_id;
                            for it in &imp_block.items {
                                if let ItemKind::Fn(f) = &it.kind
                                    && f.name == *rmeth
                                    && let Some(ret_te) = &f.ret
                                {
                                    let mut inf_t = BTreeMap::new();
                                    let mut inf_c = BTreeMap::new();
                                    self.sema.unify_type_expr(
                                        ret_te,
                                        oty,
                                        &imp_block.generics,
                                        &mut inf_t,
                                        &mut inf_c,
                                        imp_mod,
                                        None,
                                    );
                                    if let Some(target_ty) = self.try_resolve_under(
                                        &imp_block.target,
                                        imp_mod,
                                        None,
                                        None,
                                        &inf_t,
                                        &inf_c,
                                    ) && self
                                        .sema
                                        .mono_type_origin
                                        .get(&target_ty)
                                        .is_some_and(|(og, _)| *og == gid)
                                    {
                                        return Some(target_ty);
                                    }
                                }
                            }
                        }
                        let is_builtin_vec_m = Some(gid) == self.sema.core_vec_gid()
                            && matches!(
                                rmeth.as_str(),
                                "len"
                                    | "is_empty"
                                    | "capacity"
                                    | "clear"
                                    | "first"
                                    | "last"
                                    | "get"
                                    | "get_mut"
                                    | "iter"
                                    | "iter_mut"
                                    | "as_slice"
                                    | "as_mut_slice"
                                    | "as_ptr"
                                    | "as_mut_ptr"
                            );
                        let has_inherent_m = is_builtin_vec_m
                            || self
                                .sema
                                .find_generic_impl_for_type_template(gid, rmeth)
                                .is_some();
                        if !has_inherent_m {
                            self.sema.sync_trait_impl_index();
                            let cand_tis = self
                                .sema
                                .trait_impl_by_generic_target
                                .get(&(gid, rmeth.clone()))
                                .cloned()
                                .unwrap_or_default();
                            for idx in cand_tis {
                                if let Some(tid) = self.sema.trait_impls[idx].trait_id {
                                    let tr_mod = self.sema.traits[tid.0 as usize].mod_id;
                                    let in_scope = self.sema.modules[self.mod_id]
                                        .traits
                                        .values()
                                        .any(|&t| t == tid)
                                        || tr_mod == self.mod_id
                                        || self.sema.is_in_core_module(tr_mod)
                                        || self.impl_trait_id.is_some_and(|itid| {
                                            self.sema.collect_supertraits(itid).contains(&tid)
                                        });
                                    if !in_scope {
                                        continue;
                                    }
                                }
                                let imp_mod = self.sema.trait_impls[idx].mod_id;
                                if self.sema.trait_impls[idx].block.generics.is_empty() {
                                    continue;
                                }
                                let has_m =
                                    self.sema.trait_impls[idx].block.items.iter().any(|it| {
                                        matches!(&it.kind, ItemKind::Fn(f) if f.name == *rmeth && f.ret.is_some())
                                    });
                                if !has_m {
                                    continue;
                                }
                                let imp_block = self.sema.trait_impls[idx].block.clone();
                                for it in &imp_block.items {
                                    if let ItemKind::Fn(f) = &it.kind
                                        && f.name == *rmeth
                                        && let Some(ret_te) = &f.ret
                                    {
                                        let mut inf_t = BTreeMap::new();
                                        let mut inf_c = BTreeMap::new();
                                        self.sema.unify_type_expr(
                                            ret_te,
                                            oty,
                                            &imp_block.generics,
                                            &mut inf_t,
                                            &mut inf_c,
                                            imp_mod,
                                            None,
                                        );
                                        if (!inf_t.is_empty() || !inf_c.is_empty())
                                            && let Some(target_ty) = self.try_resolve_under(
                                                &imp_block.target,
                                                imp_mod,
                                                None,
                                                None,
                                                &inf_t,
                                                &inf_c,
                                            )
                                            && self
                                                .sema
                                                .mono_type_origin
                                                .get(&target_ty)
                                                .is_some_and(|(og, _)| *og == gid)
                                        {
                                            return Some(target_ty);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        // Concrete trait-impl specialization fallback: if `name.m(...)` calls a trait method
        // implemented only for a single concrete specialization of `gid` (e.g. `impl BufMut for Vec<u8>`
        // or `impl io::Write for Vec<u8>`), infer that specialization directly.
        if let Some(spec_ty) = self.infer_unique_concrete_trait_target(name, gid, rem_stmts, tail) {
            return Some(spec_ty);
        }
        None
    }

    fn infer_unique_concrete_trait_target(
        &mut self,
        var: &str,
        gid: GenericTypeId,
        stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        fn collect_expr(var: &str, e: &Expr, out: &mut Vec<String>) {
            match &e.kind {
                ExprKind::MethodCall {
                    receiver,
                    method,
                    args,
                    ..
                } => {
                    if is_var_path(receiver, var) && !out.contains(method) {
                        out.push(method.clone());
                    }
                    collect_expr(var, receiver, out);
                    for a in args {
                        collect_expr(var, a, out);
                    }
                }
                ExprKind::Call { callee, args } => {
                    collect_expr(var, callee, out);
                    for a in args {
                        collect_expr(var, a, out);
                    }
                }
                ExprKind::Unary { expr, .. }
                | ExprKind::Cast { expr, .. }
                | ExprKind::Try(expr)
                | ExprKind::Field { base: expr, .. } => collect_expr(var, expr, out),
                ExprKind::Binary { lhs, rhs, .. }
                | ExprKind::Assign { lhs, rhs }
                | ExprKind::CompoundAssign { lhs, rhs, .. }
                | ExprKind::Index {
                    base: lhs,
                    index: rhs,
                }
                | ExprKind::AssertEq { lhs, rhs, .. } => {
                    collect_expr(var, lhs, out);
                    collect_expr(var, rhs, out);
                }
                ExprKind::Block { block, .. } => {
                    collect_stmts(var, &block.stmts, block.tail.as_deref(), out);
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => {
                    collect_expr(var, cond, out);
                    collect_stmts(var, &then_blk.stmts, then_blk.tail.as_deref(), out);
                    if let Some(ee) = else_expr {
                        collect_expr(var, ee, out);
                    }
                }
                ExprKind::IfLet {
                    scrutinee,
                    then_blk,
                    else_expr,
                    ..
                } => {
                    collect_expr(var, scrutinee, out);
                    collect_stmts(var, &then_blk.stmts, then_blk.tail.as_deref(), out);
                    if let Some(ee) = else_expr {
                        collect_expr(var, ee, out);
                    }
                }
                ExprKind::Loop { body, .. } => {
                    collect_stmts(var, &body.stmts, body.tail.as_deref(), out);
                }
                ExprKind::While { cond, body, .. } => {
                    collect_expr(var, cond, out);
                    collect_stmts(var, &body.stmts, body.tail.as_deref(), out);
                }
                ExprKind::For { iter, body, .. } => {
                    collect_expr(var, iter, out);
                    collect_stmts(var, &body.stmts, body.tail.as_deref(), out);
                }
                ExprKind::Match { scrutinee, arms } => {
                    collect_expr(var, scrutinee, out);
                    for a in arms {
                        if let Some(g) = &a.guard {
                            collect_expr(var, g, out);
                        }
                        collect_expr(var, &a.body, out);
                    }
                }
                ExprKind::Tuple(es) | ExprKind::Array(es) => {
                    for x in es {
                        collect_expr(var, x, out);
                    }
                }
                ExprKind::Closure { body, .. } => collect_expr(var, body, out),
                _ => {}
            }
        }
        fn collect_stmts(var: &str, stmts: &[Stmt], tail: Option<&Expr>, out: &mut Vec<String>) {
            for st in stmts {
                match &st.kind {
                    StmtKind::Let { pat, init, .. } => {
                        if let Some(ie) = init {
                            collect_expr(var, ie, out);
                        }
                        if pat_binds_name(pat, var) {
                            return;
                        }
                    }
                    StmtKind::Expr { expr, .. } => collect_expr(var, expr, out),
                    _ => {}
                }
            }
            if let Some(te) = tail {
                collect_expr(var, te, out);
            }
        }
        let mut called = Vec::new();
        collect_stmts(var, stmts, tail, &mut called);
        for mname in &called {
            if let Some(rt) = self.find_unique_concrete_trait_target_for_method(gid, mname, None) {
                return Some(rt);
            }
        }
        None
    }

    pub(in crate::rust::sema) fn extract_unannotated_ctor_gid(
        &self,
        expr: &Expr,
    ) -> Option<GenericTypeId> {
        self.extract_unannotated_ctor_gid_ex(expr, false)
    }

    fn extract_unannotated_ctor_gid_ex(
        &self,
        expr: &Expr,
        unwrapped_try: bool,
    ) -> Option<GenericTypeId> {
        match &expr.kind {
            ExprKind::Try(inner) => self.extract_unannotated_ctor_gid_ex(inner, true),
            ExprKind::MethodCall {
                method,
                ty_args,
                args,
                ..
            } if method == "collect"
                && args.is_empty()
                && ty_args.len() == 1
                && let GenericArg::Type(te) = &ty_args[0]
                && type_expr_has_infer(te)
                && let TypeExprKind::Path { segs, .. } = &te.kind =>
            {
                self.sema
                    .resolve_generic_type_path(segs, self.mod_id)
                    .map(|g| self.unwrap_generic_type_alias(g))
            }
            ExprKind::Call { callee, .. } => {
                let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &callee.kind
                else {
                    return None;
                };
                let has_infer_parent_arg = parent_ty_args
                    .iter()
                    .any(|ga| matches!(ga, GenericArg::Type(te) if type_expr_has_infer(te)));
                if !ty_args.is_empty() {
                    return None;
                }
                if segs.len() >= 2
                    && (parent_ty_args.is_empty() || has_infer_parent_arg)
                    && let Some(raw) = self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                {
                    let unwrapped = self.unwrap_generic_type_alias(raw);
                    let last_name = segs.last().map(String::as_str).unwrap_or("");
                    let is_known_ctor = last_name == "new"
                        || last_name.starts_with("new_")
                        || last_name == "default"
                        || last_name == "with_capacity"
                        || last_name.starts_with("with_")
                        || last_name.starts_with("from_elem")
                        || last_name.starts_with("from_fn")
                        || last_name == "load"
                        || last_name == "open"
                        || last_name == "from_reader"
                        || last_name == "from_slice";
                    if is_known_ctor {
                        return if self.sema.generic_types[raw.0 as usize].generics.len()
                            < self.sema.generic_types[unwrapped.0 as usize].generics.len()
                        {
                            Some(raw)
                        } else {
                            Some(unwrapped)
                        };
                    }
                }
                if parent_ty_args.is_empty()
                    && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                    && let gf = &self.sema.generic_fns[gfid.0 as usize]
                    && let Some(ref ret_te) = gf.decl.ret
                    && let Some(vec_gid) = self.sema.core_vec_gid()
                {
                    let check_vec = |te: &TypeExpr| -> bool {
                        matches!(
                            &te.kind,
                            TypeExprKind::Path { segs: rsegs, args: rargs }
                                if !rargs.is_empty()
                                    && self
                                        .sema
                                        .resolve_generic_type_path(rsegs, gf.mod_id)
                                        .map(|g| self.unwrap_generic_type_alias(g))
                                        == Some(vec_gid)
                        )
                    };
                    if !unwrapped_try && check_vec(ret_te) {
                        return Some(vec_gid);
                    }
                    if unwrapped_try
                        && let TypeExprKind::Path {
                            segs: rsegs,
                            args: rargs,
                        } = &ret_te.kind
                        && let Some(GenericArg::Type(ok_te)) = rargs.first()
                        && let Some(rgid) = self
                            .sema
                            .resolve_generic_type_path(rsegs, gf.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))
                        && (Some(rgid) == self.sema.core_result_gid()
                            || Some(rgid) == self.sema.core_option_gid())
                        && check_vec(ok_te)
                    {
                        return Some(vec_gid);
                    }
                }
                None
            }
            ExprKind::Block { block, .. } => {
                if block.stmts.is_empty() {
                    return block
                        .tail
                        .as_deref()
                        .and_then(|t| self.extract_unannotated_ctor_gid_ex(t, unwrapped_try));
                }
                if let Some(StmtKind::Let {
                    pat,
                    init: Some(ie),
                    ..
                }) = block.stmts.first().map(|s| &s.kind)
                    && let PatKind::Ident { name, .. } = &pat.kind
                    && block.tail.as_deref().is_some_and(|t| is_var_path(t, name))
                    && block.stmts.len() == 1
                {
                    return self.extract_unannotated_ctor_gid_ex(ie, unwrapped_try);
                }
                None
            }
            ExprKind::If {
                then_blk,
                else_expr: Some(ee),
                ..
            }
            | ExprKind::IfLet {
                then_blk,
                else_expr: Some(ee),
                ..
            } => {
                let is_opt_branch = |e: &Expr| -> bool {
                    let mut cur = e;
                    while let ExprKind::Block { block, .. } = &cur.kind {
                        if let Some(t) = block.tail.as_deref() {
                            cur = t;
                        } else {
                            return false;
                        }
                    }
                    super::ast_util::is_bare_none_path(cur)
                        || matches!(
                            &cur.kind,
                            ExprKind::Call { callee, args }
                                if args.len() == 1
                                    && matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs, .. }
                                            if segs.last().map(String::as_str) == Some("Some")
                                    )
                        )
                };
                if then_blk.tail.as_deref().is_some_and(is_opt_branch) || is_opt_branch(ee) {
                    self.sema.core_option_gid()
                } else {
                    None
                }
            }
            ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } if parent_ty_args.is_empty() && ty_args.is_empty() && segs.len() >= 2 => self
                .sema
                .resolve_generic_enum_variant_path(segs, self.mod_id)
                .map(|(gid, _)| gid),
            _ => None,
        }
    }

    pub(super) fn find_unique_concrete_trait_target_for_method(
        &mut self,
        gid: GenericTypeId,
        mname: &str,
        required_trait: Option<TraitId>,
    ) -> Option<TypeId> {
        let eff_gid = self.sema.unwrap_generic_type_alias(gid);
        if required_trait.is_none()
            && (matches!(
                self.sema.generic_types[eff_gid.0 as usize].name.as_str(),
                "Arc" | "Rc" | "Box" | "Pin" | "Weak"
            ) || self
                .sema
                .find_generic_impl_for_type_template(gid, mname)
                .is_some()
                || (eff_gid != gid
                    && self
                        .sema
                        .find_generic_impl_for_type_template(eff_gid, mname)
                        .is_some())
                || (Some(eff_gid) == self.sema.core_vec_gid()
                    && matches!(
                        mname,
                        "len"
                            | "is_empty"
                            | "capacity"
                            | "clear"
                            | "first"
                            | "last"
                            | "get"
                            | "get_mut"
                            | "iter"
                            | "iter_mut"
                            | "as_slice"
                            | "as_mut_slice"
                            | "as_ptr"
                            | "as_mut_ptr"
                    )))
        {
            return None;
        }
        self.sema.sync_trait_impl_index();
        let cand_idxs: Vec<usize> = if let Some(req_tid) = required_trait {
            self.sema
                .trait_impls_by_trait
                .get(&req_tid)
                .cloned()
                .unwrap_or_default()
        } else {
            let mut v = self
                .sema
                .trait_impl_by_generic_target
                .get(&(eff_gid, String::from(mname)))
                .cloned()
                .unwrap_or_default();
            if eff_gid != gid
                && let Some(v2) = self
                    .sema
                    .trait_impl_by_generic_target
                    .get(&(gid, String::from(mname)))
            {
                v.extend_from_slice(v2);
            }
            if let Some((b0, _, _)) = self.sema.trait_impl_method_index.get(mname) {
                v.extend_from_slice(b0);
            }
            v
        };
        let mut unique_target: Option<TypeId> = None;
        let mut ambiguous = false;
        let mut has_generic_for_gid = false;
        for idx in cand_idxs {
            if let Some(req_tid) = required_trait {
                if self.sema.trait_impls[idx].trait_id != Some(req_tid) {
                    continue;
                }
            } else {
                let in_scope = self.sema.trait_impls[idx].trait_id.is_some_and(|tid| {
                    self.sema.modules[self.mod_id]
                        .traits
                        .values()
                        .any(|&t| t == tid)
                        || self.sema.traits[tid.0 as usize].mod_id == self.mod_id
                        || self
                            .sema
                            .core_mod_id
                            .is_some_and(|cm| self.sema.traits[tid.0 as usize].mod_id == cm)
                        || self
                            .impl_trait_id
                            .is_some_and(|itid| self.sema.collect_supertraits(itid).contains(&tid))
                });
                if !in_scope
                    || !self
                        .sema
                        .trait_impl_has_method(&self.sema.trait_impls[idx], mname)
                {
                    continue;
                }
            }
            let imp_resolved = if let Some(rt) = self.sema.trait_impls[idx].resolved_target {
                Some(rt)
            } else if self.sema.trait_impls[idx].block.generics.is_empty() {
                let target_te = self.sema.trait_impls[idx].block.target.clone();
                let imp_mod = self.sema.trait_impls[idx].mod_id;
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
            if let Some(rt) = imp_resolved {
                if self
                    .sema
                    .mono_type_origin
                    .get(&rt)
                    .is_some_and(|(og, _)| *og == gid)
                {
                    if unique_target.is_none() {
                        unique_target = Some(rt);
                    } else if unique_target != Some(rt) {
                        ambiguous = true;
                    }
                }
            } else {
                let imp_mod = self.sema.trait_impls[idx].mod_id;
                if let TypeExprKind::Path { segs, .. } =
                    &self.sema.trait_impls[idx].block.target.kind
                    && self.sema.resolve_generic_type_path(segs, imp_mod) == Some(gid)
                {
                    has_generic_for_gid = true;
                    break;
                }
            }
        }
        if !has_generic_for_gid && !ambiguous {
            unique_target
        } else {
            None
        }
    }

    /// Resolve a unique concrete specialization of `gid` implementing `required_trait`,
    /// walking one level of blanket `impl<T: SuperTrait> Trait for T` (e.g.
    /// `ciborium_io::Write` -> `std::io::Write` -> `Vec<u8>`).
    pub(super) fn find_unique_concrete_trait_target_for_bound(
        &mut self,
        gid: GenericTypeId,
        required_trait: TraitId,
        depth: usize,
    ) -> Option<TypeId> {
        if let Some(t) =
            self.find_unique_concrete_trait_target_for_method(gid, "", Some(required_trait))
        {
            return Some(t);
        }
        if depth >= 2 {
            return None;
        }
        self.sema.sync_trait_impl_index();
        let cand_idxs = self
            .sema
            .trait_impls_by_trait
            .get(&required_trait)
            .cloned()
            .unwrap_or_default();
        let mut unique_super: Option<TraitId> = None;
        for idx in cand_idxs {
            let imp = &self.sema.trait_impls[idx];
            if imp.trait_id != Some(required_trait) || imp.resolved_target.is_some() {
                continue;
            }
            let TypeExprKind::Path { segs, args } = &imp.block.target.kind else {
                continue;
            };
            if segs.len() != 1 || !args.is_empty() {
                continue;
            }
            let Some(GenericParam::Type {
                trait_bounds,
                trait_bound_args,
                ..
            }) = imp
                .block
                .generics
                .iter()
                .find(|gp| matches!(gp, GenericParam::Type { name, .. } if name == &segs[0]))
            else {
                continue;
            };
            let imp_mod = imp.mod_id;
            let bpaths: Vec<Vec<String>> = trait_bounds
                .iter()
                .cloned()
                .chain(
                    trait_bound_args
                        .iter()
                        .filter(|(_, ta)| ta.is_empty())
                        .map(|(tp, _)| tp.clone()),
                )
                .collect();
            for bp in &bpaths {
                if let Some(stid) = self.sema.resolve_trait_path(bp, imp_mod)
                    && !self.sema.traits[stid.0 as usize].decl.is_auto
                    && stid != required_trait
                {
                    if unique_super.is_some_and(|prev| prev != stid) {
                        return None;
                    }
                    unique_super = Some(stid);
                }
            }
        }
        let stid = unique_super?;
        self.find_unique_concrete_trait_target_for_bound(gid, stid, depth + 1)
    }

    pub(super) fn find_unique_concrete_trait_target_with_args(
        &mut self,
        gid: GenericTypeId,
        required_trait: TraitId,
        trait_arg_tys: &[TypeId],
    ) -> Option<TypeId> {
        self.sema.sync_trait_impl_index();
        let cand_idxs = self
            .sema
            .trait_impls_by_trait
            .get(&required_trait)
            .cloned()
            .unwrap_or_default();
        let mut unique_target: Option<TypeId> = None;
        let mut ambiguous = false;
        let mut has_generic_for_gid = false;
        for idx in cand_idxs {
            if self.sema.trait_impls[idx].trait_id != Some(required_trait) {
                continue;
            }
            let imp_resolved = if let Some(rt) = self.sema.trait_impls[idx].resolved_target {
                Some(rt)
            } else if self.sema.trait_impls[idx].block.generics.is_empty() {
                let target_te = self.sema.trait_impls[idx].block.target.clone();
                let imp_mod = self.sema.trait_impls[idx].mod_id;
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
            if let Some(rt) = imp_resolved {
                if !self
                    .sema
                    .mono_type_origin
                    .get(&rt)
                    .is_some_and(|(og, _)| *og == gid)
                {
                    continue;
                }
                if !trait_arg_tys.is_empty() {
                    let imp_mod = self.sema.trait_impls[idx].mod_id;
                    let targs: Vec<GenericArg> = self.sema.trait_impls[idx]
                        .block
                        .trait_path
                        .as_ref()
                        .map(|(_, a)| a.clone())
                        .unwrap_or_default();
                    let saved = core::mem::take(&mut self.sema.subst_stack);
                    let mut imp_arg_tys = Vec::new();
                    let mut ok = true;
                    for ga in &targs {
                        if let GenericArg::Type(te) = ga {
                            if let Ok(aty) = self.sema.resolve_type(te, imp_mod, Some(rt)) {
                                imp_arg_tys.push(aty);
                            } else {
                                ok = false;
                                break;
                            }
                        }
                    }
                    self.sema.subst_stack = saved;
                    if !ok || imp_arg_tys != trait_arg_tys {
                        continue;
                    }
                }
                if unique_target.is_none() {
                    unique_target = Some(rt);
                } else if unique_target != Some(rt) {
                    ambiguous = true;
                }
            } else {
                let imp_mod = self.sema.trait_impls[idx].mod_id;
                let block = alloc::rc::Rc::clone(&self.sema.trait_impls[idx].block);
                if let TypeExprKind::Path { segs, .. } = &block.target.kind
                    && self.sema.resolve_generic_type_path(segs, imp_mod) == Some(gid)
                {
                    let mut resolved_from_targs = None;
                    if !trait_arg_tys.is_empty()
                        && let Some((_, imp_targs)) = &block.trait_path
                    {
                        let imp_ty_args: Vec<&TypeExpr> = imp_targs
                            .iter()
                            .filter_map(|ga| match ga {
                                GenericArg::Type(te) => Some(te),
                                _ => None,
                            })
                            .collect();
                        if imp_ty_args.len() >= trait_arg_tys.len() {
                            let mut inf_t = BTreeMap::new();
                            let mut inf_c = BTreeMap::new();
                            let saved = core::mem::take(&mut self.sema.subst_stack);
                            for (ite, &aty) in imp_ty_args.iter().zip(trait_arg_tys.iter()) {
                                self.sema.unify_type_expr(
                                    ite,
                                    aty,
                                    &block.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    imp_mod,
                                    None,
                                );
                            }
                            let sub = SubstEnv {
                                types: inf_t,
                                consts: inf_c,
                                ..Default::default()
                            };
                            self.sema.subst_stack.push(sub);
                            let target_res = self.sema.resolve_type(&block.target, imp_mod, None);
                            self.sema.subst_stack = saved;
                            if let Ok(rt) = target_res
                                && self
                                    .sema
                                    .mono_type_origin
                                    .get(&rt)
                                    .is_some_and(|(og, _)| *og == gid)
                            {
                                resolved_from_targs = Some(rt);
                            }
                        }
                    }
                    if let Some(rt) = resolved_from_targs {
                        if unique_target.is_none() {
                            unique_target = Some(rt);
                        } else if unique_target != Some(rt) {
                            ambiguous = true;
                        }
                    } else {
                        has_generic_for_gid = true;
                        break;
                    }
                }
            }
        }
        if !has_generic_for_gid && !ambiguous {
            unique_target
        } else {
            None
        }
    }

    pub(super) fn infer_channel_ctor_hint(
        &mut self,
        tx_name: &str,
        rx_name: Option<&str>,
        init: &Expr,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
    ) -> Option<TypeId> {
        let ExprKind::Call { callee, .. } = &init.kind else {
            return None;
        };
        let ExprKind::Path { segs, ty_args, .. } = &callee.kind else {
            return None;
        };
        if !ty_args.is_empty() {
            return None;
        }
        let fname = segs.last()?.as_str();
        if !matches!(
            fname,
            "channel" | "sync_channel" | "oneshot" | "unbounded" | "bounded"
        ) {
            return None;
        }
        let mut msg_ty = self
            .scan_stmts_for_method_args(tx_name, &["send", "try_send"], 1, rem_stmts, tail, false)
            .and_then(|ts| ts.into_iter().next())
            .or_else(|| {
                self.infer_generic_enum_from_push_args(
                    tx_name,
                    &["send", "try_send"],
                    rem_stmts,
                    false,
                    init.span,
                )
            });
        if msg_ty.is_none()
            && let Some(rx) = rx_name
        {
            // Trace `let rx_iter = rx.into_iter()...filter_map(|e| ...(e, ...));`
            // followed by `let f = |(entry, _): (DirEntry, _)| ...; ... rx_iter...for_each(f)`.
            fn rx_iter_slot(e: &Expr, rx: &str) -> Option<Option<usize>> {
                match &e.kind {
                    ExprKind::MethodCall {
                        receiver,
                        method,
                        args,
                        ..
                    } => {
                        if method == "into_iter" && args.is_empty() && is_var_path(receiver, rx) {
                            return Some(None);
                        }
                        let base = rx_iter_slot(receiver, rx)?;
                        if matches!(method.as_str(), "par_bridge" | "filter" | "inspect") {
                            return Some(base);
                        }
                        if matches!(method.as_str(), "map" | "filter_map")
                            && args.len() == 1
                            && let ExprKind::Closure { params, body, .. } = &args[0].kind
                            && params.len() == 1
                            && let PatKind::Ident {
                                name: ename,
                                subpat: None,
                                ..
                            } = &params[0].pat.kind
                        {
                            fn find_tuple_slot(ex: &Expr, v: &str) -> Option<usize> {
                                match &ex.kind {
                                    ExprKind::Tuple(es) => {
                                        es.iter().position(|x| is_var_path(x, v))
                                    }
                                    ExprKind::MethodCall { method, args, .. }
                                        if method == "map"
                                            && args.len() == 1
                                            && let ExprKind::Closure { body, .. } =
                                                &args[0].kind =>
                                    {
                                        find_tuple_slot(body, v)
                                    }
                                    ExprKind::Block { block, .. } => {
                                        block.tail.as_deref().and_then(|t| find_tuple_slot(t, v))
                                    }
                                    _ => None,
                                }
                            }
                            if let Some(slot) = find_tuple_slot(body, ename) {
                                return Some(Some(slot));
                            }
                        }
                        None
                    }
                    _ => None,
                }
            }
            let mut rx_vars: Vec<(String, Option<usize>)> = Vec::new();
            let mut typed_closures: Vec<(String, TypeId)> = Vec::new();
            for st in rem_stmts {
                if let StmtKind::Let {
                    pat:
                        Pat {
                            kind:
                                PatKind::Ident {
                                    name: vname,
                                    subpat: None,
                                    ..
                                },
                            ..
                        },
                    init: Some(ie),
                    ..
                } = &st.kind
                {
                    if let Some(slot) = rx_iter_slot(ie, rx) {
                        rx_vars.push((vname.clone(), slot));
                    } else if let ExprKind::Closure { params, .. } = &ie.kind
                        && params.len() == 1
                        && let Some(pte) = &params[0].ty
                        && !type_expr_has_infer(pte)
                        && let Ok(pty) = self.sema.resolve_type(pte, self.mod_id, self.self_ty)
                    {
                        typed_closures.push((vname.clone(), pty));
                    }
                }
            }
            fn find_for_each_arg<'a>(rx_v: &str, e: &'a Expr) -> Option<&'a Expr> {
                match &e.kind {
                    ExprKind::MethodCall {
                        receiver,
                        method,
                        args,
                        ..
                    } => {
                        if method == "for_each" && args.len() == 1 {
                            let mut cur = receiver.as_ref();
                            while let ExprKind::MethodCall {
                                receiver: r2,
                                method: m2,
                                ..
                            } = &cur.kind
                                && matches!(m2.as_str(), "filter" | "inspect" | "par_bridge")
                            {
                                cur = r2.as_ref();
                            }
                            if is_var_path(cur, rx_v) {
                                return Some(&args[0]);
                            }
                        }
                        find_for_each_arg(rx_v, receiver)
                            .or_else(|| args.iter().find_map(|a| find_for_each_arg(rx_v, a)))
                    }
                    ExprKind::If {
                        then_blk,
                        else_expr,
                        ..
                    }
                    | ExprKind::IfLet {
                        then_blk,
                        else_expr,
                        ..
                    } => then_blk
                        .tail
                        .as_deref()
                        .and_then(|t| find_for_each_arg(rx_v, t))
                        .or_else(|| {
                            then_blk.stmts.iter().find_map(|s| match &s.kind {
                                StmtKind::Expr { expr, .. } => find_for_each_arg(rx_v, expr),
                                _ => None,
                            })
                        })
                        .or_else(|| {
                            else_expr
                                .as_deref()
                                .and_then(|el| find_for_each_arg(rx_v, el))
                        }),
                    ExprKind::Block { block, .. } => block
                        .stmts
                        .iter()
                        .find_map(|s| match &s.kind {
                            StmtKind::Expr { expr, .. } => find_for_each_arg(rx_v, expr),
                            _ => None,
                        })
                        .or_else(|| {
                            block
                                .tail
                                .as_deref()
                                .and_then(|t| find_for_each_arg(rx_v, t))
                        }),
                    _ => None,
                }
            }
            for (rv, slot_opt) in &rx_vars {
                let fe_arg = rem_stmts
                    .iter()
                    .find_map(|st| match &st.kind {
                        StmtKind::Expr { expr, .. } => find_for_each_arg(rv, expr),
                        _ => None,
                    })
                    .or_else(|| tail.and_then(|t| find_for_each_arg(rv, t)));
                if let Some(arg) = fe_arg
                    && let ExprKind::Path { segs: asegs, .. } = &arg.kind
                    && asegs.len() == 1
                    && let Some(&(_, pty)) = typed_closures.iter().find(|(n, _)| n == &asegs[0])
                {
                    let extracted = match (slot_opt, self.sema.types.get(pty)) {
                        (Some(slot), TypeKind::Tuple(tt)) => tt.elems.get(*slot).copied(),
                        (None, _) => Some(pty),
                        _ => None,
                    };
                    if extracted.is_some() {
                        msg_ty = extracted;
                        break;
                    }
                }
            }
        }
        if msg_ty.is_none()
            && let Some(rx) = rx_name
        {
            fn is_rx_await(e: &Expr, rx: &str) -> bool {
                matches!(
                    &e.kind,
                    ExprKind::Field { base, field: FieldName::Named(fnm) }
                        if fnm == "await" && is_var_path(base, rx)
                )
            }
            fn find_rx_await_expected(
                e: &Expr,
                rx: &str,
                exp: TypeId,
                this: &mut BodyChecker<'_>,
            ) -> Option<TypeId> {
                if is_rx_await(e, rx) {
                    return if let TypeKind::Enum(et) = this.sema.types.get(exp)
                        && let Some(ok_v) = et.variants.iter().find(|v| {
                            matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1
                        }) {
                        Some(ok_v.fields[0].ty)
                    } else {
                        Some(exp)
                    };
                }
                match &e.kind {
                    ExprKind::Call { callee, args } if args.len() == 1 => {
                        if let ExprKind::Path { segs, .. } = &callee.kind
                            && matches!(segs.last().map(String::as_str), Some("Ok" | "Some"))
                            && let TypeKind::Enum(et) = this.sema.types.get(exp).clone()
                            && let Some(v) = et
                                .variants
                                .iter()
                                .find(|v| v.name == *segs.last().unwrap() && v.fields.len() == 1)
                        {
                            return find_rx_await_expected(&args[0], rx, v.fields[0].ty, this);
                        }
                        None
                    }
                    ExprKind::MethodCall {
                        receiver, method, ..
                    } if matches!(
                        method.as_str(),
                        "unwrap" | "expect" | "unwrap_or" | "unwrap_or_else" | "unwrap_or_default"
                    ) =>
                    {
                        if is_rx_await(receiver, rx) {
                            return Some(exp);
                        }
                        None
                    }
                    ExprKind::Try(inner) => {
                        if is_rx_await(inner, rx) {
                            return Some(exp);
                        }
                        None
                    }
                    _ => None,
                }
            }
            if let Some(te) = tail {
                if let ExprKind::Async { body, .. } = &te.kind
                    && let Some(async_tail) = body.tail.as_deref()
                    && let Some(exp) = self.rpit_future_output
                {
                    msg_ty = find_rx_await_expected(async_tail, rx, exp, self);
                } else if let Some(exp) =
                    block_expected.or_else(|| (!self.is_inferring_ret).then_some(self.ret_ty))
                {
                    msg_ty = find_rx_await_expected(te, rx, exp, self);
                }
            }
            if msg_ty.is_none() && !self.is_inferring_ret {
                for st in rem_stmts {
                    if let StmtKind::Expr {
                        expr:
                            Expr {
                                kind: ExprKind::Return { value: Some(v) },
                                ..
                            },
                        ..
                    } = &st.kind
                        && let Some(t) = find_rx_await_expected(v, rx, self.ret_ty, self)
                    {
                        msg_ty = Some(t);
                        break;
                    }
                }
            }
            if msg_ty.is_none() {
                fn find_rx_await_match_in_expr(
                    e: &Expr,
                    rx: &str,
                    this: &mut BodyChecker<'_>,
                ) -> Option<TypeId> {
                    match &e.kind {
                        ExprKind::Match { scrutinee, arms } => {
                            if is_rx_await(scrutinee, rx) {
                                for arm in arms {
                                    if let PatKind::TupleStruct { path, elems, .. } = &arm.pat.kind
                                        && matches!(
                                            path.last().map(String::as_str),
                                            Some("Ok" | "Some")
                                        )
                                        && elems.len() == 1
                                        && let PatKind::Ident {
                                            name: bname,
                                            subpat: None,
                                            ..
                                        } = &elems[0].kind
                                        && let Some(t) =
                                            this.scan_expr_for_var_hint(bname, &arm.body)
                                        && !this.sema.types.is_unsized(t)
                                    {
                                        return Some(t);
                                    }
                                }
                            }
                            if let Some(t) = find_rx_await_match_in_expr(scrutinee, rx, this) {
                                return Some(t);
                            }
                            for arm in arms {
                                if let Some(t) = find_rx_await_match_in_expr(&arm.body, rx, this) {
                                    return Some(t);
                                }
                            }
                            None
                        }
                        ExprKind::IfLet {
                            pat,
                            scrutinee,
                            then_blk,
                            else_expr,
                        } => {
                            if is_rx_await(scrutinee, rx)
                                && let PatKind::TupleStruct { path, elems, .. } = &pat.kind
                                && matches!(path.last().map(String::as_str), Some("Ok" | "Some"))
                                && elems.len() == 1
                                && let PatKind::Ident {
                                    name: bname,
                                    subpat: None,
                                    ..
                                } = &elems[0].kind
                                && let Some(t) = this.scan_stmts_for_var_hint(
                                    bname,
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    None,
                                )
                                && !this.sema.types.is_unsized(t)
                            {
                                return Some(t);
                            }
                            find_rx_await_match_in_expr(scrutinee, rx, this)
                                .or_else(|| {
                                    find_rx_await_match_in_stmts(
                                        &then_blk.stmts,
                                        then_blk.tail.as_deref(),
                                        rx,
                                        this,
                                    )
                                })
                                .or_else(|| {
                                    else_expr
                                        .as_deref()
                                        .and_then(|el| find_rx_await_match_in_expr(el, rx, this))
                                })
                        }
                        ExprKind::If {
                            cond,
                            then_blk,
                            else_expr,
                        } => find_rx_await_match_in_expr(cond, rx, this)
                            .or_else(|| {
                                find_rx_await_match_in_stmts(
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    rx,
                                    this,
                                )
                            })
                            .or_else(|| {
                                else_expr
                                    .as_deref()
                                    .and_then(|el| find_rx_await_match_in_expr(el, rx, this))
                            }),
                        ExprKind::Block { block, .. }
                        | ExprKind::Async { body: block, .. }
                        | ExprKind::Loop { body: block, .. } => find_rx_await_match_in_stmts(
                            &block.stmts,
                            block.tail.as_deref(),
                            rx,
                            this,
                        ),
                        ExprKind::While { cond, body, .. } => {
                            find_rx_await_match_in_expr(cond, rx, this).or_else(|| {
                                find_rx_await_match_in_stmts(
                                    &body.stmts,
                                    body.tail.as_deref(),
                                    rx,
                                    this,
                                )
                            })
                        }
                        ExprKind::WhileLet {
                            scrutinee, body, ..
                        } => find_rx_await_match_in_expr(scrutinee, rx, this).or_else(|| {
                            find_rx_await_match_in_stmts(
                                &body.stmts,
                                body.tail.as_deref(),
                                rx,
                                this,
                            )
                        }),
                        ExprKind::For { iter, body, .. } => {
                            find_rx_await_match_in_expr(iter, rx, this).or_else(|| {
                                find_rx_await_match_in_stmts(
                                    &body.stmts,
                                    body.tail.as_deref(),
                                    rx,
                                    this,
                                )
                            })
                        }
                        _ => None,
                    }
                }
                fn find_rx_await_match_in_stmts(
                    stmts: &[Stmt],
                    tail: Option<&Expr>,
                    rx: &str,
                    this: &mut BodyChecker<'_>,
                ) -> Option<TypeId> {
                    for st in stmts {
                        match &st.kind {
                            StmtKind::Expr { expr, .. } => {
                                if let Some(t) = find_rx_await_match_in_expr(expr, rx, this) {
                                    return Some(t);
                                }
                            }
                            StmtKind::Let {
                                init: Some(ie),
                                else_blk,
                                ..
                            } => {
                                if let Some(t) = find_rx_await_match_in_expr(ie, rx, this) {
                                    return Some(t);
                                }
                                if let Some(eb) = else_blk
                                    && let Some(t) = find_rx_await_match_in_stmts(
                                        &eb.stmts,
                                        eb.tail.as_deref(),
                                        rx,
                                        this,
                                    )
                                {
                                    return Some(t);
                                }
                            }
                            _ => {}
                        }
                    }
                    tail.and_then(|te| find_rx_await_match_in_expr(te, rx, this))
                }
                msg_ty = find_rx_await_match_in_stmts(rem_stmts, tail, rx, self);
            }
            let eff_exp =
                block_expected.or_else(|| (!self.is_inferring_ret).then_some(self.ret_ty));
            if msg_ty.is_none()
                && let Some(rx_ty) = self.scan_stmts_for_var_hint(rx, rem_stmts, tail, eff_exp)
                && let Some((_, margs)) = self.sema.mono_type_origin.get(&rx_ty).cloned()
            {
                if let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) {
                    let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                    let tp_names: Vec<String> = tpl
                        .decl
                        .generics
                        .iter()
                        .filter_map(|gp| match gp {
                            GenericParam::Type { name, .. } => Some(name.clone()),
                            _ => None,
                        })
                        .collect();
                    let ty_margs: Vec<TypeId> = margs
                        .iter()
                        .filter_map(|ma| match ma {
                            MonoArg::Type(t) => Some(*t),
                            _ => None,
                        })
                        .collect();
                    if tp_names.len() == ty_margs.len()
                        && !tp_names.is_empty()
                        && let Some(ret_te) = &tpl.decl.ret
                    {
                        let mut inf_types = BTreeMap::new();
                        for (n, t) in tp_names.into_iter().zip(ty_margs) {
                            inf_types.insert(n, t);
                        }
                        if let Some(rt) = self.try_resolve_under(
                            ret_te,
                            tpl.mod_id,
                            None,
                            None,
                            &inf_types,
                            &BTreeMap::new(),
                        ) {
                            return Some(rt);
                        }
                    }
                }
                if margs.len() == 1
                    && let Some(&MonoArg::Type(m)) = margs.first()
                {
                    msg_ty = Some(m);
                }
            }
        }
        let eff_exp = block_expected.or_else(|| (!self.is_inferring_ret).then_some(self.ret_ty));
        if msg_ty.is_none()
            && let Some(tx_ty) = self.scan_stmts_for_var_hint(tx_name, rem_stmts, tail, eff_exp)
            && let Some((_, margs)) = self.sema.mono_type_origin.get(&tx_ty).cloned()
        {
            if let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) {
                let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                let tp_names: Vec<String> = tpl
                    .decl
                    .generics
                    .iter()
                    .filter_map(|gp| match gp {
                        GenericParam::Type { name, .. } => Some(name.clone()),
                        _ => None,
                    })
                    .collect();
                let ty_margs: Vec<TypeId> = margs
                    .iter()
                    .filter_map(|ma| match ma {
                        MonoArg::Type(t) => Some(*t),
                        _ => None,
                    })
                    .collect();
                if tp_names.len() == ty_margs.len()
                    && !tp_names.is_empty()
                    && let Some(ret_te) = &tpl.decl.ret
                {
                    let mut inf_types = BTreeMap::new();
                    for (n, t) in tp_names.into_iter().zip(ty_margs) {
                        inf_types.insert(n, t);
                    }
                    if let Some(rt) = self.try_resolve_under(
                        ret_te,
                        tpl.mod_id,
                        None,
                        None,
                        &inf_types,
                        &BTreeMap::new(),
                    ) {
                        return Some(rt);
                    }
                }
            }
            if margs.len() == 1
                && let Some(&MonoArg::Type(m)) = margs.first()
            {
                msg_ty = Some(m);
            }
        }
        if msg_ty.is_none()
            && let Some(rx) = rx_name
        {
            // Scan `for event in rx { let entry = match event { Event::Var(rec) => Entry::Var { ..., f: rec.f }, ... }; ... collector.visit_entry(entry); }`.
            fn find_rx_for_loop<'b>(
                rx: &str,
                stmts: &'b [Stmt],
                tail: Option<&'b Expr>,
            ) -> Vec<(&'b Pat, &'b Block)> {
                fn walk_expr<'b>(rx: &str, e: &'b Expr, out: &mut Vec<(&'b Pat, &'b Block)>) {
                    match &e.kind {
                        ExprKind::For {
                            pat, iter, body, ..
                        } => {
                            if is_var_path(iter, rx) {
                                out.push((pat, body));
                            }
                            walk_stmts(rx, &body.stmts, body.tail.as_deref(), out);
                        }
                        ExprKind::Match { scrutinee, arms } => {
                            walk_expr(rx, scrutinee, out);
                            for a in arms {
                                walk_expr(rx, &a.body, out);
                            }
                        }
                        ExprKind::If {
                            cond,
                            then_blk,
                            else_expr,
                        } => {
                            walk_expr(rx, cond, out);
                            walk_stmts(rx, &then_blk.stmts, then_blk.tail.as_deref(), out);
                            if let Some(el) = else_expr.as_deref() {
                                walk_expr(rx, el, out);
                            }
                        }
                        ExprKind::IfLet {
                            scrutinee,
                            then_blk,
                            else_expr,
                            ..
                        } => {
                            walk_expr(rx, scrutinee, out);
                            walk_stmts(rx, &then_blk.stmts, then_blk.tail.as_deref(), out);
                            if let Some(el) = else_expr.as_deref() {
                                walk_expr(rx, el, out);
                            }
                        }
                        ExprKind::Block { block, .. }
                        | ExprKind::Loop { body: block, .. }
                        | ExprKind::While { body: block, .. }
                        | ExprKind::WhileLet { body: block, .. } => {
                            walk_stmts(rx, &block.stmts, block.tail.as_deref(), out);
                        }
                        _ => {}
                    }
                }
                fn walk_stmts<'b>(
                    rx: &str,
                    stmts: &'b [Stmt],
                    tail: Option<&'b Expr>,
                    out: &mut Vec<(&'b Pat, &'b Block)>,
                ) {
                    for st in stmts {
                        match &st.kind {
                            StmtKind::Expr { expr, .. } => walk_expr(rx, expr, out),
                            StmtKind::Let { init, else_blk, .. } => {
                                if let Some(ie) = init {
                                    walk_expr(rx, ie, out);
                                }
                                if let Some(eb) = else_blk {
                                    walk_stmts(rx, &eb.stmts, eb.tail.as_deref(), out);
                                }
                            }
                            StmtKind::Item(_) => {}
                        }
                    }
                    if let Some(t) = tail {
                        walk_expr(rx, t, out);
                    }
                }
                let mut out = Vec::new();
                walk_stmts(rx, stmts, tail, &mut out);
                out
            }
            for (fpat, fbody) in find_rx_for_loop(rx, rem_stmts, tail) {
                let PatKind::Ident {
                    name: ev_name,
                    subpat: None,
                    ..
                } = &fpat.kind
                else {
                    continue;
                };
                for (fi, fst) in fbody.stmts.iter().enumerate() {
                    let StmtKind::Let {
                        pat:
                            Pat {
                                kind:
                                    PatKind::Ident {
                                        name: entry_var,
                                        subpat: None,
                                        ..
                                    },
                                ..
                            },
                        init:
                            Some(Expr {
                                kind: ExprKind::Match { scrutinee, arms },
                                ..
                            }),
                        ..
                    } = &fst.kind
                    else {
                        continue;
                    };
                    if !is_var_path(scrutinee, ev_name) {
                        continue;
                    }
                    let Some(entry_ty) = self.scan_stmts_for_var_hint(
                        entry_var,
                        &fbody.stmts[fi + 1..],
                        fbody.tail.as_deref(),
                        None,
                    ) else {
                        continue;
                    };
                    let TypeKind::Enum(entry_et) = self.sema.types.get(entry_ty).clone() else {
                        continue;
                    };
                    for arm in arms {
                        if let PatKind::TupleStruct {
                            path: epath,
                            elems: eelems,
                            ..
                        } = &arm.pat.kind
                            && eelems.len() == 1
                            && let PatKind::Ident {
                                name: rec_name,
                                subpat: None,
                                ..
                            } = &eelems[0].kind
                            && let Some((ev_gid, ev_vidx)) = self
                                .sema
                                .resolve_generic_enum_variant_path(epath, self.mod_id)
                            && let ExprKind::StructLit {
                                path: sl_path,
                                fields: sl_fields,
                                ..
                            } = &arm.body.kind
                            && let Some(sl_vname) = sl_path.last()
                            && let Some(entry_var_def) =
                                entry_et.variants.iter().find(|v| v.name == *sl_vname)
                        {
                            let ev_tpl = self.sema.generic_types[ev_gid.0 as usize].clone();
                            let GenericTypeKind::Enum(ev_ed) = &ev_tpl.kind else {
                                continue;
                            };
                            let Some(ev_var) = ev_ed.variants.get(ev_vidx) else {
                                continue;
                            };
                            let StructKind::Tuple(ev_tfs) = &ev_var.kind else {
                                continue;
                            };
                            let Some(rec_te) = ev_tfs.first().map(|tf| &tf.ty) else {
                                continue;
                            };
                            let TypeExprKind::Path {
                                segs: rec_segs,
                                args: rec_args,
                            } = &rec_te.kind
                            else {
                                continue;
                            };
                            let Some(rec_gid) = self
                                .sema
                                .resolve_generic_type_path(rec_segs, ev_tpl.mod_id)
                                .map(|g| self.unwrap_generic_type_alias(g))
                            else {
                                continue;
                            };
                            let rec_tpl = self.sema.generic_types[rec_gid.0 as usize].clone();
                            let GenericTypeKind::Struct(rec_sd) = &rec_tpl.kind else {
                                continue;
                            };
                            let StructKind::Named(rec_nfs) = &rec_sd.kind else {
                                continue;
                            };
                            let mut rec_inf_t = BTreeMap::new();
                            let mut rec_inf_c = BTreeMap::new();
                            for (sl_fn, sl_fe) in sl_fields {
                                if let ExprKind::Field {
                                    base,
                                    field: FieldName::Named(rec_fn),
                                } = &sl_fe.kind
                                    && is_var_path(base, rec_name)
                                    && let Some(ev_fd) =
                                        entry_var_def.fields.iter().find(|f| f.name == *sl_fn)
                                    && let Some(rec_fd) = rec_nfs.iter().find(|f| f.name == *rec_fn)
                                {
                                    self.sema.unify_type_expr(
                                        &rec_fd.ty,
                                        ev_fd.ty,
                                        &rec_tpl.generics,
                                        &mut rec_inf_t,
                                        &mut rec_inf_c,
                                        rec_tpl.mod_id,
                                        None,
                                    );
                                }
                            }
                            if !rec_inf_t.is_empty() {
                                let mut ev_inf_t = BTreeMap::new();
                                let mut ev_inf_c = BTreeMap::new();
                                for (rgp, rga) in rec_tpl.generics.iter().zip(rec_args.iter()) {
                                    if let (
                                        GenericParam::Type { name: rgn, .. },
                                        GenericArg::Type(ate),
                                    ) = (rgp, rga)
                                        && let Some(&cty) = rec_inf_t.get(rgn)
                                    {
                                        self.sema.unify_type_expr(
                                            ate,
                                            cty,
                                            &ev_tpl.generics,
                                            &mut ev_inf_t,
                                            &mut ev_inf_c,
                                            ev_tpl.mod_id,
                                            None,
                                        );
                                    }
                                }
                                if let Ok((_, ev_margs)) = self.finalize_generic_bindings(
                                    &ev_tpl.name,
                                    &ev_tpl.generics,
                                    &ev_inf_t,
                                    &ev_inf_c,
                                    ev_tpl.mod_id,
                                    init.span,
                                ) && let Ok(ev_ty) = self
                                    .sema
                                    .instantiate_generic_type_mono(ev_gid, ev_margs, init.span)
                                {
                                    msg_ty = Some(ev_ty);
                                    break;
                                }
                            }
                        }
                    }
                    if msg_ty.is_some() {
                        break;
                    }
                }
                if msg_ty.is_some() {
                    break;
                }
            }
        }
        let msg_ty = msg_ty?;
        if let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) {
            let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
            if let Some(ret_te) = &tpl.decl.ret
                && let Some(tp_name) = tpl.decl.generics.iter().find_map(|gp| match gp {
                    GenericParam::Type { name, .. } => Some(name.clone()),
                    _ => None,
                })
            {
                let mut inf_types = BTreeMap::new();
                inf_types.insert(tp_name, msg_ty);
                if let Some(rt) = self.try_resolve_under(
                    ret_te,
                    tpl.mod_id,
                    None,
                    None,
                    &inf_types,
                    &BTreeMap::new(),
                ) {
                    return Some(rt);
                }
            }
            return None;
        }
        let ts = [msg_ty];
        let sender_name = if fname == "sync_channel" {
            "SyncSender"
        } else {
            "Sender"
        };
        let tx_gid = self.sema.resolve_generic_type_path(
            &[
                String::new(),
                String::from("core"),
                String::from("sync"),
                String::from("mpsc"),
                String::from(sender_name),
            ],
            self.mod_id,
        )?;
        let rx_gid = self.sema.resolve_generic_type_path(
            &[
                String::new(),
                String::from("core"),
                String::from("sync"),
                String::from("mpsc"),
                String::from("Receiver"),
            ],
            self.mod_id,
        )?;
        let tx_ty = self
            .sema
            .instantiate_generic_type_mono(tx_gid, vec![MonoArg::Type(ts[0])], init.span)
            .ok()?;
        let rx_ty = self
            .sema
            .instantiate_generic_type_mono(rx_gid, vec![MonoArg::Type(ts[0])], init.span)
            .ok()?;
        Some(self.sema.types.intern_tuple(vec![tx_ty, rx_ty]))
    }

    pub(super) fn infer_uninit_pat_ty(
        &mut self,
        pat: &Pat,
        rem: &[Stmt],
        tail: Option<&Expr>,
        expected: Option<TypeId>,
    ) -> Option<TypeId> {
        match &pat.kind {
            PatKind::Ident {
                name, subpat: None, ..
            } => self
                .infer_direct_concrete_assign(name, rem, tail)
                .filter(|&t| !self.sema.types.is_unsized(t))
                .or_else(|| {
                    fn find_assigned_ctor_gid(
                        this: &BodyChecker<'_>,
                        var: &str,
                        e: &Expr,
                    ) -> Option<GenericTypeId> {
                        match &e.kind {
                            ExprKind::Assign { lhs, rhs } if is_var_path(lhs, var) => {
                                this.extract_unannotated_ctor_gid(rhs)
                            }
                            ExprKind::Block { block, .. } => {
                                for s in &block.stmts {
                                    if let Some(g) = find_assigned_ctor_gid_stmt(this, var, s) {
                                        return Some(g);
                                    }
                                }
                                block
                                    .tail
                                    .as_deref()
                                    .and_then(|t| find_assigned_ctor_gid(this, var, t))
                            }
                            ExprKind::If {
                                then_blk,
                                else_expr,
                                ..
                            }
                            | ExprKind::IfLet {
                                then_blk,
                                else_expr,
                                ..
                            } => then_blk
                                .stmts
                                .iter()
                                .find_map(|s| find_assigned_ctor_gid_stmt(this, var, s))
                                .or_else(|| {
                                    then_blk
                                        .tail
                                        .as_deref()
                                        .and_then(|t| find_assigned_ctor_gid(this, var, t))
                                })
                                .or_else(|| {
                                    else_expr
                                        .as_deref()
                                        .and_then(|el| find_assigned_ctor_gid(this, var, el))
                                }),
                            ExprKind::Match { arms, .. } => arms
                                .iter()
                                .find_map(|a| find_assigned_ctor_gid(this, var, &a.body)),
                            _ => None,
                        }
                    }
                    fn find_assigned_ctor_gid_stmt(
                        this: &BodyChecker<'_>,
                        var: &str,
                        st: &Stmt,
                    ) -> Option<GenericTypeId> {
                        match &st.kind {
                            StmtKind::Expr { expr, .. } => find_assigned_ctor_gid(this, var, expr),
                            StmtKind::Let { init: Some(ie), .. } => {
                                find_assigned_ctor_gid(this, var, ie)
                            }
                            _ => None,
                        }
                    }
                    let prev_tgid = self.hint_target_gid;
                    if self.hint_target_gid.is_none() {
                        let found_gid = rem
                            .iter()
                            .find_map(|s| find_assigned_ctor_gid_stmt(self, name, s))
                            .or_else(|| tail.and_then(|t| find_assigned_ctor_gid(self, name, t)));
                        if found_gid.is_some() {
                            self.hint_target_gid = found_gid;
                        }
                    }
                    let res = self
                        .infer_local_hint(name, rem, tail, expected)
                        .filter(|&t| !self.sema.types.is_unsized(t));
                    self.hint_target_gid = prev_tgid;
                    res
                })
                .or_else(|| {
                    self.infer_untyped_assign_fallback(name, rem, tail)
                        .filter(|&t| !self.sema.types.is_unsized(t))
                }),
            PatKind::Or(pats) => pats
                .iter()
                .find_map(|p| self.infer_uninit_pat_ty(p, rem, tail, expected)),
            PatKind::Path(segs) => self
                .sema
                .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                .map(|(et, _)| et)
                .or_else(|| self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)),
            PatKind::Tuple { elems, .. } => {
                if elems.is_empty() {
                    return Some(TY_UNIT);
                }
                let env_mark = self.hint_env.len();
                let mut resolved: Vec<Option<TypeId>> = vec![None; elems.len()];
                for _ in 0..elems.len() {
                    let mut progress = false;
                    for (i, p) in elems.iter().enumerate() {
                        if resolved[i].is_some() {
                            continue;
                        }
                        if let Some(ty) = self.infer_uninit_pat_ty(p, rem, tail, expected) {
                            resolved[i] = Some(ty);
                            if let PatKind::Ident {
                                name, subpat: None, ..
                            } = &p.kind
                            {
                                self.hint_env.push((name.clone(), Some(ty)));
                            }
                            progress = true;
                        }
                    }
                    if !progress || resolved.iter().all(Option::is_some) {
                        break;
                    }
                }
                self.hint_env.truncate(env_mark);
                let tys: Option<Vec<TypeId>> = resolved.into_iter().collect();
                Some(self.sema.types.intern_tuple(tys?))
            }
            PatKind::Wildcard => Some(TY_UNIT),
            PatKind::Struct { path, .. } | PatKind::TupleStruct { path, .. } => {
                self.sema.resolve_type_path(path, self.mod_id, self.self_ty)
            }
            _ => None,
        }
    }

    pub(super) fn scan_destr_assign_hint(
        &mut self,
        lhs: &Expr,
        rhs: &Expr,
        name: &str,
        allow_untyped_default: bool,
    ) -> Option<TypeId> {
        let infer_rhs = |this: &mut Self, e: &Expr| -> Option<TypeId> {
            let some_untyped = super::infer_scan::is_some_untyped_num(e);
            let vec_untyped = match &e.kind {
                ExprKind::Block { block, .. }
                    if block.tail.as_deref().is_some_and(|t| {
                        is_var_path(t, "__vec_buf")
                            || is_var_path(t, "__vec_lit")
                            || is_var_path(t, "__v")
                    }) =>
                {
                    block.stmts.iter().any(|st| match &st.kind {
                        StmtKind::Let {
                            pat,
                            init: Some(ie),
                            ..
                        } if pat_binds_name(pat, "__vec_val") => {
                            is_untyped_int_expr(ie) || is_untyped_float_expr(ie)
                        }
                        StmtKind::Expr { expr, .. } => match &expr.kind {
                            ExprKind::MethodCall { method, args, .. }
                                if method == "push" && args.len() == 1 =>
                            {
                                is_untyped_int_expr(&args[0]) || is_untyped_float_expr(&args[0])
                            }
                            ExprKind::If { then_blk, .. } => then_blk.stmts.iter().any(|ist| {
                                matches!(
                                    &ist.kind,
                                    StmtKind::Let { pat, init: Some(ie), .. }
                                        if pat_binds_name(pat, "__vec_val")
                                            && (is_untyped_int_expr(ie)
                                                || is_untyped_float_expr(ie))
                                )
                            }),
                            _ => false,
                        },
                        _ => false,
                    })
                }
                _ => false,
            };
            if !is_untyped_int_expr(e)
                && !is_untyped_float_expr(e)
                && !some_untyped
                && !vec_untyped
                && let Some(t) = this.quick_infer_expr_ty(e)
            {
                return Some(t);
            }
            if allow_untyped_default {
                if (some_untyped || vec_untyped)
                    && let Some(t) = this.quick_infer_expr_ty(e)
                {
                    return Some(t);
                }
                if is_untyped_int_expr(e) {
                    return Some(TY_I32);
                }
                if is_untyped_float_expr(e) {
                    return Some(TY_F64);
                }
            }
            None
        };
        if is_var_path(lhs, name) {
            return infer_rhs(self, rhs);
        }
        match (&lhs.kind, &rhs.kind) {
            (ExprKind::Tuple(ls), ExprKind::Tuple(rs)) => {
                let n = rs.len();
                let dot_pos = ls.iter().position(is_dotdot_expr);
                let (prefix, suffix) = match dot_pos {
                    Some(p) => (&ls[..p], &ls[p + 1..]),
                    None => (&ls[..], &[][..]),
                };
                if prefix.len() + suffix.len() <= n {
                    for (l, r) in prefix.iter().zip(rs.iter()) {
                        if let Some(t) =
                            self.scan_destr_assign_hint(l, r, name, allow_untyped_default)
                        {
                            return Some(t);
                        }
                    }
                    let suf_start = n - suffix.len();
                    for (j, l) in suffix.iter().enumerate() {
                        if let Some(t) = self.scan_destr_assign_hint(
                            l,
                            &rs[suf_start + j],
                            name,
                            allow_untyped_default,
                        ) {
                            return Some(t);
                        }
                    }
                }
                None
            }
            (ExprKind::Array(ls), ExprKind::Array(rs)) => {
                let n = rs.len();
                let dot_pos = ls.iter().position(is_dotdot_expr);
                let (prefix, suffix) = match dot_pos {
                    Some(p) => (&ls[..p], &ls[p + 1..]),
                    None => (&ls[..], &[][..]),
                };
                if prefix.len() + suffix.len() <= n {
                    for (l, r) in prefix.iter().zip(rs.iter()) {
                        if let Some(t) =
                            self.scan_destr_assign_hint(l, r, name, allow_untyped_default)
                        {
                            return Some(t);
                        }
                    }
                    let suf_start = n - suffix.len();
                    for (j, l) in suffix.iter().enumerate() {
                        if let Some(t) = self.scan_destr_assign_hint(
                            l,
                            &rs[suf_start + j],
                            name,
                            allow_untyped_default,
                        ) {
                            return Some(t);
                        }
                    }
                }
                None
            }
            (ExprKind::Array(ls), ExprKind::ArrayRepeat { value, .. }) => {
                for l in ls {
                    if !is_dotdot_expr(l)
                        && let Some(t) =
                            self.scan_destr_assign_hint(l, value, name, allow_untyped_default)
                    {
                        return Some(t);
                    }
                }
                None
            }
            (ExprKind::Array(ls), _) => {
                if let Some(rt) = infer_rhs(self, rhs) {
                    let elem_ty = match self.sema.types.get(rt) {
                        TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => Some(*elem),
                        _ => None,
                    };
                    if let Some(et) = elem_ty {
                        for l in ls {
                            if !is_dotdot_expr(l)
                                && let Some(t) = self.unwrap_var_use(l, name, et)
                            {
                                return Some(t);
                            }
                        }
                    }
                }
                None
            }
            (
                ExprKind::StructLit {
                    path: lpath,
                    fields: lfields,
                    ..
                },
                _,
            ) => {
                if let ExprKind::StructLit {
                    fields: rfields, ..
                } = &rhs.kind
                {
                    for (lname, lexpr) in lfields {
                        if let Some((_, rexpr)) = rfields.iter().find(|(rn, _)| rn == lname)
                            && let Some(t) = self.scan_destr_assign_hint(
                                lexpr,
                                rexpr,
                                name,
                                allow_untyped_default,
                            )
                        {
                            return Some(t);
                        }
                    }
                }
                if let Some(st_ty) = self
                    .sema
                    .resolve_type_path(lpath, self.mod_id, self.self_ty)
                    && let TypeKind::Struct(st) = self.sema.types.get(st_ty).clone()
                {
                    for (lname, lexpr) in lfields {
                        if let Some(fi) = st.fields.iter().find(|f| f.name == *lname)
                            && let Some(t) = self.scan_destr_lhs_against_ty(lexpr, fi.ty, name)
                        {
                            return Some(t);
                        }
                    }
                }
                None
            }
            (
                ExprKind::Call {
                    callee: lcallee,
                    args: largs,
                },
                _,
            ) => {
                if let ExprKind::Call { args: rargs, .. } = &rhs.kind {
                    let n = rargs.len();
                    let dot_pos = largs.iter().position(is_dotdot_expr);
                    let (prefix, suffix) = match dot_pos {
                        Some(p) => (&largs[..p], &largs[p + 1..]),
                        None => (&largs[..], &[][..]),
                    };
                    if prefix.len() + suffix.len() <= n {
                        for (l, r) in prefix.iter().zip(rargs.iter()) {
                            if let Some(t) =
                                self.scan_destr_assign_hint(l, r, name, allow_untyped_default)
                            {
                                return Some(t);
                            }
                        }
                        let suf_start = n - suffix.len();
                        for (j, l) in suffix.iter().enumerate() {
                            if let Some(t) = self.scan_destr_assign_hint(
                                l,
                                &rargs[suf_start + j],
                                name,
                                allow_untyped_default,
                            ) {
                                return Some(t);
                            }
                        }
                    }
                }
                if let ExprKind::Path { segs, .. } = &lcallee.kind {
                    if let Some(st_ty) =
                        self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                    {
                        return self.scan_destr_lhs_against_ty(lhs, st_ty, name);
                    }
                    if let Some((et_ty, _)) =
                        self.sema
                            .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                    {
                        return self.scan_destr_lhs_against_ty(lhs, et_ty, name);
                    }
                }
                None
            }
            _ => {
                if let Some(rty) = self.quick_infer_expr_ty(rhs) {
                    return self.scan_destr_lhs_against_ty(lhs, rty, name);
                }
                None
            }
        }
    }

    fn scan_destr_lhs_against_ty(&mut self, lhs: &Expr, ty: TypeId, name: &str) -> Option<TypeId> {
        if is_var_path(lhs, name) {
            return Some(ty);
        }
        match (&lhs.kind, self.sema.types.get(ty).clone()) {
            (ExprKind::Tuple(ls), TypeKind::Tuple(tt)) => {
                let n = tt.elems.len();
                let dot_pos = ls.iter().position(is_dotdot_expr);
                let (prefix, suffix) = match dot_pos {
                    Some(p) => (&ls[..p], &ls[p + 1..]),
                    None => (&ls[..], &[][..]),
                };
                if prefix.len() + suffix.len() <= n {
                    for (i, l) in prefix.iter().enumerate() {
                        if let Some(t) = self.scan_destr_lhs_against_ty(l, tt.elems[i], name) {
                            return Some(t);
                        }
                    }
                    let suf_start = n - suffix.len();
                    for (j, l) in suffix.iter().enumerate() {
                        if let Some(t) =
                            self.scan_destr_lhs_against_ty(l, tt.elems[suf_start + j], name)
                        {
                            return Some(t);
                        }
                    }
                }
                None
            }
            (ExprKind::Array(ls), TypeKind::Array { elem, .. }) => {
                for l in ls {
                    if !is_dotdot_expr(l)
                        && let Some(t) = self.scan_destr_lhs_against_ty(l, elem, name)
                    {
                        return Some(t);
                    }
                }
                None
            }
            (ExprKind::StructLit { fields, .. }, TypeKind::Struct(st)) => {
                for (fname, fexpr) in fields {
                    if let Some(fi) = st.fields.iter().find(|f| f.name == *fname)
                        && let Some(t) = self.scan_destr_lhs_against_ty(fexpr, fi.ty, name)
                    {
                        return Some(t);
                    }
                }
                None
            }
            (ExprKind::Call { args, .. }, TypeKind::Struct(st)) => {
                let n = st.fields.len();
                let dot_pos = args.iter().position(is_dotdot_expr);
                let (prefix, suffix) = match dot_pos {
                    Some(p) => (&args[..p], &args[p + 1..]),
                    None => (&args[..], &[][..]),
                };
                if prefix.len() + suffix.len() <= n {
                    for (i, a) in prefix.iter().enumerate() {
                        if let Some(t) = self.scan_destr_lhs_against_ty(a, st.fields[i].ty, name) {
                            return Some(t);
                        }
                    }
                    let suf_start = n - suffix.len();
                    for (j, a) in suffix.iter().enumerate() {
                        if let Some(t) =
                            self.scan_destr_lhs_against_ty(a, st.fields[suf_start + j].ty, name)
                        {
                            return Some(t);
                        }
                    }
                }
                None
            }
            (ExprKind::Call { callee, args }, TypeKind::Enum(et)) => {
                let vname = match &callee.kind {
                    ExprKind::Path { segs, .. } => segs.last().map(String::as_str).unwrap_or(""),
                    _ => "",
                };
                if let Some(var) = et.variants.iter().find(|v| v.name == vname) {
                    let n = var.fields.len();
                    let dot_pos = args.iter().position(is_dotdot_expr);
                    let (prefix, suffix) = match dot_pos {
                        Some(p) => (&args[..p], &args[p + 1..]),
                        None => (&args[..], &[][..]),
                    };
                    if prefix.len() + suffix.len() <= n {
                        for (i, a) in prefix.iter().enumerate() {
                            if let Some(t) =
                                self.scan_destr_lhs_against_ty(a, var.fields[i].ty, name)
                            {
                                return Some(t);
                            }
                        }
                        let suf_start = n - suffix.len();
                        for (j, a) in suffix.iter().enumerate() {
                            if let Some(t) = self.scan_destr_lhs_against_ty(
                                a,
                                var.fields[suf_start + j].ty,
                                name,
                            ) {
                                return Some(t);
                            }
                        }
                    }
                }
                None
            }
            _ => None,
        }
    }

    fn infer_direct_concrete_assign(
        &mut self,
        name: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        let env_mark = self.hint_env.len();
        let mut found = None;
        for st in stmts {
            match &st.kind {
                StmtKind::Expr { expr, .. } => {
                    if let Some(t) = self.scan_expr_direct_concrete_assign(name, expr) {
                        found = Some(t);
                        break;
                    }
                }
                StmtKind::Let { pat, ty, init, .. } => {
                    if let Some(ie) = init
                        && let Some(t) = self.scan_expr_direct_concrete_assign(name, ie)
                    {
                        found = Some(t);
                        break;
                    }
                    if pat_binds_name(pat, name) {
                        self.hint_env.truncate(env_mark);
                        return None;
                    }
                    let bty = ty
                        .as_ref()
                        .filter(|te| !type_expr_has_infer(te))
                        .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok())
                        .or_else(|| init.as_ref().and_then(|ie| self.quick_infer_expr_ty(ie)));
                    if let Some(bt) = bty {
                        self.push_pat_hint_bindings(pat, bt, name);
                    } else {
                        self.push_pat_shadow_none(pat, name);
                    }
                }
                StmtKind::Item(_) => {}
            }
        }
        let res =
            found.or_else(|| tail.and_then(|e| self.scan_expr_direct_concrete_assign(name, e)));
        self.hint_env.truncate(env_mark);
        res
    }

    fn scan_expr_direct_concrete_assign(&mut self, name: &str, expr: &Expr) -> Option<TypeId> {
        match &expr.kind {
            ExprKind::Assign { lhs, rhs } if is_var_path(lhs, name) => {
                if !is_untyped_int_expr(rhs)
                    && !is_untyped_float_expr(rhs)
                    && !super::expr_needs_inference_hint(rhs)
                    && !self.expr_has_unbound_generic_ret(rhs)
                    && let Some(t) = self.quick_infer_expr_ty(rhs)
                {
                    return Some(t);
                }
                None
            }
            ExprKind::Block { block, .. }
            | ExprKind::TryBlock { body: block, .. }
            | ExprKind::Loop { body: block, .. }
            | ExprKind::While { body: block, .. }
            | ExprKind::WhileLet { body: block, .. } => {
                self.infer_direct_concrete_assign(name, &block.stmts, block.tail.as_deref())
            }
            ExprKind::For {
                pat, iter, body, ..
            } => {
                let mark = self.hint_env.len();
                if let Some(ity) = self.infer_for_iter_elem_ty(iter, false) {
                    self.push_pat_hint_bindings(pat, ity, name);
                } else {
                    self.push_pat_shadow_none(pat, name);
                }
                let res =
                    self.infer_direct_concrete_assign(name, &body.stmts, body.tail.as_deref());
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => self
                .scan_expr_direct_concrete_assign(name, cond)
                .or_else(|| {
                    let mark = self.hint_env.len();
                    self.push_cond_let_bindings(cond, name);
                    let res = self.infer_direct_concrete_assign(
                        name,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                    );
                    self.hint_env.truncate(mark);
                    res
                })
                .or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_direct_concrete_assign(name, e))
                }),
            ExprKind::IfLet {
                pat,
                scrutinee,
                then_blk,
                else_expr,
            } => self
                .scan_expr_direct_concrete_assign(name, scrutinee)
                .or_else(|| {
                    let mark = self.hint_env.len();
                    if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                        self.push_pat_hint_bindings(pat, sty, name);
                    } else {
                        self.push_pat_shadow_none(pat, name);
                    }
                    let res = self.infer_direct_concrete_assign(
                        name,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                    );
                    self.hint_env.truncate(mark);
                    res
                })
                .or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_direct_concrete_assign(name, e))
                }),
            ExprKind::Match { scrutinee, arms } => self
                .scan_expr_direct_concrete_assign(name, scrutinee)
                .or_else(|| {
                    let sty = self.quick_infer_expr_ty(scrutinee);
                    arms.iter().find_map(|a| {
                        let mark = self.hint_env.len();
                        if let Some(st) = sty {
                            self.push_pat_hint_bindings(&a.pat, st, name);
                        } else {
                            self.push_pat_shadow_none(&a.pat, name);
                        }
                        let res = self.scan_expr_direct_concrete_assign(name, &a.body);
                        self.hint_env.truncate(mark);
                        res
                    })
                }),
            _ => None,
        }
    }

    fn infer_untyped_assign_fallback(
        &mut self,
        name: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        for st in stmts {
            match &st.kind {
                StmtKind::Expr { expr, .. } => {
                    if let Some(t) = self.scan_expr_untyped_assign(name, expr) {
                        return Some(t);
                    }
                }
                StmtKind::Let { pat, init, .. } => {
                    if let Some(ie) = init
                        && let Some(t) = self.scan_expr_untyped_assign(name, ie)
                    {
                        return Some(t);
                    }
                    if pat_binds_name(pat, name) {
                        return None;
                    }
                }
                StmtKind::Item(_) => {}
            }
        }
        tail.and_then(|e| self.scan_expr_untyped_assign(name, e))
    }

    fn scan_expr_untyped_assign(&mut self, name: &str, expr: &Expr) -> Option<TypeId> {
        match &expr.kind {
            ExprKind::Assign { lhs, rhs } => {
                if is_var_path(lhs, name) {
                    if is_untyped_int_expr(rhs) {
                        return Some(TY_I32);
                    } else if is_untyped_float_expr(rhs) {
                        return Some(TY_F64);
                    }
                }
                self.scan_destr_assign_hint(lhs, rhs, name, true)
            }
            ExprKind::Block { block, .. } => {
                self.infer_untyped_assign_fallback(name, &block.stmts, block.tail.as_deref())
            }
            ExprKind::If {
                then_blk,
                else_expr,
                ..
            } => self
                .infer_untyped_assign_fallback(name, &then_blk.stmts, then_blk.tail.as_deref())
                .or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_untyped_assign(name, e))
                }),
            ExprKind::Match { arms, .. } => arms
                .iter()
                .find_map(|a| self.scan_expr_untyped_assign(name, &a.body)),
            _ => None,
        }
    }

    pub(super) fn infer_let_scrutinee_hint(
        &mut self,
        pat: &Pat,
        scrutinee: &Expr,
        body: &Block,
        block_expected: Option<TypeId>,
    ) -> Option<TypeId> {
        fn expr_has_nested_infer_turbofish(e: &Expr) -> bool {
            match &e.kind {
                ExprKind::Path {
                    parent_ty_args,
                    ty_args,
                    ..
                } => {
                    parent_ty_args.iter().any(|ga| {
                        matches!(ga, GenericArg::Type(t) if super::ast_util::type_expr_has_infer(t))
                    }) || ty_args.iter().any(|ga| {
                        matches!(ga, GenericArg::Type(t) if super::ast_util::type_expr_has_infer(t))
                    })
                }
                ExprKind::Call { callee, args } => {
                    expr_has_nested_infer_turbofish(callee)
                        || args.iter().any(expr_has_nested_infer_turbofish)
                }
                ExprKind::MethodCall {
                    receiver,
                    ty_args,
                    args,
                    ..
                } => {
                    ty_args.iter().any(|ga| {
                        matches!(ga, GenericArg::Type(t) if super::ast_util::type_expr_has_infer(t))
                    }) || expr_has_nested_infer_turbofish(receiver)
                        || args.iter().any(expr_has_nested_infer_turbofish)
                }
                ExprKind::Try(inner) => expr_has_nested_infer_turbofish(inner),
                _ => false,
            }
        }
        let is_some_untyped = matches!(
            &scrutinee.kind,
            ExprKind::Call { callee, args }
                if args.len() == 1
                    && (super::is_untyped_int_expr(&args[0])
                        || super::ast_util::is_untyped_num_lit(&args[0])
                        || is_untyped_float_expr(&args[0]))
                    && matches!(
                        &callee.kind,
                        ExprKind::Path { segs, parent_ty_args, ty_args }
                            if parent_ty_args.is_empty()
                                && ty_args.is_empty()
                                && segs.last().map(String::as_str) == Some("Some")
                    )
        );
        if !self.expr_has_unbound_generic_ret(scrutinee)
            && !expr_has_nested_infer_turbofish(scrutinee)
            && !super::ast_util::is_bare_none_path(scrutinee)
            && !is_some_untyped
        {
            return None;
        }
        if let PatKind::TupleStruct { path, elems, .. } = &pat.kind
            && path.last().map(String::as_str) == Some("Some")
            && elems.len() == 1
        {
            if let PatKind::Ident {
                name, subpat: None, ..
            } = &elems[0].kind
                && let Some(h) =
                    self.infer_local_hint(name, &body.stmts, body.tail.as_deref(), block_expected)
                && !self.sema.types.is_unsized(h)
                && let Some(opt_gid) = self.sema.core_option_gid()
                && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(h)],
                    scrutinee.span,
                )
            {
                return Some(ot);
            }
            if let PatKind::Ref { mutable, inner } = &elems[0].kind
                && let PatKind::Ident {
                    name, subpat: None, ..
                } = &inner.kind
                && let Some(h) =
                    self.infer_local_hint(name, &body.stmts, body.tail.as_deref(), block_expected)
                && !self.sema.types.is_unsized(h)
                && let Some(opt_gid) = self.sema.core_option_gid()
            {
                let ref_h = self.sema.types.intern_ref(*mutable, h);
                if let Ok(ot) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(ref_h)],
                    scrutinee.span,
                ) {
                    return Some(ot);
                }
            }
            if let PatKind::TupleStruct {
                path: ipath,
                elems: ielems,
                ..
            } = &elems[0].kind
                && ipath.last().map(String::as_str) == Some("Ok")
                && ielems.len() == 1
                && let PatKind::Ident {
                    name, subpat: None, ..
                } = &ielems[0].kind
                && let Some(h) =
                    self.infer_local_hint(name, &body.stmts, body.tail.as_deref(), block_expected)
                && !self.sema.types.is_unsized(h)
                && let Some(fs_tid) = self.sema.core_trait_id("str", "FromStr")
                && let Some(err_ty) = self.sema.resolve_assoc_type(h, Some(fs_tid), "Err")
                && let Some(res_gid) = self.sema.core_result_gid()
                && let Some(opt_gid) = self.sema.core_option_gid()
                && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(h), MonoArg::Type(err_ty)],
                    scrutinee.span,
                )
                && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(rt)],
                    scrutinee.span,
                )
            {
                return Some(ot);
            }
        }
        if let PatKind::TupleStruct { path, elems, .. } = &pat.kind
            && path.last().map(String::as_str) == Some("Ok")
            && elems.len() == 1
            && let PatKind::Ident {
                name, subpat: None, ..
            } = &elems[0].kind
            && let Some(rt) = self.infer_generic_slice_method_ret_from_for_body(
                scrutinee,
                name,
                &body.stmts,
                body.tail.as_deref(),
            )
        {
            return Some(rt);
        }
        if let PatKind::Ident { name, .. } = &pat.kind
            && let Some(h) =
                self.infer_local_hint(name, &body.stmts, body.tail.as_deref(), block_expected)
        {
            return Some(h);
        }
        if let PatKind::Tuple {
            elems: pelems,
            rest_pos: None,
        } = &pat.kind
            && !pelems.is_empty()
        {
            if let ExprKind::Tuple(eelems) = &scrutinee.kind
                && eelems.len() == pelems.len()
            {
                let mut res_tys = Vec::with_capacity(pelems.len());
                let mut all_ok = true;
                for (pe, ee) in pelems.iter().zip(eelems.iter()) {
                    let et = self
                        .infer_let_scrutinee_hint(pe, ee, body, block_expected)
                        .or_else(|| self.quick_infer_expr_ty(ee));
                    if let Some(t) = et {
                        res_tys.push(t);
                    } else {
                        all_ok = false;
                        break;
                    }
                }
                if all_ok {
                    return Some(self.sema.types.intern_tuple(res_tys));
                }
            }
            if let ExprKind::Call { callee, args } = &scrutinee.kind
                && let ExprKind::Path { segs, .. } = &callee.kind
                && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
            {
                let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                if let Some(ret_te) = &tpl.decl.ret
                    && let TypeExprKind::Tuple(ret_tup) = &ret_te.kind
                    && ret_tup.len() == pelems.len()
                {
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    for (p, a) in tpl.decl.params.iter().zip(args.iter()) {
                        if let FnParam::Typed { ty: pte, .. } = p
                            && !matches!(a.kind, ExprKind::Closure { .. })
                            && let Some(aty) = self.quick_infer_expr_ty(a)
                        {
                            self.sema.unify_type_expr(
                                pte,
                                aty,
                                &tpl.decl.generics,
                                &mut inf_t,
                                &mut inf_c,
                                tpl.mod_id,
                                None,
                            );
                        }
                    }
                    for (pe, rte) in pelems.iter().zip(ret_tup.iter()) {
                        if let PatKind::Ident {
                            name, subpat: None, ..
                        } = &pe.kind
                            && let Some(h) = self.infer_local_hint(
                                name,
                                &body.stmts,
                                body.tail.as_deref(),
                                block_expected,
                            )
                        {
                            self.sema.unify_type_expr(
                                rte,
                                h,
                                &tpl.decl.generics,
                                &mut inf_t,
                                &mut inf_c,
                                tpl.mod_id,
                                None,
                            );
                        }
                    }
                    if (!inf_t.is_empty() || !inf_c.is_empty())
                        && let Some(rt) =
                            self.try_resolve_under(ret_te, tpl.mod_id, None, None, &inf_t, &inf_c)
                    {
                        return Some(rt);
                    }
                }
            }
            return None;
        }
        let PatKind::TupleStruct { path, elems, .. } = &pat.kind else {
            return None;
        };
        if elems.len() != 1 {
            return None;
        }
        let inner_ty = match &elems[0].kind {
            PatKind::Ident {
                name, subpat: None, ..
            } => self
                .infer_local_hint(name, &body.stmts, body.tail.as_deref(), block_expected)
                .or_else(|| self.infer_dyn_trait_let_binding_hint(name, scrutinee, body))
                .or_else(|| {
                    let segs = core::slice::from_ref(name);
                    self.sema
                        .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                        .map(|(ety, _)| ety)
                        .or_else(|| self.sema.resolve_type_path(segs, self.mod_id, self.self_ty))
                })?,
            PatKind::TupleStruct { path: ipath, .. } | PatKind::Struct { path: ipath, .. } => self
                .sema
                .resolve_enum_variant_path(ipath, self.mod_id, self.self_ty)
                .map(|(ety, _)| ety)
                .or_else(|| {
                    self.sema
                        .resolve_type_path(ipath, self.mod_id, self.self_ty)
                })?,
            PatKind::Path(ipath) => self
                .sema
                .resolve_enum_variant_path(ipath, self.mod_id, self.self_ty)
                .map(|(ety, _)| ety)
                .or_else(|| {
                    self.sema
                        .resolve_type_path(ipath, self.mod_id, self.self_ty)
                })?,
            PatKind::Tuple { elems: telems, .. } if !telems.is_empty() => {
                let mut elem_tys = Vec::with_capacity(telems.len());
                for te in telems {
                    let ty = match &te.kind {
                        PatKind::Ident {
                            name, subpat: None, ..
                        } => self
                            .infer_local_hint(
                                name,
                                &body.stmts,
                                body.tail.as_deref(),
                                block_expected,
                            )
                            .or_else(|| {
                                let segs = core::slice::from_ref(name);
                                self.sema
                                    .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                                    .map(|(ety, _)| ety)
                                    .or_else(|| {
                                        self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                                    })
                            })?,
                        PatKind::Path(ipath)
                        | PatKind::TupleStruct { path: ipath, .. }
                        | PatKind::Struct { path: ipath, .. } => self
                            .sema
                            .resolve_enum_variant_path(ipath, self.mod_id, self.self_ty)
                            .map(|(ety, _)| ety)
                            .or_else(|| {
                                self.sema
                                    .resolve_type_path(ipath, self.mod_id, self.self_ty)
                            })?,
                        _ => return None,
                    };
                    elem_tys.push(ty);
                }
                self.sema.types.intern_tuple(elem_tys)
            }
            _ => return None,
        };
        if self.sema.types.is_unsized(inner_ty) {
            return None;
        }
        match path.last().map(String::as_str) {
            Some("Ok") => {
                let res_gid = self.sema.core_result_gid()?;
                let parse_err_ty = if matches!(
                    &scrutinee.kind,
                    ExprKind::MethodCall { method, args, .. }
                        if method == "parse" && args.is_empty()
                ) {
                    self.sema
                        .core_trait_id("str", "FromStr")
                        .and_then(|fs_tid| {
                            self.sema.resolve_assoc_type(inner_ty, Some(fs_tid), "Err")
                        })
                } else {
                    None
                };
                let err_ty = parse_err_ty
                    .or_else(|| {
                        if let TypeKind::Enum(ret_et) = self.sema.types.get(self.ret_ty).clone()
                            && let Some(ev) = ret_et
                                .variants
                                .iter()
                                .find(|v| v.name == "Err" && v.fields.len() == 1)
                        {
                            Some(ev.fields[0].ty)
                        } else {
                            None
                        }
                    })
                    .unwrap_or(TY_UNIT);
                self.sema
                    .instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(inner_ty), MonoArg::Type(err_ty)],
                        scrutinee.span,
                    )
                    .ok()
            }
            Some("Some") => {
                let opt_gid = self.sema.core_option_gid()?;
                self.sema
                    .instantiate_generic_type_mono(
                        opt_gid,
                        vec![MonoArg::Type(inner_ty)],
                        scrutinee.span,
                    )
                    .ok()
            }
            Some("Break") => {
                let cf_gid = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("ops"),
                        String::from("ControlFlow"),
                    ],
                    self.mod_id,
                )?;
                self.sema
                    .instantiate_generic_type_mono(
                        cf_gid,
                        vec![MonoArg::Type(inner_ty), MonoArg::Type(TY_UNIT)],
                        scrutinee.span,
                    )
                    .ok()
            }
            Some("Continue") => {
                let cf_gid = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("ops"),
                        String::from("ControlFlow"),
                    ],
                    self.mod_id,
                )?;
                self.sema
                    .instantiate_generic_type_mono(
                        cf_gid,
                        vec![MonoArg::Type(TY_UNIT), MonoArg::Type(inner_ty)],
                        scrutinee.span,
                    )
                    .ok()
            }
            _ => None,
        }
    }

    fn infer_dyn_trait_let_binding_hint(
        &mut self,
        var_name: &str,
        scrutinee: &Expr,
        body: &Block,
    ) -> Option<TypeId> {
        let ExprKind::Call { callee, .. } = &scrutinee.kind else {
            return None;
        };
        let ExprKind::Path { segs, ty_args, .. } = &callee.kind else {
            return None;
        };
        if segs.len() != 2 || !ty_args.is_empty() {
            return None;
        }
        let shints = self
            .sema
            .subst_stack
            .last()
            .and_then(|s| s.trait_bound_args.get(&segs[0]))
            .cloned()?;
        fn collect_var_calls<'a>(e: &'a Expr, var: &str, out: &mut Vec<(&'a str, &'a [Expr])>) {
            match &e.kind {
                ExprKind::MethodCall {
                    receiver,
                    method,
                    args,
                    ..
                } => {
                    if is_var_path(receiver, var) {
                        out.push((method.as_str(), args.as_slice()));
                    }
                    collect_var_calls(receiver, var, out);
                    for a in args {
                        collect_var_calls(a, var, out);
                    }
                }
                ExprKind::Call { callee, args } => {
                    collect_var_calls(callee, var, out);
                    for a in args {
                        collect_var_calls(a, var, out);
                    }
                }
                ExprKind::Try(inner)
                | ExprKind::Unary { expr: inner, .. }
                | ExprKind::Cast { expr: inner, .. }
                | ExprKind::Field { base: inner, .. } => collect_var_calls(inner, var, out),
                ExprKind::Binary { lhs, rhs, .. }
                | ExprKind::Assign { lhs, rhs }
                | ExprKind::CompoundAssign { lhs, rhs, .. } => {
                    collect_var_calls(lhs, var, out);
                    collect_var_calls(rhs, var, out);
                }
                ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                    collect_var_calls_blk(block, var, out);
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => {
                    collect_var_calls(cond, var, out);
                    collect_var_calls_blk(then_blk, var, out);
                    if let Some(ee) = else_expr {
                        collect_var_calls(ee, var, out);
                    }
                }
                ExprKind::IfLet {
                    scrutinee,
                    then_blk,
                    else_expr,
                    ..
                } => {
                    collect_var_calls(scrutinee, var, out);
                    collect_var_calls_blk(then_blk, var, out);
                    if let Some(ee) = else_expr {
                        collect_var_calls(ee, var, out);
                    }
                }
                ExprKind::Return { value: Some(v) } => collect_var_calls(v, var, out),
                _ => {}
            }
        }
        fn collect_var_calls_blk<'a>(
            blk: &'a Block,
            var: &str,
            out: &mut Vec<(&'a str, &'a [Expr])>,
        ) {
            for st in &blk.stmts {
                match &st.kind {
                    StmtKind::Expr { expr, .. } => collect_var_calls(expr, var, out),
                    StmtKind::Let {
                        init: Some(ie),
                        else_blk,
                        ..
                    } => {
                        collect_var_calls(ie, var, out);
                        if let Some(eb) = else_blk {
                            collect_var_calls_blk(eb, var, out);
                        }
                    }
                    _ => {}
                }
            }
            if let Some(t) = &blk.tail {
                collect_var_calls(t, var, out);
            }
        }
        let mut calls = Vec::new();
        collect_var_calls_blk(body, var_name, &mut calls);
        if calls.is_empty() {
            return None;
        }
        let fn_name = &segs[1];
        for (btid, bargs) in shints {
            let (tr_mod, tr_gens, fdecl) = {
                let tr = &self.sema.traits[btid.0 as usize];
                let Some(fdecl) = tr.decl.items.iter().find_map(|it| match it {
                    TraitItem::Fn(f) if f.name == *fn_name && !f.generics.is_empty() => {
                        Some(f.clone())
                    }
                    _ => None,
                }) else {
                    continue;
                };
                (tr.mod_id, tr.decl.generics.clone(), fdecl)
            };
            let Some(ret_te) = &fdecl.ret else {
                continue;
            };
            let TypeExprKind::Path { args: rargs, .. } = &ret_te.kind else {
                continue;
            };
            let Some(GenericArg::Type(inner_te)) = rargs.first() else {
                continue;
            };
            let TypeExprKind::Ref { inner: dt_te, .. } = &inner_te.kind else {
                continue;
            };
            let TypeExprKind::DynTrait {
                path: dt_path,
                args: dt_args,
                ..
            } = &dt_te.kind
            else {
                continue;
            };
            let Some(dt_tid) = self.sema.resolve_trait_path(dt_path, tr_mod) else {
                continue;
            };
            let (dt_mod, dt_gens, dt_items) = {
                let dtr = &self.sema.traits[dt_tid.0 as usize];
                (
                    dtr.mod_id,
                    dtr.decl.generics.clone(),
                    dtr.decl.items.clone(),
                )
            };
            let mut inf_t = BTreeMap::new();
            let mut inf_c = BTreeMap::new();
            let mut bi = 0usize;
            for gp in &tr_gens {
                if let GenericParam::Type { name, .. } = gp {
                    if let Some(&bt) = bargs.get(bi) {
                        inf_t.insert(name.clone(), bt);
                    }
                    bi += 1;
                }
            }
            for (mname, margs) in &calls {
                let Some(dm) = dt_items.iter().find_map(|it| match it {
                    TraitItem::Fn(f) if f.name == *mname && f.params.len() == margs.len() + 1 => {
                        Some(f)
                    }
                    _ => None,
                }) else {
                    continue;
                };
                let mut dt_inf_t = BTreeMap::new();
                let mut dt_inf_c = BTreeMap::new();
                for (p, ma) in dm.params.iter().skip(1).zip(margs.iter()) {
                    let arg_ty = self.quick_infer_expr_ty(ma).or_else(|| {
                        // Local untyped `let mut vec = Vec::new()/Vec::with_capacity(...)`
                        // passed by `&mut vec` to a packed decoder method -> `&mut Vec<T>`.
                        let (is_ref, is_mut, inner_ma) = match &ma.kind {
                            ExprKind::Unary {
                                op: UnaryOp::AddrOf,
                                expr,
                            } => (true, false, expr.as_ref()),
                            ExprKind::Unary {
                                op: UnaryOp::AddrOfMut,
                                expr,
                            } => (true, true, expr.as_ref()),
                            _ => (false, false, ma),
                        };
                        let ExprKind::Path { segs: vsegs, .. } = &inner_ma.kind else {
                            return None;
                        };
                        if vsegs.len() != 1 {
                            return None;
                        }
                        let vname = &vsegs[0];
                        let is_local_vec = body.stmts.iter().any(|st| {
                            matches!(
                                &st.kind,
                                StmtKind::Let {
                                    pat: Pat { kind: PatKind::Ident { name, .. }, .. },
                                    ty: None,
                                    init: Some(Expr { kind: ExprKind::Call { callee, .. }, .. }),
                                    ..
                                } if name == vname
                                    && matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs, parent_ty_args, ty_args }
                                            if parent_ty_args.is_empty()
                                                && ty_args.is_empty()
                                                && segs.len() >= 2
                                                && segs[segs.len() - 2] == "Vec"
                                                && matches!(segs.last().map(String::as_str), Some("new" | "with_capacity"))
                                    )
                            )
                        });
                        if !is_local_vec {
                            return None;
                        }
                        let elem_ty = *bargs.first()?;
                        if self.sema.types.is_unsized(elem_ty) {
                            return None;
                        }
                        let vgid = self.sema.core_vec_gid()?;
                        let vty = self
                            .sema
                            .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(elem_ty)], ma.span)
                            .ok()?;
                        Some(if is_ref {
                            self.sema.types.intern_ref(is_mut, vty)
                        } else {
                            vty
                        })
                    });
                    if let FnParam::Typed { ty: pte, .. } = p
                        && let Some(at) = arg_ty
                    {
                        self.sema.unify_type_expr(
                            pte,
                            at,
                            &dt_gens,
                            &mut dt_inf_t,
                            &mut dt_inf_c,
                            dt_mod,
                            None,
                        );
                    }
                }
                for (dt_gp, dt_ga) in dt_gens.iter().zip(dt_args.iter()) {
                    if let (GenericParam::Type { name: dname, .. }, GenericArg::Type(ga_te)) =
                        (dt_gp, dt_ga)
                        && let Some(&bound_ty) = dt_inf_t.get(dname)
                    {
                        self.sema.unify_type_expr(
                            ga_te,
                            bound_ty,
                            &fdecl.generics,
                            &mut inf_t,
                            &mut inf_c,
                            tr_mod,
                            None,
                        );
                    }
                }
            }
            if let Some(resolved_inner) =
                self.try_resolve_under(inner_te, tr_mod, None, None, &inf_t, &inf_c)
            {
                return Some(resolved_inner);
            }
        }
        None
    }

    pub(super) fn infer_closure_sig_hint(
        &mut self,
        name: &str,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
    ) -> Option<(Vec<TypeId>, Option<TypeId>)> {
        let env_mark = self.hint_env.len();
        let saved_cli = self.closure_local_inits.clone();
        let mut found: Option<(Vec<TypeId>, Option<TypeId>)> = None;
        for (si, st) in rem_stmts.iter().enumerate() {
            match &st.kind {
                StmtKind::Let { pat, ty, init, .. } => {
                    let ann = ty
                        .as_ref()
                        .filter(|te| !type_expr_has_infer(te))
                        .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok())
                        .or_else(|| {
                            if let PatKind::Ident {
                                name: vname,
                                subpat: None,
                                ..
                            } = &pat.kind
                                && vname != name
                            {
                                self.infer_local_hint(
                                    vname,
                                    &rem_stmts[si + 1..],
                                    tail,
                                    block_expected,
                                )
                                .filter(|&t| !self.sema.types.is_unsized(t))
                                .or_else(|| {
                                    let te = ty.as_ref()?;
                                    let TypeExprKind::Path { segs, .. } = &te.kind else {
                                        return None;
                                    };
                                    let vgid = self.sema.core_vec_gid()?;
                                    let rgid =
                                        self.sema.resolve_generic_type_path(segs, self.mod_id)?;
                                    if self.unwrap_generic_type_alias(rgid) != vgid {
                                        return None;
                                    }
                                    let raw_it = self.infer_iter_item_hint_from_uses(
                                        vname,
                                        &rem_stmts[si + 1..],
                                        tail,
                                        block_expected,
                                    )?;
                                    let elem_ty =
                                        self.sema.types.deref_inner(raw_it).unwrap_or(raw_it);
                                    if self.sema.types.is_unsized(elem_ty) {
                                        return None;
                                    }
                                    self.sema
                                        .instantiate_generic_type_mono(
                                            vgid,
                                            vec![MonoArg::Type(elem_ty)],
                                            st.span,
                                        )
                                        .ok()
                                })
                            } else {
                                None
                            }
                        });
                    if let Some(ie) = init
                        && ann.is_none()
                        && let PatKind::Ident {
                            name: vname,
                            subpat: None,
                            ..
                        } = &pat.kind
                        && vname != name
                        && let ExprKind::MethodCall {
                            receiver: mrecv,
                            method: mm,
                            args: margs,
                            ..
                        } = &ie.kind
                        && mm == "map"
                        && margs.len() == 1
                        && is_var_path(&margs[0], name)
                        && let Some(ret_item) = self.infer_iter_item_hint_from_uses(
                            vname,
                            &rem_stmts[si + 1..],
                            tail,
                            block_expected,
                        )
                    {
                        let p_sig = self
                            .quick_infer_expr_ty(mrecv)
                            .and_then(|rty| self.method_param_closure_hint(rty, mm, 0))
                            .map(|(ps, _)| ps)
                            .unwrap_or_default();
                        found = Some((p_sig, Some(ret_item)));
                        break;
                    }
                    if let Some(ie) = init
                        && self.closure_sig_infer_depth < 6
                        && let PatKind::Ident {
                            name: cname,
                            subpat: None,
                            ..
                        } = &pat.kind
                        && cname != name
                        && let ExprKind::Closure {
                            params: cparams,
                            body: cbody,
                            ..
                        } = &ie.kind
                        && !cparams.iter().any(|cp| pat_binds_name(&cp.pat, name))
                        && cparams
                            .iter()
                            .any(|cp| cp.ty.as_ref().is_none_or(type_expr_has_infer))
                        && expr_mentions_ident(cbody, name)
                    {
                        let saved_kph = core::mem::take(&mut self.closure_known_param_hints);
                        self.closure_known_param_hints = cparams
                            .iter()
                            .map(|cp| {
                                cp.ty
                                    .as_ref()
                                    .filter(|te| !type_expr_has_infer(te))
                                    .and_then(|te| {
                                        self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                    })
                            })
                            .collect();
                        self.closure_sig_infer_depth += 1;
                        let cname_sig = self.infer_closure_sig_hint(
                            cname,
                            &rem_stmts[si + 1..],
                            tail,
                            block_expected,
                        );
                        self.closure_sig_infer_depth -= 1;
                        self.closure_known_param_hints = saved_kph;
                        if let Some((cname_ps, cname_ret)) = cname_sig {
                            let cmark = self.hint_env.len();
                            for (pi, cp) in cparams.iter().enumerate() {
                                let pty = if let Some(te) = &cp.ty {
                                    if type_expr_has_infer(te) {
                                        cname_ps.get(pi).copied().and_then(|et| {
                                            self.resolve_partial_type_expr(te, et).ok()
                                        })
                                    } else {
                                        self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                    }
                                } else {
                                    cname_ps.get(pi).copied()
                                };
                                if let Some(pt) = pty {
                                    self.push_pat_hint_bindings(&cp.pat, pt, name);
                                }
                            }
                            let inner_sig = self.scan_expr_for_closure_sig(name, cbody, cname_ret);
                            self.hint_env.truncate(cmark);
                            if let Some(sig) = inner_sig {
                                let complete = sig.1.is_some()
                                    && (!sig.0.is_empty()
                                        || self.closure_known_param_hints.is_empty());
                                if complete {
                                    found = Some(sig);
                                    break;
                                } else {
                                    found = Some(match found {
                                        None => sig,
                                        Some((fp, fr)) => {
                                            let merged_params = if fp.is_empty() {
                                                sig.0
                                            } else if fp.len() == sig.0.len() {
                                                fp.iter()
                                                    .zip(sig.0.iter())
                                                    .map(|(&a, &b)| {
                                                        if a == TY_I32
                                                            && b != TY_I32
                                                            && self.sema.types.is_int(b)
                                                        {
                                                            b
                                                        } else if let Some(u) =
                                                            self.unify_ref_deref_branch(a, b)
                                                        {
                                                            u
                                                        } else {
                                                            a
                                                        }
                                                    })
                                                    .collect()
                                            } else {
                                                fp
                                            };
                                            (merged_params, fr.or(sig.1))
                                        }
                                    });
                                }
                            }
                        }
                    }
                    if let Some(ie) = init
                        && ann.is_none()
                        && let PatKind::Tuple {
                            elems: pelems,
                            rest_pos: None,
                        } = &pat.kind
                    {
                        if let ExprKind::Tuple(ies) = &ie.kind
                            && ies.len() == pelems.len()
                        {
                            for (ep, ie_i) in pelems.iter().zip(ies.iter()) {
                                if !expr_mentions_ident(ie_i, name) {
                                    continue;
                                }
                                let elem_ann = if let PatKind::Ident {
                                    name: vname,
                                    subpat: None,
                                    ..
                                } = &ep.kind
                                    && vname != name
                                {
                                    self.infer_local_hint(
                                        vname,
                                        &rem_stmts[si + 1..],
                                        tail,
                                        block_expected,
                                    )
                                    .filter(|&t| !self.sema.types.is_unsized(t))
                                } else {
                                    None
                                };
                                if let Some(sig) =
                                    self.scan_expr_for_closure_sig(name, ie_i, elem_ann)
                                {
                                    found = Some(sig);
                                    break;
                                }
                            }
                            if found.is_some() {
                                break;
                            }
                        }
                        let parse_inner = match &ie.kind {
                            ExprKind::Try(inner) => inner.as_ref(),
                            _ => ie,
                        };
                        if pelems.len() == 2
                            && let ExprKind::MethodCall {
                                receiver: preceiver,
                                method: pm,
                                args: pargs,
                                ..
                            } = &parse_inner.kind
                            && matches!(pm.as_str(), "parse" | "parse_complete")
                            && pargs.len() == 1
                            && expr_mentions_ident(preceiver, name)
                        {
                            fn peel_nom_parser(mut e: &Expr) -> (&Expr, bool) {
                                let mut had_opt = false;
                                for _ in 0..8 {
                                    let ExprKind::Call { callee, args } = &e.kind else {
                                        break;
                                    };
                                    let ExprKind::Path { segs, .. } = &callee.kind else {
                                        break;
                                    };
                                    match (segs.last().map(String::as_str), args.len()) {
                                        (Some("terminated"), 2) => e = &args[0],
                                        (Some("preceded"), 2) => e = &args[1],
                                        (Some("delimited"), 3) => e = &args[1],
                                        (Some("opt"), 1) => {
                                            had_opt = true;
                                            e = &args[0];
                                        }
                                        _ => break,
                                    }
                                }
                                (e, had_opt)
                            }
                            fn collect_nom_pairs<'a>(
                                p: &'a Pat,
                                e: &'a Expr,
                                had_opt: bool,
                                out: &mut Vec<(&'a str, &'a Expr, bool)>,
                            ) {
                                let (peeled, o2) = peel_nom_parser(e);
                                let opt = had_opt || o2;
                                match (&p.kind, &peeled.kind) {
                                    (
                                        PatKind::Tuple {
                                            elems: ps,
                                            rest_pos: None,
                                        },
                                        ExprKind::Tuple(es),
                                    ) if ps.len() == es.len() => {
                                        for (pp, ee) in ps.iter().zip(es.iter()) {
                                            collect_nom_pairs(pp, ee, opt, out);
                                        }
                                    }
                                    (
                                        PatKind::Ident {
                                            name: vn,
                                            subpat: None,
                                            ..
                                        },
                                        _,
                                    ) => {
                                        out.push((vn.as_str(), peeled, opt));
                                    }
                                    _ => {}
                                }
                            }
                            let mut pairs = Vec::new();
                            collect_nom_pairs(&pelems[1], preceiver, false, &mut pairs);
                            for (vn, pe, opt_wrapped) in pairs {
                                if vn == name {
                                    continue;
                                }
                                if let ExprKind::Call {
                                    callee,
                                    args: cargs,
                                } = &pe.kind
                                    && is_var_path(callee, name)
                                    && cargs.len() == 1
                                    && is_untyped_int_expr(&cargs[0])
                                    && let Some(raw_ht) = self.infer_local_hint(
                                        vn,
                                        &rem_stmts[si + 1..],
                                        tail,
                                        block_expected,
                                    )
                                {
                                    let eff_ht = if opt_wrapped
                                        && let Some((og, ma)) =
                                            self.sema.mono_type_origin.get(&raw_ht)
                                        && Some(*og) == self.sema.core_option_gid()
                                        && let Some(&MonoArg::Type(it)) = ma.first()
                                    {
                                        it
                                    } else {
                                        raw_ht
                                    };
                                    if self.sema.types.is_int(eff_ht) {
                                        found = Some((vec![eff_ht], None));
                                        break;
                                    }
                                }
                            }
                            if found.is_some() {
                                break;
                            }
                        }
                    }
                    if let Some(ie) = init
                        && let Some(sig) = self.scan_expr_for_closure_sig(name, ie, ann)
                    {
                        let complete = sig.1.is_some()
                            && (!sig.0.is_empty() || self.closure_known_param_hints.is_empty());
                        if complete {
                            found = Some(sig);
                            break;
                        } else {
                            found = Some(match found {
                                None => sig,
                                Some((fp, fr)) => {
                                    let merged_params = if fp.is_empty() {
                                        sig.0
                                    } else if fp.len() == sig.0.len() {
                                        fp.iter()
                                            .zip(sig.0.iter())
                                            .map(|(&a, &b)| {
                                                if a == TY_I32
                                                    && b != TY_I32
                                                    && self.sema.types.is_int(b)
                                                {
                                                    b
                                                } else if let Some(u) =
                                                    self.unify_ref_deref_branch(a, b)
                                                {
                                                    u
                                                } else {
                                                    a
                                                }
                                            })
                                            .collect()
                                    } else {
                                        fp
                                    };
                                    (merged_params, fr.or(sig.1))
                                }
                            });
                        }
                    }
                    if pat_binds_name(pat, name) {
                        break;
                    }
                    if let Some(bty) = ann.or_else(|| {
                        init.as_ref()
                            .and_then(|ie| self.quick_infer_expr_ty_ex(ie, true))
                    }) {
                        self.push_pat_hint_bindings(pat, bty, name);
                    } else if let Some(ie) = init
                        && let PatKind::Ident {
                            name: vname,
                            subpat: None,
                            ..
                        } = &pat.kind
                        && vname != name
                    {
                        self.closure_local_inits.insert(vname.clone(), ie.clone());
                    }
                }
                StmtKind::Expr { expr, .. } => {
                    if let Some(sig) = self.scan_expr_for_closure_sig(name, expr, None) {
                        let complete = sig.1.is_some()
                            && (!sig.0.is_empty() || self.closure_known_param_hints.is_empty());
                        if complete {
                            found = Some(sig);
                            break;
                        } else {
                            found = Some(match found {
                                None => sig,
                                Some((fp, fr)) => {
                                    let merged_params = if fp.is_empty() {
                                        sig.0
                                    } else if fp.len() == sig.0.len() {
                                        fp.iter()
                                            .zip(sig.0.iter())
                                            .map(|(&a, &b)| {
                                                if a == TY_I32
                                                    && b != TY_I32
                                                    && self.sema.types.is_int(b)
                                                {
                                                    b
                                                } else if let Some(u) =
                                                    self.unify_ref_deref_branch(a, b)
                                                {
                                                    u
                                                } else {
                                                    a
                                                }
                                            })
                                            .collect()
                                    } else {
                                        fp
                                    };
                                    (merged_params, fr.or(sig.1))
                                }
                            });
                        }
                    }
                }
                StmtKind::Item(_) => {}
            }
        }
        if found.as_ref().is_none_or(|(_, r)| r.is_none())
            && let Some(tsig) =
                tail.and_then(|t| self.scan_expr_for_closure_sig(name, t, block_expected))
            && (found.is_none() || tsig.1.is_some())
        {
            found = Some(tsig);
        }
        self.closure_local_inits = saved_cli;
        self.hint_env.truncate(env_mark);
        found
    }

    fn scan_expr_for_closure_sig(
        &mut self,
        name: &str,
        expr: &Expr,
        expected: Option<TypeId>,
    ) -> Option<(Vec<TypeId>, Option<TypeId>)> {
        match &expr.kind {
            ExprKind::Try(inner) => {
                let inner_exp = expected.and_then(|ok_ty| {
                    if self.sema.types.is_unsized(ok_ty) {
                        return None;
                    }
                    if let TypeKind::Enum(ret_et) = self.sema.types.get(self.ret_ty).clone() {
                        if let Some(err_v) = ret_et
                            .variants
                            .iter()
                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                            && let Some(res_gid) = self.sema.core_result_gid()
                        {
                            return self
                                .sema
                                .instantiate_generic_type_mono(
                                    res_gid,
                                    vec![MonoArg::Type(ok_ty), MonoArg::Type(err_v.fields[0].ty)],
                                    expr.span,
                                )
                                .ok();
                        }
                        if ret_et
                            .variants
                            .iter()
                            .any(|v| v.name == "Some" && v.fields.len() == 1)
                            && let Some(opt_gid) = self.sema.core_option_gid()
                        {
                            return self
                                .sema
                                .instantiate_generic_type_mono(
                                    opt_gid,
                                    vec![MonoArg::Type(ok_ty)],
                                    expr.span,
                                )
                                .ok();
                        }
                    }
                    None
                });
                self.scan_expr_for_closure_sig(name, inner, inner_exp)
            }
            ExprKind::Call { callee, args } => {
                if is_var_path(callee, name) {
                    let mut ptys = Vec::with_capacity(args.len());
                    let mut all_ok = true;
                    for (i, a) in args.iter().enumerate() {
                        if let Some(aty) = self
                            .quick_infer_expr_ty(a)
                            .or_else(|| self.closure_known_param_hints.get(i).copied().flatten())
                            .or_else(|| {
                                if is_untyped_int_expr(a) {
                                    Some(TY_I32)
                                } else if is_untyped_float_expr(a) {
                                    Some(TY_F64)
                                } else {
                                    None
                                }
                            })
                        {
                            ptys.push(aty);
                        } else {
                            all_ok = false;
                            break;
                        }
                    }
                    if all_ok {
                        return Some((ptys, expected));
                    }
                    if expected.is_some() {
                        return Some((Vec::new(), expected));
                    }
                }
                if let ExprKind::Path {
                    segs,
                    ty_args: call_ty_args,
                    ..
                } = &callee.kind
                    && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                {
                    let (tpl_mod, tpl_gens, typed_params) = {
                        let tpl = &self.sema.generic_fns[gfid.0 as usize];
                        let ps: Vec<TypeExpr> = tpl
                            .decl
                            .params
                            .iter()
                            .filter_map(|p| match p {
                                FnParam::Typed { ty, .. } => Some(ty.clone()),
                                _ => None,
                            })
                            .collect();
                        (tpl.mod_id, tpl.decl.generics.clone(), ps)
                    };
                    for (a, pte) in args.iter().zip(typed_params.iter()) {
                        if !is_var_path(a, name) {
                            continue;
                        }
                        let inner = match &pte.kind {
                            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                            _ => pte,
                        };
                        let fb_opt: Option<&FnBound> = match &inner.kind {
                            TypeExprKind::ImplFn(fb) => Some(fb),
                            TypeExprKind::Path {
                                segs: psegs,
                                args: pargs,
                            } if psegs.len() == 1 && pargs.is_empty() => {
                                tpl_gens.iter().find_map(|g| match g {
                                    GenericParam::Type {
                                        name: gname,
                                        fn_bound: Some(fb),
                                        ..
                                    } if gname == &psegs[0] => Some(fb),
                                    _ => None,
                                })
                            }
                            _ => None,
                        };
                        let Some(fb) = fb_opt else {
                            continue;
                        };
                        let mut call_subst_t = BTreeMap::new();
                        for (gp, ga) in tpl_gens.iter().zip(call_ty_args.iter()) {
                            if let (GenericParam::Type { name: gn, .. }, GenericArg::Type(te)) =
                                (gp, ga)
                                && !type_expr_has_infer(te)
                                && let Ok(t) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                            {
                                call_subst_t.insert(gn.clone(), t);
                            }
                        }
                        let saved_subst = core::mem::take(&mut self.sema.subst_stack);
                        if !call_subst_t.is_empty() {
                            self.sema.subst_stack.push(SubstEnv {
                                types: call_subst_t,
                                ..SubstEnv::default()
                            });
                        }
                        let mut ptys = Vec::with_capacity(fb.params.len());
                        let mut ok = true;
                        for fp in &fb.params {
                            if let Ok(t) = self.sema.resolve_type(fp, tpl_mod, None) {
                                ptys.push(t);
                            } else {
                                ok = false;
                                break;
                            }
                        }
                        let rty = fb
                            .ret
                            .as_deref()
                            .and_then(|rt| self.sema.resolve_type(rt, tpl_mod, None).ok());
                        self.sema.subst_stack = saved_subst;
                        if ok {
                            return Some((ptys, rty));
                        }
                        if rty.is_some() {
                            return Some((Vec::new(), rty));
                        }
                    }
                }
                if let ExprKind::Path { segs, .. } = &callee.kind
                    && segs.len() >= 2
                    && let Some(gid) = self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                    && let Some((_, imp, fdecl, _)) = self.sema.find_generic_impl_for_type_template(
                        self.unwrap_generic_type_alias(gid),
                        segs.last().unwrap(),
                    )
                {
                    let mut all_gens = imp.block.generics.clone();
                    all_gens.extend(fdecl.generics.iter().cloned());
                    let typed_params: Vec<TypeExpr> = fdecl
                        .params
                        .iter()
                        .filter_map(|p| match p {
                            FnParam::Typed { ty, .. } => Some(ty.clone()),
                            _ => None,
                        })
                        .collect();
                    for (a, pte) in args.iter().zip(typed_params.iter()) {
                        let (eff_a, eff_pte) = match (&a.kind, &pte.kind) {
                            (
                                ExprKind::Call {
                                    callee: ac,
                                    args: aa,
                                },
                                TypeExprKind::Path { segs: ps, args: pa },
                            ) if aa.len() == 1
                                && matches!(
                                    &ac.kind,
                                    ExprKind::Path { segs: as_, .. }
                                        if as_.last().map(String::as_str) == Some("Some")
                                )
                                && ps.last().map(String::as_str) == Some("Option")
                                && let Some(GenericArg::Type(inner_t)) = pa.first() =>
                            {
                                (&aa[0], inner_t)
                            }
                            _ => (a, pte),
                        };
                        let inner_a = match &eff_a.kind {
                            ExprKind::Unary {
                                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                expr,
                            } => expr.as_ref(),
                            _ => eff_a,
                        };
                        if !is_var_path(inner_a, name) {
                            continue;
                        }
                        let inner_pte = match &eff_pte.kind {
                            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                            _ => eff_pte,
                        };
                        let TypeExprKind::Path {
                            segs: psegs,
                            args: pargs,
                        } = &inner_pte.kind
                        else {
                            continue;
                        };
                        if psegs.len() != 1 || !pargs.is_empty() {
                            continue;
                        }
                        let gp_match = all_gens.iter().find_map(|g| match g {
                            GenericParam::Type {
                                name: gn,
                                fn_bound,
                                trait_bounds,
                                ..
                            } if gn == &psegs[0] => Some((fn_bound.clone(), trait_bounds.clone())),
                            _ => None,
                        });
                        if let Some((fb_opt, tbounds)) = gp_match {
                            let found_fb = fb_opt.map(|fb| (imp.mod_id, fb)).or_else(|| {
                                for tb in &tbounds {
                                    let Some(btid) = self.sema.resolve_trait_path(tb, imp.mod_id)
                                    else {
                                        continue;
                                    };
                                    for ti in &self.sema.trait_impls {
                                        if ti.trait_id != Some(btid) {
                                            continue;
                                        }
                                        let TypeExprKind::Path {
                                            segs: ts, args: ta, ..
                                        } = &ti.block.target.kind
                                        else {
                                            continue;
                                        };
                                        if ts.len() != 1 || !ta.is_empty() {
                                            continue;
                                        }
                                        if let Some(fb) =
                                            ti.block.generics.iter().find_map(|gp| match gp {
                                                GenericParam::Type {
                                                    name: tn,
                                                    fn_bound: Some(fb),
                                                    ..
                                                } if tn == &ts[0] => Some(fb.clone()),
                                                _ => None,
                                            })
                                        {
                                            return Some((ti.mod_id, fb));
                                        }
                                    }
                                }
                                None
                            });
                            if let Some((fb_mod, fb)) = found_fb {
                                let saved_subst = core::mem::take(&mut self.sema.subst_stack);
                                let mut ptys = Vec::with_capacity(fb.params.len());
                                let mut ok = true;
                                for fp in &fb.params {
                                    if let Ok(t) = self.sema.resolve_type(fp, fb_mod, None) {
                                        ptys.push(t);
                                    } else {
                                        ok = false;
                                        break;
                                    }
                                }
                                let rty = if ok {
                                    fb.ret.as_deref().and_then(|rt| {
                                        self.sema.resolve_type(rt, fb_mod, None).ok()
                                    })
                                } else {
                                    None
                                };
                                self.sema.subst_stack = saved_subst;
                                if ok {
                                    return Some((ptys, rty));
                                }
                            }
                        }
                    }
                }
                let concrete_param_tys: Option<Vec<TypeId>> = if let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &callee.kind
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                {
                    self.sema
                        .resolve_fn_path(segs, self.mod_id, self.self_ty)
                        .map(|fid| self.sema.fn_sigs[fid.0 as usize].params.clone())
                        .or_else(|| {
                            if segs.len() >= 2
                                && let Some(owner) = self.sema.resolve_type_path_or_assoc(
                                    &segs[..segs.len() - 1],
                                    self.mod_id,
                                    self.self_ty,
                                )
                            {
                                if let Some(fid) =
                                    self.sema.get_inherent_method(owner, segs.last().unwrap())
                                {
                                    Some(self.sema.fn_sigs[fid.0 as usize].params.clone())
                                } else if let Some((_, imp_subst, fdecl, _, fn_mod, _)) = self
                                    .sema
                                    .find_generic_impl_method(owner, segs.last().unwrap())
                                    && fdecl.generics.is_empty()
                                {
                                    let mut ptys = Vec::with_capacity(fdecl.params.len());
                                    let mut all_ok = true;
                                    for fp in &fdecl.params {
                                        if let FnParam::Typed { ty: pte, .. } = fp {
                                            if let Some(pt) = self.try_resolve_under(
                                                pte,
                                                fn_mod,
                                                Some(owner),
                                                Some(&imp_subst),
                                                &BTreeMap::new(),
                                                &BTreeMap::new(),
                                            ) {
                                                ptys.push(pt);
                                            } else {
                                                all_ok = false;
                                                break;
                                            }
                                        }
                                    }
                                    all_ok.then_some(ptys)
                                } else {
                                    None
                                }
                            } else {
                                None
                            }
                        })
                        .or_else(|| {
                            let exp_ty = expected?;
                            let vname = segs.last()?.as_str();
                            match self.sema.types.get(exp_ty) {
                                TypeKind::Enum(et) => et
                                    .variants
                                    .iter()
                                    .find(|v| v.name == vname && v.fields.len() == args.len())
                                    .map(|v| v.fields.iter().map(|f| f.ty).collect()),
                                TypeKind::Struct(st)
                                    if st.is_tuple
                                        && st.fields.len() == args.len()
                                        && st.name.rsplit("::").next() == Some(vname) =>
                                {
                                    Some(st.fields.iter().map(|f| f.ty).collect())
                                }
                                _ => None,
                            }
                        })
                } else {
                    None
                };
                if let ExprKind::Path { segs, .. } = &callee.kind
                    && segs.len() >= 2
                    && let Some(owner_ty) = self.sema.resolve_type_path(
                        &segs[..segs.len() - 1],
                        self.mod_id,
                        self.self_ty,
                    )
                    && let Some((_, imp_subst, fdecl, _, fn_mod, _)) = self
                        .sema
                        .find_generic_impl_method(owner_ty, segs.last().unwrap())
                    && !fdecl.generics.is_empty()
                {
                    let typed_params: Vec<&TypeExpr> = fdecl
                        .params
                        .iter()
                        .filter_map(|p| match p {
                            FnParam::Typed { ty, .. } => Some(ty),
                            _ => None,
                        })
                        .collect();
                    for (a, pte) in args.iter().zip(typed_params.iter()) {
                        let ExprKind::Closure {
                            params: cparams,
                            body: cbody,
                            ..
                        } = &a.kind
                        else {
                            continue;
                        };
                        if cparams.iter().any(|cp| pat_binds_name(&cp.pat, name))
                            || !expr_mentions_ident(cbody, name)
                        {
                            continue;
                        }
                        let inner_p = match &pte.kind {
                            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                            _ => *pte,
                        };
                        let fb_opt = match &inner_p.kind {
                            TypeExprKind::ImplFn(fb) => Some(fb),
                            TypeExprKind::Path {
                                segs: psegs,
                                args: pargs,
                            } if psegs.len() == 1 && pargs.is_empty() => {
                                fdecl.generics.iter().find_map(|gp| match gp {
                                    GenericParam::Type {
                                        name: gname,
                                        fn_bound: Some(fb),
                                        ..
                                    } if gname == &psegs[0] => Some(fb),
                                    _ => None,
                                })
                            }
                            _ => None,
                        };
                        if let Some(fb) = fb_opt {
                            let mark = self.hint_env.len();
                            for (cp, fp_te) in cparams.iter().zip(fb.params.iter()) {
                                if let Some(pt) = self.try_resolve_under(
                                    fp_te,
                                    fn_mod,
                                    Some(owner_ty),
                                    Some(&imp_subst),
                                    &BTreeMap::new(),
                                    &BTreeMap::new(),
                                ) {
                                    self.push_pat_hint_bindings(&cp.pat, pt, name);
                                }
                            }
                            let c_ret = fb.ret.as_deref().and_then(|rt| {
                                self.try_resolve_under(
                                    rt,
                                    fn_mod,
                                    Some(owner_ty),
                                    Some(&imp_subst),
                                    &BTreeMap::new(),
                                    &BTreeMap::new(),
                                )
                            });
                            let res = self.scan_expr_for_closure_sig(name, cbody, c_ret);
                            self.hint_env.truncate(mark);
                            if res.is_some() {
                                return res;
                            }
                        }
                    }
                }
                for (ai, a) in args.iter().enumerate() {
                    let a_exp = concrete_param_tys
                        .as_ref()
                        .and_then(|ps| ps.get(ai).copied());
                    if let Some(sig) = self.scan_expr_for_closure_sig(name, a, a_exp) {
                        return Some(sig);
                    }
                }
                self.scan_expr_for_closure_sig(name, callee, None)
            }
            ExprKind::Return { value: Some(v) } => {
                let rexp = if self.is_inferring_ret {
                    self.inferred_ret
                } else {
                    Some(self.ret_ty)
                };
                self.scan_expr_for_closure_sig(name, v, rexp)
            }
            ExprKind::Assign { lhs, rhs } => {
                let lhs_ty = self.quick_infer_expr_ty(lhs);
                self.scan_expr_for_closure_sig(name, rhs, lhs_ty)
                    .or_else(|| self.scan_expr_for_closure_sig(name, lhs, None))
            }
            ExprKind::Binary {
                op: BinOpKind::LogAnd,
                lhs,
                rhs,
            } => {
                if let Some(sig) = self.scan_expr_for_closure_sig(name, lhs, None) {
                    return Some(sig);
                }
                let mark = self.hint_env.len();
                self.push_cond_let_bindings(lhs, name);
                let res = self.scan_expr_for_closure_sig(name, rhs, None);
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::Binary { op, lhs, rhs }
                if !matches!(
                    op,
                    BinOpKind::LogAnd | BinOpKind::LogOr | BinOpKind::Shl | BinOpKind::Shr
                ) =>
            {
                let arith_op = matches!(
                    op,
                    BinOpKind::Add
                        | BinOpKind::Sub
                        | BinOpKind::Mul
                        | BinOpKind::Div
                        | BinOpKind::Rem
                        | BinOpKind::BitAnd
                        | BinOpKind::BitOr
                        | BinOpKind::BitXor
                );
                let norm = |this: &Self, e: &Expr, t: TypeId| -> Option<TypeId> {
                    if super::ast_util::expr_has_untyped_num_lit(e) {
                        return None;
                    }
                    if arith_op
                        && let Some(inner) = this.sema.types.deref_inner(t)
                        && this.sema.types.is_numeric(inner)
                    {
                        return Some(inner);
                    }
                    Some(t)
                };
                let skip_scalar_mul_div = matches!(op, BinOpKind::Mul | BinOpKind::Div)
                    && !self.closure_known_param_hints.is_empty()
                    && self.closure_known_param_hints.iter().all(Option::is_some);
                let lhs_ty = self
                    .quick_infer_expr_ty(lhs)
                    .and_then(|t| norm(self, lhs, t))
                    .filter(|&t| !(skip_scalar_mul_div && self.sema.types.is_numeric(t)));
                let rhs_ty = self
                    .quick_infer_expr_ty(rhs)
                    .and_then(|t| norm(self, rhs, t))
                    .filter(|&t| !(skip_scalar_mul_div && self.sema.types.is_numeric(t)));
                self.scan_expr_for_closure_sig(name, rhs, lhs_ty)
                    .or_else(|| self.scan_expr_for_closure_sig(name, lhs, rhs_ty))
            }
            ExprKind::AssertEq { lhs, rhs, .. }
            | ExprKind::Binary { lhs, rhs, .. }
            | ExprKind::CompoundAssign { lhs, rhs, .. } => self
                .scan_expr_for_closure_sig(name, rhs, None)
                .or_else(|| self.scan_expr_for_closure_sig(name, lhs, None)),
            ExprKind::Unary {
                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                expr: inner,
            } => {
                if is_var_path(inner, name)
                    && let Some(exp_ty) = expected
                    && let Some(pointee) = self.sema.types.deref_inner(exp_ty)
                    && let TypeKind::DynTrait(dt) = self.sema.types.get(pointee).clone()
                    && let Some((ps, ret)) = dt.fn_sig
                {
                    return Some((ps, Some(ret)));
                }
                self.scan_expr_for_closure_sig(name, inner, None)
            }
            ExprKind::Unary { expr: inner, .. } => {
                self.scan_expr_for_closure_sig(name, inner, None)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                ty_args,
                args,
            } => {
                if is_var_path(receiver, name)
                    && matches!(method.as_str(), "map" | "and_then")
                    && args.len() == 1
                    && let ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } = &args[0].kind
                    && cparams.len() == 1
                    && let PatKind::Ident {
                        name: pname,
                        subpat: None,
                        ..
                    } = &cparams[0].pat.kind
                    && let Some(sig) = self.scan_expr_for_closure_sig(pname, cbody, None)
                {
                    return Some(sig);
                }
                if matches!(method.as_str(), "unwrap_or" | "unwrap_or_else")
                    && args.len() == 1
                    && let ExprKind::Call {
                        callee,
                        args: cargs,
                    } = &receiver.kind
                    && is_var_path(callee, name)
                    && let Some(ogid) = self.sema.core_option_gid()
                {
                    let val_ty = if method == "unwrap_or" {
                        self.quick_infer_expr_ty(&args[0])
                    } else if let ExprKind::Closure { body, .. } = &args[0].kind {
                        self.quick_infer_expr_ty(body)
                    } else {
                        None
                    };
                    if let Some(vt) = val_ty
                        && !self.sema.types.is_unsized(vt)
                        && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(vt)],
                            expr.span,
                        )
                    {
                        let mut ptys = Vec::with_capacity(cargs.len());
                        let mut all_ok = true;
                        for (ci, ca) in cargs.iter().enumerate() {
                            if let Some(aty) = self
                                .quick_infer_expr_ty(ca)
                                .or_else(|| {
                                    self.closure_known_param_hints.get(ci).copied().flatten()
                                })
                                .or_else(|| {
                                    if is_untyped_int_expr(ca) {
                                        Some(TY_I32)
                                    } else if is_untyped_float_expr(ca) {
                                        Some(TY_F64)
                                    } else {
                                        None
                                    }
                                })
                            {
                                ptys.push(aty);
                            } else {
                                all_ok = false;
                                break;
                            }
                        }
                        return Some((if all_ok { ptys } else { Vec::new() }, Some(opt_ty)));
                    }
                }
                if matches!(method.as_str(), "or" | "or_else")
                    && args.len() == 1
                    && let ExprKind::Call {
                        callee,
                        args: cargs,
                    } = &receiver.kind
                    && is_var_path(callee, name)
                {
                    let sib_ty = if method == "or" {
                        self.quick_infer_expr_ty(&args[0])
                    } else if let ExprKind::Closure { body, .. } = &args[0].kind {
                        self.quick_infer_expr_ty(body)
                    } else {
                        None
                    };
                    if let Some(st) = sib_ty
                        && !self.sema.types.is_unsized(st)
                    {
                        let mut ptys = Vec::with_capacity(cargs.len());
                        let mut all_ok = true;
                        for (ci, ca) in cargs.iter().enumerate() {
                            if let Some(aty) = self
                                .quick_infer_expr_ty(ca)
                                .or_else(|| {
                                    self.closure_known_param_hints.get(ci).copied().flatten()
                                })
                                .or_else(|| {
                                    if is_untyped_int_expr(ca) {
                                        Some(TY_I32)
                                    } else if is_untyped_float_expr(ca) {
                                        Some(TY_F64)
                                    } else {
                                        None
                                    }
                                })
                            {
                                ptys.push(aty);
                            } else {
                                all_ok = false;
                                break;
                            }
                        }
                        return Some((if all_ok { ptys } else { Vec::new() }, Some(st)));
                    }
                }
                if is_var_path(receiver, name)
                    && let Some(sig) =
                        self.blanket_fn_trait_method_closure_hint(method, args.len(), expected)
                {
                    return Some(sig);
                }
                if method == "collect"
                    && args.is_empty()
                    && let Some(exp_ty) = expected
                    && let ExprKind::MethodCall {
                        receiver: mrecv,
                        method: mm,
                        args: margs,
                        ..
                    } = &receiver.kind
                    && mm == "map"
                    && margs.len() == 1
                    && let Some(col_item) =
                        self.infer_collect_elem_ty(receiver, ty_args, Some(exp_ty))
                {
                    if is_var_path(&margs[0], name) {
                        let p_sig = self
                            .quick_infer_expr_ty(mrecv)
                            .and_then(|rty| self.method_param_closure_hint(rty, mm, 0))
                            .map(|(ps, _)| ps)
                            .unwrap_or_default();
                        return Some((p_sig, Some(col_item)));
                    }
                    if let ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } = &margs[0].kind
                        && !cparams.iter().any(|cp| pat_binds_name(&cp.pat, name))
                    {
                        let mark = self.hint_env.len();
                        if let Some(mrty) = self.quick_infer_expr_ty(mrecv)
                            && let Some((c_ps, _)) = self.method_param_closure_hint(mrty, mm, 0)
                        {
                            for (cp, &pt) in cparams.iter().zip(c_ps.iter()) {
                                self.push_pat_hint_bindings(&cp.pat, pt, name);
                            }
                        }
                        let res = self.scan_expr_for_closure_sig(name, cbody, Some(col_item));
                        self.hint_env.truncate(mark);
                        if let Some(sig) = res {
                            return Some(sig);
                        }
                    }
                }
                let rty_opt = self.quick_infer_expr_ty(receiver);
                if is_var_path(receiver, name)
                    && method == "parse_next"
                    && args.len() == 1
                    && let Some(a0_ty) = self.quick_infer_expr_ty(&args[0])
                {
                    return Some((vec![a0_ty], None));
                }
                for (i, a) in args.iter().enumerate() {
                    let a_inner = match &a.kind {
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr: inner,
                        } => inner.as_ref(),
                        _ => a,
                    };
                    if is_var_path(a_inner, name) {
                        if let Some(rty) = rty_opt
                            && let Some(sig) = self.method_param_closure_hint(rty, method, i)
                        {
                            return Some(sig);
                        }
                        if rty_opt.is_none() {
                            if method == "map_err"
                                && i == 0
                                && let ExprKind::MethodCall {
                                    method: pm,
                                    ty_args: pta,
                                    args: pargs,
                                    ..
                                } = &receiver.kind
                                && pm == "parse"
                                && pta.is_empty()
                                && pargs.is_empty()
                                && let Some(exp_ty) = expected
                                && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
                                && let Some(ok_ty) = et
                                    .variants
                                    .iter()
                                    .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                    .map(|v| v.fields[0].ty)
                                && let Some(fs_tid) = self.sema.core_trait_id("str", "FromStr")
                                && let Some(parse_err_ty) =
                                    self.sema.resolve_assoc_type(ok_ty, Some(fs_tid), "Err")
                            {
                                let err_ty = et
                                    .variants
                                    .iter()
                                    .find(|v| v.name == "Err" && v.fields.len() == 1)
                                    .map(|v| v.fields[0].ty);
                                return Some((vec![parse_err_ty], err_ty));
                            }
                            // Peel builder chains (`Picker::new(columns, 1, [], (), ...).with_preview(...)`)
                            // to infer generic type args on `Picker<T, D>` from concrete args and partial
                            // closure-annotated element arrays (`columns`).
                            let mut base_r = receiver.as_ref();
                            for _ in 0..8 {
                                if let ExprKind::MethodCall {
                                    receiver: br,
                                    method: bm,
                                    ..
                                } = &base_r.kind
                                    && (bm.starts_with("with_")
                                        || bm.starts_with("truncate_")
                                        || bm.starts_with("set_"))
                                {
                                    base_r = br.as_ref();
                                } else {
                                    break;
                                }
                            }
                            if let ExprKind::Call {
                                callee: bcal,
                                args: bargs,
                            } = &base_r.kind
                                && let ExprKind::Path { segs: bsegs, .. } = &bcal.kind
                                && bsegs.len() >= 2
                                && let Some(bgid) = self
                                    .sema
                                    .resolve_generic_type_path(
                                        &bsegs[..bsegs.len() - 1],
                                        self.mod_id,
                                    )
                                    .map(|g| self.unwrap_generic_type_alias(g))
                                && let Some((_, imp, fdecl, _)) =
                                    self.sema.find_generic_impl_for_type_template(
                                        bgid,
                                        bsegs.last().unwrap(),
                                    )
                            {
                                let mut all_gens = imp.block.generics.clone();
                                all_gens.extend(fdecl.generics.iter().cloned());
                                let mut inf_t = BTreeMap::new();
                                let mut inf_c = BTreeMap::new();
                                let typed_ps: Vec<&TypeExpr> = fdecl
                                    .params
                                    .iter()
                                    .filter_map(|p| match p {
                                        FnParam::Typed { ty, .. } => Some(ty),
                                        _ => None,
                                    })
                                    .collect();
                                for (ba, pte) in bargs.iter().zip(typed_ps.iter()) {
                                    if let Some(bt) = self.quick_infer_expr_ty(ba) {
                                        self.sema.unify_type_expr(
                                            pte, bt, &all_gens, &mut inf_t, &mut inf_c, imp.mod_id,
                                            None,
                                        );
                                    } else if let ExprKind::Path { segs: vsegs, .. } = &ba.kind
                                        && vsegs.len() == 1
                                        && let TypeExprKind::Path {
                                            segs: psegs,
                                            args: pargs,
                                        } = &pte.kind
                                        && psegs.len() == 1
                                        && pargs.is_empty()
                                        && let Some(item_te) = all_gens.iter().find_map(|gp| {
                                            let GenericParam::Type {
                                                name: gn,
                                                assoc_bounds,
                                                ..
                                            } = gp
                                            else {
                                                return None;
                                            };
                                            (gn == &psegs[0]).then(|| {
                                                assoc_bounds.iter().find_map(|(tp, an, ate)| {
                                                    (matches!(
                                                        tp.last().map(String::as_str),
                                                        Some("IntoIterator" | "Iterator")
                                                    ) && an == "Item")
                                                        .then_some(ate)
                                                })
                                            })?
                                        })
                                        && let TypeExprKind::Path {
                                            segs: isegs,
                                            args: iargs,
                                        } = &item_te.kind
                                        && let Some(elem_gid) = self
                                            .sema
                                            .resolve_generic_type_path(isegs, imp.mod_id)
                                            .map(|g| self.unwrap_generic_type_alias(g))
                                        && let Some(init_e) =
                                            self.closure_local_inits.get(&vsegs[0]).cloned()
                                    {
                                        // Inspect array/vec elements like `PickerColumn::new("kind", |item: &Sym, _| ...)`
                                        let sample_el = match &init_e.kind {
                                            ExprKind::Array(es) => es.first(),
                                            _ => None,
                                        };
                                        if let Some(Expr {
                                            kind:
                                                ExprKind::Call {
                                                    callee: ec,
                                                    args: eargs,
                                                },
                                            ..
                                        }) = sample_el
                                            && let ExprKind::Path { segs: esegs, .. } = &ec.kind
                                            && esegs.len() >= 2
                                            && let Some((_, eimp, efdecl, _)) =
                                                self.sema.find_generic_impl_for_type_template(
                                                    elem_gid,
                                                    esegs.last().unwrap(),
                                                )
                                        {
                                            let etyped_ps: Vec<&TypeExpr> = efdecl
                                                .params
                                                .iter()
                                                .filter_map(|p| match p {
                                                    FnParam::Typed { ty, .. } => Some(ty),
                                                    _ => None,
                                                })
                                                .collect();
                                            let mut einf_t = BTreeMap::new();
                                            let mut einf_c = BTreeMap::new();
                                            for (ea, epte) in eargs.iter().zip(etyped_ps.iter()) {
                                                if let ExprKind::Closure { params: ecp, .. } =
                                                    &ea.kind
                                                {
                                                    let (eumod, exp_epte) = self
                                                        .expand_type_alias_for_unify(
                                                            eimp.mod_id,
                                                            (*epte).clone(),
                                                        );
                                                    if let TypeExprKind::FnPtr {
                                                        params: efps,
                                                        ..
                                                    } = &exp_epte.kind
                                                    {
                                                        for (cp, fpt) in ecp.iter().zip(efps.iter())
                                                        {
                                                            if let Some(c_te) = &cp.ty
                                                                && !type_expr_has_infer(c_te)
                                                                && let Ok(cty) =
                                                                    self.sema.resolve_type(
                                                                        c_te,
                                                                        self.mod_id,
                                                                        self.self_ty,
                                                                    )
                                                            {
                                                                self.sema.unify_type_expr(
                                                                    fpt,
                                                                    cty,
                                                                    &eimp.block.generics,
                                                                    &mut einf_t,
                                                                    &mut einf_c,
                                                                    eumod,
                                                                    None,
                                                                );
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                            for (egp, iga) in
                                                eimp.block.generics.iter().zip(iargs.iter())
                                            {
                                                if let (
                                                    GenericParam::Type { name: egn, .. },
                                                    GenericArg::Type(ite),
                                                ) = (egp, iga)
                                                    && let Some(&cty) = einf_t.get(egn)
                                                {
                                                    self.sema.unify_type_expr(
                                                        ite, cty, &all_gens, &mut inf_t,
                                                        &mut inf_c, imp.mod_id, None,
                                                    );
                                                }
                                            }
                                        }
                                    }
                                }
                                if let Some(owner_ty) = self.try_resolve_under(
                                    &imp.block.target,
                                    imp.mod_id,
                                    None,
                                    None,
                                    &inf_t,
                                    &inf_c,
                                ) && let Some(sig) =
                                    self.method_param_closure_hint(owner_ty, method, i)
                                {
                                    return Some(sig);
                                }
                            }
                        }
                        if i == 0 && args.len() == 1 && method == "map_err" && rty_opt.is_none() {
                            let err_ty_opt = match &receiver.kind {
                                ExprKind::Call { callee, .. } => {
                                    if let ExprKind::Path { segs, .. } = &callee.kind
                                        && let Some(gfid) =
                                            self.sema.resolve_generic_fn_path(segs, self.mod_id)
                                        && let tpl = self.sema.generic_fns[gfid.0 as usize].clone()
                                        && let Some(ref ret_te) = tpl.decl.ret
                                        && let (umod, exp_rt) = self
                                            .expand_type_alias_for_unify(tpl.mod_id, ret_te.clone())
                                        && let TypeExprKind::Path {
                                            segs: rsegs,
                                            args: rargs,
                                        } = &exp_rt.kind
                                        && rargs.len() == 2
                                        && matches!(
                                            rsegs.last().map(String::as_str),
                                            Some("Result" | "CoreResult")
                                        )
                                        && let GenericArg::Type(err_te) = &rargs[1]
                                    {
                                        self.sema.resolve_type(err_te, umod, None).ok()
                                    } else {
                                        None
                                    }
                                }
                                ExprKind::MethodCall { method: pm, .. } if pm == "parse" => {
                                    expected
                                        .map(|et| {
                                            if let TypeKind::Enum(en) = self.sema.types.get(et)
                                                && let Some(ov) = en
                                                    .variants
                                                    .iter()
                                                    .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                            {
                                                ov.fields[0].ty
                                            } else {
                                                et
                                            }
                                        })
                                        .and_then(|ok_t| {
                                            let fs_tid =
                                                self.sema.core_trait_id("str", "FromStr")?;
                                            self.sema.resolve_assoc_type(ok_t, Some(fs_tid), "Err")
                                        })
                                }
                                _ => None,
                            };
                            if let Some(et) = err_ty_opt {
                                return Some((vec![et], None));
                            }
                        }
                        if i == 0
                            && args.len() == 1
                            && matches!(
                                method.as_str(),
                                "position"
                                    | "rposition"
                                    | "any"
                                    | "all"
                                    | "find"
                                    | "filter"
                                    | "inspect"
                                    | "map"
                                    | "flat_map"
                                    | "filter_map"
                                    | "for_each"
                                    | "find_map"
                                    | "map_while"
                            )
                            && let Some(elem_ty) = self.infer_for_iter_elem_ty(receiver, false)
                        {
                            let pty = if matches!(method.as_str(), "find" | "filter" | "inspect") {
                                self.sema.types.intern_ref(false, elem_ty)
                            } else {
                                elem_ty
                            };
                            let rty_hint = matches!(
                                method.as_str(),
                                "position" | "rposition" | "any" | "all" | "find" | "filter"
                            )
                            .then_some(TY_BOOL);
                            return Some((vec![pty], rty_hint));
                        }
                    }
                    if let ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } = &a.kind
                    {
                        if cparams.iter().any(|cp| pat_binds_name(&cp.pat, name)) {
                            continue;
                        }
                        let mark = self.hint_env.len();
                        if let Some(rty) = rty_opt
                            && let Some((c_ps, _)) = self.method_param_closure_hint(rty, method, i)
                        {
                            for (cp, &pt) in cparams.iter().zip(c_ps.iter()) {
                                self.push_pat_hint_bindings(&cp.pat, pt, name);
                            }
                        } else {
                            if matches!(method.as_str(), "fold" | "try_fold")
                                && i == 1
                                && cparams.len() == 2
                                && let Some(item_ty) = self.infer_for_iter_elem_ty(receiver, false)
                            {
                                self.push_pat_hint_bindings(&cparams[1].pat, item_ty, name);
                            }
                            for cp in cparams {
                                if let Some(te) = &cp.ty
                                    && !type_expr_has_infer(te)
                                    && let Ok(pt) =
                                        self.sema.resolve_type(te, self.mod_id, self.self_ty)
                                {
                                    self.push_pat_hint_bindings(&cp.pat, pt, name);
                                }
                            }
                        }
                        let cbody_exp = if method == "unwrap_or_else" && i == 0 {
                            expected
                        } else {
                            None
                        };
                        let res = self.scan_expr_for_closure_sig(name, cbody, cbody_exp);
                        self.hint_env.truncate(mark);
                        if let Some(sig) = res {
                            return Some(sig);
                        }
                        continue;
                    }
                    let arg_exp = rty_opt.and_then(|rty| {
                        let base_rty = self.sema.types.deref_inner(rty).unwrap_or(rty);
                        if i == 0 && matches!(method.as_str(), "push" | "push_front" | "push_back")
                        {
                            if let Some(et) = self.sema.vec_elem_ty(base_rty) {
                                return Some(et);
                            }
                            if let Some((gid, margs)) = self.sema.mono_type_origin.get(&base_rty)
                                && self.sema.generic_types[gid.0 as usize].name == "VecDeque"
                                && let Some(MonoArg::Type(et)) = margs.first()
                            {
                                return Some(*et);
                            }
                        }
                        if let Some(fid) = self.sema.get_inherent_method(base_rty, method)
                            && let sig = &self.sema.fn_sigs[fid.0 as usize]
                            && sig.self_param.is_some()
                        {
                            return sig.params.get(i + 1).copied();
                        }
                        if let Some((_, imp_subst, fdecl, _, imp_mod, _)) =
                            self.sema.find_generic_impl_method(base_rty, method)
                            && let Some(FnParam::Typed { ty: pte, .. }) = fdecl
                                .params
                                .iter()
                                .filter(|p| matches!(p, FnParam::Typed { .. }))
                                .nth(i)
                        {
                            return self.try_resolve_under(
                                pte,
                                imp_mod,
                                Some(base_rty),
                                Some(&imp_subst),
                                &BTreeMap::new(),
                                &BTreeMap::new(),
                            );
                        }
                        None
                    });
                    if let Some(sig) = self.scan_expr_for_closure_sig(name, a, arg_exp) {
                        return Some(sig);
                    }
                }
                self.scan_expr_for_closure_sig(name, receiver, None)
            }
            ExprKind::Closure { params, body, .. } => {
                if params.iter().any(|cp| pat_binds_name(&cp.pat, name)) {
                    return None;
                }
                let mark = self.hint_env.len();
                for cp in params {
                    if let Some(te) = &cp.ty
                        && !type_expr_has_infer(te)
                        && let Ok(pt) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                    {
                        self.push_pat_hint_bindings(&cp.pat, pt, name);
                    }
                }
                let res = self.scan_expr_for_closure_sig(name, body, None);
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::Block { block, .. } => {
                self.infer_closure_sig_hint(name, &block.stmts, block.tail.as_deref(), expected)
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => self
                .scan_expr_for_closure_sig(name, cond, None)
                .or_else(|| {
                    let mark = self.hint_env.len();
                    self.push_cond_let_bindings(cond, name);
                    let res = self.infer_closure_sig_hint(
                        name,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        expected,
                    );
                    self.hint_env.truncate(mark);
                    res
                })
                .or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_for_closure_sig(name, e, expected))
                }),
            ExprKind::IfLet {
                pat,
                scrutinee,
                then_blk,
                else_expr,
            } => {
                if let Some(sig) = self.scan_expr_for_closure_sig(name, scrutinee, None) {
                    return Some(sig);
                }
                let mark = self.hint_env.len();
                if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                    self.push_pat_hint_bindings(pat, sty, name);
                }
                let then_sig = self.infer_closure_sig_hint(
                    name,
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    expected,
                );
                self.hint_env.truncate(mark);
                then_sig.or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_for_closure_sig(name, e, expected))
                })
            }
            ExprKind::Tuple(es) | ExprKind::Array(es) => {
                for e in es {
                    if let Some(sig) = self.scan_expr_for_closure_sig(name, e, None) {
                        return Some(sig);
                    }
                }
                None
            }
            ExprKind::StructLit {
                path, fields, base, ..
            } => {
                let struct_ty = self.sema.resolve_type_path(path, self.mod_id, self.self_ty);
                for (fname, fval) in fields {
                    let fval_inner = match &fval.kind {
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr,
                        } => expr.as_ref(),
                        _ => fval,
                    };
                    if is_var_path(fval_inner, name)
                        && let Some(st_ty) = struct_ty
                        && let TypeKind::Struct(st) = self.sema.types.get(st_ty).clone()
                        && let Some(fi) = st.fields.iter().find(|f| f.name == *fname)
                    {
                        let inner_ft = self.sema.types.deref_inner(fi.ty).unwrap_or(fi.ty);
                        match self.sema.types.get(inner_ft).clone() {
                            TypeKind::DynTrait(dt) if dt.fn_sig.is_some() => {
                                let (ps, r) = dt.fn_sig.unwrap();
                                return Some((ps, Some(r)));
                            }
                            TypeKind::FnPtr(fp) => {
                                return Some((fp.params, Some(fp.ret)));
                            }
                            _ => {}
                        }
                    }
                    let field_exp = struct_ty.and_then(|st_ty| match self.sema.types.get(st_ty) {
                        TypeKind::Struct(st) => {
                            st.fields.iter().find(|f| f.name == *fname).map(|f| f.ty)
                        }
                        _ => None,
                    });
                    if let Some(sig) = self.scan_expr_for_closure_sig(name, fval, field_exp) {
                        return Some(sig);
                    }
                }
                base.as_deref()
                    .and_then(|b| self.scan_expr_for_closure_sig(name, b, None))
            }
            ExprKind::For {
                pat, iter, body, ..
            } => {
                if let Some(sig) = self.scan_expr_for_closure_sig(name, iter, None) {
                    return Some(sig);
                }
                let mark = self.hint_env.len();
                if let Some(et) = self.infer_for_iter_elem_ty(iter, true).or_else(|| {
                    if let PatKind::Ident {
                        name: sname,
                        subpat: None,
                        ..
                    } = &pat.kind
                        && sname != name
                    {
                        self.scan_stmts_for_var_hint(sname, &body.stmts, body.tail.as_deref(), None)
                    } else {
                        None
                    }
                }) {
                    self.push_pat_hint_bindings(pat, et, name);
                }
                let res =
                    self.infer_closure_sig_hint(name, &body.stmts, body.tail.as_deref(), None);
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::While { cond, body, .. } => self
                .scan_expr_for_closure_sig(name, cond, None)
                .or_else(|| {
                    self.infer_closure_sig_hint(name, &body.stmts, body.tail.as_deref(), None)
                }),
            ExprKind::WhileLet {
                pat,
                scrutinee,
                body,
                ..
            } => {
                if let Some(sig) = self.scan_expr_for_closure_sig(name, scrutinee, None) {
                    return Some(sig);
                }
                let mark = self.hint_env.len();
                if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                    self.push_pat_hint_bindings(pat, sty, name);
                }
                let res =
                    self.infer_closure_sig_hint(name, &body.stmts, body.tail.as_deref(), None);
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::Loop { body, .. } => {
                self.infer_closure_sig_hint(name, &body.stmts, body.tail.as_deref(), None)
            }
            ExprKind::Match { scrutinee, arms } => {
                if let Some(sig) = self.scan_expr_for_closure_sig(name, scrutinee, None) {
                    return Some(sig);
                }
                let sty = self.quick_infer_expr_ty(scrutinee);
                let arm_expected = expected.or_else(|| {
                    // Infer expected match type from sibling arms not mentioning `name`,
                    // merging tuple slots across arms when some arms contain `None`.
                    let mut tuple_slots: Option<Vec<Option<TypeId>>> = None;
                    for arm in arms {
                        if expr_mentions_ident(&arm.body, name) {
                            continue;
                        }
                        let mark = self.hint_env.len();
                        if let Some(st) = sty {
                            self.push_pat_hint_bindings(&arm.pat, st, name);
                        }
                        let direct = self.quick_infer_expr_ty_ex(&arm.body, false);
                        if let Some(dt) = direct
                            && dt != TY_NEVER
                            && !self.sema.types.is_unsized(dt)
                        {
                            self.hint_env.truncate(mark);
                            return Some(dt);
                        }
                        let tail_e = match &arm.body.kind {
                            ExprKind::Block { block, .. } => {
                                for st in &block.stmts {
                                    if let StmtKind::Let { pat, ty, init, .. } = &st.kind {
                                        let bty = ty
                                            .as_ref()
                                            .filter(|te| !type_expr_has_infer(te))
                                            .and_then(|te| {
                                                self.sema
                                                    .resolve_type(te, self.mod_id, self.self_ty)
                                                    .ok()
                                            })
                                            .or_else(|| {
                                                init.as_ref().and_then(|ie| {
                                                    self.quick_infer_expr_ty_ex(ie, false)
                                                })
                                            });
                                        if let Some(bt) = bty {
                                            self.push_pat_hint_bindings(pat, bt, name);
                                        }
                                    }
                                }
                                block.tail.as_deref()
                            }
                            _ => Some(&arm.body),
                        };
                        if let Some(Expr {
                            kind: ExprKind::Tuple(es),
                            ..
                        }) = tail_e
                            && !es.is_empty()
                        {
                            let slots = tuple_slots.get_or_insert_with(|| vec![None; es.len()]);
                            if slots.len() == es.len() {
                                for (slot, e) in slots.iter_mut().zip(es.iter()) {
                                    if slot.is_none()
                                        && let Some(et) = self.quick_infer_expr_ty_ex(e, false)
                                        && et != TY_NEVER
                                        && !self.sema.types.is_unsized(et)
                                    {
                                        *slot = Some(et);
                                    }
                                }
                            }
                        }
                        self.hint_env.truncate(mark);
                    }
                    tuple_slots.and_then(|slots| {
                        slots
                            .into_iter()
                            .collect::<Option<Vec<TypeId>>>()
                            .map(|elems| self.sema.types.intern_tuple(elems))
                    })
                });
                let mut merged: Option<(Vec<TypeId>, Option<TypeId>)> = None;
                for arm in arms {
                    let mark = self.hint_env.len();
                    let pat_ty = match &arm.pat.kind {
                        PatKind::TupleStruct { path, .. } | PatKind::Struct { path, .. } => self
                            .sema
                            .resolve_enum_variant_path(path, self.mod_id, self.self_ty)
                            .map(|(ety, _)| ety)
                            .or_else(|| {
                                self.sema.resolve_type_path(path, self.mod_id, self.self_ty)
                            }),
                        _ => None,
                    };
                    let eff_st = match (sty, pat_ty) {
                        (Some(st), Some(pt))
                            if self.sema.types.deref_inner(st).unwrap_or(st) != pt =>
                        {
                            Some(pt)
                        }
                        (Some(st), _) => Some(st),
                        (None, Some(pt)) => Some(pt),
                        (None, None) => arm_expected.filter(|&exp| {
                            matches!(
                                &arm.pat.kind,
                                PatKind::TupleStruct { path, elems, .. }
                                    if path.last().map(String::as_str) == Some("Some")
                                        && elems.len() == 1
                            ) && self
                                .sema
                                .mono_type_origin
                                .get(&exp)
                                .is_some_and(|&(og, _)| Some(og) == self.sema.core_option_gid())
                        }),
                    };
                    if let Some(st) = eff_st {
                        self.push_pat_hint_bindings(&arm.pat, st, name);
                    }
                    let res = arm
                        .guard
                        .as_ref()
                        .and_then(|g| self.scan_expr_for_closure_sig(name, g, Some(TY_BOOL)))
                        .or_else(|| {
                            if let Some(g) = &arm.guard {
                                self.push_cond_let_bindings(g, name);
                            }
                            self.scan_expr_for_closure_sig(name, &arm.body, arm_expected)
                        });
                    self.hint_env.truncate(mark);
                    if let Some(sig) = res {
                        merged = Some(match merged {
                            None => sig,
                            Some((fp, fr)) => {
                                let merged_params = if fp.is_empty() {
                                    sig.0
                                } else if fp.len() == sig.0.len() {
                                    fp.iter()
                                        .zip(sig.0.iter())
                                        .map(|(&a, &b)| {
                                            if a == TY_I32
                                                && b != TY_I32
                                                && self.sema.types.is_int(b)
                                            {
                                                b
                                            } else if let Some(u) =
                                                self.unify_ref_deref_branch(a, b)
                                            {
                                                u
                                            } else {
                                                a
                                            }
                                        })
                                        .collect()
                                } else {
                                    fp
                                };
                                (merged_params, fr.or(sig.1))
                            }
                        });
                    }
                }
                merged
            }
            ExprKind::FormatPrint { args, .. } | ExprKind::Panic { args, .. } => {
                for a in args {
                    if let Some(sig) = self.scan_expr_for_closure_sig(name, a, None) {
                        return Some(sig);
                    }
                }
                None
            }
            ExprKind::FormatWrite { target, args, .. } => self
                .scan_expr_for_closure_sig(name, target, None)
                .or_else(|| {
                    for a in args {
                        if let Some(sig) = self.scan_expr_for_closure_sig(name, a, None) {
                            return Some(sig);
                        }
                    }
                    None
                }),
            ExprKind::Field { base, .. } => self.scan_expr_for_closure_sig(name, base, None),
            ExprKind::Async { body, .. } => {
                self.infer_closure_sig_hint(name, &body.stmts, body.tail.as_deref(), None)
            }
            _ => None,
        }
    }

    pub(super) fn method_param_closure_hint(
        &mut self,
        rty: TypeId,
        method: &str,
        arg_idx: usize,
    ) -> Option<(Vec<TypeId>, Option<TypeId>)> {
        let mut cur = rty;
        loop {
            if let Some((impl_idx, mut imp_subst, fdecl, _attrs, imp_mod, _file)) =
                self.sema.find_generic_impl_method(cur, method)
            {
                for gp in &fdecl.generics {
                    match gp {
                        GenericParam::Type { name, .. } => {
                            imp_subst.types.remove(name);
                        }
                        GenericParam::Const { name, .. } => {
                            imp_subst.consts.remove(name);
                        }
                    }
                }
                let typed_params: Vec<&TypeExpr> = fdecl
                    .params
                    .iter()
                    .filter_map(|p| match p {
                        FnParam::Typed { ty, .. } => Some(ty),
                        _ => None,
                    })
                    .collect();
                if let Some(&pte) = typed_params.get(arg_idx) {
                    let mut all_gens = self.sema.generic_impls[impl_idx].block.generics.clone();
                    all_gens.extend(fdecl.generics.iter().cloned());
                    if let Some(sig) = self.closure_hint_for_param(
                        pte,
                        &all_gens,
                        imp_mod,
                        Some(cur),
                        Some(&imp_subst),
                        &BTreeMap::new(),
                        &BTreeMap::new(),
                        None,
                    ) {
                        return Some(sig);
                    }
                }
            }
            if let Some((impl_idx, mut imp_subst, fdecl, _attrs, fn_mod, _file)) = self
                .sema
                .find_trait_impl_method_ex(cur, method, None, &[], true)
            {
                for gp in &fdecl.generics {
                    match gp {
                        GenericParam::Type { name, .. } => {
                            imp_subst.types.remove(name);
                        }
                        GenericParam::Const { name, .. } => {
                            imp_subst.consts.remove(name);
                        }
                    }
                }
                let typed_params: Vec<&TypeExpr> = fdecl
                    .params
                    .iter()
                    .filter_map(|p| match p {
                        FnParam::Typed { ty, .. } => Some(ty),
                        _ => None,
                    })
                    .collect();
                if let Some(&pte) = typed_params.get(arg_idx) {
                    if let Some(tid) = self.sema.trait_impls[impl_idx].trait_id {
                        let tr_mod = self.sema.traits[tid.0 as usize].mod_id;
                        let supers = self.sema.traits[tid.0 as usize].decl.supertraits.clone();
                        let entry = imp_subst
                            .trait_bound_args
                            .entry(String::from("Self"))
                            .or_default();
                        if !entry.iter().any(|(t, _)| *t == tid) {
                            entry.push((tid, Vec::new()));
                        }
                        for spath in &supers {
                            if let Some(stid) = self.sema.resolve_trait_path(spath, tr_mod)
                                && !entry.iter().any(|(t, _)| *t == stid)
                            {
                                entry.push((stid, Vec::new()));
                            }
                        }
                    }
                    let mut all_gens = self.sema.trait_impls[impl_idx].block.generics.clone();
                    all_gens.extend(fdecl.generics.iter().cloned());
                    if let Some(sig) = self.closure_hint_for_param(
                        pte,
                        &all_gens,
                        fn_mod,
                        Some(cur),
                        Some(&imp_subst),
                        &BTreeMap::new(),
                        &BTreeMap::new(),
                        None,
                    ) {
                        return Some(sig);
                    }
                }
            }
            if let TypeKind::Ref { inner, .. } = self.sema.types.get(cur)
                && !self.sema.types.is_unsized(*inner)
            {
                cur = *inner;
                continue;
            }
            break;
        }
        None
    }

    pub(super) fn infer_generic_enum_from_push_args(
        &mut self,
        var: &str,
        methods: &[&str],
        stmts: &[Stmt],
        default_nums: bool,
        span: Span,
    ) -> Option<TypeId> {
        let mut target_gid: Option<GenericTypeId> = None;
        let mut conflict = false;
        let mut inf_types: BTreeMap<String, TypeId> = BTreeMap::new();
        let mut inf_consts: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
        self.collect_generic_enum_push_args_stmts(
            var,
            methods,
            stmts,
            None,
            default_nums,
            &mut target_gid,
            &mut conflict,
            &mut inf_types,
            &mut inf_consts,
        );
        if conflict {
            return None;
        }
        let egid = target_gid?;
        let tpl = self.sema.generic_types[egid.0 as usize].clone();
        let (_, mono_args) = self
            .finalize_generic_bindings(
                &tpl.name,
                &tpl.generics,
                &inf_types,
                &inf_consts,
                tpl.mod_id,
                span,
            )
            .ok()?;
        self.sema
            .instantiate_generic_type_mono(egid, mono_args, span)
            .ok()
    }

    #[allow(clippy::too_many_arguments)]
    fn collect_generic_enum_push_args_stmts(
        &mut self,
        var: &str,
        methods: &[&str],
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
        target_gid: &mut Option<GenericTypeId>,
        conflict: &mut bool,
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
    ) {
        let mark = self.hint_env.len();
        for (si, st) in stmts.iter().enumerate() {
            if *conflict {
                break;
            }
            match &st.kind {
                StmtKind::Expr { expr, .. } => {
                    self.collect_generic_enum_push_args_expr(
                        var,
                        methods,
                        expr,
                        default_nums,
                        target_gid,
                        conflict,
                        inf_types,
                        inf_consts,
                    );
                }
                StmtKind::Let {
                    pat,
                    ty,
                    init,
                    else_blk,
                    ..
                } => {
                    if let Some(ie) = init {
                        if let PatKind::Ident {
                            name: cname,
                            subpat: None,
                            ..
                        } = &pat.kind
                            && let ExprKind::Closure {
                                params: cparams,
                                body: cbody,
                                ..
                            } = &ie.kind
                            && !cparams.iter().any(|cp| pat_binds_name(&cp.pat, var))
                        {
                            fn find_call_args<'a>(
                                cname: &str,
                                arity: usize,
                                stmts: &'a [Stmt],
                                tail: Option<&'a Expr>,
                            ) -> Option<&'a [Expr]> {
                                fn in_expr<'a>(
                                    cname: &str,
                                    arity: usize,
                                    e: &'a Expr,
                                ) -> Option<&'a [Expr]> {
                                    match &e.kind {
                                        ExprKind::Call { callee, args }
                                            if args.len() == arity
                                                && is_var_path(callee, cname) =>
                                        {
                                            Some(args.as_slice())
                                        }
                                        ExprKind::Call { callee, args } => {
                                            in_expr(cname, arity, callee).or_else(|| {
                                                args.iter().find_map(|a| in_expr(cname, arity, a))
                                            })
                                        }
                                        ExprKind::Block { block, .. }
                                        | ExprKind::Loop { body: block, .. } => find_call_args(
                                            cname,
                                            arity,
                                            &block.stmts,
                                            block.tail.as_deref(),
                                        ),
                                        ExprKind::If {
                                            cond,
                                            then_blk,
                                            else_expr,
                                        } => in_expr(cname, arity, cond)
                                            .or_else(|| {
                                                find_call_args(
                                                    cname,
                                                    arity,
                                                    &then_blk.stmts,
                                                    then_blk.tail.as_deref(),
                                                )
                                            })
                                            .or_else(|| {
                                                else_expr
                                                    .as_deref()
                                                    .and_then(|ee| in_expr(cname, arity, ee))
                                            }),
                                        _ => None,
                                    }
                                }
                                for s in stmts {
                                    match &s.kind {
                                        StmtKind::Expr { expr, .. } => {
                                            if let Some(a) = in_expr(cname, arity, expr) {
                                                return Some(a);
                                            }
                                        }
                                        StmtKind::Let { init: Some(e), .. } => {
                                            if let Some(a) = in_expr(cname, arity, e) {
                                                return Some(a);
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                                tail.and_then(|t| in_expr(cname, arity, t))
                            }
                            let cmark = self.hint_env.len();
                            let call_args_opt =
                                find_call_args(cname, cparams.len(), &stmts[si + 1..], tail);
                            for (pi, cp) in cparams.iter().enumerate() {
                                let pty = cp
                                    .ty
                                    .as_ref()
                                    .filter(|te| !type_expr_has_infer(te))
                                    .and_then(|te| {
                                        self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                    })
                                    .or_else(|| {
                                        call_args_opt.and_then(|ca| {
                                            self.quick_infer_expr_ty_ex(&ca[pi], default_nums)
                                        })
                                    });
                                if let Some(pt) = pty {
                                    self.push_pat_hint_bindings(&cp.pat, pt, var);
                                }
                            }
                            self.collect_generic_enum_push_args_expr(
                                var,
                                methods,
                                cbody,
                                default_nums,
                                target_gid,
                                conflict,
                                inf_types,
                                inf_consts,
                            );
                            self.hint_env.truncate(cmark);
                        } else {
                            self.collect_generic_enum_push_args_expr(
                                var,
                                methods,
                                ie,
                                default_nums,
                                target_gid,
                                conflict,
                                inf_types,
                                inf_consts,
                            );
                        }
                    }
                    if let Some(eb) = else_blk {
                        self.collect_generic_enum_push_args_stmts(
                            var,
                            methods,
                            &eb.stmts,
                            eb.tail.as_deref(),
                            default_nums,
                            target_gid,
                            conflict,
                            inf_types,
                            inf_consts,
                        );
                    }
                    if pat_binds_name(pat, var) {
                        break;
                    }
                    let bty = ty
                        .as_ref()
                        .filter(|te| !type_expr_has_infer(te))
                        .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok())
                        .or_else(|| init.as_ref().and_then(|ie| self.quick_infer_expr_ty(ie)));
                    if let Some(bt) = bty {
                        self.push_pat_hint_bindings(pat, bt, var);
                    } else if let PatKind::Ident {
                        name: lname,
                        subpat: None,
                        ..
                    } = &pat.kind
                        && let Some(ie) = init
                        && {
                            fn expr_calls_var_with_local(
                                var: &str,
                                methods: &[&str],
                                lname: &str,
                                e: &Expr,
                            ) -> bool {
                                match &e.kind {
                                    ExprKind::MethodCall {
                                        receiver,
                                        method,
                                        args,
                                        ..
                                    } => {
                                        (methods.contains(&method.as_str())
                                            && args.len() == 1
                                            && is_var_path(receiver, var)
                                            && is_var_path(&args[0], lname))
                                            || expr_calls_var_with_local(
                                                var, methods, lname, receiver,
                                            )
                                            || args.iter().any(|a| {
                                                expr_calls_var_with_local(var, methods, lname, a)
                                            })
                                    }
                                    ExprKind::Call { callee, args } => {
                                        expr_calls_var_with_local(var, methods, lname, callee)
                                            || args.iter().any(|a| {
                                                expr_calls_var_with_local(var, methods, lname, a)
                                            })
                                    }
                                    ExprKind::Match { scrutinee, arms } => {
                                        expr_calls_var_with_local(var, methods, lname, scrutinee)
                                            || arms.iter().any(|a| {
                                                expr_calls_var_with_local(
                                                    var, methods, lname, &a.body,
                                                )
                                            })
                                    }
                                    ExprKind::If {
                                        cond,
                                        then_blk,
                                        else_expr,
                                    } => {
                                        expr_calls_var_with_local(var, methods, lname, cond)
                                            || stmts_call_var_with_local(
                                                var,
                                                methods,
                                                lname,
                                                &then_blk.stmts,
                                                then_blk.tail.as_deref(),
                                            )
                                            || else_expr.as_deref().is_some_and(|ee| {
                                                expr_calls_var_with_local(var, methods, lname, ee)
                                            })
                                    }
                                    ExprKind::IfLet {
                                        scrutinee,
                                        then_blk,
                                        else_expr,
                                        ..
                                    } => {
                                        expr_calls_var_with_local(var, methods, lname, scrutinee)
                                            || stmts_call_var_with_local(
                                                var,
                                                methods,
                                                lname,
                                                &then_blk.stmts,
                                                then_blk.tail.as_deref(),
                                            )
                                            || else_expr.as_deref().is_some_and(|ee| {
                                                expr_calls_var_with_local(var, methods, lname, ee)
                                            })
                                    }
                                    ExprKind::Block { block, .. }
                                    | ExprKind::Loop { body: block, .. }
                                    | ExprKind::While { body: block, .. }
                                    | ExprKind::WhileLet { body: block, .. }
                                    | ExprKind::For { body: block, .. } => {
                                        stmts_call_var_with_local(
                                            var,
                                            methods,
                                            lname,
                                            &block.stmts,
                                            block.tail.as_deref(),
                                        )
                                    }
                                    ExprKind::Try(inner)
                                    | ExprKind::Unary { expr: inner, .. }
                                    | ExprKind::Field { base: inner, .. } => {
                                        expr_calls_var_with_local(var, methods, lname, inner)
                                    }
                                    _ => false,
                                }
                            }
                            fn stmts_call_var_with_local(
                                var: &str,
                                methods: &[&str],
                                lname: &str,
                                stmts: &[Stmt],
                                tail: Option<&Expr>,
                            ) -> bool {
                                for s in stmts {
                                    match &s.kind {
                                        StmtKind::Expr { expr, .. } => {
                                            if expr_calls_var_with_local(var, methods, lname, expr)
                                            {
                                                return true;
                                            }
                                        }
                                        StmtKind::Let { pat, init, .. } => {
                                            if let Some(e) = init
                                                && expr_calls_var_with_local(var, methods, lname, e)
                                            {
                                                return true;
                                            }
                                            if pat_binds_name(pat, lname) {
                                                return false;
                                            }
                                        }
                                        StmtKind::Item(_) => {}
                                    }
                                }
                                tail.is_some_and(|t| {
                                    expr_calls_var_with_local(var, methods, lname, t)
                                })
                            }
                            stmts_call_var_with_local(var, methods, lname, &stmts[si + 1..], tail)
                        }
                    {
                        self.unify_generic_enum_variant_push_arg(
                            ie,
                            default_nums,
                            target_gid,
                            conflict,
                            inf_types,
                            inf_consts,
                        );
                    }
                }
                StmtKind::Item(_) => {}
            }
        }
        if !*conflict && let Some(t) = tail {
            self.collect_generic_enum_push_args_expr(
                var,
                methods,
                t,
                default_nums,
                target_gid,
                conflict,
                inf_types,
                inf_consts,
            );
        }
        self.hint_env.truncate(mark);
    }

    #[allow(clippy::too_many_arguments)]
    fn unify_generic_enum_variant_push_arg(
        &mut self,
        arg: &Expr,
        default_nums: bool,
        target_gid: &mut Option<GenericTypeId>,
        conflict: &mut bool,
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
    ) {
        if let ExprKind::StructLit {
            path: spath,
            fields: sfields,
            ..
        } = &arg.kind
            && let Some((egid, vidx)) = self
                .sema
                .resolve_generic_enum_variant_path(spath, self.mod_id)
        {
            if let Some(prev) = *target_gid {
                if prev != egid {
                    *conflict = true;
                    return;
                }
            } else {
                *target_gid = Some(egid);
            }
            let tpl = self.sema.generic_types[egid.0 as usize].clone();
            if let crate::rust::sema::generics::GenericTypeKind::Enum(ed) = &tpl.kind
                && let Some(vdecl) = ed.variants.get(vidx)
                && let StructKind::Named(nfs) = &vdecl.kind
            {
                for (fname, fexpr) in sfields {
                    if let Some(nf) = nfs.iter().find(|f| f.name == *fname)
                        && let Some(at) = self.quick_infer_expr_ty_ex(fexpr, default_nums)
                    {
                        self.sema.unify_type_expr(
                            &nf.ty,
                            at,
                            &tpl.generics,
                            inf_types,
                            inf_consts,
                            tpl.mod_id,
                            None,
                        );
                    }
                }
            }
            return;
        }
        let variant_parts: Option<(&[String], &[Expr])> = match &arg.kind {
            ExprKind::Call { callee, args: ca } => match &callee.kind {
                ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } if parent_ty_args.is_empty() && ty_args.is_empty() => Some((segs, ca)),
                _ => None,
            },
            ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } if parent_ty_args.is_empty() && ty_args.is_empty() => Some((segs, &[])),
            _ => None,
        };
        if let Some((segs, cargs)) = variant_parts
            && let Some((egid, vidx)) = self
                .sema
                .resolve_generic_enum_variant_path(segs, self.mod_id)
        {
            if let Some(prev) = *target_gid {
                if prev != egid {
                    *conflict = true;
                    return;
                }
            } else {
                *target_gid = Some(egid);
            }
            let tpl = self.sema.generic_types[egid.0 as usize].clone();
            if let crate::rust::sema::generics::GenericTypeKind::Enum(ed) = &tpl.kind
                && let Some(vdecl) = ed.variants.get(vidx)
                && let StructKind::Tuple(tfs) = &vdecl.kind
                && tfs.len() == cargs.len()
            {
                for (vf, ca) in tfs.iter().zip(cargs.iter()) {
                    if let Some(at) = self.quick_infer_expr_ty_ex(ca, default_nums) {
                        self.sema.unify_type_expr(
                            &vf.ty,
                            at,
                            &tpl.generics,
                            inf_types,
                            inf_consts,
                            tpl.mod_id,
                            None,
                        );
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn collect_generic_enum_push_args_expr(
        &mut self,
        var: &str,
        methods: &[&str],
        expr: &Expr,
        default_nums: bool,
        target_gid: &mut Option<GenericTypeId>,
        conflict: &mut bool,
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
    ) {
        if *conflict {
            return;
        }
        match &expr.kind {
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } => {
                if methods.contains(&method.as_str())
                    && args.len() == 1
                    && is_var_path(receiver, var)
                {
                    self.unify_generic_enum_variant_push_arg(
                        &args[0],
                        default_nums,
                        target_gid,
                        conflict,
                        inf_types,
                        inf_consts,
                    );
                    return;
                }
                self.collect_generic_enum_push_args_expr(
                    var,
                    methods,
                    receiver,
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                for a in args {
                    self.collect_generic_enum_push_args_expr(
                        var,
                        methods,
                        a,
                        default_nums,
                        target_gid,
                        conflict,
                        inf_types,
                        inf_consts,
                    );
                }
            }
            ExprKind::Call { callee, args } => {
                self.collect_generic_enum_push_args_expr(
                    var,
                    methods,
                    callee,
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                for a in args {
                    self.collect_generic_enum_push_args_expr(
                        var,
                        methods,
                        a,
                        default_nums,
                        target_gid,
                        conflict,
                        inf_types,
                        inf_consts,
                    );
                }
            }
            ExprKind::Closure { params, body, .. } => {
                if params.iter().any(|cp| pat_binds_name(&cp.pat, var)) {
                    return;
                }
                let mark = self.hint_env.len();
                for p in params {
                    if let Some(te) = &p.ty
                        && !type_expr_has_infer(te)
                        && let Ok(pt) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                    {
                        self.push_pat_hint_bindings(&p.pat, pt, var);
                    }
                }
                self.collect_generic_enum_push_args_expr(
                    var,
                    methods,
                    body,
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                self.hint_env.truncate(mark);
            }
            ExprKind::Block { block, .. }
            | ExprKind::Loop { body: block, .. }
            | ExprKind::Async { body: block, .. } => {
                self.collect_generic_enum_push_args_stmts(
                    var,
                    methods,
                    &block.stmts,
                    block.tail.as_deref(),
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
            }
            ExprKind::While { cond, body, .. } => {
                self.collect_generic_enum_push_args_expr(
                    var,
                    methods,
                    cond,
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                self.collect_generic_enum_push_args_stmts(
                    var,
                    methods,
                    &body.stmts,
                    body.tail.as_deref(),
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
            }
            ExprKind::WhileLet {
                pat,
                scrutinee,
                body,
                ..
            } => {
                self.collect_generic_enum_push_args_expr(
                    var,
                    methods,
                    scrutinee,
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                let mark = self.hint_env.len();
                if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                    self.push_pat_hint_bindings(pat, sty, var);
                } else {
                    let mut pnames = alloc::collections::BTreeSet::new();
                    super::super::closures::collect_pat_bindings(pat, &mut pnames);
                    for pn in pnames {
                        if pn != var {
                            self.hint_env.push((pn, None));
                        }
                    }
                }
                self.collect_generic_enum_push_args_stmts(
                    var,
                    methods,
                    &body.stmts,
                    body.tail.as_deref(),
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                self.hint_env.truncate(mark);
            }
            ExprKind::For {
                pat, iter, body, ..
            } => {
                self.collect_generic_enum_push_args_expr(
                    var,
                    methods,
                    iter,
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                let mark = self.hint_env.len();
                if let Some(et) = self.infer_for_iter_elem_ty(iter, true) {
                    self.push_pat_hint_bindings(pat, et, var);
                }
                self.collect_generic_enum_push_args_stmts(
                    var,
                    methods,
                    &body.stmts,
                    body.tail.as_deref(),
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                self.hint_env.truncate(mark);
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                self.collect_generic_enum_push_args_expr(
                    var,
                    methods,
                    cond,
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                self.collect_generic_enum_push_args_stmts(
                    var,
                    methods,
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                if let Some(ee) = else_expr {
                    self.collect_generic_enum_push_args_expr(
                        var,
                        methods,
                        ee,
                        default_nums,
                        target_gid,
                        conflict,
                        inf_types,
                        inf_consts,
                    );
                }
            }
            ExprKind::IfLet {
                pat,
                scrutinee,
                then_blk,
                else_expr,
            } => {
                self.collect_generic_enum_push_args_expr(
                    var,
                    methods,
                    scrutinee,
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                let mark = self.hint_env.len();
                if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                    self.push_pat_hint_bindings(pat, sty, var);
                } else {
                    let mut pnames = alloc::collections::BTreeSet::new();
                    super::super::closures::collect_pat_bindings(pat, &mut pnames);
                    for pn in pnames {
                        if pn != var {
                            self.hint_env.push((pn, None));
                        }
                    }
                }
                self.collect_generic_enum_push_args_stmts(
                    var,
                    methods,
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                self.hint_env.truncate(mark);
                if let Some(ee) = else_expr {
                    self.collect_generic_enum_push_args_expr(
                        var,
                        methods,
                        ee,
                        default_nums,
                        target_gid,
                        conflict,
                        inf_types,
                        inf_consts,
                    );
                }
            }
            ExprKind::Match { scrutinee, arms } => {
                self.collect_generic_enum_push_args_expr(
                    var,
                    methods,
                    scrutinee,
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                let sty = self.quick_infer_expr_ty(scrutinee);
                for arm in arms {
                    let mark = self.hint_env.len();
                    if let Some(st) = sty {
                        self.push_pat_hint_bindings(&arm.pat, st, var);
                    }
                    self.collect_generic_enum_push_args_expr(
                        var,
                        methods,
                        &arm.body,
                        default_nums,
                        target_gid,
                        conflict,
                        inf_types,
                        inf_consts,
                    );
                    self.hint_env.truncate(mark);
                }
            }
            ExprKind::Try(inner)
            | ExprKind::Unary { expr: inner, .. }
            | ExprKind::Field { base: inner, .. } => {
                self.collect_generic_enum_push_args_expr(
                    var,
                    methods,
                    inner,
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
            }
            _ => {}
        }
    }

    fn blanket_fn_trait_method_closure_hint(
        &mut self,
        method: &str,
        arg_count: usize,
        expected: Option<TypeId>,
    ) -> Option<(Vec<TypeId>, Option<TypeId>)> {
        fn subst_self_assocs(te: &TypeExpr, assocs: &[(String, TypeExpr)]) -> TypeExpr {
            let kind = match &te.kind {
                TypeExprKind::Path { segs, args } => {
                    if segs.len() == 2
                        && segs[0] == "Self"
                        && args.is_empty()
                        && let Some((_, rep)) = assocs.iter().find(|(n, _)| n == &segs[1])
                    {
                        return rep.clone();
                    }
                    TypeExprKind::Path {
                        segs: segs.clone(),
                        args: args
                            .iter()
                            .map(|ga| match ga {
                                GenericArg::Type(t) => {
                                    GenericArg::Type(subst_self_assocs(t, assocs))
                                }
                                GenericArg::Const(c) => GenericArg::Const(c.clone()),
                            })
                            .collect(),
                    }
                }
                TypeExprKind::Ref { mutable, inner } => TypeExprKind::Ref {
                    mutable: *mutable,
                    inner: Box::new(subst_self_assocs(inner, assocs)),
                },
                TypeExprKind::Tuple(es) => {
                    TypeExprKind::Tuple(es.iter().map(|e| subst_self_assocs(e, assocs)).collect())
                }
                other => other.clone(),
            };
            TypeExpr {
                kind,
                span: te.span,
            }
        }
        self.sema.sync_trait_impl_index();
        let cand_idxs: Vec<usize> = self
            .sema
            .trait_fn_bound_blanket_by_method
            .get(method)
            .cloned()
            .unwrap_or_default();
        for idx in cand_idxs {
            let imp_ref = &self.sema.trait_impls[idx];
            if let Some(tid) = imp_ref.trait_id {
                let in_scope = self.sema.modules[self.mod_id]
                    .traits
                    .values()
                    .any(|&t| t == tid)
                    || self.sema.modules[self.sema.traits[tid.0 as usize].mod_id].crate_root
                        == self.sema.modules[self.mod_id].crate_root;
                if !in_scope {
                    continue;
                }
            }
            if imp_ref.resolved_target.is_some() {
                continue;
            }
            let TypeExprKind::Path { segs, args } = &imp_ref.block.target.kind else {
                continue;
            };
            if segs.len() != 1 || !args.is_empty() {
                continue;
            }
            let pname = segs[0].as_str();
            let Some(fb) = imp_ref.block.generics.iter().find_map(|g| match g {
                GenericParam::Type {
                    name,
                    fn_bound: Some(fb),
                    ..
                } if name == pname => Some(fb.clone()),
                _ => None,
            }) else {
                continue;
            };
            let imp = self.sema.trait_impls[idx].clone();
            let Some((fdecl, _, fn_mod, _)) =
                self.sema.lookup_trait_impl_or_default_method(&imp, method)
            else {
                continue;
            };
            if !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                || fdecl.params.len() != arg_count + 1
            {
                continue;
            }
            let assocs: Vec<(String, TypeExpr)> = imp
                .block
                .items
                .iter()
                .filter_map(|it| match &it.kind {
                    ItemKind::TypeAlias { name, ty, .. } => Some((name.clone(), ty.clone())),
                    _ => None,
                })
                .collect();
            let mut inf_types = BTreeMap::new();
            let mut inf_consts = BTreeMap::new();
            if let (Some(ret_te), Some(exp)) = (&fdecl.ret, expected) {
                let sub_ret = subst_self_assocs(ret_te, &assocs);
                self.sema.unify_type_expr(
                    &sub_ret,
                    exp,
                    &imp.block.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    fn_mod,
                    None,
                );
            }
            let mut ptys = Vec::with_capacity(fb.params.len());
            let mut ok = true;
            for pte in &fb.params {
                if let Some(pt) =
                    self.try_resolve_under(pte, imp.mod_id, None, None, &inf_types, &inf_consts)
                {
                    ptys.push(pt);
                } else {
                    ok = false;
                    break;
                }
            }
            if !ok {
                continue;
            }
            let ret_opt = fb.ret.as_deref().and_then(|rte| {
                self.try_resolve_under(rte, imp.mod_id, None, None, &inf_types, &inf_consts)
            });
            return Some((ptys, ret_opt));
        }
        None
    }

    /// Infer the return type of `var.into_inner()` from its usage in `rem_stmts` / `tail`
    /// (e.g. `if let Some(err) = errors.into_inner() { Err(err) }` or `(val, errors.into_inner())`).
    fn infer_into_inner_usage_ty(
        &mut self,
        var: &str,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
    ) -> Option<TypeId> {
        let is_into_inner = |e: &Expr| -> bool {
            matches!(
                &e.kind,
                ExprKind::MethodCall { receiver, method, args, ty_args }
                    if method == "into_inner"
                        && args.is_empty()
                        && ty_args.is_empty()
                        && is_var_path(receiver, var)
            )
        };
        let check_expr_usage = |this: &mut Self, e: &Expr, exp: Option<TypeId>| -> Option<TypeId> {
            if is_into_inner(e) {
                return exp;
            }
            if let ExprKind::Tuple(es) = &e.kind
                && let Some(et) = exp
                && let TypeKind::Tuple(tt) = this.sema.types.get(et).clone()
                && tt.elems.len() == es.len()
            {
                for (sub, &sub_ty) in es.iter().zip(tt.elems.iter()) {
                    if is_into_inner(sub) {
                        return Some(sub_ty);
                    }
                }
            }
            if let ExprKind::IfLet {
                pat,
                scrutinee,
                then_blk,
                ..
            } = &e.kind
                && is_into_inner(scrutinee)
                && let PatKind::TupleStruct { path, elems, .. } = &pat.kind
                && elems.len() == 1
                && path.last().map(String::as_str) == Some("Some")
                && let PatKind::Ident {
                    name: bname,
                    subpat: None,
                    ..
                } = &elems[0].kind
                && let Some(inner_ty) =
                    this.infer_local_hint(bname, &then_blk.stmts, then_blk.tail.as_deref(), exp)
                && let Some(opt_gid) = this.sema.core_option_gid()
            {
                return this
                    .sema
                    .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(inner_ty)], e.span)
                    .ok();
            }
            None
        };
        for st in rem_stmts {
            match &st.kind {
                StmtKind::Expr { expr, .. } => {
                    if let Some(t) = check_expr_usage(self, expr, None) {
                        return Some(t);
                    }
                }
                StmtKind::Let {
                    ty, init: Some(ie), ..
                } => {
                    let ann = ty
                        .as_ref()
                        .filter(|te| !type_expr_has_infer(te))
                        .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok());
                    if let Some(t) = check_expr_usage(self, ie, ann) {
                        return Some(t);
                    }
                }
                _ => {}
            }
        }
        if let Some(t) = tail {
            return check_expr_usage(self, t, block_expected);
        }
        None
    }

    /// Infer unified return types for sibling closures placed into a common array
    /// (e.g. `futures::select!` poller closures returning `Option<Poll<__PrivResult<T0, T1>>>`).
    pub(super) fn infer_block_closure_array_ret_hints(
        &mut self,
        stmts: &[Stmt],
    ) -> BTreeMap<String, TypeId> {
        let mut out = BTreeMap::new();
        let Some(fut_tid) = self.sema.core_future_trait_id() else {
            return out;
        };
        let Some(poll_gid) = self.sema.core_poll_gid() else {
            return out;
        };
        let Some(opt_gid) = self.sema.core_option_gid() else {
            return out;
        };

        fn find_poll_map_variant(e: &Expr) -> Option<(&Expr, &[String], bool)> {
            match &e.kind {
                ExprKind::Block { block, .. } => block
                    .tail
                    .as_deref()
                    .and_then(find_poll_map_variant)
                    .or_else(|| {
                        block.stmts.iter().find_map(|st| match &st.kind {
                            StmtKind::Expr { expr, .. } => find_poll_map_variant(expr),
                            _ => None,
                        })
                    }),
                ExprKind::If {
                    then_blk,
                    else_expr,
                    ..
                } => then_blk
                    .tail
                    .as_deref()
                    .and_then(find_poll_map_variant)
                    .or_else(|| else_expr.as_deref().and_then(find_poll_map_variant)),
                ExprKind::Call { callee, args } if args.len() == 1 => {
                    let is_some = matches!(
                        &callee.kind,
                        ExprKind::Path { segs, .. } if segs.last().map(String::as_str) == Some("Some")
                    );
                    find_poll_map_variant(&args[0])
                        .map(|(r, vs, wrapped)| (r, vs, wrapped || is_some))
                }
                ExprKind::MethodCall {
                    receiver,
                    method,
                    args,
                    ..
                } if method == "map" && args.len() == 1 => {
                    if let ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args,
                    } = &args[0].kind
                        && parent_ty_args.is_empty()
                        && ty_args.is_empty()
                        && segs.len() >= 2
                    {
                        Some((receiver.as_ref(), segs.as_slice(), false))
                    } else {
                        None
                    }
                }
                _ => None,
            }
        }

        let mut closure_bodies: BTreeMap<&str, &Expr> = BTreeMap::new();
        for st in stmts {
            if let StmtKind::Let {
                pat:
                    Pat {
                        kind:
                            PatKind::Ident {
                                name, subpat: None, ..
                            },
                        ..
                    },
                ty: None,
                init:
                    Some(Expr {
                        kind:
                            ExprKind::Closure {
                                ret: None, body, ..
                            },
                        ..
                    }),
                ..
            } = &st.kind
            {
                closure_bodies.insert(name.as_str(), body.as_ref());
            }
        }
        if closure_bodies.is_empty() {
            return out;
        }

        for st in stmts {
            let StmtKind::Let {
                init:
                    Some(Expr {
                        kind: ExprKind::Array(elems),
                        span: arr_span,
                        ..
                    }),
                ..
            } = &st.kind
            else {
                continue;
            };
            if elems.is_empty() {
                continue;
            }
            let mut names: Vec<&str> = Vec::with_capacity(elems.len());
            let mut all_closures = true;
            for el in elems {
                if let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &el.kind
                    && segs.len() == 1
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && closure_bodies.contains_key(segs[0].as_str())
                {
                    names.push(segs[0].as_str());
                } else {
                    all_closures = false;
                    break;
                }
            }
            if !all_closures {
                continue;
            }
            let mut target_gid: Option<GenericTypeId> = None;
            let mut wrapped_some = false;
            let mut inf_types: BTreeMap<String, TypeId> = BTreeMap::new();
            let mut inf_consts: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
            let mut ok = true;
            for &cname in &names {
                let cbody = closure_bodies[cname];
                let Some((recv, vsegs, in_some)) = find_poll_map_variant(cbody) else {
                    ok = false;
                    break;
                };
                wrapped_some |= in_some;
                let Some((egid, vidx)) = self
                    .sema
                    .resolve_generic_enum_variant_path(vsegs, self.mod_id)
                else {
                    ok = false;
                    break;
                };
                if let Some(prev) = target_gid {
                    if prev != egid {
                        ok = false;
                        break;
                    }
                } else {
                    target_gid = Some(egid);
                }
                let fut_var_name = match &recv.kind {
                    ExprKind::Call { callee, args } if !args.is_empty() => {
                        let is_poll = matches!(
                            &callee.kind,
                            ExprKind::Path { segs, .. }
                                if matches!(segs.last().map(String::as_str), Some("poll_unpin" | "poll"))
                        );
                        if is_poll {
                            let mut a0 = &args[0];
                            while let ExprKind::Unary {
                                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                expr,
                            } = &a0.kind
                            {
                                a0 = expr;
                            }
                            if let ExprKind::Path { segs, .. } = &a0.kind
                                && segs.len() == 1
                            {
                                Some(segs[0].as_str())
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                let Some(mut cur_ty) = fut_var_name.and_then(|vn| self.capturable_var_ty(vn))
                else {
                    ok = false;
                    break;
                };
                let mut out_ty = self
                    .sema
                    .resolve_assoc_type(cur_ty, Some(fut_tid), "Output");
                for _ in 0..3 {
                    if out_ty.is_some() {
                        break;
                    }
                    let next = self
                        .sema
                        .pin_inner_ty(cur_ty)
                        .or_else(|| self.sema.types.deref_inner(cur_ty));
                    let Some(nt) = next else {
                        break;
                    };
                    if nt == cur_ty {
                        break;
                    }
                    cur_ty = nt;
                    out_ty = self
                        .sema
                        .resolve_assoc_type(cur_ty, Some(fut_tid), "Output");
                }
                let Some(out_ty) = out_ty else {
                    ok = false;
                    break;
                };
                let tpl = self.sema.generic_types[egid.0 as usize].clone();
                if let GenericTypeKind::Enum(ed) = &tpl.kind
                    && let Some(var) = ed.variants.get(vidx)
                    && let StructKind::Tuple(tfs) = &var.kind
                    && tfs.len() == 1
                {
                    self.sema.unify_type_expr_allow_never(
                        &tfs[0].ty,
                        out_ty,
                        &tpl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl.mod_id,
                        None,
                    );
                } else {
                    ok = false;
                    break;
                }
            }
            if !ok {
                continue;
            }
            let Some(egid) = target_gid else {
                continue;
            };
            let tpl = self.sema.generic_types[egid.0 as usize].clone();
            let mut margs = Vec::with_capacity(tpl.generics.len());
            let mut all_bound = true;
            for gp in &tpl.generics {
                match gp {
                    GenericParam::Type { name, .. } => {
                        if let Some(&t) = inf_types.get(name) {
                            margs.push(MonoArg::Type(t));
                        } else {
                            all_bound = false;
                            break;
                        }
                    }
                    GenericParam::Const { name, .. } => {
                        if let Some(&(v, _)) = inf_consts.get(name) {
                            margs.push(MonoArg::Const(v));
                        } else {
                            all_bound = false;
                            break;
                        }
                    }
                }
            }
            if !all_bound {
                continue;
            }
            let Ok(enum_ty) = self
                .sema
                .instantiate_generic_type_mono(egid, margs, *arr_span)
            else {
                continue;
            };
            let Ok(poll_ty) = self.sema.instantiate_generic_type_mono(
                poll_gid,
                vec![MonoArg::Type(enum_ty)],
                *arr_span,
            ) else {
                continue;
            };
            let ret_ty = if wrapped_some {
                let Ok(ot) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(poll_ty)],
                    *arr_span,
                ) else {
                    continue;
                };
                ot
            } else {
                poll_ty
            };
            for &cname in &names {
                out.insert(String::from(cname), ret_ty);
            }
        }
        out
    }

    pub(super) fn infer_collect_container_gid_from_uses(
        &mut self,
        name: &str,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<GenericTypeId> {
        fn scan_expr(this: &mut BodyChecker<'_>, name: &str, expr: &Expr) -> Option<GenericTypeId> {
            match &expr.kind {
                ExprKind::Try(inner)
                | ExprKind::Unary { expr: inner, .. }
                | ExprKind::Cast { expr: inner, .. }
                | ExprKind::Field { base: inner, .. } => scan_expr(this, name, inner),
                ExprKind::Call { callee, args } => {
                    if let ExprKind::Path { segs, .. } = &callee.kind
                        && let Some(gfid) = this.sema.resolve_generic_fn_path(segs, this.mod_id)
                    {
                        let (tpl_mod, typed_params) = {
                            let tpl = &this.sema.generic_fns[gfid.0 as usize];
                            let ps: Vec<TypeExpr> = tpl
                                .decl
                                .params
                                .iter()
                                .filter_map(|p| match p {
                                    FnParam::Typed { ty, .. } => Some(ty.clone()),
                                    _ => None,
                                })
                                .collect();
                            (tpl.mod_id, ps)
                        };
                        for (a, pte) in args.iter().zip(typed_params.iter()) {
                            if is_var_path(a, name)
                                && let TypeExprKind::Path {
                                    segs: psegs,
                                    args: pargs,
                                } = &pte.kind
                                && !pargs.is_empty()
                                && let Some(gid) =
                                    this.sema.resolve_generic_type_path(psegs, tpl_mod)
                            {
                                return Some(this.unwrap_generic_type_alias(gid));
                            }
                        }
                    } else if let ExprKind::Path { segs, .. } = &callee.kind
                        && segs.len() >= 2
                        && let Some(tgid) = this
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], this.mod_id)
                        && let Some((_, imp, fdecl, _)) =
                            this.sema.find_generic_impl_for_type_template(
                                this.unwrap_generic_type_alias(tgid),
                                segs.last().unwrap(),
                            )
                    {
                        let typed_params: Vec<&TypeExpr> = fdecl
                            .params
                            .iter()
                            .filter_map(|p| match p {
                                FnParam::Typed { pat, ty, .. }
                                    if !matches!(
                                        &pat.kind,
                                        PatKind::Ident { name: pn, .. } if pn == "self"
                                    ) =>
                                {
                                    Some(ty)
                                }
                                _ => None,
                            })
                            .collect();
                        for (a, pte) in args.iter().zip(typed_params.iter()) {
                            if is_var_path(a, name)
                                && let TypeExprKind::Path {
                                    segs: psegs,
                                    args: pargs,
                                } = &pte.kind
                                && !pargs.is_empty()
                                && let Some(gid) =
                                    this.sema.resolve_generic_type_path(psegs, imp.mod_id)
                            {
                                return Some(this.unwrap_generic_type_alias(gid));
                            }
                        }
                    }
                    for a in args {
                        if let Some(g) = scan_expr(this, name, a) {
                            return Some(g);
                        }
                    }
                    None
                }
                ExprKind::MethodCall {
                    receiver,
                    method,
                    args,
                    ..
                } => {
                    if let Some(rty_raw) = this.quick_infer_expr_ty(receiver) {
                        let rty = this.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
                        if let Some((_, _, fdecl, _, fn_mod, _)) = this
                            .sema
                            .find_generic_impl_method(rty, method)
                            .or_else(|| this.sema.find_trait_impl_method(rty, method, None))
                        {
                            let typed_params: Vec<&TypeExpr> = fdecl
                                .params
                                .iter()
                                .filter_map(|p| match p {
                                    FnParam::Typed { pat, ty, .. }
                                        if !matches!(
                                            &pat.kind,
                                            PatKind::Ident { name: pn, .. } if pn == "self"
                                        ) =>
                                    {
                                        Some(ty)
                                    }
                                    _ => None,
                                })
                                .collect();
                            for (a, pte) in args.iter().zip(typed_params.iter()) {
                                if is_var_path(a, name)
                                    && let TypeExprKind::Path {
                                        segs: psegs,
                                        args: pargs,
                                    } = &pte.kind
                                    && !pargs.is_empty()
                                    && let Some(gid) =
                                        this.sema.resolve_generic_type_path(psegs, fn_mod)
                                {
                                    return Some(this.unwrap_generic_type_alias(gid));
                                }
                            }
                        }
                    }
                    scan_expr(this, name, receiver)
                        .or_else(|| args.iter().find_map(|a| scan_expr(this, name, a)))
                }
                ExprKind::Block { block, .. } | ExprKind::Async { body: block, .. } => {
                    scan_stmts(this, name, &block.stmts, block.tail.as_deref())
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => scan_expr(this, name, cond)
                    .or_else(|| scan_stmts(this, name, &then_blk.stmts, then_blk.tail.as_deref()))
                    .or_else(|| else_expr.as_deref().and_then(|e| scan_expr(this, name, e))),
                ExprKind::IfLet {
                    scrutinee,
                    then_blk,
                    else_expr,
                    ..
                } => scan_expr(this, name, scrutinee)
                    .or_else(|| scan_stmts(this, name, &then_blk.stmts, then_blk.tail.as_deref()))
                    .or_else(|| else_expr.as_deref().and_then(|e| scan_expr(this, name, e))),
                ExprKind::Match { scrutinee, arms } => scan_expr(this, name, scrutinee)
                    .or_else(|| arms.iter().find_map(|a| scan_expr(this, name, &a.body))),
                _ => None,
            }
        }
        fn scan_stmts(
            this: &mut BodyChecker<'_>,
            name: &str,
            stmts: &[Stmt],
            tail: Option<&Expr>,
        ) -> Option<GenericTypeId> {
            for st in stmts {
                match &st.kind {
                    StmtKind::Let { pat, init, .. } => {
                        if let Some(ie) = init
                            && let Some(g) = scan_expr(this, name, ie)
                        {
                            return Some(g);
                        }
                        if pat_binds_name(pat, name) {
                            return None;
                        }
                    }
                    StmtKind::Expr { expr, .. } => {
                        if let Some(g) = scan_expr(this, name, expr) {
                            return Some(g);
                        }
                    }
                    StmtKind::Item(_) => {}
                }
            }
            tail.and_then(|t| scan_expr(this, name, t))
        }
        scan_stmts(self, name, rem_stmts, tail)
    }

    fn scan_stmts_for_iter_param_item_ty(
        &mut self,
        var: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        fn match_var_iter_arg(e: &Expr, var: &str) -> Option<bool> {
            let ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } = &e.kind
            else {
                return None;
            };
            if !args.is_empty() {
                return None;
            }
            match method.as_str() {
                "into_iter" if is_var_path(receiver, var) => Some(false),
                "iter" | "iter_mut" if is_var_path(receiver, var) => Some(true),
                "copied" | "cloned" => {
                    if let ExprKind::MethodCall {
                        receiver: r2,
                        method: m2,
                        args: a2,
                        ..
                    } = &receiver.kind
                        && a2.is_empty()
                        && matches!(m2.as_str(), "iter" | "iter_mut")
                        && is_var_path(r2, var)
                    {
                        Some(false)
                    } else {
                        None
                    }
                }
                _ => None,
            }
        }
        fn extract_param_iter_item(
            this: &mut BodyChecker<'_>,
            fdecl: &FnDecl,
            fn_mod: usize,
            imp_subst: Option<&SubstEnv>,
            arg_idx: usize,
            is_method: bool,
            is_ref: bool,
        ) -> Option<TypeId> {
            let param_idx = if is_method { arg_idx + 1 } else { arg_idx };
            let FnParam::Typed { ty: pte, .. } = fdecl.params.get(param_idx)? else {
                return None;
            };
            let item_te: Option<TypeExpr> = match &pte.kind {
                TypeExprKind::ImplTrait { assoc_bounds, .. } => assoc_bounds
                    .iter()
                    .find(|(_, an, _)| an == "Item")
                    .map(|(_, _, te)| te.clone()),
                TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                    let pname = &segs[0];
                    fdecl
                        .generics
                        .iter()
                        .find_map(|gp| {
                            if let GenericParam::Type {
                                name, assoc_bounds, ..
                            } = gp
                                && name == pname
                            {
                                assoc_bounds
                                    .iter()
                                    .find(|(_, an, _)| an == "Item")
                                    .map(|(_, _, te)| te.clone())
                            } else {
                                None
                            }
                        })
                        .or_else(|| {
                            fdecl
                                .where_assoc_bounds
                                .iter()
                                .find_map(|(lhs, _, an, rhs)| {
                                    if an == "Item"
                                        && matches!(
                                            &lhs.kind,
                                            TypeExprKind::Path { segs: ls, args: la }
                                                if ls.len() == 1 && la.is_empty() && &ls[0] == pname
                                        )
                                    {
                                        Some(rhs.clone())
                                    } else {
                                        None
                                    }
                                })
                        })
                }
                _ => None,
            };
            let ite = item_te?;
            if type_expr_has_infer(&ite) {
                return None;
            }
            if let Some(sub) = imp_subst {
                this.sema.push_subst(sub.clone());
            }
            let res = this.sema.resolve_type(&ite, fn_mod, None).ok();
            if imp_subst.is_some() {
                this.sema.pop_subst();
            }
            res.map(|t| {
                if is_ref {
                    this.sema.types.deref_inner(t).unwrap_or(t)
                } else {
                    t
                }
            })
        }
        fn scan_expr(this: &mut BodyChecker<'_>, var: &str, expr: &Expr) -> Option<TypeId> {
            match &expr.kind {
                ExprKind::MethodCall {
                    receiver,
                    method,
                    args,
                    ..
                } => {
                    for (ai, a) in args.iter().enumerate() {
                        if let Some(is_ref) = match_var_iter_arg(a, var)
                            && let Some(mut rty) = this.quick_infer_expr_ty(receiver)
                        {
                            for _ in 0..4 {
                                if let Some((_, imp_subst, fdecl, _, fn_mod, _)) =
                                    this.sema.find_generic_impl_method(rty, method)
                                    && let Some(it) = extract_param_iter_item(
                                        this,
                                        &fdecl,
                                        fn_mod,
                                        Some(&imp_subst),
                                        ai,
                                        true,
                                        is_ref,
                                    )
                                {
                                    return Some(it);
                                }
                                let next = this
                                    .sema
                                    .types
                                    .deref_inner(rty)
                                    .or_else(|| this.sema.box_inner_ty(rty));
                                if let Some(n) = next
                                    && n != rty
                                {
                                    rty = n;
                                } else {
                                    break;
                                }
                            }
                        }
                    }
                    scan_expr(this, var, receiver)
                        .or_else(|| args.iter().find_map(|a| scan_expr(this, var, a)))
                }
                ExprKind::Call { callee, args } => {
                    if let ExprKind::Path { segs, .. } = &callee.kind
                        && let Some(gfid) = this.sema.resolve_generic_fn_path(segs, this.mod_id)
                    {
                        let tpl = this.sema.generic_fns[gfid.0 as usize].clone();
                        for (ai, a) in args.iter().enumerate() {
                            if let Some(is_ref) = match_var_iter_arg(a, var)
                                && let Some(it) = extract_param_iter_item(
                                    this, &tpl.decl, tpl.mod_id, None, ai, false, is_ref,
                                )
                            {
                                return Some(it);
                            }
                        }
                    }
                    scan_expr(this, var, callee)
                        .or_else(|| args.iter().find_map(|a| scan_expr(this, var, a)))
                }
                ExprKind::Try(inner)
                | ExprKind::Unary { expr: inner, .. }
                | ExprKind::Cast { expr: inner, .. }
                | ExprKind::Field { base: inner, .. } => scan_expr(this, var, inner),
                ExprKind::Block { block, .. }
                | ExprKind::Loop { body: block, .. }
                | ExprKind::Async { body: block, .. } => {
                    scan_stmts(this, var, &block.stmts, block.tail.as_deref())
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => scan_expr(this, var, cond)
                    .or_else(|| scan_stmts(this, var, &then_blk.stmts, then_blk.tail.as_deref()))
                    .or_else(|| else_expr.as_deref().and_then(|e| scan_expr(this, var, e))),
                ExprKind::IfLet {
                    scrutinee,
                    then_blk,
                    else_expr,
                    ..
                } => scan_expr(this, var, scrutinee)
                    .or_else(|| scan_stmts(this, var, &then_blk.stmts, then_blk.tail.as_deref()))
                    .or_else(|| else_expr.as_deref().and_then(|e| scan_expr(this, var, e))),
                ExprKind::Match { scrutinee, arms } => scan_expr(this, var, scrutinee)
                    .or_else(|| arms.iter().find_map(|a| scan_expr(this, var, &a.body))),
                ExprKind::For { iter, body, .. } => scan_expr(this, var, iter)
                    .or_else(|| scan_stmts(this, var, &body.stmts, body.tail.as_deref())),
                ExprKind::While { cond, body, .. } => scan_expr(this, var, cond)
                    .or_else(|| scan_stmts(this, var, &body.stmts, body.tail.as_deref())),
                ExprKind::Return { value: Some(v) } | ExprKind::Break { value: Some(v), .. } => {
                    scan_expr(this, var, v)
                }
                _ => None,
            }
        }
        fn scan_stmts(
            this: &mut BodyChecker<'_>,
            var: &str,
            stmts: &[Stmt],
            tail: Option<&Expr>,
        ) -> Option<TypeId> {
            for st in stmts {
                match &st.kind {
                    StmtKind::Let { pat, init, .. } => {
                        if let Some(ie) = init
                            && let Some(t) = scan_expr(this, var, ie)
                        {
                            return Some(t);
                        }
                        if pat_binds_name(pat, var) {
                            return None;
                        }
                    }
                    StmtKind::Expr { expr, .. } => {
                        if let Some(t) = scan_expr(this, var, expr) {
                            return Some(t);
                        }
                    }
                    StmtKind::Item(_) => {}
                }
            }
            tail.and_then(|t| scan_expr(this, var, t))
        }
        scan_stmts(self, var, stmts, tail)
    }

    fn scan_stmts_for_io_byte_buf_use(
        &mut self,
        var: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> bool {
        fn is_var_or_ref(e: &Expr, var: &str) -> bool {
            if is_var_path(e, var) {
                return true;
            }
            if let ExprKind::Unary {
                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                expr,
            } = &e.kind
            {
                return is_var_path(expr, var);
            }
            false
        }
        fn param_has_io_bound(fdecl: &FnDecl, param_idx: usize) -> bool {
            let Some(FnParam::Typed { ty: pte, .. }) = fdecl.params.get(param_idx) else {
                return false;
            };
            let inner = match &pte.kind {
                TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                _ => pte,
            };
            let has_io_path = |segs: &[String]| {
                matches!(
                    segs.last().map(String::as_str),
                    Some("Write" | "Read" | "Seek" | "BufRead")
                )
            };
            match &inner.kind {
                TypeExprKind::ImplTrait { bounds, .. } => bounds.iter().any(|b| has_io_path(b)),
                TypeExprKind::DynTrait { path, .. } => has_io_path(path),
                TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                    let pname = &segs[0];
                    fdecl.generics.iter().any(|gp| {
                        matches!(gp, GenericParam::Type { name, trait_bounds, .. }
                            if name == pname && trait_bounds.iter().any(|b| has_io_path(b)))
                    }) || fdecl.where_trait_bounds.iter().any(|(lhs, bp, _)| {
                        has_io_path(bp)
                            && matches!(&lhs.kind, TypeExprKind::Path { segs: ls, args: la }
                                if ls.len() == 1 && la.is_empty() && &ls[0] == pname)
                    })
                }
                _ => false,
            }
        }
        fn scan_expr(this: &mut BodyChecker<'_>, var: &str, expr: &Expr) -> bool {
            match &expr.kind {
                ExprKind::Call { callee, args } => {
                    if let ExprKind::Path { segs, .. } = &callee.kind
                        && let Some(gfid) = this.sema.resolve_generic_fn_path(segs, this.mod_id)
                    {
                        let decl = this.sema.generic_fns[gfid.0 as usize].decl.clone();
                        for (ai, a) in args.iter().enumerate() {
                            if is_var_or_ref(a, var) && param_has_io_bound(&decl, ai) {
                                return true;
                            }
                        }
                    }
                    scan_expr(this, var, callee) || args.iter().any(|a| scan_expr(this, var, a))
                }
                ExprKind::MethodCall {
                    receiver,
                    method,
                    args,
                    ..
                } => {
                    if is_var_path(receiver, var)
                        && matches!(
                            method.as_str(),
                            "write"
                                | "write_all"
                                | "write_fmt"
                                | "write_vectored"
                                | "flush"
                                | "read"
                                | "read_exact"
                                | "read_to_end"
                                | "read_to_string"
                                | "seek"
                                | "stream_position"
                        )
                    {
                        return true;
                    }
                    for (ai, a) in args.iter().enumerate() {
                        if is_var_or_ref(a, var)
                            && let Some(mut rty) = this.quick_infer_expr_ty(receiver)
                        {
                            for _ in 0..4 {
                                if let Some((_, _, fdecl, ..)) =
                                    this.sema.find_generic_impl_method(rty, method)
                                    && param_has_io_bound(&fdecl, ai + 1)
                                {
                                    return true;
                                }
                                let next = this
                                    .sema
                                    .types
                                    .deref_inner(rty)
                                    .or_else(|| this.sema.box_inner_ty(rty));
                                if let Some(n) = next
                                    && n != rty
                                {
                                    rty = n;
                                } else {
                                    break;
                                }
                            }
                        }
                    }
                    scan_expr(this, var, receiver) || args.iter().any(|a| scan_expr(this, var, a))
                }
                ExprKind::Try(inner)
                | ExprKind::Unary { expr: inner, .. }
                | ExprKind::Cast { expr: inner, .. }
                | ExprKind::Field { base: inner, .. } => scan_expr(this, var, inner),
                ExprKind::Block { block, .. }
                | ExprKind::Loop { body: block, .. }
                | ExprKind::Async { body: block, .. } => {
                    scan_stmts(this, var, &block.stmts, block.tail.as_deref())
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => {
                    scan_expr(this, var, cond)
                        || scan_stmts(this, var, &then_blk.stmts, then_blk.tail.as_deref())
                        || else_expr
                            .as_deref()
                            .is_some_and(|e| scan_expr(this, var, e))
                }
                ExprKind::IfLet {
                    scrutinee,
                    then_blk,
                    else_expr,
                    ..
                } => {
                    scan_expr(this, var, scrutinee)
                        || scan_stmts(this, var, &then_blk.stmts, then_blk.tail.as_deref())
                        || else_expr
                            .as_deref()
                            .is_some_and(|e| scan_expr(this, var, e))
                }
                ExprKind::Match { scrutinee, arms } => {
                    scan_expr(this, var, scrutinee)
                        || arms.iter().any(|a| scan_expr(this, var, &a.body))
                }
                ExprKind::For { iter, body, .. } => {
                    scan_expr(this, var, iter)
                        || scan_stmts(this, var, &body.stmts, body.tail.as_deref())
                }
                ExprKind::While { cond, body, .. } => {
                    scan_expr(this, var, cond)
                        || scan_stmts(this, var, &body.stmts, body.tail.as_deref())
                }
                _ => false,
            }
        }
        fn scan_stmts(
            this: &mut BodyChecker<'_>,
            var: &str,
            stmts: &[Stmt],
            tail: Option<&Expr>,
        ) -> bool {
            for st in stmts {
                match &st.kind {
                    StmtKind::Let { pat, init, .. } => {
                        if let Some(ie) = init
                            && scan_expr(this, var, ie)
                        {
                            return true;
                        }
                        if pat_binds_name(pat, var) {
                            return false;
                        }
                    }
                    StmtKind::Expr { expr, .. } => {
                        if scan_expr(this, var, expr) {
                            return true;
                        }
                    }
                    StmtKind::Item(_) => {}
                }
            }
            tail.is_some_and(|t| scan_expr(this, var, t))
        }
        scan_stmts(self, var, stmts, tail)
    }

    fn scan_stmts_for_index_key_ty(
        &mut self,
        name: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
    ) -> Option<TypeId> {
        fn scan_expr(
            this: &mut BodyChecker<'_>,
            name: &str,
            expr: &Expr,
            default_nums: bool,
        ) -> Option<TypeId> {
            match &expr.kind {
                ExprKind::Index { base, index } => {
                    if is_var_path(base, name)
                        && !expr_mentions_ident(index, name)
                        && let Some(t) = this.quick_infer_expr_ty_ex(index, default_nums)
                        && !this.sema.types.is_unsized(t)
                    {
                        return Some(t);
                    }
                    scan_expr(this, name, base, default_nums)
                        .or_else(|| scan_expr(this, name, index, default_nums))
                }
                ExprKind::MethodCall {
                    receiver,
                    method,
                    args,
                    ..
                } => {
                    if is_var_path(receiver, name)
                        && matches!(method.as_str(), "get" | "get_mut")
                        && args.len() == 1
                        && !expr_mentions_ident(&args[0], name)
                        && let Some(t) = this.quick_infer_expr_ty_ex(&args[0], default_nums)
                        && !this.sema.types.is_unsized(t)
                    {
                        return Some(t);
                    }
                    scan_expr(this, name, receiver, default_nums).or_else(|| {
                        args.iter()
                            .find_map(|a| scan_expr(this, name, a, default_nums))
                    })
                }
                ExprKind::Call { callee, args } => scan_expr(this, name, callee, default_nums)
                    .or_else(|| {
                        for (ai, a) in args.iter().enumerate() {
                            if let ExprKind::Closure {
                                params: cparams,
                                body: cbody,
                                ..
                            } = &a.kind
                            {
                                let mark = this.hint_env.len();
                                for cp in cparams {
                                    if let Some(te) = &cp.ty
                                        && !super::type_expr_has_infer(te)
                                        && let Ok(rt) =
                                            this.sema.resolve_type(te, this.mod_id, this.self_ty)
                                    {
                                        this.push_pat_hint_bindings(&cp.pat, rt, name);
                                    }
                                }
                                if let ExprKind::Path {
                                    segs,
                                    parent_ty_args,
                                    ..
                                } = &callee.kind
                                    && parent_ty_args.is_empty()
                                {
                                    let fn_info: Option<(Vec<TypeExpr>, Vec<GenericParam>, usize)> =
                                        this.sema.resolve_generic_fn_path(segs, this.mod_id).map(
                                            |gfid| {
                                                let tpl = &this.sema.generic_fns[gfid.0 as usize];
                                                let ptes = tpl
                                                    .decl
                                                    .params
                                                    .iter()
                                                    .filter_map(|p| match p {
                                                        FnParam::Typed { ty, .. } => {
                                                            Some(ty.clone())
                                                        }
                                                        _ => None,
                                                    })
                                                    .collect();
                                                (ptes, tpl.decl.generics.clone(), tpl.mod_id)
                                            },
                                        );
                                    if let Some((ptes, fg, fmod)) = fn_info
                                        && let Some(pte) = ptes.get(ai)
                                    {
                                        let fb_opt = match &pte.kind {
                                            TypeExprKind::ImplFn(fb) => Some(fb.clone()),
                                            TypeExprKind::Path { segs: ps, args: pa }
                                                if ps.len() == 1 && pa.is_empty() =>
                                            {
                                                fg.iter().find_map(|gp| match gp {
                                                    GenericParam::Type {
                                                        name: gn,
                                                        fn_bound: Some(fb),
                                                        ..
                                                    } if gn == &ps[0] => Some(fb.clone()),
                                                    _ => None,
                                                })
                                            }
                                            _ => None,
                                        };
                                        if let Some(fb) = fb_opt {
                                            for (cp, fbp) in cparams.iter().zip(fb.params.iter()) {
                                                if cp.ty.is_none()
                                                    && let Ok(rt) =
                                                        this.sema.resolve_type(fbp, fmod, None)
                                                {
                                                    this.push_pat_hint_bindings(&cp.pat, rt, name);
                                                }
                                            }
                                        }
                                    }
                                }
                                let res = scan_expr(this, name, cbody, default_nums);
                                this.hint_env.truncate(mark);
                                if res.is_some() {
                                    return res;
                                }
                            } else if let Some(t) = scan_expr(this, name, a, default_nums) {
                                return Some(t);
                            }
                        }
                        None
                    }),
                ExprKind::Assign { lhs, rhs }
                | ExprKind::CompoundAssign { lhs, rhs, .. }
                | ExprKind::Binary { lhs, rhs, .. } => scan_expr(this, name, lhs, default_nums)
                    .or_else(|| scan_expr(this, name, rhs, default_nums)),
                ExprKind::Unary { expr: inner, .. }
                | ExprKind::Try(inner)
                | ExprKind::Cast { expr: inner, .. }
                | ExprKind::Field { base: inner, .. } => scan_expr(this, name, inner, default_nums),
                ExprKind::Return { value: Some(v) } | ExprKind::Break { value: Some(v), .. } => {
                    scan_expr(this, name, v, default_nums)
                }
                ExprKind::Tuple(es) | ExprKind::Array(es) => es
                    .iter()
                    .find_map(|e| scan_expr(this, name, e, default_nums)),
                ExprKind::Block { block, .. }
                | ExprKind::Loop { body: block, .. }
                | ExprKind::Async { body: block, .. } => scan_stmts(
                    this,
                    name,
                    &block.stmts,
                    block.tail.as_deref(),
                    default_nums,
                ),
                ExprKind::For {
                    pat, iter, body, ..
                } => {
                    if let Some(t) = scan_expr(this, name, iter, default_nums) {
                        return Some(t);
                    }
                    if pat_binds_name(pat, name) {
                        return None;
                    }
                    let mark = this.hint_env.len();
                    if let Some(et) = this.infer_for_iter_elem_ty(iter, default_nums) {
                        this.push_pat_hint_bindings(pat, et, name);
                    }
                    let res =
                        scan_stmts(this, name, &body.stmts, body.tail.as_deref(), default_nums);
                    this.hint_env.truncate(mark);
                    res
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => scan_expr(this, name, cond, default_nums)
                    .or_else(|| {
                        scan_stmts(
                            this,
                            name,
                            &then_blk.stmts,
                            then_blk.tail.as_deref(),
                            default_nums,
                        )
                    })
                    .or_else(|| {
                        else_expr
                            .as_deref()
                            .and_then(|e| scan_expr(this, name, e, default_nums))
                    }),
                ExprKind::IfLet {
                    pat,
                    scrutinee,
                    then_blk,
                    else_expr,
                } => scan_expr(this, name, scrutinee, default_nums)
                    .or_else(|| {
                        if pat_binds_name(pat, name) {
                            return None;
                        }
                        let mark = this.hint_env.len();
                        if let Some(sty) = this.quick_infer_expr_ty_ex(scrutinee, default_nums) {
                            this.push_pat_hint_bindings(pat, sty, name);
                        }
                        let res = scan_stmts(
                            this,
                            name,
                            &then_blk.stmts,
                            then_blk.tail.as_deref(),
                            default_nums,
                        );
                        this.hint_env.truncate(mark);
                        res
                    })
                    .or_else(|| {
                        else_expr
                            .as_deref()
                            .and_then(|e| scan_expr(this, name, e, default_nums))
                    }),
                ExprKind::While { cond, body, .. } => scan_expr(this, name, cond, default_nums)
                    .or_else(|| {
                        scan_stmts(this, name, &body.stmts, body.tail.as_deref(), default_nums)
                    }),
                ExprKind::WhileLet {
                    pat,
                    scrutinee,
                    body,
                    ..
                } => scan_expr(this, name, scrutinee, default_nums).or_else(|| {
                    if pat_binds_name(pat, name) {
                        return None;
                    }
                    scan_stmts(this, name, &body.stmts, body.tail.as_deref(), default_nums)
                }),
                ExprKind::Match { scrutinee, arms } => {
                    scan_expr(this, name, scrutinee, default_nums).or_else(|| {
                        let sty = this.quick_infer_expr_ty_ex(scrutinee, default_nums);
                        arms.iter().find_map(|a| {
                            if pat_binds_name(&a.pat, name) {
                                return None;
                            }
                            let mark = this.hint_env.len();
                            if let Some(st) = sty {
                                this.push_pat_hint_bindings(&a.pat, st, name);
                            }
                            let res = a
                                .guard
                                .as_ref()
                                .and_then(|g| scan_expr(this, name, g, default_nums))
                                .or_else(|| {
                                    if let Some(g) = &a.guard {
                                        this.push_cond_let_bindings(g, name);
                                    }
                                    scan_expr(this, name, &a.body, default_nums)
                                });
                            this.hint_env.truncate(mark);
                            res
                        })
                    })
                }
                ExprKind::Closure { params, body, .. } => {
                    if params.iter().any(|p| pat_binds_name(&p.pat, name)) {
                        None
                    } else {
                        scan_expr(this, name, body, default_nums)
                    }
                }
                _ => None,
            }
        }
        fn scan_stmts(
            this: &mut BodyChecker<'_>,
            name: &str,
            stmts: &[Stmt],
            tail: Option<&Expr>,
            default_nums: bool,
        ) -> Option<TypeId> {
            let mark = this.hint_env.len();
            let mut found = None;
            for st in stmts {
                match &st.kind {
                    StmtKind::Let { pat, ty, init, .. } => {
                        if let Some(ie) = init
                            && let Some(t) = scan_expr(this, name, ie, default_nums)
                        {
                            found = Some(t);
                            break;
                        }
                        if pat_binds_name(pat, name) {
                            break;
                        }
                        let bty = ty
                            .as_ref()
                            .filter(|te| !type_expr_has_infer(te))
                            .and_then(|te| {
                                this.sema.resolve_type(te, this.mod_id, this.self_ty).ok()
                            })
                            .or_else(|| {
                                init.as_ref().and_then(|ie| {
                                    let dn = default_nums
                                        && !super::ast_util::expr_has_untyped_num_lit(ie);
                                    this.quick_infer_expr_ty_ex(ie, dn)
                                })
                            });
                        if let Some(bt) = bty {
                            this.push_pat_hint_bindings(pat, bt, name);
                        }
                    }
                    StmtKind::Expr { expr, .. } => {
                        if let Some(t) = scan_expr(this, name, expr, default_nums) {
                            found = Some(t);
                            break;
                        }
                    }
                    StmtKind::Item(_) => {}
                }
            }
            if found.is_none()
                && let Some(t) = tail
            {
                found = scan_expr(this, name, t, default_nums);
            }
            this.hint_env.truncate(mark);
            found
        }
        scan_stmts(self, name, stmts, tail, default_nums)
    }

    fn scan_stmts_for_indexed_elem_ty(
        &mut self,
        name: &str,
        init_elem: &Expr,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
    ) -> Option<TypeId> {
        let is_empty_vec = matches!(
            &init_elem.kind,
            ExprKind::Call { callee, args }
                if args.is_empty()
                    && matches!(&callee.kind, ExprKind::Path { segs, .. }
                        if segs.len() >= 2
                            && segs[segs.len() - 2] == "Vec"
                            && segs.last().map(String::as_str) == Some("new"))
        ) || matches!(
            &init_elem.kind,
            ExprKind::Block { block, .. }
                if block.tail.as_deref().is_some_and(|t| {
                    is_var_path(t, "__v")
                        || is_var_path(t, "__vec_lit")
                        || is_var_path(t, "__vec_buf")
                })
        );
        let is_none_lit = matches!(
            &init_elem.kind,
            ExprKind::Path { segs, parent_ty_args, ty_args }
                if parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && segs.last().map(String::as_str) == Some("None")
        );
        let set_ctor_raw_gid: Option<GenericTypeId> = if !is_empty_vec
            && !is_none_lit
            && let ExprKind::Call { callee, args } = &init_elem.kind
            && args.is_empty()
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } = &callee.kind
            && segs.len() >= 2
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && matches!(
                segs.last().map(String::as_str),
                Some("new" | "default" | "with_capacity")
            )
            && let Some(rg) = self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
        {
            let ug = self.unwrap_generic_type_alias(rg);
            matches!(
                self.sema.generic_types[ug.0 as usize].name.as_str(),
                "HashSet" | "IndexSet" | "BTreeSet" | "UnordSet"
            )
            .then_some(rg)
        } else {
            None
        };
        #[derive(Clone, Copy)]
        enum GenericAssign {
            Off,
            Any,
            Int,
            Float,
        }
        let is_generic_assign = if !is_empty_vec && !is_none_lit && set_ctor_raw_gid.is_none() {
            if is_untyped_int_expr(init_elem) {
                GenericAssign::Int
            } else if is_untyped_float_expr(init_elem) {
                GenericAssign::Float
            } else {
                GenericAssign::Any
            }
        } else {
            GenericAssign::Off
        };
        #[allow(clippy::too_many_arguments)]
        fn scan_expr(
            this: &mut BodyChecker<'_>,
            name: &str,
            expr: &Expr,
            is_empty_vec: bool,
            is_none_lit: bool,
            set_ctor_raw_gid: Option<GenericTypeId>,
            is_generic_assign: GenericAssign,
            default_nums: bool,
        ) -> Option<TypeId> {
            match &expr.kind {
                ExprKind::MethodCall {
                    receiver,
                    method,
                    args,
                    ..
                } => {
                    if is_empty_vec
                        && method == "push"
                        && args.len() == 1
                        && let ExprKind::Index { base, .. } = &receiver.kind
                        && is_var_path(base, name)
                        && let Some(et) = this.quick_infer_expr_ty_ex(&args[0], default_nums)
                        && !this.sema.types.is_unsized(et)
                        && let Some(vgid) = this.sema.core_vec_gid()
                        && let Ok(vt) = this.sema.instantiate_generic_type_mono(
                            vgid,
                            vec![MonoArg::Type(et)],
                            expr.span,
                        )
                    {
                        return Some(vt);
                    }
                    if is_none_lit
                        && matches!(
                            method.as_str(),
                            "get_or_insert" | "get_or_insert_with" | "insert" | "replace"
                        )
                        && args.len() == 1
                        && let ExprKind::Index { base, .. } = &receiver.kind
                        && is_var_path(base, name)
                        && let Some(ogid) = this.sema.core_option_gid()
                    {
                        let inner_ty = if method == "get_or_insert_with" {
                            match &args[0].kind {
                                ExprKind::Closure { body, .. } => {
                                    this.quick_infer_expr_ty_ex(body, default_nums)
                                }
                                _ => this
                                    .quick_infer_expr_ty_ex(&args[0], default_nums)
                                    .and_then(|ft| match this.sema.types.get(ft) {
                                        TypeKind::FnPtr(fp) => Some(fp.ret),
                                        _ => None,
                                    }),
                            }
                        } else {
                            this.quick_infer_expr_ty_ex(&args[0], default_nums)
                        };
                        if let Some(et) = inner_ty
                            && !this.sema.types.is_unsized(et)
                            && let Ok(ot) = this.sema.instantiate_generic_type_mono(
                                ogid,
                                vec![MonoArg::Type(et)],
                                expr.span,
                            )
                        {
                            return Some(ot);
                        }
                    }
                    if let Some(raw_sgid) = set_ctor_raw_gid
                        && method == "insert"
                        && args.len() == 1
                        && let ExprKind::Index { base, .. } = &receiver.kind
                        && is_var_path(base, name)
                        && let Some(et) = this.quick_infer_expr_ty_ex(&args[0], default_nums)
                        && !this.sema.types.is_unsized(et)
                    {
                        let eff_sgid = this.unwrap_generic_type_alias(raw_sgid);
                        if raw_sgid != eff_sgid
                            && this.sema.generic_types[raw_sgid.0 as usize].generics.len() == 1
                            && let Ok(st) = this.sema.instantiate_generic_type_mono(
                                raw_sgid,
                                vec![MonoArg::Type(et)],
                                expr.span,
                            )
                        {
                            return Some(st);
                        }
                        if this.sema.generic_types[eff_sgid.0 as usize].generics.len() == 1
                            && let Ok(st) = this.sema.instantiate_generic_type_mono(
                                eff_sgid,
                                vec![MonoArg::Type(et)],
                                expr.span,
                            )
                        {
                            return Some(st);
                        }
                    }
                    scan_expr(
                        this,
                        name,
                        receiver,
                        is_empty_vec,
                        is_none_lit,
                        set_ctor_raw_gid,
                        is_generic_assign,
                        default_nums,
                    )
                    .or_else(|| {
                        args.iter().find_map(|a| {
                            scan_expr(
                                this,
                                name,
                                a,
                                is_empty_vec,
                                is_none_lit,
                                set_ctor_raw_gid,
                                is_generic_assign,
                                default_nums,
                            )
                        })
                    })
                }
                ExprKind::Assign { lhs, rhs } | ExprKind::CompoundAssign { lhs, rhs, .. } => {
                    if is_none_lit
                        && let ExprKind::Index { base, .. } = &lhs.kind
                        && is_var_path(base, name)
                        && let ExprKind::Call { callee, args } = &rhs.kind
                        && args.len() == 1
                        && let ExprKind::Path { segs, .. } = &callee.kind
                        && segs.last().map(String::as_str) == Some("Some")
                        && let Some(it) = this.quick_infer_expr_ty_ex(&args[0], default_nums)
                        && !this.sema.types.is_unsized(it)
                        && let Some(ogid) = this.sema.core_option_gid()
                        && let Ok(ot) = this.sema.instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(it)],
                            expr.span,
                        )
                    {
                        return Some(ot);
                    }
                    if !matches!(is_generic_assign, GenericAssign::Off)
                        && let ExprKind::Index { base, .. } = &lhs.kind
                        && is_var_path(base, name)
                        && !expr_mentions_ident(rhs, name)
                        && let Some(rt) = this.quick_infer_expr_ty_ex(rhs, default_nums)
                        && !this.sema.types.is_unsized(rt)
                        && match is_generic_assign {
                            GenericAssign::Int => this.sema.types.is_int(rt),
                            GenericAssign::Float => this.sema.types.is_float(rt),
                            GenericAssign::Any => true,
                            GenericAssign::Off => false,
                        }
                    {
                        return Some(rt);
                    }
                    scan_expr(
                        this,
                        name,
                        lhs,
                        is_empty_vec,
                        is_none_lit,
                        set_ctor_raw_gid,
                        is_generic_assign,
                        default_nums,
                    )
                    .or_else(|| {
                        scan_expr(
                            this,
                            name,
                            rhs,
                            is_empty_vec,
                            is_none_lit,
                            set_ctor_raw_gid,
                            is_generic_assign,
                            default_nums,
                        )
                    })
                }
                ExprKind::Block { block, .. }
                | ExprKind::Loop { body: block, .. }
                | ExprKind::Async { body: block, .. } => scan_stmts(
                    this,
                    name,
                    &block.stmts,
                    block.tail.as_deref(),
                    is_empty_vec,
                    is_none_lit,
                    set_ctor_raw_gid,
                    is_generic_assign,
                    default_nums,
                ),
                ExprKind::For {
                    pat, iter, body, ..
                } => {
                    if pat_binds_name(pat, name) {
                        return None;
                    }
                    let mark = this.hint_env.len();
                    if let Some(et) = this.infer_for_iter_elem_ty(iter, default_nums) {
                        this.push_pat_hint_bindings(pat, et, name);
                    }
                    let res = scan_stmts(
                        this,
                        name,
                        &body.stmts,
                        body.tail.as_deref(),
                        is_empty_vec,
                        is_none_lit,
                        set_ctor_raw_gid,
                        is_generic_assign,
                        default_nums,
                    );
                    this.hint_env.truncate(mark);
                    res
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => scan_expr(
                    this,
                    name,
                    cond,
                    is_empty_vec,
                    is_none_lit,
                    set_ctor_raw_gid,
                    is_generic_assign,
                    default_nums,
                )
                .or_else(|| {
                    scan_stmts(
                        this,
                        name,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        is_empty_vec,
                        is_none_lit,
                        set_ctor_raw_gid,
                        is_generic_assign,
                        default_nums,
                    )
                })
                .or_else(|| {
                    else_expr.as_deref().and_then(|e| {
                        scan_expr(
                            this,
                            name,
                            e,
                            is_empty_vec,
                            is_none_lit,
                            set_ctor_raw_gid,
                            is_generic_assign,
                            default_nums,
                        )
                    })
                }),
                ExprKind::IfLet {
                    pat,
                    scrutinee,
                    then_blk,
                    else_expr,
                } => {
                    let r = if pat_binds_name(pat, name) {
                        None
                    } else {
                        let mark = this.hint_env.len();
                        if let Some(sty) = this.quick_infer_expr_ty_ex(scrutinee, default_nums) {
                            this.push_pat_hint_bindings(pat, sty, name);
                        }
                        let res = scan_stmts(
                            this,
                            name,
                            &then_blk.stmts,
                            then_blk.tail.as_deref(),
                            is_empty_vec,
                            is_none_lit,
                            set_ctor_raw_gid,
                            is_generic_assign,
                            default_nums,
                        );
                        this.hint_env.truncate(mark);
                        res
                    };
                    r.or_else(|| {
                        else_expr.as_deref().and_then(|e| {
                            scan_expr(
                                this,
                                name,
                                e,
                                is_empty_vec,
                                is_none_lit,
                                set_ctor_raw_gid,
                                is_generic_assign,
                                default_nums,
                            )
                        })
                    })
                }
                ExprKind::While { body, .. } | ExprKind::WhileLet { body, .. } => scan_stmts(
                    this,
                    name,
                    &body.stmts,
                    body.tail.as_deref(),
                    is_empty_vec,
                    is_none_lit,
                    set_ctor_raw_gid,
                    is_generic_assign,
                    default_nums,
                ),
                ExprKind::Match { scrutinee, arms } => {
                    if is_none_lit
                        && let ExprKind::Index { base, .. } = &scrutinee.kind
                        && is_var_path(base, name)
                    {
                        for a in arms {
                            if let PatKind::Ident {
                                name: alias,
                                subpat: Some(sp),
                                ..
                            } = &a.pat.kind
                                && (matches!(
                                    &sp.kind,
                                    PatKind::Path(p) if p.last().map(String::as_str) == Some("None")
                                ) || matches!(
                                    &sp.kind,
                                    PatKind::Ident { name: sn, subpat: None, .. } if sn == "None"
                                ))
                                && let Some(ot) =
                                    find_deref_some_assign(this, alias, &a.body, default_nums)
                            {
                                return Some(ot);
                            }
                        }
                    }
                    arms.iter().find_map(|a| {
                        if pat_binds_name(&a.pat, name) {
                            None
                        } else {
                            scan_expr(
                                this,
                                name,
                                &a.body,
                                is_empty_vec,
                                is_none_lit,
                                set_ctor_raw_gid,
                                is_generic_assign,
                                default_nums,
                            )
                        }
                    })
                }
                ExprKind::Unary { expr: inner, .. } | ExprKind::Try(inner) => scan_expr(
                    this,
                    name,
                    inner,
                    is_empty_vec,
                    is_none_lit,
                    set_ctor_raw_gid,
                    is_generic_assign,
                    default_nums,
                ),
                ExprKind::Closure { params, body, .. } => {
                    if params.iter().any(|cp| pat_binds_name(&cp.pat, name)) {
                        return None;
                    }
                    let mark = this.hint_env.len();
                    for cp in params {
                        if let Some(te) = &cp.ty
                            && !type_expr_has_infer(te)
                            && let Ok(pt) = this.sema.resolve_type(te, this.mod_id, this.self_ty)
                        {
                            this.push_pat_hint_bindings(&cp.pat, pt, name);
                        }
                    }
                    let res = scan_expr(
                        this,
                        name,
                        body,
                        is_empty_vec,
                        is_none_lit,
                        set_ctor_raw_gid,
                        is_generic_assign,
                        default_nums,
                    );
                    this.hint_env.truncate(mark);
                    res
                }
                _ => None,
            }
        }
        fn find_deref_some_assign(
            this: &mut BodyChecker<'_>,
            alias: &str,
            e: &Expr,
            default_nums: bool,
        ) -> Option<TypeId> {
            match &e.kind {
                ExprKind::Assign { lhs, rhs } => {
                    if let ExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: inner,
                    } = &lhs.kind
                        && is_var_path(inner, alias)
                        && let ExprKind::Call { callee, args } = &rhs.kind
                        && args.len() == 1
                        && let ExprKind::Path { segs, .. } = &callee.kind
                        && segs.last().map(String::as_str) == Some("Some")
                        && let Some(it) = this.quick_infer_expr_ty_ex(&args[0], default_nums)
                        && !this.sema.types.is_unsized(it)
                        && let Some(ogid) = this.sema.core_option_gid()
                        && let Ok(ot) = this.sema.instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(it)],
                            e.span,
                        )
                    {
                        return Some(ot);
                    }
                    None
                }
                ExprKind::Block { block, .. }
                | ExprKind::Loop { body: block, .. }
                | ExprKind::While { body: block, .. }
                | ExprKind::WhileLet { body: block, .. }
                | ExprKind::For { body: block, .. } => find_deref_some_assign_stmts(
                    this,
                    alias,
                    &block.stmts,
                    block.tail.as_deref(),
                    default_nums,
                ),
                ExprKind::If {
                    then_blk,
                    else_expr,
                    ..
                }
                | ExprKind::IfLet {
                    then_blk,
                    else_expr,
                    ..
                } => find_deref_some_assign_stmts(
                    this,
                    alias,
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    default_nums,
                )
                .or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|ee| find_deref_some_assign(this, alias, ee, default_nums))
                }),
                ExprKind::Match { arms, .. } => arms.iter().find_map(|a| {
                    if pat_binds_name(&a.pat, alias) {
                        None
                    } else {
                        find_deref_some_assign(this, alias, &a.body, default_nums)
                    }
                }),
                _ => None,
            }
        }
        fn find_deref_some_assign_stmts(
            this: &mut BodyChecker<'_>,
            alias: &str,
            stmts: &[Stmt],
            tail: Option<&Expr>,
            default_nums: bool,
        ) -> Option<TypeId> {
            let mark = this.hint_env.len();
            let mut found = None;
            for st in stmts {
                match &st.kind {
                    StmtKind::Expr { expr: se, .. } => {
                        if let Some(t) = find_deref_some_assign(this, alias, se, default_nums) {
                            found = Some(t);
                            break;
                        }
                    }
                    StmtKind::Let { pat, ty, init, .. } => {
                        if let Some(ie) = init
                            && let Some(t) = find_deref_some_assign(this, alias, ie, default_nums)
                        {
                            found = Some(t);
                            break;
                        }
                        if pat_binds_name(pat, alias) {
                            break;
                        }
                        let bty = ty
                            .as_ref()
                            .filter(|te| !type_expr_has_infer(te))
                            .and_then(|te| {
                                this.sema.resolve_type(te, this.mod_id, this.self_ty).ok()
                            })
                            .or_else(|| {
                                init.as_ref()
                                    .and_then(|ie| this.quick_infer_expr_ty_ex(ie, default_nums))
                            });
                        if let Some(bt) = bty {
                            this.push_pat_hint_bindings(pat, bt, alias);
                        }
                    }
                    StmtKind::Item(_) => {}
                }
            }
            if found.is_none() {
                found = tail.and_then(|t| find_deref_some_assign(this, alias, t, default_nums));
            }
            this.hint_env.truncate(mark);
            found
        }
        #[allow(clippy::too_many_arguments)]
        fn scan_stmts(
            this: &mut BodyChecker<'_>,
            name: &str,
            stmts: &[Stmt],
            tail: Option<&Expr>,
            is_empty_vec: bool,
            is_none_lit: bool,
            set_ctor_raw_gid: Option<GenericTypeId>,
            is_generic_assign: GenericAssign,
            default_nums: bool,
        ) -> Option<TypeId> {
            let mark = this.hint_env.len();
            let mut found = None;
            for (si, st) in stmts.iter().enumerate() {
                match &st.kind {
                    StmtKind::Let { pat, ty, init, .. } => {
                        if !matches!(is_generic_assign, GenericAssign::Off)
                            && let PatKind::Ident {
                                name: alias,
                                subpat: None,
                                ..
                            } = &pat.kind
                            && let Some(Expr {
                                kind: ExprKind::Index { base, .. },
                                ..
                            }) = init
                            && is_var_path(base, name)
                            && let Some(vt) =
                                this.scan_stmts_for_var_hint(alias, &stmts[si + 1..], tail, None)
                            && !this.sema.types.is_unsized(vt)
                        {
                            found = Some(vt);
                            break;
                        }
                        if is_none_lit
                            && let PatKind::Ident {
                                name: alias,
                                subpat: None,
                                ..
                            } = &pat.kind
                            && let Some(Expr {
                                kind:
                                    ExprKind::Unary {
                                        op: UnaryOp::AddrOfMut,
                                        expr: idx_e,
                                    },
                                ..
                            }) = init
                            && let ExprKind::Index { base, .. } = &idx_e.kind
                            && is_var_path(base, name)
                            && let Some(ot) = find_deref_some_assign_stmts(
                                this,
                                alias,
                                &stmts[si + 1..],
                                tail,
                                default_nums,
                            )
                        {
                            found = Some(ot);
                            break;
                        }
                        if let Some(Expr {
                            kind:
                                ExprKind::Closure {
                                    params: cparams,
                                    body: cbody,
                                    ..
                                },
                            ..
                        }) = init
                            && !cparams.iter().any(|cp| pat_binds_name(&cp.pat, name))
                        {
                            let cmark = this.hint_env.len();
                            let inferred_ps = if cparams
                                .iter()
                                .any(|cp| cp.ty.as_ref().is_none_or(type_expr_has_infer))
                                && let PatKind::Ident {
                                    name: cname,
                                    subpat: None,
                                    ..
                                } = &pat.kind
                                && cname != name
                            {
                                let known_ph: Vec<Option<TypeId>> = cparams
                                    .iter()
                                    .map(|cp| {
                                        cp.ty
                                            .as_ref()
                                            .filter(|te| !type_expr_has_infer(te))
                                            .and_then(|te| {
                                                this.sema
                                                    .resolve_type(te, this.mod_id, this.self_ty)
                                                    .ok()
                                            })
                                    })
                                    .collect();
                                let saved_kph = core::mem::replace(
                                    &mut this.closure_known_param_hints,
                                    known_ph,
                                );
                                let res = this
                                    .infer_closure_sig_hint(cname, &stmts[si + 1..], tail, None)
                                    .map(|(ps, _)| ps);
                                this.closure_known_param_hints = saved_kph;
                                res
                            } else {
                                None
                            };
                            for (pi, cp) in cparams.iter().enumerate() {
                                let pty = cp
                                    .ty
                                    .as_ref()
                                    .filter(|te| !type_expr_has_infer(te))
                                    .and_then(|te| {
                                        this.sema.resolve_type(te, this.mod_id, this.self_ty).ok()
                                    })
                                    .or_else(|| {
                                        inferred_ps.as_ref().and_then(|ps| ps.get(pi).copied())
                                    });
                                if let Some(pt) = pty {
                                    this.push_pat_hint_bindings(&cp.pat, pt, name);
                                }
                            }
                            let ct = scan_expr(
                                this,
                                name,
                                cbody,
                                is_empty_vec,
                                is_none_lit,
                                set_ctor_raw_gid,
                                is_generic_assign,
                                default_nums,
                            );
                            this.hint_env.truncate(cmark);
                            if let Some(t) = ct {
                                found = Some(t);
                                break;
                            }
                        }
                        if let Some(ie) = init
                            && let Some(t) = scan_expr(
                                this,
                                name,
                                ie,
                                is_empty_vec,
                                is_none_lit,
                                set_ctor_raw_gid,
                                is_generic_assign,
                                default_nums,
                            )
                        {
                            found = Some(t);
                            break;
                        }
                        if pat_binds_name(pat, name) {
                            break;
                        }
                        let bty = ty
                            .as_ref()
                            .filter(|te| !type_expr_has_infer(te))
                            .and_then(|te| {
                                this.sema.resolve_type(te, this.mod_id, this.self_ty).ok()
                            })
                            .or_else(|| {
                                init.as_ref().and_then(|ie| {
                                    let dn = default_nums
                                        && !super::ast_util::expr_has_untyped_num_lit(ie);
                                    this.quick_infer_expr_ty_ex(ie, dn)
                                })
                            })
                            .or_else(|| {
                                if this.ctor_hint_depth < 3
                                    && let PatKind::Ident {
                                        name: vname,
                                        subpat: None,
                                        ..
                                    } = &pat.kind
                                    && vname != name
                                    && let Some(ie) = init
                                {
                                    this.infer_collection_ctor_hint(
                                        vname,
                                        ie,
                                        &stmts[si + 1..],
                                        tail,
                                        None,
                                        default_nums,
                                    )
                                } else {
                                    None
                                }
                            });
                        if let Some(bt) = bty {
                            this.push_pat_hint_bindings(pat, bt, name);
                        }
                    }
                    StmtKind::Expr { expr, .. } => {
                        if let Some(t) = scan_expr(
                            this,
                            name,
                            expr,
                            is_empty_vec,
                            is_none_lit,
                            set_ctor_raw_gid,
                            is_generic_assign,
                            default_nums,
                        ) {
                            found = Some(t);
                            break;
                        }
                    }
                    StmtKind::Item(_) => {}
                }
            }
            if found.is_none()
                && let Some(t) = tail
            {
                found = scan_expr(
                    this,
                    name,
                    t,
                    is_empty_vec,
                    is_none_lit,
                    set_ctor_raw_gid,
                    is_generic_assign,
                    default_nums,
                );
            }
            this.hint_env.truncate(mark);
            found
        }
        scan_stmts(
            self,
            name,
            stmts,
            tail,
            is_empty_vec,
            is_none_lit,
            set_ctor_raw_gid,
            is_generic_assign,
            default_nums,
        )
    }

    fn infer_wrapped_none_option_ty(
        &mut self,
        name: &str,
        opt_gid: GenericTypeId,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
        span: Span,
    ) -> Option<TypeId> {
        let is_wrapped_access = |e: &Expr| -> bool {
            let mut cur = e;
            while let ExprKind::Unary {
                op: UnaryOp::Deref,
                expr,
            } = &cur.kind
            {
                cur = expr;
            }
            if let ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } = &cur.kind
                && args.is_empty()
                && matches!(
                    method.as_str(),
                    "lock" | "write" | "read" | "borrow_mut" | "borrow" | "into_inner" | "unwrap"
                )
            {
                if is_var_path(receiver, name) {
                    return true;
                }
                if let ExprKind::MethodCall {
                    receiver: r2,
                    method: m2,
                    args: a2,
                    ..
                } = &receiver.kind
                    && a2.is_empty()
                    && matches!(m2.as_str(), "lock" | "write" | "read")
                    && is_var_path(r2, name)
                {
                    return true;
                }
            }
            false
        };
        if let (Some(te), Some(exp)) = (tail, block_expected)
            && let ExprKind::IfLet {
                pat,
                scrutinee,
                then_blk,
                ..
            } = &te.kind
            && is_wrapped_access(scrutinee)
            && let PatKind::TupleStruct { path, elems, .. } = &pat.kind
            && elems.len() == 1
            && path.last().map(String::as_str) == Some("Some")
            && let PatKind::Ident {
                name: bname,
                subpat: None,
                ..
            } = &elems[0].kind
            && let Some(t) = self.scan_stmts_for_var_hint(
                bname,
                &then_blk.stmts,
                then_blk.tail.as_deref(),
                Some(exp),
            )
            && !self.sema.types.is_unsized(t)
        {
            return self
                .sema
                .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(t)], span)
                .ok();
        }
        fn scan_some_assign(
            this: &mut BodyChecker<'_>,
            name: &str,
            expr: &Expr,
            is_acc: &dyn Fn(&Expr) -> bool,
        ) -> Option<TypeId> {
            match &expr.kind {
                ExprKind::Assign { lhs, rhs } if is_acc(lhs) => {
                    if let ExprKind::Call { callee, args } = &rhs.kind
                        && args.len() == 1
                        && let ExprKind::Path { segs, .. } = &callee.kind
                        && segs.last().map(String::as_str) == Some("Some")
                    {
                        return this.quick_infer_expr_ty(&args[0]);
                    }
                    None
                }
                ExprKind::MethodCall {
                    receiver,
                    method,
                    args,
                    ..
                } => {
                    if is_var_path(receiver, name)
                        && matches!(method.as_str(), "set" | "replace")
                        && args.len() == 1
                        && let ExprKind::Call {
                            callee,
                            args: sargs,
                        } = &args[0].kind
                        && sargs.len() == 1
                        && let ExprKind::Path { segs, .. } = &callee.kind
                        && segs.last().map(String::as_str) == Some("Some")
                    {
                        return this.quick_infer_expr_ty(&sargs[0]);
                    }
                    scan_some_assign(this, name, receiver, is_acc).or_else(|| {
                        args.iter()
                            .find_map(|a| scan_some_assign(this, name, a, is_acc))
                    })
                }
                ExprKind::Call { callee, args } => scan_some_assign(this, name, callee, is_acc)
                    .or_else(|| {
                        args.iter()
                            .find_map(|a| scan_some_assign(this, name, a, is_acc))
                    }),
                ExprKind::Closure { body, .. } => scan_some_assign(this, name, body, is_acc),
                ExprKind::Block { block, .. }
                | ExprKind::Loop { body: block, .. }
                | ExprKind::While { body: block, .. }
                | ExprKind::WhileLet { body: block, .. }
                | ExprKind::For { body: block, .. } => block
                    .stmts
                    .iter()
                    .find_map(|s| match &s.kind {
                        StmtKind::Expr { expr, .. } => scan_some_assign(this, name, expr, is_acc),
                        StmtKind::Let { init: Some(ie), .. } => {
                            scan_some_assign(this, name, ie, is_acc)
                        }
                        _ => None,
                    })
                    .or_else(|| {
                        block
                            .tail
                            .as_deref()
                            .and_then(|t| scan_some_assign(this, name, t, is_acc))
                    }),
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => scan_some_assign(this, name, cond, is_acc)
                    .or_else(|| {
                        then_blk
                            .stmts
                            .iter()
                            .find_map(|s| match &s.kind {
                                StmtKind::Expr { expr, .. } => {
                                    scan_some_assign(this, name, expr, is_acc)
                                }
                                _ => None,
                            })
                            .or_else(|| {
                                then_blk
                                    .tail
                                    .as_deref()
                                    .and_then(|t| scan_some_assign(this, name, t, is_acc))
                            })
                    })
                    .or_else(|| {
                        else_expr
                            .as_deref()
                            .and_then(|e| scan_some_assign(this, name, e, is_acc))
                    }),
                ExprKind::IfLet {
                    pat,
                    scrutinee,
                    then_blk,
                    else_expr,
                } => {
                    let mark = this.hint_env.len();
                    if let Some(sty) = this.quick_infer_expr_ty(scrutinee) {
                        this.push_pat_hint_bindings(pat, sty, name);
                    }
                    let r = then_blk
                        .stmts
                        .iter()
                        .find_map(|s| match &s.kind {
                            StmtKind::Expr { expr, .. } => {
                                scan_some_assign(this, name, expr, is_acc)
                            }
                            _ => None,
                        })
                        .or_else(|| {
                            then_blk
                                .tail
                                .as_deref()
                                .and_then(|t| scan_some_assign(this, name, t, is_acc))
                        });
                    this.hint_env.truncate(mark);
                    r.or_else(|| {
                        else_expr
                            .as_deref()
                            .and_then(|e| scan_some_assign(this, name, e, is_acc))
                    })
                }
                _ => None,
            }
        }
        for st in stmts {
            let e_opt = match &st.kind {
                StmtKind::Expr { expr, .. } => Some(expr),
                StmtKind::Let { init: Some(ie), .. } => Some(ie),
                _ => None,
            };
            if let Some(e) = e_opt
                && let Some(t) = scan_some_assign(self, name, e, &is_wrapped_access)
                && !self.sema.types.is_unsized(t)
            {
                return self
                    .sema
                    .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(t)], span)
                    .ok();
            }
        }
        None
    }

    /// Infer concrete element type for test-table arrays containing untyped integer literals
    /// (e.g. `let tests = [("100", 1, "101"), ...]; for (a, b, c) in tests { ... }`,
    /// nested `vec![(1, Range::new(0, 0), ...)]`, `(0, 1)` converted via `.into()`,
    /// or `let mut positions = [4, 2]; cs.update_positions(positions.iter_mut().map(...));`).
    pub(super) fn infer_untyped_array_table_hint(
        &mut self,
        arr_var: &str,
        es: &[Expr],
        rem: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        let e0 = es.first()?;
        // Case 1: `[4, 2]` used in `cs.update_positions(positions.iter_mut().map(|pos| (pos, Assoc::After)))`.
        if super::is_untyped_int_expr(e0) {
            let prev_ps = core::mem::replace(&mut self.hint_prefer_slice, true);
            let h = self.infer_local_hint(arr_var, rem, tail, None);
            self.hint_prefer_slice = prev_ps;
            if let Some(ht) = h {
                let inner = self.sema.types.deref_inner(ht).unwrap_or(ht);
                let et_opt = match self.sema.types.get(inner) {
                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                    _ => None,
                };
                if let Some(et) = et_opt
                    && self.sema.types.is_int(et)
                {
                    return Some(self.sema.types.intern_array(et, es.len() as u64));
                }
            }
            for st in rem {
                let expr_opt = match &st.kind {
                    StmtKind::Expr { expr, .. } => Some(expr),
                    StmtKind::Let { init: Some(e), .. } => Some(e),
                    _ => None,
                };
                let Some(Expr {
                    kind:
                        ExprKind::MethodCall {
                            receiver: call_recv,
                            method: call_m,
                            args: call_args,
                            ..
                        },
                    ..
                }) = expr_opt
                else {
                    continue;
                };
                if call_args.len() != 1 {
                    continue;
                }
                let ExprKind::MethodCall {
                    receiver: map_recv,
                    method: map_m,
                    args: map_args,
                    ..
                } = &call_args[0].kind
                else {
                    continue;
                };
                if map_m != "map" || map_args.len() != 1 {
                    continue;
                }
                let ExprKind::MethodCall {
                    receiver: it_recv,
                    method: it_m,
                    args: it_args,
                    ..
                } = &map_recv.kind
                else {
                    continue;
                };
                if !matches!(it_m.as_str(), "iter" | "iter_mut" | "into_iter")
                    || !it_args.is_empty()
                    || !is_var_path(it_recv, arr_var)
                {
                    continue;
                }
                let ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } = &map_args[0].kind
                else {
                    continue;
                };
                if cparams.len() != 1 {
                    continue;
                }
                let PatKind::Ident {
                    name: pname,
                    subpat: None,
                    ..
                } = &cparams[0].pat.kind
                else {
                    continue;
                };
                let Some(rty_raw) = self.quick_infer_expr_ty(call_recv) else {
                    continue;
                };
                let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
                let Some((_, _, fdecl, _, imp_mod, _)) =
                    self.sema.find_generic_impl_method(rty, call_m)
                else {
                    continue;
                };
                let Some(FnParam::Typed { ty: p0_te, .. }) = fdecl
                    .params
                    .iter()
                    .find(|p| matches!(p, FnParam::Typed { .. }))
                else {
                    continue;
                };
                let item_te_opt = if let TypeExprKind::Path { segs, args } = &p0_te.kind
                    && segs.len() == 1
                    && args.is_empty()
                {
                    fdecl.generics.iter().find_map(|gp| match gp {
                        GenericParam::Type {
                            name: gn,
                            assoc_bounds,
                            ..
                        } if gn == &segs[0] => assoc_bounds.iter().find_map(|(tp, an, ate)| {
                            (matches!(
                                tp.last().map(String::as_str),
                                Some("Iterator" | "IntoIterator")
                            ) && an == "Item")
                                .then_some(ate)
                        }),
                        _ => None,
                    })
                } else {
                    None
                };
                if let Some(item_te) = item_te_opt
                    && let Ok(item_ty) = self.sema.resolve_type(item_te, imp_mod, Some(rty))
                    && let Some(raw_pt) = self.unwrap_var_use(cbody, pname, item_ty)
                {
                    let et = self.sema.types.deref_inner(raw_pt).unwrap_or(raw_pt);
                    if self.sema.types.is_int(et) {
                        return Some(self.sema.types.intern_array(et, es.len() as u64));
                    }
                }
            }
            return None;
        }

        // Case 2: Tuple-of-test-cases array iterated by `for pat in arr_var { ... }`.
        fn is_iter_of(iter: &Expr, var: &str) -> bool {
            if is_var_path(iter, var) {
                return true;
            }
            match &iter.kind {
                ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr: inner,
                } => is_var_path(inner, var),
                ExprKind::MethodCall {
                    receiver,
                    method,
                    args,
                    ..
                } if args.is_empty()
                    && matches!(method.as_str(), "iter" | "iter_mut" | "into_iter") =>
                {
                    is_var_path(receiver, var)
                }
                _ => false,
            }
        }
        fn find_for_over<'a>(
            stmts: &'a [Stmt],
            tail: Option<&'a Expr>,
            var: &str,
        ) -> Option<(&'a Pat, &'a Block)> {
            for e in stmts
                .iter()
                .filter_map(|s| match &s.kind {
                    StmtKind::Expr { expr, .. } => Some(expr),
                    _ => None,
                })
                .chain(tail)
            {
                if let ExprKind::For {
                    pat, iter, body, ..
                } = &e.kind
                    && is_iter_of(iter, var)
                {
                    return Some((pat, body));
                }
            }
            None
        }
        fn extract_vec_first_elem(e: &Expr) -> Option<&Expr> {
            let ExprKind::Block { block, .. } = &e.kind else {
                return None;
            };
            let is_vec_blk = block.tail.as_deref().is_some_and(|t| {
                is_var_path(t, "__v") || is_var_path(t, "__vec_lit") || is_var_path(t, "__vec_buf")
            });
            if !is_vec_blk {
                return None;
            }
            for st in &block.stmts {
                if let StmtKind::Expr {
                    expr:
                        Expr {
                            kind: ExprKind::MethodCall { method, args, .. },
                            ..
                        },
                    ..
                } = &st.kind
                    && method == "push"
                    && args.len() == 1
                {
                    return Some(&args[0]);
                }
                if let StmtKind::Let {
                    init:
                        Some(Expr {
                            kind: ExprKind::Array(elems),
                            ..
                        }),
                    ..
                } = &st.kind
                    && let Some(first) = elems.first()
                {
                    return Some(first);
                }
            }
            None
        }
        fn infer_tuple_into_from_assert(
            this: &mut BodyChecker<'_>,
            vname: &str,
            arity: usize,
            stmts: &[Stmt],
            tail: Option<&Expr>,
        ) -> Option<TypeId> {
            let mut target_ty: Option<TypeId> = None;
            for e in stmts
                .iter()
                .filter_map(|s| match &s.kind {
                    StmtKind::Expr { expr, .. } => Some(expr),
                    _ => None,
                })
                .chain(tail)
            {
                if let ExprKind::AssertEq { lhs, rhs, .. } = &e.kind {
                    let is_v_into = |x: &Expr| {
                        matches!(
                            &x.kind,
                            ExprKind::MethodCall { receiver, method, ty_args, args }
                                if method == "into"
                                    && ty_args.is_empty()
                                    && args.is_empty()
                                    && is_var_path(receiver, vname)
                        )
                    };
                    let resolve_other_side = |this: &mut BodyChecker<'_>, other: &Expr| {
                        if let Some(t) = this.quick_infer_expr_ty(other) {
                            return Some(t);
                        }
                        if let ExprKind::Path {
                            segs,
                            parent_ty_args,
                            ty_args,
                        } = &other.kind
                            && segs.len() == 1
                            && parent_ty_args.is_empty()
                            && ty_args.is_empty()
                        {
                            for st in stmts {
                                if let StmtKind::Let {
                                    pat: lpat,
                                    ty: lty,
                                    init: linit,
                                    ..
                                } = &st.kind
                                    && matches!(
                                        &lpat.kind,
                                        PatKind::Ident { name: ln, subpat: None, .. } if ln == &segs[0]
                                    )
                                {
                                    if let Some(te) = lty
                                        && !super::ast_util::type_expr_has_infer(te)
                                        && let Ok(rt) =
                                            this.sema.resolve_type(te, this.mod_id, this.self_ty)
                                    {
                                        return Some(rt);
                                    }
                                    if let Some(ie) = linit
                                        && let Some(rt) = this.quick_infer_expr_ty(ie)
                                    {
                                        return Some(rt);
                                    }
                                }
                            }
                        }
                        None
                    };
                    if is_v_into(rhs) {
                        target_ty = resolve_other_side(this, lhs);
                    } else if is_v_into(lhs) {
                        target_ty = resolve_other_side(this, rhs);
                    }
                    if target_ty.is_some() {
                        break;
                    }
                }
            }
            let exp_ty = target_ty?;
            let from_tid = this.sema.core_trait_id("convert", "From")?;
            this.sema.sync_trait_impl_index();
            let cands = this.sema.collect_trait_impl_candidates(from_tid, exp_ty);
            let mut matched: Option<TypeId> = None;
            for imp_idx in cands {
                let imp_mod = this.sema.trait_impls[imp_idx].mod_id;
                let block = alloc::rc::Rc::clone(&this.sema.trait_impls[imp_idx].block);
                let Some(GenericArg::Type(from_te)) = block
                    .trait_path
                    .as_ref()
                    .and_then(|(_, targs)| targs.first())
                else {
                    continue;
                };
                if let Some(subst) =
                    this.sema
                        .match_impl_target(&block.generics, &block.target, exp_ty, imp_mod)
                {
                    this.sema.push_subst(subst);
                    let resolved = this.sema.resolve_type(from_te, imp_mod, Some(exp_ty));
                    this.sema.pop_subst();
                    if let Ok(from_ty) = resolved
                        && let TypeKind::Tuple(tt) = this.sema.types.get(from_ty).clone()
                        && tt.elems.len() == arity
                        && tt.elems.iter().all(|&et| this.sema.types.is_int(et))
                    {
                        if matched.is_some_and(|m| m != from_ty) {
                            return None;
                        }
                        matched = Some(from_ty);
                    }
                }
            }
            matched
        }
        fn resolve_slot_ty(
            this: &mut BodyChecker<'_>,
            expr: &Expr,
            alt_rows: &[Expr],
            pat: &Pat,
            body: &Block,
            depth: usize,
        ) -> Option<TypeId> {
            if depth > 4 {
                return None;
            }
            let pat = match &pat.kind {
                PatKind::Ref { inner, .. } => inner.as_ref(),
                _ => pat,
            };
            // Concrete slot with no untyped number literals.
            if !super::ast_util::expr_has_untyped_num_lit(expr)
                && let Some(t) = this.quick_infer_expr_ty(expr)
            {
                return Some(t);
            }
            // Bare untyped integer literal bound to an ident.
            if super::is_untyped_int_expr(expr) {
                if let PatKind::Ident {
                    name, subpat: None, ..
                } = &pat.kind
                {
                    let prev_pi = core::mem::replace(&mut this.hint_prefer_int, true);
                    let h =
                        this.scan_stmts_for_var_hint(name, &body.stmts, body.tail.as_deref(), None);
                    this.hint_prefer_int = prev_pi;
                    if let Some(ht) = h {
                        let base = this.sema.types.deref_inner(ht).unwrap_or(ht);
                        if this.sema.types.is_int(base) {
                            return Some(base);
                        }
                    }
                }
                return Some(TY_I32);
            }
            // Tuple expression matched against a tuple pattern OR a single ident (e.g. `coordinates.into()`).
            if let ExprKind::Tuple(tes) = &expr.kind {
                if let PatKind::Tuple {
                    elems: pes,
                    rest_pos: None,
                } = &pat.kind
                    && pes.len() == tes.len()
                {
                    let mark = this.hint_env.len();
                    let mut pre_slots: Vec<Option<TypeId>> = Vec::with_capacity(tes.len());
                    for (si, (te, pe)) in tes.iter().zip(pes.iter()).enumerate() {
                        let known = if !super::ast_util::expr_has_untyped_num_lit(te) {
                            this.quick_infer_expr_ty(te).or_else(|| {
                                alt_rows.iter().find_map(|row| {
                                    let ExprKind::Tuple(rtes) = &row.kind else {
                                        return None;
                                    };
                                    let rte = rtes.get(si)?;
                                    (!super::ast_util::expr_has_untyped_num_lit(rte))
                                        .then(|| this.quick_infer_expr_ty(rte))
                                        .flatten()
                                })
                            })
                        } else {
                            None
                        };
                        if let Some(kt) = known {
                            this.push_pat_hint_bindings(pe, kt, "");
                        }
                        pre_slots.push(known);
                    }
                    let mut resolved = Vec::with_capacity(tes.len());
                    let mut ok = true;
                    for ((te, pe), pre) in tes.iter().zip(pes.iter()).zip(pre_slots) {
                        let st = match pre {
                            Some(t) => Some(t),
                            None => resolve_slot_ty(this, te, &[], pe, body, depth + 1),
                        };
                        if let Some(t) = st {
                            resolved.push(t);
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    this.hint_env.truncate(mark);
                    return ok.then(|| this.sema.types.intern_tuple(resolved));
                }
                if let PatKind::Ident {
                    name, subpat: None, ..
                } = &pat.kind
                {
                    // Check if `let (a, b, ...) = name;` destructures it inside `body`.
                    for (si, st) in body.stmts.iter().enumerate() {
                        if let StmtKind::Let {
                            pat: dpat,
                            init: Some(die),
                            ..
                        } = &st.kind
                            && is_var_path(die, name)
                            && matches!(&dpat.kind, PatKind::Tuple { .. })
                        {
                            let sub_blk = Block {
                                stmts: body.stmts[si + 1..].to_vec(),
                                tail: body.tail.clone(),
                                span: body.span,
                            };
                            return resolve_slot_ty(
                                this,
                                expr,
                                alt_rows,
                                dpat,
                                &sub_blk,
                                depth + 1,
                            );
                        }
                    }
                    if tes.iter().all(super::is_untyped_int_expr)
                        && let Some(tt) = infer_tuple_into_from_assert(
                            this,
                            name,
                            tes.len(),
                            &body.stmts,
                            body.tail.as_deref(),
                        )
                    {
                        return Some(tt);
                    }
                }
            }
            // `vec![elem0, ...]` bound to `scenario`, iterated by an inner `for inner_pat in scenario`.
            if let Some(vec_e0) = extract_vec_first_elem(expr)
                && let PatKind::Ident {
                    name: vname,
                    subpat: None,
                    ..
                } = &pat.kind
                && let Some((inner_pat, inner_body)) =
                    find_for_over(&body.stmts, body.tail.as_deref(), vname)
                && let Some(elem_ty) =
                    resolve_slot_ty(this, vec_e0, &[], inner_pat, inner_body, depth + 1)
                && let Some(vgid) = this.sema.core_vec_gid()
            {
                return this
                    .sema
                    .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(elem_ty)], expr.span)
                    .ok();
            }
            this.quick_infer_expr_ty(expr)
        }

        let (fpat, fbody) = find_for_over(rem, tail, arr_var)?;
        let elem_ty = resolve_slot_ty(self, e0, &es[1..], fpat, fbody, 0)?;
        if self.sema.types.is_unsized(elem_ty) {
            return None;
        }
        Some(self.sema.types.intern_array(elem_ty, es.len() as u64))
    }

    /// Infer the concrete return type of a generic slice-returning method call
    /// (e.g. `self.segment_values(i)` -> `Result<&[BigEndian<T>], ReadError>` or
    /// `self.entries()` -> `Result<&[LookupSingle<T>], ReadError>`) by tracing how
    /// elements iterated from `slice_var` (and their fields / zero-arg methods) are
    /// passed to concretely-typed callables inside `for_stmts` / `for_tail`.
    pub(super) fn infer_generic_slice_method_ret_from_for_body(
        &mut self,
        call: &Expr,
        slice_var: &str,
        for_stmts: &[Stmt],
        for_tail: Option<&Expr>,
    ) -> Option<TypeId> {
        let ExprKind::MethodCall {
            receiver,
            method,
            ty_args,
            ..
        } = &call.kind
        else {
            return None;
        };
        if !ty_args.is_empty() {
            return None;
        }
        let rty_raw = self.quick_infer_expr_ty(receiver)?;
        let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
        let (_, imp_subst, fdecl, _, fn_mod, _) =
            self.sema
                .find_generic_impl_method(rty, method)
                .or_else(|| self.sema.find_generic_impl_method(rty_raw, method))?;
        if fdecl.generics.is_empty() {
            return None;
        }
        let ret_te = fdecl.ret.clone()?;
        let inner_te = match &ret_te.kind {
            TypeExprKind::Path { segs, args }
                if matches!(segs.last().map(String::as_str), Some("Result" | "Option")) =>
            {
                match args.first() {
                    Some(GenericArg::Type(t)) => t,
                    _ => return None,
                }
            }
            _ => &ret_te,
        };
        let elem_te = match &inner_te.kind {
            TypeExprKind::Ref { inner, .. } => match &inner.kind {
                TypeExprKind::Slice(e) => e.as_ref().clone(),
                _ => return None,
            },
            TypeExprKind::Slice(e) => e.as_ref().clone(),
            _ => return None,
        };

        fn find_for_iterating<'b>(
            stmts: &'b [Stmt],
            tail: Option<&'b Expr>,
            var: &str,
        ) -> Option<(&'b str, &'b Block)> {
            fn match_iter_and_pat<'b>(iter: &'b Expr, pat: &'b Pat, var: &str) -> Option<&'b str> {
                let mut cur_iter = iter;
                let mut cur_pat = pat;
                for _ in 0..4 {
                    if let ExprKind::MethodCall {
                        receiver,
                        method,
                        args,
                        ..
                    } = &cur_iter.kind
                        && args.is_empty()
                    {
                        if method == "enumerate"
                            && let PatKind::Tuple { elems, .. } = &cur_pat.kind
                            && elems.len() == 2
                        {
                            cur_iter = receiver;
                            cur_pat = &elems[1];
                            continue;
                        }
                        if matches!(method.as_str(), "iter" | "iter_mut" | "into_iter") {
                            cur_iter = receiver;
                            continue;
                        }
                    }
                    break;
                }
                if !is_var_path(cur_iter, var) {
                    return None;
                }
                match &cur_pat.kind {
                    PatKind::Ident {
                        name, subpat: None, ..
                    } => Some(name.as_str()),
                    PatKind::Ref { inner, .. } => match &inner.kind {
                        PatKind::Ident {
                            name, subpat: None, ..
                        } => Some(name.as_str()),
                        _ => None,
                    },
                    _ => None,
                }
            }
            fn scan_e<'b>(e: &'b Expr, var: &str) -> Option<(&'b str, &'b Block)> {
                match &e.kind {
                    ExprKind::For {
                        pat, iter, body, ..
                    } => {
                        if let Some(ev) = match_iter_and_pat(iter, pat, var) {
                            return Some((ev, body));
                        }
                        find_for_iterating(&body.stmts, body.tail.as_deref(), var)
                    }
                    ExprKind::Block { block, .. } => {
                        find_for_iterating(&block.stmts, block.tail.as_deref(), var)
                    }
                    ExprKind::If {
                        then_blk,
                        else_expr,
                        ..
                    }
                    | ExprKind::IfLet {
                        then_blk,
                        else_expr,
                        ..
                    } => find_for_iterating(&then_blk.stmts, then_blk.tail.as_deref(), var)
                        .or_else(|| else_expr.as_deref().and_then(|ee| scan_e(ee, var))),
                    _ => None,
                }
            }
            for st in stmts {
                if let StmtKind::Expr { expr: e, .. } = &st.kind
                    && let Some(hit) = scan_e(e, var)
                {
                    return Some(hit);
                }
            }
            tail.and_then(|t| scan_e(t, var))
        }

        let (elem_var, for_body) = find_for_iterating(for_stmts, for_tail, slice_var)?;

        fn subst_te(te: &TypeExpr, map: &BTreeMap<String, TypeExpr>) -> TypeExpr {
            let kind = match &te.kind {
                TypeExprKind::Path { segs, args } => {
                    if segs.len() == 1
                        && args.is_empty()
                        && let Some(rep) = map.get(&segs[0])
                    {
                        return rep.clone();
                    }
                    TypeExprKind::Path {
                        segs: segs.clone(),
                        args: args
                            .iter()
                            .map(|ga| match ga {
                                GenericArg::Type(t) => GenericArg::Type(subst_te(t, map)),
                                other => other.clone(),
                            })
                            .collect(),
                    }
                }
                TypeExprKind::Ref { mutable, inner } => TypeExprKind::Ref {
                    mutable: *mutable,
                    inner: alloc::boxed::Box::new(subst_te(inner, map)),
                },
                TypeExprKind::Slice(inner) => {
                    TypeExprKind::Slice(alloc::boxed::Box::new(subst_te(inner, map)))
                }
                TypeExprKind::Tuple(ts) => {
                    TypeExprKind::Tuple(ts.iter().map(|t| subst_te(t, map)).collect())
                }
                _ => return te.clone(),
            };
            TypeExpr {
                kind,
                span: te.span,
            }
        }

        fn peel_ref_te(te: &TypeExpr) -> &TypeExpr {
            match &te.kind {
                TypeExprKind::Ref { inner, .. } => inner,
                _ => te,
            }
        }

        fn resolve_field_te(
            this: &BodyChecker<'_>,
            cur_mod: usize,
            cur_te: &TypeExpr,
            field: &str,
        ) -> Option<(usize, TypeExpr)> {
            let TypeExprKind::Path { segs, args } = &peel_ref_te(cur_te).kind else {
                return None;
            };
            let gid = this
                .sema
                .resolve_generic_type_path(segs, cur_mod)
                .map(|g| this.unwrap_generic_type_alias(g))?;
            let gt = &this.sema.generic_types[gid.0 as usize];
            let GenericTypeKind::Struct(sd) = &gt.kind else {
                return None;
            };
            let StructKind::Named(fields) = &sd.kind else {
                return None;
            };
            let fty = &fields.iter().find(|f| f.name == field)?.ty;
            let mut map = BTreeMap::new();
            for (gp, ga) in gt.generics.iter().zip(args.iter()) {
                if let (GenericParam::Type { name, .. }, GenericArg::Type(ate)) = (gp, ga) {
                    map.insert(name.clone(), ate.clone());
                }
            }
            Some((gt.mod_id, subst_te(fty, &map)))
        }

        fn resolve_method_ret_te(
            this: &mut BodyChecker<'_>,
            cur_mod: usize,
            cur_te: &TypeExpr,
            mname: &str,
        ) -> Option<(usize, TypeExpr)> {
            let TypeExprKind::Path { segs, args } = &peel_ref_te(cur_te).kind else {
                return None;
            };
            let gid = this
                .sema
                .resolve_generic_type_path(segs, cur_mod)
                .map(|g| this.unwrap_generic_type_alias(g))?;
            let (_, imp, mdecl, _) =
                this.sema
                    .find_generic_impl_for_type_template_prefilled(gid, mname, &[])?;
            if mdecl.params.len() != 1 {
                return None;
            }
            let mret = mdecl.ret.as_ref()?;
            let mut map = BTreeMap::new();
            if let TypeExprKind::Path { args: targs, .. } = &imp.block.target.kind {
                for (ta, ga) in targs.iter().zip(args.iter()) {
                    if let (
                        GenericArg::Type(TypeExpr {
                            kind:
                                TypeExprKind::Path {
                                    segs: ts,
                                    args: ta2,
                                },
                            ..
                        }),
                        GenericArg::Type(ate),
                    ) = (ta, ga)
                        && ts.len() == 1
                        && ta2.is_empty()
                    {
                        map.insert(ts[0].clone(), ate.clone());
                    }
                }
            }
            Some((imp.mod_id, subst_te(mret, &map)))
        }

        fn expr_sym_te(
            this: &mut BodyChecker<'_>,
            e: &Expr,
            sym_vars: &BTreeMap<String, (usize, TypeExpr)>,
        ) -> Option<(usize, TypeExpr)> {
            match &e.kind {
                ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } if segs.len() == 1 && parent_ty_args.is_empty() && ty_args.is_empty() => {
                    sym_vars.get(&segs[0]).cloned()
                }
                ExprKind::Field { base, field } => {
                    let FieldName::Named(fname) = field else {
                        return None;
                    };
                    let (bm, bte) = expr_sym_te(this, base, sym_vars)?;
                    resolve_field_te(this, bm, &bte, fname)
                }
                ExprKind::MethodCall {
                    receiver,
                    method,
                    ty_args,
                    args,
                } if ty_args.is_empty() && args.is_empty() => {
                    let (rm, rte) = expr_sym_te(this, receiver, sym_vars)?;
                    resolve_method_ret_te(this, rm, &rte, method)
                }
                ExprKind::Unary {
                    op: UnaryOp::Deref | UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr,
                } => expr_sym_te(this, expr, sym_vars),
                _ => None,
            }
        }

        #[allow(clippy::too_many_arguments)]
        fn scan_expr_for_call_unify(
            this: &mut BodyChecker<'_>,
            e: &Expr,
            sym_vars: &BTreeMap<String, (usize, TypeExpr)>,
            generics: &[GenericParam],
            inf_t: &mut BTreeMap<String, TypeId>,
            inf_c: &mut BTreeMap<String, (i128, TypeId)>,
            fn_mod: usize,
            rty: TypeId,
        ) {
            match &e.kind {
                ExprKind::Call { callee, args } => {
                    let param_tys: Option<Vec<TypeId>> = this
                        .quick_infer_expr_ty(callee)
                        .and_then(|cty| {
                            let cty = this.sema.types.deref_inner(cty).unwrap_or(cty);
                            this.sema
                                .closures
                                .get(&cty)
                                .map(|c| c.params.clone())
                                .or_else(|| match this.sema.types.get(cty) {
                                    TypeKind::FnPtr(fp) => Some(fp.params.clone()),
                                    TypeKind::DynTrait(dt) => {
                                        dt.fn_sig.as_ref().map(|(ps, _)| ps.clone())
                                    }
                                    _ => None,
                                })
                        })
                        .or_else(|| {
                            if let ExprKind::Path { segs, .. } = &callee.kind
                                && let Some(fid) =
                                    this.sema.resolve_fn_path(segs, this.mod_id, this.self_ty)
                            {
                                Some(this.sema.fn_sigs[fid.0 as usize].params.clone())
                            } else {
                                None
                            }
                        });
                    if let Some(ptys) = param_tys
                        && ptys.len() == args.len()
                    {
                        for (arg, &pty) in args.iter().zip(ptys.iter()) {
                            if let Some((_, sym_te)) = expr_sym_te(this, arg, sym_vars) {
                                this.sema.unify_type_expr(
                                    &sym_te,
                                    pty,
                                    generics,
                                    inf_t,
                                    inf_c,
                                    fn_mod,
                                    Some(rty),
                                );
                            }
                        }
                    }
                    for arg in args {
                        scan_expr_for_call_unify(
                            this, arg, sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                        );
                    }
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => {
                    scan_expr_for_call_unify(
                        this, cond, sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                    );
                    scan_block_for_call_unify(
                        this,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        sym_vars,
                        generics,
                        inf_t,
                        inf_c,
                        fn_mod,
                        rty,
                    );
                    if let Some(ee) = else_expr.as_deref() {
                        scan_expr_for_call_unify(
                            this, ee, sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                        );
                    }
                }
                ExprKind::IfLet {
                    scrutinee,
                    then_blk,
                    else_expr,
                    ..
                } => {
                    scan_expr_for_call_unify(
                        this, scrutinee, sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                    );
                    scan_block_for_call_unify(
                        this,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        sym_vars,
                        generics,
                        inf_t,
                        inf_c,
                        fn_mod,
                        rty,
                    );
                    if let Some(ee) = else_expr.as_deref() {
                        scan_expr_for_call_unify(
                            this, ee, sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                        );
                    }
                }
                ExprKind::Block { block, .. } => {
                    scan_block_for_call_unify(
                        this,
                        &block.stmts,
                        block.tail.as_deref(),
                        sym_vars,
                        generics,
                        inf_t,
                        inf_c,
                        fn_mod,
                        rty,
                    );
                }
                ExprKind::Unary { expr, .. } | ExprKind::Try(expr) => {
                    scan_expr_for_call_unify(
                        this, expr, sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                    );
                }
                ExprKind::Binary { lhs, rhs, .. } => {
                    scan_expr_for_call_unify(
                        this, lhs, sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                    );
                    scan_expr_for_call_unify(
                        this, rhs, sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                    );
                }
                ExprKind::MethodCall { receiver, args, .. } => {
                    scan_expr_for_call_unify(
                        this, receiver, sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                    );
                    for a in args {
                        scan_expr_for_call_unify(
                            this, a, sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                        );
                    }
                }
                _ => {}
            }
        }

        #[allow(clippy::too_many_arguments)]
        fn scan_block_for_call_unify(
            this: &mut BodyChecker<'_>,
            stmts: &[Stmt],
            tail: Option<&Expr>,
            base_sym_vars: &BTreeMap<String, (usize, TypeExpr)>,
            generics: &[GenericParam],
            inf_t: &mut BTreeMap<String, TypeId>,
            inf_c: &mut BTreeMap<String, (i128, TypeId)>,
            fn_mod: usize,
            rty: TypeId,
        ) {
            let mut sym_vars = base_sym_vars.clone();
            for st in stmts {
                match &st.kind {
                    StmtKind::Let { pat, init, .. } => {
                        if let Some(ie) = init {
                            if let PatKind::Ident {
                                name, subpat: None, ..
                            } = &pat.kind
                                && let Some(ste) = expr_sym_te(this, ie, &sym_vars)
                            {
                                sym_vars.insert(name.clone(), ste);
                            }
                            scan_expr_for_call_unify(
                                this, ie, &sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                            );
                        }
                    }
                    StmtKind::Expr { expr: e, .. } => {
                        scan_expr_for_call_unify(
                            this, e, &sym_vars, generics, inf_t, inf_c, fn_mod, rty,
                        );
                    }
                    StmtKind::Item(_) => {}
                }
            }
            if let Some(t) = tail {
                scan_expr_for_call_unify(this, t, &sym_vars, generics, inf_t, inf_c, fn_mod, rty);
            }
        }

        let mut sym_vars = BTreeMap::new();
        sym_vars.insert(String::from(elem_var), (fn_mod, elem_te));
        let mut inf_t = BTreeMap::new();
        let mut inf_c = BTreeMap::new();
        scan_block_for_call_unify(
            self,
            &for_body.stmts,
            for_body.tail.as_deref(),
            &sym_vars,
            &fdecl.generics,
            &mut inf_t,
            &mut inf_c,
            fn_mod,
            rty,
        );
        if inf_t.is_empty() && inf_c.is_empty() {
            return None;
        }
        self.try_resolve_under(&ret_te, fn_mod, Some(rty), Some(&imp_subst), &inf_t, &inf_c)
    }
}
