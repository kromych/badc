//! Sums with a comparison. `x + (a < b)` is `a < b ? x + 1 : x`, as a comparison is 0 or 1
//! (C17 6.5.8p6). The select reads the flags of the comparison, on aarch64 as one `cinc`,
//! where the sum reads a register that a `cset` has to form first, and a select beside it
//! tests that register again. It pays if nothing else reads the comparison: each reader is a
//! sum or a select behind it in its block, ahead of what sets the flags anew.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use super::inline::live_inst_mask;
use crate::badc_codegen::aarch64::emit::compare_fuses;
use crate::badc_codegen::ir::{BinOp, FunctionSsa, Inst, LoadKind, ValueId, is_comparison_op};
use crate::badc_codegen::ssa::selection::flags_survive;
use crate::badc_codegen::ssa::tape::{self, At, Insertion};
use crate::badc_codegen::target::Target;

pub(crate) fn run(funcs: &mut [FunctionSsa], target: Target) {
    // TODO: x86-64, where the additions around the comparison set the flags.
    if target.is_aarch64() {
        crate::badc_codegen::ssa::pool::for_each_mut(funcs, run_one);
    }
}

/// `value = other + comparison`.
struct Sum {
    value: ValueId,
    other: ValueId,
    comparison: ValueId,
}

fn run_one(func: &mut FunctionSsa) {
    let sums = find(func);
    if sums.is_empty() {
        return;
    }
    let one_more = |s: &Sum| Insertion {
        at: At::Before(s.value),
        inst: Inst::BinopI {
            op: BinOp::Add,
            lhs: s.other,
            rhs_imm: 1,
        },
        is_f32: false,
        copy_of: None,
    };
    let ins: Vec<Insertion> = sums.iter().map(one_more).collect();
    let tape::Rewrite { remap, ids } = tape::insert(func, &ins);
    for (s, a) in sums.iter().zip(ids) {
        func.insts[remap[s.value as usize] as usize] = Inst::Select {
            cond: remap[s.comparison as usize],
            a,
            b: remap[s.other as usize],
            kind: LoadKind::I64,
        };
    }
}

fn find(func: &FunctionSsa) -> Vec<Sum> {
    let is_comparison = |inst: &Inst| match *inst {
        Inst::Binop { op, .. } | Inst::BinopI { op, .. } => {
            is_comparison_op(op) && compare_fuses(op)
        }
        _ => false,
    };
    let is_sum = |inst: &Inst| matches!(inst, Inst::Binop { op: BinOp::Add, .. });
    if !func.insts.iter().any(is_comparison) || !func.insts.iter().any(is_sum) {
        return Vec::new();
    }
    let live = live_inst_mask(func);
    let mut reads = alloc::vec![0u32; func.insts.len()];
    let mut read = |v: ValueId| reads[v as usize] += 1;
    for block in &func.blocks {
        for v in block.inst_range.clone().filter(|&v| live[v as usize]) {
            func.insts[v as usize].for_each_operand(&mut read);
        }
        block.terminator.for_each_operand(&mut read);
    }
    let mut found = Vec::new();
    for block in &func.blocks {
        // The readers of each comparison that have its flags, and the sums among them.
        let mut with_flags: BTreeMap<ValueId, (u32, Vec<Sum>)> = BTreeMap::new();
        let mut flags: Option<ValueId> = None;
        for value in block.inst_range.clone().filter(|&v| live[v as usize]) {
            let inst = &func.insts[value as usize];
            match (inst, flags) {
                (&Inst::Select { cond, .. }, Some(c)) if cond == c => {
                    with_flags.entry(c).or_default().0 += 1;
                }
                (&Inst::Binop { op, lhs, rhs }, Some(comparison))
                    if op == BinOp::Add && (lhs == comparison) != (rhs == comparison) =>
                {
                    let other = if lhs == comparison { rhs } else { lhs };
                    let (readers, sums) = with_flags.entry(comparison).or_default();
                    *readers += 1;
                    sums.push(Sum {
                        value,
                        other,
                        comparison,
                    });
                }
                _ if is_comparison(inst) => flags = Some(value),
                _ if !flags_survive(inst, false) => flags = None,
                _ => {}
            }
        }
        let all = with_flags
            .into_iter()
            .filter(|(c, (n, _))| reads[*c as usize] == *n);
        found.extend(all.flat_map(|(_, (_, sums))| sums));
    }
    found.sort_unstable_by_key(|s| s.value);
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::{Block, Terminator};

    /// The parameters `v0` to `v3`, `v4 = v0 < v1`, `rest`, and the return of the last value.
    fn func(rest: Vec<Inst>) -> FunctionSsa {
        let kind = LoadKind::I64;
        let mut insts: Vec<Inst> = (0..4).map(|idx| Inst::ParamRef { idx, kind }).collect();
        insts.push(binop(BinOp::Ult, 0, 1));
        insts.extend(rest);
        let n = insts.len();
        FunctionSsa {
            inst_src: alloc::vec![Default::default(); n],
            f32_values: alloc::vec![false; n].into(),
            insts: insts.into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n as u32,
                terminator: Terminator::Return(Some(n as u32 - 1)),
            }]
            .into(),
            n_params: 4,
            ..FunctionSsa::default()
        }
    }

    fn binop(op: BinOp, lhs: ValueId, rhs: ValueId) -> Inst {
        Inst::Binop { op, lhs, rhs }
    }

    fn select(cond: ValueId) -> Inst {
        let (a, b, kind) = (2, 3, LoadKind::I64);
        Inst::Select { cond, a, b, kind }
    }

    /// How many selects a function has before and after the pass.
    fn selects(rest: Vec<Inst>) -> (usize, usize) {
        let mut f = func(rest);
        let count = |f: &FunctionSsa| {
            let all = f.insts.iter().filter(|i| matches!(i, Inst::Select { .. }));
            all.count()
        };
        let before = count(&f);
        run(core::slice::from_mut(&mut f), Target::LinuxAarch64);
        assert_eq!(crate::badc_codegen::ssa::verify::check(&f), Ok(()));
        (before, count(&f))
    }

    #[test]
    fn a_sum_with_a_comparison_reads_its_flags() {
        use BinOp::{Add, Ult, Xor};
        assert_eq!(selects(alloc::vec![binop(Add, 2, 4)]), (0, 1));
        assert_eq!(selects(alloc::vec![binop(Add, 4, 2)]), (0, 1));
        let both = alloc::vec![select(4), binop(Add, 2, 4), binop(Xor, 5, 6)];
        assert_eq!(selects(both), (1, 2));
        // The value is read as such, or twice in one sum.
        let value = alloc::vec![binop(Add, 2, 4), binop(Xor, 4, 5)];
        assert_eq!(selects(value), (0, 0));
        assert_eq!(selects(alloc::vec![binop(Add, 4, 4)]), (0, 0));
        // The flags are those of another comparison by then, which the sum adds as well.
        let other = alloc::vec![binop(Ult, 2, 3), binop(Add, 2, 4), binop(Add, 6, 5)];
        assert_eq!(selects(other), (0, 1));
    }

    /// A sum that nothing reads makes no code, so it does not count as a reader.
    #[test]
    fn a_dead_reader_does_not_count() {
        let dead = alloc::vec![binop(BinOp::Xor, 4, 4), binop(BinOp::Add, 2, 4)];
        assert_eq!(selects(dead), (0, 1));
    }
}
