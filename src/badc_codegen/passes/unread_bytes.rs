//! Bytes of an integer that nothing reads.
//!
//! An aggregate that is copied a word at a time keeps a narrow member in a
//! word. A write of the member replaces some bytes and keeps the others,
//! `old & !0xff | new`, whether they belong to another member or to padding.
//! Where a loop hands the word on, that alone reads the kept bytes. Such a
//! write is the new value where nothing else reads what it keeps, and a mask
//! goes that clears only bytes nothing reads.

use alloc::vec;
use alloc::vec::Vec;
use core::iter::successors;

use super::narrow::is_cmp32;
use crate::badc_codegen::ir::{BinOp, FunctionSsa, Inst, LoadKind, StoreKind, Terminator, ValueId};

/// Some of the eight bytes of a value, the lowest in bit 0.
type Bytes = u8;

const ALL: Bytes = !0;
const LOW_WORD: Bytes = 0x0f;

/// A word has at most eight members, and a write of one is a mask and an `Or`.
const MOST_STEPS: usize = 2 * 8 + 1;

/// The bytes in which `bits` has a bit.
fn bytes_of(bits: i64) -> Bytes {
    let bytes = bits.to_le_bytes();
    (0..8).fold(0, |set, i| set | u8::from(bytes[i] != 0) << i)
}

/// `bytes` and all those below, on which a sum or a product depends.
fn up_to(bytes: Bytes) -> Bytes {
    match bytes.leading_zeros() {
        8 => 0,
        unread => ALL >> unread,
    }
}

/// The bytes of the word operands of `inst` that it reads where `read` of its
/// result are: `None` for one that reads them all.
fn read_by(inst: &Inst, read: Bytes) -> Option<Bytes> {
    Some(match *inst {
        Inst::BinopI {
            op: BinOp::And,
            rhs_imm,
            ..
        } => read & bytes_of(rhs_imm),
        Inst::Binop {
            op: BinOp::And | BinOp::Or | BinOp::Xor,
            ..
        }
        | Inst::BinopI {
            op: BinOp::Or | BinOp::Xor,
            ..
        }
        | Inst::Phi {
            kind: LoadKind::I64,
            ..
        }
        | Inst::Copy { is_fp: false, .. } => read,
        Inst::Binop {
            op: BinOp::Add | BinOp::Sub | BinOp::Mul,
            ..
        }
        | Inst::BinopI {
            op: BinOp::Add | BinOp::Sub | BinOp::Mul,
            ..
        }
        | Inst::Neg(_) => up_to(read),
        Inst::BinopI {
            op: BinOp::Shl,
            rhs_imm: by @ 0..=63,
            ..
        } => match by % 8 {
            0 => read >> (by / 8),
            _ => up_to(read),
        },
        Inst::BinopI {
            op: BinOp::Shru,
            rhs_imm: by @ 0..=63,
            ..
        } if by % 8 == 0 => read << (by / 8),
        // One that states that the value fits is taken for the value.
        Inst::Extend {
            kind, nsw: false, ..
        } => {
            let width = kind.bytes();
            let low = ALL >> (8 - width.min(8));
            let is_signed = matches!(kind, LoadKind::I8 | LoadKind::I16 | LoadKind::I32);
            let sign = is_signed && read & !low != 0;
            read & low | if sign { 1 << (width - 1) } else { 0 }
        }
        _ => return None,
    })
}

/// Whether `inst` does more than give a value.
fn has_effect(func: &FunctionSsa, inst: &Inst) -> bool {
    !matches!(inst, Inst::Phi { .. }) && !func.is_pure(inst)
}

/// [`read_by`] of the instruction `v`, as its marks have it.
fn read_by_value(func: &FunctionSsa, v: ValueId, read: Bytes) -> Option<Bytes> {
    let inst = &func.insts[v as usize];
    let is_binop = matches!(inst, Inst::Binop { .. } | Inst::BinopI { .. });
    if has_effect(func, inst) {
        // The id of a store stands for the value that it stored.
        None
    } else if is_binop && is_cmp32(&func.cmp32, v) {
        Some(LOW_WORD)
    } else {
        read_by(inst, read)
    }
}

/// Per value, the bytes that something reads.
pub(crate) struct BytesRead(Vec<Bytes>);

impl BytesRead {
    pub(crate) fn of_function(func: &FunctionSsa) -> Self {
        Self(Reads::of_function(func))
    }

    /// Whether `reader` reads no more than the low `bytes`, fewer than eight, of
    /// each operand.
    pub(crate) fn takes_low(&self, func: &FunctionSsa, reader: ValueId, bytes: u8) -> bool {
        let read = read_by_value(func, reader, self.0[reader as usize]);
        read.is_some_and(|read| read >> bytes == 0)
    }
}

/// [`BytesRead`] as it grows, and the values whose operands are yet to follow.
struct Reads {
    of: Vec<Bytes>,
    work: Vec<ValueId>,
}

impl Reads {
    fn want(&mut self, v: ValueId, bytes: Bytes) {
        if let Some(read) = self.of.get_mut(v as usize)
            && *read | bytes != *read
        {
            *read |= bytes;
            self.work.push(v);
        }
    }

    /// What a value reads counts once something reads the value, so that
    /// those of a cycle do not keep each other's bytes.
    fn of_function(func: &FunctionSsa) -> Vec<Bytes> {
        let mut reads = Self {
            of: vec![0; func.insts.len()],
            work: Vec::new(),
        };
        for block in &func.blocks {
            for v in block.inst_range.clone() {
                let inst = &func.insts[v as usize];
                if !has_effect(func, inst) {
                    continue;
                }
                let mut stored = match *inst {
                    // Marked, it states that the whole value fits.
                    Inst::StoreLocal { nsw: true, .. } => None,
                    Inst::Store { value, kind, .. }
                    | Inst::StoreLocal { value, kind, .. }
                    | Inst::StoreIndexed { value, kind, .. } => match kind {
                        StoreKind::I8 | StoreKind::I16 | StoreKind::I32 => Some((value, kind)),
                        _ => None,
                    },
                    _ => None,
                };
                inst.for_each_operand(|of| match stored {
                    Some((value, kind)) if value == of => {
                        reads.want(of, ALL >> (8 - kind.bytes()));
                        stored = None;
                    }
                    _ => reads.want(of, ALL),
                });
            }
            let returned = match block.terminator {
                Terminator::Return(_) if func.ret_low_word => LOW_WORD,
                _ => ALL,
            };
            (block.terminator).for_each_operand(|of| reads.want(of, returned));
        }
        while let Some(v) = reads.work.pop() {
            let inst = &func.insts[v as usize];
            let read = reads.of[v as usize];
            if let Inst::Select { cond, a, b, .. } = *inst {
                reads.want(cond, ALL);
                reads.want(a, read);
                reads.want(b, read);
            } else {
                let of_value = read_by_value(func, v, read).unwrap_or(ALL);
                inst.for_each_operand(|of| reads.want(of, of_value));
            }
        }
        reads.of
    }
}

/// The value that `v` agrees with in all of its bytes that are in `read`.
fn same_where_read(func: &FunctionSsa, v: ValueId, read: Bytes) -> Option<ValueId> {
    let keeps = |of: ValueId| match func.insts.get(of as usize) {
        Some(&Inst::BinopI {
            op: BinOp::And,
            rhs_imm,
            ..
        }) => bytes_of(rhs_imm),
        _ => ALL,
    };
    match func.insts[v as usize] {
        Inst::Binop {
            op: BinOp::Or,
            lhs,
            rhs,
        } => match (keeps(lhs) & read, keeps(rhs) & read) {
            (0, _) => Some(rhs),
            (_, 0) => Some(lhs),
            _ => None,
        },
        Inst::BinopI {
            op: BinOp::And,
            lhs,
            rhs_imm,
        } => (bytes_of(!rhs_imm) & read == 0).then_some(lhs),
        _ => None,
    }
}

/// Whether some value replaces a part of a word.
fn has_part(func: &FunctionSsa) -> bool {
    let is_kept = |v: ValueId| match func.insts.get(v as usize) {
        Some(&Inst::BinopI {
            op: BinOp::And,
            rhs_imm,
            ..
        }) => bytes_of(rhs_imm) != ALL && bytes_of(rhs_imm) & bytes_of(!rhs_imm) == 0,
        _ => false,
    };
    func.insts.iter().any(|i| match *i {
        Inst::Binop {
            op: BinOp::Or,
            lhs,
            rhs,
        } => is_kept(lhs) || is_kept(rhs),
        _ => false,
    })
}

/// Returns whether any reader changed.
pub(crate) fn run_one(func: &mut FunctionSsa) -> bool {
    if !has_part(func) {
        return false;
    }
    let read = Reads::of_function(func);
    let of = |v: ValueId| match read[v as usize] {
        0 => None,
        read => same_where_read(func, v, read),
    };
    let to: Vec<Option<ValueId>> = (0..func.insts.len() as ValueId).map(of).collect();
    let next = |v: &ValueId| to.get(*v as usize).copied().flatten();
    // The bound is for a cycle in a block that nothing reaches.
    func.map_operands(|v| (successors(Some(v), next).take(MOST_STEPS).last()).unwrap_or(v))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::{Block, Terminator};

    const LOW: i64 = 0xffff_ffff;

    fn binop(op: BinOp, lhs: ValueId, rhs: ValueId) -> Inst {
        Inst::Binop { op, lhs, rhs }
    }

    fn and(lhs: ValueId, rhs_imm: i64) -> Inst {
        let op = BinOp::And;
        Inst::BinopI { op, lhs, rhs_imm }
    }

    fn param(idx: u32) -> Inst {
        let kind = LoadKind::I64;
        Inst::ParamRef { idx, kind }
    }

    /// A loop that puts the low bytes of v4 in the word v2 that it hands on,
    /// with `reader` for v7, which the loop returns past its end.
    fn looping(kept: i64, reader: Inst) -> FunctionSsa {
        let insts = vec![
            param(0),
            param(1),
            Inst::Phi {
                incoming: vec![(0, 0), (1, 6)],
                kind: LoadKind::I64,
            },
            and(2, kept),
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 2,
                rhs_imm: 1,
            },
            and(4, !kept),
            binop(BinOp::Or, 3, 5),
            reader,
        ];
        let block = |inst_range, terminator| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range,
            terminator,
        };
        let again = Terminator::Bnz {
            cond: 1,
            target: 1,
            fall_through: 2,
        };
        FunctionSsa {
            inst_src: vec![Default::default(); insts.len()],
            f32_values: vec![false; insts.len()].into(),
            insts: insts.into(),
            blocks: vec![
                block(0..2, Terminator::Jmp(1)),
                block(2..7, again),
                block(7..8, Terminator::Return(Some(7))),
            ]
            .into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_write_that_keeps_unread_bytes_is_the_new_value() {
        // Only the low word is read past the loop.
        let mut f = looping(!LOW, and(6, LOW));
        assert!(run_one(&mut f));
        assert!(matches!(&f.insts[2], Inst::Phi { incoming, .. } if incoming[1] == (1, 4)));
        assert!(matches!(f.insts[7], Inst::BinopI { lhs: 4, .. }));
        assert!(!run_one(&mut f));
        // A sign extension reads no more, unless it states that the value fits.
        let extend = |nsw| Inst::Extend {
            value: 6,
            kind: LoadKind::I32,
            nsw,
        };
        assert!(run_one(&mut looping(!LOW, extend(false))));
        assert!(!run_one(&mut looping(!LOW, extend(true))));
        // So does a store of the low word, unless it states that or something
        // reads the word through its id.
        let stored = |nsw, returned| {
            let store = Inst::StoreLocal {
                off: -1,
                disp: 0,
                value: 6,
                kind: StoreKind::I32,
                volatile: false,
                nsw,
            };
            let mut f = looping(!LOW, store);
            f.blocks[2].terminator = Terminator::Return(returned);
            run_one(&mut f)
        };
        assert!(stored(false, None));
        assert!(!stored(true, None));
        assert!(!stored(false, Some(7)));
        // The second byte is one of those that are kept.
        let second = Inst::BinopI {
            op: BinOp::Shru,
            lhs: 6,
            rhs_imm: 8,
        };
        // The one that is written is not read, so the word stays.
        let mut f = looping(!0xff, second.clone());
        assert!(run_one(&mut f));
        assert!(matches!(&f.insts[2], Inst::Phi { incoming, .. } if incoming[1] == (1, 2)));
        // Bytes of both are read.
        assert!(!run_one(&mut looping(!0xffff, second)));
        assert!(run_one(&mut looping(!0xffff, and(6, 0xff00))));
    }

    #[test]
    fn what_each_operation_reads() {
        let shift = |op, rhs_imm| Inst::BinopI {
            op,
            lhs: 0,
            rhs_imm,
        };
        let extend = |kind| Inst::Extend {
            value: 0,
            kind,
            nsw: false,
        };
        for (inst, read, expected) in [
            (and(0, 0xff00ff), 0b0110, Some(0b0100)),
            (shift(BinOp::Add, 1), 0b0100, Some(0b0111)),
            (shift(BinOp::Shl, 16), 0b1101, Some(0b0011)),
            (shift(BinOp::Shl, 3), 0b0100, Some(0b0111)),
            (shift(BinOp::Shru, 24), 0b0011, Some(0b0001_1000)),
            (shift(BinOp::Shru, 1), 0b0001, None),
            (shift(BinOp::Shr, 8), 0b0001, None),
            (extend(LoadKind::I16), 0b0001, Some(0b0001)),
            (extend(LoadKind::I16), 0b0100, Some(0b0010)),
            (extend(LoadKind::U16), 0b0101, Some(0b0001)),
            (binop(BinOp::Xor, 0, 1), 0b1001, Some(0b1001)),
            (binop(BinOp::Shl, 0, 1), 0b0001, None),
            (binop(BinOp::Lt, 0, 1), 0b0001, None),
        ] {
            assert_eq!(read_by(&inst, read), expected, "{inst:?}");
        }
    }
}
