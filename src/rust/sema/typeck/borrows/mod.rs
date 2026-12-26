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
mod dump;
mod exact;
mod graph;
mod lives;
mod loans;
mod normal;
mod opaque;
mod outlives;
mod report;
mod solve;
mod values;
mod written;

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::ops::Range;

use crate::hash::{HashMap, HashSet};

use super::body::{BodyDecl, BodyTypes};
use super::declared::{DefLifetimes, ImplId, ImplLifetimes};
use super::defs::{Def, DefId, Res, Scope};
use super::dropped::Dropped;
use super::flow::{self, Flow, List, Place, Root, Typed};
use super::lifetimes::{Longer, LtPred};
use super::select::Cx;
use super::ty::*;
use crate::rust::diag::RustError;
use crate::rust::span::Span;

use bounds::{Given, Known};
use closures::{Around, Inside, Scheme};
use lives::{Life, Live, Lives, Origin};

pub(super) use lives::Why;
pub(super) use loans::{Active, Held, LoanId};
pub(super) use values::Call;
pub(super) use written::Owner;

/// What has been demanded at the current point. The parts of nested types meet again and again.
#[derive(Default)]
struct Done {
    normal: HashMap<((Option<u32>, u32), Live), Live>,
    proven: HashSet<((Option<u32>, u32), Known)>,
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
    /// The variables that are parameters of the function.
    parameters: Vec<u32>,
    fields: HashMap<(Typed, u32, u32), Typed>,
    /// What dropping values of these types does.
    drops: HashMap<Ty, Rc<Dropped>>,
    pub loans: Vec<loans::Loan>,
    /// The values that waited for something.
    pub held: Vec<Held>,
    /// The bounds in scope with those of their supertraits.
    env: Rc<[Known]>,
    /// For each type parameter the lifetime that all in it outlive.
    types: Vec<Life>,
    /// The declarations tell that each lifetime outlives these.
    outlived: HashMap<Life, Vec<Life>>,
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
    hidden: Vec<Option<Vec<Life>>>,
    /// The goals that are being proven, the outermost first.
    open_goals: Vec<Known>,
    /// The bounds in scope whose types are being normalized.
    normalizing: Vec<Known>,
    done: Done,
    schemes: HashMap<u32, Rc<Scheme>>,
    /// What the calls that take closures say about the types of their parameters.
    hints: HashMap<u32, Vec<Live>>,
    /// The bodies around the closure whose body is checked.
    around: Vec<Around>,
    inside: Option<Inside>,
    /// The points of the closures whose bodies have been checked.
    checked: Vec<Range<u32>>,
    /// How often nothing told what the lifetimes of a value are.
    pub guesses: u32,
    pub errors: Vec<RustError>,
}

/// The errors in the use of references in the body of `decl`, whose types are `out`.
pub(super) fn check(cx: &mut Cx<'_>, out: &BodyTypes, decl: &BodyDecl<'_>) -> Res<Vec<RustError>> {
    let borrows = Borrows::with_lifetimes(cx, out, decl)?;
    let (flow, mut borrows) = flow::build(borrows, out, decl)?;
    borrows.check_hidden();
    let points = 0..flow.nodes.len() as u32;
    borrows.solve(&flow, points);
    borrows.errors.sort_by_key(|e| e.span.start());
    Ok(borrows.errors)
}

impl<'u, 'a> Borrows<'u, 'a> {
    /// For the pass that does not follow lifetimes.
    pub fn without_lifetimes(cx: &'u mut Cx<'a>, out: &'u BodyTypes, decl: &BodyDecl<'_>) -> Self {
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
            env: Rc::new([]),
            types: Vec::new(),
            outlived: HashMap::default(),
            aliases: Vec::new(),
            universal: 1,
            def: decl.def,
            declared: None,
            own: Given::default(),
            own_args: Rc::new([]),
            scope: Rc::clone(&decl.scope),
            hidden: Vec::new(),
            open_goals: Vec::new(),
            normalizing: Vec::new(),
            done: Done::default(),
            schemes: HashMap::default(),
            hints: HashMap::default(),
            around: Vec::new(),
            inside: None,
            checked: Vec::new(),
            guesses: 0,
            errors: Vec::new(),
        }
    }

    fn with_lifetimes(cx: &'u mut Cx<'a>, out: &'u BodyTypes, decl: &BodyDecl<'_>) -> Res<Self> {
        let mut b = Self::without_lifetimes(cx, out, decl);
        b.is_on = true;
        b.locals = alloc::vec![None; out.locals.len()];
        b.hidden = alloc::vec![None; out.opaques.len()];
        let generics = Rc::clone(&decl.scope.generics);
        b.own_args = generics.identity(&mut b.cx.sema.tys).into();
        let Some(def) = decl.def else {
            b.add_types(generics.params.len());
            return Ok(b);
        };
        let declared = b.cx.sema.def_lifetimes(def)?;
        for i in 0..declared.params.len() as u32 {
            let life = b.lives.add(Origin::Param(i));
            b.own.lifetimes.push(life);
        }
        b.add_types(generics.params.len());
        let of_impl = match b.cx.sema.def(def) {
            Def::Inherent(i, _) => Some(ImplId::Inherent(i)),
            Def::ImplItem(i, _) => Some(ImplId::Trait(i)),
            _ => None,
        };
        let of_impl = of_impl.map(|id| b.cx.sema.impl_lifetimes(id)).transpose()?;
        b.declared = Some(Rc::clone(&declared));
        b.assume_bounds(&declared);
        b.assume_types(&declared);
        if let Some(of) = &of_impl {
            let (args, given) = (Rc::clone(&b.own_args), b.own.clone());
            let live = b.instance(&of.self_ty, &args, &given);
            b.assume(&live);
            b.assume_trait(def, of);
        }
        Ok(b)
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

    /// The bounds that the declaration states hold.
    fn assume_bounds(&mut self, of: &DefLifetimes) {
        let (args, given) = (Rc::clone(&self.own_args), self.own.clone());
        let preds = of.demands.preds.iter();
        let known = preds.map(|p| self.as_written(p, &args, &given));
        let known: Vec<Known> = known.collect();
        self.env = self.with_supertraits(known).into();
        self.assume_known();
        for o in &of.demands.outlives {
            let of = |s: &mut Self, lt| s.lives.of_parameter(lt, &given.lifetimes);
            let shorter = of(self, o.shorter);
            match &o.longer {
                Longer::Lifetime(l) => {
                    let longer = of(self, *l);
                    self.know(longer, shorter);
                }
                Longer::Type(t) => {
                    let live = self.instance(t, &args, &given);
                    self.know_type(&live, shorter);
                }
            }
        }
    }

    /// The types of the parameters and of the result are well-formed.
    fn assume_types(&mut self, of: &DefLifetimes) {
        let (args, given) = (Rc::clone(&self.own_args), self.own.clone());
        for t in of.inputs.iter().chain([&of.output]) {
            let written = self.written_instance(t, &args, &given);
            self.assume(&written);
            let live = self.normalized(written.clone());
            if live != written {
                self.assume(&live);
            }
        }
    }

    /// The arguments of the trait that the impl of the item `def` is for are well-formed.
    fn assume_trait(&mut self, def: DefId, of: &ImplLifetimes) {
        let Def::ImplItem(i, _) = self.cx.sema.def(def) else {
            return;
        };
        let info = self.cx.sema.trait_impl(i);
        let Some(Some(header)) = self.ok(info).map(|i| i.trait_ref.clone()) else {
            return;
        };
        let p = LtPred {
            pred: Pred::Trait(header),
            lts: Rc::clone(&of.of_trait),
        };
        let (args, given) = (Rc::clone(&self.own_args), self.own.clone());
        let header = self.goal(&p, &args, &given);
        let Pred::Trait(tr) = &header.pred else {
            return;
        };
        let own = self.cx.sema.traits[tr.trait_id.0 as usize]
            .decl
            .generics
            .lifetimes
            .len();
        let mut rest = normal::Rest(&header.lives);
        for (i, ty) in tr.args.iter().enumerate() {
            if let Some(ty) = ty.ty() {
                let lives = rest.take(self.count(ty)).to_vec();
                self.assume(&Live { ty, lives });
            }
            if i == 0 {
                rest.take(own);
            }
        }
    }

    /// What has a trait outlives what the trait demands.
    fn assume_known(&mut self) {
        for k in Rc::clone(&self.env).iter() {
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
                self.know_type(&of, shorter);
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
