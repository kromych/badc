//! Pure AST and `TypeExpr` query and rewriting utilities used during body checking.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::string::String;

use crate::rust::ast::*;
use crate::rust::hir::*;
use crate::rust::types::*;

pub(super) fn is_bare_none_path(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Path {
            segs,
            parent_ty_args,
            ty_args,
        } => {
            parent_ty_args.is_empty()
                && ty_args.is_empty()
                && segs.last().map(String::as_str) == Some("None")
                && (segs.len() == 1 || segs[segs.len() - 2] == "Option")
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
        ExprKind::If { then_blk, .. } | ExprKind::IfLet { then_blk, .. } => then_blk
            .tail
            .as_deref()
            .is_some_and(expr_contains_bare_none),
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
        } => then_blk.tail.as_deref().is_some_and(is_untyped_int_expr) && is_untyped_int_expr(ee),
        ExprKind::Match { arms, .. } => {
            !arms.is_empty()
                && arms.iter().all(|a| {
                    is_untyped_int_expr(&a.body)
                        || matches!(
                            a.body.kind,
                            ExprKind::Return { .. } | ExprKind::Panic { .. }
                        )
                })
        }
        _ => false,
    }
}

pub(super) fn is_untyped_float_expr(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::FloatLit { suffix: None, .. } => true,
        ExprKind::Unary {
            op: UnaryOp::Neg,
            expr,
        } => is_untyped_float_expr(expr),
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
        ExprKind::Block { block, .. } if block.stmts.is_empty() => {
            block.tail.as_deref().is_some_and(expr_is_closure_like)
        }
        _ => false,
    }
}

pub(super) fn expr_has_untyped_num_lit(e: &Expr) -> bool {
    if is_untyped_num_lit(e) || is_untyped_int_expr(e) {
        return true;
    }
    match &e.kind {
        ExprKind::Call { callee, args } => {
            if let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } = &callee.kind
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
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
        ExprKind::Unary {
            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::Neg | UnaryOp::Not,
            expr,
        } => expr_has_untyped_num_lit(expr),
        _ => false,
    }
}

pub(super) fn expr_needs_inference_hint(e: &Expr) -> bool {
    if is_untyped_int_expr(e) || is_untyped_float_expr(e) || is_bare_none_path(e) {
        return true;
    }
    match &e.kind {
        ExprKind::Unary {
            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::Neg | UnaryOp::Not,
            expr,
        } => expr_needs_inference_hint(expr),
        ExprKind::Array(es) | ExprKind::Tuple(es) => {
            es.is_empty() || es.iter().any(expr_needs_inference_hint)
        }
        ExprKind::ArrayRepeat { value, .. } => expr_needs_inference_hint(value),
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
                .is_some_and(expr_needs_inference_hint)
                || else_expr.as_deref().is_some_and(expr_needs_inference_hint)
        }
        ExprKind::Match { arms, .. } => arms.iter().any(|a| {
            if let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } = &a.body.kind
                && segs.len() == 1
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
                && pat_binds_name(&a.pat, &segs[0])
            {
                return false;
            }
            expr_needs_inference_hint(&a.body)
        }),
        ExprKind::MethodCall {
            receiver,
            method,
            ty_args,
            args,
            ..
        } if (matches!(method.as_str(), "into" | "collect" | "try_into" | "parse")
            && ty_args.is_empty()
            && args.is_empty())
            || (matches!(
                method.as_str(),
                "unwrap" | "expect" | "ok" | "unwrap_or" | "unwrap_or_default"
            ) && expr_needs_inference_hint(receiver))
            || (ty_args.is_empty() && args.iter().any(expr_needs_inference_hint)) =>
        {
            true
        }
        ExprKind::Cast { ty, .. } => type_expr_has_infer(ty),
        ExprKind::Call { callee, args } => {
            if let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } = &callee.kind
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
                && segs.last().is_some_and(|s| match s.as_str() {
                    "Some" | "Ok" | "Err" | "default" | "null" | "null_mut" | "zeroed"
                    | "transmute" => true,
                    "new" | "with_capacity" => !matches!(
                        segs.len()
                            .checked_sub(2)
                            .and_then(|i| segs.get(i))
                            .map(String::as_str),
                        Some("String" | "PathBuf" | "OsString" | "CString")
                    ),
                    _ => false,
                })
            {
                return true;
            }
            args.iter().any(expr_needs_inference_hint)
        }
        ExprKind::Path {
            segs,
            parent_ty_args,
            ty_args,
        } => {
            parent_ty_args.is_empty()
                && ty_args.is_empty()
                && segs
                    .last()
                    .and_then(|s| s.chars().next())
                    .is_some_and(|c| c.is_ascii_uppercase())
        }
        ExprKind::Block { block, .. } => block.tail.as_deref().is_some_and(|t| {
            is_var_path(t, "__v")
                || is_var_path(t, "__vec_lit")
                || is_var_path(t, "__vec_buf")
                || expr_needs_inference_hint(t)
        }),
        ExprKind::StructLit { fields, .. } => {
            fields.iter().any(|(_, e)| expr_needs_inference_hint(e))
        }
        ExprKind::Range { start, end, .. } => {
            start.as_deref().is_some_and(expr_needs_inference_hint)
                || end.as_deref().is_some_and(expr_needs_inference_hint)
        }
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
        TypeExprKind::FnPtr { params, ret, .. } => {
            params.iter().any(type_expr_has_infer)
                || ret.as_deref().is_some_and(type_expr_has_infer)
        }
        _ => false,
    }
}

pub(super) fn type_expr_mentions_ident(te: &TypeExpr, ident: &str) -> bool {
    match &te.kind {
        TypeExprKind::Path { segs, args } => {
            segs.first().is_some_and(|s| s == ident)
                || args.iter().any(|a| match a {
                    GenericArg::Type(t) => type_expr_mentions_ident(t, ident),
                    GenericArg::Const(_) => false,
                })
        }
        TypeExprKind::Ref { inner, .. }
        | TypeExprKind::Ptr { inner, .. }
        | TypeExprKind::Slice(inner) => type_expr_mentions_ident(inner, ident),
        TypeExprKind::Array(el, _) => type_expr_mentions_ident(el, ident),
        TypeExprKind::Tuple(es) => es.iter().any(|e| type_expr_mentions_ident(e, ident)),
        TypeExprKind::FnPtr { params, ret, .. } => {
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
        TypeExprKind::DynTrait {
            args,
            assoc_bindings,
            fn_bound,
            ..
        } => {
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
        TypeExprKind::Qualified { self_ty, args, .. } => {
            type_expr_mentions_ident(self_ty, ident)
                || args.iter().any(|a| match a {
                    GenericArg::Type(t) => type_expr_mentions_ident(t, ident),
                    GenericArg::Const(_) => false,
                })
        }
        _ => false,
    }
}

pub(super) fn is_var_path(e: &Expr, name: &str) -> bool {
    matches!(
        &e.kind,
        ExprKind::Path {
            segs,
            parent_ty_args,
            ty_args,
        } if segs.len() == 1
            && segs[0] == name
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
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
        TypeExprKind::Qualified {
            self_ty,
            trait_path,
            assoc,
            args,
        } => {
            if args.is_empty()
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
                kind: TypeExprKind::Qualified {
                    self_ty: Box::new(subst_param_assoc_in_type_expr(self_ty, pname, assoc_map)),
                    trait_path: trait_path.clone(),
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
                },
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
        TypeExprKind::FnPtr {
            abi,
            is_variadic,
            params,
            ret,
        } => TypeExpr {
            kind: TypeExprKind::FnPtr {
                abi: abi.clone(),
                is_variadic: *is_variadic,
                params: params
                    .iter()
                    .map(|p| subst_param_assoc_in_type_expr(p, pname, assoc_map))
                    .collect(),
                ret: ret
                    .as_deref()
                    .map(|r| Box::new(subst_param_assoc_in_type_expr(r, pname, assoc_map))),
            },
            span: sp,
        },
        _ => te.clone(),
    }
}

pub(super) fn unify_branch_types(a: TypeId, b: TypeId) -> TypeId {
    if a == TY_NEVER { b } else { a }
}

pub(super) fn is_untyped_num_lit(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::IntLit { suffix: None, .. } | ExprKind::FloatLit { suffix: None, .. } => true,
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
        TypeExprKind::Qualified {
            self_ty,
            trait_path,
            assoc,
            args,
        } => {
            let new_args = args
                .iter()
                .map(|a| match a {
                    GenericArg::Type(t) => GenericArg::Type(replace_self_type_expr(t, self_te)),
                    GenericArg::Const(e) => GenericArg::Const(e.clone()),
                })
                .collect();
            TypeExprKind::Qualified {
                self_ty: Box::new(replace_self_type_expr(self_ty, self_te)),
                trait_path: trait_path.clone(),
                assoc: assoc.clone(),
                args: new_args,
            }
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
        TypeExprKind::FnPtr {
            abi,
            params,
            ret,
            is_variadic,
        } => TypeExprKind::FnPtr {
            abi: abi.clone(),
            params: params
                .iter()
                .map(|p| replace_self_type_expr(p, self_te))
                .collect(),
            ret: ret
                .as_ref()
                .map(|r| Box::new(replace_self_type_expr(r, self_te))),
            is_variadic: *is_variadic,
        },
        TypeExprKind::ImplFn(fb) => TypeExprKind::ImplFn(FnBound {
            params: fb
                .params
                .iter()
                .map(|p| replace_self_type_expr(p, self_te))
                .collect(),
            ret: fb
                .ret
                .as_ref()
                .map(|r| Box::new(replace_self_type_expr(r, self_te))),
        }),
        TypeExprKind::ImplTrait(bs) => TypeExprKind::ImplTrait(bs.clone()),
        TypeExprKind::DynTrait {
            path,
            args,
            assoc_bindings,
            fn_bound,
        } => TypeExprKind::DynTrait {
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
            }),
        },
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
        PatKind::Tuple { elems, .. } | PatKind::TupleStruct { elems, .. } => {
            elems.iter().any(|e| pat_binds_name(e, name))
        }
        PatKind::Struct { fields, .. } => fields.iter().any(|f| pat_binds_name(&f.pat, name)),
        PatKind::Ref { inner, .. } => pat_binds_name(inner, name),
        PatKind::Or(alts) => alts.iter().any(|a| pat_binds_name(a, name)),
        _ => false,
    }
}

pub(super) fn pat_binds_any_var(pat: &Pat) -> bool {
    match &pat.kind {
        PatKind::Ident { .. } => true,
        PatKind::Slice {
            prefix,
            rest,
            suffix,
        } => {
            rest.as_ref().is_some_and(|r| r.is_some())
                || prefix.iter().any(pat_binds_any_var)
                || suffix.iter().any(pat_binds_any_var)
        }
        PatKind::Tuple { elems, .. } | PatKind::Or(elems) => elems.iter().any(pat_binds_any_var),
        PatKind::TupleStruct { elems, .. } => elems.iter().any(pat_binds_any_var),
        PatKind::Struct { fields, .. } => fields.iter().any(|f| pat_binds_any_var(&f.pat)),
        PatKind::Ref { inner, .. } => pat_binds_any_var(inner),
        _ => false,
    }
}
