//! Statements, branches, and loops, and the ways out of them.

use alloc::string::String;
use alloc::vec::Vec;

use super::super::body::*;
use super::super::defs::Res;
use super::super::ty::Ty;
use super::scopes::Kind;
use super::values::{Guarded, Until};
use super::*;
use crate::rust::ast::*;
use crate::rust::span::Edition;

/// What `break` and `continue` can leave.
pub(super) struct Exit {
    pub label: Option<String>,
    /// Where `continue` leads. A labeled block has none.
    pub head: Option<Point>,
    pub end: Point,
    /// The number of the scopes around it.
    pub depth: usize,
    /// The number of the values that wait for it.
    pub waiting: usize,
    /// Where the value of the loop or block goes.
    pub to: Dest,
    /// The values that each `break` gives.
    pub values: Vec<Operand>,
}

/// A `try` block.
pub(super) struct Try {
    pub end: Point,
    pub depth: usize,
    pub waiting: usize,
    pub to: Dest,
    /// The value of each failure.
    pub values: Vec<Operand>,
}

/// The end of a function or a closure.
#[derive(Clone, Copy)]
pub(super) struct Return {
    pub to: Typed,
    pub end: Point,
    pub depth: usize,
}

/// Where the value of an expression goes. If it has several ways, each of its values does.
#[derive(Clone, Copy)]
pub(super) enum Dest {
    /// It becomes one of this type.
    Value(Typed),
    /// It is the result of the function or closure.
    Caller,
}

/// What the value of a block becomes before its temporaries end.
#[derive(Clone, Copy)]
pub(super) enum To {
    /// One of this type.
    Type(Ty),
    Dest(Dest),
}

/// Where the flow goes on after a condition.
pub(super) struct Decided {
    pub yes: Point,
    pub no: Point,
}

impl Builder<'_, '_> {
    /// The end of a function that returns values of the type `to`.
    pub(super) fn new_return(&mut self, to: Typed) -> Return {
        Return {
            to,
            end: self.point(),
            depth: self.scopes.depth(),
        }
    }

    /// The type of what goes to `to`.
    pub(super) fn type_of(&self, to: Dest) -> Typed {
        match to {
            Dest::Value(of) => of,
            Dest::Caller => self.returns.to,
        }
    }

    /// `value` goes to `to`. The result is what waits there.
    pub(super) fn goes(&mut self, value: Operand, to: Dest, span: Span) -> Operand {
        match to {
            // Each of its ways has already led there.
            _ if self.is_on() && value.of == self.type_of(to) => value,
            Dest::Value(to) => self.passed(value, Some(to), span),
            Dest::Caller => {
                self.returned(value, span);
                self.made(self.returns.to)
            }
        }
    }

    /// Where `e` goes, if that is known and has the type of `e`.
    pub(super) fn known_dest(&mut self, e: &Expr) -> Option<Dest> {
        let expected = self.expected.take().filter(|x| x.0 == expr_key(e));
        let ty = self.ty(e);
        expected
            .map(|x| x.1)
            .filter(|to| self.type_of(*to).ty == ty)
    }

    /// Where the values of `e` go, which has several ways. Each of them is coerced itself
    /// (Reference, `coerce.site.subexpr`).
    pub(super) fn dest(&mut self, e: &Expr) -> Dest {
        match self.known_dest(e) {
            Some(to) => to,
            None => Dest::Value(self.result(e)),
        }
    }

    fn as_wanted(&mut self, value: Operand, to: To, span: Span) -> Operand {
        match to {
            To::Type(ty) => self.as_one_of(ty, value, span),
            To::Dest(to) => self.goes(value, to, span),
        }
    }

    fn hint_tail(&mut self, tail: &Expr, to: To) {
        let to = match to {
            To::Type(_) => None,
            To::Dest(to) => Some(to),
        };
        self.hint(tail, to, None);
    }

    pub(super) fn block(&mut self, b: &Block, to: To) -> Res<Operand> {
        let outside = self.enter_items(b);
        self.enter(Kind::Block);
        for s in &b.stmts {
            match &s.kind {
                StmtKind::Expr { expr, .. } => {
                    self.enter(Kind::Temporaries);
                    let value = self.consume(expr)?;
                    self.discard(value);
                    self.drops_value(value, expr);
                    self.leave();
                }
                StmtKind::Let(l) => self.let_statement(l)?,
            }
        }
        let value = match &b.tail {
            // Before the edition of 2024, its temporaries are those of the statement around it.
            Some(tail) if b.span.edition() < Edition::E2024 => {
                self.hint_tail(tail, to);
                let value = self.consume(tail)?;
                self.as_wanted(value, to, tail.span)
            }
            Some(tail) => {
                self.enter(Kind::Temporaries);
                self.hint_tail(tail, to);
                let value = self.consume(tail)?;
                let value = self.as_wanted(value, to, tail.span);
                self.leave();
                value
            }
            None => {
                let unit = self.made(self.cx.sema.tys.unit);
                self.as_wanted(unit, to, b.span)
            }
        };
        let last = self.at.0;
        self.leave();
        if self.at.0 != last {
            let ends = last + 1..self.at.0 + 1;
            self.flow.block_ends.push((ends, b.span.end_of(1)));
        }
        self.leave_items(outside);
        Ok(value)
    }

    /// The block of a branch or of a loop, whose temporaries end with it.
    pub(super) fn body(&mut self, b: &Block, to: Dest) -> Res<Operand> {
        self.enter(Kind::Temporaries);
        let value = self.block(b, To::Dest(to))?;
        self.leave();
        Ok(value)
    }

    /// The value of the branch `e`, which goes to `to` and outlasts the temporaries of the branch.
    fn branch(&mut self, e: &Expr, to: Dest) -> Res<Operand> {
        self.enter(Kind::Temporaries);
        self.hint(e, Some(to), None);
        let value = self.consume(e)?;
        let value = self.goes(value, to, e.span);
        self.leave();
        Ok(value)
    }

    fn let_statement(&mut self, l: &LetStmt) -> Res<()> {
        let ty = self.out.pats.get(&pat_key(&l.pat)).copied();
        let to = match (&l.ty, ty) {
            (Some(te), Some(ty)) => Some(self.written(te, ty)),
            _ => None,
        };
        if let Some(to) = to {
            self.declare_as(&l.pat, to);
        }
        let until = self.extends(l);
        let Some(init) = &l.init else {
            for (id, span) in self.variables(&l.pat) {
                self.begins(id, until);
                self.event(Event::Declare(id), span);
            }
            return Ok(());
        };
        let counts = self.slot_counts();
        // The temporaries of a `super let` are those of what is around it.
        if !l.is_super {
            self.enter(Kind::Temporaries);
        }
        self.hint(init, to.map(Dest::Value), None);
        let place = self.scrutinee_as(init, &[&l.pat], to)?;
        self.tests(&l.pat, &place, init.span)?;
        if let Some(b) = &l.else_blk {
            let tested = self.at;
            self.at = self.after(tested);
            self.diverge_without(&counts, b)?;
            // The block does not end.
            self.at = self.after(tested);
        }
        self.bind_until(until, &l.pat, &place, init.span)?;
        if matches!(l.pat.kind, PatKind::Ident { subpat: None, .. }) {
            self.has_value_of(init);
        }
        if !l.is_super {
            self.leave();
        }
        Ok(())
    }

    /// `let pat = scrutinee` in a condition.
    pub(super) fn let_condition(&mut self, pat: &Pat, scrutinee: &Expr) -> Res<Decided> {
        let place = self.scrutinee(scrutinee, &[pat])?;
        self.tests(pat, &place, scrutinee.span)?;
        let no = self.after(self.at);
        self.at = self.after(self.at);
        self.bind(pat, &place, scrutinee.span)?;
        let yes = self.at;
        Ok(Decided { yes, no })
    }

    /// Evaluates the condition `e`. The result is where it goes on if `e` holds, and if not.
    pub(super) fn condition(&mut self, e: &Expr) -> Res<Decided> {
        match &e.kind {
            ExprKind::Binary { op, lhs, rhs }
                if matches!(op, BinOpKind::LogAnd | BinOpKind::LogOr) =>
            {
                let is_and = *op == BinOpKind::LogAnd;
                let first = self.condition(lhs)?;
                self.at = if is_and { first.yes } else { first.no };
                let second = self.condition(rhs)?;
                let (both, ends) = match is_and {
                    true => (second.yes, [first.no, second.no]),
                    false => (second.no, [first.yes, second.yes]),
                };
                self.join(&ends);
                Ok(match is_and {
                    true => Decided {
                        yes: both,
                        no: self.at,
                    },
                    false => Decided {
                        yes: self.at,
                        no: both,
                    },
                })
            }
            ExprKind::Unary { op, expr } if *op == UnaryOp::Not && !self.out.is_place(e) => {
                let Decided { yes, no } = self.condition(expr)?;
                Ok(Decided { yes: no, no: yes })
            }
            ExprKind::Let { pat, scrutinee } => self.let_condition(pat, scrutinee),
            _ => {
                self.enter(Kind::Temporaries);
                self.consume(e)?;
                self.leave();
                let yes = self.after(self.at);
                let no = self.after(self.at);
                Ok(Decided { yes, no })
            }
        }
    }

    /// Runs `then` if the condition was met, and the other expression if not. The scopes from
    /// the number `depth` on are those of the condition, which end before the other one.
    pub(super) fn branches(
        &mut self,
        at: Decided,
        depth: usize,
        then: &Block,
        other: Option<&Expr>,
        to: Dest,
    ) -> Res<Operand> {
        self.at = at.yes;
        let value = self.body(then, to)?;
        self.leave_here(depth);
        let end = self.at;
        self.at = at.no;
        self.leave_all(depth);
        let other = match other {
            Some(e) => Some(self.branch(e, to)?),
            None => None,
        };
        self.join(&[end, self.at]);
        Ok(self.meet([value].into_iter().chain(other), to))
    }

    pub(super) fn match_expr(
        &mut self,
        scrutinee: &Expr,
        arms: &[MatchArm],
        to: Dest,
    ) -> Res<Operand> {
        let pats: Vec<&Pat> = arms.iter().map(|a| &a.pat).collect();
        let place = self.scrutinee(scrutinee, &pats)?;
        let has_guard = self.is_on() && arms.iter().any(|a| a.guard.is_some());
        let outside = core::mem::replace(&mut self.examined, has_guard.then(Vec::new));
        let mut ends = Vec::with_capacity(arms.len());
        let mut values = Vec::with_capacity(arms.len());
        for a in arms {
            let depth = self.scopes.depth();
            self.enter(Kind::Condition);
            self.tests(&a.pat, &place, scrutinee.span)?;
            let tested = self.at;
            self.at = self.after(tested);
            let matched = self.at;
            let block = Until::EndOf(self.scopes.innermost(Kind::Block));
            for (id, _) in self.variables(&a.pat) {
                self.begins(id, block);
            }
            let mut next = alloc::vec![tested];
            if let Some(g) = &a.guard {
                let examined = self.examined.take();
                let places = examined.as_deref().unwrap_or_default();
                let protected = self.protect(places, During::Guard, scrutinee.span);
                let parts = core::mem::take(&mut self.seen_parts);
                let seen = self.enter_guard(&a.pat, &place, scrutinee.span)?;
                let parts = core::mem::replace(&mut self.seen_parts, parts);
                self.protects(&protected);
                let outer = self.guarded.len();
                if self.is_on() {
                    for (id, _) in self.variables(&a.pat) {
                        let own = parts.iter().filter(|(of, _)| *of == id);
                        let parts = own.map(|(_, part)| part.clone()).collect();
                        self.guarded.push(Guarded { id, parts });
                    }
                }
                let at = self.condition(g)?;
                self.guarded.truncate(outer);
                let guarded = protected.values.iter().chain(&seen);
                guarded.for_each(|v| self.arrives_at(*v, [at.yes, at.no]));
                self.at = at.no;
                self.examined = examined;
                self.leave_here(depth);
                if a.pat.has_alternatives() {
                    // The guard runs for each that matches (Reference,
                    // `expr.match.guard.next`).
                    self.edge(self.at, matched);
                }
                next.push(self.at);
                self.at = at.yes;
            }
            if a.guard.is_some() {
                self.leave_guard(&a.pat, &place, scrutinee.span)?;
            } else {
                self.pat(&a.pat, place.clone(), None, scrutinee.span)?;
                self.init(&a.pat);
                self.begun.clear();
            }
            let examined = self.examined.take();
            values.push(self.branch(&a.body, to)?);
            self.examined = examined;
            self.leave_all(depth);
            ends.push(self.at);
            self.join(&next);
        }
        self.examined = outside;
        // Some arm matches.
        self.join(&ends);
        Ok(self.meet(values, to))
    }

    /// Runs `body` as a loop with the head at the current point and the end `end`. The scopes
    /// inside the loop at `depth` end with each round. The result is what each `break` gives.
    fn repeat(
        &mut self,
        label: Option<&String>,
        (head, end): (Point, Point),
        depth: usize,
        body: &Block,
        to: Dest,
    ) -> Res<Vec<Operand>> {
        self.exits.push(Exit {
            label: label.cloned(),
            head: Some(head),
            end,
            depth,
            waiting: self.in_flight.len(),
            to,
            values: Vec::new(),
        });
        let unit = Dest::Value(self.cx.sema.tys.unit.into());
        self.body(body, unit)?;
        Ok(self.exits.pop().map_or_else(Vec::new, |x| x.values))
    }

    fn head(&mut self) -> Point {
        self.at = self.after(self.at);
        self.at
    }

    pub(super) fn loop_expr(
        &mut self,
        label: Option<&String>,
        body: &Block,
        to: Dest,
    ) -> Res<Operand> {
        let (head, end) = (self.head(), self.point());
        self.can_panic();
        let depth = self.scopes.depth();
        let values = self.repeat(label, (head, end), depth, body, to)?;
        self.edge(self.at, head);
        self.at = end;
        Ok(self.meet(values, to))
    }

    /// `while`, whose condition is evaluated by `condition` in a scope with the body.
    pub(super) fn while_expr(
        &mut self,
        label: Option<&String>,
        condition: impl FnOnce(&mut Self) -> Res<Decided>,
        body: &Block,
    ) -> Res<()> {
        let unit = Dest::Value(self.cx.sema.tys.unit.into());
        let (head, end) = (self.head(), self.point());
        let depth = self.scopes.depth();
        self.enter(Kind::Condition);
        let at = condition(self)?;
        self.at = at.yes;
        self.repeat(label, (head, end), depth, body, unit)?;
        self.leave_here(depth);
        self.edge(self.at, head);
        self.at = at.no;
        self.leave_all(depth);
        self.edge(self.at, end);
        self.at = end;
        Ok(())
    }

    pub(super) fn for_expr(&mut self, f: &ForExpr) -> Res<()> {
        let unit = Dest::Value(self.cx.sema.tys.unit.into());
        // The temporaries of the iterator expression live as long as the loop.
        self.enter(Kind::Temporaries);
        let iter = self.consume(&f.iter)?;
        self.calls_trait(f.iter.span, |s| {
            alloc::format!("cannot use `for` loop on `{}`", s.cx.show(iter.of.ty))
        });
        let item = self.out.pats.get(&pat_key(&f.pat)).copied();
        let item = item.unwrap_or(self.cx.sema.tys.error);
        let iterator = self.iterator(iter, f.iter.span);
        let head = self.head();
        let end = self.point();
        let depth = self.scopes.depth();
        let item = self.next_item(&iterator, item, f.iter.span);
        let done = self.at;
        self.at = self.after(done);
        self.enter(Kind::Block);
        self.bind_value(&f.pat, item)?;
        self.repeat(f.label.as_ref(), (head, end), depth, &f.body, unit)?;
        self.leave();
        self.edge(self.at, head);
        self.edge(done, end);
        self.at = end;
        self.leave();
        Ok(())
    }

    /// What `break` or `continue` leaves.
    fn exit(&mut self, label: Option<&String>) -> Option<&mut Exit> {
        let mut exits = self.exits.iter_mut().rev();
        match label {
            Some(l) => exits.find(|x| x.label.as_ref() == Some(l)),
            None => exits.find(|x| x.head.is_some()),
        }
    }

    /// A block that `break` can leave.
    pub(super) fn labeled_block(&mut self, label: &str, block: &Block, to: Dest) -> Res<Operand> {
        let end = self.point();
        self.exits.push(Exit {
            label: Some(label.into()),
            head: None,
            end,
            depth: self.scopes.depth(),
            waiting: self.in_flight.len(),
            to,
            values: Vec::new(),
        });
        let value = self.block(block, To::Dest(to))?;
        let values = self.exits.pop().map_or_else(Vec::new, |x| x.values);
        self.edge(self.at, end);
        self.at = end;
        Ok(self.meet(values.into_iter().chain([value]), to))
    }

    pub(super) fn break_expr(&mut self, label: Option<&String>, value: Option<&Expr>) -> Res<()> {
        let to = self.exit(label).map(|x| x.to);
        let value = match value {
            Some(e) => {
                self.hint(e, to, None);
                Some((self.consume(e)?, e.span))
            }
            None => None,
        };
        let Some(exit) = self.exit(label) else {
            self.stop();
            return Ok(());
        };
        let (end, depth, waiting, to) = (exit.end, exit.depth, exit.waiting, exit.to);
        if let Some((value, span)) = value {
            let value = self.goes(value, to, span);
            let exit = self.exit(label);
            exit.into_iter().for_each(|x| x.values.push(value));
        }
        self.drop_waiting(waiting);
        self.leave_to(depth, end);
        Ok(())
    }

    pub(super) fn continue_expr(&mut self, label: Option<&String>) {
        let exit = self.exit(label);
        match exit.and_then(|x| Some((x.head?, x.depth, x.waiting))) {
            Some((head, depth, waiting)) => {
                self.drop_waiting(waiting);
                self.leave_to(depth, head);
            }
            None => self.stop(),
        }
    }

    pub(super) fn return_expr(&mut self, value: Option<&Expr>) -> Res<()> {
        if let Some(e) = value {
            self.hint(e, Some(Dest::Caller), None);
            let value = self.consume(e)?;
            self.returned(value, e.span);
        }
        let Return { end, depth, .. } = self.returns;
        self.drop_waiting(0);
        self.leave_to(depth, end);
        Ok(())
    }

    /// A failure leaves the innermost `try` block or the function with `value`.
    pub(super) fn fail(&mut self, value: Operand) {
        let (end, depth, waiting) = match self.tries.last_mut() {
            Some(t) => {
                t.values.push(value);
                (t.end, t.depth, t.waiting)
            }
            None => (self.returns.end, self.returns.depth, 0),
        };
        let at = self.at;
        self.at = self.after(at);
        self.drop_waiting(waiting);
        self.leave_to(depth, end);
        self.at = self.after(at);
    }

    /// Where a failure goes.
    pub(super) fn failure(&self) -> Dest {
        self.tries.last().map_or(Dest::Caller, |t| t.to)
    }

    pub(super) fn try_block(&mut self, t: &TryBlockExpr, to: Dest) -> Res<Operand> {
        let end = self.point();
        self.tries.push(Try {
            end,
            depth: self.scopes.depth(),
            waiting: self.in_flight.len(),
            to,
            values: Vec::new(),
        });
        let output = self.output_of_try(self.type_of(to), t.body.span);
        let value = self.block(&t.body, To::Dest(Dest::Value(output)))?;
        let failures = self.tries.pop().map_or_else(Vec::new, |t| t.values);
        // It becomes one of the type of the block here.
        self.arrives(value);
        let value = self.made(self.type_of(to));
        self.edge(self.at, end);
        self.at = end;
        Ok(self.meet(failures.into_iter().chain([value]), to))
    }
}
