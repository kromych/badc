//! Whether a body keeps the rules for references: none is used after what it points to is gone,
//! and nothing changes behind a shared one or is used next to a mutable one.
//!
//! The type check finds the types without lifetimes. Here each value also has the lifetimes of
//! its type, and the flow of the values tells which of them have to outlive which.

mod bounds;
mod choose;
mod closures;
mod coerce;
mod drops;
#[cfg(feature = "codegen_test")]
mod dump;
mod exact;
mod graph;
mod items;
mod lives;
mod loans;
mod normal;
mod opaque;
mod outlives;
pub(super) mod relied;
mod report;
mod required;
mod solve;
mod values;
mod written;

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::ops::Range;

use crate::hash::{HashMap, HashSet};

use self::normal::Assumed;
use super::body::{BodyDecl, BodyTypes, LocalId};
use super::declared::{DefLifetimes, ImplId};
use super::defs::{Def, DefId, Res, Scope};
use super::dropped::Dropped;
use super::flow::{self, Flow, List, Place, Root, Typed};
use super::lifetimes::{Demands, Longer};
use super::select::Cx;
use super::ty::*;
use crate::rust::diag::RustError;
use crate::rust::span::Span;

use bounds::{Fact, Given, Known, OpenBounds};
use closures::{Around, Hint, Inside, Scheme};
use items::Blame;
use lives::{At, Life, Live, Lives, Origin};

pub(super) use lives::Why;
pub(super) use loans::{Active, Held, LoanId};
pub(super) use values::Call;
pub(super) use written::{Named, Owner};

/// Where demands arise, and what is known there.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Context {
    /// The point, and the number of the binders around it.
    place: (At, u32),
    premises: Vec<(Life, Life)>,
}

/// What has been demanded at the current point. The parts of nested types meet again and again.
#[derive(Default)]
struct Done {
    normal: HashMap<(Context, Live), Live>,
    proven: HashSet<(Context, Known)>,
    /// The traits for which an impl has been used.
    headers: HashSet<(Context, Known)>,
    /// The types that object types state for associated types.
    stated: HashSet<(Context, Known)>,
}

/// The check of one body.
pub(super) struct Borrows<'u, 'a> {
    pub cx: &'u mut Cx<'a>,
    out: &'u BodyTypes,
    is_on: bool,
    lives: Lives,
    /// The lifetimes that [`List`] is a part of.
    lists: Vec<Life>,
    /// The types of the variables and temporaries, those of variables once they are used.
    locals: Vec<Option<Typed>>,
    slots: Vec<(Typed, Span)>,
    /// The number of the scope of each variable and temporary, and its number there. Of two that
    /// exist together, the greater one ends first.
    pub order: HashMap<Root, (u32, u32)>,
    /// The variables that are the parameters of the function. One with a pattern has none.
    parameters: Vec<Option<LocalId>>,
    fields: HashMap<(Typed, u32, u32), Typed>,
    /// What dropping values of these types does.
    drops: HashMap<Ty, Rc<Dropped>>,
    pub loans: Vec<loans::Loan>,
    /// The values that waited for something.
    pub held: Vec<Held>,
    /// Whether the type of a value names lifetimes that the value does not need.
    pub names_more: bool,
    /// The bounds in scope with those of their supertraits.
    env: Rc<[Fact]>,
    /// Whether these bounds hold for all lifetimes in their types.
    free: HashMap<Pred, bool>,
    open_bounds: OpenBounds,
    /// Whether the bounds in the declarations of what is in these types depend on lifetimes.
    bounded: HashMap<Ty, bool>,
    /// What holds within the proof at hand: in each pair the first one outlives the second one.
    premises: Vec<(Life, Life)>,
    /// For each type parameter the lifetime that all in it outlive.
    types: Vec<Life>,
    /// The declarations tell that each lifetime outlives these.
    outlived: HashMap<Life, Vec<Life>>,
    /// What normal forms are for.
    assumed: Assumed,
    /// They tell that the types outlive these lifetimes, which are associated types or
    /// `impl Trait` types.
    aliases: Vec<(Live, Life)>,
    /// The number of the lifetimes that the declarations have.
    universal: u32,
    /// The item whose body it is, with its own parameters as arguments.
    def: Option<DefId>,
    declared: Option<Rc<DefLifetimes>>,
    own: Given,
    own_args: Args,
    scope: Rc<Scope>,
    /// The lifetimes of the types that the `impl Trait` types of the function stand for.
    hidden: Vec<Vec<Life>>,
    /// The goals that are being proven, the outermost first.
    open_goals: Vec<Known>,
    /// The types of associated types that are being demanded, for which object types state them.
    open_stated: Vec<Known>,
    /// The bounds in scope whose types are being normalized.
    normalizing: Vec<Known>,
    done: Done,
    schemes: HashMap<u32, Rc<Scheme>>,
    /// What the check before this one has found, for what uses a closure before it is made.
    before: HashMap<u32, Rc<Scheme>>,
    /// The closures and coroutines of which something has used that.
    early: Vec<u32>,
    /// What the calls that take closures say about their signatures.
    hints: HashMap<u32, Hint>,
    /// The bodies around the closure whose body is checked.
    around: Vec<Around>,
    inside: Option<Inside>,
    /// The points of the closures whose bodies have been checked.
    checked: Vec<Range<u32>>,
    /// The message for the demands of a declaration.
    blame: Option<Blame>,
    /// Whether nothing has told where the lifetimes of a binder are in a type.
    is_unsure: bool,
    /// If the check is for what the item concludes.
    relied: Option<relied::Relied>,
    /// Whether these types name lifetimes that they do not have to outlive themselves.
    more: HashMap<Ty, relied::More>,
    pub errors: Vec<RustError>,
}

/// The errors in the use of references in the body of `decl`, whose types are `out`.
pub(super) fn check(cx: &mut Cx<'_>, out: &BodyTypes, decl: &BodyDecl<'_>) -> Res<Vec<RustError>> {
    // It needs all that other items conclude, also if something searches for that.
    let search = cx.sema.defs.relied.pause();
    let errors = check_body(cx, out, decl);
    cx.sema.defs.relied.resume(search);
    errors
}

fn check_body(cx: &mut Cx<'_>, out: &BodyTypes, decl: &BodyDecl<'_>) -> Res<Vec<RustError>> {
    if let Some(def) = decl.def
        && cx.sema.has_lifetime_errors(def)?
    {
        // What the body can assume is not known, nor what its coroutines hold.
        let unknown: Rc<[Ty]> = Rc::new([cx.sema.tys.error]);
        for &id in out.closures.keys() {
            cx.sema.set_held(id, Rc::clone(&unknown));
        }
        return Ok(Vec::new());
    }
    follow(cx, out, decl, None, |flow, mut borrows| {
        borrows.check_hidden();
        borrows.check_evaluated(flow);
        let _ = borrows.solve(flow, 0..flow.nodes.len() as u32);
        borrows.errors.sort_by_key(|e| e.span.start());
        borrows.errors
    })
}

/// Calls `f` with the flow of the values in the body and with what that demands.
fn follow<R>(
    cx: &mut Cx<'_>,
    out: &BodyTypes,
    decl: &BodyDecl<'_>,
    relied: Option<&[relied::Subject]>,
    f: impl FnOnce(&Flow, Borrows<'_, '_>) -> R,
) -> Res<R> {
    let mut before = HashMap::default();
    let mut turns = 0;
    loop {
        let mut borrows = Borrows::with_lifetimes(cx, out, decl, relied)?;
        borrows.before = before;
        let (flow, mut borrows) = flow::build(borrows, out, decl)?;
        let is_new = |id: &u32| borrows.before.get(id) != borrows.schemes.get(id);
        // Each turn makes one more closure known of a row in which each uses the next one.
        if turns > out.closures.len() || !borrows.early.iter().any(is_new) {
            return Ok(f(&flow, borrows));
        }
        turns += 1;
        // The types of closures can be used before the closures are made. What their bodies
        // demand is known now.
        before = core::mem::take(&mut borrows.schemes);
    }
}

/// For each position of `to`, the normal form of `from`, the binder in the type that has it, if
/// one has. The result is `None` if the declarations do not tell that.
pub(super) fn places_after(cx: &mut Cx<'_>, from: Ty, to: Ty) -> Option<Vec<Option<(u32, u32)>>> {
    // A bound of the item can have the type itself.
    if cx.placing.iter().any(|ty| ty.is(from)) {
        return None;
    }
    cx.placing.push(from);
    let places = Borrows::find_places(cx, from, to);
    cx.placing.pop();
    places
}

impl Borrows<'_, '_> {
    fn find_places(cx: &mut Cx<'_>, from: Ty, to: Ty) -> Option<Vec<Option<(u32, u32)>>> {
        let (out, item) = (BodyTypes::default(), cx.item.clone());
        let scope = item.as_ref().map(|(_, scope)| Rc::clone(scope));
        // What its own `impl Trait` types stand for is not known yet.
        let mut borrows = Borrows::new(cx, &out, None, &scope.unwrap_or_default());
        borrows.is_on = true;
        if let Some((def, _)) = item {
            let declared = borrows.cx.sema.def_lifetimes(def).ok()?;
            borrows.add_params(declared.params.len());
            let (args, given) = (Rc::clone(&borrows.own_args), borrows.own.clone());
            borrows.assume_demands(&declared.demands, &args, &given);
        }
        let lives = borrows.open_live(from).lives;
        let lives = borrows.lives_after(from, &lives, to);
        let is_told = !borrows.is_unsure && borrows.errors.is_empty();
        is_told.then(|| lives.iter().map(|l| l.in_binder()).collect())
    }
}

impl<'u, 'a> Borrows<'u, 'a> {
    /// For the pass that does not follow lifetimes.
    pub fn without_lifetimes(cx: &'u mut Cx<'a>, out: &'u BodyTypes, decl: &BodyDecl<'_>) -> Self {
        Self::new(cx, out, decl.def, &decl.scope)
    }

    fn new(cx: &'u mut Cx<'a>, out: &'u BodyTypes, def: Option<DefId>, scope: &Rc<Scope>) -> Self {
        Self {
            cx,
            out,
            is_on: false,
            lives: Lives::new(),
            lists: Vec::new(),
            locals: Vec::new(),
            slots: Vec::new(),
            order: HashMap::default(),
            parameters: Vec::new(),
            fields: HashMap::default(),
            drops: HashMap::default(),
            loans: Vec::new(),
            held: Vec::new(),
            names_more: false,
            env: Rc::new([]),
            free: HashMap::default(),
            open_bounds: OpenBounds::default(),
            bounded: HashMap::default(),
            premises: Vec::new(),
            types: Vec::new(),
            outlived: HashMap::default(),
            assumed: Assumed::No,
            aliases: Vec::new(),
            universal: 1,
            def,
            declared: None,
            own: Given::default(),
            own_args: Rc::new([]),
            scope: Rc::clone(scope),
            hidden: Vec::new(),
            open_goals: Vec::new(),
            open_stated: Vec::new(),
            normalizing: Vec::new(),
            done: Done::default(),
            schemes: HashMap::default(),
            before: HashMap::default(),
            early: Vec::new(),
            hints: HashMap::default(),
            around: Vec::new(),
            inside: None,
            checked: Vec::new(),
            blame: None,
            is_unsure: false,
            relied: None,
            more: HashMap::default(),
            errors: Vec::new(),
        }
    }

    /// With `relied`, the check is for what the item concludes, also about these types.
    fn with_lifetimes(
        cx: &'u mut Cx<'a>,
        out: &'u BodyTypes,
        decl: &BodyDecl<'_>,
        relied: Option<&[relied::Subject]>,
    ) -> Res<Self> {
        let mut b = Self::without_lifetimes(cx, out, decl);
        b.is_on = true;
        b.locals = alloc::vec![None; out.locals.len()];
        let Some(def) = decl.def else {
            b.add_params(0);
            return Ok(b);
        };
        let declared = b.cx.sema.def_lifetimes(def)?;
        b.add_params(declared.params.len());
        if let Some(types) = relied {
            b.begin_relied(types);
        }
        b.hidden = b.lives_of_hidden();
        b.declared = Some(Rc::clone(&declared));
        b.assume_declared(def, &declared)?;
        Ok(b)
    }

    /// The parameters of the item are its own arguments, `lifetimes` of them lifetimes.
    fn add_params(&mut self, lifetimes: usize) {
        let generics = Rc::clone(&self.scope.generics);
        self.own_args = generics.identity(&mut self.cx.sema.tys).into();
        for i in 0..lifetimes as u32 {
            let life = self.lives.add(Origin::Param(i));
            self.own.lifetimes.push(life);
        }
        self.add_types(generics.params.len());
    }

    /// What the declaration of `def` and that around it say about their parameters holds.
    fn assume_declared(&mut self, def: DefId, declared: &DefLifetimes) -> Res<()> {
        let (args, given) = (Rc::clone(&self.own_args), self.own.clone());
        self.assume_demands(&declared.demands, &args, &given);
        let def = self.cx.sema.def(def);
        // Whoever calls a function has values of these types.
        if self.cx.sema.fn_decl(def).is_some() {
            self.assume_types_of(declared, &args, &given);
        }
        self.assume_header_around(def)
    }

    /// If the item is in an impl, the types in the header of that are well-formed.
    fn assume_header_around(&mut self, def: Def) -> Res<()> {
        let (args, given) = (Rc::clone(&self.own_args), self.own.clone());
        let id = match def {
            Def::Inherent(i, _) => ImplId::Inherent(i),
            Def::ImplItem(i, _) => ImplId::Trait(i),
            _ => return Ok(()),
        };
        let of = self.cx.sema.impl_lifetimes(id)?;
        let live = self.instance(&of.self_ty, &args, &given);
        self.assume(&live);
        if let Def::ImplItem(i, _) = def
            && let Some(header) = &self.cx.sema.trait_impl(i)?.trait_ref
        {
            self.assume_header(header, &of);
        }
        Ok(())
    }

    /// Each type parameter has a lifetime that all in it outlive.
    fn add_types(&mut self, count: usize) {
        for i in 0..count as u32 {
            let life = self.lives.add(Origin::OfType(i));
            self.types.push(life);
        }
        self.own.args = alloc::vec![Vec::new(); count];
        self.universal = self.lives.origins.len() as u32;
    }

    /// The bounds of a declaration hold for these arguments.
    fn assume_demands(&mut self, demands: &Demands, args: &[Arg], given: &Given) {
        let preds = demands.preds.iter();
        let known = preds.map(|p| {
            let written = self.as_written(p, args, given);
            self.stated(written)
        });
        let known: Vec<Fact> = known.collect();
        let known = self.with_supertraits(known);
        self.assume_known(&known);
        self.env = self.env.iter().cloned().chain(known).collect();
        for o in &demands.outlives {
            let of = |s: &mut Self, lt| s.lives.of_parameter(lt, &given.lifetimes);
            let shorter = of(self, o.shorter);
            match &o.longer {
                Longer::Lifetime(l) => {
                    let longer = of(self, *l);
                    self.know(longer, shorter);
                }
                Longer::Type(t) => {
                    let live = self.instance(t, args, given);
                    self.know_type(&live, shorter);
                }
            }
        }
    }

    /// The types of the parameters and of the result are well-formed.
    fn assume_types_of(&mut self, of: &DefLifetimes, args: &[Arg], given: &Given) {
        for (i, t) in of.inputs.iter().chain([&of.output]).enumerate() {
            let written = self.written_instance(t, args, given);
            self.assume(&written);
            // What an impl chooses for the `impl Trait` types of its trait is to be checked.
            if i == of.inputs.len() && !of.opaques.is_empty() {
                continue;
            }
            let first = self.lives.flows.len();
            let Some(mut live) = self.assumed_form(&written) else {
                continue;
            };
            if live != written {
                for life in &mut live.lives {
                    *life = self.lives.told(*life, first, self.universal as usize);
                }
                self.assume(&live);
            }
        }
    }

    /// What has a trait outlives what the trait demands.
    fn assume_known(&mut self, known: &[Fact]) {
        for Fact { bound: k, needs } in known {
            let Pred::Trait(tr) = &k.pred else {
                continue;
            };
            let outlives = self.cx.sema.trait_outlives(tr.trait_id);
            let Some(outlives) = self.ok(outlives).filter(|o| !o.is_empty()) else {
                continue;
            };
            let ty = tr.self_ty();
            let count = self.count(ty);
            let (own, rest) = k.lives.split_at(count);
            let of = Live {
                ty,
                lives: own.to_vec(),
            };
            for lt in outlives.iter() {
                let shorter = self.lives.of_parameter(*lt, rest);
                if needs.is_empty() || !shorter.is_bound() {
                    self.know_type(&of, shorter);
                }
            }
        }
    }

    /// Notes an error in a declaration, which the check of that reports as well.
    fn failed(&mut self, e: RustError) {
        self.errors.push(e);
    }

    fn ok<T>(&mut self, result: Res<T>) -> Option<T> {
        result.map_err(|e| self.failed(e)).ok()
    }

    /// Adds a temporary of the type `of` for the expression at `span`. The result is its
    /// number.
    pub fn new_temporary(&mut self, of: Typed, span: Span) -> u32 {
        self.slots.push((of, span));
        self.slots.len() as u32 - 1
    }

    /// The type of the variable or the temporary that `place` is a part of.
    fn type_of(&self, place: &Place) -> Typed {
        match place.root {
            Root::Local(id) => self.locals[id.0 as usize].unwrap_or(place.of),
            Root::Slot(n) => self.slots[n as usize].0,
            _ => place.of,
        }
    }

    /// The lifetimes of `of` that dropping such a value can use.
    pub fn lives_of_drop(&mut self, of: Typed) -> Option<List> {
        let dropped = self.positions_of_drop(of.ty)?;
        let needs = self.needs_of(of).into_iter();
        let lives = needs.filter(|(_, i)| dropped.positions[*i]);
        let lives: Vec<Life> = lives.map(|n| n.0).collect();
        (!lives.is_empty()).then(|| self.keep(&lives))
    }

    /// The first lifetime that belongs to the body whose points these are.
    fn context(&self) -> Context {
        Context {
            place: self.lives.place(),
            premises: self.premises.clone(),
        }
    }

    fn first_life(&self) -> u32 {
        self.inside
            .as_ref()
            .map_or(self.universal, |i| i.first_life)
    }

    fn first_edge(&self) -> usize {
        self.inside.as_ref().map_or(0, |i| i.first_edge)
    }
}

/// The place of a point in the graph of the whole body.
fn node(flow: &Flow, point: u32) -> &flow::Node {
    &flow.nodes[point as usize]
}
