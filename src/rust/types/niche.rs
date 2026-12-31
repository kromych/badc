//! Values that a scalar never has. Enums use them to tell their variants apart.

use alloc::vec::Vec;

use super::FixedInt;

/// A scalar with values that it never has: it has those from `first` to `last`, where 0 comes
/// after the largest number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Niche {
    pub offset: u64,
    pub kind: FixedInt,
    first: u128,
    last: u128,
}

impl Niche {
    /// The niche of a scalar with the values from `first` to `last`, if it does not have all.
    pub fn new(kind: FixedInt, first: u128, last: u128) -> Option<Self> {
        let niche = Self {
            offset: 0,
            kind,
            first,
            last,
        };
        (niche.available() > 0).then_some(niche)
    }

    /// The niche in a type whose part at `offset` has this one.
    pub fn after(self, offset: u64) -> Self {
        let offset = self.offset + offset;
        Self { offset, ..self }
    }

    pub fn size(&self) -> u64 {
        self.kind.bytes()
    }

    /// The first and the last value that the scalar has.
    pub fn range(&self) -> (u128, u128) {
        (self.first, self.last)
    }

    /// The number of values that the scalar never has.
    pub fn available(&self) -> u128 {
        self.first.wrapping_sub(self.last).wrapping_sub(1) & self.kind.mask()
    }

    /// Takes `count` neighboring values, on the side of the range that is closer to 0 unless
    /// they go past it. Returns the first of them, and the niche that is left.
    pub fn reserve(self, count: u128) -> Option<(u128, Option<Self>)> {
        let Self {
            kind, first, last, ..
        } = self;
        if count > self.available() {
            return None;
        }
        let mask = kind.mask();
        let distance = |bits: u128| {
            let shift = 128 - u32::from(kind.bits());
            (((bits << shift) as i128) >> shift).unsigned_abs()
        };
        let below = if count == 1 && (first, last) != (0, 1) {
            distance(first.wrapping_sub(1)) <= distance(last.wrapping_add(1))
        } else if first > last {
            false
        } else if first <= mask - last {
            count <= first
        } else {
            (1..=last).contains(&(last.wrapping_add(count) & mask))
        };
        let (start, first, last) = if below {
            let start = first.wrapping_sub(count) & mask;
            (start, start, last)
        } else {
            let end = last.wrapping_add(count) & mask;
            (last.wrapping_add(1) & mask, first, end)
        };
        let left = Self::new(kind, first, last).map(|n| n.after(self.offset));
        Some((start, left))
    }
}

/// The first and the last value of the shortest range that has all `values` of the type.
pub(super) fn shortest_range(mut values: Vec<u128>, kind: FixedInt) -> (u128, u128) {
    values.sort_unstable();
    let (Some(&min), Some(&max)) = (values.first(), values.last()) else {
        return (0, 0);
    };
    let length = |&(first, last): &(u128, u128)| last.wrapping_sub(first) & kind.mask();
    let neighbors = values.windows(2).filter(|w| w[0] != w[1]);
    let around = neighbors.map(|w| (w[1], w[0]));
    let ranges = core::iter::once((min, max)).chain(around);
    ranges.min_by_key(length).unwrap_or((min, max))
}
