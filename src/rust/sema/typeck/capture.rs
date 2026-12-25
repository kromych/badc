//! What closures and `async` blocks capture, and how: the shortest of the places of the bodies
//! around them that they use.

use alloc::rc::Rc;
use alloc::vec::Vec;

use hashbrown::HashMap;

use super::body::*;
use super::defs::*;
use super::flow::{self, Access, Event, Flow, Region, Root};
use super::select::{Cx, Holds};
use super::ty::*;
use crate::rust::ast::*;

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
}

impl Place {
    pub fn ty(&self) -> Ty {
        self.types[self.types.len() - 1]
    }

    fn truncate(&mut self, len: usize) {
        self.steps.truncate(len);
        self.types.truncate(len + 1);
    }

    /// The place for the flow of the body around the closure.
    pub(super) fn used(&self) -> flow::Place {
        let steps = self.steps.iter().map(|s| match s {
            Step::Deref => flow::Step::Deref,
            Step::Field(i) => flow::Step::Field(*i),
        });
        flow::Place {
            root: Root::Local(self.local),
            of: self.types[0],
            steps: steps.zip(self.types[1..].iter().copied()).collect(),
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

/// Records the captures of every closure in the body of `owner`. The result is how the callees
/// of the body are called.
pub(super) fn analyze(
    cx: &mut Cx<'_>,
    out: &BodyTypes,
    owner: Option<DefId>,
    flow: &Flow,
) -> Vec<(Key, FnKind)> {
    // From here on the closures are looked up among the finished ones.
    cx.closures.clear();
    let mut inner: HashMap<u32, u32> = HashMap::new();
    for region in &flow.regions {
        let info = &out.closures[&region.id];
        let mut uses = Uses {
            cx,
            region,
            own: info.locals.clone(),
            uses: Vec::new(),
            kind: FnKind::Fn,
        };
        if region.owns_params {
            for (i, l) in out
                .locals
                .iter()
                .take(info.locals.start as usize)
                .enumerate()
            {
                let root = Root::Local(LocalId(i as u32));
                uses.record(&flow::Place::new(root, l.ty), Mode::Value);
            }
        }
        let mut i = region.points.start;
        while i < region.points.end {
            // What an inner closure captures counts where the closure is made.
            if let Some(&end) = inner.get(&i) {
                i = end;
                continue;
            }
            match &flow.nodes[i as usize].event {
                Event::Use(place, access) => uses.used(place, *access),
                Event::Call(_, place) => {
                    let access = call_access(uses.cx, place.ty());
                    uses.used(place, access);
                }
                Event::Capture(id) => uses.capture(*id),
                Event::None | Event::Declare(_) => {}
            }
            i += 1;
        }
        inner.insert(region.points.start, region.points.end);
        let def = ClosureDef {
            params: info.params.clone(),
            ret: info.ret,
            kind: info.kind.unwrap_or(uses.kind),
            captures: shortest(uses.uses).into(),
            owner,
        };
        cx.sema.defs.closures.insert(region.id, Rc::new(def));
    }
    let mut calls = flow.calls.clone();
    for node in &flow.nodes {
        if let Event::Call(key, place) = &node.event {
            calls.push((*key, kind_of(cx, place.ty())));
        }
    }
    calls
}

/// The trait by which a closure, whose analysis is over, is called.
fn kind_of(cx: &Cx<'_>, ty: Ty) -> FnKind {
    let def = match cx.kind(ty) {
        TyKind::Closure(id, _) => cx.sema.defs.closures.get(&id),
        _ => None,
    };
    def.map_or(FnKind::Fn, |d| d.kind)
}

/// How a call uses the closure of type `ty`.
pub(super) fn call_access(cx: &mut Cx<'_>, ty: Ty) -> Access {
    match kind_of(cx, ty) {
        FnKind::Fn => Access::Borrow,
        FnKind::FnMut => Access::BorrowMut,
        FnKind::FnOnce => taken(cx, Access::Take, ty),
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

fn is_copy(cx: &mut Cx<'_>, ty: Ty) -> bool {
    let Some(trait_id) = cx.lang.copy else {
        return false;
    };
    let args = Rc::new([Arg::Ty(ty)]);
    cx.holds(&Pred::Trait(TraitRef { trait_id, args }), 0) == Holds::Yes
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
            self.record(&c.place.used(), mode);
        }
    }

    fn used(&mut self, place: &flow::Place, access: Access) {
        match taken(self.cx, access, place.ty()) {
            Access::Read | Access::Borrow => self.record(place, Mode::Ref),
            Access::BorrowMut | Access::Assign => self.record(place, Mode::Mut),
            Access::Move | Access::Take => self.record(place, Mode::Value),
            Access::Init => {}
        }
    }

    /// Records a use of a place that the closure does not own.
    fn record(&mut self, used: &flow::Place, mode: Mode) {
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
        self.uses.push(Capture { place, mode });
    }

    /// The part of `used` that a closure can capture on its own, and whether the place is
    /// behind a raw pointer.
    fn captured(&self, used: &flow::Place) -> Option<(Place, bool)> {
        let Root::Local(local) = used.root else {
            return None;
        };
        if self.own.contains(&local.0) {
            return None;
        }
        let mut place = Place {
            local,
            steps: Vec::new(),
            types: alloc::vec![used.of],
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
                _ => None,
            };
            is_cut |= step.is_none();
            if let (Some(step), false) = (step, is_cut) {
                place.steps.push(step);
                place.types.push(*ty);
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

/// Whether `pat` borrows mutably from a value, which it reaches through mutable references if
/// `through_mut` is set.
pub(crate) fn binds_mut(pat: &Pat, through_mut: bool) -> bool {
    pat.any(&mut |p| match &p.kind {
        PatKind::Ident { is_mut, by_ref, .. } => *by_ref && *is_mut || through_mut,
        _ => false,
    })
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
        let is_prefix = |a: &Place, b: &Place| {
            a.local == b.local && b.steps.starts_with(&a.steps) && a.steps.len() <= b.steps.len()
        };
        if let Some(c) = out.iter_mut().find(|c| is_prefix(&c.place, &new.place)) {
            c.mode = c.mode.max(new.mode);
            continue;
        }
        let mut at = None;
        let mut i = 0;
        while i < out.len() {
            if is_prefix(&new.place, &out[i].place) {
                new.mode = new.mode.max(out[i].mode);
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
