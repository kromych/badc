//! Unroll and jam pairs of independent row contractions. The inner
//! loop has already been unrolled. Interchange its columns with a
//! two-row tile and reuse the common input without reassociating a sum.
use crate::badc_codegen::ir::{
    BinOp, BlockId, FunctionSsa, IndexExt, Inst, LoadKind, StoreKind, Terminator, ValueId,
};
use crate::badc_codegen::ssa::{
    alias::Alias,
    mem2reg::SuccGraph,
    operands,
    tape::{self, At, Insertion},
};
use alloc::vec::Vec;

struct Tile {
    step: ValueId,
    extra: Vec<Insertion>,
}

fn plan(f: &FunctionSsa, head: BlockId, objects: &[(i64, i64)]) -> Option<Tile> {
    let h = &f.blocks[head as usize];
    let Terminator::Bz {
        cond,
        fall_through: body,
        target,
    } = h.terminator
    else {
        return None;
    };
    let Inst::BinopI {
        op: BinOp::Lt,
        lhs: iv,
        rhs_imm: rows,
    } = f.insts[cond as usize]
    else {
        return None;
    };
    if !(2..=1024).contains(&rows)
        || rows % 2 != 0
        || target == body
        || head == body
        || !h.inst_range.contains(&iv)
        || !h.inst_range.contains(&cond)
    {
        return None;
    }
    let Inst::Phi { incoming, .. } = &f.insts[iv as usize] else {
        return None;
    };
    let range = f.blocks[body as usize].inst_range.clone();
    if incoming.len() != 2
        || !(16..=192).contains(&range.len())
        || !matches!(f.blocks[body as usize].terminator, Terminator::Jmp(t) if t == head)
        || !h.inst_range.clone().all(|v| {
            v == iv || v == cond || matches!(f.insts[v as usize], Inst::Extend { .. } | Inst::Undef)
        })
    {
        return None;
    }
    let step = incoming.iter().find(|&&(b, _)| b == body)?.1;
    let seed = incoming.iter().find(|&&(b, _)| b != body)?.1;
    if !matches!(f.insts[seed as usize], Inst::Imm(0))
        || !range.contains(&step)
        || !matches!(f.insts[step as usize], Inst::BinopI { op: BinOp::Add, lhs, rhs_imm: 1 } if lhs == iv)
    {
        return None;
    }
    let store = range
        .clone()
        .find(|&v| matches!(f.insts[v as usize], Inst::StoreIndexed { .. }))?;
    let Inst::StoreIndexed {
        base,
        index,
        index_ext: IndexExt::None,
        scale: 8,
        disp: 0,
        kind: StoreKind::F64,
        value,
        abs_base: false,
    } = f.insts[store as usize]
    else {
        return None;
    };
    if index != iv || range.contains(&base) || h.inst_range.contains(&base) {
        return None;
    }
    let Inst::Binop {
        op: BinOp::Fadd,
        lhs: dst,
        rhs: sum,
    } = f.insts[value as usize]
    else {
        return None;
    };
    if !matches!(f.insts[dst as usize], Inst::LoadIndexed { base: d, index: i, index_ext: IndexExt::None, scale: 8, disp: 0, kind: LoadKind::F64, abs_base:false } if d == base && i == iv)
    {
        return None;
    }
    if ![dst, value, sum].iter().all(|v| range.contains(v))
        || f.is_f32(value)
        || !(sum < value && dst < value && value < store)
    {
        return None;
    }
    let graph = SuccGraph::current(f);
    if graph.preds_of(body) != [head] || graph.preds_of(head).len() != 2 {
        return None;
    }
    let alias = Alias::new(f, objects);
    if !alias.access(f, store, body)?.in_frame(f)? {
        return None;
    }
    let uses = operands::operand_reads(f);
    // Nothing defined by the body may escape except its induction step.
    let mut local = alloc::vec![0u32; range.len()];
    for v in range.clone() {
        f.insts[v as usize].for_each_operand(|x| {
            if range.contains(&x) {
                local[(x - range.start) as usize] += 1;
            }
        });
    }
    for v in range.clone() {
        if uses[v as usize] != local[(v - range.start) as usize] + u32::from(v == step) {
            return None;
        }
    }
    let mut dot = Vec::new();
    let mut acc = sum;
    while range.contains(&acc) && dot.len() < 32 {
        let Inst::Fma {
            a,
            b,
            c,
            neg_product: false,
            neg_addend: false,
        } = f.insts[acc as usize]
        else {
            break;
        };
        if f.is_f32(acc)
            || a >= acc
            || b >= acc
            || c >= acc
            || !range.contains(&a)
            || !range.contains(&b)
        {
            return None;
        }
        dot.push((acc, a, b));
        acc = c;
    }
    if dot.len() < 4 || !matches!(f.insts[acc as usize], Inst::Imm(0)) {
        return None;
    }
    dot.reverse();
    let load = |v: ValueId| match f.insts[v as usize] {
        Inst::Load {
            addr,
            disp,
            kind: LoadKind::F64,
            volatile: false,
            align: 0,
            pc_rel: false,
        } => Some((addr, disp)),
        _ => None,
    };
    let (row, _) = load(dot[0].1)?;
    let (src, _) = load(dot[0].2)?;
    if range.contains(&src)
        || h.inst_range.contains(&src)
        || alias.access(f, dot[0].2, body)?.in_frame(f)?
    {
        return None;
    }
    let Inst::Binop {
        op: BinOp::Add,
        lhs: table,
        rhs: offset,
    } = f.insts[row as usize]
    else {
        return None;
    };
    let Inst::BinopI {
        op: BinOp::Shl,
        lhs: scaled,
        rhs_imm: 3,
    } = f.insts[offset as usize]
    else {
        return None;
    };
    let Inst::BinopI {
        op: BinOp::Mul,
        lhs,
        rhs_imm: pitch,
    } = f.insts[scaled as usize]
    else {
        return None;
    };
    if lhs != iv
        || !(dot.len() as i64..=4096).contains(&pitch)
        || !matches!(f.insts[table as usize], Inst::ImmData(_))
    {
        return None;
    }
    // Reject any other memory access, effect, trap or carried state.
    for v in range {
        if v == store
            || v == dst
            || v == value
            || dot.iter().any(|&(m, a, b)| [m, a, b].contains(&v))
        {
            continue;
        }
        if !matches!(
            f.insts[v as usize],
            Inst::Undef
                | Inst::Imm(_)
                | Inst::ImmData(_)
                | Inst::Extend { .. }
                | Inst::Binop { op: BinOp::Add, .. }
                | Inst::BinopI {
                    op: BinOp::Add | BinOp::Mul | BinOp::Shl,
                    ..
                }
        ) {
            return None;
        }
    }
    let mut extra = Vec::new();
    let mut append = |after, inst| {
        let id = (f.insts.len() + extra.len()) as ValueId;
        extra.push(Insertion {
            at: At::After(after),
            inst,
            is_f32: false,
            copy_of: None,
        });
        id
    };
    for (j, (m, a, b)) in dot.into_iter().enumerate() {
        let disp = 8 * j as i32;
        if load(a)? != (row, disp) || load(b)? != (src, disp) {
            return None;
        }
        let mut next = f.insts[a as usize].clone();
        if let Inst::Load { disp, .. } = &mut next {
            *disp += 8 * pitch as i32;
        }
        let lane = append(m, next);
        acc = append(
            m,
            Inst::Fma {
                a: lane,
                b,
                c: acc,
                neg_product: false,
                neg_addend: false,
            },
        );
    }
    let mut next = f.insts[dst as usize].clone();
    if let Inst::LoadIndexed { disp, .. } = &mut next {
        *disp = 8;
    }
    let prev = append(store, next);
    let total = append(
        store,
        Inst::Binop {
            op: BinOp::Fadd,
            lhs: prev,
            rhs: acc,
        },
    );
    let mut out = f.insts[store as usize].clone();
    if let Inst::StoreIndexed { disp, value, .. } = &mut out {
        *disp = 8;
        *value = total;
    }
    append(store, out);
    Some(Tile { step, extra })
}

/// Restrict the expansion to one tile per function and keep the
/// original loop for an odd row count or an unknown dependence.
pub(crate) fn run(f: &mut FunctionSsa, objects: &[(i64, i64)]) -> bool {
    if !super::eligible(f) || f.insts.len() < 16 {
        return false;
    }
    let Some(tile) = (0..f.blocks.len()).find_map(|h| plan(f, h as BlockId, objects)) else {
        return false;
    };
    if let Inst::BinopI { rhs_imm, .. } = &mut f.insts[tile.step as usize] {
        *rhs_imm = 2;
    }
    tape::insert(f, &tile.extra);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::Block;
    use alloc::vec;

    fn contraction(rows: i64, input: Inst) -> FunctionSsa {
        let index = IndexExt::None;
        let mut tape = vec![
            Inst::Imm(0),
            input,
            Inst::LocalAddr(-16),
            Inst::Phi {
                incoming: vec![(0, 0), (2, 25)],
                kind: LoadKind::I64,
            },
            Inst::BinopI {
                op: BinOp::Lt,
                lhs: 3,
                rhs_imm: rows,
            },
            Inst::ImmData(1024),
            Inst::BinopI {
                op: BinOp::Mul,
                lhs: 3,
                rhs_imm: 4,
            },
            Inst::BinopI {
                op: BinOp::Shl,
                lhs: 6,
                rhs_imm: 3,
            },
            Inst::Binop {
                op: BinOp::Add,
                lhs: 5,
                rhs: 7,
            },
            Inst::Imm(0),
        ];
        for j in 0..4 {
            let a = tape.len() as u32;
            for addr in [8, 1] {
                tape.push(Inst::Load {
                    addr,
                    disp: 8 * j,
                    kind: LoadKind::F64,
                    volatile: false,
                    align: 0,
                    pc_rel: false,
                });
            }
            tape.push(Inst::Fma {
                a,
                b: a + 1,
                c: a - 1,
                neg_product: false,
                neg_addend: false,
            });
        }
        tape.extend([
            Inst::LoadIndexed {
                base: 2,
                index: 3,
                index_ext: index,
                scale: 8,
                disp: 0,
                kind: LoadKind::F64,
                abs_base: false,
            },
            Inst::Binop {
                op: BinOp::Fadd,
                lhs: 22,
                rhs: 21,
            },
            Inst::StoreIndexed {
                base: 2,
                index: 3,
                index_ext: index,
                scale: 8,
                disp: 0,
                value: 23,
                kind: StoreKind::F64,
                abs_base: false,
            },
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 3,
                rhs_imm: 1,
            },
        ]);
        let block = |inst_range, terminator| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range,
            terminator,
        };
        FunctionSsa {
            inst_src: vec![Default::default(); tape.len()],
            insts: tape.into(),
            blocks: vec![
                block(0..3, Terminator::Jmp(1)),
                block(
                    3..5,
                    Terminator::Bz {
                        cond: 4,
                        target: 3,
                        fall_through: 2,
                    },
                ),
                block(5..26, Terminator::Jmp(1)),
                block(26..26, Terminator::Return(None)),
            ]
            .into(),
            ..Default::default()
        }
    }

    #[test]
    fn two_rows_share_inputs_but_keep_separate_accumulators() {
        let mut f = contraction(8, Inst::ImmData(32));
        assert!(run(&mut f, &[]));
        let products: Vec<_> = f
            .insts
            .iter()
            .enumerate()
            .filter_map(|(i, op)| {
                if let Inst::Fma { b, c, .. } = op {
                    Some((i as u32, *b, *c))
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(products.len(), 8);
        for k in (0..8).step_by(2) {
            assert_eq!(products[k].1, products[k + 1].1);
            if k > 0 {
                assert_eq!(products[k].2, products[k - 2].0);
                assert_eq!(products[k + 1].2, products[k - 1].0);
            }
        }
        for n in [0, 1, 7] {
            assert!(!run(&mut contraction(n, Inst::ImmData(32)), &[]));
        }
        assert!(!run(&mut contraction(8, Inst::LocalAddr(-16)), &[]));
    }
}
