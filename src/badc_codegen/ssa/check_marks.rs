//! A check of the `nsw` marks while the program runs. A mark states that the
//! value under it fits its kind in all 64 bits in a defined execution (see
//! [`Inst::Extend`]). Passes trust it, and nothing in a body shows that one
//! has become untrue.
//!
//! Under the `codegen_test` feature, `BADC_CHECK_MARKS` is the end of the name
//! of a pass. Behind each marked value that it leaves and something reads, a
//! comparison with the extension of the value traps if the two differ: the
//! passes up to there are wrong, or the program overflows. The comparison
//! reads the whole register, so the passes after it keep the value.

use super::super::ir::{
    AsmBlock, AsmConstraint, AsmOperand, AsmSeg, FunctionSsa, Inst, LoadKind, StoreKind, ValueId,
};
use super::tape::{At, Insertion, insert};
use alloc::boxed::Box;
use alloc::vec::Vec;

/// Put the comparisons into `funcs` if `pass` is the one to check.
pub(crate) fn after_pass(funcs: &mut [FunctionSsa], pass: &str, arch: &str) {
    if std::env::var("BADC_CHECK_MARKS").is_ok_and(|want| pass.ends_with(&want)) {
        super::pool::for_each_mut(funcs, |f| compare_marked(f, arch));
    }
}

fn compare_marked(func: &mut FunctionSsa, arch: &str) {
    if func.is_naked {
        return;
    }
    // What nothing reads can be left over from a branch or an object that a
    // pass has removed.
    let reads = super::operands::compute_use_counts(func);
    let mut ins = Vec::new();
    for at in func.blocks.iter().flat_map(|b| b.inst_range.clone()) {
        let marked = match func.insts[at as usize] {
            Inst::Extend {
                value,
                kind,
                nsw: true,
            } => Some((value, kind)),
            Inst::StoreLocal {
                value,
                kind: StoreKind::I32,
                nsw: true,
                ..
            } => Some((value, LoadKind::I32)),
            _ => None,
        };
        if let Some((value, kind)) = marked
            && reads[value as usize] > 0
            && let Some(inst) = comparison(value, kind, arch)
        {
            ins.push(Insertion {
                at: At::After(at),
                inst,
                is_f32: false,
                copy_of: None,
            });
        }
    }
    if !ins.is_empty() {
        insert(func, &ins);
    }
}

/// `value` against the sign extension of its low part of `kind`.
fn comparison(value: ValueId, kind: LoadKind, arch: &str) -> Option<Inst> {
    let extended = match (arch, kind) {
        ("x86_64", LoadKind::I8) => "movsbq %b0, %%rax\n\tcmpq %0, %%rax",
        ("x86_64", LoadKind::I16) => "movswq %w0, %%rax\n\tcmpq %0, %%rax",
        ("x86_64", LoadKind::I32) => "movslq %k0, %%rax\n\tcmpq %0, %%rax",
        ("aarch64", LoadKind::I8) => "cmp %x0, %w0, sxtb",
        ("aarch64", LoadKind::I16) => "cmp %x0, %w0, sxth",
        ("aarch64", LoadKind::I32) => "cmp %x0, %w0, sxtw",
        _ => return None,
    };
    let (trap, scratch) = match arch {
        "x86_64" => ("\n\tje 1f\n\tud2\n1:", 1),
        _ => ("\n\tb.eq 1f\n\tbrk #1\n1:", 0),
    };
    let operand = AsmOperand {
        constraint: AsmConstraint::Reg,
        is_output: false,
        is_rw: false,
        width: 8,
        seg: AsmSeg::None,
        static_arg: false,
        value: false,
        volatile_object: false,
        early_clobber: false,
        fp_regs: 0,
    };
    Some(Inst::InlineAsm {
        asm: Box::new(AsmBlock {
            template: [extended, trap].concat().into_bytes(),
            operands: alloc::vec![operand],
            clobber_regs: scratch,
            clobber_fp_regs: 0,
            late_clobbers: (0, 0),
            clobber_memory: false,
            basic: false,
            volatile: true,
        }),
        args: alloc::vec![value],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::{Block, Terminator};
    use alloc::vec;

    /// A marked extension, an unmarked one, and a marked store of `v0`; and a
    /// marked extension of a value that nothing reads.
    #[test]
    fn each_marked_value_is_compared_behind_its_mark() {
        let extend = |value, nsw| Inst::Extend {
            value,
            kind: LoadKind::I32,
            nsw,
        };
        let insts = vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            },
            extend(0, true),
            extend(0, false),
            Inst::StoreLocal {
                off: -1,
                disp: 0,
                value: 0,
                kind: StoreKind::I32,
                volatile: false,
                nsw: true,
            },
            Inst::Neg(0),
            extend(4, true),
        ];
        for (arch, comparisons) in [("x86_64", 2), ("aarch64", 2), ("wasm32", 0)] {
            let n = insts.len();
            let block = Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n as u32,
                terminator: Terminator::Return(None),
            };
            let mut f = FunctionSsa {
                locals: 1,
                inst_src: vec![Default::default(); n],
                f32_values: vec![false; n].into(),
                insts: insts.clone().into(),
                blocks: vec![block].into(),
                ..Default::default()
            };
            compare_marked(&mut f, arch);
            let at: Vec<(usize, ValueId)> = (f.insts.iter().enumerate())
                .filter_map(|(v, i)| match i {
                    Inst::InlineAsm { args, .. } => Some((v, args[0])),
                    _ => None,
                })
                .collect();
            assert_eq!(at.len(), comparisons, "{arch}");
            for (v, compared) in at {
                assert_eq!(compared, 0);
                let marked = &f.insts[v - 1];
                assert!(matches!(
                    marked,
                    Inst::Extend { nsw: true, .. } | Inst::StoreLocal { nsw: true, .. }
                ));
            }
        }
    }
}
