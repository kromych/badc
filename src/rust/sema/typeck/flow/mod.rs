//! The flow of control through a body: the uses of its places, in the order in which they happen.
//! It tells what closures capture and whether moves, first values, and writes are in order. A
//! second pass, which knows the captures, also follows the lifetimes in the types of values.

mod build;
mod calls;
mod constness;
mod control;
mod describe;
mod exprs;
mod pats;
mod places;
mod scopes;
mod values;

use alloc::vec::Vec;
use core::hash::{Hash, Hasher};

use super::super::GlobalId;
use super::body::{Key, LocalId};
use super::borrows::LoanId;
use super::select::Cx;
use super::ty::{Ty, TyKind};
use crate::rust::diag::RustError;
use crate::rust::span::Span;

pub(super) use build::{Builder, build};

/// The lifetimes in a type, as a part of a list that the check of borrows has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(super) struct List {
    pub at: u32,
    pub len: u32,
}

impl List {
    /// The `len` lifetimes from the index `at` on.
    pub fn part(self, at: usize, len: usize) -> Self {
        debug_assert!(at + len <= self.len as usize);
        Self {
            at: self.at + at as u32,
            len: len as u32,
        }
    }

    pub fn is_empty(self) -> bool {
        self.len == 0
    }
}

/// A type, in the second pass with the lifetimes of its positions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Typed {
    pub ty: Ty,
    pub lives: List,
}

impl From<Ty> for Typed {
    fn from(ty: Ty) -> Self {
        let lives = List::default();
        Self { ty, lives }
    }
}

/// A value that an expression has made and that nothing has used yet.
#[derive(Debug, Clone, Copy)]
pub(super) struct Operand {
    pub of: Typed,
    /// The last point before it exists.
    pub made: Point,
    /// For a mutable borrow that waits for a call, the point at which it was made and its loan.
    pub reserved: Option<(Point, Option<LoanId>)>,
}

/// What a place is a part of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Root {
    Local(LocalId),
    Static(GlobalId),
    /// A value that an expression has made.
    Temp,
    /// The same with a place of its own, which lasts for a scope. Only the second pass has them.
    Slot(u32),
    /// The reference that a method of a smart pointer or of a collection has returned at this
    /// point.
    Returned(Overloaded, Point),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Overloaded {
    /// `Deref::deref` for this type.
    Deref(Ty),
    /// `Index::index` for this type and that of the index.
    Index(Ty, Ty),
}

/// The number of elements that a slice has at least where a pattern names one of them. It is no
/// part of what tells that element from others.
#[derive(Debug, Clone, Copy)]
pub(super) struct Least(pub u32);

impl PartialEq for Least {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Least {}

impl Hash for Least {
    fn hash<H: Hasher>(&self, _: &mut H) {}
}

/// From a place to a part of it, or to what it points to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Step {
    Deref,
    Field(u32),
    /// A field of a union, whose fields share their memory.
    Overlap(u32),
    /// The fields of this variant of an enum.
    Variant(u32),
    /// The element at this position, which a pattern names.
    Element(u64, Least),
    /// The elements of an array from the first position up to the second one, of which the body
    /// names none alone.
    Elements(u64, u64),
    /// The element at this position from the end of a slice. The last one has the position 1.
    FromEnd(u32, Least),
    /// The elements of a slice after the first `from` ones and before the last `to_end` ones.
    Rest {
        from: u32,
        to_end: u32,
    },
    /// An element at a position that is not known.
    Index,
}

#[derive(Debug, Clone)]
pub(super) struct Place {
    pub root: Root,
    /// The type of the root.
    pub of: Typed,
    /// The steps, each with the type that it reaches.
    pub steps: Vec<(Step, Typed)>,
}

impl Place {
    pub fn new(root: Root, of: impl Into<Typed>) -> Self {
        let (of, steps) = (of.into(), Vec::new());
        Self { root, of, steps }
    }

    pub fn typed(&self) -> Typed {
        self.steps.last().map_or(self.of, |s| s.1)
    }

    /// The last pointer, or the last array of which an element is chosen, that leads to the place.
    pub fn pointer(&self) -> Option<Place> {
        let is_taken = |s: &Step| {
            matches!(
                s,
                Step::Deref | Step::Index | Step::FromEnd(..) | Step::Rest { .. }
            )
        };
        let last = self.steps.iter().rposition(|(s, _)| is_taken(s))?;
        Some(self.up_to(last))
    }

    /// Something looks at the place as one of the type `of`, which differs in lifetimes.
    pub fn see_as(&mut self, of: Typed) {
        match self.steps.last_mut() {
            Some(last) => last.1 = of,
            None => self.of = of,
        }
    }

    pub fn ty(&self) -> Ty {
        self.typed().ty
    }

    /// The type before the step `i`.
    pub fn before(&self, i: usize) -> Ty {
        self.typed_before(i).ty
    }

    pub fn typed_before(&self, i: usize) -> Typed {
        i.checked_sub(1).map_or(self.of, |i| self.steps[i].1)
    }

    /// Whether both are reached by the same steps.
    fn is_same(&self, other: &Self) -> bool {
        let steps = |p: &Self| p.steps.iter().map(|s| s.0).collect::<Vec<_>>();
        self.root == other.root && steps(self) == steps(other)
    }

    /// The place without its steps from `i` on.
    fn up_to(&self, i: usize) -> Self {
        let steps = self.steps[..i].to_vec();
        Self { steps, ..*self }
    }

    fn step(mut self, step: Step, to: impl Into<Typed>) -> Self {
        self.steps.push((step, to.into()));
        self
    }

    /// Whether it is a whole value that nothing has a place for.
    fn is_value(&self) -> bool {
        matches!(self.root, Root::Temp | Root::Slot(_)) && self.steps.is_empty()
    }

    /// The least alignment of the packed structs and unions that the place is a part of.
    pub fn packing(&self, cx: &mut Cx<'_>) -> Option<u32> {
        let mut packing: Option<u32> = None;
        for (i, (step, _)) in self.steps.iter().enumerate().rev() {
            if matches!(step, Step::Deref) {
                break;
            }
            if let TyKind::Adt(id, _) = cx.kind(self.before(i)) {
                let own = cx.sema.adt_decl(id).ok().and_then(|d| d.repr.packed);
                packing = own.into_iter().chain(packing).min();
            }
        }
        packing
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Access {
    /// The value is copied or compared.
    Read,
    /// The variant of an enum, or the length of a slice is read, or a value is compared.
    Inspect,
    Borrow,
    BorrowMut,
    /// The value is copied, or it moves if its type is not `Copy`. For a closure of the body
    /// that is known after the analysis of what it captures.
    Take,
    Move,
    /// The value is replaced.
    Assign,
    /// A new variable gets its value.
    Init,
}

/// How much of the value in a place something looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Look {
    /// The variant of an enum, the length of a slice, or the target of a pointer.
    Here,
    /// All of it, to compare it with a constant.
    All,
}

/// What is evaluated while places that something has looked at must not change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum During {
    /// The guard of an arm, after the patterns of the `match`.
    Guard,
    /// An index, after others in the same place were compared with the lengths of slices.
    Index,
}

#[derive(Debug, Clone)]
pub(super) enum Event {
    None,
    /// A new variable has no value yet.
    Declare(LocalId),
    /// Patterns are for the place, whether they look at its value or not. Only the first pass has
    /// this.
    Name(Place),
    Use(Place, Access),
    /// The closure or coroutine takes what it captures.
    Capture(u32),
    /// A closure of the body is called.
    Call(ClosureCall),
    /// The value in the place is dropped, and another one follows. Only the second pass has this.
    Drop(Place),
    /// The variable or temporary ends, and its value is dropped. Only the second pass has this.
    End(Place),
    /// The place can be in other memory after this. Only the second pass has this.
    Relocate(Place),
    /// A call takes the mutable reference that it has reserved. Only the second pass has this.
    Activate(LoanId),
}

/// The call of a closure of the body. What that captures tells how it is accessed.
#[derive(Debug, Clone)]
pub(super) struct ClosureCall {
    pub callee: Key,
    pub place: Place,
    /// Whether the call takes the closure even if that implements a more general trait than
    /// `FnOnce`: its context demands no other one, and nothing uses the closure later.
    pub is_last: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct Point(pub u32);

#[derive(Debug, Clone)]
pub(super) struct Node {
    pub event: Event,
    pub span: Span,
    /// Whether something leads here from the beginning.
    pub is_reached: bool,
}

/// The body of a closure or coroutine. Its points follow one another.
#[derive(Debug)]
pub(super) struct Region {
    pub id: u32,
    pub is_move: bool,
    /// Since edition 2021 it captures the parts of variables that it uses. Before that, it
    /// captures each variable that it names in its entirety.
    pub is_precise: bool,
    /// The variables that it owns whether it uses them or not: the parameters of the function
    /// or closure whose body it is.
    pub owned: core::ops::Range<u32>,
    pub points: core::ops::Range<u32>,
}

/// A point where the body of a coroutine waits for a future.
#[derive(Debug)]
pub(super) struct Wait {
    pub at: Point,
    /// The types of that future, and of the values that the expressions around it already have.
    pub types: Vec<Ty>,
}

/// The points of a body. The first one starts it.
#[derive(Debug, Default)]
pub(super) struct Flow {
    pub nodes: Vec<Node>,
    pub edges: Vec<(Point, Point)>,
    /// The inner ones come before those around them.
    pub regions: Vec<Region>,
    pub waits: Vec<Wait>,
    /// The points after which a panic is possible before the next event. A `loop` counts as well:
    /// what the body borrows for longer has to be there however the loop is left.
    pub panics: Vec<Point>,
    /// The unsafe operations that are neither in an unsafe function nor in an unsafe block, and
    /// the dereferences that have to be written.
    pub errors: Vec<RustError>,
    /// The parts of packed structs and unions that references are made to. Whether that is
    /// allowed can depend on what a closure captures.
    pub packed: Vec<(Place, Span)>,
    /// The ends of variables and temporaries, and the drops, that are evaluated at compile time.
    pub evaluated: Vec<Point>,
    /// Where something gets a value there that has nothing to drop, such as `None`.
    pub empty: Vec<Point>,
    /// The points at which the variables of a block end, and the brace that ends the block.
    pub block_ends: Vec<(core::ops::Range<u32>, Span)>,
}

impl Flow {
    /// The points that directly follow each point.
    pub fn next(&self) -> Vec<Vec<u32>> {
        let mut next = alloc::vec![Vec::new(); self.nodes.len()];
        for (from, to) in &self.edges {
            next[from.0 as usize].push(to.0);
        }
        next
    }
}
