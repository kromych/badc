//! Binary operations, pointer arithmetic, and comparisons.

use super::super::comptime_val::*;
use super::{FnAnalyzer, ResultLoc, after_effects, known_bool};
use crate::zig::ast::*;
use crate::zig::hir::*;
use crate::zig::span::Span;
use crate::zig::types::*;
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;

impl<'a> FnAnalyzer<'a> {
    pub(super) fn check_binary(
        &mut self,
        op: BinaryOp,
        lhs_expr: ExprId,
        rhs_expr: ExprId,
        rl: &ResultLoc,
        span: Span,
    ) -> HirExpr {
        // A folded arithmetic result keeps its own type under a hint.
        let target_ty = match rl {
            ResultLoc::Hint(_) => None,
            _ => rl.ty(),
        };
        // `++`, `**` and `||` are comptime operations on comptime-known operands.
        if matches!(
            op,
            BinaryOp::ArrayCat | BinaryOp::ArrayMul | BinaryOp::ErrorMerge
        ) {
            let (lv, rv) = if op == BinaryOp::ErrorMerge {
                let Some(a) = self.eval_comptime_checked(lhs_expr, None, self.expr_span(lhs_expr))
                else {
                    return self.void_expr(span);
                };
                let Some(b) = self.eval_comptime_checked(rhs_expr, None, self.expr_span(rhs_expr))
                else {
                    return self.void_expr(span);
                };
                (a, b)
            } else {
                let lhs = self.check_expr(lhs_expr, None);
                let left = self
                    .bound_constant(lhs_expr)
                    .or_else(|| self.constant_operand(&lhs));
                if op == BinaryOp::ArrayCat {
                    let rhs = self.check_expr(rhs_expr, None);
                    let right = self
                        .bound_constant(rhs_expr)
                        .or_else(|| self.constant_operand(&rhs));
                    match (left, right) {
                        (Some(l), Some(r)) => (l, r),
                        (l, r) => {
                            return self.check_runtime_cat(
                                [(lhs_expr, lhs, l), (rhs_expr, rhs, r)],
                                1,
                                span,
                            );
                        }
                    }
                } else {
                    let count = self.eval_comptime_checked(
                        rhs_expr,
                        Some(TypeId::USIZE),
                        self.expr_span(rhs_expr),
                    );
                    let Some(n) =
                        count.and_then(|v| self.sema.checked_usize(self.file, rhs_expr, v))
                    else {
                        return self.void_expr(span);
                    };
                    let Some(l) = left else {
                        let Some(count) = n.as_usize() else {
                            return self.void_expr(span);
                        };
                        return self.check_runtime_cat([(lhs_expr, lhs, None)], count as u64, span);
                    };
                    (l, n)
                }
            };
            let diags = self.sema.reports;
            return match self.sema.eval_binary_values(self.file, span, op, lv, rv) {
                super::super::eval::EvalFlow::Value(cv) => {
                    // Keep the typed elements available for a subsequent
                    // concatenation or destructuring, including narrowings.
                    if let Some(h) = self.const_global_expr(&cv, None, target_ty, span) {
                        return h;
                    }
                    self.comptime_to_hir(cv, target_ty, span)
                }
                _ => {
                    if self.sema.reports == diags {
                        let msg = "unable to evaluate comptime expression";
                        self.sema.err(self.file, span, msg);
                    }
                    self.void_expr(span)
                }
            };
        }

        // `orelse`: `opt orelse default`
        if op == BinaryOp::Orelse {
            let l = self.check_expr(lhs_expr, None);
            // A present C pointer is its own payload. Keep its checked
            // address and effects instead of rebuilding a pointer literal.
            if self.sema.types.is_c_ptr(l.ty)
                && !matches!(rl, ResultLoc::Ref(_))
                && let Some(cv) = self.known_operand(&l)
                && !self.sema.null_unknown(&cv.val)
                && matches!(
                    self.sema.c_pointer_optional(cv).val,
                    ComptimeVal::Optional(Some(_))
                )
            {
                return self.check_branch(l, rl.ty());
            }
            if let Some(taken) = self.unwrap_taken_branch(&l, None, rhs_expr, rl, span, true) {
                return Self::after_operand(l, taken);
            }
            // An optional or a C pointer; `null orelse b` is `b`.
            let (inner_ty, c_ptr) = match self.sema.types.get(l.ty) {
                TypeKind::Optional(c) => (*c, false),
                TypeKind::Pointer(p) if p.size == PtrSize::C => (l.ty, true),
                TypeKind::Null => return self.check_expr_rl(rhs_expr, rl),
                _ => {
                    let name = self.sema.types.type_name(l.ty);
                    let msg = format!("expected optional type, found `{name}`");
                    self.sema.err(self.file, span, msg);
                    return self.void_expr(span);
                }
            };
            let tmp = self.alloc_local(String::from("__orelse"), l.ty, false, None, span);
            let held = HirExpr {
                kind: HirExprKind::Local(tmp),
                ty: l.ty,
                span,
            };
            let unwrapped = self.payload_hir(held.clone(), inner_ty, c_ptr, span);
            let unwrapped = self.check_branch(unwrapped, rl.ty());
            let inner_ty = unwrapped.ty;
            let r = self.check_expr_rl(rhs_expr, rl);
            let r = self.check_branch(r, rl.ty());
            let discard = *rl == ResultLoc::Discard;
            let res_ty = if discard {
                TypeId::VOID
            } else if r.ty == TypeId::NORETURN {
                inner_ty
            } else {
                let l_peer = self.peer_of(&unwrapped, self.expr_span(lhs_expr));
                let r_peer = self.peer_of(&r, self.expr_span(rhs_expr));
                self.merge_type(target_ty, span, l_peer, r_peer)
            };
            let unwrap = match discard {
                true => self.discard_value(unwrapped),
                false => self.coerce_hir(unwrapped, res_ty),
            };
            let r_coerced = if r.ty == TypeId::NORETURN {
                r
            } else {
                self.coerce_hir(r, res_ty)
            };
            let cond = self.non_null_hir(held, c_ptr, span);
            return HirExpr {
                kind: HirExprKind::Block(HirBlock {
                    label: None,
                    stmts: vec![HirStmt::InitLocal {
                        local: tmp,
                        value: Some(l),
                        span,
                    }],
                    result: Some(Box::new(HirExpr {
                        kind: HirExprKind::If {
                            cond: Box::new(cond),
                            then_expr: Box::new(unwrap),
                            else_expr: Some(Box::new(r_coerced)),
                        },
                        ty: res_ty,
                        span,
                    })),
                    ty: res_ty,
                    span,
                }),
                ty: res_ty,
                span,
            };
        }

        // Comparisons & equality: propagate enum/union target type across `==` / `!=`
        let lhs_is_lit = matches!(
            self.sema.files[self.file.0 as usize]
                .ast
                .expr(lhs_expr)
                .kind,
            ExprKind::EnumLiteral(_)
        );
        let rhs_is_lit = matches!(
            self.sema.files[self.file.0 as usize]
                .ast
                .expr(rhs_expr)
                .kind,
            ExprKind::EnumLiteral(_)
        );

        let (l, r) = if lhs_is_lit && !rhs_is_lit {
            let rv = self.check_expr(rhs_expr, None);
            let lt = match self.sema.types.get(rv.ty) {
                TypeKind::Union(u) => u.tag_ty.or(Some(rv.ty)),
                _ => Some(rv.ty),
            };
            let lv = self.check_expr(lhs_expr, lt);
            (lv, rv)
        } else if rhs_is_lit && !lhs_is_lit {
            let lv = self.check_expr(lhs_expr, None);
            let rt = match self.sema.types.get(lv.ty) {
                TypeKind::Union(u) => u.tag_ty.or(Some(lv.ty)),
                TypeKind::ErrorUnion { err, .. } if matches!(op, BinaryOp::Eq | BinaryOp::Ne) => {
                    Some(*err)
                }
                _ => Some(lv.ty),
            };
            let rv = self.check_expr(rhs_expr, rt);
            (lv, rv)
        } else if matches!(op, BinaryOp::Shl | BinaryOp::ShlSat | BinaryOp::Shr) {
            let lv = self.check_expr(lhs_expr, None);
            // The amount of `<<` and `>>` has the result type `Log2Int(@TypeOf(lhs))`.
            let amount_ty = (op != BinaryOp::ShlSat).then(|| self.sema.types.log2_int_type(lv.ty));
            let rv = self.check_expr(rhs_expr, amount_ty.flatten());
            let rv = match amount_ty.flatten() {
                Some(t) => self.coerce_hir(rv, t),
                None => rv,
            };
            (lv, rv)
        } else {
            let logical = matches!(op, BinaryOp::And | BinaryOp::Or);
            let lv = self.check_expr(lhs_expr, logical.then_some(TypeId::BOOL));
            // Check the left operand once. Keep its effects even when it
            // decides the branch and the right operand is unreachable.
            if logical && let Some(b) = known_bool(&lv).or_else(|| self.const_value(&lv)?.as_bool())
            {
                let rest = if b == (op == BinaryOp::Or) {
                    HirExpr {
                        kind: HirExprKind::Bool(b),
                        ty: TypeId::BOOL,
                        span,
                    }
                } else {
                    let rv = self.check_expr(rhs_expr, Some(TypeId::BOOL));
                    self.coerce_hir(rv, TypeId::BOOL)
                };
                return after_effects(lv, rest);
            }
            let is_cmp = matches!(
                op,
                BinaryOp::Eq
                    | BinaryOp::Ne
                    | BinaryOp::Lt
                    | BinaryOp::Le
                    | BinaryOp::Gt
                    | BinaryOp::Ge
            );
            let offset = matches!(self.sema.types.get(lv.ty), TypeKind::Pointer(_))
                && matches!(op, BinaryOp::Add | BinaryOp::Sub);
            let elem = self.sema.types.scalar_type(lv.ty);
            let rhs_target =
                if offset || self.sema.types.is_int(elem) || self.sema.types.is_float(elem) {
                    // Numeric operands resolve as peers. A pointer offset coerces
                    // to usize after its expression is checked.
                    None
                } else if let TypeKind::ErrorUnion { err, .. } = self.sema.types.get(lv.ty)
                    && is_cmp
                {
                    Some(*err)
                } else if is_cmp {
                    // Compared operands resolve as peers: `*T` and `?*T` are `?*T`.
                    None
                } else {
                    Some(lv.ty)
                };
            let mut rv = self.check_expr(rhs_expr, rhs_target);
            // A comptime-known right operand of `and` and `or` is a constant
            // operand, whose value decides the result in `binary_hir`.
            if logical
                && known_bool(&rv).is_none()
                && let Some(b) = self.const_value(&rv).and_then(|v| v.as_bool())
            {
                let kind = HirExprKind::Bool(b);
                let span = rv.span;
                rv = after_effects(
                    rv,
                    HirExpr {
                        kind,
                        ty: TypeId::BOOL,
                        span,
                    },
                );
            }
            (lv, rv)
        };
        // A comptime-only operation keeps its own precision until its
        // result is coerced. Use the checked operands, including a known
        // shift amount of any integer type.
        let shift = matches!(op, BinaryOp::Shl | BinaryOp::ShlSat | BinaryOp::Shr);
        let tagged = |ty, tag| matches!(self.sema.types.get(ty), TypeKind::Union(u) if u.tag_ty == Some(tag));
        let tag_cmp =
            matches!(op, BinaryOp::Eq | BinaryOp::Ne) && (tagged(l.ty, r.ty) || tagged(r.ty, l.ty));
        if (tag_cmp || self.sema.comptime_only(l.ty) && (shift || self.sema.comptime_only(r.ty)))
            && let (Some(lv), Some(rv)) = (self.known_operand(&l), self.known_operand(&r))
        {
            return match self.sema.eval_binary_values(self.file, span, op, lv, rv) {
                super::super::eval::EvalFlow::Value(cv) => {
                    let result = self.comptime_to_hir(cv, target_ty, span);
                    Self::after_operand(l, Self::after_operand(r, result))
                }
                _ => self.void_expr(span),
            };
        }
        self.binary_operation(op, (l, lhs_expr), (r, rhs_expr), span)
    }

    /// Fold a checked, nonnumeric equality while both operands still
    /// carry the payload or discriminant that runtime lowering extracts.
    fn fold_equality(
        &mut self,
        op: BinaryOp,
        l: &HirExpr,
        r: &HirExpr,
        span: Span,
    ) -> Option<HirExpr> {
        let (x, y) = (self.known_operand(l)?, self.known_operand(r)?);
        if self.sema.null_unknown(&x.val) || self.sema.null_unknown(&y.val) {
            return None;
        }
        match self.sema.eval_binary_values(self.file, span, op, x, y) {
            super::super::eval::EvalFlow::Value(v) if v.ty == TypeId::BOOL => {
                Some(self.folded_operand(v, span))
            }
            _ => None,
        }
    }

    /// `l op r` of the checked operands of `lhs_expr op rhs_expr`, which an
    /// operator and a compound assignment share.
    pub(super) fn binary_operation(
        &mut self,
        op: BinaryOp,
        (mut l, lhs_expr): (HirExpr, ExprId),
        (mut r, rhs_expr): (HirExpr, ExprId),
        span: Span,
    ) -> HirExpr {
        let vector_like = |s: &Self, t| {
            matches!(
                s.sema.types.get(t),
                TypeKind::Vector(_) | TypeKind::Array(_)
            )
        };
        let optional = |s: &Self, t| matches!(s.sema.types.get(t), TypeKind::Optional(_));
        if !optional(self, l.ty)
            && !optional(self, r.ty)
            && vector_like(self, l.ty) != vector_like(self, r.ty)
        {
            let (lt, rt) = (
                self.sema.types.type_name(l.ty),
                self.sema.types.type_name(r.ty),
            );
            let msg = format!("mixed scalar and vector operands: `{lt}` and `{rt}`");
            let (lnote, rnote) = if vector_like(self, l.ty) {
                ("vector here", "scalar here")
            } else {
                ("scalar here", "vector here")
            };
            let notes = vec![(l.span, lnote.into()), (r.span, rnote.into())];
            self.sema.err_with_notes(self.file, span, &msg, notes);
        }

        // Convert each tagged union to its enum before resolving peers. A
        // known union such as @typeInfo(T) may have no runtime representation.
        if matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
            if let TypeKind::Union(u) = self.sema.types.get(l.ty)
                && let Some(tag) = u.tag_ty
            {
                l = self.coerce_hir(l, tag);
            }
            if let TypeKind::Union(u) = self.sema.types.get(r.ty)
                && let Some(tag) = u.tag_ty
            {
                r = self.coerce_hir(r, tag);
            }
        }

        // An error union equals an error when it holds it: its error code, 0
        // for a payload, is the error's.
        let is_eu =
            |s: &Self, t: TypeId| matches!(s.sema.types.get(t), TypeKind::ErrorUnion { .. });
        let is_set = |s: &Self, t: TypeId| {
            matches!(
                s.sema.types.get(t),
                TypeKind::ErrorSet(_) | TypeKind::AnyError
            )
        };
        if matches!(op, BinaryOp::Eq | BinaryOp::Ne)
            && (is_eu(self, l.ty) && is_set(self, r.ty) || is_set(self, l.ty) && is_eu(self, r.ty))
        {
            if let Some(h) = self.fold_equality(op, &l, &r, span) {
                return Self::after_operand(l, Self::after_operand(r, h));
            }
            let code = |e: HirExpr, s: &Self| {
                let e = match s.sema.types.get(e.ty) {
                    TypeKind::ErrorUnion { err, .. } => HirExpr {
                        ty: *err,
                        kind: HirExprKind::ErrorUnionCode(Box::new(e)),
                        span,
                    },
                    _ => e,
                };
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::IntToInt,
                        operand: Box::new(e),
                    },
                    ty: TypeId::U16,
                    span,
                }
            };
            let (lc, rc) = (code(l, self), code(r, self));
            let hop = if op == BinaryOp::Eq {
                HirBinOp::Eq
            } else {
                HirBinOp::Ne
            };
            return HirExpr {
                kind: HirExprKind::Binary {
                    op: hop,
                    lhs: Box::new(lc),
                    rhs: Box::new(rc),
                },
                ty: TypeId::BOOL,
                span,
            };
        }

        if matches!(
            op,
            BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
        ) {
            for h in [&mut l, &mut r] {
                if self.sema.types.is_float(h.ty)
                    && !matches!(h.kind, HirExprKind::Float(_))
                    && let Some(ComptimeVal::Float(f)) = self.const_value(h)
                {
                    *h = self.float_lit(f, h.ty, h.span);
                }
            }
        }
        // Optional == null or null == Optional
        if matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
            let l_null = l.ty == TypeId::NULL || self.is_null_literal(lhs_expr);
            let r_null = r.ty == TypeId::NULL || self.is_null_literal(rhs_expr);
            if (optional(self, l.ty) && r_null || l_null && optional(self, r.ty))
                && let Some(h) = self.fold_equality(op, &l, &r, span)
            {
                return Self::after_operand(l, Self::after_operand(r, h));
            }
            if matches!(self.sema.types.get(l.ty), TypeKind::Optional(_)) && r_null {
                let is_some = HirExpr {
                    kind: HirExprKind::OptionalIsSome(Box::new(l)),
                    ty: TypeId::BOOL,
                    span,
                };
                return if op == BinaryOp::Eq {
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: HirUnaryOp::Not,
                            operand: Box::new(is_some),
                        },
                        ty: TypeId::BOOL,
                        span,
                    }
                } else {
                    is_some
                };
            }
            if l_null && matches!(self.sema.types.get(r.ty), TypeKind::Optional(_)) {
                let is_some = HirExpr {
                    kind: HirExprKind::OptionalIsSome(Box::new(r)),
                    ty: TypeId::BOOL,
                    span,
                };
                return if op == BinaryOp::Eq {
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: HirUnaryOp::Not,
                            operand: Box::new(is_some),
                        },
                        ty: TypeId::BOOL,
                        span,
                    }
                } else {
                    is_some
                };
            }
            // Numeric comparisons use the integer range or the known float
            // operand before resolving a common type.
            let number = |ty| self.sema.types.is_int(ty) || self.sema.types.is_float(ty);
            if number(l.ty) && number(r.ty) {
                return self.binary_hir(op, l, r, span);
            }
            if let Some(msg) = self.sema.operand_fault(op, l.ty, r.ty) {
                self.sema.err(self.file, span, msg);
                return self.void_expr(span);
            }
            let (l_at, r_at) = (self.expr_span(lhs_expr), self.expr_span(rhs_expr));
            let pty = self.peer(span, self.peer_of(&l, l_at), self.peer_of(&r, r_at));
            if let Some(msg) = self.sema.peer_fault(op, (l.ty, r.ty), pty) {
                self.sema.err(self.file, span, msg);
                return HirExpr {
                    kind: HirExprKind::Bool(false),
                    ty: TypeId::BOOL,
                    span,
                };
            }
            if matches!(
                self.sema.types.get(pty),
                TypeKind::ErrorSet(_)
                    | TypeKind::AnyError
                    | TypeKind::Enum(_)
                    | TypeKind::Optional(_)
            ) && let Some(h) = self.fold_equality(op, &l, &r, span)
            {
                return Self::after_operand(l, Self::after_operand(r, h));
            }
        }

        if matches!(op, BinaryOp::Add | BinaryOp::Sub)
            && self.sema.is_non_slice_ptr(l.ty)
            && !self.sema.is_non_slice_ptr(r.ty)
            && self.sema.operand_fault(op, l.ty, r.ty).is_none()
        {
            let r = self.coerce_hir(r, TypeId::USIZE);
            return self.binary_hir(op, l, r, span);
        }
        self.binary_hir(op, l, r, span)
    }

    /// `e` is the literal `null`, which no declaration may shadow.
    fn is_null_literal(&self, e: ExprId) -> bool {
        self.sema.is_bare_ident(self.file, e, "null")
    }

    /// Element `index` of `base`, of type `elem`, whose layout is resolved
    /// as Zig's `elemPtr` and `elemVal` resolve it to address the element.
    pub(super) fn elem_hir(
        &mut self,
        base: HirExpr,
        index: HirExpr,
        elem: TypeId,
        span: Span,
    ) -> HirExpr {
        self.sema.ensure_type_laid_out(elem);
        HirExpr {
            kind: HirExprKind::Index {
                base: Box::new(base),
                index: Box::new(index),
            },
            ty: elem,
            span,
        }
    }

    /// The pointer `n` elements past `ptr`, or before it with `op` a
    /// subtraction: the elements' layout is resolved, as Zig's
    /// `analyzeArithmetic` resolves it to size them.
    fn ptr_offset(&mut self, op: HirBinOp, ptr: HirExpr, n: HirExpr, span: Span) -> HirExpr {
        self.sema.ensure_pointee_layout(ptr.ty);
        let index = self
            .const_value(&n)
            .and_then(|v| u64::try_from(v.as_int()?).ok());
        let ty = self.sema.types.offset_ptr(ptr.ty, index);
        let n = self.coerce_hir(n, TypeId::USIZE);
        HirExpr {
            kind: HirExprKind::Binary {
                op,
                lhs: Box::new(ptr),
                rhs: Box::new(n),
            },
            ty,
            span,
        }
    }

    /// The run-time `l op r` of two checked operands: pointer arithmetic,
    /// shifts, folded comparisons, or the operation in their peer type.
    pub(super) fn binary_hir(
        &mut self,
        op: BinaryOp,
        l: HirExpr,
        r: HirExpr,
        span: Span,
    ) -> HirExpr {
        let hop = match op {
            BinaryOp::Add => HirBinOp::Add,
            BinaryOp::AddWrap => HirBinOp::AddWrap,
            BinaryOp::AddSat => HirBinOp::AddSat,
            BinaryOp::Sub => HirBinOp::Sub,
            BinaryOp::SubWrap => HirBinOp::SubWrap,
            BinaryOp::SubSat => HirBinOp::SubSat,
            BinaryOp::Mul => HirBinOp::Mul,
            BinaryOp::MulWrap => HirBinOp::MulWrap,
            BinaryOp::MulSat => HirBinOp::MulSat,
            BinaryOp::Div => HirBinOp::Div,
            BinaryOp::Rem => HirBinOp::Rem,
            BinaryOp::BitAnd => HirBinOp::BitAnd,
            BinaryOp::BitOr => HirBinOp::BitOr,
            BinaryOp::BitXor => HirBinOp::BitXor,
            BinaryOp::Shl => HirBinOp::Shl,
            BinaryOp::ShlSat => HirBinOp::ShlSat,
            BinaryOp::Shr => HirBinOp::Shr,
            BinaryOp::Eq => HirBinOp::Eq,
            BinaryOp::Ne => HirBinOp::Ne,
            BinaryOp::Lt => HirBinOp::Lt,
            BinaryOp::Le => HirBinOp::Le,
            BinaryOp::Gt => HirBinOp::Gt,
            BinaryOp::Ge => HirBinOp::Ge,
            BinaryOp::And => HirBinOp::LogAnd,
            BinaryOp::Or => HirBinOp::LogOr,
            BinaryOp::ArrayCat | BinaryOp::ArrayMul | BinaryOp::ErrorMerge | BinaryOp::Orelse => {
                unreachable!("check_binary handles {op:?} before ordinary binary operations")
            }
        };

        if let Some(msg) = self.sema.operand_fault(op, l.ty, r.ty) {
            self.sema.err(self.file, span, msg);
            return self.void_expr(span);
        }
        if hop == HirBinOp::Sub
            && self.sema.is_non_slice_ptr(l.ty)
            && self.sema.is_non_slice_ptr(r.ty)
        {
            return self.ptr_diff(l, r, span);
        }
        if matches!(hop, HirBinOp::Add | HirBinOp::Sub)
            && matches!(self.sema.types.get(l.ty), TypeKind::Pointer(_))
        {
            return self.ptr_offset(hop, l, r, span);
        }

        if matches!(hop, HirBinOp::Shl | HirBinOp::ShlSat | HirBinOp::Shr) {
            if l.ty == TypeId::COMPTIME_INT {
                let msg = "LHS of shift must be a fixed-width integer type, or RHS must be comptime-known";
                self.sema.err(self.file, span, msg);
                return self.void_expr(span);
            }
            let lty = l.ty;
            let r = match hop {
                HirBinOp::ShlSat => match self.saturating_shift_amount(lty, r) {
                    Some(r) => r,
                    None => return self.void_expr(span),
                },
                _ => r,
            };
            if let Some(h) = self.fold_numeric(op, &l, &r, span) {
                return Self::after_operand(l, Self::after_operand(r, h));
            }
            return HirExpr {
                kind: HirExprKind::Binary {
                    op: hop,
                    lhs: Box::new(l),
                    rhs: Box::new(r),
                },
                ty: lty,
                span,
            };
        }

        let cmp = matches!(
            op,
            BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
        );
        // Two known numbers may each lie outside the other's type. Compare
        // their values before trying to find a common runtime type.
        if cmp && let Some(h) = self.fold_numeric(op, &l, &r, span) {
            return Self::after_operand(l, Self::after_operand(r, h));
        }
        if cmp && let Some(known) = self.cmp_out_of_range(op, &l, &r) {
            return HirExpr {
                kind: HirExprKind::Block(HirBlock {
                    label: None,
                    stmts: vec![HirStmt::Expr(l), HirStmt::Expr(r)],
                    result: Some(Box::new(HirExpr {
                        kind: HirExprKind::Bool(known),
                        ty: TypeId::BOOL,
                        span,
                    })),
                    ty: TypeId::BOOL,
                    span,
                }),
                ty: TypeId::BOOL,
                span,
            };
        }

        let (l, r) = if cmp {
            let lt = l.ty;
            (
                self.float_cmp_integer(l, r.ty),
                self.float_cmp_integer(r, lt),
            )
        } else {
            (l, r)
        };
        let pty = match cmp.then(|| self.sema.int_cmp_type(l.ty, r.ty)).flatten() {
            Some(t) => t,
            None => self.peer(span, self.peer_of(&l, l.span), self.peer_of(&r, r.span)),
        };
        let operands = (l.ty, r.ty);
        if let Some(msg) = self.sema.peer_fault(op, operands, pty) {
            self.sema.err(self.file, span, msg);
            return self.void_expr(span);
        }
        let l = self.coerce_hir(l, pty);
        let r = self.coerce_hir(r, pty);
        if !cmp && let Some(h) = self.fold_numeric(op, &l, &r, span) {
            return Self::after_operand(l, Self::after_operand(r, h));
        }
        if matches!(op, BinaryOp::Div | BinaryOp::Rem) {
            let known = |e| {
                if op == BinaryOp::Rem {
                    self.constant_operand(e).map(|v| v.val)
                } else {
                    None
                }
            };
            let (x, y) = (known(&l), known(&r));
            let args = [(operands.0, x.as_ref()), (operands.1, y.as_ref())];
            if !self
                .sema
                .check_runtime_division(self.file, span, op, args, pty)
            {
                return self.void_expr(span);
            }
        }

        let res_ty = if matches!(
            hop,
            HirBinOp::Eq | HirBinOp::Ne | HirBinOp::Lt | HirBinOp::Le | HirBinOp::Gt | HirBinOp::Ge
        ) {
            if let TypeKind::Vector(v) = self.sema.types.get(pty).clone() {
                self.sema.types.intern_vector(v.len, TypeId::BOOL)
            } else {
                TypeId::BOOL
            }
        } else if matches!(hop, HirBinOp::LogAnd | HirBinOp::LogOr) {
            TypeId::BOOL
        } else {
            pty
        };
        // A comptime-known RHS that decides `and` or `or` makes the result
        // comptime-known, as Zig's `zirBoolBr` does.
        let decided = match hop {
            HirBinOp::LogAnd if known_bool(&r) == Some(false) => Some(false),
            HirBinOp::LogOr if known_bool(&r) == Some(true) => Some(true),
            HirBinOp::Eq | HirBinOp::Ne
                if matches!(self.sema.types.get(pty), TypeKind::Enum(_))
                    && one_possible_value(&self.sema.types, pty).is_some() =>
            {
                Some(matches!(hop, HirBinOp::Eq))
            }
            _ => None,
        };
        let e = HirExpr {
            kind: HirExprKind::Binary {
                op: hop,
                lhs: Box::new(l),
                rhs: Box::new(r),
            },
            ty: res_ty,
            span,
        };
        match decided {
            Some(b) => {
                let kind = HirExprKind::Bool(b);
                after_effects(
                    e,
                    HirExpr {
                        kind,
                        ty: TypeId::BOOL,
                        span,
                    },
                )
            }
            None => e,
        }
    }

    /// `l - r` of two pointers: the elements between them, as a `usize`.
    fn ptr_diff(&mut self, l: HirExpr, r: HirExpr, span: Span) -> HirExpr {
        let Some(size) = self.sema.ptr_diff_elem_size(self.file, span, l.ty, r.ty) else {
            return self.void_expr(span);
        };
        let usize_of = |e: HirExpr| HirExpr {
            kind: HirExprKind::Cast {
                kind: HirCastKind::PtrToInt,
                operand: Box::new(e),
            },
            ty: TypeId::USIZE,
            span,
        };
        let bin = |op, lhs, rhs| HirExpr {
            kind: HirExprKind::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            ty: TypeId::USIZE,
            span,
        };
        let bytes = bin(HirBinOp::SubWrap, usize_of(l), usize_of(r));
        if size == 1 {
            return bytes;
        }
        let n = HirExpr {
            kind: HirExprKind::Int(i128::from(size)),
            ty: TypeId::USIZE,
            span,
        };
        bin(HirBinOp::Div, bytes, n)
    }

    /// A known float compared with an integer is converted exactly. The
    /// integer never has to fit in the significand of the float.
    fn float_cmp_integer(&mut self, e: HirExpr, other: TypeId) -> HirExpr {
        if let HirExprKind::Float(f) = e.kind
            && self.sema.types.int_info(other).is_some()
            && let Some(v) = self.sema.int_from_float(self.file, e.span, f, other, true)
        {
            return self.comptime_to_hir(TypedComptime::new(other, v), None, e.span);
        }
        e
    }

    /// A comparison whose result is fixed for all values of one operand.
    fn cmp_out_of_range(&self, op: BinaryOp, l: &HirExpr, r: &HirExpr) -> Option<bool> {
        let (a, b) = (self.typed_operand(l), self.typed_operand(r));
        if let Some(known) = self.sema.cmp_over_type(op, &a, &b) {
            return Some(known);
        }
        let types = &self.sema.types;
        if matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
            for (tag, other) in [(&a, r), (&b, l)] {
                if let HirExprKind::UnionTag(base) = &other.kind
                    && let TypeKind::Union(u) = types.get(base.ty)
                    && u.tag_ty == Some(tag.ty)
                    && let Some(i) = u.field_with_tag(types, &tag.val)
                    && no_possible_value(types, u.fields[i].ty)
                {
                    return Some(op == BinaryOp::Ne);
                }
            }
        }
        None
    }
}
