//! Operators: each is a method of a trait, with rules for the builtin types.

use alloc::vec::Vec;

use super::super::TraitId;
use super::body::*;
use super::coerce::Derefs;
use super::conversions::OF_FUTURE;
use super::defs::*;
use super::infer::VarKind;
use super::select::Holds;
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::diag::RustError;
use crate::rust::span::Span;

/// The trait of `core::ops` or `core::cmp` for a binary operator, and its method.
pub(crate) fn binary_trait(
    op: BinOpKind,
    is_assign: bool,
) -> (&'static str, &'static str, &'static str) {
    let (name, assign, method, assign_method) = match op {
        BinOpKind::Add => ("Add", "AddAssign", "add", "add_assign"),
        BinOpKind::Sub => ("Sub", "SubAssign", "sub", "sub_assign"),
        BinOpKind::Mul => ("Mul", "MulAssign", "mul", "mul_assign"),
        BinOpKind::Div => ("Div", "DivAssign", "div", "div_assign"),
        BinOpKind::Rem => ("Rem", "RemAssign", "rem", "rem_assign"),
        BinOpKind::BitAnd => ("BitAnd", "BitAndAssign", "bitand", "bitand_assign"),
        BinOpKind::BitOr => ("BitOr", "BitOrAssign", "bitor", "bitor_assign"),
        BinOpKind::BitXor => ("BitXor", "BitXorAssign", "bitxor", "bitxor_assign"),
        BinOpKind::Shl => ("Shl", "ShlAssign", "shl", "shl_assign"),
        BinOpKind::Shr => ("Shr", "ShrAssign", "shr", "shr_assign"),
        BinOpKind::Eq => return ("cmp", "PartialEq", "eq"),
        BinOpKind::Ne => return ("cmp", "PartialEq", "ne"),
        BinOpKind::Lt => return ("cmp", "PartialOrd", "lt"),
        BinOpKind::Le => return ("cmp", "PartialOrd", "le"),
        BinOpKind::Gt => return ("cmp", "PartialOrd", "gt"),
        BinOpKind::Ge => return ("cmp", "PartialOrd", "ge"),
        BinOpKind::LogAnd | BinOpKind::LogOr => return ("ops", "", ""),
    };
    match is_assign {
        true => ("ops", assign, assign_method),
        false => ("ops", name, method),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scalar {
    Int,
    Float,
    Bool,
    Other,
}

impl Checker<'_> {
    pub(super) fn core_trait(&self, module: &str, name: &str) -> Res<TraitId> {
        match self.sema.core_trait_id(module, name) {
            Some(t) => Ok(t),
            None => self.err(alloc::format!("cannot find trait `{module}::{name}`")),
        }
    }

    /// Records that `key` calls the method `name` of the trait `trait_id` for `args`.
    fn call_method(&mut self, key: Key, trait_id: TraitId, name: &str, args: &[Ty]) -> Res<()> {
        let Some(item) = self.sema.trait_item(trait_id, name) else {
            return self.err(alloc::format!("cannot find the method `{name}`"));
        };
        let callee = Callee {
            def: self.sema.def_id(Def::Trait(trait_id, item)),
            args: args.iter().map(|&t| Arg::Ty(t)).collect(),
            adjust: Adjust::NONE,
        };
        self.out.callees.insert(key, callee);
        Ok(())
    }

    /// The class of the type, or of what one reference to it points to, if operators on it are
    /// built in.
    fn scalar(&mut self, ty: Ty) -> Option<(Scalar, Ty)> {
        let ty = match self.kind(ty) {
            TyKind::Ref(_, t) => self.shallow(t),
            _ => self.shallow(ty),
        };
        let class = match self.kind(ty) {
            TyKind::Int(_) => Scalar::Int,
            TyKind::Float(_) => Scalar::Float,
            TyKind::Bool => Scalar::Bool,
            TyKind::Char | TyKind::Ptr(..) | TyKind::FnDef(..) | TyKind::FnPtr(_) => Scalar::Other,
            TyKind::Var(_) => match self.cx.infer.var_kind(&self.cx.sema.tys, ty) {
                Some(VarKind::Int) => Scalar::Int,
                Some(VarKind::Float) => Scalar::Float,
                _ => return None,
            },
            _ => return None,
        };
        Some((class, ty))
    }

    pub(super) fn binary(
        &mut self,
        key: Key,
        op: BinOpKind,
        lhs: &Expr,
        rhs: &Expr,
        is_assign: bool,
    ) -> Res<Ty> {
        let bool_ty = self.sema.tys.bool;
        if matches!(op, BinOpKind::LogAnd | BinOpKind::LogOr) {
            self.condition(lhs)?;
            let diverges = self.diverges;
            self.condition(rhs)?;
            self.diverges = diverges;
            return Ok(bool_ty);
        }
        let l = self.expr(lhs, Expect::None)?;
        let r = self.fresh();
        let whole = self.span;
        self.span = self.sema.sources.operator(whole, lhs.span, rhs.span);
        let ret = match self.operator(op, l, r, is_assign)? {
            Some(ret) => ret,
            None => {
                let r = self.expr(rhs, Expect::None)?;
                return Err(self.no_operator(op, l, r, is_assign));
            }
        };
        self.span = whole;
        let (module, name, method) = binary_trait(op, is_assign);
        let trait_id = self.core_trait(module, name)?;
        self.call_method(key, trait_id, method, &[l, r])?;
        let t = self.expr(rhs, Expect::Has(r))?;
        self.coerce_expr(rhs, t, r)?;
        self.builtin_operator(op, l, r, ret, is_assign)?;
        Ok(ret)
    }

    /// The error for an operator that no implementation has for `l` on the left side.
    fn no_operator(&mut self, op: BinOpKind, l: Ty, r: Ty, is_assign: bool) -> RustError {
        let (module, name, _) = binary_trait(op, is_assign);
        let goal = match self.core_trait(module, name) {
            Ok(id) => self.trait_goal(id, alloc::vec![l, r]),
            Err(error) => return error,
        };
        let span = self.span;
        let whole = self.cx.unmet(&goal, false, span).message;
        let (part, _) = self.cx.unmet_part(goal);
        let mut error = self.cx.unmet(&part, false, span);
        let (shown, op_text) = (self.show(l), op.text());
        error.message = if is_assign {
            alloc::format!(
                "binary assignment operation `{op_text}=` cannot be applied to type `{shown}`"
            )
        } else if op.is_comparison() {
            alloc::format!("binary operation `{op_text}` cannot be applied to type `{shown}`")
        } else {
            whole
        };
        if self.cx.is_future(l) || self.cx.is_future(r) {
            return error.with_note(Span::DUMMY, OF_FUTURE);
        }
        let is_text = op == BinOpKind::Add && self.is_text(l);
        match is_text {
            true => error.with_note(Span::DUMMY, "`+` adds to a `String`: `a.to_string() + b`"),
            false => error,
        }
    }

    /// The result type of `l op r` by the trait of the operator, unless no implementation has it
    /// for `l`. `r` can be a variable.
    fn operator(&mut self, op: BinOpKind, l: Ty, r: Ty, is_assign: bool) -> Res<Option<Ty>> {
        let l = self.structural(l)?;
        let (module, name, _) = binary_trait(op, is_assign);
        let trait_id = self.core_trait(module, name)?;
        let goal = self.trait_goal(trait_id, alloc::vec![l, r]);
        if self.holds(&goal, 0) == Holds::No {
            return Ok(None);
        }
        self.require(goal, 0);
        let ret = if module == "cmp" {
            self.sema.tys.bool
        } else if is_assign {
            self.sema.tys.unit
        } else {
            self.assoc_type(trait_id, "Output", alloc::vec![l, r])
        };
        if self.is_var(r) {
            self.meet_goals()?;
        }
        Ok(Some(ret))
    }

    /// Applies the rules for operands of builtin types, which determine open literal types.
    pub(super) fn builtin_operator(
        &mut self,
        op: BinOpKind,
        l: Ty,
        r: Ty,
        ret: Ty,
        is_assign: bool,
    ) -> Res<()> {
        use BinOpKind::*;
        let (l, r) = (self.structural(l)?, self.structural(r)?);
        let (Some((a, l)), Some((b, r))) = (self.scalar(l), self.scalar(r)) else {
            return Ok(());
        };
        let is_builtin = match op {
            Shl | Shr => a == Scalar::Int && b == Scalar::Int,
            Add | Sub | Mul | Div | Rem => a == b && matches!(a, Scalar::Int | Scalar::Float),
            BitAnd | BitOr | BitXor => a == b && matches!(a, Scalar::Int | Scalar::Bool),
            _ => true,
        };
        if !is_builtin {
            return Ok(());
        }
        if !matches!(op, Shl | Shr) {
            self.equate(l, r)?;
        }
        let is_cmp = matches!(op, Eq | Ne | Lt | Le | Gt | Ge);
        match is_cmp || is_assign {
            true => Ok(()),
            false => self.equate(l, ret),
        }
    }

    /// `<args[0] as Trait<args[1..]>>::name`.
    pub(super) fn assoc_type(&mut self, trait_id: TraitId, name: &str, args: Vec<Ty>) -> Ty {
        let name = self.sema.tys.symbol(name);
        let args: Args = args.into_iter().map(Arg::Ty).collect();
        let proj = self.sema.tys.mk(TyKind::Proj(trait_id, name, args));
        self.normalize(proj)
    }

    fn no_unary<T>(&mut self, op: UnaryOp, ty: Ty) -> Res<T> {
        let op = if op == UnaryOp::Neg { '-' } else { '!' };
        let ty = self.show(ty);
        self.err(alloc::format!(
            "cannot apply unary operator `{op}` to type `{ty}`"
        ))
    }

    /// Checks that the literals with a sign have types that can have one, which are known now.
    pub(super) fn check_negated(&mut self) -> Res<()> {
        for (ty, span) in core::mem::take(&mut self.negated) {
            let ty = self.resolve(ty);
            if matches!(self.kind(ty), TyKind::Int(k) if !k.signed()) {
                self.cx.span = span;
                return self.no_unary(UnaryOp::Neg, ty);
            }
        }
        Ok(())
    }

    pub(super) fn unary(&mut self, key: Key, op: UnaryOp, operand: &Expr, exp: Expect) -> Res<Ty> {
        let (name, mutable) = match op {
            UnaryOp::AddrOf | UnaryOp::RawAddrOfConst => ("", false),
            UnaryOp::AddrOfMut | UnaryOp::RawAddrOfMut => ("", true),
            UnaryOp::Deref => {
                let t = self.expr(operand, Expect::None)?;
                let t = self.known(t)?;
                let target = match self.kind(t) {
                    TyKind::Ptr(_, inner) => Some(inner),
                    _ => self.deref(t),
                };
                return match target {
                    Some(t) => Ok(t),
                    None => {
                        let t = self.show(t);
                        self.err(alloc::format!("type `{t}` cannot be dereferenced"))
                    }
                };
            }
            UnaryOp::Neg => ("Neg", false),
            UnaryOp::Not => ("Not", false),
        };
        if name.is_empty() {
            let mut hint = Expect::None;
            if let Some(t) = exp.only_has() {
                let t = self.structural(t)?;
                if let TyKind::Ref(_, inner) | TyKind::Ptr(_, inner) = self.kind(t) {
                    let inner = self.structural(inner)?;
                    hint = match operand.is_place() {
                        true => Expect::Has(inner),
                        false => self.rvalue_hint(inner),
                    };
                }
            }
            let mut t = self.expr(operand, hint)?;
            // The last expression of a block is coerced to the type that is expected.
            if let (Some(target), true) = (hint.only_has(), t == self.sema.tys.never)
                && has_last_expr(operand)
            {
                self.coerce_expr(operand, t, target)?;
                self.out.exprs.insert(expr_key(operand), target);
                t = target;
            }
            self.is_not_read(operand);
            let is_raw = matches!(op, UnaryOp::RawAddrOfConst | UnaryOp::RawAddrOfMut);
            if is_raw && self.out.temporary(operand).is_some() {
                self.cx.span = operand.span;
                return self.err("cannot take address of a temporary");
            }
            let kind = match is_raw {
                true => TyKind::Ptr(mutable, t),
                false => TyKind::Ref(mutable, t),
            };
            return Ok(self.sema.tys.mk(kind));
        }
        let t = self.expr(operand, exp)?;
        if op == UnaryOp::Neg {
            let span = self.cx.span;
            self.doubts.negated(operand, span);
        }
        let t = self.known(t)?;
        let is_literal = self.cx.infer.var_kind(&self.cx.sema.tys, t).is_some();
        if is_literal && op == UnaryOp::Neg {
            self.negated.push((t, self.cx.span));
        }
        let is_builtin = match self.kind(t) {
            TyKind::Int(k) => op == UnaryOp::Not || k.signed(),
            TyKind::Bool => op == UnaryOp::Not,
            TyKind::Float(_) => op == UnaryOp::Neg,
            _ => is_literal,
        };
        if is_builtin {
            return Ok(t);
        }
        let trait_id = self.core_trait("ops", name)?;
        let goal = self.trait_goal(trait_id, alloc::vec![t]);
        if self.holds(&goal, 0) == Holds::No {
            return self.no_unary(op, t);
        }
        self.require(goal, 0);
        let method = if op == UnaryOp::Neg { "neg" } else { "not" };
        self.call_method(key, trait_id, method, &[t])?;
        Ok(self.assoc_type(trait_id, "Output", alloc::vec![t]))
    }

    pub(super) fn index(&mut self, e: &Expr, base: &Expr, index: &Expr) -> Res<Ty> {
        let b = self.expr(base, Expect::None)?;
        let i = self.expr(index, Expect::None)?;
        let b = self.known(b)?;
        let i = self.structural(i)?;
        let usize_ty = self.sema.tys.usize();
        let is_int =
            i == usize_ty || self.cx.infer.var_kind(&self.cx.sema.tys, i) == Some(VarKind::Int);
        let trait_id = self.core_trait("ops", "Index")?;
        let mut steps = Derefs::new(b);
        while let Some((n, t)) = steps.next(self) {
            let elem = match self.kind(t) {
                TyKind::Array(t, _) | TyKind::Slice(t) => Some(t),
                _ => None,
            };
            if let (Some(elem), true) = (elem, is_int) {
                self.equate(usize_ty, i)?;
                self.out.fields.insert(expr_key(e), (0, n));
                return Ok(elem);
            }
            let mut forms = alloc::vec![t];
            if let (Some(elem), TyKind::Array(..)) = (elem, self.kind(t)) {
                forms.push(self.sema.tys.mk(TyKind::Slice(elem)));
            }
            for t in forms {
                let arg = self.fresh();
                let goal = self.trait_goal(trait_id, alloc::vec![t, arg]);
                if self.holds(&goal, 0) == Holds::No {
                    continue;
                }
                self.span = index.span;
                self.require(goal, 0);
                self.meet_goals()?;
                self.coerce(index, i, arg)?;
                self.span = e.span;
                self.out.fields.insert(expr_key(e), (1, n));
                self.call_method(expr_key(e), trait_id, "index", &[t, arg])?;
                let out = self.assoc_type(trait_id, "Output", alloc::vec![t, arg]);
                return Ok(out);
            }
        }
        let b = self.show(b);
        self.span = e.span.behind(base.span);
        self.err(alloc::format!("cannot index into a value of type `{b}`"))
    }
}

/// Whether the value of `e` is that of a last expression in a block or in branches.
fn has_last_expr(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Block { block, .. } => block.tail.is_some(),
        ExprKind::If { .. } | ExprKind::Match { .. } => true,
        _ => false,
    }
}
