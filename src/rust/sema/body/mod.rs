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

pub(super) struct BodyChecker<'a> {
    pub(super) sema: &'a mut Sema,
    pub(super) mod_id: usize,
    pub(super) file: FileId,
    pub(super) self_ty: Option<TypeId>,
    pub(super) ret_ty: TypeId,
    pub(super) is_inferring_ret: bool,
    pub(super) inferred_ret: Option<TypeId>,
    pub(super) provisional_try_ret: Option<TypeId>,
    pub(super) partial_rpit_ret: Option<(usize, TypeExpr)>,
    pub(super) rpit_sig: Option<RpitFnSig>,
    pub(super) expected_closure_sig: Option<(Vec<TypeId>, Option<TypeId>)>,
    pub(super) expected_closure_partial_ret: Option<(usize, TypeExpr)>,
    pub(super) param_into_hints: BTreeMap<String, TypeId>,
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
    pub(super) hint_env: Vec<(String, TypeId)>,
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
                .map(|r| (pf.mod_id, super::strip_impl_trait_to_infer(r)))
        } else {
            None
        };
        let rpit_closure_hint = sig
            .rpit_sig
            .as_ref()
            .map(|r| (r.params.clone(), Some(r.ret)));

        // Collect `param_name -> Target` hints from `U: Into<Target>` bounds on the
        // enclosing generic function so `param.into()` works even when context is ambiguous.
        let mut param_into_hints = BTreeMap::new();
        if !pf.decl.generics.is_empty() {
            if let Some(ref s) = pf.subst {
                self.push_subst(s.clone());
            }
            for fp in &pf.decl.params {
                if let FnParam::Typed {
                    pat:
                        Pat {
                            kind: PatKind::Ident { name: pname, .. },
                            ..
                        },
                    ty:
                        TypeExpr {
                            kind: TypeExprKind::Path { segs, args },
                            ..
                        },
                    ..
                } = fp
                    && segs.len() == 1
                    && args.is_empty()
                {
                    let gname = &segs[0];
                    for gp in &pf.decl.generics {
                        if let GenericParam::Type {
                            name,
                            trait_bound_args,
                            ..
                        } = gp
                            && name == gname
                        {
                            for (tpath, targs) in trait_bound_args {
                                if tpath.last().map(String::as_str) == Some("Into")
                                    && let Some(GenericArg::Type(target_te)) = targs.first()
                                    && let Ok(target_ty) =
                                        self.resolve_type(target_te, pf.mod_id, pf.self_ty)
                                {
                                    param_into_hints.insert(pname.clone(), target_ty);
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
            partial_rpit_ret,
            rpit_sig: sig.rpit_sig.clone(),
            expected_closure_sig: rpit_closure_hint.clone(),
            expected_closure_partial_ret: None,
            param_into_hints,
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
        let has_local_generic_fns = block.stmts.iter().any(|s| {
            matches!(
                &s.kind,
                StmtKind::Item(Item {
                    kind: ItemKind::Fn(f),
                    ..
                }) if !f.generics.is_empty()
            )
        });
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
                            if expr_is_closure_like(ie) || self.expr_has_unbound_generic_ret(ie) {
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
                                        self.infer_local_hint(
                                            name,
                                            rem,
                                            block.tail.as_deref(),
                                            expected,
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
                                    && let ExprKind::Block { block: vb, .. } = &ie.kind
                                    && vb.tail.as_deref().is_some_and(|t| {
                                        is_var_path(t, "__v")
                                            || is_var_path(t, "__vec_lit")
                                            || is_var_path(t, "__vec_buf")
                                    })
                                    && let TypeKind::Slice(elem) = self.sema.types.get(ht).clone()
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
                                        let mut wrapped = ht;
                                        for &m in ref_muts.iter().rev().skip(h_refs) {
                                            wrapped = self.sema.types.intern_ref(m, wrapped);
                                        }
                                        hint_ty = Some(wrapped);
                                    } else {
                                        hint_ty = Some(ht);
                                    }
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
                        if hint_ty.is_none() && !elems.is_empty() {
                            let tuple_exprs = match &ie.kind {
                                ExprKind::Tuple(es) if es.len() == elems.len() => {
                                    Some(es.as_slice())
                                }
                                _ => None,
                            };
                            let mut inferred_elems = Vec::with_capacity(elems.len());
                            let mut all_ok = true;
                            for (i, subp) in elems.iter().enumerate() {
                                let from_use = if let PatKind::Ident {
                                    name, subpat: None, ..
                                } = &subp.kind
                                {
                                    self.infer_local_hint(
                                        name,
                                        rem,
                                        block.tail.as_deref(),
                                        expected,
                                    )
                                } else {
                                    None
                                };
                                let from_init =
                                    tuple_exprs.and_then(|es| self.quick_infer_expr_ty(&es[i]));
                                let chosen = if let Some(es) = tuple_exprs {
                                    if is_untyped_int_expr(&es[i]) {
                                        from_use.filter(|&t| self.sema.types.is_int(t))
                                    } else if is_untyped_float_expr(&es[i]) {
                                        from_use.filter(|&t| self.sema.types.is_float(t))
                                    } else {
                                        from_init.or(from_use)
                                    }
                                } else {
                                    from_use
                                };
                                if let Some(t) = chosen {
                                    inferred_elems.push(t);
                                } else {
                                    all_ok = false;
                                    break;
                                }
                            }
                            if all_ok {
                                hint_ty = Some(self.sema.types.intern_tuple(inferred_elems));
                            }
                        }
                    }
                    let prev_csig = self.expected_closure_sig.clone();
                    if closure_sig_hint.is_some() {
                        self.expected_closure_sig = closure_sig_hint;
                    }
                    let hir_init = match init {
                        Some(ie) => {
                            let check_res = (|| -> Result<HirExpr, RustError> {
                                if let Some(pt) = partial_ann {
                                    let seed = self.partial_type_seed_hint(pt, hint_ty);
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
                                        && method == "collect"
                                        && ty_args.is_empty()
                                        && args.is_empty()
                                    {
                                        let hrecv = self.check_expr(receiver, None)?;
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
                                    } else {
                                        self.check_expr(ie, seed)?
                                    };
                                    let resolved = self.resolve_partial_type_expr(pt, e.ty)?;
                                    ann_ty = Some(resolved);
                                    self.coerce_expr(e, resolved)
                                } else {
                                    let e = self.check_expr(ie, ann_ty.or(hint_ty))?;
                                    if let Some(at) = ann_ty {
                                        self.coerce_expr(e, at)
                                    } else {
                                        Ok(e)
                                    }
                                }
                            })();
                            self.expected_closure_sig = prev_csig;
                            Some(check_res?)
                        }
                        None => {
                            self.expected_closure_sig = prev_csig;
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
                        let hpat = self.check_pat(pat, bind_ty)?;
                        let hir_else = self.check_block(eb, Some(TY_NEVER))?;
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
                let e = self.check_expr(te, tail_exp)?;
                let t = e.ty;
                (Some(Box::new(e)), t)
            }
            None => (None, if diverged { TY_NEVER } else { TY_UNIT }),
        };

        if has_local_generic_fns && self.sema.mono_worklist.len() > block_wl_start {
            self.drain_local_worklist(block_wl_start, true);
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
                let res = if let Some(s) = subst {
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
                            e.file = Some(fpath);
                        }
                        self.sema.errors.push(e);
                    }
                }
            }
            if !mod_only {
                break;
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
