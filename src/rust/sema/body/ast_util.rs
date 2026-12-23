//! Pure AST and `TypeExpr` query and rewriting utilities used during body checking.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::string::String;
use hashbrown::HashSet;

use crate::rust::ast::*;
use crate::rust::hir::*;
use crate::rust::types::*;

pub(super) fn is_bare_none_path(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Path { segs, args: __pa } => {
            let parent_ty_args = __pa.parent_ty_args();
            let ty_args = __pa.ty_args();
            parent_ty_args.is_empty()
                && (ty_args.is_empty()
                    || ty_args
                        .iter()
                        .any(|ga| matches!(ga, GenericArg::Type(te) if type_expr_has_infer(te))))
                && segs.last().map(String::as_str) == Some("None")
                && (segs.len() == 1
                    || segs[segs.len() - 2] == "Option"
                    || segs[segs.len() - 2].starts_with("__")
                    || matches!(
                        segs[segs.len() - 2].as_str(),
                        "prelude" | "v1" | "rust_2018" | "rust_2021" | "rust_2024"
                    ))
        }
        ExprKind::Block { block, .. } => {
            block.stmts.is_empty() && block.tail.as_deref().is_some_and(is_bare_none_path)
        }
        _ => false,
    }
}

pub(super) fn expr_contains_bare_none(e: &Expr) -> bool {
    if is_bare_none_path(e) {
        return true;
    }
    match &e.kind {
        ExprKind::Tuple(es) => es.iter().any(expr_contains_bare_none),
        ExprKind::Block { block, .. } => block.tail.as_deref().is_some_and(expr_contains_bare_none),
        _ => false,
    }
}

pub(super) fn expr_first_branch_has_bare_none(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::If { then_blk, .. } => then_blk
            .tail
            .as_deref()
            .is_some_and(expr_contains_bare_none),
        ExprKind::IfLet(__il) => {
            let IfLetExpr { then_blk, .. } = __il.as_ref();
            then_blk
                .tail
                .as_deref()
                .is_some_and(expr_contains_bare_none)
        }
        ExprKind::Block { block, .. } => block
            .tail
            .as_deref()
            .is_some_and(expr_first_branch_has_bare_none),
        _ => expr_contains_bare_none(e),
    }
}

pub(super) fn expr_contains_let(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Let { .. } => true,
        ExprKind::Binary { lhs, rhs, .. } => expr_contains_let(lhs) || expr_contains_let(rhs),
        ExprKind::Unary { expr, .. } => expr_contains_let(expr),
        _ => false,
    }
}

pub(super) fn is_untyped_int_expr(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::IntLit { suffix: None, .. } => true,
        ExprKind::Unary {
            op: UnaryOp::Neg | UnaryOp::Not,
            expr,
        } => is_untyped_int_expr(expr),
        ExprKind::Binary { op, lhs, rhs } => match op {
            BinOpKind::Shl | BinOpKind::Shr => is_untyped_int_expr(lhs),
            BinOpKind::Add
            | BinOpKind::Sub
            | BinOpKind::Mul
            | BinOpKind::Div
            | BinOpKind::Rem
            | BinOpKind::BitAnd
            | BinOpKind::BitOr
            | BinOpKind::BitXor => is_untyped_int_expr(lhs) && is_untyped_int_expr(rhs),
            _ => false,
        },
        ExprKind::Block { block, .. } => block.tail.as_deref().is_some_and(is_untyped_int_expr),
        ExprKind::If {
            then_blk,
            else_expr: Some(ee),
            ..
        } => {
            let then_int = then_blk.tail.as_deref().is_some_and(is_untyped_int_expr);
            let then_div = then_blk.tail.is_none() && block_diverges(then_blk);
            let else_int = is_untyped_int_expr(ee);
            let else_div = expr_diverges_simple(ee);
            (then_int || else_int) && (then_int || then_div) && (else_int || else_div)
        }
        ExprKind::Match { arms, .. } => {
            !arms.is_empty()
                && arms.iter().any(|a| is_untyped_int_expr(&a.body))
                && arms
                    .iter()
                    .all(|a| is_untyped_int_expr(&a.body) || expr_diverges_simple(&a.body))
        }
        ExprKind::MethodCall(__mc1)
            if let MethodCallExpr {
                receiver,
                method,
                ty_args,
                args,
            } = __mc1.as_ref()
                && ty_args.is_empty()
                && ((method == "unwrap_or"
                    && args.len() == 1
                    && is_untyped_int_expr(&args[0])
                    && matches!(
                    &receiver.kind,
                    ExprKind::MethodCall(__mc) if { let MethodCallExpr {
                        method: rm,
                        args: rargs,
                        ty_args: rta,
                        ..
                    } = __mc.as_ref(); rm == "map"
                        && rta.is_empty()
                        && rargs.len() == 1
                        && matches!(
                            &rargs[0].kind,
                            ExprKind::Closure {
                                body,
                                ret: None,
                                ..
                            } if is_untyped_int_expr(body) || expr_needs_inference_hint(body)
                        ) }))
                    || (method == "map_or"
                        && args.len() == 2
                        && is_untyped_int_expr(&args[0])
                        && matches!(
                            &args[1].kind,
                            ExprKind::Closure {
                                body,
                                ret: None,
                                ..
                            } if is_untyped_int_expr(body)
                        ))) =>
        {
            true
        }
        _ => false,
    }
}

fn block_diverges(block: &Block) -> bool {
    if let Some(t) = block.tail.as_deref() {
        return expr_diverges_simple(t);
    }
    block.stmts.last().is_some_and(|st| match &st.kind {
        StmtKind::Expr { expr, .. } => expr_diverges_simple(expr),
        _ => false,
    })
}

fn expr_diverges_simple(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Return { .. }
        | ExprKind::Break { .. }
        | ExprKind::Continue { .. }
        | ExprKind::Panic(_) => true,
        ExprKind::Block { block, .. } => block_diverges(block),
        ExprKind::If {
            then_blk,
            else_expr: Some(ee),
            ..
        } => block_diverges(then_blk) && expr_diverges_simple(ee),
        ExprKind::Match { arms, .. } => {
            !arms.is_empty() && arms.iter().all(|a| expr_diverges_simple(&a.body))
        }
        _ => false,
    }
}

pub(super) fn is_untyped_float_expr(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::FloatLit(__fl) if let FloatLitExpr { suffix: None, .. } = __fl.as_ref() => true,
        ExprKind::Unary {
            op: UnaryOp::Neg,
            expr,
        } => is_untyped_float_expr(expr),
        ExprKind::Binary {
            op: BinOpKind::Add | BinOpKind::Sub | BinOpKind::Mul | BinOpKind::Div | BinOpKind::Rem,
            lhs,
            rhs,
        } => is_untyped_float_expr(lhs) && is_untyped_float_expr(rhs),
        ExprKind::Block { block, .. } => block.tail.as_deref().is_some_and(is_untyped_float_expr),
        ExprKind::If {
            then_blk,
            else_expr: Some(ee),
            ..
        } => {
            let then_f = then_blk.tail.as_deref().is_some_and(is_untyped_float_expr);
            let then_div = then_blk.tail.is_none() && block_diverges(then_blk);
            let else_f = is_untyped_float_expr(ee);
            let else_div = expr_diverges_simple(ee);
            (then_f || else_f) && (then_f || then_div) && (else_f || else_div)
        }
        ExprKind::Match { arms, .. } => {
            !arms.is_empty()
                && arms.iter().any(|a| is_untyped_float_expr(&a.body))
                && arms
                    .iter()
                    .all(|a| is_untyped_float_expr(&a.body) || expr_diverges_simple(&a.body))
        }
        _ => false,
    }
}

pub(super) fn expr_is_closure_like(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Closure { .. } => true,
        ExprKind::Unary {
            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
            expr,
        } => expr_is_closure_like(expr),
        ExprKind::Block { block, .. } => block.tail.as_deref().is_some_and(expr_is_closure_like),
        _ => false,
    }
}

pub(super) fn expr_has_untyped_num_lit(e: &Expr) -> bool {
    if is_untyped_num_lit(e) || is_untyped_int_expr(e) {
        return true;
    }
    match &e.kind {
        ExprKind::Call { callee, args } => {
            if let ExprKind::Path { segs, args: __pa } = &callee.kind
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && segs
                    .last()
                    .is_some_and(|s| matches!(s.as_str(), "Some" | "Ok" | "Err"))
            {
                return args.iter().any(expr_has_untyped_num_lit);
            }
            false
        }
        ExprKind::Tuple(es) | ExprKind::Array(es) => es.iter().any(expr_has_untyped_num_lit),
        ExprKind::ArrayRepeat { value, .. } => expr_has_untyped_num_lit(value),
        ExprKind::Index { base, .. } => expr_has_untyped_num_lit(base),
        ExprKind::Match { arms, .. } => arms.iter().any(|a| expr_has_untyped_num_lit(&a.body)),
        ExprKind::If {
            then_blk,
            else_expr,
            ..
        } => {
            then_blk
                .tail
                .as_deref()
                .is_some_and(expr_has_untyped_num_lit)
                || else_expr.as_deref().is_some_and(expr_has_untyped_num_lit)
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
                .is_some_and(expr_has_untyped_num_lit)
                || else_expr.as_deref().is_some_and(expr_has_untyped_num_lit)
        }
        ExprKind::Range { start, end, .. } => {
            start.as_deref().is_some_and(expr_has_untyped_num_lit)
                || end.as_deref().is_some_and(expr_has_untyped_num_lit)
        }
        ExprKind::Unary {
            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::Neg | UnaryOp::Not,
            expr,
        } => expr_has_untyped_num_lit(expr),
        ExprKind::Block { block, .. } => {
            if block.tail.as_deref().is_some_and(expr_has_untyped_num_lit) {
                return true;
            }
            // Expanded `vec![0, 0]` / `vec![0; n]` blocks.
            if block.tail.as_deref().is_some_and(|t| {
                is_var_path(t, "__v") || is_var_path(t, "__vec_lit") || is_var_path(t, "__vec_buf")
            }) {
                return block.stmts.iter().any(|st| match &st.kind {
                    StmtKind::Let(__ls)
                        if let LetStmt {
                            pat:
                                Pat {
                                    kind: PatKind::Ident { name, .. },
                                    ..
                                },
                            init: Some(ie),
                            ..
                        } = __ls.as_ref()
                            && name == "__vec_val" =>
                    {
                        expr_has_untyped_num_lit(ie)
                    }
                    StmtKind::Expr {
                        expr:
                            Expr {
                                kind: ExprKind::If { then_blk, .. },
                                ..
                            },
                        ..
                    } => then_blk.stmts.iter().any(|ist| {
                        matches!(
                            &ist.kind,
                            StmtKind::Let(__ls) if matches!(__ls.as_ref(), LetStmt {
                                pat: Pat { kind: PatKind::Ident { name, .. }, .. },
                                init: Some(ie),
                                ..
                            } if name == "__vec_val" && expr_has_untyped_num_lit(ie)))
                    }),
                    StmtKind::Expr {
                        expr:
                            Expr {
                                kind: ExprKind::MethodCall(__mc),
                                ..
                            },
                        ..
                    } if let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref()
                        && method == "push"
                        && args.len() == 1
                        && (is_var_path(receiver, "__v") || is_var_path(receiver, "__vec_lit")) =>
                    {
                        expr_has_untyped_num_lit(&args[0])
                    }
                    _ => false,
                });
            }
            false
        }
        _ => false,
    }
}

pub(super) fn expr_needs_inference_hint(e: &Expr) -> bool {
    if is_untyped_int_expr(e) || is_untyped_float_expr(e) || is_bare_none_path(e) {
        return true;
    }
    if let ExprKind::Path { segs, args: __pa } = &e.kind
        && __pa.parent_ty_args().is_empty()
        && __pa.ty_args().is_empty()
        && segs.last().map(String::as_str) == Some("Pending")
        && (segs.len() == 1 || segs.get(segs.len() - 2).map(String::as_str) == Some("Poll"))
    {
        return true;
    }
    match &e.kind {
        ExprKind::Cast { ty, .. } if matches!(ty.kind, TypeExprKind::Infer) => true,
        ExprKind::Unary {
            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::Deref | UnaryOp::Neg | UnaryOp::Not,
            expr,
        } => expr_needs_inference_hint(expr),
        ExprKind::Index { base, index } if matches!(index.kind, ExprKind::Range { .. }) => {
            expr_needs_inference_hint(base)
        }
        ExprKind::Closure { body, .. } => expr_needs_inference_hint(body),
        ExprKind::Async(__ae) => { let AsyncExpr { body, .. } = __ae.as_ref();
            fn async_blk_needs_hint(b: &Block) -> bool {
                b.tail.as_deref().is_some_and(async_expr_needs_hint)
                    || b.stmts.iter().any(|s| match &s.kind {
                        StmtKind::Expr { expr, .. } => async_expr_needs_hint(expr),
                        StmtKind::Let(__ls) => { let LetStmt { init, else_blk, .. } = __ls.as_ref();
                            init.as_ref().is_some_and(async_expr_needs_hint)
                                || else_blk.as_ref().is_some_and(async_blk_needs_hint)
                        }
                        StmtKind::Item(_) => false,
                    })
            }
            fn async_expr_needs_hint(e: &Expr) -> bool {
                match &e.kind {
                    ExprKind::Return { value: Some(v) } => expr_needs_inference_hint(v),
                    ExprKind::Block { block, .. }
                    | ExprKind::Loop { body: block, .. } => async_blk_needs_hint(block),
                    ExprKind::While(__wh) => { let WhileExpr { body: block, .. } = __wh.as_ref(); async_blk_needs_hint(block) },
                    ExprKind::WhileLet(__wl) => { let WhileLetExpr { body: block, .. } = __wl.as_ref(); async_blk_needs_hint(block) },
                    ExprKind::For(__fe) => { let ForExpr { body: block, .. } = __fe.as_ref(); async_blk_needs_hint(block) },
                    ExprKind::If {
                        then_blk,
                        else_expr,
                        ..
                    } => {
                        async_blk_needs_hint(then_blk)
                            || else_expr.as_deref().is_some_and(async_expr_needs_hint)
                    }
                    ExprKind::IfLet(__il) => { let IfLetExpr {
                        then_blk,
                        else_expr,
                        ..
                    } = __il.as_ref(); async_blk_needs_hint(then_blk)
                            || else_expr.as_deref().is_some_and(async_expr_needs_hint) }
                    ExprKind::Match { arms, .. } => {
                        arms.iter().any(|a| async_expr_needs_hint(&a.body))
                    }
                    _ => expr_needs_inference_hint(e),
                }
            }
            async_blk_needs_hint(body)
        }
        ExprKind::ConstBlock(block) => block
            .tail
            .as_deref()
            .is_some_and(expr_needs_inference_hint),
        ExprKind::Array(es) => es.is_empty() || es.iter().any(expr_needs_inference_hint),
        ExprKind::Tuple(es) => es.iter().any(expr_needs_inference_hint),
        ExprKind::ArrayRepeat { value, .. } => {
            expr_needs_inference_hint(value)
                || matches!(
                    &value.kind,
                    ExprKind::Path { segs, args: __pa } if segs.len() >= 2 && __pa.parent_ty_args().is_empty()
                )
                || matches!(
                    &value.kind,
                    ExprKind::Call { callee, .. }
                        if matches!(
                            &callee.kind,
                            ExprKind::Path { segs, args: __pa }
                                if segs.len() >= 2 && __pa.parent_ty_args().is_empty() && __pa.ty_args().is_empty()
                        )
                )
        }
        ExprKind::If { .. } | ExprKind::IfLet(_) => {
            let (then_blk, else_expr) = match &e.kind {
                ExprKind::If {
                    then_blk,
                    else_expr,
                    ..
                } => (then_blk.as_ref(), else_expr),
                ExprKind::IfLet(il) => (&il.then_blk, &il.else_expr),
                _ => unreachable!(),
            };
            let blk_needs = |blk: &Block| -> bool {
                let Some(t) = blk.tail.as_deref() else {
                    return false;
                };
                if expr_needs_inference_hint(t) {
                    return true;
                }
                let local_var_needs_hint = |vname: &str| -> bool {
                    for st in blk.stmts.iter().rev() {
                        if let StmtKind::Let(__ls) = &st.kind && let LetStmt {
                            pat:
                                Pat {
                                    kind:
                                        PatKind::Ident {
                                            name, subpat: None, ..
                                        },
                                    ..
                                },
                            ty: None,
                            init: Some(ie),
                            ..
                        } = __ls.as_ref()
                            && name == vname
                        {
                            return expr_needs_inference_hint(ie);
                        }
                    }
                    false
                };
                if let ExprKind::Path { segs, args: __pa } = &t.kind
                    && segs.len() == 1
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                {
                    return local_var_needs_hint(&segs[0]);
                }
                if let ExprKind::Tuple(es) = &t.kind {
                    for e in es {
                        if let ExprKind::Path { segs, args: __pa } = &e.kind
                            && segs.len() == 1
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
                            && local_var_needs_hint(&segs[0])
                        {
                            return true;
                        }
                    }
                }
                false
            };
            blk_needs(then_blk) || else_expr.as_deref().is_some_and(expr_needs_inference_hint)
        }
        ExprKind::Match { scrutinee, arms } => {
            if expr_needs_inference_hint(scrutinee)
                && arms.iter().any(|a| {
                    matches!(
                        &a.pat.kind,
                        PatKind::TupleStruct(__ts)
                            if { let TupleStructPat { path, elems, .. } = __ts.as_ref(); elems.len() == 1
                                && matches!(path.last().map(String::as_str), Some("Some" | "Ok"))
                                && matches!(
                                    &elems[0].kind,
                                    PatKind::Ident { name, subpat: None, .. }
                                        if is_var_path(&a.body, name)
                                ) })
                })
            {
                return true;
            }
            let mut has_untyped_num_arm = false;
            let mut has_other_hint_arm = false;
            let mut has_concrete_cast_or_typed_lit = false;
            let is_concrete_ctor = |body: &Expr, vname: &str| {
                matches!(
                    &body.kind,
                    ExprKind::Call { callee, args }
                        if args.len() == 1
                            && matches!(
                                &callee.kind,
                                ExprKind::Path { segs, args: __pa }
                                    if __pa.parent_ty_args().is_empty()
                                        && __pa.ty_args().is_empty()
                                        && segs.last().map(String::as_str) == Some(vname)
                            )
                            && !expr_needs_inference_hint(&args[0])
                            && !expr_has_untyped_num_lit(&args[0])
                )
            };
            let has_concrete_some_arm = arms.iter().any(|a| is_concrete_ctor(&a.body, "Some"));
            let has_concrete_ok_and_err = arms.iter().any(|a| is_concrete_ctor(&a.body, "Ok"))
                && arms.iter().any(|a| is_concrete_ctor(&a.body, "Err"));
            fn arm_is_diverging(e: &Expr) -> bool {
                match &e.kind {
                    ExprKind::Return { .. }
                    | ExprKind::Break { value: None, .. }
                    | ExprKind::Continue { .. }
                    | ExprKind::Panic(_) => true,
                    ExprKind::Block { block, .. } => {
                        if let Some(t) = block.tail.as_deref() {
                            arm_is_diverging(t)
                        } else {
                            block.stmts.last().is_some_and(|st| match &st.kind {
                                StmtKind::Expr { expr, .. } => arm_is_diverging(expr),
                                _ => false,
                            })
                        }
                    }
                    _ => false,
                }
            }
            let scrut_needs_hint = expr_needs_inference_hint(scrutinee);
            let arm_uses_untyped_pat_var = |a: &MatchArm| -> bool {
                if scrut_needs_hint
                    && let PatKind::Ident {
                        name: pn,
                        subpat: None,
                        ..
                    } = &a.pat.kind
                {
                    expr_mentions_ident(&a.body, pn)
                        && !matches!(&a.body.kind, ExprKind::Cast { ty, .. } if !type_expr_has_infer(ty))
                } else {
                    false
                }
            };
            let has_concrete_arm = arms.iter().any(|a| {
                !arm_is_diverging(&a.body)
                    && !is_bare_none_path(&a.body)
                    && !is_untyped_int_expr(&a.body)
                    && !is_untyped_float_expr(&a.body)
                    && !expr_needs_inference_hint(&a.body)
                    && !arm_uses_untyped_pat_var(a)
            });
            if has_concrete_arm {
                return false;
            }
            for a in arms {
                if arm_is_diverging(&a.body) {
                    continue;
                }
                if let ExprKind::Path { segs, args: __pa } = &a.body.kind
                    && segs.len() == 1
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && pat_binds_name(&a.pat, &segs[0])
                {
                    continue;
                }
                if is_bare_none_path(&a.body) && has_concrete_some_arm {
                    continue;
                }
                if is_concrete_ctor(&a.body, "Some") {
                    continue;
                }
                if has_concrete_ok_and_err
                    && (is_concrete_ctor(&a.body, "Ok") || is_concrete_ctor(&a.body, "Err"))
                {
                    continue;
                }
                if is_untyped_int_expr(&a.body) || is_untyped_float_expr(&a.body) {
                    has_untyped_num_arm = true;
                } else if expr_needs_inference_hint(&a.body) {
                    has_other_hint_arm = true;
                } else if matches!(
                    &a.body.kind,
                    ExprKind::Cast { ty, .. } if !type_expr_has_infer(ty)
                ) || matches!(
                    &a.body.kind,
                    ExprKind::IntLit {
                        suffix: Some(_),
                        ..
                    }
                ) || matches!(
                    &a.body.kind,
                    ExprKind::FloatLit(fl) if fl.suffix.is_some()
                ) {
                    has_concrete_cast_or_typed_lit = true;
                }
            }
            has_other_hint_arm || (has_untyped_num_arm && !has_concrete_cast_or_typed_lit)
        }
        ExprKind::MethodCall(__mc) if let MethodCallExpr {
            receiver,
            method,
            ty_args,
            args,
            ..
        } = __mc.as_ref() && ((matches!(
            method.as_str(),
            "into"
                | "collect"
                | "collect_vec"
                | "try_into"
                | "parse"
                | "cast"
                | "as_chunks"
                | "as_chunks_mut"
                | "as_rchunks"
                | "as_rchunks_mut"
                | "last_chunk"
                | "first_chunk"
                | "last_chunk_mut"
                | "first_chunk_mut"
                | "split_first_chunk"
                | "split_first_chunk_mut"
                | "split_last_chunk"
                | "split_last_chunk_mut"
                | "sum"
                | "product"
                | "finish"
        ) && ty_args.is_empty()
            && args.is_empty())
            || (method == "partition" && ty_args.is_empty() && args.len() == 1)
            || (method == "collect"
                && args.is_empty()
                && ty_args.iter().any(|ga| {
                    matches!(
                        ga,
                        GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::Path { args: pa, .. },
                            ..
                        }) if (pa.len() >= 2
                            || pa.iter().any(|a| {
                                matches!(
                                    a,
                                    GenericArg::Type(TypeExpr {
                                        kind: TypeExprKind::Array(_, _),
                                        ..
                                    })
                                )
                            }))
                            && pa.iter().any(|a| matches!(a, GenericArg::Type(t) if type_expr_has_infer(t)))
                    )
                }))
            || (method == "collect"
                && args.is_empty()
                && expr_needs_inference_hint(receiver)
                && ty_args
                    .iter()
                    .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t))))
            || (method != "collect"
                && ty_args
                    .iter()
                    .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t))))
            || (matches!(method.as_str(), "iter" | "iter_mut" | "into_iter")
                && args.is_empty()
                && matches!(&receiver.kind, ExprKind::Array(es) if es.is_empty()))
            || (matches!(method.as_str(), "map" | "then")
                && args.len() == 1
                && matches!(
                    &args[0].kind,
                    ExprKind::Closure { body, .. } if expr_needs_inference_hint(body)
                ))
            || (method == "map_or"
                && args.len() == 2
                && (expr_needs_inference_hint(&args[0])
                    || expr_has_untyped_num_lit(&args[0])))
            || (matches!(
                method.as_str(),
                "unwrap"
                    | "expect"
                    | "ok"
                    | "unwrap_or"
                    | "unwrap_or_default"
                    | "map_err"
                    | "ok_or"
                    | "ok_or_else"
                    | "and_then"
                    | "or_else"
                    | "transpose"
                    | "into_boxed_slice"
                    | "into_iter"
                    | "as_slice"
                    | "as_mut_slice"
                    | "parse2"
            ) && (expr_needs_inference_hint(receiver)
                || (matches!(method.as_str(), "map_err" | "and_then" | "or_else")
                    && args.iter().any(|a| {
                        matches!(
                            &a.kind,
                            ExprKind::Path { segs, args: __pa } if __pa.parent_ty_args().is_empty()
                                && __pa.ty_args().is_empty()
                                && matches!(segs.last().map(String::as_str), Some("into" | "from"))
                        ) || matches!(
                            &a.kind,
                            ExprKind::Closure { body, .. } if expr_needs_inference_hint(body)
                        )
                    }))))
            || (matches!(
                method.as_str(),
                "map"
                    | "zip"
                    | "chain"
                    | "filter"
                    | "take"
                    | "skip"
                    | "rev"
                    | "enumerate"
                    | "cycle"
                    | "peekable"
                    | "fuse"
            ) && (expr_needs_inference_hint(receiver)
                || args.iter().any(expr_needs_inference_hint)))
            || (ty_args.is_empty()
                && !matches!(
                    method.as_str(),
                    "get"
                        | "get_mut"
                        | "get_unchecked"
                        | "get_unchecked_mut"
                        | "nth"
                        | "skip"
                        | "take"
                        | "step_by"
                        | "split_at"
                        | "split_at_mut"
                        | "chunks"
                        | "chunks_mut"
                        | "chunks_exact"
                        | "chunks_exact_mut"
                        | "windows"
                        | "rotate_left"
                        | "rotate_right"
                        | "truncate"
                        | "reserve"
                        | "reserve_exact"
                        | "shrink_to"
                        | "split_off"
                        | "remove"
                        | "swap_remove"
                        | "checked_add"
                        | "checked_sub"
                        | "checked_mul"
                        | "checked_div"
                        | "saturating_add"
                        | "saturating_sub"
                        | "wrapping_add"
                        | "wrapping_sub"
                        | "div_ceil"
                        | "next_multiple_of"
                )
                && !(method == "unwrap_or"
                    && args.len() == 1
                    && is_bare_none_path(&args[0])
                    && !expr_needs_inference_hint(receiver))
                && args.iter().any(expr_needs_inference_hint))) =>
        {
            true
        }
        ExprKind::Index { base, .. } | ExprKind::Field { base, .. } => {
            expr_needs_inference_hint(base)
        }
        ExprKind::Try(inner) => expr_needs_inference_hint(inner),
        ExprKind::Cast { ty, .. } => type_expr_has_infer(ty),
        ExprKind::Call { callee, args } => {
            if let ExprKind::QualifiedPath(__qe) = &callee.kind && let QualifiedPathExpr {
                self_ty,
                trait_path: None,
                ..
            } = __qe.as_ref()
                && type_expr_has_infer(self_ty)
            {
                return true;
            }
            if let ExprKind::Path { segs, args: __pa } = &callee.kind
            { let parent_ty_args = __pa.parent_ty_args(); let ty_args = __pa.ty_args();
                let has_infer_arg = parent_ty_args
                    .iter()
                    .chain(ty_args.iter())
                    .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t)));
                if has_infer_arg {
                    return true;
                }
                if parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && segs.last().is_some_and(|s| match s.as_str() {
                        "Ok" | "Err" | "default" | "zero" | "one" | "null" | "null_mut"
                        | "zeroed" | "conjure_zst" | "transmute" | "uninit" | "try_into"
                        | "into" => true,
                        "try_from" | "from" => matches!(
                            segs.len()
                                .checked_sub(2)
                                .and_then(|i| segs.get(i))
                                .map(String::as_str),
                            Some("From" | "TryFrom")
                        ),
                        "new" | "with_capacity" | "with_hasher" | "with_capacity_and_hasher" => !matches!(
                            segs.len()
                                .checked_sub(2)
                                .and_then(|i| segs.get(i))
                                .map(String::as_str),
                            Some("String" | "Path" | "PathBuf" | "OsString" | "CString")
                        ),
                        _ => false,
                    })
                {
                    return true;
                }
            }
            if let ExprKind::Path { segs, args: __pa } = &callee.kind
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && segs.last().map(String::as_str) == Some("Some")
                && args.len() == 1
                && matches!(args[0].kind, ExprKind::Tuple(_))
                && expr_has_untyped_num_lit(&args[0])
            {
                return true;
            }
            args.iter().any(expr_needs_inference_hint)
        }
        ExprKind::Path { segs, args: __pa } => { let parent_ty_args = __pa.parent_ty_args(); let ty_args = __pa.ty_args();
            parent_ty_args
                .iter()
                .chain(ty_args.iter())
                .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t)))
                || (parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && (segs.last().is_some_and(|s| {
                        s.chars().next().is_some_and(|c| c.is_ascii_uppercase())
                            && s.bytes().any(|b| b.is_ascii_lowercase())
                    }) || (segs.len() >= 2
                        && segs[segs.len() - 2]
                            .chars()
                            .next()
                            .is_some_and(|c| c.is_ascii_uppercase())
                        && matches!(
                            segs.last().map(String::as_str),
                            Some("from" | "try_from" | "into" | "try_into" | "default" | "new")
                        ))))
        }
        ExprKind::Block { label, block, .. } => {
            if let Some(lbl) = label {
                fn has_concrete_labeled_break(e: &Expr, lbl: &str) -> bool {
                    match &e.kind {
                        ExprKind::Break {
                            label: Some(bl),
                            value: Some(v),
                        } if bl == lbl => !expr_needs_inference_hint(v),
                        ExprKind::Block { block, .. } => {
                            block_has_concrete_labeled_break(block, lbl)
                        }
                        ExprKind::If {
                            then_blk,
                            else_expr,
                            ..
                        } => {
                            block_has_concrete_labeled_break(then_blk, lbl)
                                || else_expr
                                    .as_deref()
                                    .is_some_and(|ee| has_concrete_labeled_break(ee, lbl))
                        }
                        ExprKind::IfLet(__il) => { let IfLetExpr {
                            then_blk,
                            else_expr,
                            ..
                        } = __il.as_ref(); block_has_concrete_labeled_break(then_blk, lbl)
                                || else_expr
                                    .as_deref()
                                    .is_some_and(|ee| has_concrete_labeled_break(ee, lbl)) }
                        ExprKind::Match { arms, .. } => arms
                            .iter()
                            .any(|a| has_concrete_labeled_break(&a.body, lbl)),
                        ExprKind::Loop { body, .. } => block_has_concrete_labeled_break(body, lbl),
                        ExprKind::While(__wh) => { let WhileExpr { body, .. } = __wh.as_ref(); block_has_concrete_labeled_break(body, lbl) },
                        ExprKind::WhileLet(__wl) => { let WhileLetExpr { body, .. } = __wl.as_ref(); block_has_concrete_labeled_break(body, lbl) },
                        ExprKind::For(__fe) => { let ForExpr { body, .. } = __fe.as_ref(); block_has_concrete_labeled_break(body, lbl) },
                        _ => false,
                    }
                }
                fn block_has_concrete_labeled_break(block: &Block, lbl: &str) -> bool {
                    block.stmts.iter().any(|st| match &st.kind {
                        StmtKind::Expr { expr, .. } => has_concrete_labeled_break(expr, lbl),
                        StmtKind::Let(__ls) if let LetStmt {
                            init: Some(ie),
                            else_blk,
                            ..
                        } = __ls.as_ref() => {
                            has_concrete_labeled_break(ie, lbl)
                                || else_blk
                                    .as_ref()
                                    .is_some_and(|eb| block_has_concrete_labeled_break(eb, lbl))
                        }
                        _ => false,
                    }) || block
                        .tail
                        .as_deref()
                        .is_some_and(|t| has_concrete_labeled_break(t, lbl))
                }
                if block_has_concrete_labeled_break(block, lbl) {
                    return false;
                }
            }
            block.tail.as_deref().is_some_and(|t| {
                is_var_path(t, "__v")
                    || is_var_path(t, "__vec_lit")
                    || is_var_path(t, "__vec_buf")
                    || expr_needs_inference_hint(t)
                    || (if let ExprKind::Path { segs, args: __pa } = &t.kind
                        && segs.len() == 1
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                    {
                        let vname = &segs[0];
                        block.stmts.iter().any(|st| {
                            matches!(
                                &st.kind,
                                StmtKind::Let(__ls) if matches!(__ls.as_ref(), LetStmt {
                                    pat: Pat { kind: PatKind::Ident { name, .. }, .. },
                                    ty: None,
                                    init: Some(ie),
                                    ..
                                } if name == vname && expr_needs_inference_hint(ie)))
                        })
                    } else if let ExprKind::Tuple(es) = &t.kind {
                        es.iter().any(|e| {
                            if let ExprKind::Path { segs, args: __pa } = &e.kind
                                && segs.len() == 1
                                && __pa.parent_ty_args().is_empty()
                                && __pa.ty_args().is_empty()
                            {
                                let vname = &segs[0];
                                block.stmts.iter().any(|st| {
                                    matches!(
                                        &st.kind,
                                        StmtKind::Let(__ls) if matches!(__ls.as_ref(), LetStmt {
                                            pat: Pat { kind: PatKind::Ident { name, .. }, .. },
                                            ty: None,
                                            init: Some(ie),
                                            ..
                                        } if name == vname && expr_needs_inference_hint(ie)))
                                })
                            } else {
                                false
                            }
                        })
                    } else {
                        false
                    })
            })
        }
        ExprKind::StructLit(__sl) => { let StructLitExpr { fields, .. } = __sl.as_ref();
            fields.iter().any(|(_, e)| expr_needs_inference_hint(e))
        }
        ExprKind::Range { start, end, .. } => {
            start.as_deref().is_some_and(expr_needs_inference_hint)
                || end.as_deref().is_some_and(expr_needs_inference_hint)
        }
        ExprKind::Loop { body, .. } => {
            fn collect_loop_breaks(e: &Expr, any: &mut bool, all_hint: &mut bool) {
                match &e.kind {
                    ExprKind::Break { value: Some(v), .. } => {
                        *any = true;
                        if !expr_needs_inference_hint(v) {
                            *all_hint = false;
                        }
                    }
                    ExprKind::Block { block, .. } => {
                        collect_block_breaks(block, any, all_hint);
                    }
                    ExprKind::If {
                        then_blk,
                        else_expr,
                        ..
                    } => {
                        collect_block_breaks(then_blk, any, all_hint);
                        if let Some(ee) = else_expr.as_deref() {
                            collect_loop_breaks(ee, any, all_hint);
                        }
                    }
                    ExprKind::IfLet(__il) => { let IfLetExpr {
                        then_blk,
                        else_expr,
                        ..
                    } = __il.as_ref(); collect_block_breaks(then_blk, any, all_hint);
                        if let Some(ee) = else_expr.as_deref() {
                            collect_loop_breaks(ee, any, all_hint);
                        } }
                    ExprKind::Match { arms, .. } => {
                        for a in arms {
                            collect_loop_breaks(&a.body, any, all_hint);
                        }
                    }
                    _ => {}
                }
            }
            fn collect_block_breaks(b: &Block, any: &mut bool, all_hint: &mut bool) {
                for s in &b.stmts {
                    match &s.kind {
                        StmtKind::Expr { expr, .. } => collect_loop_breaks(expr, any, all_hint),
                        StmtKind::Let(__ls) => { let LetStmt { init, else_blk, .. } = __ls.as_ref();
                            if let Some(ie) = init.as_ref() {
                                collect_loop_breaks(ie, any, all_hint);
                            }
                            if let Some(eb) = else_blk.as_ref() {
                                collect_block_breaks(eb, any, all_hint);
                            }
                        }
                        StmtKind::Item(_) => {}
                    }
                }
                if let Some(t) = b.tail.as_deref() {
                    collect_loop_breaks(t, any, all_hint);
                }
            }
            let mut any = false;
            let mut all_hint = true;
            collect_block_breaks(body, &mut any, &mut all_hint);
            any && all_hint
        }
        ExprKind::Binary {
            op:
                BinOpKind::Add
                | BinOpKind::Sub
                | BinOpKind::Mul
                | BinOpKind::Div
                | BinOpKind::Rem
                | BinOpKind::BitAnd
                | BinOpKind::BitOr
                | BinOpKind::BitXor,
            lhs,
            rhs,
        } => expr_needs_inference_hint(lhs) && expr_needs_inference_hint(rhs),
        _ => false,
    }
}

pub(super) fn is_cheap_hir_place(e: &HirExpr) -> bool {
    match &e.kind {
        HirExprKind::Local(_) | HirExprKind::Global(_) => true,
        HirExprKind::Field { base, .. } | HirExprKind::UnionField { base, .. } => {
            is_cheap_hir_place(base)
        }
        HirExprKind::Unary {
            op: UnaryOp::Deref,
            expr,
        } => is_cheap_hir_place(expr),
        _ => false,
    }
}

pub(super) fn is_dotdot_expr(e: &Expr) -> bool {
    matches!(
        e.kind,
        ExprKind::Range {
            start: None,
            end: None,
            inclusive: false,
        }
    )
}

pub(in crate::rust::sema) fn type_expr_has_infer(te: &TypeExpr) -> bool {
    match &te.kind {
        TypeExprKind::Infer => true,
        TypeExprKind::Ref { inner, .. }
        | TypeExprKind::Ptr { inner, .. }
        | TypeExprKind::Slice(inner) => type_expr_has_infer(inner),
        TypeExprKind::Array(el, len_e) => {
            type_expr_has_infer(el)
                || matches!(len_e.kind, ExprKind::Path { ref segs, .. } if segs.as_slice() == ["_"])
        }
        TypeExprKind::Tuple(es) => es.iter().any(type_expr_has_infer),
        TypeExprKind::Path { args, .. } => args.iter().any(|a| match a {
            GenericArg::Type(t) => type_expr_has_infer(t),
            GenericArg::Const(_) => false,
        }),
        TypeExprKind::FnPtr(__fp) => {
            let FnPtrTypeExpr { params, ret, .. } = __fp.as_ref();
            params.iter().any(type_expr_has_infer)
                || ret.as_deref().is_some_and(type_expr_has_infer)
        }
        TypeExprKind::DynTrait(__dt) => {
            let DynTraitTypeExpr {
                args,
                assoc_bindings,
                fn_bound,
                ..
            } = __dt.as_ref();
            args.iter().any(|a| match a {
                GenericArg::Type(t) => type_expr_has_infer(t),
                GenericArg::Const(_) => false,
            }) || assoc_bindings.iter().any(|(_, t)| type_expr_has_infer(t))
                || fn_bound.as_ref().is_some_and(|fb| {
                    fb.params.iter().any(type_expr_has_infer)
                        || fb.ret.as_deref().is_some_and(type_expr_has_infer)
                })
        }
        _ => false,
    }
}

pub(in crate::rust::sema) fn expr_mentions_ident(expr: &Expr, name: &str) -> bool {
    match &expr.kind {
        ExprKind::Path { segs, .. } => segs.first().is_some_and(|s| s == name),
        ExprKind::Unary { expr: inner, .. }
        | ExprKind::Cast { expr: inner, .. }
        | ExprKind::Field { base: inner, .. }
        | ExprKind::Try(inner)
        | ExprKind::Let {
            scrutinee: inner, ..
        }
        | ExprKind::Return { value: Some(inner) }
        | ExprKind::Break {
            value: Some(inner), ..
        } => expr_mentions_ident(inner, name),
        ExprKind::Binary { lhs, rhs, .. }
        | ExprKind::Assign { lhs, rhs }
        | ExprKind::CompoundAssign { lhs, rhs, .. } => {
            expr_mentions_ident(lhs, name) || expr_mentions_ident(rhs, name)
        }
        ExprKind::AssertEq(__aq) => {
            let AssertEqExpr { lhs, rhs, .. } = __aq.as_ref();
            expr_mentions_ident(lhs, name) || expr_mentions_ident(rhs, name)
        }
        ExprKind::Call { callee, args } => {
            expr_mentions_ident(callee, name) || args.iter().any(|a| expr_mentions_ident(a, name))
        }
        ExprKind::MethodCall(__mc) => {
            let MethodCallExpr { receiver, args, .. } = __mc.as_ref();
            expr_mentions_ident(receiver, name) || args.iter().any(|a| expr_mentions_ident(a, name))
        }
        ExprKind::Index { base, index } => {
            expr_mentions_ident(base, name) || expr_mentions_ident(index, name)
        }
        ExprKind::Range { start, end, .. } => {
            start
                .as_deref()
                .is_some_and(|s| expr_mentions_ident(s, name))
                || end.as_deref().is_some_and(|e| expr_mentions_ident(e, name))
        }
        ExprKind::Tuple(es) | ExprKind::Array(es) => {
            es.iter().any(|e| expr_mentions_ident(e, name))
        }
        ExprKind::ArrayRepeat { value, count } => {
            expr_mentions_ident(value, name) || expr_mentions_ident(count, name)
        }
        ExprKind::StructLit(__sl) => {
            let StructLitExpr { fields, base, .. } = __sl.as_ref();
            fields.iter().any(|(_, e)| expr_mentions_ident(e, name))
                || base
                    .as_deref()
                    .is_some_and(|b| expr_mentions_ident(b, name))
        }
        ExprKind::Closure { params, body, .. } => {
            !params.iter().any(|p| pat_binds_name(&p.pat, name)) && expr_mentions_ident(body, name)
        }
        ExprKind::Block { block, .. }
        | ExprKind::Loop { body: block, .. }
        | ExprKind::ConstBlock(block) => block_mentions_ident(block, name),
        ExprKind::Async(__ae) => {
            let AsyncExpr { body: block, .. } = __ae.as_ref();
            block_mentions_ident(block, name)
        }
        ExprKind::If {
            cond,
            then_blk,
            else_expr,
        } => {
            expr_mentions_ident(cond, name)
                || block_mentions_ident(then_blk, name)
                || else_expr
                    .as_deref()
                    .is_some_and(|e| expr_mentions_ident(e, name))
        }
        ExprKind::IfLet(__il) => {
            let IfLetExpr {
                pat,
                scrutinee,
                then_blk,
                else_expr,
            } = __il.as_ref();
            expr_mentions_ident(scrutinee, name)
                || (!pat_binds_name(pat, name) && block_mentions_ident(then_blk, name))
                || else_expr
                    .as_deref()
                    .is_some_and(|e| expr_mentions_ident(e, name))
        }
        ExprKind::While(__wh) => {
            let WhileExpr { cond, body, .. } = __wh.as_ref();
            expr_mentions_ident(cond, name) || block_mentions_ident(body, name)
        }
        ExprKind::WhileLet(__wl) => {
            let WhileLetExpr {
                pat,
                scrutinee,
                body,
                ..
            } = __wl.as_ref();
            expr_mentions_ident(scrutinee, name)
                || (!pat_binds_name(pat, name) && block_mentions_ident(body, name))
        }
        ExprKind::For(__fe) => {
            let ForExpr {
                pat, iter, body, ..
            } = __fe.as_ref();
            expr_mentions_ident(iter, name)
                || (!pat_binds_name(pat, name) && block_mentions_ident(body, name))
        }
        ExprKind::Match { scrutinee, arms } => {
            expr_mentions_ident(scrutinee, name)
                || arms.iter().any(|a| {
                    !pat_binds_name(&a.pat, name)
                        && (a
                            .guard
                            .as_ref()
                            .is_some_and(|g| expr_mentions_ident(g, name))
                            || expr_mentions_ident(&a.body, name))
                })
        }
        ExprKind::FormatPrint(__fp) => {
            let FormatPrintExpr { args, .. } = __fp.as_ref();
            args.iter().any(|a| expr_mentions_ident(a, name))
        }
        ExprKind::Panic(__pe) => {
            let PanicExpr { args, .. } = __pe.as_ref();
            args.iter().any(|a| expr_mentions_ident(a, name))
        }
        ExprKind::FormatWrite(__fw) => {
            let FormatWriteExpr { target, args, .. } = __fw.as_ref();
            expr_mentions_ident(target, name) || args.iter().any(|a| expr_mentions_ident(a, name))
        }
        _ => false,
    }
}

pub(super) fn stmt_mentions_ident(st: &Stmt, name: &str) -> bool {
    match &st.kind {
        StmtKind::Let(__ls) => {
            let LetStmt { init, else_blk, .. } = __ls.as_ref();
            init.as_ref().is_some_and(|e| expr_mentions_ident(e, name))
                || else_blk
                    .as_ref()
                    .is_some_and(|b| block_mentions_ident(b, name))
        }
        StmtKind::Expr { expr, .. } => expr_mentions_ident(expr, name),
        StmtKind::Item(_) => false,
    }
}

pub(super) fn stmts_mention_both(stmts: &[Stmt], tail: Option<&Expr>, a: &str, b: &str) -> bool {
    for st in stmts {
        if stmt_mentions_ident(st, a) && stmt_mentions_ident(st, b) {
            return true;
        }
        if matches!(&st.kind, StmtKind::Let(__ls) if { let LetStmt { pat, .. } = __ls.as_ref(); pat_binds_name(pat, a) || pat_binds_name(pat, b) })
        {
            return false;
        }
    }
    tail.is_some_and(|te| expr_mentions_ident(te, a) && expr_mentions_ident(te, b))
}

pub(super) fn collect_expr_idents<'a>(expr: &'a Expr, out: &mut HashSet<&'a str>) {
    match &expr.kind {
        ExprKind::Path { segs, .. } => {
            if let Some(first) = segs.first() {
                out.insert(first.as_str());
            }
        }
        ExprKind::Unary { expr: inner, .. }
        | ExprKind::Cast { expr: inner, .. }
        | ExprKind::Field { base: inner, .. }
        | ExprKind::Try(inner)
        | ExprKind::Let {
            scrutinee: inner, ..
        }
        | ExprKind::Return { value: Some(inner) }
        | ExprKind::Break {
            value: Some(inner), ..
        } => collect_expr_idents(inner, out),
        ExprKind::Binary { lhs, rhs, .. }
        | ExprKind::Assign { lhs, rhs }
        | ExprKind::CompoundAssign { lhs, rhs, .. } => {
            collect_expr_idents(lhs, out);
            collect_expr_idents(rhs, out);
        }
        ExprKind::AssertEq(__aq) => {
            let AssertEqExpr { lhs, rhs, .. } = __aq.as_ref();
            collect_expr_idents(lhs, out);
            collect_expr_idents(rhs, out);
        }
        ExprKind::Call { callee, args } => {
            collect_expr_idents(callee, out);
            for a in args {
                collect_expr_idents(a, out);
            }
        }
        ExprKind::MethodCall(__mc) => {
            let MethodCallExpr { receiver, args, .. } = __mc.as_ref();
            collect_expr_idents(receiver, out);
            for a in args {
                collect_expr_idents(a, out);
            }
        }
        ExprKind::Index { base, index } => {
            collect_expr_idents(base, out);
            collect_expr_idents(index, out);
        }
        ExprKind::Range { start, end, .. } => {
            if let Some(s) = start.as_deref() {
                collect_expr_idents(s, out);
            }
            if let Some(e) = end.as_deref() {
                collect_expr_idents(e, out);
            }
        }
        ExprKind::Tuple(es) | ExprKind::Array(es) => {
            for e in es {
                collect_expr_idents(e, out);
            }
        }
        ExprKind::ArrayRepeat { value, count } => {
            collect_expr_idents(value, out);
            collect_expr_idents(count, out);
        }
        ExprKind::StructLit(__sl) => {
            let StructLitExpr { fields, base, .. } = __sl.as_ref();
            for (_, e) in fields {
                collect_expr_idents(e, out);
            }
            if let Some(b) = base.as_deref() {
                collect_expr_idents(b, out);
            }
        }
        ExprKind::Closure { body, .. } => collect_expr_idents(body, out),
        ExprKind::Block { block, .. }
        | ExprKind::Loop { body: block, .. }
        | ExprKind::ConstBlock(block) => collect_block_idents(block, out),
        ExprKind::Async(__ae) => {
            let AsyncExpr { body: block, .. } = __ae.as_ref();
            collect_block_idents(block, out)
        }
        ExprKind::If {
            cond,
            then_blk,
            else_expr,
        } => {
            collect_expr_idents(cond, out);
            collect_block_idents(then_blk, out);
            if let Some(e) = else_expr.as_deref() {
                collect_expr_idents(e, out);
            }
        }
        ExprKind::IfLet(__il) => {
            let IfLetExpr {
                scrutinee,
                then_blk,
                else_expr,
                ..
            } = __il.as_ref();
            collect_expr_idents(scrutinee, out);
            collect_block_idents(then_blk, out);
            if let Some(e) = else_expr.as_deref() {
                collect_expr_idents(e, out);
            }
        }
        ExprKind::While(__wh) => {
            let WhileExpr { cond, body, .. } = __wh.as_ref();
            collect_expr_idents(cond, out);
            collect_block_idents(body, out);
        }
        ExprKind::WhileLet(__wl) => {
            let WhileLetExpr {
                scrutinee, body, ..
            } = __wl.as_ref();
            collect_expr_idents(scrutinee, out);
            collect_block_idents(body, out);
        }
        ExprKind::For(__fe) => {
            let ForExpr { iter, body, .. } = __fe.as_ref();
            collect_expr_idents(iter, out);
            collect_block_idents(body, out);
        }
        ExprKind::Match { scrutinee, arms } => {
            collect_expr_idents(scrutinee, out);
            for a in arms {
                if let Some(g) = a.guard.as_ref() {
                    collect_expr_idents(g, out);
                }
                collect_expr_idents(&a.body, out);
            }
        }
        ExprKind::FormatPrint(__fp) => {
            let FormatPrintExpr { args, .. } = __fp.as_ref();
            for a in args {
                collect_expr_idents(a, out);
            }
        }
        ExprKind::Panic(__pe) => {
            let PanicExpr { args, .. } = __pe.as_ref();
            for a in args {
                collect_expr_idents(a, out);
            }
        }
        ExprKind::FormatWrite(__fw) => {
            let FormatWriteExpr { target, args, .. } = __fw.as_ref();
            collect_expr_idents(target, out);
            for a in args {
                collect_expr_idents(a, out);
            }
        }
        _ => {}
    }
}

pub(super) fn collect_block_idents<'a>(block: &'a Block, out: &mut HashSet<&'a str>) {
    for st in &block.stmts {
        collect_stmt_idents(st, out);
    }
    if let Some(t) = block.tail.as_deref() {
        collect_expr_idents(t, out);
    }
}

pub(super) fn collect_stmt_idents<'a>(st: &'a Stmt, out: &mut HashSet<&'a str>) {
    match &st.kind {
        StmtKind::Let(__ls) => {
            let LetStmt { init, else_blk, .. } = __ls.as_ref();
            if let Some(e) = init {
                collect_expr_idents(e, out);
            }
            if let Some(b) = else_blk {
                collect_block_idents(b, out);
            }
        }
        StmtKind::Expr { expr, .. } => collect_expr_idents(expr, out),
        StmtKind::Item(_) => {}
    }
}

pub(super) fn collect_pat_bound_idents<'a>(pat: &'a Pat, out: &mut HashSet<&'a str>) {
    match &pat.kind {
        PatKind::Ident { name, subpat, .. } => {
            out.insert(name.as_str());
            if let Some(s) = subpat.as_deref() {
                collect_pat_bound_idents(s, out);
            }
        }
        PatKind::Tuple { elems, .. } => {
            for e in elems {
                collect_pat_bound_idents(e, out);
            }
        }
        PatKind::TupleStruct(__ts) => {
            let TupleStructPat { elems, .. } = __ts.as_ref();
            for e in elems {
                collect_pat_bound_idents(e, out);
            }
        }
        PatKind::Struct(__sp) => {
            let StructPat { fields, .. } = __sp.as_ref();
            for f in fields {
                collect_pat_bound_idents(&f.pat, out);
            }
        }
        PatKind::Slice(__sl) => {
            let SlicePat {
                prefix,
                rest,
                suffix,
            } = __sl.as_ref();
            for p in prefix {
                collect_pat_bound_idents(p, out);
            }
            for p in suffix {
                collect_pat_bound_idents(p, out);
            }
            if let Some(Some(r)) = rest.as_ref() {
                out.insert(r.as_str());
            }
        }
        PatKind::Or(ps) => {
            for p in ps {
                collect_pat_bound_idents(p, out);
            }
        }
        PatKind::Ref { inner, .. } => collect_pat_bound_idents(inner, out),
        _ => {}
    }
}

pub(super) fn pat_binds_any_in(pat: &Pat, set: &HashSet<&str>) -> bool {
    match &pat.kind {
        PatKind::Ident { name, subpat, .. } => {
            set.contains(name.as_str())
                || subpat.as_deref().is_some_and(|s| pat_binds_any_in(s, set))
        }
        PatKind::Tuple { elems, .. } => elems.iter().any(|e| pat_binds_any_in(e, set)),
        PatKind::TupleStruct(__ts) => {
            let TupleStructPat { elems, .. } = __ts.as_ref();
            elems.iter().any(|e| pat_binds_any_in(e, set))
        }
        PatKind::Struct(__sp) => {
            let StructPat { fields, .. } = __sp.as_ref();
            fields.iter().any(|f| pat_binds_any_in(&f.pat, set))
        }
        PatKind::Slice(__sl) => {
            let SlicePat {
                prefix,
                rest,
                suffix,
            } = __sl.as_ref();
            prefix.iter().any(|p| pat_binds_any_in(p, set))
                || suffix.iter().any(|p| pat_binds_any_in(p, set))
                || rest
                    .as_ref()
                    .and_then(|r| r.as_deref())
                    .is_some_and(|r| set.contains(r))
        }
        PatKind::Or(ps) => ps.iter().any(|p| pat_binds_any_in(p, set)),
        PatKind::Ref { inner, .. } => pat_binds_any_in(inner, set),
        _ => false,
    }
}

#[inline]
fn expr_roots_at_var(mut e: &Expr, var: &str) -> bool {
    loop {
        match &e.kind {
            ExprKind::Path { segs, args: __pa } => {
                let parent_ty_args = __pa.parent_ty_args();
                let ty_args = __pa.ty_args();
                return segs.len() == 1
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && segs[0] == var;
            }
            ExprKind::Unary {
                op: UnaryOp::Deref | UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                expr: inner,
            }
            | ExprKind::Try(inner) => e = inner,
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && (args.is_empty() || (args.len() == 1 && method == "expect")) =>
            {
                e = receiver;
            }
            _ => return false,
        }
    }
}

fn expr_is_var_alias_init(e: &Expr, var: &str) -> bool {
    if expr_roots_at_var(e, var) {
        return true;
    }
    match &e.kind {
        ExprKind::Call { callee, args }
            if args.len() == 1
                && matches!(
                    &callee.kind,
                    ExprKind::Path { segs, .. }
                        if segs.last().map(String::as_str) == Some("clone")
                )
                && expr_roots_at_var(&args[0], var) =>
        {
            true
        }
        ExprKind::Tuple(es) => es.iter().any(|el| expr_is_var_alias_init(el, var)),
        ExprKind::Block { block, .. } => block
            .tail
            .as_deref()
            .is_some_and(|t| expr_is_var_alias_init(t, var)),
        ExprKind::Match { arms, .. } => arms.iter().any(|a| expr_is_var_alias_init(&a.body, var)),
        ExprKind::If {
            then_blk,
            else_expr,
            ..
        } => {
            then_blk
                .tail
                .as_deref()
                .is_some_and(|t| expr_is_var_alias_init(t, var))
                || else_expr
                    .as_deref()
                    .is_some_and(|ee| expr_is_var_alias_init(ee, var))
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
                .is_some_and(|t| expr_is_var_alias_init(t, var))
                || else_expr
                    .as_deref()
                    .is_some_and(|ee| expr_is_var_alias_init(ee, var))
        }
        _ => false,
    }
}

/// Single-pass check that `(stmts, tail)` either calls one of `methods` (or
/// `entry` when `methods` includes `"insert"`) directly on `var` (or a guard
/// chain rooted at `var`), or aliases `var` into a local and calls one of those
/// methods somewhere in the block. Early-exits on the first hit.
pub(super) fn stmts_have_var_and_method(
    stmts: &[Stmt],
    tail: Option<&Expr>,
    var: &str,
    methods: &[&str],
) -> bool {
    let allow_entry = methods.contains(&"insert");
    struct Flags {
        direct_hit: bool,
        var_aliased: bool,
        any_method: bool,
    }
    impl Flags {
        #[inline]
        fn done(&self) -> bool {
            self.direct_hit || (self.var_aliased && self.any_method)
        }
    }
    fn scan_expr(e: &Expr, var: &str, methods: &[&str], allow_entry: bool, f: &mut Flags) {
        if f.done() {
            return;
        }
        match &e.kind {
            ExprKind::MethodCall(__mc) => {
                let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref();
                if methods.contains(&method.as_str()) || (allow_entry && method == "entry") {
                    if expr_roots_at_var(receiver, var) {
                        f.direct_hit = true;
                        return;
                    }
                    f.any_method = true;
                    if f.done() {
                        return;
                    }
                }
                scan_expr(receiver, var, methods, allow_entry, f);
                for a in args {
                    if f.done() {
                        return;
                    }
                    scan_expr(a, var, methods, allow_entry, f);
                }
            }
            ExprKind::Call { callee, args } => {
                scan_expr(callee, var, methods, allow_entry, f);
                for a in args {
                    if f.done() {
                        return;
                    }
                    scan_expr(a, var, methods, allow_entry, f);
                }
            }
            ExprKind::Block { block, .. }
            | ExprKind::Loop { body: block, .. }
            | ExprKind::ConstBlock(block) => {
                scan_stmts(
                    &block.stmts,
                    block.tail.as_deref(),
                    var,
                    methods,
                    allow_entry,
                    f,
                );
            }
            ExprKind::Async(__ae) => {
                let AsyncExpr { body: block, .. } = __ae.as_ref();
                scan_stmts(
                    &block.stmts,
                    block.tail.as_deref(),
                    var,
                    methods,
                    allow_entry,
                    f,
                );
            }
            ExprKind::TryBlock(__tb) => {
                let TryBlockExpr { body: block, .. } = __tb.as_ref();
                scan_stmts(
                    &block.stmts,
                    block.tail.as_deref(),
                    var,
                    methods,
                    allow_entry,
                    f,
                );
            }
            ExprKind::Closure { body, .. }
            | ExprKind::Unary { expr: body, .. }
            | ExprKind::Try(body)
            | ExprKind::Cast { expr: body, .. }
            | ExprKind::Field { base: body, .. }
            | ExprKind::Let {
                scrutinee: body, ..
            }
            | ExprKind::Return { value: Some(body) }
            | ExprKind::Break {
                value: Some(body), ..
            } => scan_expr(body, var, methods, allow_entry, f),
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                scan_expr(cond, var, methods, allow_entry, f);
                scan_stmts(
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    var,
                    methods,
                    allow_entry,
                    f,
                );
                if let Some(ee) = else_expr.as_deref() {
                    scan_expr(ee, var, methods, allow_entry, f);
                }
            }
            ExprKind::While(__wh) => {
                let WhileExpr { cond, body, .. } = __wh.as_ref();
                scan_expr(cond, var, methods, allow_entry, f);
                scan_stmts(
                    &body.stmts,
                    body.tail.as_deref(),
                    var,
                    methods,
                    allow_entry,
                    f,
                );
            }
            ExprKind::IfLet(__il) => {
                let IfLetExpr {
                    scrutinee,
                    then_blk,
                    else_expr,
                    ..
                } = __il.as_ref();
                scan_expr(scrutinee, var, methods, allow_entry, f);
                scan_stmts(
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    var,
                    methods,
                    allow_entry,
                    f,
                );
                if let Some(ee) = else_expr.as_deref() {
                    scan_expr(ee, var, methods, allow_entry, f);
                }
            }
            ExprKind::WhileLet(__wl) => {
                let WhileLetExpr {
                    scrutinee, body, ..
                } = __wl.as_ref();
                scan_expr(scrutinee, var, methods, allow_entry, f);
                scan_stmts(
                    &body.stmts,
                    body.tail.as_deref(),
                    var,
                    methods,
                    allow_entry,
                    f,
                );
            }
            ExprKind::For(__fe) => {
                let ForExpr { iter, body, .. } = __fe.as_ref();
                scan_expr(iter, var, methods, allow_entry, f);
                scan_stmts(
                    &body.stmts,
                    body.tail.as_deref(),
                    var,
                    methods,
                    allow_entry,
                    f,
                );
            }
            ExprKind::Match { scrutinee, arms } => {
                scan_expr(scrutinee, var, methods, allow_entry, f);
                for a in arms {
                    if f.done() {
                        return;
                    }
                    if let Some(g) = &a.guard {
                        scan_expr(g, var, methods, allow_entry, f);
                    }
                    scan_expr(&a.body, var, methods, allow_entry, f);
                }
            }
            ExprKind::Binary { lhs, rhs, .. }
            | ExprKind::Assign { lhs, rhs }
            | ExprKind::CompoundAssign { lhs, rhs, .. }
            | ExprKind::Index {
                base: lhs,
                index: rhs,
            }
            | ExprKind::ArrayRepeat {
                value: lhs,
                count: rhs,
            } => {
                scan_expr(lhs, var, methods, allow_entry, f);
                scan_expr(rhs, var, methods, allow_entry, f);
            }
            ExprKind::AssertEq(__aq) => {
                let AssertEqExpr { lhs, rhs, .. } = __aq.as_ref();
                scan_expr(lhs, var, methods, allow_entry, f);
                scan_expr(rhs, var, methods, allow_entry, f);
            }
            ExprKind::Tuple(es) | ExprKind::Array(es) => {
                for e in es {
                    if f.done() {
                        return;
                    }
                    scan_expr(e, var, methods, allow_entry, f);
                }
            }
            ExprKind::FormatPrint(__fp) => {
                let FormatPrintExpr { args: es, .. } = __fp.as_ref();
                for e in es {
                    if f.done() {
                        return;
                    }
                    scan_expr(e, var, methods, allow_entry, f);
                }
            }
            ExprKind::Panic(__pe) => {
                let PanicExpr { args: es, .. } = __pe.as_ref();
                for e in es {
                    if f.done() {
                        return;
                    }
                    scan_expr(e, var, methods, allow_entry, f);
                }
            }
            ExprKind::FormatWrite(__fw) => {
                let FormatWriteExpr { target, args, .. } = __fw.as_ref();
                scan_expr(target, var, methods, allow_entry, f);
                for a in args {
                    if f.done() {
                        return;
                    }
                    scan_expr(a, var, methods, allow_entry, f);
                }
            }
            ExprKind::StructLit(__sl) => {
                let StructLitExpr { fields, base, .. } = __sl.as_ref();
                for (_, fe) in fields {
                    if f.done() {
                        return;
                    }
                    scan_expr(fe, var, methods, allow_entry, f);
                }
                if let Some(b) = base.as_deref() {
                    scan_expr(b, var, methods, allow_entry, f);
                }
            }
            ExprKind::Range { start, end, .. } => {
                if let Some(s) = start.as_deref() {
                    scan_expr(s, var, methods, allow_entry, f);
                }
                if let Some(en) = end.as_deref() {
                    scan_expr(en, var, methods, allow_entry, f);
                }
            }
            _ => {}
        }
    }
    fn scan_stmts(
        stmts: &[Stmt],
        tail: Option<&Expr>,
        var: &str,
        methods: &[&str],
        allow_entry: bool,
        f: &mut Flags,
    ) {
        for st in stmts {
            if f.done() {
                return;
            }
            match &st.kind {
                StmtKind::Let(__ls) => {
                    let LetStmt { init, else_blk, .. } = __ls.as_ref();
                    if let Some(e) = init {
                        scan_expr(e, var, methods, allow_entry, f);
                        if f.done() {
                            return;
                        }
                        if !f.var_aliased && expr_is_var_alias_init(e, var) {
                            f.var_aliased = true;
                            if f.done() {
                                return;
                            }
                        }
                    }
                    if let Some(b) = else_blk {
                        scan_stmts(&b.stmts, b.tail.as_deref(), var, methods, allow_entry, f);
                    }
                }
                StmtKind::Expr { expr, .. } => {
                    scan_expr(expr, var, methods, allow_entry, f);
                }
                StmtKind::Item(_) => {}
            }
        }
        if !f.done()
            && let Some(e) = tail
        {
            scan_expr(e, var, methods, allow_entry, f);
        }
    }
    let mut flags = Flags {
        direct_hit: false,
        var_aliased: false,
        any_method: false,
    };
    scan_stmts(stmts, tail, var, methods, allow_entry, &mut flags);
    flags.done()
}

fn block_mentions_ident(block: &Block, name: &str) -> bool {
    for st in &block.stmts {
        match &st.kind {
            StmtKind::Let(__ls) => {
                let LetStmt {
                    pat,
                    init,
                    else_blk,
                    ..
                } = __ls.as_ref();
                if init.as_ref().is_some_and(|e| expr_mentions_ident(e, name))
                    || else_blk
                        .as_ref()
                        .is_some_and(|b| block_mentions_ident(b, name))
                {
                    return true;
                }
                if pat_binds_name(pat, name) {
                    return false;
                }
            }
            StmtKind::Expr { expr, .. } => {
                if expr_mentions_ident(expr, name) {
                    return true;
                }
            }
            StmtKind::Item(_) => {}
        }
    }
    block
        .tail
        .as_deref()
        .is_some_and(|t| expr_mentions_ident(t, name))
}

pub(in crate::rust::sema) fn type_expr_mentions_ident(te: &TypeExpr, ident: &str) -> bool {
    match &te.kind {
        TypeExprKind::Path { segs, args } => {
            segs.first().is_some_and(|s| s == ident)
                || args.iter().any(|a| match a {
                    GenericArg::Type(t) => type_expr_mentions_ident(t, ident),
                    GenericArg::Const(ce) => is_var_path(ce, ident),
                })
        }
        TypeExprKind::Ref { inner, .. }
        | TypeExprKind::Ptr { inner, .. }
        | TypeExprKind::Slice(inner) => type_expr_mentions_ident(inner, ident),
        TypeExprKind::Array(el, len_e) => {
            type_expr_mentions_ident(el, ident) || is_var_path(len_e, ident)
        }
        TypeExprKind::Tuple(es) => es.iter().any(|e| type_expr_mentions_ident(e, ident)),
        TypeExprKind::FnPtr(__fp) => {
            let FnPtrTypeExpr { params, ret, .. } = __fp.as_ref();
            params.iter().any(|p| type_expr_mentions_ident(p, ident))
                || ret
                    .as_deref()
                    .is_some_and(|r| type_expr_mentions_ident(r, ident))
        }
        TypeExprKind::ImplFn(fb) => {
            fb.params.iter().any(|p| type_expr_mentions_ident(p, ident))
                || fb
                    .ret
                    .as_deref()
                    .is_some_and(|r| type_expr_mentions_ident(r, ident))
        }
        TypeExprKind::DynTrait(__dt) => {
            let DynTraitTypeExpr {
                args,
                assoc_bindings,
                fn_bound,
                ..
            } = __dt.as_ref();
            args.iter().any(|a| match a {
                GenericArg::Type(t) => type_expr_mentions_ident(t, ident),
                GenericArg::Const(_) => false,
            }) || assoc_bindings
                .iter()
                .any(|(_, t)| type_expr_mentions_ident(t, ident))
                || fn_bound.as_ref().is_some_and(|fb| {
                    fb.params.iter().any(|p| type_expr_mentions_ident(p, ident))
                        || fb
                            .ret
                            .as_deref()
                            .is_some_and(|r| type_expr_mentions_ident(r, ident))
                })
        }
        TypeExprKind::ImplTrait(__it) => {
            let ImplTraitTypeExpr {
                bound_args,
                assoc_bounds,
                ..
            } = __it.as_ref();
            bound_args.iter().any(|(_, args)| {
                args.iter().any(|a| match a {
                    GenericArg::Type(t) => type_expr_mentions_ident(t, ident),
                    GenericArg::Const(ce) => is_var_path(ce, ident),
                })
            }) || assoc_bounds
                .iter()
                .any(|(_, _, t)| type_expr_mentions_ident(t, ident))
        }
        TypeExprKind::Qualified(__qt) => {
            let QualifiedTypeExpr {
                self_ty,
                trait_args,
                args,
                ..
            } = __qt.as_ref();
            type_expr_mentions_ident(self_ty, ident)
                || trait_args.iter().any(|a| match a {
                    GenericArg::Type(t) => type_expr_mentions_ident(t, ident),
                    GenericArg::Const(_) => false,
                })
                || args.iter().any(|a| match a {
                    GenericArg::Type(t) => type_expr_mentions_ident(t, ident),
                    GenericArg::Const(_) => false,
                })
        }
        _ => false,
    }
}

pub(super) fn type_expr_mentions_ident_directly(te: &TypeExpr, ident: &str) -> bool {
    match &te.kind {
        TypeExprKind::Path { segs, args } => {
            (segs.len() == 1 && segs[0] == ident)
                || (!(segs.len() >= 2 && segs[0].chars().next().is_some_and(char::is_uppercase))
                    && args.iter().any(|a| match a {
                        GenericArg::Type(t) => type_expr_mentions_ident_directly(t, ident),
                        GenericArg::Const(ce) => is_var_path(ce, ident),
                    }))
        }
        TypeExprKind::Ref { inner, .. }
        | TypeExprKind::Ptr { inner, .. }
        | TypeExprKind::Slice(inner) => type_expr_mentions_ident_directly(inner, ident),
        TypeExprKind::Array(el, len_e) => {
            type_expr_mentions_ident_directly(el, ident) || is_var_path(len_e, ident)
        }
        TypeExprKind::Tuple(es) => es
            .iter()
            .any(|e| type_expr_mentions_ident_directly(e, ident)),
        TypeExprKind::FnPtr(__fp) => {
            let FnPtrTypeExpr { params, ret, .. } = __fp.as_ref();
            params
                .iter()
                .any(|p| type_expr_mentions_ident_directly(p, ident))
                || ret
                    .as_deref()
                    .is_some_and(|r| type_expr_mentions_ident_directly(r, ident))
        }
        TypeExprKind::ImplFn(fb) => {
            fb.params
                .iter()
                .any(|p| type_expr_mentions_ident_directly(p, ident))
                || fb
                    .ret
                    .as_deref()
                    .is_some_and(|r| type_expr_mentions_ident_directly(r, ident))
        }
        TypeExprKind::ImplTrait(__it) => {
            let ImplTraitTypeExpr {
                bound_args,
                assoc_bounds,
                ..
            } = __it.as_ref();
            bound_args.iter().any(|(_, args)| {
                args.iter().any(|a| match a {
                    GenericArg::Type(t) => type_expr_mentions_ident_directly(t, ident),
                    GenericArg::Const(ce) => is_var_path(ce, ident),
                })
            }) || assoc_bounds
                .iter()
                .any(|(_, _, t)| type_expr_mentions_ident_directly(t, ident))
        }
        TypeExprKind::DynTrait(__dt) => {
            let DynTraitTypeExpr {
                args,
                assoc_bindings,
                fn_bound,
                ..
            } = __dt.as_ref();
            args.iter().any(|a| match a {
                GenericArg::Type(t) => type_expr_mentions_ident_directly(t, ident),
                GenericArg::Const(_) => false,
            }) || assoc_bindings
                .iter()
                .any(|(_, t)| type_expr_mentions_ident_directly(t, ident))
                || fn_bound.as_ref().is_some_and(|fb| {
                    fb.params
                        .iter()
                        .any(|p| type_expr_mentions_ident_directly(p, ident))
                        || fb
                            .ret
                            .as_deref()
                            .is_some_and(|r| type_expr_mentions_ident_directly(r, ident))
                })
        }
        _ => false,
    }
}

pub(super) fn is_var_path(e: &Expr, name: &str) -> bool {
    matches!(
        &e.kind,
        ExprKind::Path { segs, args: __pa } if segs.len() == 1
            && segs[0] == name
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
    )
}

pub(super) fn subst_param_assoc_in_type_expr(
    te: &TypeExpr,
    pname: &str,
    assoc_map: &BTreeMap<String, TypeExpr>,
) -> TypeExpr {
    let sp = te.span;
    match &te.kind {
        TypeExprKind::Path { segs, args } => {
            if segs.len() == 2
                && segs[0] == pname
                && args.is_empty()
                && let Some(repl) = assoc_map.get(&segs[1])
            {
                return repl.clone();
            }
            let new_args = args
                .iter()
                .map(|a| match a {
                    GenericArg::Type(t) => {
                        GenericArg::Type(subst_param_assoc_in_type_expr(t, pname, assoc_map))
                    }
                    other => other.clone(),
                })
                .collect();
            TypeExpr {
                kind: TypeExprKind::Path {
                    segs: segs.clone(),
                    args: new_args,
                },
                span: sp,
            }
        }
        TypeExprKind::Qualified(__qt) => {
            let QualifiedTypeExpr {
                self_ty,
                trait_path,
                trait_args,
                assoc,
                args,
            } = __qt.as_ref();
            if args.is_empty()
                && trait_args.is_empty()
                && matches!(
                    &self_ty.kind,
                    TypeExprKind::Path { segs, args: sa }
                        if segs.len() == 1 && segs[0] == pname && sa.is_empty()
                )
                && let Some(repl) = assoc_map.get(assoc)
            {
                return repl.clone();
            }
            TypeExpr {
                kind: TypeExprKind::Qualified(Box::new(QualifiedTypeExpr {
                    self_ty: Box::new(subst_param_assoc_in_type_expr(self_ty, pname, assoc_map)),
                    trait_path: trait_path.clone(),
                    trait_args: trait_args
                        .iter()
                        .map(|a| match a {
                            GenericArg::Type(t) => GenericArg::Type(
                                subst_param_assoc_in_type_expr(t, pname, assoc_map),
                            ),
                            other => other.clone(),
                        })
                        .collect(),
                    assoc: assoc.clone(),
                    args: args
                        .iter()
                        .map(|a| match a {
                            GenericArg::Type(t) => GenericArg::Type(
                                subst_param_assoc_in_type_expr(t, pname, assoc_map),
                            ),
                            other => other.clone(),
                        })
                        .collect(),
                })),
                span: sp,
            }
        }
        TypeExprKind::Ref { mutable, inner } => TypeExpr {
            kind: TypeExprKind::Ref {
                mutable: *mutable,
                inner: Box::new(subst_param_assoc_in_type_expr(inner, pname, assoc_map)),
            },
            span: sp,
        },
        TypeExprKind::Ptr { mutable, inner } => TypeExpr {
            kind: TypeExprKind::Ptr {
                mutable: *mutable,
                inner: Box::new(subst_param_assoc_in_type_expr(inner, pname, assoc_map)),
            },
            span: sp,
        },
        TypeExprKind::Slice(inner) => TypeExpr {
            kind: TypeExprKind::Slice(Box::new(subst_param_assoc_in_type_expr(
                inner, pname, assoc_map,
            ))),
            span: sp,
        },
        TypeExprKind::Array(elem, len) => TypeExpr {
            kind: TypeExprKind::Array(
                Box::new(subst_param_assoc_in_type_expr(elem, pname, assoc_map)),
                len.clone(),
            ),
            span: sp,
        },
        TypeExprKind::Tuple(elems) => TypeExpr {
            kind: TypeExprKind::Tuple(
                elems
                    .iter()
                    .map(|e| subst_param_assoc_in_type_expr(e, pname, assoc_map))
                    .collect(),
            ),
            span: sp,
        },
        TypeExprKind::FnPtr(__fp) => {
            let FnPtrTypeExpr {
                abi,
                is_variadic,
                params,
                ret,
            } = __fp.as_ref();
            TypeExpr {
                kind: TypeExprKind::FnPtr(Box::new(FnPtrTypeExpr {
                    abi: abi.clone(),
                    is_variadic: *is_variadic,
                    params: params
                        .iter()
                        .map(|p| subst_param_assoc_in_type_expr(p, pname, assoc_map))
                        .collect(),
                    ret: ret
                        .as_deref()
                        .map(|r| Box::new(subst_param_assoc_in_type_expr(r, pname, assoc_map))),
                })),
                span: sp,
            }
        }
        _ => te.clone(),
    }
}

pub(super) fn unify_branch_types(a: TypeId, b: TypeId) -> TypeId {
    if a == TY_NEVER { b } else { a }
}

pub(super) fn is_untyped_num_lit(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::IntLit { suffix: None, .. } => true,
        ExprKind::FloatLit(__fl) if let FloatLitExpr { suffix: None, .. } = __fl.as_ref() => true,
        ExprKind::Unary {
            op: UnaryOp::Neg,
            expr,
        } => is_untyped_num_lit(expr),
        _ => false,
    }
}

pub(super) fn replace_self_type_expr(te: &TypeExpr, self_te: &TypeExpr) -> TypeExpr {
    let kind = match &te.kind {
        TypeExprKind::Path { segs, args } => {
            if segs.len() == 1 && segs[0] == "Self" && args.is_empty() {
                return self_te.clone();
            }
            let new_args = args
                .iter()
                .map(|a| match a {
                    GenericArg::Type(t) => GenericArg::Type(replace_self_type_expr(t, self_te)),
                    GenericArg::Const(e) => GenericArg::Const(e.clone()),
                })
                .collect();
            TypeExprKind::Path {
                segs: segs.clone(),
                args: new_args,
            }
        }
        TypeExprKind::Qualified(__qt) => {
            let QualifiedTypeExpr {
                self_ty,
                trait_path,
                trait_args,
                assoc,
                args,
            } = __qt.as_ref();
            let new_targs = trait_args
                .iter()
                .map(|a| match a {
                    GenericArg::Type(t) => GenericArg::Type(replace_self_type_expr(t, self_te)),
                    GenericArg::Const(e) => GenericArg::Const(e.clone()),
                })
                .collect();
            let new_args = args
                .iter()
                .map(|a| match a {
                    GenericArg::Type(t) => GenericArg::Type(replace_self_type_expr(t, self_te)),
                    GenericArg::Const(e) => GenericArg::Const(e.clone()),
                })
                .collect();
            TypeExprKind::Qualified(Box::new(QualifiedTypeExpr {
                self_ty: Box::new(replace_self_type_expr(self_ty, self_te)),
                trait_path: trait_path.clone(),
                trait_args: new_targs,
                assoc: assoc.clone(),
                args: new_args,
            }))
        }
        TypeExprKind::Ref { mutable, inner } => TypeExprKind::Ref {
            mutable: *mutable,
            inner: Box::new(replace_self_type_expr(inner, self_te)),
        },
        TypeExprKind::Ptr { mutable, inner } => TypeExprKind::Ptr {
            mutable: *mutable,
            inner: Box::new(replace_self_type_expr(inner, self_te)),
        },
        TypeExprKind::Slice(inner) => {
            TypeExprKind::Slice(Box::new(replace_self_type_expr(inner, self_te)))
        }
        TypeExprKind::Array(elem, len) => {
            TypeExprKind::Array(Box::new(replace_self_type_expr(elem, self_te)), len.clone())
        }
        TypeExprKind::Tuple(elems) => TypeExprKind::Tuple(
            elems
                .iter()
                .map(|e| replace_self_type_expr(e, self_te))
                .collect(),
        ),
        TypeExprKind::FnPtr(__fp) => {
            let FnPtrTypeExpr {
                abi,
                params,
                ret,
                is_variadic,
            } = __fp.as_ref();
            TypeExprKind::FnPtr(Box::new(FnPtrTypeExpr {
                abi: abi.clone(),
                params: params
                    .iter()
                    .map(|p| replace_self_type_expr(p, self_te))
                    .collect(),
                ret: ret
                    .as_ref()
                    .map(|r| Box::new(replace_self_type_expr(r, self_te))),
                is_variadic: *is_variadic,
            }))
        }
        TypeExprKind::ImplFn(fb) => TypeExprKind::ImplFn(Box::new(FnBound {
            params: fb
                .params
                .iter()
                .map(|p| replace_self_type_expr(p, self_te))
                .collect(),
            ret: fb
                .ret
                .as_ref()
                .map(|r| Box::new(replace_self_type_expr(r, self_te))),
            is_async: fb.is_async,
        })),
        TypeExprKind::ImplTrait(__it) => {
            let ImplTraitTypeExpr {
                bounds,
                bound_args,
                assoc_bounds,
            } = __it.as_ref();
            TypeExprKind::ImplTrait(Box::new(ImplTraitTypeExpr {
                bounds: bounds.clone(),
                bound_args: bound_args
                    .iter()
                    .map(|(p, args)| {
                        (
                            p.clone(),
                            args.iter()
                                .map(|ga| match ga {
                                    GenericArg::Type(t) => {
                                        GenericArg::Type(replace_self_type_expr(t, self_te))
                                    }
                                    GenericArg::Const(c) => GenericArg::Const(c.clone()),
                                })
                                .collect(),
                        )
                    })
                    .collect(),
                assoc_bounds: assoc_bounds
                    .iter()
                    .map(|(p, n, t)| (p.clone(), n.clone(), replace_self_type_expr(t, self_te)))
                    .collect(),
            }))
        }
        TypeExprKind::DynTrait(__dt) => {
            let DynTraitTypeExpr {
                path,
                args,
                assoc_bindings,
                fn_bound,
            } = __dt.as_ref();
            TypeExprKind::DynTrait(Box::new(DynTraitTypeExpr {
                path: path.clone(),
                args: args
                    .iter()
                    .map(|a| match a {
                        GenericArg::Type(t) => GenericArg::Type(replace_self_type_expr(t, self_te)),
                        GenericArg::Const(c) => GenericArg::Const(c.clone()),
                    })
                    .collect(),
                assoc_bindings: assoc_bindings
                    .iter()
                    .map(|(n, t)| (n.clone(), replace_self_type_expr(t, self_te)))
                    .collect(),
                fn_bound: fn_bound.as_ref().map(|fb| FnBound {
                    params: fb
                        .params
                        .iter()
                        .map(|p| replace_self_type_expr(p, self_te))
                        .collect(),
                    ret: fb
                        .ret
                        .as_ref()
                        .map(|r| Box::new(replace_self_type_expr(r, self_te))),
                    is_async: fb.is_async,
                }),
            }))
        }
        TypeExprKind::Never => TypeExprKind::Never,
        TypeExprKind::Infer => TypeExprKind::Infer,
    };
    TypeExpr {
        kind,
        span: te.span,
    }
}

pub(super) fn pat_binds_name(pat: &Pat, name: &str) -> bool {
    match &pat.kind {
        PatKind::Ident {
            name: pn, subpat, ..
        } => pn == name || subpat.as_deref().is_some_and(|s| pat_binds_name(s, name)),
        PatKind::Tuple { elems, .. } => elems.iter().any(|e| pat_binds_name(e, name)),
        PatKind::TupleStruct(__ts) => {
            let TupleStructPat { elems, .. } = __ts.as_ref();
            elems.iter().any(|e| pat_binds_name(e, name))
        }
        PatKind::Slice(__sl) => {
            let SlicePat {
                prefix,
                rest,
                suffix,
            } = __sl.as_ref();
            rest.as_ref().is_some_and(|r| r.as_deref() == Some(name))
                || prefix.iter().any(|e| pat_binds_name(e, name))
                || suffix.iter().any(|e| pat_binds_name(e, name))
        }
        PatKind::Struct(__sp) => {
            let StructPat { fields, .. } = __sp.as_ref();
            fields.iter().any(|f| pat_binds_name(&f.pat, name))
        }
        PatKind::Ref { inner, .. } => pat_binds_name(inner, name),
        PatKind::Or(alts) => alts.iter().any(|a| pat_binds_name(a, name)),
        _ => false,
    }
}

pub(super) fn pat_binds_any_var(pat: &Pat) -> bool {
    match &pat.kind {
        PatKind::Ident { .. } => true,
        PatKind::Slice(__sl) => {
            let SlicePat {
                prefix,
                rest,
                suffix,
            } = __sl.as_ref();
            rest.as_ref().is_some_and(|r| r.is_some())
                || prefix.iter().any(pat_binds_any_var)
                || suffix.iter().any(pat_binds_any_var)
        }
        PatKind::Tuple { elems, .. } | PatKind::Or(elems) => elems.iter().any(pat_binds_any_var),
        PatKind::TupleStruct(__ts) => {
            let TupleStructPat { elems, .. } = __ts.as_ref();
            elems.iter().any(pat_binds_any_var)
        }
        PatKind::Struct(__sp) => {
            let StructPat { fields, .. } = __sp.as_ref();
            fields.iter().any(|f| pat_binds_any_var(&f.pat))
        }
        PatKind::Ref { inner, .. } => pat_binds_any_var(inner),
        _ => false,
    }
}
