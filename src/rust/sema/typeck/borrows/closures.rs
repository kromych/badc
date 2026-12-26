//! What closures demand of lifetimes. The body of a closure is checked for all lifetimes in its
//! signature and in what it captures. What it demands of them holds for each call.

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::ops::Range;

use super::super::body::LocalId;
use super::super::capture::{self, Capture, Mode};
use super::super::defs::{Futures, UnnamedKind};
use super::super::flow::{Place, Root, Step, Typed};
use super::super::ty::*;
use super::Borrows;
use super::bounds::{Gives, Signature as Lifted};
use super::choose::Choice;
use super::lives::{Cause, Flow, Life, Live, Origin, Slot, Why};
use super::loans::{Held, Loan};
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

/// The signature of a closure or a coroutine, and what its body demands.
#[derive(Debug, Default)]
pub(super) struct Scheme {
    pub params: Vec<Ty>,
    /// The result, or the output of the future.
    pub ret: Option<Ty>,
    /// The positions of the signature that are lifetimes of binders in it.
    pub bound: Vec<(u32, Life)>,
    pub demands: Vec<Demand>,
    pub choices: Vec<Deferred>,
}

/// Reasons of which one has to hold for what the body does at `span`. Which one that can be is
/// known where the closure is used.
#[derive(Debug, Clone)]
pub(super) struct Deferred {
    pub of: Option<Ty>,
    /// In each pair the first one outlives the second one.
    pub reasons: Vec<Vec<(End, End)>>,
    pub span: Span,
}

/// A lifetime in the signature of a function or closure, for a pointer to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reached {
    /// The function can be called for all lifetimes here. Those with the same number are one.
    All(u32),
    /// One of a binder inside of the signature.
    Inner(Life),
    /// A certain one.
    One,
    /// Nothing in the function tells it.
    Unknown,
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

/// How a call uses the closure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CalledBy {
    /// It takes the closure.
    Value,
    /// It borrows it, for this lifetime if that is known, and can do that again.
    Borrow(Option<Life>),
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
    /// The first of the lifetimes, and of the edges of the graph, that belong to the body.
    pub first_life: u32,
    pub first_edge: usize,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Borrowed {
    pub captured: Life,
    pub own: Life,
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
    /// `like` is the same type where the closure is used, which tells what its binders have.
    fn slots(
        &mut self,
        ty: Ty,
        slot: fn(u32) -> Slot,
        next: &mut u32,
        like: Option<&[Life]>,
    ) -> Typed {
        let shape = self.shape(ty);
        let mut lives = Vec::with_capacity(shape.positions.len());
        for (i, p) in shape.positions.iter().enumerate() {
            let known = like.and_then(|l| l.get(i)).map(|&l| self.lives.known(l));
            let slot = slot(*next + i as u32);
            lives.push(match known {
                Some(l) if l.is_bound_within(p.depth) => l,
                Some(l) if !self.lives.is_undecided(l) => self.lives.add(Origin::Slot(slot)),
                _ => self.lives.open_at(p.depth, Some(slot)),
            });
        }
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

    /// Begins the body of the closure or coroutine `id`, which captures the places `captured`.
    /// The result has the types of its parameters and of its result.
    /// Its first edge will have the number `first_edge`.
    pub(in super::super) fn enter_body(
        &mut self,
        id: u32,
        captured: &[Place],
        first_edge: usize,
    ) -> Signature {
        let out = self.out;
        let info = &out.closures[&id];
        let ret = match (info.futures, info.params.is_empty()) {
            (Some(f), _) => {
                let args = Rc::clone(&self.own_args);
                self.cx.sema.tys.mk(TyKind::Coroutine(f.lent, args))
            }
            _ => info.ret,
        };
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
        for (c, place) in captures.iter().zip(captured) {
            let ty = c.field_ty(&mut self.cx.sema.tys);
            let mut like = self.lives_of(place.typed().lives).to_vec();
            if c.mode != Mode::Value {
                like.insert(0, Life::STATIC);
            }
            fields.push(self.slots(ty, Slot::Capture, &mut next, Some(&like)));
        }
        let is_kept = def.is_some_and(|d| d.kind != FnKind::FnOnce) && !self.is_future(id);
        let call = is_kept.then(|| Borrowed {
            captured: self.lives.add(Origin::Slot(Slot::Call)),
            own: self.lives.add(Origin::Slot(Slot::Own)),
        });
        let (hidden, aliases) = self.known_inside();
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
        self.inside = Some(Inside {
            id,
            first_local: info.locals.start,
            captures,
            fields,
            call,
            first_life,
            first_edge,
        });
        let hints = self.hints.remove(&id).unwrap_or_default();
        let mut next = 0;
        let mut params = Vec::with_capacity(info.params.len());
        for (i, &ty) in info.params.iter().enumerate() {
            let like = hints.get(i).filter(|l| l.ty == ty).map(|l| &l.lives[..]);
            params.push(self.slots(ty, Slot::Signature, &mut next, like));
        }
        let ret = self.slots(ret, Slot::Signature, &mut next, None);
        // Who calls the closure sees to it that these types are well-formed.
        for of in params.iter().chain([&ret]) {
            let live = self.live(*of);
            self.assume(&live);
        }
        Signature { params, ret }
    }

    /// What the body of a closure knows of the types that the `impl Trait` types stand for, and
    /// of those that outlive something.
    fn known_inside(&mut self) -> (Vec<Vec<Life>>, Vec<(Live, Life)>) {
        let mut made: HashMap<Life, Life> = HashMap::default();
        let (lives, universal) = (&mut self.lives, self.universal);
        let mut inside = |l: &Life| {
            let l = lives.known(*l);
            match l.is_bound() || (l.index() as u32) < universal {
                true => l,
                false => *made.entry(l).or_insert_with(|| lives.add(Origin::Outer(l))),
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
        (hidden, aliases.collect())
    }

    /// Whether it is the future of an `async` block or of an async function or closure.
    fn is_future(&self, id: u32) -> bool {
        let of = &self.cx.sema.defs.unnamed[id as usize];
        !matches!(of.kind, UnnamedKind::Closure | UnnamedKind::AsyncClosure)
    }

    /// The callee is to be called as `f` says, whose parameters have the lifetimes `lives`. If it
    /// is a closure whose body has not been checked, that says what the binders in the types of
    /// its parameters have.
    pub(super) fn hint(&mut self, callee: &Live, f: &FnPred, lives: &[Life]) {
        let TyKind::Closure(id, _) = self.cx.kind(callee.ty) else {
            return;
        };
        if self.schemes.contains_key(&id) {
            return;
        }
        let mut at = 0;
        let mut params = Vec::with_capacity(f.params.len());
        for &ty in &f.params {
            let count = self.count(ty);
            let lives = lives[at..at + count].to_vec();
            params.push(Live { ty, lives });
            at += count;
        }
        self.hints.insert(id, params);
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
        self.cx.sema.set_held(id, held.into());
        let mut bound = Vec::new();
        let mut at = 0;
        for of in signature.params.iter().chain([&signature.ret]) {
            for life in self.lives_of(of.lives) {
                let known = self.lives.known(*life);
                if known.is_bound() {
                    bound.push((at, known));
                }
                at += 1;
            }
        }
        let scheme = Scheme {
            params: signature.params.iter().map(|p| p.ty).collect(),
            ret: Some(signature.ret.ty),
            bound,
            demands,
            choices,
        };
        self.schemes.insert(id, Rc::new(scheme));
        self.done = Default::default();
        let around = self.around.pop().expect("the closure is in a body");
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

    /// What the body of the closure of the type `of` demands of its captures alone.
    pub(in super::super) fn demand_of_closure(&mut self, id: u32, of: Typed) {
        let Some(scheme) = self.schemes.get(&id).cloned() else {
            return;
        };
        let value = self.lives_of(of.lives).to_vec();
        let end = |end: &End| match end {
            End::Of(Slot::Capture(i)) => value.get(*i as usize).copied(),
            End::Of(_) => None,
            End::Outer(life) => Some(*life),
        };
        for d in &scheme.demands {
            if let (Some(longer), Some(shorter)) = (end(&d.longer), end(&d.shorter)) {
                self.lives.cause.span = d.span;
                self.lives.outlives(longer, shorter);
            }
        }
        for c in &scheme.choices {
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
        (family, is_bound): (Family, bool),
        by: CalledBy,
    ) -> Option<Lifted> {
        let scheme = Rc::clone(self.schemes.get(&id)?);
        let futures = self.futures_of(id);
        let escape = scheme
            .demands
            .iter()
            .find(|d| d.longer == End::Of(Slot::Call));
        if let (Some(d), CalledBy::Borrow(_), None) = (escape, by, futures) {
            self.escapes_body(id, d.span);
        }
        let mut own = Vec::new();
        let mut open = |s: &mut Self, ty: Ty| {
            let shape = s.shape(ty);
            let first = own.len() as u32;
            for (i, p) in (first..).zip(&shape.positions) {
                let bound = scheme.bound.iter().find(|b| b.0 == i);
                own.push(bound.map_or_else(|| s.lives.open_at(p.depth, None), |b| b.1));
            }
            Live {
                ty,
                lives: own[first as usize..].to_vec(),
            }
        };
        let params: Vec<Live> = scheme.params.iter().map(|&t| open(self, t)).collect();
        let ret = open(self, scheme.ret?);
        let call = match by {
            CalledBy::Borrow(Some(life)) => life,
            _ => self.lives.open(),
        };
        let of = |end: &End| match end {
            End::Of(Slot::Signature(i)) => own[*i as usize],
            End::Of(Slot::Capture(i)) => value.lives.get(*i as usize).copied().unwrap_or(call),
            End::Of(Slot::Call | Slot::Own) => call,
            End::Outer(life) => *life,
        };
        let outer = self.lives.cause;
        for d in &scheme.demands {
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
        for c in &scheme.choices {
            if is_bound {
                self.lives.cause.span = c.span;
                self.lives.cause.why = outer.why;
            }
            let reasons = c.reasons.iter();
            let reasons = reasons.map(|r| r.iter().map(|(a, b)| (of(a), of(b))).collect());
            self.lives.one_of(c.of, reasons.collect());
        }
        self.lives.cause = outer;
        let is_owned = family == Family::Plain || by == CalledBy::Value;
        let ret = match (futures.filter(|_| is_owned), self.cx.kind(value.ty)) {
            (Some(futures), TyKind::Closure(_, args)) => {
                let ty = TyKind::Coroutine(futures.owned, args);
                let ty = self.cx.sema.tys.mk(ty);
                let lives = match self.takes_captures(futures) {
                    // After the arguments the future has what the closure has captured.
                    true => {
                        let count = self.count(ty) - value.lives.len();
                        [&ret.lives[..count], &value.lives[..]].concat()
                    }
                    false => ret.lives,
                };
                Live { ty, lives }
            }
            _ => ret,
        };
        let gives = Gives::Is(ret);
        Some(Lifted { params, gives })
    }

    /// What each position of the signature of a function or closure is.
    pub(super) fn general_lifetimes(&mut self, callee: &Live) -> Option<Vec<Reached>> {
        match self.cx.kind(callee.ty) {
            TyKind::FnDef(def, args) => {
                let of = self.cx.sema.def_lifetimes(def);
                let of = self.ok(of)?;
                let given = self.given_to_function(def, &args, &callee.lives)?;
                let late = given.lifetimes.iter().zip(&of.is_late);
                let late = late.map(|(life, is_late)| is_late.then_some(*life));
                let late: Vec<Option<Life>> = late.collect();
                let mark = self.begin_trial();
                let signature = self.function(def, &args, given)?;
                let ret = self.finish(signature.gives);
                self.end_trial(mark);
                let all = signature.params.iter().chain([&ret]);
                let all = all.flat_map(|p| p.lives.iter().copied());
                let reached = |l: Life| {
                    let l = self.lives.known(l);
                    if l.is_bound() {
                        return Reached::Inner(l);
                    }
                    match late.iter().position(|own| *own == Some(l)) {
                        Some(i) => Reached::All(i as u32),
                        None => Reached::One,
                    }
                };
                Some(all.map(reached).collect())
            }
            TyKind::Closure(id, _) => {
                let scheme = Rc::clone(self.schemes.get(&id)?);
                let count: usize = scheme.params.iter().map(|&t| self.count(t)).sum();
                let all = count + self.count(scheme.ret?);
                let mut out = Vec::with_capacity(all);
                for i in 0..all as u32 {
                    if let Some((_, life)) = scheme.bound.iter().find(|b| b.0 == i) {
                        out.push(Reached::Inner(*life));
                        continue;
                    }
                    let own = End::Of(Slot::Signature(i));
                    let others = scheme.demands.iter().filter_map(|d| match d {
                        d if d.longer == own => Some(d.shorter),
                        d if d.shorter == own => Some(d.longer),
                        _ => None,
                    });
                    let others: Vec<End> = others.collect();
                    let is_param = |e: &End| match e {
                        End::Of(Slot::Signature(k)) if (*k as usize) < count => Reached::All(*k),
                        _ => Reached::One,
                    };
                    let is_signature = |e: &End| matches!(e, End::Of(Slot::Signature(_)));
                    out.push(match (i as usize) < count {
                        true if others.iter().all(is_signature) => Reached::All(i),
                        true => Reached::One,
                        // The result has the lifetime of the only parameter that it is from.
                        false => match others[..] {
                            [] => Reached::Unknown,
                            [ref one] => is_param(one),
                            _ => Reached::One,
                        },
                    });
                }
                Some(out)
            }
            _ => None,
        }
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

    /// The output of the coroutine `id`.
    pub(super) fn output_of(&mut self, id: u32, value: &Live) -> Option<Live> {
        let (id, value) = match self.cx.sema.defs.unnamed[id as usize].kind {
            UnnamedKind::AsyncBody(closure) => self.as_lent(closure, id, value)?,
            _ => (id, value.clone()),
        };
        let family = (Family::Plain, false);
        let signature = self.closure_signature(id, &value, family, CalledBy::Value)?;
        Some(self.finish(signature.gives))
    }

    /// The future `value` of the async closure `closure` as the one whose body is checked.
    fn as_lent(&mut self, closure: u32, id: u32, value: &Live) -> Option<(u32, Live)> {
        let futures = self.futures_of(closure)?;
        if id == futures.lent || !self.takes_captures(futures) {
            return Some((futures.lent, value.clone()));
        }
        let TyKind::Coroutine(_, args) = self.cx.kind(value.ty) else {
            return None;
        };
        let ty = self.cx.sema.tys.mk(TyKind::Closure(closure, args));
        let (arguments, captured) = value.lives.split_at(value.lives.len() - self.count(ty));
        let lives = captured.to_vec();
        let by = CalledBy::Borrow(None);
        let family = (Family::Async, false);
        let called = self.closure_signature(closure, &Live { ty, lives }, family, by)?;
        let lent = self.finish(called.gives);
        // The arguments come first in both.
        for (a, b) in arguments.iter().zip(&lent.lives) {
            self.lives.equal(*a, *b);
        }
        Some((futures.lent, lent))
    }
}
