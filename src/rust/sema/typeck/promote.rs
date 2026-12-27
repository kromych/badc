//! Which borrowed values live as long as the program because they are constants (Reference,
//! `destructors.scope.const-promotion`). The lowering makes statics of them.

use alloc::vec::Vec;

use super::super::resolve::has_attr;
use super::body::*;
use super::borrows::Borrows;
use super::defs::{AdtKind, Def, DefId};
use super::extend::{FinalBorrows, Part};
use super::ty::*;
use crate::rust::ast::*;

pub(super) struct Promoter<'c, 'u, 'a> {
    pub borrows: &'c mut Borrows<'u, 'a>,
    pub out: &'c BodyTypes,
    /// Whether the expression is in the value of a constant or a static. All of that is
    /// evaluated once, so the calls of constant functions count as well.
    pub in_constant: bool,
    /// The constants whose values lead to this expression.
    pub through: Vec<DefId>,
}

impl Promoter<'_, '_, '_> {
    /// Whether the value that the place `e` is in is a constant without interior mutability and
    /// destructors.
    pub fn is_promoted(&mut self, e: &Expr) -> bool {
        let Some(value) = self.out.temporary(e) else {
            return false;
        };
        self.is_fixed(value)
            && self.is_fixed_place(e)
            && !self.has_cell(value)
            && !self.drops(value)
    }

    fn ty(&self, e: &Expr) -> Ty {
        let ty = self.out.exprs.get(&expr_key(e)).copied();
        ty.unwrap_or(self.borrows.cx.sema.tys.error)
    }

    fn is_union(&mut self, e: &Expr) -> bool {
        let ty = self.ty(e);
        let cx = &mut *self.borrows.cx;
        matches!(cx.kind(ty), TyKind::Adt(id, _)
            if cx.sema.adt_info(id).is_ok_and(|i| i.kind == AdtKind::Union))
    }

    /// Whether the indices in the place are constants.
    fn is_fixed_place(&mut self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Index { base, index, .. } => {
                matches!(self.borrows.cx.kind(self.ty(base)), TyKind::Array(..))
                    && self.is_fixed(index)
                    && self.is_fixed_place(base)
            }
            ExprKind::Field { base, field } if !field.is_await() => self.is_fixed_place(base),
            _ => true,
        }
    }

    /// Whether the place is a part of a static that exists once.
    fn is_static(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Field { base, .. } => self.is_static(base),
            _ => match self.out.values.get(&expr_key(e)) {
                Some(Value::Static(id)) => {
                    !self.borrows.cx.sema.globals[id.0 as usize].is_thread_local
                }
                _ => false,
            },
        }
    }

    /// Whether `e` has the same value each time and does nothing else. Of the functions only
    /// those count that the library marks.
    fn is_fixed(&mut self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::IntLit { .. }
            | ExprKind::FloatLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::CharLit(_)
            | ExprKind::ByteLit(_)
            | ExprKind::StrLit(_)
            | ExprKind::ByteStrLit(_)
            | ExprKind::CStrLit(_)
            | ExprKind::OffsetOf { .. }
            | ExprKind::ConstBlock(_) => true,
            ExprKind::Path { .. } | ExprKind::QualifiedPath(_) => !self.out.is_place(e),
            ExprKind::Unary { op, expr } => match op {
                UnaryOp::Neg | UnaryOp::Not => self.is_scalar(expr) && self.is_fixed(expr),
                UnaryOp::AddrOf => {
                    self.is_promoted(expr) || self.in_constant && self.is_static(expr)
                }
                _ => false,
            },
            ExprKind::Binary { op, lhs, rhs } => {
                let is_lazy = matches!(op, BinOpKind::LogAnd | BinOpKind::LogOr);
                !is_lazy
                    && self.is_scalar(lhs)
                    && self.is_scalar(rhs)
                    && self.is_fixed(lhs)
                    && self.is_fixed(rhs)
            }
            ExprKind::Cast { expr, .. } => {
                let is_address = |s: &Self, t: Ty| {
                    matches!(
                        s.borrows.cx.kind(t),
                        TyKind::Ptr(..) | TyKind::Ref(..) | TyKind::FnPtr(_) | TyKind::FnDef(..)
                    )
                };
                let is_exposed = is_address(self, self.ty(expr)) && !is_address(self, self.ty(e));
                !is_exposed && self.is_fixed(expr)
            }
            ExprKind::Tuple(es) | ExprKind::Array(es) => es.iter().all(|e| self.is_fixed(e)),
            ExprKind::ArrayRepeat { value, .. } => self.is_fixed(value),
            ExprKind::StructLit(s) => {
                s.base.is_none() && s.fields.iter().all(|(_, e)| self.is_fixed(e))
            }
            ExprKind::Range { start, end, .. } => {
                let mut ends = [start, end].into_iter().flatten();
                ends.all(|e| self.is_fixed(e))
            }
            ExprKind::Call { callee, args } => {
                self.is_constant_function(callee) && args.iter().all(|e| self.is_fixed(e))
            }
            ExprKind::MethodCall(m) if self.in_constant => {
                let Some(adjust) = self.out.callees.get(&expr_key(e)).map(|c| c.adjust) else {
                    return false;
                };
                let receiver = match (adjust.derefs, adjust.autoref) {
                    (_, Autoref::Ref(true)) => false,
                    (0, Autoref::Ref(false)) => self.is_promoted(&m.receiver),
                    _ => self.is_fixed(&m.receiver),
                };
                receiver && m.args.iter().all(|e| self.is_fixed(e))
            }
            ExprKind::Block {
                block, label: None, ..
            } => {
                let tail = block.tail.as_ref().filter(|_| block.stmts.is_empty());
                tail.is_some_and(|e| self.is_fixed(e))
            }
            // Whether a union has a value of the type of the field is not known.
            ExprKind::Field { base, field } => {
                !field.is_await() && !self.is_union(base) && self.is_fixed(base)
            }
            ExprKind::Index { base, index, .. } => {
                matches!(self.borrows.cx.kind(self.ty(base)), TyKind::Array(..))
                    && self.is_fixed(base)
                    && self.is_fixed(index)
            }
            ExprKind::Closure(_) => {
                let id = self.out.nested.get(&expr_key(e));
                id.is_some_and(|&id| super::capture::captures_of(self.borrows.cx, id).is_empty())
            }
            _ => false,
        }
    }

    fn is_scalar(&self, e: &Expr) -> bool {
        matches!(
            self.borrows.cx.kind(self.ty(e)),
            TyKind::Int(_) | TyKind::Float(_) | TyKind::Bool | TyKind::Char
        )
    }

    fn is_constant_function(&self, callee: &Expr) -> bool {
        let Some(Value::Fn(def, _)) = self.out.values.get(&expr_key(callee)) else {
            return false;
        };
        let sema = &*self.borrows.cx.sema;
        let def = sema.def(*def);
        matches!(def, Def::Ctor(..))
            || self.in_constant
            || has_attr(sema.attrs_of(def), "rustc_promotable")
    }

    /// Calls `f` with the value of the constant that `e` names, if that is known. That of a trait
    /// can be another one for each type.
    fn of_constant(
        &mut self,
        e: &Expr,
        f: fn(&mut Promoter<'_, '_, '_>, &Expr) -> bool,
    ) -> Option<bool> {
        let Some(&Value::Const(def, _)) = self.out.values.get(&expr_key(e)).as_ref() else {
            return None;
        };
        let sema = &mut *self.borrows.cx.sema;
        let is_of_trait = matches!(sema.def(*def), Def::Trait(..));
        if is_of_trait || self.through.contains(def) {
            return None;
        }
        let Some((_, Body::Value(value))) = sema.body_of(sema.def(*def)) else {
            return None;
        };
        let out = sema.body_types(*def).ok()?;
        let mut of = Promoter {
            borrows: &mut *self.borrows,
            out: &out,
            in_constant: true,
            through: [&self.through[..], &[*def]].concat(),
        };
        Some(f(&mut of, &value))
    }

    /// Whether the value can change behind a shared reference.
    fn has_cell(&mut self, e: &Expr) -> bool {
        FinalBorrows::new(&mut *self.borrows.cx, self.out, self.through.clone()).makes_cell(e)
    }

    /// Whether dropping the value of `e` does something. That of `None` does nothing, whatever
    /// the type of its field is.
    pub fn drops(&mut self, e: &Expr) -> bool {
        let ty = self.ty(e);
        if !self.borrows.is_dropped(ty) {
            return false;
        }
        if super::capture::has_destructor(self.borrows.cx, ty) {
            return true;
        }
        if let Some(drops) = self.of_constant(e, |s, e| s.drops(e)) {
            return drops;
        }
        match &e.kind {
            ExprKind::Path { .. } => {
                !matches!(self.out.values.get(&expr_key(e)), Some(Value::Unit(..)))
            }
            ExprKind::Call { callee, .. } if !self.is_constructor(callee) => true,
            ExprKind::StructLit(_)
            | ExprKind::Tuple(_)
            | ExprKind::Array(_)
            | ExprKind::Call { .. }
            | ExprKind::Block { .. } => {
                let mut parts = Vec::new();
                self.out
                    .extending_parts(self.borrows.cx.sema, e, &mut |p| parts.push(p));
                parts.into_iter().any(|p| match p {
                    Part::Expr(e) => self.drops(e),
                    Part::Block(b) => b.tail.as_ref().is_some_and(|e| self.drops(e)),
                })
            }
            ExprKind::ArrayRepeat { value, .. } => self.drops(value),
            _ => true,
        }
    }

    fn is_constructor(&self, callee: &Expr) -> bool {
        let value = self.out.values.get(&expr_key(callee));
        matches!(value, Some(Value::Fn(def, _))
            if matches!(self.borrows.cx.sema.def(*def), Def::Ctor(..)))
    }
}
