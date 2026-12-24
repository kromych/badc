//! Forward variable-use scanning and quick bottom-up expression type inference.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::sema::generics::*;
use crate::rust::span::Span;
use crate::rust::token::FloatSuffix;
use crate::rust::types::*;

use super::BodyChecker;
use super::ast_util::{
    collect_expr_idents, collect_pat_bound_idents, collect_stmt_idents, expr_mentions_ident,
    expr_needs_inference_hint, is_untyped_float_expr, is_untyped_int_expr, is_untyped_num_lit,
    is_var_path, pat_binds_any_in, pat_binds_any_var, pat_binds_name, stmts_mention_both,
    type_expr_has_infer, type_expr_mentions_ident, type_expr_mentions_ident_directly,
};

mod iter_rpit;
mod quick_infer;
mod quick_infer_call;
mod quick_infer_method;
mod scan_call;
mod scan_call_generic;
mod scan_expr;
mod scan_match;
mod scan_method;
mod scan_method_traits;
mod scan_stmts;
mod unwrap_from;
mod unwrap_use;
mod unwrap_use_tail;

impl<'a> BodyChecker<'a> {
    fn has_cross_inst_from_impl(&mut self, eff_g: GenericTypeId, target_ty: TypeId) -> bool {
        let Some(from_tid) = self.sema.core_trait_id("convert", "From") else {
            return false;
        };
        self.sema.sync_trait_impl_index();
        let Some(idxs) = self.sema.trait_impls_by_trait.get(&from_tid).cloned() else {
            return false;
        };
        for idx in idxs {
            let (imp_mod, imp_gens, imp_target, imp_targs) = {
                let imp = &self.sema.trait_impls[idx];
                (
                    imp.mod_id,
                    imp.block.generics.clone(),
                    imp.block.target.clone(),
                    imp.block
                        .trait_path
                        .as_ref()
                        .map_or_else(Vec::new, |(_, a)| a.clone()),
                )
            };
            let TypeExprKind::Path { segs: tsegs, .. } = &imp_target.kind else {
                continue;
            };
            if !self
                .sema
                .resolve_generic_type_path(tsegs, imp_mod)
                .is_some_and(|g| self.unwrap_generic_type_alias(g) == eff_g)
            {
                continue;
            }
            let Some(GenericArg::Type(TypeExpr {
                kind: TypeExprKind::Path { segs: ssegs, .. },
                ..
            })) = imp_targs.first()
            else {
                continue;
            };
            if !self
                .sema
                .resolve_generic_type_path(ssegs, imp_mod)
                .is_some_and(|g| self.unwrap_generic_type_alias(g) == eff_g)
            {
                continue;
            }
            let mut inf_t = BTreeMap::new();
            let mut inf_c = BTreeMap::new();
            self.sema.unify_type_expr(
                &imp_target,
                target_ty,
                &imp_gens,
                &mut inf_t,
                &mut inf_c,
                imp_mod,
                None,
            );
            if self.try_resolve_under(&imp_target, imp_mod, None, None, &inf_t, &inf_c)
                == Some(target_ty)
            {
                return true;
            }
        }
        false
    }

    pub(super) fn expr_has_unbound_generic_ret(&mut self, expr: &Expr) -> bool {
        fn fn_has_unbound_ret(fdecl: &FnDecl) -> bool {
            if fdecl.generics.is_empty() {
                return false;
            }
            let Some(ret_te) = &fdecl.ret else {
                return false;
            };
            fdecl.generics.iter().any(|gp| {
                let name = match gp {
                    GenericParam::Type(t) => &t.name,
                    GenericParam::Const(c) => &c.name,
                };
                type_expr_mentions_ident(ret_te, name)
                    && !fdecl.params.iter().any(|p| match p {
                        FnParam::Typed { ty, .. } => type_expr_mentions_ident_directly(ty, name),
                        FnParam::SelfParam { .. } => false,
                    })
                    && !fdecl.generics.iter().any(|other| match other {
                        GenericParam::Type(__tp) => {
                            let TypeGenericParam {
                                fn_bound,
                                trait_bound_args,
                                assoc_bounds,
                                ..
                            } = __tp.as_ref();
                            fn_bound.as_ref().is_some_and(|fb| {
                                fb.params
                                    .iter()
                                    .any(|pt| type_expr_mentions_ident(pt, name))
                                    || fb
                                        .ret
                                        .as_deref()
                                        .is_some_and(|rt| type_expr_mentions_ident(rt, name))
                            }) || trait_bound_args.iter().any(|(bp, args)| {
                                !matches!(
                                    bp.last().map(String::as_str),
                                    Some(
                                        "Upcast"
                                            | "Into"
                                            | "TryInto"
                                            | "AsRef"
                                            | "AsMut"
                                            | "Borrow"
                                            | "BorrowMut"
                                    )
                                ) && args.iter().any(|ga| match ga {
                                    GenericArg::Type(t) => type_expr_mentions_ident(t, name),
                                    _ => false,
                                })
                            }) || assoc_bounds
                                .iter()
                                .any(|(_, _, ate)| type_expr_mentions_ident(ate, name))
                        }
                        _ => false,
                    })
            })
        }
        fn type_expr_has_infer(te: &TypeExpr) -> bool {
            match &te.kind {
                TypeExprKind::Infer => true,
                TypeExprKind::Path { args, .. } => args.iter().any(|ga| match ga {
                    GenericArg::Type(t) => type_expr_has_infer(t),
                    _ => false,
                }),
                TypeExprKind::Ref { inner, .. }
                | TypeExprKind::Ptr { inner, .. }
                | TypeExprKind::Slice(inner)
                | TypeExprKind::Array(inner, _) => type_expr_has_infer(inner),
                TypeExprKind::Tuple(es) => es.iter().any(type_expr_has_infer),
                TypeExprKind::DynTrait(__dt) => {
                    let DynTraitTypeExpr {
                        args,
                        assoc_bindings,
                        fn_bound,
                        ..
                    } = __dt.as_ref();
                    args.iter().any(|ga| match ga {
                        GenericArg::Type(t) => type_expr_has_infer(t),
                        _ => false,
                    }) || assoc_bindings.iter().any(|(_, t)| type_expr_has_infer(t))
                        || fn_bound.as_ref().is_some_and(|fb| {
                            fb.params.iter().any(type_expr_has_infer)
                                || fb.ret.as_deref().is_some_and(type_expr_has_infer)
                        })
                }
                _ => false,
            }
        }
        fn args_missing_or_infer(args: &[GenericArg]) -> bool {
            args.is_empty()
                || args.iter().any(|ga| match ga {
                    GenericArg::Type(t) => type_expr_has_infer(t),
                    _ => false,
                })
        }
        match &expr.kind {
            ExprKind::Try(inner)
            | ExprKind::Unary {
                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::Deref,
                expr: inner,
            }
            | ExprKind::ArrayRepeat { value: inner, .. }
            | ExprKind::Field { base: inner, .. } => self.expr_has_unbound_generic_ret(inner),
            ExprKind::Tuple(es) | ExprKind::Array(es) => {
                es.iter().any(|e| self.expr_has_unbound_generic_ret(e))
            }
            ExprKind::Match { scrutinee, arms } => {
                if self.expr_has_unbound_generic_ret(scrutinee) {
                    return true;
                }
                let is_concrete_ctor = |this: &mut Self, body: &Expr, vname: &str| {
                    if let ExprKind::Call { callee, args } = &body.kind
                        && args.len() == 1
                        && let ExprKind::Path { segs, args: __pa } = &callee.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && segs.last().map(String::as_str) == Some(vname)
                    {
                        !super::expr_needs_inference_hint(&args[0])
                            && !this.expr_has_unbound_generic_ret(&args[0])
                    } else {
                        false
                    }
                };
                let has_concrete_some =
                    arms.iter().any(|a| is_concrete_ctor(self, &a.body, "Some"));
                let has_concrete_ok_and_err =
                    arms.iter().any(|a| is_concrete_ctor(self, &a.body, "Ok"))
                        && arms.iter().any(|a| is_concrete_ctor(self, &a.body, "Err"));
                fn match_arm_diverges(e: &Expr) -> bool {
                    match &e.kind {
                        ExprKind::Return { .. }
                        | ExprKind::Break { value: None, .. }
                        | ExprKind::Continue { .. } => true,
                        ExprKind::Try(inner) => matches!(
                            &inner.kind,
                            ExprKind::Call { callee, .. }
                                if matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, .. }
                                        if segs.last().map(String::as_str) == Some("Err")
                                )
                        ),
                        ExprKind::Block { block, .. } => {
                            if let Some(t) = block.tail.as_deref() {
                                match_arm_diverges(t)
                            } else {
                                block.stmts.last().is_some_and(|st| match &st.kind {
                                    StmtKind::Expr { expr, .. } => match_arm_diverges(expr),
                                    _ => false,
                                })
                            }
                        }
                        _ => false,
                    }
                }
                arms.iter().any(|a| {
                    if match_arm_diverges(&a.body) {
                        return false;
                    }
                    if has_concrete_some
                        && (super::ast_util::is_bare_none_path(&a.body)
                            || is_concrete_ctor(self, &a.body, "Some"))
                    {
                        return false;
                    }
                    if has_concrete_ok_and_err
                        && (is_concrete_ctor(self, &a.body, "Ok")
                            || is_concrete_ctor(self, &a.body, "Err"))
                    {
                        return false;
                    }
                    self.expr_has_unbound_generic_ret(&a.body)
                })
            }
            ExprKind::Block { block, .. } => block
                .tail
                .as_deref()
                .is_some_and(|t| self.expr_has_unbound_generic_ret(t)),
            ExprKind::Async(__ae) => {
                let AsyncExpr { body: block, .. } = __ae.as_ref();
                block
                    .tail
                    .as_deref()
                    .is_some_and(|t| self.expr_has_unbound_generic_ret(t))
            }
            ExprKind::If {
                then_blk,
                else_expr,
                ..
            } => {
                then_blk
                    .tail
                    .as_deref()
                    .is_some_and(|t| self.expr_has_unbound_generic_ret(t))
                    || else_expr
                        .as_deref()
                        .is_some_and(|e| self.expr_has_unbound_generic_ret(e))
            }
            ExprKind::IfLet(__il) => {
                let IfLetExpr {
                    then_blk,
                    else_expr,
                    ..
                } = __il.as_ref();
                then_blk
                    .tail
                    .as_deref()
                    .is_some_and(|t| self.expr_has_unbound_generic_ret(t))
                    || else_expr
                        .as_deref()
                        .is_some_and(|e| self.expr_has_unbound_generic_ret(e))
            }
            ExprKind::Loop { label, body } => {
                fn collect_blk_breaks<'b>(
                    blk: &'b Block,
                    target: Option<&str>,
                    in_inner_loop: bool,
                    out: &mut Vec<&'b Expr>,
                ) {
                    for st in &blk.stmts {
                        match &st.kind {
                            StmtKind::Expr { expr, .. } => {
                                collect_expr_breaks(expr, target, in_inner_loop, out);
                            }
                            StmtKind::Let(__ls) => {
                                let LetStmt { init, else_blk, .. } = __ls.as_ref();
                                if let Some(e) = init {
                                    collect_expr_breaks(e, target, in_inner_loop, out);
                                }
                                if let Some(eb) = else_blk {
                                    collect_blk_breaks(eb, target, in_inner_loop, out);
                                }
                            }
                            StmtKind::Item(_) => {}
                        }
                    }
                    if let Some(t) = blk.tail.as_deref() {
                        collect_expr_breaks(t, target, in_inner_loop, out);
                    }
                }
                fn collect_expr_breaks<'b>(
                    e: &'b Expr,
                    target: Option<&str>,
                    in_inner_loop: bool,
                    out: &mut Vec<&'b Expr>,
                ) {
                    match &e.kind {
                        ExprKind::Break {
                            label: bl,
                            value: Some(v),
                        } => {
                            let matches_target = match bl.as_deref() {
                                None => !in_inner_loop,
                                Some(l) => target == Some(l),
                            };
                            if matches_target {
                                out.push(v);
                            }
                        }
                        ExprKind::Block { block, .. } => {
                            collect_blk_breaks(block, target, in_inner_loop, out);
                        }
                        ExprKind::If {
                            cond,
                            then_blk,
                            else_expr,
                        } => {
                            collect_expr_breaks(cond, target, in_inner_loop, out);
                            collect_blk_breaks(then_blk, target, in_inner_loop, out);
                            if let Some(ee) = else_expr.as_deref() {
                                collect_expr_breaks(ee, target, in_inner_loop, out);
                            }
                        }
                        ExprKind::IfLet(__il) => {
                            let IfLetExpr {
                                scrutinee,
                                then_blk,
                                else_expr,
                                ..
                            } = __il.as_ref();
                            collect_expr_breaks(scrutinee, target, in_inner_loop, out);
                            collect_blk_breaks(then_blk, target, in_inner_loop, out);
                            if let Some(ee) = else_expr.as_deref() {
                                collect_expr_breaks(ee, target, in_inner_loop, out);
                            }
                        }
                        ExprKind::Match { scrutinee, arms } => {
                            collect_expr_breaks(scrutinee, target, in_inner_loop, out);
                            for a in arms {
                                collect_expr_breaks(&a.body, target, in_inner_loop, out);
                            }
                        }
                        ExprKind::Loop { body: lb, .. } if target.is_some() => {
                            collect_blk_breaks(lb, target, true, out);
                        }
                        ExprKind::While(__wh)
                            if let WhileExpr { body: lb, .. } = __wh.as_ref()
                                && target.is_some() =>
                        {
                            collect_blk_breaks(lb, target, true, out);
                        }
                        ExprKind::WhileLet(__wl)
                            if let WhileLetExpr { body: lb, .. } = __wl.as_ref()
                                && target.is_some() =>
                        {
                            collect_blk_breaks(lb, target, true, out);
                        }
                        ExprKind::For(__fe)
                            if let ForExpr { body: lb, .. } = __fe.as_ref()
                                && target.is_some() =>
                        {
                            collect_blk_breaks(lb, target, true, out);
                        }
                        _ => {}
                    }
                }
                let mut breaks = Vec::new();
                collect_blk_breaks(body, label.as_deref(), false, &mut breaks);
                let is_concrete_some = |this: &mut Self, v: &Expr| {
                    matches!(
                        &v.kind,
                        ExprKind::Call { callee, args }
                            if args.len() == 1
                                && matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, args: __pa }
                                        if __pa.parent_ty_args().is_empty()
                                            && __pa.ty_args().is_empty()
                                            && segs.last().map(String::as_str) == Some("Some")
                                )
                                && !super::expr_needs_inference_hint(&args[0])
                                && !this.expr_has_unbound_generic_ret(&args[0])
                    )
                };
                let has_concrete_some = breaks.iter().any(|v| is_concrete_some(self, v));
                breaks.iter().any(|v| {
                    if has_concrete_some
                        && (super::ast_util::is_bare_none_path(v) || is_concrete_some(self, v))
                    {
                        return false;
                    }
                    super::expr_needs_inference_hint(v) || self.expr_has_unbound_generic_ret(v)
                })
            }
            ExprKind::StructLit(__sl)
                if let StructLitExpr {
                    path,
                    ty_args,
                    fields,
                    ..
                } = __sl.as_ref()
                    && args_missing_or_infer(ty_args) =>
            {
                if let Some((egid, v_idx)) = self
                    .sema
                    .resolve_generic_enum_variant_path(path, self.mod_id)
                {
                    let tpl = &self.sema.generic_types[egid.0 as usize];
                    if let crate::rust::sema::generics::GenericTypeKind::Enum(ed) = &tpl.kind
                        && let Some(var) = ed.variants.get(v_idx)
                    {
                        let field_mentions = |name: &str| match &var.kind {
                            StructKind::Unit => false,
                            StructKind::Tuple(tfs) => tfs
                                .iter()
                                .any(|tf| type_expr_mentions_ident_directly(&tf.ty, name)),
                            StructKind::Named(nfs) => nfs
                                .iter()
                                .any(|nf| type_expr_mentions_ident_directly(&nf.ty, name)),
                        };
                        if tpl.generics.iter().any(|gp| match gp {
                            GenericParam::Const(__cp) => {
                                let ConstGenericParam { name, .. } = __cp.as_ref();
                                !field_mentions(name)
                            }
                            GenericParam::Type(__tp) => {
                                let TypeGenericParam { name, .. } = __tp.as_ref();
                                !field_mentions(name)
                            }
                        }) {
                            return true;
                        }
                    }
                } else if let Some(raw_gid) = self.sema.resolve_generic_type_path(path, self.mod_id)
                {
                    let sgid = self.unwrap_generic_type_alias(raw_gid);
                    let tpl = &self.sema.generic_types[sgid.0 as usize];
                    if let crate::rust::sema::generics::GenericTypeKind::Struct(sd) = &tpl.kind
                        && let StructKind::Named(nfs) = &sd.kind
                    {
                        let is_phantom_ty = |te: &TypeExpr| {
                            matches!(
                                &te.kind,
                                TypeExprKind::Path { segs, .. }
                                    if segs.last().map(String::as_str) == Some("PhantomData")
                            )
                        };
                        let non_phantom_mentions = |name: &str| {
                            nfs.iter().any(|nf| {
                                !is_phantom_ty(&nf.ty) && type_expr_mentions_ident(&nf.ty, name)
                            })
                        };
                        if tpl.generics.iter().any(|gp| match gp {
                            GenericParam::Const(__cp) => {
                                let ConstGenericParam { name, .. } = __cp.as_ref();
                                !non_phantom_mentions(name)
                            }
                            GenericParam::Type(__tp) => {
                                let TypeGenericParam { name, .. } = __tp.as_ref();
                                !non_phantom_mentions(name)
                            }
                        }) {
                            return true;
                        }
                    }
                }
                fields
                    .iter()
                    .any(|(_, e)| self.expr_has_unbound_generic_ret(e))
            }
            ExprKind::Path { segs, args: __pa }
                if segs.len() >= 2 && args_missing_or_infer(__pa.ty_args()) =>
            {
                let parent_ty_args = __pa.parent_ty_args();
                if parent_ty_args.is_empty()
                    && self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        .is_some()
                {
                    return true;
                }
                if parent_ty_args.is_empty()
                    && let Some(pty) = self.sema.resolve_type_path(
                        &segs[..segs.len() - 1],
                        self.mod_id,
                        self.self_ty,
                    )
                    && let Some((_, _, fdecl, ..)) = self
                        .sema
                        .find_generic_impl_method(pty, segs.last().unwrap())
                    && !fdecl.generics.is_empty()
                {
                    return true;
                }
                false
            }
            ExprKind::Call { callee, args } => {
                if args.iter().any(|a| self.expr_has_unbound_generic_ret(a)) {
                    return true;
                }
                if let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && (args_missing_or_infer(__pa.parent_ty_args())
                        || args_missing_or_infer(__pa.ty_args()))
                {
                    let parent_ty_args = __pa.parent_ty_args();
                    let ty_args = __pa.ty_args();
                    if args_missing_or_infer(parent_ty_args)
                        && args_missing_or_infer(ty_args)
                        && let Some((egid, v_idx)) = self
                            .sema
                            .resolve_generic_enum_variant_path(segs, self.mod_id)
                    {
                        let tpl = &self.sema.generic_types[egid.0 as usize];
                        if let crate::rust::sema::generics::GenericTypeKind::Enum(ed) = &tpl.kind
                            && let Some(var) = ed.variants.get(v_idx)
                        {
                            let field_mentions = |name: &str| match &var.kind {
                                StructKind::Unit => false,
                                StructKind::Tuple(tfs) => tfs
                                    .iter()
                                    .any(|tf| type_expr_mentions_ident_directly(&tf.ty, name)),
                                StructKind::Named(nfs) => nfs
                                    .iter()
                                    .any(|nf| type_expr_mentions_ident_directly(&nf.ty, name)),
                            };
                            if tpl.generics.iter().any(|gp| match gp {
                                GenericParam::Const(__cp) => {
                                    let ConstGenericParam { name, .. } = __cp.as_ref();
                                    !field_mentions(name)
                                }
                                GenericParam::Type(__tp) => {
                                    let TypeGenericParam { name, .. } = __tp.as_ref();
                                    !field_mentions(name)
                                }
                            }) {
                                return true;
                            }
                        }
                    }
                    if segs.len() >= 2
                        && parent_ty_args.is_empty()
                        && let Some(raw_gid) = self
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        && let gid = self.unwrap_generic_type_alias(raw_gid)
                        && let Some((_, imp, fdecl, _)) = self
                            .sema
                            .find_generic_impl_for_type_template(gid, segs.last().unwrap())
                    {
                        let param_mentions = |name: &str| {
                            fdecl.params.iter().any(|p| match p {
                                FnParam::Typed { ty, .. } => {
                                    let rty = super::ast_util::replace_self_type_expr(
                                        ty,
                                        &imp.block.target,
                                    );
                                    type_expr_mentions_ident(&rty, name)
                                }
                                FnParam::SelfParam { .. } => {
                                    type_expr_mentions_ident(&imp.block.target, name)
                                }
                            })
                        };
                        if imp
                            .block
                            .generics
                            .iter()
                            .chain(fdecl.generics.iter())
                            .any(|gp| match gp {
                                GenericParam::Const(__cp) => {
                                    let ConstGenericParam { name, .. } = __cp.as_ref();
                                    !param_mentions(name)
                                }
                                GenericParam::Type(__tp) => {
                                    let TypeGenericParam { name, .. } = __tp.as_ref();
                                    !param_mentions(name)
                                }
                            })
                        {
                            return true;
                        }
                    }
                    if segs.len() >= 2
                        && parent_ty_args.is_empty()
                        && let Some(tid) = self
                            .sema
                            .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
                    {
                        let mname = segs.last().unwrap();
                        let tr = &self.sema.traits[tid.0 as usize];
                        if let Some(fdecl) = tr.decl.items.iter().find_map(|it| match it {
                            TraitItem::Fn(f) if f.name == *mname => Some(f),
                            _ => None,
                        }) && !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                            && fdecl
                                .ret
                                .as_ref()
                                .is_some_and(|rt| type_expr_mentions_ident(rt, "Self"))
                        {
                            return true;
                        }
                    }
                    if let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) {
                        if fn_has_unbound_ret(&self.sema.generic_fns[gfid.0 as usize].decl) {
                            return true;
                        }
                        return args.iter().any(|a| match &a.kind {
                            ExprKind::Closure { body, .. } => {
                                let mut tail = body.as_ref();
                                while let Some(block) = match &tail.kind {
                                    ExprKind::Block { block, .. } => Some(block.as_ref()),
                                    ExprKind::Async(ae) => Some(&ae.body),
                                    _ => None,
                                } {
                                    if let Some(t) = block.tail.as_deref() {
                                        tail = t;
                                    } else {
                                        break;
                                    }
                                }
                                if let ExprKind::Call {
                                    callee,
                                    args: cargs,
                                } = &tail.kind
                                    && let ExprKind::Path { segs: csegs, .. } = &callee.kind
                                    && matches!(
                                        csegs.last().map(String::as_str),
                                        Some("Ok" | "Err" | "Some")
                                    )
                                    && !cargs.is_empty()
                                    && cargs.iter().all(|ca| !super::expr_needs_inference_hint(ca))
                                {
                                    false
                                } else {
                                    self.expr_has_unbound_generic_ret(tail)
                                }
                            }
                            _ => false,
                        });
                    }
                    if self
                        .sema
                        .resolve_generic_type_path(segs, self.mod_id)
                        .is_some()
                        && args.iter().any(|a| {
                            matches!(
                                a.kind,
                                ExprKind::Loop { .. }
                                    | ExprKind::Return { .. }
                                    | ExprKind::Break { .. }
                            )
                        })
                    {
                        return true;
                    }
                    if segs.len() == 2
                        && let Some(shints) = self
                            .sema
                            .subst_stack
                            .last()
                            .and_then(|s| s.trait_bound_args.get(&segs[0]))
                            .cloned()
                    {
                        let fn_name = &segs[1];
                        for (btid, _) in shints {
                            if self.sema.traits[btid.0 as usize]
                                .decl
                                .items
                                .iter()
                                .any(|it| {
                                    matches!(
                                        it,
                                        TraitItem::Fn(f)
                                            if f.name == *fn_name && fn_has_unbound_ret(f)
                                    )
                                })
                            {
                                return true;
                            }
                        }
                    }
                    if segs.len() >= 2
                        && let Some(tid) = self
                            .sema
                            .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
                    {
                        let fn_name = segs.last().unwrap();
                        if self.sema.traits[tid.0 as usize]
                            .decl
                            .items
                            .iter()
                            .any(|it| {
                                matches!(
                                    it,
                                    TraitItem::Fn(f)
                                        if f.name == *fn_name
                                            && (!matches!(
                                                f.params.first(),
                                                Some(FnParam::SelfParam { .. })
                                            ) || fn_has_unbound_ret(f))
                                )
                            })
                        {
                            return true;
                        }
                    }
                    if segs.len() >= 2
                        && let Some(gid) = self
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                    {
                        let eff_gid = self.unwrap_generic_type_alias(gid);
                        let fn_name = segs.last().unwrap();
                        if let Some((_, imp, fdecl, _)) = self
                            .sema
                            .find_generic_impl_for_type_template(eff_gid, fn_name)
                        {
                            if fn_has_unbound_ret(&fdecl) {
                                return true;
                            }
                            if !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. })) {
                                return imp.block.generics.iter().any(|gp| match gp {
                                    GenericParam::Const(__cp) => {
                                        let ConstGenericParam { name, .. } = __cp.as_ref();
                                        !fdecl.params.iter().any(|p| match p {
                                            FnParam::Typed { ty, .. } => {
                                                type_expr_mentions_ident_directly(ty, name)
                                                    || (type_expr_mentions_ident_directly(
                                                        ty, "Self",
                                                    ) && type_expr_mentions_ident_directly(
                                                        &imp.block.target,
                                                        name,
                                                    ))
                                            }
                                            FnParam::SelfParam { .. } => true,
                                        })
                                    }
                                    GenericParam::Type(__tp) => {
                                        let TypeGenericParam { name, .. } = __tp.as_ref();
                                        !fdecl.params.iter().any(|p| match p {
                                            FnParam::Typed { ty, .. } => {
                                                type_expr_mentions_ident_directly(ty, name)
                                                    || (type_expr_mentions_ident_directly(
                                                        ty, "Self",
                                                    ) && type_expr_mentions_ident_directly(
                                                        &imp.block.target,
                                                        name,
                                                    ))
                                            }
                                            FnParam::SelfParam { .. } => true,
                                        })
                                    }
                                });
                            }
                            return false;
                        }
                        if parent_ty_args.is_empty()
                            && !self.sema.generic_types[eff_gid.0 as usize]
                                .generics
                                .is_empty()
                        {
                            return true;
                        }
                        return false;
                    }
                    if segs.len() >= 2
                        && parent_ty_args.is_empty()
                        && let Some(pty) = self.sema.resolve_type_path(
                            &segs[..segs.len() - 1],
                            self.mod_id,
                            self.self_ty,
                        )
                        && let Some((_, _, fdecl, ..)) = self
                            .sema
                            .find_generic_impl_method(pty, segs.last().unwrap())
                            .or_else(|| {
                                self.sema
                                    .find_trait_impl_method(pty, segs.last().unwrap(), None)
                            })
                        && fn_has_unbound_ret(&fdecl)
                    {
                        return true;
                    }
                }
                false
            }
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ty_args,
                } = __mc.as_ref()
                    && args_missing_or_infer(ty_args) =>
            {
                // If an argument is an un-turbofished generic method path (e.g.
                // `meta.value().and_then(ParseBuffer::parse)`), the call's return type
                // requires an outer inference hint.
                if args.iter().any(|a| {
                    matches!(
                        &a.kind,
                        ExprKind::Path { segs, args: __pa }
                            if __pa.parent_ty_args().is_empty()
                                && __pa.ty_args().is_empty()
                                && (self.sema.resolve_generic_fn_path(segs, self.mod_id).is_some()
                                    || (segs.len() >= 2
                                        && self
                                            .sema
                                            .resolve_type_path_or_assoc(
                                                &segs[..segs.len() - 1],
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                            .and_then(|ct| {
                                                self.sema
                                                    .find_generic_impl_method(ct, segs.last().unwrap())
                                            })
                                            .is_some_and(|(_, _, fd, _, _, _)| !fd.generics.is_empty())))
                    )
                }) {
                    return true;
                }
                let recv_is_concrete_call = matches!(
                    &receiver.kind,
                    ExprKind::Call { callee, .. }
                        if matches!(
                            &callee.kind,
                            ExprKind::Path { segs, .. }
                                if !matches!(
                                    segs.last().map(String::as_str),
                                    Some("Some" | "Ok" | "Err" | "from" | "try_from" | "from_iter" | "new" | "default")
                                )
                        )
                );
                if method == "collect"
                    && ty_args.len() == 1
                    && (!super::expr_needs_inference_hint(receiver) || recv_is_concrete_call)
                    && !self.expr_has_unbound_generic_ret(receiver)
                    && matches!(
                        &ty_args[0],
                        GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::Path { segs, args: pa },
                            ..
                        }) if pa.len() == 1
                            && !matches!(
                                segs.last().map(String::as_str),
                                Some("Result" | "Option")
                            )
                    )
                {
                    return false;
                }
                if method == "upcast" && args.len() == 1 {
                    return true;
                }
                if method == "choose_multiple"
                    && matches!(
                        &receiver.kind,
                        ExprKind::Range { start, end, .. }
                            if start.as_deref().is_some_and(super::ast_util::is_untyped_num_lit)
                                || end.as_deref().is_some_and(super::ast_util::is_untyped_num_lit)
                    )
                {
                    return true;
                }
                if matches!(
                    method.as_str(),
                    "alloc_from_iter" | "alloc_index_slice_from_iter"
                ) && args.len() == 1
                    && self.expr_has_unbound_generic_ret(&args[0])
                {
                    return true;
                }
                if args.is_empty()
                    && method == "into"
                    && let ExprKind::Path { segs, args: __pa } = &receiver.kind
                    && segs.len() == 1
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && self.param_into_hints.contains_key(&segs[0])
                {
                    return false;
                }
                if args.is_empty()
                    && matches!(
                        method.as_str(),
                        "into"
                            | "try_into"
                            | "parse"
                            | "collect"
                            | "try_collect"
                            | "unzip"
                            | "rinto"
                            | "cast"
                            | "downcast"
                            | "downcast_ref"
                            | "downcast_mut"
                            | "try_unwrap"
                            | "align_to"
                            | "align_to_mut"
                            | "into_resource"
                            | "as_array"
                            | "as_array_mut"
                            | "as_mut_array"
                            | "first_chunk"
                            | "first_chunk_mut"
                            | "last_chunk"
                            | "last_chunk_mut"
                            | "split_first_chunk"
                            | "split_first_chunk_mut"
                            | "split_last_chunk"
                            | "split_last_chunk_mut"
                    )
                {
                    return true;
                }
                if args.is_empty()
                    && ty_args.is_empty()
                    && self
                        .sema
                        .local_scope_traits(self.mod_id)
                        .into_iter()
                        .any(|tid| {
                            let tr = &self.sema.traits[tid.0 as usize];
                            !tr.decl.generics.is_empty() && tr.decl.items.iter().any(|it| {
                                matches!(
                                    it,
                                    TraitItem::Fn(f)
                                        if f.name == *method
                                            && f.params.len() == 1
                                            && f.ret.as_ref().is_some_and(|rt| {
                                                super::calls::type_expr_has_unbound_generic_param(
                                                    rt,
                                                    &tr.decl.generics,
                                                    &BTreeMap::new(),
                                                )
                                            })
                                )
                            })
                        })
                {
                    return true;
                }
                if args.iter().any(|a| {
                    matches!(
                        &a.kind,
                        ExprKind::Path { segs, args: __pa }
                            if __pa.parent_ty_args().is_empty()
                                && __pa.ty_args().is_empty()
                                && self.sema.resolve_generic_fn_path(segs, self.mod_id).is_some()
                    )
                }) {
                    return true;
                }
                if matches!(
                    method.as_str(),
                    "unwrap"
                        | "expect"
                        | "ok"
                        | "err"
                        | "unwrap_or"
                        | "unwrap_or_default"
                        | "unwrap_or_else"
                        | "map_err"
                        | "ok_or"
                        | "ok_or_else"
                        | "and_then"
                        | "or_else"
                        | "transpose"
                ) && self.expr_has_unbound_generic_ret(receiver)
                {
                    return true;
                }
                if matches!(method.as_str(), "map_or" | "unwrap_or")
                    && args
                        .first()
                        .is_some_and(|a| self.expr_has_unbound_generic_ret(a))
                {
                    return true;
                }
                if matches!(
                    method.as_str(),
                    "map"
                        | "filter_map"
                        | "and_then"
                        | "or_else"
                        | "map_err"
                        | "then"
                        | "map_or"
                        | "map_or_else"
                        | "unwrap_or_else"
                ) && let Some(ExprKind::Closure {
                    params: cparams,
                    body,
                    ..
                }) = args.last().map(|a| &a.kind)
                {
                    let mut inner_body = body.as_ref();
                    let mut enclosing_block: Option<&Block> = None;
                    while let Some(block) = match &inner_body.kind {
                        ExprKind::Block { block, .. } => Some(block.as_ref()),
                        ExprKind::Async(ae) => Some(&ae.body),
                        _ => None,
                    } {
                        if let Some(t) = block.tail.as_deref() {
                            enclosing_block = Some(block);
                            inner_body = t;
                        } else {
                            break;
                        }
                    }
                    if let Some(cb) = enclosing_block
                        && let ExprKind::Path {
                            segs: tsegs,
                            args: __pa,
                        } = &inner_body.kind
                        && tsegs.len() == 1
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                    {
                        let tname = &tsegs[0];
                        if cb.stmts.iter().any(|s| {
                            matches!(
                                &s.kind,
                                StmtKind::Let(__ls)
                                    if matches!(__ls.as_ref(), LetStmt { pat, ty: None, init: Some(ini), .. } if super::ast_util::pat_binds_name(pat, tname)
                                        && (super::expr_needs_inference_hint(ini)
                                            || self.expr_has_unbound_generic_ret(ini))))
                        }) {
                            return true;
                        }
                    }
                    let mark = self.hint_env.len();
                    if cparams.len() == 1
                        && let Some(rty_raw) = self.quick_infer_expr_ty(receiver)
                    {
                        let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
                        if let TypeKind::Enum(et) = self.sema.types.get(rty).clone() {
                            let vname = if matches!(method.as_str(), "or_else" | "map_err") {
                                "Err"
                            } else {
                                "Some"
                            };
                            let payload = et
                                .variants
                                .iter()
                                .find(|v| {
                                    (v.name == vname || (vname == "Some" && v.name == "Ok"))
                                        && v.fields.len() == 1
                                })
                                .map(|v| v.fields[0].ty);
                            if let Some(pty) = payload {
                                self.push_pat_hint_bindings(&cparams[0].pat, pty, "");
                            }
                        }
                    }
                    let res = self.expr_has_unbound_generic_ret(inner_body);
                    self.hint_env.truncate(mark);
                    if res {
                        return true;
                    }
                }
                if args.iter().any(|a| {
                    matches!(
                        &a.kind,
                        ExprKind::Path { segs, args: __pa }
                            if segs.len() >= 2
                                && __pa.parent_ty_args().is_empty()
                                && __pa.ty_args().is_empty()
                                && (self.sema.resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id).is_some()
                                    || self.sema.resolve_trait_path(&segs[..segs.len() - 1], self.mod_id).is_some_and(|tid| {
                                        !self.sema.traits[tid.0 as usize].decl.generics.is_empty()
                                    }))
                    )
                }) {
                    return true;
                }
                let Some(rty) = self.quick_infer_expr_ty(receiver) else {
                    if let ExprKind::MethodCall(__mc) = &receiver.kind
                        && let MethodCallExpr {
                            receiver: r2,
                            method: m2,
                            ..
                        } = __mc.as_ref()
                        && let Some(r2_ty_raw) = self.quick_infer_expr_ty(r2)
                    {
                        let r2_ty = self.sema.types.deref_inner(r2_ty_raw).unwrap_or(r2_ty_raw);
                        if let Some((_, _, f2decl, _, f2mod, _)) = self
                            .sema
                            .find_generic_impl_method(r2_ty, m2)
                            .or_else(|| self.sema.find_trait_impl_method(r2_ty, m2, None))
                            && let Some(TypeExpr {
                                kind: TypeExprKind::ImplTrait(__it),
                                ..
                            }) = &f2decl.ret
                            && let ImplTraitTypeExpr { bounds, .. } = __it.as_ref()
                        {
                            for bp in bounds {
                                if let Some(btid) = self.sema.resolve_trait_path(bp, f2mod)
                                    && let Some(TraitItem::Fn(tf)) =
                                        self.sema.traits[btid.0 as usize].decl.items.iter().find(
                                            |it| matches!(it, TraitItem::Fn(f) if f.name == *method),
                                        )
                                    && fn_has_unbound_ret(tf)
                                {
                                    return true;
                                }
                            }
                        }
                    }
                    if method == "upcast" {
                        return true;
                    }
                    return self.expr_has_unbound_generic_ret(receiver);
                };
                let deref_tid = self.sema.core_trait_id("ops", "Deref");
                let mut cur = rty;
                for _ in 0..5 {
                    if let Some((_, _, fdecl, ..)) = self.sema.find_generic_impl_method(cur, method)
                    {
                        if fn_has_unbound_ret(&fdecl) {
                            return true;
                        }
                        if !fdecl.generics.is_empty()
                            && args.iter().any(|a| match &a.kind {
                                ExprKind::Closure { body, .. } => {
                                    self.expr_has_unbound_generic_ret(body)
                                }
                                _ => false,
                            })
                        {
                            return true;
                        }
                    }
                    self.sema.sync_traits_method_index();
                    let matching_traits: Vec<(TraitId, usize)> = self
                        .sema
                        .traits_by_method_name
                        .get(method)
                        .map(|entries| {
                            entries
                                .iter()
                                .filter_map(|&(ti, ii)| {
                                    if let TraitItem::Fn(f) = &self.sema.traits[ti].decl.items[ii]
                                        && f.params.len() == args.len() + 1
                                        && matches!(
                                            f.params.first(),
                                            Some(FnParam::SelfParam { .. })
                                        )
                                    {
                                        Some((TraitId(ti as u32), ii))
                                    } else {
                                        None
                                    }
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    let mut found_trait_m = None;
                    if !matching_traits.is_empty() {
                        let mut scope_mods: Vec<usize> = Vec::new();
                        let mut mcur = Some(self.mod_id);
                        while let Some(mid) = mcur {
                            scope_mods.push(mid);
                            mcur = self.sema.modules[mid].parent;
                        }
                        if let Some(pmid) = self.sema.prelude_mod_id {
                            scope_mods.push(pmid);
                        }
                        for mid in scope_mods {
                            let mod_traits = &self.sema.modules[mid].traits;
                            if mod_traits.is_empty() {
                                continue;
                            }
                            let mut in_scope: Vec<(TraitId, usize)> = matching_traits
                                .iter()
                                .copied()
                                .filter(|&(tid, _)| mod_traits.values().any(|&t| t == tid))
                                .collect();
                            if in_scope.len() > 1 {
                                in_scope.sort_unstable_by_key(|&(tid, _)| tid);
                                in_scope.dedup_by_key(|&mut (tid, _)| tid);
                            }
                            for (tid, ii) in in_scope {
                                let tr = &self.sema.traits[tid.0 as usize];
                                let TraitItem::Fn(tf) = &tr.decl.items[ii] else {
                                    continue;
                                };
                                let has_unbound_tr_ret = !tr.decl.generics.is_empty()
                                    && tf.ret.as_ref().is_some_and(|ret_te| {
                                        tr.decl.generics.iter().any(|gp| match gp {
                                            GenericParam::Const(__cp) => {
                                                let ConstGenericParam { name, .. } = __cp.as_ref();
                                                type_expr_mentions_ident(ret_te, name)
                                                    && !tf.params.iter().any(|p| match p {
                                                        FnParam::Typed { ty, .. } => {
                                                            type_expr_mentions_ident_directly(
                                                                ty, name,
                                                            )
                                                        }
                                                        FnParam::SelfParam { .. } => false,
                                                    })
                                            }
                                            GenericParam::Type(__tp) => {
                                                let TypeGenericParam { name, .. } = __tp.as_ref();
                                                type_expr_mentions_ident(ret_te, name)
                                                    && !tf.params.iter().any(|p| match p {
                                                        FnParam::Typed { ty, .. } => {
                                                            type_expr_mentions_ident_directly(
                                                                ty, name,
                                                            )
                                                        }
                                                        FnParam::SelfParam { .. } => false,
                                                    })
                                            }
                                        })
                                    });
                                let mut base_cur = cur;
                                while let Some(inner) = self.sema.types.deref_inner(base_cur) {
                                    base_cur = inner;
                                }
                                if has_unbound_tr_ret
                                    && self.sema.get_inherent_method(cur, method).is_none()
                                    && self.sema.find_generic_impl_method(cur, method).is_none()
                                    && self
                                        .sema
                                        .find_trait_impl_method(cur, method, Some(tid))
                                        .is_none()
                                    && (base_cur == cur
                                        || (self
                                            .sema
                                            .get_inherent_method(base_cur, method)
                                            .is_none()
                                            && self
                                                .sema
                                                .find_generic_impl_method(base_cur, method)
                                                .is_none()
                                            && self
                                                .sema
                                                .find_trait_impl_method(base_cur, method, Some(tid))
                                                .is_none()))
                                {
                                    return true;
                                }
                                if let Some(m) =
                                    self.sema.find_trait_impl_method(cur, method, Some(tid))
                                {
                                    found_trait_m = Some(m);
                                    break;
                                }
                            }
                            if found_trait_m.is_some() {
                                break;
                            }
                        }
                    }
                    let deref_has_in_scope = found_trait_m.is_none()
                        && self.sema.types.deref_inner(cur).is_some_and(|inner| {
                            let mut mcur = Some(self.mod_id);
                            while let Some(mid) = mcur {
                                let in_mod_tids: Vec<TraitId> = matching_traits
                                    .iter()
                                    .map(|&(tid, _)| tid)
                                    .filter(|tid| {
                                        self.sema.modules[mid].traits.values().any(|t| t == tid)
                                    })
                                    .collect();
                                if in_mod_tids.into_iter().any(|tid| {
                                    self.sema
                                        .find_trait_impl_method(inner, method, Some(tid))
                                        .is_some()
                                }) {
                                    return true;
                                }
                                mcur = self.sema.modules[mid].parent;
                            }
                            false
                        });
                    if found_trait_m.is_none() && !deref_has_in_scope {
                        found_trait_m = self.sema.find_trait_impl_method(cur, method, None);
                    }
                    if let Some((imp_idx, imp_subst, fdecl, ..)) = found_trait_m {
                        if fn_has_unbound_ret(&fdecl) {
                            return true;
                        }
                        if !fdecl.generics.is_empty()
                            && args.iter().any(|a| {
                                fn ends_in_diverging_async(e: &Expr) -> bool {
                                    match &e.kind {
                                        ExprKind::Block { block, .. } => block
                                            .tail
                                            .as_deref()
                                            .is_some_and(ends_in_diverging_async),
                                        ExprKind::Async(__ae) if let AsyncExpr {
                                            ret: None, body, ..
                                        } = __ae.as_ref() => {
                                            if let Some(t) = body.tail.as_deref() {
                                                matches!(t.kind, ExprKind::Loop { .. })
                                            } else {
                                                body.stmts.last().is_some_and(|st| matches!(
                                                    &st.kind,
                                                    StmtKind::Expr { expr, .. }
                                                        if matches!(expr.kind, ExprKind::Loop { .. })
                                                ))
                                            }
                                        }
                                        _ => false,
                                    }
                                }
                                ends_in_diverging_async(a)
                            })
                        {
                            return true;
                        }
                        if let Some(ref ret_te) = fdecl.ret
                            && self.sema.trait_impls[imp_idx]
                                .block
                                .generics
                                .iter()
                                .any(|gp| match gp {
                                    GenericParam::Type(__tp) => {
                                        let TypeGenericParam { name, .. } = __tp.as_ref();
                                        !imp_subst.types.contains_key(name)
                                            && type_expr_mentions_ident(ret_te, name)
                                    }
                                    GenericParam::Const(__cp) => {
                                        let ConstGenericParam { name, .. } = __cp.as_ref();
                                        !imp_subst.consts.contains_key(name)
                                            && type_expr_mentions_ident(ret_te, name)
                                    }
                                })
                        {
                            return true;
                        }
                        // Multiple impls of a generic trait on `cur` (e.g. `impl GetFeature<()>`,
                        // `impl GetFeature<Aes>`, `impl<A, B> GetFeature<(A, B)>` for `Values`)
                        // make the return type depend on the outer expected type.
                        if let Some(tid) = self.sema.trait_impls[imp_idx].trait_id
                            && !self.sema.traits[tid.0 as usize].decl.generics.is_empty()
                        {
                            self.sema.sync_trait_impl_index();
                            let cand_idxs = self
                                .sema
                                .trait_impls_by_trait
                                .get(&tid)
                                .cloned()
                                .unwrap_or_default();
                            let mut count = 0usize;
                            for i in cand_idxs {
                                let (rt, gens, tgt, imod) = {
                                    let imp = &self.sema.trait_impls[i];
                                    (
                                        imp.resolved_target,
                                        imp.block.generics.clone(),
                                        imp.block.target.clone(),
                                        imp.mod_id,
                                    )
                                };
                                let matches_cur = rt == Some(cur)
                                    || (rt.is_none()
                                        && self
                                            .sema
                                            .match_impl_target(&gens, &tgt, cur, imod)
                                            .is_some());
                                if matches_cur {
                                    count += 1;
                                    if count >= 2 {
                                        return true;
                                    }
                                }
                            }
                        }
                    }
                    if let TypeKind::Array { elem, .. } = *self.sema.types.get(cur) {
                        let sl = self.sema.types.intern_slice(elem);
                        if let Some((_, _, fdecl, ..)) =
                            self.sema.find_trait_impl_method(sl, method, None)
                            && fn_has_unbound_ret(&fdecl)
                        {
                            return true;
                        }
                    }
                    if let Some(inner) = self.sema.types.deref_inner(cur) {
                        cur = inner;
                    } else if let Some(dtid) = deref_tid
                        && let Some(target) =
                            self.sema.resolve_assoc_type(cur, Some(dtid), "Target")
                        && target != cur
                    {
                        cur = target;
                    } else {
                        break;
                    }
                }
                false
            }
            _ => false,
        }
    }

    /// Push bindings introduced by `let pat = scrutinee` chains (`a && let Some(b) = ...`)
    /// in an `if` or `while` condition into `self.hint_env`.
    pub(super) fn push_cond_let_bindings(&mut self, cond: &Expr, skip_name: &str) {
        match &cond.kind {
            ExprKind::Let { pat, scrutinee } => {
                if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                    self.push_pat_hint_bindings(pat, sty, skip_name);
                }
            }
            ExprKind::Binary {
                op: BinOpKind::LogAnd,
                lhs,
                rhs,
            } => {
                self.push_cond_let_bindings(lhs, skip_name);
                self.push_cond_let_bindings(rhs, skip_name);
            }
            _ => {}
        }
    }

    /// Infer the type of tuple field `var.field_idx` from usages inside `expr`
    /// (e.g. `h.1.max(s.1)`, `run.1 > cap`, `i += len.1`).
    fn scan_expr_for_field_hint(
        &mut self,
        var: &str,
        target_field: &FieldName,
        expr: &Expr,
    ) -> Option<TypeId> {
        let is_target_field = |e: &Expr| -> bool {
            let inner = match &e.kind {
                ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::Deref,
                    expr: i,
                } => i.as_ref(),
                _ => e,
            };
            matches!(
                &inner.kind,
                ExprKind::Field { base, field }
                    if is_var_path(base, var)
                        && match (field, target_field) {
                            (FieldName::Index(a), FieldName::Index(b)) => a == b,
                            (FieldName::Named(a), FieldName::Named(b)) => a == b,
                            _ => false,
                        }
            )
        };
        match &expr.kind {
            ExprKind::Binary { op, lhs, rhs } => {
                if matches!(
                    op,
                    BinOpKind::Add
                        | BinOpKind::Sub
                        | BinOpKind::Mul
                        | BinOpKind::Div
                        | BinOpKind::Rem
                        | BinOpKind::BitAnd
                        | BinOpKind::BitOr
                        | BinOpKind::BitXor
                        | BinOpKind::Eq
                        | BinOpKind::Ne
                        | BinOpKind::Lt
                        | BinOpKind::Le
                        | BinOpKind::Gt
                        | BinOpKind::Ge
                ) {
                    if is_target_field(lhs)
                        && let Some(rt) = self.quick_infer_expr_ty(rhs)
                    {
                        return Some(rt);
                    }
                    if is_target_field(rhs)
                        && let Some(lt) = self.quick_infer_expr_ty(lhs)
                    {
                        return Some(lt);
                    }
                }
                self.scan_expr_for_field_hint(var, target_field, lhs)
                    .or_else(|| self.scan_expr_for_field_hint(var, target_field, rhs))
            }
            ExprKind::Assign { lhs, rhs } | ExprKind::CompoundAssign { lhs, rhs, .. } => {
                if is_target_field(rhs)
                    && let Some(lt) = self.quick_infer_expr_ty(lhs)
                {
                    return Some(lt);
                }
                if is_target_field(lhs)
                    && let Some(rt) = self.quick_infer_expr_ty(rhs)
                {
                    return Some(rt);
                }
                self.scan_expr_for_field_hint(var, target_field, lhs)
                    .or_else(|| self.scan_expr_for_field_hint(var, target_field, rhs))
            }
            ExprKind::MethodCall(__mc) => {
                let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref();
                if is_target_field(receiver)
                    && args.len() == 1
                    && matches!(
                        method.as_str(),
                        "min"
                            | "max"
                            | "checked_add"
                            | "checked_sub"
                            | "checked_mul"
                            | "wrapping_add"
                            | "wrapping_sub"
                            | "saturating_add"
                            | "saturating_sub"
                    )
                    && let Some(at) = self.quick_infer_expr_ty(&args[0])
                {
                    return Some(at);
                }
                if let Some(ai) = args.iter().position(&is_target_field)
                    && let Some(rty_raw) = self.quick_infer_expr_ty(receiver)
                {
                    let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
                    if let Some(fid) = self.sema.get_inherent_method(rty, method) {
                        let sig = &self.sema.fn_sigs[fid.0 as usize];
                        if sig.self_param.is_some()
                            && let Some(&pt) = sig.params.get(ai + 1)
                        {
                            return Some(pt);
                        }
                    }
                }
                self.scan_expr_for_field_hint(var, target_field, receiver)
                    .or_else(|| {
                        args.iter()
                            .find_map(|a| self.scan_expr_for_field_hint(var, target_field, a))
                    })
            }
            ExprKind::Tuple(es) | ExprKind::Array(es) => es
                .iter()
                .find_map(|e| self.scan_expr_for_field_hint(var, target_field, e)),
            ExprKind::Range { start, end, .. } => start
                .as_deref()
                .and_then(|e| self.scan_expr_for_field_hint(var, target_field, e))
                .or_else(|| {
                    end.as_deref()
                        .and_then(|e| self.scan_expr_for_field_hint(var, target_field, e))
                }),
            ExprKind::StructLit(__sl) => {
                let StructLitExpr { fields, base, .. } = __sl.as_ref();
                fields
                    .iter()
                    .find_map(|(_, fe)| self.scan_expr_for_field_hint(var, target_field, fe))
                    .or_else(|| {
                        base.as_deref()
                            .and_then(|b| self.scan_expr_for_field_hint(var, target_field, b))
                    })
            }
            ExprKind::Closure { body, .. } => {
                self.scan_expr_for_field_hint(var, target_field, body)
            }
            ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => self
                .scan_stmts_for_field_hint(var, target_field, &block.stmts, block.tail.as_deref()),
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => self
                .scan_expr_for_field_hint(var, target_field, cond)
                .or_else(|| {
                    self.scan_stmts_for_field_hint(
                        var,
                        target_field,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                    )
                })
                .or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_for_field_hint(var, target_field, e))
                }),
            ExprKind::IfLet(__il) => {
                let IfLetExpr {
                    scrutinee,
                    then_blk,
                    else_expr,
                    ..
                } = __il.as_ref();
                self.scan_expr_for_field_hint(var, target_field, scrutinee)
                    .or_else(|| {
                        self.scan_stmts_for_field_hint(
                            var,
                            target_field,
                            &then_blk.stmts,
                            then_blk.tail.as_deref(),
                        )
                    })
                    .or_else(|| {
                        else_expr
                            .as_deref()
                            .and_then(|e| self.scan_expr_for_field_hint(var, target_field, e))
                    })
            }
            ExprKind::While(__wh) => {
                let WhileExpr { cond, body, .. } = __wh.as_ref();
                self.scan_expr_for_field_hint(var, target_field, cond)
                    .or_else(|| {
                        self.scan_stmts_for_field_hint(
                            var,
                            target_field,
                            &body.stmts,
                            body.tail.as_deref(),
                        )
                    })
            }
            ExprKind::For(__fe) => {
                let ForExpr {
                    pat, iter, body, ..
                } = __fe.as_ref();
                self.scan_expr_for_field_hint(var, target_field, iter)
                    .or_else(|| {
                        let mark = self.hint_env.len();
                        if let Some(elem_ty) = self.infer_for_iter_elem_ty(iter, false) {
                            self.push_pat_hint_bindings(pat, elem_ty, var);
                        }
                        let res = self.scan_stmts_for_field_hint(
                            var,
                            target_field,
                            &body.stmts,
                            body.tail.as_deref(),
                        );
                        self.hint_env.truncate(mark);
                        res
                    })
            }
            ExprKind::Match { scrutinee, arms } => self
                .scan_expr_for_field_hint(var, target_field, scrutinee)
                .or_else(|| {
                    arms.iter()
                        .find_map(|a| self.scan_expr_for_field_hint(var, target_field, &a.body))
                }),
            ExprKind::Call { callee, args } => {
                if let Some(ai) = args.iter().position(&is_target_field)
                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                {
                    if let Some(st_ty) =
                        self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                        && let TypeKind::Struct(st) = self.sema.types.get(st_ty)
                        && st.is_tuple
                        && let Some(fi) = st.fields.get(ai)
                    {
                        return Some(fi.ty);
                    }
                    if let Some((et_ty, vidx)) =
                        self.sema
                            .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                        && let TypeKind::Enum(et) = self.sema.types.get(et_ty)
                        && let Some(fi) = et.variants.get(vidx).and_then(|v| v.fields.get(ai))
                    {
                        return Some(fi.ty);
                    }
                    if let Some(fid) = self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty) {
                        let sig = &self.sema.fn_sigs[fid.0 as usize];
                        if let Some(&pt) = sig.params.get(ai) {
                            return Some(pt);
                        }
                    }
                    if segs.len() >= 2
                        && let Some(pty) = self.sema.resolve_type_path(
                            &segs[..segs.len() - 1],
                            self.mod_id,
                            self.self_ty,
                        )
                        && let Some(fid) = self.sema.get_inherent_method(pty, segs.last().unwrap())
                    {
                        let sig = &self.sema.fn_sigs[fid.0 as usize];
                        if sig.self_param.is_none()
                            && let Some(&pt) = sig.params.get(ai)
                        {
                            return Some(pt);
                        }
                    }
                }
                self.scan_expr_for_field_hint(var, target_field, callee)
                    .or_else(|| {
                        args.iter()
                            .find_map(|a| self.scan_expr_for_field_hint(var, target_field, a))
                    })
            }
            ExprKind::Unary { expr: inner, .. }
            | ExprKind::Cast { expr: inner, .. }
            | ExprKind::Try(inner)
            | ExprKind::Field { base: inner, .. } => {
                self.scan_expr_for_field_hint(var, target_field, inner)
            }
            ExprKind::Index { base, index } => self
                .scan_expr_for_field_hint(var, target_field, base)
                .or_else(|| self.scan_expr_for_field_hint(var, target_field, index)),
            _ => None,
        }
    }

    fn scan_stmts_for_field_hint(
        &mut self,
        var: &str,
        target_field: &FieldName,
        stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        let mark = self.hint_env.len();
        for (si, st) in stmts.iter().enumerate() {
            match &st.kind {
                StmtKind::Let(__ls) => {
                    let LetStmt { pat, ty, init, .. } = __ls.as_ref();
                    if let FieldName::Index(field_idx) = target_field
                        && let Some(ie) = init
                        && is_var_path(ie, var)
                        && let PatKind::Tuple {
                            elems,
                            rest_pos: None,
                        } = &pat.kind
                        && let Some(Pat {
                            kind:
                                PatKind::Ident {
                                    name: bname,
                                    subpat: None,
                                    ..
                                },
                            ..
                        }) = elems.get(*field_idx as usize)
                        && let Some(t) =
                            self.scan_stmts_for_var_hint(bname, &stmts[si + 1..], tail, None)
                    {
                        self.hint_env.truncate(mark);
                        return Some(t);
                    }
                    if let Some(ie) = init
                        && let Some(t) = self.scan_expr_for_field_hint(var, target_field, ie)
                    {
                        self.hint_env.truncate(mark);
                        return Some(t);
                    }
                    if pat_binds_name(pat, var) {
                        self.hint_env.truncate(mark);
                        return None;
                    }
                    let bind_ty = ty
                        .as_ref()
                        .filter(|te| !type_expr_has_infer(te))
                        .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok())
                        .or_else(|| init.as_ref().and_then(|ie| self.quick_infer_expr_ty(ie)));
                    if let Some(bt) = bind_ty {
                        self.push_pat_hint_bindings(pat, bt, var);
                    }
                }
                StmtKind::Expr { expr, .. } => {
                    if let Some(t) = self.scan_expr_for_field_hint(var, target_field, expr) {
                        self.hint_env.truncate(mark);
                        return Some(t);
                    }
                }
                StmtKind::Item(_) => {}
            }
        }
        let res = tail.and_then(|t| self.scan_expr_for_field_hint(var, target_field, t));
        self.hint_env.truncate(mark);
        res
    }

    pub(super) fn scan_expr_for_tuple_field_hint(
        &mut self,
        var: &str,
        field_idx: u32,
        expr: &Expr,
    ) -> Option<TypeId> {
        self.scan_expr_for_field_hint(var, &FieldName::Index(field_idx), expr)
    }

    pub(super) fn scan_stmts_for_tuple_field_hint(
        &mut self,
        var: &str,
        field_idx: u32,
        stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        self.scan_stmts_for_field_hint(var, &FieldName::Index(field_idx), stmts, tail)
    }

    pub(super) fn scan_stmts_for_named_field_hint(
        &mut self,
        var: &str,
        field_name: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        self.scan_stmts_for_field_hint(
            var,
            &FieldName::Named(String::from(field_name)),
            stmts,
            tail,
        )
    }

    pub(super) fn infer_partial_ty_from_struct_field_uses(
        &mut self,
        var_name: &str,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<(usize, TypeExpr)> {
        let mut tracked: Vec<(String, bool)> = vec![(String::from(var_name), false)];
        for st in rem_stmts {
            if let StmtKind::Let(__ls) = &st.kind
                && let LetStmt {
                    pat:
                        Pat {
                            kind:
                                PatKind::Ident {
                                    name: wname,
                                    subpat: None,
                                    ..
                                },
                            ..
                        },
                    init:
                        Some(Expr {
                            kind: ExprKind::Call { callee, args },
                            ..
                        }),
                    ..
                } = __ls.as_ref()
                && args.len() == 1
                && let ExprKind::Path { segs, .. } = &callee.kind
                && segs.last().map(String::as_str) == Some("Some")
                && is_var_path(&args[0], var_name)
            {
                tracked.push((wname.clone(), true));
            }
        }
        fn scan_expr(
            this: &BodyChecker<'_>,
            e: &Expr,
            tracked: &[(String, bool)],
        ) -> Option<(usize, TypeExpr)> {
            match &e.kind {
                ExprKind::StructLit(__sl) => {
                    let StructLitExpr { path, fields, .. } = __sl.as_ref();
                    for (fname, fval) in fields {
                        let matched = tracked
                            .iter()
                            .find(|(tn, _)| is_var_path(fval, tn))
                            .map(|(_, unwrap_opt)| *unwrap_opt)
                            .or_else(|| {
                                if let ExprKind::Call { callee, args } = &fval.kind
                                    && args.len() == 1
                                    && let ExprKind::Path { segs, .. } = &callee.kind
                                    && segs.last().map(String::as_str) == Some("Some")
                                    && tracked
                                        .iter()
                                        .any(|(tn, u)| !u && is_var_path(&args[0], tn))
                                {
                                    Some(true)
                                } else {
                                    None
                                }
                            });
                        if let Some(unwrap_opt) = matched
                            && let Some(raw_gid) =
                                this.sema.resolve_generic_type_path(path, this.mod_id)
                        {
                            let gid = this.unwrap_generic_type_alias(raw_gid);
                            let tpl = &this.sema.generic_types[gid.0 as usize];
                            if let GenericTypeKind::Struct(sd) = &tpl.kind
                                && let StructKind::Named(sfields) = &sd.kind
                                && let Some(sf) = sfields.iter().find(|sf| sf.name == *fname)
                            {
                                let fte = if unwrap_opt {
                                    if let TypeExprKind::Path {
                                        segs: osegs,
                                        args: oargs,
                                    } = &sf.ty.kind
                                        && osegs.last().map(String::as_str) == Some("Option")
                                        && let Some(GenericArg::Type(inner_te)) = oargs.first()
                                    {
                                        inner_te.clone()
                                    } else {
                                        return None;
                                    }
                                } else {
                                    sf.ty.clone()
                                };
                                return Some((tpl.mod_id, fte));
                            }
                        }
                    }
                    for (_, fval) in fields {
                        if let Some(r) = scan_expr(this, fval, tracked) {
                            return Some(r);
                        }
                    }
                    None
                }
                ExprKind::Call { callee, args } => scan_expr(this, callee, tracked)
                    .or_else(|| args.iter().find_map(|a| scan_expr(this, a, tracked))),
                ExprKind::MethodCall(__mc) => {
                    let MethodCallExpr { receiver, args, .. } = __mc.as_ref();
                    scan_expr(this, receiver, tracked)
                        .or_else(|| args.iter().find_map(|a| scan_expr(this, a, tracked)))
                }
                ExprKind::Block { block, .. } => {
                    scan_stmts(this, &block.stmts, block.tail.as_deref(), tracked)
                }
                ExprKind::If {
                    then_blk,
                    else_expr,
                    ..
                } => scan_stmts(this, &then_blk.stmts, then_blk.tail.as_deref(), tracked).or_else(
                    || {
                        else_expr
                            .as_deref()
                            .and_then(|ee| scan_expr(this, ee, tracked))
                    },
                ),
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        then_blk,
                        else_expr,
                        ..
                    } = __il.as_ref();
                    scan_stmts(this, &then_blk.stmts, then_blk.tail.as_deref(), tracked).or_else(
                        || {
                            else_expr
                                .as_deref()
                                .and_then(|ee| scan_expr(this, ee, tracked))
                        },
                    )
                }
                ExprKind::Return { value: Some(v) }
                | ExprKind::Unary { expr: v, .. }
                | ExprKind::Try(v) => scan_expr(this, v, tracked),
                ExprKind::Tuple(es) | ExprKind::Array(es) => {
                    es.iter().find_map(|x| scan_expr(this, x, tracked))
                }
                _ => None,
            }
        }
        fn scan_stmts(
            this: &BodyChecker<'_>,
            stmts: &[Stmt],
            tail: Option<&Expr>,
            tracked: &[(String, bool)],
        ) -> Option<(usize, TypeExpr)> {
            for st in stmts {
                match &st.kind {
                    StmtKind::Let(__ls) if let LetStmt { init: Some(ie), .. } = __ls.as_ref() => {
                        if let Some(r) = scan_expr(this, ie, tracked) {
                            return Some(r);
                        }
                    }
                    StmtKind::Expr { expr, .. } => {
                        if let Some(r) = scan_expr(this, expr, tracked) {
                            return Some(r);
                        }
                    }
                    _ => {}
                }
            }
            tail.and_then(|t| scan_expr(this, t, tracked))
        }
        scan_stmts(self, rem_stmts, tail, &tracked)
    }
}

fn cond_let_binds_name(cond: &Expr, name: &str) -> bool {
    match &cond.kind {
        ExprKind::Let { pat, .. } => pat_binds_name(pat, name),
        ExprKind::Binary {
            op: BinOpKind::LogAnd,
            lhs,
            rhs,
        } => cond_let_binds_name(lhs, name) || cond_let_binds_name(rhs, name),
        _ => false,
    }
}

pub(super) fn is_some_untyped_num(e: &Expr) -> bool {
    if let ExprKind::Call { callee, args } = &e.kind
        && args.len() == 1
        && let ExprKind::Path { segs, args: __pa } = &callee.kind
        && __pa.parent_ty_args().is_empty()
        && __pa.ty_args().is_empty()
        && segs.last().map(String::as_str) == Some("Some")
    {
        is_untyped_int_expr(&args[0]) || is_untyped_float_expr(&args[0])
    } else {
        false
    }
}
