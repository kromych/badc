//! Lifetimes while a body is checked, and which of them have to outlive which.

use alloc::vec::Vec;

use crate::hash::HashMap;

use super::super::lifetimes::Lt;
use super::super::positions::{Nested, Shape, Variance};
use super::super::ty::Ty;
use super::choose::Choice;
use crate::rust::span::Span;

/// A lifetime in the type of a value: one of the table, or one that a binder in the type has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(in super::super) struct Life(u32);

impl Life {
    pub const STATIC: Self = Self(0);
    const BOUND: u32 = 1 << 31;

    pub fn bound(depth: u32, index: u32) -> Self {
        assert!(
            depth < 1 << 15 && index < 1 << 16,
            "a binder with too many lifetimes"
        );
        Self(Self::BOUND | depth << 16 | index)
    }

    pub fn is_bound(self) -> bool {
        self.0 & Self::BOUND != 0
    }

    /// The number of `depth` other binders between it and its binder, and its index there.
    fn in_binder(self) -> Option<(u32, u32)> {
        self.is_bound()
            .then_some(((self.0 & !Self::BOUND) >> 16, self.0 & 0xffff))
    }

    /// Whether it is that of a binder in a type, at a position inside of `depth` binders.
    pub fn is_bound_within(self, depth: u32) -> bool {
        self.in_binder().is_some_and(|(of, _)| of < depth)
    }

    /// The index in the table.
    pub fn index(self) -> usize {
        assert!(!self.is_bound(), "a bound lifetime is in no table");
        self.0 as usize
    }

    pub fn at(index: usize) -> Self {
        assert!(
            index < Self::BOUND as usize,
            "a body with too many lifetimes"
        );
        Self(index as u32)
    }

    /// The same lifetime outside of the innermost `binders` binders, for one that none of them
    /// has.
    pub fn outside(self, binders: u32) -> Self {
        match self.in_binder() {
            Some((depth, index)) => Self::bound(depth.saturating_sub(binders), index),
            None => self,
        }
    }
}

impl Nested for Life {
    const STATIC: Self = Life::STATIC;

    fn under(self, binders: u32) -> Self {
        match self.in_binder() {
            Some((depth, index)) => Self::bound(depth + binders, index),
            None => self,
        }
    }

    fn binder(self) -> Option<u32> {
        self.in_binder().map(|b| b.0)
    }
}

/// A type with its lifetimes, one for each position.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(in super::super) struct Live {
    pub ty: Ty,
    pub lives: Vec<Life>,
}

/// A lifetime in the type of a closure or a coroutine, for which its body holds in general.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) enum Slot {
    /// The position with this number in the types of the parameters and of the result.
    Signature(u32),
    /// The position with this number in the types of the captures.
    Capture(u32),
    /// The borrow of the closure by a call. Something that lives as long can leave a closure
    /// that is called once.
    Call,
    /// The same for what the closure owns. Nothing borrows that for longer than the call.
    Own,
}

/// Where a lifetime comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Origin {
    Static,
    /// The lifetime parameter of the function with this index.
    Param(u32),
    /// A lifetime that all of those in the type parameter with this index outlive.
    OfType(u32),
    /// One of the closure whose body it is.
    Slot(Slot),
    /// This one of the body around the closure. Only that body knows what it is.
    Outer(Life),
    /// One that all outlive in what the `impl Trait` type with this index stands for.
    Hidden(u32),
    /// Every lifetime: what holds for this one holds for all. It is made for the binders of this
    /// level, and what is outside of them cannot depend on it.
    Any(u32),
    /// One that the check finds, inside of the binders of this level.
    Open(u32),
    /// One in a type with binders that nothing has written, such as `fn(&u8)`. The first value
    /// of the type tells whether a binder has it. If not, it is the slot or an open one.
    Undecided(Option<Slot>),
    Is(Life),
}

/// What makes a value become another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Why {
    /// The function or closure returns it.
    Returned,
    /// A closure returns it that has to be callable as a bound says.
    ReturnedInside,
    /// It is a parameter.
    Given,
    /// A call takes it, or demands something of what it takes.
    Called,
    /// A function has to be callable as a bound or a pointer says.
    Callable,
    /// The source writes the type.
    Written,
    Other,
}

/// Why a lifetime has to outlive another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Cause {
    /// The point of the flow at which the value passes. None if it holds everywhere.
    pub point: Option<u32>,
    pub span: Span,
    pub why: Why,
}

impl Cause {
    /// For what the declaration demands.
    pub fn always(span: Span) -> Self {
        Self {
            point: None,
            span,
            why: Why::Other,
        }
    }
}

/// `longer` has to outlive `shorter`: what the first one lends out can be behind the second one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Flow {
    pub longer: Life,
    pub shorter: Life,
    pub cause: Cause,
    /// The associated or `impl Trait` type that outlives something if this holds.
    pub alias: Option<Ty>,
}

pub(super) struct Lives {
    pub origins: Vec<Origin>,
    pub flows: Vec<Flow>,
    pub choices: Vec<Choice>,
    /// That of the next flows.
    pub cause: Cause,
    level: u32,
    /// How many attempts are open, and the lifetimes that they have decided, with what these
    /// were before.
    attempts: u32,
    decided: Vec<(Life, Origin)>,
}

/// The lifetimes of a type whose binders have been opened.
#[derive(Debug, Default)]
pub(super) struct Opened {
    pub lives: Vec<Life>,
    /// For each that a binder has: how many binders are around that one with it, and whether the
    /// lifetime is one that the check finds and not every one.
    pub binders: Vec<Option<(u32, bool)>>,
}

impl Opened {
    fn push(&mut self, (life, binder): (Life, Option<(u32, bool)>)) {
        self.lives.push(life);
        self.binders.push(binder);
    }
}

/// Which side of a flow has a lifetime.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Side {
    From,
    To,
}

impl Lives {
    pub fn new() -> Self {
        Self {
            origins: alloc::vec![Origin::Static],
            flows: Vec::new(),
            choices: Vec::new(),
            cause: Cause::always(Span::DUMMY),
            level: 0,
            attempts: 0,
            decided: Vec::new(),
        }
    }

    pub fn add(&mut self, origin: Origin) -> Life {
        self.origins.push(origin);
        Life::at(self.origins.len() - 1)
    }

    pub fn open(&mut self) -> Life {
        self.add(Origin::Open(self.level))
    }

    /// One lifetime for each position of `shape`, which the check finds.
    pub fn open_list(&mut self, shape: &Shape) -> Vec<Life> {
        let positions = shape.positions.iter();
        positions.map(|p| self.open_at(p.depth, None)).collect()
    }

    /// The lifetime of a position inside of `depth` binders, or the one of a closure.
    pub fn open_at(&mut self, depth: u32, slot: Option<Slot>) -> Life {
        match (depth, slot) {
            (0, None) => self.open(),
            (0, Some(slot)) => self.add(Origin::Slot(slot)),
            _ => self.add(Origin::Undecided(slot)),
        }
    }

    /// The point at which demands arise, and the number of the binders around them. What has been
    /// demanded there does not have to be again.
    pub fn place(&self) -> (Option<u32>, u32) {
        (self.cause.point, self.level)
    }

    /// `lives` with those that have turned out to be others replaced. Only then do the lifetimes
    /// of binders in a type show that they are.
    pub fn settled(&self, lives: &[Life]) -> Vec<Life> {
        lives.iter().map(|&l| self.known(l)).collect()
    }

    /// The next lifetimes are inside of one more binder, up to [`Self::leave`].
    pub fn enter(&mut self) {
        self.level += 1;
    }

    pub fn leave(&mut self) {
        self.level -= 1;
    }

    /// A lifetime that stands for all.
    pub fn any(&mut self) -> Life {
        self.add(Origin::Any(self.level))
    }

    /// What `life` has turned out to be.
    pub fn known(&self, mut life: Life) -> Life {
        while !life.is_bound()
            && let Origin::Is(other) = self.origins[life.index()]
        {
            life = other;
        }
        life
    }

    fn undecided(&self, life: Life) -> Option<Option<Slot>> {
        match !life.is_bound() {
            true => match self.origins[life.index()] {
                Origin::Undecided(slot) => Some(slot),
                _ => None,
            },
            false => None,
        }
    }

    /// Whether something has to hold for all lifetimes in the place of `life`.
    pub fn is_any(&self, life: Life) -> bool {
        !life.is_bound() && matches!(self.origins[life.index()], Origin::Any(_))
    }

    pub fn is_undecided(&self, life: Life) -> bool {
        self.undecided(life).is_some()
    }

    /// Begins something whose decisions [`Self::undo`] takes back. The result is for that.
    pub fn attempt(&mut self) -> usize {
        self.attempts += 1;
        self.decided.len()
    }

    /// Ends it, and keeps the decisions.
    pub fn keep(&mut self) {
        self.attempts -= 1;
        if self.attempts == 0 {
            self.decided.clear();
        }
    }

    pub fn undo(&mut self, mark: usize) {
        self.attempts -= 1;
        for (life, origin) in self.decided.drain(mark..).rev() {
            self.origins[life.index()] = origin;
        }
    }

    fn set(&mut self, life: Life, origin: Origin) {
        let before = core::mem::replace(&mut self.origins[life.index()], origin);
        if self.attempts > 0 {
            self.decided.push((life, before));
        }
    }

    /// `life`, which is undecided, is `other`.
    pub fn decide(&mut self, life: Life, other: Life) {
        if life != other {
            self.set(life, Origin::Is(other));
        }
    }

    /// No binder has the undecided `life`.
    fn decide_free(&mut self, life: Life, slot: Option<Slot>) {
        let origin = match slot {
            Some(slot) => Origin::Slot(slot),
            None => Origin::Open(self.level),
        };
        self.set(life, origin);
    }

    /// No binder has the undecided `life`.
    pub fn decide_open(&mut self, life: Life) {
        if let Some(slot) = self.undecided(life) {
            self.decide_free(life, slot);
        }
    }

    /// Two types are the same without lifetimes. The binders of one tell those of the other.
    fn decide_by(&mut self, depth: u32, a: Life, b: Life) -> (Life, Life) {
        let (a, b) = (self.known(a), self.known(b));
        let (life, by) = match (self.undecided(a), self.undecided(b)) {
            (Some(_), Some(_)) => {
                self.decide(a, b);
                return (b, b);
            }
            (Some(slot), None) => ((a, slot), b),
            (None, Some(slot)) => ((b, slot), a),
            (None, None) => return (a, b),
        };
        let (life, slot) = life;
        match by.is_bound_within(depth) {
            true => self.decide(life, by),
            false => self.decide_free(life, slot),
        }
        (self.known(a), self.known(b))
    }

    /// Notes that `longer` has to outlive `shorter`. Nothing is known of one that a binder around
    /// both types has.
    // TODO: two different ones cannot be equal.
    pub fn outlives(&mut self, longer: Life, shorter: Life) {
        let (longer, shorter) = (self.known(longer), self.known(shorter));
        let is_bound = longer.is_bound() || shorter.is_bound();
        if longer != shorter && longer != Life::STATIC && !is_bound {
            let cause = self.cause;
            self.flows.push(Flow {
                longer,
                shorter,
                cause,
                alias: None,
            });
        }
    }

    pub fn equal(&mut self, a: Life, b: Life) {
        self.outlives(a, b);
        self.outlives(b, a);
    }

    /// A lifetime of a declaration that is no parameter.
    pub fn declared(&mut self, lt: Lt) -> Life {
        match lt {
            Lt::Static => Life::STATIC,
            Lt::Bound { depth, index } => Life::bound(depth, index),
            Lt::Param(_) | Lt::Open | Lt::Error => self.open(),
        }
    }

    /// Demands what follows from the use of a value where one of the same type with other
    /// lifetimes is expected (Reference, `subtyping`). `shape` is that of the type. The result
    /// are the two sides for each way in which binders in the type have been opened.
    pub fn flow(&mut self, shape: &Shape, from: &[Life], to: &[Life]) -> Vec<[Opened; 2]> {
        if shape.binders.is_empty() {
            let lives = from.iter().zip(to);
            for (p, (&a, &b)) in shape.positions.iter().zip(lives) {
                self.relate(p.variance, a, b);
            }
            return Vec::new();
        }
        let mut pairs = Vec::with_capacity(from.len());
        let mut has_bound = false;
        for (p, (&a, &b)) in shape.positions.iter().zip(from.iter().zip(to)) {
            let (a, b) = match p.depth {
                0 => (a, b),
                depth => self.decide_by(depth, a, b),
            };
            has_bound |= a.is_bound() || b.is_bound();
            pairs.push((a, b));
        }
        if !has_bound {
            for (p, (a, b)) in shape.positions.iter().zip(pairs) {
                self.relate(p.variance, a, b);
            }
            return Vec::new();
        }
        // A type for all lifetimes is a subtype of the one for each (`subtype.higher-ranked`). Of
        // equal types, each is a subtype of the other.
        let is_equal = |v: Variance| v == Variance::Invariant;
        let has_equal = shape.binders.iter().any(|b| is_equal(b.variance));
        self.enter();
        let mut out = alloc::vec![self.flow_in_binders(shape, &pairs, false)];
        if has_equal {
            out.push(self.flow_in_binders(shape, &pairs, true));
        }
        self.leave();
        out
    }

    /// The flow of the free lifetimes, and of those of the binders with one side for all
    /// lifetimes and the other one for some. With `is_back`, the sides change in the binders of
    /// types that have to be equal.
    fn flow_in_binders(
        &mut self,
        shape: &Shape,
        pairs: &[(Life, Life)],
        is_back: bool,
    ) -> [Opened; 2] {
        let mut found: HashMap<(Side, u32, u32), Life> = HashMap::default();
        let mut opened = [Opened::default(), Opened::default()];
        for (p, &(a, b)) in shape.positions.iter().zip(pairs) {
            let mut of = |s: &mut Self, l: Life, side: Side| {
                let (depth, index) = match l.in_binder() {
                    Some((depth, index)) if depth < p.depth => (depth, index),
                    // One of a binder around the type is the same on both sides.
                    _ => return (l, None),
                };
                let mut binder = p.binder.expect("the type has the binder");
                for _ in 0..depth {
                    binder = shape.binders[binder as usize]
                        .outer
                        .expect("the type has the binder");
                }
                let is_from_open = match shape.binders[binder as usize].variance {
                    Variance::Independent | Variance::Covariant => true,
                    Variance::Contravariant => false,
                    Variance::Invariant => is_back,
                };
                let is_open = is_from_open == (side == Side::From);
                let life = *found
                    .entry((side, binder, index))
                    .or_insert_with(|| match is_open {
                        true => s.open(),
                        false => s.any(),
                    });
                let level = p.depth - depth;
                (life, Some((level, is_open)))
            };
            let (a, b) = (of(self, a, Side::From), of(self, b, Side::To));
            self.relate(p.variance, a.0, b.0);
            opened[0].push(a);
            opened[1].push(b);
        }
        opened
    }

    pub fn relate(&mut self, variance: Variance, a: Life, b: Life) {
        match variance {
            Variance::Independent => {}
            Variance::Covariant => self.outlives(a, b),
            Variance::Contravariant => self.outlives(b, a),
            Variance::Invariant => self.equal(a, b),
        }
    }

    /// The lifetime `lt` of a declaration whose parameters are `lifetimes`.
    pub fn of_parameter(&mut self, lt: Lt, lifetimes: &[Life]) -> Life {
        match lt {
            Lt::Param(i) => lifetimes[i as usize],
            other => self.declared(other),
        }
    }

    /// The number of the lifetimes of the binder around the types with `lives` that these name,
    /// or of the outermost one in them if `inside` is 1.
    pub fn count_bound(&self, shape: &Shape, lives: &[Life], inside: u32) -> u32 {
        let own = shape.positions.iter().zip(lives);
        let own = own.filter_map(|(p, l)| match self.known(*l).in_binder() {
            Some((depth, index)) if depth + inside == p.depth => Some(index + 1),
            _ => None,
        });
        own.max().unwrap_or(0)
    }

    /// Replaces the lifetimes of a binder by those that `f` makes for their indices: of the one
    /// around the types with `lives`, or of the outermost one in them if `inside` is 1.
    pub fn release(
        &mut self,
        shape: &Shape,
        lives: &[Life],
        inside: u32,
        f: impl FnMut(&mut Self) -> Life,
    ) -> Vec<Life> {
        self.release_for(&mut Binder::default(), shape, lives, inside, f)
    }

    /// The same with those that `binder` has already.
    pub fn release_for(
        &mut self,
        binder: &mut Binder,
        shape: &Shape,
        lives: &[Life],
        inside: u32,
        mut f: impl FnMut(&mut Self) -> Life,
    ) -> Vec<Life> {
        let positions = shape.positions.iter().zip(lives);
        positions
            .map(|(p, &l)| self.release_one(binder, (l, p.depth), inside, &mut f))
            .collect()
    }

    /// The same for one lifetime at a position inside of `at` binders.
    pub fn release_one(
        &mut self,
        binder: &mut Binder,
        (life, at): (Life, u32),
        inside: u32,
        f: &mut impl FnMut(&mut Self) -> Life,
    ) -> Life {
        let life = self.known(life);
        match life.in_binder() {
            Some((depth, _)) if depth + inside > at => life.outside(1),
            Some((depth, index)) if depth + inside == at => {
                let i = index as usize;
                if binder.0.len() <= i {
                    binder.0.resize(i + 1, None);
                }
                *binder.0[i].get_or_insert_with(|| f(self))
            }
            _ => life,
        }
    }
}

/// What stands for the lifetimes of a binder, by their indices there.
#[derive(Debug, Default)]
pub(super) struct Binder(Vec<Option<Life>>);
