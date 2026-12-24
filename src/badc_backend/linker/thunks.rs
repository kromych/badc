//! AArch64 range-extension thunks. A `b` / `bl` (`R_AARCH64_JUMP26` /
//! `R_AARCH64_CALL26`) reaches 128 MiB either way; a branch whose target
//! lies farther goes to a thunk the merge placed in an island between
//! units, as GNU ld's and lld's veneers do. The thunk reaches its target
//! by a 64-bit offset from its own address, so the merge resolves it as it
//! resolves any branch within `.text`, and it changes only x16 and x17,
//! which AAPCS64 (6.4, "Use of IP0 and IP1 by the linker") leaves to it.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::badc_codegen::aarch64::encode::{Reg, enc_add_reg, enc_adr, enc_br, enc_movk, enc_movz};

/// The distance a `b` / `bl` reaches either way.
const BRANCH_REACH: i64 = 1 << 27;

/// The largest run of units between two islands. Half the reach, so a unit
/// no larger than the reach has an island within reach of each of its sites.
const ISLAND_SPACING: u64 = 1 << 26;

/// `adr`, four moves, `add` and `br`.
const THUNK_SIZE: usize = 28;

/// Whether a branch at `site` reaches `target`.
pub(crate) fn reaches(site: i64, target: i64) -> bool {
    (-BRANCH_REACH..BRANCH_REACH).contains(&(target - site))
}

/// The islands of a merged `.text` and the thunks placed in them.
#[derive(Debug, Clone, Default)]
pub struct ThunkIslands {
    islands: Vec<Island>,
}

#[derive(Debug, Clone)]
struct Island {
    start: usize,
    end: usize,
    next: usize,
    /// Thunk offset by target offset.
    thunks: BTreeMap<i64, usize>,
}

impl ThunkIslands {
    /// Reserve an island at the end of `text` with room for `count` thunks.
    pub(crate) fn reserve(&mut self, text: &mut Vec<u8>, count: usize) {
        if count == 0 {
            return;
        }
        let start = text.len().next_multiple_of(4);
        let end = start + count * THUNK_SIZE;
        text.resize(end, 0);
        let thunks = BTreeMap::new();
        self.islands.push(Island {
            start,
            end,
            next: start,
            thunks,
        });
    }

    /// The offset a branch at `site` to `target` takes: `target` when it
    /// reaches it, else the thunk for `target` in an island within reach of
    /// `site`, written on first use. `None` when no island has one or room.
    pub(crate) fn route(&mut self, text: &mut [u8], site: i64, target: i64) -> Option<i64> {
        if reaches(site, target) {
            return Some(target);
        }
        let in_reach =
            |i: &&mut Island| reaches(site, i.start as i64) && reaches(site, i.end as i64 - 4);
        let mut near: Vec<&mut Island> = self.islands.iter_mut().filter(in_reach).collect();
        if let Some(&at) = near.iter().find_map(|i| i.thunks.get(&target)) {
            return Some(at as i64);
        }
        near.sort_by_key(|i| (i.start as i64 - site).unsigned_abs());
        let island = near.into_iter().find(|i| i.next + THUNK_SIZE <= i.end)?;
        let at = island.next;
        island.next += THUNK_SIZE;
        island.thunks.insert(target, at);
        write_thunk(&mut text[at..at + THUNK_SIZE], target - at as i64);
        Some(at as i64)
    }
}

/// `adr x16, .`, x17 = `delta`, `add x16, x16, x17`, `br x16`.
fn write_thunk(out: &mut [u8], delta: i64) {
    let (ip0, ip1) = (Reg(16), Reg(17));
    let part = |k: u8| (delta >> (16 * k)) as u16;
    let words = [
        enc_adr(ip0, 0),
        enc_movz(ip1, part(0), 0),
        enc_movk(ip1, part(1), 1),
        enc_movk(ip1, part(2), 2),
        enc_movk(ip1, part(3), 3),
        enc_add_reg(ip0, ip0, ip1),
        enc_br(ip0),
    ];
    for (slot, insn) in out.as_chunks_mut::<4>().0.iter_mut().zip(words) {
        *slot = insn.word.to_le_bytes();
    }
}

/// The islands a merge of units with `.text` sizes `sizes`, whose branch
/// relocations name `targets[i]` distinct targets, reserves: `(i, count)`
/// places one before unit `i` (`i == sizes.len()` after the last) with room
/// for `count` thunks. `extra` bounds the bytes the merge appends after the
/// units. None when the whole `.text` is within reach of every site.
pub(crate) fn plan_islands(sizes: &[u64], targets: &[usize], extra: u64) -> Vec<(usize, usize)> {
    let total: u64 = sizes.iter().sum::<u64>() + extra;
    if total < BRANCH_REACH as u64 {
        return Vec::new();
    }
    let mut at = Vec::new();
    let mut run = 0u64;
    for (i, &size) in sizes.iter().enumerate() {
        if run + size > ISLAND_SPACING {
            at.push(i);
            run = 0;
        }
        run += size;
    }
    at.push(sizes.len());
    let starts: Vec<u64> = (sizes.iter())
        .scan(0u64, |pos, &s| {
            let start = *pos;
            *pos += s;
            Some(start)
        })
        .collect();
    let pos = |i: usize| starts.get(i).copied().unwrap_or(total - extra);
    (at.into_iter())
        .map(|i| {
            let p = pos(i);
            let near = |u: &usize| {
                let (lo, hi) = (starts[*u], starts[*u] + sizes[*u]);
                lo < p.saturating_add(BRANCH_REACH as u64) && hi + (BRANCH_REACH as u64) > p
            };
            (i, (0..sizes.len()).filter(near).map(|u| targets[u]).sum())
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The offset the thunk at `at` branches to: `adr` yields `at`, the moves
    /// the offset added to it.
    pub(crate) fn thunk_target(text: &[u8], at: usize) -> i64 {
        let word =
            |k: usize| u32::from_le_bytes(text[at + 4 * k..at + 4 * k + 4].try_into().unwrap());
        let delta = (1..5).fold(0u64, |acc, k| {
            acc | (((word(k) >> 5) & 0xffff) as u64) << (16 * (k - 1))
        });
        at as i64 + delta as i64
    }

    #[test]
    fn a_branch_beyond_reach_takes_a_thunk_in_an_island_within_its_reach() {
        let mut text = alloc::vec![0u8; 64];
        let mut islands = ThunkIslands::default();
        islands.reserve(&mut text, 2);
        let target = (text.len() + BRANCH_REACH as usize + 4096) as i64;
        text.resize(target as usize + 4, 0);
        let via = islands
            .route(&mut text, 0, target)
            .expect("an island is within reach");
        assert!(via != target && reaches(0, via));
        assert_eq!(thunk_target(&text, via as usize), target);
        assert_eq!(
            islands.route(&mut text, 8, target),
            Some(via),
            "one thunk per target"
        );
        assert_eq!(islands.route(&mut text, target - 16, target), Some(target));
        let site = BRANCH_REACH + 32;
        let back = (islands.route(&mut text, site, 4)).expect("a thunk serves a branch backward");
        assert_eq!(thunk_target(&text, back as usize), 4);
        assert_eq!(
            islands.route(&mut text, 16, target + 8),
            None,
            "the island is full"
        );
    }

    #[test]
    fn islands_are_planned_only_for_a_text_beyond_reach() {
        assert!(plan_islands(&[1 << 20, 1 << 24], &[3, 4], 0).is_empty());
        let big = 185 << 20;
        let plan = plan_islands(&[1024, big, 200 << 10], &[2, 5, 7], 64);
        assert_eq!(
            plan.iter().map(|&(at, _)| at).collect::<Vec<_>>(),
            [1, 2, 3]
        );
        assert_eq!(
            plan.iter().map(|&(_, count)| count).collect::<Vec<_>>(),
            [7, 12, 12]
        );
    }
}
