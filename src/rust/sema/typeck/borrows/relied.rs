//! What a generic item concludes from what its type parameters outlive.
//!
//! "`T: 'a` means that all lifetime parameters of `T` outlive `'a`" (Reference,
//! `bound.lifetime.outlive-type`), so an item with that bound takes `<T as Trait>::A: 'a` for
//! granted. But the types of closures, futures, and function items name lifetimes that they do not
//! have to outlive themselves, those of what a call gives, and an associated type can have these.
//! So whoever uses the item with such a type has to show what the item concludes. Generic code
//! passes that on: it concludes the same about its own parameters.
//!
//! To find that, the body is checked again. Each type parameter and associated type of one then
//! has a lifetime that all in it outlive, whatever it is, and nothing is known of these. What the
//! check demands of them is what the item concludes.

use alloc::rc::Rc;
use alloc::vec::Vec;

use crate::hash::HashMap;

use super::super::body::{BodyDecl, BodyTypes};
use super::super::declared::{DefLifetimes, ImplId, ImplLifetimes};
use super::super::defs::{Def, DefId, Res, Scope};
use super::super::flow::Typed;
use super::super::implied::Longest;
use super::super::lifetimes::{Lt, LtPred, LtTy};
use super::super::positions::{Part, Variance};
use super::super::select::{Answer, Cx, Selection};
use super::super::ty::*;
use super::Borrows;
use super::bounds::{Fact, Given, Known};
use super::choose::Reason;
use super::items::Blame;
use super::lives::{Life, Live, Origin};
use super::outlives::Declared;
use super::solve::is_told;
use crate::rust::ast::{ItemKind, TraitItem};
use crate::rust::sema::{Sema, TraitId};
use crate::rust::span::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shorter {
    Lifetime(Lt),
    /// Each lifetime that this type parameter outlives.
    Under(u32),
}

/// A type parameter of an item, or an associated type of one, of which the item concludes that it
/// outlives something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Subject {
    ty: LtTy,
    /// Whether all lifetimes in the type do, also those that it does not have to outlive itself.
    is_all: bool,
}

/// The type `of` outlives another lifetime.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Conclusion {
    of: Subject,
    shorter: Shorter,
    /// Whether what is around the item tells that the parameters in `of` do. Else that is for who
    /// calls the function, such as `boxed(self) where Self: 'static`.
    is_around: bool,
}

type Conclusions = Rc<[Conclusion]>;

impl Conclusion {
    /// The conclusion of an associated type of an impl that has as many lifetime and type
    /// parameters itself as `own` tells. For a parameter of the type, whoever uses the impl does
    /// not have a lifetime: any that the type parameter outlives can be meant.
    /// TODO: an associated type can also conclude something about its own type parameters.
    fn of_impl(self, own: (usize, usize), tys: &TyTable) -> Option<Self> {
        let is_own = |lt: &Lt| matches!(lt, Lt::Param(i) if *i as usize >= own.0);
        let mut params = Vec::new();
        tys.params_of(self.of.ty.ty, &mut params);
        let first = *params.first()?;
        if params.iter().any(|p| *p as usize >= own.1) || self.of.ty.lts.iter().any(is_own) {
            return None;
        }
        let shorter = match self.shorter {
            Shorter::Lifetime(lt) if is_own(&lt) => Shorter::Under(first),
            shorter => shorter,
        };
        Some(Self {
            shorter,
            is_around: true,
            ..self
        })
    }
}

/// How a type has to outlive something.
#[derive(Clone, Copy)]
struct Demand<'s> {
    /// Whether all in it does.
    is_all: bool,
    passed_on: PassedOn,
    /// What is the same as one of these does not have to.
    stated: &'s [Longest<Life>],
}

/// Which parts that depend on type parameters are for who uses the item. A check for what the item
/// concludes notes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PassedOn {
    None,
    /// Those that the type has to outlive itself, of which another check has found that.
    Checked,
    All,
}

/// Whether a type names lifetimes that it does not have to outlive itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum More {
    No,
    /// Only what a type parameter stands for can. Bounds can tell what that gives.
    OfParameter,
    /// It has a closure, a coroutine, a function item, or an `impl Trait` type that does.
    Own,
}

/// The state of a check for what an item concludes.
pub(super) struct Relied {
    /// The types with a lifetime that stands for what outlives something in them. The type
    /// parameters come first, each once and then each with `is_all`.
    known: Vec<(Subject, Life)>,
    /// Types that the check has met and that have no lifetime yet.
    new: Vec<Subject>,
    found: Vec<(u32, Life)>,
    /// What the declarations around the item tell, as `outlived` of [`Borrows`].
    around: HashMap<Life, Vec<Life>>,
}

/// What the items of an impl conclude by what the impl declares, and what those do that it takes
/// from the trait by what the trait declares.
#[derive(Debug, Default)]
struct OfImpl {
    own: Vec<Conclusions>,
    of_trait: Vec<Conclusions>,
}

/// Whose conclusions these are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Source {
    /// Of the item. For a function that a trait declares, whatever an impl can conclude.
    Item(DefId),
    /// Of the body that the trait itself has for the item.
    Default(DefId),
    /// Of the trait impl with this number, for all that its trait demands of it.
    Impl(usize),
}

/// The search for the conclusions of an item, which needs those of the items that it uses. These
/// can use each other, so all begin with none, and each is looked at again when one that it uses
/// has more.
#[derive(Default)]
pub(super) struct Search {
    found: HashMap<Source, Conclusions>,
    users: HashMap<Source, Vec<Source>>,
    open: Vec<Source>,
    /// The one that is being looked at.
    current: Option<Source>,
}

#[derive(Default)]
pub(in super::super) struct ReliedTable {
    known: HashMap<Source, Conclusions>,
    impls: HashMap<usize, Rc<OfImpl>>,
    search: Option<Search>,
}

impl ReliedTable {
    /// Something else than the search needs all that items conclude, up to [`Self::resume`].
    pub(super) fn pause(&mut self) -> Option<Search> {
        self.search.take()
    }

    pub(super) fn resume(&mut self, search: Option<Search>) {
        self.search = search;
    }
}

/// How many associated types have a lifetime of their own. For more of them, the type parameters
/// have to do.
const MAX_TYPES: usize = 64;

/// What the item with the body `decl` concludes.
fn find(cx: &mut Cx<'_>, out: &BodyTypes, decl: &BodyDecl<'_>) -> Res<Conclusions> {
    let mut types = Vec::new();
    let borrows = Borrows::with_lifetimes(cx, out, decl, Some(&types))?;
    if !borrows.can_conclude() {
        return Ok(Conclusions::default());
    }
    loop {
        let found = super::follow(cx, out, decl, Some(&types), |flow, mut borrows| {
            borrows.check_hidden();
            let new = borrows.new_subjects();
            if !new.is_empty() {
                return Err(new);
            }
            let _ = borrows.solve(flow, 0..flow.nodes.len() as u32);
            Ok(borrows.conclusions().into())
        })?;
        match found {
            Ok(found) => return Ok(found),
            Err(new) => types.extend(new),
        }
    }
}

impl Borrows<'_, '_> {
    /// Whether something is known that a type parameter outlives. Without that, there is nothing
    /// to conclude.
    fn can_conclude(&self) -> bool {
        let outlives = |life: &Life| self.outlived.get(life).is_some_and(|of| !of.is_empty());
        self.types.iter().any(outlives)
    }

    /// Begins a check for what the item concludes, also about the associated types `types`.
    pub(super) fn begin_relied(&mut self, types: &[Subject]) {
        let args = Rc::clone(&self.own_args);
        let params = [false, true]
            .into_iter()
            .flat_map(|is_all| args.iter().map(move |arg| (arg, is_all)));
        let params = params.map(|(arg, is_all)| {
            // A constant has no lifetimes.
            let ty = arg.ty().unwrap_or(self.cx.sema.tys.unit);
            let lts = Rc::new([]);
            let ty = LtTy { ty, lts };
            Subject { ty, is_all }
        });
        let all: Vec<Subject> = params.chain(types.iter().cloned()).collect();
        let all = (0..).zip(all);
        let known = all.map(|(i, t)| (t, self.lives.add(Origin::OfArgument(i))));
        let known = known.collect();
        self.universal = self.lives.origins.len() as u32;
        self.relied = Some(Relied {
            known,
            new: Vec::new(),
            found: Vec::new(),
            around: HashMap::default(),
        });
    }

    /// What the declarations around the item tell of its parameters, which are the same ones
    /// there.
    fn known_around(&mut self) -> HashMap<Life, Vec<Life>> {
        let (Some(def), Some(declared)) = (self.def, self.declared.clone()) else {
            return HashMap::default();
        };
        let types = BodyTypes::default();
        let scope = Rc::clone(&self.scope);
        let mut around = Borrows::new(self.cx, &types, Some(def), &scope);
        around.is_on = true;
        around.add_params(declared.params.len());
        let (args, given) = (Rc::clone(&around.own_args), around.own.clone());
        around.assume_demands(&declared.demands.around(), &args, &given);
        let of = around.cx.sema.def(def);
        let known = around.assume_header_around(of);
        around.ok(known);
        around.outlived
    }

    /// The declarations do not tell that `longer` outlives `shorter`. Notes that if the check is
    /// for what the item concludes. The other check reports what is an error.
    pub(super) fn is_concluded(&mut self, longer: Life, shorter: Life) -> bool {
        if self.relied.is_none() {
            return false;
        }
        if let Origin::OfArgument(i) = self.lives.origins[longer.index()] {
            // Whoever uses the item has to show what it declares.
            let own = self.types.get(i as usize);
            if !own.is_some_and(|own| self.is_known(*own, shorter))
                && let Some(relied) = &mut self.relied
            {
                relied.found.push((i, shorter));
            }
        }
        true
    }

    fn new_subjects(&mut self) -> Vec<Subject> {
        let relied = self.relied.as_mut();
        relied.map_or_else(Vec::new, |r| core::mem::take(&mut r.new))
    }

    fn conclusions(&mut self) -> Vec<Conclusion> {
        let Some(mut relied) = self.relied.take() else {
            return Vec::new();
        };
        relied.found.sort_unstable();
        relied.found.dedup();
        if !relied.found.is_empty() {
            relied.around = self.known_around();
        }
        let outer = self.outer();
        let mut out: Vec<Conclusion> = Vec::new();
        for &(i, life) in &relied.found {
            let shorter = match self.lives.origins[life.index()] {
                Origin::OfType(i) => Shorter::Under(i),
                // The others are of `impl Trait` types, whose bounds say what is in them.
                _ => match self.lt_of(life) {
                    Some(lt) => Shorter::Lifetime(lt),
                    None => continue,
                },
            };
            let of = relied.known[i as usize].0.clone();
            // What outlives `'static`, which comes first, outlives every other one.
            let is_all = |c: &Conclusion| c.of == of && c.shorter == Shorter::Lifetime(Lt::Static);
            if out.iter().any(is_all) {
                continue;
            }
            let mut params = Vec::new();
            self.cx.sema.tys.params_of(of.ty.ty, &mut params);
            let types = params.iter().map(|p| self.types[*p as usize]);
            let lifetimes = of.ty.lts.iter().filter_map(|lt| match lt {
                Lt::Param(i) => Some(self.own.lifetimes[*i as usize]),
                _ => None,
            });
            let all: Vec<Life> = types.chain(lifetimes).collect();
            let is_told = |l: &Life| is_told(&relied.around, *l, life);
            let is_around = !all.iter().chain([&life]).any(|l| self.is_own(*l, outer))
                && all.iter().all(is_told);
            out.push(Conclusion {
                of,
                shorter,
                is_around,
            });
        }
        out
    }

    /// How many lifetime and type parameters are those of what is around the item.
    fn outer(&mut self) -> (usize, usize) {
        let lifetimes = self.declared.as_ref().map_or(0, |of| of.parent);
        let info = self.def.map(|def| self.cx.sema.def_info(def));
        let info = info.and_then(|info| self.ok(info));
        (lifetimes, info.map_or(0, |info| info.generics.parent))
    }

    /// Whether it belongs to a parameter of the item itself.
    fn is_own(&self, life: Life, (lifetimes, types): (usize, usize)) -> bool {
        self.own.lifetimes[lifetimes..].contains(&life) || self.types[types..].contains(&life)
    }

    /// The lifetime in the declaration that the lifetime is.
    fn lt_of(&self, life: Life) -> Option<Lt> {
        match self.lives.origins[life.index()] {
            Origin::Static => Some(Lt::Static),
            Origin::Param(i) => Some(Lt::Param(i)),
            _ => None,
        }
    }

    /// What an impl of a trait can conclude in a function that the trait declares, for who does
    /// not know the impl: whatever the function itself tells of the type parameters.
    fn possible(&mut self) -> Vec<Conclusion> {
        let ends = core::iter::once(Life::STATIC).chain(self.own.lifetimes.iter().copied());
        let ends: Vec<Life> = ends.collect();
        let (around, outer) = (self.known_around(), self.outer());
        let mut found = Vec::new();
        for (i, of) in self.types.iter().enumerate() {
            let own = |end: &&Life| {
                let is_own = self.is_own(*of, outer) || self.is_own(**end, outer);
                self.is_known(*of, **end) && (is_own || !is_told(&around, *of, **end))
            };
            let all = (self.types.len() + i) as u32;
            found.extend(ends.iter().filter(own).map(|end| (all, *end)));
        }
        self.begin_relied(&[]);
        if let Some(relied) = &mut self.relied {
            relied.found = found;
        }
        self.conclusions()
    }

    /// The lifetime that stands for the type parameter, or for all in it.
    fn life_of(&self, param: u32, is_all: bool) -> Life {
        let i = param as usize;
        let at = if is_all { self.types.len() + i } else { i };
        let known = self.relied.as_ref().map(|r| r.known[at].1);
        known.unwrap_or(self.types[i])
    }

    /// The lifetime that stands for the type parameter where something else depends on it.
    pub(super) fn all_of(&self, param: u32) -> Life {
        self.life_of(param, true)
    }

    /// The lifetime that all in the associated type or `impl Trait` type outlive, if the check is
    /// for what the item concludes: the type can have more than all on which it depends. None if
    /// it is not known yet, or if the type cannot be named outside of the body.
    pub(super) fn relied_life(&mut self, live: &Live, is_all: bool) -> Option<Life> {
        if self.relied.is_none() || !self.cx.sema.tys.has(live.ty, HAS_PARAM) {
            return None;
        }
        let lts = live.lives.iter().map(|l| match l.in_binder() {
            Some((depth, index)) => Some(Lt::Bound { depth, index }),
            None => self.lt_of(*l),
        });
        let lts: Rc<[Lt]> = lts.collect::<Option<Vec<Lt>>>()?.into();
        let ty = LtTy { ty: live.ty, lts };
        let of = Subject { ty, is_all };
        let relied = self.relied.as_mut()?;
        let known = relied.known.iter().find(|(t, _)| *t == of);
        let known = known.map(|(_, life)| *life);
        if known.is_none() && !relied.new.contains(&of) && relied.known.len() < MAX_TYPES {
            relied.new.push(of);
        }
        known
    }

    /// Whether the type names a lifetime that it does not have to outlive itself.
    fn more_in(&mut self, ty: Ty) -> More {
        let has_params = self.cx.sema.tys.has(ty, HAS_PARAM);
        if !has_params && self.count(ty) == 0 {
            return More::No;
        }
        if let Some(known) = self.more.get(&ty) {
            return *known;
        }
        let mut found = match self.cx.kind(ty) {
            TyKind::Param(..) if self.relied.is_some() => More::OfParameter,
            TyKind::Param(p, _) if self.is_stated(p) => More::OfParameter,
            TyKind::Proj(..) if self.count(ty) != 0 => More::OfParameter,
            TyKind::Opaque(def, i, _) if self.states_more(def, i) => More::Own,
            TyKind::FnDef(def, _) => {
                let of = self.cx.sema.def_lifetimes(def);
                match self.ok(of).is_some_and(|of| of.is_late.contains(&false)) {
                    true => More::Own,
                    false => More::No,
                }
            }
            _ => More::No,
        };
        let parts = self.cx.sema.parts(ty);
        for part in self.ok(parts).unwrap_or_default() {
            let more = match part {
                Part::Type(ty, _) => self.more_in(ty),
                Part::Result(ty) if self.cx.sema.tys.has(ty, HAS_PARAM) => More::Own,
                Part::Result(ty) if self.count(ty) != 0 => More::Own,
                _ => More::No,
            };
            found = found.max(more);
        }
        self.more.insert(ty, found);
        found
    }

    /// Whether the bounds of the `impl Trait` type state a type with lifetimes for something that
    /// it gives. All else in it outlives what they say that the type does, see
    /// [`Self::check_all_hidden`].
    fn states_more(&mut self, def: DefId, i: u32) -> bool {
        let of = self.cx.sema.def_lifetimes(def);
        let Some(of) = self.ok(of) else {
            return true;
        };
        let stated = of.opaques[i as usize].demands.preds.iter();
        let mut stated = stated.filter_map(|p| p.pred.stated());
        stated.any(|ty| self.count(ty) != 0 || self.cx.sema.tys.has(ty, HAS_PARAM | HAS_PROJ))
    }

    /// The types that these bounds state for what something gives, such as the result of a call.
    fn stated_types(&mut self, preds: &[LtPred], args: &[Arg], given: &Given) -> Vec<Live> {
        let mut out = Vec::new();
        for p in preds.iter().filter(|p| p.pred.stated().is_some()) {
            let goal = self.goal(p, args, given);
            let stated = self.types_in(&goal.pred, &goal.lives).pop();
            out.extend(stated.map(|live| self.normalized(live)));
        }
        out
    }

    /// Who uses an `impl Trait` type goes by its bounds. So all in `hidden`, which the one with the
    /// number `i` stands for, outlives what they say that the type does, except for what they state
    /// that it gives.
    pub(super) fn check_all_hidden(&mut self, i: usize, of: &DefLifetimes, hidden: &Live) {
        let (Some(def), more) = (self.def, self.more_in(hidden.ty)) else {
            return;
        };
        if more == More::No {
            return;
        }
        let (args, given) = (Rc::clone(&self.own_args), self.own.clone());
        let mut stated = self.stated_types(&of.opaques[i].demands.preds, &args, &given);
        for ty in stated.clone() {
            // A bound can have another such type of the function.
            stated.push(self.revealed(ty));
        }
        let stated: Vec<_> = stated.iter().flat_map(|ty| self.all_parts_of(ty)).collect();
        let kind = TyKind::Opaque(def, i as u32, args);
        let own = Live {
            ty: self.cx.sema.tys.mk(kind),
            lives: given.all().collect(),
        };
        for Declared { bound, .. } in self.declared_bounds(&own) {
            let how = Demand {
                is_all: true,
                passed_on: match more {
                    More::Own => PassedOn::Checked,
                    _ => PassedOn::All,
                },
                stated: &stated,
            };
            self.show(hidden, bound, how);
        }
    }

    /// Whether a bound tells what something that the type parameter gives is.
    fn is_stated(&mut self, param: u32) -> bool {
        let env = Rc::clone(&self.env);
        env.iter().any(|fact| {
            let of = match &fact.bound.pred {
                Pred::Proj(of, _) => *of,
                Pred::Fn(f) => f.callee,
                Pred::Trait(_) => return false,
            };
            let Some(ty) = fact.bound.pred.stated() else {
                return false;
            };
            let mut params = Vec::new();
            self.cx.sema.tys.params_of(of, &mut params);
            params.contains(&param)
                && (self.count(ty) != 0 || self.cx.sema.tys.has(ty, HAS_PARAM | HAS_PROJ))
        })
    }

    pub(super) fn have_more(&mut self, args: &[Arg]) -> bool {
        let mut types = args.iter().filter_map(Arg::ty);
        types.any(|ty| self.more_in(ty) != More::No)
    }

    /// All parts of the type, see [`Sema::all_parts`].
    fn all_parts_of(&mut self, live: &Live) -> Vec<Longest<Life>> {
        let (mut parts, sema) = (Vec::new(), &mut self.cx.sema);
        let found = sema.all_parts(live.ty, &live.lives, &mut |part| parts.push(part));
        self.ok(found);
        parts
    }

    /// The type outlives `shorter`.
    fn show(&mut self, live: &Live, shorter: Life, how: Demand<'_>) {
        let Demand {
            is_all,
            passed_on,
            stated,
        } = how;
        let checked = self.parts_that_outlive(live);
        let parts = match is_all {
            true => self.all_parts_of(live),
            false => checked.clone(),
        };
        for part in parts {
            let is_left = self.relied.is_none()
                && match passed_on {
                    PassedOn::None => false,
                    PassedOn::Checked => checked.contains(&part),
                    PassedOn::All => true,
                };
            match part {
                _ if stated.contains(&part) => {}
                Longest::Param(_) if is_left => {}
                Longest::Alias(ty, ..) if is_left && self.cx.sema.tys.has(ty, HAS_PARAM) => {}
                Longest::Param(p) => self.outlives(self.life_of(p, is_all), shorter),
                Longest::Lifetime(l) if !stated.is_empty() => {
                    let same = stated.iter().filter_map(|s| match s {
                        Longest::Lifetime(s) => Some(alloc::vec![(l, *s), (*s, l)]),
                        _ => None,
                    });
                    let ways = core::iter::once(alloc::vec![(l, shorter)]).chain(same);
                    self.lives.one_of(None, ways.collect());
                }
                Longest::Alias(ty, lives, 0) if is_all => {
                    let same = stated.iter().filter_map(|s| match s {
                        Longest::Alias(of, s, 0) if *of == ty => Some(s.iter().zip(&lives)),
                        _ => None,
                    });
                    let same = same.map(|pairs| pairs.flat_map(|(a, b)| [(*a, *b), (*b, *a)]));
                    let mut ways: Vec<Reason> = same.map(Iterator::collect).collect();
                    let live = Live { ty, lives };
                    if ways.is_empty() {
                        self.show_all_of_alias(live, shorter, how);
                    } else {
                        ways.splice(..0, self.ways_of_arguments(&live, shorter, &[]).drain(..1));
                        self.lives.one_of(None, ways);
                    }
                }
                _ => self.part_outlives(part, shorter),
            }
        }
    }

    /// All in an associated type or an `impl Trait` type outlives `shorter`.
    fn show_all_of_alias(&mut self, live: Live, shorter: Life, how: Demand<'_>) {
        if let Some(life) = self.relied_life(&live, true) {
            return self.outlives(life, shorter);
        }
        if let TyKind::Opaque(def, i, args) = self.cx.kind(live.ty) {
            let of = self.cx.sema.def_lifetimes(def);
            let Some(of) = self.ok(of) else {
                return;
            };
            let given = self.given_to_opaque(&of, &args, &live.lives);
            let preds = &of.opaques[i as usize].demands.preds;
            for stated in self.stated_types(preds, &args, &given) {
                self.show(&stated, shorter, how);
            }
            return self.type_outlives(&live, shorter);
        }
        // What the bounds of an associated type say is not about all in it.
        let ways = self.ways_of_arguments(&live, shorter, &[]);
        for (longer, shorter) in ways.into_iter().next().unwrap_or_default() {
            self.outlives(longer, shorter);
        }
    }

    /// Demands those that are `is_around`, or the others.
    fn demand_conclusions(
        &mut self,
        of: &Conclusions,
        is_around: bool,
        (args, given): (&[Arg], &Given),
    ) {
        for c in of.iter().filter(|c| c.is_around == is_around) {
            let live = self.instance(&c.of.ty, args, given);
            let mut params = Vec::new();
            self.cx.sema.tys.params_of(c.of.ty.ty, &mut params);
            let of_params = params.iter().filter_map(|p| args[*p as usize].ty());
            let of_params: Vec<Ty> = of_params.collect();
            let mut more = of_params.into_iter().map(|ty| self.more_in(ty));
            let how = Demand {
                is_all: c.of.is_all,
                passed_on: match more.all(|more| more != More::Own) {
                    true => PassedOn::All,
                    false => PassedOn::None,
                },
                stated: &[],
            };
            match c.shorter {
                Shorter::Lifetime(lt) => {
                    let shorter = self.lives.of_parameter(lt, &given.lifetimes);
                    self.show(&live, shorter, how);
                }
                Shorter::Under(p) => self.for_each_lifetime(|b| {
                    let any = b.lives.any();
                    b.give_param(p, any, args, given);
                    b.show(&live, any, how);
                }),
            }
        }
    }

    /// The operator of the trait calls its function, which takes a reference to `args[0]` with the
    /// lifetime `life` and gives one.
    pub(in super::super) fn demand_relied_of_operator(
        &mut self,
        (module, name): (&'static str, &'static str),
        args: &[Typed],
        life: Life,
    ) {
        let types: Vec<Arg> = args.iter().map(|a| Arg::Ty(a.ty)).collect();
        if !self.have_more(&types) {
            return;
        }
        let Some(tid) = self.cx.sema.core_trait_id(module, name) else {
            return;
        };
        let lives = args.iter().map(|a| self.lives_of(a.lives).to_vec());
        let given = Given {
            lifetimes: alloc::vec![life],
            args: lives.collect(),
        };
        for k in self.cx.sema.functions_of(tid) {
            let def = self.cx.sema.def_id(Def::Trait(tid, k));
            self.demand_relied(def, &types, &given);
        }
    }

    /// The same for whoever calls the functions of these traits for an object with the bound
    /// `life`, which does not tell the type of the value that is in it.
    pub(super) fn demand_relied_of_object(&mut self, value: Ty, bounds: Vec<Known>, life: Life) {
        if self.more_in(value) == More::No {
            return;
        }
        let bounds = bounds.into_iter().map(|bound| Fact {
            bound,
            needs: Rc::default(),
        });
        for of in self.with_supertraits(bounds.collect()) {
            let Pred::Trait(tr) = &of.bound.pred else {
                continue;
            };
            let given = self.given_to_projection(tr.trait_id, &tr.args, &of.bound.lives);
            for k in self.cx.sema.functions_of(tr.trait_id) {
                let is_called = self.cx.sema.is_dispatchable(tr.trait_id, k);
                if self.ok(is_called) != Some(true) {
                    continue;
                }
                let def = self.cx.sema.def_id(Def::Trait(tr.trait_id, k));
                let declared = self.cx.sema.def_lifetimes(def);
                let Some(declared) = self.ok(declared) else {
                    continue;
                };
                let (mut longest, mut given) = (given.clone(), given.clone());
                for _ in given.lifetimes.len()..declared.params.len() {
                    longest.lifetimes.push(life);
                    given.lifetimes.push(self.lives.open());
                }
                let of = (&*declared, &*tr.args);
                self.is_used_as((of, &longest), (of, &given));
                self.demand_relied(def, &tr.args, &given);
            }
        }
    }

    /// Runs `f`, which makes lifetimes that stand for all.
    fn for_each_lifetime(&mut self, f: impl FnOnce(&mut Self)) {
        self.lives.enter();
        let outer = (self.aliases.len(), self.premises.len());
        f(self);
        self.aliases.truncate(outer.0);
        self.premises.truncate(outer.1);
        self.lives.leave();
    }

    /// Within the proof at hand, the argument for the type parameter outlives `shorter`.
    fn give_param(&mut self, param: u32, shorter: Life, args: &[Arg], given: &Given) {
        let i = param as usize;
        if let Some(ty) = args[i].ty() {
            let lives = given.args[i].clone();
            for part in self.parts_that_outlive(&Live { ty, lives }) {
                self.give_part(part, shorter);
            }
        }
    }

    /// Demands what the item `def` concludes for the arguments `args`.
    pub(super) fn demand_relied(&mut self, def: DefId, args: &[Arg], given: &Given) {
        if !self.have_more(args) {
            return;
        }
        match self.cx.sema.def(def) {
            Def::Trait(tid, _) => self.demand_relied_of_method(def, tid, (args, given)),
            // Whoever has a value of the type can drop it.
            Def::Ctor(id, _) => {
                let of = self.cx.sema.def_lifetimes(def);
                if let Some(of) = self.ok(of) {
                    let live = self.instance(&of.output, args, given);
                    self.demand_relied_of_drop(id, &live, args);
                }
            }
            _ => {
                let of = self.cx.sema.relied_on(Source::Item(def));
                self.demand_conclusions(&of, true, (args, given));
                self.demand_conclusions(&of, false, (args, given));
            }
        }
    }

    /// The same for a function of the trait `tid`. That the type has the trait demands what the
    /// impl tells, and a call demands what the function itself does.
    fn demand_relied_of_method(
        &mut self,
        def: DefId,
        tid: TraitId,
        (args, given): (&[Arg], &Given),
    ) {
        let of = self.cx.sema.def_lifetimes(def);
        let Some(of) = self.ok(of) else {
            return;
        };
        let is_it = |p: &&LtPred| matches!(&p.pred, Pred::Trait(tr) if tr.trait_id == tid);
        let bound = of.demands.preds.iter().find(is_it);
        let goal = bound.map(|p| self.goal(p, args, given));
        let selected = goal.as_ref().and_then(|goal| match &goal.pred {
            Pred::Trait(tr) => self.cx.probe(|cx| match cx.select(tr, 0) {
                Answer::Yes(selected) => Some((selected, tr.clone())),
                _ => None,
            }),
            _ => None,
        });
        let (i, tr, lives) = match (selected, &goal) {
            (Some((Selection::Impl(i), tr)), Some(goal)) => (i, tr, &goal.lives),
            // No code of a program answers the call.
            (Some((Selection::Builtin(_), _)), _) => return,
            _ => {
                let of = self.cx.sema.relied_on(Source::Item(def));
                return self.demand_conclusions(&of, false, (args, given));
            }
        };
        let Some(own) = self.cx.sema.item_in_impl(i, def) else {
            let of = self.cx.sema.relied_on(Source::Default(def));
            return self.demand_conclusions(&of, false, (args, given));
        };
        let conclusions = self.cx.sema.relied_on(Source::Item(own));
        if conclusions.iter().all(|c| c.is_around) {
            return;
        }
        let outer = tr.args.len();
        let Some((mut own_args, mut own_given)) = self.by_impl(i, &tr, lives) else {
            return;
        };
        own_args.extend_from_slice(&args[outer..]);
        own_given.args.extend_from_slice(&given.args[outer..]);
        let own = self.cx.sema.def_lifetimes(own);
        let Some(own) = self.ok(own) else {
            return;
        };
        // The signature tells which lifetimes the function of the impl has in this call.
        let count = own.params.len() - own.parent;
        own_given
            .lifetimes
            .extend((0..count).map(|_| self.lives.open()));
        self.is_used_as(((&of, args), given), ((&own, &own_args), &own_given));
        self.demand_conclusions(&conclusions, false, (&own_args, &own_given));
    }

    /// A call of the function `like` is one of the function `of`: that gets the arguments, and what
    /// it gives is the result.
    fn is_used_as(
        &mut self,
        ((like, like_args), like_given): ((&DefLifetimes, &[Arg]), &Given),
        ((of, args), given): ((&DefLifetimes, &[Arg]), &Given),
    ) {
        let inputs = like.inputs.iter().zip(&of.inputs);
        let inputs = inputs.map(|(a, b)| (Variance::Covariant, a, b));
        let output = (Variance::Contravariant, &like.output, &of.output);
        for (place, like, of) in inputs.chain([output]) {
            let like = self.instance(like, like_args, like_given);
            let of = self.instance(of, args, given);
            if like.ty.is(of.ty) {
                self.flow_at(place, of.ty, &like.lives, &of.lives);
            }
        }
    }

    /// The same for the items of the trait impl `i`, which is for `tr` with the lifetimes `lives`.
    pub(super) fn demand_relied_of_impl(
        &mut self,
        (i, args, given): (usize, &[Arg], &Given),
        (tr, lives): (&TraitRef, &[Life]),
    ) {
        if !self.have_more(args) {
            return;
        }
        let of = self.cx.sema.relied_on_by_impl(i);
        for of in &of.own {
            self.demand_conclusions(of, true, (args, given));
        }
        if !of.of_trait.is_empty() {
            let given = self.given_to_projection(tr.trait_id, &tr.args, lives);
            for of in &of.of_trait {
                self.demand_conclusions(of, true, (&tr.args, &given));
            }
        }
    }

    /// The same for the destructor of the struct, enum, or union `id`.
    pub(super) fn demand_relied_of_drop(&mut self, id: AdtId, live: &Live, args: &[Arg]) {
        let Some(trait_id) = self.cx.lang.drop.filter(|_| self.have_more(args)) else {
            return;
        };
        let Some(i) = self.cx.sema.destructor_of(id) else {
            return;
        };
        let (args, lives): (Args, _) = (Rc::new([Arg::Ty(live.ty)]), &live.lives);
        let tr = TraitRef { trait_id, args };
        if let Some((args, given)) = self.by_impl(i, &tr, lives) {
            self.demand_relied_of_impl((i, &args, &given), (&tr, lives));
        }
    }
}

impl Sema {
    /// What an item concludes from what its type parameters outlive. What is being looked at can
    /// use the item: then it is what is known so far.
    fn relied_on(&mut self, of: Source) -> Conclusions {
        if let Some(known) = self.defs.relied.known.get(&of) {
            return Rc::clone(known);
        }
        if let Some(search) = &mut self.defs.relied.search {
            let user = search.current.expect("something is being looked at");
            let is_new = !search.found.contains_key(&of) && !search.users.contains_key(&of);
            if is_new && user != of {
                search.open.push(of);
            }
            let users = search.users.entry(of).or_default();
            if !users.contains(&user) {
                users.push(user);
            }
            return search.found.get(&of).cloned().unwrap_or_default();
        }
        self.defs.relied.search = Some(Search {
            open: alloc::vec![of],
            ..Search::default()
        });
        while let Some(at) = self.next_to_search() {
            let found = self.find_relied(at).unwrap_or_default();
            let search = self.search();
            let before = search.found.insert(at, Rc::clone(&found));
            if before.unwrap_or_default() != found {
                let users = search.users.get(&at).into_iter().flatten();
                let users = users.filter(|user| !search.open.contains(user));
                let users: Vec<Source> = users.copied().collect();
                search.open.extend(users);
            }
        }
        let search = self.defs.relied.pause();
        let found = search.map(|s| s.found).unwrap_or_default();
        self.defs.relied.known.extend(found);
        Rc::clone(&self.defs.relied.known[&of])
    }

    fn search(&mut self) -> &mut Search {
        let search = self.defs.relied.search.as_mut();
        search.expect("each check of a body puts it back")
    }

    fn next_to_search(&mut self) -> Option<Source> {
        let search = self.search();
        search.current = search.open.pop();
        search.current
    }

    fn find_relied(&mut self, of: Source) -> Res<Conclusions> {
        match of {
            Source::Item(def) if matches!(self.def(def), Def::Trait(..)) => {
                self.possible_in_impls(def)
            }
            Source::Item(def) | Source::Default(def) => self.relied_on_in_body(def),
            Source::Impl(i) => self.relied_on_in_impl(i),
        }
    }

    fn possible_in_impls(&mut self, def: DefId) -> Res<Conclusions> {
        let info = self.def_info(def)?;
        let mut cx = Cx::new(self, &info.preds);
        let types = BodyTypes::default();
        let mut borrows = Borrows::new(&mut cx, &types, Some(def), &info.scope);
        borrows.is_on = true;
        let declared = borrows.cx.sema.def_lifetimes(def)?;
        borrows.add_params(declared.params.len());
        borrows.assume_declared(def, &declared)?;
        borrows.declared = Some(declared);
        Ok(borrows.possible().into())
    }

    fn relied_on_in_body(&mut self, def: DefId) -> Res<Conclusions> {
        let info = self.def_info(def)?;
        if info.generics.params.is_empty() || !self.has_body(self.def(def)) {
            return Ok(Conclusions::default());
        }
        let search = self.defs.relied.pause();
        let types = self.body_types(def);
        self.defs.relied.resume(search);
        let types = types?;
        self.with_body(def, |s, decl| {
            let krate = Rc::clone(s.crate_of(decl.scope.mod_id));
            let mut cx = Cx::new(s, &decl.preds);
            cx.krate = Some(krate);
            find(&mut cx, &types, decl)
        })
    }

    /// What the trait impl `i` shows for its trait can take other impls: that its type has the
    /// supertraits, and that its associated types have what their bounds say.
    fn relied_on_in_impl(&mut self, i: usize) -> Res<Conclusions> {
        let info = self.trait_impl(i)?;
        let block = Rc::clone(&self.trait_impls[i].block);
        let Some(header) = info.trait_ref.clone().filter(|_| !block.is_negative) else {
            return Ok(Conclusions::default());
        };
        let of = self.impl_lifetimes(ImplId::Trait(i))?;
        let of_trait = self.trait_lifetimes(header.trait_id)?;
        let place = (&info.scope, &info.preds[..]);
        let count = (of.params.len(), info.generics.params.len());
        let mut all = self.relied_on_where(place, count.0, |b| {
            if let Some(h) = b.assume_impl(&header, &of) {
                b.check_item(Span::DUMMY, Blame::NONE, |b| {
                    b.demand_of_impl(header.trait_id, &of_trait, &h);
                });
            }
        });
        for (k, item) in (0..).zip(&block.items) {
            let a = match &item.kind {
                ItemKind::TypeAlias(a) => a,
                ItemKind::Fn(f) => {
                    all.extend(self.relied_on_in_results((i, k), (&header, &of), &f.name)?);
                    continue;
                }
                _ => continue,
            };
            let name = self.tys.symbol(&a.name);
            let like = self.assoc_lifetimes(header.trait_id, name)?;
            let clauses = self.trait_clauses(header.trait_id, Some(name))?;
            let own_def = self.def_id(Def::ImplItem(i, k));
            let own = self.def_lifetimes(own_def)?;
            let info = self.def_info(own_def)?;
            let preds = self.preds_of(&info.scope)?;
            let params = info.generics.params.len() - info.generics.parent;
            let place = (&info.scope, &preds[..]);
            all.extend(self.relied_on_where(place, own.params.len(), |b| {
                let of_impl = (&header, &*of);
                if let Some((args, given)) = b.assume_alias(of_impl, (&own, &clauses), params) {
                    b.check_item(Span::DUMMY, Blame::NONE, |b| {
                        b.demand(&like.demands, &args, &given);
                    });
                }
            }));
        }
        let all = all.into_iter().filter_map(|c| c.of_impl(count, &self.tys));
        Ok(all.collect())
    }

    /// The same for the `impl Trait` types in the result of the function `name` of the trait, which
    /// are associated types that the function `k` of the impl `i` chooses.
    fn relied_on_in_results(
        &mut self,
        (i, k): (usize, u32),
        (header, of): (&TraitRef, &ImplLifetimes),
        name: &str,
    ) -> Res<Vec<Conclusion>> {
        let items = &self.traits[header.trait_id.0 as usize].decl.items;
        let is_it = |t: &TraitItem| matches!(t, TraitItem::Fn(f) if f.name == name);
        let Some(like) = items.iter().position(is_it) else {
            return Ok(Vec::new());
        };
        let like = self.def_id(Def::Trait(header.trait_id, like as u32));
        let like = self.def_lifetimes(like)?;
        if like.opaques.is_empty() {
            return Ok(Vec::new());
        }
        let own_def = self.def_id(Def::ImplItem(i, k));
        let (own, info) = (self.def_lifetimes(own_def)?, self.def_info(own_def)?);
        let params = info.generics.params.len() - info.generics.parent;
        let lifetimes = like.params.len() - like.parent;
        let place = (&info.scope, &info.preds[..]);
        Ok(self.relied_on_where(place, own.parent + lifetimes, |b| {
            if let Some(h) = b.assume_impl(header, of) {
                let (args, given) = b.with_own(&h, lifetimes, params);
                b.assume_demands(&like.demands, &args, &given);
                b.check_item(Span::DUMMY, Blame::NONE, |b| {
                    for opaque in &like.opaques {
                        b.demand(&opaque.demands, &args, &given);
                    }
                });
            }
        }))
    }

    /// What a declaration with the lifetime parameters `count` concludes where `f` demands
    /// something of it.
    fn relied_on_where(
        &mut self,
        place: (&Rc<Scope>, &[Pred]),
        count: usize,
        f: impl Fn(&mut Borrows<'_, '_>),
    ) -> Vec<Conclusion> {
        let mut types = Vec::new();
        loop {
            let (mut new, mut found) = (Vec::new(), Vec::new());
            self.with_item(place, count, |b| {
                b.begin_relied(&types);
                f(b);
                new = b.new_subjects();
                found = b.conclusions();
            });
            if new.is_empty() {
                return found;
            }
            types.extend(new);
        }
    }

    /// The numbers of the functions of the trait.
    fn functions_of(&self, tid: TraitId) -> Vec<u32> {
        let items = (0..).zip(&self.traits[tid.0 as usize].decl.items);
        let functions = items.filter(|(_, item)| matches!(item, TraitItem::Fn(_)));
        functions.map(|(k, _)| k).collect()
    }

    /// The conclusions of the body of `def`, as a text.
    #[cfg(feature = "codegen_test")]
    pub(in super::super) fn conclusions_of(&mut self, def: DefId) -> Vec<alloc::string::String> {
        let of = self.relied_on(Source::Default(def));
        let show = |c: &Conclusion| {
            let ty = self.show_ty(c.of.ty.ty);
            alloc::format!(
                "{ty} {:?}, all {}: {:?}",
                c.of.ty.lts,
                c.of.is_all,
                c.shorter
            )
        };
        of.iter().map(show).collect()
    }

    fn relied_on_by_impl(&mut self, i: usize) -> Rc<OfImpl> {
        if let Some(known) = self.defs.relied.impls.get(&i) {
            return Rc::clone(known);
        }
        let found = Rc::new(self.find_relied_by_impl(i).unwrap_or_default());
        // During a search, not all is known yet.
        if self.defs.relied.search.is_none() {
            self.defs.relied.impls.insert(i, Rc::clone(&found));
        }
        found
    }

    fn find_relied_by_impl(&mut self, i: usize) -> Res<OfImpl> {
        let info = self.trait_impl(i)?;
        let mut out = OfImpl::default();
        out.own.push(self.relied_on(Source::Impl(i)));
        for k in 0..self.trait_impls[i].block.items.len() as u32 {
            let def = Def::ImplItem(i, k);
            if self.has_body(def) {
                let id = self.def_id(def);
                out.own.push(self.relied_on(Source::Item(id)));
            }
        }
        let Some(of) = info.trait_ref.as_ref().map(|tr| tr.trait_id) else {
            return Ok(out);
        };
        for k in 0..self.traits[of.0 as usize].decl.items.len() as u32 {
            let def = Def::Trait(of, k);
            let id = self.def_id(def);
            if self.has_body(def) && self.item_in_impl(i, id).is_none() {
                out.of_trait.push(self.relied_on(Source::Default(id)));
            }
        }
        let has_some = |of: &Conclusions| of.iter().any(|c| c.is_around);
        out.own.retain(has_some);
        out.of_trait.retain(has_some);
        Ok(out)
    }

    /// The function or constant of the impl `i` for the one that its trait declares as `def`.
    fn item_in_impl(&mut self, i: usize, def: DefId) -> Option<DefId> {
        let name = self.item_name(self.def(def)).0;
        let k = self.impl_item(i, &name)?;
        Some(self.def_id(Def::ImplItem(i, k)))
    }
}
