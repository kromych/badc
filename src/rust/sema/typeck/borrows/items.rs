//! What declarations demand of lifetimes: the items of an impl keep what those of the trait
//! promise (Reference, `items.impl.trait`), and the types that others rely on are well-formed.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::slice;

use super::super::super::{Sema, TraitId};
use super::super::body::BodyTypes;
use super::super::declared::{DefLifetimes, ImplId, ImplLifetimes, TraitLifetimes};
use super::super::defs::{Def, DefId, Res, Scope};
use super::super::destructors::Extra;
use super::super::flow::{Event, Flow, Node};
use super::super::lifetimes::{Demands, Longer, Lt, LtPred, LtTy, Outlives};
use super::super::select::Cx;
use super::super::ty::*;
use super::Borrows;
use super::bounds::{Given, Known};
use super::lives::{Cause, Life, Live};
use super::normal::Rest;
use crate::rust::ast::{FnParam, ImplBlock, ItemKind, LifetimeName, LifetimeParam, TraitItem};
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;

/// The message for a demand that a declaration does not meet.
#[derive(Debug, Clone)]
pub(super) enum Blame {
    /// Whatever does not live long enough.
    All(&'static str),
    /// The same with a text for the one case.
    One(String),
    /// A lifetime does not. For type parameters and associated types there is a message of its
    /// own.
    Lifetimes(&'static str),
}

impl Blame {
    /// For a check that does not report what is missing.
    pub const NONE: Self = Self::All("");
}

/// The trait that an impl is for, in the parameters of the impl.
pub(super) struct Header {
    pub args: Args,
    pub given: Given,
}

impl Header {
    /// The types among the arguments.
    pub fn types(&self) -> impl Iterator<Item = Live> {
        let types = self.args.iter().zip(&self.given.args);
        types.filter_map(|(arg, lives)| {
            let lives = lives.clone();
            Some(Live {
                ty: arg.ty()?,
                lives,
            })
        })
    }
}

impl<'u, 'a> Borrows<'u, 'a> {
    /// For a declaration in `scope` with the lifetime parameters `count`.
    fn of_item(cx: &'u mut Cx<'a>, out: &'u BodyTypes, scope: &Rc<Scope>, count: usize) -> Self {
        let mut b = Self::new(cx, out, None, scope);
        b.is_on = true;
        b.add_params(count);
        b
    }

    /// Reports what `f` demands and the declaration does not say.
    pub(super) fn check_item(&mut self, span: Span, blame: Blame, f: impl FnOnce(&mut Self)) {
        self.lives.cause = Cause::always(span);
        self.done = Default::default();
        self.blame = Some(blame);
        f(self);
        let mut flow = Flow::default();
        flow.nodes.push(Node {
            event: Event::None,
            span,
            is_reached: true,
        });
        let _ = self.solve(&flow, 0..1);
        self.lives.flows.clear();
        self.lives.choices.clear();
        self.blame = None;
    }

    /// The bounds of an impl hold, and the types in its header are well-formed. The result is
    /// the trait that it is for.
    pub(super) fn assume_impl(&mut self, header: &TraitRef, of: &ImplLifetimes) -> Option<Header> {
        let (args, given) = (Rc::clone(&self.own_args), self.own.clone());
        self.assume_demands(&of.demands, &args, &given);
        let self_ty = self.instance(&of.self_ty, &args, &given);
        self.assume(&self_ty);
        self.assume_header(header, of)
    }

    pub(super) fn assume_header(
        &mut self,
        header: &TraitRef,
        of: &ImplLifetimes,
    ) -> Option<Header> {
        let (args, given) = (Rc::clone(&self.own_args), self.own.clone());
        let p = LtPred {
            pred: Pred::Trait(header.clone()),
            lts: Rc::clone(&of.of_trait),
            span: Span::DUMMY,
        };
        let header = self.goal(&p, &args, &given);
        let Pred::Trait(tr) = &header.pred else {
            return None;
        };
        let header = self.header_of(tr, &header.lives);
        header.types().for_each(|live| self.assume(&live));
        Some(header)
    }

    /// The parts of the trait `tr` with the lifetimes `lives`.
    pub(super) fn header_of(&mut self, tr: &TraitRef, lives: &[Life]) -> Header {
        let decl = &self.cx.sema.traits[tr.trait_id.0 as usize].decl;
        let own = decl.generics.lifetimes.len();
        let mut rest = Rest(lives);
        let mut given = Given::default();
        for (i, arg) in tr.args.iter().enumerate() {
            let count = arg.ty().map_or(0, |ty| self.count(ty));
            given.args.push(rest.take(count).to_vec());
            if i == 0 {
                given.lifetimes = rest.take(own).to_vec();
            }
        }
        let args = Rc::clone(&tr.args);
        Header { args, given }
    }

    /// Reports the bounds that the types do not meet which the declaration writes at these places.
    fn check_types<'t>(&mut self, written: impl IntoIterator<Item = (&'t LtTy, Span)>) {
        let (args, given) = (Rc::clone(&self.own_args), self.own.clone());
        for (t, span) in written {
            let can_fail = !t.lts.is_empty() || self.cx.sema.names_bounds(t.ty);
            let has_bounds = can_fail && self.has_bounds(t.ty);
            if has_bounds || can_fail && self.has_inner_demands(t.ty) {
                let blame = Blame::Lifetimes("lifetime bound not satisfied");
                self.check_item(span, blame, |b| {
                    let live = b.written_instance(t, &args, &given);
                    if has_bounds {
                        b.demand_bounds_in(&live);
                    }
                    b.demand_inner(&live);
                });
            }
        }
    }

    /// The type of `self` that the declaration writes at `span` has the type of the impl in it,
    /// with the same lifetimes.
    fn check_receiver(&mut self, own: &LtTy, receiver: &LtTy, span: Span) {
        let (args, given) = (Rc::clone(&self.own_args), self.own.clone());
        self.check_item(span, Blame::All("mismatched `self` parameter type"), |b| {
            let own = b.instance(own, &args, &given);
            let receiver = b.instance(receiver, &args, &given);
            // What leads to it comes first.
            if let Some(at) = receiver.lives.len().checked_sub(own.lives.len()) {
                b.equate(own.ty, &own.lives, &receiver.lives[at..]);
            }
        });
    }

    /// Reports the types in `bounds` that are not well-formed, and the traits that are not for
    /// their arguments.
    fn check_bounds<'d>(&mut self, bounds: impl IntoIterator<Item = &'d LtPred>) {
        let (args, given) = (Rc::clone(&self.own_args), self.own.clone());
        for p in bounds {
            if self.cx.sema.names_types(p) {
                let blame = Blame::Lifetimes("lifetime bound not satisfied");
                self.check_item(p.span, blame, |b| b.demand_bound(p, &args, &given));
            }
        }
    }

    /// The same for the types that have to outlive a lifetime.
    fn check_longer(&mut self, outlives: &[Outlives]) {
        self.check_types(outlives.iter().filter_map(|o| match &o.longer {
            Longer::Type(t) => Some((t, o.span)),
            Longer::Lifetime(_) => None,
        }));
    }

    fn demand_bound(&mut self, p: &LtPred, args: &[Arg], given: &Given) {
        let Known { pred, lives } = self.as_written(p, args, given);
        match &pred {
            Pred::Trait(tr) => {
                let header = self.header_of(tr, &lives);
                for ty in header.types() {
                    self.demand_unbound(&ty);
                    self.demand_known(&[ty]);
                }
                self.demand_clauses(tr.trait_id, &header);
            }
            &Pred::Proj(p, ty) => {
                let (of_type, of_value) = lives.split_at(self.count(p));
                let of = |ty, lives: &[Life]| Live {
                    ty,
                    lives: lives.to_vec(),
                };
                self.demand_known(&[of(p, of_type)]);
                let value = of(ty, of_value);
                self.demand_unbound(&value);
                self.demand_well_formed(&value);
            }
            Pred::Fn(f) => {
                let mut rest = Rest(&lives[self.count(f.callee)..]);
                let mut types = Vec::new();
                for &ty in f.params.iter().chain([&f.ret]) {
                    let lives = rest.take(self.count(ty)).to_vec();
                    let live = Live { ty, lives };
                    self.demand_unbound(&live);
                    types.push(live);
                }
                let ret = types.pop().expect("a function has a result");
                self.demand_known(&types);
                self.demand_well_formed(&ret);
            }
        }
    }

    /// Demands the bounds in a type of a bound. Those for the lifetimes of a binder are looked at
    /// where the bound is used.
    fn demand_unbound(&mut self, live: &Live) {
        if !live.lives.iter().any(|l| l.is_bound()) {
            self.demand_bounds_in(live);
        }
    }

    /// Demands that the arguments of a bound are well-formed. A bound for all lifetimes is one for
    /// those with which its arguments are.
    fn demand_known(&mut self, args: &[Live]) {
        if args.iter().all(|live| self.is_closed(live)) {
            args.iter().for_each(|live| self.demand_well_formed(live));
        }
    }

    /// Demands all that the trait `tid` asks of its impl with this header.
    pub(super) fn demand_of_impl(&mut self, tid: TraitId, of: &TraitLifetimes, h: &Header) {
        self.demand(&of.demands, &h.args, &h.given);
        self.demand_clauses(tid, h);
        h.types().for_each(|ty| self.demand_bounds_in(&ty));
    }

    /// What an associated type of the impl can use, which has `params` type parameters itself:
    /// the bounds of the impl, and the clauses `clauses` that the trait has for it. The result are
    /// the arguments of the one of the trait.
    pub(super) fn assume_alias(
        &mut self,
        (header, of): (&TraitRef, &ImplLifetimes),
        (own, clauses): (&DefLifetimes, &Demands),
        params: usize,
    ) -> Option<(Args, Given)> {
        let h = self.assume_impl(header, of)?;
        let (args, given) = self.with_own(&h, own.params.len() - own.parent, params);
        self.assume_demands(clauses, &args, &given);
        Some((args, given))
    }

    /// Demands what the trait `tid` demands of its parameters.
    fn demand_clauses(&mut self, tid: TraitId, header: &Header) {
        let clauses = self.cx.sema.trait_clauses(tid, None);
        let Some(clauses) = self.ok(clauses) else {
            return;
        };
        let given = &header.given;
        let mut lives = given.args.iter().flatten().chain(&given.lifetimes);
        if !lives.any(|l| l.is_bound()) {
            return self.demand_all(clauses.own(), &header.args, given);
        }
        // What is demanded of the lifetimes of a binder is looked at where the bound is used.
        for (longer, shorter) in self.clauses_for(&clauses, header) {
            if self.is_outside(&longer) && !shorter.is_bound() {
                self.part_outlives(longer, shorter);
            }
        }
    }

    /// The arguments of an item of the trait: those of the trait, and the parameters of the item
    /// itself, which are the last ones here.
    pub(super) fn with_own(
        &self,
        header: &Header,
        lifetimes: usize,
        params: usize,
    ) -> (Args, Given) {
        let mut given = header.given.clone();
        let own = &self.own;
        given
            .lifetimes
            .extend_from_slice(&own.lifetimes[own.lifetimes.len() - lifetimes..]);
        given
            .args
            .extend_from_slice(&own.args[own.args.len() - params..]);
        let own = &self.own_args[self.own_args.len() - params..];
        let args = header.args.iter().chain(own).copied().collect();
        (args, given)
    }

    /// The function `of` of the impl can be used as the function `like` of the trait.
    fn check_method(
        &mut self,
        header: &Header,
        (of, span): (&DefLifetimes, Span),
        (like_def, like, params): (DefId, &DefLifetimes, usize),
    ) {
        let own = like.params.len() - like.parent;
        let (args, given) = self.with_own(header, own, params);
        self.assume_demands(&like.demands, &args, &given);
        self.assume_types_of(like, &args, &given);
        let mut of_impl = self.own.clone();
        of_impl.lifetimes.truncate(of.parent);
        for _ in of.parent..of.params.len() {
            of_impl.lifetimes.push(self.lives.open());
        }
        let impl_args = Rc::clone(&self.own_args);
        let demands = |b: &mut Self| b.demand(&of.demands, &impl_args, &of_impl);
        let signature = |b: &mut Self| {
            // The body relies on well-formed types in its own signature.
            for t in of.inputs.iter().chain([&of.output]) {
                let written = b.written_instance(t, &impl_args, &of_impl);
                b.demand_well_formed(&written);
            }
            for (from, to) in like.inputs.iter().zip(&of.inputs) {
                let from = b.instance(from, &args, &given);
                let to = b.instance(to, &impl_args, &of_impl);
                b.used_as(&from, &to);
            }
            let from = b.instance(&of.output, &impl_args, &of_impl);
            let to = b.instance(&like.output, &args, &given);
            b.used_as(&from, &to);
            for opaque in &like.opaques {
                b.demand(&opaque.demands, &args, &given);
            }
        };
        let stricter = || Blame::All("impl has stricter requirements than trait");
        let first = self.errors.len();
        let is_met = |b: &mut Self, blame: Blame, f: &dyn Fn(&mut Self)| {
            b.errors.truncate(first);
            b.check_item(span, blame, f);
            b.errors.len() == first
        };
        // The same lifetimes of the function have to meet its bounds and to fit its signature.
        let both = |b: &mut Self| {
            demands(b);
            signature(b);
        };
        let other = Blame::All("method not compatible with trait");
        let _ = is_met(self, stricter(), &both)
            || !is_met(self, stricter(), &demands)
            || !is_met(self, other, &signature)
            || is_met(self, stricter(), &both);
        let captured = Blame::All("return type captures more lifetimes than trait definition");
        self.check_item(span, captured, |b| {
            b.check_captures((like_def, like), &args, &given);
        });
    }

    /// What the impl has for an `impl Trait` type of the function `like` of the trait has only
    /// lifetimes that this type captures, or that the trait and its arguments have.
    fn check_captures(&mut self, (def, like): (DefId, &DefLifetimes), args: &Args, given: &Given) {
        for (i, opaque) in like.opaques.iter().enumerate() {
            let Some(captures) = &opaque.captures else {
                continue;
            };
            let kind = TyKind::Opaque(def, i as u32, Rc::clone(args));
            let of_trait = Live {
                ty: self.cx.sema.tys.mk(kind),
                lives: given.all().collect(),
            };
            let chosen = self.normalized(of_trait);
            let is_captured =
                |k: &usize| *k < like.parent || captures.contains(&Lt::Param(*k as u32));
            let own = (0..like.params.len()).filter(is_captured);
            let own = own.map(|k| given.lifetimes[k]);
            let captured: Vec<Life> = own.chain(given.args.iter().flatten().copied()).collect();
            self.tell_hidden(i, &chosen, (&captured, false));
        }
    }

    /// A value of the type `from` is used as one of the type `to`.
    pub(super) fn used_as(&mut self, from: &Live, to: &Live) {
        if from.ty == to.ty {
            self.flow(from.ty, &from.lives, &to.lives);
        }
    }
}

/// An associated function or type of an impl, and the item of the trait that it is.
struct Pair {
    own: DefId,
    of_trait: u32,
}

impl Sema {
    /// Runs `f` with what the declaration in `scope` can use. The result are the errors.
    pub(super) fn with_item(
        &mut self,
        (scope, preds): (&Rc<Scope>, &[Pred]),
        lifetimes: usize,
        f: impl FnOnce(&mut Borrows<'_, '_>),
    ) -> Vec<RustError> {
        let krate = Rc::clone(self.crate_of(scope.mod_id));
        let mut cx = Cx::new(self, preds);
        cx.krate = Some(krate);
        let out = BodyTypes::default();
        let mut b = Borrows::of_item(&mut cx, &out, scope, lifetimes);
        f(&mut b);
        b.errors
    }

    /// Of what the impl `i` of `Drop` demands, that which the type `id` does not say. `args` are
    /// those of the type, `env` are its bounds, and `told` are the parameters of the impl that
    /// associated types tell.
    pub(in super::super) fn lifetimes_beyond(
        &mut self,
        (id, args, env): (AdtId, &Args, &[Pred]),
        (i, told): (usize, &[(u32, LtTy)]),
        demands: &[(Extra<'_>, String)],
    ) -> Res<Vec<RustError>> {
        let (info, of) = (self.trait_impl(i)?, self.impl_lifetimes(ImplId::Trait(i))?);
        let adt = self.adt_lifetimes(id)?;
        Ok(self.with_item((&info.scope, env), of.params.len(), |b| {
            let (own_args, own) = (Rc::clone(&b.own_args), b.own.clone());
            let live = b.instance(&of.self_ty, &own_args, &own);
            let given = b.given_to_adt(id, args, &live.lives);
            b.assume_demands(&adt.demands, args, &given);
            b.assume(&live);
            let (mut own_args, mut own) = (own_args.to_vec(), own);
            for (i, t) in told {
                let live = b.instance(t, &own_args, &own);
                let i = *i as usize;
                (own_args[i], own.args[i]) = (Arg::Ty(live.ty), live.lives);
            }
            for (demand, text) in demands {
                b.check_item(demand.span(), Blame::One(text.clone()), |b| match demand {
                    Extra::Bound(p) => b.demand_all((slice::from_ref(p), &[]), &own_args, &own),
                    Extra::Outlives(o) => b.demand_all((&[], slice::from_ref(o)), &own_args, &own),
                });
            }
        }))
    }

    /// The fields of the type `id` that are `Copy` for fewer lifetimes than the impl `i` says of
    /// the type.
    pub(in super::super) fn copies_beyond(
        &mut self,
        (id, args): (AdtId, &Args),
        i: usize,
        span: Span,
    ) -> Res<Vec<RustError>> {
        let (info, of) = (self.trait_impl(i)?, self.impl_lifetimes(ImplId::Trait(i))?);
        let adt = self.adt_lifetimes(id)?;
        let place = (&info.scope, &info.preds[..]);
        let mut errors = self.with_item(place, of.params.len(), |b| {
            let (own_args, own) = (Rc::clone(&b.own_args), b.own.clone());
            b.assume_demands(&of.demands, &own_args, &own);
            let live = b.instance(&of.self_ty, &own_args, &own);
            b.assume(&live);
            let given = b.given_to_adt(id, args, &live.lives);
            let blame = Blame::All("the trait `Copy` cannot be implemented for this type");
            b.check_item(span, blame, |b| {
                for f in adt.fields.iter().flatten() {
                    let field = b.instance(f, args, &given);
                    b.demand_copy(&field);
                }
            });
        });
        errors.truncate(1);
        Ok(errors)
    }

    /// The demands on lifetimes that the trait impl `i` does not meet.
    pub(in super::super) fn impl_lifetime_errors(&mut self, i: usize) -> Vec<RustError> {
        // Whatever keeps the lifetimes from being known is reported elsewhere.
        self.find_impl_errors(i).unwrap_or_default()
    }

    fn find_impl_errors(&mut self, i: usize) -> Res<Vec<RustError>> {
        let info = self.trait_impl(i)?;
        let of = self.impl_lifetimes(ImplId::Trait(i))?;
        let block = Rc::clone(&self.trait_impls[i].block);
        let Some(header) = info.trait_ref.clone().filter(|_| !block.is_negative) else {
            return Ok(Vec::new());
        };
        if !of.errors.is_empty() {
            return Ok(Vec::new());
        }
        let of_trait = self.trait_lifetimes(header.trait_id)?;
        let place = (&info.scope, &info.preds[..]);
        let mut errors = self.with_item(place, of.params.len(), |b| {
            if let Some(h) = b.assume_impl(&header, &of) {
                let blame = Blame::Lifetimes("lifetime bound not satisfied");
                b.check_item(block.target.span, blame, |b| {
                    b.demand_of_impl(header.trait_id, &of_trait, &h);
                });
                b.check_bounds(&of.demands.preds);
                b.check_longer(&of.demands.outlives);
                b.check_types([(&of.self_ty, block.target.span)]);
            }
        });
        for k in 0..block.items.len() {
            let name = match &block.items[k].kind {
                ItemKind::Fn(f) => &f.name,
                ItemKind::TypeAlias(a) => &a.name,
                ItemKind::Const(c) => &c.name,
                _ => continue,
            };
            let items = &self.traits[header.trait_id.0 as usize].decl.items;
            let is_it = |t: &TraitItem| match t {
                TraitItem::Fn(f) => f.name == *name,
                TraitItem::Type { name: n, .. } | TraitItem::Const { name: n, .. } => n == name,
            };
            let Some(t) = items.iter().position(is_it) else {
                continue;
            };
            let own = self.def_id(Def::ImplItem(i, k as u32));
            let of_trait = t as u32;
            let pair = Pair { own, of_trait };
            errors.extend(self.find_item_errors(pair, &block, (&header, &of), k)?);
        }
        Ok(errors)
    }

    fn find_item_errors(
        &mut self,
        pair: Pair,
        block: &ImplBlock,
        (header, of): (&TraitRef, &ImplLifetimes),
        k: usize,
    ) -> Res<Vec<RustError>> {
        let info = self.def_info(pair.own)?;
        let own = self.def_lifetimes(pair.own)?;
        if !own.errors.is_empty() {
            return Ok(Vec::new());
        }
        // The information about an alias leaves out the bounds that it can use.
        let preds = self.preds_of(&info.scope)?;
        let place = (&info.scope, &preds[..]);
        let params = info.generics.params.len() - info.generics.parent;
        match &block.items[k].kind {
            ItemKind::TypeAlias(a) => {
                let name = self.tys.symbol(&a.name);
                let like = self.assoc_lifetimes(header.trait_id, name)?;
                let clauses = self.trait_clauses(header.trait_id, Some(name))?;
                let mut errors = self.unconstrained_lifetimes(block, (header, of), &own);
                errors.extend(self.with_item(place, own.params.len(), |b| {
                    let of_impl = (header, of);
                    let Some((args, given)) = b.assume_alias(of_impl, (&own, &clauses), params)
                    else {
                        return;
                    };
                    let (own_args, own_given) = (Rc::clone(&b.own_args), b.own.clone());
                    let stricter = Blame::All("impl has stricter requirements than trait");
                    b.check_item(a.ty.span, stricter, |b| {
                        b.demand(&own.demands, &own_args, &own_given);
                    });
                    let blame = Blame::Lifetimes("lifetime bound not satisfied");
                    b.check_item(a.ty.span, blame, |b| {
                        let live = b.instance(&own.output, &own_args, &own_given);
                        b.demand_well_formed(&live);
                        b.demand(&like.demands, &args, &given);
                    });
                    b.check_types([(&own.output, a.ty.span)]);
                    b.check_bounds(own.demands.own().0);
                    b.check_longer(own.demands.own().1);
                }));
                Ok(errors)
            }
            ItemKind::Fn(f) => {
                let def = self.def_id(Def::Trait(header.trait_id, pair.of_trait));
                let of_trait = self.def_info(def)?;
                let like = self.def_lifetimes(def)?;
                let is_like = of_trait.generics.params.len() - of_trait.generics.parent == params;
                if !is_like || !like.errors.is_empty() || like.inputs.len() != own.inputs.len() {
                    return Ok(Vec::new());
                }
                let early = |d: &DefLifetimes| {
                    let own = &d.is_late[d.parent..];
                    own.iter().filter(|is_late| !**is_late).count()
                };
                if early(&own) != early(&like) {
                    let first = f.generics.lifetimes.first();
                    let span = first.map_or(f.name_span, |l| l.lifetime.span);
                    let message = "lifetime parameters do not match the trait definition";
                    return Ok(alloc::vec![RustError::new(Phase::Sema, span, message)]);
                }
                let lifetimes = own.parent + like.params.len() - like.parent;
                // What stands for an `impl Trait` type of the trait is an associated type.
                let mut errors = match like.opaques.is_empty() {
                    true => Vec::new(),
                    false => self.unconstrained_lifetimes(block, (header, of), &own),
                };
                errors.extend(self.with_item(place, lifetimes, |b| {
                    if let Some(h) = b.assume_impl(header, of) {
                        b.check_method(&h, (&own, f.name_span), (def, &like, params));
                    }
                }));
                Ok(errors)
            }
            ItemKind::Const(c) => {
                let def = self.def_id(Def::Trait(header.trait_id, pair.of_trait));
                let like = self.def_lifetimes(def)?;
                Ok(self.with_item(place, own.params.len(), |b| {
                    let Some(h) = b.assume_impl(header, of) else {
                        return;
                    };
                    let (args, given) = b.with_own(&h, 0, 0);
                    let (own_args, own_given) = (Rc::clone(&b.own_args), b.own.clone());
                    let other = Blame::All("const not compatible with trait");
                    b.check_item(c.ty.span, other, |b| {
                        let from = b.instance(&own.output, &own_args, &own_given);
                        let to = b.instance(&like.output, &args, &given);
                        b.used_as(&from, &to);
                    });
                }))
            }
            _ => Ok(Vec::new()),
        }
    }

    /// The lifetime parameters that all types and traits have that `header` with the lifetimes
    /// `lts` stands for. An associated type or an `impl Trait` type can be the same one for others.
    fn lifetimes_in_header(&mut self, header: &TraitRef, lts: &[Lt]) -> Res<Vec<u32>> {
        let decl = &self.traits[header.trait_id.0 as usize].decl;
        let own = decl.generics.lifetimes.len();
        let (mut told, mut rest) = (Vec::new(), lts);
        for (i, arg) in header.args.iter().enumerate() {
            if let Some(ty) = arg.ty() {
                let (of_type, after) = rest.split_at(self.places(ty)?.positions.len());
                told.append(&mut self.fixed_params(ty, of_type)?);
                rest = after;
            }
            if i == 0 {
                let (of_trait, after) = rest.split_at(own);
                told.extend(of_trait.iter().filter_map(|lt| match lt {
                    Lt::Param(i) => Some(*i),
                    _ => None,
                }));
                rest = after;
            }
        }
        Ok(told)
    }

    /// An associated type can only depend on lifetimes of the impl that tell which impl it is
    /// (Reference, `items.impl.generics.constrain`).
    fn unconstrained_lifetimes(
        &mut self,
        block: &ImplBlock,
        (header, of): (&TraitRef, &ImplLifetimes),
        value: &DefLifetimes,
    ) -> Vec<RustError> {
        // What cannot be known has an error of its own.
        let Ok(mut told) = self.lifetimes_in_header(header, &of.of_trait) else {
            return Vec::new();
        };
        let types: Vec<u32> = (0..block.generics.len() as u32).collect();
        let _ = self.tell_lifetimes(&of.demands, &types, &mut told);
        let declared = block.generics.lifetimes.iter().zip(0..);
        let open = declared
            .filter(|(_, i)| value.output.lts.contains(&Lt::Param(*i)) && !told.contains(i));
        let error = |(l, _): (&LifetimeParam, u32)| {
            let LifetimeName::Named(name) = &l.lifetime.name else {
                return None;
            };
            let message = alloc::format!(
                "the lifetime parameter `'{name}` is not constrained by the impl trait, self \
                 type, or predicates"
            );
            Some(RustError::new(Phase::Sema, l.lifetime.span, message))
        };
        open.filter_map(error).collect()
    }

    /// The demands on lifetimes of the bounds of the function `id`, or of the type of a constant
    /// or static.
    /// An `impl Fn(T)` type in the result demands nothing: whoever calls the value has a `T`.
    pub(in super::super) fn item_bound_errors(&mut self, id: DefId) -> Vec<RustError> {
        let find = |s: &mut Self| -> Res<Vec<RustError>> {
            let def = s.def(id);
            let is_fn = s.fn_decl(def).is_some();
            // Those of an associated type are looked at with its impl or trait.
            if !is_fn && !s.is_constant(id) && !matches!(def, Def::Static(_)) {
                return Ok(Vec::new());
            }
            let (info, of) = (s.def_info(id)?, s.def_lifetimes(id)?);
            let opaques = of.opaques.iter().flat_map(|o| &o.demands.preds);
            let opaques = opaques.filter(|p| !matches!(p.pred, Pred::Fn(_)));
            let bounds = of.demands.own().0.iter().chain(opaques);
            let bounds: Vec<&LtPred> = bounds.filter(|p| s.names_types(p)).collect();
            let has_params = s.tys.has(of.output.ty, HAS_PARAM);
            let type_matters =
                !is_fn && (has_params || !of.output.lts.is_empty() || s.names_bounds(of.output.ty));
            let longer = of.demands.own().1.iter().filter_map(|o| match &o.longer {
                Longer::Type(t) => Some(t),
                Longer::Lifetime(_) => None,
            });
            let mut types = of.inputs.iter().chain([&of.output]).chain(longer);
            let can_fail = is_fn && types.any(|t| !t.lts.is_empty() || s.names_bounds(t.ty));
            let is_plain = bounds.is_empty() && !type_matters && !can_fail;
            if is_plain || !of.errors.is_empty() {
                return Ok(Vec::new());
            }
            let whole = s.item_name(def).1;
            let decl = s.fn_decl(def).cloned();
            let own_type = info.scope.self_ty.map(|ty| LtTy {
                ty,
                lts: Rc::clone(&of.self_lts),
            });
            let place = (&info.scope, &info.preds[..]);
            Ok(s.with_item(place, of.params.len(), |b| {
                if b.assume_declared(id, &of).is_err() {
                    return;
                }
                b.check_bounds(bounds);
                b.check_longer(of.demands.own().1);
                if let Some(decl) = &decl {
                    let spans = decl.params.iter().map(|p| match p {
                        FnParam::Typed { ty, .. } => ty.span,
                        FnParam::SelfParam { span, .. } | FnParam::Variadic { span, .. } => *span,
                    });
                    b.check_types(of.inputs.iter().zip(spans));
                    let span = decl.ret.as_ref().map_or(whole, |te| te.span);
                    b.check_types([(&of.output, span)]);
                    if let (Some(own), Some(FnParam::Typed { ty, .. })) =
                        (&own_type, decl.params.first())
                        && decl.has_self()
                    {
                        b.check_receiver(own, &of.inputs[0], ty.span);
                    }
                }
                if type_matters {
                    b.check_types([(&of.output, whole)]);
                    let blame = Blame::Lifetimes("lifetime bound not satisfied");
                    b.check_item(whole, blame, |b| {
                        let (args, given) = (Rc::clone(&b.own_args), b.own.clone());
                        let live = b.instance(&of.output, &args, &given);
                        b.demand_well_formed(&live);
                    });
                }
            }))
        };
        find(self).unwrap_or_default()
    }

    /// The same for the bounds of an inherent impl.
    pub(in super::super) fn inherent_bound_errors(&mut self, i: usize) -> Vec<RustError> {
        let find = |s: &mut Self| -> Res<Vec<RustError>> {
            let info = s.inherent_impl(i)?;
            let of = s.impl_lifetimes(ImplId::Inherent(i))?;
            if of.demands.is_empty() || !of.errors.is_empty() {
                return Ok(Vec::new());
            }
            let span = s.generic_impls[i].block.target.span;
            let place = (&info.scope, &info.preds[..]);
            Ok(s.with_item(place, of.params.len(), |b| {
                let (args, given) = (Rc::clone(&b.own_args), b.own.clone());
                b.assume_demands(&of.demands, &args, &given);
                let self_ty = b.instance(&of.self_ty, &args, &given);
                b.assume(&self_ty);
                b.check_bounds(&of.demands.preds);
                b.check_longer(&of.demands.outlives);
                b.check_types([(&of.self_ty, span)]);
            }))
        };
        find(self).unwrap_or_default()
    }

    /// The same for the trait `tid` and its associated types.
    pub(in super::super) fn trait_bound_errors(&mut self, tid: TraitId) -> Vec<RustError> {
        let find = |s: &mut Self| -> Res<Vec<RustError>> {
            let of = s.trait_lifetimes(tid)?;
            if !of.errors.is_empty() {
                return Ok(Vec::new());
            }
            let scope = Rc::clone(&s.trait_info(tid)?.scope);
            let mut errors = s.errors_in_bounds((tid, None), &scope, &of)?;
            let decl = Rc::clone(&s.traits[tid.0 as usize].decl);
            for item in &decl.items {
                let TraitItem::Type { name, .. } = item else {
                    continue;
                };
                let name = s.tys.symbol(name);
                let of = s.assoc_lifetimes(tid, name)?;
                if of.errors.is_empty() {
                    let (_, scope) = s.assoc_scope(tid, name)?;
                    errors.extend(s.errors_in_bounds((tid, Some(name)), &scope, &of)?);
                }
            }
            Ok(errors)
        };
        find(self).unwrap_or_default()
    }

    /// Whether a bound has types that have to be well-formed. The `Sized` that nothing states has
    /// none.
    fn names_types(&mut self, p: &LtPred) -> bool {
        let sized = self.lang().sized;
        match &p.pred {
            Pred::Trait(t) if Some(t.trait_id) == sized => {
                p.span != Span::DUMMY && !matches!(self.tys.kind(t.self_ty()), TyKind::Param(..))
            }
            _ => true,
        }
    }

    fn errors_in_bounds(
        &mut self,
        (tid, name): (TraitId, Option<Symbol>),
        scope: &Rc<Scope>,
        of: &TraitLifetimes,
    ) -> Res<Vec<RustError>> {
        let clauses = self.trait_clauses(tid, name)?;
        let preds = self.preds_of(scope)?;
        Ok(self.with_item((scope, &preds[..]), of.params.len(), |b| {
            let (args, given) = (Rc::clone(&b.own_args), b.own.clone());
            b.assume_demands(&clauses, &args, &given);
            // Whoever names an associated type sees to its where clause and the types in it.
            let (preds, outlives) = match name.is_none() {
                true => clauses.own(),
                false => (&[][..], &[][..]),
            };
            b.check_bounds(of.demands.preds.iter().chain(preds));
            b.check_longer(outlives);
        }))
    }

    /// The demands on lifetimes that the fields of the type `id` do not meet. Those between the
    /// parameters are bounds that the type has without saying so; only what has to outlive
    /// `'static` needs one (Reference, `bound.implied.trait`).
    pub(in super::super) fn field_lifetime_errors(&mut self, id: AdtId) -> Vec<RustError> {
        let find = |s: &mut Self| -> Res<Vec<RustError>> {
            let decl = s.adt_decl(id)?;
            let scope = s.decl_scope(id, &decl)?;
            let preds = s.adt_preds(id)?;
            let of = s.adt_lifetimes(id)?;
            if !of.errors.is_empty() {
                return Ok(Vec::new());
            }
            let count = decl.generics.lifetimes.len();
            let variants = decl.variants();
            let spans = variants.iter().flat_map(|v| v.fields.iter());
            let spans: Vec<Span> = spans.map(|f| f.ty.span).collect();
            Ok(s.with_item((&scope, &preds[..]), count, |b| {
                let (args, given) = (Rc::clone(&b.own_args), b.own.clone());
                b.assume_demands(&of.demands, &args, &given);
                let fields = of.fields.iter().flatten();
                let fields: Vec<Live> = fields.map(|f| b.instance(f, &args, &given)).collect();
                fields.iter().for_each(|live| b.assume_between(live));
                b.check_types(of.fields.iter().flatten().zip(spans.iter().copied()));
                for (live, span) in fields.iter().zip(spans) {
                    let blame = Blame::Lifetimes("lifetime bound not satisfied");
                    b.check_item(span, blame, |b| b.demand_well_formed(live));
                }
                b.check_bounds(&of.demands.preds);
                b.check_longer(&of.demands.outlives);
            }))
        };
        find(self).unwrap_or_default()
    }
}
