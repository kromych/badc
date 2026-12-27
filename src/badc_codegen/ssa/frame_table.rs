//! The table by which a program leaves its own frames when a panic unwinds the stack. It is
//! behind the code of the unit, and its offsets are relative to it, so it needs no relocations.
//!
//! All parts are 32-bit words: the number of functions and that of landings; for each function
//! the distance from its start to the table, the index of its rule, and that of its first
//! landing, with an entry for the end after the last function; for each landing the offsets of
//! the return address and of the cleanup from the start of the function; and the rules. A rule is
//! the number of the register of which the canonical frame address (CFA) is a part and the number
//! of saved registers, the distance from that register to the CFA, and for each saved register
//! its number and its distance below the CFA.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use super::cfi::{CfiOp, CfiReg, FrameOps};
use crate::badc_codegen::Landing;

/// The rule of code without a described frame.
const NO_RULE: u32 = u32::MAX;

/// A function with a frame.
pub(crate) struct Described<'a> {
    pub ops: FrameOps,
    pub landings: &'a [Landing],
}

/// Where a function keeps what its caller needs.
#[derive(Clone, Debug)]
struct Rule {
    /// The canonical frame address is at this distance from the value of the register.
    register: u64,
    distance: i64,
    /// Registers with the offsets of their values from the CFA.
    saved: BTreeMap<u64, i64>,
}

impl Rule {
    /// The rule in force after the operations `ops`. At the start of a function it is `entry`.
    fn of(entry: (u64, i64), ops: &[(u32, CfiOp)]) -> Self {
        let number = |reg: &CfiReg| match reg {
            CfiReg::Num(n) => *n,
            CfiReg::Name(_) => unreachable!("the emitters number the registers"),
        };
        let mut rule = Self {
            register: entry.0,
            distance: entry.1,
            saved: BTreeMap::new(),
        };
        let mut kept = Vec::new();
        for (_, op) in ops {
            match op {
                CfiOp::DefCfa { reg, off } => (rule.register, rule.distance) = (number(reg), *off),
                CfiOp::DefCfaRegister(reg) => rule.register = number(reg),
                CfiOp::DefCfaOffset(off) => rule.distance = *off,
                CfiOp::Offset { reg, off } => {
                    rule.saved.insert(number(reg), *off);
                }
                CfiOp::Restore(reg) => {
                    rule.saved.remove(&number(reg));
                }
                CfiOp::RememberState => kept.push(rule.clone()),
                CfiOp::RestoreState => rule = kept.pop().unwrap_or(rule),
                _ => {}
            }
        }
        rule
    }

    fn words(&self) -> Vec<u32> {
        let mut out = alloc::vec![
            self.register as u32 | (self.saved.len() as u32) << 8,
            self.distance as u32,
        ];
        for (&reg, &off) in &self.saved {
            assert!(
                off < 0 && off % 8 == 0,
                "a save at {off} from the frame address"
            );
            out.push((reg as u32) << 24 | (-off / 8) as u32);
        }
        out
    }
}

/// The table for the functions between the offsets `ends`, each a start and an end, when it is
/// placed at the offset `at`. `described` are those with a frame, by their starts. `entry` is
/// the register and the distance from which the frame address follows at each start.
pub(crate) fn frame_table(
    at: usize,
    entry: (u64, i64),
    ends: &[(usize, usize)],
    described: &BTreeMap<usize, Described<'_>>,
) -> Vec<u8> {
    let mut rules: Vec<u32> = Vec::new();
    let mut known: BTreeMap<Vec<u32>, u32> = BTreeMap::new();
    let (mut functions, mut landings) = (Vec::new(), Vec::new());
    let mut count = 0u32;
    let mut add = |begin: usize, rule: u32, first: usize| {
        functions.extend([(at - begin) as u32, rule, first as u32]);
        count += 1;
    };
    let mut is_gap = false;
    for &(begin, _) in ends {
        let first = landings.len() / 2;
        let Some(f) = described.get(&begin) else {
            if !core::mem::replace(&mut is_gap, true) {
                add(begin, NO_RULE, first);
            }
            continue;
        };
        is_gap = false;
        // The first epilogue begins behind the body.
        let is_epilogue = |op: &(u32, CfiOp)| op.1 == CfiOp::RememberState;
        let body = f.ops.iter().position(is_epilogue).unwrap_or(f.ops.len());
        let rule = Rule::of(entry, &f.ops[..body]).words();
        debug_assert!(
            f.landings.iter().all(|l| {
                // What is noted at the end of a call is not in force in it.
                let before = f.ops.partition_point(|op| op.0 < l.call_end);
                Rule::of(entry, &f.ops[..before]).words() == rule
            }),
            "calls with several frames"
        );
        let index = *known.entry(rule).or_insert_with_key(|rule| {
            let index = rules.len() as u32;
            rules.extend(rule);
            index
        });
        add(begin, index, first);
        let mut own = f.landings.to_vec();
        own.sort_by_key(|l| l.call_end);
        landings.extend(own.iter().flat_map(|l| [l.call_end, l.cleanup]));
    }
    let end = ends.last().map_or(at, |e| e.1);
    add(end, NO_RULE, landings.len() / 2);
    let counts = [count - 1, landings.len() as u32 / 2];
    let words = counts
        .into_iter()
        .chain(functions)
        .chain(landings)
        .chain(rules);
    words.flat_map(u32::to_le_bytes).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(table: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(table[at * 4..at * 4 + 4].try_into().unwrap())
    }

    /// Two functions with the same frame around one without a frame: `push rbp; mov rbp, rsp`,
    /// and a register 16 bytes below rbp.
    #[test]
    fn functions_with_equal_frames_share_a_rule() {
        let num = CfiReg::Num;
        let ops = || {
            alloc::vec![
                (
                    0,
                    CfiOp::DefCfa {
                        reg: num(7),
                        off: 8
                    }
                ),
                (1, CfiOp::DefCfaOffset(16)),
                (
                    1,
                    CfiOp::Offset {
                        reg: num(6),
                        off: -16
                    }
                ),
                (4, CfiOp::DefCfaRegister(num(6))),
                (
                    8,
                    CfiOp::Offset {
                        reg: num(3),
                        off: -32
                    }
                ),
                (60, CfiOp::RememberState),
                (60, CfiOp::DefCfaOffset(48)),
                (
                    61,
                    CfiOp::DefCfa {
                        reg: num(7),
                        off: 8
                    }
                ),
                (62, CfiOp::RestoreState),
            ]
        };
        let landing = [Landing {
            call_end: 60,
            cleanup: 40,
        }];
        let of = |begin, landings| {
            (
                begin,
                Described {
                    ops: ops(),
                    landings,
                },
            )
        };
        let described = BTreeMap::from([of(0, &landing[..]), of(160, &[])]);
        let ends = [(0, 70), (80, 90), (96, 100), (160, 230)];
        let table = frame_table(240, (7, 8), &ends, &described);
        let words: Vec<u32> = (0..table.len() / 4).map(|i| word(&table, i)).collect();
        assert_eq!(words[..2], [3, 1]);
        assert_eq!(words[2..5], [240, 0, 0]);
        assert_eq!(words[5..8], [160, NO_RULE, 1]);
        assert_eq!(words[8..11], [80, 0, 1]);
        assert_eq!(words[11..14], [10, NO_RULE, 1]);
        assert_eq!(words[14..16], [60, 40]);
        assert_eq!(words[16..], [6 | 2 << 8, 16, 3 << 24 | 4, 6 << 24 | 2]);
    }
}
