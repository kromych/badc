//! Which loans are still needed where, and what conflicts with them.
//!
//! A loan is needed as long as a value that can hold a reference made from it can still be used.
//! Such a value has a lifetime that the lifetime of the reference flows into. Most loans end
//! before anything could conflict with them, which the accesses to the variable tell quickly.

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::ops::Range;

use crate::hash::HashMap;

use super::super::capture::taken;
use super::super::flow::{Access, Event, Flow, List, Place, Point, Root, Step, Typed, Wait};
use super::super::ty::{Ty, TyKind, TyTable};
use super::Borrows;
use super::closures::{Deferred, Demand, End};
use super::graph::{Graph, Links, Marks, Points};
use super::lives::{Cause, Life, Origin, Slot, Why};
use super::loans::{Active, Effect, Held, Loan, LoanId, Reach};
use crate::rust::span::Span;

/// What happens to a variable at a point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Happens {
    /// Its value is used.
    Use,
    /// The same, and the value leaves it.
    Move,
    /// Its value is dropped, and another one follows.
    Drop,
    /// It begins, or it gets a value.
    Set { gives: bool },
    /// Its value is dropped, and it ends.
    End,
    /// It can be in other memory after that.
    Relocate,
}

impl Happens {
    /// Whether the variable has the same value after it as before.
    fn keeps_value(self) -> bool {
        matches!(self, Self::Use | Self::Relocate)
    }
}

/// A variable or a temporary with what happens to it, in the order of the points.
#[derive(Default)]
struct Variable {
    happens: Vec<(u32, Happens)>,
    /// Where its value can still be used, and where it can still be dropped.
    used: Option<Rc<Points>>,
    dropped: Option<Rc<Points>>,
    /// Where it can have a value.
    filled: Option<Rc<Points>>,
    /// Its scope and its number there, if it ends in the body.
    order: Option<(u32, u32)>,
}

/// What has a lifetime in its type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Holder {
    /// The variable with this number while it can be used.
    Used(u32),
    /// The variable with this number while it can be dropped.
    Dropped(u32),
    Held(u32),
}

/// An access that a loan does not allow.
#[derive(Debug, Clone, Copy)]
pub(super) struct Conflict {
    pub loan: LoanId,
    /// The point of the access.
    pub point: u32,
    /// What is lent ends after the point, by a panic.
    pub is_after: bool,
}

/// What needs a loan later.
pub(super) enum Later {
    /// Something at the place uses the reference, or a value that can have it.
    Use(Span),
    /// The destructor of the variable can use it.
    Drop(Place),
}

/// What can have a reference from a loan, and where it is still needed for that.
struct Needed {
    /// The lifetimes that the one of the loan flows into.
    reached: Vec<u32>,
    /// One of them is of the caller, who can use the reference at any time.
    is_universal: bool,
    points: Points,
    /// The variables whose destructors can use it.
    droppers: Vec<u32>,
}

impl Needed {
    /// The first point from `p` on at which the loan is needed.
    fn next_from(&self, p: u32) -> Option<u32> {
        match self.is_universal {
            true => Some(p),
            false => self.points.next_from(p),
        }
    }

    fn is_at(&self, p: u32) -> bool {
        self.is_universal || self.points.contains(p)
    }
}

/// The check of one body.
pub(super) struct Solver<'f> {
    pub flow: &'f Flow,
    pub graph: Graph,
    variables: Vec<Variable>,
    numbers: HashMap<Root, u32>,
    held: Vec<Held>,
    held_at: Vec<Option<Rc<Points>>>,
    /// The points of the body after which a panic is possible.
    panics: Vec<u32>,
    /// The first of the lifetimes of the body in the table. Those before the first one of all
    /// bodies are universal.
    own: Range<u32>,
    universal: u32,
    /// From each lifetime to those that it has to outlive, and the number of the flow.
    pub longer: Links,
    flows: Vec<u32>,
    /// Who has each lifetime.
    holders: Vec<(u32, Holder)>,
    /// Where one of them does, by the lifetime.
    held_with: HashMap<u32, Rc<Points>>,
    /// The points of values that are used where they are made, by their lifetimes.
    instants: Vec<(u32, u32)>,
    /// The variables whose destructors can use what has the lifetime.
    droppers: Vec<(u32, u32)>,
    /// Whose type names a lifetime that the value does not need. What the type is equal to can
    /// still depend on it.
    named: Vec<(u32, Holder)>,
    marks: Marks,
    after: Marks,
    lives: Marks,
    /// The choices that are left to who uses the closure.
    deferred: Vec<Deferred>,
    /// The types of the variables.
    types: Vec<Ty>,
}

/// What the check of the body of a closure or coroutine finds for others.
pub(super) struct Solved {
    pub demands: Vec<Demand>,
    pub choices: Vec<Deferred>,
    /// The types of what the coroutine can hold where it waits.
    pub held: Option<Vec<Ty>>,
}

impl Solver<'_> {
    #[cfg(feature = "codegen_test")]
    pub fn held(&self) -> &[Held] {
        &self.held
    }

    /// The number of the lifetimes that the body can have.
    pub fn count(&self) -> usize {
        (self.own.end - self.own.start + self.universal) as usize
    }

    /// Whether the body can have the lifetime. That of a closure cannot have those that are only
    /// in the body around it.
    fn has(&self, life: Life) -> bool {
        let at = life.index() as u32;
        at < self.universal || self.own.contains(&at)
    }

    /// Whether the lifetime was made after those of the body. One that is an error in a declaration
    /// is new wherever it is looked at, and nothing flows to it.
    fn is_new(&self, life: Life) -> bool {
        life.index() as u32 >= self.own.end
    }

    /// The number of a lifetime among those that the body can have.
    pub fn number(&self, life: Life) -> u32 {
        let at = life.index() as u32;
        match at < self.universal {
            true => at,
            false => at - self.own.start + self.universal,
        }
    }

    pub fn life(&self, number: u32) -> Life {
        Life::at(match number < self.universal {
            true => number,
            false => number - self.universal + self.own.start,
        } as usize)
    }

    /// The lifetimes that `life` flows into, itself included.
    pub fn reached(&mut self, life: Life) -> Vec<u32> {
        self.reached_past(&[life], None)
    }

    /// The same for all of `lives`, on ways that do not pass `barrier`.
    fn reached_past(&mut self, lives: &[Life], barrier: Option<Life>) -> Vec<u32> {
        self.lives.clear();
        if let Some(life) = barrier {
            let n = self.number(life);
            self.lives.mark(n);
        }
        let mut out = Vec::new();
        for &life in lives {
            let first = self.number(life);
            if self.lives.mark(first) {
                out.push(first);
            }
        }
        let mut next = 0;
        while let Some(&at) = out.get(next) {
            next += 1;
            for &to in self.longer.of(at) {
                if self.lives.mark(to) {
                    out.push(to);
                }
            }
        }
        out
    }

    /// The lifetimes that `life` flows into directly, each with the number of the flow.
    pub fn flows_from(&self, life: u32) -> Vec<(u32, u32)> {
        let edges = self.longer.edges_of(life);
        edges
            .map(|e| (self.longer.target(e), self.flows[e]))
            .collect()
    }

    /// The flows on a shortest way on which `from` flows into `to`, by their numbers.
    pub fn way(&mut self, from: Life, to: Life) -> Vec<u32> {
        let (from, to) = (self.number(from), self.number(to));
        self.lives.clear();
        self.lives.mark(from);
        // Each lifetime with the one before it on the way, by its place here, and the flow.
        let mut open: Vec<(u32, usize, u32)> = alloc::vec![(from, 0, 0)];
        let mut next = 0;
        while let Some(&(at, ..)) = open.get(next) {
            if at == to {
                break;
            }
            for edge in self.longer.edges_of(at) {
                let target = self.longer.target(edge);
                if self.lives.mark(target) {
                    open.push((target, next, self.flows[edge]));
                }
            }
            next += 1;
        }
        let mut way = Vec::new();
        while next != 0
            && let Some(&(_, before, flow)) = open.get(next)
        {
            way.push(flow);
            next = before;
        }
        way.reverse();
        way
    }

    /// The points from which one of `sources` can be reached without passing one that `stops`.
    /// The value is there when such a point begins.
    fn before(&mut self, sources: &[u32], stops: &[(u32, Happens)], is_drop: bool) -> Points {
        self.marks.clear();
        let mut out = Vec::new();
        for &p in sources {
            if self.marks.mark(p) {
                out.push(p);
            }
        }
        let stops_at = |p: u32| {
            let i = stops.partition_point(|s| s.0 < p);
            let mut here = stops[i..].iter().take_while(|s| s.0 == p);
            here.any(|s| match s.1 {
                Happens::Set { .. } | Happens::End => true,
                Happens::Move => is_drop,
                Happens::Use | Happens::Drop | Happens::Relocate => false,
            })
        };
        let mut next = 0;
        while let Some(&p) = out.get(next) {
            next += 1;
            for &q in self.graph.prev.of(p) {
                if !stops_at(q) && self.marks.mark(q) {
                    out.push(q);
                }
            }
        }
        Points::new(out)
    }

    fn used(&mut self, variable: u32) -> Rc<Points> {
        let v = &mut self.variables[variable as usize];
        if let Some(known) = &v.used {
            return Rc::clone(known);
        }
        let happens = core::mem::take(&mut v.happens);
        let uses = happens.iter();
        let uses = uses.filter(|h| matches!(h.1, Happens::Use | Happens::Move));
        let sources: Vec<u32> = uses.map(|h| h.0).collect();
        let points = Rc::new(self.before(&sources, &happens, false));
        let v = &mut self.variables[variable as usize];
        v.happens = happens;
        v.used = Some(Rc::clone(&points));
        points
    }

    /// The points at which the variable can have a value.
    fn filled(&mut self, variable: u32) -> Rc<Points> {
        let v = &mut self.variables[variable as usize];
        if let Some(known) = &v.filled {
            return Rc::clone(known);
        }
        let happens = core::mem::take(&mut v.happens);
        self.marks.clear();
        let mut out = Vec::new();
        let mut open: Vec<u32> = Vec::new();
        let sets = happens.iter();
        let sets = sets.filter(|h| matches!(h.1, Happens::Set { gives: true }));
        open.extend(sets.map(|h| h.0));
        while let Some(p) = open.pop() {
            for &q in self.graph.next.of(p) {
                if !self.marks.mark(q) {
                    continue;
                }
                out.push(q);
                let i = happens.partition_point(|h| h.0 < q);
                let mut here = happens[i..].iter().take_while(|h| h.0 == q);
                if here.all(|h| h.1.keeps_value()) {
                    open.push(q);
                }
            }
        }
        let points = Rc::new(Points::new(out));
        let v = &mut self.variables[variable as usize];
        v.happens = happens;
        v.filled = Some(Rc::clone(&points));
        points
    }

    /// The points at which there can be a reference to the variable.
    fn lent(&mut self, variable: u32, tys: &TyTable) -> Points {
        let (flow, start) = (self.flow, self.graph.start);
        let v = &self.variables[variable as usize];
        let is_borrow = |p: u32| match &flow.nodes[(p + start) as usize].event {
            Event::Use(place, Access::Borrow | Access::BorrowMut) => {
                // What a pointer points to is not a part of the variable.
                let is_pointer = |i: usize| {
                    let before = tys.kind(place.before(i));
                    matches!(before, TyKind::Ref(..) | TyKind::Ptr(..))
                };
                !(0..place.steps.len()).any(|i| place.steps[i].0 == Step::Deref && is_pointer(i))
            }
            _ => false,
        };
        let borrows = v.happens.iter().map(|h| h.0).filter(|&p| is_borrow(p));
        let mut open: Vec<u32> = borrows.collect();
        self.marks.clear();
        let mut out = Vec::new();
        while let Some(p) = open.pop() {
            for &q in self.graph.next.of(p) {
                if !self.marks.mark(q) {
                    continue;
                }
                out.push(q);
                let i = v.happens.partition_point(|h| h.0 < q);
                let mut here = v.happens[i..].iter().take_while(|h| h.0 == q);
                if here.all(|h| h.1.keeps_value()) {
                    open.push(q);
                }
            }
        }
        Points::new(out)
    }

    /// Whether the variable can have a value after what happens at `p`.
    pub fn is_filled_after(&mut self, variable: u32, p: u32) -> bool {
        let mut is_filled = self.filled(variable).contains(p);
        let happens = &self.variables[variable as usize].happens;
        let first = happens.partition_point(|h| h.0 < p);
        for (_, what) in happens[first..].iter().take_while(|h| h.0 == p) {
            is_filled = match what {
                Happens::Set { gives } => *gives,
                Happens::Move | Happens::Drop | Happens::End => false,
                Happens::Use | Happens::Relocate => is_filled,
            };
        }
        is_filled
    }

    fn dropped(&mut self, variable: u32) -> Rc<Points> {
        let v = &mut self.variables[variable as usize];
        if let Some(known) = &v.dropped {
            return Rc::clone(known);
        }
        let is_own = v.order.is_some();
        let filled = self.filled(variable);
        let panics = core::mem::take(&mut self.panics);
        let mut sources: Vec<u32> = Vec::new();
        if is_own {
            // A panic drops it.
            let after = panics.iter().copied();
            sources.extend(after.filter(|&p| self.is_filled_after(variable, p)));
        }
        self.panics = panics;
        let v = &mut self.variables[variable as usize];
        let happens = core::mem::take(&mut v.happens);
        let drops = happens.iter();
        let drops = drops.filter(|h| matches!(h.1, Happens::Drop | Happens::End));
        sources.extend(drops.map(|h| h.0).filter(|&p| filled.contains(p)));
        let points = self.before(&sources, &happens, true);
        let points = Rc::new(points.both(&filled));
        let v = &mut self.variables[variable as usize];
        v.happens = happens;
        v.dropped = Some(Rc::clone(&points));
        points
    }

    /// Where a value waits: on the ways from where it was made to where it is used, which pass
    /// neither of the two again.
    fn waits(&mut self, i: u32) -> Rc<Points> {
        if let Some(known) = &self.held_at[i as usize] {
            return Rc::clone(known);
        }
        let Held { from, to, .. } = self.held[i as usize];
        let (from, to) = (
            from.0 - self.graph.start,
            to.map(|p| p.0 - self.graph.start),
        );
        let mut out = to.to_vec();
        out.dedup();
        if out == [from] {
            out.clear();
        } else if out != [from + 1] || self.graph.prev.of(from + 1) != [from] {
            self.after.clear();
            self.after.mark(from);
            let mut open = alloc::vec![from];
            while let Some(p) = open.pop() {
                for &q in self.graph.next.of(p) {
                    if self.after.mark(q) && !to.contains(&q) {
                        open.push(q);
                    }
                }
            }
            self.marks.clear();
            self.marks.mark(from);
            to.iter().for_each(|&p| {
                self.marks.mark(p);
            });
            let mut next = 0;
            while let Some(&p) = out.get(next) {
                next += 1;
                for &q in self.graph.prev.of(p) {
                    if self.after.has(q) && self.marks.mark(q) {
                        out.push(q);
                    }
                }
            }
        }
        let points = Rc::new(Points::new(out));
        self.held_at[i as usize] = Some(Rc::clone(&points));
        points
    }

    /// The number of the first event of the variable at `p` or later.
    fn event_from(&self, variable: u32, p: u32) -> usize {
        let happens = &self.variables[variable as usize].happens;
        happens.partition_point(|h| h.0 < p)
    }

    /// The point of the event of the variable with this number.
    fn event(&self, variable: u32, number: usize) -> Option<u32> {
        let happens = &self.variables[variable as usize].happens;
        happens.get(number).map(|h| h.0)
    }

    pub fn points_of(&mut self, holder: Holder) -> Rc<Points> {
        match holder {
            Holder::Used(v) => self.used(v),
            Holder::Dropped(v) => self.dropped(v),
            Holder::Held(i) => self.waits(i),
        }
    }

    /// The points at which something with the lifetime `life` can still be used.
    fn points_with(&mut self, life: u32) -> Rc<Points> {
        if let Some(known) = self.held_with.get(&life) {
            return Rc::clone(known);
        }
        let holders = self.holders_of(&[life]).into_iter();
        let points: Vec<Rc<Points>> = holders.map(|h| self.points_of(h)).collect();
        let points = Rc::new(Points::in_any(&points));
        self.held_with.insert(life, Rc::clone(&points));
        points
    }

    /// The variables whose destructors can use what has one of the lifetimes that the last call of
    /// [`Self::reached`] has found.
    fn dropped_with_reached(&self) -> Vec<u32> {
        let own = self
            .droppers
            .iter()
            .filter(|(life, _)| self.lives.has(*life));
        let mut out: Vec<u32> = own.map(|(_, v)| *v).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Whether the destructor of the variable can use what has the lifetime `life`.
    pub fn is_dropped_with(&self, variable: u32, life: u32) -> bool {
        let holder = (life, Holder::Dropped(variable));
        self.holders.binary_search(&holder).is_ok()
    }

    /// The variable with this number.
    fn flow_root(&self, variable: u32) -> Option<Place> {
        let (at, _) = *self.variables[variable as usize].happens.first()?;
        match &self.flow.nodes[(at + self.graph.start) as usize].event {
            Event::Use(place, _)
            | Event::Name(place)
            | Event::End(place)
            | Event::Relocate(place)
            | Event::Drop(place) => Some(Place::new(place.root, place.of)),
            _ => None,
        }
    }

    /// Those who have one of `lives`.
    pub fn holders_of(&self, lives: &[u32]) -> Vec<Holder> {
        Self::found(&self.holders, lives)
    }

    /// The points at which values are used where they are made that have one of `lives`, each
    /// with the number of the lifetime in the list.
    pub fn instants(&self, lives: &[u32]) -> Vec<(u32, usize)> {
        let mut out = Vec::new();
        for (i, &life) in lives.iter().enumerate() {
            let first = self.instants.partition_point(|h| h.0 < life);
            let own = self.instants[first..].iter().take_while(|h| h.0 == life);
            out.extend(own.map(|&(_, p)| (p, i)));
        }
        out
    }

    /// What happens first at the point `p` with one of `holders`, or with the values that are used
    /// where they are made at `instants`.
    fn use_at(&self, p: u32, holders: &[Holder], instants: &[(u32, usize)]) -> Option<Later> {
        let span = self.flow.nodes[(p + self.graph.start) as usize].span;
        let happens = |v: u32| {
            let happens = &self.variables[v as usize].happens;
            let first = happens.partition_point(|h| h.0 < p);
            let here = happens[first..].iter().take_while(|h| h.0 == p);
            here.map(|h| h.1)
        };
        let is_use = |h: Happens| matches!(h, Happens::Use | Happens::Move);
        let is_end = |h: Happens| matches!(h, Happens::Drop | Happens::End);
        let is_used = |holder: &Holder| match *holder {
            Holder::Used(v) => happens(v).any(is_use),
            Holder::Dropped(_) => false,
            Holder::Held(i) => {
                let to = self.held[i as usize].to;
                to.contains(&Point(p + self.graph.start))
            }
        };
        if holders.iter().any(is_used) || instants.iter().any(|i| i.0 == p) {
            return Some(Later::Use(span));
        }
        holders.iter().find_map(|holder| match *holder {
            Holder::Dropped(v) if happens(v).any(is_end) => self.flow_root(v).map(Later::Drop),
            _ => None,
        })
    }

    /// Those whose types name `life`, and who do not need it.
    pub fn named_by(&self, life: u32) -> Vec<Holder> {
        Self::found(&self.named, &[life])
    }

    fn found(list: &[(u32, Holder)], lives: &[u32]) -> Vec<Holder> {
        let mut out = Vec::new();
        for &life in lives {
            let first = list.partition_point(|h| h.0 < life);
            let own = list[first..].iter().take_while(|h| h.0 == life);
            out.extend(own.map(|h| h.1));
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}

impl Borrows<'_, '_> {
    fn new_solver<'f>(&mut self, flow: &'f Flow, points: &Range<u32>) -> Solver<'f> {
        // Only loans and waits ask where something can be used.
        let is_wait = |w: &Wait| points.contains(&w.at.0);
        let has_points = !self.loans.is_empty() || flow.waits.iter().any(is_wait);
        let edges = match has_points {
            true => &flow.edges[self.first_edge()..],
            false => &[],
        };
        let graph = Graph::new(points, edges.iter().map(|(a, b)| (a.0, b.0)));
        let len = graph.len as usize;
        let own = self.first_life()..self.lives.origins.len() as u32;
        let universal = self.universal;
        let mut solver = Solver {
            flow,
            graph,
            variables: Vec::new(),
            numbers: HashMap::default(),
            held: core::mem::take(&mut self.held),
            held_at: Vec::new(),
            panics: Vec::new(),
            longer: Links::default(),
            flows: Vec::new(),
            holders: Vec::new(),
            held_with: HashMap::default(),
            instants: Vec::new(),
            droppers: Vec::new(),
            named: Vec::new(),
            marks: Marks::new(len),
            after: Marks::new(len),
            lives: Marks::new((own.end - own.start + universal) as usize),
            own,
            universal,
            deferred: Vec::new(),
            types: Vec::new(),
        };
        solver.held_at.resize(solver.held.len(), None);
        solver.deferred = self.choose(&solver);
        self.raise(&solver);
        let more = self.choose(&solver);
        solver.deferred.extend(more);
        let flows: Vec<(u32, u32)> = self
            .lives
            .flows
            .iter()
            .map(|f| (solver.number(f.longer), solver.number(f.shorter)))
            .collect();
        let count = solver.count();
        solver.longer = Links::new(count, flows.iter().copied());
        // In the order in which `Links` has them.
        let mut order: Vec<u32> = (0..flows.len() as u32).collect();
        order.sort_by_key(|&i| flows[i as usize].0);
        solver.flows = order;
        if !has_points {
            return solver;
        }
        self.find_variables(&mut solver, points);
        let is_own = |p: u32| !self.checked.iter().any(|r| r.contains(&p));
        let first = flow.panics.partition_point(|p| p.0 < points.start);
        let panics = flow.panics[first..].iter().map(|p| p.0);
        let panics = panics
            .take_while(|&p| p < points.end)
            .filter(|&p| is_own(p));
        solver.panics = panics.map(|p| p - points.start).collect();
        solver
    }

    /// A lifetime of a binder stands for all, also for `'static`. What is outside of the binder
    /// and has to outlive it has to be `'static`, or to outlive what the types of the binder show
    /// to be longer.
    fn raise(&mut self, solver: &Solver<'_>) {
        let own = solver.own.clone();
        let is_any = |s: &Self, at: u32| match s.lives.origins[at as usize] {
            Origin::Any(level) => Some(level),
            _ => None,
        };
        let all: Vec<(u32, u32)> = own.filter_map(|at| Some((at, is_any(self, at)?))).collect();
        if all.is_empty() {
            return;
        }
        let count = solver.count();
        let flows = self.lives.flows.iter();
        let flows = flows.map(|f| (solver.number(f.shorter), solver.number(f.longer)));
        let flows: Vec<(u32, u32)> = flows.collect();
        let mut order: Vec<u32> = (0..flows.len() as u32).collect();
        order.sort_by_key(|&i| flows[i as usize].0);
        let back = Links::new(count, flows.iter().copied());
        // What is known to outlive a lifetime of a binder.
        let mut above: HashMap<Life, Vec<Life>> = HashMap::default();
        for (&longer, shorter) in &self.outlived {
            for &any in shorter {
                above.entry(any).or_default().push(longer);
            }
        }
        let mut marks = Marks::new(count);
        for (at, level) in all {
            marks.clear();
            let any = Life::at(at as usize);
            let mut above = above.remove(&any).unwrap_or_default();
            above.sort_unstable();
            above.push(Life::STATIC);
            let first = solver.number(any);
            marks.mark(first);
            let mut open = alloc::vec![first];
            while let Some(n) = open.pop() {
                for edge in back.edges_of(n) {
                    let longer = back.target(edge);
                    if !marks.mark(longer) {
                        continue;
                    }
                    let life = solver.life(longer);
                    let is_outside = match self.lives.origins[life.index()] {
                        Origin::Open(of) => of < level,
                        Origin::Any(_) => false,
                        _ => true,
                    };
                    match is_outside {
                        true if self.is_known(life, any) => {}
                        true => {
                            self.lives.cause = self.lives.flows[order[edge] as usize].cause;
                            let reasons = above.iter().map(|&least| alloc::vec![(life, least)]);
                            self.lives.one_of(None, reasons.collect());
                        }
                        false => open.push(longer),
                    }
                }
            }
        }
    }

    /// Whether the variable is one of the body, or captured by it. A closure can name others
    /// without using them.
    fn has_variable(&self, root: Root) -> bool {
        let (Root::Local(id), Some(inside)) = (root, &self.inside) else {
            return true;
        };
        id.0 >= inside.first_local || inside.captures.iter().any(|c| c.place.local == id)
    }

    /// Finds what happens to each variable, and who has which lifetime.
    fn find_variables(&mut self, solver: &mut Solver<'_>, points: &Range<u32>) {
        let mut types: Vec<Typed> = Vec::new();
        let mut p = points.start;
        while p < points.end {
            // The bodies of closures have been checked.
            if let Some(inner) = self.checked.iter().find(|r| r.contains(&p)) {
                p = inner.end;
                continue;
            }
            let at = p - points.start;
            p += 1;
            let (place, happens) = match &solver.flow.nodes[at as usize + points.start as usize]
                .event
            {
                Event::Use(place, access) => {
                    let is_whole = place.steps.is_empty();
                    let happens = match access {
                        Access::Init | Access::Assign if is_whole => Happens::Set { gives: true },
                        Access::Take | Access::Move
                            if is_whole
                                && taken(self.cx, Access::Take, place.ty()) == Access::Move =>
                        {
                            Happens::Move
                        }
                        _ => Happens::Use,
                    };
                    (place, happens)
                }
                Event::Name(place) if !self.has_variable(place.root) => continue,
                Event::Name(place) => (place, Happens::Use),
                Event::End(place) => (place, Happens::End),
                Event::Relocate(place) => (place, Happens::Relocate),
                Event::Drop(place) => {
                    let is_whole = place.steps.is_empty();
                    let happens = if is_whole {
                        Happens::Drop
                    } else {
                        Happens::Use
                    };
                    (place, happens)
                }
                Event::Activate(loan) => {
                    let place = &self.loans[loan.0 as usize].place;
                    let number = solver.numbers.get(&place.root);
                    if let Some(&n) = number {
                        solver.variables[n as usize]
                            .happens
                            .push((at, Happens::Use));
                    }
                    continue;
                }
                Event::Declare(id) => {
                    let place = Place::new(Root::Local(*id), self.cx.sema.tys.unit);
                    let n = variable(solver, &mut types, &place, self);
                    let happens = Happens::Set { gives: false };
                    solver.variables[n as usize].happens.push((at, happens));
                    continue;
                }
                _ => continue,
            };
            if matches!(place.root, Root::Local(_) | Root::Slot(_)) {
                let n = variable(solver, &mut types, place, self);
                solver.variables[n as usize].happens.push((at, happens));
            }
        }
        for (root, &n) in &solver.numbers {
            solver.variables[n as usize].order = self.order.get(root).copied();
        }
        solver.types = types.iter().map(|of| of.ty).collect();
        for (n, of) in types.iter().enumerate() {
            if of.lives.is_empty() {
                continue;
            }
            if self.cx.sema.tys.has(of.ty, Self::HAS_BOUNDS) {
                self.add_named(solver, of.lives, Holder::Used(n as u32));
            }
            let needs = self.needs_of(*of);
            let dropped = match needs.is_empty() {
                true => None,
                false => self.positions_of_drop(of.ty),
            };
            for (life, i) in needs {
                if life.is_bound() || solver.is_new(life) {
                    continue;
                }
                let number = solver.number(life);
                solver.holders.push((number, Holder::Used(n as u32)));
                if dropped.as_ref().is_some_and(|d| d.positions[i]) {
                    solver.holders.push((number, Holder::Dropped(n as u32)));
                }
            }
        }
        for i in 0..solver.held.len() {
            let (held, holder) = (solver.held[i], Holder::Held(i as u32));
            for &life in self.lives_of(held.lives) {
                if !life.is_bound() {
                    let number = solver.number(life);
                    solver.holders.push((number, holder));
                }
            }
            if held.named != held.lives {
                self.add_named(solver, held.named, holder);
            }
        }
        solver.holders.sort_unstable();
        solver.holders.dedup();
        for &(life, holder) in &solver.holders {
            match holder {
                Holder::Used(_) => {}
                Holder::Dropped(v) => solver.droppers.push((life, v)),
                Holder::Held(h) => {
                    let Held { from, to, .. } = solver.held[h as usize];
                    if to[0] == from {
                        solver.instants.push((life, from.0 - points.start));
                    }
                }
            }
        }
        solver.named.sort_unstable();
        solver.named.dedup();
    }

    fn add_named(&self, solver: &mut Solver<'_>, lives: List, holder: Holder) {
        let lives = self.lives_of(lives).iter().copied();
        for life in lives.filter(|l| !l.is_bound()) {
            let number = solver.number(life);
            solver.named.push((number, holder));
        }
    }

    /// Checks the body with these points, and all that belongs to it. The result is what it
    /// demands of the lifetimes of the closure that it is the body of.
    pub(super) fn solve(&mut self, flow: &Flow, points: Range<u32>) -> Solved {
        let mut solver = self.new_solver(flow, &points);
        #[cfg(feature = "codegen_test")]
        self.dump(&solver);
        let demands = self.check_universal(&mut solver);
        if self.relied.is_some() {
            return Solved {
                demands,
                choices: solver.deferred,
                held: None,
            };
        }
        let mut conflicts = Vec::new();
        for i in 0..self.loans.len() {
            self.check_loan(&mut solver, i, &mut conflicts);
        }
        self.report(&mut solver, conflicts);
        let held = self.held_at_waits(&mut solver);
        Solved {
            demands,
            choices: solver.deferred,
            held: Some(held),
        }
    }

    /// The types of what the body can hold at the points where it waits: variables and
    /// temporaries that are used or dropped later, or to which there can be a reference.
    fn held_at_waits(&mut self, solver: &mut Solver<'_>) -> Vec<Ty> {
        let flow = solver.flow;
        let start = solver.graph.start;
        let own = start..start + solver.graph.len;
        let is_own = |p: u32| own.contains(&p) && !self.checked.iter().any(|r| r.contains(&p));
        let waits = flow.waits.iter().filter(|w| is_own(w.at.0));
        let waits: Vec<_> = waits.collect();
        let mut out: Vec<Ty> = waits.iter().flat_map(|w| &w.types).copied().collect();
        let first = self.inside.as_ref().map_or(0, |i| i.first_local);
        let roots: Vec<(Root, u32)> = solver.numbers.iter().map(|(r, n)| (*r, *n)).collect();
        for (root, n) in roots {
            // What the coroutine has captured is a part of it anyway, and promoted constants are
            // in no scope.
            let is_captured = matches!(root, Root::Local(id) if id.0 < first);
            let is_promoted = solver.variables[n as usize].order.is_none();
            if waits.is_empty() || is_captured || is_promoted {
                continue;
            }
            let ty = solver.types[n as usize];
            let filled = solver.filled(n);
            let mut at = waits.iter().map(|w| w.at.0 - start);
            let is_held = |s: &mut Self, solver: &mut Solver<'_>, p: u32| {
                filled.contains(p)
                    && (solver.used(n).contains(p)
                        || solver.lent(n, &s.cx.sema.tys).contains(p)
                        || s.is_dropped(ty) && solver.dropped(n).contains(p))
            };
            if at.any(|p| is_held(self, solver, p)) {
                out.push(ty);
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Finds the accesses that conflict with the loan `i` while it is needed.
    fn check_loan(&mut self, solver: &mut Solver<'_>, i: usize, out: &mut Vec<Conflict>) {
        let (root, start, life) = {
            let loan = &self.loans[i];
            (loan.place.root, loan.at.0 - solver.graph.start, loan.life)
        };
        let Some(&variable) = solver.numbers.get(&root) else {
            return;
        };
        let mut found: Vec<u32> = Vec::new();
        let mut needed: Option<Needed> = None;
        // What is before the borrow, and the borrow itself, matter if a loop leads there again.
        let first = solver.graph.loops.start_of(start).unwrap_or(start + 1);
        let mut next = solver.event_from(variable, first);
        while let Some(p) = solver.event(variable, next) {
            if let Some(needed) = &needed {
                let Some(at) = needed.next_from(p) else {
                    break;
                };
                if at > p {
                    next = solver.event_from(variable, at);
                    continue;
                }
            }
            if self.conflicts_at(solver, p, i) {
                // Most loans have nothing that they could conflict with.
                if needed.is_none() {
                    needed = Some(self.needed(solver, life));
                    continue;
                }
                found.push(p);
            }
            next += 1;
        }
        let ends = self.ends_with_variable(solver, variable, i);
        if needed.is_none() && ends {
            needed = Some(self.needed(solver, life));
        }
        let Some(needed) = needed else {
            return;
        };
        let later: Vec<u32> = match ends {
            true => self.dropped_later(solver, variable, &needed.droppers),
            false => Vec::new(),
        };
        if found.is_empty() && !(ends && needed.is_universal) && later.is_empty() {
            return;
        }
        // The points up to which the loan is needed all the way.
        solver.marks.clear();
        let mut open = alloc::vec![start];
        let mut activated: Vec<u32> = Vec::new();
        while let Some(p) = open.pop() {
            if p != start && self.is_ended_at(solver, p, i) {
                activated.extend(self.reserved_over(solver, p, i));
                continue;
            }
            for k in solver.graph.next.edges_of(p) {
                let q = solver.graph.next.target(k);
                if needed.is_at(q) && solver.marks.mark(q) {
                    open.push(q);
                }
            }
        }
        found.retain(|&p| solver.marks.has(p));
        activated.retain(|&p| needed.is_at(p) && !found.contains(&p));
        found.extend(activated);
        let mut lost: Vec<u32> = Vec::new();
        if found.is_empty() && ends && (needed.is_universal || !later.is_empty()) {
            let is_there = |s: &Self, p: u32| {
                p == start || solver.marks.has(p) && !s.is_ended_at(solver, p, i)
            };
            let panics = solver.panics.iter().copied();
            lost = panics.filter(|&p| is_there(self, p)).collect();
            if !needed.is_universal {
                lost.retain(|&p| {
                    solver.is_filled_after(variable, p)
                        && later.iter().any(|&v| solver.is_filled_after(v, p))
                });
            }
        }
        if found.is_empty() && lost.is_empty() {
            return;
        }
        let lists = (&mut found, &mut lost);
        self.keep_needed(solver, i, &needed.reached, lists, &later);
        let conflict = |p: u32, is_after: bool| Conflict {
            loan: LoanId(i as u32),
            point: p + solver.graph.start,
            is_after,
        };
        out.extend(found.into_iter().map(|p| conflict(p, false)));
        out.extend(lost.first().map(|&p| conflict(p, true)));
    }

    /// Who has a reference with the lifetime `life`, and where.
    fn needed(&mut self, solver: &mut Solver<'_>, life: Life) -> Needed {
        let reached = solver.reached(life);
        let droppers = solver.dropped_with_reached();
        if reached.iter().any(|&l| self.is_universal(solver.life(l))) {
            return Needed {
                reached,
                is_universal: true,
                points: Points::default(),
                droppers,
            };
        }
        let points = reached.iter().map(|&l| solver.points_with(l));
        let points: Vec<Rc<Points>> = points.collect();
        let mut points = Points::in_any(&points);
        if let Some(named) = self.named_until_needed(solver, &reached, &points) {
            points = Points::in_any(&[Rc::new(points), Rc::new(named)]);
        }
        Needed {
            reached,
            is_universal: false,
            points,
            droppers,
        }
    }

    /// What needs a loan with the lifetime `life` first after the point `at`.
    pub(super) fn later(&mut self, solver: &mut Solver<'_>, life: Life, at: u32) -> Option<Later> {
        let needed = self.needed(solver, life);
        let holders = solver.holders_of(&needed.reached);
        let instants = solver.instants(&needed.reached);
        solver.marks.clear();
        let mut open = alloc::vec![at - solver.graph.start];
        let mut next = 0;
        while let Some(&p) = open.get(next) {
            next += 1;
            for &q in solver.graph.next.of(p) {
                if !needed.is_at(q) || !solver.marks.mark(q) {
                    continue;
                }
                let found = solver.use_at(q, &holders, &instants);
                if found.is_some() {
                    return found;
                }
                open.push(q);
            }
        }
        None
    }

    /// The points at which only the type of a value names one of the lifetimes `reached`, and
    /// from which that goes on up to one of `needed`. A lifetime does not end and begin again.
    fn named_until_needed(
        &mut self,
        solver: &mut Solver<'_>,
        reached: &[u32],
        needed: &Points,
    ) -> Option<Points> {
        if solver.named.is_empty() {
            return None;
        }
        let holders = reached.iter().flat_map(|&l| solver.named_by(l));
        let holders: Vec<Holder> = holders.collect();
        let points = holders.into_iter().map(|h| solver.points_of(h));
        let named: Vec<Rc<Points>> = points.collect();
        let named = Points::in_any(&named);
        if named.is_empty() {
            return None;
        }
        let mut open: Vec<u32> = needed.iter().collect();
        let mut out = Vec::new();
        solver.marks.clear();
        for (p, _) in solver.instants(reached) {
            if named.contains(p) && !needed.contains(p) && solver.marks.mark(p) {
                out.push(p);
            }
            open.push(p);
        }
        while let Some(p) = open.pop() {
            for k in solver.graph.prev.edges_of(p) {
                let q = solver.graph.prev.target(k);
                if named.contains(q) && !needed.contains(q) && solver.marks.mark(q) {
                    out.push(q);
                    open.push(q);
                }
            }
        }
        Some(Points::new(out))
    }

    /// The point at which a call uses a mutable borrow that it has reserved before the point `p`,
    /// if that conflicts with the loan `i`. What happens at `p` ends both: from there on the
    /// path leads to other memory, but the two have the old one.
    pub(super) fn reserved_over(&mut self, solver: &Solver<'_>, p: u32, i: usize) -> Option<u32> {
        let at = p + solver.graph.start;
        let reserved = |l: &Loan| match l.active {
            Active::From(end) if l.at.0 < at && at < end.0 => Some(end.0),
            _ => None,
        };
        let loans = self.loans.iter().enumerate();
        let loans = loans.filter_map(|(r, l)| Some((r, reserved(l)?)));
        let loans: Vec<(usize, u32)> = loans.collect();
        let end = loans.into_iter().find(|&(r, _)| {
            let place = self.loans[r].place.clone();
            r != i
                && self.is_ended_at(solver, p, r)
                && self.conflicts(&place, (Effect::Write, Reach::Deep), i, false)
        });
        Some(end?.1 - solver.graph.start)
    }

    /// Whether the loan `i` is of memory that ends with the variable that it is a part of.
    fn ends_with_variable(&mut self, solver: &Solver<'_>, variable: u32, i: usize) -> bool {
        if solver.variables[variable as usize].order.is_none() {
            return false;
        }
        let of = &self.loans[i].place;
        let whole = Place::new(of.root, of.of);
        self.is_lost_with(&whole, i)
    }

    /// Whether the loan `i` is of something that is gone when the value in `place` is dropped and
    /// its memory ends.
    fn is_lost_with(&mut self, place: &Place, i: usize) -> bool {
        let reach = match self.is_dropped(place.ty()) {
            true => Reach::Owned,
            false => Reach::Shallow,
        };
        self.conflicts(place, (Effect::Write, reach), i, true)
    }

    /// Those of `droppers` whose destructors run after that of `variable` when a panic leaves the
    /// body.
    fn dropped_later(&mut self, solver: &Solver<'_>, variable: u32, droppers: &[u32]) -> Vec<u32> {
        let of = |v: u32| solver.variables[v as usize].order;
        let later = droppers.iter().copied();
        let later = later.filter(|&v| of(v).is_some_and(|o| Some(o) < of(variable)));
        let later: Vec<u32> = later.collect();
        // The memory of a variable without a destructor is still there then.
        let own = solver.flow_root(variable);
        match later.is_empty() || !own.is_some_and(|of| self.is_dropped(self.type_of(&of).ty)) {
            true => Vec::new(),
            false => later,
        }
    }

    /// Whether what happens at the point `p` of the body conflicts with the loan `i`.
    fn conflicts_at(&mut self, solver: &Solver<'_>, p: u32, i: usize) -> bool {
        let at = p + solver.graph.start;
        let is_exclusive = self.loans[i].is_exclusive(at);
        let node = &solver.flow.nodes[at as usize];
        let (place, access) = match &node.event {
            Event::Use(_, Access::Init) => return false,
            Event::Use(place, access) => (place, taken(self.cx, *access, place.ty())),
            Event::End(place) => {
                let place = place.clone();
                return self.is_lost_with(&place, i);
            }
            Event::Drop(place) => {
                let (place, how) = (place.clone(), (Effect::Write, Reach::Owned));
                return self.conflicts(&place, how, i, is_exclusive);
            }
            Event::Relocate(place) => {
                let (place, how) = (place.clone(), (Effect::Write, Reach::Shallow));
                return self.conflicts(&place, how, i, is_exclusive);
            }
            Event::Activate(loan) => {
                if loan.0 as usize == i {
                    return false;
                }
                let place = self.loans[loan.0 as usize].place.clone();
                return self.conflicts(&place, (Effect::Write, Reach::Deep), i, is_exclusive);
            }
            _ => return false,
        };
        // Whether the value is there for the next look is a question of moves.
        if matches!(access, Access::Move | Access::Take) && self.loans[i].examined.is_some() {
            return false;
        }
        let how = match access {
            Access::Read | Access::Borrow => (Effect::Read, Reach::Deep),
            Access::Inspect => (Effect::Read, Reach::Shallow),
            Access::BorrowMut | Access::Move | Access::Take => (Effect::Write, Reach::Deep),
            Access::Assign | Access::Init => (Effect::Write, Reach::Shallow),
        };
        self.conflicts(place, how, i, is_exclusive)
    }

    /// Whether the loan `i` has nothing to do any longer with its place after the point `p`.
    pub(super) fn is_ended_at(&self, solver: &Solver<'_>, p: u32, i: usize) -> bool {
        match &solver.flow.nodes[(p + solver.graph.start) as usize].event {
            Event::Use(place, access) => self.is_ended_by(place, *access, i),
            Event::Declare(id) => self.loans[i].place.root == Root::Local(*id),
            Event::End(place) => place.steps.is_empty() && place.root == self.loans[i].place.root,
            _ => false,
        }
    }

    /// Whether what holds for the lifetime holds outside of the body.
    pub(super) fn is_universal(&self, life: Life) -> bool {
        matches!(
            self.lives.origins[life.index()],
            Origin::Static
                | Origin::Param(_)
                | Origin::OfType(_)
                | Origin::OfArgument(_)
                | Origin::Slot(_)
                | Origin::Outer(_)
                | Origin::Hidden(_)
        )
    }

    /// Whether it is the borrow for which something calls a closure.
    pub(super) fn is_of_call(&self, life: Life) -> bool {
        let is_slot = |o: &Origin| matches!(o, Origin::Slot(Slot::Call | Slot::Own));
        !life.is_bound() && is_slot(&self.lives.origins[life.index()])
    }

    /// What a lifetime for which that holds is outside of the body of a closure.
    pub(super) fn end_of(&self, life: Life) -> End {
        debug_assert!(self.is_universal(life), "{life:?} is only in the body");
        // Those from before the body belong to what is around it, which can be a closure, too.
        let first = self.inside.as_ref().map_or(0, |inside| inside.first_life);
        match self.lives.origins[life.index()] {
            Origin::Slot(slot) if life.index() >= first as usize => End::Of(slot),
            Origin::Outer(outer) if life.index() >= first as usize => End::Outer(outer),
            _ => End::Outer(life),
        }
    }

    /// Whether the declarations tell all that is known of the lifetime.
    fn is_declared(&self, life: Life) -> bool {
        let origin = self.lives.origins[life.index()];
        self.is_universal(life) && !matches!(origin, Origin::Slot(_) | Origin::Outer(_))
    }

    /// Checks that the lifetimes of the declaration outlive those that they have to, and finds
    /// what a closure demands.
    fn check_universal(&mut self, solver: &mut Solver<'_>) -> Vec<Demand> {
        let mut demands: Vec<(Life, Life, Demand)> = Vec::new();
        let own = solver.own.clone();
        let first = 0..solver.universal;
        for at in first.chain(own) {
            let life = Life::at(at as usize);
            let origin = self.lives.origins[at as usize];
            if let Origin::Any(level) = origin {
                self.check_for_all(solver, life, level);
                continue;
            }
            if at == 0 || !self.is_universal(life) {
                continue;
            }
            for n in solver.reached(life) {
                let other = solver.life(n);
                if other == life || !self.is_universal(other) {
                    continue;
                }
                let (a, b) = (self.end_of(life), self.end_of(other));
                match (a, b) {
                    (End::Outer(a), End::Outer(b))
                        if self.is_declared(life) && self.is_declared(other) =>
                    {
                        if !self.is_known(a, b) && !self.is_concluded(a, b) {
                            self.too_short(solver, a, b);
                        }
                    }
                    (_, End::Of(Slot::Call | Slot::Own)) => {}
                    _ if self.is_known(life, other) => {}
                    (longer, shorter) => {
                        let Cause { span, why, .. } = self.blamed(solver, life, other);
                        if self.stays_inside(longer) {
                            let id = self.inside.as_ref().map(|i| i.id);
                            id.into_iter().for_each(|id| self.escapes_body(id, span));
                            continue;
                        }
                        let demand = Demand {
                            longer,
                            shorter,
                            span,
                            is_returned: why == Why::Returned,
                        };
                        demands.push((life, other, demand));
                    }
                }
            }
        }
        let mut demands = self.without_implied(demands);
        demands.sort_unstable();
        demands.dedup();
        demands
    }

    /// Leaves out each demand on the signature that follows from those that are left and from
    /// what is known. A result would seem to depend on more parameters otherwise. Whoever makes
    /// the closure meets the others, which its calls have nothing to do with.
    fn without_implied(&self, demands: Vec<(Life, Life, Demand)>) -> Vec<Demand> {
        let mut left: HashMap<Life, Vec<Life>> = HashMap::default();
        for &(longer, shorter, _) in &demands {
            left.entry(longer).or_default().push(shorter);
        }
        let mut out = Vec::with_capacity(demands.len());
        for (longer, shorter, demand) in demands {
            let is_of_call = [demand.longer, demand.shorter]
                .iter()
                .any(End::is_of_signature);
            if !is_of_call || !self.follows(&left, longer, shorter) {
                out.push(demand);
            } else if let Some(own) = left.get_mut(&longer) {
                own.retain(|l| *l != shorter);
            }
        }
        out
    }

    /// Whether what is known and the demands `left`, apart from this one, tell that `longer`
    /// outlives `shorter`.
    fn follows(&self, left: &HashMap<Life, Vec<Life>>, longer: Life, shorter: Life) -> bool {
        let mut seen = alloc::vec![longer];
        let mut next = 0;
        while let Some(&at) = seen.get(next) {
            next += 1;
            let demanded = left.get(&at).into_iter().flatten();
            let known = self.outlived.get(&at).into_iter().flatten();
            // What a call takes does not have to outlive all that it gives.
            let known = known.filter(|l| !self.is_of_call(**l));
            for &to in demanded.chain(known) {
                if (at, to) == (longer, shorter) {
                    continue;
                }
                if to == shorter || to == Life::STATIC {
                    return true;
                }
                if !seen.contains(&to) {
                    seen.push(to);
                }
            }
        }
        false
    }

    /// Checks that whatever `life` stands for, a lifetime of a binder of this level, outlives
    /// what it has to.
    fn check_for_all(&mut self, solver: &mut Solver<'_>, life: Life, level: u32) {
        let is_met = |s: &Self, other: Life| match s.lives.origins[other.index()] {
            // It can depend on the lifetime of the binder.
            Origin::Open(of) if of >= level => true,
            _ => s.is_known(life, other),
        };
        let reached = solver.reached(life).into_iter();
        let (met, unmet): (Vec<u32>, Vec<u32>) =
            reached.partition(|&n| is_met(self, solver.life(n)));
        if unmet.is_empty() {
            return;
        }
        let implied = self.implied_past(solver, life, &met);
        for n in unmet.into_iter().filter(|n| !implied.contains(n)) {
            self.not_general(solver, life, solver.life(n));
        }
    }

    /// What `life` outlives because something in `met`, which it does outlive, is known to
    /// outlive others, and what those have to outlive, and so on.
    fn implied_past(&self, solver: &mut Solver<'_>, life: Life, met: &[u32]) -> Vec<u32> {
        let mut implied: Vec<u32> = Vec::new();
        loop {
            let from = met.iter().chain(&implied);
            let known = from.map(|&n| self.outlived.get(&solver.life(n)));
            let mut known: Vec<Life> = known.flatten().flatten().copied().collect();
            let mut next = 0;
            while let Some(at) = known.get(next) {
                next += 1;
                // Of what is around the body, only what is known counts.
                if !solver.has(*at) {
                    let more = self.outlived.get(at).into_iter().flatten().copied();
                    let more: Vec<Life> = more.filter(|l| !known.contains(l)).collect();
                    known.extend(more);
                }
            }
            known.retain(|l| solver.has(*l));
            let all = solver.reached_past(&known, Some(life));
            if all.len() == implied.len() {
                return implied;
            }
            implied = all;
        }
    }

    /// Whether the declarations tell that `longer` outlives `shorter`.
    pub(super) fn is_known(&self, longer: Life, shorter: Life) -> bool {
        is_told(&self.outlived, longer, shorter)
    }
}

/// Whether `outlived`, which has for each lifetime some that it outlives, tells that `longer`
/// outlives `shorter`.
pub(super) fn is_told(outlived: &HashMap<Life, Vec<Life>>, longer: Life, shorter: Life) -> bool {
    let mut open = alloc::vec![longer];
    let mut seen: Vec<Life> = Vec::new();
    while let Some(at) = open.pop() {
        if at == shorter || at == Life::STATIC {
            return true;
        }
        if !seen.contains(&at) {
            seen.push(at);
            open.extend(outlived.get(&at).into_iter().flatten());
        }
    }
    false
}

/// The number of the variable that `place` is a part of.
fn variable(
    solver: &mut Solver<'_>,
    types: &mut Vec<Typed>,
    place: &Place,
    borrows: &Borrows<'_, '_>,
) -> u32 {
    if let Some(&n) = solver.numbers.get(&place.root) {
        return n;
    }
    let n = solver.variables.len() as u32;
    solver.variables.push(Variable::default());
    types.push(borrows.type_of(place));
    solver.numbers.insert(place.root, n);
    n
}
