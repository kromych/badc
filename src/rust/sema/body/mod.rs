//! Function-body type checking, pattern resolution, control-flow desugaring
//! (`if let`, `while let`, `let ... else`, `for`), and HIR construction.

mod ast_util;
mod builtins;
mod calls;
mod coercion;
mod expr;
mod format;
mod generic_calls;
mod infer;
mod infer_scan;
mod local_items;
mod loops;
mod methods;
mod ops;
mod paths;
mod patterns;
mod structs;

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::closures::CapturedEnv;
use super::const_eval::ConstVal;
use super::generics::*;
use super::{PendingFn, Sema};

pub(super) use ast_util::type_expr_has_infer;
use ast_util::{
    expr_is_closure_like, expr_needs_inference_hint, is_untyped_float_expr, is_untyped_int_expr,
    is_var_path,
};

pub(super) type LocalConstRestore = (String, Option<(ConstVal, TypeId)>);
pub(super) type LocalStaticRestore = (String, Option<(GlobalId, TypeId)>);

pub(super) struct LoopCtx {
    pub(super) label: Option<String>,
    pub(super) label_id: u32,
    pub(super) is_block: bool,
    pub(super) break_ty: Option<TypeId>,
}

#[derive(Clone, Copy)]
pub(super) enum PendingArgHint {
    Type(TypeId),
    IterItem(TypeId),
}

pub(super) struct BodyChecker<'a> {
    pub(super) sema: &'a mut Sema,
    pub(super) mod_id: usize,
    pub(super) file: FileId,
    pub(super) self_ty: Option<TypeId>,
    pub(super) ret_ty: TypeId,
    pub(super) is_inferring_ret: bool,
    pub(super) inferred_ret: Option<TypeId>,
    pub(super) provisional_try_ret: Option<TypeId>,
    pub(super) provisional_result_ok: Option<TypeId>,
    pub(super) partial_rpit_ret: Option<(usize, TypeExpr, Option<SubstEnv>)>,
    pub(super) rpit_sig: Option<RpitFnSig>,
    pub(super) rpit_iter_item: Option<TypeId>,
    pub(super) expected_closure_sig: Option<(Vec<TypeId>, Option<TypeId>)>,
    pub(super) expected_closure_partial_ret: Option<(usize, TypeExpr, Option<SubstEnv>)>,
    pub(super) expected_partial_ty: Option<(usize, TypeExpr, Option<SubstEnv>)>,
    pub(super) pending_arg0_hint: Option<PendingArgHint>,
    pub(super) try_ok_hint: Option<TypeId>,
    pub(super) param_into_hints: BTreeMap<String, TypeId>,
    pub(super) param_trait_bound_hints: BTreeMap<String, Vec<(TraitId, Vec<TypeId>)>>,
    pub(super) type_param_trait_bounds: BTreeMap<String, Vec<TraitId>>,
    pub(super) ty_trait_bound_hints: BTreeMap<TypeId, Vec<(TraitId, Vec<TypeId>)>>,
    pub(super) type_param_vars: alloc::collections::BTreeSet<String>,
    pub(super) locals: Vec<HirLocal>,
    pub(super) scopes: Vec<BTreeMap<String, LocalId>>,
    pub(super) local_consts: Vec<BTreeMap<String, (ConstVal, TypeId)>>,
    pub(super) local_const_restores: Vec<Vec<LocalConstRestore>>,
    pub(super) local_type_restores: Vec<Vec<(String, Option<TypeId>)>>,
    pub(super) local_fn_restores: Vec<Vec<(String, Option<FnId>)>>,
    pub(super) local_static_restores: Vec<Vec<LocalStaticRestore>>,
    pub(super) local_submod_restores: Vec<Vec<(String, Option<usize>)>>,
    pub(super) local_mod_restores: Vec<Option<super::ModuleScope>>,
    pub(super) or_pat_bindings: Option<BTreeMap<String, LocalId>>,
    pub(super) loops: Vec<LoopCtx>,
    pub(super) captured_env: Option<CapturedEnv>,
    pub(super) hint_env: Vec<(String, Option<TypeId>)>,
    pub(super) hint_target_gid: Option<GenericTypeId>,
    pub(super) ctor_hint_depth: u8,
}

impl Sema {
    pub(super) fn check_fn_body(&mut self, pf: PendingFn) -> Result<HirFn, RustError> {
        let sig = self.fn_sigs[pf.fn_id.0 as usize].clone();
        let body_ast = pf.decl.body.ok_or_else(|| {
            RustError::new(
                Phase::Sema,
                pf.decl.span,
                format!("function `{}` has no body", sig.name),
            )
        })?;

        let is_rpit = sig.is_rpit;
        let partial_rpit_ret = if is_rpit {
            pf.decl
                .ret
                .as_ref()
                .map(|r| (pf.mod_id, super::strip_impl_trait_to_infer(r), None))
        } else {
            None
        };
        let rpit_closure_hint = sig
            .rpit_sig
            .as_ref()
            .map(|r| (r.params.clone(), Some(r.ret)));
        let rpit_iter_item = if is_rpit
            && let Some(ret_te) = &pf.decl.ret
            && let TypeExprKind::ImplTrait { assoc_bounds, .. } = &ret_te.kind
        {
            if let Some(ref s) = pf.subst {
                self.push_subst(s.clone());
            }
            let item = assoc_bounds.iter().find_map(|(_, aname, ate)| {
                if aname == "Item" {
                    self.resolve_type(ate, pf.mod_id, pf.self_ty).ok()
                } else {
                    None
                }
            });
            if pf.subst.is_some() {
                self.pop_subst();
            }
            item
        } else {
            None
        };

        // Collect `param_name -> Target` hints from `U: Into<Target>`, `U: AsRef<Target>`,
        // `U: RangeBounds<Target>`, etc. on the enclosing generic function so calls like
        // `param.into()`, `param.as_ref()`, `range.start_bound()` resolve unambiguously.
        let mut param_into_hints = BTreeMap::new();
        let mut param_trait_bound_hints: BTreeMap<String, Vec<(TraitId, Vec<TypeId>)>> =
            BTreeMap::new();
        let mut type_param_trait_bounds: BTreeMap<String, Vec<TraitId>> = BTreeMap::new();
        let mut ty_trait_bound_hints: BTreeMap<TypeId, Vec<(TraitId, Vec<TypeId>)>> =
            BTreeMap::new();
        let mut type_param_vars: alloc::collections::BTreeSet<String> =
            alloc::collections::BTreeSet::new();
        if !pf.decl.generics.is_empty() {
            if let Some(ref s) = pf.subst {
                self.push_subst(s.clone());
            }
            for gp in &pf.decl.generics {
                if let GenericParam::Type {
                    name,
                    trait_bounds,
                    trait_bound_args,
                    ..
                } = gp
                {
                    let mut all_tids: Vec<TraitId> = Vec::new();
                    let mut queue: Vec<TraitId> = Vec::new();
                    for tb in trait_bounds {
                        if let Some(tid) = self.resolve_trait_path(tb, pf.mod_id)
                            && !all_tids.contains(&tid)
                        {
                            all_tids.push(tid);
                            queue.push(tid);
                        }
                    }
                    for (tpath, targs) in trait_bound_args {
                        if let Some(tid) = self.resolve_trait_path(tpath, pf.mod_id) {
                            if !all_tids.contains(&tid) {
                                all_tids.push(tid);
                                queue.push(tid);
                            }
                            if let Some(concrete_p) = self.lookup_subst_type(name) {
                                let mut resolved = Vec::new();
                                let mut ok = true;
                                for ga in targs {
                                    if let GenericArg::Type(te) = ga {
                                        if let Ok(rt) = self.resolve_type(te, pf.mod_id, pf.self_ty)
                                        {
                                            resolved.push(rt);
                                        } else {
                                            ok = false;
                                            break;
                                        }
                                    }
                                }
                                if ok && !resolved.is_empty() {
                                    ty_trait_bound_hints
                                        .entry(concrete_p)
                                        .or_default()
                                        .push((tid, resolved));
                                }
                            }
                        }
                    }
                    while let Some(cur_tid) = queue.pop() {
                        let tmod = self.traits[cur_tid.0 as usize].mod_id;
                        let supers = self.traits[cur_tid.0 as usize].decl.supertraits.clone();
                        for spath in supers {
                            if let Some(stid) = self.resolve_trait_path(&spath, tmod)
                                && !all_tids.contains(&stid)
                            {
                                all_tids.push(stid);
                                queue.push(stid);
                            }
                        }
                    }
                    if !all_tids.is_empty() {
                        type_param_trait_bounds.insert(name.clone(), all_tids);
                    }
                }
            }
            for fp in &pf.decl.params {
                if let FnParam::Typed {
                    pat:
                        Pat {
                            kind: PatKind::Ident { name: pname, .. },
                            ..
                        },
                    ty,
                    ..
                } = fp
                {
                    let inner_ty = match &ty.kind {
                        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                        _ => ty,
                    };
                    let TypeExprKind::Path { segs, args } = &inner_ty.kind else {
                        continue;
                    };
                    if segs.len() != 1 || !args.is_empty() {
                        continue;
                    }
                    let gname = &segs[0];
                    for gp in &pf.decl.generics {
                        if let GenericParam::Type {
                            name,
                            trait_bounds,
                            trait_bound_args,
                            ..
                        } = gp
                            && name == gname
                        {
                            if !trait_bounds.is_empty() || !trait_bound_args.is_empty() {
                                type_param_vars.insert(pname.clone());
                            }
                            for (tpath, targs) in trait_bound_args {
                                let tlast = tpath.last().map(String::as_str);
                                if tlast == Some("Into")
                                    && let Some(GenericArg::Type(target_te)) = targs.first()
                                    && let Ok(target_ty) =
                                        self.resolve_type(target_te, pf.mod_id, pf.self_ty)
                                {
                                    param_into_hints.insert(pname.clone(), target_ty);
                                }
                                if let Some(tid) = self.resolve_trait_path(tpath, pf.mod_id) {
                                    let mut resolved = Vec::new();
                                    let mut ok = true;
                                    for ga in targs {
                                        if let GenericArg::Type(te) = ga {
                                            if let Ok(rt) =
                                                self.resolve_type(te, pf.mod_id, pf.self_ty)
                                            {
                                                resolved.push(rt);
                                            } else {
                                                ok = false;
                                                break;
                                            }
                                        }
                                    }
                                    if ok && !resolved.is_empty() {
                                        param_trait_bound_hints
                                            .entry(pname.clone())
                                            .or_default()
                                            .push((tid, resolved));
                                    }
                                }
                            }
                            if let Some(btids) = type_param_trait_bounds.get(gname) {
                                let entry =
                                    param_trait_bound_hints.entry(pname.clone()).or_default();
                                for &btid in btids {
                                    if !entry.iter().any(|(t, _)| *t == btid) {
                                        entry.push((btid, Vec::new()));
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if pf.subst.is_some() {
                self.pop_subst();
            }
        }

        let mut bc = BodyChecker {
            sema: self,
            mod_id: pf.mod_id,
            file: pf.file,
            self_ty: pf.self_ty,
            ret_ty: sig.ret,
            is_inferring_ret: is_rpit,
            inferred_ret: None,
            provisional_try_ret: None,
            provisional_result_ok: None,
            partial_rpit_ret,
            rpit_sig: sig.rpit_sig.clone(),
            rpit_iter_item,
            expected_closure_sig: rpit_closure_hint.clone(),
            expected_closure_partial_ret: None,
            expected_partial_ty: None,
            pending_arg0_hint: None,
            try_ok_hint: None,
            param_into_hints,
            param_trait_bound_hints,
            type_param_trait_bounds,
            ty_trait_bound_hints,
            type_param_vars,
            locals: Vec::new(),
            scopes: vec![BTreeMap::new()],
            local_consts: vec![BTreeMap::new()],
            local_const_restores: vec![Vec::new()],
            local_type_restores: vec![Vec::new()],
            local_fn_restores: vec![Vec::new()],
            local_static_restores: vec![Vec::new()],
            local_submod_restores: vec![Vec::new()],
            local_mod_restores: vec![None],
            or_pat_bindings: None,
            loops: Vec::new(),
            captured_env: None,
            hint_env: Vec::new(),
            hint_target_gid: None,
            ctor_hint_depth: 0,
        };

        // Bind parameters (including pattern destructuring in parameter lists).
        let mut params = Vec::with_capacity(sig.params.len());
        let mut param_destruct_stmts = Vec::new();
        for (i, p) in pf.decl.params.iter().enumerate() {
            let pty = sig.params[i];
            match p {
                FnParam::SelfParam { is_mut, span, .. } => {
                    let lid = bc.alloc_local(String::from("self"), pty, *is_mut, true, *span);
                    bc.bind_local(String::from("self"), lid);
                    params.push((lid, pty));
                }
                FnParam::Typed { pat, span, .. } => match &pat.kind {
                    PatKind::Ident {
                        is_mut,
                        name,
                        subpat: None,
                        ..
                    } => {
                        let lid = bc.alloc_local(name.clone(), pty, *is_mut, true, *span);
                        bc.bind_local(name.clone(), lid);
                        params.push((lid, pty));
                    }
                    PatKind::Wildcard => {
                        let lid = bc.alloc_local(format!("__arg{i}"), pty, false, true, *span);
                        params.push((lid, pty));
                    }
                    _ => {
                        let lid = bc.alloc_local(format!("__arg{i}"), pty, false, true, *span);
                        params.push((lid, pty));
                        let hpat = bc.check_pat(pat, pty)?;
                        param_destruct_stmts.push(HirStmt::Let {
                            pat: hpat,
                            init: Some(HirExpr {
                                kind: HirExprKind::Local(lid),
                                ty: pty,
                                span: *span,
                            }),
                            span: *span,
                        });
                    }
                },
            }
        }

        let exp_body = if is_rpit { None } else { Some(sig.ret) };
        let mut body = bc.check_block(&body_ast, exp_body)?;
        if !param_destruct_stmts.is_empty() {
            param_destruct_stmts.extend(body.stmts);
            body.stmts = param_destruct_stmts;
        }
        let final_ret = if is_rpit {
            let inferred = bc
                .inferred_ret
                .or_else(|| body.tail.as_ref().map(|t| t.ty).filter(|&t| t != TY_NEVER))
                .or(if body.tail.is_none() {
                    Some(TY_UNIT)
                } else {
                    None
                });
            let Some(concrete_ret) = inferred else {
                return Err(RustError::new(
                    Phase::Sema,
                    body_ast.span,
                    format!("could not infer concrete return type for `{}`", sig.name),
                ));
            };
            if let Some(tail) = body.tail.take() {
                let coerced = bc.coerce_expr(*tail, concrete_ret)?;
                body.ty = concrete_ret;
                body.tail = Some(Box::new(coerced));
            }
            concrete_ret
        } else {
            // Coerce tail expression to declared return type if needed.
            if let Some(tail) = body.tail.take() {
                let coerced = bc.coerce_expr(*tail, sig.ret)?;
                body.ty = sig.ret;
                body.tail = Some(Box::new(coerced));
            } else if body.ty != TY_NEVER && sig.ret != TY_UNIT {
                // Allow functions whose statements all end in `return` / diverging exprs.
                let ends_diverging = body.stmts.last().is_some_and(
                    |s| matches!(s, HirStmt::Expr { expr, .. } if expr.ty == TY_NEVER),
                );
                if !ends_diverging {
                    return Err(RustError::new(
                        Phase::Sema,
                        body_ast.span,
                        format!(
                            "mismatched return type in `{}`: expected `{}`, found `()`",
                            sig.name,
                            bc.sema.types.type_name(sig.ret)
                        ),
                    ));
                }
            }
            sig.ret
        };

        let locals = bc.locals;
        Ok(HirFn {
            id: pf.fn_id,
            name: sig.name,
            link_name: sig.link_name,
            is_exported: sig.is_exported,
            is_c_abi: sig.is_c_abi,
            is_inline: sig.is_inline,
            is_always_inline: sig.is_always_inline,
            is_noinline: sig.is_noinline,
            is_cold: sig.is_cold,
            params,
            ret: final_ret,
            locals,
            body,
            file: pf.file,
            span: pf.decl.span,
        })
    }
}

impl<'a> BodyChecker<'a> {
    pub(super) fn alloc_local(
        &mut self,
        name: String,
        ty: TypeId,
        is_mut: bool,
        is_param: bool,
        span: Span,
    ) -> LocalId {
        let id = LocalId(self.locals.len() as u32);
        self.locals.push(HirLocal {
            id,
            name,
            ty,
            is_mut,
            is_param,
            span,
        });
        id
    }

    pub(super) fn bind_local(&mut self, name: String, id: LocalId) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, id);
        }
    }

    pub(super) fn lookup_local(&self, name: &str) -> Option<(LocalId, TypeId)> {
        for scope in self.scopes.iter().rev() {
            if let Some(&id) = scope.get(name) {
                return Some((id, self.locals[id.0 as usize].ty));
            }
        }
        None
    }

    fn lookup_local_const(&self, name: &str) -> Option<(ConstVal, TypeId)> {
        for scope in self.local_consts.iter().rev() {
            if let Some(cv) = scope.get(name) {
                return Some(cv.clone());
            }
        }
        None
    }

    fn push_scope(&mut self) {
        self.scopes.push(BTreeMap::new());
        self.local_consts.push(BTreeMap::new());
        self.local_const_restores.push(Vec::new());
        self.local_type_restores.push(Vec::new());
        self.local_fn_restores.push(Vec::new());
        self.local_static_restores.push(Vec::new());
        self.local_submod_restores.push(Vec::new());
        self.local_mod_restores.push(None);
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
        self.local_consts.pop();
        if let Some(Some(saved_mod)) = self.local_mod_restores.pop() {
            self.sema.modules[self.mod_id] = saved_mod;
        }
        if let Some(restores) = self.local_const_restores.pop() {
            for (name, prev) in restores.into_iter().rev() {
                match prev {
                    Some(c) => {
                        self.sema.modules[self.mod_id].consts.insert(name, c);
                    }
                    None => {
                        self.sema.modules[self.mod_id].consts.remove(&name);
                    }
                }
            }
        }
        if let Some(restores) = self.local_type_restores.pop() {
            for (name, prev) in restores.into_iter().rev() {
                match prev {
                    Some(tid) => {
                        self.sema.modules[self.mod_id].types.insert(name, tid);
                    }
                    None => {
                        self.sema.modules[self.mod_id].types.remove(&name);
                    }
                }
            }
        }
        if let Some(restores) = self.local_fn_restores.pop() {
            for (name, prev) in restores.into_iter().rev() {
                match prev {
                    Some(fid) => {
                        self.sema.modules[self.mod_id].fns.insert(name, fid);
                    }
                    None => {
                        self.sema.modules[self.mod_id].fns.remove(&name);
                    }
                }
            }
        }
        if let Some(restores) = self.local_static_restores.pop() {
            for (name, prev) in restores.into_iter().rev() {
                match prev {
                    Some(st) => {
                        self.sema.modules[self.mod_id].statics.insert(name, st);
                    }
                    None => {
                        self.sema.modules[self.mod_id].statics.remove(&name);
                    }
                }
            }
        }
        if let Some(restores) = self.local_submod_restores.pop() {
            for (name, prev) in restores.into_iter().rev() {
                match prev {
                    Some(mid) => {
                        self.sema.modules[self.mod_id].submodules.insert(name, mid);
                    }
                    None => {
                        self.sema.modules[self.mod_id].submodules.remove(&name);
                    }
                }
            }
        }
    }

    fn check_block(
        &mut self,
        block: &Block,
        expected: Option<TypeId>,
    ) -> Result<HirBlock, RustError> {
        self.push_scope();
        let res = self.check_block_inner(block, expected);
        self.pop_scope();
        res
    }

    fn check_block_inner(
        &mut self,
        block: &Block,
        expected: Option<TypeId>,
    ) -> Result<HirBlock, RustError> {
        // Pre-pass block-scoped items (in declaration-friendly order) so local `fn`,
        // `struct`, `enum`, `const`, `static`, `type`, `mod`, `use` are visible across
        // the entire block even when defined after their first use.
        let has_items = block
            .stmts
            .iter()
            .any(|s| matches!(s.kind, StmtKind::Item(_)));
        let block_wl_start = self.sema.mono_worklist.len();
        if has_items {
            self.prepass_local_items(block)?;
        }
        let mut stmts = Vec::with_capacity(block.stmts.len());
        let mut diverged = false;
        for (stmt_idx, st) in block.stmts.iter().enumerate() {
            match &st.kind {
                StmtKind::Let {
                    pat,
                    ty,
                    init,
                    else_blk,
                } => {
                    let cleaned_ty = ty.as_ref().map(|t| {
                        if super::type_expr_has_impl_trait(t) {
                            super::strip_impl_trait_to_infer(t)
                        } else {
                            t.clone()
                        }
                    });
                    let partial_ann = cleaned_ty.as_ref().filter(|t| type_expr_has_infer(t));
                    let mut ann_ty = match &cleaned_ty {
                        Some(t) if !type_expr_has_infer(t) => {
                            Some(self.sema.resolve_type(t, self.mod_id, self.self_ty)?)
                        }
                        _ => None,
                    };
                    let mut closure_sig_hint: Option<(Vec<TypeId>, Option<TypeId>)> = None;
                    let mut hint_ty: Option<TypeId> = None;
                    let mut iter_item_hint: Option<TypeId> = None;
                    if ann_ty.is_none() && init.is_none() {
                        let rem = &block.stmts[stmt_idx + 1..];
                        ann_ty = self
                            .infer_uninit_pat_ty(pat, rem, block.tail.as_deref(), expected)
                            .filter(|&t| {
                                !matches!(
                                    self.sema.types.get(t),
                                    TypeKind::Slice(_) | TypeKind::Str
                                )
                            });
                    } else if ann_ty.is_none()
                        && let PatKind::Ident {
                            name, subpat: None, ..
                        } = &pat.kind
                    {
                        let rem = &block.stmts[stmt_idx + 1..];
                        if let Some(ie) = init {
                            let closure_all_params_typed = match &ie.kind {
                                ExprKind::Closure { params, .. } => params.iter().all(|cp| {
                                    cp.ty.as_ref().is_some_and(|te| !type_expr_has_infer(te))
                                }),
                                _ => false,
                            };
                            let closure_body_needs_hint = match &ie.kind {
                                ExprKind::Closure { ret, body, .. } => {
                                    ret.as_ref().is_none_or(|r| type_expr_has_infer(r))
                                        && (expr_needs_inference_hint(body)
                                            || self.expr_has_unbound_generic_ret(body))
                                }
                                _ => true,
                            };
                            if (expr_is_closure_like(ie)
                                && (!closure_all_params_typed || closure_body_needs_hint))
                                || self.expr_has_unbound_generic_ret(ie)
                                || matches!(
                                    &ie.kind,
                                    ExprKind::Path { segs, ty_args, .. }
                                        if segs.len() >= 2 && ty_args.is_empty()
                                )
                            {
                                closure_sig_hint = self.infer_closure_sig_hint(
                                    name,
                                    rem,
                                    block.tail.as_deref(),
                                    expected,
                                );
                                if closure_sig_hint.is_none()
                                    && let Some(ht) = self.infer_local_hint(
                                        name,
                                        rem,
                                        block.tail.as_deref(),
                                        expected,
                                    )
                                    && let TypeKind::FnPtr(fp) = self.sema.types.get(ht).clone()
                                {
                                    closure_sig_hint = Some((fp.params, Some(fp.ret)));
                                }
                                if !closure_body_needs_hint && let Some((ps, _)) = closure_sig_hint
                                {
                                    closure_sig_hint = Some((ps, None));
                                }
                            }
                            if name == "__vec_val"
                                && block
                                    .tail
                                    .as_deref()
                                    .is_some_and(|t| is_var_path(t, "__vec_buf"))
                                && let Some(et) = expected.and_then(|t| self.sema.vec_elem_ty(t))
                            {
                                hint_ty = Some(et);
                            } else if expr_needs_inference_hint(ie)
                                || self.expr_has_unbound_generic_ret(ie)
                                || (!self.sema.subst_stack.is_empty()
                                    && matches!(
                                        &ie.kind,
                                        ExprKind::MethodCall { method, args, .. }
                                            if method == "clone" && args.is_empty()
                                    ))
                            {
                                let hint = self
                                    .infer_collection_ctor_hint(
                                        name,
                                        ie,
                                        rem,
                                        block.tail.as_deref(),
                                        expected,
                                        false,
                                    )
                                    .or_else(|| {
                                        let prev_tgid = self.hint_target_gid;
                                        let inner_ie = match &ie.kind {
                                            ExprKind::MethodCall {
                                                receiver, method, ..
                                            } if matches!(method.as_str(), "unwrap" | "expect") => {
                                                receiver.as_ref()
                                            }
                                            _ => ie,
                                        };
                                        self.hint_target_gid = match &inner_ie.kind {
                                            ExprKind::Call { callee, .. } => match &callee.kind {
                                                ExprKind::Path {
                                                    segs,
                                                    parent_ty_args,
                                                    ..
                                                } if segs.len() >= 2
                                                    && (parent_ty_args.is_empty()
                                                        || parent_ty_args.iter().any(|ga| {
                                                            matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t))
                                                        })) =>
                                                {
                                                    self.sema
                                                        .resolve_generic_type_path(
                                                            &segs[..segs.len() - 1],
                                                            self.mod_id,
                                                        )
                                                        .map(|g| self.unwrap_generic_type_alias(g))
                                                }
                                                _ => None,
                                            },
                                            _ => {
                                                fn find_range_name(e: &Expr) -> Option<&'static str> {
                                                    match &e.kind {
                                                        ExprKind::Range {
                                                            start,
                                                            end,
                                                            inclusive,
                                                        } => match (start.is_some(), end.is_some(), *inclusive) {
                                                            (true, true, true) => Some("RangeInclusive"),
                                                            (true, true, false) => Some("Range"),
                                                            (true, false, false) => Some("RangeFrom"),
                                                            (false, true, true) => Some("RangeToInclusive"),
                                                            (false, true, false) => Some("RangeTo"),
                                                            _ => None,
                                                        },
                                                        ExprKind::Block { block, .. } => {
                                                            block.tail.as_deref().and_then(find_range_name)
                                                        }
                                                        ExprKind::If {
                                                            then_blk,
                                                            else_expr,
                                                            ..
                                                        } => then_blk
                                                            .tail
                                                            .as_deref()
                                                            .and_then(find_range_name)
                                                            .or_else(|| {
                                                                else_expr
                                                                    .as_deref()
                                                                    .and_then(find_range_name)
                                                            }),
                                                        _ => None,
                                                    }
                                                }
                                                find_range_name(inner_ie)
                                                    .and_then(|rname| {
                                                        let cm = self.sema.core_mod_id?;
                                                        let &ops_mod = self.sema.modules[cm]
                                                            .submodules
                                                            .get("ops")?;
                                                        self.sema.modules[ops_mod]
                                                            .generic_types
                                                            .get(rname)
                                                            .copied()
                                                    })
                                                    .or_else(|| {
                                                        fn is_option_init(e: &Expr) -> bool {
                                                            match &e.kind {
                                                                ExprKind::Path {
                                                                    segs,
                                                                    parent_ty_args,
                                                                    ty_args,
                                                                } if parent_ty_args.is_empty()
                                                                    && ty_args.is_empty()
                                                                    && segs.last().map(String::as_str)
                                                                        == Some("None") =>
                                                                {
                                                                    true
                                                                }
                                                                ExprKind::Call { callee, args }
                                                                    if args.len() == 1
                                                                        && matches!(
                                                                            &callee.kind,
                                                                            ExprKind::Path {
                                                                                segs,
                                                                                parent_ty_args,
                                                                                ty_args,
                                                                            } if parent_ty_args
                                                                                .is_empty()
                                                                                && ty_args
                                                                                    .is_empty()
                                                                                && segs
                                                                                    .last()
                                                                                    .map(
                                                                                        String::as_str
                                                                                    )
                                                                                    == Some("Some")
                                                                        ) =>
                                                                {
                                                                    true
                                                                }
                                                                ExprKind::Block { block, .. } => {
                                                                    block
                                                                        .tail
                                                                        .as_deref()
                                                                        .is_some_and(is_option_init)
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
                                                                        .is_some_and(is_option_init)
                                                                        || else_expr
                                                                            .as_deref()
                                                                            .is_some_and(
                                                                                is_option_init,
                                                                            )
                                                                }
                                                                ExprKind::Match { arms, .. } => {
                                                                    arms.iter().any(|a| {
                                                                        is_option_init(&a.body)
                                                                    })
                                                                }
                                                                _ => false,
                                                            }
                                                        }
                                                        is_option_init(inner_ie)
                                                            .then(|| self.sema.core_option_gid())
                                                            .flatten()
                                                    })
                                            }
                                        };
                                        let h = self.infer_local_hint(
                                            name,
                                            rem,
                                            block.tail.as_deref(),
                                            expected,
                                        );
                                        self.hint_target_gid = prev_tgid;
                                        h
                                    })
                                    .or_else(|| {
                                        self.infer_unwrap_ret_hint(
                                            name,
                                            ie,
                                            rem,
                                            block.tail.as_deref(),
                                            expected,
                                        )
                                    })
                                    .or_else(|| {
                                        self.infer_iter_next_hint(
                                            name,
                                            ie,
                                            rem,
                                            block.tail.as_deref(),
                                        )
                                    })
                                    .or_else(|| {
                                        self.infer_collection_ctor_hint(
                                            name,
                                            ie,
                                            rem,
                                            block.tail.as_deref(),
                                            expected,
                                            true,
                                        )
                                    });
                                if is_untyped_int_expr(ie) {
                                    hint_ty = hint.filter(|&t| self.sema.types.is_int(t));
                                } else if is_untyped_float_expr(ie) {
                                    hint_ty = hint.filter(|&t| self.sema.types.is_float(t));
                                } else if let Some(ht) = hint
                                    && matches!(self.sema.types.get(ht), TypeKind::Slice(_))
                                    && let TypeKind::Slice(elem) = self.sema.types.get(ht).clone()
                                    && !self.sema.types.is_unsized(elem)
                                    && (matches!(
                                        &ie.kind,
                                        ExprKind::Block { block: vb, .. }
                                            if vb.tail.as_deref().is_some_and(|t| {
                                                is_var_path(t, "__v")
                                                    || is_var_path(t, "__vec_lit")
                                                    || is_var_path(t, "__vec_buf")
                                            })
                                    ) || matches!(
                                        &ie.kind,
                                        ExprKind::Call { callee, .. }
                                            if matches!(
                                                &callee.kind,
                                                ExprKind::Path { segs, parent_ty_args, ty_args }
                                                    if parent_ty_args.is_empty()
                                                        && ty_args.is_empty()
                                                        && segs.len() >= 2
                                                        && segs[segs.len() - 2] == "Vec"
                                                        && matches!(
                                                            segs.last().map(String::as_str),
                                                            Some("new" | "with_capacity")
                                                        )
                                            )
                                    ))
                                    && let Some(vgid) = self.sema.core_vec_gid()
                                    && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                                        vgid,
                                        vec![MonoArg::Type(elem)],
                                        ie.span,
                                    )
                                {
                                    hint_ty = Some(vty);
                                } else if let Some(ht) = hint
                                    && (!self.sema.types.is_unsized(ht)
                                        || (matches!(self.sema.types.get(ht), TypeKind::Slice(_))
                                            && matches!(
                                                ie.kind,
                                                ExprKind::Array(_) | ExprKind::ArrayRepeat { .. }
                                            )))
                                {
                                    let mut ref_muts = Vec::new();
                                    let mut cur = ie;
                                    while let ExprKind::Unary {
                                        op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                                        expr,
                                    } = &cur.kind
                                    {
                                        ref_muts.push(*op == UnaryOp::AddrOfMut);
                                        cur = expr;
                                    }
                                    if !ref_muts.is_empty() {
                                        let mut h_refs = 0usize;
                                        let mut h_cur = ht;
                                        while let TypeKind::Ref { inner, .. } =
                                            self.sema.types.get(h_cur).clone()
                                        {
                                            h_refs += 1;
                                            h_cur = inner;
                                        }
                                        if let TypeKind::Slice(elem) =
                                            self.sema.types.get(h_cur).clone()
                                            && let ExprKind::Array(es) = &cur.kind
                                        {
                                            let mut wrapped =
                                                self.sema.types.intern_array(elem, es.len() as u64);
                                            for &m in ref_muts.iter().rev() {
                                                wrapped = self.sema.types.intern_ref(m, wrapped);
                                            }
                                            hint_ty = Some(wrapped);
                                        } else {
                                            let mut wrapped = ht;
                                            for &m in ref_muts.iter().rev().skip(h_refs) {
                                                wrapped = self.sema.types.intern_ref(m, wrapped);
                                            }
                                            hint_ty = Some(wrapped);
                                        }
                                    } else if let ExprKind::Call { callee, args } = &ie.kind
                                        && args.is_empty()
                                        && let ExprKind::Path { segs, .. } = &callee.kind
                                        && matches!(
                                            segs.last().map(String::as_str),
                                            Some("null" | "null_mut")
                                        )
                                        && let TypeKind::Ref { inner, .. } =
                                            self.sema.types.get(ht).clone()
                                    {
                                        let is_mut =
                                            segs.last().map(String::as_str) == Some("null_mut");
                                        hint_ty = Some(self.sema.types.intern_ptr(is_mut, inner));
                                    } else if let ExprKind::Call { callee, args } = &ie.kind
                                        && args.len() == 1
                                        && let ExprKind::Path { segs, .. } = &callee.kind
                                        && segs.len() >= 2
                                        && segs[segs.len() - 2] == "ManuallyDrop"
                                        && segs.last().map(String::as_str) == Some("new")
                                    {
                                        if (expr_needs_inference_hint(&args[0])
                                            || self.quick_infer_expr_ty(&args[0]).is_none())
                                            && !self.sema.mono_type_origin.get(&ht).is_some_and(
                                                |(gid, _)| {
                                                    self.sema.generic_types[gid.0 as usize].name
                                                        == "ManuallyDrop"
                                                },
                                            )
                                            && let Some(md_gid) =
                                                self.sema.resolve_generic_type_path(
                                                    &[
                                                        String::new(),
                                                        String::from("core"),
                                                        String::from("mem"),
                                                        String::from("ManuallyDrop"),
                                                    ],
                                                    self.mod_id,
                                                )
                                            && let Ok(md_ty) =
                                                self.sema.instantiate_generic_type_mono(
                                                    md_gid,
                                                    vec![MonoArg::Type(ht)],
                                                    ie.span,
                                                )
                                        {
                                            hint_ty = Some(md_ty);
                                        } else if self.sema.mono_type_origin.get(&ht).is_some_and(
                                            |(gid, _)| {
                                                self.sema.generic_types[gid.0 as usize].name
                                                    == "ManuallyDrop"
                                            },
                                        ) {
                                            hint_ty = Some(ht);
                                        }
                                    } else {
                                        hint_ty = Some(ht);
                                    }
                                }
                                if hint_ty.is_none() {
                                    // Infer tuple-typed locals with untyped int fields from
                                    // `var.idx` usages (e.g. `let mut run = (NO_BLOCK, 0); run.1 > cap`,
                                    // `let len = match ... { ... => (Len::Char, 2) }; i += len.1`).
                                    let sample_tup: Option<&[Expr]> = match &ie.kind {
                                        ExprKind::Tuple(es) if !es.is_empty() => {
                                            Some(es.as_slice())
                                        }
                                        ExprKind::Match { arms, .. } => {
                                            arms.iter().find_map(|a| match &a.body.kind {
                                                ExprKind::Tuple(es) if !es.is_empty() => {
                                                    Some(es.as_slice())
                                                }
                                                _ => None,
                                            })
                                        }
                                        _ => None,
                                    };
                                    if let Some(es) = sample_tup
                                        && es.iter().any(is_untyped_int_expr)
                                    {
                                        let mut tys = Vec::with_capacity(es.len());
                                        let mut any_inferred = false;
                                        let mut all_ok = true;
                                        for (j, e) in es.iter().enumerate() {
                                            if is_untyped_int_expr(e) {
                                                if let Some(ft) = self
                                                    .scan_stmts_for_tuple_field_hint(
                                                        name,
                                                        j as u32,
                                                        rem,
                                                        block.tail.as_deref(),
                                                    )
                                                    .filter(|&t| self.sema.types.is_int(t))
                                                {
                                                    tys.push(ft);
                                                    any_inferred = true;
                                                } else {
                                                    tys.push(TY_I32);
                                                }
                                            } else if let Some(et) = self.quick_infer_expr_ty(e) {
                                                tys.push(et);
                                            } else {
                                                all_ok = false;
                                                break;
                                            }
                                        }
                                        if all_ok && any_inferred {
                                            hint_ty = Some(self.sema.types.intern_tuple(tys));
                                        }
                                    }
                                }
                                if hint_ty.is_none() {
                                    iter_item_hint = self.infer_iter_item_hint_from_uses(
                                        name,
                                        rem,
                                        block.tail.as_deref(),
                                    );
                                }
                            }
                        }
                    } else if ann_ty.is_none()
                        && let PatKind::Tuple { elems, .. } = &pat.kind
                        && let Some(ie) = init
                    {
                        let rem = &block.stmts[stmt_idx + 1..];
                        if elems.len() == 2
                            && let PatKind::Ident {
                                name: tx_name,
                                subpat: None,
                                ..
                            } = &elems[0].kind
                        {
                            hint_ty = self.infer_channel_ctor_hint(
                                tx_name,
                                ie,
                                rem,
                                block.tail.as_deref(),
                            );
                        }
                        let tuple_exprs = match &ie.kind {
                            ExprKind::Tuple(es) if es.len() == elems.len() => Some(es.as_slice()),
                            _ => None,
                        };
                        if hint_ty.is_none()
                            && !elems.is_empty()
                            && (tuple_exprs.is_some()
                                || expr_needs_inference_hint(ie)
                                || self.expr_has_unbound_generic_ret(ie))
                        {
                            let mut inferred_elems: Vec<Option<TypeId>> =
                                Vec::with_capacity(elems.len());
                            // Compute initializers' types BEFORE pushing sibling pattern
                            // bindings into `hint_env`, so `let (Some(a), Some(v)) = (a, v)`
                            // does not shadow outer `a`/`v` when inferring `&es[i]`.
                            let from_inits: Vec<Option<TypeId>> = if let Some(es) = tuple_exprs {
                                es.iter().map(|e| self.quick_infer_expr_ty(e)).collect()
                            } else {
                                vec![None; elems.len()]
                            };
                            let sib_mark = self.hint_env.len();
                            if let Some(es) = tuple_exprs {
                                for ((subp, e), &et_opt) in
                                    elems.iter().zip(es.iter()).zip(from_inits.iter())
                                {
                                    if !expr_needs_inference_hint(e)
                                        && let Some(et) = et_opt
                                    {
                                        self.push_pat_hint_bindings(subp, et, "");
                                    }
                                }
                            }
                            for (i, subp) in elems.iter().enumerate() {
                                let from_use = if let PatKind::Ident {
                                    name, subpat: None, ..
                                } = &subp.kind
                                {
                                    tuple_exprs
                                        .and_then(|es| {
                                            self.infer_collection_ctor_hint(
                                                name,
                                                &es[i],
                                                rem,
                                                block.tail.as_deref(),
                                                expected,
                                                false,
                                            )
                                        })
                                        .or_else(|| {
                                            self.infer_local_hint(
                                                name,
                                                rem,
                                                block.tail.as_deref(),
                                                expected,
                                            )
                                        })
                                        .or_else(|| {
                                            tuple_exprs.and_then(|es| {
                                                self.infer_collection_ctor_hint(
                                                    name,
                                                    &es[i],
                                                    rem,
                                                    block.tail.as_deref(),
                                                    expected,
                                                    true,
                                                )
                                            })
                                        })
                                } else {
                                    None
                                };
                                let from_init = from_inits[i];
                                let chosen = if let Some(es) = tuple_exprs {
                                    if is_untyped_int_expr(&es[i]) {
                                        from_use.filter(|&t| self.sema.types.is_int(t))
                                    } else if is_untyped_float_expr(&es[i]) {
                                        from_use.filter(|&t| self.sema.types.is_float(t))
                                    } else if let Some(ut) = from_use
                                        && let TypeKind::Slice(elem) =
                                            self.sema.types.get(ut).clone()
                                    {
                                        match &es[i].kind {
                                            ExprKind::Array(arr) => Some(
                                                self.sema
                                                    .types
                                                    .intern_array(elem, arr.len() as u64),
                                            ),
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
                                                .map(|n| {
                                                    self.sema.types.intern_array(elem, n as u64)
                                                }),
                                            _ => from_init.or(from_use),
                                        }
                                    } else {
                                        from_init.or(from_use)
                                    }
                                } else {
                                    from_use
                                };
                                inferred_elems
                                    .push(chosen.filter(|&t| !self.sema.types.is_unsized(t)));
                            }
                            self.hint_env.truncate(sib_mark);
                            if let ExprKind::Match { scrutinee, arms } = &ie.kind
                                && inferred_elems.iter().any(Option::is_some)
                            {
                                fn collect_match_tuples<'b>(
                                    e: &'b Expr,
                                    out: &mut Vec<(Option<&'b Block>, &'b [Expr])>,
                                    depth: usize,
                                ) {
                                    if depth >= 6 {
                                        return;
                                    }
                                    match &e.kind {
                                        ExprKind::Tuple(es) => out.push((None, es.as_slice())),
                                        ExprKind::Block { block, .. } => {
                                            if let Some(t) = block.tail.as_deref() {
                                                if let ExprKind::Tuple(es) = &t.kind {
                                                    out.push((Some(block), es.as_slice()));
                                                } else {
                                                    collect_match_tuples(t, out, depth + 1);
                                                }
                                            }
                                        }
                                        ExprKind::Match { .. } => {}
                                        ExprKind::If {
                                            then_blk,
                                            else_expr,
                                            ..
                                        } => {
                                            if let Some(t) = then_blk.tail.as_deref() {
                                                if let ExprKind::Tuple(es) = &t.kind {
                                                    out.push((Some(then_blk), es.as_slice()));
                                                } else {
                                                    collect_match_tuples(t, out, depth + 1);
                                                }
                                            }
                                            if let Some(ee) = else_expr {
                                                collect_match_tuples(ee, out, depth + 1);
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                                let scrut_ty = self.quick_infer_expr_ty(scrutinee);
                                let mut filled = inferred_elems.clone();
                                let mut slot_ok: Vec<Option<TypeId>> = vec![None; filled.len()];
                                let mut slot_err: Vec<Option<TypeId>> = vec![None; filled.len()];
                                let mut slot_some: Vec<Option<TypeId>> = vec![None; filled.len()];
                                for arm in arms {
                                    let mut tups = Vec::new();
                                    collect_match_tuples(&arm.body, &mut tups, 0);
                                    if tups.is_empty() {
                                        continue;
                                    }
                                    let mark = self.hint_env.len();
                                    if let Some(sty) = scrut_ty {
                                        self.push_pat_hint_bindings(&arm.pat, sty, "");
                                    }
                                    for (blk_opt, es) in tups {
                                        if es.len() != filled.len() {
                                            continue;
                                        }
                                        let bmark = self.hint_env.len();
                                        if let Some(blk) = blk_opt {
                                            for st in &blk.stmts {
                                                if let StmtKind::Let { pat, ty, init, .. } =
                                                    &st.kind
                                                {
                                                    let bt = ty
                                                        .as_ref()
                                                        .filter(|te| !type_expr_has_infer(te))
                                                        .and_then(|te| {
                                                            self.sema
                                                                .resolve_type(
                                                                    te,
                                                                    self.mod_id,
                                                                    self.self_ty,
                                                                )
                                                                .ok()
                                                        })
                                                        .or_else(|| {
                                                            init.as_ref().and_then(|ie| {
                                                                self.quick_infer_expr_ty(ie)
                                                            })
                                                        });
                                                    if let Some(bt) = bt {
                                                        self.push_pat_hint_bindings(pat, bt, "");
                                                    }
                                                }
                                            }
                                        }
                                        for (j, ej) in es.iter().enumerate() {
                                            if !is_untyped_int_expr(ej)
                                                && !is_untyped_float_expr(ej)
                                                && !expr_needs_inference_hint(ej)
                                                && let Some(et) = self.quick_infer_expr_ty(ej)
                                                && !self.sema.types.is_unsized(et)
                                            {
                                                filled[j] = Some(et);
                                            } else if let ExprKind::Call { callee, args } = &ej.kind
                                                && args.len() == 1
                                                && let ExprKind::Path {
                                                    segs,
                                                    parent_ty_args,
                                                    ty_args,
                                                } = &callee.kind
                                                && parent_ty_args.is_empty()
                                                && ty_args.is_empty()
                                                && let Some(it) = self.quick_infer_expr_ty(&args[0])
                                                && !self.sema.types.is_unsized(it)
                                            {
                                                match segs.last().map(String::as_str) {
                                                    Some("Ok") if slot_ok[j].is_none() => {
                                                        slot_ok[j] = Some(it);
                                                    }
                                                    Some("Err") if slot_err[j].is_none() => {
                                                        slot_err[j] = Some(it);
                                                    }
                                                    Some("Some") if slot_some[j].is_none() => {
                                                        slot_some[j] = Some(it);
                                                    }
                                                    _ => {}
                                                }
                                            }
                                        }
                                        self.hint_env.truncate(bmark);
                                    }
                                    self.hint_env.truncate(mark);
                                }
                                for j in 0..filled.len() {
                                    if let (Some(ot), Some(et)) = (slot_ok[j], slot_err[j])
                                        && let Some(rgid) = self.sema.core_result_gid()
                                        && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                            rgid,
                                            vec![MonoArg::Type(ot), MonoArg::Type(et)],
                                            ie.span,
                                        )
                                    {
                                        filled[j] = Some(rt);
                                    } else if let Some(st) = slot_some[j]
                                        && let Some(ogid) = self.sema.core_option_gid()
                                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                            ogid,
                                            vec![MonoArg::Type(st)],
                                            ie.span,
                                        )
                                    {
                                        filled[j] = Some(ot);
                                    }
                                }
                                if filled.iter().all(Option::is_some) {
                                    let concrete: Vec<TypeId> =
                                        filled.into_iter().flatten().collect();
                                    hint_ty = Some(self.sema.types.intern_tuple(concrete));
                                }
                            } else if let ExprKind::If {
                                then_blk,
                                else_expr: Some(ee),
                                ..
                            }
                            | ExprKind::IfLet {
                                then_blk,
                                else_expr: Some(ee),
                                ..
                            } = &ie.kind
                                && inferred_elems.iter().any(Option::is_some)
                                && let Some(if_ty) = self.infer_if_branches_expected_with_seed(
                                    then_blk,
                                    ee,
                                    &inferred_elems,
                                    ie.span,
                                )
                            {
                                hint_ty = Some(if_ty);
                            } else if inferred_elems.iter().all(Option::is_some) {
                                let concrete: Vec<TypeId> =
                                    inferred_elems.into_iter().flatten().collect();
                                hint_ty = Some(self.sema.types.intern_tuple(concrete));
                            } else if elems.len() == 2
                                && matches!(
                                    &ie.kind,
                                    ExprKind::MethodCall { method, ty_args, .. }
                                        if method == "partition" && ty_args.is_empty()
                                )
                                && let Some(b_ty) = inferred_elems[0].or(inferred_elems[1])
                            {
                                hint_ty = Some(self.sema.types.intern_tuple(vec![b_ty, b_ty]));
                            } else if let Some(es) = tuple_exprs
                                && inferred_elems.iter().any(Option::is_some)
                            {
                                let mut checked_es = Vec::with_capacity(es.len());
                                let mut tys = Vec::with_capacity(es.len());
                                let mut ok = true;
                                for (e, eh) in es.iter().zip(inferred_elems.iter()) {
                                    if let Ok(he) = self.check_expr(e, *eh) {
                                        tys.push(he.ty);
                                        checked_es.push(he);
                                    } else {
                                        ok = false;
                                        break;
                                    }
                                }
                                if ok {
                                    let _ = checked_es;
                                    hint_ty = Some(self.sema.types.intern_tuple(tys));
                                }
                            }
                        }
                    } else if ann_ty.is_none()
                        && let PatKind::Slice {
                            prefix,
                            rest: None,
                            suffix,
                        } = &pat.kind
                        && let Some(ie) = init
                        && self.expr_has_unbound_generic_ret(ie)
                    {
                        let n = (prefix.len() + suffix.len()) as u64;
                        let rem = &block.stmts[stmt_idx + 1..];
                        let elem_ty = prefix
                            .iter()
                            .chain(suffix.iter())
                            .find_map(|p| {
                                if let PatKind::Ident {
                                    name, subpat: None, ..
                                } = &p.kind
                                {
                                    self.infer_local_hint(name, rem, block.tail.as_deref(), None)
                                        .filter(|&t| !self.sema.types.is_unsized(t))
                                } else {
                                    None
                                }
                            })
                            .or_else(|| {
                                // Unwrap `foo(args).ok_or(...)?` -> `Option<[T; N]>` -> `T`.
                                let mut cur = ie;
                                loop {
                                    match &cur.kind {
                                        ExprKind::Try(inner) => cur = inner,
                                        ExprKind::MethodCall {
                                            receiver, method, ..
                                        } if matches!(
                                            method.as_str(),
                                            "ok_or" | "ok_or_else" | "unwrap" | "expect"
                                        ) =>
                                        {
                                            cur = receiver
                                        }
                                        _ => break,
                                    }
                                }
                                if let ExprKind::Call { callee, .. } = &cur.kind
                                    && let ExprKind::Path { segs, .. } = &callee.kind
                                    && let Some(gfid) =
                                        self.sema.resolve_generic_fn_path(segs, self.mod_id)
                                {
                                    let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                                    if let Some(ret_te) = &tpl.decl.ret {
                                        let arr_te = match &ret_te.kind {
                                            TypeExprKind::Array(elem, _) => Some(elem.as_ref()),
                                            TypeExprKind::Path { args, .. } => {
                                                args.first().and_then(|ga| match ga {
                                                    GenericArg::Type(TypeExpr {
                                                        kind: TypeExprKind::Array(elem, _),
                                                        ..
                                                    }) => Some(elem.as_ref()),
                                                    _ => None,
                                                })
                                            }
                                            _ => None,
                                        };
                                        if let Some(ete) = arr_te {
                                            return self
                                                .sema
                                                .resolve_type(ete, tpl.mod_id, None)
                                                .ok();
                                        }
                                    }
                                }
                                None
                            });
                        if let Some(et) = elem_ty {
                            hint_ty = Some(self.sema.types.intern_array(et, n));
                        }
                    }
                    let prev_csig = self.expected_closure_sig.clone();
                    self.expected_closure_sig = closure_sig_hint;
                    let mut set_prov_try = false;
                    let prev_prov_try = self.provisional_try_ret;
                    if ann_ty.is_none()
                        && hint_ty.is_none()
                        && self.provisional_try_ret.is_none()
                        && let PatKind::Ident {
                            name, subpat: None, ..
                        } = &pat.kind
                        && matches!(
                            self.sema.types.get(self.ret_ty),
                            TypeKind::Enum(et)
                                if et.variants.iter().any(|v| v.name == "Err" && v.fields.len() == 1)
                        )
                    {
                        let rem = &block.stmts[stmt_idx + 1..];
                        let has_direct_try = rem.iter().any(|rs| {
                            matches!(
                                &rs.kind,
                                StmtKind::Expr {
                                    expr: Expr {
                                        kind: ExprKind::Try(inner),
                                        ..
                                    },
                                    ..
                                } if is_var_path(inner, name)
                            ) || matches!(
                                &rs.kind,
                                StmtKind::Let {
                                    init: Some(Expr {
                                        kind: ExprKind::Try(inner),
                                        ..
                                    }),
                                    ..
                                } if is_var_path(inner, name)
                            )
                        }) || block.tail.as_deref().is_some_and(
                            |t| matches!(&t.kind, ExprKind::Try(inner) if is_var_path(inner, name)),
                        );
                        if has_direct_try {
                            self.provisional_try_ret = Some(self.ret_ty);
                            set_prov_try = true;
                        }
                    }
                    let hir_init = match init {
                        Some(ie) => {
                            let check_res = (|| -> Result<HirExpr, RustError> {
                                if let Some(pt) = partial_ann {
                                    let seed = self
                                        .partial_type_seed_hint(pt, hint_ty)
                                        .or_else(|| self.infer_partial_collection_block_hint(pt, ie))
                                        .or_else(|| {
                                            // Seed partial tuple annotations like `(_, _, &dyn Fn(...))`
                                            // or `(fn(...) -> T, _)` on `match` / `if` expressions by
                                            // resolving concrete tuple slots and filling `_` slots from arms.
                                            let TypeExprKind::Tuple(pts) = &pt.kind else {
                                                return None;
                                            };
                                            let slice_ref_partial = |t: &TypeExpr| -> Option<bool> {
                                                if let TypeExprKind::Ref { mutable, inner } = &t.kind
                                                    && let TypeExprKind::Slice(elem) = &inner.kind
                                                    && type_expr_has_infer(elem)
                                                {
                                                    Some(*mutable)
                                                } else {
                                                    None
                                                }
                                            };
                                            let mut slots: Vec<Option<TypeId>> = pts
                                                .iter()
                                                .map(|t| {
                                                    (!type_expr_has_infer(t))
                                                        .then(|| {
                                                            self.sema
                                                                .resolve_type(
                                                                    t,
                                                                    self.mod_id,
                                                                    self.self_ty,
                                                                )
                                                                .ok()
                                                        })
                                                        .flatten()
                                                })
                                                .collect();
                                            if !slots.iter().any(Option::is_some)
                                                && !pts.iter().any(|t| slice_ref_partial(t).is_some())
                                            {
                                                return None;
                                            }
                                            let fill_slot = |this: &mut Self,
                                                             pt_slot: &TypeExpr,
                                                             ej: &Expr|
                                             -> Option<TypeId> {
                                                if let Some(rmut) = slice_ref_partial(pt_slot) {
                                                    let is_empty_arr = match &ej.kind {
                                                        ExprKind::Unary {
                                                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                                            expr,
                                                        } => matches!(
                                                            &expr.kind,
                                                            ExprKind::Array(es) if es.is_empty()
                                                        ),
                                                        ExprKind::Array(es) => es.is_empty(),
                                                        _ => false,
                                                    };
                                                    if is_empty_arr {
                                                        return None;
                                                    }
                                                    let et = this.quick_infer_expr_ty(ej)?;
                                                    let inner =
                                                        this.sema.types.deref_inner(et).unwrap_or(et);
                                                    let elem = this.sema.vec_elem_ty(inner).or_else(
                                                        || match this.sema.types.get(inner) {
                                                            TypeKind::Slice(e) => Some(*e),
                                                            TypeKind::Array { elem: e, len }
                                                                if *len > 0 =>
                                                            {
                                                                Some(*e)
                                                            }
                                                            _ => None,
                                                        },
                                                    )?;
                                                    let sl = this.sema.types.intern_slice(elem);
                                                    return Some(
                                                        this.sema.types.intern_ref(rmut, sl),
                                                    );
                                                }
                                                this.quick_infer_expr_ty(ej)
                                            };
                                            match &ie.kind {
                                                ExprKind::Match { scrutinee, arms } => {
                                                    let sty = self.quick_infer_expr_ty(scrutinee);
                                                    for arm in arms {
                                                        let body_e = match &arm.body.kind {
                                                            ExprKind::Block { block, .. } => {
                                                                match block.tail.as_deref() {
                                                                    Some(t) => t,
                                                                    None => continue,
                                                                }
                                                            }
                                                            _ => &arm.body,
                                                        };
                                                        let ExprKind::Tuple(es) = &body_e.kind
                                                        else {
                                                            continue;
                                                        };
                                                        if es.len() != slots.len() {
                                                            continue;
                                                        }
                                                        let mark = self.hint_env.len();
                                                        if let Some(st) = sty {
                                                            self.push_pat_hint_bindings(
                                                                &arm.pat, st, "",
                                                            );
                                                        }
                                                        for (j, ej) in es.iter().enumerate() {
                                                            if slots[j].is_none()
                                                                && let Some(et) =
                                                                    fill_slot(self, &pts[j], ej)
                                                            {
                                                                slots[j] = Some(et);
                                                            }
                                                        }
                                                        self.hint_env.truncate(mark);
                                                        if slots.iter().all(Option::is_some) {
                                                            break;
                                                        }
                                                    }
                                                }
                                                ExprKind::If {
                                                    then_blk,
                                                    else_expr,
                                                    ..
                                                } => {
                                                    let branches = [
                                                        then_blk.tail.as_deref(),
                                                        else_expr.as_deref(),
                                                    ];
                                                    for br in branches.into_iter().flatten() {
                                                        let body_e = match &br.kind {
                                                            ExprKind::Block { block, .. } => {
                                                                match block.tail.as_deref() {
                                                                    Some(t) => t,
                                                                    None => continue,
                                                                }
                                                            }
                                                            _ => br,
                                                        };
                                                        if let ExprKind::Tuple(es) = &body_e.kind
                                                            && es.len() == slots.len()
                                                        {
                                                            for (j, ej) in es.iter().enumerate() {
                                                                if slots[j].is_none()
                                                                    && let Some(et) =
                                                                        fill_slot(self, &pts[j], ej)
                                                                {
                                                                    slots[j] = Some(et);
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                                ExprKind::IfLet {
                                                    pat: ilpat,
                                                    scrutinee,
                                                    then_blk,
                                                    else_expr,
                                                } => {
                                                    let sty = self.quick_infer_expr_ty(scrutinee);
                                                    let mark = self.hint_env.len();
                                                    if let Some(st) = sty {
                                                        self.push_pat_hint_bindings(ilpat, st, "");
                                                    }
                                                    if let Some(te) = then_blk.tail.as_deref()
                                                        && let ExprKind::Tuple(es) = &te.kind
                                                        && es.len() == slots.len()
                                                    {
                                                        for (j, ej) in es.iter().enumerate() {
                                                            if slots[j].is_none()
                                                                && let Some(et) =
                                                                    fill_slot(self, &pts[j], ej)
                                                            {
                                                                slots[j] = Some(et);
                                                            }
                                                        }
                                                    }
                                                    self.hint_env.truncate(mark);
                                                    if let Some(ee) = else_expr.as_deref() {
                                                        let body_e = match &ee.kind {
                                                            ExprKind::Block { block, .. } => {
                                                                block.tail.as_deref()
                                                            }
                                                            _ => Some(ee),
                                                        };
                                                        if let Some(Expr {
                                                            kind: ExprKind::Tuple(es),
                                                            ..
                                                        }) = body_e
                                                            && es.len() == slots.len()
                                                        {
                                                            for (j, ej) in es.iter().enumerate() {
                                                                if slots[j].is_none()
                                                                    && let Some(et) =
                                                                        fill_slot(self, &pts[j], ej)
                                                                {
                                                                    slots[j] = Some(et);
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                                _ => {}
                                            }
                                            if slots.iter().all(Option::is_some) {
                                                Some(self.sema.types.intern_tuple(
                                                    slots.into_iter().flatten().collect(),
                                                ))
                                            } else {
                                                None
                                            }
                                        });
                                    let (peeled_ref, pt_eff, ie_eff) = match (&pt.kind, &ie.kind) {
                                        (
                                            TypeExprKind::Ref {
                                                mutable: pm,
                                                inner: pi,
                                            },
                                            ExprKind::Unary {
                                                op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                                                expr: ei,
                                            },
                                        ) => (Some((*pm, *op)), pi.as_ref(), ei.as_ref()),
                                        _ => (None, pt, ie),
                                    };
                                    let seed_eff = if peeled_ref.is_some() {
                                        seed.and_then(|t| self.sema.types.deref_inner(t))
                                    } else {
                                        seed
                                    };
                                    let e = if let ExprKind::MethodCall {
                                        receiver,
                                        method,
                                        ty_args,
                                        args,
                                    } = &ie_eff.kind
                                        && method == "try_into"
                                        && ty_args.is_empty()
                                        && args.is_empty()
                                        && let TypeExprKind::Path {
                                            segs: pt_segs,
                                            args: pt_args,
                                        } = &pt_eff.kind
                                        && pt_segs.last().map(String::as_str) == Some("Result")
                                        && pt_args.len() == 2
                                        && let GenericArg::Type(ok_te) = &pt_args[0]
                                        && !type_expr_has_infer(ok_te)
                                        && let Ok(ok_ty) =
                                            self.sema.resolve_type(ok_te, self.mod_id, self.self_ty)
                                        && let Some(res_gid) = self.sema.core_result_gid()
                                        && let Ok(res_hint) =
                                            self.sema.instantiate_generic_type_mono(
                                                res_gid,
                                                vec![MonoArg::Type(ok_ty), MonoArg::Type(TY_UNIT)],
                                                ie_eff.span,
                                            ) {
                                        self.check_method_call(
                                            receiver,
                                            method,
                                            ty_args,
                                            args,
                                            Some(res_hint),
                                            ie_eff.span,
                                        )?
                                    } else if let ExprKind::MethodCall {
                                        receiver,
                                        method,
                                        ty_args,
                                        args,
                                    } = &ie_eff.kind
                                        && method == "collect"
                                        && ty_args.is_empty()
                                        && args.is_empty()
                                    {
                                        let hrecv = if let ExprKind::MethodCall {
                                            receiver: map_recv,
                                            method: map_m,
                                            ty_args: map_ty_args,
                                            args: map_args,
                                        } = &receiver.kind
                                            && map_m == "map"
                                            && map_ty_args.is_empty()
                                            && map_args.len() == 1
                                            && matches!(map_args[0].kind, ExprKind::Closure { .. })
                                        {
                                            let map_recv_hint = self
                                                .infer_partial_collect_empty_array_hint(
                                                    pt_eff,
                                                    map_recv,
                                                    &map_args[0],
                                                );
                                            let h_inner =
                                                self.check_expr(map_recv, map_recv_hint)?;
                                            let inner_item = self
                                                .sema
                                                .core_trait_id("iter", "Iterator")
                                                .and_then(|tid| {
                                                    self.sema.resolve_assoc_type(
                                                        h_inner.ty,
                                                        Some(tid),
                                                        "Item",
                                                    )
                                                });
                                            let prev_cs = self.expected_closure_sig.clone();
                                            if let Some(ii) = inner_item
                                                && let Some(ret_h) = self
                                                    .infer_partial_collect_map_ret_hint(
                                                        pt_eff,
                                                        ii,
                                                        &map_args[0],
                                                    )
                                            {
                                                self.expected_closure_sig =
                                                    Some((vec![ii], Some(ret_h)));
                                            }
                                            let mapped = self.check_method_call_on_hir(
                                                h_inner,
                                                map_recv.span,
                                                map_m,
                                                map_ty_args,
                                                map_args,
                                                None,
                                                receiver.span,
                                                0,
                                            );
                                            self.expected_closure_sig = prev_cs;
                                            mapped?
                                        } else {
                                            self.check_expr(receiver, None)?
                                        };
                                        let synthetic_targs =
                                            vec![GenericArg::Type(pt_eff.clone())];
                                        let col = self.check_method_call_on_hir(
                                            hrecv,
                                            receiver.span,
                                            method,
                                            &synthetic_targs,
                                            args,
                                            seed_eff,
                                            ie_eff.span,
                                            0,
                                        )?;
                                        if let Some((pm, op)) = peeled_ref {
                                            let rty = self.sema.types.intern_ref(pm, col.ty);
                                            HirExpr {
                                                kind: HirExprKind::Unary {
                                                    op,
                                                    expr: Box::new(col),
                                                },
                                                ty: rty,
                                                span: ie.span,
                                            }
                                        } else {
                                            col
                                        }
                                    } else if let ExprKind::MethodCall {
                                        receiver,
                                        method,
                                        ty_args,
                                        args,
                                    } = &ie_eff.kind
                                        && method == "into"
                                        && ty_args.is_empty()
                                        && args.is_empty()
                                    {
                                        let hrecv = self.check_expr(receiver, None)?;
                                        let into_exp = seed_eff.or_else(|| {
                                            self.infer_partial_into_target_ty(pt_eff, hrecv.ty)
                                        });
                                        let converted = self.check_method_call_on_hir(
                                            hrecv,
                                            receiver.span,
                                            method,
                                            ty_args,
                                            args,
                                            into_exp,
                                            ie_eff.span,
                                            0,
                                        )?;
                                        if let Some((pm, op)) = peeled_ref {
                                            let rty = self.sema.types.intern_ref(pm, converted.ty);
                                            HirExpr {
                                                kind: HirExprKind::Unary {
                                                    op,
                                                    expr: Box::new(converted),
                                                },
                                                ty: rty,
                                                span: ie.span,
                                            }
                                        } else {
                                            converted
                                        }
                                    } else if let ExprKind::MethodCall {
                                        receiver,
                                        method,
                                        ty_args,
                                        args,
                                    } = &ie_eff.kind
                                        && matches!(method.as_str(), "partition" | "unzip")
                                        && ty_args.is_empty()
                                        && let TypeExprKind::Tuple(pts) = &pt_eff.kind
                                        && pts.len() == 2
                                    {
                                        let hrecv = self.check_expr(receiver, None)?;
                                        let item_ty = self
                                            .sema
                                            .core_trait_id("iter", "Iterator")
                                            .and_then(|tid| {
                                                self.sema.resolve_assoc_type(
                                                    hrecv.ty,
                                                    Some(tid),
                                                    "Item",
                                                )
                                            });
                                        let resolve_part_container =
                                            |this: &mut Self, te: &TypeExpr, elem: TypeId| -> Option<TypeId> {
                                                if !type_expr_has_infer(te) {
                                                    return this
                                                        .sema
                                                        .resolve_type(te, this.mod_id, this.self_ty)
                                                        .ok();
                                                }
                                                let TypeExprKind::Path { segs, args: pargs } = &te.kind else {
                                                    return None;
                                                };
                                                if pargs.len() == 1
                                                    && matches!(
                                                        pargs[0],
                                                        GenericArg::Type(TypeExpr {
                                                            kind: TypeExprKind::Infer,
                                                            ..
                                                        })
                                                    )
                                                    && let Some(gid) = this
                                                        .sema
                                                        .resolve_generic_type_path(segs, this.mod_id)
                                                {
                                                    this.sema
                                                        .instantiate_generic_type_mono(
                                                            gid,
                                                            vec![MonoArg::Type(elem)],
                                                            ie_eff.span,
                                                        )
                                                        .ok()
                                                } else {
                                                    None
                                                }
                                            };
                                        let part_exp = if method == "partition"
                                            && let Some(it) = item_ty
                                            && let Some(c0) =
                                                resolve_part_container(self, &pts[0], it)
                                        {
                                            Some(self.sema.types.intern_tuple(vec![c0, c0]))
                                        } else if method == "unzip"
                                            && let Some(it) = item_ty
                                            && let TypeKind::Tuple(tt) =
                                                self.sema.types.get(it).clone()
                                            && tt.elems.len() == 2
                                            && let Some(c0) =
                                                resolve_part_container(self, &pts[0], tt.elems[0])
                                            && let Some(c1) =
                                                resolve_part_container(self, &pts[1], tt.elems[1])
                                        {
                                            Some(self.sema.types.intern_tuple(vec![c0, c1]))
                                        } else {
                                            seed_eff
                                        };
                                        self.check_method_call_on_hir(
                                            hrecv,
                                            receiver.span,
                                            method,
                                            ty_args,
                                            args,
                                            part_exp,
                                            ie_eff.span,
                                            0,
                                        )?
                                    } else if seed.is_none()
                                        && let Some(ih) = iter_item_hint
                                    {
                                        self.check_iter_expr_with_item_hint(ie, ih)?
                                    } else {
                                        let prev_ep = self.expected_partial_ty.take();
                                        if seed.is_none() {
                                            self.expected_partial_ty =
                                                Some((self.mod_id, pt.clone(), None));
                                        }
                                        let r = self.check_expr(ie, seed);
                                        self.expected_partial_ty = prev_ep;
                                        r?
                                    };
                                    let resolved = self.resolve_partial_type_expr(pt, e.ty)?;
                                    ann_ty = Some(resolved);
                                    self.coerce_expr(e, resolved)
                                } else {
                                    let e = if ann_ty.is_none()
                                        && hint_ty.is_none()
                                        && let Some(ih) = iter_item_hint
                                    {
                                        self.check_iter_expr_with_item_hint(ie, ih)?
                                    } else {
                                        self.check_expr(ie, ann_ty.or(hint_ty))?
                                    };
                                    if let Some(at) = ann_ty {
                                        self.coerce_expr(e, at)
                                    } else {
                                        Ok(e)
                                    }
                                }
                            })();
                            self.expected_closure_sig = prev_csig;
                            if set_prov_try {
                                self.provisional_try_ret = prev_prov_try;
                            }
                            let checked = check_res?;
                            let checked = if ann_ty.is_none() {
                                self.maybe_deref_slice_scrutinee(ie, checked)
                            } else {
                                checked
                            };
                            Some(checked)
                        }
                        None => {
                            self.expected_closure_sig = prev_csig;
                            if set_prov_try {
                                self.provisional_try_ret = prev_prov_try;
                            }
                            None
                        }
                    };
                    let bind_ty = ann_ty
                        .or_else(|| hir_init.as_ref().map(|e| e.ty))
                        .ok_or_else(|| {
                            RustError::new(
                                Phase::Sema,
                                st.span,
                                "cannot infer type for uninitialized `let` binding",
                            )
                        })?;

                    if let Some(eb) = else_blk {
                        let init_expr = hir_init.ok_or_else(|| {
                            RustError::new(
                                Phase::Sema,
                                st.span,
                                "`let ... else` requires initializer",
                            )
                        })?;
                        // In `let <pat> = <init> else { <eb> };`, `<eb>` runs only when
                        // `<pat>` does NOT match, so `<pat>` bindings must not be in scope
                        // while checking `<eb>`.
                        let hir_else = self.check_block(eb, Some(TY_NEVER))?;
                        let hpat = self.check_pat(pat, bind_ty)?;
                        let mexpr = HirExpr {
                            kind: HirExprKind::Match {
                                scrutinee: Box::new(init_expr),
                                arms: vec![
                                    HirMatchArm {
                                        pat: hpat,
                                        guard: None,
                                        body: HirExpr {
                                            kind: HirExprKind::Unit,
                                            ty: TY_UNIT,
                                            span: st.span,
                                        },
                                        span: st.span,
                                    },
                                    HirMatchArm {
                                        pat: HirPat {
                                            kind: HirPatKind::Wildcard,
                                            ty: bind_ty,
                                            span: eb.span,
                                        },
                                        guard: None,
                                        body: HirExpr {
                                            kind: HirExprKind::Block {
                                                label_id: None,
                                                block: hir_else,
                                            },
                                            ty: TY_NEVER,
                                            span: eb.span,
                                        },
                                        span: eb.span,
                                    },
                                ],
                            },
                            ty: TY_UNIT,
                            span: st.span,
                        };
                        stmts.push(HirStmt::Expr {
                            expr: mexpr,
                            span: st.span,
                        });
                    } else {
                        let hpat = self.check_pat(pat, bind_ty)?;
                        stmts.push(HirStmt::Let {
                            pat: hpat,
                            init: hir_init,
                            span: st.span,
                        });
                    }
                }
                StmtKind::Item(_) => {
                    // Already registered in the block pre-pass above.
                }
                StmtKind::Expr { expr, has_semi } => {
                    let e = self.check_expr(expr, None)?;
                    if e.ty == TY_NEVER {
                        diverged = true;
                    }
                    let _ = has_semi;
                    stmts.push(HirStmt::Expr {
                        expr: e,
                        span: st.span,
                    });
                }
            }
        }

        let (tail, ty) = match &block.tail {
            Some(te) => {
                let tail_exp = expected.or(if self.is_inferring_ret && self.scopes.len() <= 2 {
                    self.inferred_ret
                } else {
                    None
                });
                let e = if tail_exp.is_none()
                    && self.scopes.len() <= 2
                    && let Some(ih) = self.rpit_iter_item
                {
                    self.check_iter_expr_with_item_hint(te, ih)?
                } else if tail_exp.is_none()
                    && self.scopes.len() <= 2
                    && let Some((pr_mod, pr_te, _)) = self.partial_rpit_ret.clone()
                    && pr_mod == self.mod_id
                    && let ExprKind::MethodCall {
                        receiver,
                        method,
                        ty_args,
                        args,
                    } = &te.kind
                    && method == "collect"
                    && ty_args.is_empty()
                    && args.is_empty()
                {
                    let hrecv = self.check_expr(receiver, None)?;
                    let synthetic_targs = vec![GenericArg::Type(pr_te)];
                    self.check_method_call_on_hir(
                        hrecv,
                        receiver.span,
                        method,
                        &synthetic_targs,
                        args,
                        None,
                        te.span,
                        0,
                    )?
                } else {
                    self.check_expr(te, tail_exp)?
                };
                let t = e.ty;
                (Some(Box::new(e)), t)
            }
            None => (None, if diverged { TY_NEVER } else { TY_UNIT }),
        };

        if has_items && self.sema.mono_worklist.len() > block_wl_start {
            self.drain_local_worklist(block_wl_start, false);
        }

        Ok(HirBlock {
            stmts,
            tail,
            ty,
            span: block.span,
        })
    }

    #[inline(never)]
    fn drain_local_worklist(&mut self, wl_start: usize, mod_only: bool) {
        let saved_subst = core::mem::take(&mut self.sema.subst_stack);
        loop {
            let mut batch = Vec::new();
            let mut keep_rest = Vec::new();
            if self.sema.mono_worklist.len() > wl_start {
                for pf in self.sema.mono_worklist.drain(wl_start..) {
                    if !mod_only || pf.mod_id == self.mod_id {
                        batch.push(pf);
                    } else {
                        keep_rest.push(pf);
                    }
                }
                self.sema.mono_worklist.extend(keep_rest);
            }
            if batch.is_empty() {
                break;
            }
            for pf in batch {
                let fpath = self.sema.files[pf.file.0 as usize].path.clone();
                let subst = pf.subst.clone();
                let fn_name_for_err = pf.decl.name.clone();
                let res = if let Some(s) = subst.clone() {
                    self.sema.push_subst(s);
                    let r = self.sema.check_fn_body(pf);
                    self.sema.pop_subst();
                    r
                } else {
                    self.sema.check_fn_body(pf)
                };
                match res {
                    Ok(hf) => self.sema.completed_hir_fns.push(hf),
                    Err(mut e) => {
                        if e.file.is_none() {
                            e.file = Some(fpath.clone());
                        }
                        self.sema.attach_mono_err_ctx(
                            &mut e,
                            &fpath,
                            &fn_name_for_err,
                            subst.as_ref(),
                        );
                        self.sema.errors.push(e);
                    }
                }
            }
        }
        self.sema.subst_stack = saved_subst;
    }

    fn find_loop_target(
        &self,
        label: Option<&str>,
        allow_block: bool,
        span: Span,
    ) -> Result<usize, RustError> {
        if let Some(lbl) = label {
            for (i, ctx) in self.loops.iter().enumerate().rev() {
                if ctx.label.as_deref() == Some(lbl) && (allow_block || !ctx.is_block) {
                    return Ok(i);
                }
            }
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!("use of undeclared label `'{lbl}`"),
            ));
        }
        for (i, ctx) in self.loops.iter().enumerate().rev() {
            if !ctx.is_block {
                return Ok(i);
            }
        }
        Err(RustError::new(
            Phase::Sema,
            span,
            "break/continue outside of a loop",
        ))
    }
}
