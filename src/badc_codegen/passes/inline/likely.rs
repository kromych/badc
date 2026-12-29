//! What the passes after the inliner are likely to leave of a body: they split
//! its objects into values, promote its slots, and merge its blocks. A copy on
//! which they have run tells it exactly ([`settled_form`]), but costs what they
//! do.

use super::*;
use crate::badc_codegen::ir::ObjectCells;
use crate::badc_codegen::passes::sroa::MAX_FIELDS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Likely {
    /// The [`emitted_inst_count`] of what is left.
    pub insts: usize,
    /// Its [`lasting_cells`], without the parameters.
    pub cells: i64,
    /// Whether an object becomes values.
    pub splits: bool,
}

/// The object that each value is an address in, by its first cell, and the
/// objects that stay in the frame. The split takes one apart that only loads,
/// stores, and copies reach, at constant offsets.
struct Objects<'a> {
    cells: ObjectCells<'a>,
    at: Vec<Option<(i64, i64)>>,
    stay: BTreeSet<i64>,
}

impl<'a> Objects<'a> {
    fn of(func: &'a FunctionSsa, live: &[bool]) -> Self {
        let cells = ObjectCells::new(&func.multi_cell_slots);
        let mut at: Vec<Option<(i64, i64)>> = vec![None; func.insts.len()];
        let mut stay: BTreeSet<i64> = BTreeSet::new();
        let mut fields: Vec<(i64, i64)> = Vec::new();
        let named = (func.param_local_slots.iter()).chain([&func.indirect_result_slot]);
        stay.extend(named.filter(|&&s| s < 0).map(|&s| cells.of(s).0));
        for (i, inst) in func.insts.iter().enumerate().filter(|&(i, _)| live[i]) {
            let of = |v: ValueId| at.get(v as usize).copied().flatten();
            let base = |v: ValueId| of(v).map(|(base, _)| base);
            match inst {
                Inst::LocalAddr(off) if *off < 0 => {
                    let first = cells.of(*off).0;
                    at[i] = Some((first, 8 * (*off - first)));
                }
                Inst::BinopI {
                    op: op @ (BinOp::Add | BinOp::Sub),
                    lhs,
                    rhs_imm,
                } => {
                    let by = match op {
                        BinOp::Add => *rhs_imm,
                        _ => rhs_imm.wrapping_neg(),
                    };
                    at[i] = of(*lhs).map(|(base, off)| (base, off.wrapping_add(by)));
                }
                Inst::NonZero(v) => at[i] = of(*v),
                Inst::Load {
                    addr,
                    disp,
                    volatile,
                    ..
                } => match of(*addr) {
                    Some((base, _)) if *volatile => {
                        stay.insert(base);
                    }
                    field => fields.extend(field.map(|(b, o)| (b, o.wrapping_add((*disp).into())))),
                },
                Inst::Store {
                    addr,
                    value,
                    volatile,
                    ..
                } => {
                    stay.extend(base(*value));
                    stay.extend(base(*addr).filter(|_| *volatile));
                }
                Inst::Mcpy { .. } | Inst::Mzero { .. } => {}
                Inst::LoadLocal { off, .. } | Inst::StoreLocal { off, .. } => {
                    stay.extend(cells.holder(*off).map(|(base, _)| base));
                }
                Inst::Call { call, .. }
                | Inst::CallIndirect { call, .. }
                | Inst::CallExt { call, .. } => {
                    // An argument by value is a copy of its own.
                    let by_value = |k: usize| call.arg_aggs.get(k).copied().flatten().is_some();
                    let given = call.args.iter().enumerate().filter(|&(k, _)| !by_value(k));
                    stay.extend(given.filter_map(|(_, &a)| base(a)));
                    if let Inst::CallIndirect { target, .. } = inst {
                        stay.extend(base(*target));
                    }
                    if call.ret_slot_local < 0 {
                        stay.insert(cells.of(call.ret_slot_local).0);
                    }
                }
                inst if inst.is_lifetime_marker() => {}
                inst => inst.for_each_operand(|v| stay.extend(base(v))),
            }
        }
        for v in func.blocks.iter().filter_map(|b| b.terminator.operand()) {
            stay.extend(at.get(v as usize).copied().flatten().map(|(base, _)| base));
        }
        if fields.len() > MAX_FIELDS {
            fields.sort_unstable();
            fields.dedup();
            let of_object = fields.chunk_by(|a, b| a.0 == b.0);
            stay.extend(of_object.filter(|f| f.len() > MAX_FIELDS).map(|f| f[0].0));
        }
        Self { cells, at, stay }
    }

    /// Whether `v` is an address in an object that becomes values.
    fn is_split(&self, v: ValueId) -> bool {
        let at = self.at.get(v as usize).copied().flatten();
        at.is_some_and(|(base, _)| !self.stay.contains(&base))
    }
}

/// Whether the split has an object of `func` to take apart.
pub(crate) fn splits(func: &FunctionSsa) -> bool {
    !func.multi_cell_slots.is_empty() && likely(func, &live_inst_mask(func)).splits
}

/// Tells it for `func`, whose [`live_inst_mask`] is `live`. It folds nothing, so
/// that a body whose branches a constant decides counts for more than is left.
pub(super) fn likely(func: &FunctionSsa, live: &[bool]) -> Likely {
    let objects = Objects::of(func, live);
    let insts = || (func.insts.iter().enumerate()).filter(|&(i, _)| live[i]);
    let of_address = |(_, inst): (usize, &Inst)| match inst {
        Inst::LocalAddr(off) => Some(*off),
        _ => None,
    };
    let mut taken: Vec<i64> = insts().filter_map(of_address).collect();
    taken.sort_unstable();
    let is_value = |off: i64| {
        off < 0 && objects.cells.holder(off).is_none() && taken.binary_search(&off).is_err()
    };
    let mut left = 0;
    let mut splits = false;
    let mut kept: Vec<(i64, i64)> = Vec::new();
    for (i, inst) in insts() {
        if inst.is_lifetime_marker() || matches!(inst, Inst::NonZero(_)) {
            continue;
        }
        let is_split = |v: ValueId| objects.is_split(v);
        left += match inst {
            Inst::LocalAddr(_) | Inst::BinopI { .. } if is_split(i as ValueId) => {
                splits = true;
                0
            }
            Inst::Load { addr, .. } | Inst::Store { addr, .. } | Inst::Mzero { dst: addr, .. }
                if is_split(*addr) =>
            {
                0
            }
            Inst::Mcpy { dst, src, size, .. } => match (is_split(*dst), is_split(*src)) {
                (true, true) => 0,
                (false, false) => 1,
                _ => (*size as usize).div_ceil(8),
            },
            Inst::LoadLocal { off, .. } | Inst::StoreLocal { off, .. } if is_value(*off) => 0,
            _ => 1,
        };
        let cell = match inst {
            Inst::LocalAddr(off) if !is_split(i as ValueId) => *off,
            Inst::LoadLocal { off, .. } | Inst::StoreLocal { off, .. } if !is_value(*off) => *off,
            Inst::Call { call, .. }
            | Inst::CallIndirect { call, .. }
            | Inst::CallExt { call, .. } => call.ret_slot_local,
            _ => 0,
        };
        if cell < 0 {
            kept.push(objects.cells.of(cell));
        }
    }
    kept.sort_unstable();
    kept.dedup();
    // A block that a jump from its only predecessor leads to is part of that.
    let (mut preds, mut next) = (vec![0u32; func.blocks.len()], Vec::new());
    for block in &func.blocks {
        next.clear();
        let (labels, tables) = (&func.computed_goto_targets, &func.jump_tables);
        successors_into(&block.terminator, labels, tables, &mut next);
        next.iter().for_each(|&s| preds[s as usize] += 1);
    }
    let goes_on = |b: &&Block| match b.terminator {
        Terminator::Jmp(s) => s != 0 && preds[s as usize] == 1,
        _ => false,
    };
    Likely {
        insts: left + func.blocks.len() - func.blocks.iter().filter(goes_on).count(),
        cells: kept.iter().map(|&(_, cells)| cells).sum(),
        splits,
    }
}

/// Whether a path in `func` comes back to a block that it was in: its edge
/// leads to one that is no earlier in the postorder.
pub(super) fn has_loop(func: &FunctionSsa) -> bool {
    let graph = SuccGraph::new(func);
    let order = graph.postorder();
    let mut at = vec![0; func.blocks.len()];
    for (i, &b) in order.iter().enumerate() {
        at[b as usize] = i;
    }
    let goes_back = |&b: &BlockId| {
        graph
            .of(b)
            .iter()
            .any(|&s| at[s as usize] >= at[b as usize])
    };
    order.iter().any(goes_back)
}
