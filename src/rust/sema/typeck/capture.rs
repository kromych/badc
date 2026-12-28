//! What closures and `async` blocks capture, and how: the shortest of the places of the bodies
//! around them that they use.

use alloc::rc::Rc;
use alloc::vec::Vec;

use crate::hash::HashMap;

use super::body::*;
use super::defs::*;
use super::flow::{self, Access, ClosureCall, Event, Flow, Point, Region, Root};
use super::select::{Cx, Holds};
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::span::Span;

/// How a place is used, from the weakest use to the strongest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Mode {
    Ref,
    Mut,
    Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Step {
    Deref,
    Field(u32),
}

/// A variable, or the part of it that dereferences and fields reach.
#[derive(Debug, Clone)]
pub(crate) struct Place {
    pub local: LocalId,
    pub steps: Vec<Step>,
    /// The type of the variable, and the type after each step.
    pub types: Vec<Ty>,
}

#[derive(Debug, Clone)]
pub(crate) struct Capture {
    pub place: Place,
    pub mode: Mode,
    /// The first use in the closure that needs this mode.
    pub used_at: Span,
}

impl Place {
    pub fn ty(&self) -> Ty {
        self.types[self.types.len() - 1]
    }

    /// Whether `part` is the place or a part of it.
    fn contains(&self, part: &Place) -> bool {
        self.local == part.local && part.steps.starts_with(&self.steps)
    }

    fn truncate(&mut self, len: usize) {
        self.steps.truncate(len);
        self.types.truncate(len + 1);
    }

    /// The place for the flow of the body around the closure.
    pub(super) fn used(&self, cx: &mut Cx<'_>) -> flow::Place {
        let mut steps = Vec::with_capacity(self.steps.len());
        for (i, s) in self.steps.iter().enumerate() {
            let step = match s {
                Step::Deref => flow::Step::Deref,
                Step::Field(n) => {
                    let of = self.types[i];
                    if has_only_variant(cx, of) {
                        steps.push((flow::Step::Variant(0), of.into()));
                    }
                    flow::Step::Field(*n)
                }
            };
            steps.push((step, self.types[i + 1].into()));
        }
        flow::Place {
            root: Root::Local(self.local),
            of: self.types[0].into(),
            steps,
        }
    }
}

impl Capture {
    /// The type of the field that holds the capture.
    pub fn field_ty(&self, tys: &mut TyTable) -> Ty {
        let ty = self.place.ty();
        match self.mode {
            Mode::Value => ty,
            Mode::Ref => tys.reference(false, ty),
            Mode::Mut => tys.reference(true, ty),
        }
    }
}

/// The captures of one closure so far.
struct Uses<'u, 'a> {
    cx: &'u mut Cx<'a>,
    region: &'u Region,
    own: core::ops::Range<u32>,
    uses: Vec<Capture>,
    kind: FnKind,
}

/// Records the captures of every closure in the body of `owner`. The result is how those that
/// the body calls are called.
pub(super) fn analyze(
    cx: &mut Cx<'_>,
    out: &BodyTypes,
    owner: Option<DefId>,
    flow: &Flow,
) -> Vec<(Key, FnKind)> {
    // From here on the closures are looked up among the finished ones.
    cx.closures.clear();
    // The regions inside of others come first.
    let region_of = |p: Point| flow.regions.iter().find(|r| r.points.contains(&p.0));
    let waiting = flow.waits.iter().filter_map(|w| region_of(w.at));
    let waiting: Vec<u32> = waiting.map(|r| r.id).collect();
    let mut inner: HashMap<u32, u32> = HashMap::default();
    for region in &flow.regions {
        let info = &out.closures[&region.id];
        let mut uses = Uses {
            cx,
            region,
            own: info.locals.clone(),
            uses: Vec::new(),
            kind: FnKind::Fn,
        };
        for i in region.owned.clone() {
            let (root, ty) = (Root::Local(LocalId(i)), out.locals[i as usize].ty);
            uses.record(&flow::Place::new(root, ty), Mode::Value, Span::DUMMY);
        }
        let mut i = region.points.start;
        while i < region.points.end {
            // What an inner closure captures counts where the closure is made.
            if let Some(&end) = inner.get(&i) {
                i = end;
                continue;
            }
            let node = &flow.nodes[i as usize];
            match &node.event {
                Event::Use(place, access) => uses.used(place, *access, node.span),
                Event::Call(call) => {
                    let access = call_access(uses.cx, out, call);
                    uses.used(&call.place, access, node.span);
                }
                Event::Capture(id) => uses.capture(*id),
                Event::None
                | Event::Name(_)
                | Event::Declare(_)
                | Event::Drop(_)
                | Event::End(_)
                | Event::Relocate(_)
                | Event::Activate(_) => {}
            }
            i += 1;
        }
        // The variables that the closure names without a use come last.
        if !region.is_precise {
            for &id in &info.names {
                let ty = out.locals[id.0 as usize].ty;
                uses.record(
                    &flow::Place::new(Root::Local(id), ty),
                    Mode::Ref,
                    Span::DUMMY,
                );
            }
        }
        inner.insert(region.points.start, region.points.end);
        let (kind, captures) = (uses.kind, shortest(uses.uses).into());
        let mut def = ClosureDef {
            params: info.params.clone(),
            ret: info.ret,
            kind,
            captures,
            futures: info.futures,
            is_lending: false,
            owner,
            waits: info.waits,
            source: info.source.clone(),
            held: (!waiting.contains(&region.id)).then(|| Rc::new([]) as Rc<[Ty]>),
        };
        if let Some(f) = info.futures {
            def.is_lending = futures(cx, f, &info.locals, &def);
        }
        cx.sema.defs.closures.insert(region.id, Rc::new(def));
    }
    let mut calls = Vec::new();
    for node in &flow.nodes {
        if let Event::Call(call) = &node.event {
            calls.push((call.callee, call_kind(cx, out, call)));
        }
    }
    calls
}

/// Records what the futures of the async closure `def` capture. That is what the body uses, or
/// all that the closure has captured if the call consumes the closure and a future could not
/// borrow from it otherwise. The variables of the closure are `own`. The result is whether the
/// closure is lending.
fn futures(cx: &mut Cx<'_>, ids: Futures, own: &core::ops::Range<u32>, def: &ClosureDef) -> bool {
    let Some(body) = cx.sema.defs.closures.get(&ids.lent).cloned() else {
        return false;
    };
    let is_argument = |c: &&Capture| own.contains(&c.place.local.0);
    let mut used = body.captures.iter().filter(|c| !is_argument(c));
    let is_lending = used.any(|u| lends(cx, &def.captures, u));
    let arguments = body.captures.iter().filter(is_argument);
    let all: Rc<[Capture]> = arguments.chain(def.captures.iter()).cloned().collect();
    let is_consumed = def.kind == FnKind::FnOnce;
    for (id, owns) in [
        (ids.lent, is_consumed),
        (ids.owned, is_consumed || is_lending),
    ] {
        let captures = Rc::clone(if owns { &all } else { &body.captures });
        let future = ClosureDef {
            captures,
            ..ClosureDef::clone(&body)
        };
        cx.sema.defs.closures.insert(id, Rc::new(future));
    }
    is_lending
}

/// Whether the future that captures `used` borrows it from the closure with the captures `of`.
/// It does not if a shared reference leads there, of which the future gets a copy.
fn lends(cx: &Cx<'_>, of: &[Capture], used: &Capture) -> bool {
    let (place, mode) = (&used.place, used.mode);
    let holds = |c: &&Capture| c.place.contains(place);
    let Some(holder) = of.iter().find(holds) else {
        return false;
    };
    let is_shared = |i: usize| {
        place.steps[i] == Step::Deref && matches!(cx.kind(place.types[i]), TyKind::Ref(false, _))
    };
    let mut rest = holder.place.steps.len()..place.steps.len();
    mode == Mode::Mut || holder.mode == Mode::Value && !rest.any(is_shared)
}

/// The trait by which `call` calls a closure, whose analysis is over.
fn call_kind(cx: &Cx<'_>, out: &BodyTypes, call: &ClosureCall) -> FnKind {
    let def = match cx.kind(call.place.ty()) {
        TyKind::Closure(id, _) => cx.sema.defs.closures.get(&id),
        _ => None,
    };
    let Some(def) = def else {
        return FnKind::Fn;
    };
    let by = out.calls.get(&call.callee).map(|c| c.by);
    let has_only_once = def.is_lending && by == Some(CallBy::Trait(Family::Plain));
    match call.is_last || has_only_once {
        true => FnKind::FnOnce,
        false => def.kind,
    }
}

/// How `call` uses the closure.
pub(super) fn call_access(cx: &mut Cx<'_>, out: &BodyTypes, call: &ClosureCall) -> Access {
    match call_kind(cx, out, call) {
        FnKind::Fn => Access::Borrow,
        FnKind::FnMut => Access::BorrowMut,
        FnKind::FnOnce => taken(cx, Access::Take, call.place.ty()),
    }
}

/// The captures of the closure or coroutine `id`, whose analysis is over.
pub(super) fn captures_of(cx: &Cx<'_>, id: u32) -> Rc<[Capture]> {
    let def = cx.sema.defs.closures.get(&id);
    def.map_or_else(|| Rc::from([]), |d| Rc::clone(&d.captures))
}

/// Whether taking a value of type `ty` reads or moves it.
pub(super) fn taken(cx: &mut Cx<'_>, access: Access, ty: Ty) -> Access {
    match access {
        Access::Take if is_copy(cx, ty) => Access::Read,
        Access::Take => Access::Move,
        _ => access,
    }
}

pub(super) fn is_copy(cx: &mut Cx<'_>, ty: Ty) -> bool {
    let Some(trait_id) = cx.lang.copy else {
        return false;
    };
    let args = Rc::new([Arg::Ty(ty)]);
    cx.holds(&Pred::Trait(TraitRef { trait_id, args }), 0) == Holds::Yes
}

/// Whether the type is an enum with one variant.
fn has_only_variant(cx: &mut Cx<'_>, ty: Ty) -> bool {
    match cx.kind(ty) {
        TyKind::Adt(id, _) => {
            let info = cx.sema.adt_info(id);
            info.is_ok_and(|i| i.kind == AdtKind::Enum && i.variants.len() == 1)
        }
        _ => false,
    }
}

/// Whether the type has a destructor of its own.
pub(super) fn has_destructor(cx: &mut Cx<'_>, ty: Ty) -> bool {
    match (cx.kind(ty), cx.lang.drop) {
        (TyKind::Adt(id, _), Some(drop)) => {
            let impls = cx.sema.impls_for(drop, Some(Head::Adt(id)), false);
            !impls.is_empty()
        }
        _ => false,
    }
}

impl Uses<'_, '_> {
    /// Making an inner closure uses what it captures.
    fn capture(&mut self, id: u32) {
        for c in captures_of(self.cx, id).iter() {
            let mode = match c.mode {
                Mode::Value if is_copy(self.cx, c.place.ty()) => Mode::Ref,
                mode => mode,
            };
            let used = c.place.used(self.cx);
            self.record(&used, mode, c.used_at);
        }
    }

    fn used(&mut self, place: &flow::Place, access: Access, at: Span) {
        let mode = match taken(self.cx, access, place.ty()) {
            Access::Read | Access::Inspect | Access::Borrow => Mode::Ref,
            Access::BorrowMut | Access::Assign => Mode::Mut,
            Access::Move | Access::Take => Mode::Value,
            Access::Init => return,
        };
        self.record(place, mode, at);
    }

    /// Records a use of a place that the closure does not own.
    fn record(&mut self, used: &flow::Place, mode: Mode, used_at: Span) {
        let Some((mut place, is_raw)) = self.captured(used) else {
            return;
        };
        let mut mode = mode;
        // The target of a raw pointer has its own mutability.
        if is_raw && mode == Mode::Mut {
            mode = Mode::Ref;
        }
        // Behind a shared reference the target is as good as its fields.
        if mode == Mode::Ref
            && let Some(i) = place.steps.iter().rposition(|s| *s == Step::Deref)
            && matches!(self.cx.kind(place.types[i]), TyKind::Ref(false, _))
        {
            place.truncate(i + 1);
        }
        let kind = match mode {
            Mode::Ref => FnKind::Fn,
            Mode::Mut => FnKind::FnMut,
            Mode::Value => FnKind::FnOnce,
        };
        if !self.region.is_precise {
            place.truncate(0);
        }
        if self.region.is_move || mode == Mode::Value {
            if let Some(i) = place.steps.iter().position(|s| *s == Step::Deref) {
                place.truncate(i);
            }
            mode = Mode::Value;
        }
        if mode != Mode::Value {
            self.leave_packed(&mut place);
        } else if !is_copy(self.cx, place.ty()) {
            self.leave_droppable(&mut place);
        }
        self.kind = self.kind.max(kind);
        self.uses.push(Capture {
            place,
            mode,
            used_at,
        });
    }

    /// The part of `used` that a closure can capture on its own, and whether the place is
    /// behind a raw pointer.
    fn captured(&mut self, used: &flow::Place) -> Option<(Place, bool)> {
        let Root::Local(local) = used.root else {
            return None;
        };
        if self.own.contains(&local.0) {
            return None;
        }
        let mut place = Place {
            local,
            steps: Vec::new(),
            types: alloc::vec![used.of.ty],
        };
        let (mut is_cut, mut is_raw) = (false, false);
        for (i, (step, ty)) in used.steps.iter().enumerate() {
            let is_ptr = matches!(self.cx.kind(used.before(i)), TyKind::Ptr(..));
            let step = match step {
                flow::Step::Deref if is_ptr => {
                    is_raw = true;
                    None
                }
                flow::Step::Deref => Some(Step::Deref),
                flow::Step::Field(n) => Some(Step::Field(*n)),
                // The fields of the only variant are those of the enum.
                flow::Step::Variant(_) if has_only_variant(self.cx, ty.ty) => continue,
                _ => None,
            };
            is_cut |= step.is_none();
            if let (Some(step), false) = (step, is_cut) {
                place.steps.push(step);
                place.types.push(ty.ty);
            }
        }
        Some((place, is_raw))
    }

    /// A field does not move out of a value whose type implements `Drop`.
    fn leave_droppable(&mut self, place: &mut Place) {
        let steps = 0..place.steps.len();
        let mut steps = steps.filter(|&i| has_destructor(self.cx, place.types[i]));
        if let Some(i) = steps.next() {
            place.truncate(i);
        }
    }

    /// A field of a packed struct has no reference of its own.
    fn leave_packed(&mut self, place: &mut Place) {
        let packed = (0..place.steps.len()).find(|&i| {
            matches!(place.steps[i], Step::Field(_))
                && match self.cx.kind(place.types[i]) {
                    TyKind::Adt(id, _) => self.cx.sema.is_packed_adt(id),
                    _ => false,
                }
        });
        if let Some(i) = packed {
            place.truncate(i);
        }
    }
}

impl Capture {
    /// Lets the capture be enough for `other`, too, whose use is after its own if `is_later`.
    fn cover(&mut self, other: &Capture, is_later: bool) {
        if other.mode > self.mode || other.mode == self.mode && !is_later {
            self.used_at = other.used_at;
        }
        self.mode = self.mode.max(other.mode);
    }
}

/// Whether `pat` borrows mutably from a value, which it reaches through mutable references if
/// `through_mut` is set.
pub(crate) fn binds_mut(pat: &Pat, through_mut: bool) -> bool {
    pat.binds(&mut |is_mut, by_ref| by_ref && is_mut || through_mut)
}

/// Whether `pat` has a variable with `ref`.
pub(crate) fn binds_ref(pat: &Pat) -> bool {
    pat.binds(&mut |_, by_ref| by_ref)
}

/// The fields that the patterns of a tuple or tuple struct with `len` fields match.
pub(crate) fn positions(
    pats: &[Pat],
    rest: Option<usize>,
    len: usize,
) -> impl Iterator<Item = (usize, &Pat)> {
    let skipped = len.saturating_sub(pats.len());
    pats.iter().enumerate().map(move |(i, p)| match rest {
        Some(r) if i >= r => (i + skipped, p),
        _ => (i, p),
    })
}

/// The places among `uses` that are not part of another one, each with the strongest use of it
/// and its parts. The captures of a variable are in the order of its fields.
fn shortest(uses: Vec<Capture>) -> Vec<Capture> {
    let mut out: Vec<Capture> = Vec::new();
    for mut new in uses {
        if let Some(c) = out.iter_mut().find(|c| c.place.contains(&new.place)) {
            c.cover(&new, true);
            continue;
        }
        let mut at = None;
        let mut i = 0;
        while i < out.len() {
            if new.place.contains(&out[i].place) {
                new.cover(&out[i], false);
                at.get_or_insert(i);
                out.remove(i);
            } else {
                i += 1;
            }
        }
        let of_local = |c: &Capture| c.place.local == new.place.local;
        let at = at
            .or_else(|| out.iter().rposition(of_local).map(|i| i + 1))
            .unwrap_or(out.len());
        out.insert(at, new);
    }
    let mut i = 0;
    while i < out.len() {
        let local = out[i].place.local;
        let end = i + out[i..]
            .iter()
            .take_while(|c| c.place.local == local)
            .count();
        out[i..end].sort_by(|a, b| a.place.steps.cmp(&b.place.steps));
        i = end;
    }
    out
}
