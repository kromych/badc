//! The operands that an extending expression makes extending: their temporaries live as long as
//! those of the expression around them. In the value of a constant that is to the end of the
//! program.

use super::super::Sema;
use super::body::{BodyTypes, Value, expr_key};
use super::defs::{Def, Res};
use super::select::{Cx, Holds};
use super::ty::{Arg, Pred, TraitRef};
use crate::rust::ast::{Block, Expr, ExprKind, UnaryOp};
use crate::rust::diag::{Phase, RustError};

pub(crate) enum Part<'e> {
    Expr(&'e Expr),
    Block(&'e Block),
}

/// The operand whose temporaries are extended with the one that the place `e` is in.
pub(crate) fn extended_with(e: &Expr) -> Option<&Expr> {
    match &e.kind {
        ExprKind::Unary {
            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::Deref,
            expr: of,
        }
        | ExprKind::Index { base: of, .. } => Some(of),
        ExprKind::Field { base, field } if !field.is_await() => Some(base),
        _ => None,
    }
}

impl BodyTypes {
    fn is_constructor(&self, sema: &Sema, callee: &Expr) -> bool {
        match self.values.get(&expr_key(callee)) {
            Some(Value::Fn(def, _)) => {
                matches!(callee.kind, ExprKind::Path { .. })
                    && matches!(sema.def(*def), Def::Ctor(..))
            }
            _ => false,
        }
    }

    /// Calls `f` with the operands of `e` that are extending if `e` is.
    pub fn extending_parts<'e>(&self, sema: &Sema, e: &'e Expr, f: &mut dyn FnMut(Part<'e>)) {
        match &e.kind {
            ExprKind::Unary { op, expr } if op.is_borrow() => f(Part::Expr(expr)),
            ExprKind::Cast { expr, .. } => f(Part::Expr(expr)),
            ExprKind::StructLit(s) => s.fields.iter().for_each(|(_, e)| f(Part::Expr(e))),
            ExprKind::Tuple(es) | ExprKind::Array(es) => es.iter().for_each(|e| f(Part::Expr(e))),
            ExprKind::Call { callee, args } if self.is_constructor(sema, callee) => {
                args.iter().for_each(|e| f(Part::Expr(e)));
            }
            ExprKind::Block { block, .. } => f(Part::Block(block)),
            ExprKind::If {
                then_blk,
                else_expr,
                ..
            } => {
                f(Part::Block(then_blk));
                else_expr.iter().for_each(|e| f(Part::Expr(e)));
            }
            ExprKind::IfLet(i) => {
                f(Part::Block(&i.then_blk));
                i.else_expr.iter().for_each(|e| f(Part::Expr(e)));
            }
            ExprKind::Match { arms, .. } => arms.iter().for_each(|a| f(Part::Expr(&a.body))),
            _ => {}
        }
    }

    /// The expression whose value the place `e` is in, unless that is a variable or a static, or
    /// a pointer leads to the place.
    pub fn temporary<'e>(&self, e: &'e Expr) -> Option<&'e Expr> {
        let mut e = e;
        loop {
            let key = expr_key(e);
            // After an overloaded index or a dereference, the place is behind a pointer.
            let is_direct = || matches!(self.fields.get(&key), None | Some((_, 0)));
            e = match &e.kind {
                ExprKind::Field { base, field } if !field.is_await() && is_direct() => base,
                ExprKind::Index { base, .. }
                    if matches!(self.fields.get(&key), None | Some((0, 0))) =>
                {
                    base
                }
                ExprKind::Field { field, .. } if field.is_await() => return Some(e),
                ExprKind::Field { .. } | ExprKind::Index { .. } => return None,
                ExprKind::Unary {
                    op: UnaryOp::Deref, ..
                } => return None,
                ExprKind::Path { .. } | ExprKind::QualifiedPath(_) => {
                    let value = self.values.get(&key);
                    let is_place = matches!(value, Some(Value::Local(_) | Value::Static(_)));
                    return (!is_place).then_some(e);
                }
                _ => return Some(e),
            };
        }
    }
}

/// Checks what the value of a constant or a static borrows for the rest of the program: it can
/// neither be written through the reference nor change inside.
pub(super) struct FinalBorrows<'c, 'a> {
    pub cx: &'c mut Cx<'a>,
    pub out: &'c BodyTypes,
    /// Whether the value is that of a `static mut`, which can own what it borrows mutably.
    pub is_static_mut: bool,
}

impl FinalBorrows<'_, '_> {
    pub fn check(&mut self, e: &Expr) -> Res<()> {
        self.check_borrow(e)?;
        let mut parts = alloc::vec::Vec::new();
        self.out
            .extending_parts(self.cx.sema, e, &mut |p| parts.push(p));
        parts.into_iter().try_for_each(|p| match p {
            Part::Expr(e) => self.check(e),
            Part::Block(b) => self.block(b),
        })
    }

    fn check_borrow(&mut self, e: &Expr) -> Res<()> {
        let ExprKind::Unary { op, expr } = &e.kind else {
            return Ok(());
        };
        if !op.is_borrow() {
            return Ok(());
        }
        if let Some(value) = self.out.temporary(expr) {
            let what = match op {
                UnaryOp::AddrOfMut | UnaryOp::RawAddrOfMut => {
                    (!self.is_static_mut).then_some("mutable")
                }
                _ => (self.has_cell(expr) && self.makes_cell(value))
                    .then_some("interior mutable shared"),
            };
            if let Some(what) = what {
                let message = alloc::format!(
                    "{what} borrows of temporaries that have their lifetime extended until the \
                     end of the program are not allowed"
                );
                return Err(RustError::new(Phase::Sema, e.span, message));
            }
        }
        // `&*&mut 1` extends the temporary of the inner borrow as well.
        let is_borrow = |e: &&Expr| matches!(&e.kind, ExprKind::Unary { op, .. } if op.is_borrow());
        let mut operands = core::iter::successors(Some(&**expr), |e| extended_with(e));
        operands
            .find(is_borrow)
            .map_or(Ok(()), |e| self.check_borrow(e))
    }

    pub fn block(&mut self, b: &Block) -> Res<()> {
        b.tail.as_ref().map_or(Ok(()), |tail| self.check(tail))
    }

    /// Whether values of the type of `e` can change behind a shared reference.
    fn has_cell(&mut self, e: &Expr) -> bool {
        let (Some(freeze), Some(&ty)) = (self.cx.lang.freeze, self.out.exprs.get(&expr_key(e)))
        else {
            return false;
        };
        let args = alloc::rc::Rc::new([Arg::Ty(ty)]);
        let goal = Pred::Trait(TraitRef {
            trait_id: freeze,
            args,
        });
        self.cx.holds(&goal, 0) != Holds::Yes
    }

    /// Whether the value of `e` can change behind a shared reference. `None` cannot, whatever
    /// the type of its field is. The value of a named constant is not looked at, nor is a
    /// closure, whose captures are not known yet.
    fn makes_cell(&mut self, e: &Expr) -> bool {
        if matches!(e.kind, ExprKind::Closure { .. }) || !self.has_cell(e) {
            return false;
        }
        match &e.kind {
            ExprKind::Path { .. } | ExprKind::QualifiedPath(_) => false,
            ExprKind::Call { callee, .. } if !self.out.is_constructor(self.cx.sema, callee) => true,
            ExprKind::StructLit(_)
            | ExprKind::Tuple(_)
            | ExprKind::Array(_)
            | ExprKind::Call { .. }
            | ExprKind::Block { .. }
            | ExprKind::If { .. }
            | ExprKind::IfLet(_)
            | ExprKind::Match { .. } => {
                let mut parts = alloc::vec::Vec::new();
                self.out
                    .extending_parts(self.cx.sema, e, &mut |p| parts.push(p));
                parts.into_iter().any(|p| match p {
                    Part::Expr(e) => self.makes_cell(e),
                    Part::Block(b) => b.tail.as_ref().is_some_and(|e| self.makes_cell(e)),
                })
            }
            ExprKind::ArrayRepeat { value, .. } => self.makes_cell(value),
            _ => true,
        }
    }
}
