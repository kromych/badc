//! Lifetimes while a body is checked, and which of them have to outlive which.

use alloc::vec::Vec;

use crate::hash::HashMap;

use super::super::lifetimes::Lt;
use super::super::positions::{Nested, Shape, Variance};
use super::super::ty::Ty;
use crate::rust::span::Span;

/// A lifetime in the type of a value: one of the table, or one that a binder in the type has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) struct Life(u32);

impl Life {
    pub const STATIC: Self = Self(0);
    const BOUND: u32 = 1 << 31;

    fn bound(depth: u32, index: u32) -> Self {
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

    /// The index in the table.
    pub fn index(self) -> usize {
        assert!(!self.is_bound(), "a bound lifetime is in no table");
        self.0 as usize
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
    fn under(self, binders: u32) -> Self {
        match self.in_binder() {
            Some((depth, index)) => Self::bound(depth + binders, index),
            None => self,
        }
    }
}

/// A type with its lifetimes, one for each position.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Live {
    pub ty: Ty,
    pub lives: Vec<Life>,
}

/// Where a lifetime comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Origin {
    Static,
    /// The lifetime parameter of the function with this index.
    Param(u32),
    /// A lifetime that all of those in the type parameter with this index outlive.
    OfType(u32),
    /// Every lifetime: what holds for this one holds for all. It is made for the binders of this
    /// level, and what is outside of them cannot depend on it.
    Any(u32),
    /// One that the check finds, inside of the binders of this level.
    Open(u32),
}

/// Why a lifetime has to outlive another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Cause {
    /// The point of the flow at which the value passes.
    pub point: u32,
    pub span: Span,
}

/// `longer` has to outlive `shorter`: what the first one lends out can be behind the second one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Flow {
    pub longer: Life,
    pub shorter: Life,
    pub cause: Cause,
}

pub(super) struct Lives {
    pub origins: Vec<Origin>,
    pub flows: Vec<Flow>,
    /// That of the next flows.
    pub cause: Cause,
    level: u32,
}

/// Which side of a flow has a lifetime.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Side {
    From,
    To,
}

impl Lives {
    pub fn new() -> Self {
        let (point, span) = (0, Span::DUMMY);
        Self {
            origins: alloc::vec![Origin::Static],
            flows: Vec::new(),
            cause: Cause { point, span },
            level: 0,
        }
    }

    pub fn add(&mut self, origin: Origin) -> Life {
        self.origins.push(origin);
        Life(self.origins.len() as u32 - 1)
    }

    pub fn open(&mut self) -> Life {
        self.add(Origin::Open(self.level))
    }

    pub fn open_list(&mut self, count: usize) -> Vec<Life> {
        (0..count).map(|_| self.open()).collect()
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

    /// Notes that `longer` has to outlive `shorter`. Nothing is known of one that a binder around
    /// both types has.
    // TODO: two different ones cannot be equal.
    pub fn outlives(&mut self, longer: Life, shorter: Life) {
        let is_bound = longer.is_bound() || shorter.is_bound();
        if longer != shorter && longer != Life::STATIC && !is_bound {
            let cause = self.cause;
            self.flows.push(Flow {
                longer,
                shorter,
                cause,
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
    /// lifetimes is expected (Reference, `subtyping`). `shape` is that of the type.
    pub fn flow(&mut self, shape: &Shape, from: &[Life], to: &[Life]) {
        let is_bound = |l: &Life| l.is_bound();
        if !from.iter().chain(to).any(is_bound) {
            let lives = from.iter().zip(to);
            for (p, (&a, &b)) in shape.positions.iter().zip(lives) {
                self.relate(p.variance, a, b);
            }
            return;
        }
        // A type for all lifetimes is a subtype of the one for each (`subtype.higher-ranked`). Of
        // equal types, each is a subtype of the other.
        let is_equal = |v: Variance| v == Variance::Invariant;
        let has_equal = shape.binders.iter().any(|b| is_equal(b.variance));
        self.enter();
        self.flow_in_binders(shape, from, to, false);
        if has_equal {
            self.flow_in_binders(shape, from, to, true);
        }
        self.leave();
    }

    /// The flow of the free lifetimes, and of those of the binders with one side for all
    /// lifetimes and the other one for some. With `is_back`, the sides change in the binders of
    /// types that have to be equal.
    fn flow_in_binders(&mut self, shape: &Shape, from: &[Life], to: &[Life], is_back: bool) {
        let mut found: HashMap<(Side, u32, u32), Life> = HashMap::default();
        for (p, (&a, &b)) in shape.positions.iter().zip(from.iter().zip(to)) {
            let mut of = |s: &mut Self, l: Life, side: Side| {
                let (depth, index) = match l.in_binder() {
                    Some((depth, index)) if depth < p.depth => (depth, index),
                    // One of a binder around the type is the same on both sides.
                    _ => return l,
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
                *found
                    .entry((side, binder, index))
                    .or_insert_with(|| match is_open {
                        true => s.open(),
                        false => s.any(),
                    })
            };
            let (a, b) = (of(self, a, Side::From), of(self, b, Side::To));
            self.relate(p.variance, a, b);
        }
    }

    fn relate(&mut self, variance: Variance, a: Life, b: Life) {
        match variance {
            Variance::Independent => {}
            Variance::Covariant => self.outlives(a, b),
            Variance::Contravariant => self.outlives(b, a),
            Variance::Invariant => self.equal(a, b),
        }
    }

    /// The number of the lifetimes of the binder around the types with `lives` that these name.
    pub fn count_bound(&self, shape: &Shape, lives: &[Life]) -> u32 {
        let own = shape.positions.iter().zip(lives);
        let own = own.filter_map(|(p, l)| match l.in_binder() {
            Some((depth, index)) if depth == p.depth => Some(index + 1),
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
        mut f: impl FnMut(&mut Self, u32) -> Life,
    ) -> Vec<Life> {
        let mut known: Vec<Option<Life>> = Vec::new();
        let mut out = Vec::with_capacity(lives.len());
        for (p, &l) in shape.positions.iter().zip(lives) {
            out.push(match l.in_binder() {
                Some((depth, _)) if depth + inside > p.depth => l.outside(1),
                Some((depth, index)) if depth + inside == p.depth => {
                    let i = index as usize;
                    if known.len() <= i {
                        known.resize(i + 1, None);
                    }
                    *known[i].get_or_insert_with(|| f(self, index))
                }
                _ => l,
            });
        }
        out
    }
}
