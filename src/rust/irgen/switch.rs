//! Choosing one of several blocks by an integer.

use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Reverse;

use crate::badc_codegen::ir::{BinOp, BlockId, ValueId};

use super::expr::FnIrGen;

/// Where the code goes on for the values from `lo` to `hi`, both of which are included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Case {
    pub lo: i128,
    pub hi: i128,
    pub to: BlockId,
}

/// The integer that a switch looks at. The register has its sign or zeros in the unused bits.
#[derive(Clone, Copy)]
pub(super) struct Number {
    pub value: ValueId,
    pub is_signed: bool,
    /// The least and the greatest value of the type.
    pub least: i128,
    pub most: i128,
}

/// The cases in order, those that meet and lead to one block as one.
fn joined(mut cases: Vec<Case>) -> Vec<Case> {
    cases.sort_unstable_by_key(|c| c.lo);
    let mut out: Vec<Case> = Vec::with_capacity(cases.len());
    for c in cases {
        match out.last_mut() {
            Some(last) if last.to == c.to && last.hi + 1 >= c.lo => last.hi = last.hi.max(c.hi),
            _ => out.push(c),
        }
    }
    out
}

/// The block to which most cases lead.
fn most_common(cases: &[Case]) -> Option<BlockId> {
    let mut counts: Vec<(BlockId, usize)> = Vec::new();
    for c in cases {
        match counts.iter_mut().find(|(to, _)| *to == c.to) {
            Some((_, n)) => *n += 1,
            None => counts.push((c.to, 1)),
        }
    }
    // The first of several.
    counts
        .iter()
        .rev()
        .max_by_key(|(_, n)| *n)
        .map(|(to, _)| *to)
}

impl FnIrGen<'_, '_> {
    /// Jumps to the block of the case that `n` belongs to, or to `other`. Without `other`, it
    /// belongs to one of them. The cases do not overlap.
    pub(super) fn emit_switch(&mut self, n: Number, cases: Vec<Case>, other: Option<BlockId>) {
        let mut cases = joined(cases);
        let Some(other) = other.or_else(|| most_common(&cases)) else {
            return self.trap();
        };
        cases.retain(|c| c.to != other);
        if !self.emit_bit_test(n, &cases, other) && !self.emit_jump_table(n, &cases, other) {
            self.emit_search(n, &cases, other);
        }
    }

    /// `n` minus `start`, and whether that is less than `count`, both without a sign.
    fn distance_below(&mut self, n: Number, start: i128, count: i128) -> (ValueId, ValueId) {
        let distance = match start {
            0 => n.value,
            _ => self.b.binop_imm(BinOp::Sub, n.value, start as i64),
        };
        (
            distance,
            self.b.binop_imm(BinOp::Ult, distance, count as i64),
        )
    }

    fn emit_jump_table(&mut self, n: Number, cases: &[Case], other: BlockId) -> bool {
        const LEAST_CASES: usize = 6;
        const MOST_ENTRIES: i128 = 65536;
        let ([first, .., last], true) = (cases, cases.len() >= LEAST_CASES) else {
            return false;
        };
        let count = last.hi - first.lo + 1;
        if count > 2 * cases.len() as i128 || count > MOST_ENTRIES {
            return false;
        }
        let mut targets = vec![other; count as usize];
        for c in cases {
            let (lo, hi) = (c.lo - first.lo, c.hi - first.lo);
            targets[lo as usize..=hi as usize].fill(c.to);
        }
        let (index, is_in) = self.distance_below(n, first.lo, count);
        let dispatch = self.b.new_block();
        self.b.branch_zero(is_in, other, dispatch);
        self.b.switch_to(dispatch);
        self.b.jump_table(index, targets);
        true
    }

    /// The same with a mask for each block, if there are few blocks and the values are close to
    /// each other.
    fn emit_bit_test(&mut self, n: Number, cases: &[Case], other: BlockId) -> bool {
        const MOST_BLOCKS: usize = 3;
        let [first, .., last] = cases else {
            return false;
        };
        let count = last.hi - first.lo + 1;
        if cases.len() < 3 || count > 64 {
            return false;
        }
        let mut masks: Vec<(BlockId, u64)> = Vec::new();
        for c in cases {
            let bits = (1u128 << (c.hi - c.lo + 1)) - 1;
            let bits = (bits << (c.lo - first.lo)) as u64;
            match masks.iter_mut().find(|(to, _)| *to == c.to) {
                Some((_, mask)) => *mask |= bits,
                None => masks.push((c.to, bits)),
            }
        }
        if masks.len() > MOST_BLOCKS || cases.len() < masks.len() + 2 {
            return false;
        }
        masks.sort_by_key(|&(_, mask)| Reverse(mask.count_ones()));
        let (index, is_in) = self.distance_below(n, first.lo, count);
        let check = self.b.new_block();
        self.b.branch_zero(is_in, other, check);
        self.b.switch_to(check);
        for (i, &(to, mask)) in masks.iter().enumerate() {
            let is_last = i + 1 == masks.len();
            let next = if is_last { other } else { self.b.new_block() };
            let is_it = match mask.count_ones() {
                1 => (self.b).binop_imm(BinOp::Eq, index, i64::from(mask.trailing_zeros())),
                _ => {
                    let mask = self.b.imm(mask as i64);
                    let bit = self.b.binop(BinOp::Shru, mask, index);
                    self.b.binop_imm(BinOp::And, bit, 1)
                }
            };
            self.b.branch_nonzero(is_it, to, next);
            if !is_last {
                self.b.switch_to(next);
            }
        }
        true
    }

    /// The same with comparisons.
    fn emit_search(&mut self, n: Number, cases: &[Case], other: BlockId) {
        const MOST_IN_A_ROW: usize = 3;
        let [first, rest @ ..] = cases else {
            return self.b.jmp(other);
        };
        if rest.is_empty() {
            return self.emit_case(n, first, other);
        }
        if cases.len() <= MOST_IN_A_ROW && cases.iter().all(|c| c.lo == c.hi) {
            let next = self.b.new_block();
            self.emit_case(n, first, next);
            self.b.switch_to(next);
            return self.emit_search(n, rest, other);
        }
        let (below, above) = cases.split_at(cases.len() / 2);
        let start = above[0].lo;
        let is_below = if n.is_signed { BinOp::Lt } else { BinOp::Ult };
        let is_below = self.b.binop_imm(is_below, n.value, start as i64);
        let (bb_below, bb_above) = (self.b.new_block(), self.b.new_block());
        self.b.branch_nonzero(is_below, bb_below, bb_above);
        self.b.switch_to(bb_below);
        self.emit_search(
            Number {
                most: start - 1,
                ..n
            },
            below,
            other,
        );
        self.b.switch_to(bb_above);
        self.emit_search(Number { least: start, ..n }, above, other);
    }

    fn emit_case(&mut self, n: Number, c: &Case, other: BlockId) {
        let (is_least, is_most) = (c.lo <= n.least, c.hi >= n.most);
        let (below, above) = match n.is_signed {
            true => (BinOp::Le, BinOp::Ge),
            false => (BinOp::Ule, BinOp::Uge),
        };
        let is_in = match (is_least, is_most) {
            (true, true) => return self.b.jmp(c.to),
            // A `bool`.
            _ if (n.least, n.most, c.lo) == (0, 1, 1) => n.value,
            _ if c.lo == c.hi => self.b.binop_imm(BinOp::Eq, n.value, c.lo as i64),
            (true, false) => self.b.binop_imm(below, n.value, c.hi as i64),
            (false, true) => self.b.binop_imm(above, n.value, c.lo as i64),
            (false, false) => self.distance_below(n, c.lo, c.hi - c.lo + 1).1,
        };
        self.b.branch_nonzero(is_in, c.to, other);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases_that_meet_become_one() {
        let case = |lo, hi, to| Case { lo, hi, to };
        let cases = vec![
            case(5, 5, 1),
            case(1, 2, 1),
            case(3, 4, 1),
            case(7, 9, 1),
            case(6, 6, 2),
        ];
        let expected = [case(1, 5, 1), case(6, 6, 2), case(7, 9, 1)];
        assert_eq!(joined(cases), expected);
        assert_eq!(most_common(&expected), Some(1));
        assert_eq!(most_common(&[case(1, 1, 4), case(2, 2, 3)]), Some(4));
        assert_eq!(most_common(&[]), None);
    }
}
