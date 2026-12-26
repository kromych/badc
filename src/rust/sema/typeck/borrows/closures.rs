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
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Scheme {
    pub params: Vec<Ty>,
    /// The result, or the output of the future.
    pub ret: Option<Ty>,
    /// The positions of the signature that are lifetimes of binders in it.
    pub bound: Vec<(u32, Life)>,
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
    /// The positions of the parameters for all lifetimes of which the signature is one.
    pub general: Vec<bool>,
    /// For the last positions of the result those of the parameters whose lifetime the first use
    /// expects there.
    pub expected: Vec<Option<u32>>,
    /// The first of the lifetimes, and of the edges of the graph, that belong to the body.
    pub first_life: u32,
    pub first_edge: usize,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Borrowed {
    pub captured: Life,
    pub own: Life,
}

/// What the first use of a closure says about its signature.
#[derive(Debug)]
pub(super) struct Hint {
    /// The types of the parameters. Of the lifetimes, only those of binders are known.
    params: Vec<Live>,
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
    /// The result has the types of its parameters and of its result. `written` tells of which
    /// parameters the source has the types.
    /// Its first edge will have the number `first_edge`.
    pub(in super::super) fn enter_body(
        &mut self,
        id: u32,
        (captured, written): (&[Place], &[bool]),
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
            fields,
            call,
            general,
            expected,
            first_life,
            first_edge,
        });
        let hints = hint.map(|hint| hint.params).unwrap_or_default();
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

    /// The type of what a call of the closure gives, or of the output of the coroutine.
    pub(in super::super) fn returned_by(&mut self, id: u32) -> Ty {
        let args = Rc::clone(&self.own_args);
        self.cx.sema.result_of_closure(id, &args)
    }

    /// What tells the position `i` of a signature whose result begins at `first`. If the body
    /// does not tell it, the context can expect it to be that of the parameter `expected`.
    /// `general` is that of [`Inside`].
    fn told_by(
        (demands, choices): (&[Demand], &[Deferred]),
        general: &[bool],
        i: u32,
        expected: Option<u32>,
    ) -> Told {
        let first = general.len() as u32;
        let otherwise = expected.map_or(Told::Type, Told::Param);
        let own = End::Of(Slot::Signature(i));
        let pairs = demands.iter().map(|d| (d.longer, d.shorter));
        let mut only = None;
        for (a, b) in pairs {
            let other = match (a == own, b == own) {
                (true, false) => b,
                (false, true) => a,
                _ => continue,
            };
            let told = match other {
                End::Of(Slot::Signature(k)) if k < first => match general[k as usize] {
                    true => Told::Param(k),
                    false => Told::Type,
                },
                // The other one is in the result as well.
                End::Of(Slot::Signature(_)) => continue,
                End::Of(Slot::Call | Slot::Own) => Told::Call,
                End::Of(Slot::Capture(_)) | End::Outer(_) => Told::Type,
            };
            if *only.get_or_insert(told) != told {
                return otherwise;
            }
        }
        let mut reasons = choices.iter().flat_map(|c| c.reasons.iter().flatten());
        match only.filter(|told| *told != Told::Type) {
            Some(told) if !reasons.any(|(a, b)| *a == own || *b == own) => told,
            _ => otherwise,
        }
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

    /// The callee is to be called as `f` says, whose parameters and result have the lifetimes
    /// `lives`. If it is a closure whose body has not been checked, that says what the binders in
    /// the types of its parameters have, and which lifetimes of these the result has.
    pub(super) fn hint(&mut self, callee: &Live, f: &FnPred, lives: &[Life]) {
        let TyKind::Closure(id, _) = self.cx.kind(callee.ty) else {
            return;
        };
        if self.schemes.contains_key(&id) {
            return;
        }
        let types = f.params.iter().chain([&f.ret]).copied();
        let types: Vec<Ty> = types.collect();
        let lives: Vec<Life> = lives.iter().map(|&l| self.lives.known(l)).collect();
        let first = lives.len() - self.count(f.ret);
        let (of_params, of_result) = lives.split_at(first);
        let general = of_params.iter().map(|&l| self.lives.is_any(l)).collect();
        let same = of_result.iter().map(|&l| {
            let is_same = |p: &Life| *p == l && self.lives.is_any(l);
            of_params.iter().position(is_same).map(|k| k as u32)
        });
        let same = same.collect();
        // What a trial has decided for its own lifetimes is lost after it.
        let decided = lives
            .iter()
            .map(|&l| match self.lives.is_undecided(l) || l.is_bound() {
                true => l,
                false => Life::STATIC,
            });
        let decided: Vec<Life> = decided.collect();
        let mut params = self.split_types(&types, &decided);
        params.pop();
        let result = f.ret;
        let hint = Hint {
            params,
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
        self.cx.sema.set_held(id, held.into());
        let mut bound = Vec::new();
        let mut at = 0;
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
        let told = (params..all).map(|i| {
            let expected = i.checked_sub(unexpected).and_then(|k| expected[k as usize]);
            Self::told_by((&demands, &choices), &general, i, expected)
        });
        let told = told.collect();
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
            told,
            demands,
            choices,
        };
        // TODO: remove this.
        if std::env::var_os("BADC_BORROWS_PAIRS").is_some() {
            std::eprintln!("borrows: SCHEME {id} {scheme:?}");
        }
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
        (family, asks): (Family, Asks<'_>),
        by: CalledBy,
    ) -> Option<Lifted> {
        let is_bound = matches!(asks, Asks::Bound(_) | Asks::Pointer);
        let Some(scheme) = self.scheme(id) else {
            return self.signature_by_type(id, value, (family, by));
        };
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
        let mut ret = open(self, scheme.ret?);
        let call = match by {
            CalledBy::Borrow(Some(life)) => life,
            _ => self.lives.open(),
        };
        if matches!(asks, Asks::Output | Asks::Bound(_)) {
            let first = own.len() - ret.lives.len();
            let of_type = &value.lives[value.lives.len() - ret.lives.len()..];
            for (i, told) in scheme.told.iter().enumerate() {
                if !own[first + i].is_bound() {
                    own[first + i] = match told {
                        Told::Type => of_type[i],
                        Told::Param(k) => own[*k as usize],
                        Told::Call => call,
                    };
                }
            }
            ret.lives.copy_from_slice(&own[first..]);
        }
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
        Some(self.with_future((id, value), (family, by), params, ret))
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
                let scheme = self.scheme(id)?;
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
