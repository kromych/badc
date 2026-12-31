//! If-conversion: a branch around one short arm, or between two, whose
//! join only merges values becomes straight-line code choosing them with
//! `Inst::Select`. An arm is a block the branch alone reaches and the
//! blocks it jumps through, each the only predecessor of the next; it
//! holds at most [`ARM_INSTS`] live integer instructions that read no
//! memory and cannot trap; the join merges the two edges through at most
//! [`JOIN_PHIS`] phis, none floating on x86-64, which has no floating
//! conditional move.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use super::{merge_blocks, store_forward};
use crate::badc_codegen::ir::{
    BinOp, BlockId, FunctionSsa, Inst, LoadKind, NO_VALUE, Terminator, ValueId, is_comparison_op,
};
use crate::badc_codegen::ssa::mem2reg::{Preds, predecessors};
use crate::badc_codegen::ssa::pressure::Limits;
use crate::badc_codegen::ssa::tape::{self, At, Insertion};
use crate::badc_codegen::target::Target;
use crate::hash::HashSet;

/// Instructions an arm runs unconditionally in place of the branch.
const ARM_INSTS: usize = 2;

/// Values a join may merge.
const JOIN_PHIS: usize = 2;

/// A join's phi, the values its select takes when the condition holds
/// and when it does not, and their kind.
type Pick = (ValueId, ValueId, ValueId, LoadKind);

pub(crate) fn run(
    funcs: &mut [FunctionSsa],
    target: Target,
    objects: &[(i64, i64)],
    limits: Limits,
) {
    crate::badc_codegen::ssa::pool::for_each_mut(funcs, |func| {
        let plan = convert_all(func, target);
        if plan.is_empty() {
            return;
        }
        let (joins, reloads) = worth_merging(func, &plan);
        merge_blocks::merge_some(func, &joins);
        if reloads {
            store_forward::run_again(func, objects, &limits);
        }
    });
}

/// The joins to merge into their heads, and whether a load meets an earlier access of the same
/// place there. A line of heads and joins is one block if it has such a load, or if one of its
/// conditions has a reader beside the branch, which may take its flags.
fn worth_merging(func: &FunctionSsa, plan: &[Conversion]) -> (BTreeSet<BlockId>, bool) {
    let place = |v: ValueId| match func.insts[v as usize] {
        Inst::Load { addr, disp, .. } => Some((addr, NO_VALUE, disp, true)),
        Inst::Store { addr, disp, .. } => Some((addr, NO_VALUE, disp, false)),
        Inst::LoadIndexed { base, index, .. } => Some((base, index, 0, true)),
        Inst::StoreIndexed { base, index, .. } => Some((base, index, 0, false)),
        _ => None,
    };
    let accesses = |b: BlockId| func.blocks[b as usize].inst_range.clone().filter_map(place);
    #[derive(Default)]
    struct Line {
        joins: Vec<BlockId>,
        accessed: HashSet<(ValueId, ValueId, i32)>,
        reloads: bool,
        is_read: bool,
    }
    // The join of one conversion can be the head of the next.
    let mut line_of: BTreeMap<BlockId, usize> = BTreeMap::new();
    let mut lines: Vec<Line> = Vec::new();
    for c in plan {
        let i = *line_of.entry(c.head).or_insert_with(|| {
            let accessed = accesses(c.head).map(|(a, i, d, _)| (a, i, d)).collect();
            lines.push(Line {
                accessed,
                ..Line::default()
            });
            lines.len() - 1
        });
        line_of.insert(c.join, i);
        let line = &mut lines[i];
        line.joins.push(c.join);
        line.is_read |= c.is_read;
        for (a, i, d, is_load) in accesses(c.join) {
            line.reloads |= !line.accessed.insert((a, i, d)) && is_load;
        }
    }
    let reloads = lines.iter().any(|l| l.reloads);
    let paying = lines.into_iter().filter(|l| l.reloads || l.is_read);
    (paying.flat_map(|l| l.joins).collect(), reloads)
}

/// An integer value from its operands alone, which cannot trap.
fn speculable(inst: &Inst) -> bool {
    use crate::badc_codegen::ir::{is_divmod_op, is_fp_op};
    match *inst {
        Inst::Imm(_) | Inst::Extend { .. } | Inst::ShiftOp { .. } | Inst::Neg(_) => true,
        Inst::Copy { is_fp, .. } => !is_fp,
        Inst::Binop { op, .. } | Inst::BinopI { op, .. } => !is_divmod_op(op) && !is_fp_op(op),
        _ => false,
    }
}

/// A condition a select reads off the flags: a comparison or a mask.
pub(crate) fn flags_condition(inst: &Inst) -> bool {
    match *inst {
        Inst::BinopI { op: BinOp::And, .. } => true,
        Inst::Binop { op, .. } | Inst::BinopI { op, .. } => is_comparison_op(op),
        _ => false,
    }
}

/// Whether a choice of `a` where `cond` holds and `b` where it does not tells `cond` again.
fn repeats(func: &FunctionSsa, cond: ValueId, a: ValueId, b: ValueId) -> bool {
    let is_truth_value = match func.insts[cond as usize] {
        Inst::BinopI {
            op: BinOp::And,
            rhs_imm: 1,
            ..
        } => true,
        Inst::Binop { op, .. } | Inst::BinopI { op, .. } => is_comparison_op(op),
        _ => false,
    };
    let is =
        |v: ValueId, k: i64| v == cond || matches!(func.insts[v as usize], Inst::Imm(i) if i == k);
    is_truth_value && is(a, 1) && is(b, 0)
}

/// The values of arm block `b` that something reads.
fn live_values(func: &FunctionSsa, uses: &[u32], b: BlockId) -> Vec<ValueId> {
    (func.blocks[b as usize].inst_range.clone())
        .filter(|&v| uses.get(v as usize).copied().unwrap_or(0) > 0)
        .collect()
}

/// An arm's blocks in order and the join its last one jumps to.
struct Arm {
    blocks: Vec<BlockId>,
    join: BlockId,
}

/// The arm entered at `b`, when `head` alone reaches `b`, each later
/// block has the one before as its only predecessor, and the arm's work
/// may run unconditionally. Such a block's phis have one incoming value.
fn arm(
    func: &FunctionSsa,
    preds: &Preds,
    uses: &[u32],
    head: BlockId,
    b: BlockId,
    converted: &[bool],
) -> Option<Arm> {
    let (mut blocks, mut from, mut at, mut live_insts) = (Vec::new(), head, b, 0);
    loop {
        let block = &func.blocks[at as usize];
        let Terminator::Jmp(next) = block.terminator else {
            return None;
        };
        // A converted head's insertions are still pending, so its code is
        // not all on the tape.
        if preds[at as usize] != [from] || converted[at as usize] || at == head {
            return None;
        }
        let live = live_values(func, uses, at);
        let pure = (block.inst_range.clone()).all(|v| {
            let inst = &func.insts[v as usize];
            matches!(inst, Inst::Phi { .. })
                || speculable(inst)
                || (func.is_pure(inst) && !live.contains(&v))
        });
        live_insts += (live.iter())
            .filter(|&&v| !matches!(func.insts[v as usize], Inst::Phi { .. }))
            .count();
        if !pure || live_insts > ARM_INSTS || blocks.len() == func.blocks.len() {
            return None;
        }
        blocks.push(at);
        if preds[next as usize] != [at] {
            return Some(Arm { blocks, join: next });
        }
        (from, at) = (at, next);
    }
}

/// One conversion: the branch block, its condition, the blocks of the arms and
/// their live values in order, the join, its phis that take a select and those
/// nothing reads, and the condition's tail. Whether something but the branch
/// reads the condition, or will.
struct Conversion {
    head: BlockId,
    cond: ValueId,
    is_read: bool,
    arms: Vec<BlockId>,
    arm_values: Vec<ValueId>,
    join: BlockId,
    picks: Vec<Pick>,
    dead: Vec<ValueId>,
    tail: Vec<ValueId>,
}

/// Convert every qualifying branch in one sweep over the blocks. A
/// conversion changes nothing another one reads: the blocks, use counts
/// and predecessors each tests are its own, the head's branch becomes a
/// jump at once, and the copies and selects of all of them go into the
/// tape in one insertion. The arms are left without a way in or out.
fn convert_all(func: &mut FunctionSsa, target: Target) -> Vec<Conversion> {
    let preds = predecessors(func);
    let uses = crate::badc_codegen::ssa::operands::compute_use_counts(func);
    let mut converted = alloc::vec![false; func.blocks.len()];
    let mut plan: Vec<Conversion> = Vec::new();
    for head in 0..func.blocks.len() as BlockId {
        if let Some(c) = qualify(func, target, &preds, &uses, &converted, head) {
            converted[head as usize] = true;
            let block = &mut func.blocks[head as usize];
            block.terminator = Terminator::Jmp(c.join);
            plan.push(c);
        }
    }
    if !plan.is_empty() {
        apply(func, &plan);
    }
    for &b in plan.iter().flat_map(|c| &c.arms) {
        func.blocks[b as usize].terminator = Terminator::Unreachable;
    }
    plan
}

/// Whether `preds` are `a` and `b`, in either order, and no other.
fn only_preds(preds: &[BlockId], a: BlockId, b: BlockId) -> bool {
    matches!(*preds, [p, q] if [p, q] == [a, b] || [p, q] == [b, a])
}

/// The conversion of the branch ending `head`, when it qualifies.
fn qualify(
    func: &FunctionSsa,
    target: Target,
    preds: &Preds,
    uses: &[u32],
    converted: &[bool],
    head: BlockId,
) -> Option<Conversion> {
    let (cond, on_true, on_false) = match func.blocks[head as usize].terminator {
        Terminator::Bnz {
            cond,
            target,
            fall_through,
        } => (cond, target, fall_through),
        Terminator::Bz {
            cond,
            target,
            fall_through,
        } => (cond, fall_through, target),
        _ => return None,
    };
    if on_true == on_false || on_true == head || on_false == head {
        return None;
    }
    // Both successors arms of one join, or one an arm of the other.
    let t_arm = arm(func, preds, uses, head, on_true, converted);
    let f_arm = arm(func, preds, uses, head, on_false, converted);
    let last = |a: &Arm| a.blocks[a.blocks.len() - 1];
    let (arms, join, from_true, from_false) = match (t_arm, f_arm) {
        (Some(t), Some(f)) if t.join == f.join => {
            let (from_true, from_false) = (last(&t), last(&f));
            ([t.blocks, f.blocks].concat(), t.join, from_true, from_false)
        }
        (Some(t), _) if t.join == on_false => (t.blocks.clone(), t.join, last(&t), head),
        (_, Some(f)) if f.join == on_true => (f.blocks.clone(), f.join, head, last(&f)),
        _ => return None,
    };
    if !only_preds(&preds[join as usize], from_true, from_false) || join == head {
        return None;
    }
    let jrange = func.blocks[join as usize].inst_range.clone();
    // A phi nothing reads makes its incomes dead too, so an arm may
    // leave them uncopied: it takes no select.
    let (phis, dead): (Vec<ValueId>, Vec<ValueId>) = (jrange.clone())
        .take_while(|&v| matches!(func.insts[v as usize], Inst::Phi { .. }))
        .partition(|&v| uses.get(v as usize).copied().unwrap_or(0) > 0);
    if phis.is_empty() || phis.len() > JOIN_PHIS {
        return None;
    }
    let incoming = |phi: ValueId, from: BlockId| match &func.insts[phi as usize] {
        Inst::Phi { incoming, .. } => incoming.iter().find(|e| e.0 == from).map(|e| e.1),
        _ => None,
    };
    let mut picks: Vec<Pick> = Vec::new();
    for &phi in &phis {
        let Inst::Phi { kind, .. } = func.insts[phi as usize] else {
            unreachable!()
        };
        let fp = matches!(kind, LoadKind::F32 | LoadKind::F64);
        if fp && target.is_x86_64()
            || !matches!(kind, LoadKind::I64 | LoadKind::F32 | LoadKind::F64)
        {
            return None;
        }
        picks.push((
            phi,
            incoming(phi, from_true)?,
            incoming(phi, from_false)?,
            kind,
        ));
    }
    let arm_values: Vec<ValueId> = arms
        .iter()
        .flat_map(|&b| live_values(func, uses, b))
        .collect();
    let tail = condition_tail(func, uses, head, cond);
    let tells = |&(_, a, b, kind): &Pick| kind == LoadKind::I64 && repeats(func, cond, a, b);
    let is_read = uses.get(cond as usize) != Some(&1) || picks.iter().any(tells);
    Some(Conversion {
        head,
        cond,
        is_read,
        arms,
        arm_values,
        join,
        picks,
        dead,
        tail,
    })
}

/// What follows the arms' copies at the end of `head`, so the condition's
/// flags reach the selects: a condition only the branch reads, after a
/// load only it reads where nothing in `head` past the load writes memory,
/// which a select may then read in its compare.
fn condition_tail(func: &FunctionSsa, uses: &[u32], head: BlockId, cond: ValueId) -> Vec<ValueId> {
    let inst = &func.insts[cond as usize];
    if uses.get(cond as usize) != Some(&1) || !flags_condition(inst) {
        return Vec::new();
    }
    let range = func.blocks[head as usize].inst_range.clone();
    let lhs = match *inst {
        Inst::Binop { lhs, .. } | Inst::BinopI { lhs, .. } => lhs,
        _ => NO_VALUE,
    };
    let plain_load = matches!(
        func.insts.get(lhs as usize),
        Some(
            Inst::Load {
                volatile: false,
                ..
            } | Inst::LoadLocal {
                volatile: false,
                ..
            } | Inst::LoadIndexed { .. }
        )
    );
    let moves = plain_load
        && uses.get(lhs as usize) == Some(&1)
        && range.contains(&lhs)
        && (lhs + 1..range.end).all(|v| !func.insts[v as usize].may_write_memory());
    if moves {
        alloc::vec![lhs, cond]
    } else {
        alloc::vec![cond]
    }
}

/// Copy each conversion's arm values to the end of its head, then the
/// condition's tail ([`condition_tail`]), then the selects, in one tape
/// insertion; then point the phis' readers at the selects, or at the
/// condition if a phi only tells that.
fn apply(func: &mut FunctionSsa, plan: &[Conversion]) {
    let n_old = func.insts.len() as ValueId;
    let mut ins: Vec<Insertion> = Vec::new();
    // Per phi, the value in its place: an old one, or an insertion past the tape.
    let mut values: Vec<(ValueId, ValueId, LoadKind)> = Vec::new();
    for c in plan {
        let hrange = func.blocks[c.head as usize].inst_range.clone();
        let at = if hrange.is_empty() {
            At::Empty(c.head)
        } else {
            At::After(hrange.end - 1)
        };
        // A copied value's readers name its copy, an insertion past the tape.
        let mut copies: Vec<(ValueId, ValueId)> = Vec::new();
        for &v in c.arm_values.iter().chain(&c.tail) {
            // An arm block's phi has one incoming value: its readers read that.
            if let Inst::Phi { incoming, .. } = &func.insts[v as usize] {
                let value = incoming[0].1;
                let mapped = copies.iter().find(|e| e.0 == value).map_or(value, |e| e.1);
                copies.push((v, mapped));
                continue;
            }
            let mut inst = func.insts[v as usize].clone();
            inst.for_each_operand_mut(|o| {
                if let Some(&(_, k)) = copies.iter().find(|e| e.0 == *o) {
                    *o = k;
                }
            });
            // The head computes the value where the program does not, so that
            // it need not fit.
            if let Inst::Extend { nsw, .. } = &mut inst {
                *nsw = false;
            }
            copies.push((v, n_old + ins.len() as ValueId));
            ins.push(Insertion {
                at,
                inst,
                is_f32: func.is_f32(v),
                copy_of: Some(v),
            });
        }
        let mapped = |v: ValueId| copies.iter().find(|e| e.0 == v).map_or(v, |e| e.1);
        for &(phi, a, b, kind) in &c.picks {
            if kind == LoadKind::I64 && repeats(func, c.cond, a, b) {
                values.push((phi, mapped(c.cond), kind));
                continue;
            }
            values.push((phi, n_old + ins.len() as ValueId, kind));
            ins.push(Insertion {
                at,
                inst: Inst::Select {
                    cond: mapped(c.cond),
                    a: mapped(a),
                    b: mapped(b),
                    kind,
                },
                is_f32: func.is_f32(phi),
                copy_of: None,
            });
        }
    }
    let rewrite = tape::insert(func, &ins);
    for &phi in plan.iter().flat_map(|c| &c.dead) {
        func.blank(rewrite.remap[phi as usize] as usize);
    }
    // The phis' readers read the values; each phi is left an unread copy.
    let mut to: Vec<ValueId> = alloc::vec![NO_VALUE; func.insts.len()];
    for &(phi, value, kind) in &values {
        let at = rewrite.remap[phi as usize];
        let value = match value.checked_sub(n_old) {
            Some(k) => rewrite.ids[k as usize],
            None => rewrite.remap[value as usize],
        };
        func.insts[at as usize] = Inst::Copy {
            value,
            is_fp: matches!(kind, LoadKind::F32 | LoadKind::F64),
        };
        to[at as usize] = value;
    }
    let redirect = |o: &mut ValueId| {
        if let Some(&s) = to.get(*o as usize).filter(|&&s| s != NO_VALUE) {
            *o = s;
        }
    };
    for (v, inst) in func.insts.iter_mut().enumerate() {
        if to[v] == NO_VALUE {
            inst.for_each_operand_mut(redirect);
        }
    }
    for block in func.blocks.iter_mut() {
        block.terminator.for_each_operand_mut(redirect);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::{Block, InstSrc};

    /// A join has its two arms as predecessors, in either order, and no third.
    #[test]
    fn a_join_has_its_two_arms_and_no_other_predecessor() {
        assert!(only_preds(&[4, 7], 4, 7) && only_preds(&[7, 4], 4, 7));
        for preds in [&[4][..], &[4, 4], &[4, 7, 9], &[4, 9], &[]] {
            assert!(!only_preds(preds, 4, 7), "{preds:?}");
        }
    }

    fn block(inst_range: core::ops::Range<u32>, terminator: Terminator) -> Block {
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range,
            terminator,
        }
    }

    fn load(addr: ValueId, disp: i32) -> Inst {
        Inst::Load {
            addr,
            disp,
            kind: LoadKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        }
    }

    fn run(funcs: &mut [FunctionSsa], target: Target) {
        super::run(funcs, target, &[], Limits::new(target, Default::default()));
    }

    /// `c ? 1 : 0` is `c`, if `c` is 0 or 1. The other way around it is not, a mask of another
    /// bit is neither, and a floating value with these bits is in another register.
    #[test]
    fn a_choice_that_tells_the_condition_is_the_condition() {
        let param = |idx| Inst::ParamRef {
            idx,
            kind: LoadKind::I64,
        };
        let less = Inst::Binop {
            op: BinOp::Ult,
            lhs: 0,
            rhs: 1,
        };
        let bit = |rhs_imm| Inst::BinopI {
            op: BinOp::And,
            lhs: 0,
            rhs_imm,
        };
        // What the arms bring: a constant, or the condition itself.
        use LoadKind::{F64, I64};
        for (cond, on_true, on_false, kind, selects) in [
            (less.clone(), Some(1), Some(0), I64, 0),
            (less.clone(), Some(1), None, I64, 0),
            (less.clone(), None, Some(0), I64, 0),
            (bit(1), Some(1), Some(0), I64, 0),
            (less.clone(), Some(0), Some(1), I64, 1),
            (less.clone(), Some(2), Some(0), I64, 1),
            (bit(2), Some(1), Some(0), I64, 1),
            (less.clone(), Some(1), Some(0), F64, 1),
        ] {
            let of = |k: Option<i64>, v| k.map_or(2, |_| v);
            let insts = alloc::vec![
                param(0),
                param(1),
                cond.clone(),
                Inst::Imm(on_true.unwrap_or(7)),
                Inst::Imm(on_false.unwrap_or(7)),
                Inst::Phi {
                    incoming: alloc::vec![(1, of(on_true, 3)), (2, of(on_false, 4))],
                    kind,
                },
            ];
            let n = insts.len();
            let test = Terminator::Bz {
                cond: 2,
                target: 2,
                fall_through: 1,
            };
            let mut f = FunctionSsa {
                inst_src: alloc::vec![InstSrc::default(); n],
                f32_values: alloc::vec![false; n].into(),
                insts: insts.into(),
                blocks: alloc::vec![
                    block(0..3, test),
                    block(3..4, Terminator::Jmp(3)),
                    block(4..5, Terminator::Jmp(3)),
                    block(5..6, Terminator::Return(Some(5))),
                ]
                .into(),
                ..Default::default()
            };
            run(core::slice::from_mut(&mut f), Target::LinuxAarch64);
            assert_eq!(crate::badc_codegen::ssa::verify::check(&f), Ok(()));
            let Some(Terminator::Return(Some(r))) = f.blocks.last().map(|b| b.terminator) else {
                panic!("{:?}", f.blocks);
            };
            let is_select = matches!(f.insts[r as usize], Inst::Select { .. });
            assert_eq!(
                usize::from(is_select),
                selects,
                "{cond:?} {on_true:?} {on_false:?} {kind:?}"
            );
            assert!(is_select || f.insts[r as usize] == cond);
        }
    }

    /// A join's phi nothing reads takes no select: its incomes, loads the
    /// use counts call dead and the arms keep, go with the arms, and the
    /// live phi alone becomes a select.
    #[test]
    fn a_phi_nothing_reads_takes_no_select() {
        let param = |idx| Inst::ParamRef {
            idx,
            kind: LoadKind::I64,
        };
        let phi = |a, b| Inst::Phi {
            incoming: alloc::vec![(1, a), (2, b)],
            kind: LoadKind::I64,
        };
        let insts = alloc::vec![
            param(0),
            param(1),
            Inst::BinopI {
                op: BinOp::And,
                lhs: 1,
                rhs_imm: 2,
            },
            Inst::Imm(255),
            load(0, 0),
            Inst::Imm(0),
            load(0, 8),
            phi(3, 5),
            phi(4, 6),
        ];
        let n = insts.len();
        let mut f = FunctionSsa {
            inst_src: alloc::vec![InstSrc::default(); n],
            f32_values: alloc::vec![false; n].into(),
            insts: insts.into(),
            blocks: alloc::vec![
                block(
                    0..3,
                    Terminator::Bz {
                        cond: 2,
                        target: 2,
                        fall_through: 1,
                    },
                ),
                block(3..5, Terminator::Jmp(3)),
                block(5..7, Terminator::Jmp(3)),
                block(7..9, Terminator::Return(Some(7))),
            ]
            .into(),
            ..Default::default()
        };
        run(core::slice::from_mut(&mut f), Target::LinuxAarch64);
        assert_eq!(crate::badc_codegen::ssa::verify::check(&f), Ok(()));
        let selects = f.insts.iter().filter(|i| matches!(i, Inst::Select { .. }));
        assert_eq!(selects.count(), 1);
    }

    /// `v0 > 16 ? sext32(v0 + 1) : v0`: the sum need not fit in the head, where
    /// `v0` can be any value, so its extension loses the mark.
    #[test]
    fn a_value_taken_out_of_its_arm_is_not_marked() {
        let (op, lhs, kind) = (BinOp::Gt, 0, LoadKind::I64);
        let insts = alloc::vec![
            Inst::ParamRef { idx: 0, kind },
            Inst::BinopI {
                op,
                lhs,
                rhs_imm: 16,
            },
            Inst::BinopI {
                op: BinOp::Add,
                lhs,
                rhs_imm: 1,
            },
            Inst::Extend {
                value: 2,
                kind: LoadKind::I32,
                nsw: true,
            },
            Inst::Phi {
                incoming: alloc::vec![(1, 3), (2, 0)],
                kind,
            },
        ];
        let n = insts.len();
        let test = Terminator::Bz {
            cond: 1,
            target: 2,
            fall_through: 1,
        };
        let mut f = FunctionSsa {
            inst_src: alloc::vec![InstSrc::default(); n],
            f32_values: alloc::vec![false; n].into(),
            insts: insts.into(),
            blocks: alloc::vec![
                block(0..2, test),
                block(2..4, Terminator::Jmp(3)),
                block(4..4, Terminator::Jmp(3)),
                block(4..5, Terminator::Return(Some(4))),
            ]
            .into(),
            ..Default::default()
        };
        run(core::slice::from_mut(&mut f), Target::LinuxAarch64);
        let taken = f.insts.iter().find_map(|i| match i {
            Inst::Select { a, .. } => Some(&f.insts[*a as usize]),
            _ => None,
        });
        assert!(matches!(taken, Some(Inst::Extend { nsw: false, .. })));
    }

    /// An arm that jumps through a block only it reaches is one arm: the
    /// second block's phi reads the first's value, and the add reading the
    /// phi is copied to the head reading that value.
    #[test]
    fn an_arm_runs_through_a_block_only_it_reaches() {
        let insts = alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            },
            Inst::BinopI {
                op: BinOp::Gt,
                lhs: 0,
                rhs_imm: 16,
            },
            Inst::Imm(16),
            Inst::Phi {
                incoming: alloc::vec![(1, 2)],
                kind: LoadKind::I64,
            },
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 3,
                rhs_imm: 1,
            },
            Inst::Phi {
                incoming: alloc::vec![(2, 4), (3, 0)],
                kind: LoadKind::I64,
            },
        ];
        let n = insts.len();
        let mut f = FunctionSsa {
            inst_src: alloc::vec![InstSrc::default(); n],
            f32_values: alloc::vec![false; n].into(),
            insts: insts.into(),
            blocks: alloc::vec![
                block(
                    0..2,
                    Terminator::Bz {
                        cond: 1,
                        target: 3,
                        fall_through: 1,
                    },
                ),
                block(2..3, Terminator::Jmp(2)),
                block(3..5, Terminator::Jmp(4)),
                block(5..5, Terminator::Jmp(4)),
                block(5..6, Terminator::Return(Some(5))),
            ]
            .into(),
            ..Default::default()
        };
        run(core::slice::from_mut(&mut f), Target::LinuxX64);
        assert_eq!(crate::badc_codegen::ssa::verify::check(&f), Ok(()));
        let branches = (f.blocks.iter())
            .filter(|b| matches!(b.terminator, Terminator::Bz { .. } | Terminator::Bnz { .. }));
        assert_eq!(branches.count(), 0);
        let select = (f.insts.iter())
            .find_map(|i| match *i {
                Inst::Select { a, b, .. } => Some((a, b)),
                _ => None,
            })
            .expect("one select");
        let Inst::BinopI { lhs, .. } = f.insts[select.0 as usize] else {
            panic!("the select takes the arm's add");
        };
        assert!(matches!(f.insts[lhs as usize], Inst::Imm(16)));
        assert_eq!(select.1, 0);
    }
}
