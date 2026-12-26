//! The messages for borrows that a body does not keep to.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::capture::taken;
use super::super::flow::{Access, Event, Place, Root};
use super::Borrows;
use super::lives::{Life, Origin, Why};
use super::loans::Loan;
use super::solve::{Conflict, Solver};
use crate::rust::ast::FnKind;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;

impl Borrows<'_, '_> {
    fn error(&mut self, span: Span, message: String) {
        let error = RustError::new(Phase::Sema, span, message);
        let is_same = |e: &RustError| e.span == error.span && e.message == error.message;
        if !self.errors.iter().any(is_same) {
            self.errors.push(error);
        }
    }

    pub(super) fn report(&mut self, solver: &mut Solver<'_>, conflicts: Vec<Conflict>) {
        for c in conflicts {
            let loan = self.loans[c.loan.0 as usize].clone();
            if c.is_after {
                let place = Place::new(loan.place.root, loan.place.of);
                self.ended_while_lent(solver, &place, &loan);
                continue;
            }
            let node = super::node(solver.flow, c.point);
            match &node.event {
                Event::Use(place, access) => {
                    let access = taken(self.cx, *access, place.ty());
                    self.used_while_lent(place, access, &loan, node.span);
                }
                Event::Activate(other) => {
                    let other = self.loans[other.0 as usize].clone();
                    self.used_while_lent(&other.place, Access::BorrowMut, &loan, other.span);
                }
                Event::Drop(place) => {
                    self.used_while_lent(place, Access::Assign, &loan, node.span);
                }
                Event::End(place) => self.ended_while_lent(solver, place, &loan),
                _ => {}
            }
        }
    }

    fn used_while_lent(&mut self, place: &Place, access: Access, loan: &Loan, span: Span) {
        let name = place.describe(self.cx, self.out);
        let name = name.map_or_else(|| "value".into(), |n| format!("`{n}`"));
        let message = match access {
            Access::Read | Access::Inspect => {
                format!("cannot use {name} because it was mutably borrowed")
            }
            Access::Borrow => {
                format!("cannot borrow {name} as immutable because it is also borrowed as mutable")
            }
            Access::BorrowMut if loan.mutable => {
                format!("cannot borrow {name} as mutable more than once at a time")
            }
            Access::BorrowMut => {
                format!("cannot borrow {name} as mutable because it is also borrowed as immutable")
            }
            Access::Move | Access::Take => {
                format!("cannot move out of {name} because it is borrowed")
            }
            Access::Assign | Access::Init => {
                format!("cannot assign to {name} because it is borrowed")
            }
        };
        self.error(span, message);
    }

    /// The variable or the temporary `place` ends although it is lent.
    fn ended_while_lent(&mut self, solver: &mut Solver<'_>, place: &Place, loan: &Loan) {
        if let Some(id) = loan.captured_by
            && self.is_always_needed(solver, loan.life)
        {
            let name = loan.place.describe(self.cx, self.out).unwrap_or_default();
            let what = self.cx.sema.kind_of_unnamed(id);
            let message = format!(
                "{what} may outlive the current function, but it borrows `{name}`, which is \
                 owned by the current function"
            );
            return self.error(loan.span, message);
        }
        let is_temporary = matches!(place.root, Root::Slot(_));
        if let Some(at) = self.returned_at(solver, loan.life) {
            let what = match at == loan.span {
                true => "reference to",
                false => "value referencing",
            };
            let of = match place.root {
                Root::Local(id) => {
                    let name = Place::new(place.root, place.of);
                    let name = name.describe(self.cx, self.out).unwrap_or_default();
                    match self.is_parameter(id.0) {
                        true => format!("function parameter `{name}`"),
                        false => format!("local variable `{name}`"),
                    }
                }
                _ => "temporary value".into(),
            };
            return self.error(at, format!("cannot return {what} {of}"));
        }
        if is_temporary {
            let span = match place.root {
                Root::Slot(n) => self.slots[n as usize].1,
                _ => loan.span,
            };
            return self.error(span, "temporary value dropped while borrowed".into());
        }
        let name = loan.place.describe(self.cx, self.out).unwrap_or_default();
        self.error(loan.span, format!("`{name}` does not live long enough"));
    }

    /// Whether what has the lifetime can still be used when the function is over.
    fn is_always_needed(&self, solver: &mut Solver<'_>, life: Life) -> bool {
        let reached = solver.reached(self.lives.known(life));
        let mut reached = reached.into_iter().map(|n| solver.life(n));
        reached.any(|l| self.is_universal(l))
    }

    fn is_parameter(&self, local: u32) -> bool {
        self.parameters.contains(&local)
    }

    /// If the function returns what has the lifetime `life`, where it does.
    fn returned_at(&self, solver: &mut Solver<'_>, life: Life) -> Option<Span> {
        let life = self.lives.known(life);
        let reached = solver.reached(life);
        for n in reached {
            let other = solver.life(n);
            if self.is_universal(other) {
                let way = solver.way(life, other);
                let last = way
                    .iter()
                    .map(|&f| self.lives.flows[f as usize].cause)
                    .rfind(|c| c.why == Why::Returned);
                if let Some(cause) = last {
                    return Some(cause.span);
                }
            }
        }
        None
    }

    /// The place of the flow that makes `longer` have to outlive `shorter`.
    pub(super) fn blamed(&self, solver: &mut Solver<'_>, longer: Life, shorter: Life) -> Span {
        let way = solver.way(longer, shorter);
        let causes = way.iter().map(|&f| self.lives.flows[f as usize].cause);
        let last = |why: &[Why]| {
            let mut causes = causes.clone();
            causes.rfind(|c| c.span != Span::DUMMY && why.contains(&c.why))
        };
        let of = [&[Why::Returned][..], &[Why::Other], &[Why::Given]];
        let cause = of.into_iter().find_map(last);
        cause.map_or(Span::DUMMY, |c| c.span)
    }

    /// The closure `id` gives away at `span` what it borrows from itself while it is called.
    pub(super) fn escapes_body(&mut self, id: u32, span: Span) {
        let def = self.cx.sema.defs.closures.get(&id);
        let message = match def.map(|d| d.kind) {
            Some(FnKind::FnMut) => "captured variable cannot escape `FnMut` closure body",
            _ => "lifetime may not live long enough",
        };
        self.error(span, message.into());
    }

    /// The function demands more of the lifetimes of its declaration than that says.
    pub(super) fn too_short(&mut self, solver: &mut Solver<'_>, longer: Life, shorter: Life) {
        let span = self.blamed(solver, longer, shorter);
        self.dump_pair(solver, longer, shorter);
        let origin = |s: &Self, l: Life| s.lives.origins[l.index()];
        let message = match (origin(self, longer), origin(self, shorter)) {
            (Origin::OfType(i), _) => {
                let generics = self.scope.generics.params.get(i as usize);
                let name = generics.map_or("Self", |p| self.cx.sema.tys.name(p.name));
                format!("the parameter type `{name}` may not live long enough")
            }
            (Origin::Param(_), Origin::Hidden(_)) => {
                "hidden type captures lifetime that does not appear in bounds".into()
            }
            _ => "lifetime may not live long enough".into(),
        };
        self.error(span, message);
    }

    /// What holds for one lifetime has to hold for all.
    pub(super) fn not_general(&mut self, solver: &mut Solver<'_>, any: Life, other: Life) {
        let span = self.blamed(solver, any, other);
        self.dump_pair(solver, any, other);
        self.error(span, "lifetime may not live long enough".into());
    }
}
