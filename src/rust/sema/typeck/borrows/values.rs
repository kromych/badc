//! The lifetimes in the types of variables, places, and values. In the pass without lifetimes
//! these are the types alone.

use alloc::rc::Rc;
use alloc::vec::Vec;

use super::super::super::GlobalId;
use super::super::body::*;
use super::super::defs::Def;
use super::super::flow::{List, Point, Typed};
use super::super::lifetimes::LtTy;
use super::super::ty::*;
use super::bounds::{Given, Gives, Signature as Lifted};
use super::closures::{Asks, CalledBy};
use super::lives::{At, Cause, Life, Live, Lives, Why};
use super::{Borrows, Done};
use crate::rust::ast::{Block, FnParam, GenericArgs};
use crate::rust::span::Span;

/// An associated type by the module and the name of its trait in the library, and its own name.
pub(in super::super) type Assoc = (&'static str, &'static str, &'static str);

/// The parameters and the result of a closure.
pub(in super::super) struct Signature {
    pub params: Vec<Typed>,
    pub ret: Typed,
}

/// How much was demanded when a trial began.
pub(in super::super) struct Trial {
    pub(super) flows: usize,
    choices: usize,
    early: usize,
    done: Done,
}

/// What a call takes, and what it gives after that.
pub(in super::super) struct Call {
    pub params: Vec<Typed>,
    pub gives: Gives,
}

impl Borrows<'_, '_> {
    /// Whether this pass follows lifetimes.
    pub(in super::super) fn is_on(&self) -> bool {
        self.is_on
    }

    pub(super) fn keep(&mut self, lives: &[Life]) -> List {
        let at = self.lists.len() as u32;
        self.lists.extend_from_slice(lives);
        List {
            at,
            len: lives.len() as u32,
        }
    }

    /// The lifetimes that a value of the type `of` needs.
    pub(in super::super) fn lives_needed(&mut self, of: Typed) -> List {
        if !self.cx.sema.tys.has(of.ty, Self::HAS_BOUNDS) {
            return of.lives;
        }
        let lives: Vec<Life> = self.needs_of(of).into_iter().map(|n| n.0).collect();
        self.names_more |= lives.len() < of.lives.len as usize;
        self.keep(&lives)
    }

    /// A value of the type `of` is copied and not moved.
    pub(in super::super) fn is_copied(&mut self, of: Typed) {
        if !of.lives.is_empty() {
            let live = self.live(of);
            self.demand_copy(&live);
        }
    }

    pub(in super::super) fn lives_of(&self, list: List) -> &[Life] {
        &self.lists[list.at as usize..(list.at + list.len) as usize]
    }

    pub(super) fn live(&self, of: Typed) -> Live {
        Live {
            ty: of.ty,
            lives: self.lives_of(of.lives).to_vec(),
        }
    }

    pub(super) fn typed(&mut self, live: &Live) -> Typed {
        debug_assert_eq!(self.count(live.ty), live.lives.len());
        Typed {
            ty: live.ty,
            lives: self.keep(&live.lives),
        }
    }

    pub(super) fn open_live(&mut self, ty: Ty) -> Live {
        let lives = self.lives_with(ty, |lives, _| lives.open());
        Live { ty, lives }
    }

    /// The lifetime at each position of `ty`: that of a binder in the type, or what `free` gives
    /// for the number of the position.
    pub(super) fn lives_with(
        &mut self,
        ty: Ty,
        mut free: impl FnMut(&mut Lives, u32) -> Life,
    ) -> Vec<Life> {
        // The captures of a closure can have binders that its type does not show.
        if !self.cx.sema.tys.has(ty, HAS_BINDER | HAS_LOCAL) {
            let count = self.count(ty) as u32;
            return (0..count).map(|i| free(&mut self.lives, i)).collect();
        }
        let places = self.cx.sema.in_binders(ty);
        let places = self.ok(places).unwrap_or_default();
        let places = places.iter().zip(0..);
        places
            .map(|(place, i)| match *place {
                Some((depth, index)) => Life::bound(depth, index),
                None => free(&mut self.lives, i),
            })
            .collect()
    }

    /// The type `ty` with lifetimes that the check finds.
    pub(in super::super) fn fresh(&mut self, ty: Ty) -> Typed {
        if !self.is_on {
            return ty.into();
        }
        let live = self.open_live(ty);
        self.typed(&live)
    }

    /// The type `of` with lifetimes that the check finds, for which a value of the type can be
    /// used: a trait looks at one type, and not at those that it is a subtype of.
    pub(in super::super) fn weakened(&mut self, of: Typed) -> Typed {
        if !self.is_on || of.lives.is_empty() {
            return of;
        }
        let to = self.fresh(of.ty);
        self.convert(of, to);
        to
    }

    /// The type of a value that exists as long as the program.
    pub(in super::super) fn constant(&mut self, ty: Ty) -> Typed {
        if !self.is_on {
            return ty.into();
        }
        let lives = self.lives_with(ty, |_, _| Life::STATIC);
        self.typed(&Live { ty, lives })
    }

    /// The type of the variable `id`, which is `ty` without lifetimes.
    pub(in super::super) fn of_local(&mut self, id: LocalId, ty: Ty) -> Typed {
        if !self.is_on {
            return ty.into();
        }
        if let Some(of) = self.locals[id.0 as usize] {
            return of;
        }
        let of = self.fresh(ty);
        self.locals[id.0 as usize] = Some(of);
        let span = self.out.locals[id.0 as usize].span;
        self.everywhere(span, |s| s.is_well_formed(of));
        of
    }

    /// The variable `id` has the type `of`.
    pub(in super::super) fn declare(&mut self, id: LocalId, of: Typed) {
        if self.is_on {
            self.locals[id.0 as usize] = Some(of);
        }
    }

    /// What the pointer of the type `of` points to, which is `target` without lifetimes.
    pub(in super::super) fn target_of(&mut self, of: Typed, target: Ty) -> Typed {
        if of.lives.is_empty() {
            return self.fresh(target);
        }
        let lives = match self.cx.kind(of.ty) {
            TyKind::Ref(..) => of.lives.part(1, of.lives.len as usize - 1),
            TyKind::Ptr(..) => of.lives,
            // A box. The types of its content come first.
            TyKind::Adt(..) => of.lives.part(0, self.count(target)),
            _ => return self.fresh(target),
        };
        Typed { ty: target, lives }
    }

    /// The type of the elements of the array or slice type `of`.
    pub(in super::super) fn element_of(&mut self, of: Typed, elem: Ty) -> Typed {
        match self.cx.kind(of.ty) {
            TyKind::Array(..) | TyKind::Slice(_) => Typed { ty: elem, ..of },
            _ => self.fresh(elem),
        }
    }

    pub(in super::super) fn element(&mut self, of: Typed) -> Typed {
        match self.cx.kind(of.ty) {
            TyKind::Array(t, _) | TyKind::Slice(t) => self.element_of(of, t),
            _ => of,
        }
    }

    /// The argument `index` of the struct or enum type `of`.
    pub(in super::super) fn argument(&mut self, of: Typed, index: usize) -> Typed {
        let TyKind::Adt(id, args) = self.cx.kind(of.ty) else {
            return of;
        };
        let Some(ty) = args.get(index).and_then(Arg::ty) else {
            return of;
        };
        if !self.is_on {
            return ty.into();
        }
        let before = args[..index].iter().filter_map(Arg::ty);
        let own = self.lifetimes_of_adt(id);
        let at = own + before.map(|t| self.count(t)).sum::<usize>();
        let len = self.count(ty);
        Typed {
            ty,
            lives: of.lives.part(at, len),
        }
    }

    pub(super) fn lifetimes_of_adt(&mut self, id: AdtId) -> usize {
        let decl = self.cx.sema.adt_decl(id);
        self.ok(decl).map_or(0, |d| d.generics.lifetimes.len())
    }

    /// What the declaration of a type is given for its parameters in a type with these
    /// arguments and lifetimes.
    pub(super) fn given_to_adt(&mut self, id: AdtId, args: &[Arg], lives: &[Life]) -> Given {
        let own = self.lifetimes_of_adt(id);
        let (lifetimes, rest) = lives.split_at(own);
        Given {
            lifetimes: lifetimes.to_vec(),
            args: self.split(args, rest),
        }
    }

    /// The field `index` of the variant `variant` in a value of the type `of`. Without
    /// lifetimes, it has the type `ty`.
    pub(in super::super) fn field_type(
        &mut self,
        of: Typed,
        variant: u32,
        index: u32,
        ty: Ty,
    ) -> Typed {
        if !self.is_on || self.count(ty) == 0 {
            return ty.into();
        }
        if let TyKind::Tuple(ts) = self.cx.kind(of.ty) {
            let before = ts[..index as usize].iter();
            let at = before.map(|&t| self.count(t)).sum();
            let len = self.count(ty);
            let lives = of.lives.part(at, len);
            return Typed { ty, lives };
        }
        let TyKind::Adt(id, args) = self.cx.kind(of.ty) else {
            return self.fresh(ty);
        };
        if let Some(known) = self.fields.get(&(of, variant, index)) {
            return *known;
        }
        let declared = self.cx.sema.adt_lifetimes(id);
        let field = self.ok(declared).and_then(|d| {
            let fields = d.fields.get(variant as usize)?;
            fields.get(index as usize).cloned()
        });
        // What follows for its lifetimes from those of the type holds everywhere.
        let always = Cause {
            at: At::Everywhere,
            ..self.lives.cause
        };
        let outer = core::mem::replace(&mut self.lives.cause, always);
        let to = match field {
            Some(field) => {
                let lives = self.lives_of(of.lives).to_vec();
                let given = self.given_to_adt(id, &args, &lives);
                let field = self.instance(&field, &args, &given);
                self.seen_as(&field, ty)
            }
            None => self.fresh(ty),
        };
        self.lives.cause = outer;
        self.fields.insert((of, variant, index), to);
        to
    }

    /// `live` where the type check has found the type `ty`.
    pub(super) fn seen_as(&mut self, live: &Live, ty: Ty) -> Typed {
        if live.ty == ty {
            return self.typed(live);
        }
        let lives = self.lives_after(live.ty, &live.lives, ty);
        match lives.len() == self.count(ty) {
            true => Typed {
                ty,
                lives: self.keep(&lives),
            },
            false => {
                let given = self.typed(live);
                self.unknown(&[given], ty)
            }
        }
    }

    /// A result of the type `ty` for which nothing tells how it follows from the values `given`:
    /// each lifetime in it can be any of theirs.
    pub(in super::super) fn unknown(&mut self, given: &[Typed], ty: Ty) -> Typed {
        if self.count(ty) == 0 {
            return ty.into();
        }
        let lives: Vec<Life> = given
            .iter()
            .flat_map(|g| self.lives_of(g.lives).to_vec())
            .collect();
        let lives = self.mixed(&lives, ty);
        self.typed(&Live { ty, lives })
    }

    /// What the declaration type `t` is in the body.
    fn declared_as(&mut self, t: &LtTy, ty: Ty) -> Typed {
        let (args, given) = (Rc::clone(&self.own_args), self.own.clone());
        let live = self.instance(t, &args, &given);
        self.seen_as(&live, ty)
    }

    /// The types of the parameters of the function.
    pub(in super::super) fn types_of_params(&mut self, decl: &BodyDecl<'_>) -> Vec<Typed> {
        let types = decl.params.iter().enumerate();
        let types: Vec<(usize, Ty)> = types.map(|(i, _)| (i, self.param_ty(decl, i))).collect();
        let Some(of) = self.declared.clone() else {
            return types.into_iter().map(|(_, ty)| ty.into()).collect();
        };
        let mut out = Vec::with_capacity(types.len());
        for (i, ty) in types {
            out.push(match (of.inputs.get(i), of.variadic) {
                (Some(t), _) => self.declared_as(t, ty),
                (None, Some(list)) if self.count(ty) == 1 => {
                    let lives = [self.own.lifetimes[list as usize]];
                    let lives = self.keep(&lives);
                    Typed { ty, lives }
                }
                _ => self.fresh(ty),
            });
        }
        out
    }

    /// Notes which variables are parameters.
    pub(in super::super) fn name_parameters(&mut self, decl: &BodyDecl<'_>) {
        for p in decl.params {
            match p {
                FnParam::SelfParam { .. } => self.parameters.push(Some(LocalId(0))),
                FnParam::Typed { pat, .. } | FnParam::Variadic { pat, .. } => {
                    let id = self.out.bindings.get(&pat_key(pat)).copied();
                    self.parameters.push(id);
                }
            }
        }
    }

    /// The type that the check of the body has given the parameter `i`.
    fn param_ty(&mut self, decl: &BodyDecl<'_>, i: usize) -> Ty {
        match &decl.params[i] {
            FnParam::SelfParam { .. } => self.out.locals[0].ty,
            FnParam::Typed { pat, .. } | FnParam::Variadic { pat, .. } => {
                let ty = self.out.pats.get(&pat_key(pat)).copied();
                ty.unwrap_or(self.cx.sema.tys.error)
            }
        }
    }

    /// The type of what the body gives.
    pub(in super::super) fn result_of(&mut self, decl: &BodyDecl<'_>) -> Typed {
        let Some(of) = self.declared.clone() else {
            // The value of a constant in a type.
            return self.constant(decl.sig.ret);
        };
        let (args, given) = (Rc::clone(&self.own_args), self.own.clone());
        let live = self.instance(&of.output, &args, &given);
        let live = self.revealed(live);
        self.typed(&live)
    }

    /// The type of the static `id`, which is `ty` without lifetimes.
    pub(in super::super) fn of_static(&mut self, id: GlobalId, ty: Ty) -> Typed {
        if self.count_if_on(ty) == 0 {
            return ty.into();
        }
        let def = self.cx.sema.def_id(Def::Static(id));
        let of = self.cx.sema.def_lifetimes(def);
        match self.ok(of) {
            Some(of) => {
                let live = self.instance(&of.output, &[], &Given::default());
                self.seen_as(&live, ty)
            }
            None => self.constant(ty),
        }
    }

    pub(in super::super) fn count_if_on(&mut self, ty: Ty) -> usize {
        if self.is_on { self.count(ty) } else { 0 }
    }

    /// Enters the items of a block. The result is what [`Self::leave_items`] gets.
    pub(in super::super) fn enter_items(&mut self, b: &Block) -> Rc<super::super::defs::Scope> {
        let outer = Rc::clone(&self.scope);
        let mod_id = self.cx.sema.block_scope(outer.mod_id, b);
        if mod_id != outer.mod_id {
            self.scope = Rc::new(self.cx.sema.scope_in_block(&outer, mod_id));
        }
        outer
    }

    pub(in super::super) fn leave_items(&mut self, outer: Rc<super::super::defs::Scope>) {
        self.scope = outer;
    }

    /// The type `ty`, whose parts one after the other are `parts` or become them.
    pub(in super::super) fn joined(&mut self, ty: Ty, parts: &[Typed]) -> Typed {
        if self.count_if_on(ty) == 0 {
            return ty.into();
        }
        let lives: Vec<Life> = parts
            .iter()
            .flat_map(|p| self.lives_of(p.lives).to_vec())
            .collect();
        match lives.len() == self.count(ty) {
            true => Typed {
                ty,
                lives: self.keep(&lives),
            },
            false => self.unknown(parts, ty),
        }
    }

    /// The reference type `ty` to `target` with the lifetime of the reference `like`.
    pub(in super::super) fn reference_like(&mut self, like: Typed, ty: Ty, target: Typed) -> Typed {
        let Some(&life) = self.lives_of(like.lives).first() else {
            return self.fresh(ty);
        };
        let mut lives = alloc::vec![life];
        lives.extend_from_slice(self.lives_of(target.lives));
        self.typed(&Live { ty, lives })
    }

    /// The associated type of `args[0]` for the trait with the arguments `args[1..]`.
    pub(in super::super) fn projected_to(
        &mut self,
        (module, trait_name, name): Assoc,
        args: &[Typed],
    ) -> Typed {
        let Some(tid) = self.cx.sema.core_trait_id(module, trait_name) else {
            return self.cx.sema.tys.error.into();
        };
        let name = self.cx.sema.tys.symbol(name);
        let types: Args = args.iter().map(|a| Arg::Ty(a.ty)).collect();
        let ty = self.cx.sema.tys.mk(TyKind::Proj(tid, name, types));
        let lives: Vec<Life> = args
            .iter()
            .flat_map(|a| self.lives_of(a.lives).to_vec())
            .collect();
        let live = self.normalized(Live { ty, lives });
        self.typed(&live)
    }

    /// The same where the type check has found the type `ty`.
    pub(in super::super) fn projection(&mut self, of: Assoc, args: &[Typed], ty: Ty) -> Typed {
        if self.count_if_on(ty) == 0 {
            return ty.into();
        }
        let found = self.projected_to(of, args);
        let live = self.live(found);
        self.seen_as(&live, ty)
    }

    /// Demands that `args[0]` implements the trait with the arguments `args[1..]`.
    pub(in super::super) fn require(
        &mut self,
        (module, name): (&'static str, &'static str),
        args: &[Typed],
    ) {
        if let Some(trait_id) = self.cx.sema.core_trait_id(module, name) {
            let types = args.iter().map(|a| Arg::Ty(a.ty)).collect();
            let lives = args.iter().flat_map(|a| self.lives_of(a.lives).to_vec());
            let lives: Vec<Life> = lives.collect();
            let pred = Pred::Trait(TraitRef {
                trait_id,
                args: types,
            });
            self.prove(&super::bounds::Known { pred, lives });
        }
    }

    /// The struct of the library with the one argument `of`.
    pub(in super::super) fn wrapped(
        &mut self,
        (module, name): (&'static str, &'static str),
        of: Typed,
    ) -> Option<Typed> {
        let id = self.cx.sema.core_adt(module, name)?;
        let ty = self.cx.sema.tys.adt(id, alloc::vec![Arg::Ty(of.ty)]);
        Some(Typed { ty, ..of })
    }

    /// The types of what a call takes, and of what it gives, are well-formed. A bound does not
    /// demand that: it is one for those lifetimes for which its types are.
    fn call(&mut self, of: Option<Lifted>) -> Option<Call> {
        let of = of?;
        of.params.iter().for_each(|p| self.demand_well_formed(p));
        Some(Call {
            params: of.params.iter().map(|p| self.typed(p)).collect(),
            gives: of.gives,
        })
    }

    /// The result of a call that has got its arguments. The type check has found that it has
    /// the type `ty`.
    pub(in super::super) fn result_of_call(&mut self, gives: Gives, ty: Ty) -> Typed {
        let live = self.finish(gives);
        self.demand_well_formed(&live);
        self.seen_as(&live, ty)
    }

    /// Demands what every function relies on for the type of a parameter. What a value has
    /// borrowed is there as long as a reference to the value, for one.
    pub(in super::super) fn is_parameter_type(&mut self, of: Typed) {
        let live = self.live(of);
        self.demand_well_formed(&live);
    }

    /// Demands what a call demands of the types of its arguments.
    pub(in super::super) fn demand_of_call(&mut self, gives: Gives) {
        self.finish(gives);
    }

    /// The signature of the function that the call or the operator at `key` calls, for which the
    /// source writes the arguments `written`.
    pub(in super::super) fn signature_at(
        &mut self,
        key: Key,
        written: &GenericArgs,
    ) -> Option<Call> {
        let out = self.out;
        let callee = out.callees.get(&key)?;
        let ty = TyKind::FnDef(callee.def, Rc::clone(&callee.args));
        let ty = self.cx.sema.tys.mk(ty);
        let of = self.open_live(ty);
        let given = self.given_to_function(callee.def, &callee.args, &of.lives)?;
        // The caller has said that these demands hold everywhere.
        self.relate_own((callee.def, &callee.args), &given, written, false);
        let found = self.function(callee.def, &callee.args, given);
        self.call(found)
    }

    /// The signature of the called value `of`. A call that borrows it has the borrow `by`.
    pub(in super::super) fn signature_of(
        &mut self,
        of: Typed,
        by: Option<CallBy>,
        borrow: Typed,
    ) -> Option<Call> {
        let family = match by {
            Some(CallBy::Trait(family)) => family,
            Some(CallBy::Closure) => crate::rust::ast::Family::Async,
            None => crate::rust::ast::Family::Plain,
        };
        let live = self.live(of);
        let life = match self.cx.kind(borrow.ty) {
            TyKind::Ref(..) => self.lives_of(borrow.lives).first().copied(),
            // An async closure that has to be taken gives a future that owns what it needs.
            _ if matches!(by, Some(CallBy::Closure)) => Some(self.lives.open()),
            _ => None,
        };
        let called = life.map_or(CalledBy::Value, CalledBy::Borrow);
        let found = self.signature(&live, family, Asks::Call, called);
        self.call(found)
    }

    pub(in super::super) fn has_binder(&mut self, ty: Ty) -> bool {
        !self.shape(ty).binders.is_empty()
    }

    /// Up to [`Self::end_trial`], what is demanded only tells something about closures.
    pub(in super::super) fn begin_trial(&mut self) -> Trial {
        Trial {
            flows: self.lives.flows.len(),
            choices: self.lives.choices.len(),
            early: self.early.len(),
            done: core::mem::take(&mut self.done),
        }
    }

    pub(in super::super) fn end_trial(&mut self, trial: Trial) {
        self.lives.flows.truncate(trial.flows);
        self.lives.choices.truncate(trial.choices);
        self.early.truncate(trial.early);
        self.done = trial.done;
    }

    /// The next demands are those of a signature, for lifetimes that only one call has.
    pub(in super::super) fn arise_everywhere(&mut self, span: Span) {
        self.done = Done::default();
        self.lives.cause = Cause::always(span);
    }

    /// The next demands arise at `point`, if something leads there.
    pub(in super::super) fn arise(&mut self, point: Option<Point>, span: Span, why: Why) {
        let at = point.map_or(At::Nowhere, |p| At::Point(p.0));
        if self.lives.cause.at != at {
            self.done = Done::default();
        }
        self.lives.cause = Cause { at, span, why };
    }
}
