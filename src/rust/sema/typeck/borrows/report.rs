//! The messages for borrows that a body does not keep to.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::body::LocalId;
use super::super::capture::{captures_of, taken};
use super::super::flow::{Access, During, Event, Place, Root};
use super::super::lifetimes::{Lt, LtTy};
use super::super::ty::{Name, TyKind};
use super::Borrows;
use super::items::Blame;
use super::lives::{Cause, Life, Origin, Why};
use super::loans::Loan;
use super::solve::{Conflict, Later, Solver};
use crate::rust::ast::FnKind;
use crate::rust::diag::{Phase, RustError};
use crate::rust::names;
use crate::rust::span::Span;

impl Borrows<'_, '_> {
    pub(super) fn error(&mut self, span: Span, message: String) {
        self.add(RustError::new(Phase::Sema, span, message));
    }

    fn add(&mut self, error: RustError) {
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
                self.ended_while_lent(solver, &place, &loan, c.point);
                continue;
            }
            let node = super::node(solver.flow, c.point);
            let used = match &node.event {
                Event::Use(place, access) => {
                    let access = taken(self.cx, *access, place.ty());
                    Some(self.used_while_lent(place, access, &loan, node.span))
                }
                Event::Activate(other) => {
                    let other = self.loans[other.0 as usize].clone();
                    let (place, access) = (&other.place, Access::BorrowMut);
                    Some(self.used_while_lent(place, access, &loan, other.span))
                }
                Event::Drop(place) => {
                    Some(self.used_while_lent(place, Access::Assign, &loan, node.span))
                }
                Event::End(place) => {
                    self.ended_while_lent(solver, place, &loan, c.point);
                    None
                }
                Event::Relocate(_) => {
                    let message = "borrow may still be in use when `gen` block yields";
                    self.error(loan.span, message.into());
                    None
                }
                _ => None,
            };
            if let Some(error) = used {
                let error = self.with_borrow(error, &loan);
                let error = self.with_later(solver, error, &loan, c.point);
                self.add(error);
            }
        }
    }

    /// Adds where the borrow is that is in the way.
    fn with_borrow(&mut self, error: RustError, loan: &Loan) -> RustError {
        if loan.examined.is_some() {
            return error;
        }
        let name = loan.place.describe(self.cx, self.out);
        let name = name.map_or_else(|| "the value".into(), |n| format!("`{n}`"));
        let how = if loan.mutable { "mutably " } else { "" };
        let (span, by) = match loan.captured_by {
            None => (loan.span, String::new()),
            Some(id) => {
                let span = self.use_of_captured(loan).unwrap_or(loan.span);
                (
                    span,
                    format!(" by the {}", self.cx.sema.kind_of_unnamed(id)),
                )
            }
        };
        let when = match span == error.span {
            true => ", in the previous iteration of the loop",
            false => "",
        };
        error.with_note(span, format!("{name} is {how}borrowed{by} here{when}"))
    }

    /// Adds what still needs `loan` after the point `at`.
    fn with_later(
        &mut self,
        solver: &mut Solver<'_>,
        error: RustError,
        loan: &Loan,
        at: u32,
    ) -> RustError {
        match self.later(solver, loan.life, at) {
            Some(Later::Use(span)) if span != error.span => {
                error.with_note(span, "the borrow is later used here")
            }
            Some(Later::Use(_)) => error,
            Some(Later::Drop(place)) => {
                let Root::Local(id) = place.root else {
                    return error;
                };
                let local = &self.out.locals[id.0 as usize];
                let name = names::written(&local.name);
                let message = format!("the destructor of `{name}` can still use the borrow");
                error.with_note(local.span, message)
            }
            None => match self.returned_at(solver, loan.life) {
                Some(span) => error.with_note(span, "the borrow is returned here"),
                None => error,
            },
        }
    }

    fn used_while_lent(
        &mut self,
        place: &Place,
        access: Access,
        loan: &Loan,
        span: Span,
    ) -> RustError {
        let name = place.describe(self.cx, self.out);
        let name = name.map_or_else(|| "value".into(), |n| format!("`{n}`"));
        let during = loan.examined.map(|(_, during)| match during {
            During::Index => "indexing expression",
            During::Guard => "match guard",
        });
        let message = match (access, during) {
            (Access::Assign, Some(during)) => format!("cannot assign {name} in {during}"),
            (Access::BorrowMut, Some(during)) => {
                format!("cannot mutably borrow {name} in {during}")
            }
            _ => self.conflict(access, loan, &name),
        };
        RustError::new(Phase::Sema, span, message)
    }

    fn conflict(&self, access: Access, loan: &Loan, name: &str) -> String {
        match access {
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
        }
    }

    /// The variable or the temporary `place` ends at the point `at` although it is lent.
    fn ended_while_lent(&mut self, solver: &mut Solver<'_>, place: &Place, loan: &Loan, at: u32) {
        if let Some(id) = loan.captured_by
            && self.is_always_needed(solver, loan.life)
        {
            let name = loan.place.describe(self.cx, self.out).unwrap_or_default();
            let what = self.cx.sema.kind_of_unnamed(id);
            let message = format!(
                "{what} may outlive the current function, but it borrows `{name}`, which is \
                 owned by the current function"
            );
            let help = format!(
                "to force the {what} to take ownership of `{name}`, use the `move` keyword"
            );
            let error = RustError::new(Phase::Sema, loan.span, message);
            return self.add(error.with_note(Span::DUMMY, help));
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
            let message = "temporary value dropped while borrowed";
            let error = RustError::new(Phase::Sema, span, message);
            let error = self.with_later(solver, error, loan, at);
            let help = "consider binding the value to a variable with `let`, which keeps it longer";
            return self.add(error.with_note(Span::DUMMY, help));
        }
        let name = loan.place.describe(self.cx, self.out).unwrap_or_default();
        let span = self.use_of_captured(loan).unwrap_or(loan.span);
        let message = format!("`{name}` does not live long enough");
        let mut error = RustError::new(Phase::Sema, span, message);
        let mut ends = solver.flow.block_ends.iter();
        if let Some((_, end)) = ends.find(|(points, _)| points.contains(&at)) {
            let whole = Place::new(place.root, place.of);
            let whole = whole.describe(self.cx, self.out).unwrap_or_default();
            error = error.with_note(*end, format!("`{whole}` is dropped here, still borrowed"));
        }
        let error = self.with_later(solver, error, loan, at);
        self.add(error);
    }

    /// Where the closure uses the place that `loan` is of, if it captures the reference.
    fn use_of_captured(&mut self, loan: &Loan) -> Option<Span> {
        let captures = captures_of(self.cx, loan.captured_by?);
        let steps = |p: &Place| p.steps.iter().map(|s| s.0).collect::<Vec<_>>();
        let mut of_loan = captures.iter().filter(|c| {
            let used = c.place.used(self.cx);
            used.root == loan.place.root && steps(&used) == steps(&loan.place)
        });
        of_loan.next().map(|c| c.used_at)
    }

    /// Whether what has the lifetime can still be used when the function is over.
    fn is_always_needed(&self, solver: &mut Solver<'_>, life: Life) -> bool {
        let reached = solver.reached(life);
        let mut reached = reached.into_iter().map(|n| solver.life(n));
        reached.any(|l| self.is_universal(l))
    }

    fn is_parameter(&self, local: u32) -> bool {
        self.parameters.contains(&Some(LocalId(local)))
    }

    /// The parameter whose type has the lifetime `i` of the declaration.
    fn parameter_with(&self, i: u32) -> Option<usize> {
        let of = self.declared.as_ref()?;
        let has = |t: &LtTy| t.lts.contains(&Lt::Param(i));
        of.inputs.iter().position(has)
    }

    /// The name of the parameter whose type has the lifetime `i`, which the source leaves out,
    /// if one with a name in its place could be the lifetime `other`.
    fn unnamed_in(&self, i: u32, other: u32) -> Option<String> {
        let of = self.declared.as_ref()?;
        let is_named = |i: u32| of.params[i as usize].name.is_some();
        if is_named(i) || !is_named(other) || of.output.lts.contains(&Lt::Param(i)) {
            return None;
        }
        let id = self.parameters.get(self.parameter_with(i)?).copied()??;
        let name = &self.out.locals[id.0 as usize].name;
        (name != "self").then(|| names::written(name).into())
    }

    /// What the body belongs to.
    fn kind_of_body(&self) -> &'static str {
        let def = self.def;
        def.map_or("constant", |def| self.cx.sema.kind_of_fn(def))
    }

    /// If the function returns what has the lifetime `life`, where it does.
    fn returned_at(&self, solver: &mut Solver<'_>, life: Life) -> Option<Span> {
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

    /// Of what makes `longer` have to outlive `shorter`, the part to report.
    pub(super) fn blamed(&self, solver: &mut Solver<'_>, longer: Life, shorter: Life) -> Cause {
        let way = solver.way(longer, shorter);
        let causes = way.iter().map(|&f| self.lives.flows[f as usize].cause);
        let last = |is_one: fn(Why) -> bool| {
            let mut causes = causes.clone();
            causes.rfind(|c| c.span != Span::DUMMY && is_one(c.why))
        };
        let of: [fn(Why) -> bool; 5] = [
            |why| why == Why::Returned,
            |why| why == Why::ReturnedInside,
            |why| {
                matches!(
                    why,
                    Why::Other | Why::Called | Why::Callable | Why::Implemented(_) | Why::Hidden(_)
                )
            },
            |why| why == Why::Given,
            |why| why == Why::Written,
        ];
        let cause = of.into_iter().find_map(last);
        cause.unwrap_or(Cause::always(Span::DUMMY))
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

    /// The `impl Trait` type `index` of the function stands for something with a lifetime that it
    /// does not capture.
    fn hides_too_much(&mut self, index: u32) -> String {
        let info = self.def.and_then(|d| self.cx.sema.def_info(d).ok());
        let bounds = info.and_then(|d| d.opaques.get(index as usize).cloned());
        let of = self
            .cx
            .sema
            .show_opaque(bounds.as_deref().unwrap_or_default());
        format!("hidden type for `{of}` captures lifetime that does not appear in bounds")
    }

    /// The function demands more of the lifetimes of its declaration than that says.
    pub(super) fn too_short(&mut self, solver: &mut Solver<'_>, longer: Life, shorter: Life) {
        let Cause { span, why, .. } = self.blamed(solver, longer, shorter);
        #[cfg(feature = "codegen_test")]
        self.dump_pair(solver, longer, shorter);
        let origin = |s: &Self, l: Life| s.lives.origins[l.index()];
        let way = solver.way(longer, shorter);
        let mut aliases = way
            .iter()
            .filter_map(|&f| self.lives.flows[f as usize].alias);
        let message = match (origin(self, longer), origin(self, shorter)) {
            (Origin::OfType(_), _) if let Some(ty) = aliases.next() => {
                let what = match self.cx.kind(ty) {
                    TyKind::Proj(..) => "associated type",
                    _ => "opaque type",
                };
                let of = self.cx.sema.show_ty(ty);
                format!("the {what} `{of}` may not live long enough")
            }
            (Origin::OfType(i), _) => {
                let generics = self.scope.generics.params.get(i as usize);
                let name = generics.map_or("Self", |p| self.cx.sema.tys.name(p.name));
                format!("the parameter type `{name}` may not live long enough")
            }
            (Origin::Param(_), Origin::Hidden(i)) => self.hides_too_much(i),
            (Origin::Param(_), Origin::Param(_)) if let Why::Hidden(i) = why => {
                self.hides_too_much(i)
            }
            (Origin::Param(a), Origin::Static)
                if why == Why::Called && self.parameter_with(a).is_some() =>
            {
                format!("borrowed data escapes outside of {}", self.kind_of_body())
            }
            (Origin::Param(a), Origin::Param(b)) => {
                let name = self.unnamed_in(a, b).or_else(|| self.unnamed_in(b, a));
                match name {
                    Some(name) => format!("explicit lifetime required in the type of `{name}`"),
                    None => "lifetime may not live long enough".into(),
                }
            }
            _ => "lifetime may not live long enough".into(),
        };
        let is_of_type = matches!(origin(self, longer), Origin::OfType(_));
        let message = match &self.blame {
            Some(Blame::All(text)) => String::from(*text),
            Some(Blame::One(text)) => text.clone(),
            Some(Blame::Lifetimes(text)) if !is_of_type => String::from(*text),
            _ => message,
        };
        self.error(span, message);
    }

    /// What holds for one lifetime has to hold for all.
    pub(super) fn not_general(&mut self, solver: &mut Solver<'_>, any: Life, other: Life) {
        let Cause { span, why, .. } = self.blamed(solver, any, other);
        #[cfg(feature = "codegen_test")]
        self.dump_pair(solver, any, other);
        let message = match (&self.blame, why) {
            (Some(Blame::All(text) | Blame::Lifetimes(text)), _) => String::from(*text),
            (Some(Blame::One(text)), _) => text.clone(),
            (None, Why::Callable) => {
                "mismatched types: one type is more general than the other".into()
            }
            (None, Why::Implemented(id)) => {
                let name = self.cx.sema.name_of(Name::Trait(id));
                format!("implementation of `{name}` is not general enough")
            }
            _ => "lifetime may not live long enough".into(),
        };
        self.error(span, message);
    }
}
