//! What happens to values, for the pass that follows lifetimes: they wait, they become others,
//! calls take them, and closures capture them.

use alloc::format;
use alloc::vec::Vec;

use super::super::body::*;
use super::super::borrows::{Active, Call, Held, Why};
use super::super::capture::{self, Mode};
use super::super::defs::Res;
use super::super::promote::Promoter;
use super::super::ty::*;
use super::calls::Called;
use super::control::Dest;
use super::scopes::Kind;
use super::*;
use crate::rust::ast::*;
use crate::rust::diag::Phase;

impl Builder<'_, '_> {
    /// `value` is used here, and exists up to this point.
    pub(super) fn arrives(&mut self, value: Operand) {
        self.arrives_at(value, [self.at; 2]);
    }

    /// `value` is used at each of the two points, which are on different ways.
    pub(super) fn arrives_at(&mut self, value: Operand, to: [Point; 2]) {
        if !value.of.lives.is_empty() {
            let lives = self.lives_needed(value.of);
            self.waits(value, lives, to);
        }
    }

    /// What has the lifetimes `lives` in `value` waits up to the points `to`.
    fn waits(&mut self, value: Operand, lives: List, to: [Point; 2]) {
        let ways = self.meets.get(&value.made).into_iter().flatten();
        for from in ways.copied().chain([value.made]) {
            let is_instant = to.contains(&from);
            let to = if is_instant { [from; 2] } else { to };
            if !is_instant || self.borrows.names_more && lives.len > 0 {
                let named = value.of.lives;
                self.borrows.held.push(Held {
                    lives,
                    named,
                    from,
                    to,
                });
            }
        }
    }

    /// The value of the type of `to` that the values `of` are here, each on its own way.
    pub(super) fn meet(&mut self, of: impl IntoIterator<Item = Operand>, to: Dest) -> Operand {
        let value = self.made(self.type_of(to));
        if self.is_on() {
            let mut from = Vec::new();
            for v in of {
                from.push(v.made);
                from.extend(self.meets.get(&v.made).into_iter().flatten().copied());
            }
            self.meets.insert(value.made, from);
        }
        value
    }

    /// A statement drops `value` here.
    pub(super) fn discard(&mut self, value: Operand) {
        if self.is_on()
            && let Some(lives) = self.lives_of_drop(value.of)
        {
            self.waits(value, lives, [self.at; 2]);
        }
    }

    /// The next demands arise here.
    pub(super) fn arise(&mut self, span: Span) {
        self.arise_by(span, Why::Other);
    }

    fn arise_by(&mut self, span: Span, why: Why) {
        let at = self.is_reached().then_some(self.at);
        self.borrows.arise(at, span, why);
    }

    /// `value` becomes one of the type `to`.
    pub(super) fn pass(&mut self, value: Operand, to: Typed, span: Span) {
        if self.is_on() {
            self.arrives(value);
            self.arise(span);
            self.convert(value.of, to);
        }
    }

    /// The same for a value that waits for others then. The result is what waits.
    pub(super) fn passed(&mut self, value: Operand, to: Option<Typed>, span: Span) -> Operand {
        match to {
            Some(to) if self.is_on() => {
                self.pass(value, to, span);
                Operand {
                    reserved: value.reserved,
                    ..self.made(to)
                }
            }
            _ => value,
        }
    }

    /// The same for what a call takes for a parameter of the type `to`.
    pub(super) fn called_with(&mut self, value: Operand, to: Option<Typed>, span: Span) -> Operand {
        if let Some(to) = to.filter(|_| self.is_on()) {
            self.arrives(value);
            self.arise_by(span, Why::Called);
            self.convert(value.of, to);
            let reserved = value.reserved;
            return Operand {
                reserved,
                ..self.made(to)
            };
        }
        value
    }

    /// The parameter `value` is a variable of the type `to`.
    pub(super) fn given(&mut self, value: Operand, to: Typed, span: Span) {
        if self.is_on() {
            self.arrives(value);
            self.arise_by(span, Why::Given);
            self.convert(value.of, to);
        }
    }

    /// `value` is what the function or closure gives.
    pub(super) fn returned(&mut self, value: Operand, span: Span) {
        if self.is_on() {
            self.arrives(value);
            self.arise_by(span, Why::Returned);
            let to = self.returns.to;
            self.convert(value.of, to);
        }
    }

    /// `expr as to`
    pub(super) fn cast(&mut self, value: Operand, to: Typed, span: Span) {
        if self.is_on() {
            self.arrives(value);
            self.arise(span);
            self.cast_to(value.of, to);
        }
    }

    /// The values that wait here are dropped on a way out to where only the first `count` of
    /// them exist.
    pub(super) fn drop_waiting(&mut self, count: usize) {
        if !self.is_on() {
            return;
        }
        for i in count..self.in_flight.len() {
            self.discard(self.in_flight[i]);
        }
    }

    /// A place for the value of `e`, which lasts as long as its scope.
    pub(super) fn kept(&mut self, value: Operand, e: &Expr) -> Place {
        if !self.is_on() {
            return Place::new(Root::Temp, value.of);
        }
        let until = match self.extended.get(&expr_key(e)) {
            Some(until) => *until,
            None => Until::EndOf(self.scopes.innermost(Kind::Temporaries)),
        };
        let slot = self.new_slot(value, until, e.span);
        self.has_value_of(e);
        slot
    }

    /// A place that has `value` up to `until`.
    pub(super) fn new_slot(&mut self, value: Operand, until: Until, span: Span) -> Place {
        let number = self.borrows.new_temporary(value.of, span);
        let slot = Place::new(Root::Slot(number), value.of);
        if let Until::EndOf(scope) = until {
            self.add_slot(scope, slot.clone());
        }
        self.used(slot.clone(), Access::Init, span);
        self.arrives(value);
        slot
    }

    /// Notes what the declaration `l` extends (Reference,
    /// `destructors.scope.lifetime-extension`). The result is how long its variables live.
    pub(super) fn extends(&mut self, l: &LetStmt) -> Until {
        let block = Until::EndOf(self.scopes.innermost(Kind::Block));
        if !self.is_on() {
            return block;
        }
        let until = match (l.is_super, self.extended.get(&pat_key(&l.pat))) {
            (false, _) => block,
            (true, Some(until)) => *until,
            // Its initializer extends nothing.
            (true, None) => return Until::EndOf(self.scopes.innermost(Kind::Temporaries)),
        };
        let (out, sema) = (self.out, &*self.borrows.cx.sema);
        let extended = &mut self.extended;
        out.extended_by_let(sema, l, &mut |key| {
            extended.insert(key, until);
        });
        until
    }

    /// The value of a constant extends its temporaries to the end of the program.
    pub(super) fn extend_forever(&mut self, e: &Expr) {
        self.extend_to(e, Until::EndOfProgram);
    }

    /// The value of `e` extends its temporaries like the initializer of a `let` in the innermost
    /// block.
    pub(super) fn extend_to_block(&mut self, e: &Expr) {
        self.extend_to(e, Until::EndOf(self.scopes.innermost(Kind::Block)));
    }

    fn extend_to(&mut self, e: &Expr, until: Until) {
        if self.is_on() {
            let (out, sema) = (self.out, &*self.borrows.cx.sema);
            let extended = &mut self.extended;
            out.extended_by(sema, e, &mut |key| {
                extended.insert(key, until);
            });
        }
    }

    /// The same for a constant block.
    pub(super) fn extend_block_forever(&mut self, b: &Block) {
        if self.is_on() {
            let (out, sema) = (self.out, &*self.borrows.cx.sema);
            let extended = &mut self.extended;
            out.extended_by_block(sema, b, &mut |key| {
                extended.insert(key, Until::EndOfProgram);
            });
        }
    }

    /// The variable if `pat` is the name of a whole value.
    fn whole_variable(&self, pat: &Pat) -> Option<LocalId> {
        let is_whole = matches!(
            &pat.kind,
            PatKind::Ident {
                by_ref: false,
                subpat: None,
                ..
            }
        );
        let id = self.out.bindings.get(&pat_key(pat)).copied();
        id.filter(|_| is_whole && self.is_on())
    }

    /// The variable that `pat` declares has the type `of`, which the source writes for it.
    pub(super) fn declare_as(&mut self, pat: &Pat, of: Typed) {
        if let Some(id) = self.whole_variable(pat)
            && self.out.locals[id.0 as usize].ty == of.ty
        {
            self.borrows.declare(id, of);
        }
    }

    /// Binds `pat` to a parameter of the type `of`.
    pub(super) fn bind_param(&mut self, pat: &Pat, of: Typed) -> Res<()> {
        self.declare_as(pat, of);
        let value = self.made(of);
        self.bind_value(pat, value)
    }

    /// Binds `pat` to a value that comes from outside of the body or the loop.
    pub(super) fn bind_value(&mut self, pat: &Pat, value: Operand) -> Res<()> {
        self.arise(pat.span);
        let block = Until::EndOf(self.scopes.innermost(Kind::Block));
        self.is_given = true;
        let bound = match self.whole_variable(pat) {
            Some(id) => {
                self.begins(id, block);
                self.bound(id, value, pat.span);
                self.init(pat);
                Ok(())
            }
            None => {
                let place = match self.is_on() {
                    true => self.new_slot(value, block, pat.span),
                    false => Place::new(Root::Temp, value.of),
                };
                self.bind(pat, &place, pat.span)
            }
        };
        self.is_given = false;
        bound
    }

    /// The variable `id` gets `value` when it begins.
    pub(super) fn bound(&mut self, id: LocalId, value: Operand, span: Span) {
        if self.is_on() {
            self.bindings.push((id, value, span));
        }
    }

    /// The variable `id` begins at this point.
    pub(super) fn begun(&mut self, id: LocalId) {
        if !self.is_on() {
            return;
        }
        let to = self.local(id).of;
        let (own, rest) = core::mem::take(&mut self.bindings)
            .into_iter()
            .partition(|b| b.0 == id);
        self.bindings = rest;
        let own: Vec<(LocalId, Operand, Span)> = own;
        for (_, value, span) in own {
            match self.is_given {
                true => self.given(value, to, span),
                false => self.pass(value, to, span),
            }
        }
    }

    /// Borrows the place for a receiver. The reference is mutable once the call takes it. Up to
    /// then others can read the place.
    pub(super) fn reserved(&mut self, place: Place, span: Span) -> Operand {
        if !self.is_on() {
            return self.borrowed(place, true, span);
        }
        if matches!(place.root, Root::Local(id) if self.is_guarded(id)) {
            self.changes_in_guard(&place, Access::BorrowMut, span);
        }
        self.used(place.clone(), Access::Borrow, span);
        self.arise(span);
        let (at, ty) = (self.at, place.ty());
        let ty = self.cx.sema.tys.reference(true, ty);
        let (lives, loan) = self.borrow_of(&place, true, at, span);
        if let Some(loan) = loan {
            self.borrows.loans[loan.0 as usize].active = Active::Reserved;
        }
        let mut value = self.made(Typed { ty, lives });
        value.reserved = Some((at, loan));
        value
    }

    /// A call takes `value`.
    fn activate(&mut self, value: Operand, span: Span) {
        let Some((at, loan)) = value.reserved else {
            return;
        };
        if at == self.at {
            // Nothing has happened in between.
            if let Event::Use(_, access) = &mut self.flow.nodes[at.0 as usize].event {
                *access = Access::BorrowMut;
            }
        } else if let Some(loan) = loan {
            self.event(Event::Activate(loan), span);
        }
        if let Some(loan) = loan {
            self.borrows.loans[loan.0 as usize].active = Active::From(self.at);
        }
    }

    /// `e` will be used as a value of the type `to`, or as an argument of `call`. That tells
    /// which lifetimes of its parameters the result of a closure in it has.
    pub(super) fn hint(&mut self, e: &Expr, to: Option<Dest>, call: Option<&Call>) {
        if !self.is_on() {
            return;
        }
        self.expected = to.map(|to| (expr_key(e), to));
        let ty = self.ty(e);
        if self.hinted.is_empty() || !self.has_hinted(ty) {
            return;
        }
        let trial = self.borrows.begin_trial();
        let to = to.map(|to| self.type_of(to));
        if let Some(to) = to.filter(|to| self.borrows.has_binder(to.ty)) {
            let value = self.fresh(ty);
            self.convert(value, to);
        }
        if let Some(call) = call {
            self.demand_of_call(call.gives.clone());
        }
        self.borrows.demand_of_results(ty);
        self.borrows.end_trial(trial);
    }

    /// Whether the type has a closure that needs a hint.
    fn has_hinted(&self, ty: Ty) -> bool {
        let kind = self.cx.kind(ty);
        if let TyKind::Closure(id, _) = kind {
            return self.hinted.contains(&id);
        }
        let mut found = false;
        super::super::infer::parts(&kind, &mut |t| found = found || self.has_hinted(t));
        found
    }

    /// The tuple `e` of the values of `es`.
    pub(super) fn tuple(&mut self, e: &Expr, es: &[Expr]) -> Res<Operand> {
        let ty = self.ty(e);
        let types = match self.cx.kind(ty) {
            TyKind::Tuple(types) if self.is_on() => types,
            _ => {
                self.operands(es, |_, _| None)?;
                return Ok(self.nothing(e));
            }
        };
        let values = self.operands(es, |s, (i, e)| {
            // A coercion can have changed it.
            let ty = types.get(i).copied().filter(|ty| *ty != s.ty(e))?;
            Some(s.fresh(ty))
        })?;
        values.iter().for_each(|v| self.arrives(*v));
        let parts: Vec<Typed> = values.iter().map(|v| v.of).collect();
        let of = self.joined(ty, &parts);
        Ok(self.made(of))
    }

    /// The result of a call that takes `values`, which have the types of its parameters. Its
    /// expression `e` is one of the type of the result.
    fn finish_call(&mut self, e: &Expr, call: Option<Call>, values: &[Operand]) -> Operand {
        let ty = self.ty(e);
        self.can_panic();
        values.iter().for_each(|v| self.arrives(*v));
        self.arise_by(e.span, Why::Called);
        let of = match call {
            Some(call) => self.result_of_call(call.gives, ty),
            None => {
                let given: Vec<Typed> = values.iter().map(|v| v.of).collect();
                self.unknown(&given, ty)
            }
        };
        self.made(of)
    }

    /// The signature with which `callee` is called.
    pub(super) fn call_of(&mut self, callee: &Expr, called: &Called) -> Option<Call> {
        if !self.is_on() {
            return None;
        }
        self.borrows.arise_everywhere(callee.span);
        let by = self.out.calls.get(&expr_key(callee)).map(|c| c.by);
        self.signature_of(called.of, by, called.value.of)
    }

    /// The same for the method or operator with the results at `key`.
    pub(super) fn call_at(&mut self, key: Key, written: &GenericArgs, span: Span) -> Option<Call> {
        if !self.is_on() || !self.out.callees.contains_key(&key) {
            return None;
        }
        self.borrows.arise_everywhere(span);
        self.signature_at(key, written)
    }

    /// The call `e`, which takes `called` and `values`.
    pub(super) fn call_with(
        &mut self,
        e: &Expr,
        called: Option<Operand>,
        call: Option<Call>,
        values: &[Operand],
    ) -> Operand {
        if !self.is_on() {
            let ty = self.ty(e);
            return self.made(ty);
        }
        values.iter().for_each(|v| self.activate(*v, e.span));
        called.into_iter().for_each(|v| self.arrives(v));
        self.finish_call(e, call, values)
    }

    /// The result of the operator `e` for these operands.
    pub(super) fn operated(&mut self, e: &Expr, values: &[Operand]) -> Operand {
        let ty = self.ty(e);
        if self.is_overloaded_op(e) {
            self.calls_trait(e.span, |_| "cannot call non-const operator".into());
        }
        self.can_panic();
        values.iter().for_each(|v| self.activate(*v, e.span));
        if !self.is_on() || values.iter().all(|v| v.of.lives.is_empty()) {
            return self.made(ty);
        }
        let call = self.call_at(expr_key(e), &GenericArgs::EMPTY, e.span);
        let params = call.iter().flat_map(|c| c.params.iter().copied());
        let params: Vec<Typed> = params.collect();
        let values = values.iter().enumerate();
        let values: Vec<Operand> = values
            .map(|(i, v)| self.passed(*v, params.get(i).copied(), e.span))
            .collect();
        self.finish_call(e, call, &values)
    }

    /// `future.await`
    pub(super) fn awaited(&mut self, e: &Expr, future: Operand) -> Operand {
        let ty = self.ty(e);
        let types = self.in_flight.iter().map(|v| v.of.ty);
        let types = types.chain([future.of.ty]).collect();
        let at = self.after(self.at);
        self.at = at;
        self.flow.waits.push(Wait { at, types });
        if !self.is_on() {
            return self.made(ty);
        }
        self.arrives(future);
        // The future that waits can be dropped.
        self.can_panic();
        self.arise(e.span);
        let future = self.weakened(future.of);
        self.require(("future", "IntoFuture"), &[future]);
        let of = self.projection(("future", "IntoFuture", "Output"), &[future], ty);
        self.made(of)
    }

    /// The output of `value?`, if it is of the type `ty`, and the residual.
    pub(super) fn branched(&mut self, value: Operand, ty: Ty, span: Span) -> (Operand, Operand) {
        if !self.is_on() {
            // Nothing asks for the type of the residual without lifetimes.
            return (self.made(ty), value);
        }
        self.arrives(value);
        self.arise(span);
        let output = self.projected_to(("ops", "Try", "Output"), &[value.of]);
        let residual = self.projected_to(("ops", "Try", "Residual"), &[value.of]);
        (self.made(output), self.made(residual))
    }

    /// What the innermost `try` block or the function gives if it fails with `residual`.
    pub(super) fn fails_with(&mut self, residual: Operand, span: Span) -> Operand {
        let to = self.failure();
        let mut failed = self.type_of(to);
        if self.is_on() {
            self.arrives(residual);
            self.arise(span);
            let residual = self.weakened(residual.of);
            failed = self.fresh(failed.ty);
            self.require(("ops", "FromResidual"), &[failed, residual]);
        }
        let failed = self.made(failed);
        self.goes(failed, to, span)
    }

    /// The same for `do yeet value`.
    pub(super) fn yields_failure(&mut self, value: Operand, span: Span) -> Operand {
        match self.wrapped(("ops", "Yeet"), value.of) {
            Some(of) => self.fails_with(Operand { of, ..value }, span),
            None => value,
        }
    }

    /// The output of the `try` block with the result `result`.
    pub(super) fn output_of_try(&mut self, result: Typed, span: Span) -> Typed {
        if !self.is_on() {
            return result;
        }
        self.arise(span);
        self.projected_to(("ops", "Try", "Output"), &[result])
    }

    /// The iterator of a `for` loop over `value`.
    pub(super) fn iterator(&mut self, value: Operand, span: Span) -> Place {
        if !self.is_on() {
            return Place::new(Root::Temp, value.of);
        }
        self.arrives(value);
        self.arise(span);
        let value = self.weakened(value.of);
        self.require(("iter", "IntoIterator"), &[value]);
        let of = self.projected_to(("iter", "IntoIterator", "IntoIter"), &[value]);
        let iterator = self.made(of);
        let scope = Until::EndOf(self.scopes.innermost(Kind::Temporaries));
        self.new_slot(iterator, scope, span)
    }

    /// The next item of the iterator, which has the type `item`.
    pub(super) fn next_item(&mut self, iterator: &Place, item: Ty, span: Span) -> Operand {
        if !self.is_on() {
            return self.made(item);
        }
        self.borrowed(iterator.clone(), true, span);
        self.arise(span);
        self.can_panic();
        let of = iterator.of;
        let of = self.projection(("iter", "Iterator", "Item"), &[of], item);
        self.made(of)
    }

    /// The closure or coroutine `id`, which takes its captures here.
    pub(super) fn capture(&mut self, e: &Expr, id: u32) -> Operand {
        let captures = capture::captures_of(self.cx, id);
        let first = self.in_flight.len();
        for c in captures.iter() {
            let place = self.captured_place(&c.place);
            let (value, loan) = match c.mode {
                Mode::Ref => self.lent(place, false, e.span),
                Mode::Mut => self.lent(place, true, e.span),
                Mode::Value => (self.consumed(place, e.span), None),
            };
            if let Some(loan) = loan {
                self.borrows.loans[loan.0 as usize].captured_by = Some(id);
            }
            self.in_flight.push(value);
        }
        let values = self.in_flight.split_off(first);
        values.iter().for_each(|v| self.arrives(*v));
        self.arise(e.span);
        let mut parts: Vec<Typed> = values.iter().map(|v| v.of).collect();
        if self.is_on() {
            // Its type tells the type of the result as well.
            let result = self.returned_by(id);
            parts.push(self.fresh(result));
        }
        let ty = self.ty(e);
        let of = self.joined(ty, &parts);
        self.demand_of_closure(id, of);
        self.made(of)
    }

    /// The places that the closure `id` captures.
    pub(super) fn captured_places(&mut self, id: u32) -> Vec<Place> {
        if !self.is_on() {
            return Vec::new();
        }
        let captures = capture::captures_of(self.cx, id);
        let places = captures.iter().map(|c| self.captured_place(&c.place));
        places.collect()
    }

    /// Begins what the closure `id` captures in its body.
    pub(super) fn begin_captures(&mut self, id: u32) {
        for (i, place) in self.captured_places(id).into_iter().enumerate() {
            self.arise(Span::DUMMY);
            if self.capture_is(i, place.typed()) {
                let block = self.scopes.innermost(Kind::Block);
                self.add_slot(block, place);
            }
        }
    }

    /// The part of a variable that a closure captures.
    fn captured_place(&mut self, of: &capture::Place) -> Place {
        let used = of.used(self.cx);
        let mut place = self.local(of.local);
        let mut variant = 0;
        for (step, to) in used.steps {
            let from = place.typed();
            let to = match step {
                Step::Deref => self.target_of(from, to.ty),
                Step::Variant(v) => {
                    variant = v;
                    from
                }
                Step::Field(i) => {
                    let v = core::mem::take(&mut variant);
                    self.field_type(from, v, i, to.ty)
                }
                _ => from,
            };
            place = place.step(step, to);
        }
        place
    }

    /// Whether a borrow of the value `e` is one of a constant, which lives as long as the program.
    pub(super) fn is_promoted(&mut self, e: &Expr, mutable: bool) -> bool {
        let is_empty = |e: &Expr| matches!(&e.kind, ExprKind::Array(es) if es.is_empty());
        if !self.is_on() || mutable && !is_empty(e) {
            return false;
        }
        let mut promoter = Promoter {
            in_constant: self.in_constant,
            through: Vec::new(),
            out: self.out,
            borrows: &mut self.borrows,
        };
        promoter.is_promoted(e)
    }

    /// The reference that a method returns for the place that `receiver` borrows, and for
    /// `index`. It leads to a value of the type `target`.
    pub(super) fn result_of_overloaded(
        &mut self,
        by: Overloaded,
        receiver: Operand,
        index: Option<Operand>,
        (mutable, target): (bool, Ty),
        span: Span,
    ) -> Typed {
        let ty = self.cx.sema.tys.reference(mutable, target);
        if !self.is_on() {
            return ty.into();
        }
        self.arrives(receiver);
        index.into_iter().for_each(|v| self.arrives(v));
        self.arise(span);
        for parameter in [receiver].into_iter().chain(index) {
            self.is_parameter_type(parameter.of);
        }
        let (of, name) = match by {
            Overloaded::Deref(ty) => (ty, ("ops", "Deref", "Target")),
            Overloaded::Index(ty, _) => (ty, ("ops", "Index", "Output")),
        };
        let mut container = self.target_of(receiver.of, of);
        if !mutable {
            // A shared reference to it is also one to what the type is a subtype of.
            container = self.weakened(container);
        }
        let mut args = alloc::vec![container];
        args.extend(index.map(|v| v.of));
        self.require(by.operator(mutable), &args);
        if let Some(&life) = self.lives_of(receiver.of.lives).first() {
            self.demand_relied_of_operator(by.operator(mutable), &args, life);
        }
        let to = self.projection(name, &args, target);
        self.reference_like(receiver.of, ty, to)
    }

    /// `value` is for the target `lhs` of a destructuring assignment.
    pub(super) fn taken_for(&mut self, lhs: &Expr, value: Operand) {
        if self.is_on() {
            self.taken.insert(expr_key(lhs), value);
        }
    }

    pub(super) fn taken_of(&mut self, lhs: &Expr) -> Option<Operand> {
        self.taken.remove(&expr_key(lhs))
    }

    /// The source writes the type of what has the type `of`.
    pub(super) fn annotated(&mut self, te: Option<&TypeExpr>, of: Typed) {
        if let (true, Some(te)) = (self.is_on(), te) {
            let written = self.written_as(te, of.ty, false);
            self.arise(te.span);
            self.convert(written, of);
            self.convert(of, written);
        }
    }

    /// Gives the variables of `pat` what the guard of an arm sees of `place`: the references
    /// that they bind, and for the others the parts that they match, which the guard borrows.
    /// The result are these borrows.
    pub(super) fn enter_guard(
        &mut self,
        pat: &Pat,
        place: &Place,
        span: Span,
    ) -> Res<Vec<Operand>> {
        self.guard = Guard::Sees(Vec::new());
        self.pat(pat, place.clone(), None, span)?;
        let guard = core::mem::replace(&mut self.guard, Guard::None);
        self.init(pat);
        self.begun.clear();
        Ok(match guard {
            Guard::Sees(seen) => seen,
            _ => Vec::new(),
        })
    }

    /// What follows must not change what something has seen at `places`, nor the pointers that lead
    /// there.
    pub(super) fn protect(
        &mut self,
        places: &[(Place, Look)],
        during: During,
        span: Span,
    ) -> Protected {
        let first = self.borrows.loans.len();
        let mut all: Vec<(Place, Look)> = Vec::with_capacity(places.len());
        for (place, look) in places {
            // The references that lead there, or that are there, are used.
            let pointers = place.steps.iter().enumerate();
            let pointers = pointers.filter(|(_, s)| s.0 == Step::Deref);
            let pointers: Vec<Place> = pointers.map(|(i, _)| place.up_to(i)).collect();
            if !pointers.is_empty() || !place.typed().lives.is_empty() {
                self.used(place.clone(), Access::Inspect, span);
            }
            for p in pointers {
                if !all.iter().any(|(known, _)| known.is_same(&p)) {
                    all.push((p, Look::Here));
                }
            }
            all.push((place.clone(), *look));
        }
        self.arise(span);
        let mut values = Vec::with_capacity(all.len());
        for (place, look) in all {
            let (at, ty) = (self.at, place.ty());
            let ty = self.cx.sema.tys.reference(false, ty);
            let (lives, loan) = self.borrow_of(&place, false, at, span);
            if let Some(loan) = loan {
                self.borrows.loans[loan.0 as usize].examined = Some((look, during));
            }
            values.push(self.made(Typed { ty, lives }));
        }
        let loans = first..self.borrows.loans.len();
        Protected { values, loans }
    }

    /// The protection begins here, where the variables of a pattern have borrowed their parts.
    pub(super) fn protects(&mut self, protected: &Protected) {
        let at = self.at;
        let loans = &mut self.borrows.loans[protected.loans.clone()];
        loans.iter_mut().for_each(|l| l.at = at);
    }

    /// The variables of `pat` that do not bind references get their values after the guard.
    pub(super) fn leave_guard(&mut self, pat: &Pat, place: &Place, span: Span) -> Res<()> {
        self.guard = Guard::Passed;
        self.pat(pat, place.clone(), None, span)?;
        self.init(pat);
        self.guard = Guard::None;
        self.begun.clear();
        Ok(())
    }

    pub(super) fn is_guarded(&self, id: LocalId) -> bool {
        self.guarded.iter().any(|g| g.id == id)
    }

    /// The places that something borrows in `place`: while a guard is evaluated, a variable of
    /// the arm stands for the parts of the matched value.
    pub(super) fn borrowed_parts(&self, place: &Place) -> Vec<Place> {
        let Root::Local(id) = place.root else {
            return Vec::new();
        };
        let found = self.guarded.iter().rev().find(|g| g.id == id);
        match found.map(|g| &g.parts[..]) {
            Some([part]) => {
                let mut part = part.clone();
                part.steps.extend(place.steps.iter().cloned());
                alloc::vec![part]
            }
            Some(parts) => parts.to_vec(),
            None => Vec::new(),
        }
    }

    /// A guard uses `place`, which belongs to a variable of its pattern.
    pub(super) fn changes_in_guard(&mut self, place: &Place, access: Access, span: Span) {
        let name = place.describe(self.borrows.cx, self.out);
        let name = name.unwrap_or_default();
        let message = match capture::taken(self.borrows.cx, access, place.ty()) {
            Access::Move => format!("cannot move out of `{name}` in pattern guard"),
            Access::BorrowMut => format!(
                "cannot borrow `{name}` as mutable, as it is immutable for the pattern guard"
            ),
            Access::Assign => {
                format!("cannot assign to `{name}`, as it is immutable for the pattern guard")
            }
            _ => return,
        };
        let error = RustError::new(Phase::Sema, span, message);
        self.borrows.errors.push(error);
    }

    /// What a variable of a pattern gets of `place`: a reference that is mutable or not, or the
    /// value. It has it already if there is no result.
    pub(super) fn matched(
        &mut self,
        place: Place,
        by: Option<bool>,
        (pat, value): (Span, Span),
    ) -> Option<Operand> {
        match (&mut self.guard, by) {
            (Guard::Passed, Some(_)) => None,
            (_, Some(mutable)) => Some(self.borrowed(place, mutable, pat)),
            (Guard::Sees(_), None) => {
                let of = place.typed();
                let borrow = self.borrowed(place, false, pat);
                if let Guard::Sees(seen) = &mut self.guard {
                    seen.push(borrow);
                }
                Some(self.made(of))
            }
            (_, None) => Some(self.consumed(place, value)),
        }
    }
}

/// Borrows of places that nothing may change as long as `values` are there.
pub(super) struct Protected {
    pub values: Vec<Operand>,
    loans: core::ops::Range<usize>,
}

/// A variable of an arm while the guard is evaluated.
#[derive(Debug, Clone)]
pub(super) struct Guarded {
    pub id: LocalId,
    /// The parts that it matches, if it gets a value and not a reference. It stands for them
    /// (Reference, `expr.match.guard.shared-ref`).
    pub parts: Vec<Place>,
}

/// Which part of an arm with a guard gives the variables of its pattern their values.
#[derive(Debug, Clone)]
pub(super) enum Guard {
    /// There is no guard.
    None,
    /// It is evaluated next. The borrows are those of the values that it sees.
    Sees(Vec<Operand>),
    /// It holds.
    Passed,
}

/// How long something lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Until {
    /// Up to the end of the scope with this number.
    EndOf(usize),
    EndOfProgram,
}
