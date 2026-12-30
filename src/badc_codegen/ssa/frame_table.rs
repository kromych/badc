//! The table by which a program finds its own frames: a panic leaves them, and a backtrace shows
//! them. It is behind the code of the unit, and its offsets are relative to it, so it needs no
//! relocations.
//!
//! The first parts are 32-bit words: the number of functions and that of landings, and the
//! offsets of the lists of names, of lines, and of files, or 0; for each function the distance
//! from its start to the table, the index of its rule, and that of its first landing, with an
//! entry for the end after the last function; for each landing the offsets of the return address
//! and of the cleanup from the start of the function; the rules; and the lists, of the offsets of
//! what they name. A rule is the number of the register of which the canonical frame address
//! (CFA) is a part and the number of saved registers, the distance from that register to the CFA,
//! and for each saved register its number and its distance below the CFA.
//!
//! Behind the words are texts, each after its length, and the lines of functions: their number,
//! and for each the distance from the last one or from the start of the function, the change of
//! the line, the file if it is another one, and the column. The change is in a number with its
//! sign and whether there is a file in the two lowest bits. All these numbers have seven bits in
//! a byte, the lowest ones first, and the highest bit in all bytes but the last.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use super::cfi::{CfiOp, CfiReg, FrameOps};
use crate::badc_codegen::{Landing, LineRow};

/// The rule of code without a described frame.
const NO_RULE: u32 = u32::MAX;
/// The number of words before the functions.
const HEAD: usize = 5;

/// A function with a frame.
pub(crate) struct Described<'a> {
    pub ops: FrameOps,
    pub landings: &'a [Landing],
    /// Where the return of a test ahead of the frame begins, which is behind the body.
    pub early: Option<u32>,
}

/// What a backtrace shows of the functions.
pub(crate) struct Traced<'a> {
    /// Their names, or none if the program shows no backtrace.
    pub names: Vec<Option<&'a str>>,
    /// The places in the sources of the code of the unit, by their offsets, if they are wanted.
    pub rows: &'a [LineRow],
    pub files: &'a [String],
}

/// The bytes behind the words of the table.
#[derive(Default)]
struct Bytes {
    bytes: Vec<u8>,
    texts: BTreeMap<String, u32>,
}

impl Bytes {
    fn number(&mut self, mut n: u64) {
        while n >= 0x80 {
            self.bytes.push(n as u8 | 0x80);
            n >>= 7;
        }
        self.bytes.push(n as u8);
    }

    /// The offset of `text` in the bytes.
    fn text(&mut self, text: &str) -> u32 {
        if let Some(&at) = self.texts.get(text) {
            return at;
        }
        let at = self.bytes.len() as u32;
        self.number(text.len() as u64);
        self.bytes.extend(text.as_bytes());
        self.texts.insert(text.into(), at);
        at
    }

    /// The offset of the lines `rows` of a function that starts at `begin`.
    fn lines(&mut self, begin: usize, rows: &[LineRow], files: &mut Vec<u32>) -> u32 {
        let start = self.bytes.len() as u32;
        self.number(rows.len() as u64);
        let (mut at, mut line, mut file) = (begin, 0, None);
        for row in rows {
            self.number((row.at - at) as u64);
            let change = i64::from(row.line) - line;
            let is_other = file != Some(row.file);
            let signs = u64::from(change < 0) << 1 | u64::from(is_other);
            self.number(change.unsigned_abs() << 2 | signs);
            if is_other {
                let known = files.iter().position(|&f| f == row.file);
                self.number(known.unwrap_or(files.len()) as u64);
                if known.is_none() {
                    files.push(row.file);
                }
            }
            self.number(u64::from(row.col));
            (at, line, file) = (row.at, i64::from(row.line), Some(row.file));
        }
        start
    }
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
    traced: &Traced<'_>,
) -> Vec<u8> {
    let mut bytes = Bytes::default();
    let (mut names, mut lines, mut files) = (Vec::new(), Vec::new(), Vec::new());
    let mut rules: Vec<u32> = Vec::new();
    let mut known: BTreeMap<Vec<u32>, u32> = BTreeMap::new();
    let (mut functions, mut landings) = (Vec::new(), Vec::new());
    let mut count = 0u32;
    let mut add = |begin: usize, rule: u32, first: usize| {
        functions.extend([(at - begin) as u32, rule, first as u32]);
        count += 1;
    };
    let mut is_gap = false;
    for (i, &(begin, end)) in ends.iter().enumerate() {
        let first = landings.len() / 2;
        let Some(f) = described.get(&begin) else {
            if !core::mem::replace(&mut is_gap, true) {
                add(begin, NO_RULE, first);
                names.push(None);
                lines.push(None);
            }
            continue;
        };
        names.push(
            traced
                .names
                .get(i)
                .copied()
                .flatten()
                .map(|name| bytes.text(name)),
        );
        let place = |at: usize| traced.rows.partition_point(|row| row.at < at);
        let rows = &traced.rows[place(begin)..place(end)];
        lines.push((!rows.is_empty()).then(|| bytes.lines(begin, rows, &mut files)));
        is_gap = false;
        // The first epilogue begins behind the body. One that never returns has none.
        let is_behind = |op: &(u32, CfiOp)| {
            op.1 == CfiOp::RememberState || f.early.is_some_and(|early| op.0 >= early)
        };
        let body = f.ops.iter().position(is_behind).unwrap_or(f.ops.len());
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
    let files = files
        .iter()
        .map(|&f| Some(bytes.text(&traced.files[f as usize])));
    let lists = [names, lines, files.collect()].map(|list: Vec<Option<u32>>| {
        let is_empty = list.iter().all(Option::is_none);
        if is_empty { Vec::new() } else { list }
    });
    let mut offset = 4 * (HEAD + functions.len() + landings.len() + rules.len()) as u32;
    let mut head = alloc::vec![count - 1, landings.len() as u32 / 2];
    for list in &lists {
        head.push(if list.is_empty() { 0 } else { offset });
        offset += 4 * list.len() as u32;
    }
    // The bytes begin where the last list ends.
    let lists = lists.into_iter().flatten();
    let lists = lists.map(|at| at.map_or(0, |at| offset + at));
    let words = head
        .into_iter()
        .chain(functions)
        .chain(landings)
        .chain(rules);
    let mut table: Vec<u8> = words.chain(lists).flat_map(u32::to_le_bytes).collect();
    table.extend(bytes.bytes);
    // Code can follow.
    table.resize(table.len().next_multiple_of(4), 0);
    table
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
                    early: None,
                },
            )
        };
        let described = BTreeMap::from([of(0, &landing[..]), of(160, &[])]);
        let ends = [(0, 70), (80, 90), (96, 100), (160, 230)];
        let (names, rows, files) = (Vec::new(), &[][..], &[][..]);
        let nothing = Traced { names, rows, files };
        let table = frame_table(240, (7, 8), &ends, &described, &nothing);
        let words: Vec<u32> = (0..table.len() / 4).map(|i| word(&table, i)).collect();
        assert_eq!(words[..HEAD], [3, 1, 0, 0, 0]);
        let words = &words[HEAD..];
        assert_eq!(words[..3], [240, 0, 0]);
        assert_eq!(words[3..6], [160, NO_RULE, 1]);
        assert_eq!(words[6..9], [80, 0, 1]);
        assert_eq!(words[9..12], [10, NO_RULE, 1]);
        assert_eq!(words[12..14], [60, 40]);
        assert_eq!(words[14..], [6 | 2 << 8, 16, 3 << 24 | 4, 6 << 24 | 2]);

        let row = |at, line, col, file| LineRow {
            at,
            line,
            col,
            file,
        };
        let rows = [
            row(0, 200, 5, 1),
            row(40, 190, 9, 1),
            row(84, 7, 1, 0),
            row(160, 3, 1, 1),
            row(224, 4, 2, 2),
        ];
        let files = ["a.rs", "b.rs", "c.rs"].map(String::from);
        let names = alloc::vec![Some("f"), None, None, Some("f")];
        let (rows, files) = (&rows[..], &files[..]);
        let table = frame_table(
            240,
            (7, 8),
            &ends,
            &described,
            &Traced { names, rows, files },
        );
        let [names, lines, files] = [2, 3, 4].map(|i| word(&table, i) as usize / 4);
        assert_eq!((names, lines, files), (23, 26, 29));
        let bytes = |list: usize, i: usize| &table[word(&table, list + i) as usize..];
        assert!(bytes(names, 0).starts_with(b"\x01f"));
        assert_eq!(word(&table, names + 1), 0);
        assert_eq!(word(&table, names + 2), word(&table, names));
        // 200 lines on in the first file, and then 10 lines back.
        assert!(bytes(lines, 0).starts_with(&[2, 0, 0xa1, 6, 0, 5, 40, 10 << 2 | 2, 9]));
        assert_eq!(word(&table, lines + 1), 0);
        assert!(bytes(lines, 2).starts_with(&[2, 0, 3 << 2 | 1, 0, 1, 64, 1 << 2 | 1, 1, 2]));
        assert!(bytes(files, 0).starts_with(b"\x04b.rs"));
        assert!(bytes(files, 1).starts_with(b"\x04c.rs"));
        assert!(table.len().is_multiple_of(4));
    }

    /// Returns at 40 where the test ahead of the frame says so, and has no epilogue.
    #[test]
    fn the_frame_of_a_body_that_never_returns() {
        let entry = CfiOp::DefCfa {
            reg: CfiReg::Num(7),
            off: 8,
        };
        let ops = alloc::vec![
            (0, CfiOp::StartProc { simple: false }),
            (10, CfiOp::DefCfaOffset(48)),
            (40, entry),
        ];
        let described = Described {
            ops,
            landings: &[],
            early: Some(40),
        };
        let (names, rows, files) = (Vec::new(), &[][..], &[][..]);
        let nothing = Traced { names, rows, files };
        let described = BTreeMap::from([(0, described)]);
        let table = frame_table(64, (7, 8), &[(0, 50)], &described, &nothing);
        let words: Vec<u32> = (0..table.len() / 4).map(|i| word(&table, i)).collect();
        assert_eq!(words[..HEAD], [1, 0, 0, 0, 0]);
        assert_eq!(words[HEAD + 6..], [7, 48]);
    }
}
