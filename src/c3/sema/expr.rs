//! Expression type checking, method/macro resolution, and built-ins for C3.

mod assignment;
mod calls;
mod index;
mod initializers;
mod lookup;
mod macros;
mod members;
mod operators;
mod optional;
mod variadic;

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::consts::ConstId;
use super::eval::{TYPE_PROPERTIES, is_const_name};
use super::untyped_list::untyped_list_items;
use super::{Analyzer, OperatorKind, ScopeBinding};
use crate::c3::ast::{
    AssignOp, BinaryOp, CallArg, Designator, Expr, ExprKind, FnBody, GenericArg, InitElem,
    MacroDecl, MacroParamKind, Param, UnaryOp,
};
use crate::c3::hir::{
    C3Builtin, Callee, FieldInit, FnId, GlobalId, TypedExpr, TypedExprKind, TypedStmt,
    TypedStmtKind, TypedUnaryOp,
};
use crate::c3::span::Span;
use crate::c3::token::{FloatSuffix, IntSuffix};
use crate::c3::types::{ConstVal, TypeId, TypeKind, fnv1a_64_nonzero};

impl Analyzer {
    /// This belongs in semantic analysis because a failed lookup inside
    /// `$defined` is a valid probe. Constants and call results have a type.
    fn builtin_member_error(&mut self, base: &Expr) -> Option<TypedExpr> {
        if let ExprKind::BuiltinCall {
            name,
            invoked: false,
            ..
        } = &base.kind
            && !is_const_name(name)
        {
            if super::builtins::builtin_min_arity(name).is_some() {
                self.err(
                    base.span,
                    "Builtin functions have neither methods nor fields.",
                );
            } else {
                self.err(base.span, format!("Unsupported builtin '{name}'."));
            }
            return Some(TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: TypeId::INT,
                span: base.span,
            });
        }
        None
    }

    pub(crate) fn check_expr(&mut self, expr: &Expr, expected: Option<TypeId>) -> TypedExpr {
        if self.in_unevaluated_context
            && !self.pending_signatures.is_empty()
            && let Some((owner, id)) = self.pending_signature(expr)
            && !self.require_signature(&owner, id)
        {
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: TypeId::INT,
                span: expr.span,
            };
        }
        if let Some(exp) = expected
            && let Some(gmod) = self.generic_inst_mod_of_type(exp)
        {
            let prev = self.generic_infer_mod.replace(gmod);
            let res = self.check_expr_inner(expr, expected);
            self.generic_infer_mod = prev;
            return res;
        }
        self.check_expr_inner(expr, expected)
    }

    fn check_expr_inner(&mut self, expr: &Expr, expected: Option<TypeId>) -> TypedExpr {
        let span = expr.span;
        match &expr.kind {
            ExprKind::IntLit(v, suf) => self.check_int_lit(*v, *suf, expected, span),
            ExprKind::FloatLit(v, suf) => {
                let ty = match suf {
                    FloatSuffix::F32 => TypeId::FLOAT,
                    FloatSuffix::F64 => TypeId::DOUBLE,
                    FloatSuffix::None => match expected {
                        Some(t) => {
                            let inner = self.types.unwrap_optional(t);
                            if self.types.is_float(inner)
                                && super::validate_casts::const_float_fits_float(
                                    &self.types,
                                    *v,
                                    inner,
                                )
                            {
                                inner
                            } else {
                                TypeId::DOUBLE
                            }
                        }
                        None => TypeId::DOUBLE,
                    },
                };
                TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Float(*v)),
                    ty,
                    span,
                }
            }
            ExprKind::BoolLit(b) => TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Bool(*b)),
                ty: TypeId::BOOL,
                span,
            },
            ExprKind::CharLit(v, w) => {
                if let Some(et) = expected {
                    let et_u = self.types.unwrap_distinct(self.types.unwrap_optional(et));
                    if self.types.is_int(et_u) && u64::from(*w) > self.types.size_of(et_u) {
                        self.err(
                            span,
                            format!(
                                "This unicode character does not fit in '{}'.",
                                super::eval::short_type_display(&self.types, et)
                            ),
                        );
                    }
                }
                let ty = match w {
                    0 | 1 => TypeId::CHAR,
                    2 => TypeId::USHORT,
                    3 | 4 => TypeId::UINT,
                    _ => TypeId::ULONG,
                };
                TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Uint(u128::from(*v))),
                    ty,
                    span,
                }
            }
            ExprKind::StringLit(bytes) => {
                if expected.is_some_and(|t| self.types.is_ptr(t)) {
                    TypedExpr {
                        kind: TypedExprKind::CStringLit(bytes.clone()),
                        ty: expected.unwrap(),
                        span,
                    }
                } else {
                    let sty = expected
                        .filter(|&t| self.types.unwrap_distinct(t) == TypeId::STRING)
                        .or_else(|| self.lookup_type_in_scope("String"))
                        .unwrap_or(TypeId::STRING);
                    TypedExpr {
                        kind: TypedExprKind::StringLit(bytes.clone()),
                        ty: sty,
                        span,
                    }
                }
            }
            ExprKind::BytesLit(bytes) => {
                let arr_ty = self.types.make_array(TypeId::CHAR, bytes.len() as u64);
                TypedExpr {
                    kind: TypedExprKind::BytesLit(bytes.clone()),
                    ty: arr_ty,
                    span,
                }
            }
            ExprKind::Null => {
                let ty = expected
                    .filter(|&t| {
                        self.types.is_ptr(t)
                            || matches!(self.types.get(t).kind, TypeKind::FnPtr { .. })
                    })
                    .unwrap_or(TypeId::VOID_PTR);
                TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Null),
                    ty,
                    span,
                }
            }
            ExprKind::Ident(name) => self.check_ident(name, expected, span),
            ExprKind::AttrConst { module, name } => {
                let id = self.modules[module].consts[name];
                self.const_use(id, span).unwrap_or_else(|| {
                    self.err(span, format!("Cannot resolve constant '{module}::{name}'."));
                    TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(0)),
                        ty: TypeId::INT,
                        span,
                    }
                })
            }
            ExprKind::Path {
                segments,
                generic_args,
            } => self.check_path_expr(segments, generic_args, span),
            ExprKind::Unary { op, expr: sub } => self.check_unary(*op, sub, expected, span),
            ExprKind::Binary { op, lhs, rhs } => self.check_binary(*op, lhs, rhs, expected, span),
            ExprKind::Assign { op, lhs, rhs } => self.check_assign(*op, lhs, rhs, span),
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                let c = self.check_expr(cond, Some(TypeId::BOOL));
                let c = self.coerce_to_bool(c);
                let t = self.check_expr(then_expr, expected);
                let e = self.check_expr(else_expr, expected.or(Some(t.ty)));
                let res_ty = expected.unwrap_or_else(|| {
                    if self.types.is_optional(t.ty) || self.types.is_optional(e.ty) {
                        let ti = self.types.unwrap_optional(t.ty);
                        let ei = self.types.unwrap_optional(e.ty);
                        let inner = if ti == TypeId::VOID {
                            ei
                        } else if ei == TypeId::VOID {
                            ti
                        } else {
                            self.common_arith_type(ti, ei)
                        };
                        self.types.make_optional(inner)
                    } else {
                        self.common_arith_type(t.ty, e.ty)
                    }
                });
                let t = self.coerce_expr(t, res_ty);
                let e = self.coerce_expr(e, res_ty);
                TypedExpr {
                    kind: TypedExprKind::Ternary {
                        cond: Box::new(c),
                        then_expr: Box::new(t),
                        else_expr: Box::new(e),
                    },
                    ty: res_ty,
                    span,
                }
            }
            ExprKind::Elvis { lhs, rhs } => self.check_elvis_expr(lhs, rhs, expected, span),
            ExprKind::OptionalOr { lhs, rhs } => {
                let l_expected = expected.map(|t| {
                    if self.types.is_optional(t) {
                        t
                    } else {
                        self.types.make_optional(t)
                    }
                });
                let l = self.check_expr(lhs, l_expected);
                if !self.types.is_optional(l.ty) {
                    self.err(
                        span,
                        format!(
                            "`??` requires an optional left-hand side, got `{}`",
                            self.types.type_name(l.ty)
                        ),
                    );
                    return l;
                }
                let inner = self.types.unwrap_optional(l.ty);
                if inner == TypeId::VOID && matches!(l.kind, TypedExprKind::OptionalErr(_)) {
                    // Always-failing fault expression (`BAD~ ?? 5`, `get_fault()~ ?? 5`): evaluate LHS for side effects, yield RHS.
                    let r = self.check_expr(rhs, expected);
                    let rty = r.ty;
                    return TypedExpr {
                        kind: TypedExprKind::BlockExpr {
                            stmts: alloc::vec![TypedStmt {
                                kind: TypedStmtKind::Expr(l),
                                span,
                            }],
                            value: Some(Box::new(r)),
                        },
                        ty: rty,
                        span,
                    };
                }
                if inner == TypeId::VOID {
                    let r = self.check_expr(rhs, None);
                    return TypedExpr {
                        kind: TypedExprKind::OptionalOr {
                            lhs: Box::new(l),
                            rhs: Box::new(r),
                        },
                        ty: TypeId::VOID,
                        span,
                    };
                }
                let r = self.check_expr(rhs, Some(inner));
                if self.types.is_optional(r.ty) {
                    let opt_ty = l.ty;
                    let r = self.coerce_expr(r, opt_ty);
                    return TypedExpr {
                        kind: TypedExprKind::OptionalOr {
                            lhs: Box::new(l),
                            rhs: Box::new(r),
                        },
                        ty: opt_ty,
                        span,
                    };
                }
                let r = self.coerce_expr(r, inner);
                TypedExpr {
                    kind: TypedExprKind::OptionalOr {
                        lhs: Box::new(l),
                        rhs: Box::new(r),
                    },
                    ty: inner,
                    span,
                }
            }
            ExprKind::Try(sub) => {
                let oe = self.check_expr(sub, None);
                let fault = TypedExpr {
                    kind: TypedExprKind::OptionalFault(Box::new(oe)),
                    ty: TypeId::FAULT,
                    span,
                };
                TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: BinaryOp::Eq,
                        lhs: Box::new(fault),
                        rhs: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Uint(0)),
                            ty: TypeId::FAULT,
                            span,
                        }),
                    },
                    ty: TypeId::BOOL,
                    span,
                }
            }
            ExprKind::Catch(sub) => {
                let oe = self.check_expr(sub, None);
                TypedExpr {
                    kind: TypedExprKind::OptionalFault(Box::new(oe)),
                    ty: TypeId::FAULT,
                    span,
                }
            }
            ExprKind::Rethrow(sub) => self.check_rethrow_expr(sub, span),
            ExprKind::ForceUnwrap(sub) => {
                let oe = self.check_expr(sub, None);
                if !self.types.is_optional(oe.ty) {
                    self.err(
                        span,
                        format!(
                            "`!!` requires an optional expression, got `{}`",
                            self.types.type_name(oe.ty)
                        ),
                    );
                    return oe;
                }
                self.wrap_force_unwrap_safety(oe, span)
            }
            ExprKind::OptionalFault(sub) => {
                let fe = self.check_expr(sub, Some(TypeId::FAULT));
                let opt_ty = match expected {
                    Some(t) if self.types.is_optional(t) => t,
                    Some(t) if t != TypeId::VOID => self.types.make_optional(t),
                    _ => self.types.make_optional(TypeId::VOID),
                };
                TypedExpr {
                    kind: TypedExprKind::OptionalErr(Box::new(fe)),
                    ty: opt_ty,
                    span,
                }
            }
            ExprKind::Cast { ty, expr: sub } => self.check_cast_expr(ty, sub, span),
            ExprKind::Call {
                callee,
                args,
                trailing_body,
                is_pure_call,
            } => self.check_call(
                callee,
                args,
                trailing_body.as_ref(),
                *is_pure_call,
                expected,
                span,
            ),
            ExprKind::Field { base, name } => self.check_field(base, name, span),
            ExprKind::FieldEval { base, name_expr } => {
                if let Some(name) = self.resolve_field_eval_name(name_expr) {
                    self.check_field(base, &name, span)
                } else {
                    self.err(
                        name_expr.span,
                        "`$eval` member name must be a compile-time string",
                    );
                    TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(0)),
                        ty: TypeId::INT,
                        span,
                    }
                }
            }
            ExprKind::Index {
                base,
                index,
                from_end,
            } => {
                if let Some(te) = self.try_eval_const_index_expr(expr, base, expected, span) {
                    return te;
                }
                self.check_index(base, index, *from_end, span)
            }
            ExprKind::Slice {
                base,
                start,
                start_from_end,
                end,
                end_from_end,
                is_len,
            } => {
                if (matches!(&base.kind, ExprKind::Ident(n) if n.starts_with('$'))
                    || matches!(&base.kind, ExprKind::InitList(_)))
                    && let Some(cv) = self.eval_const_expr(expr)
                    && matches!(cv, ConstVal::String(_) | ConstVal::List(_))
                {
                    return self.materialize_const_val(cv, None, expected, span);
                }
                self.check_slice(
                    base,
                    start.as_deref(),
                    *start_from_end,
                    end.as_deref(),
                    *end_from_end,
                    *is_len,
                    expected,
                    span,
                )
            }
            ExprKind::InitList(elems) => match expected.filter(|&t| t != TypeId::CT_UNTYPED_LIST) {
                Some(ty) => self.check_init_list(elems, ty, span),
                None => self.check_untyped_list(elems, span),
            },
            ExprKind::TypedInit { ty, elems } => {
                let tid = self.resolve_type(ty);
                if self.types.underlying_repr(tid) == TypeId::VOID {
                    self.err(span, "You cannot use 'void' with an initializer list.");
                }
                self.check_init_list(elems, tid, span)
            }
            ExprKind::VectorLit(elems) => self.check_vector_lit(elems, expected, span),
            ExprKind::Lambda {
                ret,
                params,
                attrs,
                body,
            } => self.check_lambda(ret.as_ref(), params, attrs, body, expected, span),
            ExprKind::Lengthof(sub) => self.check_lengthof(sub, span),
            ExprKind::TypeProp {
                ty,
                prop,
                prop_span,
            } => self.check_type_prop(ty, prop, *prop_span, expected, span),
            ExprKind::TypeAccess { ty, name } => self.check_type_access(ty, name, expected, span),
            ExprKind::TypePropEval { ty, prop_expr } => {
                if let Some(name) = self.eval_const_str_name(prop_expr) {
                    self.check_type_access(ty, &name, expected, span)
                } else {
                    self.err(
                        prop_expr.span,
                        "`$eval` property name must be a compile-time string",
                    );
                    TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(0)),
                        ty: TypeId::INT,
                        span,
                    }
                }
            }
            ExprKind::BuiltinCall {
                name,
                args,
                invoked,
            } => self.check_builtin(name, args, *invoked, span),
            ExprKind::CtDefined(_)
            | ExprKind::CtStringify(_)
            | ExprKind::CtEval(_)
            | ExprKind::CtTernary { .. }
            | ExprKind::CtFeature(_)
            | ExprKind::CtEmbed(_)
            | ExprKind::CtVacount
            | ExprKind::CtVaarg(_)
            | ExprKind::CtVasplat(_) => self.check_ct_expr(expr, expected, span),
            ExprKind::Comma(exprs) => {
                let mut stmts = Vec::new();
                let mut last = None;
                for (i, e) in exprs.iter().enumerate() {
                    if i + 1 == exprs.len() {
                        last = Some(self.check_expr(e, expected));
                    } else {
                        let te = self.check_expr(e, None);
                        if self.types.is_optional(te.ty) {
                            self.check_discarded_stmt_expr(e, &te);
                        }
                        stmts.push(TypedStmt {
                            kind: TypedStmtKind::Expr(te),
                            span: e.span,
                        });
                    }
                }
                let ty = last.as_ref().map(|e| e.ty).unwrap_or(TypeId::VOID);
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts,
                        value: last.map(Box::new),
                    },
                    ty,
                    span,
                }
            }
            ExprKind::StmtExpr(stmts) => {
                self.scopes.push(BTreeMap::new());
                let mut tstmts = self.check_stmt_list(stmts);
                self.scopes.pop();
                let (val, ty) = if let Some(TypedStmt {
                    kind: TypedStmtKind::Expr(e),
                    ..
                }) = tstmts.last().cloned()
                {
                    tstmts.pop();
                    let t = e.ty;
                    (Some(Box::new(e)), t)
                } else {
                    (None, TypeId::VOID)
                };
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: tstmts,
                        value: val,
                    },
                    ty,
                    span,
                }
            }
        }
    }

    fn check_cast_expr(
        &mut self,
        ty: &crate::c3::ast::TypeExpr,
        sub: &Expr,
        span: Span,
    ) -> TypedExpr {
        let to = self.resolve_type(ty);
        if self.types.is_optional(to) {
            self.err(span, "Casting to an optional type is not allowed.");
        }
        if self.types.underlying_repr(to) == TypeId::VOID
            && matches!(sub.kind, ExprKind::InitList(_))
        {
            self.err(span, "You cannot use 'void' with an initializer list.");
        }
        let hint = if self.is_inferred_len(to)
            || matches!(
                sub.kind,
                ExprKind::InitList(_)
                    | ExprKind::VectorLit(_)
                    | ExprKind::Lambda { .. }
                    | ExprKind::IntLit(..)
                    | ExprKind::FloatLit(..)
                    | ExprKind::StringLit(_)
                    | ExprKind::BytesLit(_)
                    | ExprKind::Binary {
                        op: BinaryOp::CtConcat,
                        ..
                    }
            )
            || matches!(&sub.kind, ExprKind::Ident(n) if n.starts_with('#')
            || (n.starts_with('$')
                && !(self.ct_untyped_vars.contains(n)
                    && matches!(self.types.get(self.types.unwrap_distinct(to)).kind, TypeKind::Ptr(_))
                    && matches!(self.ct_var_env.get(n), Some(ConstVal::List(_))))))
            || matches!(
                &sub.kind,
                ExprKind::Index { base, .. } | ExprKind::Slice { base, .. }
                    if matches!(&base.kind, ExprKind::Ident(n) if n.starts_with('$'))
                        || matches!(&base.kind, ExprKind::InitList(_))
            ) {
            Some(to)
        } else {
            None
        };
        let hint = if self.types.is_vector(to)
            && matches!(&sub.kind, ExprKind::Ident(n) if n.starts_with('$') && self.ct_var_types.contains_key(n))
        {
            None
        } else {
            hint
        };
        let inner = self.check_expr(sub, hint);
        let to = self.inferred_len_type(to, &inner, ty.span);
        if let Some(items) = untyped_list_items(&inner) {
            return self.untyped_list_as(items.to_vec(), to, span);
        }
        if self.types.slice_elem(inner.ty).is_some()
            && let Some((elem, n)) = self.types.array_info(to)
            && self.types.slice_elem(inner.ty) == Some(elem)
            && self.const_slice_len(&inner) == Some(n)
        {
            return self.coerce_expr(inner, to);
        }
        if let ExprKind::Ident(ref n) = sub.kind
            && n.starts_with('$')
            && let Some(ConstVal::List(items)) = self.ct_var_env.get(n).cloned()
        {
            self.validate_ct_list_cast(&items, to, span);
        }
        self.lower_explicit_cast(inner, to, span)
    }

    fn check_elvis_expr(
        &mut self,
        lhs: &Expr,
        rhs: &Expr,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let l_exp = expected.map(|t| self.types.unwrap_optional(t));
        let l = self.check_expr(lhs, l_exp);
        let build = |this: &mut Self, inner: TypedExpr| {
            let tmp = this.alloc_local(String::from("__elvis"), inner.ty, false);
            let r = this.check_expr(rhs, expected.or(Some(inner.ty)));
            let res_ty = if this.types.is_optional(r.ty) {
                this.types.make_optional(inner.ty)
            } else {
                inner.ty
            };
            let then_e = this.coerce_expr(
                TypedExpr {
                    kind: TypedExprKind::Local(tmp),
                    ty: inner.ty,
                    span,
                },
                res_ty,
            );
            let else_e = this.coerce_expr(r, res_ty);
            let cond = this.coerce_to_bool(TypedExpr {
                kind: TypedExprKind::Local(tmp),
                ty: inner.ty,
                span,
            });
            TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts: alloc::vec![TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: tmp,
                            init: Some(inner),
                            zero_init: false,
                        },
                        span,
                    }],
                    value: Some(Box::new(TypedExpr {
                        kind: TypedExprKind::Ternary {
                            cond: Box::new(cond),
                            then_expr: Box::new(then_e),
                            else_expr: Box::new(else_e),
                        },
                        ty: res_ty,
                        span,
                    })),
                },
                ty: res_ty,
                span,
            }
        };
        if self.types.is_optional(l.ty) {
            self.lift_one_opt(l, span, build)
        } else {
            build(self, l)
        }
    }

    fn lower_explicit_cast(&mut self, inner: TypedExpr, to: TypeId, span: Span) -> TypedExpr {
        if inner.ty == to {
            if to != TypeId::VOID && !self.types.is_aggregate(to) {
                return TypedExpr {
                    kind: TypedExprKind::Cast {
                        expr: Box::new(inner),
                        from: to,
                        to,
                    },
                    ty: to,
                    span,
                };
            }
            return inner;
        }
        // Casting an optional `U?` to `T` (or `T?`) lifts over the optional -> `T?`,
        // except `(void)opt` which discards the value/fault.
        if self.types.is_optional(inner.ty) && to != TypeId::VOID {
            let target_inner = self.types.unwrap_optional(to);
            return self.lift_one_opt(inner, span, |this, val| {
                this.lower_explicit_cast(val, target_inner, span)
            });
        }
        if self.is_diverging_expr(&inner) {
            return self.coerce_expr(inner, to);
        }
        self.validate_explicit_cast_rules(&inner, to, span);
        // Scalar -> SIMD vector broadcast (`(float[<4>])2.0f`, `(int128[<2>])(int128)10`)
        if let Some((elem_ty, _)) = self.types.vector_info(to)
            && (!self.types.is_aggregate(inner.ty) || self.types.is_int128(inner.ty))
        {
            let s = self.lower_explicit_cast(inner, elem_ty, span);
            return TypedExpr {
                kind: TypedExprKind::VectorSplat(Box::new(s)),
                ty: to,
                span,
            };
        }
        // `(T?)expr` -> wrap in OptionalOk / OptionalErr
        if self.types.is_optional(to) && !self.types.is_optional(inner.ty) {
            if inner.ty == TypeId::FAULT {
                return TypedExpr {
                    kind: TypedExprKind::OptionalErr(Box::new(inner)),
                    ty: to,
                    span,
                };
            }
            let elem = self.types.unwrap_optional(to);
            let sub = self.lower_explicit_cast(inner, elem, span);
            return TypedExpr {
                kind: TypedExprKind::OptionalOk(Box::new(sub)),
                ty: to,
                span,
            };
        }
        // `(any)ptr`, `(Interface)ptr`, `(any)null`, `(Interface)null`
        if to == TypeId::ANY || self.types.is_interface(to) {
            if matches!(inner.kind, TypedExprKind::Const(ConstVal::Null)) {
                return TypedExpr {
                    kind: TypedExprKind::AnyMake {
                        ptr: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Null),
                            ty: TypeId::VOID_PTR,
                            span,
                        }),
                        typeid: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Typeid(0)),
                            ty: TypeId::TYPEID,
                            span,
                        }),
                    },
                    ty: to,
                    span,
                };
            }
            if self.types.is_ptr(inner.ty) {
                let pointee = self.types.ptr_elem(inner.ty).unwrap_or(TypeId::VOID);
                if self.types.is_interface(to)
                    && self.type_implements_interface(pointee, to).is_ok()
                {
                    self.used_iface_impls.insert((pointee, to));
                }
                let tid_val = self.types.stable_typeid(pointee);
                let void_ptr = TypedExpr {
                    kind: TypedExprKind::Cast {
                        from: inner.ty,
                        to: TypeId::VOID_PTR,
                        expr: Box::new(inner),
                    },
                    ty: TypeId::VOID_PTR,
                    span,
                };
                return TypedExpr {
                    kind: TypedExprKind::AnyMake {
                        ptr: Box::new(void_ptr),
                        typeid: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Typeid(tid_val)),
                            ty: TypeId::TYPEID,
                            span,
                        }),
                    },
                    ty: to,
                    span,
                };
            }
        }
        // `(T[])arr_ptr` -> SliceMake
        if let Some(slice_elem) = self.types.slice_elem(to)
            && let Some(pe) = self.types.ptr_elem(inner.ty)
            && let Some((arr_elem, len)) = self.types.array_info(pe)
            && self.types.underlying_repr(arr_elem) == self.types.underlying_repr(slice_elem)
        {
            let ptr_ty = self.types.make_ptr(slice_elem);
            let from = inner.ty;
            return TypedExpr {
                kind: TypedExprKind::SliceMake {
                    ptr: Box::new(TypedExpr {
                        kind: TypedExprKind::Cast {
                            expr: Box::new(inner),
                            from,
                            to: ptr_ty,
                        },
                        ty: ptr_ty,
                        span,
                    }),
                    len: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Uint(u128::from(len))),
                        ty: TypeId::USZ,
                        span,
                    }),
                },
                ty: to,
                span,
            };
        }
        // `(char*)string_lit` -> CStringLit; `(char[N])string_lit` -> zero-padded BytesLit.
        if let TypedExprKind::StringLit(ref bytes) = inner.kind {
            if self.types.is_ptr(to) {
                return TypedExpr {
                    kind: TypedExprKind::CStringLit(bytes.clone()),
                    ty: to,
                    span,
                };
            }
            if let Some((arr_elem, arr_len)) = self.types.array_info(to)
                && self
                    .types
                    .int_info(arr_elem)
                    .is_some_and(|(bits, _)| bits == 8)
                && (bytes.len() as u64) <= arr_len
            {
                let mut padded = bytes.clone();
                padded.resize(arr_len as usize, 0);
                return TypedExpr {
                    kind: TypedExprKind::BytesLit(padded),
                    ty: to,
                    span,
                };
            }
        }
        // Reject invalid slice -> scalar int/float casts (`(int)"12"`).
        if self.types.is_slice(inner.ty)
            && to != TypeId::VOID
            && !self.types.is_bool(to)
            && !self.types.is_ptr(to)
            && !self.types.is_slice(to)
            && self.types.array_info(to).is_none()
            && !self.types.is_vector(to)
            && !self.types.is_interface(to)
            && to != TypeId::ANY
        {
            self.err(
                span,
                format!(
                    "cannot cast `{}` to `{}`",
                    self.types.type_name(inner.ty),
                    self.types.type_name(to)
                ),
            );
            return inner;
        }
        // Reject invalid aggregate (`Array` / `Struct`) -> scalar/pointer casts (`(char*)arr`).
        let inner_unw = self.types.unwrap_distinct(inner.ty);
        if matches!(
            self.types.get(inner_unw).kind,
            TypeKind::Array { .. } | TypeKind::Struct(_)
        ) && to != TypeId::VOID
            && !self.types.is_bool(to)
            && !self.types.is_aggregate(to)
            && !(matches!(inner.kind, TypedExprKind::BytesLit(_)) && self.types.is_ptr(to))
        {
            self.err(
                span,
                format!(
                    "cannot cast `{}` to `{}`",
                    self.types.type_name(inner.ty),
                    self.types.type_name(to)
                ),
            );
            return inner;
        }
        // Reject invalid scalar -> aggregate casts instead of hitting IRgen recursion.
        if self.types.is_aggregate(to)
            && !self.types.is_aggregate(inner.ty)
            && !self.types.is_int128(to)
        {
            self.err(
                span,
                format!(
                    "cannot cast `{}` to aggregate type `{}`",
                    self.types.type_name(inner.ty),
                    self.types.type_name(to)
                ),
            );
            return inner;
        }
        let from = inner.ty;
        if matches!(self.types.get(to).kind, TypeKind::Enum(_)) && self.types.is_int(from) {
            return self.wrap_enum_cast_safety(inner, to, span);
        }
        if let (Some((fe, _)), Some((te, _))) =
            (self.types.vector_info(from), self.types.vector_info(to))
            && matches!(self.types.get(te).kind, TypeKind::Enum(_))
            && self.types.is_int(fe)
        {
            return self.wrap_enum_cast_safety(inner, to, span);
        }
        TypedExpr {
            kind: TypedExprKind::Cast {
                expr: Box::new(inner),
                from,
                to,
            },
            ty: to,
            span,
        }
    }

    fn check_ct_expr(&mut self, expr: &Expr, expected: Option<TypeId>, span: Span) -> TypedExpr {
        match &expr.kind {
            ExprKind::CtDefined(sub) => TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Bool(
                    sub.iter().all(|e| self.eval_is_defined(e)),
                )),
                ty: TypeId::BOOL,
                span,
            },
            ExprKind::CtStringify(sub) => {
                let text = self.stringify_hash_param(sub).unwrap_or_default();
                let lit = Expr {
                    kind: ExprKind::StringLit(text.into_bytes()),
                    span,
                };
                self.check_expr(&lit, expected)
            }
            ExprKind::CtEval(sub) => {
                if let Some(ConstVal::String(bytes)) = self.eval_const_expr(sub)
                    && let Ok(name) = core::str::from_utf8(&bytes)
                {
                    let trimmed = name.trim();
                    if trimmed.contains("::") {
                        let segs: Vec<String> = trimmed.split("::").map(String::from).collect();
                        return self.check_path_expr(&segs, &[], span);
                    }
                    return self.check_ident(trimmed, expected, span);
                }
                self.err(span, "$eval requires a compile-time string");
                TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: expected.unwrap_or(TypeId::INT),
                    span,
                }
            }
            ExprKind::CtTernary {
                cond,
                then_expr,
                else_expr,
            } => {
                let refusal = "When using '???' the cond expression must evaluate to a constant";
                match self.ct_condition(cond, refusal) {
                    Some(true) => self.check_expr(then_expr, expected),
                    Some(false) => self.check_expr(else_expr, expected),
                    None => TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(0)),
                        ty: expected.unwrap_or(TypeId::INT),
                        span,
                    },
                }
            }
            ExprKind::CtFeature(feat_e) => TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Bool(self.eval_feature_expr(feat_e))),
                ty: TypeId::BOOL,
                span,
            },
            ExprKind::CtEmbed(path_e) => {
                if let Some(ConstVal::String(bytes)) = self.eval_const_expr(path_e)
                    && let Ok(path) = core::str::from_utf8(&bytes)
                {
                    if let Some(data) = self.embedded_files.get(path).cloned() {
                        let arr_ty = self.types.make_array(TypeId::CHAR, data.len() as u64);
                        return TypedExpr {
                            kind: TypedExprKind::BytesLit(data),
                            ty: arr_ty,
                            span,
                        };
                    }
                    let unsafe_path = path.starts_with('/')
                        || path.starts_with('\\')
                        || path.split(['/', '\\']).any(|c| c == "..");
                    if unsafe_path {
                        self.err(
                            span,
                            format!("$embed: path `{path}` must stay within project root"),
                        );
                    } else if expected.is_none()
                        || expected.is_some_and(|t| self.types.is_optional(t))
                    {
                        let fid = self.ensure_io_file_not_found_fault();
                        let opt_ty = expected
                            .filter(|&t| self.types.is_optional(t))
                            .unwrap_or_else(|| self.types.make_optional(TypeId::STRING));
                        return TypedExpr {
                            kind: TypedExprKind::OptionalErr(Box::new(TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Fault(fid.0)),
                                ty: TypeId::FAULT,
                                span,
                            })),
                            ty: opt_ty,
                            span,
                        };
                    } else {
                        self.err(span, format!("$embed: file `{path}` not found"));
                    }
                } else {
                    self.err(span, "$embed requires a compile-time string path");
                }
                let arr_ty = self.types.make_array(TypeId::CHAR, 0);
                TypedExpr {
                    kind: TypedExprKind::BytesLit(Vec::new()),
                    ty: arr_ty,
                    span,
                }
            }
            ExprKind::CtVacount => {
                if self.macro_va_frames.is_empty() {
                    self.err(
                        span,
                        "'$vaarg' can only be used inside of a macro with untyped vaargs.",
                    );
                }
                let n = self
                    .macro_va_frames
                    .last()
                    .map(|f| f.args.len() as u128)
                    .unwrap_or(0);
                self.check_int_lit(n, IntSuffix::None, expected, span)
            }
            ExprKind::CtVaarg(idx_e) => {
                if self.macro_va_frames.is_empty() {
                    self.err(
                        span,
                        "'$vaarg' can only be used inside of a macro with untyped varargs.",
                    );
                    return TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(0)),
                        ty: expected.unwrap_or(TypeId::INT),
                        span,
                    };
                }
                let Some(idx_i) = self.eval_const_int(idx_e) else {
                    self.err(span, "$vaarg index must be a compile-time integer");
                    return TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(0)),
                        ty: expected.unwrap_or(TypeId::INT),
                        span,
                    };
                };
                if idx_i < 0 {
                    self.err(span, format!("$vaarg index `{idx_i}` cannot be negative"));
                    return TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(0)),
                        ty: expected.unwrap_or(TypeId::INT),
                        span,
                    };
                }
                let idx = idx_i as usize;
                self.with_vaarg(idx, |this, arg| this.check_expr(arg, expected))
                    .unwrap_or_else(|| {
                        let len = self
                            .macro_va_frames
                            .last()
                            .map_or(0, |frame| frame.args.len());
                        self.err(span, format!("$vaarg[{idx}] out of bounds (len {len})"));
                        TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(0)),
                            ty: expected.unwrap_or(TypeId::INT),
                            span,
                        }
                    })
            }
            ExprKind::CtVasplat(_) => {
                self.err(
                    span,
                    "...$vaarg can only be used inside a call argument or initializer list",
                );
                TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: expected.unwrap_or(TypeId::INT),
                    span,
                }
            }
            _ => unreachable!(),
        }
    }

    fn check_int_lit(
        &self,
        v: u128,
        suf: IntSuffix,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let ty = match suf {
            IntSuffix::I8 => TypeId::ICHAR,
            IntSuffix::U8 => TypeId::CHAR,
            IntSuffix::I16 => TypeId::SHORT,
            IntSuffix::U16 => TypeId::USHORT,
            IntSuffix::I32 => TypeId::INT,
            IntSuffix::U32 => TypeId::UINT,
            IntSuffix::Unsigned => {
                if v <= u32::MAX as u128 {
                    TypeId::UINT
                } else if v <= u64::MAX as u128 {
                    TypeId::ULONG
                } else {
                    TypeId::UINT128
                }
            }
            IntSuffix::I64 => TypeId::LONG,
            IntSuffix::SignedLong => {
                if v <= i64::MAX as u128 {
                    TypeId::LONG
                } else {
                    TypeId::INT128
                }
            }
            IntSuffix::U64 => TypeId::ULONG,
            IntSuffix::UnsignedLong => {
                if v <= u64::MAX as u128 {
                    TypeId::ULONG
                } else {
                    TypeId::UINT128
                }
            }
            IntSuffix::I128 => TypeId::INT128,
            IntSuffix::U128 => TypeId::UINT128,
            IntSuffix::None | IntSuffix::NonDecimal => {
                if let Some(et_raw) = expected {
                    let et = self.types.unwrap_optional(et_raw);
                    let et_base = self.types.unwrap_distinct(et);
                    if matches!(
                        self.types.get(et_base).kind,
                        TypeKind::Int { .. } | TypeKind::Float { .. }
                    ) && super::validate_casts::unsigned_int_fits_type(&self.types, v, et_base)
                    {
                        et
                    } else if v <= i32::MAX as u128 {
                        TypeId::INT
                    } else if suf == IntSuffix::NonDecimal && v <= u32::MAX as u128 {
                        TypeId::UINT
                    } else if v <= i64::MAX as u128 {
                        TypeId::LONG
                    } else if suf == IntSuffix::NonDecimal && v <= u64::MAX as u128 {
                        TypeId::ULONG
                    } else if v <= i128::MAX as u128 {
                        TypeId::INT128
                    } else {
                        TypeId::UINT128
                    }
                } else if v <= i32::MAX as u128 {
                    TypeId::INT
                } else if suf == IntSuffix::NonDecimal && v <= u32::MAX as u128 {
                    TypeId::UINT
                } else if v <= i64::MAX as u128 {
                    TypeId::LONG
                } else if suf == IntSuffix::NonDecimal && v <= u64::MAX as u128 {
                    TypeId::ULONG
                } else if v <= i128::MAX as u128 {
                    TypeId::INT128
                } else {
                    TypeId::UINT128
                }
            }
        };
        let cv = if self.types.is_float(ty) {
            ConstVal::Float(v as f64)
        } else if self.types.int_info(ty).is_some_and(|(_, s)| !s) {
            ConstVal::Uint(v)
        } else {
            ConstVal::Int(v as i128)
        };
        TypedExpr {
            kind: TypedExprKind::Const(cv),
            ty,
            span,
        }
    }

    fn check_ident(&mut self, name: &str, expected: Option<TypeId>, span: Span) -> TypedExpr {
        if let Some(te) = self.try_check_ident(name, expected, span, false) {
            return te;
        }
        if name.starts_with('$') {
            self.err(
                span,
                format!("'{name}' could not be found, did you spell it right?"),
            );
        } else if !self.check_unqualified_cross_module_hint(name, span) {
            self.err(span, format!("undefined identifier `{name}`"));
        }
        TypedExpr {
            kind: TypedExprKind::Const(ConstVal::Int(0)),
            ty: TypeId::INT,
            span,
        }
    }

    /// A declaration probe can precede registration of an ordinary global.
    /// Let its caller decide how to report an unresolved name. Once found,
    /// check a use exactly as in an ordinary expression.
    pub(super) fn try_check_ident(
        &mut self,
        name: &str,
        expected: Option<TypeId>,
        span: Span,
        folding: bool,
    ) -> Option<TypedExpr> {
        if let Some(binding) = self
            .macro_expr_frames
            .last()
            .and_then(|frame| frame.get(name))
            .and_then(|o| o.as_ref())
            .cloned()
        {
            return Some(self.with_macro_binding_context(&binding, |this| {
                this.check_expr(&binding.expr, expected)
            }));
        }
        if !self.in_defined_probe && self.ct_uninit_vars.contains(name) {
            self.err(
                span,
                format!("The compile time variable '{name}' has not been initialized yet."),
            );
        }
        if !self.in_defined_probe && self.ct_uninit_types.contains(name) {
            self.err(span, format!("You need to assign a type to '{name}'."));
            return Some(TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: expected.unwrap_or(TypeId::TYPEID),
                span,
            });
        }
        // Static contracts bind ordinary parameter names in the same
        // environment as compile-time variables.
        if let Some(cv) = self.ct_var_env.get(name).cloned() {
            let explicit_ty = self.ct_var_types.get(name).copied();
            // Keep the elements of a compile-time list until a run-time
            // use actually needs a backing array, as for reflected lists.
            if matches!(cv, ConstVal::List(_))
                && (folding
                    || (expected.is_none()
                        && explicit_ty.is_none_or(|ty| ty == TypeId::CT_UNTYPED_LIST)))
            {
                return Some(TypedExpr {
                    kind: TypedExprKind::Const(cv),
                    ty: explicit_ty.unwrap_or(TypeId::CT_UNTYPED_LIST),
                    span,
                });
            }
            return Some(self.materialize_const_val(cv, explicit_ty, expected, span));
        }
        if self.macro_unbound_ellipsis_params.contains(name) {
            self.err(span, format!("'{name}' could not be found."));
            return Some(TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: expected.unwrap_or(TypeId::INT),
                span,
            });
        }
        if let Some((binding, ty)) = self.lookup_scope(name) {
            return Some(match binding {
                ScopeBinding::Local(lid) => {
                    if self.initializer.local == Some(lid) && !self.operand.address {
                        self.err(
                            span,
                            "This looks like the initialization of the variable was circular.",
                        );
                    }
                    self.check_naked_param_access(lid, span);
                    let local_expr = TypedExpr {
                        kind: TypedExprKind::Local(lid),
                        ty,
                        span,
                    };
                    if let Some(&inner_ty) = self.unwrapped_opt_locals.get(&lid) {
                        TypedExpr {
                            kind: TypedExprKind::OptionalVal(Box::new(local_expr)),
                            ty: inner_ty,
                            span,
                        }
                    } else {
                        local_expr
                    }
                }
                ScopeBinding::StaticGlobal(gid) => {
                    self.check_pure_global(gid, span);
                    TypedExpr {
                        kind: TypedExprKind::Global(gid),
                        ty,
                        span,
                    }
                }
            });
        }
        if let Some(cv) = self.generic_const_env.get(name).cloned() {
            let ty = (self.generic_const_types.get(name).copied())
                .unwrap_or_else(|| self.const_default_type(&cv));
            return Some(TypedExpr {
                kind: TypedExprKind::Const(cv),
                ty,
                span,
            });
        }
        // A constset's member value names its members with the underlying type.
        if let Some((et, _)) = self.enum_layout_progress
            && let TypeKind::Enum(ref el) = self.types.get(et).kind
            && let Some(idx) = el.variants.iter().position(|v| v.name == name)
        {
            self.note_enum_member_read(et, idx);
            let v = &el.variants[idx];
            let cv = v.const_value.clone().unwrap_or(ConstVal::Int(v.value));
            return Some(TypedExpr {
                kind: TypedExprKind::Const(cv),
                ty: el.backing,
                span,
            });
        }
        // In C3, when the expected type is an enum (or optional enum), an unqualified
        // enum variant name resolves against that enum BEFORE module constants (e.g. `ZERO` for
        // `AllocInitType`, `POSIX` for `PathEnv`).
        if let Some(et_raw) = expected {
            let et = self.types.unwrap_optional(et_raw);
            if let TypeKind::Enum(ref el) = self.types.get(et).kind
                && let Some(idx) = el.variants.iter().position(|v| v.name == name)
            {
                self.note_enum_member_read(et, idx);
                let v = &el.variants[idx];
                let cv = v.const_value.clone().unwrap_or(ConstVal::Int(v.value));
                return Some(TypedExpr {
                    kind: TypedExprKind::Const(cv),
                    ty: et,
                    span,
                });
            }
        }
        if let Some((owner, id)) = self.find_const_in_scope(name)
            && let Some(e) = self.const_use(id, span)
        {
            self.check_visibility(&owner, name, span);
            return Some(e);
        }
        if let Some(fid) = self.lookup_fault_in_scope(name) {
            return Some(TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Fault(fid.0)),
                ty: TypeId::FAULT,
                span,
            });
        }
        if let Some((owner, gid)) = self.lookup_global_in_scope_with_mod(name) {
            self.use_named_global(gid, span);
            self.check_visibility(&owner, name, span);
            self.check_pure_global(gid, span);
            let ty = self.globals[gid.0 as usize].ty;
            return Some(TypedExpr {
                kind: TypedExprKind::Global(gid),
                ty,
                span,
            });
        }
        if let Some((owner, fid)) = self.lookup_fn_in_scope_with_mod(name) {
            self.check_visibility(&owner, name, span);
            return Some(self.fn_ref_expr(fid, span));
        }
        if let Some((alias_mod, alias_path, alias_gargs)) = self.lookup_fn_alias_in_scope(name)
            && !alias_gargs.is_empty()
            && self.macro_depth < 32
        {
            self.macro_depth += 1;
            let saved_mod = core::mem::replace(&mut self.cur_mod, alias_mod);
            let res = self.check_path_expr(&alias_path, &alias_gargs, span);
            self.cur_mod = saved_mod;
            self.macro_depth -= 1;
            return Some(res);
        }
        if let Some((alias_mod, alias_expr)) = self.lookup_expr_alias_in_scope(name)
            && self.macro_depth < 32
        {
            self.macro_depth += 1;
            let saved_mod = core::mem::replace(&mut self.cur_mod, alias_mod);
            let res = self.check_expr(&alias_expr, expected);
            self.cur_mod = saved_mod;
            self.macro_depth -= 1;
            return Some(res);
        }
        // Check enum variant when expected type is an enum.
        if let Some(et) = expected
            && let TypeKind::Enum(ref el) = self.types.get(et).kind
            && let Some(idx) = el.variants.iter().position(|v| v.name == name)
        {
            self.note_enum_member_read(et, idx);
            let v = &el.variants[idx];
            let cv = v.const_value.clone().unwrap_or(ConstVal::Int(v.value));
            return Some(TypedExpr {
                kind: TypedExprKind::Const(cv),
                ty: et,
                span,
            });
        }
        // Type name used as a value evaluates to its `typeid` (e.g. `v.type != $Type`, `case MyType:`).
        if let Some(&tid) = self
            .ct_type_env
            .get(name)
            .or_else(|| self.generic_type_env.get(name))
        {
            if !tid.has_typeid() {
                self.err(
                    span,
                    format!(
                        "You cannot take the typeid of a compile time type '{}'.",
                        super::eval::short_type_display(&self.types, tid)
                    ),
                );
            }
            return Some(TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Typeid(self.types.stable_typeid(tid))),
                ty: TypeId::TYPEID,
                span,
            });
        }
        if let Some((_, tid)) = self.check_ambiguous_unqualified_type(name, span) {
            if !tid.has_typeid() {
                self.err(
                    span,
                    format!(
                        "You cannot take the typeid of a compile time type '{}'.",
                        super::eval::short_type_display(&self.types, tid)
                    ),
                );
            }
            return Some(TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Typeid(self.types.stable_typeid(tid))),
                ty: TypeId::TYPEID,
                span,
            });
        }
        None
    }

    pub(super) fn check_path_expr(
        &mut self,
        segments: &[String],
        generic_args: &[GenericArg],
        span: Span,
    ) -> TypedExpr {
        if segments.len() == 2 && generic_args.is_empty() && segments[0] == "untypedlist" {
            let te = crate::c3::ast::TypeExpr {
                kind: crate::c3::ast::TypeExprKind::Named {
                    path: alloc::vec![String::from("untypedlist")],
                    generic_args: Vec::new(),
                },
                span,
            };
            return self.check_type_prop(&te, &segments[1], span, None, span);
        }
        if segments.len() == 1 && !generic_args.is_empty() {
            let name = &segments[0];
            if let Some((owner_mod, item_name)) = self.find_generic_item_in_scope(name) {
                if let Some(inst) =
                    self.instantiate_generic_item(&owner_mod, &item_name, generic_args, span)
                {
                    if let Some(fid) = self
                        .modules
                        .get(&inst)
                        .and_then(|m| m.fns.get(&item_name))
                        .copied()
                    {
                        return self.fn_ref_expr(fid, span);
                    }
                    if let Some(id) = self
                        .modules
                        .get(&inst)
                        .and_then(|m| m.consts.get(&item_name))
                        .copied()
                        && let Some(e) = self.const_use(id, span)
                    {
                        return e;
                    }
                    if let Some(tid) = self
                        .modules
                        .get(&inst)
                        .and_then(|m| m.types.get(&item_name))
                        .copied()
                    {
                        return TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Typeid(
                                self.types.stable_typeid(tid),
                            )),
                            ty: TypeId::TYPEID,
                            span,
                        };
                    }
                }
                if self.generic_templates.contains_key(&owner_mod)
                    && let Some(inst) = self.instantiate_generic_module_for_symbol(
                        &owner_mod,
                        Some(&item_name),
                        generic_args,
                        span,
                    )
                    && let Some(fid) = self
                        .modules
                        .get(&inst)
                        .and_then(|m| m.fns.get(&item_name))
                        .copied()
                {
                    return self.fn_ref_expr(fid, span);
                }
            }
        }
        if segments.len() >= 2 {
            let prefix = segments[..segments.len() - 1].join("::");
            let leaf = segments.last().unwrap();
            if !generic_args.is_empty() {
                if let Some((owner_mod, item_name)) =
                    self.find_generic_item_qualified(&prefix, leaf)
                    && let Some(inst) =
                        self.instantiate_generic_item(&owner_mod, &item_name, generic_args, span)
                {
                    if let Some(fid) = self
                        .modules
                        .get(&inst)
                        .and_then(|m| m.fns.get(&item_name))
                        .copied()
                    {
                        return self.fn_ref_expr(fid, span);
                    }
                    if let Some(tid) = self
                        .modules
                        .get(&inst)
                        .and_then(|m| m.types.get(&item_name))
                        .copied()
                    {
                        return TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Typeid(
                                self.types.stable_typeid(tid),
                            )),
                            ty: TypeId::TYPEID,
                            span,
                        };
                    }
                }
                if let Some(tmpl_mod) = self.find_generic_template(&prefix)
                    && let Some(inst) = self.instantiate_generic_module_for_symbol(
                        &tmpl_mod,
                        Some(leaf),
                        generic_args,
                        span,
                    )
                {
                    if let Some(fid) = self
                        .modules
                        .get(&inst)
                        .and_then(|m| m.fns.get(leaf))
                        .copied()
                    {
                        return self.fn_ref_expr(fid, span);
                    }
                    if let Some(gid) = self
                        .modules
                        .get(&inst)
                        .and_then(|m| m.globals.get(leaf))
                        .copied()
                    {
                        self.use_named_global(gid, span);
                        self.check_visibility(&inst, leaf, span);
                        self.check_pure_global(gid, span);
                        let ty = self.globals[gid.0 as usize].ty;
                        return TypedExpr {
                            kind: TypedExprKind::Global(gid),
                            ty,
                            span,
                        };
                    }
                    if let Some(id) = self
                        .modules
                        .get(&inst)
                        .and_then(|m| m.consts.get(leaf))
                        .copied()
                        && let Some(e) = self.const_use(id, span)
                    {
                        return e;
                    }
                    if let Some(tid) = self
                        .modules
                        .get(&inst)
                        .and_then(|m| m.types.get(leaf))
                        .copied()
                    {
                        return TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Typeid(
                                self.types.stable_typeid(tid),
                            )),
                            ty: TypeId::TYPEID,
                            span,
                        };
                    }
                }
            }
            if let Some((owner, fid)) = self.lookup_fn_qualified_with_mod(&prefix, leaf) {
                self.check_visibility(&owner, leaf, span);
                return self.fn_ref_expr(fid, span);
            }
            if let Some((owner, gid)) = self.lookup_global_qualified_with_mod(&prefix, leaf) {
                self.use_named_global(gid, span);
                self.check_visibility(&owner, leaf, span);
                self.check_pure_global(gid, span);
                let ty = self.globals[gid.0 as usize].ty;
                return TypedExpr {
                    kind: TypedExprKind::Global(gid),
                    ty,
                    span,
                };
            }
            if let Some((owner, id)) = self.find_const_qualified(&prefix, leaf)
                && let Some(e) = self.const_use(id, span)
            {
                self.check_visibility(&owner, leaf, span);
                return e;
            }
            if let Some((alias_mod, alias_path, alias_gargs)) =
                self.lookup_fn_alias_qualified(&prefix, leaf)
                && !alias_gargs.is_empty()
                && self.macro_depth < 32
            {
                self.macro_depth += 1;
                let saved_mod = core::mem::replace(&mut self.cur_mod, alias_mod);
                let res = self.check_path_expr(&alias_path, &alias_gargs, span);
                self.cur_mod = saved_mod;
                self.macro_depth -= 1;
                return res;
            }
            if let Some((alias_mod, alias_expr)) = self.lookup_expr_alias_qualified(&prefix, leaf)
                && self.macro_depth < 32
            {
                self.macro_depth += 1;
                let saved_mod = core::mem::replace(&mut self.cur_mod, alias_mod);
                let res = self.check_expr(&alias_expr, None);
                self.cur_mod = saved_mod;
                self.macro_depth -= 1;
                return res;
            }
            if let Some(fid) = self.lookup_fault_qualified(&prefix, leaf) {
                return TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Fault(fid.0)),
                    ty: TypeId::FAULT,
                    span,
                };
            }
            if let Some((_, tid)) = self.lookup_type_qualified_with_mod(&prefix, leaf) {
                return TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Typeid(self.types.stable_typeid(tid))),
                    ty: TypeId::TYPEID,
                    span,
                };
            }
        }
        self.err(span, format!("unresolved path `{}`", segments.join("::")));
        TypedExpr {
            kind: TypedExprKind::Const(ConstVal::Int(0)),
            ty: TypeId::INT,
            span,
        }
    }

    fn fn_ref_expr(&mut self, fid: FnId, span: Span) -> TypedExpr {
        let sig = self.fn_sigs[fid.0 as usize].clone();
        let params: Vec<TypeId> = sig.params.iter().map(|p| p.ty).collect();
        let fty = self.types.make_fn_ptr(sig.ret, params, sig.is_variadic);
        TypedExpr {
            kind: if sig.is_extern {
                TypedExprKind::ExternFnRef(fid)
            } else {
                TypedExprKind::FnRef(fid)
            },
            ty: fty,
            span,
        }
    }

    fn ensure_io_file_not_found_fault(&mut self) -> crate::c3::hir::FaultId {
        if let Some(fid) = self
            .modules
            .get("std::io")
            .and_then(|m| m.faults.get("FILE_NOT_FOUND"))
            .copied()
        {
            return fid;
        }
        if let Some(f) = self
            .faults
            .iter()
            .find(|f| f.qualified == "std::io::FILE_NOT_FOUND")
        {
            return f.id;
        }
        let fid = crate::c3::hir::FaultId(self.faults.len() as u32 + 1);
        self.faults.push(crate::c3::hir::FaultInfo {
            id: fid,
            name: String::from("FILE_NOT_FOUND"),
            qualified: String::from("std::io::FILE_NOT_FOUND"),
        });
        fid
    }

    pub(crate) fn check_lambda(
        &mut self,
        ret: Option<&crate::c3::ast::TypeExpr>,
        params: &[Param],
        attrs: &[crate::c3::ast::Attribute],
        body: &FnBody,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let signature = expected.and_then(|t| {
            let unw = self.types.unwrap_distinct(self.types.unwrap_optional(t));
            match &self.types.get(unw).kind {
                TypeKind::FnPtr { ret, params, .. } => Some((*ret, params.clone())),
                _ => None,
            }
        });
        let refused = || TypedExpr {
            kind: TypedExprKind::Const(ConstVal::Null),
            ty: expected.unwrap_or(TypeId::VOID_PTR),
            span,
        };
        if let Some((_, target_params)) = &signature
            && target_params.len() != params.len()
        {
            self.err(span, "The lambda doesn't match the required type.");
            return refused();
        }
        let cannot_infer =
            "Inferred lambda expressions cannot be used unless the type can be determined.";
        let Some(ret_ty) = ret
            .map(|t| self.resolve_type(t))
            .or_else(|| signature.as_ref().map(|(ret, _)| *ret))
        else {
            self.err(span, cannot_infer);
            return refused();
        };
        let mut fn_params = Vec::new();
        let mut param_tys = Vec::new();
        for (i, p) in params.iter().enumerate() {
            let Some(pty) =
                p.ty.as_ref()
                    .map(|t| self.resolve_type(t))
                    .or_else(|| signature.as_ref().map(|(_, params)| params[i]))
            else {
                self.err(span, cannot_infer);
                return refused();
            };
            param_tys.push(pty);
            fn_params.push(super::FnParamSig {
                name: p.name.clone(),
                ty: pty,
                default: None,
                vararg_elem: None,
                is_vararg_untyped: false,
                nonnull: p.is_ref,
                inout_mode: crate::c3::ast::ParamInOutMode::Any,
            });
        }
        let fty = self.types.make_fn_ptr(ret_ty, param_tys.clone(), false);

        let out_fn_ty = expected
            .map(|t| self.types.unwrap_optional(t))
            .filter(|&t| {
                matches!(self.types.get(t).kind, TypeKind::Distinct { .. })
                    && self.can_implicitly_convert(fty, self.types.unwrap_distinct(t))
            })
            .unwrap_or(fty);

        // Deduplicate macro-instantiated lambdas with identical source span and CT environment
        // so `square(3) == square(3)` and `static` locals inside them share one function instance.
        let cache_key = if self.macro_depth > 0 {
            let ct_sig = format!(
                "{}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
                self.cur_mod,
                self.macro_depth,
                self.ct_var_env,
                self.ct_var_types,
                self.ct_untyped_vars,
                self.ct_type_env,
                self.macro_unbound_ellipsis_params,
                ret_ty,
                param_tys
            );
            let k = (span.start, span.end, ct_sig);
            if let Some(&existing) = self.lambda_cache.get(&k) {
                return TypedExpr {
                    kind: TypedExprKind::FnRef(existing),
                    ty: out_fn_ty,
                    span,
                };
            }
            Some(k)
        } else {
            None
        };

        let lid = self.next_lambda_id;
        self.next_lambda_id += 1;
        let name = format!("__c3_lambda_{lid}");
        let fid = FnId(self.fn_sigs.len() as u32);
        self.fn_sigs.push(super::FnSig {
            is_extern: false,
            module: self.cur_mod.clone(),
            name: name.clone(),
            link_name: name.clone(),
            params: fn_params,
            is_variadic: false,
            ret: ret_ty,
            is_exported: false,
            is_external_linkage: false,
            is_nostrip: false,
            is_weak: false,
            is_stdlib: self.unit_is_stdlib(self.cur_unit_idx),
            is_noreturn: false,
            is_nodiscard: false,
            is_maydiscard: false,
            is_test: false,
            init_priority: None,
            finalizer_priority: None,
            opt_returns: None,
            requires: Vec::new(),
        });
        let tags = self.check_nested_tags(attrs);
        if !tags.is_empty() {
            self.fn_tags.insert(fid, tags);
        }
        let synthetic_ret = ret.cloned().unwrap_or_else(|| crate::c3::ast::TypeExpr {
            kind: crate::c3::ast::TypeExprKind::Named {
                path: alloc::vec![String::from("<inferred>")],
                generic_args: Vec::new(),
            },
            span,
        });
        let synthetic_decl = crate::c3::ast::FnDecl {
            is_extern: false,
            ret: synthetic_ret,
            receiver_type: None,
            name,
            name_span: span,
            generic_params: Vec::new(),
            params: params.to_vec(),
            is_variadic: false,
            attrs: attrs.to_vec(),
            contracts: Vec::new(),
            ref_params: Vec::new(),
            doc_contracts: None,
            body: Some(body.clone()),
            span,
        };
        if self.macro_depth > 0
            || !self.ct_var_env.is_empty()
            || !self.ct_var_types.is_empty()
            || !self.ct_untyped_vars.is_empty()
            || !self.ct_type_env.is_empty()
            || !self.ct_uninit_vars.is_empty()
            || !self.ct_uninit_types.is_empty()
            || !self.macro_unbound_ellipsis_params.is_empty()
        {
            self.lambda_ct_envs.insert(
                fid,
                super::LambdaCtEnv {
                    vars: self.ct_var_env.clone(),
                    var_types: self.ct_var_types.clone(),
                    untyped_vars: self.ct_untyped_vars.clone(),
                    types: self.ct_type_env.clone(),
                    uninit_vars: self.ct_uninit_vars.clone(),
                    uninit_types: self.ct_uninit_types.clone(),
                    unbound_ellipsis_params: self.macro_unbound_ellipsis_params.clone(),
                    macro_depth: self.macro_depth,
                },
            );
        }
        if let Some(k) = cache_key {
            self.lambda_cache.insert(k, fid);
        }
        self.pending_fn_bodies.push((
            self.cur_mod.clone(),
            self.eff_unit_idx(),
            fid,
            synthetic_decl,
        ));
        TypedExpr {
            kind: TypedExprKind::FnRef(fid),
            ty: out_fn_ty,
            span,
        }
    }

    pub(crate) fn has_macro_method_for_type(&mut self, oty: TypeId, name: &str) -> bool {
        let mut cands = alloc::vec![oty];
        let u = self.types.unwrap_distinct(oty);
        if u != oty {
            cands.push(u);
        }
        if let Some((ve, _)) = self.types.vector_info(u) {
            cands.push(self.types.make_vector(ve, 0));
        }
        for (_, anc) in self.types.inline_ancestors(oty) {
            cands.push(anc);
            let ua = self.types.unwrap_distinct(anc);
            if ua != anc {
                cands.push(ua);
            }
        }
        cands
            .into_iter()
            .any(|t| self.macro_methods.contains_key(&(t, String::from(name))))
    }
}

fn make_opt_fault_branch(
    opt_lid: crate::c3::hir::LocalId,
    oty: TypeId,
    out_ref: &TypedExpr,
    res_opt_ty: TypeId,
    ok_stmt: TypedStmt,
    span: Span,
) -> TypedStmt {
    make_opt_fault_branch_expr(
        TypedExpr {
            kind: TypedExprKind::Local(opt_lid),
            ty: oty,
            span,
        },
        out_ref,
        res_opt_ty,
        ok_stmt,
        span,
    )
}

fn make_opt_fault_branch_expr(
    opt_expr: TypedExpr,
    out_ref: &TypedExpr,
    res_opt_ty: TypeId,
    ok_stmt: TypedStmt,
    span: Span,
) -> TypedStmt {
    let fault_e = TypedExpr {
        kind: TypedExprKind::OptionalFault(Box::new(opt_expr)),
        ty: TypeId::FAULT,
        span,
    };
    TypedStmt {
        kind: TypedStmtKind::If {
            label_id: None,
            cond: TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Ne,
                    lhs: Box::new(fault_e.clone()),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Uint(0)),
                        ty: TypeId::FAULT,
                        span,
                    }),
                },
                ty: TypeId::BOOL,
                span,
            },
            then_br: Box::new(TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::Assign {
                        lhs: Box::new(out_ref.clone()),
                        rhs: Box::new(TypedExpr {
                            kind: TypedExprKind::OptionalErr(Box::new(fault_e)),
                            ty: res_opt_ty,
                            span,
                        }),
                    },
                    ty: res_opt_ty,
                    span,
                }),
                span,
            }),
            else_br: Some(Box::new(ok_stmt)),
        },
        span,
    }
}

fn binary_op_to_kind(op: BinaryOp) -> Option<OperatorKind> {
    Some(match op {
        BinaryOp::Add => OperatorKind::Add,
        BinaryOp::Sub => OperatorKind::Sub,
        BinaryOp::Mul => OperatorKind::Mul,
        BinaryOp::Div => OperatorKind::Div,
        BinaryOp::Mod => OperatorKind::Mod,
        BinaryOp::BitAnd => OperatorKind::BitAnd,
        BinaryOp::BitOr => OperatorKind::BitOr,
        BinaryOp::BitXor => OperatorKind::BitXor,
        BinaryOp::Shl => OperatorKind::Shl,
        BinaryOp::Shr => OperatorKind::Shr,
        BinaryOp::Eq => OperatorKind::Eq,
        BinaryOp::Ne => OperatorKind::Ne,
        BinaryOp::Lt | BinaryOp::Gt | BinaryOp::Le | BinaryOp::Ge => OperatorKind::Lt,
        _ => return None,
    })
}

fn parse_swizzle(name: &str, vec_len: u64) -> Option<Vec<u8>> {
    if name.is_empty() || name.len() > 16 {
        return None;
    }
    let mut lanes = Vec::with_capacity(name.len());
    let mut group: Option<u8> = None; // 0 = xyzw, 1 = rgba
    for b in name.bytes() {
        let (g, lane) = match b {
            b'x' => (0, 0u8),
            b'y' => (0, 1u8),
            b'z' => (0, 2u8),
            b'w' => (0, 3u8),
            b'r' => (1, 0u8),
            b'g' => (1, 1u8),
            b'b' => (1, 2u8),
            b'a' => (1, 3u8),
            _ => return None,
        };
        if let Some(prev) = group {
            if prev != g {
                return None;
            }
        } else {
            group = Some(g);
        }
        if u64::from(lane) >= vec_len {
            return None;
        }
        lanes.push(lane);
    }
    Some(lanes)
}
