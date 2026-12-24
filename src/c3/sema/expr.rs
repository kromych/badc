//! Expression type checking, method/macro resolution, and built-ins for C3.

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

enum MacroArgStep {
    Stmt(TypedStmt),
    OptCheck {
        opt_lid: crate::c3::hir::LocalId,
        opt_ty: TypeId,
        init: TypedExpr,
        span: Span,
    },
}

/// A member initializer before coercion: its offset, bit-field, member
/// type, value, and the unions its designator passes through.
type MemberInit = (
    u64,
    Option<crate::c3::types::BitFieldInfo>,
    TypeId,
    TypedExpr,
    Vec<crate::c3::hir::UnionPick>,
);

impl Analyzer {
    pub(crate) fn check_expr(&mut self, expr: &Expr, expected: Option<TypeId>) -> TypedExpr {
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

    /// The default value of parameter `key.2` of function `key.1` in module
    /// `key.0`, checked where a call omits it. A default value whose check
    /// reaches the same default again has none.
    fn check_default_value(
        &mut self,
        key: (String, String, usize),
        def_expr: &Expr,
        ty: TypeId,
    ) -> TypedExpr {
        if self.default_values.contains(&key) {
            let msg = format!("the default value of `{}` depends on itself", key.1);
            self.err(def_expr.span, msg);
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty,
                span: def_expr.span,
            };
        }
        self.default_values.insert(key.clone());
        let ce = self.check_expr(def_expr, Some(ty));
        self.default_values.remove(&key);
        ce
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
            ExprKind::TypeProp { ty, prop } => self.check_type_prop(ty, prop, expected, span),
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
            ExprKind::BuiltinCall { name, args } => self.check_builtin(name, args, span),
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
            ExprKind::CtDefined(sub) => {
                let ok = self
                    .eval_const_expr(&Expr {
                        kind: ExprKind::CtDefined(sub.clone()),
                        span,
                    })
                    .unwrap_or(ConstVal::Bool(false));
                TypedExpr {
                    kind: TypedExprKind::Const(ok),
                    ty: TypeId::BOOL,
                    span,
                }
            }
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
                let Some(frame) = self.macro_va_frames.pop() else {
                    self.err(span, "$vaarg used outside a variadic macro");
                    return TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(0)),
                        ty: expected.unwrap_or(TypeId::INT),
                        span,
                    };
                };
                let idx = idx_i as usize;
                let res = if let Some(arg) = frame.args.get(idx).cloned() {
                    self.with_caller_context(
                        frame.caller_mod.clone(),
                        frame.caller_scope_depth,
                        frame.caller_ret_depth,
                        frame.caller_owner_depth,
                        |this| this.check_expr(&arg, expected),
                    )
                } else {
                    self.err(
                        span,
                        format!("$vaarg[{idx}] out of bounds (len {})", frame.args.len()),
                    );
                    TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(0)),
                        ty: expected.unwrap_or(TypeId::INT),
                        span,
                    }
                };
                self.macro_va_frames.push(frame);
                res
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

    pub(crate) fn with_caller_context<R>(
        &mut self,
        eval_mod: String,
        scope_depth: usize,
        ret_depth: usize,
        owner_depth: usize,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let top_expr = self.macro_expr_frames.pop();
        let saved_mod = core::mem::replace(&mut self.cur_mod, eval_mod);
        let popped_scopes = if self.scopes.len() > scope_depth {
            self.scopes.split_off(scope_depth)
        } else {
            Vec::new()
        };
        let popped_rets = if self.macro_ret_stack.len() > ret_depth {
            self.macro_ret_stack.split_off(ret_depth)
        } else {
            Vec::new()
        };
        let popped_owners = if self.macro_owner_stack.len() > owner_depth {
            self.macro_owner_stack.split_off(owner_depth)
        } else {
            Vec::new()
        };
        let popped_floors = if self.macro_scope_floors.len() > owner_depth {
            self.macro_scope_floors.split_off(owner_depth)
        } else {
            Vec::new()
        };
        let popped_bound = if self.macro_bound_frames.len() > owner_depth {
            self.macro_bound_frames.split_off(owner_depth)
        } else {
            Vec::new()
        };
        let restored_unbound = if owner_depth == 0 {
            alloc::collections::BTreeSet::new()
        } else {
            self.macro_unbound_frames
                .get(owner_depth - 1)
                .cloned()
                .unwrap_or_default()
        };
        let saved_unbound =
            core::mem::replace(&mut self.macro_unbound_ellipsis_params, restored_unbound);
        let res = f(self);
        self.macro_unbound_ellipsis_params = saved_unbound;
        self.macro_bound_frames.extend(popped_bound);
        self.macro_scope_floors.extend(popped_floors);
        self.macro_owner_stack.extend(popped_owners);
        self.macro_ret_stack.extend(popped_rets);
        self.scopes.extend(popped_scopes);
        self.cur_mod = saved_mod;
        if let Some(ef) = top_expr {
            self.macro_expr_frames.push(ef);
        }
        res
    }

    /// The source text of the argument bound to the `#` parameter `param`,
    /// through `#` parameters passed on to other macros.
    pub(crate) fn stringify_hash_param(&mut self, param: &Expr) -> Option<String> {
        let ExprKind::Ident(name) = &param.kind else {
            return None;
        };
        let Some(binding) = (self.macro_expr_frames.iter().rev())
            .find_map(|f| f.get(name))
            .and_then(|o| o.as_ref())
            .cloned()
        else {
            self.err(
                param.span,
                format!("'{name}' could not be found, did you spell it right?"),
            );
            return None;
        };
        if matches!(&binding.expr.kind, ExprKind::Ident(n) if n.starts_with('#')) {
            return self.with_macro_binding_context(&binding, |this| {
                this.stringify_hash_param(&binding.expr)
            });
        }
        if binding.text.is_empty() {
            self.err(
                param.span,
                format!("'{name}' is bound to an expression without source text."),
            );
            return None;
        }
        Some(binding.text)
    }

    pub(crate) fn with_macro_binding_context<R>(
        &mut self,
        binding: &super::MacroExprBinding,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        if let Some(ref snap) = binding.snapshot {
            let saved_mod = core::mem::replace(&mut self.cur_mod, binding.eval_mod.clone());
            let saved_scopes = core::mem::replace(&mut self.scopes, snap.scopes.clone());
            let saved_floors =
                core::mem::replace(&mut self.macro_scope_floors, snap.scope_floors.clone());
            let saved_expr_frames =
                core::mem::replace(&mut self.macro_expr_frames, snap.expr_frames.clone());
            let saved_rets = core::mem::replace(&mut self.macro_ret_stack, snap.ret_stack.clone());
            let od = snap.owner_stack.len();
            let restored_unbound = if od == 0 {
                alloc::collections::BTreeSet::new()
            } else {
                self.macro_unbound_frames
                    .get(od - 1)
                    .cloned()
                    .unwrap_or_default()
            };
            let saved_unbound =
                core::mem::replace(&mut self.macro_unbound_ellipsis_params, restored_unbound);
            let popped_bound = if self.macro_bound_frames.len() > od {
                self.macro_bound_frames.split_off(od)
            } else {
                Vec::new()
            };
            let saved_owners =
                core::mem::replace(&mut self.macro_owner_stack, snap.owner_stack.clone());
            let res = f(self);
            self.macro_owner_stack = saved_owners;
            self.macro_bound_frames.extend(popped_bound);
            self.macro_unbound_ellipsis_params = saved_unbound;
            self.macro_ret_stack = saved_rets;
            self.macro_expr_frames = saved_expr_frames;
            self.macro_scope_floors = saved_floors;
            self.scopes = saved_scopes;
            self.cur_mod = saved_mod;
            return res;
        }
        self.with_caller_context(
            binding.eval_mod.clone(),
            binding.caller_scope_depth,
            binding.caller_ret_depth,
            binding.caller_owner_depth,
            f,
        )
    }

    fn check_ident(&mut self, name: &str, expected: Option<TypeId>, span: Span) -> TypedExpr {
        if let Some(binding) = self
            .macro_expr_frames
            .last()
            .and_then(|frame| frame.get(name))
            .and_then(|o| o.as_ref())
            .cloned()
        {
            return self.with_macro_binding_context(&binding, |this| {
                this.check_expr(&binding.expr, expected)
            });
        }
        if !self.in_defined_probe && self.ct_uninit_vars.contains(name) {
            self.err(
                span,
                format!("The compile time variable '{name}' has not been initialized yet."),
            );
        }
        if !self.in_defined_probe && self.ct_uninit_types.contains(name) {
            self.err(span, format!("You need to assign a type to '{name}'."));
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: expected.unwrap_or(TypeId::TYPEID),
                span,
            };
        }
        // Static contracts bind ordinary parameter names in the same
        // environment as compile-time variables.
        if let Some(cv) = self.ct_var_env.get(name).cloned() {
            let explicit_ty = self.ct_var_types.get(name).copied();
            return self.materialize_const_val(cv, explicit_ty, expected, span);
        }
        if self.macro_unbound_ellipsis_params.contains(name) {
            self.err(span, format!("'{name}' could not be found."));
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: expected.unwrap_or(TypeId::INT),
                span,
            };
        }
        if let Some((binding, ty)) = self.lookup_scope(name) {
            return match binding {
                ScopeBinding::Local(lid) => {
                    if self.evaluating_local_init == Some(lid) && self.in_addr_of_operand == 0 {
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
            };
        }
        if let Some(cv) = self.generic_const_env.get(name).cloned() {
            let ty = (self.generic_const_types.get(name).copied())
                .unwrap_or_else(|| self.const_default_type(&cv));
            return TypedExpr {
                kind: TypedExprKind::Const(cv),
                ty,
                span,
            };
        }
        // A constset's member value names its members with the underlying type.
        if let Some((et, _)) = self.enum_layout_progress
            && let TypeKind::Enum(ref el) = self.types.get(et).kind
            && let Some(idx) = el.variants.iter().position(|v| v.name == name)
        {
            self.note_enum_member_read(et, idx);
            let v = &el.variants[idx];
            let cv = v.const_value.clone().unwrap_or(ConstVal::Int(v.value));
            return TypedExpr {
                kind: TypedExprKind::Const(cv),
                ty: el.backing,
                span,
            };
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
                return TypedExpr {
                    kind: TypedExprKind::Const(cv),
                    ty: et,
                    span,
                };
            }
        }
        if let Some((owner, id)) = self.find_const_in_scope(name)
            && let Some(e) = self.const_use(id, span)
        {
            self.check_visibility(&owner, name, span);
            return e;
        }
        if let Some(fid) = self.lookup_fault_in_scope(name) {
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Fault(fid.0)),
                ty: TypeId::FAULT,
                span,
            };
        }
        if let Some((owner, gid)) = self.lookup_global_in_scope_with_mod(name) {
            self.use_named_global(gid, span);
            self.check_visibility(&owner, name, span);
            self.check_pure_global(gid, span);
            let ty = self.globals[gid.0 as usize].ty;
            return TypedExpr {
                kind: TypedExprKind::Global(gid),
                ty,
                span,
            };
        }
        if let Some((owner, fid)) = self.lookup_fn_in_scope_with_mod(name) {
            self.check_visibility(&owner, name, span);
            return self.fn_ref_expr(fid, span);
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
            return res;
        }
        if let Some((alias_mod, alias_expr)) = self.lookup_expr_alias_in_scope(name)
            && self.macro_depth < 32
        {
            self.macro_depth += 1;
            let saved_mod = core::mem::replace(&mut self.cur_mod, alias_mod);
            let res = self.check_expr(&alias_expr, expected);
            self.cur_mod = saved_mod;
            self.macro_depth -= 1;
            return res;
        }
        // Check enum variant when expected type is an enum.
        if let Some(et) = expected
            && let TypeKind::Enum(ref el) = self.types.get(et).kind
            && let Some(idx) = el.variants.iter().position(|v| v.name == name)
        {
            self.note_enum_member_read(et, idx);
            let v = &el.variants[idx];
            let cv = v.const_value.clone().unwrap_or(ConstVal::Int(v.value));
            return TypedExpr {
                kind: TypedExprKind::Const(cv),
                ty: et,
                span,
            };
        }
        // Type name used as a value evaluates to its `typeid` (e.g. `v.type != $Type`, `case MyType:`).
        if let Some(&tid) = self
            .ct_type_env
            .get(name)
            .or_else(|| self.generic_type_env.get(name))
        {
            if tid.is_ct_only() {
                self.err(
                    span,
                    format!(
                        "You cannot take the typeid of a compile time type '{}'.",
                        super::eval::short_type_display(&self.types, tid)
                    ),
                );
            }
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Typeid(self.types.stable_typeid(tid))),
                ty: TypeId::TYPEID,
                span,
            };
        }
        if let Some((_, tid)) = self.check_ambiguous_unqualified_type(name, span) {
            if tid.is_ct_only() {
                self.err(
                    span,
                    format!(
                        "You cannot take the typeid of a compile time type '{}'.",
                        super::eval::short_type_display(&self.types, tid)
                    ),
                );
            }
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Typeid(self.types.stable_typeid(tid))),
                ty: TypeId::TYPEID,
                span,
            };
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
            return self.check_type_prop(&te, &segments[1], None, span);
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

    fn check_unary(
        &mut self,
        op: UnaryOp,
        sub: &Expr,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        match op {
            UnaryOp::AddrOf => self.check_addr_of(sub, span),
            UnaryOp::TempAddrOf => {
                let e = self.check_expr(sub, None);
                if self.types.is_optional(e.ty) {
                    return self.lift_one_opt(e, span, |this, inner| {
                        let it = inner.ty;
                        let pty = this.types.make_ptr(it);
                        let (init_stmt, storage_ref) =
                            this.alloc_temp_storage("__c3_tmp", it, inner, false, span);
                        TypedExpr {
                            kind: TypedExprKind::BlockExpr {
                                stmts: alloc::vec![init_stmt],
                                value: Some(Box::new(TypedExpr {
                                    kind: TypedExprKind::AddrOf(Box::new(storage_ref)),
                                    ty: pty,
                                    span,
                                })),
                            },
                            ty: pty,
                            span,
                        }
                    });
                }
                let ety = e.ty;
                let pty = self.types.make_ptr(ety);
                let (init_stmt, storage_ref) =
                    self.alloc_temp_storage("__c3_tmp", ety, e, false, span);
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: alloc::vec![init_stmt],
                        value: Some(Box::new(TypedExpr {
                            kind: TypedExprKind::AddrOf(Box::new(storage_ref)),
                            ty: pty,
                            span,
                        })),
                    },
                    ty: pty,
                    span,
                }
            }
            UnaryOp::Deref => {
                let ptr_name = Self::expr_display_name(sub);
                let saved_ao = core::mem::replace(&mut self.in_addr_of_operand, 0);
                let e = self.check_expr(sub, None);
                self.in_addr_of_operand = saved_ao;
                if self.types.is_optional(e.ty) {
                    return self.lift_one_opt(e, span, |this, inner| {
                        let elem = this.types.ptr_elem(inner.ty).unwrap_or_else(|| {
                            this.err(
                                span,
                                format!("cannot dereference `{}`", this.types.type_name(inner.ty)),
                            );
                            TypeId::INT
                        });
                        this.wrap_deref_safety(inner, elem, ptr_name, span)
                    });
                }
                let elem = self.types.ptr_elem(e.ty).unwrap_or_else(|| {
                    self.err(
                        span,
                        format!("cannot dereference `{}`", self.types.type_name(e.ty)),
                    );
                    TypeId::INT
                });
                if matches!(e.kind, TypedExprKind::Const(ConstVal::Null)) {
                    self.err(
                        sub.span,
                        "This value is known to be null so you cannot dereference it.",
                    );
                }
                if elem == TypeId::VOID {
                    self.err(span, "cannot dereference `void*`");
                }
                let res = self.wrap_deref_safety(e, elem, ptr_name, span);
                self.check_out_param_read(&res, span);
                res
            }
            UnaryOp::MaybeDeref => {
                let ptr_name = Self::expr_display_name(sub);
                let e = self.check_lvalue_expr(sub);
                if self.types.is_optional(e.ty) {
                    return self.lift_one_opt(e, span, |this, inner| {
                        if let Some(elem) = this.types.ptr_elem(inner.ty) {
                            let res = this.wrap_deref_safety(inner, elem, ptr_name, span);
                            this.check_out_param_read(&res, span);
                            res
                        } else {
                            inner
                        }
                    });
                }
                if let Some(elem) = self.types.ptr_elem(e.ty) {
                    let res = self.wrap_deref_safety(e, elem, ptr_name, span);
                    self.check_out_param_read(&res, span);
                    res
                } else {
                    e
                }
            }
            UnaryOp::Pos => {
                let e = self.check_expr(sub, expected);
                let non_opt = self.types.unwrap_optional(e.ty);
                let u = self.types.underlying_repr(non_opt);
                let (has_neg_ov, _) = self.with_speculative_probe(|this| {
                    let dummy = TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(0)),
                        ty: non_opt,
                        span,
                    };
                    this.try_unary_operator(OperatorKind::Neg, dummy, span)
                        .is_some()
                });
                let ok_pos = has_neg_ov
                    || self.types.is_int(u)
                    || self.types.is_float(u)
                    || self.types.vector_info(u).is_some_and(|(ve, _)| {
                        let vu = self.types.underlying_repr(ve);
                        self.types.is_int(vu) || self.types.is_float(vu)
                    });
                if !ok_pos {
                    self.err(
                        span,
                        format!("cannot apply unary `+` to `{}`", self.types.type_name(e.ty)),
                    );
                }
                e
            }
            UnaryOp::Neg => {
                if let ExprKind::IntLit(v, IntSuffix::None | IntSuffix::NonDecimal) = sub.kind
                    && v <= (1u128 << 127)
                    && expected.is_none_or(|et| {
                        let b = self.types.unwrap_distinct(self.types.unwrap_optional(et));
                        !matches!(
                            self.types.get(b).kind,
                            TypeKind::Int { .. } | TypeKind::Float { .. }
                        )
                    })
                {
                    let ty = if v <= 0x8000_0000 {
                        TypeId::INT
                    } else if v <= 0x8000_0000_0000_0000 {
                        TypeId::LONG
                    } else {
                        TypeId::INT128
                    };
                    return TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(v.wrapping_neg() as i128)),
                        ty,
                        span,
                    };
                }
                let e = self.check_expr(sub, expected);
                if self.types.is_optional(e.ty) {
                    return self.lift_one_opt(e, span, |this, inner| {
                        this.check_unary_typed(UnaryOp::Neg, inner, span)
                    });
                }
                self.check_unary_typed(UnaryOp::Neg, e, span)
            }
            UnaryOp::BitNot => {
                let e = self.check_expr(sub, expected);
                if self.types.is_optional(e.ty) {
                    return self.lift_one_opt(e, span, |this, inner| {
                        this.check_unary_typed(UnaryOp::BitNot, inner, span)
                    });
                }
                self.check_unary_typed(UnaryOp::BitNot, e, span)
            }
            UnaryOp::LogNot => {
                let e = self.check_expr(sub, None);
                if self.types.is_optional(e.ty) {
                    return self.lift_one_opt(e, span, |this, inner| {
                        this.check_unary_typed(UnaryOp::LogNot, inner, span)
                    });
                }
                self.check_unary_typed(UnaryOp::LogNot, e, span)
            }
            UnaryOp::PreInc | UnaryOp::PreDec | UnaryOp::PostInc | UnaryOp::PostDec => {
                let eval_sub: Option<Expr> = if let ExprKind::CtEval(inner) = &sub.kind {
                    self.eval_const_str_name(inner)
                        .filter(|s| !s.contains("::"))
                        .map(|s| Expr {
                            kind: ExprKind::Ident(s),
                            span: sub.span,
                        })
                } else {
                    None
                };
                let sub = eval_sub.as_ref().unwrap_or(sub);
                if let ExprKind::Ident(name) = &sub.kind
                    && let Some(binding) = self
                        .macro_expr_frames
                        .last()
                        .and_then(|f| f.get(name))
                        .and_then(|o| o.as_ref())
                        .cloned()
                {
                    return self.with_macro_binding_context(&binding, |this| {
                        this.check_unary(op, &binding.expr, expected, span)
                    });
                }
                let delta = if matches!(op, UnaryOp::PreInc | UnaryOp::PostInc) {
                    1
                } else {
                    -1
                };
                let is_post = matches!(op, UnaryOp::PostInc | UnaryOp::PostDec);
                if let Some(ct_res) = self.try_check_ct_inc_dec(sub, delta, is_post, expected, span)
                {
                    return ct_res;
                }
                if let ExprKind::Index {
                    base,
                    index,
                    from_end,
                } = &sub.kind
                    && let Some(res) = self
                        .try_check_op_index_inc_dec(base, index, *from_end, delta, is_post, span)
                {
                    return res;
                }
                let Ok(e) = self.check_lvalue_for_mutation(sub, span) else {
                    return TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(0)),
                        ty: expected.unwrap_or(TypeId::INT),
                        span,
                    };
                };
                self.check_out_param_read(&e, span);
                self.check_lvalue_write_allowed(&e, span);
                if let TypedExprKind::VectorSwizzle {
                    ref base,
                    ref lanes,
                } = e.kind
                {
                    if !self.is_mutable_lvalue(base) {
                        self.err(span, "cannot increment/decrement non-lvalue vector swizzle");
                    }
                    let swiz_ty = e.ty;
                    let elem_ty = self
                        .types
                        .vector_info(swiz_ty)
                        .map(|(et, _)| et)
                        .unwrap_or(TypeId::INT);
                    let (mut setup, base_once) = self.stabilize_lvalue((**base).clone(), span);
                    let cur = TypedExpr {
                        kind: TypedExprKind::VectorSwizzle {
                            base: Box::new(base_once.clone()),
                            lanes: lanes.clone(),
                        },
                        ty: swiz_ty,
                        span,
                    };
                    let old_lid = self.alloc_local(String::from("__sw_old"), swiz_ty, false);
                    setup.push(TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: old_lid,
                            init: Some(cur),
                            zero_init: false,
                        },
                        span,
                    });
                    let old_ref = TypedExpr {
                        kind: TypedExprKind::Local(old_lid),
                        ty: swiz_ty,
                        span,
                    };
                    let step_scalar = TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(1)),
                        ty: TypeId::INT,
                        span,
                    };
                    let step_coerced = self.coerce_expr(step_scalar, elem_ty);
                    let step_vec = TypedExpr {
                        kind: TypedExprKind::VectorSplat(Box::new(step_coerced)),
                        ty: swiz_ty,
                        span,
                    };
                    let bin_op = if delta > 0 {
                        BinaryOp::Add
                    } else {
                        BinaryOp::Sub
                    };
                    let updated = TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: bin_op,
                            lhs: Box::new(old_ref.clone()),
                            rhs: Box::new(step_vec),
                        },
                        ty: swiz_ty,
                        span,
                    };
                    let new_lid = self.alloc_local(String::from("__sw_new"), swiz_ty, false);
                    setup.push(TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: new_lid,
                            init: Some(updated),
                            zero_init: false,
                        },
                        span,
                    });
                    let new_ref = TypedExpr {
                        kind: TypedExprKind::Local(new_lid),
                        ty: swiz_ty,
                        span,
                    };
                    let write_back = TypedExpr {
                        kind: TypedExprKind::VectorSwizzleAssign {
                            base: Box::new(base_once),
                            lanes: lanes.clone(),
                            rhs: Box::new(new_ref.clone()),
                        },
                        ty: swiz_ty,
                        span,
                    };
                    setup.push(TypedStmt {
                        kind: TypedStmtKind::Expr(write_back),
                        span,
                    });
                    return TypedExpr {
                        kind: TypedExprKind::BlockExpr {
                            stmts: setup,
                            value: Some(Box::new(if is_post { old_ref } else { new_ref })),
                        },
                        ty: swiz_ty,
                        span,
                    };
                }
                let ty = e.ty;
                if !self.is_mutable_lvalue(&e) {
                    self.err(span, "cannot increment/decrement non-lvalue expression");
                }
                let unw_inc = self.types.unwrap_distinct(self.types.unwrap_optional(ty));
                let u_inc = self.types.underlying_repr(unw_inc);
                let ok_inc = !matches!(self.types.get(unw_inc).kind, TypeKind::Bitstruct(_))
                    && (self.types.is_int(u_inc)
                        || self.types.is_float(u_inc)
                        || self.types.is_ptr(u_inc)
                        || self.types.vector_info(u_inc).is_some_and(|(ve, _)| {
                            let vu = self.types.underlying_repr(ve);
                            self.types.is_int(vu)
                                || self.types.is_float(vu)
                                || self.types.is_ptr(vu)
                        }));
                if !ok_inc {
                    self.err(
                        span,
                        format!("cannot increment/decrement `{}`", self.types.type_name(ty)),
                    );
                }
                if let Some((ve, _)) = self.types.vector_info(u_inc)
                    && self.types.is_ptr(ve)
                {
                    let (mut setup, l_once) = self.stabilize_lvalue(e, span);
                    let old_lid = self.alloc_local(String::from("__pvec_old"), ty, false);
                    setup.push(TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: old_lid,
                            init: Some(l_once.clone()),
                            zero_init: false,
                        },
                        span,
                    });
                    let old_ref = TypedExpr {
                        kind: TypedExprKind::Local(old_lid),
                        ty,
                        span,
                    };
                    let bin_op = if delta > 0 {
                        BinaryOp::Add
                    } else {
                        BinaryOp::Sub
                    };
                    let one = TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(1)),
                        ty: TypeId::INT,
                        span,
                    };
                    let next_val = self.check_vector_binary(bin_op, old_ref.clone(), one, span);
                    let new_lid = self.alloc_local(String::from("__pvec_new"), ty, false);
                    setup.push(TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: new_lid,
                            init: Some(next_val),
                            zero_init: false,
                        },
                        span,
                    });
                    let new_ref = TypedExpr {
                        kind: TypedExprKind::Local(new_lid),
                        ty,
                        span,
                    };
                    setup.push(TypedStmt {
                        kind: TypedStmtKind::Expr(TypedExpr {
                            kind: TypedExprKind::Assign {
                                lhs: Box::new(l_once),
                                rhs: Box::new(new_ref.clone()),
                            },
                            ty,
                            span,
                        }),
                        span,
                    });
                    return TypedExpr {
                        kind: TypedExprKind::BlockExpr {
                            stmts: setup,
                            value: Some(Box::new(if is_post { old_ref } else { new_ref })),
                        },
                        ty,
                        span,
                    };
                }
                TypedExpr {
                    kind: TypedExprKind::IncDec {
                        target: Box::new(e),
                        delta,
                        is_post,
                    },
                    ty,
                    span,
                }
            }
        }
    }

    fn check_unary_typed(&mut self, op: UnaryOp, e: TypedExpr, span: Span) -> TypedExpr {
        match op {
            UnaryOp::Neg => {
                if let Some(op_call) = self.try_unary_operator(OperatorKind::Neg, e.clone(), span) {
                    return op_call;
                }
                let u = self.types.underlying_repr(e.ty);
                let ok_neg = self.types.is_int(u)
                    || self.types.is_float(u)
                    || self.types.vector_info(u).is_some_and(|(ve, _)| {
                        let vu = self.types.underlying_repr(ve);
                        self.types.is_int(vu) || self.types.is_float(vu)
                    });
                if !ok_neg {
                    self.err(
                        span,
                        format!("cannot apply unary `-` to `{}`", self.types.type_name(e.ty)),
                    );
                }
                let ty = self.promote_arith_type(e.ty);
                let e = self.coerce_expr(e, ty);
                TypedExpr {
                    kind: TypedExprKind::Unary {
                        op: TypedUnaryOp::Neg,
                        expr: Box::new(e),
                    },
                    ty,
                    span,
                }
            }
            UnaryOp::BitNot => {
                if let Some(op_call) =
                    self.try_unary_operator(OperatorKind::BitNot, e.clone(), span)
                {
                    return op_call;
                }
                let ty = e.ty;
                let u = self.types.underlying_repr(ty);
                let unw = self.types.unwrap_distinct(ty);
                let is_bs = matches!(self.types.get(unw).kind, TypeKind::Bitstruct(_));
                let ok_bitnot = self.types.is_int(u)
                    || self.types.is_bool(u)
                    || is_bs
                    || self.types.vector_info(u).is_some_and(|(ve, _)| {
                        let vu = self.types.underlying_repr(ve);
                        self.types.is_int(vu) || self.types.is_bool(vu)
                    });
                if !ok_bitnot {
                    self.err(
                        span,
                        format!("cannot apply `~` to `{}`", self.types.type_name(ty)),
                    );
                }
                // C3: `~` on a constant or compound-literal bitstruct (`~(Flags){}`, `~FLAGS`)
                // inverts only the declared bitstruct fields, whereas runtime `~flags` inverts all backing bits.
                let is_const_bs = is_bs
                    && (matches!(
                        e.kind,
                        TypedExprKind::Const(_) | TypedExprKind::StructLit { .. }
                    ) || matches!(e.kind, TypedExprKind::Local(lid) if self.local_const_vals.contains_key(&lid))
                        || matches!(e.kind, TypedExprKind::Global(gid) if self.globals[gid.0 as usize].is_const));
                if is_const_bs
                    && let TypeKind::Bitstruct(ref bl) = self.types.get(unw).kind.clone()
                    && let Some((bits, _)) = self.types.int_info(bl.backing)
                    && bits <= 64
                {
                    let mut mask = 0u64;
                    for &(_, _, lo, w) in &bl.fields {
                        if w >= 64 {
                            mask = u64::MAX;
                        } else if w > 0 && lo < 64 {
                            mask |= ((1u64 << w) - 1) << lo;
                        }
                    }
                    let inv = TypedExpr {
                        kind: TypedExprKind::Unary {
                            op: TypedUnaryOp::BitNot,
                            expr: Box::new(e),
                        },
                        ty,
                        span,
                    };
                    return TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: BinaryOp::BitAnd,
                            lhs: Box::new(inv),
                            rhs: Box::new(TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Uint(u128::from(mask))),
                                ty,
                                span,
                            }),
                        },
                        ty,
                        span,
                    };
                }
                let res_ty = self.promote_arith_type(ty);
                let e = self.coerce_expr(e, res_ty);
                TypedExpr {
                    kind: TypedExprKind::Unary {
                        op: TypedUnaryOp::BitNot,
                        expr: Box::new(e),
                    },
                    ty: res_ty,
                    span,
                }
            }
            UnaryOp::LogNot => {
                let unw_ln = self.types.unwrap_distinct(e.ty);
                if matches!(
                    self.types.get(unw_ln).kind,
                    TypeKind::Struct(_) | TypeKind::Array { .. } | TypeKind::Void
                ) {
                    self.err(
                        span,
                        format!("cannot apply `!` to `{}`", self.types.type_name(e.ty)),
                    );
                }
                if let Some((elem_ty, len)) = self.types.vector_info(e.ty) {
                    let bvec_ty = self.types.make_vector(TypeId::BOOL, len);
                    let as_bvec = if self.types.is_bool(self.types.underlying_repr(elem_ty)) {
                        e
                    } else {
                        let from = e.ty;
                        TypedExpr {
                            kind: TypedExprKind::Cast {
                                expr: Box::new(e),
                                from,
                                to: bvec_ty,
                            },
                            ty: bvec_ty,
                            span,
                        }
                    };
                    return TypedExpr {
                        kind: TypedExprKind::Unary {
                            op: TypedUnaryOp::LogNot,
                            expr: Box::new(as_bvec),
                        },
                        ty: bvec_ty,
                        span,
                    };
                }
                let e = self.coerce_to_bool(e);
                TypedExpr {
                    kind: TypedExprKind::Unary {
                        op: TypedUnaryOp::LogNot,
                        expr: Box::new(e),
                    },
                    ty: TypeId::BOOL,
                    span,
                }
            }
            _ => e,
        }
    }

    fn check_binary(
        &mut self,
        op: BinaryOp,
        lhs: &Expr,
        rhs: &Expr,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        if matches!(op, BinaryOp::CtAnd | BinaryOp::CtOr) {
            return self.check_ct_and_or(op == BinaryOp::CtAnd, lhs, rhs, span);
        }
        if op == BinaryOp::CtConcat {
            return self.check_ct_concat(lhs, rhs, expected, span);
        }
        if matches!(op, BinaryOp::LogAnd | BinaryOp::LogOr) {
            let l = self.check_expr(lhs, None);
            let r = if op == BinaryOp::LogAnd {
                let mut narrows = Vec::new();
                self.collect_try_opt_locals(lhs, &mut narrows);
                if narrows.is_empty() {
                    self.check_expr(rhs, None)
                } else {
                    let saved = self.unwrapped_opt_locals.clone();
                    for (lid, inner) in narrows {
                        self.unwrapped_opt_locals.insert(lid, inner);
                    }
                    let rv = self.check_expr(rhs, None);
                    self.unwrapped_opt_locals = saved;
                    rv
                }
            } else {
                self.check_expr(rhs, None)
            };
            if self.types.is_optional(l.ty) || self.types.is_optional(r.ty) {
                return self.lift_logical_opt(op, l, r, span);
            }
            let l = self.coerce_to_bool(l);
            let r = self.coerce_to_bool(r);
            return TypedExpr {
                kind: TypedExprKind::Binary {
                    op,
                    lhs: Box::new(l),
                    rhs: Box::new(r),
                },
                ty: TypeId::BOOL,
                span,
            };
        }
        let enum_hint = expected
            .map(|t| self.types.unwrap_optional(t))
            .filter(|&t| {
                matches!(
                    self.types.get(self.types.unwrap_distinct(t)).kind,
                    TypeKind::Enum(_)
                )
            });
        if matches!(lhs.kind, ExprKind::InitList(_)) && !matches!(rhs.kind, ExprKind::InitList(_)) {
            let r = self.check_expr(rhs, enum_hint);
            let r_unwrapped = self.types.unwrap_optional(r.ty);
            let l = self.check_expr(lhs, Some(r_unwrapped));
            return self.check_binary_typed(op, l, r, span);
        }
        let l = self.check_expr(lhs, enum_hint);
        let l_unwrapped = self.types.unwrap_optional(l.ty);
        let custom_op_rhs_ty = if matches!(
            self.types.get(l_unwrapped).kind,
            TypeKind::Distinct { .. } | TypeKind::Struct(_)
        ) && let Some(ok) = binary_op_to_kind(op)
        {
            let lookup_k = |k: OperatorKind| {
                self.operators
                    .get(&(l_unwrapped, k))
                    .or_else(|| self.symmetric_ops.get(&(l_unwrapped, k)))
                    .and_then(|v| v.first().copied())
            };
            let fid_opt = lookup_k(ok).or_else(|| {
                if ok == OperatorKind::Ne {
                    lookup_k(OperatorKind::Eq)
                } else {
                    None
                }
            });
            fid_opt.map(|fid| {
                self.fn_sigs
                    .get(fid.0 as usize)
                    .and_then(|s| s.params.get(1))
                    .map(|p| p.ty)
            })
        } else {
            None
        };
        let has_custom_op = custom_op_rhs_ty.is_some();
        let rhs_arg = self.vaarg_source(rhs);
        let rhs_eff = self.resolve_macro_expr_kind(rhs_arg.as_ref().unwrap_or(rhs));
        let rhs_is_enum_ident = matches!(rhs_eff.kind, ExprKind::Ident(_))
            && matches!(
                self.types.get(self.types.unwrap_distinct(l_unwrapped)).kind,
                TypeKind::Enum(_)
            );
        let rhs_infer_from_l = matches!(rhs_eff.kind, ExprKind::InitList(_))
            || rhs_is_enum_ident
            || (matches!(rhs_eff.kind, ExprKind::StringLit(_) | ExprKind::BytesLit(_))
                && (self.types.is_ptr(l_unwrapped)
                    || self.types.is_slice(l_unwrapped)
                    || self.types.array_info(l_unwrapped).is_some()));
        let r_expected = if let Some(op_pty) = custom_op_rhs_ty {
            if matches!(rhs_eff.kind, ExprKind::InitList(_)) {
                op_pty.or(enum_hint).or(Some(l_unwrapped))
            } else if rhs_infer_from_l {
                enum_hint.or(Some(l_unwrapped))
            } else {
                None
            }
        } else if !has_custom_op && rhs_infer_from_l {
            enum_hint.or(Some(l_unwrapped))
        } else if !has_custom_op
            && !matches!(op, BinaryOp::Shl | BinaryOp::Shr)
            && matches!(self.types.get(l_unwrapped).kind, TypeKind::Int { .. })
            && let ExprKind::IntLit(v, IntSuffix::None | IntSuffix::NonDecimal) = rhs_eff.kind
        {
            let prom = self.promote_arith_type(l_unwrapped);
            let fits = match self.types.get(prom).kind {
                TypeKind::Int { bits, signed } => {
                    let max = if signed {
                        (1u128 << (bits - 1)) - 1
                    } else if bits >= 128 {
                        u128::MAX
                    } else {
                        (1u128 << bits) - 1
                    };
                    v <= max
                }
                _ => false,
            };
            if fits {
                enum_hint.or(Some(prom))
            } else {
                enum_hint
            }
        } else {
            enum_hint
        };
        let r = self.check_expr(rhs, r_expected);
        if !self.types.is_optional(l.ty)
            && !self.types.is_optional(r.ty)
            && let Some(mac_res) = self.try_binary_macro_operator(op, lhs, rhs, l.ty, r.ty, span)
        {
            return mac_res;
        }
        self.check_binary_typed(op, l, r, span)
    }

    /// The caller's argument a `$vaarg[i]` names in the innermost variadic macro.
    pub(crate) fn vaarg_source(&mut self, expr: &Expr) -> Option<Expr> {
        let ExprKind::CtVaarg(idx_e) = &expr.kind else {
            return None;
        };
        let err_mark = self.errors.len();
        let idx = self.eval_const_int(idx_e);
        self.errors.truncate(err_mark);
        let idx = usize::try_from(idx?).ok()?;
        self.macro_va_frames.last()?.args.get(idx).cloned()
    }

    pub(crate) fn resolve_macro_expr_kind<'a>(&'a self, mut expr: &'a Expr) -> &'a Expr {
        let mut frame_idx = self.macro_expr_frames.len();
        while frame_idx > 0 {
            let ExprKind::Ident(name) = &expr.kind else {
                break;
            };
            if let Some(Some(binding)) = self.macro_expr_frames[frame_idx - 1].get(name.as_str()) {
                expr = &binding.expr;
                frame_idx -= 1;
            } else {
                break;
            }
        }
        expr
    }

    fn try_binary_macro_operator(
        &mut self,
        op: BinaryOp,
        lhs_ast: &Expr,
        rhs_ast: &Expr,
        lty: TypeId,
        rty: TypeId,
        span: Span,
    ) -> Option<TypedExpr> {
        let ok = binary_op_to_kind(op)?;
        let try_list = |this: &mut Self,
                        recv_ty: TypeId,
                        arg_ty: TypeId,
                        kind: OperatorKind,
                        sym: bool|
         -> Option<(String, usize, MacroDecl)> {
            let entries = this.macro_operators.get(&(recv_ty, kind, sym))?.clone();
            let unw_arg = this.types.unwrap_inline_distinct(arg_ty);
            for (mmod, munit, mdecl) in &entries {
                let Some(p1) = mdecl.params.get(1) else {
                    continue;
                };
                if let Some(p1_ty) = this.resolve_macro_param_ty(mmod, p1) {
                    if p1_ty == arg_ty || p1_ty == unw_arg {
                        return Some((mmod.clone(), *munit, mdecl.clone()));
                    }
                } else {
                    return Some((mmod.clone(), *munit, mdecl.clone()));
                }
            }
            let mut conv_matches: Vec<(String, usize, MacroDecl, TypeId)> = Vec::new();
            for (mmod, munit, mdecl) in entries {
                let Some(p1) = mdecl.params.get(1) else {
                    continue;
                };
                if let Some(p1_ty) = this.resolve_macro_param_ty(&mmod, p1)
                    && this.can_implicitly_convert(arg_ty, p1_ty)
                    && !conv_matches.iter().any(|(_, _, _, t)| *t == p1_ty)
                {
                    conv_matches.push((mmod, munit, mdecl, p1_ty));
                }
            }
            if conv_matches.len() > 1 {
                this.err(
                    span,
                    "This operator expression is ambiguous and has more than one candidate method.",
                );
            }
            conv_matches
                .into_iter()
                .next()
                .map(|(m, u, d, _)| (m, u, d))
        };
        let lookup_pair = |this: &mut Self, kind: OperatorKind| {
            if let Some(hit) = try_list(this, lty, rty, kind, false)
                .or_else(|| try_list(this, lty, rty, kind, true))
            {
                return Some((hit, false));
            }
            if let Some(hit) = try_list(this, rty, lty, kind, true) {
                return Some((hit, true));
            }
            None
        };
        let (found, invert) = if let Some(hit) = lookup_pair(self, ok) {
            (hit, false)
        } else if ok == OperatorKind::Ne
            && let Some(hit) = lookup_pair(self, OperatorKind::Eq)
        {
            (hit, true)
        } else {
            return None;
        };
        let ((mmod, munit, mdecl), swapped) = found;
        let (first_ast, second_ast) = if swapped {
            (rhs_ast, lhs_ast)
        } else {
            (lhs_ast, rhs_ast)
        };
        let args = alloc::vec![
            CallArg {
                name: None,
                name_expr: None,
                is_splat: false,
                value: first_ast.clone(),
                span: first_ast.span,
                text: String::new(),
            },
            CallArg {
                name: None,
                name_expr: None,
                is_splat: false,
                value: second_ast.clone(),
                span: second_ast.span,
                text: String::new(),
            },
        ];
        let res = self.expand_macro_call((&mmod, munit), &mdecl, None, &args, None, None, span);
        if invert {
            let b = self.coerce_to_bool(res);
            Some(TypedExpr {
                kind: TypedExprKind::Unary {
                    op: TypedUnaryOp::LogNot,
                    expr: Box::new(b),
                },
                ty: TypeId::BOOL,
                span,
            })
        } else {
            Some(res)
        }
    }

    fn lift_logical_opt(
        &mut self,
        op: BinaryOp,
        l: TypedExpr,
        r: TypedExpr,
        span: Span,
    ) -> TypedExpr {
        let is_and = op == BinaryOp::LogAnd;
        let opt_bool = self.types.make_optional(TypeId::BOOL);
        let out_lid = self.alloc_local(String::from("__opt_logic"), opt_bool, false);
        let out_ref = TypedExpr {
            kind: TypedExprKind::Local(out_lid),
            ty: opt_bool,
            span,
        };
        let eval_r_stmt = if self.types.is_optional(r.ty) {
            let r_lid = self.alloc_local(String::from("__opt_logic_r"), r.ty, false);
            let r_oty = r.ty;
            let r_inner = self.types.unwrap_optional(r_oty);
            let r_val_bool = self.coerce_to_bool(TypedExpr {
                kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                    kind: TypedExprKind::Local(r_lid),
                    ty: r_oty,
                    span,
                })),
                ty: r_inner,
                span,
            });
            let ok_stmt = TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::Assign {
                        lhs: Box::new(out_ref.clone()),
                        rhs: Box::new(TypedExpr {
                            kind: TypedExprKind::OptionalOk(Box::new(r_val_bool)),
                            ty: opt_bool,
                            span,
                        }),
                    },
                    ty: opt_bool,
                    span,
                }),
                span,
            };
            TypedStmt {
                kind: TypedStmtKind::Block(alloc::vec![
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: r_lid,
                            init: Some(r),
                            zero_init: false,
                        },
                        span,
                    },
                    make_opt_fault_branch(r_lid, r_oty, &out_ref, opt_bool, ok_stmt, span),
                ]),
                span,
            }
        } else {
            let rb = self.coerce_to_bool(r);
            TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::Assign {
                        lhs: Box::new(out_ref.clone()),
                        rhs: Box::new(TypedExpr {
                            kind: TypedExprKind::OptionalOk(Box::new(rb)),
                            ty: opt_bool,
                            span,
                        }),
                    },
                    ty: opt_bool,
                    span,
                }),
                span,
            }
        };

        let short_stmt = TypedStmt {
            kind: TypedStmtKind::Expr(TypedExpr {
                kind: TypedExprKind::Assign {
                    lhs: Box::new(out_ref.clone()),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::OptionalOk(Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Bool(!is_and)),
                            ty: TypeId::BOOL,
                            span,
                        })),
                        ty: opt_bool,
                        span,
                    }),
                },
                ty: opt_bool,
                span,
            }),
            span,
        };

        let check_l = if self.types.is_optional(l.ty) {
            let l_lid = self.alloc_local(String::from("__opt_logic_l"), l.ty, false);
            let l_oty = l.ty;
            let l_inner = self.types.unwrap_optional(l_oty);
            let l_bool = self.coerce_to_bool(TypedExpr {
                kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                    kind: TypedExprKind::Local(l_lid),
                    ty: l_oty,
                    span,
                })),
                ty: l_inner,
                span,
            });
            let (then_b, else_b) = if is_and {
                (eval_r_stmt, short_stmt)
            } else {
                (short_stmt, eval_r_stmt)
            };
            let ok_stmt = TypedStmt {
                kind: TypedStmtKind::If {
                    label_id: None,
                    cond: l_bool,
                    then_br: Box::new(then_b),
                    else_br: Some(Box::new(else_b)),
                },
                span,
            };
            TypedStmt {
                kind: TypedStmtKind::Block(alloc::vec![
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: l_lid,
                            init: Some(l),
                            zero_init: false,
                        },
                        span,
                    },
                    make_opt_fault_branch(l_lid, l_oty, &out_ref, opt_bool, ok_stmt, span),
                ]),
                span,
            }
        } else {
            let l_bool = self.coerce_to_bool(l);
            let (then_b, else_b) = if is_and {
                (eval_r_stmt, short_stmt)
            } else {
                (short_stmt, eval_r_stmt)
            };
            TypedStmt {
                kind: TypedStmtKind::If {
                    label_id: None,
                    cond: l_bool,
                    then_br: Box::new(then_b),
                    else_br: Some(Box::new(else_b)),
                },
                span,
            }
        };

        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: alloc::vec![
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: out_lid,
                            init: None,
                            zero_init: true,
                        },
                        span,
                    },
                    check_l,
                ],
                value: Some(Box::new(out_ref)),
            },
            ty: opt_bool,
            span,
        }
    }

    fn check_vector_binary(
        &mut self,
        op: BinaryOp,
        l: TypedExpr,
        r: TypedExpr,
        span: Span,
    ) -> TypedExpr {
        // Pointer vector +/- int vector (or scalar int) scales by element size.
        if let Some((le, len)) = self.types.vector_info(l.ty)
            && let Some(pointee) = self.types.ptr_elem(le)
            && matches!(op, BinaryOp::Add | BinaryOp::Sub)
        {
            let esz = self.types.size_of(pointee).max(1) as i128;
            // `ptr_vec - ptr_vec` -> `isz[<N>]` element difference.
            if op == BinaryOp::Sub
                && let Some((re, rlen)) = self.types.vector_info(r.ty)
                && rlen == len
                && self.types.is_ptr(re)
            {
                let (stmts, al, bl) = self.materialize_vec_pair(l, r, span);
                let mut lanes = Vec::with_capacity(len as usize);
                for i in 0..len {
                    let ai = self.vec_lane_expr(al, le, len, i, span);
                    let bi = self.vec_lane_expr(bl, re, len, i, span);
                    let diff_bytes = TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: BinaryOp::Sub,
                            lhs: Box::new(TypedExpr {
                                kind: TypedExprKind::Cast {
                                    expr: Box::new(ai),
                                    from: le,
                                    to: TypeId::ISZ,
                                },
                                ty: TypeId::ISZ,
                                span,
                            }),
                            rhs: Box::new(TypedExpr {
                                kind: TypedExprKind::Cast {
                                    expr: Box::new(bi),
                                    from: re,
                                    to: TypeId::ISZ,
                                },
                                ty: TypeId::ISZ,
                                span,
                            }),
                        },
                        ty: TypeId::ISZ,
                        span,
                    };
                    lanes.push(if esz > 1 {
                        TypedExpr {
                            kind: TypedExprKind::Binary {
                                op: BinaryOp::Div,
                                lhs: Box::new(diff_bytes),
                                rhs: Box::new(TypedExpr {
                                    kind: TypedExprKind::Const(ConstVal::Int(esz)),
                                    ty: TypeId::ISZ,
                                    span,
                                }),
                            },
                            ty: TypeId::ISZ,
                            span,
                        }
                    } else {
                        diff_bytes
                    });
                }
                let out_ty = self.types.make_vector(TypeId::ISZ, len);
                return TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts,
                        value: Some(Box::new(TypedExpr {
                            kind: TypedExprKind::ArrayLit(lanes),
                            ty: out_ty,
                            span,
                        })),
                    },
                    ty: out_ty,
                    span,
                };
            }
            // `ptr_vec +/- int_vec` or `ptr_vec +/- int` -> `ptr_vec`.
            let r_is_int_vec = self
                .types
                .vector_info(r.ty)
                .is_some_and(|(re, rlen)| rlen == len && self.types.is_int(re));
            if r_is_int_vec || self.types.is_int(r.ty) {
                let ivec_ty = self.types.make_vector(TypeId::ISZ, len);
                let rv = self.coerce_vector_operand(r, ivec_ty);
                let out_ty = l.ty;
                let (stmts, al, bl) = self.materialize_vec_pair(l, rv, span);
                let mut lanes = Vec::with_capacity(len as usize);
                for i in 0..len {
                    let ai = self.vec_lane_expr(al, le, len, i, span);
                    let bi = self.vec_lane_expr(bl, TypeId::ISZ, len, i, span);
                    let scaled = if esz > 1 {
                        TypedExpr {
                            kind: TypedExprKind::Binary {
                                op: BinaryOp::Mul,
                                lhs: Box::new(bi),
                                rhs: Box::new(TypedExpr {
                                    kind: TypedExprKind::Const(ConstVal::Int(esz)),
                                    ty: TypeId::ISZ,
                                    span,
                                }),
                            },
                            ty: TypeId::ISZ,
                            span,
                        }
                    } else {
                        bi
                    };
                    lanes.push(TypedExpr {
                        kind: TypedExprKind::Binary {
                            op,
                            lhs: Box::new(ai),
                            rhs: Box::new(scaled),
                        },
                        ty: le,
                        span,
                    });
                }
                return TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts,
                        value: Some(Box::new(TypedExpr {
                            kind: TypedExprKind::ArrayLit(lanes),
                            ty: out_ty,
                            span,
                        })),
                    },
                    ty: out_ty,
                    span,
                };
            }
        }
        let (elem_ty, len) = match (self.types.vector_info(l.ty), self.types.vector_info(r.ty)) {
            (Some((e1, n1)), Some((e2, n2))) => {
                if n1 != n2 {
                    self.err(
                        span,
                        format!(
                            "cannot apply `{op:?}` to vectors of different lengths ({n1} vs {n2})"
                        ),
                    );
                    return TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(0)),
                        ty: if matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
                            TypeId::BOOL
                        } else {
                            l.ty
                        },
                        span,
                    };
                }
                if matches!(op, BinaryOp::Shl | BinaryOp::Shr) {
                    (e1, n1)
                } else {
                    (self.common_arith_type(e1, e2), n1)
                }
            }
            (Some((e, n)), None) | (None, Some((e, n))) => {
                let other_ty = if self.types.is_vector(l.ty) {
                    r.ty
                } else {
                    l.ty
                };
                if let Some((_, arr_n)) = self.types.array_info(other_ty) {
                    if arr_n != n {
                        self.err(
                            span,
                            format!("vector/array length mismatch ({n} vs {arr_n})"),
                        );
                        return TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(0)),
                            ty: if matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
                                TypeId::BOOL
                            } else {
                                l.ty
                            },
                            span,
                        };
                    }
                } else if let Some(sl_elem) = self.types.slice_elem(other_ty)
                    && (self.types.underlying_repr(sl_elem) == self.types.underlying_repr(e)
                        || self.can_implicitly_convert(sl_elem, e))
                {
                    // Allow slice -> vector coercion in vector binary ops (e.g. `x *= y[:2]`).
                } else if (self.types.is_aggregate(other_ty) && !self.types.is_int128(other_ty))
                    || self.types.is_non_inline_distinct(other_ty)
                {
                    self.err(
                        span,
                        format!(
                            "cannot apply `{op:?}` to `{}` and `{}`",
                            self.types.type_name(l.ty),
                            self.types.type_name(r.ty),
                        ),
                    );
                    return TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(0)),
                        ty: TypeId::BOOL,
                        span,
                    };
                }
                (e, n)
            }
            (None, None) => unreachable!(),
        };
        let vty = self.types.make_vector(elem_ty, len);
        if self.types.is_ptr(self.types.underlying_repr(elem_ty))
            && !matches!(op, BinaryOp::Eq | BinaryOp::Ne)
        {
            let msg = match op {
                BinaryOp::Div => format!(
                    "Cannot divide `{}` and `{}`.",
                    self.types.type_name(l.ty),
                    self.types.type_name(r.ty)
                ),
                BinaryOp::Mod => format!(
                    "Cannot calculate the remainder of `{}` and `{}`.",
                    self.types.type_name(l.ty),
                    self.types.type_name(r.ty)
                ),
                BinaryOp::Mul => format!(
                    "Cannot multiply `{}` and `{}`.",
                    self.types.type_name(l.ty),
                    self.types.type_name(r.ty)
                ),
                _ => format!(
                    "Operator `{op:?}` is not defined for `{}` and `{}`.",
                    self.types.type_name(l.ty),
                    self.types.type_name(r.ty)
                ),
            };
            self.err(span, msg);
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: vty,
                span,
            };
        }
        if self.types.is_float(elem_ty)
            && matches!(
                op,
                BinaryOp::BitAnd
                    | BinaryOp::BitOr
                    | BinaryOp::BitXor
                    | BinaryOp::Shl
                    | BinaryOp::Shr
            )
        {
            self.err(
                span,
                format!(
                    "bitwise/shift operator `{op:?}` cannot be applied to floating-point vector `{}`",
                    self.types.type_name(vty)
                ),
            );
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: vty,
                span,
            };
        }
        if matches!(op, BinaryOp::Shl | BinaryOp::Shr)
            && let Some((lbits, _)) = self.types.int_info(elem_ty)
        {
            return self.wrap_vector_shift_safety(op, l, r, vty, lbits, len, span);
        }
        let lv = self.coerce_vector_operand(l, vty);
        let rv = self.coerce_vector_operand(r, vty);
        let res_ty = if matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
            TypeId::BOOL
        } else {
            vty
        };
        TypedExpr {
            kind: TypedExprKind::Binary {
                op,
                lhs: Box::new(lv),
                rhs: Box::new(rv),
            },
            ty: res_ty,
            span,
        }
    }

    /// Whether `ty` is a distinct type or a constset over an integer type.
    fn is_distinct_int(&self, ty: TypeId) -> bool {
        let distinct = match &self.types.get(ty).kind {
            TypeKind::Distinct { .. } => true,
            TypeKind::Enum(e) => e.is_constset,
            _ => false,
        };
        distinct && self.types.is_int(ty)
    }

    fn check_binary_typed(
        &mut self,
        op: BinaryOp,
        l: TypedExpr,
        r: TypedExpr,
        span: Span,
    ) -> TypedExpr {
        let Some((l, r)) = self.type_untyped_list_operands(l, r, span) else {
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Bool(false)),
                ty: TypeId::BOOL,
                span,
            };
        };
        if self.types.is_optional(l.ty) || self.types.is_optional(r.ty) {
            return self.lift_binary_opt(op, l, r, span);
        }
        if l.ty == TypeId::VOID && self.is_diverging_expr(&l) && r.ty != TypeId::VOID {
            let dummy = self.check_init_list(&[], r.ty, span);
            let synth_l = TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts: alloc::vec![TypedStmt {
                        kind: TypedStmtKind::Expr(l),
                        span,
                    }],
                    value: Some(Box::new(dummy)),
                },
                ty: r.ty,
                span,
            };
            return self.check_binary_typed(op, synth_l, r, span);
        }
        if r.ty == TypeId::VOID && self.is_diverging_expr(&r) && l.ty != TypeId::VOID {
            let dummy = self.check_init_list(&[], l.ty, span);
            let synth_r = TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts: alloc::vec![TypedStmt {
                        kind: TypedStmtKind::Expr(r),
                        span,
                    }],
                    value: Some(Box::new(dummy)),
                },
                ty: l.ty,
                span,
            };
            return self.check_binary_typed(op, l, synth_r, span);
        }

        if let Some(op_call) = self.try_binary_operator(op, &l, &r, span) {
            return op_call;
        }

        // SIMD vector arithmetic, scalar broadcasts, and comparisons (`T[<N>]`)
        if self.types.is_vector(l.ty) || self.types.is_vector(r.ty) {
            return self.check_vector_binary(op, l, r, span);
        }

        // Pointer arithmetic: `ptr + int` / `ptr - int` / `ptr - ptr`
        if self.types.is_ptr(l.ty)
            && self.types.is_int(r.ty)
            && matches!(op, BinaryOp::Add | BinaryOp::Sub)
        {
            let pty = l.ty;
            let elem = self.types.ptr_elem(pty).unwrap_or(TypeId::CHAR);
            let esz = self.types.size_of(elem).max(1) as i128;
            let r64 = self.coerce_ptr_offset(r, op == BinaryOp::Sub, span);
            let scaled = if esz == 1 {
                r64
            } else {
                TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: BinaryOp::Mul,
                        lhs: Box::new(r64),
                        rhs: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(esz)),
                            ty: TypeId::ISZ,
                            span,
                        }),
                    },
                    ty: TypeId::ISZ,
                    span,
                }
            };
            return TypedExpr {
                kind: TypedExprKind::Binary {
                    op,
                    lhs: Box::new(l),
                    rhs: Box::new(scaled),
                },
                ty: pty,
                span,
            };
        }
        // Commutative pointer arithmetic: `int + ptr`
        if self.types.is_int(l.ty) && self.types.is_ptr(r.ty) && op == BinaryOp::Add {
            let pty = r.ty;
            let elem = self.types.ptr_elem(pty).unwrap_or(TypeId::CHAR);
            let esz = self.types.size_of(elem).max(1) as i128;
            let l64 = self.coerce_ptr_offset(l, false, span);
            let scaled = if esz == 1 {
                l64
            } else {
                TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: BinaryOp::Mul,
                        lhs: Box::new(l64),
                        rhs: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(esz)),
                            ty: TypeId::ISZ,
                            span,
                        }),
                    },
                    ty: TypeId::ISZ,
                    span,
                }
            };
            return TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Add,
                    lhs: Box::new(r),
                    rhs: Box::new(scaled),
                },
                ty: pty,
                span,
            };
        }
        if self.types.is_ptr(l.ty) && self.types.is_ptr(r.ty) && op == BinaryOp::Sub {
            let elem = self.types.ptr_elem(l.ty).unwrap_or(TypeId::CHAR);
            let esz = self.types.size_of(elem).max(1) as i128;
            let diff = TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Sub,
                    lhs: Box::new(l),
                    rhs: Box::new(r),
                },
                ty: TypeId::ISZ,
                span,
            };
            if esz == 1 {
                return diff;
            }
            return TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Div,
                    lhs: Box::new(diff),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(esz)),
                        ty: TypeId::ISZ,
                        span,
                    }),
                },
                ty: TypeId::ISZ,
                span,
            };
        }

        // Comparisons
        if matches!(
            op,
            BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
        ) {
            return self.check_comparison_typed(op, l, r, span);
        }

        // A non-inline enum exposes its ordinal through an explicit cast.
        // Only a declared operator can supply arithmetic for it.
        if [l.ty, r.ty].into_iter().any(|ty| {
            matches!(&self.types.get(self.types.unwrap_inline_distinct(ty)).kind,
                TypeKind::Enum(e) if !e.is_constset && !e.is_inline_backing)
        }) {
            let left = self.canonical_type_qname(l.ty);
            let right = self.canonical_type_qname(r.ty);
            self.err(
                span,
                match op {
                    BinaryOp::Add => format!("Cannot do the addition '{left}' + '{right}'."),
                    BinaryOp::Sub => {
                        format!("The subtraction '{left}' - '{right}' is not possible.")
                    }
                    _ => format!("Operator '{op:?}' is not defined for '{left}' and '{right}'."),
                },
            );
            return l;
        }

        // Shifts on a distinct or enum/constset integer type (`AsciiCharset << c`, `NSEventMask << type`)
        // preserve the left-hand type while coercing the shift amount to its underlying integer.
        if matches!(op, BinaryOp::Shl | BinaryOp::Shr)
            && matches!(
                self.types.get(l.ty).kind,
                TypeKind::Distinct { .. } | TypeKind::Enum(_)
            )
            && self.types.is_int(self.types.underlying_repr(l.ty))
        {
            let lty = l.ty;
            let shift_ty = self.types.underlying_repr(lty);
            let lhs_bits = self
                .types
                .int_info(shift_ty)
                .map(|(b, _)| b.max(32))
                .unwrap_or(32);
            return self.wrap_scalar_shift_safety(op, l, r, lty, shift_ty, lhs_bits, span);
        }
        // A distinct or constset integer combined with a constant integer keeps its type.
        if self.is_distinct_int(l.ty)
            && !self.is_distinct_int(r.ty)
            && self.types.is_int(r.ty)
            && matches!(
                r.kind,
                TypedExprKind::Const(ConstVal::Int(_) | ConstVal::Uint(_))
            )
        {
            let lty = l.ty;
            let r_coerced = TypedExpr {
                kind: TypedExprKind::Cast {
                    from: r.ty,
                    to: lty,
                    expr: Box::new(r),
                },
                ty: lty,
                span,
            };
            return TypedExpr {
                kind: TypedExprKind::Binary {
                    op,
                    lhs: Box::new(l),
                    rhs: Box::new(r_coerced),
                },
                ty: lty,
                span,
            };
        }
        if self.is_distinct_int(r.ty)
            && !self.is_distinct_int(l.ty)
            && self.types.is_int(l.ty)
            && matches!(
                l.kind,
                TypedExprKind::Const(ConstVal::Int(_) | ConstVal::Uint(_))
            )
        {
            let rty = r.ty;
            let l_coerced = TypedExpr {
                kind: TypedExprKind::Cast {
                    from: l.ty,
                    to: rty,
                    expr: Box::new(l),
                },
                ty: rty,
                span,
            };
            return TypedExpr {
                kind: TypedExprKind::Binary {
                    op,
                    lhs: Box::new(l_coerced),
                    rhs: Box::new(r),
                },
                ty: rty,
                span,
            };
        }

        if matches!(op, BinaryOp::Shl | BinaryOp::Shr)
            && let Some((lbits, _)) = self.types.int_info(l.ty)
            && self.types.is_int(r.ty)
        {
            let res_ty = if lbits < 32 { TypeId::INT } else { l.ty };
            let lhs_bits = lbits.max(32);
            let lname = self.types.type_name(res_ty);
            let wide =
                |n: String| format!("The shift ({n}) is not less than the bitsize of '{lname}'.");
            let msg = match self.fold_const(&r) {
                Some(ConstVal::Int(n)) if n < 0 => {
                    Some(String::from("A shift must be a positive number."))
                }
                Some(ConstVal::Int(n)) if n >= lhs_bits.into() => Some(wide(format!("{n}"))),
                Some(ConstVal::Uint(n)) if n >= lhs_bits.into() => Some(wide(format!("{n}"))),
                _ => None,
            };
            if let Some(msg) = msg {
                self.err(r.span, msg);
            }
            return self.wrap_scalar_shift_safety(op, l, r, res_ty, res_ty, lhs_bits, span);
        }
        let l_u = self.types.underlying_repr(l.ty);
        let r_u = self.types.underlying_repr(r.ty);
        let ok_arith = (self.types.is_int(l_u)
            || self.types.is_float(l_u)
            || self.types.is_bool(l_u)
            || matches!(
                self.types.get(self.types.unwrap_distinct(l.ty)).kind,
                TypeKind::Bitstruct(_)
            ))
            && (self.types.is_int(r_u)
                || self.types.is_float(r_u)
                || self.types.is_bool(r_u)
                || matches!(
                    self.types.get(self.types.unwrap_distinct(r.ty)).kind,
                    TypeKind::Bitstruct(_)
                ));
        if !ok_arith {
            self.err(
                span,
                format!(
                    "binary operator `{op:?}` cannot be applied to `{}` and `{}`",
                    self.types.type_name(l.ty),
                    self.types.type_name(r.ty)
                ),
            );
        }
        let common = self.promote_arith_type(self.common_arith_type(l.ty, r.ty));
        if self.types.is_float(common)
            && matches!(
                op,
                BinaryOp::BitAnd
                    | BinaryOp::BitOr
                    | BinaryOp::BitXor
                    | BinaryOp::Shl
                    | BinaryOp::Shr
            )
        {
            self.err(
                span,
                format!(
                    "bitwise/shift operator `{op:?}` cannot be applied to floating-point type `{}`",
                    self.types.type_name(common)
                ),
            );
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Float(0.0)),
                ty: common,
                span,
            };
        }
        let l = self.coerce_expr(l, common);
        let r = self.coerce_expr(r, common);
        if matches!(op, BinaryOp::Div | BinaryOp::Mod) && self.types.is_int(common) {
            if matches!(
                self.fold_const(&r),
                Some(ConstVal::Int(0) | ConstVal::Uint(0))
            ) {
                self.err(
                    r.span,
                    match op {
                        BinaryOp::Div => {
                            "This expression evaluates to zero and division by zero is not allowed."
                        }
                        _ => "Cannot perform % with a constant zero.",
                    },
                );
            }
            return self.wrap_div_mod_safety(op, l, r, common, span);
        }
        TypedExpr {
            kind: TypedExprKind::Binary {
                op,
                lhs: Box::new(l),
                rhs: Box::new(r),
            },
            ty: common,
            span,
        }
    }

    fn check_comparison_typed(
        &mut self,
        op: BinaryOp,
        l: TypedExpr,
        r: TypedExpr,
        span: Span,
    ) -> TypedExpr {
        if self.is_fam_array_type(l.ty) || self.is_fam_array_type(r.ty) {
            self.err(span, "Flexible array members cannot be compared.");
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Bool(false)),
                ty: TypeId::BOOL,
                span,
            };
        }
        self.check_unsigned_zero_comparison(op, &l, &r, span);
        let is_eq = matches!(op, BinaryOp::Eq | BinaryOp::Ne);
        let l_is_agg = self.types.is_aggregate(l.ty)
            && !self.types.is_int128(l.ty)
            && !self.types.is_vector(l.ty);
        let r_is_agg = self.types.is_aggregate(r.ty)
            && !self.types.is_int128(r.ty)
            && !self.types.is_vector(r.ty);
        if l_is_agg || r_is_agg {
            // C3: `T[N]*` / `T[<N>]*` compared with `T[]` decays pointer to slice `T[]`.
            if is_eq {
                if let Some(se) = self.types.slice_elem(r.ty)
                    && let Some(pe) = self.types.ptr_elem(l.ty)
                    && let Some((ae, _)) = self
                        .types
                        .array_info(pe)
                        .or_else(|| self.types.vector_info(pe))
                    && (self.types.underlying_repr(ae) == self.types.underlying_repr(se)
                        || se == TypeId::VOID)
                {
                    let sl_ty = self.types.make_slice(se);
                    let sl_l = self.coerce_expr(l, sl_ty);
                    let sl_r = self.coerce_expr(r, sl_ty);
                    return TypedExpr {
                        kind: TypedExprKind::Binary {
                            op,
                            lhs: Box::new(sl_l),
                            rhs: Box::new(sl_r),
                        },
                        ty: TypeId::BOOL,
                        span,
                    };
                }
                if let Some(se) = self.types.slice_elem(l.ty)
                    && let Some(pe) = self.types.ptr_elem(r.ty)
                    && let Some((ae, _)) = self
                        .types
                        .array_info(pe)
                        .or_else(|| self.types.vector_info(pe))
                    && (self.types.underlying_repr(ae) == self.types.underlying_repr(se)
                        || se == TypeId::VOID)
                {
                    let sl_ty = self.types.make_slice(se);
                    let sl_l = self.coerce_expr(l, sl_ty);
                    let sl_r = self.coerce_expr(r, sl_ty);
                    return TypedExpr {
                        kind: TypedExprKind::Binary {
                            op,
                            lhs: Box::new(sl_l),
                            rhs: Box::new(sl_r),
                        },
                        ty: TypeId::BOOL,
                        span,
                    };
                }
                // C3: `T[]` (e.g. `String`) compared with `T*` (e.g. `ZString`, `void*`)
                // compares the slice pointer against the pointer.
                if let Some(se) = self.types.slice_elem(l.ty)
                    && let Some(pe) = self.types.ptr_elem(r.ty)
                    && (self.types.underlying_repr(se) == self.types.underlying_repr(pe)
                        || pe == TypeId::VOID
                        || se == TypeId::VOID)
                {
                    let pty = self.types.make_ptr(se);
                    let lp = TypedExpr {
                        kind: TypedExprKind::SlicePtr(Box::new(l)),
                        ty: pty,
                        span,
                    };
                    let rp = self.coerce_expr(r, pty);
                    return TypedExpr {
                        kind: TypedExprKind::Binary {
                            op,
                            lhs: Box::new(lp),
                            rhs: Box::new(rp),
                        },
                        ty: TypeId::BOOL,
                        span,
                    };
                }
                if let Some(se) = self.types.slice_elem(r.ty)
                    && let Some(pe) = self.types.ptr_elem(l.ty)
                    && (self.types.underlying_repr(se) == self.types.underlying_repr(pe)
                        || pe == TypeId::VOID
                        || se == TypeId::VOID)
                {
                    let pty = self.types.make_ptr(se);
                    let rp = TypedExpr {
                        kind: TypedExprKind::SlicePtr(Box::new(r)),
                        ty: pty,
                        span,
                    };
                    let lp = self.coerce_expr(l, pty);
                    return TypedExpr {
                        kind: TypedExprKind::Binary {
                            op,
                            lhs: Box::new(lp),
                            rhs: Box::new(rp),
                        },
                        ty: TypeId::BOOL,
                        span,
                    };
                }
            }
            let both_slice = if let (Some(le), Some(re)) =
                (self.types.slice_elem(l.ty), self.types.slice_elem(r.ty))
            {
                self.types.underlying_repr(le) == self.types.underlying_repr(re)
                    || le == TypeId::VOID
                    || re == TypeId::VOID
            } else {
                false
            };
            let arr_vs_slice = if let (Some((ae, _)), Some(se)) =
                (self.types.array_info(l.ty), self.types.slice_elem(r.ty))
            {
                self.types.underlying_repr(ae) == self.types.underlying_repr(se)
                    || se == TypeId::VOID
            } else if let (Some(se), Some((ae, _))) =
                (self.types.slice_elem(l.ty), self.types.array_info(r.ty))
            {
                self.types.underlying_repr(ae) == self.types.underlying_repr(se)
                    || se == TypeId::VOID
            } else {
                false
            };
            let both_arr = if let (Some((le, ll)), Some((re, rl))) =
                (self.types.array_info(l.ty), self.types.array_info(r.ty))
            {
                ll == rl
                    && (self.types.underlying_repr(le) == self.types.underlying_repr(re)
                        || self.can_implicitly_convert(re, le)
                        || self.can_implicitly_convert(le, re))
            } else {
                false
            };
            let l_is_any = l.ty == TypeId::ANY || self.types.is_interface(l.ty);
            let r_is_any = r.ty == TypeId::ANY || self.types.is_interface(r.ty);
            if is_eq && l_is_any && matches!(r.kind, TypedExprKind::Const(ConstVal::Null)) {
                return TypedExpr {
                    kind: TypedExprKind::Binary {
                        op,
                        lhs: Box::new(TypedExpr {
                            kind: TypedExprKind::AnyPtr(Box::new(l)),
                            ty: TypeId::VOID_PTR,
                            span,
                        }),
                        rhs: Box::new(r),
                    },
                    ty: TypeId::BOOL,
                    span,
                };
            }
            if is_eq && r_is_any && matches!(l.kind, TypedExprKind::Const(ConstVal::Null)) {
                return TypedExpr {
                    kind: TypedExprKind::Binary {
                        op,
                        lhs: Box::new(l),
                        rhs: Box::new(TypedExpr {
                            kind: TypedExprKind::AnyPtr(Box::new(r)),
                            ty: TypeId::VOID_PTR,
                            span,
                        }),
                    },
                    ty: TypeId::BOOL,
                    span,
                };
            }
            let both_any = l_is_any && r_is_any;
            let both_same_bitstruct = self.types.unwrap_distinct(l.ty)
                == self.types.unwrap_distinct(r.ty)
                && matches!(
                    self.types.get(self.types.unwrap_distinct(l.ty)).kind,
                    TypeKind::Bitstruct(_)
                );
            if !is_eq
                || !(both_slice || arr_vs_slice || both_arr || both_any || both_same_bitstruct)
            {
                self.err(
                    span,
                    format!(
                        "cannot compare `{}` and `{}` with `{op:?}`",
                        self.types.type_name(l.ty),
                        self.types.type_name(r.ty)
                    ),
                );
                return TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Bool(false)),
                    ty: TypeId::BOOL,
                    span,
                };
            }
        }
        let common = if self.types.is_ptr(l.ty) || self.types.is_ptr(r.ty) {
            if self.types.is_ptr(l.ty) && self.types.is_ptr(r.ty) && l.ty != r.ty {
                TypeId::VOID_PTR
            } else if self.types.is_ptr(l.ty) {
                l.ty
            } else {
                r.ty
            }
        } else if self.types.is_slice(l.ty) && self.types.array_info(r.ty).is_some() {
            self.types.unwrap_distinct(l.ty)
        } else if self.types.is_slice(r.ty) && self.types.array_info(l.ty).is_some() {
            self.types.unwrap_distinct(r.ty)
        } else if l.ty == TypeId::FAULT || r.ty == TypeId::FAULT {
            TypeId::FAULT
        } else if l.ty == TypeId::TYPEID || r.ty == TypeId::TYPEID {
            TypeId::TYPEID
        } else if matches!(self.types.get(l.ty).kind, TypeKind::Distinct { .. })
            && self.types.is_int(l.ty)
            && matches!(
                r.kind,
                TypedExprKind::Const(ConstVal::Int(_) | ConstVal::Uint(_))
            )
            && self.types.is_int(r.ty)
        {
            let r_coerced = TypedExpr {
                kind: TypedExprKind::Cast {
                    from: r.ty,
                    to: l.ty,
                    expr: Box::new(r),
                },
                ty: l.ty,
                span,
            };
            return TypedExpr {
                kind: TypedExprKind::Binary {
                    op,
                    lhs: Box::new(l),
                    rhs: Box::new(r_coerced),
                },
                ty: TypeId::BOOL,
                span,
            };
        } else if matches!(self.types.get(r.ty).kind, TypeKind::Distinct { .. })
            && self.types.is_int(r.ty)
            && matches!(
                l.kind,
                TypedExprKind::Const(ConstVal::Int(_) | ConstVal::Uint(_))
            )
            && self.types.is_int(l.ty)
        {
            let l_coerced = TypedExpr {
                kind: TypedExprKind::Cast {
                    from: l.ty,
                    to: r.ty,
                    expr: Box::new(l),
                },
                ty: r.ty,
                span,
            };
            return TypedExpr {
                kind: TypedExprKind::Binary {
                    op,
                    lhs: Box::new(l_coerced),
                    rhs: Box::new(r),
                },
                ty: TypeId::BOOL,
                span,
            };
        } else {
            self.common_arith_type(l.ty, r.ty)
        };
        let l = self.coerce_expr(l, common);
        let r = self.coerce_expr(r, common);
        TypedExpr {
            kind: TypedExprKind::Binary {
                op,
                lhs: Box::new(l),
                rhs: Box::new(r),
            },
            ty: TypeId::BOOL,
            span,
        }
    }

    pub(super) fn try_check_ct_inc_dec(
        &mut self,
        sub: &Expr,
        delta: i64,
        is_post: bool,
        expected: Option<TypeId>,
        span: Span,
    ) -> Option<TypedExpr> {
        match &sub.kind {
            ExprKind::Ident(name) if name.starts_with('$') => {
                let old_cv = self.ct_var_env.get(name).cloned()?;
                let explicit_ty = self.ct_var_types.get(name).copied();
                let ty = explicit_ty.unwrap_or_else(|| self.const_default_type(&old_cv));
                let op = if delta > 0 {
                    BinaryOp::Add
                } else {
                    BinaryOp::Sub
                };
                let new_cv = self.fold_binary(op, old_cv.clone(), ConstVal::Int(1), ty)?;
                self.ct_var_env.insert(name.clone(), new_cv.clone());
                let ret_cv = if is_post { old_cv } else { new_cv };
                Some(self.materialize_const_val(ret_cv, explicit_ty, expected, span))
            }
            ExprKind::Index { base, .. }
                if matches!(
                    &base.kind,
                    ExprKind::Ident(n) if n.starts_with('$') && self.ct_var_env.contains_key(n)
                ) =>
            {
                let (elem_ty, old_cv) = self.eval_const_typed(sub)?;
                let op = if delta > 0 {
                    BinaryOp::Add
                } else {
                    BinaryOp::Sub
                };
                let new_cv = self.fold_binary(op, old_cv.clone(), ConstVal::Int(1), elem_ty)?;
                self.update_ct_subscript(sub, span, |_, _| Some(new_cv.clone()));
                let ret_cv = if is_post { old_cv } else { new_cv };
                Some(self.materialize_const_val(ret_cv, Some(elem_ty), expected, span))
            }
            _ => None,
        }
    }

    fn check_assign(&mut self, op: AssignOp, lhs: &Expr, rhs: &Expr, span: Span) -> TypedExpr {
        if op == AssignOp::Assign {
            self.in_write_lhs += 1;
        }
        let res = self.check_assign_inner(op, lhs, rhs, span);
        if op == AssignOp::Assign {
            self.in_write_lhs -= 1;
        }
        res
    }

    fn check_assign_inner(
        &mut self,
        op: AssignOp,
        lhs: &Expr,
        rhs: &Expr,
        span: Span,
    ) -> TypedExpr {
        let eval_lhs: Option<Expr> = if let ExprKind::CtEval(inner) = &lhs.kind {
            self.eval_const_str_name(inner)
                .filter(|s| !s.contains("::"))
                .map(|s| Expr {
                    kind: ExprKind::Ident(s),
                    span: lhs.span,
                })
        } else {
            None
        };
        let lhs = eval_lhs.as_ref().unwrap_or(lhs);
        let mut macro_bound_lhs: Option<TypedExpr> = None;
        let resolved_ct_lhs: Option<Expr> = if let ExprKind::Ident(name) = &lhs.kind
            && name.starts_with('#')
            && let Some(binding) = self
                .macro_expr_frames
                .last()
                .and_then(|f| f.get(name))
                .and_then(|o| o.as_ref())
                .cloned()
        {
            let target = self.with_macro_binding_context(&binding, |this| {
                if let ExprKind::CtEval(inner) = &binding.expr.kind
                    && let Some(s) = this
                        .eval_const_str_name(inner)
                        .filter(|s| !s.contains("::"))
                {
                    Expr {
                        kind: ExprKind::Ident(s),
                        span: binding.expr.span,
                    }
                } else {
                    binding.expr.clone()
                }
            });
            let target_is_ct = match &target.kind {
                ExprKind::Ident(n) => n.starts_with('$') && self.ct_var_env.contains_key(n),
                ExprKind::Index { base, .. } => {
                    matches!(&base.kind, ExprKind::Ident(n) if n.starts_with('$') && self.ct_var_env.contains_key(n))
                }
                _ => false,
            };
            if target_is_ct {
                Some(target)
            } else {
                macro_bound_lhs =
                    Some(self.with_macro_binding_context(&binding, |this| {
                        this.check_lvalue_expr(&target)
                    }));
                None
            }
        } else {
            None
        };
        let lhs = resolved_ct_lhs.as_ref().unwrap_or(lhs);
        if op == AssignOp::CtConcatEq {
            if let ExprKind::Ident(ref name) = lhs.kind
                && name.starts_with('$')
            {
                self.exec_ct_step(&Expr {
                    kind: ExprKind::Assign {
                        op,
                        lhs: Box::new(lhs.clone()),
                        rhs: Box::new(rhs.clone()),
                    },
                    span,
                });
                return self.check_ident(name, None, span);
            }
            self.err(
                span,
                "`+++=` can only be used on compile-time `$` variables",
            );
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: TypeId::INT,
                span,
            };
        }

        // Compile-time `$var = ...` or `$arr[$i] = ...` assignment inside macro / `$foreach` body.
        let is_ct_lhs = match &lhs.kind {
            ExprKind::Ident(n) => n.starts_with('$') && self.ct_var_env.contains_key(n),
            ExprKind::Index { base, .. } => {
                matches!(&base.kind, ExprKind::Ident(n) if n.starts_with('$') && self.ct_var_env.contains_key(n))
            }
            _ => false,
        };
        if is_ct_lhs {
            self.exec_ct_step(&Expr {
                kind: ExprKind::Assign {
                    op,
                    lhs: Box::new(lhs.clone()),
                    rhs: Box::new(rhs.clone()),
                },
                span,
            });
            return self.check_expr(lhs, None);
        }

        // Single-pass LHS evaluation: check `Field` / `FieldEval` / `Deref` / `Index` once,
        // handling optional-write errors, swizzles, and `@operator([]=)` / `@operator(&[])`.
        let mut prechecked_lhs: Option<TypedExpr> = macro_bound_lhs;
        if prechecked_lhs.is_none() {
            match &lhs.kind {
                ExprKind::Field { base, name } => {
                    let raw_base = self.check_lvalue_expr(base);
                    if self.types.is_optional(raw_base.ty) {
                        self.err(span, "You cannot assign to an optional value.");
                        let sw = core::mem::replace(&mut self.in_write_lhs, 0);
                        let _ = self.check_expr(rhs, None);
                        self.in_write_lhs = sw;
                        return TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(0)),
                            ty: TypeId::INT,
                            span,
                        };
                    }
                    let mut bobj = raw_base.clone();
                    if let Some(elem) = self.types.ptr_elem(bobj.ty) {
                        bobj = TypedExpr {
                            kind: TypedExprKind::Deref(Box::new(bobj)),
                            ty: elem,
                            span,
                        };
                    }
                    if !self.types.is_vector(bobj.ty) {
                        for (inline_off, anc_ty) in self.types.inline_ancestors(bobj.ty) {
                            if self.types.is_vector(anc_ty) {
                                bobj = TypedExpr {
                                    kind: TypedExprKind::Field {
                                        base: Box::new(bobj),
                                        offset: inline_off,
                                        bitfield: None,
                                        member: None,
                                    },
                                    ty: anc_ty,
                                    span,
                                };
                                break;
                            }
                        }
                    }
                    if let Some((elem_ty, vlen)) = self.types.vector_info(bobj.ty)
                        && let Some(lanes) = parse_swizzle(name, vlen)
                        && lanes.len() > 1
                    {
                        return self
                            .check_swizzle_assign(op, bobj, elem_ty, name, lanes, rhs, span);
                    }
                    prechecked_lhs = Some(self.check_field_typed(raw_base, name, lhs.span));
                }
                ExprKind::FieldEval { .. }
                | ExprKind::Unary {
                    op: UnaryOp::Deref, ..
                } => match self.check_lvalue_for_mutation(lhs, span) {
                    Ok(checked) => prechecked_lhs = Some(checked),
                    Err(()) => {
                        let sw = core::mem::replace(&mut self.in_write_lhs, 0);
                        let _ = self.check_expr(rhs, None);
                        self.in_write_lhs = sw;
                        return TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(0)),
                            ty: TypeId::INT,
                            span,
                        };
                    }
                },
                ExprKind::Index {
                    base,
                    index,
                    from_end,
                } => match self
                    .check_index_assign_target(op, base, index, *from_end, rhs, lhs.span, span)
                {
                    Ok(done) => return done,
                    Err(lval) => prechecked_lhs = Some(lval),
                },
                _ => {}
            }
        }
        // Reassigning a flow-unwrapped optional local (`x = ...`) targets the real `T?` slot.
        if op == AssignOp::Assign
            && let ExprKind::Ident(ref name) = lhs.kind
            && let Some((ScopeBinding::Local(lid), full_ty)) = self.lookup_scope(name)
            && self.unwrapped_opt_locals.contains_key(&lid)
        {
            let sw = core::mem::replace(&mut self.in_write_lhs, 0);
            let r = self.check_expr(rhs, Some(full_ty));
            self.in_write_lhs = sw;
            if self.types.is_optional(r.ty) || r.ty == TypeId::FAULT {
                self.unwrapped_opt_locals.remove(&lid);
            }
            let r = self.coerce_expr(r, full_ty);
            return TypedExpr {
                kind: TypedExprKind::Assign {
                    lhs: Box::new(TypedExpr {
                        kind: TypedExprKind::Local(lid),
                        ty: full_ty,
                        span: lhs.span,
                    }),
                    rhs: Box::new(r),
                },
                ty: full_ty,
                span,
            };
        }
        // Slice copy / fill assignment: `a[2..3] = b[..]` or `a[5..7] = 5`.
        if op == AssignOp::Assign && matches!(lhs.kind, ExprKind::Slice { .. }) {
            let dst = self.check_expr(lhs, None);
            self.check_lvalue_write_allowed(&dst, span);
            if let Some(elem_ty) = self.types.slice_elem(dst.ty) {
                let sw = core::mem::replace(&mut self.in_write_lhs, 0);
                let out = self.lower_slice_assign(dst, elem_ty, rhs, span);
                self.in_write_lhs = sw;
                return out;
            }
        }
        let l = prechecked_lhs.unwrap_or_else(|| self.check_lvalue_expr(lhs));
        let err_before_mut = self.errors.len();
        self.check_lvalue_write_allowed(&l, span);
        if op != AssignOp::Assign {
            self.check_out_param_read(&l, span);
        }
        if self.errors.len() == err_before_mut && !self.is_mutable_lvalue(&l) {
            self.err(span, "cannot assign to non-lvalue or constant expression");
        }
        let lty = l.ty;
        if op == AssignOp::Assign {
            let sw = core::mem::replace(&mut self.in_write_lhs, 0);
            let r = self.check_expr(rhs, Some(lty));
            self.in_write_lhs = sw;
            let r = self.coerce_expr(r, lty);
            return TypedExpr {
                kind: TypedExprKind::Assign {
                    lhs: Box::new(l),
                    rhs: Box::new(r),
                },
                ty: lty,
                span,
            };
        }
        let compound_op = match op {
            AssignOp::AddAssign => Some(OperatorKind::AddAssign),
            AssignOp::SubAssign => Some(OperatorKind::SubAssign),
            AssignOp::MulAssign => Some(OperatorKind::MulAssign),
            AssignOp::DivAssign => Some(OperatorKind::DivAssign),
            AssignOp::ModAssign => Some(OperatorKind::ModAssign),
            AssignOp::BitAndAssign => Some(OperatorKind::BitAndAssign),
            AssignOp::BitOrAssign => Some(OperatorKind::BitOrAssign),
            AssignOp::BitXorAssign => Some(OperatorKind::BitXorAssign),
            AssignOp::ShlAssign => Some(OperatorKind::ShlAssign),
            AssignOp::ShrAssign => Some(OperatorKind::ShrAssign),
            AssignOp::Assign | AssignOp::CtConcatEq => None,
        };
        if let Some(ck) = compound_op {
            let has_op = self.operators.contains_key(&(lty, ck))
                || self.macro_operators.contains_key(&(lty, ck, false));
            let r_exp = if has_op
                || (matches!(op, AssignOp::AddAssign | AssignOp::SubAssign)
                    && self.types.is_ptr(lty))
            {
                None
            } else if matches!(op, AssignOp::ShlAssign | AssignOp::ShrAssign) {
                // Shift counts keep their own type, except that a brace list
                // takes the vector type just as it does for `<<` and `>>`.
                let arg = self.vaarg_source(rhs);
                let counts = self.resolve_macro_expr_kind(arg.as_ref().unwrap_or(rhs));
                (self.types.is_vector(lty) && matches!(counts.kind, ExprKind::InitList(_)))
                    .then_some(lty)
            } else if matches!(op, AssignOp::AddAssign | AssignOp::SubAssign)
                && let Some((ve, vlen)) = self.types.vector_info(lty)
                && self.types.is_ptr(ve)
            {
                Some(self.types.make_vector(TypeId::ISZ, vlen))
            } else {
                Some(lty)
            };
            let r = self.check_expr(rhs, r_exp);
            if let Some(fid) = self.find_operator_matching(lty, ck, Some(r.ty), false) {
                return self.build_operator_call(fid, l, alloc::vec![r], span);
            }
            if let Some(entries) = self.macro_operators.get(&(lty, ck, false)).cloned() {
                for (mmod, munit, mdecl) in entries {
                    let ok_match = mdecl.params.get(1).is_some_and(|p1| {
                        self.resolve_macro_param_ty(&mmod, p1).is_none_or(|p1_ty| {
                            r.ty == p1_ty || self.can_implicitly_convert(r.ty, p1_ty)
                        })
                    });
                    if ok_match {
                        let rhs_arg = CallArg {
                            name: None,
                            name_expr: None,
                            is_splat: false,
                            value: rhs.clone(),
                            span: rhs.span,
                            text: String::new(),
                        };
                        return self.expand_macro_call(
                            (&mmod, munit),
                            &mdecl,
                            Some(l),
                            &[rhs_arg],
                            None,
                            None,
                            span,
                        );
                    }
                }
            }
            if matches!(
                self.types.get(self.types.unwrap_distinct(lty)).kind,
                TypeKind::Bitstruct(_)
            ) && !matches!(
                op,
                AssignOp::BitAndAssign | AssignOp::BitOrAssign | AssignOp::BitXorAssign
            ) {
                self.err(
                    span,
                    format!(
                        "compound assignment `{op:?}` is not valid on bitstruct `{}`",
                        self.types.type_name(lty)
                    ),
                );
            } else if matches!(
                self.types.get(self.types.unwrap_distinct(lty)).kind,
                TypeKind::Bitstruct(_)
            ) && self.types.unwrap_distinct(r.ty) != self.types.unwrap_distinct(lty)
            {
                self.err(
                    span,
                    format!(
                        "bitstruct compound assignment requires `{}` RHS, got `{}`",
                        self.types.type_name(lty),
                        self.types.type_name(r.ty)
                    ),
                );
            }
            let bin_op = assign_to_binary_op(op);
            let (setup, l_once) = self.stabilize_lvalue(l, span);
            let mac_bin = if !self.types.is_optional(l_once.ty)
                && !self.types.is_optional(r.ty)
                && let Some(ok) = binary_op_to_kind(bin_op)
            {
                let mut hit = None;
                for sym in [false, true] {
                    if let Some(entries) = self.macro_operators.get(&(l_once.ty, ok, sym)).cloned()
                    {
                        for (mmod, munit, mdecl) in entries {
                            let ok_match = mdecl.params.get(1).is_some_and(|p1| {
                                self.resolve_macro_param_ty(&mmod, p1).is_none_or(|p1_ty| {
                                    r.ty == p1_ty || self.can_implicitly_convert(r.ty, p1_ty)
                                })
                            });
                            if ok_match {
                                hit = Some((mmod, munit, mdecl));
                                break;
                            }
                        }
                    }
                    if hit.is_some() {
                        break;
                    }
                }
                hit.map(|(mmod, munit, mdecl)| {
                    let rhs_arg = CallArg {
                        name: None,
                        name_expr: None,
                        is_splat: false,
                        value: rhs.clone(),
                        span: rhs.span,
                        text: String::new(),
                    };
                    self.expand_macro_call(
                        (&mmod, munit),
                        &mdecl,
                        Some(l_once.clone()),
                        &[rhs_arg],
                        None,
                        None,
                        span,
                    )
                })
            } else {
                None
            };
            let bin = if let Some(mb) = mac_bin {
                mb
            } else if l_once.ty == r.ty
                && matches!(self.types.get(lty).kind, TypeKind::Distinct { .. })
                && (self.types.is_int(lty) || self.types.is_float(lty))
                && binary_op_to_kind(bin_op).is_some_and(|ok| {
                    self.find_operator_matching(lty, ok, Some(r.ty), false)
                        .is_some_and(|fid| {
                            let op_ret = self.fn_sigs[fid.0 as usize].ret;
                            op_ret != lty && !self.can_implicitly_convert(op_ret, lty)
                        })
                })
            {
                TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: bin_op,
                        lhs: Box::new(l_once.clone()),
                        rhs: Box::new(r),
                    },
                    ty: lty,
                    span,
                }
            } else {
                let r_adj = if !matches!(op, AssignOp::ShlAssign | AssignOp::ShrAssign)
                    && matches!(
                        self.types
                            .get(super::validate_casts::unwrap_inline_numeric(
                                &self.types,
                                lty
                            ))
                            .kind,
                        TypeKind::Int { .. } | TypeKind::Float { .. }
                    )
                    && matches!(
                        self.types
                            .get(super::validate_casts::unwrap_inline_numeric(
                                &self.types,
                                r.ty
                            ))
                            .kind,
                        TypeKind::Int { .. } | TypeKind::Float { .. }
                    ) {
                    self.coerce_expr(r, lty)
                } else {
                    r
                };
                self.check_binary_typed(bin_op, l_once.clone(), r_adj, span)
            };
            let coerced = self.coerce_expr(bin, lty);
            let assign = TypedExpr {
                kind: TypedExprKind::Assign {
                    lhs: Box::new(l_once),
                    rhs: Box::new(coerced),
                },
                ty: lty,
                span,
            };
            return if setup.is_empty() {
                assign
            } else {
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: setup,
                        value: Some(Box::new(assign)),
                    },
                    ty: lty,
                    span,
                }
            };
        }
        unreachable!()
    }

    /// Evaluate any side-effecting subexpressions in an lvalue address once,
    /// returning setup statements and a pure repeatable lvalue expression.
    fn stabilize_lvalue(&mut self, lval: TypedExpr, span: Span) -> (Vec<TypedStmt>, TypedExpr) {
        match lval.kind {
            TypedExprKind::Local(_) | TypedExprKind::Global(_) => (Vec::new(), lval),
            TypedExprKind::OptionalVal(ref inner)
                if matches!(
                    inner.kind,
                    TypedExprKind::Local(_) | TypedExprKind::Global(_)
                ) =>
            {
                (Vec::new(), lval)
            }
            TypedExprKind::Field {
                base,
                offset,
                bitfield: Some(bf),
                member: _,
            } => {
                let (setup, base_once) = self.stabilize_lvalue(*base, span);
                (
                    setup,
                    TypedExpr {
                        kind: TypedExprKind::Field {
                            base: Box::new(base_once),
                            offset,
                            bitfield: Some(bf),
                            member: None,
                        },
                        ty: lval.ty,
                        span: lval.span,
                    },
                )
            }
            _ => {
                let lty = lval.ty;
                let pty = self.types.make_ptr(lty);
                let ptr_lid = self.alloc_local(String::from("__lval_ptr"), pty, false);
                let init = TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: ptr_lid,
                        init: Some(TypedExpr {
                            kind: TypedExprKind::AddrOf(Box::new(lval)),
                            ty: pty,
                            span,
                        }),
                        zero_init: false,
                    },
                    span,
                };
                let deref = TypedExpr {
                    kind: TypedExprKind::Deref(Box::new(TypedExpr {
                        kind: TypedExprKind::Local(ptr_lid),
                        ty: pty,
                        span,
                    })),
                    ty: lty,
                    span,
                };
                (alloc::vec![init], deref)
            }
        }
    }

    fn check_call(
        &mut self,
        callee: &Expr,
        args: &[CallArg],
        trailing_body: Option<&crate::c3::ast::TrailingBody>,
        is_pure_call: bool,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let expanded_args = self.expand_vasplat_args(args);
        let args = expanded_args.as_slice();

        if args.len() == 1
            && let ExprKind::TypeProp { ty, prop } = &callee.kind
            && matches!(prop.as_str(), "has_tag" | "get_tag")
        {
            let tid = self.resolve_type(ty);
            let owner = self.type_tag_owner(tid);
            return self.check_tag_query(&owner, prop, &args[0].value, expected, span);
        }
        if args.len() == 1
            && let ExprKind::Field { base, name } = &callee.kind
            && matches!(name.as_str(), "has_tag" | "get_tag")
            && let Some(owner) = self.tag_owner_of_expr(base)
        {
            return self.check_tag_query(&owner, name, &args[0].value, expected, span);
        }

        // `Type::is_generic(Template)` compile-time predicate in runtime/contract expressions.
        if args.len() == 1
            && let ExprKind::TypeProp { ty, prop } = &callee.kind
            && prop == "is_generic"
        {
            let tid = self.resolve_type(ty);
            let val = self.validate_and_eval_is_generic(tid, &args[0].value);
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Bool(val)),
                ty: TypeId::BOOL,
                span,
            };
        }

        // `@body(args...)` invocation inside a trailing-block macro
        if let ExprKind::Ident(s) = &callee.kind
            && s == "@body"
        {
            return self.expand_macro_body_call(args, span);
        }

        // `$eval("path::@macro")(args...)` / `$eval("fn_name")(args...)`
        if let ExprKind::CtEval(sub) = &callee.kind {
            if let Some(ConstVal::String(bytes)) = self.eval_const_expr(sub)
                && let Ok(name) = core::str::from_utf8(&bytes)
            {
                let trimmed = name.trim();
                let synth_callee = if trimmed.contains("::") {
                    Expr {
                        kind: ExprKind::Path {
                            segments: trimmed.split("::").map(String::from).collect(),
                            generic_args: Vec::new(),
                        },
                        span: callee.span,
                    }
                } else {
                    Expr {
                        kind: ExprKind::Ident(String::from(trimmed)),
                        span: callee.span,
                    }
                };
                return self.check_call(
                    &synth_callee,
                    args,
                    trailing_body,
                    is_pure_call,
                    expected,
                    span,
                );
            }
            self.err(span, "$eval requires a compile-time string");
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: expected.unwrap_or(TypeId::INT),
                span,
            };
        }

        // `Enum::from_ordinal(idx)` and `Enum::lookup_field(field, value)`
        if args.len() == 1
            && let Some(enum_ty) = self.resolve_enum_type_prop_callee(callee, "from_ordinal")
        {
            let (backing, vcount) = match self.types.get(enum_ty).kind {
                TypeKind::Enum(ref el) => (el.backing, el.variants.len()),
                _ => (TypeId::INT, 0),
            };
            let idx = self.check_expr(&args[0].value, Some(backing));
            if self.types.is_vector(idx.ty) {
                return self.check_from_ordinal_vector(enum_ty, idx, args[0].span, span);
            }
            if let Some(cnum) = self.eval_typed_const_num(&idx) {
                let bad = match cnum {
                    super::validate_casts::EvalNum::Signed(v) => {
                        v < 0 || (v as u128) >= vcount as u128
                    }
                    super::validate_casts::EvalNum::Unsigned(u) => u >= vcount as u128,
                    super::validate_casts::EvalNum::Float(_) => true,
                };
                if bad {
                    self.err(
                        args[0].span,
                        format!(
                            "Enum ordinal out of range (expected 0..{}).",
                            vcount.saturating_sub(1)
                        ),
                    );
                }
            }
            let idx_u = self.types.unwrap_distinct(idx.ty);
            let idx_is_int_or_enum = self.types.is_int(idx_u)
                || matches!(
                    self.types.get(idx_u).kind,
                    TypeKind::Enum(ref el)
                        if !el.is_constset && self.types.is_int(self.types.underlying_repr(el.backing))
                );
            let idx = if idx_is_int_or_enum || self.is_diverging_expr(&idx) {
                self.cast_internal(idx, backing)
            } else {
                self.coerce_index_expr(idx, backing, false)
            };
            return TypedExpr {
                kind: TypedExprKind::Cast {
                    expr: Box::new(idx),
                    from: backing,
                    to: enum_ty,
                },
                ty: enum_ty,
                span,
            };
        }
        if args.len() == 2
            && let Some(enum_ty) = self.resolve_enum_type_prop_callee(callee, "lookup_field")
        {
            return self.lower_enum_lookup_field(enum_ty, &args[0].value, &args[1].value, span);
        }

        // Substitute hygienic `#expr` macro parameter when used directly as call callee (`#fn(args)`).
        if let ExprKind::Ident(ref s) = callee.kind
            && let Some(binding) = self
                .macro_expr_frames
                .last()
                .and_then(|frame| frame.get(s))
                .and_then(|o| o.as_ref())
                .cloned()
        {
            let subst_callee = binding.expr.clone();
            if let ExprKind::Field { ref base, ref name } = subst_callee.kind {
                let recv =
                    self.with_macro_binding_context(&binding, |this| this.check_lvalue_expr(base));
                return if self.types.is_optional(recv.ty) {
                    self.lift_one_opt(recv, span, |this, inner| {
                        this.check_method_call_on_recv(
                            inner,
                            name,
                            args,
                            trailing_body,
                            expected,
                            span,
                        )
                    })
                } else {
                    self.check_method_call_on_recv(recv, name, args, trailing_body, expected, span)
                };
            }
            // Resolve macro/direct fn/indirect fnptr callee in caller context, then restore
            // macro context so call arguments evaluate in macro scope.
            let (caller_mac, caller_fn, checked_callee) =
                self.with_macro_binding_context(&binding, |this| {
                    let caller_mac = this.resolve_macro_callee(&subst_callee, span);
                    let caller_fn = if caller_mac.is_none() {
                        this.resolve_fn_callee(&subst_callee, span)
                    } else {
                        None
                    };
                    let checked_callee = if caller_mac.is_none() && caller_fn.is_none() {
                        Some(this.check_expr(&subst_callee, None))
                    } else {
                        None
                    };
                    (caller_mac, caller_fn, checked_callee)
                });
            if let Some((mmod, mdecl)) = caller_mac {
                return self.invoke_resolved_macro(
                    &mmod,
                    &mdecl,
                    args,
                    trailing_body,
                    expected,
                    span,
                );
            }
            if let Some(fid) = caller_fn {
                self.check_pure_call(Some(fid), is_pure_call, span);
                return self.build_direct_call(fid, None, args, span);
            }
            if let Some(cc) = checked_callee
                && matches!(
                    self.types.get(self.types.unwrap_distinct(cc.ty)).kind,
                    TypeKind::FnPtr { .. }
                )
            {
                self.check_pure_call(None, is_pure_call, span);
                return self.build_indirect_call(cc, args, span);
            }
            return self.check_call(
                &subst_callee,
                args,
                trailing_body,
                is_pure_call,
                expected,
                span,
            );
        }

        // Builtin `bitcast(expr, TargetType)`, `$reflect(expr)`, `$expand(str)`, and `unreachable()`.
        if let ExprKind::Ident(s) = &callee.kind {
            if s == "$reflect" && args.len() == 1 {
                let err_mark = self.errors.len();
                if let Some(m @ ConstVal::Member { .. }) = self.eval_const_expr(&args[0].value)
                    && self.errors.len() == err_mark
                {
                    return TypedExpr {
                        kind: TypedExprKind::Const(m),
                        ty: TypeId::INT,
                        span,
                    };
                }
                self.errors.truncate(err_mark);
                let tid = self.resolve_type_or_expr_type(&args[0].value);
                return TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Typeid(self.types.stable_typeid(tid))),
                    ty: TypeId::TYPEID,
                    span,
                };
            }
            if s == "$expand" && args.len() == 1 {
                if self.macro_depth >= 32 {
                    self.err(span, "$expand recursion depth limit exceeded");
                } else if let Some(ConstVal::String(bytes)) = self.eval_const_expr(&args[0].value)
                    && let Ok(src) = core::str::from_utf8(&bytes)
                    && let Ok(parsed) = crate::c3::parser::parse_expr_snippet(src)
                {
                    self.macro_depth += 1;
                    let res = self.check_expr(&parsed, expected);
                    self.macro_depth -= 1;
                    return res;
                }
                return TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: expected.unwrap_or(TypeId::VOID),
                    span,
                };
            }
            if s == "bitcast"
                && args.len() == 2
                && self.lookup_scope(s).is_none()
                && !self
                    .modules
                    .get(&self.cur_mod)
                    .is_some_and(|m| m.macros.contains_key("bitcast"))
                && self.resolve_macro_callee(callee, span).is_none()
            {
                let target_ty = self.resolve_type_or_expr_type(&args[1].value);
                let src = self.check_expr(&args[0].value, None);
                let src_sz = self.types.size_of(src.ty);
                let dst_sz = self.types.size_of(target_ty);
                if src_sz != dst_sz {
                    self.err(
                        span,
                        format!(
                            "bitcast requires equal sizes (`{}` is {src_sz} bytes, `{}` is {dst_sz} bytes)",
                            self.types.type_name(src.ty),
                            self.types.type_name(target_ty),
                        ),
                    );
                    return TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(0)),
                        ty: target_ty,
                        span,
                    };
                }
                return TypedExpr {
                    kind: TypedExprKind::Bitcast(Box::new(src)),
                    ty: target_ty,
                    span,
                };
            }
            if s == "unreachable"
                && args.is_empty()
                && self.lookup_scope(s).is_none()
                && self.resolve_macro_callee(callee, span).is_none()
                && self.resolve_fn_callee(callee, span).is_none()
            {
                return TypedExpr {
                    kind: TypedExprKind::Builtin {
                        kind: C3Builtin::Trap,
                        args: Vec::new(),
                    },
                    ty: TypeId::VOID,
                    span,
                };
            }
        }

        // Method call: `receiver.method(args)` or `receiver.$eval(expr)(args)`
        if let ExprKind::Field { base, name } = &callee.kind {
            return self.check_method_call(base, name, args, trailing_body, expected, span);
        }
        if let ExprKind::FieldEval { base, name_expr } = &callee.kind {
            if let Some(name) = self.eval_const_str_name(name_expr) {
                return self.check_method_call(base, &name, args, trailing_body, expected, span);
            }
            self.err(
                name_expr.span,
                "`$eval` method name must be a compile-time string",
            );
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: expected.unwrap_or(TypeId::INT),
                span,
            };
        }

        // Type-qualified method call: `NativeMutex.lock(&self.mtx)` or `Foo.$eval(...)(&foo)`
        if let ExprKind::TypeAccess { ty, name } = &callee.kind {
            let rty = self.resolve_type(ty);
            if let Some(res) = self.try_check_type_qualified_method_call(
                rty,
                name,
                args,
                trailing_body,
                expected,
                span,
            ) {
                return res;
            }
        }
        if let ExprKind::TypePropEval { ty, prop_expr } = &callee.kind {
            if let Some(prop) = self.eval_const_str_name(prop_expr) {
                let rty = self.resolve_type(ty);
                if let Some(res) = self.try_check_type_qualified_method_call(
                    rty,
                    &prop,
                    args,
                    trailing_body,
                    expected,
                    span,
                ) {
                    return res;
                }
            } else {
                self.err(
                    prop_expr.span,
                    "`$eval` method name must be a compile-time string",
                );
                return TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: expected.unwrap_or(TypeId::INT),
                    span,
                };
            }
        }

        // Macro call vs function call: higher-priority scope wins (e.g. current module or
        // `@builtin` prelude beats auto-imported `std::core::*` macros like `alloc::free`),
        // and never let an inaccessible `@local`/`@private` macro shadow an accessible function.
        let mac_cand = self.resolve_macro_callee(callee, span);
        if let Some((ref mmod, ref mdecl)) = mac_cand
            && self.is_item_accessible(mmod, &mdecl.name)
        {
            let fn_has_higher_prio = matches!(&callee.kind, ExprKind::Ident(n)
            if self.lookup_scope(n).is_none()
                && self.lookup_fn_in_scope_with_mod(n).is_some_and(|(fmod, _)| {
                    self.is_item_accessible(&fmod, n)
                        && self.module_scope_priority(&fmod)
                            < self.module_scope_priority(mmod)
                }));
            if !fn_has_higher_prio {
                let (mmod, mdecl) = mac_cand.unwrap();
                return self.invoke_resolved_macro(
                    &mmod,
                    &mdecl,
                    args,
                    trailing_body,
                    expected,
                    span,
                );
            }
        }

        // Direct or qualified function call
        if let Some(fid) = self.resolve_fn_callee(callee, span) {
            self.check_pure_call(Some(fid), is_pure_call, span);
            return self.build_direct_call(fid, None, args, span);
        }

        // Implicit generic function call inference: `foo(args...)` for `fn foo(...) <T>`.
        if let Some(fid) = self.try_infer_generic_fn_callee(callee, args, expected, span) {
            self.check_pure_call(Some(fid), is_pure_call, span);
            return self.build_direct_call(fid, None, args, span);
        }
        if let Some((mmod, mdecl)) =
            self.try_infer_generic_macro_callee(callee, args, expected, span)
        {
            return self.invoke_resolved_macro(&mmod, &mdecl, args, trailing_body, expected, span);
        }

        // Fallback to inaccessible macro so visibility diagnostic is still reported.
        if let Some((mmod, mdecl)) = mac_cand {
            self.check_visibility(&mmod, &mdecl.name, span);
            return self.invoke_resolved_macro(&mmod, &mdecl, args, trailing_body, expected, span);
        }

        // Indirect function-pointer call (including distinct & optional `FnPtr?` call lifting)
        let callee_name = Self::expr_display_name(callee);
        let cexpr = self.check_expr(callee, None);
        if self.types.is_optional(cexpr.ty)
            && matches!(
                self.types
                    .get(
                        self.types
                            .unwrap_distinct(self.types.unwrap_optional(cexpr.ty))
                    )
                    .kind,
                TypeKind::FnPtr { .. }
            )
        {
            self.check_pure_call(None, is_pure_call, span);
            return self.lift_one_opt(cexpr, span, |this, fn_expr| {
                this.build_indirect_call_named(fn_expr, callee_name, args, span)
            });
        }
        if matches!(
            self.types.get(self.types.unwrap_distinct(cexpr.ty)).kind,
            TypeKind::FnPtr { .. }
        ) {
            self.check_pure_call(None, is_pure_call, span);
            return self.build_indirect_call_named(cexpr, callee_name, args, span);
        }

        self.err(span, "callee is not callable");
        TypedExpr {
            kind: TypedExprKind::Const(ConstVal::Int(0)),
            ty: expected.unwrap_or(TypeId::INT),
            span,
        }
    }

    /// `Enum::from_ordinal` of an integer vector: the enum vector of the
    /// lanes' variants, each constant lane checked.
    fn check_from_ordinal_vector(
        &mut self,
        enum_ty: TypeId,
        idx: TypedExpr,
        arg_span: Span,
        span: Span,
    ) -> TypedExpr {
        let poisoned = |idx: TypedExpr| TypedExpr { span, ..idx };
        let (elem, _) = self.types.vector_info(idx.ty).unwrap_or((TypeId::INT, 0));
        if !self.types.is_int(self.types.underlying_repr(elem)) {
            self.err(arg_span, "The ordinal should be an integer.");
            return poisoned(idx);
        }
        let vcount = match self.types.get(enum_ty).kind {
            TypeKind::Enum(ref el) if !el.is_constset => el.variants.len() as u128,
            _ => {
                self.err(
                    arg_span,
                    "'from_ordinal' on constsets does not take vectors.",
                );
                return poisoned(idx);
            }
        };
        for lane in self.eval_typed_const_lanes(&idx).unwrap_or_default() {
            let msg = match lane {
                super::validate_casts::EvalNum::Signed(v) if v < 0 => {
                    String::from("'from_ordinal' doesn't work on negative numbers.")
                }
                super::validate_casts::EvalNum::Signed(v) if v as u128 >= vcount => format!(
                    "The ordinal '{v}' exceeds the max ordinal '{}'.",
                    vcount.saturating_sub(1)
                ),
                super::validate_casts::EvalNum::Unsigned(u) if u >= vcount => format!(
                    "The ordinal '{u}' exceeds the max ordinal '{}'.",
                    vcount.saturating_sub(1)
                ),
                _ => continue,
            };
            self.err(arg_span, msg);
            return poisoned(idx);
        }
        let Some(to) = self.types.vector_with_elem(idx.ty, enum_ty) else {
            return poisoned(idx);
        };
        self.wrap_enum_cast_safety(idx, to, span)
    }

    /// Members of a generic group are instantiated together, so inside an
    /// instance of `owner_mod`'s group a parameter the call leaves open takes
    /// the instance's binding.
    fn bind_group_params(
        &self,
        owner_mod: &str,
        params: &[crate::c3::ast::GenericParam],
        inferred: &mut BTreeMap<String, TypeId>,
    ) {
        if self
            .generic_inst_origin
            .get(&self.cur_mod)
            .is_none_or(|(m, _)| m != owner_mod)
        {
            return;
        }
        let Some(scope) = self.modules.get(&self.cur_mod) else {
            return;
        };
        for gp in params {
            if !inferred.contains_key(&gp.name)
                && let Some(&t) = scope.types.get(&gp.name)
            {
                inferred.insert(gp.name.clone(), t);
            }
        }
    }

    fn try_infer_generic_fn_callee(
        &mut self,
        callee: &Expr,
        args: &[CallArg],
        expected: Option<TypeId>,
        span: Span,
    ) -> Option<FnId> {
        let (owner_mod, item_name) = match &callee.kind {
            ExprKind::Ident(name) => {
                if self.lookup_scope(name).is_some() {
                    return None;
                }
                self.find_generic_item_in_scope(name)?
            }
            ExprKind::Path {
                segments,
                generic_args,
            } if generic_args.is_empty() && segments.len() >= 2 => {
                let prefix = segments[..segments.len() - 1].join("::");
                let leaf = segments.last().unwrap();
                self.find_generic_item_qualified(&prefix, leaf)?
            }
            _ => return None,
        };
        let tmpl = self
            .generic_items
            .get(&(owner_mod.clone(), item_name.clone()))?
            .clone();
        let crate::c3::ast::TopDecl::Fn(f) = &tmpl.decl else {
            return None;
        };
        if f.receiver_type.is_some()
            || f.generic_params.is_empty()
            || !f.generic_params.iter().all(|gp| gp.is_type)
        {
            return None;
        }
        let param_names: alloc::collections::BTreeSet<&str> =
            f.generic_params.iter().map(|gp| gp.name.as_str()).collect();
        let mut inferred: BTreeMap<String, TypeId> = BTreeMap::new();
        let ((), _) = self.with_speculative_probe(|this| {
            for (i, a) in args.iter().enumerate() {
                let Some(p) = f.params.get(i) else {
                    break;
                };
                let Some(ref pte) = p.ty else {
                    continue;
                };
                if !this.type_expr_mentions_any(pte, &param_names) {
                    continue;
                }
                let arg_ty = this.check_expr(&a.value, None).ty;
                this.unify_generic_type_expr(pte, arg_ty, &param_names, &mut inferred);
            }
            if inferred.len() < f.generic_params.len()
                && let Some(exp_ty) = expected
                && this.type_expr_mentions_any(&f.ret, &param_names)
            {
                this.unify_generic_type_expr(&f.ret, exp_ty, &param_names, &mut inferred);
            }
        });
        self.bind_group_params(&owner_mod, &f.generic_params, &mut inferred);
        if inferred.len() != f.generic_params.len() {
            return None;
        }
        let inst =
            self.instantiate_generic_item_with_types(&owner_mod, &item_name, &inferred, span)?;
        self.modules
            .get(&inst)
            .and_then(|m| m.fns.get(&item_name))
            .copied()
    }

    fn try_infer_generic_macro_callee(
        &mut self,
        callee: &Expr,
        args: &[CallArg],
        expected: Option<TypeId>,
        span: Span,
    ) -> Option<(String, MacroDecl)> {
        let (owner_mod, item_name) = match &callee.kind {
            ExprKind::Ident(name) => {
                if self.lookup_scope(name).is_some() {
                    return None;
                }
                self.find_generic_item_in_scope(name)?
            }
            ExprKind::Path {
                segments,
                generic_args,
            } if generic_args.is_empty() && segments.len() >= 2 => {
                let prefix = segments[..segments.len() - 1].join("::");
                let leaf = segments.last().unwrap();
                self.find_generic_item_qualified(&prefix, leaf)?
            }
            _ => return None,
        };
        let tmpl = self
            .generic_items
            .get(&(owner_mod.clone(), item_name.clone()))?
            .clone();
        let crate::c3::ast::TopDecl::Macro(m) = &tmpl.decl else {
            return None;
        };
        if m.receiver_type.is_some()
            || m.generic_params.is_empty()
            || !m.generic_params.iter().all(|gp| gp.is_type)
        {
            return None;
        }
        let param_names: alloc::collections::BTreeSet<&str> =
            m.generic_params.iter().map(|gp| gp.name.as_str()).collect();
        let mut inferred: BTreeMap<String, TypeId> = BTreeMap::new();
        let ((), _) = self.with_speculative_probe(|this| {
            for (i, a) in args.iter().enumerate() {
                let Some(p) = m.params.get(i) else {
                    break;
                };
                let Some(ref pte) = p.ty else {
                    continue;
                };
                if !this.type_expr_mentions_any(pte, &param_names) {
                    continue;
                }
                let arg_ty = this.check_expr(&a.value, None).ty;
                this.unify_generic_type_expr(pte, arg_ty, &param_names, &mut inferred);
            }
            if inferred.len() < m.generic_params.len()
                && let Some(exp_ty) = expected
            {
                if let Some(ref ret_te) = m.ret
                    && this.type_expr_mentions_any(ret_te, &param_names)
                {
                    this.unify_generic_type_expr(ret_te, exp_ty, &param_names, &mut inferred);
                } else if let FnBody::Expr(ref body_e) = m.body
                    && let ExprKind::TypedInit { ref ty, .. } | ExprKind::Cast { ref ty, .. } =
                        body_e.kind
                    && this.type_expr_mentions_any(ty, &param_names)
                {
                    this.unify_generic_type_expr(ty, exp_ty, &param_names, &mut inferred);
                }
            }
        });
        self.bind_group_params(&owner_mod, &m.generic_params, &mut inferred);
        if inferred.len() != m.generic_params.len() {
            return None;
        }
        let inst =
            self.instantiate_generic_item_with_types(&owner_mod, &item_name, &inferred, span)?;
        let mdecl = self
            .modules
            .get(&inst)
            .and_then(|ms| ms.macros.get(&item_name))
            .cloned()?;
        Some((inst, mdecl))
    }

    fn type_expr_mentions_any(
        &self,
        te: &crate::c3::ast::TypeExpr,
        names: &alloc::collections::BTreeSet<&str>,
    ) -> bool {
        use crate::c3::ast::TypeExprKind;
        match &te.kind {
            TypeExprKind::Named { path, generic_args } => {
                (path.len() == 1 && names.contains(path[0].as_str()))
                    || generic_args.iter().any(|ga| match ga {
                        crate::c3::ast::GenericArg::Type(t) => {
                            self.type_expr_mentions_any(t, names)
                        }
                        _ => false,
                    })
            }
            TypeExprKind::Ptr(i)
            | TypeExprKind::Slice(i)
            | TypeExprKind::Array(i, _)
            | TypeExprKind::InferredArray(i)
            | TypeExprKind::Vector(i, _)
            | TypeExprKind::InferredVector(i)
            | TypeExprKind::Optional(i) => self.type_expr_mentions_any(i, names),
            TypeExprKind::FnPtr { ret, params, .. } => {
                self.type_expr_mentions_any(ret, names)
                    || params.iter().any(|p| self.type_expr_mentions_any(p, names))
            }
            _ => false,
        }
    }

    fn unify_generic_type_expr(
        &self,
        te: &crate::c3::ast::TypeExpr,
        actual: TypeId,
        names: &alloc::collections::BTreeSet<&str>,
        out: &mut BTreeMap<String, TypeId>,
    ) {
        use crate::c3::ast::TypeExprKind;
        match &te.kind {
            TypeExprKind::Named { path, generic_args }
                if path.len() == 1
                    && generic_args.is_empty()
                    && names.contains(path[0].as_str()) =>
            {
                out.entry(path[0].clone()).or_insert(actual);
            }
            TypeExprKind::Named { path, generic_args } if !generic_args.is_empty() => {
                let unw = self.types.unwrap_optional(actual);
                let full = self.types.type_name(unw);
                if let Some((mod_part, short)) = full.rsplit_once("::")
                    && path.last().is_some_and(|leaf| leaf == short)
                    && let Some(gargs) = self.generic_inst_args.get(mod_part)
                    && gargs.len() == generic_args.len()
                {
                    for (ga, (_, cv)) in generic_args.iter().zip(gargs.iter()) {
                        if let (crate::c3::ast::GenericArg::Type(sub_te), ConstVal::Typeid(raw)) =
                            (ga, cv)
                            && let Some(sub_tid) = self.find_type_by_stable_id(*raw)
                        {
                            self.unify_generic_type_expr(sub_te, sub_tid, names, out);
                        }
                    }
                }
            }
            TypeExprKind::Slice(inner) => {
                if let Some(elem) = self
                    .types
                    .slice_elem(actual)
                    .or_else(|| self.types.array_info(actual).map(|(e, _)| e))
                    .or_else(|| self.types.vector_info(actual).map(|(e, _)| e))
                {
                    self.unify_generic_type_expr(inner, elem, names, out);
                }
            }
            TypeExprKind::Ptr(inner) => {
                if let Some(pe) = self.types.ptr_elem(actual) {
                    self.unify_generic_type_expr(inner, pe, names, out);
                }
            }
            TypeExprKind::Array(inner, _) | TypeExprKind::InferredArray(inner) => {
                if let Some((ae, _)) = self.types.array_info(actual) {
                    self.unify_generic_type_expr(inner, ae, names, out);
                }
            }
            TypeExprKind::Vector(inner, _) | TypeExprKind::InferredVector(inner) => {
                if let Some((ve, _)) = self.types.vector_info(actual) {
                    self.unify_generic_type_expr(inner, ve, names, out);
                }
            }
            TypeExprKind::Optional(inner) => {
                let unw = self.types.unwrap_optional(actual);
                self.unify_generic_type_expr(inner, unw, names, out);
            }
            _ => {}
        }
    }

    fn module_scope_priority(&self, owner: &str) -> usize {
        if owner == self.cur_mod {
            return 0;
        }
        if let Some(m) = self.modules.get(&self.cur_mod)
            && let Some(pos) = m.imports.iter().position(|imp| imp == owner)
        {
            return pos + 1;
        }
        usize::MAX
    }

    fn invoke_resolved_macro(
        &mut self,
        mmod: &str,
        mdecl: &MacroDecl,
        args: &[CallArg],
        trailing_body: Option<&crate::c3::ast::TrailingBody>,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let eff_mod = if mmod == "__prelude__" {
            self.prelude_macro_origin
                .get(&mdecl.name)
                .cloned()
                .unwrap_or_else(|| String::from(mmod))
        } else {
            String::from(mmod)
        };
        let munit = if eff_mod == self.cur_mod
            && self.modules.get(&eff_mod).is_some_and(|m| {
                m.local_macros
                    .contains_key(&(self.eff_unit_idx(), mdecl.name.clone()))
            }) {
            self.eff_unit_idx()
        } else {
            self.macro_units
                .get(&(eff_mod.clone(), mdecl.name.clone()))
                .or_else(|| {
                    self.macro_units
                        .get(&(String::from(mmod), mdecl.name.clone()))
                })
                .copied()
                .unwrap_or(self.cur_unit_idx)
        };
        self.expand_macro_call(
            (&eff_mod, munit),
            mdecl,
            None,
            args,
            trailing_body,
            expected,
            span,
        )
    }

    fn try_check_type_qualified_method_call(
        &mut self,
        rty: TypeId,
        method_name: &str,
        args: &[CallArg],
        trailing_body: Option<&crate::c3::ast::TrailingBody>,
        expected: Option<TypeId>,
        span: Span,
    ) -> Option<TypedExpr> {
        let mut candidates = alloc::vec![rty];
        let unw = self.types.unwrap_distinct(rty);
        if unw != rty {
            candidates.push(unw);
        }
        let base_len = candidates.len();
        for i in 0..base_len {
            match self.types.get(candidates[i]).kind {
                TypeKind::Vector { elem, len } if len > 0 => {
                    let w = self.types.make_vector(elem, 0);
                    if !candidates.contains(&w) {
                        candidates.push(w);
                    }
                }
                TypeKind::Array { elem, len } if len > 0 => {
                    let w = self.types.make_array(elem, 0);
                    if !candidates.contains(&w) {
                        candidates.push(w);
                    }
                }
                _ => {}
            }
        }
        for (_, anc) in self.types.inline_ancestors(rty) {
            if !candidates.contains(&anc) {
                candidates.push(anc);
            }
        }
        for &cty in &candidates {
            if let Some((mmod, munit, mdecl)) = self
                .macro_methods
                .get(&(cty, String::from(method_name)))
                .cloned()
            {
                self.check_method_visibility(cty, method_name, span);
                let (recv, rest) = if let Some(first) = args.first() {
                    (Some(self.check_expr(&first.value, None)), &args[1..])
                } else {
                    (None, args)
                };
                return Some(self.expand_macro_call(
                    (&mmod, munit),
                    &mdecl,
                    recv,
                    rest,
                    trailing_body,
                    expected,
                    span,
                ));
            }
        }
        for &cty in &candidates {
            if let Some(&fid) = self.methods.get(&(cty, String::from(method_name))) {
                self.check_method_visibility(cty, method_name, span);
                let (recv, rest) = if let Some(first) = args.first() {
                    (Some(self.check_expr(&first.value, None)), &args[1..])
                } else {
                    (None, args)
                };
                return Some(self.build_direct_call(fid, recv, rest, span));
            }
        }
        None
    }

    fn check_method_call(
        &mut self,
        base: &Expr,
        method_name: &str,
        args: &[CallArg],
        trailing_body: Option<&crate::c3::ast::TrailingBody>,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let recv = self.check_lvalue_expr(base);
        if self.types.is_optional(recv.ty) {
            return self.lift_one_opt(recv, span, |this, inner| {
                this.check_method_call_on_recv(
                    inner,
                    method_name,
                    args,
                    trailing_body,
                    expected,
                    span,
                )
            });
        }
        self.check_method_call_on_recv(recv, method_name, args, trailing_body, expected, span)
    }

    /// True when `name` on a value of `ty` is a built-in member, which a method
    /// of that name does not replace: `len` of an array, a vector, or a slice
    /// without `[]`, `ptr` of a slice or `any`, `type` of `any`, and `ordinal`
    /// of an enum.
    fn is_builtin_member(&self, ty: TypeId, name: &str) -> bool {
        let flat = self.types.unwrap_distinct(ty);
        match (&self.types.get(flat).kind, name) {
            (TypeKind::Array { .. } | TypeKind::Vector { .. }, "len") => true,
            (TypeKind::Slice(_), "len") => self.find_operator(ty, OperatorKind::Index).is_none(),
            (TypeKind::Slice(_) | TypeKind::Any, "ptr") | (TypeKind::Any, "type") => true,
            (TypeKind::Enum(e), "ordinal") => !e.is_constset,
            _ => false,
        }
    }

    fn check_method_call_on_recv(
        &mut self,
        recv: TypedExpr,
        method_name: &str,
        args: &[CallArg],
        trailing_body: Option<&crate::c3::ast::TrailingBody>,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let rty = recv.ty;
        let deref_ty = self.types.ptr_elem(rty);

        // `@tag` queries on functions, lambdas, and struct members.
        if matches!(method_name, "has_tag" | "get_tag") && args.len() == 1 {
            let owner = match recv.kind {
                TypedExprKind::FnRef(fid) => Some(self.fn_tag_owner(fid)),
                TypedExprKind::Const(ConstVal::Member {
                    owner_ty,
                    field_idx,
                }) => Some(self.field_tag_owner(owner_ty, field_idx)),
                _ => None,
            };
            if let Some(owner) = owner {
                return self.check_tag_query(&owner, method_name, &args[0].value, expected, span);
            }
        }

        if self.is_builtin_member(rty, method_name) {
            self.err(
                span,
                "This value cannot be invoked, did you accidentally add ()?",
            );
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: expected.unwrap_or(TypeId::INT),
                span,
            };
        }
        self.ensure_pending_method_registered(rty, method_name);
        if let Some(dt) = deref_ty {
            self.ensure_pending_method_registered(dt, method_name);
        }

        // Search exact type, pointee type, EVERY step of any `Distinct` typedef chain
        // (e.g. `PathPosix -> PathCommon -> String -> char[]`), and inline parents.
        let mut candidates = alloc::vec![rty];
        if let Some(dt) = deref_ty {
            candidates.push(dt);
        }
        let push_distinct_chain = |mut cur: TypeId, out: &mut Vec<TypeId>| {
            for _ in 0..self.types.len() {
                if let TypeKind::Distinct { inner, .. } = self.types.get(cur).kind {
                    if !out.contains(&inner) {
                        out.push(inner);
                    }
                    cur = inner;
                } else {
                    break;
                }
            }
        };
        push_distinct_chain(rty, &mut candidates);
        if let Some(dt) = deref_ty {
            push_distinct_chain(dt, &mut candidates);
        }
        // Append the 64-bit integer aliases (`usz`/`uptr` <-> `ulong`, `isz`/`iptr` <-> `long`)
        // and wildcard vector (`T[<*>]`) / array (`T[*]`) method receiver candidates.
        let base_cands_len = candidates.len();
        for i in 0..base_cands_len {
            let cty = candidates[i];
            let alias_int = match cty {
                TypeId::USZ | TypeId::UPTR => Some(TypeId::ULONG),
                TypeId::ISZ | TypeId::IPTR => Some(TypeId::LONG),
                TypeId::ULONG => Some(TypeId::USZ),
                TypeId::LONG => Some(TypeId::ISZ),
                _ => None,
            };
            if let Some(at) = alias_int
                && !candidates.contains(&at)
            {
                candidates.push(at);
            }
            match self.types.get(cty).kind {
                TypeKind::Vector { elem, len } if len > 0 => {
                    let wild = self.types.make_vector(elem, 0);
                    if !candidates.contains(&wild) {
                        candidates.push(wild);
                    }
                }
                TypeKind::Array { elem, len } if len > 0 => {
                    let wild = self.types.make_array(elem, 0);
                    if !candidates.contains(&wild) {
                        candidates.push(wild);
                    }
                }
                _ => {}
            }
        }
        // Check macro methods first
        for &cty in &candidates {
            if let Some((mmod, munit, mdecl)) = self
                .macro_methods
                .get(&(cty, String::from(method_name)))
                .cloned()
            {
                self.check_method_visibility(cty, method_name, span);
                let eff_recv = if let Some(dty) = deref_ty
                    && cty != rty
                    && mdecl
                        .params
                        .first()
                        .is_some_and(|p| p.kind != MacroParamKind::Ref)
                {
                    TypedExpr {
                        kind: TypedExprKind::Deref(Box::new(recv)),
                        ty: dty,
                        span,
                    }
                } else {
                    recv
                };
                return self.expand_macro_call(
                    (&mmod, munit),
                    &mdecl,
                    Some(eff_recv),
                    args,
                    trailing_body,
                    expected,
                    span,
                );
            }
        }
        for &cty in &candidates {
            if let Some(&fid) = self.methods.get(&(cty, String::from(method_name))) {
                self.check_method_visibility(cty, method_name, span);
                return self.build_direct_call(fid, Some(recv), args, span);
            }
        }

        // Method inheritance through `inline` struct fields.
        let base_struct_ty = deref_ty.unwrap_or(rty);
        for (offset, anc_ty) in self.types.inline_ancestors(base_struct_ty) {
            let anc_base = self.types.unwrap_distinct(anc_ty);
            let sub_recv = |recv_expr: TypedExpr| {
                let obj = if let Some(dty) = deref_ty {
                    TypedExpr {
                        kind: TypedExprKind::Deref(Box::new(recv_expr)),
                        ty: dty,
                        span,
                    }
                } else {
                    recv_expr
                };
                TypedExpr {
                    kind: TypedExprKind::Field {
                        base: Box::new(obj),
                        offset,
                        bitfield: None,
                        member: None,
                    },
                    ty: anc_ty,
                    span,
                }
            };
            for &aty in &[anc_ty, anc_base] {
                if let Some((mmod, munit, mdecl)) = self
                    .macro_methods
                    .get(&(aty, String::from(method_name)))
                    .cloned()
                {
                    return self.expand_macro_call(
                        (&mmod, munit),
                        &mdecl,
                        Some(sub_recv(recv)),
                        args,
                        trailing_body,
                        expected,
                        span,
                    );
                }
                if let Some(&fid) = self.methods.get(&(aty, String::from(method_name))) {
                    self.check_method_visibility(aty, method_name, span);
                    return self.build_direct_call(fid, Some(sub_recv(recv)), args, span);
                }
            }
            if self.types.is_interface(anc_ty)
                && self
                    .types
                    .interface_layout(anc_ty)
                    .is_some_and(|il| il.methods.iter().any(|m| m.name == method_name))
            {
                return self.check_method_call_on_recv(
                    sub_recv(recv),
                    method_name,
                    args,
                    trailing_body,
                    expected,
                    span,
                );
            }
        }

        // Dynamic dispatch on an `interface` value (or pointer to interface).
        let iface_ty_opt = if self.types.is_interface(rty) {
            Some((rty, recv.clone()))
        } else if let Some(dty) = deref_ty
            && self.types.is_interface(dty)
        {
            Some((
                dty,
                TypedExpr {
                    kind: TypedExprKind::Deref(Box::new(recv.clone())),
                    ty: dty,
                    span,
                },
            ))
        } else {
            None
        };
        if let Some((ity, irecv)) = iface_ty_opt
            && let Some(il) = self.types.interface_layout(ity).cloned()
            && let Some(msig) = il.methods.iter().find(|m| m.name == method_name)
        {
            let targs = self.check_interface_call_args(ity, msig, args, span);
            let method_hash =
                fnv1a_64_nonzero(format!("iface:{}::{}", il.name, msig.name).as_bytes());
            let mut targets = Vec::new();
            let mut seen_tids = alloc::collections::BTreeSet::new();
            let all_type_count = self.types.len();
            for tid_raw in 0..all_type_count {
                let cty = TypeId(tid_raw as u32);
                if !matches!(
                    self.types.get(cty).kind,
                    TypeKind::Struct(_)
                        | TypeKind::Distinct { .. }
                        | TypeKind::Enum(_)
                        | TypeKind::Bitstruct(_)
                ) {
                    continue;
                }
                if self.type_implements_interface(cty, ity).is_ok()
                    && let Some((fid, off)) = self.find_method_for_type(cty, method_name)
                    && !self.fn_sigs[fid.0 as usize].is_extern
                {
                    let tid_val = self.types.stable_typeid(cty);
                    if seen_tids.insert(tid_val) {
                        targets.push((tid_val, fid, off));
                    }
                }
            }
            let on_miss = if !msig.is_optional && self.safe_mode_panic_enabled() {
                Some(Box::new(self.build_safe_panic_stmt(
                    String::from("No method could be found on target"),
                    format!("No method '{method_name}' could be found on target"),
                    Vec::new(),
                    span,
                )))
            } else {
                None
            };
            return TypedExpr {
                kind: TypedExprKind::InterfaceCall {
                    receiver: Box::new(irecv),
                    args: targs,
                    param_tys: msig.params.clone(),
                    method_hash,
                    targets,
                    is_optional: msig.is_optional,
                    on_miss,
                },
                ty: msig.ret,
                span,
            };
        }

        // Check function pointer field (including distinct or optional `FnPtr` fields): `obj.cb(args)`
        if let Some((off, fty, _)) = self
            .types
            .lookup_field(deref_ty.unwrap_or(rty), method_name)
        {
            let opt_inner = self.types.unwrap_optional(fty);
            let fp_kind = self
                .types
                .get(self.types.unwrap_distinct(opt_inner))
                .kind
                .clone();
            if matches!(fp_kind, TypeKind::FnPtr { .. }) {
                let base_obj = if let Some(dty) = deref_ty {
                    TypedExpr {
                        kind: TypedExprKind::Deref(Box::new(recv)),
                        ty: dty,
                        span,
                    }
                } else {
                    recv
                };
                let fp = TypedExpr {
                    kind: TypedExprKind::Field {
                        base: Box::new(base_obj),
                        offset: off,
                        bitfield: None,
                        member: None,
                    },
                    ty: fty,
                    span,
                };
                if self.types.is_optional(fty) {
                    return self.lift_one_opt(fp, span, |this, inner_fp| {
                        this.build_indirect_call(inner_fp, args, span)
                    });
                }
                return self.build_indirect_call(fp, args, span);
            }
        }

        // Check enum associated `FnPtr` value (`c.func(args)` on `enum Col : int (IntFn func)`).
        let enum_cand = self.types.unwrap_inline_distinct(deref_ty.unwrap_or(rty));
        if let TypeKind::Enum(el) = self.types.get(enum_cand).kind.clone()
            && let Some((idx, (_, fty))) = el
                .assoc_fields
                .iter()
                .enumerate()
                .find(|(_, (fnm, _))| fnm == method_name)
        {
            let opt_inner = self.types.unwrap_optional(*fty);
            if matches!(
                self.types.get(self.types.unwrap_distinct(opt_inner)).kind,
                TypeKind::FnPtr { .. }
            ) {
                let base_obj = if let Some(dty) = deref_ty {
                    TypedExpr {
                        kind: TypedExprKind::Deref(Box::new(recv)),
                        ty: dty,
                        span,
                    }
                } else {
                    recv
                };
                let enum_obj = if base_obj.ty != enum_cand {
                    let from = base_obj.ty;
                    TypedExpr {
                        kind: TypedExprKind::Cast {
                            expr: Box::new(base_obj),
                            from,
                            to: enum_cand,
                        },
                        ty: enum_cand,
                        span,
                    }
                } else {
                    base_obj
                };
                let fp = TypedExpr {
                    kind: TypedExprKind::EnumAssoc {
                        enum_ty: enum_cand,
                        expr: Box::new(enum_obj),
                        assoc_idx: idx,
                    },
                    ty: *fty,
                    span,
                };
                if self.types.is_optional(*fty) {
                    return self.lift_one_opt(fp, span, |this, inner_fp| {
                        this.build_indirect_call(inner_fp, args, span)
                    });
                }
                return self.build_indirect_call(fp, args, span);
            }
        }

        self.err(
            span,
            format!(
                "no method `{method_name}` on `{}`",
                self.types.type_name(rty)
            ),
        );
        TypedExpr {
            kind: TypedExprKind::Const(ConstVal::Int(0)),
            ty: expected.unwrap_or(TypeId::INT),
            span,
        }
    }

    fn check_interface_call_args(
        &mut self,
        ity: TypeId,
        msig: &crate::c3::types::InterfaceMethodSig,
        args: &[CallArg],
        span: Span,
    ) -> Vec<TypedExpr> {
        let Some((iface_mod, param_sigs)) = self
            .iface_method_params
            .get(&(ity, msig.name.clone()))
            .cloned()
        else {
            let mut targs = Vec::new();
            for (i, a) in args.iter().enumerate() {
                let pt = msig.params.get(i).copied();
                let ce = self.check_expr(&a.value, pt);
                targs.push(if let Some(p) = pt {
                    self.coerce_expr(ce, p)
                } else {
                    ce
                });
            }
            return targs;
        };
        let mut ordered: Vec<Option<TypedExpr>> = alloc::vec![None; param_sigs.len()];
        let mut pos_idx = 0usize;
        let mut arg_idx = 0usize;
        while arg_idx < args.len() {
            let a = &args[arg_idx];
            if let Some(ref aname) = a.name {
                if let Some((pi, ps)) = param_sigs
                    .iter()
                    .enumerate()
                    .find(|(_, p)| p.name.as_deref() == Some(aname.as_str()))
                {
                    let ce = self.check_expr(&a.value, Some(ps.ty));
                    ordered[pi] = Some(self.coerce_expr(ce, ps.ty));
                } else {
                    self.err(a.span, format!("unknown named argument `{aname}`"));
                }
                arg_idx += 1;
            } else if pos_idx < param_sigs.len() {
                if let Some(elem_ty) = param_sigs[pos_idx].vararg_elem {
                    let slice_ty = param_sigs[pos_idx].ty;
                    let mut va_args = Vec::new();
                    while arg_idx < args.len() && args[arg_idx].name.is_none() {
                        va_args.push(&args[arg_idx]);
                        arg_idx += 1;
                    }
                    ordered[pos_idx] = Some(self.pack_typed_varargs(
                        elem_ty,
                        slice_ty,
                        &va_args,
                        param_sigs[pos_idx].is_vararg_untyped,
                        span,
                    ));
                    pos_idx += 1;
                } else {
                    let pty = param_sigs[pos_idx].ty;
                    let ce = self.check_expr(&a.value, Some(pty));
                    ordered[pos_idx] = Some(self.coerce_expr(ce, pty));
                    pos_idx += 1;
                    arg_idx += 1;
                }
            } else {
                arg_idx += 1;
            }
        }
        let mut final_args = Vec::with_capacity(param_sigs.len());
        for (i, slot) in ordered.into_iter().enumerate() {
            if let Some(v) = slot {
                final_args.push(v);
            } else if let Some(elem_ty) = param_sigs[i].vararg_elem {
                final_args.push(self.pack_typed_varargs(
                    elem_ty,
                    param_sigs[i].ty,
                    &[],
                    param_sigs[i].is_vararg_untyped,
                    span,
                ));
            } else if let Some(ref def_expr) = param_sigs[i].default {
                let prev_mod = if !iface_mod.is_empty() {
                    Some(core::mem::replace(&mut self.cur_mod, iface_mod.clone()))
                } else {
                    None
                };
                let saved_scopes = core::mem::take(&mut self.scopes);
                let saved_mos = core::mem::take(&mut self.macro_owner_stack);
                let key = (iface_mod.clone(), msig.name.clone(), i);
                let ce = self.check_default_value(key, def_expr, param_sigs[i].ty);
                self.macro_owner_stack = saved_mos;
                self.scopes = saved_scopes;
                if let Some(pm) = prev_mod {
                    self.cur_mod = pm;
                }
                final_args.push(self.coerce_expr(ce, param_sigs[i].ty));
            } else {
                self.err(
                    span,
                    format!("missing argument {} in call to `{}`", i + 1, msig.name),
                );
                final_args.push(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: param_sigs[i].ty,
                    span,
                });
            }
        }
        final_args
    }

    fn build_direct_call(
        &mut self,
        fid: FnId,
        receiver: Option<TypedExpr>,
        args: &[CallArg],
        span: Span,
    ) -> TypedExpr {
        let sig = self.fn_sigs[fid.0 as usize].clone();
        let param_offset = usize::from(receiver.is_some() && !sig.params.is_empty());
        if let Some(&fmt_idx) = self.fn_format_attrs.get(&fid) {
            let va_start_param = sig
                .params
                .iter()
                .position(|p| p.vararg_elem.is_some())
                .or_else(|| sig.is_variadic.then_some(sig.params.len()));
            self.check_format_attr_call(fmt_idx, args, param_offset, va_start_param);
        }
        self.check_named_args_in_order(args, |aname| {
            sig.params
                .iter()
                .position(|p| p.name.as_deref() == Some(aname))
                .map(|i| i.saturating_sub(param_offset))
        });
        let mut ordered: Vec<Option<TypedExpr>> = alloc::vec![None; sig.params.len()];
        let mut extra_variadic: Vec<TypedExpr> = Vec::new();
        let mut pos_idx = 0usize;

        if let Some(recv) = receiver
            && let Some(first_param) = sig.params.first()
        {
            let adapted = if recv.ty == first_param.ty {
                recv
            } else if self.types.ptr_elem(first_param.ty) == Some(recv.ty)
                || (self.types.is_ptr(first_param.ty) && !self.types.is_ptr(recv.ty))
            {
                TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(recv)),
                    ty: first_param.ty,
                    span,
                }
            } else if self.types.ptr_elem(recv.ty) == Some(first_param.ty)
                || (!self.types.is_ptr(first_param.ty) && self.types.is_ptr(recv.ty))
            {
                TypedExpr {
                    kind: TypedExprKind::Deref(Box::new(recv)),
                    ty: first_param.ty,
                    span,
                }
            } else {
                self.coerce_expr(recv, first_param.ty)
            };
            ordered[0] = Some(adapted);
            pos_idx = 1;
        }

        let mut has_lifted_opt = false;
        let mut splat_setup: Vec<TypedStmt> = Vec::new();
        let mut arg_idx = 0usize;
        while arg_idx < args.len() {
            let a = &args[arg_idx];
            if a.is_splat
                && a.name.is_none()
                && (pos_idx >= sig.params.len() || sig.params[pos_idx].vararg_elem.is_none())
            {
                if let Some(elems) = self.try_expand_runtime_splat(a, &mut splat_setup) {
                    for elem_e in elems {
                        if pos_idx < sig.params.len() {
                            let pty = sig.params[pos_idx].ty;
                            ordered[pos_idx] = Some(self.coerce_expr(elem_e, pty));
                            pos_idx += 1;
                        } else {
                            extra_variadic.push(elem_e);
                        }
                    }
                    arg_idx += 1;
                    continue;
                }
                let _ = self.check_expr(&a.value, None);
                self.err(
                    a.span,
                    "Only a value with a length known at compile time can be splatted.",
                );
                arg_idx += 1;
                continue;
            }
            if let Some(ref aname) = a.name {
                if let Some((pi, ps)) = sig
                    .params
                    .iter()
                    .enumerate()
                    .find(|(_, p)| p.name.as_deref() == Some(aname.as_str()))
                {
                    let ce = self.check_expr(&a.value, Some(ps.ty));
                    if self.types.is_optional(ce.ty) && !self.types.is_optional(ps.ty) {
                        has_lifted_opt = true;
                        ordered[pi] = Some(ce);
                    } else {
                        ordered[pi] = Some(self.coerce_expr(ce, ps.ty));
                    }
                } else {
                    self.err(a.span, format!("unknown named argument `{aname}`"));
                }
                arg_idx += 1;
            } else if pos_idx < sig.params.len() {
                if let Some(elem_ty) = sig.params[pos_idx].vararg_elem {
                    let slice_ty = sig.params[pos_idx].ty;
                    let mut va_args = Vec::new();
                    while arg_idx < args.len() && args[arg_idx].name.is_none() {
                        va_args.push(&args[arg_idx]);
                        arg_idx += 1;
                    }
                    let packed = self.pack_typed_varargs(
                        elem_ty,
                        slice_ty,
                        &va_args,
                        sig.params[pos_idx].is_vararg_untyped,
                        span,
                    );
                    if self.types.is_optional(packed.ty) && !self.types.is_optional(slice_ty) {
                        has_lifted_opt = true;
                    }
                    ordered[pos_idx] = Some(packed);
                    pos_idx += 1;
                } else {
                    let pty = sig.params[pos_idx].ty;
                    let ce = self.check_expr(&a.value, Some(pty));
                    if self.types.is_optional(ce.ty) && !self.types.is_optional(pty) {
                        has_lifted_opt = true;
                        ordered[pos_idx] = Some(ce);
                    } else {
                        ordered[pos_idx] = Some(self.coerce_expr(ce, pty));
                    }
                    pos_idx += 1;
                    arg_idx += 1;
                }
            } else {
                let mut ve = self.check_expr(&a.value, None);
                if sig.is_extern && matches!(ve.kind, TypedExprKind::StringLit(_)) {
                    ve = self.coerce_expr(ve, TypeId::CHAR_PTR);
                }
                extra_variadic.push(ve);
                arg_idx += 1;
            }
        }

        let mut final_args = Vec::new();
        for (i, slot) in ordered.into_iter().enumerate() {
            if let Some(v) = slot {
                final_args.push(v);
            } else if let Some(elem_ty) = sig.params[i].vararg_elem {
                final_args.push(self.pack_typed_varargs(
                    elem_ty,
                    sig.params[i].ty,
                    &[],
                    sig.params[i].is_vararg_untyped,
                    span,
                ));
            } else if let Some(ref def_expr) = sig.params[i].default {
                let prev_mod = if !sig.module.is_empty() {
                    Some(core::mem::replace(&mut self.cur_mod, sig.module.clone()))
                } else {
                    None
                };
                let saved_scopes = core::mem::take(&mut self.scopes);
                let saved_mos = core::mem::take(&mut self.macro_owner_stack);
                let key = (sig.module.clone(), sig.name.clone(), i);
                let ce = self.check_default_value(key, def_expr, sig.params[i].ty);
                self.macro_owner_stack = saved_mos;
                self.scopes = saved_scopes;
                if let Some(pm) = prev_mod {
                    self.cur_mod = pm;
                }
                final_args.push(self.coerce_expr(ce, sig.params[i].ty));
            } else {
                self.err(
                    span,
                    format!("missing argument {} in call to `{}`", i + 1, sig.name),
                );
                final_args.push(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: sig.params[i].ty,
                    span,
                });
            }
        }
        final_args.extend(extra_variadic);
        for (i, p) in sig.params.iter().enumerate() {
            if let Some(arg_e) = final_args.get(i) {
                self.check_call_arg_inout_and_const(p.inout_mode, arg_e, arg_e.span);
            }
        }
        self.check_fn_static_requires(fid, &final_args, span);

        let call_expr = if has_lifted_opt {
            self.lifted_opt_call_spans.insert(span);
            self.wrap_lifted_opt_call(fid, &sig, final_args, span)
        } else {
            TypedExpr {
                kind: TypedExprKind::Call {
                    callee: if sig.is_extern {
                        Callee::Extern(fid)
                    } else {
                        Callee::Direct(fid)
                    },
                    args: final_args,
                },
                ty: sig.ret,
                span,
            }
        };
        if splat_setup.is_empty() {
            call_expr
        } else {
            let rty = call_expr.ty;
            TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts: splat_setup,
                    value: Some(Box::new(call_expr)),
                },
                ty: rty,
                span,
            }
        }
    }

    pub(crate) fn lift_one_opt(
        &mut self,
        opt_expr: TypedExpr,
        span: Span,
        build_inner: impl FnOnce(&mut Self, TypedExpr) -> TypedExpr,
    ) -> TypedExpr {
        let opt_ty = opt_expr.ty;
        let inner_ty = self.types.unwrap_optional(opt_ty);
        let opt_lid = self.alloc_local(String::from("__opt_l"), opt_ty, false);
        let opt_ref = TypedExpr {
            kind: TypedExprKind::Local(opt_lid),
            ty: opt_ty,
            span,
        };
        let unwrapped = TypedExpr {
            kind: TypedExprKind::OptionalVal(Box::new(opt_ref)),
            ty: inner_ty,
            span,
        };
        let res = build_inner(self, unwrapped);
        let res_opt_ty = self.types.make_optional(res.ty);
        let out_lid = self.alloc_local(String::from("__opt_res"), res_opt_ty, false);
        let out_ref = TypedExpr {
            kind: TypedExprKind::Local(out_lid),
            ty: res_opt_ty,
            span,
        };
        let ok_stmt = if res.ty == TypeId::VOID {
            TypedStmt {
                kind: TypedStmtKind::Expr(res),
                span,
            }
        } else {
            let ok_rhs = if self.types.is_optional(res.ty) {
                res
            } else {
                TypedExpr {
                    kind: TypedExprKind::OptionalOk(Box::new(res)),
                    ty: res_opt_ty,
                    span,
                }
            };
            TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::Assign {
                        lhs: Box::new(out_ref.clone()),
                        rhs: Box::new(ok_rhs),
                    },
                    ty: res_opt_ty,
                    span,
                }),
                span,
            }
        };
        let branch = make_opt_fault_branch(opt_lid, opt_ty, &out_ref, res_opt_ty, ok_stmt, span);
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: alloc::vec![
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: opt_lid,
                            init: Some(opt_expr),
                            zero_init: false,
                        },
                        span,
                    },
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: out_lid,
                            init: None,
                            zero_init: true,
                        },
                        span,
                    },
                    branch,
                ],
                value: Some(Box::new(out_ref)),
            },
            ty: res_opt_ty,
            span,
        }
    }

    fn lift_binary_opt(
        &mut self,
        op: BinaryOp,
        l: TypedExpr,
        r: TypedExpr,
        span: Span,
    ) -> TypedExpr {
        if self.types.is_optional(l.ty) {
            return self.lift_one_opt(l, span, |this, lv| this.check_binary_typed(op, lv, r, span));
        }
        let l_lid = self.alloc_local(String::from("__opt_lhs"), l.ty, false);
        let l_ref = TypedExpr {
            kind: TypedExprKind::Local(l_lid),
            ty: l.ty,
            span,
        };
        let lifted = self.lift_one_opt(r, span, |this, rv| {
            this.check_binary_typed(op, l_ref, rv, span)
        });
        let res_ty = lifted.ty;
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: alloc::vec![TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: l_lid,
                        init: Some(l),
                        zero_init: false,
                    },
                    span,
                }],
                value: Some(Box::new(lifted)),
            },
            ty: res_ty,
            span,
        }
    }

    fn wrap_lifted_opt_call(
        &mut self,
        fid: FnId,
        sig: &super::FnSig,
        args: Vec<TypedExpr>,
        span: Span,
    ) -> TypedExpr {
        let res_opt_ty = self.types.make_optional(sig.ret);
        let out_lid = self.alloc_local(String::from("__opt_call"), res_opt_ty, false);
        let out_ref = TypedExpr {
            kind: TypedExprKind::Local(out_lid),
            ty: res_opt_ty,
            span,
        };
        // Evaluate every argument strictly left-to-right; for optional args being lifted
        // to non-optional params, branch immediately on fault before evaluating later args.
        enum ArgStep {
            Plain(crate::c3::hir::LocalId, TypedExpr),
            Opt(crate::c3::hir::LocalId, TypedExpr),
        }
        let mut steps: Vec<ArgStep> = Vec::with_capacity(args.len());
        let mut unwrapped_args = Vec::with_capacity(args.len());
        for (i, a) in args.into_iter().enumerate() {
            let pty = sig.params.get(i).map(|p| p.ty);
            if self.types.is_optional(a.ty) && pty.is_some_and(|p| !self.types.is_optional(p)) {
                let pty = pty.unwrap();
                let oty = a.ty;
                let inner_ty = self.types.unwrap_optional(oty);
                let lid = self.alloc_local(format!("__opt_arg_{i}"), oty, false);
                steps.push(ArgStep::Opt(lid, a));
                let val = TypedExpr {
                    kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                        kind: TypedExprKind::Local(lid),
                        ty: oty,
                        span,
                    })),
                    ty: inner_ty,
                    span,
                };
                unwrapped_args.push(self.coerce_expr(val, pty));
            } else {
                let aty = a.ty;
                let lid = self.alloc_local(format!("__call_arg_{i}"), aty, false);
                steps.push(ArgStep::Plain(lid, a));
                unwrapped_args.push(TypedExpr {
                    kind: TypedExprKind::Local(lid),
                    ty: aty,
                    span,
                });
            }
        }
        let raw_call = TypedExpr {
            kind: TypedExprKind::Call {
                callee: if sig.is_extern {
                    Callee::Extern(fid)
                } else {
                    Callee::Direct(fid)
                },
                args: unwrapped_args,
            },
            ty: sig.ret,
            span,
        };
        let ok_rhs = if self.types.is_optional(sig.ret) {
            raw_call
        } else {
            TypedExpr {
                kind: TypedExprKind::OptionalOk(Box::new(raw_call)),
                ty: res_opt_ty,
                span,
            }
        };
        let mut body = TypedStmt {
            kind: TypedStmtKind::Expr(TypedExpr {
                kind: TypedExprKind::Assign {
                    lhs: Box::new(out_ref.clone()),
                    rhs: Box::new(ok_rhs),
                },
                ty: res_opt_ty,
                span,
            }),
            span,
        };
        for step in steps.into_iter().rev() {
            match step {
                ArgStep::Plain(lid, aexpr) => {
                    body = TypedStmt {
                        kind: TypedStmtKind::Block(alloc::vec![
                            TypedStmt {
                                kind: TypedStmtKind::VarInit {
                                    local: lid,
                                    init: Some(aexpr),
                                    zero_init: false,
                                },
                                span,
                            },
                            body,
                        ]),
                        span,
                    };
                }
                ArgStep::Opt(lid, aexpr) => {
                    let oty = aexpr.ty;
                    let check = make_opt_fault_branch(lid, oty, &out_ref, res_opt_ty, body, span);
                    body = TypedStmt {
                        kind: TypedStmtKind::Block(alloc::vec![
                            TypedStmt {
                                kind: TypedStmtKind::VarInit {
                                    local: lid,
                                    init: Some(aexpr),
                                    zero_init: false,
                                },
                                span,
                            },
                            check,
                        ]),
                        span,
                    };
                }
            }
        }
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: alloc::vec![
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: out_lid,
                            init: None,
                            zero_init: true,
                        },
                        span,
                    },
                    body,
                ],
                value: Some(Box::new(out_ref)),
            },
            ty: res_opt_ty,
            span,
        }
    }

    fn pack_typed_varargs(
        &mut self,
        elem_ty: TypeId,
        slice_ty: TypeId,
        va_args: &[&CallArg],
        is_untyped_any: bool,
        span: Span,
    ) -> TypedExpr {
        if va_args.len() == 1 && va_args[0].is_splat {
            let e = self.check_expr(&va_args[0].value, None);
            let eu = self.types.unwrap_optional(e.ty);
            let elem_is_any = self.types.slice_elem(eu) == Some(TypeId::ANY)
                || self
                    .types
                    .array_info(eu)
                    .is_some_and(|(el, _)| el == TypeId::ANY);
            if !is_untyped_any || elem_is_any {
                if self.types.is_optional(e.ty) {
                    return self.lift_one_opt(e, span, |this, inner| {
                        this.coerce_splat_to_slice(inner, slice_ty, span)
                    });
                }
                return self.coerce_splat_to_slice(e, slice_ty, span);
            }
        }
        if va_args.is_empty() {
            let pty = self.types.make_ptr(elem_ty);
            return TypedExpr {
                kind: TypedExprKind::SliceMake {
                    ptr: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Null),
                        ty: pty,
                        span,
                    }),
                    len: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Uint(0)),
                        ty: TypeId::USZ,
                        span,
                    }),
                },
                ty: slice_ty,
                span,
            };
        }
        let mut stmts = Vec::new();
        let mut flat_items: Vec<(TypedExpr, Span)> = Vec::with_capacity(va_args.len());
        for a in va_args {
            if a.is_splat
                && let Some(elems) = self.try_expand_runtime_splat(a, &mut stmts)
            {
                for el in elems {
                    flat_items.push((el, a.span));
                }
                continue;
            }
            let raw = self.check_expr(
                &a.value,
                if elem_ty == TypeId::ANY {
                    None
                } else {
                    Some(elem_ty)
                },
            );
            flat_items.push((raw, a.span));
        }
        let mut packed = Vec::with_capacity(flat_items.len());
        let mut opt_lifted: Vec<(crate::c3::hir::LocalId, TypeId, TypedExpr)> = Vec::new();
        for (i, (mut raw, aspan)) in flat_items.into_iter().enumerate() {
            let ce = if elem_ty == TypeId::ANY {
                if self.types.is_optional(raw.ty) {
                    let oty = raw.ty;
                    let ity = self.types.unwrap_optional(oty);
                    let olid = self.alloc_local(format!("__va_opt_{i}"), oty, false);
                    opt_lifted.push((olid, oty, raw));
                    raw = TypedExpr {
                        kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                            kind: TypedExprKind::Local(olid),
                            ty: oty,
                            span: aspan,
                        })),
                        ty: ity,
                        span: aspan,
                    };
                }
                if !is_untyped_any && raw.ty == TypeId::ANY {
                    raw
                } else if !is_untyped_any && matches!(self.types.get(raw.ty).kind, TypeKind::Ptr(_))
                {
                    self.coerce_expr(raw, TypeId::ANY)
                } else {
                    let rty = raw.ty;
                    let box_lid = self.alloc_local(format!("__va_any_{i}"), rty, false);
                    stmts.push(TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: box_lid,
                            init: Some(raw),
                            zero_init: false,
                        },
                        span: aspan,
                    });
                    let ptr_expr = TypedExpr {
                        kind: TypedExprKind::AddrOf(Box::new(TypedExpr {
                            kind: TypedExprKind::Local(box_lid),
                            ty: rty,
                            span: aspan,
                        })),
                        ty: self.types.make_ptr(rty),
                        span: aspan,
                    };
                    self.coerce_expr(ptr_expr, TypeId::ANY)
                }
            } else {
                if self.types.is_optional(raw.ty) && !self.types.is_optional(elem_ty) {
                    let oty = raw.ty;
                    let ity = self.types.unwrap_optional(oty);
                    let olid = self.alloc_local(format!("__va_opt_{i}"), oty, false);
                    opt_lifted.push((olid, oty, raw));
                    raw = TypedExpr {
                        kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                            kind: TypedExprKind::Local(olid),
                            ty: oty,
                            span: aspan,
                        })),
                        ty: ity,
                        span: aspan,
                    };
                }
                self.coerce_expr(raw, elem_ty)
            };
            packed.push(ce);
        }
        let arr_ty = self.types.make_array(elem_ty, packed.len() as u64);
        let arr_local = self.alloc_local(String::from("__va_arr"), arr_ty, false);
        let count = packed.len() as u128;
        stmts.push(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: arr_local,
                init: Some(TypedExpr {
                    kind: TypedExprKind::ArrayLit(packed),
                    ty: arr_ty,
                    span,
                }),
                zero_init: true,
            },
            span,
        });
        let pty = self.types.make_ptr(elem_ty);
        let slice_expr = TypedExpr {
            kind: TypedExprKind::SliceMake {
                ptr: Box::new(TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(TypedExpr {
                        kind: TypedExprKind::Local(arr_local),
                        ty: arr_ty,
                        span,
                    })),
                    ty: pty,
                    span,
                }),
                len: Box::new(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Uint(count)),
                    ty: TypeId::USZ,
                    span,
                }),
            },
            ty: slice_ty,
            span,
        };
        let packed_block = TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts,
                value: Some(Box::new(slice_expr)),
            },
            ty: slice_ty,
            span,
        };
        if opt_lifted.is_empty() {
            return packed_block;
        }
        let res_opt_ty = self.types.make_optional(slice_ty);
        let out_lid = self.alloc_local(String::from("__va_opt_res"), res_opt_ty, false);
        let out_ref = TypedExpr {
            kind: TypedExprKind::Local(out_lid),
            ty: res_opt_ty,
            span,
        };
        let mut body_stmt = TypedStmt {
            kind: TypedStmtKind::Expr(TypedExpr {
                kind: TypedExprKind::Assign {
                    lhs: Box::new(out_ref.clone()),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::OptionalOk(Box::new(packed_block)),
                        ty: res_opt_ty,
                        span,
                    }),
                },
                ty: res_opt_ty,
                span,
            }),
            span,
        };
        for (olid, oty, oexpr) in opt_lifted.into_iter().rev() {
            let br = make_opt_fault_branch(olid, oty, &out_ref, res_opt_ty, body_stmt, span);
            body_stmt = TypedStmt {
                kind: TypedStmtKind::Block(alloc::vec![
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: olid,
                            init: Some(oexpr),
                            zero_init: false,
                        },
                        span,
                    },
                    br,
                ]),
                span,
            };
        }
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: alloc::vec![
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: out_lid,
                            init: None,
                            zero_init: true,
                        },
                        span,
                    },
                    body_stmt,
                ],
                value: Some(Box::new(out_ref)),
            },
            ty: res_opt_ty,
            span,
        }
    }

    fn coerce_splat_to_slice(&mut self, e: TypedExpr, slice_ty: TypeId, span: Span) -> TypedExpr {
        if self.types.is_slice(e.ty) {
            return self.coerce_expr(e, slice_ty);
        }
        if let Some((elem, n)) = self
            .types
            .array_info(e.ty)
            .or_else(|| self.types.vector_info(e.ty))
        {
            let (init_s, tmp_ref) = self.alloc_temp_storage("__va_splat_arr", e.ty, e, false, span);
            let pty = self.types.make_ptr(elem);
            if self.types.slice_elem(slice_ty) == Some(TypeId::ANY) && elem != TypeId::ANY {
                let mut stmts = alloc::vec![init_s];
                let base_ptr = TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(tmp_ref)),
                    ty: pty,
                    span,
                };
                let esz = self.types.size_of(elem);
                let tid_val = self.types.stable_typeid(elem);
                let mut any_elems = Vec::with_capacity(n as usize);
                for i in 0..n {
                    let elem_lval = TypedExpr {
                        kind: TypedExprKind::Index {
                            base: Box::new(base_ptr.clone()),
                            index: Box::new(TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Int(i128::from(i))),
                                ty: TypeId::ISZ,
                                span,
                            }),
                            elem_size: esz,
                            bound: None,
                        },
                        ty: elem,
                        span,
                    };
                    let ptr_e = TypedExpr {
                        kind: TypedExprKind::AddrOf(Box::new(elem_lval)),
                        ty: pty,
                        span,
                    };
                    any_elems.push(TypedExpr {
                        kind: TypedExprKind::AnyMake {
                            ptr: Box::new(ptr_e),
                            typeid: Box::new(TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Typeid(tid_val)),
                                ty: TypeId::TYPEID,
                                span,
                            }),
                        },
                        ty: TypeId::ANY,
                        span,
                    });
                }
                let any_arr_ty = self.types.make_array(TypeId::ANY, n);
                let any_arr_lid =
                    self.alloc_local(String::from("__va_splat_any"), any_arr_ty, false);
                stmts.push(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: any_arr_lid,
                        init: Some(TypedExpr {
                            kind: TypedExprKind::ArrayLit(any_elems),
                            ty: any_arr_ty,
                            span,
                        }),
                        zero_init: true,
                    },
                    span,
                });
                let sl = TypedExpr {
                    kind: TypedExprKind::SliceMake {
                        ptr: Box::new(TypedExpr {
                            kind: TypedExprKind::AddrOf(Box::new(TypedExpr {
                                kind: TypedExprKind::Local(any_arr_lid),
                                ty: any_arr_ty,
                                span,
                            })),
                            ty: self.types.make_ptr(TypeId::ANY),
                            span,
                        }),
                        len: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Uint(u128::from(n))),
                            ty: TypeId::USZ,
                            span,
                        }),
                    },
                    ty: slice_ty,
                    span,
                };
                return TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts,
                        value: Some(Box::new(sl)),
                    },
                    ty: slice_ty,
                    span,
                };
            }
            let sl = TypedExpr {
                kind: TypedExprKind::SliceMake {
                    ptr: Box::new(TypedExpr {
                        kind: TypedExprKind::AddrOf(Box::new(tmp_ref)),
                        ty: pty,
                        span,
                    }),
                    len: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Uint(u128::from(n))),
                        ty: TypeId::USZ,
                        span,
                    }),
                },
                ty: self.types.make_slice(elem),
                span,
            };
            let sl = self.coerce_expr(sl, slice_ty);
            return TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts: alloc::vec![init_s],
                    value: Some(Box::new(sl)),
                },
                ty: slice_ty,
                span,
            };
        }
        self.coerce_expr(e, slice_ty)
    }

    fn expand_macro_body_call(&mut self, args: &[CallArg], span: Span) -> TypedExpr {
        let Some(frame) = self.macro_body_frames.pop() else {
            self.err(span, "`@body` used outside a trailing-body macro");
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: TypeId::VOID,
                span,
            };
        };
        // Evaluate or bind arguments passed to `@body(...)` in the macro's scope first.
        let macro_mod = self.cur_mod.clone();
        let macro_scope_depth = self.scopes.len();
        let macro_ret_depth = self.macro_ret_stack.len();
        let macro_owner_depth = self.macro_owner_stack.len();
        let mut body_expr_frame: BTreeMap<String, Option<super::MacroExprBinding>> =
            BTreeMap::new();
        let mut body_ct_vars: Vec<(String, Option<TypeId>, ConstVal)> = Vec::new();
        let mut body_ct_types: Vec<(String, TypeId)> = Vec::new();
        for a in args {
            if a.name.is_some() {
                self.err(
                    a.span,
                    "Named arguments are not supported for body parameters.",
                );
            }
        }
        let mut arg_vals: Vec<Option<TypedExpr>> = Vec::with_capacity(args.len());
        for (i, a) in args.iter().enumerate() {
            let bname = frame.params.get(i).map(String::as_str).unwrap_or("");
            if bname.starts_with('#') {
                body_expr_frame.insert(
                    String::from(bname),
                    Some(super::MacroExprBinding {
                        expr: a.value.clone(),
                        text: a.text.clone(),
                        caller_scope_depth: macro_scope_depth,
                        caller_ret_depth: macro_ret_depth,
                        caller_owner_depth: macro_owner_depth,
                        eval_mod: macro_mod.clone(),
                        snapshot: Some(super::MacroContextSnapshot {
                            scopes: self.scopes.clone(),
                            scope_floors: self.macro_scope_floors.clone(),
                            expr_frames: self.macro_expr_frames.clone(),
                            ret_stack: self.macro_ret_stack.clone(),
                            owner_stack: self.macro_owner_stack.clone(),
                        }),
                    }),
                );
                arg_vals.push(None);
                continue;
            }
            if let Some(stripped) = bname.strip_prefix('$') {
                if stripped
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_uppercase())
                {
                    let tid = self.resolve_type_or_expr_type(&a.value);
                    body_ct_types.push((String::from(bname), tid));
                } else {
                    let exp = frame.param_types.get(i).copied().flatten();
                    let mark = self.errors.len();
                    if let Some((ty, cv)) = self.macro_const_arg(&a.value, exp) {
                        body_ct_vars.push((
                            String::from(bname),
                            (ty != TypeId::VOID).then_some(ty),
                            cv,
                        ));
                    } else if self.errors.len() == mark {
                        self.err(
                            a.span,
                            "A compile-time parameter requires a value known at compile time.",
                        );
                    }
                }
                arg_vals.push(None);
                continue;
            }
            let exp = frame.param_types.get(i).copied().flatten();
            let v = self.check_expr(&a.value, exp);
            let v = if let Some(et) = exp {
                self.coerce_expr(v, et)
            } else {
                v
            };
            arg_vals.push(Some(v));
        }

        // Switch to caller's lexical scope, macro-return depth, module, and visibility owner stack
        // so body statements see caller locals, imports, `@private`/`@local` symbols, and `return`.
        let saved_ct_vars = self.ct_var_env.clone();
        let saved_ct_var_tys = self.ct_var_types.clone();
        let saved_ct_types = self.ct_type_env.clone();
        for (k, t, v) in body_ct_vars {
            self.ct_var_env.insert(k.clone(), v);
            if let Some(ty) = t {
                self.ct_var_types.insert(k, ty);
            } else {
                self.ct_var_types.remove(&k);
            }
        }
        for (k, t) in body_ct_types {
            self.ct_type_env.insert(k, t);
        }
        let out_stmts = self.with_caller_context(
            frame.caller_mod.clone(),
            frame.caller_depth,
            frame.caller_ret_depth,
            frame.caller_owner_depth,
            |this| {
                let pushed_expr_frame = !body_expr_frame.is_empty();
                if pushed_expr_frame {
                    this.macro_expr_frames.push(body_expr_frame);
                }
                this.scopes.push(BTreeMap::new());
                let mut out_stmts = Vec::new();
                for (i, bname) in frame.params.iter().enumerate() {
                    if bname.is_empty() || bname.starts_with('#') || bname.starts_with('$') {
                        continue;
                    }
                    let aval = arg_vals
                        .get(i)
                        .and_then(|o| o.clone())
                        .unwrap_or(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(0)),
                            ty: TypeId::INT,
                            span,
                        });
                    let lid = this.alloc_local(bname.clone(), aval.ty, false);
                    this.bind_local(bname.clone(), lid);
                    out_stmts.push(TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: lid,
                            init: Some(aval),
                            zero_init: false,
                        },
                        span,
                    });
                }
                for s in &frame.stmts {
                    out_stmts.push(this.check_stmt(s));
                }
                this.scopes.pop();
                if pushed_expr_frame {
                    this.macro_expr_frames.pop();
                }
                out_stmts
            },
        );
        self.ct_var_env = saved_ct_vars;
        self.ct_var_types = saved_ct_var_tys;
        self.ct_type_env = saved_ct_types;
        self.macro_body_frames.push(frame);

        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: out_stmts,
                value: None,
            },
            ty: TypeId::VOID,
            span,
        }
    }

    fn expand_macro_splat_arg(
        &mut self,
        arg: &CallArg,
        arg_steps: &mut Vec<MacroArgStep>,
    ) -> Vec<CallArg> {
        if let ExprKind::Ident(ref name) = arg.value.kind {
            if self.macro_unbound_ellipsis_params.contains(name) {
                return Vec::new();
            }
            if name.starts_with('$')
                && let Some(cv) = self.ct_var_env.get(name).cloned()
            {
                if let ConstVal::List(items) = cv {
                    return items
                        .iter()
                        .filter_map(|it| {
                            super::eval::const_val_to_ast_expr(it, arg.span).map(|e| CallArg {
                                name: None,
                                name_expr: None,
                                value: e,
                                is_splat: false,
                                span: arg.span,
                                text: String::new(),
                            })
                        })
                        .collect();
                }
                if let Some(e) = super::eval::const_val_to_ast_expr(&cv, arg.span) {
                    return alloc::vec![CallArg {
                        name: arg.name.clone(),
                        name_expr: arg.name_expr.clone(),
                        value: e,
                        is_splat: false,
                        span: arg.span,
                        text: String::new(),
                    }];
                }
            }
            let defined = self.lookup_scope(name).is_some()
                || self.lookup_global_in_scope(name).is_some()
                || self.find_const_in_scope(name).is_some()
                || self.ct_var_env.contains_key(name)
                || self
                    .macro_expr_frames
                    .iter()
                    .rev()
                    .find_map(|f| f.get(name))
                    .is_some_and(|o| o.is_some())
                || self.lookup_fn_in_scope(name).is_some();
            if !defined {
                self.err(arg.value.span, format!("'{name}' could not be found."));
                return Vec::new();
            }
            if self
                .macro_bound_frames
                .last()
                .is_some_and(|s| s.contains(name))
            {
                return alloc::vec![CallArg {
                    name: arg.name.clone(),
                    name_expr: arg.name_expr.clone(),
                    value: arg.value.clone(),
                    is_splat: false,
                    span: arg.span,
                    text: arg.text.clone(),
                }];
            }
        }
        if arg.name.is_some() || arg.name_expr.is_some() {
            return alloc::vec![CallArg {
                name: arg.name.clone(),
                name_expr: arg.name_expr.clone(),
                value: arg.value.clone(),
                is_splat: false,
                span: arg.span,
                text: arg.text.clone(),
            }];
        }
        if let ExprKind::InitList(ref elems) = arg.value.kind {
            return elems
                .iter()
                .map(|el| CallArg {
                    name: None,
                    name_expr: None,
                    value: el.value.clone(),
                    is_splat: false,
                    span: el.span,
                    text: String::new(),
                })
                .collect();
        }
        let mut sv = self.check_expr(&arg.value, None);
        if self.types.is_optional(sv.ty) {
            let opt_ty = sv.ty;
            let inner_ty = self.types.unwrap_optional(opt_ty);
            let opt_lid = self.alloc_local(String::from("__mac_splat_opt"), opt_ty, false);
            arg_steps.push(MacroArgStep::OptCheck {
                opt_lid,
                opt_ty,
                init: sv,
                span: arg.span,
            });
            sv = TypedExpr {
                kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                    kind: TypedExprKind::Local(opt_lid),
                    ty: opt_ty,
                    span: arg.span,
                })),
                ty: inner_ty,
                span: arg.span,
            };
        }
        // A constant slice needs no run-time temporary. Index its binding
        // so the macro sees both the value and the declared element type.
        if self.types.is_slice(sv.ty)
            && matches!(arg.value.kind, ExprKind::Ident(_) | ExprKind::Path { .. })
            && let Some(n) = self.const_slice_len(&sv)
        {
            return Self::macro_splat_indices(&arg.value, n, arg.span);
        }
        let sv_ty = sv.ty;
        let tmp_lid = self.alloc_local(String::from("__c3_splat"), sv_ty, false);
        let sname = format!("__c3_splat_{}", tmp_lid.0);
        self.bind_local(sname.clone(), tmp_lid);
        arg_steps.push(MacroArgStep::Stmt(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: tmp_lid,
                init: Some(sv),
                zero_init: false,
            },
            span: arg.span,
        }));
        let base_expr = Expr {
            kind: ExprKind::Ident(sname),
            span: arg.span,
        };
        let ut = self.types.unwrap_distinct(sv_ty);
        if let TypeKind::Struct(sl) = self.types.get(ut).kind.clone() {
            let mut out = Vec::with_capacity(sl.fields.len());
            for f in &sl.fields {
                out.push(CallArg {
                    name: None,
                    name_expr: None,
                    value: Expr {
                        kind: ExprKind::Field {
                            base: Box::new(base_expr.clone()),
                            name: f.name.clone(),
                        },
                        span: arg.span,
                    },
                    is_splat: false,
                    span: arg.span,
                    text: String::new(),
                });
            }
            return out;
        }
        let count_opt = self
            .types
            .array_info(ut)
            .or_else(|| self.types.vector_info(ut))
            .map(|(_, n)| n)
            .or_else(|| {
                if self.types.is_slice(ut)
                    && let ExprKind::Slice {
                        start,
                        end,
                        is_len,
                        start_from_end,
                        end_from_end,
                        ..
                    } = &arg.value.kind
                {
                    if *is_len
                        && let Some(ee) = end.as_deref()
                        && let Some(n) = self.eval_const_int(ee)
                        && n >= 0
                    {
                        return Some(n as u64);
                    }
                    if !*start_from_end
                        && !*end_from_end
                        && let Some(ee) = end.as_deref()
                        && let Some(hi) = self.eval_const_int(ee)
                    {
                        let lo = start
                            .as_deref()
                            .and_then(|s| self.eval_const_int(s))
                            .unwrap_or(0);
                        if hi >= lo {
                            return Some((hi - lo + 1) as u64);
                        }
                    }
                }
                None
            });
        if let Some(n) = count_opt {
            return Self::macro_splat_indices(&base_expr, n, arg.span);
        }
        alloc::vec![CallArg {
            name: None,
            name_expr: None,
            value: base_expr,
            is_splat: false,
            span: arg.span,
            text: String::new(),
        }]
    }

    fn macro_splat_indices(base_expr: &Expr, n: u64, span: Span) -> Vec<CallArg> {
        let mut out = Vec::with_capacity(n as usize);
        for i in 0..n {
            out.push(CallArg {
                name: None,
                name_expr: None,
                value: Expr {
                    kind: ExprKind::Index {
                        base: Box::new(base_expr.clone()),
                        index: Box::new(Expr {
                            kind: ExprKind::IntLit(u128::from(i), IntSuffix::None),
                            span,
                        }),
                        from_end: false,
                    },
                    span,
                },
                is_splat: false,
                span,
                text: String::new(),
            });
        }
        out
    }

    fn macro_const_arg(
        &mut self,
        expr: &Expr,
        param: Option<TypeId>,
    ) -> Option<(TypeId, ConstVal)> {
        if let Some(ty) = param {
            let value = self.checked_ct_initializer(expr, ty)?;
            return Some((ty, value));
        }
        let (actual, value) = self.eval_const_typed(expr)?;
        // A list representing a typed sequence retains its element type.
        if matches!(value, ConstVal::List(_))
            && !matches!(
                self.types.get(self.types.unwrap_distinct(actual)).kind,
                TypeKind::Array { .. } | TypeKind::Vector { .. } | TypeKind::Slice(_)
            )
        {
            return Some((TypeId::VOID, value));
        }
        Some((actual, value))
    }

    fn resolve_macro_param_ty(
        &mut self,
        owner_mod: &str,
        mp: &crate::c3::ast::MacroParam,
    ) -> Option<TypeId> {
        let prev = core::mem::replace(&mut self.cur_mod, String::from(owner_mod));
        let pty = mp.ty.as_ref().map(|t| self.resolve_type(t)).filter(|&t| {
            !matches!(
                self.types.get(t).kind,
                TypeKind::Vector { len: 0, .. } | TypeKind::Array { len: 0, .. }
            )
        });
        self.cur_mod = prev;
        pty
    }

    fn resolve_macro_param_ty_for_arg(
        &mut self,
        owner_mod: &str,
        mp: &crate::c3::ast::MacroParam,
        arg: &Expr,
    ) -> Option<TypeId> {
        let prev = core::mem::replace(&mut self.cur_mod, String::from(owner_mod));
        let raw = mp.ty.as_ref().map(|t| self.resolve_type(t));
        self.cur_mod = prev;
        let tid = raw?;
        match self.types.get(tid).kind {
            TypeKind::Vector { len: 0, .. } => {
                matches!(arg.kind, ExprKind::InitList(_) | ExprKind::VectorLit(_)).then_some(tid)
            }
            TypeKind::Array { len: 0, .. } => matches!(
                arg.kind,
                ExprKind::InitList(_) | ExprKind::StringLit(_) | ExprKind::BytesLit(_)
            )
            .then_some(tid),
            _ => Some(tid),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn bind_macro_single_arg(
        &mut self,
        owner_mod: &str,
        mp: &crate::c3::ast::MacroParam,
        arg: &CallArg,
        caller_mod: &str,
        caller_scope_depth: usize,
        caller_macro_ret_depth: usize,
        caller_owner_depth: usize,
        expr_frame: &mut BTreeMap<String, Option<super::MacroExprBinding>>,
        new_ct_types: &mut Vec<(String, TypeId)>,
        new_ct_vars: &mut Vec<(String, TypeId, ConstVal)>,
        pending_locals: &mut Vec<(String, crate::c3::hir::LocalId)>,
        arg_steps: &mut Vec<MacroArgStep>,
        span: Span,
    ) {
        match mp.kind {
            MacroParamKind::Expr => {
                if mp.ty.is_some() {
                    let pty = self.resolve_macro_param_ty_for_arg(owner_mod, mp, &arg.value);
                    let saved_ct = self.ct_var_env.clone();
                    let ce = self.check_expr(&arg.value, pty);
                    if let Some(pt) = pty {
                        let pt = self.inferred_len_type(pt, &ce, arg.span);
                        let _ = self.coerce_expr(ce, pt);
                    }
                    self.ct_var_env = saved_ct;
                }
                expr_frame.insert(
                    mp.name.clone(),
                    Some(super::MacroExprBinding {
                        expr: arg.value.clone(),
                        text: arg.text.clone(),
                        caller_scope_depth,
                        caller_ret_depth: caller_macro_ret_depth,
                        caller_owner_depth,
                        eval_mod: String::from(caller_mod),
                        snapshot: None,
                    }),
                );
            }
            MacroParamKind::CtType => {
                if let ExprKind::Ident(ref n) = arg.value.kind
                    && !self.in_defined_probe
                    && self.ct_uninit_types.contains(n)
                {
                    self.err(arg.span, format!("You need to assign a type to '{n}'."));
                }
                let tid = self.resolve_type_or_expr_type(&arg.value);
                new_ct_types.push((mp.name.clone(), tid));
            }
            MacroParamKind::CtValue => {
                if self.is_extern_const_expr(&arg.value) {
                    self.err(
                        arg.span,
                        "A compile-time parameter requires a value known at compile time. Did you mistakenly pass a runtime variable?",
                    );
                    return;
                }
                let param_ty = self.resolve_macro_param_ty(owner_mod, mp);
                if let (Some(pt), ExprKind::Ident(vn)) = (param_ty, &arg.value.kind)
                    && let Some(ev) = self.lookup_enum_variant_const(pt, vn)
                {
                    new_ct_vars.push((mp.name.clone(), pt, ev));
                } else {
                    let err_before = self.errors.len();
                    if let Some((stored_ty, cv)) = self.macro_const_arg(&arg.value, param_ty) {
                        new_ct_vars.push((mp.name.clone(), stored_ty, cv));
                    } else if self.errors.len() == err_before {
                        self.err(
                            arg.span,
                            "A compile-time parameter requires a value known at compile time.",
                        );
                    }
                }
            }
            MacroParamKind::Normal | MacroParamKind::Ref => {
                let pty = self.resolve_macro_param_ty_for_arg(owner_mod, mp, &arg.value);
                if pty.is_none() && matches!(arg.value.kind, ExprKind::InitList(_)) {
                    self.err(
                        arg.span,
                        "Untyped initializer lists cannot be passed to untyped macro parameters without an explicit type.",
                    );
                }
                let ce = self.check_expr(&arg.value, pty);
                let pty = if pty.is_none() && ce.ty == TypeId::CT_UNTYPED_LIST {
                    let prev = core::mem::replace(&mut self.cur_mod, String::from(owner_mod));
                    let raw = mp.ty.as_ref().map(|t| self.resolve_type(t));
                    self.cur_mod = prev;
                    raw
                } else {
                    pty
                };
                let pty = pty.map(|t| self.inferred_len_type(t, &ce, arg.span));
                let val_expr = if let Some(pt) = pty {
                    if self.types.is_optional(ce.ty) && !self.types.is_optional(pt) {
                        let opt_ty = ce.ty;
                        let inner_ty = self.types.unwrap_optional(opt_ty);
                        let opt_lid = self.alloc_local(String::from("__mac_opt"), opt_ty, false);
                        arg_steps.push(MacroArgStep::OptCheck {
                            opt_lid,
                            opt_ty,
                            init: ce,
                            span,
                        });
                        let unwrapped = TypedExpr {
                            kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                                kind: TypedExprKind::Local(opt_lid),
                                ty: opt_ty,
                                span,
                            })),
                            ty: inner_ty,
                            span,
                        };
                        self.coerce_expr(unwrapped, pt)
                    } else {
                        self.coerce_expr(ce, pt)
                    }
                } else if mp.kind == MacroParamKind::Normal && self.types.is_optional(ce.ty) {
                    let opt_ty = ce.ty;
                    let inner_ty = self.types.unwrap_optional(opt_ty);
                    let opt_lid = self.alloc_local(String::from("__mac_opt"), opt_ty, false);
                    arg_steps.push(MacroArgStep::OptCheck {
                        opt_lid,
                        opt_ty,
                        init: ce,
                        span,
                    });
                    TypedExpr {
                        kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                            kind: TypedExprKind::Local(opt_lid),
                            ty: opt_ty,
                            span,
                        })),
                        ty: inner_ty,
                        span,
                    }
                } else {
                    ce
                };
                let is_raw_ptr = matches!(self.types.get(val_expr.ty).kind, TypeKind::Ptr(_));
                let vty = if mp.kind == MacroParamKind::Ref && !is_raw_ptr {
                    self.types.make_ptr(val_expr.ty)
                } else {
                    val_expr.ty
                };
                let bind_val = if mp.kind == MacroParamKind::Ref && !is_raw_ptr {
                    TypedExpr {
                        kind: TypedExprKind::AddrOf(Box::new(val_expr)),
                        ty: vty,
                        span,
                    }
                } else {
                    val_expr
                };
                let lid = self.alloc_local(mp.name.clone(), vty, false);
                arg_steps.push(MacroArgStep::Stmt(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: lid,
                        init: Some(bind_val),
                        zero_init: false,
                    },
                    span,
                }));
                pending_locals.push((mp.name.clone(), lid));
            }
        }
    }

    fn wrap_macro_arg_steps(
        &mut self,
        arg_steps: Vec<MacroArgStep>,
        result: TypedExpr,
        span: Span,
    ) -> TypedExpr {
        let has_opt = arg_steps
            .iter()
            .any(|s| matches!(s, MacroArgStep::OptCheck { .. }));
        if !has_opt {
            if arg_steps.is_empty() {
                return result;
            }
            let mut stmts: Vec<TypedStmt> = arg_steps
                .into_iter()
                .map(|s| match s {
                    MacroArgStep::Stmt(st) => st,
                    MacroArgStep::OptCheck { .. } => unreachable!(),
                })
                .collect();
            let rty = result.ty;
            match result.kind {
                TypedExprKind::BlockExpr {
                    stmts: inner,
                    value,
                } => {
                    stmts.extend(inner);
                    return TypedExpr {
                        kind: TypedExprKind::BlockExpr { stmts, value },
                        ty: rty,
                        span,
                    };
                }
                _ => {
                    return TypedExpr {
                        kind: TypedExprKind::BlockExpr {
                            stmts,
                            value: Some(Box::new(result)),
                        },
                        ty: rty,
                        span,
                    };
                }
            }
        }
        let res_opt_ty = self.types.make_optional(result.ty);
        let out_lid = self.alloc_local(String::from("__mac_opt_res"), res_opt_ty, false);
        let out_ref = TypedExpr {
            kind: TypedExprKind::Local(out_lid),
            ty: res_opt_ty,
            span,
        };
        let mut body_stmt = if result.ty == TypeId::VOID {
            TypedStmt {
                kind: TypedStmtKind::Expr(result),
                span,
            }
        } else {
            let ok_rhs = if self.types.is_optional(result.ty) {
                result
            } else {
                TypedExpr {
                    kind: TypedExprKind::OptionalOk(Box::new(result)),
                    ty: res_opt_ty,
                    span,
                }
            };
            TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::Assign {
                        lhs: Box::new(out_ref.clone()),
                        rhs: Box::new(ok_rhs),
                    },
                    ty: res_opt_ty,
                    span,
                }),
                span,
            }
        };
        for step in arg_steps.into_iter().rev() {
            body_stmt = match step {
                MacroArgStep::Stmt(st) => TypedStmt {
                    kind: TypedStmtKind::Block(alloc::vec![st, body_stmt]),
                    span,
                },
                MacroArgStep::OptCheck {
                    opt_lid,
                    opt_ty,
                    init,
                    span: sp,
                } => {
                    let br =
                        make_opt_fault_branch(opt_lid, opt_ty, &out_ref, res_opt_ty, body_stmt, sp);
                    TypedStmt {
                        kind: TypedStmtKind::Block(alloc::vec![
                            TypedStmt {
                                kind: TypedStmtKind::VarInit {
                                    local: opt_lid,
                                    init: Some(init),
                                    zero_init: false,
                                },
                                span: sp,
                            },
                            br,
                        ]),
                        span: sp,
                    }
                }
            };
        }
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: alloc::vec![
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: out_lid,
                            init: None,
                            zero_init: true,
                        },
                        span,
                    },
                    body_stmt,
                ],
                value: Some(Box::new(out_ref)),
            },
            ty: res_opt_ty,
            span,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn bind_macro_receiver(
        &mut self,
        owner_mod: &str,
        mp0: &crate::c3::ast::MacroParam,
        mut recv: TypedExpr,
        new_ct_vars: &mut Vec<(String, TypeId, ConstVal)>,
        arg_steps: &mut Vec<MacroArgStep>,
        pending_locals: &mut Vec<(String, crate::c3::hir::LocalId)>,
        span: Span,
    ) {
        if mp0.kind == MacroParamKind::CtValue {
            let cv = match &recv.kind {
                TypedExprKind::Const(c) => Some(c.clone()),
                TypedExprKind::StringLit(b) => Some(ConstVal::String(b.clone())),
                TypedExprKind::BytesLit(b) => Some(ConstVal::Bytes(b.clone())),
                _ => None,
            };
            if let Some(c) = cv {
                let pt = self
                    .resolve_macro_param_ty(owner_mod, mp0)
                    .unwrap_or(recv.ty);
                new_ct_vars.push((mp0.name.clone(), pt, c));
                return;
            }
        }
        let mp0_ty = if mp0.kind == MacroParamKind::Normal {
            self.resolve_macro_param_ty(owner_mod, mp0)
        } else {
            None
        };
        let mp0_wants_ptr = mp0.kind == MacroParamKind::Ref
            || mp0_ty.is_some_and(|t| matches!(self.types.get(t).kind, TypeKind::Ptr(_)));
        if let Some(pt) = mp0_ty
            && !mp0_wants_ptr
            && pt != recv.ty
            && self.can_implicitly_convert(recv.ty, pt)
        {
            recv = self.coerce_expr(recv, pt);
        }
        let recv_was_ptr = matches!(self.types.get(recv.ty).kind, TypeKind::Ptr(_));
        let vty = if mp0_wants_ptr && !recv_was_ptr {
            self.types.make_ptr(recv.ty)
        } else {
            recv.ty
        };
        let bind_val = if mp0_wants_ptr && !recv_was_ptr {
            TypedExpr {
                kind: TypedExprKind::AddrOf(Box::new(recv)),
                ty: vty,
                span,
            }
        } else {
            recv
        };
        let (vty, bind_val) = if let Some(pt) = mp0_ty
            && mp0_wants_ptr
            && pt != vty
            && self.can_implicitly_convert(vty, pt)
        {
            (pt, self.coerce_expr(bind_val, pt))
        } else {
            (vty, bind_val)
        };
        let lid = self.alloc_local(mp0.name.clone(), vty, false);
        arg_steps.push(MacroArgStep::Stmt(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: lid,
                init: Some(bind_val),
                zero_init: false,
            },
            span,
        }));
        if mp0.kind == MacroParamKind::Ref && recv_was_ptr && self.safe_mode_panic_enabled() {
            arg_steps.push(MacroArgStep::Stmt(
                self.build_ref_param_null_check(lid, vty, &mp0.name, true, true, span),
            ));
        }
        pending_locals.push((mp0.name.clone(), lid));
    }

    #[allow(clippy::too_many_arguments)]
    fn expand_macro_call(
        &mut self,
        owner: (&str, usize),
        mdecl: &MacroDecl,
        receiver: Option<TypedExpr>,
        args: &[CallArg],
        trailing: Option<&crate::c3::ast::TrailingBody>,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        if self.macro_limit_exceeded || self.macro_depth >= 64 {
            if !self.macro_limit_exceeded {
                self.macro_limit_exceeded = true;
                self.err(span, "Failure evaluating macro, max call depth reached.");
            }
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: expected.unwrap_or(TypeId::INT),
                span,
            };
        }
        let exp_m_attrs = self.expand_attrs(&mdecl.attrs);
        let param_off = usize::from(receiver.is_some() && !mdecl.params.is_empty());
        let macro_va_start = mdecl
            .params
            .iter()
            .position(|p| p.is_vararg_typed)
            .or_else(|| {
                mdecl.is_variadic.then(|| {
                    mdecl
                        .params
                        .iter()
                        .position(|p| p.is_kw_only)
                        .unwrap_or(mdecl.params.len())
                })
            });
        if let Some(fmt_idx) = self.format_index(&exp_m_attrs) {
            self.check_format_attr_call(fmt_idx, args, param_off, macro_va_start);
        }
        self.check_named_args_in_order(args, |aname| {
            mdecl
                .params
                .iter()
                .position(|p| {
                    p.name == aname || p.name.strip_prefix(['#', '$', '&']) == Some(aname)
                })
                .map(|i| i.saturating_sub(param_off))
        });
        let saved_call_site = self.macro_call_site.clone();
        if self.macro_call_site.is_none() {
            self.macro_call_site = Some((span, self.cur_mod.clone(), self.cur_unit_idx));
        }
        self.macro_depth += 1;
        // Temp scope for synthetic splat locals visible to caller-context `#expr` and `$vaarg`.
        self.scopes.push(BTreeMap::new());
        let caller_scope_depth = self.scopes.len();
        let caller_macro_ret_depth = self.macro_ret_stack.len();
        let caller_owner_depth = self.macro_owner_stack.len();
        let caller_mod = self.cur_mod.clone();
        let saved_ct_vars = self.ct_var_env.clone();
        let saved_ct_var_tys = self.ct_var_types.clone();
        let saved_ct_untyped = self.ct_untyped_vars.clone();
        let saved_ct_types = self.ct_type_env.clone();
        let saved_uninit_vars = self.ct_uninit_vars.clone();
        let saved_uninit_types = self.ct_uninit_types.clone();
        let mut expr_frame: BTreeMap<String, Option<super::MacroExprBinding>> = BTreeMap::new();
        let mut pending_locals: Vec<(String, crate::c3::hir::LocalId)> = Vec::new();
        let mut arg_steps: Vec<MacroArgStep> = Vec::new();
        let mut new_ct_types: Vec<(String, TypeId)> = Vec::new();
        let mut new_ct_vars: Vec<(String, TypeId, ConstVal)> = Vec::new();
        let mut unset_ct_vars: Vec<String> = Vec::new();
        let mut va_exprs: Vec<Expr> = Vec::new();
        let mut bound = alloc::vec![false; mdecl.params.len()];
        let mut pos_pi = 0usize;

        let param_inout_mode = |mp_name: &str| -> crate::c3::ast::ParamInOutMode {
            let clean = mp_name.strip_prefix(['#', '$', '&']).unwrap_or(mp_name);
            mdecl
                .doc_contracts
                .as_ref()
                .and_then(|dc| {
                    dc.params
                        .iter()
                        .find(|p| p.name == mp_name || p.name == clean)
                })
                .map_or(crate::c3::ast::ParamInOutMode::Any, |p| p.mode)
        };

        if let Some(recv) = receiver
            && let Some(mp0) = mdecl.params.first()
        {
            let mode0 = param_inout_mode(&mp0.name);
            if mode0 != crate::c3::ast::ParamInOutMode::Any {
                let recv_chk = if self.types.is_ptr(recv.ty) {
                    recv.clone()
                } else {
                    let pty = self.types.make_ptr(recv.ty);
                    TypedExpr {
                        kind: TypedExprKind::AddrOf(Box::new(recv.clone())),
                        ty: pty,
                        span,
                    }
                };
                self.check_call_arg_inout_and_const(mode0, &recv_chk, span);
            }
            self.bind_macro_receiver(
                owner.0,
                mp0,
                recv,
                &mut new_ct_vars,
                &mut arg_steps,
                &mut pending_locals,
                span,
            );
            bound[0] = true;
            pos_pi = 1;
        }

        // Evaluate arguments strictly left-to-right in caller scope before introducing macro
        // bindings, expanding `...splat` arguments in place and honoring named/typed-vararg params.
        let mut arg_i = 0usize;
        while arg_i < args.len() {
            while pos_pi < mdecl.params.len() && bound[pos_pi] {
                pos_pi += 1;
            }
            let a = &args[arg_i];
            // Typed vararg macro parameter: `int... values` or `args...`
            if a.name.is_none()
                && pos_pi < mdecl.params.len()
                && mdecl.params[pos_pi].is_vararg_typed
            {
                let mp = &mdecl.params[pos_pi];
                let elem_ty = self
                    .resolve_macro_param_ty(owner.0, mp)
                    .unwrap_or(TypeId::ANY);
                if mp.kind == MacroParamKind::CtValue {
                    let mut items = Vec::new();
                    while arg_i < args.len() && args[arg_i].name.is_none() {
                        let cur_a = &args[arg_i];
                        if cur_a.is_splat {
                            if let Some(ConstVal::List(sub)) = self.eval_const_expr(&cur_a.value) {
                                items.extend(sub);
                            } else {
                                self.err(cur_a.span, "The splat must be a compile time value.");
                            }
                        } else if let Some(cv) = self.eval_const_expr(&cur_a.value) {
                            items.push(cv);
                        } else {
                            self.err(cur_a.span, "All vaargs must be constant values.");
                        }
                        arg_i += 1;
                    }
                    let slice_ty = self.types.make_slice(elem_ty);
                    new_ct_vars.push((mp.name.clone(), slice_ty, ConstVal::List(items)));
                    bound[pos_pi] = true;
                    pos_pi += 1;
                    continue;
                }
                let slice_ty = self.types.make_slice(elem_ty);
                let mut va_slice = Vec::new();
                while arg_i < args.len() && args[arg_i].name.is_none() {
                    va_slice.push(&args[arg_i]);
                    arg_i += 1;
                }
                let mut packed = self.pack_typed_varargs(elem_ty, slice_ty, &va_slice, false, span);
                if self.types.is_optional(packed.ty) {
                    let opt_ty = packed.ty;
                    let inner_ty = self.types.unwrap_optional(opt_ty);
                    let opt_lid = self.alloc_local(String::from("__mac_va_opt"), opt_ty, false);
                    arg_steps.push(MacroArgStep::OptCheck {
                        opt_lid,
                        opt_ty,
                        init: packed,
                        span,
                    });
                    packed = TypedExpr {
                        kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                            kind: TypedExprKind::Local(opt_lid),
                            ty: opt_ty,
                            span,
                        })),
                        ty: inner_ty,
                        span,
                    };
                }
                let lid = self.alloc_local(mp.name.clone(), packed.ty, false);
                arg_steps.push(MacroArgStep::Stmt(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: lid,
                        init: Some(packed),
                        zero_init: false,
                    },
                    span,
                }));
                pending_locals.push((mp.name.clone(), lid));
                bound[pos_pi] = true;
                pos_pi += 1;
                continue;
            }
            if let Some(ref aname) = a.name {
                if let Some((pi, mp)) = mdecl.params.iter().enumerate().find(|(_, p)| {
                    p.name == *aname || p.name.strip_prefix(['#', '$', '&']) == Some(aname.as_str())
                }) {
                    if a.is_splat {
                        // Named splat forwarding (`fill_with: ...fill_with`, `#init: ...#init`):
                        // forward the value as-is when defined, or leave unbound when omitted.
                        let is_defined = if let ExprKind::Ident(ref name) = a.value.kind {
                            !self.macro_unbound_ellipsis_params.contains(name)
                                && (self.lookup_scope(name).is_some()
                                    || self.lookup_global_in_scope(name).is_some()
                                    || self.find_const_in_scope(name).is_some()
                                    || self.ct_var_env.contains_key(name)
                                    || self
                                        .macro_expr_frames
                                        .iter()
                                        .rev()
                                        .find_map(|f| f.get(name))
                                        .is_some_and(|o| o.is_some())
                                    || self.lookup_fn_in_scope(name).is_some())
                        } else {
                            true
                        };
                        if is_defined {
                            let fwd = CallArg {
                                name: None,
                                name_expr: None,
                                value: a.value.clone(),
                                is_splat: false,
                                span: a.span,
                                text: a.text.clone(),
                            };
                            self.bind_macro_single_arg(
                                owner.0,
                                mp,
                                &fwd,
                                &caller_mod,
                                caller_scope_depth,
                                caller_macro_ret_depth,
                                caller_owner_depth,
                                &mut expr_frame,
                                &mut new_ct_types,
                                &mut new_ct_vars,
                                &mut pending_locals,
                                &mut arg_steps,
                                a.span,
                            );
                            bound[pi] = true;
                        }
                    } else {
                        self.bind_macro_single_arg(
                            owner.0,
                            mp,
                            a,
                            &caller_mod,
                            caller_scope_depth,
                            caller_macro_ret_depth,
                            caller_owner_depth,
                            &mut expr_frame,
                            &mut new_ct_types,
                            &mut new_ct_vars,
                            &mut pending_locals,
                            &mut arg_steps,
                            a.span,
                        );
                        bound[pi] = true;
                    }
                } else {
                    self.err(a.span, format!("unknown named argument `{aname}`"));
                }
                arg_i += 1;
                continue;
            }
            let expanded_one = if a.is_splat {
                self.expand_macro_splat_arg(a, &mut arg_steps)
            } else {
                alloc::vec![a.clone()]
            };
            arg_i += 1;
            for item in &expanded_one {
                while pos_pi < mdecl.params.len() && bound[pos_pi] {
                    pos_pi += 1;
                }
                if pos_pi < mdecl.params.len()
                    && !mdecl.params[pos_pi].is_vararg_typed
                    && !mdecl.params[pos_pi].is_kw_only
                {
                    let mp = &mdecl.params[pos_pi];
                    self.bind_macro_single_arg(
                        owner.0,
                        mp,
                        item,
                        &caller_mod,
                        caller_scope_depth,
                        caller_macro_ret_depth,
                        caller_owner_depth,
                        &mut expr_frame,
                        &mut new_ct_types,
                        &mut new_ct_vars,
                        &mut pending_locals,
                        &mut arg_steps,
                        item.span,
                    );
                    bound[pos_pi] = true;
                    pos_pi += 1;
                } else {
                    va_exprs.push(item.value.clone());
                }
            }
        }

        self.check_missing_macro_args(owner.0, mdecl, &bound, param_off, args, span);
        let saved_unbound_ellipsis = core::mem::take(&mut self.macro_unbound_ellipsis_params);
        self.fill_unbound_macro_defaults(
            owner.0,
            mdecl,
            &bound,
            caller_macro_ret_depth,
            caller_owner_depth,
            &mut expr_frame,
            &mut new_ct_types,
            &mut new_ct_vars,
            &mut unset_ct_vars,
            &mut pending_locals,
            &mut arg_steps,
            span,
        );

        for step in &arg_steps {
            if let MacroArgStep::Stmt(TypedStmt {
                kind:
                    TypedStmtKind::VarInit {
                        local,
                        init: Some(init_e),
                        ..
                    },
                span: st_span,
            }) = step
                && let Some((pname, _)) = pending_locals.iter().find(|(_, lid)| lid == local)
            {
                let mode = param_inout_mode(pname);
                if mode != crate::c3::ast::ParamInOutMode::Any {
                    self.check_call_arg_inout_and_const(mode, init_e, *st_span);
                }
            }
        }

        self.scopes.push(BTreeMap::new());
        for (name, tid) in new_ct_types {
            self.ct_uninit_types.remove(&name);
            self.ct_type_env.insert(name, tid);
        }
        for name in unset_ct_vars {
            self.ct_var_env.remove(&name);
            self.ct_var_types.remove(&name);
            self.ct_untyped_vars.remove(&name);
        }
        for (name, vty, cv) in new_ct_vars {
            self.ct_uninit_vars.remove(&name);
            if vty == TypeId::VOID && matches!(cv, ConstVal::List(_)) {
                self.ct_untyped_vars.insert(name.clone());
                self.ct_var_types.remove(&name);
                self.ct_var_env.insert(name, cv);
            } else {
                self.ct_untyped_vars.remove(&name);
                self.ct_var_env.insert(name.clone(), cv);
                self.ct_var_types.insert(name, vty);
            }
        }
        for (name, lid) in &pending_locals {
            let lty = self.cur_locals[lid.0 as usize].ty;
            if mdecl.ref_params.contains(name)
                && matches!(self.types.get(lty).kind, TypeKind::Ptr(_))
                && self.safe_mode_panic_enabled()
            {
                arg_steps.push(MacroArgStep::Stmt(
                    self.build_ref_param_null_check(*lid, lty, name, true, false, span),
                ));
            }
            self.bind_local(name.clone(), *lid);
        }

        self.macro_expr_frames.push(expr_frame);
        if !mdecl.is_variadic && !va_exprs.is_empty() {
            self.err(span, "Too many arguments in macro call.");
        }
        let has_untyped_va = mdecl.is_variadic && !mdecl.params.iter().any(|p| p.is_vararg_typed);
        let pushed_va = if has_untyped_va {
            self.macro_va_frames.push(super::MacroVaFrame {
                args: va_exprs,
                caller_scope_depth,
                caller_ret_depth: caller_macro_ret_depth,
                caller_owner_depth,
                caller_mod: caller_mod.clone(),
            });
            true
        } else {
            false
        };
        let pushed_body = self.push_macro_trailing_body(
            owner.0,
            mdecl,
            trailing,
            caller_scope_depth,
            caller_macro_ret_depth,
            caller_owner_depth,
            &caller_mod,
        );
        let cur_bound_ellipsis = collect_bound_ellipsis_params(mdecl, &bound);
        self.macro_owner_stack
            .push((String::from(owner.0), owner.1));
        self.macro_scope_floors
            .push(self.scopes.len().saturating_sub(1));
        self.macro_unbound_frames
            .push(self.macro_unbound_ellipsis_params.clone());
        self.macro_bound_frames.push(cur_bound_ellipsis);
        self.cur_mod = String::from(owner.0);
        let req_stmts = self.check_macro_requires(mdecl, span, true);
        for rs in req_stmts {
            arg_steps.push(MacroArgStep::Stmt(rs));
        }
        for (name, lid) in pending_locals {
            self.cur_locals[lid.0 as usize].is_runtime_binding = true;
            let mode = param_inout_mode(&name);
            if mode != crate::c3::ast::ParamInOutMode::Any {
                self.local_inout.insert(lid, mode);
            }
        }
        let is_const_macro = super::has_attr(&exp_m_attrs, "const");
        let result = self.eval_macro_body(mdecl, &exp_m_attrs, expected, span);
        let result = self.fold_untyped_list_macro(result, span);
        // Fold only the checked expansion, including the conversion at
        // each return. An ordinary argument still needs a run-time binding.
        let result = if is_const_macro
            && arg_steps.is_empty()
            && matches!(result.kind, TypedExprKind::BlockExpr { .. })
            && let Some(cv) = self.fold_const(&result)
        {
            self.materialize_const_val(cv, Some(result.ty), None, span)
        } else {
            result
        };
        self.cur_mod = caller_mod;
        self.macro_bound_frames.pop();
        self.macro_unbound_frames.pop();
        self.macro_scope_floors.pop();
        self.macro_owner_stack.pop();
        if pushed_body {
            self.macro_body_frames.pop();
        }
        if pushed_va {
            self.macro_va_frames.pop();
        }
        self.macro_expr_frames.pop();
        self.ct_var_env = saved_ct_vars;
        self.ct_var_types = saved_ct_var_tys;
        self.ct_untyped_vars = saved_ct_untyped;
        self.ct_type_env = saved_ct_types;
        self.ct_uninit_vars = saved_uninit_vars;
        self.ct_uninit_types = saved_uninit_types;
        self.macro_unbound_ellipsis_params = saved_unbound_ellipsis;
        self.scopes.pop(); // macro body scope
        self.scopes.pop(); // splat temp scope
        self.macro_depth -= 1;
        self.macro_call_site = saved_call_site;
        if arg_steps
            .iter()
            .any(|s| matches!(s, MacroArgStep::OptCheck { .. }))
        {
            self.lifted_opt_call_spans.insert(span);
        }
        let mut wrapped = self.wrap_macro_arg_steps(arg_steps, result, span);
        if wrapped.ty == TypeId::CT_UNTYPED_LIST && untyped_list_items(&wrapped).is_none() {
            wrapped = self.untyped_list_not_constant(span);
        }
        if is_const_macro
            && matches!(
                wrapped.kind,
                TypedExprKind::BlockExpr { ref stmts, .. } if !stmts.is_empty()
            )
        {
            self.err(
                mdecl.span,
                "The macro failed to fold to a constant value, despite being '@const'.",
            );
        }
        wrapped
    }

    #[allow(clippy::too_many_arguments)]
    fn push_macro_trailing_body(
        &mut self,
        owner_mod: &str,
        mdecl: &MacroDecl,
        trailing: Option<&crate::c3::ast::TrailingBody>,
        caller_scope_depth: usize,
        caller_macro_ret_depth: usize,
        caller_owner_depth: usize,
        caller_mod: &str,
    ) -> bool {
        let Some(tb) = trailing else {
            return false;
        };
        let names = if tb.params.is_empty() {
            mdecl.body_param.clone().unwrap_or_default()
        } else {
            tb.params.clone()
        };
        let max_p = mdecl.body_param_types.len().max(tb.param_types.len());
        let mut param_types = Vec::with_capacity(max_p);
        for i in 0..max_p {
            let caller_t = tb
                .param_types
                .get(i)
                .and_then(|o| o.as_ref())
                .map(|te| self.resolve_type(te));
            let prev_mod = core::mem::replace(&mut self.cur_mod, String::from(owner_mod));
            let decl_t = mdecl
                .body_param_types
                .get(i)
                .and_then(|o| o.as_ref())
                .map(|te| self.resolve_type(te));
            self.cur_mod = prev_mod;
            if let (Some(declared), Some(actual)) = (decl_t, caller_t)
                && declared != actual
                && names.get(i).is_some_and(|name| name.starts_with('$'))
                && let Some(Some(te)) = tb.param_types.get(i)
            {
                self.err(
                    te.span,
                    format!(
                        "This parameter should be '{}' but was '{}'",
                        self.types.type_name(declared),
                        self.types.type_name(actual),
                    ),
                );
            }
            param_types.push(caller_t.or(decl_t));
        }
        self.macro_body_frames.push(super::MacroBodyFrame {
            params: names,
            param_types,
            stmts: tb.stmts.clone(),
            caller_depth: caller_scope_depth,
            caller_ret_depth: caller_macro_ret_depth,
            caller_owner_depth,
            caller_mod: String::from(caller_mod),
        });
        true
    }

    /// Reports, with c3c's message, the first parameter of `mdecl` bound to
    /// neither an argument nor a default; `implicit` counts the receiver.
    fn check_missing_macro_args(
        &mut self,
        owner_mod: &str,
        mdecl: &MacroDecl,
        bound: &[bool],
        implicit: usize,
        args: &[CallArg],
        span: Span,
    ) {
        let params = &mdecl.params;
        let open = |j: usize| {
            let mp = &params[j];
            !bound[j] && mp.default.is_none() && !mp.is_optional_ellipsis && !mp.is_vararg_typed
        };
        let Some(i) = (0..params.len()).find(|&j| open(j)) else {
            return;
        };
        let va_index = (params.iter().position(|p| p.is_vararg_typed))
            .or(mdecl.is_variadic.then_some(params.len()));
        let count = params.len() + usize::from(mdecl.is_variadic);
        let missing = (i..params.len()).filter(|&j| open(j)).count();
        let name = &mdecl.name;
        let (at, msg) = if args.iter().any(|a| a.name.is_some()) {
            let pname = &params[i].name;
            (
                span,
                format!("The parameter '{pname}' must be set, did you forget it?"),
            )
        } else if count == 1 + implicit {
            let msg = match self.resolve_macro_param_ty(owner_mod, &params[i]) {
                Some(t) if params[i].ty.is_some() => format!(
                    "This call expected a parameter of type '{}', did you forget it?",
                    super::eval::short_type_display(&self.types, t)
                ),
                _ => String::from("This call expected a parameter, did you forget it?"),
            };
            (span, msg)
        } else if args.is_empty() {
            let needed = count - implicit - usize::from(va_index.is_some());
            let msg = if va_index.is_some() {
                let s = if missing == 1 { "" } else { "s" };
                format!("'{name}' expects at least {missing} parameter{s}, but none were provided.")
            } else if missing != needed {
                format!("'{name}' expects {missing}-{needed} parameters, but none were provided.")
            } else {
                format!("'{name}' expects {needed} parameter(s), but none were provided.")
            };
            (span, msg)
        } else {
            let before_va = va_index.is_some_and(|v| i < v);
            let more = count - i - usize::from(before_va);
            let msg = if missing != more {
                format!(
                    "{missing}-{more} additional arguments were expected after this one, did you forget them?"
                )
            } else if more == 1 {
                String::from("1 more argument was expected after this one, did you forget it?")
            } else {
                format!("{more} more arguments were expected after this one, did you forget them?")
            };
            (args.last().map_or(span, |a| a.span), msg)
        };
        self.err(at, msg);
    }

    #[allow(clippy::too_many_arguments)]
    fn fill_unbound_macro_defaults(
        &mut self,
        owner_mod: &str,
        mdecl: &MacroDecl,
        bound: &[bool],
        caller_macro_ret_depth: usize,
        caller_owner_depth: usize,
        expr_frame: &mut BTreeMap<String, Option<super::MacroExprBinding>>,
        new_ct_types: &mut Vec<(String, TypeId)>,
        new_ct_vars: &mut Vec<(String, TypeId, ConstVal)>,
        unset_ct_vars: &mut Vec<String>,
        pending_locals: &mut Vec<(String, crate::c3::hir::LocalId)>,
        arg_steps: &mut Vec<MacroArgStep>,
        span: Span,
    ) {
        for (pi, mp) in mdecl.params.iter().enumerate() {
            if bound[pi] {
                continue;
            }
            if mp.is_vararg_typed {
                let elem_ty = self
                    .resolve_macro_param_ty(owner_mod, mp)
                    .unwrap_or(TypeId::ANY);
                let slice_ty = self.types.make_slice(elem_ty);
                let empty = self.pack_typed_varargs(elem_ty, slice_ty, &[], false, span);
                let lid = self.alloc_local(mp.name.clone(), slice_ty, false);
                arg_steps.push(MacroArgStep::Stmt(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: lid,
                        init: Some(empty),
                        zero_init: false,
                    },
                    span,
                }));
                pending_locals.push((mp.name.clone(), lid));
                continue;
            }
            match mp.kind {
                MacroParamKind::Expr => {
                    if let Some(ref def) = mp.default {
                        expr_frame.insert(
                            mp.name.clone(),
                            Some(super::MacroExprBinding {
                                expr: def.clone(),
                                text: mp.default_text.clone(),
                                caller_scope_depth: 0,
                                caller_ret_depth: caller_macro_ret_depth,
                                caller_owner_depth,
                                eval_mod: String::from(owner_mod),
                                snapshot: None,
                            }),
                        );
                    } else {
                        if mp.is_optional_ellipsis {
                            self.macro_unbound_ellipsis_params.insert(mp.name.clone());
                        }
                        expr_frame.insert(mp.name.clone(), None);
                    }
                }
                MacroParamKind::CtType => {
                    if let Some(ref def) = mp.default {
                        let prev = core::mem::replace(&mut self.cur_mod, String::from(owner_mod));
                        let tid = self.resolve_type_or_expr_type(def);
                        self.cur_mod = prev;
                        new_ct_types.push((mp.name.clone(), tid));
                    } else if mp.is_optional_ellipsis {
                        self.macro_unbound_ellipsis_params.insert(mp.name.clone());
                    }
                }
                MacroParamKind::CtValue => {
                    let param_ty = self.resolve_macro_param_ty(owner_mod, mp);
                    if let Some(ref def) = mp.default {
                        let prev = core::mem::replace(&mut self.cur_mod, String::from(owner_mod));
                        let evaluated = if let (Some(pt), ExprKind::Ident(vn)) =
                            (param_ty, &def.kind)
                            && let Some(ev) = self.lookup_enum_variant_const(pt, vn)
                        {
                            Some((pt, ev))
                        } else {
                            self.macro_const_arg(def, param_ty)
                        };
                        self.cur_mod = prev;
                        if let Some((stored_ty, cv)) = evaluated {
                            new_ct_vars.push((mp.name.clone(), stored_ty, cv));
                        }
                    } else {
                        if mp.is_optional_ellipsis {
                            self.macro_unbound_ellipsis_params.insert(mp.name.clone());
                        }
                        unset_ct_vars.push(mp.name.clone());
                    }
                }
                MacroParamKind::Normal | MacroParamKind::Ref => {
                    if mp.default.is_none() && mp.is_optional_ellipsis {
                        self.macro_unbound_ellipsis_params.insert(mp.name.clone());
                        continue;
                    }
                    let pty = if let Some(ref def) = mp.default {
                        self.resolve_macro_param_ty_for_arg(owner_mod, mp, def)
                    } else {
                        self.resolve_macro_param_ty(owner_mod, mp)
                    };
                    let val_expr = if let Some(ref def) = mp.default {
                        let prev = core::mem::replace(&mut self.cur_mod, String::from(owner_mod));
                        let saved_scopes = core::mem::take(&mut self.scopes);
                        let saved_mos = core::mem::take(&mut self.macro_owner_stack);
                        let de = self.check_expr(def, pty);
                        let pty = pty.map(|t| self.inferred_len_type(t, &de, def.span));
                        self.macro_owner_stack = saved_mos;
                        self.scopes = saved_scopes;
                        self.cur_mod = prev;
                        if let Some(pt) = pty {
                            self.coerce_expr(de, pt)
                        } else {
                            de
                        }
                    } else {
                        let ty = pty.unwrap_or(TypeId::INT);
                        TypedExpr {
                            kind: TypedExprKind::Const(self.zero_const(ty)),
                            ty,
                            span,
                        }
                    };
                    let is_raw_ptr = matches!(self.types.get(val_expr.ty).kind, TypeKind::Ptr(_));
                    let vty = if mp.kind == MacroParamKind::Ref && !is_raw_ptr {
                        self.types.make_ptr(val_expr.ty)
                    } else {
                        val_expr.ty
                    };
                    let bind_val = if mp.kind == MacroParamKind::Ref && !is_raw_ptr {
                        TypedExpr {
                            kind: TypedExprKind::AddrOf(Box::new(val_expr)),
                            ty: vty,
                            span,
                        }
                    } else {
                        val_expr
                    };
                    let lid = self.alloc_local(mp.name.clone(), vty, false);
                    arg_steps.push(MacroArgStep::Stmt(TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: lid,
                            init: Some(bind_val),
                            zero_init: false,
                        },
                        span,
                    }));
                    pending_locals.push((mp.name.clone(), lid));
                }
            }
        }
    }

    fn collect_macro_return_candidates<'a>(
        &mut self,
        stmts: &'a [crate::c3::ast::Stmt],
        local_names: &mut alloc::collections::BTreeSet<String>,
        out_exprs: &mut Vec<&'a Expr>,
        has_rethrow: &mut bool,
    ) {
        use crate::c3::ast::StmtKind;
        for s in stmts {
            if !*has_rethrow && Self::stmt_has_direct_rethrow(s) {
                *has_rethrow = true;
            }
            match &s.kind {
                StmtKind::VarDecl(vd) if !vd.name.starts_with('$') => {
                    local_names.insert(vd.name.clone());
                }
                StmtKind::MultiVarDecl(vds) => {
                    for vd in vds {
                        if !vd.name.starts_with('$') {
                            local_names.insert(vd.name.clone());
                        }
                    }
                }
                StmtKind::Return(Some(e)) => {
                    out_exprs.push(e);
                }
                StmtKind::Block(inner) => {
                    self.collect_macro_return_candidates(
                        inner,
                        local_names,
                        out_exprs,
                        has_rethrow,
                    );
                }
                StmtKind::If {
                    then_br, else_br, ..
                } => {
                    self.collect_macro_return_candidates(
                        core::slice::from_ref(then_br),
                        local_names,
                        out_exprs,
                        has_rethrow,
                    );
                    if let Some(eb) = else_br {
                        self.collect_macro_return_candidates(
                            core::slice::from_ref(eb),
                            local_names,
                            out_exprs,
                            has_rethrow,
                        );
                    }
                }
                StmtKind::CtIf {
                    cond,
                    then_stmts,
                    else_stmts,
                } => {
                    let err_mark = self.errors.len();
                    let eval_res = self.eval_const_expr(cond);
                    if self.errors.len() > err_mark {
                        self.errors.truncate(err_mark);
                        self.collect_macro_return_candidates(
                            then_stmts,
                            local_names,
                            out_exprs,
                            has_rethrow,
                        );
                        self.collect_macro_return_candidates(
                            else_stmts,
                            local_names,
                            out_exprs,
                            has_rethrow,
                        );
                    } else {
                        let take_then = eval_res.is_some_and(|v| super::const_is_truthy(&v));
                        let br = if take_then { then_stmts } else { else_stmts };
                        self.collect_macro_return_candidates(
                            br,
                            local_names,
                            out_exprs,
                            has_rethrow,
                        );
                    }
                }
                _ => {}
            }
        }
    }

    fn expr_mentions_any_ident(expr: &Expr, names: &alloc::collections::BTreeSet<String>) -> bool {
        if names.is_empty() {
            return false;
        }
        match &expr.kind {
            ExprKind::Ident(n) => names.contains(n),
            ExprKind::Unary { expr: sub, .. }
            | ExprKind::ForceUnwrap(sub)
            | ExprKind::Rethrow(sub)
            | ExprKind::OptionalFault(sub)
            | ExprKind::Cast { expr: sub, .. }
            | ExprKind::Field { base: sub, .. }
            | ExprKind::Lengthof(sub) => Self::expr_mentions_any_ident(sub, names),
            ExprKind::Binary { lhs, rhs, .. }
            | ExprKind::Elvis { lhs, rhs }
            | ExprKind::OptionalOr { lhs, rhs }
            | ExprKind::Assign { lhs, rhs, .. }
            | ExprKind::Index {
                base: lhs,
                index: rhs,
                ..
            } => {
                Self::expr_mentions_any_ident(lhs, names)
                    || Self::expr_mentions_any_ident(rhs, names)
            }
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                Self::expr_mentions_any_ident(cond, names)
                    || Self::expr_mentions_any_ident(then_expr, names)
                    || Self::expr_mentions_any_ident(else_expr, names)
            }
            ExprKind::Call { callee, args, .. } => {
                Self::expr_mentions_any_ident(callee, names)
                    || args
                        .iter()
                        .any(|a| Self::expr_mentions_any_ident(&a.value, names))
            }
            ExprKind::InitList(elems) | ExprKind::TypedInit { elems, .. } => elems
                .iter()
                .any(|el| Self::expr_mentions_any_ident(&el.value, names)),
            _ => false,
        }
    }

    fn stmt_has_direct_rethrow(stmt: &crate::c3::ast::Stmt) -> bool {
        use super::validate_contracts::expr_contains_rethrow;
        use crate::c3::ast::{IfCond, StmtKind};
        match &stmt.kind {
            StmtKind::Expr(e) | StmtKind::Return(Some(e)) => expr_contains_rethrow(e),
            StmtKind::VarDecl(vd) => vd.init.as_ref().is_some_and(expr_contains_rethrow),
            StmtKind::Block(ss) => ss.iter().any(Self::stmt_has_direct_rethrow),
            StmtKind::If {
                cond,
                then_br,
                else_br,
                ..
            } => {
                let c_has = match cond {
                    IfCond::Expr(e) => expr_contains_rethrow(e),
                    IfCond::VarBind { expr, extra, .. } => {
                        expr_contains_rethrow(expr)
                            || extra.as_deref().is_some_and(expr_contains_rethrow)
                    }
                    IfCond::TryBind { expr, .. } => expr_contains_rethrow(expr),
                    IfCond::CatchBind {
                        expr, extra_exprs, ..
                    } => {
                        expr_contains_rethrow(expr) || extra_exprs.iter().any(expr_contains_rethrow)
                    }
                };
                c_has
                    || Self::stmt_has_direct_rethrow(then_br)
                    || else_br
                        .as_deref()
                        .is_some_and(Self::stmt_has_direct_rethrow)
            }
            _ => false,
        }
    }

    // Without a declared type, a macro returning only brace lists must
    // fold before the caller can convert its result to an aggregate.
    fn macro_list_ret_ty(&mut self, mdecl: &MacroDecl, list: &Expr) -> TypeId {
        match &mdecl.ret {
            Some(ty) => {
                let decl = self.resolve_type(ty);
                if self.is_inferred_len(decl) {
                    self.with_speculative_probe(|this| this.check_expr(list, Some(decl)).ty)
                        .0
                } else {
                    decl
                }
            }
            None => TypeId::CT_UNTYPED_LIST,
        }
    }

    fn preinfer_macro_block_ret_ty(
        &mut self,
        mdecl: &MacroDecl,
        stmts: &[crate::c3::ast::Stmt],
    ) -> Option<TypeId> {
        let mut local_names = alloc::collections::BTreeSet::new();
        let mut exprs = Vec::new();
        let mut has_rethrow = false;
        self.collect_macro_return_candidates(stmts, &mut local_names, &mut exprs, &mut has_rethrow);
        if let Some(first) = exprs.first()
            && exprs
                .iter()
                .all(|e| matches!(e.kind, ExprKind::InitList(_)))
        {
            return Some(self.macro_list_ret_ty(mdecl, first));
        }
        // Mixed returns can give a list its type, e.g. an early `return {};`
        // followed by a return of a local slice.
        exprs.retain(|e| {
            !matches!(e.kind, ExprKind::InitList(_))
                && !Self::expr_mentions_any_ident(e, &local_names)
        });
        if exprs.is_empty() {
            return None;
        }
        // Only perform multi-return preinference when there are >= 2 returns or a `!` rethrow
        // (single-return macros without `!` naturally infer from their sole return).
        if exprs.len() < 2 && !has_rethrow {
            return None;
        }
        let mut unified: Option<TypeId> = None;
        for e in exprs {
            let ((te_ty, used_ret), ok) = self.with_speculative_probe(|this| {
                this.macro_ret_stack.push(super::MacroReturnTarget {
                    exit_label: 0,
                    expected_ty: None,
                    caller_hint: None,
                    result_local: None,
                    result_ty: None,
                    used_return: false,
                    ensures: Vec::new(),
                    opt_returns: None,
                    is_always_const: false,
                });
                let te = this.check_expr(e, None);
                let dummy = this.macro_ret_stack.pop().unwrap();
                (te.ty, dummy.used_return)
            });
            if used_ret {
                has_rethrow = true;
            }
            if !ok || te_ty == TypeId::VOID {
                continue;
            }
            if self.types.is_optional(te_ty) {
                has_rethrow = true;
            }
            let base_ty = self.types.unwrap_optional(te_ty);
            if base_ty == TypeId::VOID {
                continue;
            }
            unified = Some(match unified {
                None => base_ty,
                Some(prev) if prev == base_ty => prev,
                Some(prev)
                    if (self.types.is_int(prev) || self.types.is_float(prev))
                        && (self.types.is_int(base_ty) || self.types.is_float(base_ty)) =>
                {
                    self.common_arith_type(prev, base_ty)
                }
                Some(prev) => prev,
            });
        }
        let ty = unified?;
        Some(if has_rethrow {
            self.types.make_optional(ty)
        } else {
            ty
        })
    }

    fn eval_macro_body(
        &mut self,
        mdecl: &MacroDecl,
        exp_m_attrs: &[crate::c3::ast::Attribute],
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let explicit_ret = mdecl
            .ret
            .as_ref()
            .map(|t| self.resolve_type(t))
            .filter(|&t| {
                !matches!(
                    self.types.get(t).kind,
                    TypeKind::Vector { len: 0, .. } | TypeKind::Array { len: 0, .. }
                )
            });
        let m_ensures: Vec<crate::c3::ast::ContractClause> = mdecl
            .doc_contracts
            .as_ref()
            .map(|dc| dc.clauses.iter().filter(|c| c.is_ensure).cloned().collect())
            .unwrap_or_default();
        let m_opt_returns = mdecl
            .doc_contracts
            .as_ref()
            .filter(|dc| !dc.opt_returns.is_empty())
            .map(|dc| self.resolve_doc_opt_returns(&dc.opt_returns));
        let is_always_const = super::has_attr(exp_m_attrs, "const");
        let is_noreturn = super::has_attr(exp_m_attrs, "noreturn");
        let ret_ty = explicit_ret.or(expected);
        match &mdecl.body {
            FnBody::Expr(e)
                if matches!(
                    e.kind,
                    ExprKind::Call {
                        trailing_body: Some(_),
                        ..
                    }
                ) =>
            {
                let exit_label = self.alloc_label();
                self.macro_exit_labels.insert(exit_label);
                self.macro_ret_stack.push(super::MacroReturnTarget {
                    exit_label,
                    expected_ty: explicit_ret,
                    caller_hint: expected,
                    result_local: None,
                    result_ty: None,
                    used_return: false,
                    ensures: m_ensures,
                    opt_returns: m_opt_returns,
                    is_always_const,
                });
                let body_expr = self.check_expr(e, ret_ty);
                let target = self
                    .macro_ret_stack
                    .pop()
                    .expect("macro return target balanced");
                if target.used_return {
                    let default_ret = if target.result_local.is_some() {
                        TypeId::INT
                    } else {
                        TypeId::VOID
                    };
                    let ty = target.result_ty.or(ret_ty).unwrap_or(default_ret);
                    let macro_body = alloc::vec![TypedStmt {
                        kind: TypedStmtKind::Expr(body_expr),
                        span: e.span,
                    }];
                    self.wrap_macro_return_block(
                        exit_label,
                        target.result_local,
                        macro_body,
                        ty,
                        span,
                    )
                } else if let Some(eret) = explicit_ret {
                    self.coerce_expr(body_expr, eret)
                } else {
                    body_expr
                }
            }
            FnBody::Expr(e) => {
                let hint = if explicit_ret.is_none() && matches!(e.kind, ExprKind::InitList(_)) {
                    Some(self.macro_list_ret_ty(mdecl, e))
                } else {
                    ret_ty
                };
                let checked = self.check_expr(e, hint);
                let res = if let Some(eret) = explicit_ret {
                    self.coerce_expr(checked, eret)
                } else {
                    checked
                };
                if let Some(ref allowed) = m_opt_returns {
                    self.check_return_fault_contract(&res, Some(allowed.as_slice()), e.span);
                }
                if !m_ensures.is_empty() {
                    self.check_static_ensure_on_return(e, &res, &m_ensures, e.span);
                }
                res
            }
            FnBody::Block(stmts, _) => {
                let inferred_ret =
                    explicit_ret.or_else(|| self.preinfer_macro_block_ret_ty(mdecl, stmts));
                let exit_label = self.alloc_label();
                self.macro_exit_labels.insert(exit_label);
                self.macro_ret_stack.push(super::MacroReturnTarget {
                    exit_label,
                    expected_ty: inferred_ret,
                    caller_hint: expected,
                    result_local: None,
                    result_ty: None,
                    used_return: false,
                    ensures: m_ensures,
                    opt_returns: m_opt_returns,
                    is_always_const,
                });
                let err_before_mbody = self.errors.len();
                let mut macro_body = Vec::new();
                for s in stmts {
                    if self.macro_limit_exceeded {
                        break;
                    }
                    macro_body.push(self.check_stmt(s));
                }
                if is_noreturn {
                    macro_body.push(TypedStmt {
                        kind: TypedStmtKind::Trap,
                        span,
                    });
                }
                let target = self
                    .macro_ret_stack
                    .pop()
                    .expect("macro return target balanced");
                if !target.used_return
                    && !is_noreturn
                    && !self.macro_limit_exceeded
                    && self.errors.len() == err_before_mbody
                    && explicit_ret.is_some_and(|t| self.types.unwrap_optional(t) != TypeId::VOID)
                    && !self.stmts_always_exit_fn(&macro_body)
                {
                    self.err(mdecl.span, "Missing return in macro.");
                }
                let default_ret = if target.result_local.is_some() {
                    TypeId::INT
                } else {
                    TypeId::VOID
                };
                let ty = target.result_ty.or(inferred_ret).unwrap_or(default_ret);
                if target.used_return {
                    self.wrap_macro_return_block(
                        exit_label,
                        target.result_local,
                        macro_body,
                        ty,
                        span,
                    )
                } else {
                    TypedExpr {
                        kind: TypedExprKind::BlockExpr {
                            stmts: macro_body,
                            value: None,
                        },
                        ty,
                        span,
                    }
                }
            }
        }
    }

    fn check_field(&mut self, base: &Expr, name: &str, span: Span) -> TypedExpr {
        let resolved_ct_name: Option<String> = if name.starts_with('$') {
            match self.ct_var_env.get(name) {
                Some(ConstVal::String(b) | ConstVal::Bytes(b)) => {
                    core::str::from_utf8(b).ok().map(String::from)
                }
                _ => None,
            }
        } else {
            None
        };
        let name = resolved_ct_name.as_deref().unwrap_or(name);
        if name == "len"
            && let Some(n) = self.reflected_list_len(base)
        {
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Uint(u128::from(n))),
                ty: TypeId::USZ,
                span,
            };
        }
        if matches!(base.kind, ExprKind::CtVasplat(None)) && name == "len" {
            if self.macro_va_frames.is_empty() {
                self.err(
                    span,
                    "'$vaarg.len' can only be used inside of a macro with untyped vaargs.",
                );
            }
            let n = self
                .macro_va_frames
                .last()
                .map(|f| f.args.len() as i128)
                .unwrap_or(0);
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(n)),
                ty: TypeId::ISZ,
                span,
            };
        }
        if let ExprKind::Call { callee, args, .. } = &base.kind
            && let ExprKind::Ident(ref cname) = callee.kind
            && cname == "$reflect"
            && args.len() == 1
        {
            if let Some(cv) = self.eval_reflect_prop(&args[0].value, name) {
                if name == "kind" {
                    let tk_ty = self
                        .lookup_type_qualified_with_mod("std::core::types", "TypeKind")
                        .map(|(_, t)| t)
                        .unwrap_or(TypeId::INT);
                    return TypedExpr {
                        kind: TypedExprKind::Const(cv),
                        ty: tk_ty,
                        span,
                    };
                }
                if let ConstVal::List(items) = cv {
                    let elem_ty = match name {
                        "generic_args" => TypeId::TYPEID,
                        _ => self
                            .lookup_type_in_scope("String")
                            .unwrap_or(TypeId::STRING),
                    };
                    return self.reflected_list(&items, elem_ty, span);
                }
                return self.typed_expr_from_const_val(cv, span);
            }
            self.err(
                span,
                format!("There is no property '{name}' available for the reflected expression."),
            );
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: TypeId::INT,
                span,
            };
        }
        if let ExprKind::Ident(ref bname) = base.kind
            && bname.starts_with('$')
            && let Some(ConstVal::Member {
                owner_ty,
                field_idx,
            }) = self.ct_var_env.get(bname).cloned()
            && let Some(cv) = self.eval_member_prop(owner_ty, field_idx, name)
        {
            if name == "kind" {
                let tk_ty = self
                    .lookup_type_qualified_with_mod("std::core::types", "TypeKind")
                    .map(|(_, t)| t)
                    .unwrap_or(TypeId::INT);
                return TypedExpr {
                    kind: TypedExprKind::Const(cv),
                    ty: tk_ty,
                    span,
                };
            }
            return self.typed_expr_from_const_val(cv, span);
        }
        let obj = self.check_lvalue_expr(base);
        if let TypedExprKind::Const(ConstVal::Member {
            owner_ty,
            field_idx,
        }) = obj.kind
        {
            if let Some(cv) = self.eval_member_access(base, owner_ty, field_idx, name) {
                if name == "kind" {
                    let tk_ty = self
                        .lookup_type_qualified_with_mod("std::core::types", "TypeKind")
                        .map(|(_, t)| t)
                        .unwrap_or(TypeId::INT);
                    return TypedExpr {
                        kind: TypedExprKind::Const(cv),
                        ty: tk_ty,
                        span,
                    };
                }
                if let ConstVal::List(items) = cv {
                    let elem_ty = self
                        .lookup_type_in_scope("String")
                        .unwrap_or(TypeId::STRING);
                    return self.reflected_list(&items, elem_ty, span);
                }
                return self.typed_expr_from_const_val(cv, span);
            }
            self.err(
                base.span,
                format!("No member or property '{name}' was found."),
            );
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: TypeId::INT,
                span,
            };
        }
        if let TypedExprKind::Const(ConstVal::Typeid(raw)) = obj.kind
            && let Some(tid) = self.find_type_by_stable_id(raw)
        {
            if let Some(cv) = self
                .eval_type_prop_const(tid, name)
                .or_else(|| self.resolve_type_member_const(tid, name))
            {
                if name == "kind" {
                    let tk_ty = self
                        .lookup_type_qualified_with_mod("std::core::types", "TypeKind")
                        .map(|(_, t)| t)
                        .unwrap_or(TypeId::INT);
                    return TypedExpr {
                        kind: TypedExprKind::Const(cv),
                        ty: tk_ty,
                        span,
                    };
                }
                if let ConstVal::List(items) = cv {
                    let elem_ty = match name {
                        "values" => tid,
                        "generic_args" => TypeId::TYPEID,
                        _ => self
                            .lookup_type_in_scope("String")
                            .unwrap_or(TypeId::STRING),
                    };
                    return self.reflected_list(&items, elem_ty, span);
                }
                let mut te = self.typed_expr_from_const_val(cv, span);
                if matches!(name, "min" | "max" | "inf" | "nan") {
                    te.ty = match &self.types.get(tid).kind {
                        TypeKind::Enum(e) if !e.is_constset => e.backing,
                        _ => tid,
                    };
                } else if matches!(name, "size" | "alignment" | "len" | "elements") {
                    te.ty = TypeId::ISZ;
                }
                return te;
            }
            self.ensure_pending_method_registered(tid, name);
            if let Some((fid, _)) = self.find_method_for_type(tid, name) {
                return self.fn_ref_expr(fid, span);
            }
        }
        if self.types.is_optional(obj.ty) {
            return self.lift_one_opt(obj, span, |this, inner| {
                this.check_field_typed(inner, name, span)
            });
        }
        self.check_field_typed(obj, name, span)
    }

    fn check_type_prop(
        &mut self,
        ty: &crate::c3::ast::TypeExpr,
        prop: &str,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let tid = self.resolve_type(ty);
        if tid.is_ct_only() {
            if prop == "typeid" {
                let tdisp = super::eval::short_type_display(&self.types, tid);
                let msg = if span == ty.span {
                    format!("You cannot take the typeid of a compile time type '{tdisp}'.")
                } else {
                    format!("Cannot get typeid of '{tdisp}'.")
                };
                self.err(span, msg);
                return TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: expected.unwrap_or(TypeId::TYPEID),
                    span,
                };
            }
            let allowed = if tid == TypeId::CT_UNTYPED_LIST {
                matches!(prop, "kind" | "name" | "qname")
            } else {
                matches!(prop, "kind" | "qname")
            };
            if !allowed {
                return self.invalid_type_property(tid, prop, expected, span);
            }
        }
        if !TYPE_PROPERTIES.contains(&prop) {
            return self.invalid_type_property(tid, prop, expected, span);
        }
        match self.eval_type_prop_const(tid, prop) {
            Some(cv) => self.typed_type_const(tid, prop, cv, expected, span),
            None => self.invalid_type_property(tid, prop, expected, span),
        }
    }

    fn invalid_type_property(
        &mut self,
        tid: TypeId,
        prop: &str,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let tdisp = super::eval::short_type_display(&self.types, tid);
        self.err(
            span,
            format!("'{prop}' is not a valid property for '{tdisp}'."),
        );
        TypedExpr {
            kind: TypedExprKind::Const(ConstVal::Int(0)),
            ty: expected.unwrap_or(TypeId::INT),
            span,
        }
    }

    /// `Type.name`: an enum constant, a member, or a method of the type.
    fn check_type_access(
        &mut self,
        ty: &crate::c3::ast::TypeExpr,
        prop: &str,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let tid = self.resolve_type(ty);
        if let Some(cv) = self.eval_type_access_const(tid, prop) {
            return self.typed_type_const(tid, prop, cv, expected, span);
        }
        if let Some(il) = self.types.interface_layout(tid)
            && let Some(m) = il.methods.iter().find(|m| m.name == prop)
        {
            let mut params = alloc::vec![TypeId::VOID_PTR];
            params.extend_from_slice(&m.params);
            let fpty = self.types.make_fn_ptr(m.ret, params, false);
            TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Null),
                ty: fpty,
                span,
            }
        } else {
            self.ensure_pending_method_registered(tid, prop);
            if let Some((fid, _)) = self.find_method_for_type(tid, prop) {
                self.fn_ref_expr(fid, span)
            } else if self.in_defined_probe && self.has_macro_method_for_type(tid, prop) {
                TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: TypeId::INT,
                    span,
                }
            } else {
                self.no_type_member(tid, prop, span);
                TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: expected.unwrap_or(TypeId::INT),
                    span,
                }
            }
        }
    }

    /// Reports `name` as neither a member nor a method of `tid`.
    fn no_type_member(&mut self, tid: TypeId, name: &str, span: Span) {
        let tdisp = super::eval::short_type_display(&self.types, tid);
        let msg = match &self.types.get(self.types.unwrap_distinct(tid)).kind {
            TypeKind::Enum(e) if is_const_name(name) => {
                let what = if e.is_constset {
                    "value"
                } else {
                    "enumeration value"
                };
                format!("'{tdisp}' has no {what} '{name}'.")
            }
            TypeKind::Struct(_)
            | TypeKind::Enum(_)
            | TypeKind::Bitstruct(_)
            | TypeKind::Interface(_)
            | TypeKind::Distinct { .. } => {
                format!("No method or inner struct/union '{tdisp}.{name}' found.")
            }
            _ => format!("'{tdisp}' does not have a member or method '{name}'."),
        };
        self.err(span, msg);
    }

    /// The value `cv` of `tid`'s property or constant `prop`.
    fn typed_type_const(
        &mut self,
        tid: TypeId,
        prop: &str,
        cv: ConstVal,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        if prop == "kind" {
            let tk_ty = self
                .lookup_type_qualified_with_mod("std::core::types", "TypeKind")
                .map(|(_, t)| t)
                .unwrap_or(TypeId::INT);
            return TypedExpr {
                kind: TypedExprKind::Const(cv),
                ty: tk_ty,
                span,
            };
        }
        if let ConstVal::List(items) = cv {
            if items.is_empty()
                && let Some(exp) = expected
                && !self.types.is_slice(self.types.unwrap_optional(exp))
            {
                return self.check_init_list(&[], exp, span);
            }
            let elem_ty = match prop {
                "values" => tid,
                "generic_args" => TypeId::TYPEID,
                _ => self
                    .lookup_type_in_scope("String")
                    .unwrap_or(TypeId::STRING),
            };
            return self.reflected_list(&items, elem_ty, span);
        }
        let is_enum_variant_prop = matches!(self.types.get(tid).kind, TypeKind::Enum(_))
            && !matches!(
                prop,
                "size"
                    | "alignment"
                    | "typeid"
                    | "type"
                    | "elements"
                    | "len"
                    | "values"
                    | "names"
                    | "methods"
                    | "members"
                    | "params"
                    | "returns"
                    | "inner"
                    | "parent"
                    | "parentof"
                    | "min"
                    | "max"
                    | "inf"
                    | "nan"
                    | "name"
                    | "qname"
                    | "cname"
                    | "generic_qname"
                    | "generic_args"
                    | "is_anonymous"
                    | "is_nested"
                    | "kind"
                    | "is_generic"
                    | "is_ordered"
                    | "has_equals"
            );
        if let ConstVal::String(bytes) = cv {
            let sty = if is_enum_variant_prop {
                tid
            } else {
                self.lookup_type_in_scope("String")
                    .unwrap_or(TypeId::STRING)
            };
            return TypedExpr {
                kind: TypedExprKind::StringLit(bytes),
                ty: sty,
                span,
            };
        }
        let rty = if is_enum_variant_prop {
            tid
        } else if matches!(prop, "min" | "max" | "inf" | "nan") {
            match &self.types.get(tid).kind {
                TypeKind::Enum(e) if !e.is_constset => e.backing,
                _ => tid,
            }
        } else if matches!(prop, "size" | "alignment" | "len" | "elements") {
            TypeId::ISZ
        } else {
            self.const_default_type(&cv)
        };
        TypedExpr {
            kind: TypedExprKind::Const(cv),
            ty: rty,
            span,
        }
    }

    fn materialize_const_list_as_slice(
        &mut self,
        items: &[ConstVal],
        elem_ty: TypeId,
        span: Span,
    ) -> TypedExpr {
        let slice_ty = self.types.make_slice(elem_ty);
        if items.is_empty() {
            return TypedExpr {
                kind: TypedExprKind::SliceMake {
                    ptr: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Null),
                        ty: self.types.make_ptr(elem_ty),
                        span,
                    }),
                    len: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Uint(0)),
                        ty: TypeId::USZ,
                        span,
                    }),
                },
                ty: slice_ty,
                span,
            };
        }
        let gid = self.alloc_const_slice_backing(items, elem_ty, span);
        TypedExpr {
            kind: TypedExprKind::Const(ConstVal::GlobalSlice {
                gid: gid.0,
                len: items.len() as u64,
            }),
            ty: slice_ty,
            span,
        }
    }

    /// A reflected list as a run-time slice of `elem_ty`; a list of member
    /// references has no run-time type, as in c3c.
    fn reflected_list(&mut self, items: &[ConstVal], elem_ty: TypeId, span: Span) -> TypedExpr {
        if items.iter().any(|i| matches!(i, ConstVal::Member { .. })) {
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::List(items.to_vec())),
                ty: TypeId::CT_UNTYPED_LIST,
                span,
            };
        }
        self.materialize_const_list_as_slice(items, elem_ty, span)
    }

    /// The length of the reflected list `base` names, a compile-time constant.
    fn reflected_list_len(&mut self, base: &Expr) -> Option<u64> {
        let reflected = match &base.kind {
            ExprKind::TypeProp { .. } => true,
            ExprKind::Field { base: inner, .. } => matches!(&inner.kind,
                ExprKind::Call { callee, .. } if matches!(&callee.kind, ExprKind::Ident(n) if n == "$reflect")),
            _ => false,
        };
        if !reflected {
            return None;
        }
        match self.eval_const_expr(base)? {
            ConstVal::List(items) => Some(items.len() as u64),
            _ => None,
        }
    }

    fn typed_expr_from_const_val(&mut self, cv: ConstVal, span: Span) -> TypedExpr {
        match cv {
            ConstVal::String(b) => {
                let sty = self
                    .lookup_type_in_scope("String")
                    .unwrap_or(TypeId::STRING);
                TypedExpr {
                    kind: TypedExprKind::StringLit(b),
                    ty: sty,
                    span,
                }
            }
            ConstVal::Bytes(b) => {
                let ty = self.types.make_array(TypeId::CHAR, b.len() as u64);
                TypedExpr {
                    kind: TypedExprKind::BytesLit(b),
                    ty,
                    span,
                }
            }
            ConstVal::GlobalAddr { gid, offset: 0 } => {
                let gty = self.globals[gid as usize].ty;
                let pty = self.types.make_ptr(gty);
                TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::GlobalAddr { gid, offset: 0 }),
                    ty: pty,
                    span,
                }
            }
            ConstVal::GlobalValue { gid, offset: 0, ty } => TypedExpr {
                kind: TypedExprKind::Global(GlobalId(gid)),
                ty,
                span,
            },
            v @ ConstVal::GlobalValue { ty, .. } => TypedExpr {
                kind: TypedExprKind::Const(v),
                ty,
                span,
            },
            ConstVal::Fn(fid) => self.fn_ref_expr(FnId(fid), span),
            other => {
                let ty = self.const_default_type(&other);
                TypedExpr {
                    kind: TypedExprKind::Const(other),
                    ty,
                    span,
                }
            }
        }
    }

    fn fixed_sequence_len(&self, obj: &TypedExpr) -> Option<i128> {
        if let Some(items) = untyped_list_items(obj) {
            return Some(items.len() as i128);
        }
        self.types
            .array_info(obj.ty)
            .or_else(|| self.types.vector_info(obj.ty))
            .map(|(_, len)| i128::from(len))
    }

    fn check_field_typed(&mut self, mut obj: TypedExpr, name: &str, span: Span) -> TypedExpr {
        if name.starts_with('$')
            && let Some(ConstVal::Member {
                owner_ty,
                field_idx,
            }) = self.ct_var_env.get(name).cloned()
        {
            let unw = self.types.unwrap_distinct(owner_ty);
            let resolved_field: Option<(
                String,
                u64,
                TypeId,
                Option<crate::c3::types::BitFieldInfo>,
            )> = match &self.types.get(unw).kind {
                TypeKind::Struct(sl) => {
                    if (field_idx & 0x8000_0000) == 0
                        && let Some(dm) = self
                            .struct_direct_members
                            .get(&unw)
                            .and_then(|v| v.get(field_idx as usize))
                    {
                        Some((dm.name.clone(), dm.offset, dm.ty, None))
                    } else {
                        let flat = (field_idx & 0x7FFF_FFFF) as usize;
                        sl.fields
                            .get(flat)
                            .map(|f| (f.name.clone(), f.offset, f.ty, f.bitfield))
                    }
                }
                TypeKind::Bitstruct(bl) => {
                    bl.fields.get(field_idx as usize).map(|(n, t, lo, w)| {
                        (
                            n.clone(),
                            0,
                            *t,
                            Some(crate::c3::types::BitFieldInfo {
                                backing: bl.backing,
                                bit_lo: *lo,
                                bit_width: *w,
                                is_bigendian: bl.is_bigendian,
                            }),
                        )
                    })
                }
                TypeKind::Enum(el) => el
                    .assoc_fields
                    .get(field_idx as usize)
                    .map(|(n, t)| (n.clone(), 0, *t, None)),
                _ => None,
            };
            if let Some((fname, off, fty, bf)) = resolved_field {
                if !fname.is_empty() {
                    return self.check_field_typed(obj, &fname, span);
                }
                if let Some(elem) = self.types.ptr_elem(obj.ty) {
                    obj = self.wrap_deref_safety(obj, elem, None, span);
                }
                return TypedExpr {
                    kind: TypedExprKind::Field {
                        base: Box::new(obj),
                        offset: off,
                        bitfield: bf,
                        member: None,
                    },
                    ty: fty,
                    span,
                };
            }
        }
        // Auto-dereference pointer for field access (`p.x` == `(*p).x`).
        if let Some(elem) = self.types.ptr_elem(obj.ty) {
            if matches!(obj.kind, TypedExprKind::Const(ConstVal::Null)) {
                self.err(
                    obj.span,
                    "This value is known to be null so you cannot dereference it.",
                );
            }
            obj = self.wrap_deref_safety(obj, elem, None, span);
        }
        let oty = obj.ty;
        // Slice / String `.len` and `.ptr`
        if let Some(elem) = self.types.slice_elem(oty) {
            if name == "len" {
                return TypedExpr {
                    kind: TypedExprKind::SliceLen(Box::new(obj)),
                    ty: TypeId::ISZ,
                    span,
                };
            }
            if name == "ptr" {
                let pty = self.types.make_ptr(elem);
                return TypedExpr {
                    kind: TypedExprKind::SlicePtr(Box::new(obj)),
                    ty: pty,
                    span,
                };
            }
        }
        if name == "len"
            && let Some(len) = self.fixed_sequence_len(&obj)
        {
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(len)),
                ty: TypeId::ISZ,
                span,
            };
        }
        // SIMD vector swizzles (`.x`/`.y`/`.z`/`.w`, `.r`/`.g`/`.b`/`.a`, `.xy`, `.bgr`, `.zyxw`)
        if let Some((elem, vlen)) = self.types.vector_info(oty)
            && let Some(lanes) = parse_swizzle(name, vlen)
        {
            if lanes.len() == 1 {
                let pty = self.types.make_ptr(elem);
                let ptr = TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(obj)),
                    ty: pty,
                    span,
                };
                let esz = self.types.size_of(elem);
                return TypedExpr {
                    kind: TypedExprKind::Index {
                        base: Box::new(ptr),
                        index: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(i128::from(lanes[0]))),
                            ty: TypeId::ISZ,
                            span,
                        }),
                        elem_size: esz,
                        bound: Some(vlen),
                    },
                    ty: elem,
                    span,
                };
            }
            let swiz_ty = self.types.make_vector(elem, lanes.len() as u64);
            return TypedExpr {
                kind: TypedExprKind::VectorSwizzle {
                    base: Box::new(obj),
                    lanes,
                },
                ty: swiz_ty,
                span,
            };
        }
        // `any` / `interface` `.ptr`, `.type`, and optional interface method presence checks.
        if oty == TypeId::ANY || self.types.is_interface(oty) {
            if name == "ptr" {
                return TypedExpr {
                    kind: TypedExprKind::AnyPtr(Box::new(obj)),
                    ty: TypeId::VOID_PTR,
                    span,
                };
            }
            if name == "type" {
                return TypedExpr {
                    kind: TypedExprKind::AnyTypeid(Box::new(obj)),
                    ty: TypeId::TYPEID,
                    span,
                };
            }
            if let Some(il) = self.types.interface_layout(oty)
                && let Some(m) = il.methods.iter().find(|m| m.name == name)
            {
                let mut params = alloc::vec![TypeId::VOID_PTR];
                params.extend_from_slice(&m.params);
                let fpty = self.types.make_fn_ptr(m.ret, params, false);
                let obj_lid = self.alloc_local(String::from("__iface_m"), oty, false);
                let tid_lid = self.alloc_local(String::from("__iface_tid"), TypeId::TYPEID, false);
                let tid_ref = TypedExpr {
                    kind: TypedExprKind::Local(tid_lid),
                    ty: TypeId::TYPEID,
                    span,
                };
                let mut expr = TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Null),
                    ty: fpty,
                    span,
                };
                let mut seen_tids = alloc::collections::BTreeSet::new();
                let all_type_count = self.types.len();
                for tid_raw in 0..all_type_count {
                    let cty = TypeId(tid_raw as u32);
                    if !matches!(
                        self.types.get(cty).kind,
                        TypeKind::Struct(_)
                            | TypeKind::Distinct { .. }
                            | TypeKind::Enum(_)
                            | TypeKind::Bitstruct(_)
                    ) {
                        continue;
                    }
                    if self.type_implements_interface(cty, oty).is_ok()
                        && let Some((fid, _)) = self.find_method_for_type(cty, name)
                        && !self.fn_sigs[fid.0 as usize].is_extern
                    {
                        let tid_val = self.types.stable_typeid(cty);
                        if seen_tids.insert(tid_val) {
                            let fn_val = TypedExpr {
                                kind: TypedExprKind::Cast {
                                    expr: Box::new(TypedExpr {
                                        kind: TypedExprKind::FnRef(fid),
                                        ty: fpty,
                                        span,
                                    }),
                                    from: fpty,
                                    to: fpty,
                                },
                                ty: fpty,
                                span,
                            };
                            expr = TypedExpr {
                                kind: TypedExprKind::Ternary {
                                    cond: Box::new(TypedExpr {
                                        kind: TypedExprKind::Binary {
                                            op: BinaryOp::Eq,
                                            lhs: Box::new(tid_ref.clone()),
                                            rhs: Box::new(TypedExpr {
                                                kind: TypedExprKind::Const(ConstVal::Typeid(
                                                    tid_val,
                                                )),
                                                ty: TypeId::TYPEID,
                                                span,
                                            }),
                                        },
                                        ty: TypeId::BOOL,
                                        span,
                                    }),
                                    then_expr: Box::new(fn_val),
                                    else_expr: Box::new(expr),
                                },
                                ty: fpty,
                                span,
                            };
                        }
                    }
                }
                return TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: alloc::vec![
                            TypedStmt {
                                kind: TypedStmtKind::VarInit {
                                    local: obj_lid,
                                    init: Some(obj),
                                    zero_init: false,
                                },
                                span,
                            },
                            TypedStmt {
                                kind: TypedStmtKind::VarInit {
                                    local: tid_lid,
                                    init: Some(TypedExpr {
                                        kind: TypedExprKind::AnyTypeid(Box::new(TypedExpr {
                                            kind: TypedExprKind::Local(obj_lid),
                                            ty: oty,
                                            span,
                                        })),
                                        ty: TypeId::TYPEID,
                                        span,
                                    }),
                                    zero_init: false,
                                },
                                span,
                            },
                        ],
                        value: Some(Box::new(expr)),
                    },
                    ty: fpty,
                    span,
                };
            }
        }
        // `fault.description` returns a `String` describing the fault value.
        if self.types.unwrap_distinct(oty) == TypeId::FAULT && name == "description" {
            let sty = self
                .lookup_type_in_scope("String")
                .unwrap_or(TypeId::STRING);
            if let TypedExprKind::Const(ConstVal::Fault(fid)) = obj.kind {
                let desc = if fid > 0 {
                    self.faults
                        .get((fid - 1) as usize)
                        .map(|f| f.description())
                        .unwrap_or_else(|| String::from("<fault>"))
                } else {
                    String::from("<fault>")
                };
                return TypedExpr {
                    kind: TypedExprKind::StringLit(desc.into_bytes()),
                    ty: sty,
                    span,
                };
            }
            return TypedExpr {
                kind: TypedExprKind::Builtin {
                    kind: crate::c3::hir::C3Builtin::FaultDescription,
                    args: alloc::vec![obj],
                },
                ty: sty,
                span,
            };
        }
        // `typeid` compile-time & runtime metadata properties (`.kind`, `.size`, `.sizeof`, `.inner`, `.parent`, `.len`, `.names`).
        if self.types.unwrap_distinct(oty) == TypeId::TYPEID
            && let Some(res) = self.check_typeid_field_prop(&obj, name, span)
        {
            return res;
        }
        // User `@operator(len)` via `.len` (direct or via `inline` ancestor)
        if name == "len" {
            if let Some(fid) = self.find_operator(oty, OperatorKind::Len) {
                return self.build_operator_call(fid, obj, Vec::new(), span);
            }
            if let Some(res) = self.try_inline_len(&obj, span) {
                return res;
            }
        }
        // `.ordinal` of an enum vector is the vector of the lanes' ordinals.
        if name == "ordinal"
            && let Some((elem, _)) = self.types.vector_info(oty)
            && let TypeKind::Enum(ref el) = self.types.get(self.types.unwrap_distinct(elem)).kind
            && !el.is_constset
            && let Some(to) = self.types.vector_with_elem(oty, el.backing)
        {
            return TypedExpr {
                kind: TypedExprKind::Cast {
                    expr: Box::new(obj),
                    from: oty,
                    to,
                },
                ty: to,
                span,
            };
        }
        // Enum associated value / `.ordinal` / `.description` / `.nameof` (including `inline` distinct)
        let inline_unw_oty = self.types.unwrap_inline_distinct(oty);
        if let TypeKind::Enum(ref el) = self.types.get(inline_unw_oty).kind.clone() {
            let enum_obj = if inline_unw_oty == oty {
                obj.clone()
            } else {
                TypedExpr {
                    kind: TypedExprKind::Cast {
                        expr: Box::new(obj.clone()),
                        from: oty,
                        to: inline_unw_oty,
                    },
                    ty: inline_unw_oty,
                    span,
                }
            };
            if name == "ordinal" {
                return TypedExpr {
                    kind: TypedExprKind::Cast {
                        expr: Box::new(enum_obj),
                        from: inline_unw_oty,
                        to: el.backing,
                    },
                    ty: el.backing,
                    span,
                };
            }
            if name == "description" {
                let str_ty = self
                    .lookup_type_in_scope("String")
                    .unwrap_or(TypeId::STRING);
                let items: Vec<ConstVal> = el
                    .variants
                    .iter()
                    .map(|v| ConstVal::String(v.name.as_bytes().to_vec()))
                    .collect();
                let names_slice = self.materialize_const_list_as_slice(&items, str_ty, span);
                let idx_expr = TypedExpr {
                    kind: TypedExprKind::Cast {
                        expr: Box::new(enum_obj),
                        from: inline_unw_oty,
                        to: TypeId::ISZ,
                    },
                    ty: TypeId::ISZ,
                    span,
                };
                return self.check_index_typed(names_slice, idx_expr, false, span);
            }
            if let Some((idx, (_, fty))) = el
                .assoc_fields
                .iter()
                .enumerate()
                .find(|(_, (fnm, _))| fnm == name)
            {
                return TypedExpr {
                    kind: TypedExprKind::EnumAssoc {
                        enum_ty: inline_unw_oty,
                        expr: Box::new(enum_obj),
                        assoc_idx: idx,
                    },
                    ty: *fty,
                    span,
                };
            }
            if el.is_inline_backing {
                let backing_obj = TypedExpr {
                    kind: TypedExprKind::Cast {
                        expr: Box::new(enum_obj),
                        from: inline_unw_oty,
                        to: el.backing,
                    },
                    ty: el.backing,
                    span,
                };
                return self.check_field_typed(backing_obj, name, span);
            }
        }
        // Struct / union / bitstruct field (including inline sub-structs and `inline` distinct)
        self.require_layout(oty);
        if let Some((offset, fty, bitfield)) = self
            .types
            .lookup_field(oty, name)
            .or_else(|| self.types.lookup_field(inline_unw_oty, name))
        {
            let member = self.types.member_index(oty, name);
            return TypedExpr {
                kind: TypedExprKind::Field {
                    base: Box::new(obj),
                    offset,
                    bitfield,
                    member,
                },
                ty: fty,
                span,
            };
        }
        // Swizzle on an `inline` vector member of a struct / distinct type.
        for (inline_off, anc_ty) in self.types.inline_ancestors(oty) {
            if self.types.is_vector(anc_ty) {
                let sub_vec = TypedExpr {
                    kind: TypedExprKind::Field {
                        base: Box::new(obj),
                        offset: inline_off,
                        bitfield: None,
                        member: None,
                    },
                    ty: anc_ty,
                    span,
                };
                return self.check_field_typed(sub_vec, name, span);
            }
        }

        // Forward `.ptr`, `.type`, and optional interface method lookup through `inline` `any`/`interface` fields.
        for (offset, anc_ty) in self.types.inline_ancestors(oty) {
            let is_any_or_iface = anc_ty == TypeId::ANY || self.types.is_interface(anc_ty);
            if !is_any_or_iface {
                continue;
            }
            let matches_iface_prop = name == "ptr"
                || name == "type"
                || self
                    .types
                    .interface_layout(anc_ty)
                    .is_some_and(|il| il.methods.iter().any(|m| m.name == name));
            if matches_iface_prop {
                let sub = TypedExpr {
                    kind: TypedExprKind::Field {
                        base: Box::new(obj),
                        offset,
                        bitfield: None,
                        member: None,
                    },
                    ty: anc_ty,
                    span,
                };
                return self.check_field_typed(sub, name, span);
            }
        }

        if self.in_defined_probe {
            self.ensure_pending_method_registered(oty, name);
            if let Some((fid, _)) = self.find_method_for_type(oty, name) {
                return self.fn_ref_expr(fid, span);
            }
            if self.has_macro_method_for_type(oty, name) {
                return TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: TypeId::INT,
                    span,
                };
            }
        }

        self.err(
            span,
            format!("no field `{name}` on `{}`", self.types.type_name(oty)),
        );
        TypedExpr {
            kind: TypedExprKind::Const(ConstVal::Int(0)),
            ty: TypeId::INT,
            span,
        }
    }

    fn check_typeid_field_prop(
        &mut self,
        obj: &TypedExpr,
        name: &str,
        span: Span,
    ) -> Option<TypedExpr> {
        if let TypedExprKind::Const(ConstVal::Typeid(raw)) = obj.kind
            && let Some(tid) = self.find_type_by_stable_id(raw)
            && let Some(cv) = self.eval_type_prop_const(tid, name)
        {
            if name == "kind" {
                let tk_ty = self
                    .lookup_type_qualified_with_mod("std::core::types", "TypeKind")
                    .map(|(_, t)| t)
                    .unwrap_or(TypeId::INT);
                return Some(TypedExpr {
                    kind: TypedExprKind::Const(cv),
                    ty: tk_ty,
                    span,
                });
            }
            if let ConstVal::List(items) = cv {
                let sty = self
                    .lookup_type_in_scope("String")
                    .unwrap_or(TypeId::STRING);
                return Some(self.materialize_const_list_as_slice(&items, sty, span));
            }
            let mut te = self.typed_expr_from_const_val(cv, span);
            if matches!(name, "min" | "max" | "inf" | "nan") {
                te.ty = match &self.types.get(tid).kind {
                    TypeKind::Enum(e) if !e.is_constset => e.backing,
                    _ => tid,
                };
            } else if matches!(name, "size" | "alignment" | "len" | "elements") {
                te.ty = TypeId::ISZ;
            }
            return Some(te);
        }
        match name {
            "kind" => {
                let tk_ty = self
                    .lookup_type_qualified_with_mod("std::core::types", "TypeKind")
                    .map(|(_, t)| t)
                    .unwrap_or(TypeId::INT);
                Some(TypedExpr {
                    kind: TypedExprKind::Builtin {
                        kind: C3Builtin::TypeidKind,
                        args: alloc::vec![obj.clone()],
                    },
                    ty: tk_ty,
                    span,
                })
            }
            "size" => Some(TypedExpr {
                kind: TypedExprKind::Builtin {
                    kind: C3Builtin::TypeidSize,
                    args: alloc::vec![obj.clone()],
                },
                ty: TypeId::ISZ,
                span,
            }),
            "len" | "elements" => Some(self.wrap_typeid_prop_safety(
                name,
                obj.clone(),
                TypeId::ISZ,
                C3Builtin::TypeidLen,
                span,
            )),
            "alignment" => Some(TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: TypeId::ISZ,
                span,
            }),
            "inner" => Some(self.wrap_typeid_prop_safety(
                name,
                obj.clone(),
                TypeId::TYPEID,
                C3Builtin::TypeidInner,
                span,
            )),
            "parent" | "parentof" => Some(TypedExpr {
                kind: TypedExprKind::Builtin {
                    kind: C3Builtin::TypeidParent,
                    args: alloc::vec![obj.clone()],
                },
                ty: TypeId::TYPEID,
                span,
            }),
            "names" => {
                let sty = self
                    .lookup_type_in_scope("String")
                    .unwrap_or(TypeId::STRING);
                let sl = self.types.make_slice(sty);
                Some(self.wrap_typeid_prop_safety(
                    name,
                    obj.clone(),
                    sl,
                    C3Builtin::TypeidNames,
                    span,
                ))
            }
            _ => None,
        }
    }

    fn operator_index_param_ty(&self, ty: TypeId) -> Option<TypeId> {
        let base = self
            .types
            .unwrap_inline_distinct(self.types.unwrap_optional(ty));
        if matches!(self.types.get(base).kind, TypeKind::Ptr(_)) {
            return None;
        }
        let mut cands = alloc::vec![base];
        for (_, anc) in self.types.inline_ancestors(base) {
            cands.push(self.types.unwrap_inline_distinct(anc));
        }
        for cty in cands {
            for kind in [
                OperatorKind::Index,
                OperatorKind::IndexRef,
                OperatorKind::IndexAssign,
            ] {
                if let Some(fid) = self.find_operator(cty, kind) {
                    return self.fn_sigs[fid.0 as usize].params.get(1).map(|p| p.ty);
                }
            }
        }
        None
    }

    fn check_index(&mut self, base: &Expr, index: &Expr, from_end: bool, span: Span) -> TypedExpr {
        let obj = self.check_lvalue_expr(base);
        self.check_index_with_obj(obj, index, from_end, span)
    }

    fn check_index_with_obj(
        &mut self,
        obj: TypedExpr,
        index: &Expr,
        from_end: bool,
        span: Span,
    ) -> TypedExpr {
        if let Some(items) = untyped_list_items(&obj) {
            return self.index_untyped_list(items.to_vec(), index, from_end, span);
        }
        let idx_hint = self.operator_index_param_ty(obj.ty);
        let sw = core::mem::replace(&mut self.in_write_lhs, 0);
        let saved_ao = core::mem::replace(&mut self.in_addr_of_operand, 0);
        let idx = self.check_expr(index, idx_hint);
        self.in_addr_of_operand = saved_ao;
        self.in_write_lhs = sw;
        if self.types.is_optional(obj.ty) {
            return self.lift_one_opt(obj, span, |this, inner| {
                if this.types.is_optional(idx.ty) {
                    this.lift_one_opt(idx, span, |this2, inner_idx| {
                        this2.check_index_typed(inner, inner_idx, from_end, span)
                    })
                } else {
                    this.check_index_typed(inner, idx, from_end, span)
                }
            });
        }
        if self.types.is_optional(idx.ty) {
            let obj_lid = self.alloc_local(String::from("__opt_idx_base"), obj.ty, false);
            let obj_ref = TypedExpr {
                kind: TypedExprKind::Local(obj_lid),
                ty: obj.ty,
                span,
            };
            let lifted = self.lift_one_opt(idx, span, |this, inner_idx| {
                this.check_index_typed(obj_ref, inner_idx, from_end, span)
            });
            let res_ty = lifted.ty;
            return TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts: alloc::vec![TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: obj_lid,
                            init: Some(obj),
                            zero_init: false,
                        },
                        span,
                    }],
                    value: Some(Box::new(lifted)),
                },
                ty: res_ty,
                span,
            };
        }
        self.check_index_typed(obj, idx, from_end, span)
    }

    fn check_index_typed(
        &mut self,
        obj: TypedExpr,
        idx: TypedExpr,
        from_end: bool,
        span: Span,
    ) -> TypedExpr {
        self.check_index_typed_rec(obj, idx, from_end, span, 0)
    }

    fn check_index_typed_rec(
        &mut self,
        obj: TypedExpr,
        idx: TypedExpr,
        from_end: bool,
        span: Span,
        depth: u32,
    ) -> TypedExpr {
        let oty = obj.ty;

        let coerce_seq_idx = |this: &mut Self, ix: TypedExpr| -> TypedExpr {
            this.coerce_index_expr(ix, TypeId::ISZ, false)
        };

        if let Some(elem) = self.types.slice_elem(oty) {
            let pty = self.types.make_ptr(elem);
            let mut setup = Vec::new();
            let safe_panics = self.safe_mode_panic_enabled();
            let slice_obj = if (from_end || safe_panics)
                && !matches!(obj.kind, TypedExprKind::Local(_) | TypedExprKind::Global(_))
            {
                let (init_s, tmp_ref) = self.alloc_temp_storage("__idx_sl", oty, obj, false, span);
                setup.push(init_s);
                tmp_ref
            } else {
                obj
            };
            let final_idx = if safe_panics {
                let len = TypedExpr {
                    kind: TypedExprKind::SliceLen(Box::new(slice_obj.clone())),
                    ty: TypeId::USZ,
                    span,
                };
                let (chk, checked_idx) = self.build_index_bounds_checks(len, idx, from_end, span);
                setup.extend(chk);
                checked_idx
            } else {
                let idx = coerce_seq_idx(self, idx);
                if from_end {
                    let len = TypedExpr {
                        kind: TypedExprKind::SliceLen(Box::new(slice_obj.clone())),
                        ty: TypeId::ISZ,
                        span,
                    };
                    TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: BinaryOp::Sub,
                            lhs: Box::new(len),
                            rhs: Box::new(idx),
                        },
                        ty: TypeId::ISZ,
                        span,
                    }
                } else {
                    idx
                }
            };
            let ptr = TypedExpr {
                kind: TypedExprKind::SlicePtr(Box::new(slice_obj)),
                ty: pty,
                span,
            };
            let esz = self.types.size_of(elem);
            let indexed = TypedExpr {
                kind: TypedExprKind::Index {
                    base: Box::new(ptr),
                    index: Box::new(final_idx),
                    elem_size: esz,
                    bound: None,
                },
                ty: elem,
                span,
            };
            return if setup.is_empty() {
                indexed
            } else {
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: setup,
                        value: Some(Box::new(indexed)),
                    },
                    ty: elem,
                    span,
                }
            };
        }
        if let Some((elem, len)) = self.types.array_info(oty) {
            if len > 0 {
                let const_idx = match idx.kind {
                    TypedExprKind::Const(ConstVal::Int(n)) => Some(n),
                    TypedExprKind::Const(ConstVal::Uint(u)) => i128::try_from(u).ok(),
                    _ => None,
                };
                if let Some(raw_i) = const_idx {
                    let eff = if from_end {
                        i128::from(len) - raw_i
                    } else {
                        raw_i
                    };
                    if eff < 0 || eff >= i128::from(len) {
                        self.err(span, "index out of bounds");
                    }
                }
            }
            let safe_panics = len > 0 && self.safe_mode_panic_enabled();
            let mut setup = Vec::new();
            let final_idx = if safe_panics {
                let len_e = TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Uint(u128::from(len))),
                    ty: TypeId::USZ,
                    span,
                };
                let (chk, checked_idx) = self.build_index_bounds_checks(len_e, idx, from_end, span);
                setup.extend(chk);
                checked_idx
            } else {
                let idx = coerce_seq_idx(self, idx);
                if from_end {
                    TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: BinaryOp::Sub,
                            lhs: Box::new(TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Int(i128::from(len))),
                                ty: TypeId::ISZ,
                                span,
                            }),
                            rhs: Box::new(idx),
                        },
                        ty: TypeId::ISZ,
                        span,
                    }
                } else {
                    idx
                }
            };
            let pty = self.types.make_ptr(elem);
            let ptr = TypedExpr {
                kind: TypedExprKind::AddrOf(Box::new(obj)),
                ty: pty,
                span,
            };
            let esz = self.types.size_of(elem);
            let indexed = TypedExpr {
                kind: TypedExprKind::Index {
                    base: Box::new(ptr),
                    index: Box::new(final_idx),
                    elem_size: esz,
                    bound: if len == 0 || safe_panics {
                        None
                    } else {
                        Some(len)
                    },
                },
                ty: elem,
                span,
            };
            return if setup.is_empty() {
                indexed
            } else {
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: setup,
                        value: Some(Box::new(indexed)),
                    },
                    ty: elem,
                    span,
                }
            };
        }
        // User `@operator([])` (preferred for rvalues, e.g. `HashMap.get` -> `Value?`)
        // with fallback to `@operator(&[])` when only ref indexing exists.
        // Checked before `ptr_elem` so distinct pointer typedefs (e.g. `DString`) use their overloaded
        // operators, while raw pointers (`T*`) always perform pointer indexing rather than dereferencing
        // into `T`'s subscript operator (e.g. `List{List{int}}.entries[i]`).
        if !matches!(self.types.get(oty).kind, TypeKind::Ptr(_)) {
            if let Some(fid) = self.find_operator(oty, OperatorKind::Index) {
                let (setup, obj_once, final_idx) =
                    self.prepare_operator_index(obj, idx, from_end, span);
                let call = self.build_operator_call(fid, obj_once, alloc::vec![final_idx], span);
                let rty = call.ty;
                return if setup.is_empty() {
                    call
                } else {
                    TypedExpr {
                        kind: TypedExprKind::BlockExpr {
                            stmts: setup,
                            value: Some(Box::new(call)),
                        },
                        ty: rty,
                        span,
                    }
                };
            }
            if let Some(fid) = self.find_operator(oty, OperatorKind::IndexRef) {
                let (setup, obj_once, final_idx) =
                    self.prepare_operator_index(obj, idx, from_end, span);
                let ptr_call =
                    self.build_operator_call(fid, obj_once, alloc::vec![final_idx], span);
                let deref = if self.types.is_optional(ptr_call.ty) {
                    let inner_ptr_ty = self.types.unwrap_optional(ptr_call.ty);
                    let elem = self.types.ptr_elem(inner_ptr_ty).unwrap_or(TypeId::INT);
                    self.lift_one_opt(ptr_call, span, |_this, inner_p| TypedExpr {
                        kind: TypedExprKind::Deref(Box::new(inner_p)),
                        ty: elem,
                        span,
                    })
                } else {
                    let elem = self.types.ptr_elem(ptr_call.ty).unwrap_or(TypeId::INT);
                    TypedExpr {
                        kind: TypedExprKind::Deref(Box::new(ptr_call)),
                        ty: elem,
                        span,
                    }
                };
                let dty = deref.ty;
                return if setup.is_empty() {
                    deref
                } else {
                    TypedExpr {
                        kind: TypedExprKind::BlockExpr {
                            stmts: setup,
                            value: Some(Box::new(deref)),
                        },
                        ty: dty,
                        span,
                    }
                };
            }
        }
        if let Some(elem) = self.types.ptr_elem(oty) {
            let idx = self.coerce_index_expr(idx, TypeId::ISZ, false);
            let esz = self.types.size_of(elem);
            return TypedExpr {
                kind: TypedExprKind::Index {
                    base: Box::new(obj),
                    index: Box::new(idx),
                    elem_size: esz,
                    bound: None,
                },
                ty: elem,
                span,
            };
        }
        // Follow `inline` struct member recursively (`struct Outer { inline Box b; }`).
        if depth < 32
            && let TypeKind::Struct(ref sl) =
                self.types.get(self.types.unwrap_inline_distinct(oty)).kind
            && let Some((f_off, f_ty)) = sl
                .fields
                .iter()
                .find(|f| f.is_inline)
                .map(|f| (f.offset, f.ty))
        {
            let inner_obj = TypedExpr {
                kind: TypedExprKind::Field {
                    base: Box::new(obj),
                    offset: f_off,
                    bitfield: None,
                    member: None,
                },
                ty: f_ty,
                span,
            };
            return self.check_index_typed_rec(inner_obj, idx, from_end, span, depth + 1);
        }
        // Struct with `.entries` (e.g. `List{T}[i]`)
        if let Some((e_off, e_ty, _)) = self.types.lookup_field(oty, "entries")
            && let Some(elem) = self.types.ptr_elem(e_ty)
        {
            let ptr = TypedExpr {
                kind: TypedExprKind::Field {
                    base: Box::new(obj),
                    offset: e_off,
                    bitfield: None,
                    member: None,
                },
                ty: e_ty,
                span,
            };
            let esz = self.types.size_of(elem);
            return TypedExpr {
                kind: TypedExprKind::Index {
                    base: Box::new(ptr),
                    index: Box::new(idx),
                    elem_size: esz,
                    bound: None,
                },
                ty: elem,
                span,
            };
        }
        self.err(
            span,
            format!("cannot index `{}`", self.types.type_name(oty)),
        );
        TypedExpr {
            kind: TypedExprKind::Const(ConstVal::Int(0)),
            ty: TypeId::INT,
            span,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn check_slice(
        &mut self,
        base: &Expr,
        start: Option<&Expr>,
        start_from_end: bool,
        end: Option<&Expr>,
        end_from_end: bool,
        is_len: bool,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let mut init_setup: Vec<TypedStmt> = Vec::new();
        let obj = if let ExprKind::InitList(ref elems) = base.kind {
            let (arr_ty, arr_lit) =
                if let Some(elem_ty) = expected.and_then(|t| self.types.slice_elem(t)) {
                    let arr_ty = self.types.make_array(elem_ty, elems.len() as u64);
                    let arr_lit = self.check_init_list(elems, arr_ty, base.span);
                    (arr_ty, arr_lit)
                } else if elems.iter().all(|e| e.designator.is_none() && !e.is_splat)
                    && !elems.is_empty()
                {
                    // Check each element once so side effects in `elems[0]` are never duplicated.
                    let first = self.check_expr(&elems[0].value, None);
                    let elem_ty = first.ty;
                    let mut checked = Vec::with_capacity(elems.len());
                    checked.push(first);
                    for el in &elems[1..] {
                        let e = self.check_expr(&el.value, Some(elem_ty));
                        checked.push(self.coerce_expr(e, elem_ty));
                    }
                    let arr_ty = self.types.make_array(elem_ty, checked.len() as u64);
                    (
                        arr_ty,
                        TypedExpr {
                            kind: TypedExprKind::ArrayLit(checked),
                            ty: arr_ty,
                            span: base.span,
                        },
                    )
                } else {
                    let elem_ty = elems
                        .first()
                        .map(|e| self.check_expr(&e.value, None).ty)
                        .unwrap_or(TypeId::INT);
                    let arr_ty = self.types.make_array(elem_ty, elems.len() as u64);
                    let arr_lit = self.check_init_list(elems, arr_ty, base.span);
                    (arr_ty, arr_lit)
                };
            let (init_stmt, tmp_ref) =
                self.alloc_temp_storage("__slice_tmp_arr", arr_ty, arr_lit, true, base.span);
            init_setup.push(init_stmt);
            tmp_ref
        } else {
            self.check_lvalue_expr(base)
        };
        if let Some(items) = untyped_list_items(&obj) {
            let total = items.len();
            let items = items.to_vec();
            let bounds = (start, start_from_end, end, end_from_end, is_len);
            return self.slice_untyped_list(items, total, bounds, span);
        }
        if self.types.is_optional(obj.ty) {
            let bspan = base.span;
            let inner_exp = expected.map(|t| self.types.unwrap_optional(t));
            let lifted = self.lift_one_opt(obj, span, |this, inner_obj| {
                this.check_slice_on_obj(
                    inner_obj,
                    bspan,
                    Vec::new(),
                    start,
                    start_from_end,
                    end,
                    end_from_end,
                    is_len,
                    inner_exp,
                    span,
                )
            });
            return if init_setup.is_empty() {
                lifted
            } else {
                let ty = lifted.ty;
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: init_setup,
                        value: Some(Box::new(lifted)),
                    },
                    ty,
                    span,
                }
            };
        }
        self.check_slice_on_obj(
            obj,
            base.span,
            init_setup,
            start,
            start_from_end,
            end,
            end_from_end,
            is_len,
            expected,
            span,
        )
    }

    /// Reports a constant slice bound outside a `total`-element aggregate.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn check_const_slice_bounds(
        &mut self,
        total: i128,
        start: Option<&Expr>,
        start_from_end: bool,
        end: Option<&Expr>,
        end_from_end: bool,
        is_len: bool,
        span: Span,
    ) {
        if total <= 0 {
            return;
        }
        let s_opt: Option<i128> = match start {
            None => Some(0),
            Some(e) => self
                .eval_const_int(e)
                .map(|v| if start_from_end { total - v } else { v }),
        };
        if let Some(s_idx) = s_opt {
            if s_idx < 0 || s_idx > total {
                self.err(
                    span,
                    format!(
                        "Start index out of bounds, was {s_idx}, exceeding max index {}.",
                        total - 1
                    ),
                );
            } else if is_len {
                if let Some(len_v) = end.and_then(|e| self.eval_const_int(e)) {
                    if len_v < 0 {
                        self.err(span, "Negative length is not allowed.");
                    } else if len_v > 0 {
                        let end_idx = s_idx.saturating_add(len_v) - 1;
                        if end_idx >= total {
                            self.err(
                                span,
                                format!(
                                    "End index out of bounds, was {end_idx}, exceeding max index {}.",
                                    total - 1
                                ),
                            );
                        }
                    }
                }
            } else if let Some(ev) = end.and_then(|e| self.eval_const_int(e)) {
                let end_idx = if end_from_end { total - ev } else { ev };
                if end_idx + 1 < s_idx || end_idx < -1 {
                    self.err(span, "End index cannot be less than start index.");
                } else if end_idx >= total {
                    self.err(
                        span,
                        format!(
                            "End index out of bounds, was {end_idx}, exceeding max index {}.",
                            total - 1
                        ),
                    );
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn compute_slice_len(
        &mut self,
        lo: &TypedExpr,
        end: Option<&Expr>,
        is_len: bool,
        end_from_end: bool,
        total_len: TypedExpr,
        has_known_len: bool,
        opt_bounds: &mut Vec<(crate::c3::hir::LocalId, TypeId, TypedExpr)>,
        bound_setup: &mut Vec<TypedStmt>,
        span: Span,
    ) -> TypedExpr {
        if is_len {
            end.map(|ee| {
                let mut e = self.check_expr(ee, Some(TypeId::ISZ));
                if self.types.is_optional(e.ty) {
                    let oty = e.ty;
                    let ity = self.types.unwrap_optional(oty);
                    let olid = self.alloc_local(String::from("__sl_len_opt"), oty, false);
                    opt_bounds.push((olid, oty, e));
                    e = TypedExpr {
                        kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                            kind: TypedExprKind::Local(olid),
                            ty: oty,
                            span: ee.span,
                        })),
                        ty: ity,
                        span: ee.span,
                    };
                }
                if self.safe_mode_panic_enabled() {
                    let (chk, len_usz) = self.build_slice_end_checks(
                        lo,
                        e,
                        end_from_end,
                        true,
                        &total_len,
                        has_known_len,
                        span,
                    );
                    bound_setup.extend(chk);
                    len_usz
                } else if end_from_end {
                    let e_usz = self.coerce_index_expr(e, TypeId::USZ, true);
                    TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: BinaryOp::Sub,
                            lhs: Box::new(total_len.clone()),
                            rhs: Box::new(e_usz),
                        },
                        ty: TypeId::USZ,
                        span,
                    }
                } else {
                    self.coerce_index_expr(e, TypeId::USZ, true)
                }
            })
            .unwrap_or_else(|| TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Uint(0)),
                ty: TypeId::USZ,
                span,
            })
        } else {
            // C3 `arr[lo..hi]` is inclusive on `hi` (`arr[0..2]` => 3 elems; `arr[0..^1]` => `len`).
            match end {
                None => TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: BinaryOp::Sub,
                        lhs: Box::new(total_len),
                        rhs: Box::new(lo.clone()),
                    },
                    ty: TypeId::USZ,
                    span,
                },
                Some(ee) => {
                    let mut e = self.check_expr(ee, Some(TypeId::ISZ));
                    if self.types.is_optional(e.ty) {
                        let oty = e.ty;
                        let ity = self.types.unwrap_optional(oty);
                        let olid = self.alloc_local(String::from("__sl_hi_opt"), oty, false);
                        opt_bounds.push((olid, oty, e));
                        e = TypedExpr {
                            kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                                kind: TypedExprKind::Local(olid),
                                ty: oty,
                                span: ee.span,
                            })),
                            ty: ity,
                            span: ee.span,
                        };
                    }
                    if has_known_len && self.safe_mode_panic_enabled() {
                        let (chk, len_usz) = self.build_slice_end_checks(
                            lo,
                            e,
                            end_from_end,
                            false,
                            &total_len,
                            has_known_len,
                            span,
                        );
                        bound_setup.extend(chk);
                        len_usz
                    } else {
                        let e = self.coerce_index_expr(e, TypeId::USZ, false);
                        let hi_excl = if end_from_end {
                            TypedExpr {
                                kind: TypedExprKind::Binary {
                                    op: BinaryOp::Add,
                                    lhs: Box::new(TypedExpr {
                                        kind: TypedExprKind::Binary {
                                            op: BinaryOp::Sub,
                                            lhs: Box::new(total_len),
                                            rhs: Box::new(e),
                                        },
                                        ty: TypeId::USZ,
                                        span,
                                    }),
                                    rhs: Box::new(TypedExpr {
                                        kind: TypedExprKind::Const(ConstVal::Uint(1)),
                                        ty: TypeId::USZ,
                                        span,
                                    }),
                                },
                                ty: TypeId::USZ,
                                span,
                            }
                        } else {
                            TypedExpr {
                                kind: TypedExprKind::Binary {
                                    op: BinaryOp::Add,
                                    lhs: Box::new(e),
                                    rhs: Box::new(TypedExpr {
                                        kind: TypedExprKind::Const(ConstVal::Uint(1)),
                                        ty: TypeId::USZ,
                                        span,
                                    }),
                                },
                                ty: TypeId::USZ,
                                span,
                            }
                        };
                        TypedExpr {
                            kind: TypedExprKind::Binary {
                                op: BinaryOp::Sub,
                                lhs: Box::new(hi_excl),
                                rhs: Box::new(lo.clone()),
                            },
                            ty: TypeId::USZ,
                            span,
                        }
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn check_slice_on_obj(
        &mut self,
        mut obj: TypedExpr,
        base_span: Span,
        mut init_setup: Vec<TypedStmt>,
        start: Option<&Expr>,
        start_from_end: bool,
        end: Option<&Expr>,
        end_from_end: bool,
        is_len: bool,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        if self.types.slice_elem(obj.ty).is_none()
            && self.types.array_info(obj.ty).is_none()
            && self.types.vector_info(obj.ty).is_none()
            && self.types.ptr_elem(obj.ty).is_none()
        {
            for (inline_off, anc_ty) in self.types.inline_ancestors(obj.ty) {
                if self.types.slice_elem(anc_ty).is_some()
                    || self.types.array_info(anc_ty).is_some()
                    || self.types.vector_info(anc_ty).is_some()
                    || self.types.ptr_elem(anc_ty).is_some()
                {
                    obj = TypedExpr {
                        kind: TypedExprKind::Field {
                            base: Box::new(obj),
                            offset: inline_off,
                            bitfield: None,
                            member: None,
                        },
                        ty: anc_ty,
                        span: base_span,
                    };
                    break;
                }
            }
        }
        let oty = obj.ty;
        let (elem, base_ptr, total_len) = if let Some(elem) = self.types.slice_elem(oty) {
            let slice_obj =
                if matches!(obj.kind, TypedExprKind::Local(_) | TypedExprKind::Global(_)) {
                    obj
                } else {
                    let (init_s, tmp_ref) =
                        self.alloc_temp_storage("__sl_base", oty, obj, false, base_span);
                    init_setup.push(init_s);
                    tmp_ref
                };
            let pty = self.types.make_ptr(elem);
            (
                elem,
                TypedExpr {
                    kind: TypedExprKind::SlicePtr(Box::new(slice_obj.clone())),
                    ty: pty,
                    span,
                },
                TypedExpr {
                    kind: TypedExprKind::SliceLen(Box::new(slice_obj)),
                    ty: TypeId::USZ,
                    span,
                },
            )
        } else if let Some((elem, n)) = self
            .types
            .array_info(oty)
            .or_else(|| self.types.vector_info(oty))
        {
            let arr_lval = match obj.kind {
                TypedExprKind::Local(_)
                | TypedExprKind::Global(_)
                | TypedExprKind::Field { .. }
                | TypedExprKind::Index { .. }
                | TypedExprKind::Deref(_) => obj,
                TypedExprKind::BlockExpr {
                    stmts,
                    value: Some(val),
                } if matches!(
                    val.kind,
                    TypedExprKind::Local(_)
                        | TypedExprKind::Global(_)
                        | TypedExprKind::Field { .. }
                        | TypedExprKind::Index { .. }
                        | TypedExprKind::Deref(_)
                ) =>
                {
                    init_setup.extend(stmts);
                    *val
                }
                _ => {
                    let (init_s, tmp_ref) =
                        self.alloc_temp_storage("__slice_arr_tmp", oty, obj, false, base_span);
                    init_setup.push(init_s);
                    tmp_ref
                }
            };
            let pty = self.types.make_ptr(elem);
            (
                elem,
                TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(arr_lval)),
                    ty: pty,
                    span,
                },
                TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Uint(u128::from(n))),
                    ty: TypeId::USZ,
                    span,
                },
            )
        } else if let Some(elem) = self.types.ptr_elem(oty) {
            (
                elem,
                obj,
                TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Uint(0)),
                    ty: TypeId::USZ,
                    span,
                },
            )
        } else {
            self.err(
                span,
                format!("cannot slice `{}`", self.types.type_name(oty)),
            );
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: TypeId::STRING,
                span,
            };
        };

        let has_known_len = self.types.slice_elem(oty).is_some()
            || self.types.array_info(oty).is_some_and(|(_, n)| n > 0)
            || self.types.vector_info(oty).is_some_and(|(_, n)| n > 0);
        let mut opt_bounds: Vec<(crate::c3::hir::LocalId, TypeId, TypedExpr)> = Vec::new();
        let mut bound_setup: Vec<TypedStmt> = Vec::new();
        let lo = match start {
            None => TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Uint(0)),
                ty: TypeId::USZ,
                span,
            },
            Some(se) => {
                let mut s = self.check_expr(se, Some(TypeId::ISZ));
                if self.types.is_optional(s.ty) {
                    let oty = s.ty;
                    let ity = self.types.unwrap_optional(oty);
                    let olid = self.alloc_local(String::from("__sl_lo_opt"), oty, false);
                    opt_bounds.push((olid, oty, s));
                    s = TypedExpr {
                        kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                            kind: TypedExprKind::Local(olid),
                            ty: oty,
                            span: se.span,
                        })),
                        ty: ity,
                        span: se.span,
                    };
                }
                if has_known_len && self.safe_mode_panic_enabled() {
                    let (chk, lo_usz) = self.build_slice_start_checks(
                        s,
                        start_from_end,
                        total_len.clone(),
                        has_known_len,
                        span,
                    );
                    bound_setup.extend(chk);
                    lo_usz
                } else {
                    let s = self.coerce_index_expr(s, TypeId::USZ, false);
                    if start_from_end {
                        TypedExpr {
                            kind: TypedExprKind::Binary {
                                op: BinaryOp::Sub,
                                lhs: Box::new(total_len.clone()),
                                rhs: Box::new(s),
                            },
                            ty: TypeId::USZ,
                            span,
                        }
                    } else {
                        s
                    }
                }
            }
        };
        // Evaluate non-constant `start` once and before `end` (C3 slice evaluation order).
        let lo = if matches!(lo.kind, TypedExprKind::Const(_) | TypedExprKind::Local(_)) {
            lo
        } else {
            let lo_lid = self.alloc_local(String::from("__sl_lo"), TypeId::USZ, false);
            bound_setup.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: lo_lid,
                    init: Some(lo),
                    zero_init: false,
                },
                span,
            });
            TypedExpr {
                kind: TypedExprKind::Local(lo_lid),
                ty: TypeId::USZ,
                span,
            }
        };
        let slice_len = self.compute_slice_len(
            &lo,
            end,
            is_len,
            end_from_end,
            total_len,
            has_known_len,
            &mut opt_bounds,
            &mut bound_setup,
            span,
        );

        let esz = self.types.size_of(elem).max(1) as u128;
        let byte_off = TypedExpr {
            kind: TypedExprKind::Binary {
                op: BinaryOp::Mul,
                lhs: Box::new(lo),
                rhs: Box::new(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Uint(esz)),
                    ty: TypeId::USZ,
                    span,
                }),
            },
            ty: TypeId::USZ,
            span,
        };
        let pty = self.types.make_ptr(elem);
        let new_ptr = TypedExpr {
            kind: TypedExprKind::Binary {
                op: BinaryOp::Add,
                lhs: Box::new(base_ptr),
                rhs: Box::new(byte_off),
            },
            ty: pty,
            span,
        };
        let slice_ty = if self.types.is_slice(oty) {
            oty
        } else {
            self.types.make_slice(elem)
        };
        let slice_expr = TypedExpr {
            kind: TypedExprKind::SliceMake {
                ptr: Box::new(new_ptr.clone()),
                len: Box::new(slice_len),
            },
            ty: slice_ty,
            span,
        };
        let known_total: Option<i128> = self
            .types
            .array_info(oty)
            .or_else(|| self.types.vector_info(oty))
            .map(|(_, n)| i128::from(n));
        if let Some(total) = known_total {
            self.check_const_slice_bounds(
                total,
                start,
                start_from_end,
                end,
                end_from_end,
                is_len,
                span,
            );
        }
        let const_slice_len: Option<u64> = if is_len {
            end.and_then(|e| self.eval_const_int(e))
                .and_then(|n| u64::try_from(n).ok())
        } else {
            let s_val: Option<i128> = match start {
                None => Some(0),
                Some(e) => self.eval_const_int(e).and_then(|v| {
                    if start_from_end {
                        known_total.map(|n| n - v)
                    } else {
                        Some(v)
                    }
                }),
            };
            let e_val: Option<i128> = match end {
                None => known_total.map(|n| n - 1),
                Some(e) => self.eval_const_int(e).and_then(|v| {
                    if end_from_end {
                        known_total.map(|n| n - v)
                    } else {
                        Some(v)
                    }
                }),
            };
            match (s_val, e_val) {
                (Some(s), Some(e)) if s >= 0 && e >= s => Some((e - s + 1) as u64),
                (Some(s), Some(e)) if s >= 0 && e + 1 == s => Some(0),
                _ => None,
            }
        };
        let mut final_expr = slice_expr;
        if let (Some(clen), Some(exp_raw)) = (const_slice_len, expected) {
            let exp_ty = self.types.unwrap_optional(exp_raw);
            if let Some((ae, alen)) = self.types.array_info(exp_ty)
                && alen == clen
                && self.types.underlying_repr(ae) == self.types.underlying_repr(elem)
            {
                let arr_ptr_ty = self.types.make_ptr(exp_ty);
                let cast_ptr = TypedExpr {
                    kind: TypedExprKind::Cast {
                        expr: Box::new(new_ptr),
                        from: pty,
                        to: arr_ptr_ty,
                    },
                    ty: arr_ptr_ty,
                    span,
                };
                final_expr = TypedExpr {
                    kind: TypedExprKind::Deref(Box::new(cast_ptr)),
                    ty: exp_ty,
                    span,
                };
            } else if let Some((ve, vlen)) = self.types.vector_info(exp_ty)
                && vlen == clen
                && self.types.underlying_repr(ve) == self.types.underlying_repr(elem)
            {
                final_expr = TypedExpr {
                    kind: TypedExprKind::Cast {
                        expr: Box::new(final_expr),
                        from: slice_ty,
                        to: exp_ty,
                    },
                    ty: exp_ty,
                    span,
                };
            }
        }
        let res_ty = final_expr.ty;
        if opt_bounds.is_empty() {
            init_setup.extend(bound_setup);
            if init_setup.is_empty() {
                final_expr
            } else {
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: init_setup,
                        value: Some(Box::new(final_expr)),
                    },
                    ty: res_ty,
                    span,
                }
            }
        } else {
            let res_opt_ty = self.types.make_optional(res_ty);
            let out_lid = self.alloc_local(String::from("__sl_opt_res"), res_opt_ty, false);
            let out_ref = TypedExpr {
                kind: TypedExprKind::Local(out_lid),
                ty: res_opt_ty,
                span,
            };
            let ok_val = if bound_setup.is_empty() {
                final_expr
            } else {
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: bound_setup,
                        value: Some(Box::new(final_expr)),
                    },
                    ty: res_ty,
                    span,
                }
            };
            let mut body_stmt = TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::Assign {
                        lhs: Box::new(out_ref.clone()),
                        rhs: Box::new(TypedExpr {
                            kind: TypedExprKind::OptionalOk(Box::new(ok_val)),
                            ty: res_opt_ty,
                            span,
                        }),
                    },
                    ty: res_opt_ty,
                    span,
                }),
                span,
            };
            for (olid, oty, oexpr) in opt_bounds.into_iter().rev() {
                let br = make_opt_fault_branch(olid, oty, &out_ref, res_opt_ty, body_stmt, span);
                body_stmt = TypedStmt {
                    kind: TypedStmtKind::Block(alloc::vec![
                        TypedStmt {
                            kind: TypedStmtKind::VarInit {
                                local: olid,
                                init: Some(oexpr),
                                zero_init: false,
                            },
                            span,
                        },
                        br,
                    ]),
                    span,
                };
            }
            init_setup.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: out_lid,
                    init: None,
                    zero_init: true,
                },
                span,
            });
            init_setup.push(body_stmt);
            TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts: init_setup,
                    value: Some(Box::new(out_ref)),
                },
                ty: res_opt_ty,
                span,
            }
        }
    }

    /// The indices of the variadic macro arguments `range` selects, all of
    /// them for no range; an invalid range is reported and selects none.
    pub(crate) fn vasplat_range_indices(
        &mut self,
        range: Option<&crate::c3::ast::VasplatRange>,
        span: Span,
    ) -> core::ops::Range<usize> {
        self.vaarg_range(range).unwrap_or_else(|msg| {
            self.err(span, msg);
            0..0
        })
    }

    /// The indices `range` selects, checked as c3c checks them.
    pub(crate) fn vaarg_range(
        &mut self,
        range: Option<&crate::c3::ast::VasplatRange>,
    ) -> Result<core::ops::Range<usize>, String> {
        let Some(count) = self.macro_va_frames.last().map(|f| f.args.len()) else {
            return Err(String::from(
                "'$vaarg' can only be used inside of a macro with untyped vaargs.",
            ));
        };
        let Some(r) = range else {
            return Ok(0..count);
        };
        let start = match r.start.as_deref() {
            None => 0,
            Some(e) => match self.vaarg_bound(e)? {
                v if v > count => {
                    return Err(format!(
                        "Start index exceeds the number of parameters ({count})."
                    ));
                }
                v if r.start_from_end => count - v,
                v => v,
            },
        };
        let Some(e) = r.end.as_deref() else {
            return Ok(start..count);
        };
        let mut end = self.vaarg_bound(e)?;
        if r.end_from_end {
            if end > count {
                return Err(format!(
                    "End index exceeds the number of parameters ({count})."
                ));
            }
            end = count - end;
        }
        let end = if r.is_len {
            start.saturating_add(end)
        } else {
            end.saturating_add(1)
        };
        if end > count {
            return Err(String::from(
                "End index would exceed the number of parameters.",
            ));
        }
        if end < start {
            return Err(String::from("The end index is before the start index."));
        }
        Ok(start..end)
    }

    /// A bound of a `$vaarg` range: a constant integer, not negative.
    fn vaarg_bound(&mut self, e: &Expr) -> Result<usize, String> {
        match self.eval_const_int(e) {
            None => Err(String::from("Expected a constant integer.")),
            Some(v) if v < 0 => Err(String::from("Expected a positive integer.")),
            Some(v) => Ok(usize::try_from(v).unwrap_or(usize::MAX)),
        }
    }

    fn expand_vasplat_args(&mut self, args: &[CallArg]) -> Vec<CallArg> {
        let needs_work = args.iter().any(|a| {
            a.name_expr.is_some()
                || matches!(a.value.kind, ExprKind::CtVasplat(_))
                || (a.is_splat
                    && a.name.is_none()
                    && (matches!(a.value.kind, ExprKind::InitList(_))
                        || matches!(&a.value.kind, ExprKind::Ident(n) if n.starts_with('$'))))
        });
        if !needs_work {
            return args.to_vec();
        }
        let mut out = Vec::with_capacity(args.len());
        for a in args {
            let mut resolved_name = a.name.clone();
            if resolved_name.is_none()
                && let Some(ref ne) = a.name_expr
            {
                if let Some(s) = self.eval_const_str_name(ne) {
                    resolved_name = Some(s);
                } else {
                    self.err(
                        ne.span,
                        "`$eval` argument name must be a compile-time string",
                    );
                }
            }
            if let ExprKind::CtVasplat(ref range) = a.value.kind {
                for idx in self.vasplat_range_indices(range.as_ref(), a.span) {
                    out.push(CallArg {
                        name: None,
                        name_expr: None,
                        value: Expr {
                            kind: ExprKind::CtVaarg(Box::new(Expr {
                                kind: ExprKind::IntLit(idx as u128, IntSuffix::None),
                                span: a.span,
                            })),
                            span: a.span,
                        },
                        is_splat: false,
                        span: a.span,
                        text: String::new(),
                    });
                }
            } else if a.is_splat && resolved_name.is_none() {
                if let ExprKind::InitList(ref elems) = a.value.kind {
                    for el in elems {
                        out.push(CallArg {
                            name: None,
                            name_expr: None,
                            value: el.value.clone(),
                            is_splat: false,
                            span: el.span,
                            text: String::new(),
                        });
                    }
                    continue;
                }
                if let ExprKind::Ident(ref n) = a.value.kind
                    && n.starts_with('$')
                    && let Some(ConstVal::List(ref items)) = self.ct_var_env.get(n).cloned()
                {
                    let len = items.len();
                    for i in 0..len {
                        out.push(CallArg {
                            name: None,
                            name_expr: None,
                            value: Expr {
                                kind: ExprKind::Index {
                                    base: Box::new(a.value.clone()),
                                    index: Box::new(Expr {
                                        kind: ExprKind::IntLit(i as u128, IntSuffix::None),
                                        span: a.span,
                                    }),
                                    from_end: false,
                                },
                                span: a.span,
                            },
                            is_splat: false,
                            span: a.span,
                            text: String::new(),
                        });
                    }
                    continue;
                }
                let mut copy = a.clone();
                copy.name = resolved_name;
                copy.name_expr = None;
                out.push(copy);
            } else {
                let mut copy = a.clone();
                copy.name = resolved_name;
                copy.name_expr = None;
                out.push(copy);
            }
        }
        out
    }

    fn try_expand_runtime_splat(
        &mut self,
        a: &CallArg,
        setup: &mut Vec<TypedStmt>,
    ) -> Option<Vec<TypedExpr>> {
        let sv = self.check_expr(&a.value, None);
        let sv_ty = sv.ty;
        let ut = self.types.unwrap_distinct(sv_ty);
        if let Some((elem_ty, n)) = self
            .types
            .array_info(ut)
            .or_else(|| self.types.vector_info(ut))
        {
            let tmp_lid = self.alloc_local(String::from("__c3_splat_arg"), sv_ty, false);
            setup.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: tmp_lid,
                    init: Some(sv),
                    zero_init: false,
                },
                span: a.span,
            });
            let base_ptr = TypedExpr {
                kind: TypedExprKind::AddrOf(Box::new(TypedExpr {
                    kind: TypedExprKind::Local(tmp_lid),
                    ty: sv_ty,
                    span: a.span,
                })),
                ty: self.types.make_ptr(elem_ty),
                span: a.span,
            };
            let esz = self.types.size_of(elem_ty);
            let mut out = Vec::with_capacity(n as usize);
            for lane in 0..n {
                out.push(TypedExpr {
                    kind: TypedExprKind::Index {
                        base: Box::new(base_ptr.clone()),
                        index: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(i128::from(lane))),
                            ty: TypeId::ISZ,
                            span: a.span,
                        }),
                        elem_size: esz,
                        bound: Some(n),
                    },
                    ty: elem_ty,
                    span: a.span,
                });
            }
            return Some(out);
        }
        if let TypeKind::Struct(sl) = self.types.get(ut).kind.clone()
            && !sl.is_union
        {
            let tmp_lid = self.alloc_local(String::from("__c3_splat_st"), sv_ty, false);
            setup.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: tmp_lid,
                    init: Some(sv),
                    zero_init: false,
                },
                span: a.span,
            });
            let mut out = Vec::with_capacity(sl.fields.len());
            for f in &sl.fields {
                out.push(TypedExpr {
                    kind: TypedExprKind::Field {
                        base: Box::new(TypedExpr {
                            kind: TypedExprKind::Local(tmp_lid),
                            ty: sv_ty,
                            span: a.span,
                        }),
                        offset: f.offset,
                        bitfield: f.bitfield,
                        member: None,
                    },
                    ty: f.ty,
                    span: a.span,
                });
            }
            return Some(out);
        }
        if let Some(elem_ty) = self.types.slice_elem(ut) {
            let const_len = match &sv.kind {
                TypedExprKind::SliceMake { len, .. } => match len.kind {
                    TypedExprKind::Const(ConstVal::Uint(n)) => Some(n as u64),
                    TypedExprKind::Const(ConstVal::Int(n)) if n >= 0 => Some(n as u64),
                    _ => None,
                },
                TypedExprKind::BlockExpr {
                    value: Some(val), ..
                } => match &val.kind {
                    TypedExprKind::SliceMake { len, .. } => match len.kind {
                        TypedExprKind::Const(ConstVal::Uint(n)) => Some(n as u64),
                        TypedExprKind::Const(ConstVal::Int(n)) if n >= 0 => Some(n as u64),
                        _ => None,
                    },
                    _ => None,
                },
                TypedExprKind::Const(ConstVal::GlobalSlice { len, .. }) => Some(*len),
                _ => None,
            };
            if let Some(n) = const_len {
                let tmp_lid = self.alloc_local(String::from("__c3_splat_sl"), sv_ty, false);
                setup.push(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: tmp_lid,
                        init: Some(sv),
                        zero_init: false,
                    },
                    span: a.span,
                });
                let base_ptr = TypedExpr {
                    kind: TypedExprKind::SlicePtr(Box::new(TypedExpr {
                        kind: TypedExprKind::Local(tmp_lid),
                        ty: sv_ty,
                        span: a.span,
                    })),
                    ty: self.types.make_ptr(elem_ty),
                    span: a.span,
                };
                if n > 65_536 {
                    self.err(
                        a.span,
                        "Compile-time splat exceeds maximum compile-time element limit.",
                    );
                    return Some(Vec::new());
                }
                let esz = self.types.size_of(elem_ty);
                let mut out = Vec::with_capacity(n as usize);
                for lane in 0..n {
                    out.push(TypedExpr {
                        kind: TypedExprKind::Index {
                            base: Box::new(base_ptr.clone()),
                            index: Box::new(TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Int(i128::from(lane))),
                                ty: TypeId::ISZ,
                                span: a.span,
                            }),
                            elem_size: esz,
                            bound: Some(n),
                        },
                        ty: elem_ty,
                        span: a.span,
                    });
                }
                return Some(out);
            }
        }
        None
    }

    fn check_ct_concat(
        &mut self,
        lhs: &Expr,
        rhs: &Expr,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        if let Some((ct_ty, cv)) = self.eval_const_ct_concat(lhs, rhs) {
            let explicit = (ct_ty != TypeId::VOID_PTR).then_some(ct_ty);
            let exp = expected.or(explicit);
            return self.materialize_const_val(cv, explicit, exp, span);
        }
        self.err(
            span,
            "`+++` requires compile-time strings, arrays, or lists",
        );
        TypedExpr {
            kind: TypedExprKind::StringLit(Vec::new()),
            ty: TypeId::STRING,
            span,
        }
    }

    fn expand_vasplat_init_elems(&mut self, elems: &[InitElem]) -> Vec<InitElem> {
        if !elems
            .iter()
            .any(|e| matches!(e.value.kind, ExprKind::CtVasplat(_)))
        {
            return elems.to_vec();
        }
        let mut out = Vec::with_capacity(elems.len());
        for el in elems {
            if let ExprKind::CtVasplat(ref range) = el.value.kind {
                for idx in self.vasplat_range_indices(range.as_ref(), el.span) {
                    out.push(InitElem {
                        designator: None,
                        is_splat: false,
                        value: Expr {
                            kind: ExprKind::CtVaarg(Box::new(Expr {
                                kind: ExprKind::IntLit(idx as u128, IntSuffix::None),
                                span: el.span,
                            })),
                            span: el.span,
                        },
                        span: el.span,
                    });
                }
            } else {
                out.push(el.clone());
            }
        }
        out
    }

    fn is_mutable_lvalue(&self, e: &TypedExpr) -> bool {
        match &e.kind {
            TypedExprKind::Local(lid) => !self.local_const_vals.contains_key(lid),
            TypedExprKind::Global(gid) => {
                !self.globals.get(gid.0 as usize).is_some_and(|g| g.is_const)
            }
            TypedExprKind::Deref(_) | TypedExprKind::Index { .. } => true,
            TypedExprKind::Field { base, .. } => self.is_mutable_lvalue(base),
            TypedExprKind::OptionalVal(v) | TypedExprKind::BlockExpr { value: Some(v), .. } => {
                self.is_mutable_lvalue(v)
            }
            _ => false,
        }
    }

    fn check_seq_splat_init(
        &mut self,
        elems: &[InitElem],
        base: TypeId,
        target_ty: TypeId,
        span: Span,
    ) -> TypedExpr {
        let (elem_ty, expected_len, is_slice) = if let Some((e, l)) = self.types.vector_info(base) {
            (e, Some(l), false)
        } else if let Some((e, l)) = self.types.array_info(base) {
            (e, Some(l), false)
        } else if let Some(e) = self.types.slice_elem(base) {
            (e, None, true)
        } else {
            (TypeId::INT, None, false)
        };
        let mut stmts = Vec::new();
        let mut out_vals: Vec<TypedExpr> = Vec::new();
        for el in elems {
            if el.is_splat {
                if let Some((se_opt, items)) = self.const_splat(&el.value) {
                    for item in items {
                        let ch = self.materialize_const_val(item, se_opt, Some(elem_ty), el.span);
                        out_vals.push(self.coerce_expr(ch, elem_ty));
                    }
                    continue;
                }
                let sv = self.check_expr(&el.value, None);
                if let Some((se, slen)) = self
                    .types
                    .vector_info(sv.ty)
                    .or_else(|| self.types.array_info(sv.ty))
                {
                    let sv_ty = sv.ty;
                    let (init_s, tmp_ref) =
                        self.alloc_temp_storage("__splat_seq", sv_ty, sv, false, el.span);
                    stmts.push(init_s);
                    let esz = self.types.size_of(se);
                    let pty = self.types.make_ptr(se);
                    for i in 0..slen {
                        let lane = TypedExpr {
                            kind: TypedExprKind::Index {
                                base: Box::new(TypedExpr {
                                    kind: TypedExprKind::Cast {
                                        expr: Box::new(TypedExpr {
                                            kind: TypedExprKind::AddrOf(Box::new(tmp_ref.clone())),
                                            ty: self.types.make_ptr(sv_ty),
                                            span: el.span,
                                        }),
                                        from: self.types.make_ptr(sv_ty),
                                        to: pty,
                                    },
                                    ty: pty,
                                    span: el.span,
                                }),
                                index: Box::new(TypedExpr {
                                    kind: TypedExprKind::Const(ConstVal::Int(i128::from(i))),
                                    ty: TypeId::ISZ,
                                    span: el.span,
                                }),
                                elem_size: esz,
                                bound: Some(slen),
                            },
                            ty: se,
                            span: el.span,
                        };
                        out_vals.push(self.coerce_expr(lane, elem_ty));
                    }
                } else if let Some(se) = self.types.slice_elem(sv.ty)
                    && let Some(slen) = Self::const_slice_expr_len(&sv)
                {
                    let sv_ty = sv.ty;
                    let (init_s, tmp_ref) =
                        self.alloc_temp_storage("__splat_sl", sv_ty, sv, false, el.span);
                    stmts.push(init_s);
                    let esz = self.types.size_of(se);
                    let pty = self.types.make_ptr(se);
                    for i in 0..slen {
                        let lane = TypedExpr {
                            kind: TypedExprKind::Index {
                                base: Box::new(TypedExpr {
                                    kind: TypedExprKind::SlicePtr(Box::new(tmp_ref.clone())),
                                    ty: pty,
                                    span: el.span,
                                }),
                                index: Box::new(TypedExpr {
                                    kind: TypedExprKind::Const(ConstVal::Int(i128::from(i))),
                                    ty: TypeId::ISZ,
                                    span: el.span,
                                }),
                                elem_size: esz,
                                bound: Some(slen),
                            },
                            ty: se,
                            span: el.span,
                        };
                        out_vals.push(self.coerce_expr(lane, elem_ty));
                    }
                } else if let TypeKind::Struct(sl) = self
                    .types
                    .get(self.types.unwrap_distinct(sv.ty))
                    .kind
                    .clone()
                {
                    let sv_ty = sv.ty;
                    let (init_s, tmp_ref) =
                        self.alloc_temp_storage("__splat_struct", sv_ty, sv, false, el.span);
                    stmts.push(init_s);
                    for f in &sl.fields {
                        let fe = TypedExpr {
                            kind: TypedExprKind::Field {
                                base: Box::new(tmp_ref.clone()),
                                offset: f.offset,
                                bitfield: f.bitfield,
                                member: None,
                            },
                            ty: f.ty,
                            span: el.span,
                        };
                        out_vals.push(self.coerce_expr(fe, elem_ty));
                    }
                } else {
                    if self.types.is_slice(sv.ty) {
                        self.err(
                            el.span,
                            "Only a value with a length known at compile time can be splatted.",
                        );
                    } else {
                        self.err(
                            el.span,
                            format!(
                                "An argument of type '{}' cannot be splatted.",
                                self.types.type_name(sv.ty)
                            ),
                        );
                    }
                }
            } else {
                let ce = self.check_expr(&el.value, Some(elem_ty));
                out_vals.push(self.coerce_expr(ce, elem_ty));
            }
        }
        let target_ty = if expected_len == Some(0) {
            let is_vec = self.types.is_vector(base);
            let n = self.check_inferred_seq_len(out_vals.len() as u64, is_vec, span);
            if is_vec {
                self.types.make_vector(elem_ty, n)
            } else {
                self.types.make_array(elem_ty, n)
            }
        } else {
            target_ty
        };
        if let Some(len) = expected_len.filter(|&len| len > 0) {
            if !elems.is_empty() && (out_vals.len() as u64) != len {
                self.err(
                    span,
                    format!(
                        "Too {} ({}) elements in initializer, expected {len}.",
                        if (out_vals.len() as u64) > len {
                            "many"
                        } else {
                            "few"
                        },
                        out_vals.len()
                    ),
                );
            }
            let zero = self.check_init_list(&[], elem_ty, span);
            while (out_vals.len() as u64) < len {
                out_vals.push(zero.clone());
            }
            out_vals.truncate(len as usize);
        }
        let out_len = out_vals.len() as u64;
        let lit_ty = if is_slice {
            self.types.make_array(elem_ty, out_len)
        } else {
            target_ty
        };
        let arr_lit = TypedExpr {
            kind: TypedExprKind::ArrayLit(out_vals),
            ty: lit_ty,
            span,
        };
        let final_val = if is_slice {
            self.coerce_seq_to_slice(arr_lit, elem_ty, out_len, target_ty, span)
        } else {
            arr_lit
        };
        if stmts.is_empty() {
            final_val
        } else {
            TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts,
                    value: Some(Box::new(final_val)),
                },
                ty: target_ty,
                span,
            }
        }
    }

    /// Extract a single checked return, through any compile-time branches.
    /// A literal needing static storage (such as a slice or an interface)
    /// must keep its initializer, without an intervening result local.
    fn direct_macro_return(
        mut body: &[TypedStmt],
        lid: crate::c3::hir::LocalId,
        label: u32,
    ) -> Option<&TypedExpr> {
        loop {
            let mut live = body
                .iter()
                .filter(|s| !matches!(s.kind, TypedStmtKind::Nop));
            let first = &live.next()?.kind;
            match (first, live.next().map(|s| &s.kind)) {
                (TypedStmtKind::Block(stmts) | TypedStmtKind::FlatBlock(stmts), None) => {
                    body = stmts
                }
                (
                    TypedStmtKind::Expr(TypedExpr {
                        kind: TypedExprKind::Assign { lhs, rhs },
                        ..
                    }),
                    Some(TypedStmtKind::Break(exit)),
                ) if *exit == label
                    && matches!(lhs.kind, TypedExprKind::Local(id) if id == lid)
                    && live.next().is_none() =>
                {
                    return Some(rhs);
                }
                _ => return None,
            }
        }
    }

    fn wrap_macro_return_block(
        &self,
        exit_label: u32,
        result_local: Option<crate::c3::hir::LocalId>,
        mut macro_body: Vec<TypedStmt>,
        ty: TypeId,
        span: Span,
    ) -> TypedExpr {
        if let Some(res_lid) = result_local {
            super::stmt::patch_macro_ret_stmts(&mut macro_body, res_lid, ty, &self.types);
            if (self.in_global_init || self.in_const_init)
                && let Some(ret) = Self::direct_macro_return(&macro_body, res_lid, exit_label)
                && ret.ty == ty
            {
                return ret.clone();
            }
        }
        let mut out_stmts = Vec::new();
        if let Some(res_lid) = result_local {
            out_stmts.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: res_lid,
                    init: None,
                    zero_init: true,
                },
                span,
            });
        }
        out_stmts.push(TypedStmt {
            kind: TypedStmtKind::If {
                label_id: Some(exit_label),
                cond: TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Bool(true)),
                    ty: TypeId::BOOL,
                    span,
                },
                then_br: Box::new(TypedStmt {
                    kind: TypedStmtKind::Block(macro_body),
                    span,
                }),
                else_br: None,
            },
            span,
        });
        let value = result_local.map(|lid| {
            Box::new(TypedExpr {
                kind: TypedExprKind::Local(lid),
                ty,
                span,
            })
        });
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: out_stmts,
                value,
            },
            ty,
            span,
        }
    }

    fn try_check_struct_pos_splat_init(
        &mut self,
        elems: &[InitElem],
        struct_fields: &[crate::c3::types::FieldLayout],
        base: TypeId,
        target_ty: TypeId,
        span: Span,
    ) -> Option<TypedExpr> {
        let mut stmts = Vec::new();
        let mut out_fields = Vec::new();
        let mut field_idx = 0usize;
        for (ei, el) in elems.iter().enumerate() {
            if el.is_splat {
                let sv = self.check_expr(&el.value, None);
                if ei == 0 && (sv.ty == target_ty || self.types.unwrap_distinct(sv.ty) == base) {
                    return None;
                }
                if let Some((se, slen)) = self
                    .types
                    .vector_info(sv.ty)
                    .or_else(|| self.types.array_info(sv.ty))
                {
                    let sv_ty = sv.ty;
                    let (init_s, tmp_ref) =
                        self.alloc_temp_storage("__splat_seq", sv_ty, sv, false, el.span);
                    stmts.push(init_s);
                    let esz = self.types.size_of(se);
                    let pty = self.types.make_ptr(se);
                    for i in 0..slen {
                        if let Some(f) = struct_fields.get(field_idx) {
                            let lane = TypedExpr {
                                kind: TypedExprKind::Index {
                                    base: Box::new(TypedExpr {
                                        kind: TypedExprKind::Cast {
                                            expr: Box::new(TypedExpr {
                                                kind: TypedExprKind::AddrOf(Box::new(
                                                    tmp_ref.clone(),
                                                )),
                                                ty: self.types.make_ptr(sv_ty),
                                                span: el.span,
                                            }),
                                            from: self.types.make_ptr(sv_ty),
                                            to: pty,
                                        },
                                        ty: pty,
                                        span: el.span,
                                    }),
                                    index: Box::new(TypedExpr {
                                        kind: TypedExprKind::Const(ConstVal::Int(i128::from(i))),
                                        ty: TypeId::ISZ,
                                        span: el.span,
                                    }),
                                    elem_size: esz,
                                    bound: Some(slen),
                                },
                                ty: se,
                                span: el.span,
                            };
                            let coerced = self.coerce_expr(lane, f.ty);
                            out_fields.push(FieldInit::new(f.offset, f.bitfield, coerced));
                            field_idx += 1;
                        }
                    }
                } else if let Some(f) = struct_fields.get(field_idx) {
                    let coerced = self.coerce_expr(sv, f.ty);
                    out_fields.push(FieldInit::new(f.offset, f.bitfield, coerced));
                    field_idx += 1;
                }
            } else if let Some(f) = struct_fields.get(field_idx) {
                let ce = self.check_expr(&el.value, Some(f.ty));
                let coerced = self.coerce_expr(ce, f.ty);
                out_fields.push(FieldInit::new(f.offset, f.bitfield, coerced));
                field_idx += 1;
            }
        }
        let slit = TypedExpr {
            kind: TypedExprKind::StructLit { fields: out_fields },
            ty: target_ty,
            span,
        };
        Some(if stmts.is_empty() {
            slit
        } else {
            TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts,
                    value: Some(Box::new(slit)),
                },
                ty: target_ty,
                span,
            }
        })
    }

    fn const_slice_expr_len(expr: &TypedExpr) -> Option<u64> {
        match &expr.kind {
            TypedExprKind::Const(ConstVal::GlobalSlice { len, .. }) => Some(*len),
            TypedExprKind::SliceMake { len, .. } => match len.kind {
                TypedExprKind::Const(ConstVal::Uint(n)) => u64::try_from(n).ok(),
                TypedExprKind::Const(ConstVal::Int(n)) if n >= 0 => u64::try_from(n).ok(),
                _ => None,
            },
            TypedExprKind::BlockExpr {
                value: Some(inner), ..
            } => Self::const_slice_expr_len(inner),
            TypedExprKind::Cast { expr: inner, .. } => Self::const_slice_expr_len(inner),
            _ => None,
        }
    }

    fn check_bitfield_const_overflow(
        &mut self,
        expr: &TypedExpr,
        fty: TypeId,
        width: u32,
        span: Span,
    ) {
        if width == 0 || width >= 128 {
            return;
        }
        let raw_opt = match expr.kind {
            TypedExprKind::Const(ConstVal::Int(n)) => Some(n),
            TypedExprKind::Const(ConstVal::Uint(u)) => i128::try_from(u).ok(),
            _ => None,
        };
        let Some(val) = raw_opt else {
            return;
        };
        let u = self.types.underlying_repr(fty);
        let in_range = if self.types.is_bool(u) {
            val == 0 || val == 1
        } else if let Some((_, signed)) = self.types.int_info(u) {
            if signed {
                let min = -(1i128 << (width - 1));
                let max = (1i128 << (width - 1)) - 1;
                val >= min && val <= max
            } else {
                let max = (1i128 << width) - 1;
                val >= 0 && val <= max
            }
        } else {
            true
        };
        if !in_range {
            self.err(
                span,
                format!("constant `{val}` overflows {width}-bit field"),
            );
        }
    }

    fn lift_opt_struct_init(
        &mut self,
        fields: Vec<MemberInit>,
        target_ty: TypeId,
        span: Span,
    ) -> TypedExpr {
        let out_ty = self.types.make_optional(target_ty);
        let res_lid = self.alloc_local(String::from("__opt_init_res"), out_ty, false);
        let val_lid = self.alloc_local(String::from("__opt_init_val"), target_ty, false);
        let exit_lbl = self.alloc_label();
        let val_ref = TypedExpr {
            kind: TypedExprKind::Local(val_lid),
            ty: target_ty,
            span,
        };
        let res_ref = TypedExpr {
            kind: TypedExprKind::Local(res_lid),
            ty: out_ty,
            span,
        };
        let mut inner = Vec::new();
        for (off, bf, fty, ce, _) in fields {
            let fspan = ce.span;
            let rhs = if self.types.is_optional(ce.ty) && !self.types.is_optional(fty) {
                let ce_ty = ce.ty;
                let inner_ce_ty = self.types.unwrap_optional(ce_ty);
                let tmp_lid = self.alloc_local(String::from("__opt_fld"), ce_ty, false);
                let tmp_ref = TypedExpr {
                    kind: TypedExprKind::Local(tmp_lid),
                    ty: ce_ty,
                    span: fspan,
                };
                let fault_lid = self.alloc_local(String::from("__opt_fld_f"), TypeId::FAULT, false);
                let fault_ref = TypedExpr {
                    kind: TypedExprKind::Local(fault_lid),
                    ty: TypeId::FAULT,
                    span: fspan,
                };
                inner.push(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: tmp_lid,
                        init: Some(ce),
                        zero_init: false,
                    },
                    span: fspan,
                });
                inner.push(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: fault_lid,
                        init: Some(TypedExpr {
                            kind: TypedExprKind::OptionalFault(Box::new(tmp_ref.clone())),
                            ty: TypeId::FAULT,
                            span: fspan,
                        }),
                        zero_init: false,
                    },
                    span: fspan,
                });
                inner.push(TypedStmt {
                    kind: TypedStmtKind::If {
                        label_id: None,
                        cond: TypedExpr {
                            kind: TypedExprKind::Binary {
                                op: BinaryOp::Ne,
                                lhs: Box::new(fault_ref.clone()),
                                rhs: Box::new(TypedExpr {
                                    kind: TypedExprKind::Const(ConstVal::Uint(0)),
                                    ty: TypeId::FAULT,
                                    span: fspan,
                                }),
                            },
                            ty: TypeId::BOOL,
                            span: fspan,
                        },
                        then_br: Box::new(TypedStmt {
                            kind: TypedStmtKind::Block(alloc::vec![
                                TypedStmt {
                                    kind: TypedStmtKind::Expr(TypedExpr {
                                        kind: TypedExprKind::Assign {
                                            lhs: Box::new(res_ref.clone()),
                                            rhs: Box::new(TypedExpr {
                                                kind: TypedExprKind::OptionalErr(Box::new(
                                                    fault_ref
                                                )),
                                                ty: out_ty,
                                                span: fspan,
                                            }),
                                        },
                                        ty: out_ty,
                                        span: fspan,
                                    }),
                                    span: fspan,
                                },
                                TypedStmt {
                                    kind: TypedStmtKind::BreakCatch(exit_lbl),
                                    span: fspan,
                                },
                            ]),
                            span: fspan,
                        }),
                        else_br: None,
                    },
                    span: fspan,
                });
                let unwrapped = TypedExpr {
                    kind: TypedExprKind::OptionalVal(Box::new(tmp_ref)),
                    ty: inner_ce_ty,
                    span: fspan,
                };
                self.coerce_expr(unwrapped, fty)
            } else {
                self.coerce_expr(ce, fty)
            };
            let lhs = TypedExpr {
                kind: TypedExprKind::Field {
                    base: Box::new(val_ref.clone()),
                    offset: off,
                    bitfield: bf,
                    member: None,
                },
                ty: fty,
                span: fspan,
            };
            inner.push(TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::Assign {
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    },
                    ty: fty,
                    span: fspan,
                }),
                span: fspan,
            });
        }
        inner.push(TypedStmt {
            kind: TypedStmtKind::Expr(TypedExpr {
                kind: TypedExprKind::Assign {
                    lhs: Box::new(res_ref.clone()),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::OptionalOk(Box::new(val_ref)),
                        ty: out_ty,
                        span,
                    }),
                },
                ty: out_ty,
                span,
            }),
            span,
        });
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: alloc::vec![
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: res_lid,
                            init: None,
                            zero_init: true,
                        },
                        span,
                    },
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: val_lid,
                            init: None,
                            zero_init: true,
                        },
                        span,
                    },
                    TypedStmt {
                        kind: TypedStmtKind::If {
                            label_id: Some(exit_lbl),
                            cond: TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Bool(true)),
                                ty: TypeId::BOOL,
                                span,
                            },
                            then_br: Box::new(TypedStmt {
                                kind: TypedStmtKind::Block(inner),
                                span,
                            }),
                            else_br: None,
                        },
                        span,
                    },
                ],
                value: Some(Box::new(res_ref)),
            },
            ty: out_ty,
            span,
        }
    }

    fn lift_opt_seq_init(
        &mut self,
        elems: Vec<TypedExpr>,
        elem: TypeId,
        len: u64,
        target_ty: TypeId,
        span: Span,
    ) -> TypedExpr {
        let out_ty = self.types.make_optional(target_ty);
        let res_lid = self.alloc_local(String::from("__opt_seq_res"), out_ty, false);
        let val_lid = self.alloc_local(String::from("__opt_seq_val"), target_ty, false);
        let exit_lbl = self.alloc_label();
        let val_ref = TypedExpr {
            kind: TypedExprKind::Local(val_lid),
            ty: target_ty,
            span,
        };
        let res_ref = TypedExpr {
            kind: TypedExprKind::Local(res_lid),
            ty: out_ty,
            span,
        };
        let esz = self.types.size_of(elem);
        let pty = self.types.make_ptr(elem);
        let val_ptr_ty = self.types.make_ptr(target_ty);
        let mut inner = Vec::new();
        for (idx, ce) in elems.into_iter().enumerate() {
            let espan = ce.span;
            let rhs = if self.types.is_optional(ce.ty) && !self.types.is_optional(elem) {
                let ce_ty = ce.ty;
                let inner_ce_ty = self.types.unwrap_optional(ce_ty);
                let tmp_lid = self.alloc_local(String::from("__opt_el"), ce_ty, false);
                let tmp_ref = TypedExpr {
                    kind: TypedExprKind::Local(tmp_lid),
                    ty: ce_ty,
                    span: espan,
                };
                let fault_lid = self.alloc_local(String::from("__opt_el_f"), TypeId::FAULT, false);
                let fault_ref = TypedExpr {
                    kind: TypedExprKind::Local(fault_lid),
                    ty: TypeId::FAULT,
                    span: espan,
                };
                inner.push(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: tmp_lid,
                        init: Some(ce),
                        zero_init: false,
                    },
                    span: espan,
                });
                inner.push(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: fault_lid,
                        init: Some(TypedExpr {
                            kind: TypedExprKind::OptionalFault(Box::new(tmp_ref.clone())),
                            ty: TypeId::FAULT,
                            span: espan,
                        }),
                        zero_init: false,
                    },
                    span: espan,
                });
                inner.push(TypedStmt {
                    kind: TypedStmtKind::If {
                        label_id: None,
                        cond: TypedExpr {
                            kind: TypedExprKind::Binary {
                                op: BinaryOp::Ne,
                                lhs: Box::new(fault_ref.clone()),
                                rhs: Box::new(TypedExpr {
                                    kind: TypedExprKind::Const(ConstVal::Uint(0)),
                                    ty: TypeId::FAULT,
                                    span: espan,
                                }),
                            },
                            ty: TypeId::BOOL,
                            span: espan,
                        },
                        then_br: Box::new(TypedStmt {
                            kind: TypedStmtKind::Block(alloc::vec![
                                TypedStmt {
                                    kind: TypedStmtKind::Expr(TypedExpr {
                                        kind: TypedExprKind::Assign {
                                            lhs: Box::new(res_ref.clone()),
                                            rhs: Box::new(TypedExpr {
                                                kind: TypedExprKind::OptionalErr(Box::new(
                                                    fault_ref
                                                )),
                                                ty: out_ty,
                                                span: espan,
                                            }),
                                        },
                                        ty: out_ty,
                                        span: espan,
                                    }),
                                    span: espan,
                                },
                                TypedStmt {
                                    kind: TypedStmtKind::BreakCatch(exit_lbl),
                                    span: espan,
                                },
                            ]),
                            span: espan,
                        }),
                        else_br: None,
                    },
                    span: espan,
                });
                let unwrapped = TypedExpr {
                    kind: TypedExprKind::OptionalVal(Box::new(tmp_ref)),
                    ty: inner_ce_ty,
                    span: espan,
                };
                self.coerce_expr(unwrapped, elem)
            } else {
                self.coerce_expr(ce, elem)
            };
            let lhs = TypedExpr {
                kind: TypedExprKind::Index {
                    base: Box::new(TypedExpr {
                        kind: TypedExprKind::Cast {
                            expr: Box::new(TypedExpr {
                                kind: TypedExprKind::AddrOf(Box::new(val_ref.clone())),
                                ty: val_ptr_ty,
                                span: espan,
                            }),
                            from: val_ptr_ty,
                            to: pty,
                        },
                        ty: pty,
                        span: espan,
                    }),
                    index: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(idx as i128)),
                        ty: TypeId::ISZ,
                        span: espan,
                    }),
                    elem_size: esz,
                    bound: if len > 0 { Some(len) } else { None },
                },
                ty: elem,
                span: espan,
            };
            inner.push(TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::Assign {
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    },
                    ty: elem,
                    span: espan,
                }),
                span: espan,
            });
        }
        inner.push(TypedStmt {
            kind: TypedStmtKind::Expr(TypedExpr {
                kind: TypedExprKind::Assign {
                    lhs: Box::new(res_ref.clone()),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::OptionalOk(Box::new(val_ref)),
                        ty: out_ty,
                        span,
                    }),
                },
                ty: out_ty,
                span,
            }),
            span,
        });
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: alloc::vec![
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: res_lid,
                            init: None,
                            zero_init: true,
                        },
                        span,
                    },
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: val_lid,
                            init: None,
                            zero_init: true,
                        },
                        span,
                    },
                    TypedStmt {
                        kind: TypedStmtKind::If {
                            label_id: Some(exit_lbl),
                            cond: TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Bool(true)),
                                ty: TypeId::BOOL,
                                span,
                            },
                            then_br: Box::new(TypedStmt {
                                kind: TypedStmtKind::Block(inner),
                                span,
                            }),
                            else_br: None,
                        },
                        span,
                    },
                ],
                value: Some(Box::new(res_ref)),
            },
            ty: out_ty,
            span,
        }
    }

    /// The inferred-length `ty` with the length of the list `elems`: one
    /// past its largest index after designators and splats.
    pub(super) fn init_list_len_type(
        &mut self,
        ty: TypeId,
        elems: &[InitElem],
        span: Span,
    ) -> Option<TypeId> {
        if elems.iter().any(|e| e.is_splat) {
            return Some(ty);
        }
        let (elem, is_vec) = match self.types.get(ty).kind {
            TypeKind::Array { elem, len: 0 } => (elem, false),
            TypeKind::Vector { elem, len: 0 } => (elem, true),
            _ => return Some(ty),
        };
        let n = self.infer_init_elems_len(elems)?;
        let n = self.check_inferred_seq_len(n, is_vec, span);
        Some(if is_vec {
            self.types.make_vector(elem, n)
        } else {
            self.types.make_array(elem, n)
        })
    }

    pub(crate) fn check_init_list(
        &mut self,
        elems: &[InitElem],
        target_ty: TypeId,
        span: Span,
    ) -> TypedExpr {
        if self.types.is_optional(target_ty) {
            let inner_ty = self.types.unwrap_optional(target_ty);
            let inner_val = self.check_init_list(elems, inner_ty, span);
            let target_ty = self.inferred_len_type(target_ty, &inner_val, span);
            if self.types.is_optional(inner_val.ty) {
                return self.coerce_expr(inner_val, target_ty);
            }
            return TypedExpr {
                kind: TypedExprKind::OptionalOk(Box::new(inner_val)),
                ty: target_ty,
                span,
            };
        }
        let expanded = self.expand_vasplat_init_elems(elems);
        let elems = expanded.as_slice();
        let Some(target_ty) = self.init_list_len_type(target_ty, elems, span) else {
            return TypedExpr {
                kind: TypedExprKind::ArrayLit(Vec::new()),
                ty: target_ty,
                span,
            };
        };
        self.validate_init_list_designators(elems, target_ty);
        let base = self.types.unwrap_distinct(target_ty);
        if elems.iter().any(|e| e.is_splat) {
            // Positional sequence splat `{ ...vec3, scalar }` for vectors, arrays, slices,
            // or structs whose sole/inline field is a vector/array (e.g. `QuaternionNumber`).
            let is_seq_target = self.types.vector_info(base).is_some()
                || self.types.array_info(base).is_some()
                || self.types.slice_elem(base).is_some();
            if is_seq_target {
                return self.check_seq_splat_init(elems, base, target_ty, span);
            }
            if let TypeKind::Struct(ref s) = self.types.get(base).kind.clone()
                && elems.iter().all(|e| e.designator.is_none())
            {
                if let Some(first_f) = s.fields.first()
                    && (self.types.vector_info(first_f.ty).is_some()
                        || self.types.array_info(first_f.ty).is_some())
                    && (s.fields.len() == 1 || first_f.is_inline)
                {
                    let inner_init = self.check_seq_splat_init(elems, first_f.ty, first_f.ty, span);
                    return TypedExpr {
                        kind: TypedExprKind::StructLit {
                            fields: alloc::vec![FieldInit::new(
                                first_f.offset,
                                first_f.bitfield,
                                inner_init
                            )],
                        },
                        ty: target_ty,
                        span,
                    };
                }
                if let Some(res) =
                    self.try_check_struct_pos_splat_init(elems, &s.fields, base, target_ty, span)
                {
                    return res;
                }
            }
            let lid = self.alloc_local(String::from("__c3_splat_init"), target_ty, false);
            let mut stmts = alloc::vec![TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: lid,
                    init: None,
                    zero_init: true,
                },
                span,
            }];
            let base_lval = TypedExpr {
                kind: TypedExprKind::Local(lid),
                ty: target_ty,
                span,
            };
            for el in elems {
                if el.is_splat {
                    let sv = self.check_expr(&el.value, Some(target_ty));
                    if sv.ty != target_ty
                        && self.types.unwrap_distinct(sv.ty) != base
                        && let Some(off) = self.types.inline_substruct_offset(base, sv.ty)
                    {
                        let sv_ty = sv.ty;
                        let lhs = TypedExpr {
                            kind: TypedExprKind::Field {
                                base: Box::new(base_lval.clone()),
                                offset: off,
                                bitfield: None,
                                member: None,
                            },
                            ty: sv_ty,
                            span: el.span,
                        };
                        stmts.push(TypedStmt {
                            kind: TypedStmtKind::Expr(TypedExpr {
                                kind: TypedExprKind::Assign {
                                    lhs: Box::new(lhs),
                                    rhs: Box::new(sv),
                                },
                                ty: sv_ty,
                                span: el.span,
                            }),
                            span: el.span,
                        });
                    } else {
                        let sv = self.coerce_expr(sv, target_ty);
                        stmts.push(TypedStmt {
                            kind: TypedStmtKind::Expr(TypedExpr {
                                kind: TypedExprKind::Assign {
                                    lhs: Box::new(base_lval.clone()),
                                    rhs: Box::new(sv),
                                },
                                ty: target_ty,
                                span: el.span,
                            }),
                            span: el.span,
                        });
                    }
                } else if let Some(ref des) = el.designator {
                    for (off, fty, bf, _) in self.resolve_designator_paths(base, des) {
                        let ce = self.check_expr(&el.value, Some(fty));
                        let coerced = self.coerce_expr(ce, fty);
                        let lhs = TypedExpr {
                            kind: TypedExprKind::Field {
                                base: Box::new(base_lval.clone()),
                                offset: off,
                                bitfield: bf,
                                member: None,
                            },
                            ty: fty,
                            span: el.span,
                        };
                        stmts.push(TypedStmt {
                            kind: TypedStmtKind::Expr(TypedExpr {
                                kind: TypedExprKind::Assign {
                                    lhs: Box::new(lhs),
                                    rhs: Box::new(coerced),
                                },
                                ty: fty,
                                span: el.span,
                            }),
                            span: el.span,
                        });
                    }
                }
            }
            return TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts,
                    value: Some(Box::new(base_lval)),
                },
                ty: target_ty,
                span,
            };
        }
        match self.types.get(base).kind.clone() {
            TypeKind::Struct(s) => {
                if !s.is_union
                    && !elems.is_empty()
                    && elems.iter().all(|e| e.designator.is_none() && !e.is_splat)
                {
                    let needed = self
                        .struct_direct_members
                        .get(&base)
                        .map_or(s.fields.len(), Vec::len);
                    if elems.len() < needed {
                        self.err(
                            elems.last().map_or(span, |e| e.span),
                            "Too few elements in initializer, there should be elements after this one.",
                        );
                    }
                }
                let mut raw_fields = Vec::new();
                let mut has_opt = false;
                let mut next_idx = 0usize;
                for el in elems {
                    if let Some(ref des) = el.designator {
                        let targets = self.resolve_designator_paths(base, des);
                        if targets.is_empty() {
                            self.err(el.span, "invalid field designator");
                        } else {
                            for (off, fty, bf, picks) in targets {
                                let ce = self.check_expr(&el.value, Some(fty));
                                if let Some(binfo) = bf {
                                    self.check_bitfield_const_overflow(
                                        &ce,
                                        fty,
                                        binfo.bit_width,
                                        el.span,
                                    );
                                }
                                if self.types.is_optional(ce.ty) && !self.types.is_optional(fty) {
                                    has_opt = true;
                                }
                                raw_fields.push((off, bf, fty, ce, picks));
                            }
                        }
                    } else {
                        let f = s.fields.get(next_idx);
                        next_idx += 1;
                        if let Some(f) = f {
                            let ce = self.check_expr(&el.value, Some(f.ty));
                            if let Some(binfo) = f.bitfield {
                                self.check_bitfield_const_overflow(
                                    &ce,
                                    f.ty,
                                    binfo.bit_width,
                                    el.span,
                                );
                            }
                            if self.types.is_optional(ce.ty) && !self.types.is_optional(f.ty) {
                                has_opt = true;
                            }
                            let mut picks = Vec::new();
                            self.union_picks(base, &f.name, 0, true, &mut picks);
                            raw_fields.push((f.offset, f.bitfield, f.ty, ce, picks));
                        }
                    }
                }
                if has_opt {
                    return self.lift_opt_struct_init(raw_fields, target_ty, span);
                }
                let fields = raw_fields
                    .into_iter()
                    .map(|(off, bf, fty, ce, picks)| FieldInit {
                        unions: picks.into(),
                        ..FieldInit::new(off, bf, self.coerce_expr(ce, fty))
                    })
                    .collect();
                TypedExpr {
                    kind: TypedExprKind::StructLit { fields },
                    ty: target_ty,
                    span,
                }
            }
            TypeKind::Bitstruct(b) => {
                if !elems.is_empty()
                    && elems.iter().all(|e| e.designator.is_none() && !e.is_splat)
                    && elems.len() < b.fields.len()
                {
                    self.err(
                        elems.last().map_or(span, |e| e.span),
                        "Too few elements in initializer, there should be elements after this one.",
                    );
                }
                let mut fields = Vec::new();
                let mut next_idx = 0usize;
                for el in elems {
                    let fl = match &el.designator {
                        Some(Designator::Field(fname)) => {
                            if let Some((_, fty, lo, w)) = b.fields.iter().find(|f| &f.0 == fname) {
                                Some((*fty, *lo, *w))
                            } else {
                                self.err(el.span, format!("unknown bitstruct field `{fname}`"));
                                None
                            }
                        }
                        Some(Designator::FieldEval(fe)) => {
                            if let Some(fname) = self.eval_const_str_name(fe) {
                                if let Some((_, fty, lo, w)) =
                                    b.fields.iter().find(|f| f.0 == fname)
                                {
                                    Some((*fty, *lo, *w))
                                } else {
                                    self.err(el.span, format!("unknown bitstruct field `{fname}`"));
                                    None
                                }
                            } else {
                                self.err(
                                    fe.span,
                                    "`$eval` designator must be a compile-time string",
                                );
                                None
                            }
                        }
                        None => {
                            let f = b.fields.get(next_idx);
                            next_idx += 1;
                            f.map(|(_, fty, lo, w)| (*fty, *lo, *w))
                        }
                        _ => None,
                    };
                    if let Some((fty, lo, w)) = fl {
                        let ce = self.check_expr(&el.value, Some(fty));
                        self.check_bitfield_const_overflow(&ce, fty, w, el.span);
                        let coerced = self.coerce_expr(ce, fty);
                        let bf = crate::c3::types::BitFieldInfo {
                            backing: b.backing,
                            bit_lo: lo,
                            bit_width: w,
                            is_bigendian: b.is_bigendian,
                        };
                        fields.push(FieldInit::new(0, Some(bf), coerced));
                    }
                }
                TypedExpr {
                    kind: TypedExprKind::StructLit { fields },
                    ty: target_ty,
                    span,
                }
            }
            TypeKind::Array { elem, len } | TypeKind::Vector { elem, len } => {
                if elems.iter().any(|e| e.designator.is_some()) {
                    self.check_designated_seq_init(elems, base, elem, len, target_ty, span)
                } else {
                    if !elems.is_empty() && len > 0 && (elems.len() as u64) != len {
                        self.err(
                            elems[0].span,
                            format!(
                                "Too {} ({}) elements in initializer, expected {len}.",
                                if (elems.len() as u64) > len {
                                    "many"
                                } else {
                                    "few"
                                },
                                elems.len()
                            ),
                        );
                    }
                    let mut raw_vals = Vec::with_capacity(elems.len());
                    let mut has_opt = false;
                    for el in elems {
                        let ce = self.check_expr(&el.value, Some(elem));
                        if self.types.is_optional(ce.ty) && !self.types.is_optional(elem) {
                            has_opt = true;
                        }
                        raw_vals.push(ce);
                    }
                    if has_opt {
                        return self.lift_opt_seq_init(raw_vals, elem, len, target_ty, span);
                    }
                    let vals = raw_vals
                        .into_iter()
                        .map(|ce| self.coerce_expr(ce, elem))
                        .collect();
                    TypedExpr {
                        kind: TypedExprKind::ArrayLit(vals),
                        ty: target_ty,
                        span,
                    }
                }
            }
            TypeKind::Slice(elem) => {
                if elems.is_empty() {
                    let pty = self.types.make_ptr(elem);
                    return TypedExpr {
                        kind: TypedExprKind::SliceMake {
                            ptr: Box::new(TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Null),
                                ty: pty,
                                span,
                            }),
                            len: Box::new(TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Uint(0)),
                                ty: TypeId::USZ,
                                span,
                            }),
                        },
                        ty: target_ty,
                        span,
                    };
                }
                let Some(len) = self.infer_init_elems_len(elems) else {
                    return self.check_init_list(&[], target_ty, span);
                };
                let arr_ty = self.types.make_array(elem, len);
                let arr_lit = self.check_init_list(elems, arr_ty, span);
                if self.types.is_optional(arr_lit.ty) {
                    return self.lift_one_opt(arr_lit, span, |this, inner_arr| {
                        let (init, arr_ref) =
                            this.alloc_temp_storage("__slice_lit", arr_ty, inner_arr, true, span);
                        let pty = this.types.make_ptr(elem);
                        let slice_expr = TypedExpr {
                            kind: TypedExprKind::SliceMake {
                                ptr: Box::new(TypedExpr {
                                    kind: TypedExprKind::AddrOf(Box::new(arr_ref)),
                                    ty: pty,
                                    span,
                                }),
                                len: Box::new(TypedExpr {
                                    kind: TypedExprKind::Const(ConstVal::Uint(u128::from(len))),
                                    ty: TypeId::USZ,
                                    span,
                                }),
                            },
                            ty: target_ty,
                            span,
                        };
                        TypedExpr {
                            kind: TypedExprKind::BlockExpr {
                                stmts: alloc::vec![init],
                                value: Some(Box::new(slice_expr)),
                            },
                            ty: target_ty,
                            span,
                        }
                    });
                }
                if let Some(slice) = self.const_slice_literal(&arr_lit, len, target_ty) {
                    return slice;
                }
                let (init, arr_ref) =
                    self.alloc_temp_storage("__slice_lit", arr_ty, arr_lit, true, span);
                let pty = self.types.make_ptr(elem);
                let slice_expr = TypedExpr {
                    kind: TypedExprKind::SliceMake {
                        ptr: Box::new(TypedExpr {
                            kind: TypedExprKind::AddrOf(Box::new(arr_ref)),
                            ty: pty,
                            span,
                        }),
                        len: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Uint(u128::from(len))),
                            ty: TypeId::USZ,
                            span,
                        }),
                    },
                    ty: target_ty,
                    span,
                };
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: alloc::vec![init],
                        value: Some(Box::new(slice_expr)),
                    },
                    ty: target_ty,
                    span,
                }
            }
            _ => {
                if let Some(first) = elems.first() {
                    let ce = self.check_expr(&first.value, Some(target_ty));
                    self.coerce_expr(ce, target_ty)
                } else {
                    TypedExpr {
                        kind: TypedExprKind::Const(self.zero_const(target_ty)),
                        ty: target_ty,
                        span,
                    }
                }
            }
        }
    }

    fn check_vector_lit(
        &mut self,
        elems: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let expected_elem = expected.and_then(|t| self.types.array_info(t).map(|(e, _)| e));
        let mut vals = Vec::new();
        let mut elem_ty = expected_elem.unwrap_or(TypeId::INT);
        for (i, e) in elems.iter().enumerate() {
            let ce = self.check_expr(e, if i == 0 { expected_elem } else { Some(elem_ty) });
            if i == 0 && expected_elem.is_none() {
                elem_ty = ce.ty;
            }
            vals.push(self.coerce_expr(ce, elem_ty));
        }
        let vty = self.types.make_vector(elem_ty, vals.len().max(1) as u64);
        TypedExpr {
            kind: TypedExprKind::ArrayLit(vals),
            ty: vty,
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

    pub(crate) fn materialize_const_val(
        &mut self,
        cv: ConstVal,
        explicit_ty: Option<TypeId>,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        if let Some(t) = explicit_ty.filter(|&t| self.types.is_optional(t))
            && !matches!(cv, ConstVal::Fault(_))
        {
            let inner = self.types.unwrap_optional(t);
            let value = self.materialize_const_val(cv, Some(inner), Some(inner), span);
            return TypedExpr {
                kind: TypedExprKind::OptionalOk(Box::new(value)),
                ty: t,
                span,
            };
        }
        match cv {
            ConstVal::String(bytes) => {
                if let Some(pt) = explicit_ty.or(expected).filter(|&t| {
                    matches!(
                        self.types.get(self.types.unwrap_distinct(t)).kind,
                        TypeKind::Ptr(e) if e == TypeId::CHAR
                    )
                }) {
                    return TypedExpr {
                        kind: TypedExprKind::CStringLit(bytes),
                        ty: pt,
                        span,
                    };
                }
                let sty = explicit_ty
                    .filter(|&t| {
                        t != TypeId::STRING && self.types.unwrap_distinct(t) == TypeId::STRING
                    })
                    .or_else(|| {
                        expected.filter(|&t| {
                            t != TypeId::STRING && self.types.unwrap_distinct(t) == TypeId::STRING
                        })
                    })
                    .or_else(|| self.lookup_type_in_scope("String"))
                    .unwrap_or(TypeId::STRING);
                TypedExpr {
                    kind: TypedExprKind::StringLit(bytes),
                    ty: sty,
                    span,
                }
            }
            ConstVal::Bytes(bytes) => {
                let arr_ty = explicit_ty
                    .or_else(|| {
                        expected.filter(|&t| {
                            !self.types.is_slice(t)
                                && !self.types.is_ptr(t)
                                && t != TypeId::ANY
                                && !self.types.is_interface(t)
                        })
                    })
                    .filter(|&t| self.types.size_of(t) as usize == bytes.len())
                    .unwrap_or_else(|| self.types.make_array(TypeId::CHAR, bytes.len() as u64));
                if let v @ ConstVal::Int(_) | v @ ConstVal::Uint(_) =
                    self.bytes_as_backing(ConstVal::Bytes(bytes.clone()), arr_ty)
                {
                    let kind = TypedExprKind::Const(v);
                    return TypedExpr {
                        kind,
                        ty: arr_ty,
                        span,
                    };
                }
                if self.types.is_aggregate(arr_ty)
                    && !self.types.is_slice(arr_ty)
                    && !self.types.is_int128(arr_ty)
                {
                    let gid = self.alloc_static_const_global(
                        arr_ty,
                        crate::c3::hir::GlobalInit::Bytes(bytes),
                    );
                    return TypedExpr {
                        kind: TypedExprKind::Global(gid),
                        ty: arr_ty,
                        span,
                    };
                }
                TypedExpr {
                    kind: TypedExprKind::BytesLit(bytes),
                    ty: arr_ty,
                    span,
                }
            }
            ConstVal::Fn(fid_raw) => {
                let mut e = self.fn_ref_expr(FnId(fid_raw), span);
                if let Some(et) = explicit_ty
                    && matches!(self.types.get(et).kind, TypeKind::Distinct { .. })
                {
                    e.ty = et;
                }
                e
            }
            ConstVal::GlobalAddr { gid, offset: 0 } => {
                let pty = explicit_ty
                    .unwrap_or_else(|| self.types.make_ptr(self.globals[gid as usize].ty));
                TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::GlobalAddr { gid, offset: 0 }),
                    ty: pty,
                    span,
                }
            }
            ConstVal::GlobalValue { gid, offset: 0, ty } => TypedExpr {
                kind: TypedExprKind::Global(GlobalId(gid)),
                ty: explicit_ty.unwrap_or(ty),
                span,
            },
            v @ ConstVal::GlobalValue { ty, .. } => TypedExpr {
                kind: TypedExprKind::Const(v),
                ty: explicit_ty.unwrap_or(ty),
                span,
            },
            ConstVal::List(items) => {
                self.materialize_const_list(items, explicit_ty, expected, span)
            }
            other => {
                let ty = explicit_ty.unwrap_or_else(|| self.const_default_type(&other));
                TypedExpr {
                    kind: TypedExprKind::Const(other),
                    ty,
                    span,
                }
            }
        }
    }

    pub(crate) fn materialize_const_list(
        &mut self,
        items: Vec<ConstVal>,
        explicit_ty: Option<TypeId>,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let target_opt = explicit_ty.or(expected);
        if items
            .iter()
            .any(|item| matches!(item, ConstVal::Member { .. }))
        {
            self.err(
                span,
                "Reflection references cannot initialize a run-time list.",
            );
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Null),
                ty: target_opt.unwrap_or(TypeId::CT_UNTYPED_LIST),
                span,
            };
        }
        if let Some(exp) = target_opt {
            let exp_inner = self.types.unwrap_optional(exp);
            let ut = self.types.unwrap_distinct(exp_inner);
            let item_explicit_from_parent = explicit_ty.is_some();
            let built: Option<TypedExpr> = if let TypeKind::Bitstruct(b) =
                self.types.get(ut).kind.clone()
            {
                let mut fields = Vec::new();
                for (idx, item) in items.iter().cloned().enumerate() {
                    if let Some((_, fty, lo, w)) = b.fields.get(idx) {
                        let ce = self.materialize_const_val(item, None, Some(*fty), span);
                        let coerced = self.coerce_expr(ce, *fty);
                        let bf = crate::c3::types::BitFieldInfo {
                            backing: b.backing,
                            bit_lo: *lo,
                            bit_width: *w,
                            is_bigendian: b.is_bigendian,
                        };
                        fields.push(FieldInit::new(0, Some(bf), coerced));
                    }
                }
                Some(TypedExpr {
                    kind: TypedExprKind::StructLit { fields },
                    ty: ut,
                    span,
                })
            } else if let Some((elem_ty, arr_len)) = self
                .types
                .array_info(ut)
                .or_else(|| self.types.vector_info(ut))
            {
                if !items.is_empty() && arr_len > 0 && (items.len() as u64) != arr_len {
                    self.err(
                        span,
                        format!(
                            "Too {} ({}) elements in initializer, expected {arr_len}.",
                            if (items.len() as u64) > arr_len {
                                "many"
                            } else {
                                "few"
                            },
                            items.len()
                        ),
                    );
                }
                let item_exp = item_explicit_from_parent.then_some(elem_ty);
                let mut elems = Vec::with_capacity(items.len().max(arr_len as usize));
                for item in &items {
                    let e = self.materialize_const_val(item.clone(), item_exp, Some(elem_ty), span);
                    elems.push(self.coerce_expr(e, elem_ty));
                }
                if arr_len > 0 && (elems.len() as u64) < arr_len {
                    let zero_cv = self.ct_zero_elem(elem_ty);
                    while (elems.len() as u64) < arr_len {
                        let e = self.materialize_const_val(
                            zero_cv.clone(),
                            item_exp,
                            Some(elem_ty),
                            span,
                        );
                        elems.push(self.coerce_expr(e, elem_ty));
                    }
                }
                let actual_ty = if self.types.is_vector(ut) {
                    self.types.make_vector(elem_ty, elems.len() as u64)
                } else {
                    self.types.make_array(elem_ty, elems.len() as u64)
                };
                Some(TypedExpr {
                    kind: TypedExprKind::ArrayLit(elems),
                    ty: actual_ty,
                    span,
                })
            } else if let Some(elem_ty) = self.types.slice_elem(ut) {
                let gid = self.alloc_const_slice_backing(&items, elem_ty, span);
                Some(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::GlobalSlice {
                        gid: gid.0,
                        len: items.len() as u64,
                    }),
                    ty: ut,
                    span,
                })
            } else if let TypeKind::Struct(s) = self.types.get(ut).kind.clone() {
                let mut flat_items = Vec::with_capacity(s.fields.len());
                if let Some(dm) = self.struct_direct_members.get(&ut).cloned()
                    && items.len() == dm.len()
                {
                    for (item, m) in items.iter().cloned().zip(dm.iter()) {
                        if m.is_anonymous
                            && let ConstVal::List(sub) = item
                        {
                            flat_items.extend(sub);
                        } else {
                            flat_items.push(item);
                        }
                    }
                } else {
                    flat_items = items.clone();
                }
                let mut fields = Vec::new();
                for (idx, item) in flat_items.into_iter().enumerate() {
                    if let Some(f) = s.fields.get(idx) {
                        let ce = self.materialize_const_val(item, None, Some(f.ty), span);
                        let coerced = self.coerce_expr(ce, f.ty);
                        fields.push(FieldInit::new(f.offset, f.bitfield, coerced));
                    }
                }
                Some(TypedExpr {
                    kind: TypedExprKind::StructLit { fields },
                    ty: ut,
                    span,
                })
            } else if let Some(elem_ty) = self.types.ptr_elem(ut)
                && elem_ty != TypeId::VOID
            {
                let mut elems = Vec::with_capacity(items.len());
                for item in &items {
                    let e = self.materialize_const_val(item.clone(), None, Some(elem_ty), span);
                    elems.push(self.coerce_expr(e, elem_ty));
                }
                let arr_ty = self.types.make_array(elem_ty, elems.len() as u64);
                let arr = TypedExpr {
                    kind: TypedExprKind::ArrayLit(elems),
                    ty: arr_ty,
                    span,
                };
                let (init_stmt, storage_ref) =
                    self.alloc_temp_storage("__c3_ct_ptr", arr_ty, arr, false, span);
                let pty = self.types.make_ptr(elem_ty);
                Some(TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: alloc::vec![init_stmt],
                        value: Some(Box::new(TypedExpr {
                            kind: TypedExprKind::AddrOf(Box::new(storage_ref)),
                            ty: pty,
                            span,
                        })),
                    },
                    ty: pty,
                    span,
                })
            } else {
                None
            };
            if let Some(mut res) = built {
                if exp_inner != res.ty && !self.is_inferred_len(exp_inner) {
                    let from = res.ty;
                    res = TypedExpr {
                        kind: TypedExprKind::Cast {
                            expr: Box::new(res),
                            from,
                            to: exp_inner,
                        },
                        ty: exp_inner,
                        span,
                    };
                }
                if let Some(expected_final) = expected.filter(|&t| !self.is_inferred_len(t)) {
                    return self.coerce_expr(res, expected_final);
                }
                return res;
            }
        }
        if let Some(first) = items.first() {
            let mut elem_ty = self.const_default_type(first);
            for item in &items[1..] {
                let it_ty = self.const_default_type(item);
                if it_ty != elem_ty
                    && (self.types.is_int(elem_ty) || self.types.is_float(elem_ty))
                    && (self.types.is_int(it_ty) || self.types.is_float(it_ty))
                {
                    elem_ty = self.common_arith_type(elem_ty, it_ty);
                }
            }
            let mut elems = Vec::with_capacity(items.len());
            for item in items {
                let e = self.materialize_const_val(item, None, Some(elem_ty), span);
                elems.push(self.coerce_expr(e, elem_ty));
            }
            let arr_ty = self.types.make_array(elem_ty, elems.len() as u64);
            TypedExpr {
                kind: TypedExprKind::ArrayLit(elems),
                ty: arr_ty,
                span,
            }
        } else {
            let empty_ty = self.types.make_slice(TypeId::VOID);
            TypedExpr {
                kind: TypedExprKind::SliceMake {
                    ptr: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Null),
                        ty: TypeId::VOID_PTR,
                        span,
                    }),
                    len: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Uint(0)),
                        ty: TypeId::USZ,
                        span,
                    }),
                },
                ty: empty_ty,
                span,
            }
        }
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
        let (exp_ret, exp_params) = expected
            .and_then(|t| {
                let unw = self.types.unwrap_distinct(self.types.unwrap_optional(t));
                match &self.types.get(unw).kind {
                    TypeKind::FnPtr { ret, params, .. } => Some((*ret, params.clone())),
                    _ => None,
                }
            })
            .unwrap_or((TypeId::VOID, Vec::new()));

        let mut fn_params = Vec::new();
        let mut param_tys = Vec::new();
        for (i, p) in params.iter().enumerate() {
            let pty =
                p.ty.as_ref()
                    .map(|t| self.resolve_type(t))
                    .or_else(|| exp_params.get(i).copied())
                    .unwrap_or(TypeId::INT);
            param_tys.push(pty);
            fn_params.push(super::FnParamSig {
                name: p.name.clone(),
                ty: pty,
                default: None,
                vararg_elem: None,
                is_vararg_untyped: false,
                inout_mode: crate::c3::ast::ParamInOutMode::Any,
            });
        }
        let ret_ty = ret.map(|t| self.resolve_type(t)).unwrap_or(exp_ret);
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

    fn try_inline_len(&mut self, obj: &TypedExpr, span: Span) -> Option<TypedExpr> {
        for (offset, anc_ty) in self.types.inline_ancestors(obj.ty) {
            if let Some((_, len)) = self
                .types
                .array_info(anc_ty)
                .or_else(|| self.types.vector_info(anc_ty))
            {
                return Some(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(i128::from(len))),
                    ty: TypeId::ISZ,
                    span,
                });
            }
            let field = TypedExpr {
                kind: TypedExprKind::Field {
                    base: Box::new(obj.clone()),
                    offset,
                    bitfield: None,
                    member: None,
                },
                ty: anc_ty,
                span,
            };
            if self.types.is_slice(anc_ty) {
                return Some(TypedExpr {
                    kind: TypedExprKind::SliceLen(Box::new(field)),
                    ty: TypeId::ISZ,
                    span,
                });
            }
            if let Some(fid) = self.find_operator(anc_ty, OperatorKind::Len) {
                return Some(self.build_operator_call(fid, field, Vec::new(), span));
            }
        }
        None
    }

    fn check_lengthof(&mut self, sub: &Expr, span: Span) -> TypedExpr {
        if let ExprKind::InitList(elems) = &sub.kind
            && elems.iter().all(|e| e.designator.is_none() && !e.is_splat)
        {
            for el in elems {
                let _ = self.check_expr(&el.value, None);
            }
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(elems.len() as i128)),
                ty: TypeId::ISZ,
                span,
            };
        }
        let e = self.check_expr(sub, None);
        if let Some(fid) = self.find_operator(e.ty, OperatorKind::Len) {
            return self.build_operator_call(fid, e, Vec::new(), span);
        }
        if self.types.is_slice(e.ty) {
            return TypedExpr {
                kind: TypedExprKind::SliceLen(Box::new(e)),
                ty: TypeId::ISZ,
                span,
            };
        }
        if let Some((_, len)) = self
            .types
            .array_info(e.ty)
            .or_else(|| self.types.vector_info(e.ty))
        {
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(i128::from(len))),
                ty: TypeId::ISZ,
                span,
            };
        }
        self.err(
            span,
            format!(
                "'{}' does not support lengthof()",
                self.types.type_name(e.ty)
            ),
        );
        TypedExpr {
            kind: TypedExprKind::Const(ConstVal::Uint(0)),
            ty: TypeId::USZ,
            span,
        }
    }

    pub(crate) fn find_operator(&self, ty: TypeId, kind: OperatorKind) -> Option<FnId> {
        self.find_operator_matching(ty, kind, None, false)
    }

    pub(crate) fn find_operator_matching(
        &self,
        ty: TypeId,
        kind: OperatorKind,
        rhs_ty: Option<TypeId>,
        symmetric: bool,
    ) -> Option<FnId> {
        let map = if symmetric {
            &self.symmetric_ops
        } else {
            &self.operators
        };
        let mut cands = alloc::vec![ty];
        if let Some(d) = self.types.ptr_elem(ty) {
            cands.push(d);
        }
        let u = self.types.unwrap_distinct(ty);
        if u != ty {
            cands.push(u);
        }
        // Pass 1: exact RHS type match (or first match when rhs_ty is None).
        for &c in &cands {
            if let Some(fids) = map.get(&(c, kind)) {
                let Some(rty) = rhs_ty else {
                    return fids.first().copied();
                };
                for &fid in fids {
                    if let Some(p1) = self.fn_sigs[fid.0 as usize].params.get(1)
                        && (p1.ty == rty || self.types.unwrap_inline_distinct(rty) == p1.ty)
                    {
                        return Some(fid);
                    }
                }
            }
        }
        // Pass 2: implicitly convertible RHS type match.
        if let Some(rty) = rhs_ty {
            for &c in &cands {
                if let Some(fids) = map.get(&(c, kind)) {
                    for &fid in fids {
                        if let Some(p1) = self.fn_sigs[fid.0 as usize].params.get(1)
                            && self.can_implicitly_convert(rty, p1.ty)
                        {
                            return Some(fid);
                        }
                    }
                }
            }
        }
        None
    }

    pub(crate) fn build_operator_call(
        &mut self,
        fid: FnId,
        recv: TypedExpr,
        extra: Vec<TypedExpr>,
        span: Span,
    ) -> TypedExpr {
        let sig = self.fn_sigs[fid.0 as usize].clone();
        let mut args = Vec::with_capacity(1 + extra.len());
        if let Some(p0) = sig.params.first() {
            let adapted = if self.types.ptr_elem(p0.ty).is_some_and(|e| e == recv.ty)
                || (matches!(self.types.get(p0.ty).kind, TypeKind::Ptr(_))
                    && !matches!(self.types.get(recv.ty).kind, TypeKind::Ptr(_)))
            {
                TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(recv)),
                    ty: p0.ty,
                    span,
                }
            } else if self.types.ptr_elem(recv.ty).is_some_and(|e| e == p0.ty)
                || (!matches!(self.types.get(p0.ty).kind, TypeKind::Ptr(_))
                    && matches!(self.types.get(recv.ty).kind, TypeKind::Ptr(_)))
            {
                TypedExpr {
                    kind: TypedExprKind::Deref(Box::new(recv)),
                    ty: p0.ty,
                    span,
                }
            } else {
                self.coerce_expr(recv, p0.ty)
            };
            args.push(adapted);
        }
        for (i, e) in extra.into_iter().enumerate() {
            let coerced = if let Some(p) = sig.params.get(i + 1) {
                self.coerce_expr(e, p.ty)
            } else {
                e
            };
            args.push(coerced);
        }
        TypedExpr {
            kind: TypedExprKind::Call {
                callee: if sig.is_extern {
                    Callee::Extern(fid)
                } else {
                    Callee::Direct(fid)
                },
                args,
            },
            ty: sig.ret,
            span,
        }
    }

    fn try_unary_operator(
        &mut self,
        kind: OperatorKind,
        expr: TypedExpr,
        span: Span,
    ) -> Option<TypedExpr> {
        let fid = self.find_operator(expr.ty, kind)?;
        Some(self.build_operator_call(fid, expr, Vec::new(), span))
    }

    fn try_binary_operator(
        &mut self,
        op: BinaryOp,
        lhs: &TypedExpr,
        rhs: &TypedExpr,
        span: Span,
    ) -> Option<TypedExpr> {
        let kind = match op {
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
            BinaryOp::Lt | BinaryOp::Gt | BinaryOp::Le | BinaryOp::Ge => {
                // C3 derives `<`, `>`, `<=`, `>=` from `@operator(<)`.
                let (a, b, negate) = match op {
                    BinaryOp::Lt => (lhs, rhs, false),
                    BinaryOp::Gt => (rhs, lhs, false),
                    BinaryOp::Le => (rhs, lhs, true),
                    BinaryOp::Ge => (lhs, rhs, true),
                    _ => unreachable!(),
                };
                let lt_call = if let Some(fid) =
                    self.find_operator_matching(a.ty, OperatorKind::Lt, Some(b.ty), false)
                {
                    self.check_ambiguous_operator_candidates(
                        a.ty,
                        OperatorKind::Lt,
                        b.ty,
                        false,
                        span,
                    );
                    Some(self.build_operator_call(fid, a.clone(), alloc::vec![b.clone()], span))
                } else {
                    self.find_operator_matching(b.ty, OperatorKind::Lt, Some(a.ty), true)
                        .map(|fid| {
                            self.check_ambiguous_operator_candidates(
                                b.ty,
                                OperatorKind::Lt,
                                a.ty,
                                true,
                                span,
                            );
                            self.build_operator_call(fid, b.clone(), alloc::vec![a.clone()], span)
                        })
                };
                if let Some(lt) = lt_call {
                    let lt_bool = self.coerce_to_bool(lt);
                    return Some(if negate {
                        TypedExpr {
                            kind: TypedExprKind::Unary {
                                op: TypedUnaryOp::LogNot,
                                expr: Box::new(lt_bool),
                            },
                            ty: TypeId::BOOL,
                            span,
                        }
                    } else {
                        lt_bool
                    });
                }
                return None;
            }
            _ => return None,
        };
        if let Some(fid) = self.find_operator_matching(lhs.ty, kind, Some(rhs.ty), false) {
            self.check_ambiguous_operator_candidates(lhs.ty, kind, rhs.ty, false, span);
            return Some(self.build_operator_call(
                fid,
                lhs.clone(),
                alloc::vec![rhs.clone()],
                span,
            ));
        }
        if let Some(fid) = self.find_operator_matching(rhs.ty, kind, Some(lhs.ty), true) {
            self.check_ambiguous_operator_candidates(rhs.ty, kind, lhs.ty, true, span);
            return Some(self.build_operator_call(
                fid,
                rhs.clone(),
                alloc::vec![lhs.clone()],
                span,
            ));
        }
        // Synthesize `!=` from `@operator(==)` or `@operator_s(==)` if `!=` is not overloaded.
        if kind == OperatorKind::Ne {
            if let Some(fid) =
                self.find_operator_matching(lhs.ty, OperatorKind::Eq, Some(rhs.ty), false)
            {
                self.check_ambiguous_operator_candidates(
                    lhs.ty,
                    OperatorKind::Eq,
                    rhs.ty,
                    false,
                    span,
                );
                let eq = self.build_operator_call(fid, lhs.clone(), alloc::vec![rhs.clone()], span);
                let eq_bool = self.coerce_to_bool(eq);
                return Some(TypedExpr {
                    kind: TypedExprKind::Unary {
                        op: TypedUnaryOp::LogNot,
                        expr: Box::new(eq_bool),
                    },
                    ty: TypeId::BOOL,
                    span,
                });
            }
            if let Some(fid) =
                self.find_operator_matching(rhs.ty, OperatorKind::Eq, Some(lhs.ty), true)
            {
                let eq = self.build_operator_call(fid, rhs.clone(), alloc::vec![lhs.clone()], span);
                let eq_bool = self.coerce_to_bool(eq);
                return Some(TypedExpr {
                    kind: TypedExprKind::Unary {
                        op: TypedUnaryOp::LogNot,
                        expr: Box::new(eq_bool),
                    },
                    ty: TypeId::BOOL,
                    span,
                });
            }
        }
        None
    }

    fn resolve_fn_callee(&mut self, callee: &Expr, span: Span) -> Option<FnId> {
        self.resolve_fn_callee_rec(callee, span, 0)
    }

    fn resolve_fn_callee_rec(&mut self, callee: &Expr, span: Span, depth: u32) -> Option<FnId> {
        if depth as usize > self.path_aliases {
            return None;
        }
        match &callee.kind {
            ExprKind::Ident(name) => {
                if self.lookup_scope(name).is_some() {
                    return None;
                }
                if let Some(m) = self.modules.get(&self.cur_mod) {
                    let eff_unit = self.eff_unit_idx();
                    if let Some(&fid) = m.local_fns.get(&(eff_unit, name.clone())) {
                        return Some(fid);
                    }
                    if let Some(&fid) = m.fns.get(name)
                        && self.is_item_accessible(&self.cur_mod, name)
                    {
                        return Some(fid);
                    }
                }
                if let Some((alias_mod, alias_path, alias_gargs)) =
                    self.lookup_fn_alias_in_scope(name)
                {
                    let fake = if alias_path.len() == 1 && alias_gargs.is_empty() {
                        Expr {
                            kind: ExprKind::Ident(alias_path[0].clone()),
                            span,
                        }
                    } else {
                        Expr {
                            kind: ExprKind::Path {
                                segments: alias_path,
                                generic_args: alias_gargs,
                            },
                            span,
                        }
                    };
                    let saved_mod = core::mem::replace(&mut self.cur_mod, alias_mod);
                    let res = self.resolve_fn_callee_rec(&fake, span, depth + 1);
                    self.cur_mod = saved_mod;
                    if let Some(fid) = res {
                        return Some(fid);
                    }
                }
                if let Some((owner, fid)) = self.lookup_fn_in_scope_with_mod(name) {
                    self.check_visibility(&owner, name, span);
                    return Some(fid);
                }
                if let Some((alias_mod, alias_expr)) = self.lookup_expr_alias_in_scope(name) {
                    let saved_mod = core::mem::replace(&mut self.cur_mod, alias_mod);
                    let res = self.resolve_expr_alias_fn_callee(&alias_expr, span, depth + 1);
                    self.cur_mod = saved_mod;
                    return res;
                }
                None
            }
            ExprKind::Path {
                segments,
                generic_args,
            } => {
                if segments.len() == 1 && !generic_args.is_empty() {
                    let name = &segments[0];
                    if let Some((owner_mod, item_name)) = self.find_generic_item_in_scope(name) {
                        if let Some(inst) = self.instantiate_generic_item(
                            &owner_mod,
                            &item_name,
                            generic_args,
                            span,
                        ) {
                            return self
                                .modules
                                .get(&inst)
                                .and_then(|m| m.fns.get(&item_name))
                                .copied();
                        }
                        if self.generic_templates.contains_key(&owner_mod)
                            && let Some(inst) = self.instantiate_generic_module_for_symbol(
                                &owner_mod,
                                Some(&item_name),
                                generic_args,
                                span,
                            )
                            && let Some(&fid) =
                                self.modules.get(&inst).and_then(|m| m.fns.get(&item_name))
                        {
                            return Some(fid);
                        }
                    }
                    let cur_base = self
                        .generic_inst_origin
                        .get(&self.cur_mod)
                        .map(|(o, _)| o.clone())
                        .unwrap_or_else(|| self.cur_mod.clone());
                    if self.generic_templates.get(&cur_base).is_some_and(|t| {
                        t.sections
                            .iter()
                            .any(|(_, s)| s.generic_params.len() == generic_args.len())
                    }) && let Some(inst) = self.instantiate_generic_module_for_symbol(
                        &cur_base,
                        Some(name),
                        generic_args,
                        span,
                    ) && let Some(&fid) = self.modules.get(&inst).and_then(|m| m.fns.get(name))
                    {
                        return Some(fid);
                    }
                    return None;
                }
                if segments.len() >= 2 {
                    let prefix = segments[..segments.len() - 1].join("::");
                    let leaf = segments.last().unwrap();
                    if !generic_args.is_empty() {
                        if let Some((owner_mod, item_name)) =
                            self.find_generic_item_qualified(&prefix, leaf)
                            && let Some(inst) = self.instantiate_generic_item(
                                &owner_mod,
                                &item_name,
                                generic_args,
                                span,
                            )
                            && let Some(fid) = self
                                .modules
                                .get(&inst)
                                .and_then(|m| m.fns.get(&item_name))
                                .copied()
                        {
                            return Some(fid);
                        }
                        if let Some(tmpl) = self.find_generic_template(&prefix)
                            && let Some(inst) = self.instantiate_generic_module_for_symbol(
                                &tmpl,
                                Some(leaf),
                                generic_args,
                                span,
                            )
                        {
                            return self
                                .modules
                                .get(&inst)
                                .and_then(|m| m.fns.get(leaf))
                                .copied();
                        }
                    }
                    if let Some((alias_mod, alias_path, alias_gargs)) =
                        self.lookup_fn_alias_qualified(&prefix, leaf)
                    {
                        let fake = if alias_path.len() == 1 && alias_gargs.is_empty() {
                            Expr {
                                kind: ExprKind::Ident(alias_path[0].clone()),
                                span,
                            }
                        } else {
                            Expr {
                                kind: ExprKind::Path {
                                    segments: alias_path,
                                    generic_args: alias_gargs,
                                },
                                span,
                            }
                        };
                        let saved_mod = core::mem::replace(&mut self.cur_mod, alias_mod);
                        let res = self.resolve_fn_callee_rec(&fake, span, depth + 1);
                        self.cur_mod = saved_mod;
                        if let Some(fid) = res {
                            return Some(fid);
                        }
                    }
                    if let Some((owner, fid)) = self.lookup_fn_qualified_with_mod(&prefix, leaf) {
                        self.check_visibility(&owner, leaf, span);
                        return Some(fid);
                    }
                    if let Some((alias_mod, alias_expr)) =
                        self.lookup_expr_alias_qualified(&prefix, leaf)
                    {
                        let saved_mod = core::mem::replace(&mut self.cur_mod, alias_mod);
                        let res = self.resolve_expr_alias_fn_callee(&alias_expr, span, depth + 1);
                        self.cur_mod = saved_mod;
                        return res;
                    }
                    None
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn lookup_fn_alias_in_scope(
        &self,
        name: &str,
    ) -> Option<(String, Vec<String>, Vec<GenericArg>)> {
        let mut fallback: Option<(String, Vec<String>, Vec<GenericArg>)> = None;
        for amod in self.allowed_unqualified_symbol_modules() {
            if let Some((p, g)) = self
                .modules
                .get(&amod)
                .and_then(|im| im.fn_aliases.get(name))
            {
                let entry = (amod.clone(), p.clone(), g.clone());
                if amod == "__prelude__" || self.is_item_accessible(&amod, name) {
                    return Some(entry);
                }
                if fallback.is_none() {
                    fallback = Some(entry);
                }
            }
        }
        fallback
    }

    fn lookup_fn_alias_qualified(
        &self,
        raw_prefix: &str,
        name: &str,
    ) -> Option<(String, Vec<String>, Vec<GenericArg>)> {
        let aliased = self.resolve_module_alias_prefix(raw_prefix);
        let prefix = aliased.as_deref().unwrap_or(raw_prefix);
        let suffix = format!("::{prefix}");
        if self.cur_mod_matches_qualified(prefix, &suffix)
            && let Some((p, g)) = self
                .modules
                .get(&self.cur_mod)
                .and_then(|m| m.fn_aliases.get(name))
        {
            return Some((self.cur_mod.clone(), p.clone(), g.clone()));
        }
        let mut fallback: Option<(String, Vec<String>, Vec<GenericArg>)> = None;
        if let Some(cur) = self.modules.get(&self.cur_mod) {
            for imp in &cur.imports {
                if (imp == prefix || imp.ends_with(&suffix))
                    && let Some((p, g)) = self.modules.get(imp).and_then(|m| m.fn_aliases.get(name))
                    && self.is_module_visible_from_current_unit(imp, false)
                {
                    let entry = (imp.clone(), p.clone(), g.clone());
                    if self.is_item_accessible(imp, name) {
                        return Some(entry);
                    }
                    if fallback.is_none() {
                        fallback = Some(entry);
                    }
                }
            }
        }
        if let Some(gmod) = self.generic_infer_mod_matching(prefix, &suffix)
            && let Some((p, g)) = self.modules.get(gmod).and_then(|m| m.fn_aliases.get(name))
        {
            return Some((String::from(gmod), p.clone(), g.clone()));
        }
        if let Some((p, g)) = self
            .modules
            .get(prefix)
            .and_then(|m| m.fn_aliases.get(name))
            && self.is_module_visible_from_current_unit(prefix, false)
        {
            let entry = (String::from(prefix), p.clone(), g.clone());
            if self.is_item_accessible(prefix, name) {
                return Some(entry);
            }
            if fallback.is_none() {
                fallback = Some(entry);
            }
        }
        for (mname, m) in &self.modules {
            if mname.ends_with(&suffix)
                && let Some((p, g)) = m.fn_aliases.get(name)
                && self.is_module_visible_from_current_unit(mname, false)
            {
                let entry = (mname.clone(), p.clone(), g.clone());
                if self.is_item_accessible(mname, name) {
                    return Some(entry);
                }
                if fallback.is_none() {
                    fallback = Some(entry);
                }
            }
        }
        fallback
    }

    pub(crate) fn resolve_macro_callee(
        &mut self,
        callee: &Expr,
        span: Span,
    ) -> Option<(String, MacroDecl)> {
        self.resolve_macro_callee_rec(callee, span, 0)
    }

    fn resolve_macro_callee_rec(
        &mut self,
        callee: &Expr,
        span: Span,
        depth: u32,
    ) -> Option<(String, MacroDecl)> {
        if depth as usize > self.path_aliases {
            return None;
        }
        match &callee.kind {
            ExprKind::Ident(name) => {
                if self.lookup_scope(name).is_some() {
                    return None;
                }
                let mut fallback: Option<(String, MacroDecl)> = None;
                let eff_unit = self.eff_unit_idx();
                if let Some(m) = self.modules.get(&self.cur_mod)
                    && !m.local_macros.is_empty()
                    && let Some(mac) = m.local_macros.get(&(eff_unit, name.clone()))
                {
                    return Some((self.cur_mod.clone(), mac.clone()));
                }
                for amod in self.allowed_unqualified_symbol_modules() {
                    if let Some(mac) = self.modules.get(&amod).and_then(|im| im.macros.get(name)) {
                        if amod == "__prelude__" || self.is_item_accessible(&amod, name) {
                            return Some((amod.clone(), mac.clone()));
                        }
                        if fallback.is_none() {
                            fallback = Some((amod.clone(), mac.clone()));
                        }
                    }
                }
                if let Some((alias_mod, alias_path, alias_gargs)) =
                    self.lookup_fn_alias_in_scope(name)
                {
                    let fake = if alias_path.len() == 1 && alias_gargs.is_empty() {
                        Expr {
                            kind: ExprKind::Ident(alias_path[0].clone()),
                            span,
                        }
                    } else {
                        Expr {
                            kind: ExprKind::Path {
                                segments: alias_path,
                                generic_args: alias_gargs,
                            },
                            span,
                        }
                    };
                    let saved_mod = core::mem::replace(&mut self.cur_mod, alias_mod);
                    let res = self.resolve_macro_callee_rec(&fake, span, depth + 1);
                    self.cur_mod = saved_mod;
                    if let Some(res) = res {
                        return Some(res);
                    }
                }
                if fallback.is_none()
                    && let Some((alias_mod, alias_expr)) = self.lookup_expr_alias_in_scope(name)
                {
                    let saved_mod = core::mem::replace(&mut self.cur_mod, alias_mod);
                    let res = self.resolve_expr_alias_macro_callee(&alias_expr, span, depth + 1);
                    self.cur_mod = saved_mod;
                    if let Some(res) = res {
                        return Some(res);
                    }
                }
                fallback
            }
            ExprKind::Path {
                segments,
                generic_args,
            } => {
                if segments.len() == 1 && !generic_args.is_empty() {
                    let name = &segments[0];
                    if let Some((owner_mod, item_name)) = self.find_generic_item_in_scope(name) {
                        if let Some(inst) = self.instantiate_generic_item(
                            &owner_mod,
                            &item_name,
                            generic_args,
                            span,
                        ) {
                            return self
                                .modules
                                .get(&inst)
                                .and_then(|m| m.macros.get(&item_name))
                                .cloned()
                                .map(|mac| (inst, mac));
                        }
                        if self.generic_templates.contains_key(&owner_mod)
                            && let Some(inst) = self.instantiate_generic_module_for_symbol(
                                &owner_mod,
                                Some(&item_name),
                                generic_args,
                                span,
                            )
                            && let Some(mac) = self
                                .modules
                                .get(&inst)
                                .and_then(|m| m.macros.get(&item_name))
                                .cloned()
                        {
                            return Some((inst, mac));
                        }
                        return None;
                    }
                    let cur_base = self
                        .generic_inst_origin
                        .get(&self.cur_mod)
                        .map(|(o, _)| o.clone())
                        .unwrap_or_else(|| self.cur_mod.clone());
                    if self.generic_templates.get(&cur_base).is_some_and(|t| {
                        t.sections
                            .iter()
                            .any(|(_, s)| s.generic_params.len() == generic_args.len())
                    }) && let Some(inst) = self.instantiate_generic_module_for_symbol(
                        &cur_base,
                        Some(name),
                        generic_args,
                        span,
                    ) && let Some(mac) = self
                        .modules
                        .get(&inst)
                        .and_then(|m| m.macros.get(name))
                        .cloned()
                    {
                        return Some((inst, mac));
                    }
                    return None;
                }
                if segments.len() >= 2 {
                    let raw_prefix = segments[..segments.len() - 1].join("::");
                    let aliased = if depth == 0 {
                        self.resolve_module_alias_prefix(&raw_prefix)
                    } else {
                        None
                    };
                    let prefix = aliased.unwrap_or(raw_prefix);
                    let leaf = segments.last().unwrap();
                    let check_vis = depth == 0;
                    if !generic_args.is_empty() {
                        if let Some((owner_mod, item_name)) =
                            self.find_generic_item_qualified(&prefix, leaf)
                            && let Some(inst) = self.instantiate_generic_item(
                                &owner_mod,
                                &item_name,
                                generic_args,
                                span,
                            )
                            && let Some(mac) = self
                                .modules
                                .get(&inst)
                                .and_then(|m| m.macros.get(&item_name))
                                .cloned()
                        {
                            return Some((inst, mac));
                        }
                        if let Some(tmpl) = self.find_generic_template(&prefix)
                            && let Some(inst) = self.instantiate_generic_module_for_symbol(
                                &tmpl,
                                Some(leaf),
                                generic_args,
                                span,
                            )
                            && let Some(mac) = self
                                .modules
                                .get(&inst)
                                .and_then(|m| m.macros.get(leaf))
                                .cloned()
                        {
                            return Some((inst, mac));
                        }
                    }
                    let suffix = format!("::{prefix}");
                    if self.cur_mod_matches_qualified(&prefix, &suffix)
                        && let Some(mac) = self
                            .modules
                            .get(&self.cur_mod)
                            .and_then(|m| m.macros.get(leaf))
                    {
                        return Some((self.cur_mod.clone(), mac.clone()));
                    }
                    if check_vis
                        && let Some(owner) = self.imported_owner_of_shared_path(&prefix, leaf)
                    {
                        let mac = self
                            .modules
                            .get(&owner)
                            .and_then(|m| m.macros.get(leaf))
                            .cloned();
                        return mac.map(|mac| (owner, mac));
                    }
                    let mut fallback: Option<(String, MacroDecl)> = None;
                    if let Some(cur) = self.modules.get(&self.cur_mod) {
                        for imp in &cur.imports {
                            if (imp == &prefix || imp.ends_with(&suffix))
                                && let Some(mac) =
                                    self.modules.get(imp).and_then(|m| m.macros.get(leaf))
                                && (!check_vis
                                    || self.is_module_visible_from_current_unit(imp, false))
                            {
                                if self.is_item_accessible(imp, leaf) {
                                    return Some((imp.clone(), mac.clone()));
                                }
                                if fallback.is_none() {
                                    fallback = Some((imp.clone(), mac.clone()));
                                }
                            }
                        }
                    }
                    if let Some(gmod) = self.generic_infer_mod_matching(&prefix, &suffix)
                        && let Some(mac) = self.modules.get(gmod).and_then(|m| m.macros.get(leaf))
                    {
                        return Some((String::from(gmod), mac.clone()));
                    }
                    if let Some(mac) = self.modules.get(&prefix).and_then(|m| m.macros.get(leaf))
                        && (!check_vis || self.is_module_visible_from_current_unit(&prefix, false))
                    {
                        if self.is_item_accessible(&prefix, leaf) {
                            return Some((prefix, mac.clone()));
                        }
                        if fallback.is_none() {
                            fallback = Some((prefix.clone(), mac.clone()));
                        }
                    }
                    for (mname, m) in &self.modules {
                        if mname.ends_with(&suffix)
                            && let Some(mac) = m.macros.get(leaf)
                            && (!check_vis
                                || self.is_module_visible_from_current_unit(mname, false))
                        {
                            if self.is_item_accessible(mname, leaf) {
                                return Some((mname.clone(), mac.clone()));
                            }
                            if fallback.is_none() {
                                fallback = Some((mname.clone(), mac.clone()));
                            }
                        }
                    }
                    if fallback.is_none()
                        && let Some((alias_mod, alias_path, alias_gargs)) =
                            self.lookup_fn_alias_qualified(&prefix, leaf)
                    {
                        let fake = if alias_path.len() == 1 && alias_gargs.is_empty() {
                            Expr {
                                kind: ExprKind::Ident(alias_path[0].clone()),
                                span,
                            }
                        } else {
                            Expr {
                                kind: ExprKind::Path {
                                    segments: alias_path,
                                    generic_args: alias_gargs,
                                },
                                span,
                            }
                        };
                        let saved_mod = core::mem::replace(&mut self.cur_mod, alias_mod);
                        let res = self.resolve_macro_callee_rec(&fake, span, depth + 1);
                        self.cur_mod = saved_mod;
                        return res;
                    }
                    if fallback.is_none()
                        && let Some((alias_mod, alias_expr)) =
                            self.lookup_expr_alias_qualified(&prefix, leaf)
                    {
                        let saved_mod = core::mem::replace(&mut self.cur_mod, alias_mod);
                        let res =
                            self.resolve_expr_alias_macro_callee(&alias_expr, span, depth + 1);
                        self.cur_mod = saved_mod;
                        return res;
                    }
                    return fallback;
                }
                None
            }
            _ => None,
        }
    }

    fn resolve_expr_alias_fn_callee(
        &mut self,
        alias_expr: &Expr,
        span: Span,
        depth: u32,
    ) -> Option<FnId> {
        match &alias_expr.kind {
            ExprKind::Ident(_) | ExprKind::Path { .. } => {
                self.resolve_fn_callee_rec(alias_expr, span, depth)
            }
            ExprKind::Field { base, name } => {
                let tid = self.try_resolve_expr_as_type_id(base)?;
                self.ensure_pending_method_registered(tid, name);
                self.find_method_for_type(tid, name).map(|(fid, _)| fid)
            }
            ExprKind::TypeAccess { ty, name } => {
                let tid = self.resolve_type(ty);
                self.ensure_pending_method_registered(tid, name);
                self.find_method_for_type(tid, name).map(|(fid, _)| fid)
            }
            _ => None,
        }
    }

    fn resolve_expr_alias_macro_callee(
        &mut self,
        alias_expr: &Expr,
        span: Span,
        depth: u32,
    ) -> Option<(String, MacroDecl)> {
        match &alias_expr.kind {
            ExprKind::Ident(_) | ExprKind::Path { .. } => {
                self.resolve_macro_callee_rec(alias_expr, span, depth)
            }
            ExprKind::Field { base, name } => {
                let tid = self.try_resolve_expr_as_type_id(base)?;
                let (mmod, _, mdecl) = self
                    .macro_methods
                    .get(&(tid, name.clone()))
                    .or_else(|| {
                        let unw = self.types.unwrap_distinct(tid);
                        self.macro_methods.get(&(unw, name.clone()))
                    })
                    .cloned()?;
                Some((mmod, mdecl))
            }
            ExprKind::TypeAccess { ty, name } => {
                let tid = self.resolve_type(ty);
                let (mmod, _, mdecl) = self
                    .macro_methods
                    .get(&(tid, name.clone()))
                    .or_else(|| {
                        let unw = self.types.unwrap_distinct(tid);
                        self.macro_methods.get(&(unw, name.clone()))
                    })
                    .cloned()?;
                Some((mmod, mdecl))
            }
            _ => None,
        }
    }

    fn lookup_expr_alias_in_scope(&self, name: &str) -> Option<(String, Expr)> {
        let mut fallback: Option<(String, Expr)> = None;
        for amod in self.allowed_unqualified_symbol_modules() {
            if let Some(e) = self
                .modules
                .get(&amod)
                .and_then(|im| im.expr_aliases.get(name))
            {
                let entry = (amod.clone(), e.clone());
                if amod == "__prelude__" || self.is_item_accessible(&amod, name) {
                    return Some(entry);
                }
                if fallback.is_none() {
                    fallback = Some(entry);
                }
            }
        }
        fallback
    }

    fn lookup_expr_alias_qualified(&self, raw_prefix: &str, name: &str) -> Option<(String, Expr)> {
        let aliased = self.resolve_module_alias_prefix(raw_prefix);
        let prefix = aliased.as_deref().unwrap_or(raw_prefix);
        let suffix = format!("::{prefix}");
        if self.cur_mod_matches_qualified(prefix, &suffix)
            && let Some(e) = self
                .modules
                .get(&self.cur_mod)
                .and_then(|m| m.expr_aliases.get(name))
        {
            return Some((self.cur_mod.clone(), e.clone()));
        }
        let mut fallback: Option<(String, Expr)> = None;
        if let Some(cur) = self.modules.get(&self.cur_mod) {
            for imp in &cur.imports {
                if (imp == prefix || imp.ends_with(&suffix))
                    && let Some(e) = self.modules.get(imp).and_then(|m| m.expr_aliases.get(name))
                    && self.is_module_visible_from_current_unit(imp, false)
                {
                    let entry = (imp.clone(), e.clone());
                    if self.is_item_accessible(imp, name) {
                        return Some(entry);
                    }
                    if fallback.is_none() {
                        fallback = Some(entry);
                    }
                }
            }
        }
        if let Some(e) = self
            .modules
            .get(prefix)
            .and_then(|m| m.expr_aliases.get(name))
            && self.is_module_visible_from_current_unit(prefix, false)
        {
            let entry = (String::from(prefix), e.clone());
            if self.is_item_accessible(prefix, name) {
                return Some(entry);
            }
            if fallback.is_none() {
                fallback = Some(entry);
            }
        }
        for (mname, m) in &self.modules {
            if mname.ends_with(&suffix)
                && let Some(e) = m.expr_aliases.get(name)
                && self.is_module_visible_from_current_unit(mname, false)
            {
                let entry = (mname.clone(), e.clone());
                if self.is_item_accessible(mname, name) {
                    return Some(entry);
                }
                if fallback.is_none() {
                    fallback = Some(entry);
                }
            }
        }
        fallback
    }

    pub(crate) fn lookup_fn_in_scope(&self, name: &str) -> Option<FnId> {
        self.lookup_fn_in_scope_with_mod(name).map(|(_, f)| f)
    }

    pub(crate) fn lookup_fn_in_scope_with_mod(&self, name: &str) -> Option<(String, FnId)> {
        self.lookup_fn_in_scope_with_mod_rec(name, 0)
    }

    fn lookup_fn_in_scope_with_mod_rec(&self, name: &str, depth: u32) -> Option<(String, FnId)> {
        if depth as usize > self.path_aliases {
            return None;
        }
        let mut fallback: Option<(String, FnId)> = None;
        let eff_unit = self.eff_unit_idx();
        if let Some(m) = self.modules.get(&self.cur_mod)
            && !m.local_fns.is_empty()
            && let Some(&fid) = m.local_fns.get(&(eff_unit, String::from(name)))
        {
            return Some((self.cur_mod.clone(), fid));
        }
        for amod in self.allowed_unqualified_symbol_modules() {
            let Some(im) = self.modules.get(&amod) else {
                continue;
            };
            if let Some(&fid) = im.fns.get(name) {
                if amod == "__prelude__" || self.is_item_accessible(&amod, name) {
                    return Some((amod.clone(), fid));
                }
                if fallback.is_none() {
                    fallback = Some((amod.clone(), fid));
                }
            } else if let Some((alias_path, alias_gargs)) = im.fn_aliases.get(name)
                && alias_gargs.is_empty()
                && (amod == "__prelude__" || self.is_item_accessible(&amod, name))
            {
                if alias_path.len() == 1 {
                    if alias_path[0] != name {
                        if let Some(&fid) = im.fns.get(&alias_path[0]) {
                            return Some((amod.clone(), fid));
                        }
                        if amod == self.cur_mod
                            && let Some(res) =
                                self.lookup_fn_in_scope_with_mod_rec(&alias_path[0], depth + 1)
                        {
                            return Some(res);
                        }
                    }
                } else {
                    let p = alias_path[..alias_path.len() - 1].join("::");
                    if let Some(res) = self.lookup_fn_qualified_with_mod_rec(
                        &p,
                        alias_path.last().unwrap(),
                        depth + 1,
                    ) {
                        return Some(res);
                    }
                }
            }
        }
        fallback
    }

    pub(crate) fn lookup_fn_qualified_with_mod(
        &self,
        prefix: &str,
        name: &str,
    ) -> Option<(String, FnId)> {
        self.lookup_fn_qualified_with_mod_rec(prefix, name, 0)
    }

    fn lookup_fn_qualified_with_mod_rec(
        &self,
        raw_prefix: &str,
        name: &str,
        depth: u32,
    ) -> Option<(String, FnId)> {
        if depth as usize > self.path_aliases {
            return None;
        }
        let check_vis = depth == 0;
        let aliased = if check_vis {
            self.resolve_module_alias_prefix(raw_prefix)
        } else {
            None
        };
        let prefix = aliased.as_deref().unwrap_or(raw_prefix);
        let resolve_in_mod = |mname: &str, m: &super::ModuleScope| -> Option<(String, FnId)> {
            if let Some(&fid) = m.fns.get(name) {
                return Some((String::from(mname), fid));
            }
            if let Some((alias_path, alias_gargs)) = m.fn_aliases.get(name)
                && alias_gargs.is_empty()
            {
                if alias_path.len() == 1 {
                    if let Some(&fid) = m.fns.get(&alias_path[0]) {
                        return Some((String::from(mname), fid));
                    }
                } else {
                    let p = alias_path[..alias_path.len() - 1].join("::");
                    return self.lookup_fn_qualified_with_mod_rec(
                        &p,
                        alias_path.last().unwrap(),
                        depth + 1,
                    );
                }
            }
            None
        };
        let suffix = format!("::{prefix}");
        if self.cur_mod_matches_qualified(prefix, &suffix)
            && let Some(m) = self.modules.get(&self.cur_mod)
            && let Some(res) = resolve_in_mod(&self.cur_mod, m)
        {
            return Some(res);
        }
        if check_vis && let Some(owner) = self.imported_owner_of_shared_path(prefix, name) {
            return self
                .modules
                .get(&owner)
                .and_then(|m| resolve_in_mod(&owner, m));
        }
        let mut fallback: Option<(String, FnId)> = None;
        if let Some(cur) = self.modules.get(&self.cur_mod) {
            for imp in &cur.imports {
                if (imp == prefix || imp.ends_with(&suffix))
                    && let Some(m) = self.modules.get(imp)
                    && let Some(res) = resolve_in_mod(imp, m)
                    && (!check_vis || self.is_module_visible_from_current_unit(imp, false))
                {
                    if self.is_item_accessible(imp, name) {
                        return Some(res);
                    }
                    if fallback.is_none() {
                        fallback = Some(res);
                    }
                }
            }
        }
        if let Some(gmod) = self.generic_infer_mod_matching(prefix, &suffix)
            && let Some(m) = self.modules.get(gmod)
            && let Some(res) = resolve_in_mod(gmod, m)
        {
            return Some(res);
        }
        if let Some(m) = self.modules.get(prefix)
            && let Some(res) = resolve_in_mod(prefix, m)
            && (!check_vis || self.is_module_visible_from_current_unit(prefix, false))
        {
            if self.is_item_accessible(prefix, name) {
                return Some(res);
            }
            if fallback.is_none() {
                fallback = Some(res);
            }
        }
        for (mname, m) in &self.modules {
            if mname.ends_with(&suffix)
                && let Some(res) = resolve_in_mod(mname, m)
                && (!check_vis || self.is_module_visible_from_current_unit(mname, false))
            {
                if self.is_item_accessible(mname, name) {
                    return Some(res);
                }
                if fallback.is_none() {
                    fallback = Some(res);
                }
            }
        }
        fallback
    }

    pub(crate) fn lookup_global_in_scope(&self, name: &str) -> Option<GlobalId> {
        self.lookup_global_in_scope_with_mod(name).map(|(_, g)| g)
    }

    pub(crate) fn lookup_global_in_scope_with_mod(&self, name: &str) -> Option<(String, GlobalId)> {
        self.lookup_global_in_scope_with_mod_rec(name, 0)
    }

    fn lookup_global_in_scope_with_mod_rec(
        &self,
        name: &str,
        depth: u32,
    ) -> Option<(String, GlobalId)> {
        if depth as usize > self.path_aliases {
            return None;
        }
        let mut fallback: Option<(String, GlobalId)> = None;
        let eff_unit = self.eff_unit_idx();
        if let Some(m) = self.modules.get(&self.cur_mod)
            && !m.local_globals.is_empty()
            && let Some(&gid) = m.local_globals.get(&(eff_unit, String::from(name)))
        {
            return Some((self.cur_mod.clone(), gid));
        }
        for amod in self.allowed_unqualified_symbol_modules() {
            let Some(im) = self.modules.get(&amod) else {
                continue;
            };
            if let Some(&gid) = im.globals.get(name) {
                if amod == "__prelude__" || self.is_item_accessible(&amod, name) {
                    return Some((amod.clone(), gid));
                }
                if fallback.is_none() {
                    fallback = Some((amod.clone(), gid));
                }
            } else if let Some((alias_path, alias_gargs)) = im.fn_aliases.get(name)
                && alias_gargs.is_empty()
                && (amod == "__prelude__" || self.is_item_accessible(&amod, name))
            {
                if alias_path.len() == 1 {
                    if alias_path[0] != name {
                        if let Some(&gid) = im.globals.get(&alias_path[0]) {
                            return Some((amod.clone(), gid));
                        }
                        if amod == self.cur_mod
                            && let Some(res) =
                                self.lookup_global_in_scope_with_mod_rec(&alias_path[0], depth + 1)
                        {
                            return Some(res);
                        }
                    }
                } else {
                    let p = alias_path[..alias_path.len() - 1].join("::");
                    if let Some(res) = self.lookup_global_qualified_with_mod_rec(
                        &p,
                        alias_path.last().unwrap(),
                        depth + 1,
                    ) {
                        return Some(res);
                    }
                }
            }
        }
        fallback
    }

    pub(crate) fn lookup_global_qualified_with_mod(
        &self,
        prefix: &str,
        name: &str,
    ) -> Option<(String, GlobalId)> {
        self.lookup_global_qualified_with_mod_rec(prefix, name, 0)
    }

    fn lookup_global_qualified_with_mod_rec(
        &self,
        raw_prefix: &str,
        name: &str,
        depth: u32,
    ) -> Option<(String, GlobalId)> {
        if depth as usize > self.path_aliases {
            return None;
        }
        let check_vis = depth == 0;
        let aliased = if check_vis {
            self.resolve_module_alias_prefix(raw_prefix)
        } else {
            None
        };
        let prefix = aliased.as_deref().unwrap_or(raw_prefix);
        let suffix = format!("::{prefix}");
        let resolve_in_mod = |mname: &str, m: &super::ModuleScope| -> Option<(String, GlobalId)> {
            if let Some(&gid) = m.globals.get(name) {
                return Some((String::from(mname), gid));
            }
            if let Some((alias_path, alias_gargs)) = m.fn_aliases.get(name)
                && alias_gargs.is_empty()
            {
                if alias_path.len() == 1 {
                    if let Some(&gid) = m.globals.get(&alias_path[0]) {
                        return Some((String::from(mname), gid));
                    }
                } else {
                    let p = alias_path[..alias_path.len() - 1].join("::");
                    if let Some(res) = self.lookup_global_qualified_with_mod_rec(
                        &p,
                        alias_path.last().unwrap(),
                        depth + 1,
                    ) {
                        return Some(res);
                    }
                }
            }
            None
        };
        if self.cur_mod_matches_qualified(prefix, &suffix)
            && let Some(m) = self.modules.get(&self.cur_mod)
            && let Some(res) = resolve_in_mod(&self.cur_mod, m)
        {
            return Some(res);
        }
        let mut fallback: Option<(String, GlobalId)> = None;
        if let Some(cur) = self.modules.get(&self.cur_mod) {
            for imp in &cur.imports {
                if (imp == prefix || imp.ends_with(&suffix))
                    && let Some(m) = self.modules.get(imp)
                    && let Some(res) = resolve_in_mod(imp, m)
                    && (!check_vis || self.is_module_visible_from_current_unit(imp, false))
                {
                    if self.is_item_accessible(imp, name) {
                        return Some(res);
                    }
                    if fallback.is_none() {
                        fallback = Some(res);
                    }
                }
            }
        }
        if let Some(gmod) = self.generic_infer_mod_matching(prefix, &suffix)
            && let Some(m) = self.modules.get(gmod)
            && let Some(res) = resolve_in_mod(gmod, m)
        {
            return Some(res);
        }
        if let Some(m) = self.modules.get(prefix)
            && let Some(res) = resolve_in_mod(prefix, m)
            && (!check_vis || self.is_module_visible_from_current_unit(prefix, false))
        {
            if self.is_item_accessible(prefix, name) {
                return Some(res);
            }
            if fallback.is_none() {
                fallback = Some(res);
            }
        }
        for (mname, m) in &self.modules {
            if mname.ends_with(&suffix)
                && let Some(&gid) = m.globals.get(name)
                && (!check_vis || self.is_module_visible_from_current_unit(mname, false))
            {
                if self.is_item_accessible(mname, name) {
                    return Some((mname.clone(), gid));
                }
                if fallback.is_none() {
                    fallback = Some((mname.clone(), gid));
                }
            }
        }
        fallback
    }

    fn check_rethrow_expr(&mut self, sub: &Expr, span: Span) -> TypedExpr {
        self.check_naked_rethrow(span);
        self.check_defer_rethrow(span);
        let oe = self.check_expr(sub, None);
        if !self.types.is_optional(oe.ty) {
            self.err(
                span,
                format!(
                    "`!` rethrow requires an optional expression, got `{}`",
                    self.types.type_name(oe.ty)
                ),
            );
            return oe;
        }
        if !self.in_defined_probe
            && self.macro_ret_stack.is_empty()
            && self.cur_fn_id.is_some()
            && !self.types.is_optional(self.cur_fn_ret)
        {
            self.err(
                span,
                "Rethrow '!' can only be used in functions returning an optional.",
            );
        }
        let inner = self.types.unwrap_optional(oe.ty);
        // Check if we are inside a macro with an optional return type (or non-optional enclosing fn).
        let macro_opt_target = self.macro_ret_stack.last().and_then(|top| {
            let ty = top.expected_ty.or(top.result_ty);
            if let Some(t) = ty
                && self.types.is_optional(t)
            {
                Some((top.exit_label, t))
            } else if top.expected_ty.is_none() {
                let void_opt = self.types.make_optional(TypeId::VOID);
                Some((top.exit_label, ty.unwrap_or(void_opt)))
            } else {
                None
            }
        });
        if let Some((exit_label, macro_opt_ty)) = macro_opt_target {
            let macro_opt_ty = if self.types.is_optional(macro_opt_ty) {
                macro_opt_ty
            } else {
                self.types.make_optional(macro_opt_ty)
            };
            let existing_lid = self.macro_ret_stack.last().and_then(|t| t.result_local);
            let res_lid = if let Some(l) = existing_lid {
                if let Some(info) = self.cur_locals.get_mut(l.0 as usize)
                    && info.ty != macro_opt_ty
                {
                    info.ty = macro_opt_ty;
                }
                l
            } else {
                self.alloc_local(String::from("__c3_macro_ret"), macro_opt_ty, false)
            };
            if let Some(top) = self.macro_ret_stack.last_mut() {
                top.result_ty = Some(macro_opt_ty);
                top.result_local = Some(res_lid);
                top.used_return = true;
            }
            if let TypedExprKind::OptionalErr(fe) = oe.kind {
                let stmts = alloc::vec![
                    TypedStmt {
                        kind: TypedStmtKind::Expr(TypedExpr {
                            kind: TypedExprKind::Assign {
                                lhs: Box::new(TypedExpr {
                                    kind: TypedExprKind::Local(res_lid),
                                    ty: macro_opt_ty,
                                    span,
                                }),
                                rhs: Box::new(TypedExpr {
                                    kind: TypedExprKind::OptionalErr(fe),
                                    ty: macro_opt_ty,
                                    span,
                                }),
                            },
                            ty: macro_opt_ty,
                            span,
                        }),
                        span,
                    },
                    TypedStmt {
                        kind: TypedStmtKind::BreakCatch(exit_label),
                        span,
                    },
                ];
                return TypedExpr {
                    kind: TypedExprKind::BlockExpr { stmts, value: None },
                    ty: TypeId::VOID,
                    span,
                };
            }
            let tmp_ty = oe.ty;
            let tmp_lid = self.alloc_local(String::from("__c3_rethrow_tmp"), tmp_ty, false);
            let tmp_ref = TypedExpr {
                kind: TypedExprKind::Local(tmp_lid),
                ty: tmp_ty,
                span,
            };
            let fault_lid = self.alloc_local(String::from("__c3_rethrow_f"), TypeId::FAULT, false);
            let fault_ref = TypedExpr {
                kind: TypedExprKind::Local(fault_lid),
                ty: TypeId::FAULT,
                span,
            };
            let stmts = alloc::vec![
                TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: tmp_lid,
                        init: Some(oe),
                        zero_init: false,
                    },
                    span,
                },
                TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: fault_lid,
                        init: Some(TypedExpr {
                            kind: TypedExprKind::OptionalFault(Box::new(tmp_ref.clone())),
                            ty: TypeId::FAULT,
                            span,
                        }),
                        zero_init: false,
                    },
                    span,
                },
                TypedStmt {
                    kind: TypedStmtKind::If {
                        label_id: None,
                        cond: TypedExpr {
                            kind: TypedExprKind::Binary {
                                op: BinaryOp::Ne,
                                lhs: Box::new(fault_ref.clone()),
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
                            kind: TypedStmtKind::Block(alloc::vec![
                                TypedStmt {
                                    kind: TypedStmtKind::Expr(TypedExpr {
                                        kind: TypedExprKind::Assign {
                                            lhs: Box::new(TypedExpr {
                                                kind: TypedExprKind::Local(res_lid),
                                                ty: macro_opt_ty,
                                                span,
                                            }),
                                            rhs: Box::new(TypedExpr {
                                                kind: TypedExprKind::OptionalErr(Box::new(
                                                    fault_ref,
                                                )),
                                                ty: macro_opt_ty,
                                                span,
                                            }),
                                        },
                                        ty: macro_opt_ty,
                                        span,
                                    }),
                                    span,
                                },
                                TypedStmt {
                                    kind: TypedStmtKind::BreakCatch(exit_label),
                                    span,
                                },
                            ]),
                            span,
                        }),
                        else_br: None,
                    },
                    span,
                },
            ];
            let value = if inner == TypeId::VOID {
                None
            } else {
                Some(Box::new(TypedExpr {
                    kind: TypedExprKind::OptionalVal(Box::new(tmp_ref)),
                    ty: inner,
                    span,
                }))
            };
            return TypedExpr {
                kind: TypedExprKind::BlockExpr { stmts, value },
                ty: inner,
                span,
            };
        }
        TypedExpr {
            kind: TypedExprKind::Rethrow(Box::new(oe)),
            ty: inner,
            span,
        }
    }

    fn prepare_operator_index(
        &mut self,
        obj: TypedExpr,
        idx: TypedExpr,
        from_end: bool,
        span: Span,
    ) -> (Vec<TypedStmt>, TypedExpr, TypedExpr) {
        if !from_end {
            let (setup, obj_once) = self.stabilize_lvalue(obj, span);
            return (setup, obj_once, idx);
        }
        let (setup, obj_once) = self.stabilize_lvalue(obj, span);
        if let Some(len_fid) = self.find_operator(obj_once.ty, OperatorKind::Len) {
            let len_call = self.build_operator_call(len_fid, obj_once.clone(), Vec::new(), span);
            let len_usz = self.cast_internal(len_call, TypeId::USZ);
            let idx_usz = self.coerce_index_expr(idx, TypeId::USZ, false);
            let sub = TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Sub,
                    lhs: Box::new(len_usz),
                    rhs: Box::new(idx_usz),
                },
                ty: TypeId::USZ,
                span,
            };
            (setup, obj_once, sub)
        } else {
            (setup, obj_once, idx)
        }
    }

    fn lower_slice_assign(
        &mut self,
        dst: TypedExpr,
        elem_ty: TypeId,
        rhs: &Expr,
        span: Span,
    ) -> TypedExpr {
        let dst_ty = dst.ty;
        let dst_lid = self.alloc_local(String::from("__sl_dst"), dst_ty, false);
        let dst_ref = TypedExpr {
            kind: TypedExprKind::Local(dst_lid),
            ty: dst_ty,
            span,
        };
        // C3 evaluates the RHS value/slice BEFORE evaluating the LHS slice expression.
        let mut stmts: Vec<TypedStmt> = Vec::new();
        let rhs_is_slice_expr = matches!(rhs.kind, ExprKind::Slice { .. });
        let elem_is_agg = matches!(
            self.types.get(self.types.unwrap_distinct(elem_ty)).kind,
            TypeKind::Struct(_)
                | TypeKind::Bitstruct(_)
                | TypeKind::Array { .. }
                | TypeKind::Vector { .. }
        );
        if matches!(&rhs.kind, ExprKind::InitList(es) if !es.is_empty()) && !elem_is_agg {
            self.err(
                rhs.span,
                "Cannot assign an initializer list to a slice. Maybe you wanted to do a slice copy?",
            );
            return dst;
        }
        let rhs_hint = match &rhs.kind {
            ExprKind::InitList(_) => Some(elem_ty),
            ExprKind::Slice { .. } => Some(dst_ty),
            _ => None,
        };
        let rv = self.check_expr(rhs, rhs_hint);
        self.check_out_param_read(&rv, rhs.span);
        let idx_lid = self.alloc_local(String::from("__sl_i"), TypeId::USZ, false);
        let idx_ref = TypedExpr {
            kind: TypedExprKind::Local(idx_lid),
            ty: TypeId::USZ,
            span,
        };
        let esz = self.types.size_of(elem_ty);
        let ptr_ty = self.types.make_ptr(elem_ty);
        let dst_ptr = TypedExpr {
            kind: TypedExprKind::SlicePtr(Box::new(dst_ref.clone())),
            ty: ptr_ty,
            span,
        };
        let dst_len = TypedExpr {
            kind: TypedExprKind::SliceLen(Box::new(dst_ref.clone())),
            ty: TypeId::USZ,
            span,
        };
        let dst_elem = TypedExpr {
            kind: TypedExprKind::Index {
                base: Box::new(dst_ptr.clone()),
                index: Box::new(idx_ref.clone()),
                elem_size: esz,
                bound: None,
            },
            ty: elem_ty,
            span,
        };

        let rhs_fills_elem_directly = self.types.underlying_repr(rv.ty)
            == self.types.underlying_repr(elem_ty)
            || (self.types.is_slice(elem_ty) && self.can_implicitly_convert(rv.ty, elem_ty));
        let src_elem_opt = if rhs_is_slice_expr && !rhs_fills_elem_directly {
            self.types
                .slice_elem(rv.ty)
                .or_else(|| self.types.array_info(rv.ty).map(|(e, _)| e))
                .or_else(|| self.types.vector_info(rv.ty).map(|(e, _)| e))
        } else {
            None
        };

        if let Some(src_elem) = src_elem_opt {
            let same_repr = self.types.underlying_repr(src_elem)
                == self.types.underlying_repr(elem_ty)
                && self.types.size_of(src_elem) == esz;
            if !same_repr && !self.can_implicitly_convert(src_elem, elem_ty) {
                self.err(
                    span,
                    format!(
                        "cannot assign `{}` to slice `{}`",
                        self.types.type_name(rv.ty),
                        self.types.type_name(dst_ty)
                    ),
                );
                return dst;
            }
            let src_slice_ty = self.types.make_slice(src_elem);
            let src_ptr_ty = self.types.make_ptr(src_elem);
            let src_esz = self.types.size_of(src_elem);
            let src_slice = if self.types.is_slice(rv.ty) {
                rv
            } else if let Some((_, n)) = self
                .types
                .array_info(rv.ty)
                .or_else(|| self.types.vector_info(rv.ty))
            {
                let tmp_lid = self.alloc_local(String::from("__sl_src_arr"), rv.ty, false);
                let rv_ty = rv.ty;
                stmts.push(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: tmp_lid,
                        init: Some(rv),
                        zero_init: false,
                    },
                    span,
                });
                TypedExpr {
                    kind: TypedExprKind::SliceMake {
                        ptr: Box::new(TypedExpr {
                            kind: TypedExprKind::AddrOf(Box::new(TypedExpr {
                                kind: TypedExprKind::Local(tmp_lid),
                                ty: rv_ty,
                                span,
                            })),
                            ty: src_ptr_ty,
                            span,
                        }),
                        len: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Uint(u128::from(n))),
                            ty: TypeId::USZ,
                            span,
                        }),
                    },
                    ty: src_slice_ty,
                    span,
                }
            } else {
                self.coerce_expr(rv, src_slice_ty)
            };
            let src_lid = self.alloc_local(String::from("__sl_src"), src_slice_ty, false);
            stmts.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: src_lid,
                    init: Some(src_slice),
                    zero_init: false,
                },
                span,
            });
            // C3 evaluates RHS before LHS slice expression.
            stmts.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: dst_lid,
                    init: Some(dst),
                    zero_init: false,
                },
                span,
            });
            let src_ref = TypedExpr {
                kind: TypedExprKind::Local(src_lid),
                ty: src_slice_ty,
                span,
            };
            let src_len = TypedExpr {
                kind: TypedExprKind::SliceLen(Box::new(src_ref.clone())),
                ty: TypeId::USZ,
                span,
            };
            if self.safe_mode_panic_enabled() {
                stmts.push(self.build_slice_copy_len_check(dst_len.clone(), src_len.clone(), span));
            }
            let limit = TypedExpr {
                kind: TypedExprKind::Ternary {
                    cond: Box::new(TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: BinaryOp::Lt,
                            lhs: Box::new(dst_len.clone()),
                            rhs: Box::new(src_len.clone()),
                        },
                        ty: TypeId::BOOL,
                        span,
                    }),
                    then_expr: Box::new(dst_len),
                    else_expr: Box::new(src_len),
                },
                ty: TypeId::USZ,
                span,
            };
            let lim_lid = self.alloc_local(String::from("__sl_n"), TypeId::USZ, false);
            stmts.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: lim_lid,
                    init: Some(limit),
                    zero_init: false,
                },
                span,
            });
            let lim_ref = TypedExpr {
                kind: TypedExprKind::Local(lim_lid),
                ty: TypeId::USZ,
                span,
            };
            if same_repr {
                // Overlap-safe byte copy (`arr[1..3] = arr[0..2]`): guard `n > 0` before memmove.
                let byte_len = TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: BinaryOp::Mul,
                        lhs: Box::new(lim_ref.clone()),
                        rhs: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Uint(u128::from(esz))),
                            ty: TypeId::USZ,
                            span,
                        }),
                    },
                    ty: TypeId::USZ,
                    span,
                };
                let src_ptr = TypedExpr {
                    kind: TypedExprKind::SlicePtr(Box::new(src_ref)),
                    ty: src_ptr_ty,
                    span,
                };
                let mv = TypedExpr {
                    kind: TypedExprKind::Builtin {
                        kind: C3Builtin::Memmove,
                        args: alloc::vec![
                            self.coerce_expr(dst_ptr, TypeId::VOID_PTR),
                            self.coerce_expr(src_ptr, TypeId::VOID_PTR),
                            byte_len,
                        ],
                    },
                    ty: TypeId::VOID_PTR,
                    span,
                };
                stmts.push(TypedStmt {
                    kind: TypedStmtKind::If {
                        label_id: None,
                        cond: TypedExpr {
                            kind: TypedExprKind::Binary {
                                op: BinaryOp::Gt,
                                lhs: Box::new(lim_ref),
                                rhs: Box::new(TypedExpr {
                                    kind: TypedExprKind::Const(ConstVal::Uint(0)),
                                    ty: TypeId::USZ,
                                    span,
                                }),
                            },
                            ty: TypeId::BOOL,
                            span,
                        },
                        then_br: Box::new(TypedStmt {
                            kind: TypedStmtKind::Expr(mv),
                            span,
                        }),
                        else_br: None,
                    },
                    span,
                });
                return TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts,
                        value: Some(Box::new(dst_ref)),
                    },
                    ty: dst_ty,
                    span,
                };
            }
            let src_elem_expr = TypedExpr {
                kind: TypedExprKind::Index {
                    base: Box::new(TypedExpr {
                        kind: TypedExprKind::SlicePtr(Box::new(src_ref)),
                        ty: src_ptr_ty,
                        span,
                    }),
                    index: Box::new(idx_ref.clone()),
                    elem_size: src_esz,
                    bound: None,
                },
                ty: src_elem,
                span,
            };
            let coerced_elem = self.coerce_expr(src_elem_expr, elem_ty);
            return self.finish_slice_assign_loop(
                stmts,
                dst_ref,
                idx_lid,
                lim_ref,
                dst_elem,
                coerced_elem,
                span,
            );
        }

        let fill = self.coerce_expr(rv, elem_ty);
        let val_lid = self.alloc_local(String::from("__sl_fill"), elem_ty, false);
        stmts.push(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: val_lid,
                init: Some(fill),
                zero_init: false,
            },
            span,
        });
        let rhs_elem = TypedExpr {
            kind: TypedExprKind::Local(val_lid),
            ty: elem_ty,
            span,
        };

        stmts.push(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: dst_lid,
                init: Some(dst),
                zero_init: false,
            },
            span,
        });

        let lim_lid = self.alloc_local(String::from("__sl_n"), TypeId::USZ, false);
        stmts.push(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: lim_lid,
                init: Some(dst_len),
                zero_init: false,
            },
            span,
        });
        let lim_ref = TypedExpr {
            kind: TypedExprKind::Local(lim_lid),
            ty: TypeId::USZ,
            span,
        };
        self.finish_slice_assign_loop(stmts, dst_ref, idx_lid, lim_ref, dst_elem, rhs_elem, span)
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_slice_assign_loop(
        &mut self,
        mut stmts: Vec<TypedStmt>,
        dst_ref: TypedExpr,
        idx_lid: crate::c3::hir::LocalId,
        lim_ref: TypedExpr,
        dst_elem: TypedExpr,
        rhs_elem: TypedExpr,
        span: Span,
    ) -> TypedExpr {
        let dst_ty = dst_ref.ty;
        let elem_ty = dst_elem.ty;
        let idx_ref = TypedExpr {
            kind: TypedExprKind::Local(idx_lid),
            ty: TypeId::USZ,
            span,
        };
        stmts.push(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: idx_lid,
                init: Some(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Uint(0)),
                    ty: TypeId::USZ,
                    span,
                }),
                zero_init: false,
            },
            span,
        });
        let loop_lbl = self.alloc_label();
        stmts.push(TypedStmt {
            kind: TypedStmtKind::Loop {
                label_id: loop_lbl,
                cond: Some(TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: BinaryOp::Lt,
                        lhs: Box::new(idx_ref.clone()),
                        rhs: Box::new(lim_ref),
                    },
                    ty: TypeId::BOOL,
                    span,
                }),
                step: Some(TypedExpr {
                    kind: TypedExprKind::IncDec {
                        target: Box::new(idx_ref),
                        delta: 1,
                        is_post: false,
                    },
                    ty: TypeId::USZ,
                    span,
                }),
                body: Box::new(TypedStmt {
                    kind: TypedStmtKind::Expr(TypedExpr {
                        kind: TypedExprKind::Assign {
                            lhs: Box::new(dst_elem),
                            rhs: Box::new(rhs_elem),
                        },
                        ty: elem_ty,
                        span,
                    }),
                    span,
                }),
            },
            span,
        });
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts,
                value: Some(Box::new(dst_ref)),
            },
            ty: dst_ty,
            span,
        }
    }

    fn build_indirect_call(&mut self, cexpr: TypedExpr, args: &[CallArg], span: Span) -> TypedExpr {
        self.build_indirect_call_named(cexpr, None, args, span)
    }

    fn build_indirect_call_named(
        &mut self,
        cexpr: TypedExpr,
        callee_name: Option<String>,
        args: &[CallArg],
        span: Span,
    ) -> TypedExpr {
        let base_ty = self.types.unwrap_distinct(cexpr.ty);
        if let TypeKind::FnPtr {
            ret,
            params,
            variadic,
        } = self.types.get(base_ty).kind.clone()
        {
            let call_meta: Option<super::FnCallMeta> = if let TypedExprKind::FnRef(fid) = cexpr.kind
            {
                let s = &self.fn_sigs[fid.0 as usize];
                Some((
                    s.module.clone(),
                    s.params.iter().map(|p| p.name.clone()).collect(),
                    s.params.iter().map(|p| p.default.clone()).collect(),
                ))
            } else if let Some(&fid) = self
                .fn_type_origin
                .get(&cexpr.ty)
                .or_else(|| self.fn_type_origin.get(&base_ty))
            {
                let s = &self.fn_sigs[fid.0 as usize];
                Some((
                    s.module.clone(),
                    s.params.iter().map(|p| p.name.clone()).collect(),
                    s.params.iter().map(|p| p.default.clone()).collect(),
                ))
            } else {
                self.fn_type_call_meta
                    .get(&cexpr.ty)
                    .or_else(|| self.fn_type_call_meta.get(&base_ty))
                    .cloned()
            };
            let (mut chk_stmts, checked_callee) =
                self.wrap_fnptr_null_check(cexpr, callee_name, span);
            let mut slot_args: Vec<Option<TypedExpr>> = alloc::vec![None; params.len()];
            let mut extra_args: Vec<TypedExpr> = Vec::new();
            let mut pos_idx = 0usize;
            for a in args {
                if let Some(ref aname) = a.name
                    && let Some((_, ref pnames, _)) = call_meta
                    && let Some(pi) = pnames
                        .iter()
                        .position(|n| n.as_deref() == Some(aname.as_str()))
                {
                    let pt = params.get(pi).copied();
                    let ce = self.check_expr(&a.value, pt);
                    slot_args[pi] = Some(if let Some(p) = pt {
                        self.coerce_expr(ce, p)
                    } else {
                        ce
                    });
                    continue;
                }
                if a.is_splat
                    && a.name.is_none()
                    && let Some(elems) = self.try_expand_runtime_splat(a, &mut chk_stmts)
                {
                    for elem_e in elems {
                        while pos_idx < slot_args.len() && slot_args[pos_idx].is_some() {
                            pos_idx += 1;
                        }
                        if pos_idx < params.len() {
                            let pt = params[pos_idx];
                            slot_args[pos_idx] = Some(self.coerce_expr(elem_e, pt));
                            pos_idx += 1;
                        } else {
                            extra_args.push(elem_e);
                        }
                    }
                    continue;
                }
                while pos_idx < slot_args.len() && slot_args[pos_idx].is_some() {
                    pos_idx += 1;
                }
                let pt = params.get(pos_idx).copied();
                let ce = self.check_expr(&a.value, pt);
                if pos_idx < params.len() {
                    slot_args[pos_idx] = Some(if let Some(p) = pt {
                        self.coerce_expr(ce, p)
                    } else {
                        ce
                    });
                    pos_idx += 1;
                } else {
                    extra_args.push(ce);
                }
            }
            let mut targs = Vec::with_capacity(params.len() + extra_args.len());
            let mut missing_required = false;
            for (pi, slot) in slot_args.into_iter().enumerate() {
                if let Some(te) = slot {
                    targs.push(te);
                } else if let Some((ref dmod, _, ref pdefs)) = call_meta
                    && let Some(Some(def_e)) = pdefs.get(pi)
                {
                    let pt = params[pi];
                    let prev_m = core::mem::replace(&mut self.cur_mod, dmod.clone());
                    let de = self.check_expr(def_e, Some(pt));
                    self.cur_mod = prev_m;
                    targs.push(self.coerce_expr(de, pt));
                } else {
                    missing_required = true;
                }
            }
            targs.extend(extra_args);
            if !variadic && targs.len() > params.len() {
                self.err(
                    args.last().map_or(span, |a| a.span),
                    "This argument would exceed the number of parameters.",
                );
            } else if missing_required || targs.len() < params.len() {
                self.err(span, "Too few arguments in function pointer call.");
            }
            let call = TypedExpr {
                kind: TypedExprKind::Call {
                    callee: Callee::Indirect(Box::new(checked_callee)),
                    args: targs,
                },
                ty: ret,
                span,
            };
            return if chk_stmts.is_empty() {
                call
            } else {
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: chk_stmts,
                        value: Some(Box::new(call)),
                    },
                    ty: ret,
                    span,
                }
            };
        }
        TypedExpr {
            kind: TypedExprKind::Const(ConstVal::Int(0)),
            ty: TypeId::INT,
            span,
        }
    }

    pub(crate) fn resolve_enum_type_prop_callee(
        &mut self,
        callee: &Expr,
        prop_name: &str,
    ) -> Option<TypeId> {
        match &callee.kind {
            ExprKind::TypeProp { ty, prop } if prop == prop_name => {
                let tid = self.resolve_type(ty);
                if matches!(self.types.get(tid).kind, TypeKind::Enum(_)) {
                    Some(tid)
                } else {
                    None
                }
            }
            ExprKind::Path { segments, .. }
                if segments.len() >= 2
                    && segments.last().map(|s| s.as_str()) == Some(prop_name) =>
            {
                let prefix = &segments[..segments.len() - 1];
                let tid = if prefix.len() == 1 {
                    self.ct_type_env
                        .get(&prefix[0])
                        .copied()
                        .or_else(|| self.generic_type_env.get(&prefix[0]).copied())
                        .or_else(|| self.lookup_type_in_scope(&prefix[0]))
                } else {
                    let mod_p = prefix[..prefix.len() - 1].join("::");
                    let leaf = prefix.last().unwrap();
                    self.lookup_type_qualified_with_mod(&mod_p, leaf)
                        .map(|(_, t)| t)
                }?;
                if matches!(self.types.get(tid).kind, TypeKind::Enum(_)) {
                    Some(tid)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn lower_enum_lookup_field(
        &mut self,
        enum_ty: TypeId,
        field_arg: &Expr,
        val_arg: &Expr,
        span: Span,
    ) -> TypedExpr {
        let opt_ty = self.types.make_optional(enum_ty);
        let field_name = match &field_arg.kind {
            ExprKind::Ident(n) => Some(n.clone()),
            ExprKind::StringLit(b) => core::str::from_utf8(b).ok().map(String::from),
            _ => None,
        };
        let Some(fname) = field_name else {
            self.err(field_arg.span, "expected enum associated field name");
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: opt_ty,
                span,
            };
        };
        let el = match &self.types.get(enum_ty).kind {
            TypeKind::Enum(e) => e.clone(),
            _ => {
                self.err(span, "`lookup_field` requires an enum type");
                return TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: opt_ty,
                    span,
                };
            }
        };
        let Some((fidx, field_ty)) = el
            .assoc_fields
            .iter()
            .enumerate()
            .find(|(_, (n, _))| n == &fname)
            .map(|(i, (_, t))| (i, *t))
        else {
            self.err(
                field_arg.span,
                format!("enum `{}` has no associated field `{fname}`", el.name),
            );
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: opt_ty,
                span,
            };
        };
        let key_expr = self.check_expr(val_arg, Some(field_ty));
        let build = |this: &mut Self, key_val: TypedExpr| -> TypedExpr {
            let key_coerced = this.coerce_expr(key_val, field_ty);
            let key_lid = this.alloc_local(String::from("__elookup_key"), field_ty, false);
            let key_ref = TypedExpr {
                kind: TypedExprKind::Local(key_lid),
                ty: field_ty,
                span,
            };
            let not_found = this
                .lookup_fault_in_scope("NOT_FOUND")
                .or_else(|| this.lookup_fault_qualified("std::core::builtin", "NOT_FOUND"))
                .unwrap_or_else(|| {
                    let fid = crate::c3::hir::FaultId(this.faults.len() as u32 + 1);
                    this.faults.push(super::FaultInfo {
                        id: fid,
                        name: String::from("NOT_FOUND"),
                        qualified: String::from("std::core::builtin::NOT_FOUND"),
                    });
                    fid
                });
            let res_lid = this.alloc_local(String::from("__elookup_res"), opt_ty, false);
            let res_ref = TypedExpr {
                kind: TypedExprKind::Local(res_lid),
                ty: opt_ty,
                span,
            };
            let err_init = TypedExpr {
                kind: TypedExprKind::OptionalErr(Box::new(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Fault(not_found.0)),
                    ty: TypeId::FAULT,
                    span,
                })),
                ty: opt_ty,
                span,
            };
            let mut chain: Option<TypedStmt> = None;
            for v in el.variants.iter().rev() {
                let Some(cv) = v.assoc_values.get(fidx).cloned() else {
                    continue;
                };
                let assoc_e = this.const_val_to_init_expr(cv, field_ty, span);
                let cond = this.check_binary_typed(BinaryOp::Eq, assoc_e, key_ref.clone(), span);
                let val_e = TypedExpr {
                    kind: TypedExprKind::OptionalOk(Box::new(TypedExpr {
                        kind: TypedExprKind::Cast {
                            expr: Box::new(TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Int(v.value)),
                                ty: el.backing,
                                span,
                            }),
                            from: el.backing,
                            to: enum_ty,
                        },
                        ty: enum_ty,
                        span,
                    })),
                    ty: opt_ty,
                    span,
                };
                let set_stmt = TypedStmt {
                    kind: TypedStmtKind::Expr(TypedExpr {
                        kind: TypedExprKind::Assign {
                            lhs: Box::new(res_ref.clone()),
                            rhs: Box::new(val_e),
                        },
                        ty: opt_ty,
                        span,
                    }),
                    span,
                };
                chain = Some(TypedStmt {
                    kind: TypedStmtKind::If {
                        label_id: None,
                        cond,
                        then_br: Box::new(set_stmt),
                        else_br: chain.map(Box::new),
                    },
                    span,
                });
            }
            let mut stmts = alloc::vec![
                TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: key_lid,
                        init: Some(key_coerced),
                        zero_init: false,
                    },
                    span,
                },
                TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: res_lid,
                        init: Some(err_init),
                        zero_init: false,
                    },
                    span,
                },
            ];
            if let Some(if_stmt) = chain {
                stmts.push(if_stmt);
            }
            TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts,
                    value: Some(Box::new(res_ref)),
                },
                ty: opt_ty,
                span,
            }
        };
        if self.types.is_optional(key_expr.ty) && !self.types.is_optional(field_ty) {
            self.lift_one_opt(key_expr, span, build)
        } else {
            build(self, key_expr)
        }
    }

    fn lift_opt_lvalue_in_place(
        &mut self,
        opt_lval: TypedExpr,
        span: Span,
        build_inner: impl FnOnce(&mut Self, TypedExpr) -> TypedExpr,
    ) -> TypedExpr {
        let (mut stmts, opt_once) = self.stabilize_lvalue(opt_lval, span);
        let inner_ty = self.types.unwrap_optional(opt_once.ty);
        let unwrapped = TypedExpr {
            kind: TypedExprKind::OptionalVal(Box::new(opt_once.clone())),
            ty: inner_ty,
            span,
        };
        let res = build_inner(self, unwrapped);
        let res_opt_ty = self.types.make_optional(res.ty);
        let out_lid = self.alloc_local(String::from("__opt_res"), res_opt_ty, false);
        let out_ref = TypedExpr {
            kind: TypedExprKind::Local(out_lid),
            ty: res_opt_ty,
            span,
        };
        let ok_stmt = if res.ty == TypeId::VOID {
            TypedStmt {
                kind: TypedStmtKind::Expr(res),
                span,
            }
        } else {
            let ok_rhs = if self.types.is_optional(res.ty) {
                res
            } else {
                TypedExpr {
                    kind: TypedExprKind::OptionalOk(Box::new(res)),
                    ty: res_opt_ty,
                    span,
                }
            };
            TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::Assign {
                        lhs: Box::new(out_ref.clone()),
                        rhs: Box::new(ok_rhs),
                    },
                    ty: res_opt_ty,
                    span,
                }),
                span,
            }
        };
        let branch = make_opt_fault_branch_expr(opt_once, &out_ref, res_opt_ty, ok_stmt, span);
        stmts.push(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: out_lid,
                init: None,
                zero_init: true,
            },
            span,
        });
        stmts.push(branch);
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts,
                value: Some(Box::new(out_ref)),
            },
            ty: res_opt_ty,
            span,
        }
    }

    fn base_expr_can_addr(&mut self, base: &Expr) -> bool {
        match &base.kind {
            ExprKind::Ident(id) => {
                if let Some(binding) = self
                    .macro_expr_frames
                    .last()
                    .and_then(|f| f.get(id))
                    .and_then(|o| o.as_ref())
                    .cloned()
                {
                    return self.with_macro_binding_context(&binding, |this| {
                        this.base_expr_can_addr(&binding.expr)
                    });
                }
                !id.starts_with('$')
                    && (self.lookup_scope(id).is_some()
                        || self.lookup_global_in_scope(id).is_some()
                        || self.find_const_in_scope(id).is_some())
            }
            ExprKind::Field { .. }
            | ExprKind::Index { .. }
            | ExprKind::Unary {
                op: UnaryOp::Deref | UnaryOp::MaybeDeref,
                ..
            } => true,
            _ => false,
        }
    }

    fn reject_non_addressable_target(&mut self, e: &TypedExpr, span: Span) {
        match &e.kind {
            TypedExprKind::Field {
                bitfield: Some(_), ..
            } => {
                self.err(span, "cannot take address of bitfield");
            }
            TypedExprKind::Field {
                bitfield: None,
                base,
                ..
            } if !self.in_addr_of_deref => {
                self.reject_non_addressable_target(base, span);
            }
            TypedExprKind::Call { .. }
                if !self.in_addr_of_deref
                    && !matches!(self.types.get(e.ty).kind, TypeKind::FnPtr { .. }) =>
            {
                self.err(
                    span,
                    "Cannot take the address of a temporary value, use '&&' instead of '&'.",
                );
            }
            TypedExprKind::VectorSwizzle { .. } => {
                self.err(span, "cannot take address of vector swizzle");
            }
            TypedExprKind::BlockExpr { value: Some(v), .. } | TypedExprKind::OptionalVal(v) => {
                self.reject_non_addressable_target(v, span);
            }
            _ => {}
        }
    }

    fn check_addr_of(&mut self, sub: &Expr, span: Span) -> TypedExpr {
        self.in_addr_of_operand += 1;
        let res = self.check_addr_of_inner(sub, span);
        self.in_addr_of_operand -= 1;
        res
    }

    fn check_addr_of_inner(&mut self, sub: &Expr, span: Span) -> TypedExpr {
        if matches!(&sub.kind, ExprKind::BuiltinCall { name, .. } if name != "FUNCTION") {
            self.err(span, "You cannot take the address of a builtin function.");
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Null),
                ty: TypeId::VOID_PTR,
                span,
            };
        }
        if let ExprKind::TypeProp { prop, .. } = &sub.kind
            && matches!(
                prop.as_str(),
                "from_ordinal" | "is_generic" | "has_tag" | "get_tag"
            )
        {
            self.err(span, "You cannot take the address of a type function.");
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Null),
                ty: TypeId::VOID_PTR,
                span,
            };
        }
        if let ExprKind::Ident(name) = &sub.kind
            && let Some(binding) = self
                .macro_expr_frames
                .last()
                .and_then(|f| f.get(name))
                .and_then(|o| o.as_ref())
                .cloned()
        {
            return self.with_macro_binding_context(&binding, |this| {
                this.check_addr_of(&binding.expr, span)
            });
        }
        if let ExprKind::Unary {
            op: UnaryOp::Deref,
            expr: inner,
        } = &sub.kind
        {
            let saved_ao = core::mem::replace(&mut self.in_addr_of_operand, 0);
            let res = self.check_expr(inner, None);
            self.in_addr_of_operand = saved_ao;
            return res;
        }
        if let ExprKind::Unary {
            op: UnaryOp::MaybeDeref,
            expr: inner,
        } = &sub.kind
        {
            let e = self.check_lvalue_expr(inner);
            if self.types.is_ptr(self.types.unwrap_optional(e.ty)) {
                return e;
            }
            return self.check_addr_of(inner, span);
        }
        if let ExprKind::Field { base, name } = &sub.kind
            && self.base_expr_can_addr(base)
        {
            let prev_aod = self.in_addr_of_deref;
            self.in_addr_of_deref = true;
            let bp = self.check_addr_of(base, base.span);
            if self.types.is_optional(bp.ty) {
                let res = self.lift_one_opt(bp, span, |this, ptr_val| {
                    let base_ty = this.types.ptr_elem(ptr_val.ty).unwrap_or(TypeId::INT);
                    let deref = TypedExpr {
                        kind: TypedExprKind::Deref(Box::new(ptr_val)),
                        ty: base_ty,
                        span,
                    };
                    let fld = this.check_field_typed(deref, name, span);
                    this.reject_non_addressable_target(&fld, span);
                    let pty = this.types.make_ptr(fld.ty);
                    TypedExpr {
                        kind: TypedExprKind::AddrOf(Box::new(fld)),
                        ty: pty,
                        span,
                    }
                });
                self.in_addr_of_deref = prev_aod;
                return res;
            }
            if let TypedExprKind::AddrOf(inner_base) = bp.kind {
                if self.types.is_ptr(inner_base.ty) {
                    match inner_base.kind {
                        TypedExprKind::Local(lid) if self.evaluating_local_init == Some(lid) => {
                            self.err(
                                inner_base.span,
                                "This looks like the initialization of the variable was circular.",
                            );
                        }
                        TypedExprKind::Global(gid) if self.evaluating_global == Some(gid) => {
                            self.err(
                                inner_base.span,
                                "This looks like the initialization of the variable was circular.",
                            );
                        }
                        _ => {}
                    }
                }
                let fld = self.check_field_typed(*inner_base, name, span);
                self.in_addr_of_deref = prev_aod;
                self.reject_non_addressable_target(&fld, span);
                if matches!(
                    fld.kind,
                    TypedExprKind::FnRef(_) | TypedExprKind::ExternFnRef(_)
                ) || (matches!(fld.kind, TypedExprKind::BlockExpr { .. })
                    && matches!(self.types.get(fld.ty).kind, TypeKind::FnPtr { .. }))
                {
                    return fld;
                }
                let pty = self.types.make_ptr(fld.ty);
                return TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(fld)),
                    ty: pty,
                    span,
                };
            } else if let Some(base_ty) = self.types.ptr_elem(bp.ty) {
                let deref = TypedExpr {
                    kind: TypedExprKind::Deref(Box::new(bp)),
                    ty: base_ty,
                    span,
                };
                let fld = self.check_field_typed(deref, name, span);
                self.in_addr_of_deref = prev_aod;
                self.reject_non_addressable_target(&fld, span);
                let pty = self.types.make_ptr(fld.ty);
                return TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(fld)),
                    ty: pty,
                    span,
                };
            }
            self.in_addr_of_deref = prev_aod;
        }
        if let ExprKind::Index {
            base,
            index,
            from_end,
        } = &sub.kind
            && self.base_expr_can_addr(base)
        {
            let bp = self.check_addr_of(base, base.span);
            let bp_inner_ty = self.types.unwrap_optional(bp.ty);
            let deref_oty = self.types.ptr_elem(bp_inner_ty);
            if let Some(oty) = deref_oty
                && !matches!(self.types.get(oty).kind, TypeKind::Ptr(_))
                && self.has_inline_operator(oty, OperatorKind::IndexRef)
            {
                let idx_ty_hint = self
                    .find_operator(oty, OperatorKind::IndexRef)
                    .and_then(|fid| self.fn_sigs.get(fid.0 as usize))
                    .and_then(|s| s.params.get(1))
                    .map(|p| p.ty);
                let saved_ao = core::mem::replace(&mut self.in_addr_of_operand, 0);
                let idx = self.check_expr(index, idx_ty_hint);
                self.in_addr_of_operand = saved_ao;
                let call_ref = |this: &mut Self, target: TypedExpr, ix: TypedExpr| -> TypedExpr {
                    let (t_obj, ref_fid) = this
                        .unwrap_inline_for_operator(target, OperatorKind::IndexRef, span)
                        .unwrap();
                    let (setup, obj_once, final_idx) =
                        this.prepare_operator_index(t_obj, ix, *from_end, span);
                    let ptr_call =
                        this.build_operator_call(ref_fid, obj_once, alloc::vec![final_idx], span);
                    let rty = ptr_call.ty;
                    if setup.is_empty() {
                        ptr_call
                    } else {
                        TypedExpr {
                            kind: TypedExprKind::BlockExpr {
                                stmts: setup,
                                value: Some(Box::new(ptr_call)),
                            },
                            ty: rty,
                            span,
                        }
                    }
                };
                if self.types.is_optional(bp.ty) {
                    return self.lift_one_opt(bp, span, |this, ptr_val| {
                        let deref = TypedExpr {
                            kind: TypedExprKind::Deref(Box::new(ptr_val)),
                            ty: oty,
                            span,
                        };
                        if this.types.is_optional(idx.ty) {
                            this.lift_one_opt(idx, span, |this2, inner_idx| {
                                call_ref(this2, deref, inner_idx)
                            })
                        } else {
                            call_ref(this, deref, idx)
                        }
                    });
                }
                let target = match bp.kind {
                    TypedExprKind::AddrOf(inner_base) => *inner_base,
                    _ => TypedExpr {
                        kind: TypedExprKind::Deref(Box::new(bp)),
                        ty: oty,
                        span,
                    },
                };
                return if self.types.is_optional(idx.ty) {
                    let (setup, obj_once) = self.stabilize_lvalue(target, span);
                    let lifted = self.lift_one_opt(idx, span, |this, inner_idx| {
                        call_ref(this, obj_once, inner_idx)
                    });
                    let rty = lifted.ty;
                    if setup.is_empty() {
                        lifted
                    } else {
                        TypedExpr {
                            kind: TypedExprKind::BlockExpr {
                                stmts: setup,
                                value: Some(Box::new(lifted)),
                            },
                            ty: rty,
                            span,
                        }
                    }
                } else {
                    call_ref(self, target, idx)
                };
            }
            let saved_ao = core::mem::replace(&mut self.in_addr_of_operand, 0);
            let idx = self.check_expr(index, Some(TypeId::ISZ));
            self.in_addr_of_operand = saved_ao;
            if self.types.is_optional(bp.ty) {
                return self.lift_one_opt(bp, span, |this, ptr_val| {
                    let base_ty = this.types.ptr_elem(ptr_val.ty).unwrap_or(TypeId::INT);
                    let deref = TypedExpr {
                        kind: TypedExprKind::Deref(Box::new(ptr_val)),
                        ty: base_ty,
                        span,
                    };
                    if this.types.is_optional(idx.ty) {
                        this.lift_one_opt(idx, span, |this2, inner_idx| {
                            let elem = this2.check_index_typed(deref, inner_idx, *from_end, span);
                            this2.reject_non_addressable_target(&elem, span);
                            let pty = this2.types.make_ptr(elem.ty);
                            TypedExpr {
                                kind: TypedExprKind::AddrOf(Box::new(elem)),
                                ty: pty,
                                span,
                            }
                        })
                    } else {
                        let elem = this.check_index_typed(deref, idx, *from_end, span);
                        this.reject_non_addressable_target(&elem, span);
                        let pty = this.types.make_ptr(elem.ty);
                        TypedExpr {
                            kind: TypedExprKind::AddrOf(Box::new(elem)),
                            ty: pty,
                            span,
                        }
                    }
                });
            }
            if let TypedExprKind::AddrOf(inner_base) = bp.kind {
                if self.types.is_optional(idx.ty) {
                    let (stmts, base_once) = self.stabilize_lvalue(*inner_base, span);
                    let lifted = self.lift_one_opt(idx, span, |this, inner_idx| {
                        let elem = this.check_index_typed(base_once, inner_idx, *from_end, span);
                        this.reject_non_addressable_target(&elem, span);
                        let pty = this.types.make_ptr(elem.ty);
                        TypedExpr {
                            kind: TypedExprKind::AddrOf(Box::new(elem)),
                            ty: pty,
                            span,
                        }
                    });
                    let rty = lifted.ty;
                    return if stmts.is_empty() {
                        lifted
                    } else {
                        TypedExpr {
                            kind: TypedExprKind::BlockExpr {
                                stmts,
                                value: Some(Box::new(lifted)),
                            },
                            ty: rty,
                            span,
                        }
                    };
                }
                let elem = self.check_index_typed(*inner_base, idx, *from_end, span);
                self.reject_non_addressable_target(&elem, span);
                let pty = self.types.make_ptr(elem.ty);
                return TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(elem)),
                    ty: pty,
                    span,
                };
            } else if let Some(base_ty) = self.types.ptr_elem(bp.ty)
                && !matches!(self.types.get(base_ty).kind, TypeKind::Ptr(_))
            {
                let deref = TypedExpr {
                    kind: TypedExprKind::Deref(Box::new(bp)),
                    ty: base_ty,
                    span,
                };
                if self.types.is_optional(idx.ty) {
                    let (stmts, base_once) = self.stabilize_lvalue(deref, span);
                    let lifted = self.lift_one_opt(idx, span, |this, inner_idx| {
                        let elem = this.check_index_typed(base_once, inner_idx, *from_end, span);
                        this.reject_non_addressable_target(&elem, span);
                        let pty = this.types.make_ptr(elem.ty);
                        TypedExpr {
                            kind: TypedExprKind::AddrOf(Box::new(elem)),
                            ty: pty,
                            span,
                        }
                    });
                    let rty = lifted.ty;
                    return if stmts.is_empty() {
                        lifted
                    } else {
                        TypedExpr {
                            kind: TypedExprKind::BlockExpr {
                                stmts,
                                value: Some(Box::new(lifted)),
                            },
                            ty: rty,
                            span,
                        }
                    };
                }
                let elem = self.check_index_typed(deref, idx, *from_end, span);
                self.reject_non_addressable_target(&elem, span);
                let pty = self.types.make_ptr(elem.ty);
                return TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(elem)),
                    ty: pty,
                    span,
                };
            }
        }
        let e = self.check_expr(sub, None);
        // In C3, `&func` produces a function pointer value of type `fn Ret(Params...)`,
        // not a pointer-to-function-pointer.
        if matches!(
            e.kind,
            TypedExprKind::FnRef(_) | TypedExprKind::ExternFnRef(_)
        ) || (matches!(e.kind, TypedExprKind::AnyPtr(_))
            && matches!(self.types.get(e.ty).kind, TypeKind::FnPtr { .. }))
        {
            return e;
        }
        if self.types.is_optional(e.ty) {
            if matches!(
                e.kind,
                TypedExprKind::Local(_)
                    | TypedExprKind::Global(_)
                    | TypedExprKind::Deref(_)
                    | TypedExprKind::Field { .. }
                    | TypedExprKind::Index { .. }
            ) {
                return self.lift_opt_lvalue_in_place(e, span, |this, inner| {
                    this.reject_non_addressable_target(&inner, span);
                    let pty = this.types.make_ptr(inner.ty);
                    TypedExpr {
                        kind: TypedExprKind::AddrOf(Box::new(inner)),
                        ty: pty,
                        span,
                    }
                });
            }
            return self.lift_one_opt(e, span, |this, inner| {
                this.reject_non_addressable_target(&inner, span);
                let pty = this.types.make_ptr(inner.ty);
                TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(inner)),
                    ty: pty,
                    span,
                }
            });
        }
        if let TypedExprKind::Cast {
            expr: inner,
            from,
            to,
        } = e.kind
        {
            if self.types.unwrap_distinct(from) == self.types.unwrap_distinct(to)
                && self.is_addrable_lvalue(&inner)
            {
                let inner_pty = self.types.make_ptr(from);
                let out_pty = self.types.make_ptr(to);
                return TypedExpr {
                    kind: TypedExprKind::Cast {
                        expr: Box::new(TypedExpr {
                            kind: TypedExprKind::AddrOf(inner),
                            ty: inner_pty,
                            span,
                        }),
                        from: inner_pty,
                        to: out_pty,
                    },
                    ty: out_pty,
                    span,
                };
            }
            let recast = TypedExpr {
                kind: TypedExprKind::Cast {
                    expr: inner,
                    from,
                    to,
                },
                ty: e.ty,
                span: e.span,
            };
            self.err(span, "cannot take address of non-lvalue expression");
            let pty = self.types.make_ptr(recast.ty);
            return TypedExpr {
                kind: TypedExprKind::AddrOf(Box::new(recast)),
                ty: pty,
                span,
            };
        }
        if !self.is_addrable_lvalue(&e) {
            if let TypedExprKind::Const(cv) = &e.kind
                && matches!(sub.kind, ExprKind::Ident(_) | ExprKind::Path { .. })
                && let Some(gid) = self
                    .named_const_of(sub)
                    .and_then(|id| self.const_addr_storage(id))
                    .or_else(|| self.alloc_const_val_global(cv.clone(), e.ty, span))
            {
                let pty = self.types.make_ptr(e.ty);
                return TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(TypedExpr {
                        kind: TypedExprKind::Global(gid),
                        ty: e.ty,
                        span,
                    })),
                    ty: pty,
                    span,
                };
            }
            self.err(span, "cannot take address of non-lvalue expression");
        }
        let pty = self.types.make_ptr(e.ty);
        TypedExpr {
            kind: TypedExprKind::AddrOf(Box::new(e)),
            ty: pty,
            span,
        }
    }

    /// The module constant an identifier or path names.
    pub(crate) fn named_const_of(&self, e: &Expr) -> Option<ConstId> {
        match &e.kind {
            ExprKind::Ident(name) => self.find_const_in_scope(name).map(|(_, id)| id),
            ExprKind::Path {
                segments,
                generic_args,
            } if generic_args.is_empty() && segments.len() >= 2 => {
                let prefix = segments[..segments.len() - 1].join("::");
                let leaf = segments.last()?;
                self.find_const_qualified(&prefix, leaf).map(|(_, id)| id)
            }
            _ => None,
        }
    }

    fn is_addrable_lvalue(&self, e: &TypedExpr) -> bool {
        match &e.kind {
            TypedExprKind::Local(_)
            | TypedExprKind::Global(_)
            | TypedExprKind::Deref(_)
            | TypedExprKind::Index { .. }
            | TypedExprKind::StructLit { .. }
            | TypedExprKind::ArrayLit(_) => true,
            TypedExprKind::Field { base, bitfield, .. } => {
                bitfield.is_none() && self.is_addrable_lvalue(base)
            }
            TypedExprKind::OptionalVal(base) => self.is_addrable_lvalue(base),
            TypedExprKind::BlockExpr { value: Some(v), .. } => self.is_addrable_lvalue(v),
            _ => false,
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

    fn unwrap_inline_for_operator(
        &self,
        mut obj: TypedExpr,
        op: OperatorKind,
        span: Span,
    ) -> Option<(TypedExpr, FnId)> {
        for _ in 0..self.types.len() {
            if matches!(self.types.get(obj.ty).kind, TypeKind::Ptr(_)) {
                return None;
            }
            if let Some(fid) = self.find_operator(obj.ty, op) {
                return Some((obj, fid));
            }
            let u = self.types.unwrap_inline_distinct(obj.ty);
            let TypeKind::Struct(ref sl) = self.types.get(u).kind else {
                return None;
            };
            let (f_off, f_ty) = sl
                .fields
                .iter()
                .find(|f| f.is_inline)
                .map(|f| (f.offset, f.ty))?;
            obj = TypedExpr {
                kind: TypedExprKind::Field {
                    base: Box::new(obj),
                    offset: f_off,
                    bitfield: None,
                    member: None,
                },
                ty: f_ty,
                span,
            };
        }
        None
    }

    fn has_inline_operator(&self, mut ty: TypeId, op: OperatorKind) -> bool {
        for _ in 0..self.types.len() {
            if matches!(self.types.get(ty).kind, TypeKind::Ptr(_)) {
                return false;
            }
            if self.find_operator(ty, op).is_some() {
                return true;
            }
            let u = self.types.unwrap_inline_distinct(ty);
            let TypeKind::Struct(ref sl) = self.types.get(u).kind else {
                return false;
            };
            let Some(f_ty) = sl.fields.iter().find(|f| f.is_inline).map(|f| f.ty) else {
                return false;
            };
            ty = f_ty;
        }
        false
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_op_index_mutate_inner(
        &mut self,
        obj: TypedExpr,
        idx: TypedExpr,
        from_end: bool,
        bin_op: BinaryOp,
        rhs_expr: Option<&Expr>,
        is_post: bool,
        span: Span,
    ) -> TypedExpr {
        let (mut setup, obj_once, raw_idx) = self.prepare_operator_index(obj, idx, from_end, span);
        let Some((get_obj, get_fid)) =
            self.unwrap_inline_for_operator(obj_once.clone(), OperatorKind::Index, span)
        else {
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: TypeId::INT,
                span,
            };
        };
        let Some((set_obj, set_fid)) =
            self.unwrap_inline_for_operator(obj_once, OperatorKind::IndexAssign, span)
        else {
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: TypeId::INT,
                span,
            };
        };
        let final_idx = if let Some(param_idx_ty) =
            self.fn_sigs[get_fid.0 as usize].params.get(1).map(|p| p.ty)
        {
            self.coerce_expr(raw_idx, param_idx_ty)
        } else {
            raw_idx
        };
        let idx_ty = final_idx.ty;
        let idx_lid = self.alloc_local(String::from("__op_idx"), idx_ty, false);
        setup.push(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: idx_lid,
                init: Some(final_idx),
                zero_init: false,
            },
            span,
        });
        let idx_ref = TypedExpr {
            kind: TypedExprKind::Local(idx_lid),
            ty: idx_ty,
            span,
        };
        let cur = self.build_operator_call(get_fid, get_obj, alloc::vec![idx_ref.clone()], span);
        let mutate_val = |this: &mut Self, old_val: TypedExpr| -> TypedExpr {
            let val_ty = old_val.ty;
            let old_lid = this.alloc_local(String::from("__op_old"), val_ty, false);
            let old_init = TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: old_lid,
                    init: Some(old_val),
                    zero_init: false,
                },
                span,
            };
            let old_ref = TypedExpr {
                kind: TypedExprKind::Local(old_lid),
                ty: val_ty,
                span,
            };
            let rhs_val = match rhs_expr {
                Some(re) => this.check_expr(re, Some(val_ty)),
                None => TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(1)),
                    ty: TypeId::INT,
                    span,
                },
            };
            let updated = this.check_binary_typed(bin_op, old_ref.clone(), rhs_val, span);
            let finish_set = |this2: &mut Self, new_raw: TypedExpr| -> TypedExpr {
                let new_coerced = this2.coerce_expr(new_raw, val_ty);
                let new_lid = this2.alloc_local(String::from("__op_new"), val_ty, false);
                let new_init = TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: new_lid,
                        init: Some(new_coerced),
                        zero_init: false,
                    },
                    span,
                };
                let new_ref = TypedExpr {
                    kind: TypedExprKind::Local(new_lid),
                    ty: val_ty,
                    span,
                };
                let set_call = this2.build_operator_call(
                    set_fid,
                    set_obj.clone(),
                    alloc::vec![idx_ref.clone(), new_ref.clone()],
                    span,
                );
                let ret_expr = if is_post { old_ref.clone() } else { new_ref };
                if this2.types.is_optional(set_call.ty) {
                    let lifted = this2.lift_one_opt(set_call, span, |_, _| ret_expr);
                    let rty = lifted.ty;
                    TypedExpr {
                        kind: TypedExprKind::BlockExpr {
                            stmts: alloc::vec![new_init],
                            value: Some(Box::new(lifted)),
                        },
                        ty: rty,
                        span,
                    }
                } else {
                    TypedExpr {
                        kind: TypedExprKind::BlockExpr {
                            stmts: alloc::vec![
                                new_init,
                                TypedStmt {
                                    kind: TypedStmtKind::Expr(set_call),
                                    span,
                                },
                            ],
                            value: Some(Box::new(ret_expr)),
                        },
                        ty: val_ty,
                        span,
                    }
                }
            };
            let body = if this.types.is_optional(updated.ty) {
                this.lift_one_opt(updated, span, finish_set)
            } else {
                finish_set(this, updated)
            };
            let bty = body.ty;
            TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts: alloc::vec![old_init],
                    value: Some(Box::new(body)),
                },
                ty: bty,
                span,
            }
        };
        let res = if self.types.is_optional(cur.ty) {
            self.lift_one_opt(cur, span, mutate_val)
        } else {
            mutate_val(self, cur)
        };
        let rty = res.ty;
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: setup,
                value: Some(Box::new(res)),
            },
            ty: rty,
            span,
        }
    }

    fn try_check_op_index_inc_dec(
        &mut self,
        base: &Expr,
        index: &Expr,
        from_end: bool,
        delta: i64,
        is_post: bool,
        span: Span,
    ) -> Option<TypedExpr> {
        let obj = self.check_expr(base, None);
        let inner_ty = self.types.unwrap_optional(obj.ty);
        if matches!(self.types.get(inner_ty).kind, TypeKind::Ptr(_))
            || self.has_inline_operator(inner_ty, OperatorKind::IndexRef)
            || !self.has_inline_operator(inner_ty, OperatorKind::Index)
            || !self.has_inline_operator(inner_ty, OperatorKind::IndexAssign)
        {
            return None;
        }
        let idx = self.check_expr(index, None);
        let bin_op = if delta > 0 {
            BinaryOp::Add
        } else {
            BinaryOp::Sub
        };
        let run = |this: &mut Self, target: TypedExpr, idx_val: TypedExpr| -> TypedExpr {
            this.emit_op_index_mutate_inner(target, idx_val, from_end, bin_op, None, is_post, span)
        };
        Some(if self.types.is_optional(obj.ty) {
            self.lift_opt_lvalue_in_place(obj, span, |this, inner_obj| {
                if this.types.is_optional(idx.ty) {
                    this.lift_one_opt(idx, span, |this2, inner_idx| {
                        run(this2, inner_obj, inner_idx)
                    })
                } else {
                    run(this, inner_obj, idx)
                }
            })
        } else if self.types.is_optional(idx.ty) {
            let (setup, obj_once) = self.stabilize_lvalue(obj, span);
            let lifted =
                self.lift_one_opt(idx, span, |this, inner_idx| run(this, obj_once, inner_idx));
            let rty = lifted.ty;
            if setup.is_empty() {
                lifted
            } else {
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: setup,
                        value: Some(Box::new(lifted)),
                    },
                    ty: rty,
                    span,
                }
            }
        } else {
            run(self, obj, idx)
        })
    }

    /// Evaluate an expression in lvalue/addressable position, preferring `@operator(&[])`
    /// over `@operator([])` for nested container indexing (e.g. `t["a"]["b"] = "ab"`).
    fn check_lvalue_expr(&mut self, expr: &Expr) -> TypedExpr {
        let span = expr.span;
        match &expr.kind {
            ExprKind::Ident(name) => {
                if let Some(binding) = self
                    .macro_expr_frames
                    .last()
                    .and_then(|f| f.get(name))
                    .and_then(|o| o.as_ref())
                    .cloned()
                {
                    return self.with_macro_binding_context(&binding, |this| {
                        this.check_lvalue_expr(&binding.expr)
                    });
                }
                self.check_expr(expr, None)
            }
            ExprKind::Field { base, name } => self.check_field(base, name, span),
            ExprKind::Index {
                base,
                index,
                from_end,
            } => {
                if let Some(te) = self.try_eval_const_index_expr(expr, base, None, span) {
                    return te;
                }
                let obj = self.check_lvalue_expr(base);
                let inner_ty = self.types.unwrap_optional(obj.ty);
                if !matches!(self.types.get(inner_ty).kind, TypeKind::Ptr(_))
                    && self.has_inline_operator(inner_ty, OperatorKind::IndexRef)
                {
                    let idx_hint = self.operator_index_param_ty(inner_ty);
                    let sw = core::mem::replace(&mut self.in_write_lhs, 0);
                    let idx = self.check_expr(index, idx_hint);
                    self.in_write_lhs = sw;
                    if !self.types.is_optional(obj.ty) && !self.types.is_optional(idx.ty) {
                        let (t_obj, ref_fid) = self
                            .unwrap_inline_for_operator(obj, OperatorKind::IndexRef, span)
                            .unwrap();
                        let (setup, obj_once, final_idx) =
                            self.prepare_operator_index(t_obj, idx, *from_end, span);
                        let ptr_call = self.build_operator_call(
                            ref_fid,
                            obj_once,
                            alloc::vec![final_idx],
                            span,
                        );
                        let deref_l = if self.types.is_optional(ptr_call.ty) {
                            self.lift_one_opt(ptr_call, span, |this, inner_ptr| {
                                let elem_ty =
                                    this.types.ptr_elem(inner_ptr.ty).unwrap_or(TypeId::INT);
                                TypedExpr {
                                    kind: TypedExprKind::Deref(Box::new(inner_ptr)),
                                    ty: elem_ty,
                                    span,
                                }
                            })
                        } else {
                            let elem_ty = self.types.ptr_elem(ptr_call.ty).unwrap_or(TypeId::INT);
                            TypedExpr {
                                kind: TypedExprKind::Deref(Box::new(ptr_call)),
                                ty: elem_ty,
                                span,
                            }
                        };
                        let dty = deref_l.ty;
                        return if setup.is_empty() {
                            deref_l
                        } else {
                            TypedExpr {
                                kind: TypedExprKind::BlockExpr {
                                    stmts: setup,
                                    value: Some(Box::new(deref_l)),
                                },
                                ty: dty,
                                span,
                            }
                        };
                    }
                }
                self.check_index_with_obj(obj, index, *from_end, span)
            }
            _ => self.check_expr(expr, None),
        }
    }

    fn try_eval_const_index_expr(
        &mut self,
        expr: &Expr,
        base: &Expr,
        expected: Option<TypeId>,
        span: Span,
    ) -> Option<TypedExpr> {
        if !(matches!(&base.kind, ExprKind::Ident(n) if n.starts_with('$'))
            || matches!(
                &base.kind,
                ExprKind::TypeProp { .. } | ExprKind::InitList(_)
            ))
        {
            return None;
        }
        let cv = self.eval_const_expr(expr)?;
        let explicit_elem_ty = if let ExprKind::Ident(n) = &base.kind
            && let Some(&bty) = self.ct_var_types.get(n)
        {
            self.types
                .array_info(bty)
                .map(|(e, _)| e)
                .or_else(|| self.types.vector_info(bty).map(|(e, _)| e))
                .or_else(|| self.types.slice_elem(bty))
        } else if let ExprKind::TypeProp { ty, prop } = &base.kind
            && prop == "values"
        {
            Some(self.resolve_type(ty))
        } else {
            None
        };
        Some(self.materialize_const_val(cv, explicit_elem_ty, expected, span))
    }

    fn resolve_field_eval_name(&mut self, name_expr: &Expr) -> Option<String> {
        if let Some(name) = self.eval_const_str_name(name_expr) {
            Some(name)
        } else if let Some(ConstVal::Member {
            owner_ty,
            field_idx,
        }) = self.eval_const_expr(name_expr)
            && let Some(ConstVal::String(b)) = self.eval_member_prop(owner_ty, field_idx, "name")
        {
            String::from_utf8(b).ok()
        } else {
            None
        }
    }

    fn check_lvalue_for_mutation(
        &mut self,
        raw_lhs: &Expr,
        mut_span: Span,
    ) -> Result<TypedExpr, ()> {
        match &raw_lhs.kind {
            ExprKind::Ident(name) => {
                if let Some(binding) = self
                    .macro_expr_frames
                    .last()
                    .and_then(|f| f.get(name))
                    .and_then(|o| o.as_ref())
                    .cloned()
                {
                    return self.with_macro_binding_context(&binding, |this| {
                        this.check_lvalue_for_mutation(&binding.expr, mut_span)
                    });
                }
                Ok(self.check_lvalue_expr(raw_lhs))
            }
            ExprKind::Unary {
                op: UnaryOp::Deref,
                expr: sub,
            } => {
                let ptr_name = Self::expr_display_name(sub);
                let sw = core::mem::replace(&mut self.in_write_lhs, 0);
                let saved_ao = core::mem::replace(&mut self.in_addr_of_operand, 0);
                let e = self.check_expr(sub, None);
                self.in_addr_of_operand = saved_ao;
                self.in_write_lhs = sw;
                if self.types.is_optional(e.ty) {
                    self.err(mut_span, "You cannot assign to a dereferenced optional.");
                    return Err(());
                }
                let elem = self.types.ptr_elem(e.ty).unwrap_or_else(|| {
                    self.err(
                        raw_lhs.span,
                        format!("cannot dereference `{}`", self.types.type_name(e.ty)),
                    );
                    TypeId::INT
                });
                if matches!(e.kind, TypedExprKind::Const(ConstVal::Null)) {
                    self.err(
                        sub.span,
                        "This value is known to be null so you cannot dereference it.",
                    );
                }
                if elem == TypeId::VOID {
                    self.err(raw_lhs.span, "cannot dereference `void*`");
                }
                Ok(self.wrap_deref_safety(e, elem, ptr_name, raw_lhs.span))
            }
            ExprKind::Field { base, name } => {
                let raw_base = self.check_lvalue_expr(base);
                if self.types.is_optional(raw_base.ty) {
                    self.err(mut_span, "You cannot assign to an optional value.");
                    return Err(());
                }
                Ok(self.check_field_typed(raw_base, name, raw_lhs.span))
            }
            ExprKind::FieldEval { base, name_expr } => {
                let resolved = self.resolve_field_eval_name(name_expr);
                let raw_base = self.check_lvalue_expr(base);
                if self.types.is_optional(raw_base.ty) {
                    self.err(mut_span, "You cannot assign to an optional value.");
                    return Err(());
                }
                if let Some(name) = resolved {
                    Ok(self.check_field_typed(raw_base, &name, raw_lhs.span))
                } else {
                    self.err(
                        name_expr.span,
                        "`$eval` member name must be a compile-time string",
                    );
                    Err(())
                }
            }
            _ => Ok(self.check_lvalue_expr(raw_lhs)),
        }
    }

    #[allow(clippy::too_many_arguments, clippy::result_large_err)]
    fn check_index_assign_target(
        &mut self,
        op: AssignOp,
        base: &Expr,
        index: &Expr,
        from_end: bool,
        rhs: &Expr,
        lhs_span: Span,
        span: Span,
    ) -> Result<TypedExpr, TypedExpr> {
        let obj = self.check_lvalue_expr(base);
        let inner_ty = self.types.unwrap_optional(obj.ty);
        if !matches!(self.types.get(inner_ty).kind, TypeKind::Ptr(_))
            && self.has_inline_operator(inner_ty, OperatorKind::IndexRef)
            && !(op == AssignOp::Assign
                && self.has_inline_operator(inner_ty, OperatorKind::IndexAssign))
        {
            let idx_hint = self.operator_index_param_ty(inner_ty);
            let sw = core::mem::replace(&mut self.in_write_lhs, 0);
            let idx = self.check_expr(index, idx_hint);
            self.in_write_lhs = sw;
            if !self.types.is_optional(obj.ty) && !self.types.is_optional(idx.ty) {
                let (t_obj, ref_fid) = self
                    .unwrap_inline_for_operator(obj, OperatorKind::IndexRef, span)
                    .unwrap();
                let (setup, obj_once, final_idx) =
                    self.prepare_operator_index(t_obj, idx, from_end, span);
                let ptr_call =
                    self.build_operator_call(ref_fid, obj_once, alloc::vec![final_idx], span);
                let elem_ty = self.types.ptr_elem(ptr_call.ty).unwrap_or(TypeId::INT);
                let deref_l = TypedExpr {
                    kind: TypedExprKind::Deref(Box::new(ptr_call)),
                    ty: elem_ty,
                    span,
                };
                return Err(if setup.is_empty() {
                    deref_l
                } else {
                    TypedExpr {
                        kind: TypedExprKind::BlockExpr {
                            stmts: setup,
                            value: Some(Box::new(deref_l)),
                        },
                        ty: elem_ty,
                        span,
                    }
                });
            }
        }
        if !matches!(self.types.get(inner_ty).kind, TypeKind::Ptr(_))
            && self.has_inline_operator(inner_ty, OperatorKind::IndexAssign)
            && (op == AssignOp::Assign || self.has_inline_operator(inner_ty, OperatorKind::Index))
        {
            if let Some(set_fid) = self.find_operator(inner_ty, OperatorKind::IndexAssign)
                && self.fn_sigs[set_fid.0 as usize]
                    .params
                    .first()
                    .is_some_and(|p| self.types.is_ptr(p.ty))
                && !self.is_mutable_lvalue(&obj)
            {
                if let Some(outer_ty) = self.index_rvalue_receiver_ty(base) {
                    self.err(
                        lhs_span,
                        format!(
                            "'@operator(&[])' is not defined for '{}'.",
                            super::eval::short_type_display(&self.types, outer_ty)
                        ),
                    );
                } else if self.is_const_write_target(&obj) {
                    self.err(lhs_span, "cannot assign through non-lvalue expression");
                }
            }
            let idx_hint = self.operator_index_param_ty(inner_ty);
            let sw = core::mem::replace(&mut self.in_write_lhs, 0);
            let idx = self.check_expr(index, idx_hint);
            self.in_write_lhs = sw;
            let run = |this: &mut Self, target: TypedExpr, idx_val: TypedExpr| -> TypedExpr {
                if op == AssignOp::Assign {
                    let (t_obj, set_fid) = this
                        .unwrap_inline_for_operator(target, OperatorKind::IndexAssign, span)
                        .unwrap();
                    let (setup, obj_once, final_idx) =
                        this.prepare_operator_index(t_obj, idx_val, from_end, span);
                    let val_expected = this.fn_sigs[set_fid.0 as usize].params.get(2).map(|p| p.ty);
                    let sw_r = core::mem::replace(&mut this.in_write_lhs, 0);
                    let val = this.check_expr(rhs, val_expected);
                    this.in_write_lhs = sw_r;
                    let call = if this.types.is_optional(val.ty)
                        && !val_expected.is_some_and(|t| this.types.is_optional(t))
                    {
                        this.lift_one_opt(val, span, |this2, iv| {
                            this2.build_operator_call(
                                set_fid,
                                obj_once,
                                alloc::vec![final_idx, iv],
                                span,
                            )
                        })
                    } else {
                        this.build_operator_call(
                            set_fid,
                            obj_once,
                            alloc::vec![final_idx, val],
                            span,
                        )
                    };
                    let rty = call.ty;
                    return if setup.is_empty() {
                        call
                    } else {
                        TypedExpr {
                            kind: TypedExprKind::BlockExpr {
                                stmts: setup,
                                value: Some(Box::new(call)),
                            },
                            ty: rty,
                            span,
                        }
                    };
                }
                let bin_op = assign_to_binary_op(op);
                this.emit_op_index_mutate_inner(
                    target,
                    idx_val,
                    from_end,
                    bin_op,
                    Some(rhs),
                    false,
                    span,
                )
            };
            return Ok(if self.types.is_optional(obj.ty) {
                self.lift_opt_lvalue_in_place(obj, span, |this, inner_obj| {
                    if this.types.is_optional(idx.ty) {
                        this.lift_one_opt(idx, span, |this2, inner_idx| {
                            run(this2, inner_obj, inner_idx)
                        })
                    } else {
                        run(this, inner_obj, idx)
                    }
                })
            } else if self.types.is_optional(idx.ty) {
                let (setup, obj_once) = self.stabilize_lvalue(obj, span);
                let lifted =
                    self.lift_one_opt(idx, span, |this, inner_idx| run(this, obj_once, inner_idx));
                let rty = lifted.ty;
                if setup.is_empty() {
                    lifted
                } else {
                    TypedExpr {
                        kind: TypedExprKind::BlockExpr {
                            stmts: setup,
                            value: Some(Box::new(lifted)),
                        },
                        ty: rty,
                        span,
                    }
                }
            } else {
                run(self, obj, idx)
            });
        }
        if op == AssignOp::Assign
            && !matches!(self.types.get(inner_ty).kind, TypeKind::Ptr(_))
            && !self.types.is_optional(obj.ty)
            && let Some(entries) = self
                .macro_operators
                .get(&(inner_ty, OperatorKind::IndexAssign, false))
                .cloned()
            && let Some((mmod, munit, mdecl)) = entries.into_iter().next()
        {
            let idx_arg = CallArg {
                name: None,
                name_expr: None,
                is_splat: false,
                value: index.clone(),
                span: index.span,
                text: String::new(),
            };
            let rhs_arg = CallArg {
                name: None,
                name_expr: None,
                is_splat: false,
                value: rhs.clone(),
                span: rhs.span,
                text: String::new(),
            };
            return Ok(self.expand_macro_call(
                (&mmod, munit),
                &mdecl,
                Some(obj),
                &[idx_arg, rhs_arg],
                None,
                None,
                span,
            ));
        }
        let idx = self.check_expr(index, Some(TypeId::ISZ));
        Err(self.check_index_typed(obj, idx, from_end, lhs_span))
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

fn assign_to_binary_op(op: AssignOp) -> BinaryOp {
    match op {
        AssignOp::AddAssign => BinaryOp::Add,
        AssignOp::SubAssign => BinaryOp::Sub,
        AssignOp::MulAssign => BinaryOp::Mul,
        AssignOp::DivAssign => BinaryOp::Div,
        AssignOp::ModAssign => BinaryOp::Mod,
        AssignOp::ShlAssign => BinaryOp::Shl,
        AssignOp::ShrAssign => BinaryOp::Shr,
        AssignOp::BitAndAssign => BinaryOp::BitAnd,
        AssignOp::BitOrAssign => BinaryOp::BitOr,
        AssignOp::BitXorAssign => BinaryOp::BitXor,
        AssignOp::CtConcatEq => BinaryOp::CtConcat,
        AssignOp::Assign => unreachable!(),
    }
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

impl Analyzer {
    fn index_rvalue_receiver_ty(&mut self, expr: &Expr) -> Option<TypeId> {
        match &expr.kind {
            ExprKind::Ident(name) => {
                let binding = self
                    .macro_expr_frames
                    .last()
                    .and_then(|f| f.get(name))
                    .and_then(|o| o.as_ref())
                    .cloned()?;
                self.with_macro_binding_context(&binding, |this| {
                    this.index_rvalue_receiver_ty(&binding.expr)
                })
            }
            ExprKind::Index { base, .. } => {
                let (b_ty, _) = self.with_speculative_probe(|this| this.check_expr(base, None).ty);
                let ty = self.types.unwrap_optional(b_ty);
                let ty = self.types.ptr_elem(ty).unwrap_or(ty);
                (!self.has_inline_operator(ty, OperatorKind::IndexRef)
                    && self.has_inline_operator(ty, OperatorKind::Index))
                .then_some(ty)
            }
            _ => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn check_swizzle_assign(
        &mut self,
        op: AssignOp,
        bobj: TypedExpr,
        elem_ty: TypeId,
        name: &str,
        lanes: Vec<u8>,
        rhs: &Expr,
        span: Span,
    ) -> TypedExpr {
        let mut seen = 0u32;
        let mut dup = false;
        for &lane in &lanes {
            let bit = 1u32 << lane;
            if seen & bit != 0 {
                dup = true;
            }
            seen |= bit;
        }
        if dup {
            let msg = format!("duplicate lane in swizzle assignment `.{name}`");
            if self.in_defined_probe {
                self.fatal_err(span, msg);
            } else {
                self.err(span, msg);
            }
        }
        self.check_lvalue_write_allowed(&bobj, span);
        if op != AssignOp::Assign {
            self.check_out_param_read(&bobj, span);
        }
        if !self.is_mutable_lvalue(&bobj) {
            self.err(
                span,
                "cannot assign to non-lvalue or constant vector swizzle",
            );
        }
        let swiz_ty = self.types.make_vector(elem_ty, lanes.len() as u64);
        let sw = core::mem::replace(&mut self.in_write_lhs, 0);
        let r = self.check_expr(rhs, Some(swiz_ty));
        self.in_write_lhs = sw;
        if op == AssignOp::Assign {
            let r = self.coerce_expr(r, swiz_ty);
            return TypedExpr {
                kind: TypedExprKind::VectorSwizzleAssign {
                    base: Box::new(bobj),
                    lanes,
                    rhs: Box::new(r),
                },
                ty: swiz_ty,
                span,
            };
        }
        let r = self.coerce_vector_operand(r, swiz_ty);
        let (setup, bobj_once) = self.stabilize_lvalue(bobj, span);
        let bin_op = assign_to_binary_op(op);
        let cur = TypedExpr {
            kind: TypedExprKind::VectorSwizzle {
                base: Box::new(bobj_once.clone()),
                lanes: lanes.clone(),
            },
            ty: swiz_ty,
            span,
        };
        let final_rhs = TypedExpr {
            kind: TypedExprKind::Binary {
                op: bin_op,
                lhs: Box::new(cur),
                rhs: Box::new(r),
            },
            ty: swiz_ty,
            span,
        };
        let assign = TypedExpr {
            kind: TypedExprKind::VectorSwizzleAssign {
                base: Box::new(bobj_once),
                lanes,
                rhs: Box::new(final_rhs),
            },
            ty: swiz_ty,
            span,
        };
        if setup.is_empty() {
            assign
        } else {
            TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts: setup,
                    value: Some(Box::new(assign)),
                },
                ty: swiz_ty,
                span,
            }
        }
    }

    fn check_designated_seq_init(
        &mut self,
        elems: &[InitElem],
        base: TypeId,
        elem: TypeId,
        len: u64,
        target_ty: TypeId,
        span: Span,
    ) -> TypedExpr {
        let esz = self.types.size_of(elem);
        let mut raw_fields = Vec::new();
        let mut has_opt = false;
        let mut idx = 0u64;
        for el in elems {
            match &el.designator {
                Some(Designator::IndexRange(first, _)) | Some(Designator::Index(first)) => {
                    let Some(lo) = self.designator_index(first) else {
                        continue;
                    };
                    let hi = if let Some(Designator::IndexRange(_, last)) = &el.designator {
                        let Some(hi) = self.designator_index(last) else {
                            continue;
                        };
                        hi
                    } else {
                        lo
                    };
                    if hi < lo || hi >= len {
                        self.err(
                            el.span,
                            format!(
                                "array designator range `{lo}..{hi}` out of bounds for length {len}"
                            ),
                        );
                        continue;
                    }
                    for i in lo..=hi {
                        let ce = self.check_expr(&el.value, Some(elem));
                        if self.types.is_optional(ce.ty) && !self.types.is_optional(elem) {
                            has_opt = true;
                        }
                        if let Some(off) = i.checked_mul(esz) {
                            raw_fields.push((off, None, elem, ce, Vec::new()));
                        }
                    }
                    idx = hi + 1;
                }
                Some(des) => {
                    for (off, fty, bf, picks) in self.resolve_designator_paths(base, des) {
                        let ce = self.check_expr(&el.value, Some(fty));
                        if self.types.is_optional(ce.ty) && !self.types.is_optional(fty) {
                            has_opt = true;
                        }
                        raw_fields.push((off, bf, fty, ce, picks));
                    }
                }
                None => {
                    if idx < len {
                        let ce = self.check_expr(&el.value, Some(elem));
                        if self.types.is_optional(ce.ty) && !self.types.is_optional(elem) {
                            has_opt = true;
                        }
                        raw_fields.push((idx * esz, None, elem, ce, Vec::new()));
                        idx += 1;
                    } else {
                        self.err(
                            el.span,
                            format!("Too many elements in initializer, expected {len}."),
                        );
                    }
                }
            }
        }
        if has_opt {
            return self.lift_opt_struct_init(raw_fields, target_ty, span);
        }
        let fields = raw_fields
            .into_iter()
            .map(|(off, bf, fty, ce, picks)| FieldInit {
                unions: picks.into(),
                ..FieldInit::new(off, bf, self.coerce_expr(ce, fty))
            })
            .collect();
        TypedExpr {
            kind: TypedExprKind::StructLit { fields },
            ty: target_ty,
            span,
        }
    }
}

fn collect_bound_ellipsis_params(
    mdecl: &MacroDecl,
    bound: &[bool],
) -> alloc::collections::BTreeSet<String> {
    let mut out = alloc::collections::BTreeSet::new();
    for (i, mp) in mdecl.params.iter().enumerate() {
        if bound.get(i).copied().unwrap_or(false) && mp.is_optional_ellipsis {
            out.insert(mp.name.clone());
        }
    }
    out
}
