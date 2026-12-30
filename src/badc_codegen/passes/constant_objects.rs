//! A frame object that only has a copy of constant data is that data.
//!
//! A table that a function declares, `const int t[] = { 1, 20, 3 }`, is an object of each
//! call, which a copy of its initializer fills. A function that only reads it can read the
//! initializer, which nothing writes. Before the copy the object has no value (C17 6.2.4p6),
//! and what it finds there may be the data as well.
//!
//! Two objects have different addresses while both exist (C17 6.5.9p6), as the tables of a
//! recursion do, where the data have one. So the address stays in the function, and is only
//! compared with one in the same object and with a null pointer.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use super::const_global_fold::extern_imm_data;
use crate::badc_codegen::ir::{BinOp, FunctionSsa, Inst, Terminator, ValueId, is_comparison_op};
use crate::badc_codegen::ssa::operands::{compute_use_counts, operands_read};
use crate::badc_codegen::ssa::tape::{self, At, Insertion};

/// An object in the cells from `base` on, and the constant data of its value.
#[derive(Clone, Copy, PartialEq)]
struct Table {
    base: i64,
    cells: i64,
    data: i64,
    size: i64,
    align: u32,
}

/// An address in a table, by its index, and the offset there if it is a constant.
type Place = (usize, Option<i64>);

/// The most steps from an address back to its origin that are followed. Values of code that is
/// never reached can lead to themselves.
const MOST_STEPS: usize = 64;

/// Reads the data in place of each object that has nothing else. `constant` has the ranges of
/// the data that nothing writes. Returns the cells that this frees.
pub(crate) fn run(func: &mut FunctionSsa, constant: &[(i64, i64)]) -> Vec<i64> {
    let mut freed = Vec::new();
    let has_copy = func.insts.iter().any(|i| matches!(i, Inst::Mcpy { .. }));
    if !has_copy || func.has_seh() || func.is_naked {
        return freed;
    }
    // A copy of a table is one of the data after a round.
    loop {
        let externs = extern_imm_data(func);
        let mut tables = tables(func, constant, &externs);
        if tables.is_empty() {
            return freed;
        }
        let places = places(func, &tables);
        let needed = needed_in_frame(func, &tables, &places, &externs);
        if needed.len() == tables.len() {
            return freed;
        }
        read_data(func, &tables, &places, &needed);
        let mut index = 0..;
        tables.retain(|_| !needed.contains(&index.next().unwrap()));
        freed.extend(tables.iter().flat_map(|t| t.base..t.base + t.cells));
        func.multi_cell_slots
            .retain(|(base, _)| tables.binary_search_by_key(base, |t| t.base).is_err());
    }
}

/// The objects that a copy of constant data fills as a whole.
fn tables(func: &FunctionSsa, constant: &[(i64, i64)], externs: &BTreeSet<ValueId>) -> Vec<Table> {
    let insts = func.blocks.iter().flat_map(|b| b.inst_range.clone());
    let copies = insts.filter_map(|v| match func.insts[v as usize] {
        Inst::Mcpy {
            dst,
            src,
            size,
            align,
        } => Some((dst, src, size, align)),
        _ => None,
    });
    let mut objects: Option<Vec<(i64, i64)>> = None;
    let mut found: BTreeMap<i64, Option<Table>> = BTreeMap::new();
    for (dst, src, size, align) in copies {
        let Some(data) = data_at(func, src, externs) else {
            continue;
        };
        let after = constant.partition_point(|r| r.0 <= data);
        let is_constant = after
            .checked_sub(1)
            .is_some_and(|i| size <= constant[i].1 - data);
        let (Some(slot), true) = (slot_at(func, dst), is_constant) else {
            continue;
        };
        let objects = objects.get_or_insert_with(|| {
            let mut objects = func.multi_cell_slots.to_vec();
            objects.sort_unstable();
            objects
        });
        let after = objects.partition_point(|o| o.0 <= slot);
        let cells = match after.checked_sub(1).map(|i| objects[i]) {
            Some((base, cells)) if base == slot => cells,
            // The copy fills a part of an object.
            Some((base, cells)) if slot < base + cells => continue,
            _ => 1,
        };
        if size <= (cells - 1) * 8 || size > cells * 8 {
            continue;
        }
        let table = Table {
            base: slot,
            cells,
            data,
            size,
            align,
        };
        let known = found.entry(slot).or_insert(Some(table));
        if *known != Some(table) {
            *known = None;
        }
    }
    let filled = (func.param_local_slots.iter()).chain(&func.funclet_slots);
    let members = func.over_aligned.iter().map(|m| &m.slot);
    let others: BTreeSet<i64> = (filled.chain([&func.indirect_result_slot]).chain(members))
        .copied()
        .collect();
    let is_own = |t: &Table| others.range(t.base..t.base + t.cells).next().is_none();
    found.into_values().flatten().filter(is_own).collect()
}

/// The offset in the data of this unit that `v` is the address of.
fn data_at(func: &FunctionSsa, mut v: ValueId, externs: &BTreeSet<ValueId>) -> Option<i64> {
    let mut off = 0i64;
    for _ in 0..MOST_STEPS {
        match func.insts[v as usize] {
            Inst::ImmData(at) => return at.checked_add(off).filter(|_| !externs.contains(&v)),
            Inst::BinopI {
                op: BinOp::Add,
                lhs,
                rhs_imm,
            } => {
                off = off.checked_add(rhs_imm)?;
                v = lhs;
            }
            Inst::Copy { value, .. } => v = value,
            _ => return None,
        }
    }
    None
}

/// The cell at whose start `v` points.
fn slot_at(func: &FunctionSsa, mut v: ValueId) -> Option<i64> {
    for _ in 0..MOST_STEPS {
        match func.insts[v as usize] {
            Inst::Copy { value, .. } => v = value,
            Inst::LocalAddr(slot) if slot < 0 => return Some(slot),
            _ => return None,
        }
    }
    None
}

/// The table with the cell `slot`.
fn table_of(tables: &[Table], slot: i64) -> Option<usize> {
    let after = tables.partition_point(|t| t.base <= slot);
    let i = after.checked_sub(1)?;
    (slot < tables[i].base + tables[i].cells).then_some(i)
}

/// The place in a table that each value is the address of.
fn places(func: &FunctionSsa, tables: &[Table]) -> Vec<Option<Place>> {
    let mut places: Vec<Option<Place>> = alloc::vec![None; func.insts.len()];
    loop {
        let mut is_settled = true;
        for v in func.blocks.iter().flat_map(|b| b.inst_range.clone()) {
            if places[v as usize].is_some() {
                continue;
            }
            let of = |v: ValueId| places[v as usize];
            let somewhere = |v: ValueId| of(v).map(|(t, _)| (t, None));
            let place = match func.insts[v as usize] {
                Inst::LocalAddr(slot) => table_of(tables, slot)
                    .map(|t| (t, slot.wrapping_sub(tables[t].base).checked_mul(8))),
                // A copy has the address of what it fills.
                Inst::NonZero(p) | Inst::Copy { value: p, .. } | Inst::Mcpy { dst: p, .. } => of(p),
                Inst::BinopI { op, lhs, rhs_imm } => match op {
                    BinOp::Add => {
                        of(lhs).map(|(t, at)| (t, at.and_then(|a| a.checked_add(rhs_imm))))
                    }
                    BinOp::Sub => {
                        of(lhs).map(|(t, at)| (t, at.and_then(|a| a.checked_sub(rhs_imm))))
                    }
                    _ => None,
                },
                Inst::Binop { op, lhs, rhs } => match op {
                    BinOp::Add => somewhere(lhs).or(somewhere(rhs)),
                    // The distance of two places is a number.
                    BinOp::Sub if of(rhs).is_none() => somewhere(lhs),
                    _ => None,
                },
                Inst::Select { a, b, .. } => somewhere(a).or(somewhere(b)),
                Inst::Phi { ref incoming, .. } => incoming.iter().find_map(|&(_, p)| somewhere(p)),
                _ => None,
            };
            if place.is_some() {
                places[v as usize] = place;
                is_settled = false;
            }
        }
        if is_settled {
            return places;
        }
    }
}

/// The tables whose address has a use that the data cannot serve.
fn needed_in_frame(
    func: &FunctionSsa,
    tables: &[Table],
    places: &[Option<Place>],
    externs: &BTreeSet<ValueId>,
) -> BTreeSet<usize> {
    let table = |v: ValueId| places.get(v as usize).copied().flatten().map(|p| p.0);
    let is_inside = |v: ValueId, disp: i64, size: i64| match places[v as usize] {
        Some((t, Some(at))) => {
            let at = at.saturating_add(disp);
            at >= 0 && size <= tables[t].size - at
        }
        _ => true,
    };
    let is_null = |v: ValueId| matches!(func.insts[v as usize], Inst::Imm(0));
    let reads = operands_read(func, &compute_use_counts(func));
    let mut needed = BTreeSet::new();
    let insts = func.blocks.iter().flat_map(|b| b.inst_range.clone());
    for v in insts.filter(|&v| reads[v as usize]) {
        let inst = &func.insts[v as usize];
        let serves = match *inst {
            Inst::LocalAddr(_) | Inst::LifetimeEnd(_) => continue,
            Inst::NonZero(_) | Inst::Copy { .. } => continue,
            Inst::Phi { ref incoming, .. } => {
                let own = table(v);
                (incoming.iter()).all(|&(_, p)| table(p) == own || is_null(p))
            }
            Inst::Select { cond, a, b, .. } => {
                let own = table(v);
                table(cond).is_none() && [a, b].iter().all(|&p| table(p) == own || is_null(p))
            }
            Inst::BinopI { op, rhs_imm, .. } => match op {
                BinOp::Add | BinOp::Sub => true,
                BinOp::Eq | BinOp::Ne => rhs_imm == 0,
                _ => false,
            },
            Inst::Binop { op, lhs, rhs } => match op {
                BinOp::Add => table(lhs).is_none() || table(rhs).is_none(),
                BinOp::Sub => table(rhs).is_none() || table(lhs) == table(rhs),
                _ => is_comparison_op(op) && table(lhs) == table(rhs),
            },
            Inst::Load {
                addr,
                disp,
                kind,
                volatile,
                ..
            } => !volatile && is_inside(addr, i64::from(disp), i64::from(kind.bytes())),
            Inst::LoadLocal {
                off,
                disp,
                kind,
                volatile,
            } => match table_of(tables, off) {
                Some(t) => {
                    let at = (off - tables[t].base) * 8 + i64::from(disp);
                    if volatile || at < 0 || i64::from(kind.bytes()) > tables[t].size - at {
                        needed.insert(t);
                    }
                    continue;
                }
                None => continue,
            },
            Inst::Mcpy { dst, src, size, .. } => {
                let fills = |t: usize| {
                    places[dst as usize] == Some((t, Some(0)))
                        && size == tables[t].size
                        && data_at(func, src, externs) == Some(tables[t].data)
                };
                table(dst).is_none_or(fills) && (table(src).is_none() || is_inside(src, 0, size))
            }
            _ => false,
        };
        if serves {
            continue;
        }
        inst.for_each_operand(|p| needed.extend(table(p)));
        needed.extend(table(v));
        needed.extend(inst.named_local().and_then(|slot| table_of(tables, slot)));
    }
    for block in &func.blocks {
        let is_test = matches!(
            block.terminator,
            Terminator::Bz { .. } | Terminator::Bnz { .. }
        );
        if !is_test {
            (block.terminator).for_each_operand(|p| needed.extend(table(p)));
        }
    }
    needed
}

/// Points each use of the tables but those in `needed` at the data.
fn read_data(
    func: &mut FunctionSsa,
    tables: &[Table],
    places: &[Option<Place>],
    needed: &BTreeSet<usize>,
) {
    let kept = |t: &usize| !needed.contains(t);
    let of_slot = |slot: i64| table_of(tables, slot).filter(kept).map(|t| tables[t]);
    let of_value = |v: ValueId| {
        places[v as usize]
            .filter(|p| kept(&p.0))
            .map(|p| tables[p.0])
    };
    let address = |t: Table, slot: i64| Inst::ImmData(t.data + (slot - t.base) * 8);
    let mut ins: Vec<Insertion> = Vec::new();
    let mut loads: Vec<ValueId> = Vec::new();
    for v in 0..func.insts.len() as ValueId {
        let mut inst = func.insts[v as usize].clone();
        match &mut inst {
            &mut Inst::LocalAddr(slot) => match of_slot(slot) {
                Some(t) => inst = address(t, slot),
                None => continue,
            },
            &mut Inst::LifetimeEnd(slot) => match of_slot(slot) {
                Some(_) => {
                    func.blank(v as usize);
                    continue;
                }
                None => continue,
            },
            &mut Inst::LoadLocal { off, .. } => {
                if let Some(t) = of_slot(off) {
                    loads.push(v);
                    ins.push(Insertion {
                        at: At::Before(v),
                        inst: address(t, off),
                        is_f32: false,
                        copy_of: None,
                    });
                }
                continue;
            }
            // The object may have a stricter alignment than the data.
            Inst::Load {
                addr, kind, align, ..
            } => match of_value(*addr) {
                Some(t) => *align = known_align(kind.bytes(), *align, t.align),
                None => continue,
            },
            Inst::Mcpy {
                dst, src, align, ..
            } => match (of_value(*dst), of_value(*src)) {
                (Some(t), _) => inst = address(t, t.base),
                (None, Some(t)) => *align = (*align).min(t.align),
                _ => continue,
            },
            _ => continue,
        }
        func.insts[v as usize] = inst;
    }
    if ins.is_empty() {
        return;
    }
    let tape::Rewrite { remap, ids } = tape::insert(func, &ins);
    for (v, addr) in loads.into_iter().zip(ids) {
        let at = remap[v as usize] as usize;
        if let Inst::LoadLocal {
            off, disp, kind, ..
        } = func.insts[at]
            && let Some(t) = of_slot(off)
        {
            func.insts[at] = Inst::Load {
                addr,
                disp,
                kind,
                volatile: false,
                align: known_align(kind.bytes(), 0, t.align),
                pc_rel: false,
            };
        }
    }
}

/// The alignment that an access of `bytes` states, if the address has `data` at least: 0 for
/// that of its width.
fn known_align(bytes: u8, stated: u8, data: u32) -> u8 {
    let asked = match stated {
        0 => u32::from(bytes).next_power_of_two(),
        _ => u32::from(stated),
    };
    if asked > data { data as u8 } else { stated }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::{Block, LoadKind, StoreKind};

    const CELLS: i64 = 3;

    /// `v0` is the address of an object of three cells, `v1` that of its second cell, `v2` that of
    /// constant data, and `v3` a parameter. `insts` follow, whose last value the function returns.
    fn func(insts: Vec<Inst>) -> FunctionSsa {
        let param = Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64,
        };
        let mut all = alloc::vec![
            Inst::LocalAddr(-CELLS),
            Inst::LocalAddr(-CELLS + 1),
            Inst::ImmData(16),
            param,
        ];
        all.extend(insts);
        let n = all.len();
        FunctionSsa {
            inst_src: alloc::vec![Default::default(); n],
            f32_values: alloc::vec![false; n].into(),
            insts: all.into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n as u32,
                terminator: Terminator::Return(Some(n as u32 - 1)),
            }]
            .into(),
            multi_cell_slots: alloc::vec![(-CELLS, CELLS)],
            locals: CELLS,
            n_params: 1,
            ..FunctionSsa::default()
        }
    }

    fn copy(dst: ValueId, size: i64) -> Inst {
        let (src, align) = (2, 8);
        Inst::Mcpy {
            dst,
            src,
            size,
            align,
        }
    }

    fn load(addr: ValueId, disp: i32, kind: LoadKind) -> Inst {
        Inst::Load {
            addr,
            disp,
            kind,
            volatile: false,
            align: 0,
            pc_rel: false,
        }
    }

    fn store(addr: ValueId, disp: i32) -> Inst {
        Inst::Store {
            addr,
            disp,
            value: 3,
            kind: StoreKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        }
    }

    fn freed(insts: Vec<Inst>, constant: (i64, i64)) -> (usize, FunctionSsa) {
        let mut f = func(insts);
        let cells = run(&mut f, &[constant]);
        assert_eq!(crate::badc_codegen::ssa::verify::check(&f), Ok(()));
        (cells.len(), f)
    }

    #[test]
    fn an_object_with_a_copy_of_constant_data_is_the_data() {
        let read = |kind| alloc::vec![copy(0, 24), load(1, 0, kind)];
        let (cells, f) = freed(read(LoadKind::I64), (0, 64));
        assert_eq!(cells, 3);
        assert!(f.multi_cell_slots.is_empty());
        assert!(matches!(f.insts[1], Inst::ImmData(24)));
        assert!(matches!(f.insts[5], Inst::Load { align: 0, .. }));
        // The data have the alignment that the copy states, not that of a vector.
        let (_, f) = freed(read(LoadKind::V128), (0, 64));
        assert!(matches!(f.insts[5], Inst::Load { align: 8, .. }));
        // The data end ahead of the copy, or something writes them.
        assert_eq!(freed(read(LoadKind::I64), (0, 32)).0, 0);
        assert_eq!(freed(read(LoadKind::I64), (24, 64)).0, 0);
        // The bytes behind the copy have no value.
        assert_eq!(freed(read(LoadKind::V256), (0, 64)).0, 0);
    }

    /// A copy into one cell of the object is a write of a part of it. What else writes the
    /// cell may name it from the start of the object.
    #[test]
    fn a_copy_into_a_part_of_an_object_is_no_table() {
        let i64 = LoadKind::I64;
        for insts in [
            alloc::vec![copy(1, 8), store(0, 8), load(1, 0, i64)],
            alloc::vec![copy(1, 8), load(0, 8, i64)],
            alloc::vec![copy(0, 24), copy(1, 8), load(1, 0, i64)],
            alloc::vec![copy(0, 24), store(1, 0), load(1, 0, i64)],
            alloc::vec![copy(0, 16), load(1, 0, i64)],
        ] {
            assert_eq!(freed(insts.clone(), (0, 64)).0, 0, "{insts:?}");
        }
    }
}
