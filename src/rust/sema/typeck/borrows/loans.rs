//! Loans: what a borrow lends out, and which accesses the holder of the reference excludes.

use super::super::capture::Mode;
use super::super::flow::{Access, During, List, Look, Place, Point, Root, Step};
use super::super::ty::*;
use super::Borrows;
use super::lives::Life;
use crate::rust::span::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(in super::super) struct LoanId(pub u32);

/// From when on a mutable borrow excludes that others read the place. The receiver of a call is
/// borrowed before the arguments are evaluated, which can still read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Active {
    /// From the borrow on.
    Always,
    /// The call that will use it has not been reached.
    Reserved,
    From(Point),
}

#[derive(Debug, Clone)]
pub(in super::super) struct Loan {
    pub place: Place,
    pub mutable: bool,
    pub at: Point,
    pub active: Active,
    /// That of the reference.
    pub life: Life,
    pub span: Span,
    /// The closure or coroutine that captures the reference.
    pub captured_by: Option<u32>,
    /// Something has looked at the place, and what is evaluated then must not change what it saw.
    /// What the place leads to is not lent.
    pub examined: Option<(Look, During)>,
}

impl Loan {
    /// Whether it excludes at the point `at` that others read the place. At its own point, it is
    /// the one of the last round of a loop.
    pub fn is_exclusive(&self, at: u32) -> bool {
        self.mutable
            && match self.active {
                Active::Always => true,
                Active::Reserved => false,
                // Between the two points, only the arguments of the call are evaluated.
                Active::From(p) => !(self.at.0 + 1..p.0).contains(&at),
            }
    }
}

/// A value that exists without a place of its own from one point up to another one, or up to one
/// of two on different ways. One that is used where it is made has the same point for all.
#[derive(Debug, Clone, Copy)]
pub(in super::super) struct Held {
    /// The lifetimes that it needs.
    pub lives: List,
    /// All that its type names.
    pub named: List,
    pub from: Point,
    pub to: [Point; 2],
}

/// How far an access goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reach {
    /// Only the memory of the place itself.
    Shallow,
    /// The place and all that it owns, as its destructor does.
    Owned,
    /// Everything that a user of the place can get to.
    Deep,
}

/// What an event does to a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Effect {
    Read,
    Write,
}

/// How two places in one variable relate to each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Relation {
    Disjoint,
    /// The loan is of a part of the place, which begins with the step of this number, or of
    /// something behind it.
    Part(usize),
    /// The loan is of the place itself or of what it is a part of.
    Whole,
}

/// Whether two steps from one place can lead to the same memory.
fn can_meet(a: Step, b: Step) -> bool {
    use Step::*;
    match (a, b) {
        (Field(x), Field(y)) | (Variant(x), Variant(y)) => x == y,
        (Element(x, _), Element(y, _)) => x == y,
        (Element(i, _), Elements(from, to)) | (Elements(from, to), Element(i, _)) => {
            (from..to).contains(&i)
        }
        (FromEnd(x, _), FromEnd(y, _)) => x == y,
        // The two are different if the first one comes earlier in the shortest slice that both
        // patterns match.
        (Element(i, a), FromEnd(at, b)) | (FromEnd(at, b), Element(i, a)) => {
            i + u64::from(at) >= u64::from(a.0.max(b.0))
        }
        (Element(i, _), Rest { from, .. }) | (Rest { from, .. }, Element(i, _)) => {
            i >= u64::from(from)
        }
        (FromEnd(at, _), Rest { to_end, .. }) | (Rest { to_end, .. }, FromEnd(at, _)) => {
            at > to_end
        }
        _ => true,
    }
}

fn relation(access: &Place, loan: &Place) -> Relation {
    for ((a, _), (b, _)) in access.steps.iter().zip(&loan.steps) {
        if !can_meet(*a, *b) {
            return Relation::Disjoint;
        }
        // The fields of a union share their memory, and so do a slice and its elements.
        let is_overlap = matches!((a, b), (Step::Overlap(x), Step::Overlap(y)) if x != y);
        let is_rest = matches!(a, Step::Rest { .. }) != matches!(b, Step::Rest { .. });
        if is_overlap || is_rest {
            return Relation::Whole;
        }
    }
    match access.steps.len() < loan.steps.len() {
        true => Relation::Part(access.steps.len()),
        false => Relation::Whole,
    }
}

impl Borrows<'_, '_> {
    /// The lifetimes of a reference to `place` that is made at the point `at`, where the demands
    /// arise: its own, and those of the type of the place. The place is lent for it unless nothing
    /// can get in the way of the reference.
    pub(in super::super) fn borrow_of(
        &mut self,
        place: &Place,
        mutable: bool,
        at: Point,
        span: Span,
    ) -> (List, Option<LoanId>) {
        if !self.is_on {
            return (List::default(), None);
        }
        let life = self.lives.open();
        if self.relied.is_some() {
            // Elsewhere, the types that lead to the place tell that.
            let of = self.live(place.typed());
            self.type_outlives(&of, life);
        }
        let of = place.typed().lives;
        let mut all = alloc::vec![life];
        all.extend_from_slice(self.lives_of(of));
        let lives = self.keep(&all);
        if !self.outlives_borrow(place, life) {
            return (lives, None);
        }
        let id = LoanId(self.loans.len() as u32);
        self.loans.push(Loan {
            place: place.clone(),
            mutable,
            at,
            active: Active::Always,
            life,
            span,
            captured_by: None,
            examined: None,
        });
        (lives, Some(id))
    }

    /// The references that lead to `place` have to outlive the new one with the lifetime `life`.
    /// Behind a shared one, that is enough: nothing can change what it points to. The result
    /// tells whether the place has to be lent.
    fn outlives_borrow(&mut self, place: &Place, life: Life) -> bool {
        let inside = self.inside.as_ref().filter(|i| match place.root {
            Root::Local(id) => id.0 < i.first_local,
            _ => false,
        });
        let capture = inside.and_then(|i| {
            let (at, steps) = i.capture_of(place)?;
            Some((i.fields[at], i.captures[at].mode, i.call, steps))
        });
        let first = capture.map_or(0, |c| c.3);
        let mut is_behind = false;
        for i in (first..place.steps.len()).rev() {
            if place.steps[i].0 != Step::Deref {
                continue;
            }
            let before = place.typed_before(i);
            match self.cx.kind(before.ty) {
                TyKind::Ref(is_mut, _) => {
                    if let Some(&of) = self.lives_of(before.lives).first() {
                        self.lives.outlives(of, life);
                    }
                    if !is_mut {
                        return false;
                    }
                    is_behind = true;
                }
                TyKind::Ptr(..) => return false,
                _ => {}
            }
        }
        if let Some((field, mode, call, _)) = capture {
            let of_field = self.lives_of(field.lives).first().copied();
            if let (Some(of), true) = (of_field, mode != Mode::Value) {
                self.lives.outlives(of, life);
            }
            match (call, mode) {
                (Some(call), Mode::Mut) => self.lives.outlives(call.captured, life),
                // What a reference points to is not a part of the closure.
                (Some(call), Mode::Value) if is_behind => {
                    self.lives.outlives(call.captured, life);
                }
                (Some(call), Mode::Value) => self.lives.outlives(call.own, life),
                _ => {}
            }
            return mode != Mode::Ref;
        }
        match place.root {
            // Nothing else can name what the reference that a method returned points to.
            Root::Returned(..) | Root::Temp => false,
            Root::Static(id) => self.cx.sema.globals[id.0 as usize].is_thread_local,
            Root::Local(_) | Root::Slot(_) => true,
        }
    }

    /// Whether an access to `place` conflicts with a loan that `is_exclusive` or not.
    pub(super) fn conflicts(
        &mut self,
        place: &Place,
        (effect, reach): (Effect, Reach),
        loan: usize,
        is_exclusive: bool,
    ) -> bool {
        if effect == Effect::Read && !is_exclusive {
            return false;
        }
        let of = &self.loans[loan];
        let from = match relation(place, &of.place) {
            Relation::Disjoint => return false,
            Relation::Whole => {
                return !matches!(of.examined, Some((Look::Here, _)))
                    || place.steps.len() == of.place.steps.len();
            }
            Relation::Part(_) if of.examined.is_some() => return true,
            Relation::Part(from) => from,
        };
        if reach == Reach::Deep {
            return true;
        }
        for i in from..self.loans[loan].place.steps.len() {
            let of = &self.loans[loan].place;
            let (step, before) = (of.steps[i].0, of.before(i));
            let kind = self.cx.kind(before);
            match (step, reach) {
                // What a pointer points to is other memory.
                (Step::Deref, Reach::Shallow) => return false,
                (Step::Deref, _) if !matches!(kind, TyKind::Adt(..)) => return false,
                // A destructor can use everything that its value has.
                (Step::Field(_) | Step::Variant(_), Reach::Owned)
                    if super::super::capture::has_destructor(self.cx, before) =>
                {
                    return true;
                }
                _ => {}
            }
        }
        true
    }

    /// Whether writing `place` makes the path of the loan lead to other memory, so that the
    /// loan has nothing to do with that path any longer.
    pub(super) fn is_ended_by(&self, place: &Place, access: Access, loan: usize) -> bool {
        if !matches!(access, Access::Assign | Access::Init) {
            return false;
        }
        let of = &self.loans[loan].place;
        if place.root != of.root || place.steps.len() > of.steps.len() {
            return false;
        }
        let is_known = |s: &Step| !matches!(s, Step::Index | Step::Overlap(_));
        let mut steps = place.steps.iter().zip(&of.steps);
        // A variable that begins again is another one.
        steps.all(|(a, b)| a.0 == b.0 && is_known(&a.0))
            && (place.steps.is_empty()
                || of.steps[place.steps.len()..]
                    .iter()
                    .any(|s| s.0 == Step::Deref))
    }
}
