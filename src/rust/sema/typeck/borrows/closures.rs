//! What closures demand of lifetimes. The body of a closure is checked for all lifetimes in its
//! signature and in what it captures. What it demands of them holds for each call.

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::ops::Range;

use super::super::body::LocalId;
use super::super::capture::{self, Capture, Mode};
use super::super::defs::{Futures, UnnamedKind};
use super::super::flow::{Place, Root, Step, Typed};
use super::super::implied::Longest;
use super::super::ty::*;
use super::Borrows;
use super::bounds::{Gives, Signature as Lifted};
use super::choose::Choice;
use super::lives::{Cause, Flow, Life, Live, Lives, Origin, Slot, Why};
use super::loans::{Held, Loan};
use super::normal::Rest;
use super::solve::Solved;
use super::values::Signature;
use crate::hash::HashMap;
use crate::rust::ast::{Family, FnKind};
use crate::rust::span::Span;

/// A lifetime that the body of a closure demands something of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) enum End {
    Of(Slot),
    /// One of the function around it.
    Outer(Life),
}

impl End {
    /// Whether each call of the closure tells what it is.
    pub fn is_of_signature(&self) -> bool {
        matches!(self, End::Of(Slot::Signature(_)))
    }
}

/// Which lifetimes outlive which.
#[derive(Debug, Default)]
pub(super) struct Order(HashMap<End, Vec<End>>);

impl Order {
    fn add(&mut self, longer: End, shorter: End) {
        self.0.entry(longer).or_default().push(shorter);
        self.0.entry(shorter).or_default();
    }

    fn ends(&self) -> impl Iterator<Item = End> {
        self.0.keys().copied()
    }

    /// All that `end` outlives, which can be itself.
    fn outlived_by(&self, end: End) -> Vec<End> {
        let mut out: Vec<End> = Vec::new();
        let mut open = alloc::vec![end];
        while let Some(at) = open.pop() {
            for &to in self.0.get(&at).into_iter().flatten() {
                if !out.contains(&to) {
                    out.push(to);
                    open.push(to);
                }
            }
        }
        out
    }
}

/// The signature of a closure or a coroutine, and what its body demands.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Scheme {
    pub params: Vec<Ty>,
    /// The result, or the output of the future.
    pub ret: Option<Ty>,
    /// What tells the positions of the result.
    pub told: Vec<Told>,
    pub demands: Vec<Demand>,
    pub choices: Vec<Deferred>,
}

/// What tells a lifetime in the result of a closure, where its type has to tell the result. The
/// signature of a closure can be one for all lifetimes that some of its parameters can have, or
/// one for certain ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Told {
    /// The type of the closure names it.
    Type,
    /// It is the one at this position of the parameters, whichever that is.
    Param(u32),
    /// It is the one for which the call borrows the closure.
    Call,
    /// It is that of a borrow of what the closure owns.
    Own,
}

/// What asks for the signature of a callee.
#[derive(Debug, Clone, Copy)]
pub(super) enum Asks<'t> {
    /// A call. What it gives has any lifetimes that the body allows.
    Call,
    /// A coercion to a function pointer. The same holds for that.
    Pointer,
    /// The associated type for the result. A type has one of them for the same parameters.
    Output,
    /// A bound with these parameters, which has that type as well.
    Bound(&'t [Ty]),
}

/// Reasons of which one has to hold for what the body does at `span`. Which one that can be is
/// known where the closure is used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Deferred {
    pub of: Option<Ty>,
    /// In each pair the first one outlives the second one.
    pub reasons: Vec<Vec<(End, End)>>,
    pub span: Span,
}

/// `longer` has to outlive `shorter`, for what the body does at `span`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Demand {
    pub longer: End,
    pub shorter: End,
    pub span: Span,
    /// Whether the body returns something there.
    pub is_returned: bool,
}

/// How a call has the callee.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CalledBy {
    /// It takes it.
    Value,
    /// It borrows it for this lifetime.
    Borrow(Life),
}

/// The closure whose body is checked.
pub(super) struct Inside {
    pub id: u32,
    /// The first of its own variables.
    pub first_local: u32,
    pub captures: Rc<[Capture]>,
    /// The types of the fields that hold them.
    pub fields: Vec<Typed>,
    /// The borrow by a call that does not take the closure: of what it has captured, and of what
    /// it owns.
    pub call: Option<Borrowed>,
    /// The positions of the parameters for all lifetimes of which the signature is one.
    pub general: Vec<bool>,
    /// For the last positions of the result those of the parameters whose lifetime the first use
    /// expects there.
    pub expected: Vec<Option<u32>>,
    /// The first of the lifetimes, and of the edges of the graph, that belong to the body.
    pub first_life: u32,
    pub first_edge: usize,
    /// Those that stand for lifetimes of the bodies around this one.
    pub outer: HashMap<Life, Life>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Borrowed {
    pub captured: Life,
    pub own: Life,
}

/// What the first use of a closure says about its signature.
#[derive(Debug)]
pub(super) struct Hint {
    /// The type of the result, or of the output of the future.
    result: Ty,
    /// The positions of the parameters for all lifetimes of which it wants the signature.
    general: Vec<bool>,
    /// For each position of the result the first one of these with the same lifetime.
    same: Vec<Option<u32>>,
}

/// What belongs to the body around a closure, while that is checked.
#[derive(Default)]
pub(super) struct Around {
    loans: Vec<Loan>,
    held: Vec<Held>,
    flows: Vec<Flow>,
    choices: Vec<Choice>,
    checked: Vec<Range<u32>>,
    inside: Option<Inside>,
    captured: Vec<Captured>,
    aliases: Vec<(Live, Life)>,
    hidden: Vec<Vec<Life>>,
    outlived: HashMap<Life, Vec<Life>>,
}

/// What the body of a closure has of what is around it.
struct Known {
    /// The lifetimes in the types that the `impl Trait` types stand for.
    hidden: Vec<Vec<Life>>,
    /// The types that outlive something.
    aliases: Vec<(Live, Life)>,
    /// The lifetimes that it has for those of the body around it.
    outer: HashMap<Life, Life>,
}

/// A variable that the closure captures: its type outside, and where it ends there.
struct Captured {
    id: LocalId,
    of: Option<Typed>,
    order: Option<(u32, u32)>,
}

impl Inside {
    /// The capture that has the place, and the number of the steps in it.
    pub fn capture_of(&self, place: &Place) -> Option<(usize, usize)> {
        let captures = self.captures.iter().enumerate();
        let mut found = captures.filter_map(|(i, c)| Some((i, steps_in(&c.place, place)?)));
        found.next()
    }
}

/// The number of the steps of `place` that lead to the captured `of`.
fn steps_in(of: &capture::Place, place: &Place) -> Option<usize> {
    if place.root != Root::Local(of.local) {
        return None;
    }
    let mut at = 0;
    for step in &of.steps {
        while matches!(place.steps.get(at), Some((Step::Variant(_), _))) {
            at += 1;
        }
        let is_same = match (step, place.steps.get(at)?.0) {
            (capture::Step::Deref, Step::Deref) => true,
            (capture::Step::Field(a), Step::Field(b) | Step::Overlap(b)) => *a == b,
            _ => false,
        };
        if !is_same {
            return None;
        }
        at += 1;
    }
    Some(at)
}

impl Borrows<'_, '_> {
    /// The type `ty` in the signature of a closure, whose positions are numbered from `next` on.
    fn slots(&mut self, ty: Ty, slot: fn(u32) -> Slot, next: &mut u32) -> Typed {
        let first = *next;
        let of = |lives: &mut Lives, i: u32| lives.add(Origin::Slot(slot(first + i)));
        let lives = self.lives_with(ty, of);
        *next += lives.len() as u32;
        self.typed(&Live { ty, lives })
    }

    /// Whether what the closure gives can borrow from the closure: the future that a call of an
    /// async closure gives.
    pub(super) fn is_lending(&self) -> bool {
        let of = self.inside.as_ref().map(|i| i.id);
        of.is_some_and(|id| self.futures_of(id).is_some())
    }

    /// Whether what has the lifetime `end` cannot leave the closure: calls borrow it for no longer
    /// than they take. Only for a closure that its context wants as `FnOnce` does it matter how it
    /// is called.
    pub(super) fn stays_inside(&self, end: End) -> bool {
        let inside = self.inside.as_ref().map(|i| i.id);
        let demanded = inside.and_then(|id| self.out.closures.get(&id)?.demanded);
        !self.is_lending()
            && match end {
                End::Of(Slot::Own) => true,
                End::Of(Slot::Call) => demanded != Some(FnKind::FnOnce),
                _ => false,
            }
    }

    /// Begins the body of the closure or coroutine `id`. The result has the types of its
    /// parameters and of its result. `written` tells of which parameters the source has the
    /// types. Its first edge will have the number `first_edge`.
    pub(in super::super) fn enter_body(
        &mut self,
        id: u32,
        written: &[bool],
        first_edge: usize,
    ) -> Signature {
        let out = self.out;
        let info = &out.closures[&id];
        let ret = self.returned_by(id);
        if !self.is_on {
            return Signature {
                params: info.params.iter().map(|&t| t.into()).collect(),
                ret: ret.into(),
            };
        }
        let first_life = self.lives.origins.len() as u32;
        // What is known has lifetimes of the body around it.
        self.done = Default::default();
        let def = self.cx.sema.defs.closures.get(&id).cloned();
        let captures: Rc<[Capture]> = match &def {
            Some(d) => Rc::clone(&d.captures),
            None => Rc::new([]),
        };
        let mut next = 0;
        let mut fields = Vec::with_capacity(captures.len());
        for c in captures.iter() {
            let ty = c.field_ty(&mut self.cx.sema.tys);
            fields.push(self.slots(ty, Slot::Capture, &mut next));
        }
        let is_kept = def.is_some_and(|d| d.kind != FnKind::FnOnce) && !self.is_future(id);
        let call = is_kept.then(|| Borrowed {
            captured: self.lives.add(Origin::Slot(Slot::Call)),
            own: self.lives.add(Origin::Slot(Slot::Own)),
        });
        let Known {
            hidden,
            aliases,
            outer,
        } = self.known_inside();
        let mut around = Around {
            loans: core::mem::take(&mut self.loans),
            held: core::mem::take(&mut self.held),
            flows: core::mem::take(&mut self.lives.flows),
            choices: core::mem::take(&mut self.lives.choices),
            checked: core::mem::take(&mut self.checked),
            inside: self.inside.take(),
            captured: Vec::new(),
            aliases: core::mem::replace(&mut self.aliases, aliases),
            hidden: core::mem::replace(&mut self.hidden, hidden),
            outlived: self.outlived.clone(),
        };
        for c in captures.iter() {
            let id = c.place.local;
            if !around.captured.iter().any(|c| c.id == id) {
                let of = self.locals[id.0 as usize].take();
                let order = self.order.remove(&Root::Local(id));
                around.captured.push(Captured { id, of, order });
            }
        }
        self.around.push(around);
        let hint = self.hints.remove(&id);
        let expected = hint.as_ref().filter(|hint| hint.result == info.ret);
        let expected = expected.map_or_else(Vec::new, |hint| hint.same.clone());
        // A type that the source writes is for all lifetimes that it leaves out.
        let general = match &hint {
            Some(hint) => hint.general.clone(),
            None => {
                let params = info.params.iter().zip(written);
                let general = params.flat_map(|(&ty, &is_written)| {
                    core::iter::repeat_n(is_written, self.count(ty))
                });
                general.collect()
            }
        };
        self.inside = Some(Inside {
            id,
            first_local: info.locals.start,
            captures,
            fields: fields.clone(),
            call,
            general,
            expected,
            first_life,
            first_edge,
            outer,
        });
        let mut next = 0;
        let mut params = Vec::with_capacity(info.params.len());
        for &ty in &info.params {
            params.push(self.slots(ty, Slot::Signature, &mut next));
        }
        let ret = self.slots(ret, Slot::Signature, &mut next);
        if let Some(futures) = info.futures {
            self.future_holds(futures, &params, ret);
        }
        // What the closure has captured outlives the borrow of a call, which no borrow of what
        // the closure owns is longer than.
        if let Some(call) = call {
            self.know(call.captured, call.own);
            for &field in &fields {
                let live = self.live(field);
                self.know_type(&live, call.own);
                // What is behind a captured reference can stay borrowed after a call that takes
                // the closure. Nothing says that types outlive that.
                for part in self.parts_that_outlive(&live) {
                    if !matches!(part, Longest::Alias(..)) {
                        self.know_part(part, call.captured);
                    }
                }
            }
        }
        for field in fields {
            let live = self.live(field);
            self.assume(&live);
        }
        // Who calls the closure sees to it that these types are well-formed.
        for of in params.iter().chain([&ret]) {
            let live = self.live(*of);
            self.assume(&live);
        }
        Signature { params, ret }
    }

    /// The future of an async closure, which has the type `future`, begins with the arguments.
    /// They have the types of the parameters there.
    fn future_holds(&mut self, futures: Futures, params: &[Typed], future: Typed) {
        self.lives.cause = Cause::always(self.cx.sema.defs.unnamed[futures.lent as usize].span);
        let mut first = 0;
        for param in params {
            let lives = self.lives_of(param.lives).to_vec();
            let next = first + lives.len();
            if let Some(held) = self.lives_of(future.lives).get(first..next) {
                let held = held.to_vec();
                self.equate(param.ty, &lives, &held);
            }
            first = next;
        }
    }

    /// The type of what a call of the closure gives, or of the output of the coroutine.
    pub(in super::super) fn returned_by(&mut self, id: u32) -> Ty {
        let args = Rc::clone(&self.own_args);
        let result = self.cx.sema.result_of_closure(id, &args);
        self.ok(result).unwrap_or(self.cx.sema.tys.error)
    }

    /// Which lifetimes in the signature and around the closure outlive which, by the demands of
    /// its body and by what that knows.
    fn order_of(&self, demands: &[Demand]) -> Order {
        let mut order = Order::default();
        for d in demands {
            order.add(d.longer, d.shorter);
        }
        for (&longer, shorter) in &self.outlived {
            for &shorter in shorter.iter().filter(|l| !l.is_bound()) {
                if self.is_universal(longer) && self.is_universal(shorter) {
                    order.add(self.end_of(longer), self.end_of(shorter));
                }
            }
        }
        order
    }

    /// What tells the position `i` of a signature, which is in the result: a lifetime that
    /// everything outlives that outlives the result, and that outlives all that the result has to.
    /// Without one, the context can expect the result to have that of the parameter `expected`.
    /// `general` is that of [`Inside`]. The first `params` positions are of parameters.
    fn told_by(
        order: &Order,
        choices: &[Deferred],
        (general, params): (&[bool], u32),
        i: u32,
        expected: Option<u32>,
    ) -> Told {
        let otherwise = expected.map_or(Told::Type, Told::Param);
        let own = End::Of(Slot::Signature(i));
        let mut reasons = choices.iter().flat_map(|c| c.reasons.iter().flatten());
        if reasons.any(|(a, b)| *a == own || *b == own) {
            return otherwise;
        }
        let below = order.outlived_by(own);
        let above = order
            .ends()
            .filter(|&e| e != own && order.outlived_by(e).contains(&own));
        let above: Vec<End> = above.collect();
        let mut others: Vec<End> = above.iter().chain(&below).copied().collect();
        others.sort_unstable();
        others.dedup();
        // That other lifetimes of the result outlive it is for the caller to show, for whom the
        // type of the result is well-formed.
        let is_of_result = |e: End| matches!(e, End::Of(Slot::Signature(k)) if k >= params);
        let tells = |e: End| {
            let own_below = order.outlived_by(e);
            let mut longer = above.iter().filter(|&&a| a != e && !is_of_result(a));
            let mut shorter = below.iter().filter(|&&b| b != e);
            longer.all(|&a| order.outlived_by(a).contains(&e))
                && shorter.all(|b| own_below.contains(b))
        };
        let told = others.into_iter().filter(|&e| e != own).find_map(|e| {
            let told = match e {
                End::Of(Slot::Signature(k)) if *general.get(k as usize)? => Told::Param(k),
                End::Of(Slot::Call) => Told::Call,
                End::Of(Slot::Own) => Told::Own,
                _ => return None,
            };
            tells(e).then_some(told)
        });
        told.unwrap_or(otherwise)
    }

    fn known_inside(&mut self) -> Known {
        let mut outer: HashMap<Life, Life> = HashMap::default();
        let (lives, universal) = (&mut self.lives, self.universal);
        let mut inside = |l: &Life| {
            let l = *l;
            match l.is_bound() || (l.index() as u32) < universal {
                true => l,
                false => *outer
                    .entry(l)
                    .or_insert_with(|| lives.add(Origin::Outer(l))),
            }
        };
        let hidden = self.hidden.iter();
        let hidden = hidden
            .map(|h| h.iter().map(&mut inside).collect())
            .collect();
        let aliases = self.aliases.iter().map(|(of, bound)| {
            let lives = of.lives.iter().map(&mut inside).collect();
            (Live { ty: of.ty, lives }, inside(bound))
        });
        let aliases = aliases.collect();
        Known {
            hidden,
            aliases,
            outer,
        }
    }

    /// The lifetime of this body for the end of a demand that is outside of the closure. Its body
    /// can be in one around this one.
    fn here(&mut self, end: End) -> End {
        let End::Outer(life) = end else {
            return end;
        };
        let at = life.index() as u32;
        End::Outer(match &mut self.inside {
            Some(inside) if (self.universal..inside.first_life).contains(&at) => {
                let new = || self.lives.add(Origin::Outer(life));
                *inside.outer.entry(life).or_insert_with(new)
            }
            _ => life,
        })
    }

    /// The demands and choices of a closure as this body has them, which uses it.
    fn asked_here(&mut self, scheme: &Scheme) -> (Vec<Demand>, Vec<Deferred>) {
        let mut demands = scheme.demands.clone();
        for d in &mut demands {
            (d.longer, d.shorter) = (self.here(d.longer), self.here(d.shorter));
        }
        let mut choices = scheme.choices.clone();
        for (a, b) in choices
            .iter_mut()
            .flat_map(|c| c.reasons.iter_mut().flatten())
        {
            (*a, *b) = (self.here(*a), self.here(*b));
        }
        (demands, choices)
    }

    /// Whether it is the future of an `async` block or of an async function or closure.
    fn is_future(&self, id: u32) -> bool {
        let of = &self.cx.sema.defs.unnamed[id as usize];
        !matches!(of.kind, UnnamedKind::Closure | UnnamedKind::AsyncClosure)
    }

    /// The callee is to be called as `f` says, whose parameters and result have the lifetimes
    /// `lives`. If it is a closure whose body has not been checked, that says which lifetimes of
    /// its parameters the result has.
    pub(super) fn hint(&mut self, callee: &Live, f: &FnPred, lives: &[Life]) {
        let TyKind::Closure(id, _) = self.cx.kind(callee.ty) else {
            return;
        };
        if self.schemes.contains_key(&id) {
            return;
        }
        let first = lives.len() - self.count(f.ret);
        let (of_params, of_result) = lives.split_at(first);
        let general = of_params.iter().map(|&l| self.lives.is_any(l)).collect();
        let same = of_result.iter().map(|&l| {
            let is_same = |p: &Life| *p == l && self.lives.is_any(l);
            of_params.iter().position(is_same).map(|k| k as u32)
        });
        let same = same.collect();
        let result = f.ret;
        let hint = Hint {
            result,
            general,
            same,
        };
        self.hints.insert(id, hint);
    }

    /// The place `view` of the body is what the field `i` of the closure has. The result tells
    /// whether the place is the body's own.
    pub(in super::super) fn capture_is(&mut self, i: usize, view: Typed) -> bool {
        let Some(inside) = &self.inside else {
            return false;
        };
        let (field, mode, is_taken) = (
            inside.fields[i],
            inside.captures[i].mode,
            inside.call.is_none(),
        );
        let of_place = match mode {
            Mode::Value => field.lives,
            _ => field.lives.part(1, field.lives.len as usize - 1),
        };
        let (a, b) = (
            self.lives_of(of_place).to_vec(),
            self.lives_of(view.lives).to_vec(),
        );
        if a.len() == b.len() {
            // They are the same everywhere in the body.
            self.lives.cause = Cause::always(Span::DUMMY);
            self.equate(view.ty, &a, &b);
        }
        mode == Mode::Value && is_taken
    }

    /// Ends the body of the closure `id`, which has these points.
    pub(in super::super) fn leave_body(
        &mut self,
        flow: &super::super::flow::Flow,
        id: u32,
        signature: &Signature,
        points: Range<u32>,
    ) {
        let Solved {
            demands,
            choices,
            held,
        } = self.solve(flow, points.clone());
        if let Some(held) = held {
            self.cx.sema.set_held(id, held.into());
        }
        let params = signature.params.iter().map(|p| p.lives.len).sum::<u32>();
        let all = params + signature.ret.lives.len;
        let inside = self.inside.as_ref().expect("the body is that of a closure");
        let expected = &inside.expected;
        // A parameter for which something certain is demanded is not for all lifetimes.
        let mut general = inside.general.clone();
        general.resize(params as usize, false);
        let is_signature = |e: &End| matches!(e, End::Of(Slot::Signature(_)));
        for (a, b) in demands
            .iter()
            .flat_map(|d| [(d.longer, d.shorter), (d.shorter, d.longer)])
        {
            if let End::Of(Slot::Signature(k)) = a
                && k < params
                && !is_signature(&b)
            {
                general[k as usize] = false;
            }
        }
        let unexpected = all.saturating_sub(expected.len() as u32);
        let order = self.order_of(&demands);
        let told = (params..all).map(|i| {
            let expected = i.checked_sub(unexpected).and_then(|k| expected[k as usize]);
            Self::told_by(&order, &choices, (&general, params), i, expected)
        });
        let told = told.collect();
        let scheme = Scheme {
            params: signature.params.iter().map(|p| p.ty).collect(),
            ret: Some(signature.ret.ty),
            told,
            demands,
            choices,
        };
        #[cfg(feature = "codegen_test")]
        self.dump_scheme(id, &scheme, &general, &order);
        self.schemes.insert(id, Rc::new(scheme));
        self.done = Default::default();
        let around = self.around.pop().expect("the closure is in a body");
        // Whoever calls the closure proves what its body has relied on.
        self.outlived = around.outlived;
        self.loans = around.loans;
        self.held = around.held;
        self.lives.flows = around.flows;
        self.lives.choices = around.choices;
        self.checked = around.checked;
        self.checked.push(points);
        self.inside = around.inside;
        self.aliases = around.aliases;
        self.hidden = around.hidden;
        for Captured { id, of, order } in around.captured {
            self.locals[id.0 as usize] = of;
            self.order.remove(&Root::Local(id));
            self.order.extend(order.map(|o| (Root::Local(id), o)));
        }
    }

    /// What the body of the closure of the type `of` demands of its captures and of its result.
    pub(in super::super) fn demand_of_closure(&mut self, id: u32, of: Typed) {
        let Some(scheme) = self.schemes.get(&id).cloned() else {
            return;
        };
        let value = self.lives_of(of.lives).to_vec();
        let captured = value.len() - scheme.told.len();
        let params = scheme
            .params
            .iter()
            .map(|&ty| self.count(ty))
            .sum::<usize>();
        let end = |end: &End| match end {
            End::Of(Slot::Capture(i)) => value.get(*i as usize).copied(),
            End::Of(Slot::Signature(i)) => {
                let i = (*i as usize).checked_sub(params)?;
                (scheme.told[i] == Told::Type).then(|| value[captured + i])
            }
            End::Of(_) => None,
            End::Outer(life) => Some(*life),
        };
        for field in self.captured_by(id, &value) {
            self.demand_well_formed(&field);
        }
        let (demands, choices) = self.asked_here(&scheme);
        for d in &demands {
            if let (Some(longer), Some(shorter)) = (end(&d.longer), end(&d.shorter)) {
                self.lives.cause.span = d.span;
                self.lives.outlives(longer, shorter);
            }
        }
        for c in &choices {
            let pair = |(a, b): &(End, End)| Some((end(a)?, end(b)?));
            let reasons = c.reasons.iter().map(|r| r.iter().map(pair).collect());
            if let Some(reasons) = reasons.collect() {
                self.lives.cause.span = c.span;
                self.lives.one_of(c.of, reasons);
            }
        }
    }

    /// The signature of the closure or coroutine `id` with the captures of `value`, for
    /// lifetimes that the check finds. The call borrows the closure as `by` says. If the
    /// signature has to be that of a bound, the body is to blame for what it demands.
    pub(super) fn closure_signature(
        &mut self,
        id: u32,
        value: &Live,
        (family, asks): (Family, Asks<'_>),
        by: CalledBy,
    ) -> Option<Lifted> {
        let is_bound = matches!(asks, Asks::Bound(_) | Asks::Pointer);
        let Some(scheme) = self.scheme(id) else {
            return self.signature_by_type(id, value, (family, by));
        };
        let futures = self.futures_of(id);
        let returned = scheme.ret?;
        // Nothing that the call gives has a borrow of what the closure owns if the call takes it.
        let is_taken = by == CalledBy::Value;
        if is_taken {
            self.lives.enter();
        }
        let escape = scheme
            .demands
            .iter()
            .find(|d| d.longer == End::Of(Slot::Call));
        if let (Some(d), CalledBy::Borrow(_), None) = (escape, by, futures) {
            self.escapes_body(id, d.span);
        }
        let mut own = Vec::new();
        let mut open = |s: &mut Self, ty: Ty| {
            let live = s.open_live(ty);
            own.extend_from_slice(&live.lives);
            live
        };
        let params: Vec<Live> = scheme.params.iter().map(|&t| open(self, t)).collect();
        let mut ret = open(self, returned);
        let (call, storage) = match by {
            CalledBy::Borrow(life) => (life, life),
            CalledBy::Value => (self.lives.open(), self.lives.any()),
        };
        self.relate_captures(id, value, by, storage);
        if matches!(asks, Asks::Output | Asks::Bound(_)) {
            let first = own.len() - ret.lives.len();
            let of_type = &value.lives[value.lives.len() - ret.lives.len()..];
            for (i, told) in scheme.told.iter().enumerate() {
                if !own[first + i].is_bound() {
                    own[first + i] = match told {
                        Told::Type => of_type[i],
                        Told::Param(k) => own[*k as usize],
                        Told::Call => call,
                        Told::Own => storage,
                    };
                }
            }
            ret.lives.copy_from_slice(&own[first..]);
        }
        let of = |end: &End| match end {
            End::Of(Slot::Signature(i)) => own[*i as usize],
            End::Of(Slot::Capture(i)) => value.lives.get(*i as usize).copied().unwrap_or(call),
            End::Of(Slot::Call) => call,
            End::Of(Slot::Own) => storage,
            End::Outer(life) => *life,
        };
        let outer = self.lives.cause;
        let (demands, choices) = self.asked_here(&scheme);
        for d in &demands {
            if is_bound {
                self.lives.cause.span = d.span;
                self.lives.cause.why = match d.is_returned {
                    true => Why::ReturnedInside,
                    false => outer.why,
                };
            }
            let (longer, shorter) = (of(&d.longer), of(&d.shorter));
            self.lives.outlives(longer, shorter);
        }
        for c in &choices {
            if is_bound {
                self.lives.cause.span = c.span;
                self.lives.cause.why = outer.why;
            }
            let reasons = c.reasons.iter();
            let reasons = reasons.map(|r| r.iter().map(|(a, b)| (of(a), of(b))).collect());
            self.lives.one_of(c.of, reasons.collect());
        }
        self.lives.cause = outer;
        if is_taken {
            self.lives.leave();
        }
        Some(self.with_future((id, value), (family, by), params, ret))
    }

    /// The captures in a value of the closure `id`, whose type has the lifetimes `lives`.
    pub(super) fn captured_by(&mut self, id: u32, lives: &[Life]) -> Vec<Live> {
        let captures = capture::captures_of(self.cx, id);
        let mut rest = Rest(lives);
        let field = |c: &Capture| {
            let ty = c.field_ty(&mut self.cx.sema.tys);
            let lives = rest.take(self.count(ty)).to_vec();
            Live { ty, lives }
        };
        captures.iter().map(field).collect()
    }

    /// Relates what `value`, a value of the closure `id`, has captured to a call. All of it
    /// outlives the borrow of a call. If the call takes the closure, it outlives `storage`, which
    /// stands for any borrow of what the closure owns.
    fn relate_captures(&mut self, id: u32, value: &Live, by: CalledBy, storage: Life) {
        for field in self.captured_by(id, &value.lives) {
            match by {
                CalledBy::Value => self.know_type(&field, storage),
                CalledBy::Borrow(life) => self.type_outlives(&field, life),
            }
        }
    }

    /// The signature of a closure of which only the type is known: nothing makes it.
    fn signature_by_type(
        &mut self,
        id: u32,
        value: &Live,
        (family, by): (Family, CalledBy),
    ) -> Option<Lifted> {
        let params = self.out.closures.get(&id)?.params.clone();
        let params = params.iter().map(|&ty| self.open_live(ty)).collect();
        let ty = self.returned_by(id);
        let first = value.lives.len() - self.count(ty);
        let lives = value.lives[first..].to_vec();
        Some(self.with_future((id, value), (family, by), params, Live { ty, lives }))
    }

    /// What is known of the closure or coroutine `id`. If something uses it before its body has
    /// been checked, that is what the check before this one has found.
    fn scheme(&mut self, id: u32) -> Option<Rc<Scheme>> {
        if let Some(found) = self.schemes.get(&id) {
            return Some(Rc::clone(found));
        }
        if !self.early.contains(&id) {
            self.early.push(id);
        }
        self.before.get(&id).cloned()
    }

    /// The signature for which a call gives `ret`, or the future of an async closure that owns
    /// what it needs if the call takes the closure.
    fn with_future(
        &mut self,
        (id, value): (u32, &Live),
        (family, by): (Family, CalledBy),
        params: Vec<Live>,
        ret: Live,
    ) -> Lifted {
        let futures = self.futures_of(id);
        let is_owned = family == Family::Plain || by == CalledBy::Value;
        let ret = match (futures.filter(|_| is_owned), self.cx.kind(value.ty)) {
            (Some(futures), TyKind::Closure(_, args)) => {
                let output = self.cx.sema.result_of_closure(futures.owned, &args);
                let output = self.ok(output).unwrap_or(self.cx.sema.tys.error);
                let ty = TyKind::Coroutine(futures.owned, args);
                let ty = self.cx.sema.tys.mk(ty);
                let lives = match self.takes_captures(futures) {
                    // The future has the arguments, what the closure has captured, and the
                    // type of the output.
                    true => {
                        let captured = &value.lives[..value.lives.len() - ret.lives.len()];
                        let output = self.count(output);
                        let arguments = self.count(ty) - captured.len() - output;
                        let output = &ret.lives[ret.lives.len() - output..];
                        [&ret.lives[..arguments], captured, output].concat()
                    }
                    false => ret.lives,
                };
                Live { ty, lives }
            }
            _ => ret,
        };
        let gives = Gives::Is(ret);
        Lifted { params, gives }
    }

    fn futures_of(&self, id: u32) -> Option<Futures> {
        self.cx.sema.defs.closures.get(&id)?.futures
    }

    /// Whether the future that owns something has the captures of the closure, and the other one
    /// has not.
    fn takes_captures(&self, futures: Futures) -> bool {
        let of = |id| self.cx.sema.defs.closures.get(&id).map(|d| &d.captures);
        match (of(futures.lent), of(futures.owned)) {
            (Some(lent), Some(owned)) => !Rc::ptr_eq(lent, owned),
            _ => false,
        }
    }

    /// The output of the coroutine `id`, which its type tells.
    pub(super) fn output_of(&mut self, id: u32, value: &Live) -> Live {
        let ty = self.returned_by(id);
        let first = value.lives.len() - self.count(ty);
        let lives = value.lives[first..].to_vec();
        let output = Live { ty, lives };
        // The body relies on that.
        self.demand_well_formed(&output);
        output
    }
}
