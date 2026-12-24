//! Bidirectional hint inference for locals, collections, channels, destructuring, and closures.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::ops::ControlFlow;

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

mod array_slice;
mod channels;
mod closure_sig;
mod collection_ctor;
mod collection_ctor_generic;
mod collection_ctor_map;
mod collection_ctor_seq;
mod destr_assign;
mod iter_index;
mod method_args;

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
            TypeExprKind::FnPtr(__fp) => {
                let FnPtrTypeExpr {
                    params,
                    ret,
                    abi,
                    is_variadic,
                } = __fp.as_ref();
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
            TypeExprKind::DynTrait(__dt)
                if let DynTraitTypeExpr {
                    path,
                    fn_bound: Some(fb),
                    ..
                } = __dt.as_ref() =>
            {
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
                        autos: Vec::new(),
                        trait_id: usize::MAX,
                        name: path.join("::"),
                        type_args: Vec::new(),
                        assoc_bindings: Vec::new(),
                        fn_sig: Some((out_p, out_r)),
                    }));
                }
                self.sema.resolve_type(te, self.mod_id, self.self_ty)
            }
            TypeExprKind::DynTrait(__dt)
                if let DynTraitTypeExpr {
                    path,
                    args,
                    assoc_bindings,
                    fn_bound: None,
                } = __dt.as_ref() =>
            {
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
                        autos: Vec::new(),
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
            ExprKind::If { .. } | ExprKind::IfLet(_) | ExprKind::Match { .. }
        ) && args.len() == 1
            && matches!(&args[0], GenericArg::Type(te) if type_expr_has_infer(te))
            && let Some(raw_gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
        {
            // Infer `let attrs: Vec<_> = if cond { a.iter().map(...).collect() } else { ... };`
            // by extracting the `Iterator::Item` type from any branch ending in `.collect()`.
            fn find_collect_recv(e: &Expr) -> Option<&Expr> {
                match &e.kind {
                    ExprKind::MethodCall(__mc)
                        if let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ty_args,
                            ..
                        } = __mc.as_ref()
                            && method == "collect"
                            && args.is_empty()
                            && ty_args.is_empty() =>
                    {
                        Some(receiver)
                    }
                    ExprKind::Block { block, .. } => {
                        block.tail.as_deref().and_then(find_collect_recv)
                    }
                    ExprKind::If {
                        then_blk,
                        else_expr,
                        ..
                    } => then_blk
                        .tail
                        .as_deref()
                        .and_then(find_collect_recv)
                        .or_else(|| else_expr.as_deref().and_then(find_collect_recv)),
                    ExprKind::IfLet(__il) => {
                        let IfLetExpr {
                            then_blk,
                            else_expr,
                            ..
                        } = __il.as_ref();
                        then_blk
                            .tail
                            .as_deref()
                            .and_then(find_collect_recv)
                            .or_else(|| else_expr.as_deref().and_then(find_collect_recv))
                    }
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
                        let ExprKind::MethodCall(__mc) = &recv.kind else {
                            return None;
                        };
                        let MethodCallExpr {
                            receiver: map_base,
                            method: mm,
                            args: margs,
                            ..
                        } = __mc.as_ref();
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
            args: __pa,
        } = &tail.kind
        else {
            return None;
        };
        let parent_ty_args = __pa.parent_ty_args();
        let ty_args = __pa.ty_args();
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
            if let (GenericParam::Type(__tp), GenericArg::Type(ate)) = (gp, ga)
                && let TypeGenericParam { name, .. } = __tp.as_ref()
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
            let ExprKind::MethodCall(__mc) = &se.kind else {
                continue;
            };
            let MethodCallExpr {
                receiver,
                method,
                args: margs,
                ..
            } = __mc.as_ref();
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
            is_var_path(t, "$v") || is_var_path(t, "$vec_lit") || is_var_path(t, "$vec_buf")
        }) {
            return None;
        }
        let slit_fields = vblk.stmts.iter().find_map(|st| {
            let StmtKind::Expr { expr: se, .. } = &st.kind else {
                return None;
            };
            let ExprKind::MethodCall(__mc) = &se.kind else {
                return None;
            };
            let MethodCallExpr { method, args, .. } = __mc.as_ref();
            if method == "push"
                && args.len() == 1
                && let ExprKind::StructLit(__sl) = &args[0].kind
                && let StructLitExpr { fields, .. } = __sl.as_ref()
            {
                Some(fields)
            } else {
                None
            }
        })?;
        let mut inf_types = BTreeMap::new();
        let mut inf_consts = BTreeMap::new();
        for (gp, ga) in stpl.generics.iter().zip(iargs.iter()) {
            if let (GenericParam::Type(__tp), GenericArg::Type(te)) = (gp, ga)
                && let TypeGenericParam { name, .. } = __tp.as_ref()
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
                    ExprKind::MethodCall(__mc) => {
                        let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref();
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
                    ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                        find_opt_field_val_stmts(this, fname, &block.stmts, block.tail.as_deref())
                    }
                    ExprKind::While(__wh) => {
                        let WhileExpr { body: block, .. } = __wh.as_ref();
                        find_opt_field_val_stmts(this, fname, &block.stmts, block.tail.as_deref())
                    }
                    ExprKind::WhileLet(__wl) => {
                        let WhileLetExpr { body: block, .. } = __wl.as_ref();
                        find_opt_field_val_stmts(this, fname, &block.stmts, block.tail.as_deref())
                    }
                    ExprKind::For(__fe) => {
                        let ForExpr { body: block, .. } = __fe.as_ref();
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
                    ExprKind::IfLet(__il) => {
                        let IfLetExpr {
                            scrutinee,
                            then_blk,
                            else_expr,
                            ..
                        } = __il.as_ref();
                        find_opt_field_val(this, fname, scrutinee)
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
                            })
                    }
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
                        StmtKind::Let(__ls)
                            if let LetStmt { init: Some(ie), .. } = __ls.as_ref() =>
                        {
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
            if let (GenericParam::Type(__tp), GenericArg::Type(ate)) = (gp, ga)
                && let TypeGenericParam { name: gname, .. } = __tp.as_ref()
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
                if let PatKind::TupleStruct(__ts) = &arm.pat.kind
                    && let TupleStructPat { path, elems, .. } = __ts.as_ref()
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
                GenericParam::Type(__tp) => {
                    let TypeGenericParam { name: gn, .. } = __tp.as_ref();
                    inf_types.contains_key(gn)
                }
                GenericParam::Const(__cp) => {
                    let ConstGenericParam { name: gn, .. } = __cp.as_ref();
                    inf_consts.contains_key(gn)
                }
            }) {
                let mut margs = Vec::with_capacity(tpl.generics.len());
                for gp in &tpl.generics {
                    match gp {
                        GenericParam::Type(__tp) => {
                            let TypeGenericParam { name: gn, .. } = __tp.as_ref();
                            margs.push(MonoArg::Type(inf_types[gn]));
                        }
                        GenericParam::Const(__cp) => {
                            let ConstGenericParam { name: gn, .. } = __cp.as_ref();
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
        // Unwrap `Option<Inner<_>>` when the closure body binds `let mut x = param.unwrap_or_default();`
        // (e.g. `try_fold(None, |docs: Option<Vec<_>>, expr| { let mut docs = docs.unwrap_or_default(); docs.push(val); ... })`).
        if Some(gid) == self.sema.core_option_gid()
            && args.len() == 1
            && let GenericArg::Type(inner_arg_te) = &args[0]
            && type_expr_has_infer(inner_arg_te)
            && let ExprKind::Block { block, .. } = &body.kind
        {
            let mark = self.hint_env.len();
            let mut resolved_inner: Option<TypeId> = None;
            for (si, st) in block.stmts.iter().enumerate() {
                if let StmtKind::Let(__ls) = &st.kind
                    && let LetStmt { pat, ty, init, .. } = __ls.as_ref()
                {
                    if let PatKind::Ident {
                        name: inner_name,
                        subpat: None,
                        ..
                    } = &pat.kind
                        && let Some(Expr {
                            kind: ExprKind::MethodCall(__mc),
                            ..
                        }) = init.as_ref()
                        && let MethodCallExpr {
                            receiver, method, ..
                        } = __mc.as_ref()
                        && is_var_path(receiver, name)
                        && matches!(
                            method.as_str(),
                            "unwrap_or_default" | "unwrap_or_else" | "unwrap" | "expect"
                        )
                    {
                        let rem_expr = Expr {
                            kind: ExprKind::Block {
                                label: None,
                                block: Box::new(Block {
                                    stmts: block.stmts[si + 1..].to_vec(),
                                    tail: block.tail.clone(),
                                    items: block.items,
                                    span: block.span,
                                }),
                                is_unsafe: false,
                            },
                            span: block.span,
                        };
                        resolved_inner = self.infer_partial_closure_param_from_body(
                            inner_name,
                            inner_arg_te,
                            &rem_expr,
                        );
                        break;
                    }
                    let bty = ty
                        .as_ref()
                        .filter(|te| !type_expr_has_infer(te))
                        .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok())
                        .or_else(|| {
                            init.as_ref()
                                .and_then(|ie| self.quick_infer_expr_ty_ex(ie, true))
                        });
                    if let Some(bt) = bty {
                        self.push_pat_hint_bindings(pat, bt, name);
                    }
                }
            }
            self.hint_env.truncate(mark);
            if let Some(inner_ty) = resolved_inner
                && let Ok(mut ty) = self.sema.instantiate_generic_type_mono(
                    gid,
                    vec![MonoArg::Type(inner_ty)],
                    te.span,
                )
            {
                for &m in ref_muts.iter().rev() {
                    ty = self.sema.types.intern_ref(m, ty);
                }
                return Some(ty);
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
                ExprKind::MethodCall(__mc) => {
                    let MethodCallExpr {
                        receiver,
                        method,
                        args: margs,
                        ..
                    } = __mc.as_ref();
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
                ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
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
                ExprKind::While(__wh) => {
                    let WhileExpr { body: block, .. } = __wh.as_ref();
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
                ExprKind::For(__fe) => {
                    let ForExpr {
                        pat, iter, body, ..
                    } = __fe.as_ref();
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
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        pat,
                        scrutinee,
                        then_blk,
                        else_expr,
                    } = __il.as_ref();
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
                ExprKind::WhileLet(__wl) => {
                    let WhileLetExpr {
                        pat,
                        scrutinee,
                        body,
                        ..
                    } = __wl.as_ref();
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
                    StmtKind::Let(__ls) => {
                        let LetStmt { pat, ty, init, .. } = __ls.as_ref();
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
                    if let (GenericParam::Type(__tp), GenericArg::Type(ate)) = (gp, ga)
                        && let TypeGenericParam { name: gname, .. } = __tp.as_ref()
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
            if let GenericParam::Type(__tp) = gp
                && let TypeGenericParam {
                    name: gname,
                    default,
                    ..
                } = __tp.as_ref()
                && !inf_types.contains_key(gname)
            {
                let def_ty = default
                    .as_ref()
                    .and_then(|d| self.sema.resolve_type(d, tpl_mod, None).ok())
                    .or_else(|| {
                        if idx == 1 && tpl.name == "HashSet" {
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && method == "enumerate"
                    && args.is_empty() =>
            {
                (true, receiver.as_ref())
            }
            _ => (false, map_recv),
        };
        let ExprKind::MethodCall(__mc) = &into_iter_expr.kind else {
            return None;
        };
        let MethodCallExpr {
            receiver: arr_expr,
            method: ii_m,
            args: ii_args,
            ..
        } = __mc.as_ref();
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
                    GenericParam::Type(__tp),
                ) = (ta, tgp)
                    && let TypeGenericParam {
                        default: Some(def_te),
                        ..
                    } = __tp.as_ref()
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
        let ExprKind::Path { segs, args: __pa } = &callee.kind else {
            return None;
        };
        let parent_ty_args = __pa.parent_ty_args();
        let ty_args = __pa.ty_args();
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
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { receiver, method, .. } = __mc.as_ref(); matches!(method.as_str(), "unwrap" | "expect")
                        && is_var_path(receiver, name) })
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
            PatKind::TupleStruct(__ts)
                if let TupleStructPat {
                    path,
                    elems: ps,
                    rest_pos: None,
                    ..
                } = __ts.as_ref()
                    && !ps.is_empty() =>
            {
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
}
