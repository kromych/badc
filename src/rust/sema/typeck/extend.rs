//! The operands that an extending expression makes extending: their temporaries live as long as
//! those of the expression around them. In the value of a constant that is to the end of the
//! program.

use alloc::vec::Vec;

use super::super::Sema;
use super::body::{Body, BodyTypes, Key, LocalId, Value, expr_key, pat_key};
use super::defs::{Def, DefId, Res};
use super::select::{Cx, Holds};
use super::ty::{Arg, Pred, TraitRef};
use crate::rust::ast::{Block, Expr, ExprKind, LetStmt, Pat, PatKind, StmtKind, UnaryOp};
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

    /// Calls `f` with the key of each expression whose temporary the declaration `l` extends,
    /// and with that of each pattern of a `super let` whose variables it extends.
    pub fn extended_by_let(&self, sema: &Sema, l: &LetStmt, f: &mut dyn FnMut(Key)) {
        if let Some(init) = &l.init {
            self.extended_by(sema, init, f);
            if binds_a_reference(&l.pat) {
                extended_places(init, f);
            }
        }
    }

    /// The same for the initializer `e` of a `let`.
    pub fn extended_by(&self, sema: &Sema, e: &Expr, f: &mut dyn FnMut(Key)) {
        let mut parts = Vec::new();
        self.extending_parts(sema, e, &mut |p| parts.push(p));
        for part in parts {
            match part {
                Part::Expr(e) => self.extended_by(sema, e, f),
                Part::Block(b) => self.extended_by_block(sema, b, f),
            }
        }
        if let ExprKind::Unary { op, expr } = &e.kind
            && op.is_borrow()
        {
            extended_places(expr, f);
        }
    }

    pub fn extended_by_block(&self, sema: &Sema, b: &Block, f: &mut dyn FnMut(Key)) {
        if let Some(tail) = &b.tail {
            self.extended_by(sema, tail, f);
        }
        for s in &b.stmts {
            if let StmtKind::Let(l) = &s.kind
                && l.is_super
            {
                f(pat_key(&l.pat));
            }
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

/// The expressions whose temporaries are extended because `e` is a place in them.
fn extended_places(e: &Expr, f: &mut dyn FnMut(Key)) {
    core::iter::successors(Some(e), |e| extended_with(e)).for_each(|e| f(expr_key(e)));
}

/// Whether a name in `p` is declared with `ref`.
pub(super) fn binds_a_reference(p: &Pat) -> bool {
    match &p.kind {
        PatKind::Ident { by_ref, .. } => *by_ref,
        PatKind::TupleStruct(t) => t.elems.iter().any(binds_a_reference),
        PatKind::Struct(s) => s.fields.iter().any(|f| binds_a_reference(&f.pat)),
        PatKind::Tuple { elems: ps, .. } | PatKind::Or(ps) => ps.iter().any(binds_a_reference),
        PatKind::Slice(s) => {
            let rest = s.rest.iter().filter_map(|rest| rest.binding.as_ref());
            rest.into_iter().any(|b| b.by_ref)
                || s.prefix.iter().chain(&s.suffix).any(binds_a_reference)
        }
        PatKind::Ref { .. }
        | PatKind::Wildcard
        | PatKind::Rest
        | PatKind::Lit(_)
        | PatKind::Range { .. }
        | PatKind::Path(..)
        | PatKind::QualifiedPath(_) => false,
    }
}

/// Checks what the value of a constant or a static borrows for the rest of the program: it can
/// neither be written through the reference nor change inside.
pub(super) struct FinalBorrows<'c, 'a> {
    pub cx: &'c mut Cx<'a>,
    pub out: &'c BodyTypes,
    /// Whether the value is that of a `static mut`, which can own what it borrows mutably.
    pub is_static_mut: bool,
    /// The constants whose values lead to this expression.
    pub through: Vec<DefId>,
    /// The variables without `mut` whose values cannot change behind a shared reference.
    fixed: Vec<LocalId>,
}

impl<'c, 'a> FinalBorrows<'c, 'a> {
    pub fn new(cx: &'c mut Cx<'a>, out: &'c BodyTypes, through: Vec<DefId>) -> Self {
        Self {
            cx,
            out,
            is_static_mut: false,
            through,
            fixed: Vec::new(),
        }
    }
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

    /// Whether the value that `e` names can change behind a shared reference.
    fn is_cell(&mut self, e: &Expr) -> bool {
        let def = match self.out.values.get(&expr_key(e)) {
            Some(Value::Const(def, _)) => def,
            Some(Value::Unit(..)) => return false,
            Some(Value::Local(id)) => return !self.fixed.contains(id),
            _ => return true,
        };
        let sema = &mut *self.cx.sema;
        // That of a trait can be another one for each type.
        if matches!(sema.def(*def), Def::Trait(..)) {
            return true;
        }
        if self.through.contains(def) {
            return false;
        }
        let Some((_, Body::Value(value))) = sema.body_of(sema.def(*def)) else {
            return true;
        };
        let Ok(out) = sema.body_types(*def) else {
            return false;
        };
        let through = [&self.through[..], &[*def]].concat();
        FinalBorrows::new(&mut *self.cx, &out, through).makes_cell(&value)
    }

    fn block_makes_cell(&mut self, b: &Block) -> bool {
        for s in &b.stmts {
            if let StmtKind::Let(l) = &s.kind
                && let PatKind::Ident { is_mut: false, .. } = l.pat.kind
                && let Some(value) = &l.init
                && let Some(&id) = self.out.bindings.get(&pat_key(&l.pat))
                && !self.makes_cell(value)
            {
                self.fixed.push(id);
            }
        }
        b.tail.as_ref().is_some_and(|e| self.makes_cell(e))
    }

    /// Whether the value of `e` can change behind a shared reference. `None` cannot, whatever
    /// the type of its field is. A closure is not looked at, as its captures are not known yet.
    pub fn makes_cell(&mut self, e: &Expr) -> bool {
        if matches!(e.kind, ExprKind::Closure { .. }) || !self.has_cell(e) {
            return false;
        }
        match &e.kind {
            ExprKind::Path { .. } | ExprKind::QualifiedPath(_) => self.is_cell(e),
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
                    Part::Block(b) => self.block_makes_cell(b),
                })
            }
            ExprKind::ArrayRepeat { value, .. } => self.makes_cell(value),
            _ => true,
        }
    }
}
