//! Lifetimes while a body is checked, and which of them have to outlive which.

use alloc::vec::Vec;

use crate::hash::HashMap;

use super::super::super::TraitId;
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
    pub fn in_binder(self) -> Option<(u32, u32)> {
        self.is_bound()
            .then_some(((self.0 & !Self::BOUND) >> 16, self.0 & 0xffff))
    }

    /// Whether it is that of a binder in a type, at a position inside of `depth` binders.
    pub fn is_bound_within(self, depth: u32) -> bool {
        self.in_binder().is_some_and(|(of, _)| of < depth)
    }

    /// That of a relation of a type with `lives`. The relation has the numbers of the positions,
    /// and the lifetimes of binders that only a declaration has.
    pub fn of_relation(lt: Lt, lives: &[Self]) -> Self {
        match lt {
            Lt::Param(i) => lives[i as usize],
            Lt::Bound { depth, index } => Self::bound(depth, index),
            Lt::Static | Lt::Open | Lt::Error => Self::STATIC,
        }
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

    fn bound(depth: u32, index: u32) -> Self {
        Life::bound(depth, index)
    }

    fn outside(self, binders: u32) -> Self {
        Life::outside(self, binders)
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
    /// The same for all in the type with this index, whatever it stands for, in a check of what
    /// the item concludes.
    OfArgument(u32),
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
    /// An impl of this trait has to be one for the type with what that binds.
    Implemented(TraitId),
    /// The `impl Trait` type of the function with this index stands for it.
    Hidden(u32),
    /// The source writes the type.
    Written,
    Other,
}

/// Where a demand arises.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum At {
    Everywhere,
    /// Where a value passes this point of the flow.
    Point(u32),
    /// At a point that nothing leads to. Such demands do not count.
    Nowhere,
}

/// Why a lifetime has to outlive another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Cause {
    pub at: At,
    pub span: Span,
    pub why: Why,
}

impl Cause {
    /// For what the declaration demands.
    pub fn always(span: Span) -> Self {
        Self {
            at: At::Everywhere,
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
}

/// The lifetimes of a type whose binders have been opened.
#[derive(Debug, Default)]
pub(super) struct Opened {
    /// Those of the type itself.
    pub written: Vec<Life>,
    pub lives: Vec<Life>,
    /// For each that a binder has: how many binders are around that one with it, and whether the
    /// lifetime is one that the check finds and not every one.
    pub binders: Vec<Option<(u32, bool)>>,
}

impl Opened {
    fn push(&mut self, written: Life, (life, binder): (Life, Option<(u32, bool)>)) {
        self.written.push(written);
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
        }
    }

    pub fn add(&mut self, origin: Origin) -> Life {
        self.origins.push(origin);
        Life::at(self.origins.len() - 1)
    }

    pub fn open(&mut self) -> Life {
        self.add(Origin::Open(self.level))
    }

    /// The point at which demands arise, and the number of the binders around them. What has been
    /// demanded there does not have to be again.
    pub fn place(&self) -> (At, u32) {
        (self.cause.at, self.level)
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

    /// Whether something has to hold for all lifetimes in the place of `life`.
    pub fn is_any(&self, life: Life) -> bool {
        !life.is_bound() && matches!(self.origins[life.index()], Origin::Any(_))
    }

    /// Notes that `longer` has to outlive `shorter`. Nothing is known of one that a binder around
    /// both types has.
    // TODO: two different ones cannot be equal.
    pub fn outlives(&mut self, longer: Life, shorter: Life) {
        let is_bound = longer.is_bound() || shorter.is_bound();
        let cause = self.cause;
        if longer != shorter && longer != Life::STATIC && !is_bound && cause.at != At::Nowhere {
            self.flows.push(Flow {
                longer,
                shorter,
                cause,
                alias: None,
            });
        }
    }

    /// Notes that something has to hold which cannot.
    pub fn never(&mut self) {
        let any = self.any();
        self.outlives(any, Life::STATIC);
    }

    pub fn equal(&mut self, a: Life, b: Life) {
        self.outlives(a, b);
        self.outlives(b, a);
    }

    /// The lifetime among the first `count` ones that the flows from `first` on make equal to
    /// `life`, or `life` if there is none.
    pub fn told(&self, life: Life, first: usize, count: usize) -> Life {
        self.told_to_be(life, first, |l| l.index() < count)
    }

    /// The same for the first lifetime that `is_wanted`.
    pub fn told_to_be(&self, life: Life, first: usize, is_wanted: impl Fn(Life) -> bool) -> Life {
        if life.is_bound() || is_wanted(life) {
            return life;
        }
        let reached = |ends: fn(&Flow) -> (Life, Life)| {
            let (mut found, mut next) = (alloc::vec![life], 0);
            while let Some(&at) = found.get(next) {
                next += 1;
                for (from, to) in self.flows[first..].iter().map(ends) {
                    if from == at && !found.contains(&to) {
                        found.push(to);
                    }
                }
            }
            found
        };
        let longer = reached(|f| (f.shorter, f.longer));
        let shorter = reached(|f| (f.longer, f.shorter));
        // Nothing has to outlive `'static`.
        let is_same = |l: &Life| *l == Life::STATIC || is_wanted(*l) && longer.contains(l);
        shorter.into_iter().find(is_same).unwrap_or(life)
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
        let is_bound = |l: &Life| l.is_bound();
        if shape.binders.is_empty() || !from.iter().chain(to).any(is_bound) {
            let lives = from.iter().zip(to);
            for (p, (&a, &b)) in shape.positions.iter().zip(lives) {
                self.relate(p.variance, a, b);
            }
            return Vec::new();
        }
        // A type for all lifetimes is a subtype of the one for each (`subtype.higher-ranked`). Of
        // equal types, each is a subtype of the other.
        let is_equal = |v: Variance| v == Variance::Invariant;
        let has_equal = shape.binders.iter().any(|b| is_equal(b.variance));
        self.enter();
        let pairs = from.iter().copied().zip(to.iter().copied());
        let pairs: Vec<(Life, Life)> = pairs.collect();
        let mut out = alloc::vec![self.flow_in_binders(shape, &pairs, false)];
        if has_equal {
            out.push(self.flow_in_binders(shape, &pairs, true));
        }
        self.leave();
        out
    }

    /// The flow of the free lifetimes, and of those of the binders with one side for all
    /// lifetimes and the other one for some. With `is_back`, the sides change in the binders of
    /// types that have to be equal. The lifetimes of such a binder are then the same ones, whatever
    /// the type does with them.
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
                    _ => return (l, None, false),
                };
                let mut binder = p.binder.expect("the type has the binder");
                for _ in 0..depth {
                    binder = shape.binders[binder as usize]
                        .outer
                        .expect("the type has the binder");
                }
                let of_binder = shape.binders[binder as usize].variance;
                let is_from_open = match of_binder {
                    Variance::Independent | Variance::Covariant => true,
                    Variance::Contravariant => false,
                    Variance::Invariant => is_back,
                };
                let is_open = is_from_open == (side == Side::From);
                // The binder is this one of those around the position, from the outside. What an
                // outer one has cannot be chosen for a lifetime of an inner one.
                let level = p.depth - depth;
                let life = *found.entry((side, binder, index)).or_insert_with(|| {
                    s.level += level - 1;
                    let life = match is_open {
                        true => s.open(),
                        false => s.any(),
                    };
                    s.level -= level - 1;
                    life
                });
                let is_equal = of_binder == Variance::Invariant;
                (life, Some((level, is_open)), is_equal)
            };
            let (from, to) = (of(self, a, Side::From), of(self, b, Side::To));
            let variance = match from.2 || to.2 {
                true => Variance::Invariant.of(p.variance),
                false => p.variance,
            };
            self.relate(variance, from.0, to.0);
            opened[0].push(a, (from.0, from.1));
            opened[1].push(b, (to.0, to.1));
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
        let own = own.filter_map(|(p, l)| match l.in_binder() {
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
        match life.in_binder() {
            Some((depth, _)) if depth + inside > at => life.outside(1),
            Some((depth, index)) if depth + inside == at => {
                let known = binder.at(index);
                known.get_or_insert_with(|| f(self)).under(at - inside)
            }
            _ => life,
        }
    }
}

/// What stands for the lifetimes of a binder, by their indices there.
#[derive(Debug, Default)]
pub(super) struct Binder(Vec<Option<Life>>);

impl Binder {
    fn at(&mut self, index: u32) -> &mut Option<Life> {
        let i = index as usize;
        if self.0.len() <= i {
            self.0.resize(i + 1, None);
        }
        &mut self.0[i]
    }

    /// `life`, as it is outside of the binder, stands for the lifetime `index` if none does yet.
    pub fn tell(&mut self, index: u32, life: Life) {
        self.at(index).get_or_insert(life);
    }
}
