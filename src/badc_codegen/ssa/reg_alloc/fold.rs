//! Choose immediate, memory, and stack operands that need no register.

use super::*;
use crate::badc_codegen::ssa::{emit_common, liveness};

/// The constants and the local, data and code addresses every reader of
/// which is an integer argument of a call that sets it
/// ([`FoldedOperands::call_set`]): a constant the call places on the stack; a
/// value the call sets in one instruction, the move a register holding it
/// would take; a value whose reading calls lie in its own block, which
/// sets it as often; or a value one call reads once, in a block of no
/// deeper loop, set there instead of at its definition.
pub(super) fn call_set_arguments(
    func: &FunctionSsa,
    target: Target,
    use_counts: &[u32],
    depths: &[u32],
) -> alloc::collections::BTreeMap<ValueId, ArgSet> {
    use crate::badc_codegen::ArgPlacement;
    // Another unit's object or function may be reached through its GOT
    // entry, a load where a register would take a move.
    let bound: alloc::collections::BTreeSet<ValueId> = (func.extern_imm_data_refs.iter())
        .chain(&func.extern_imm_code_refs)
        .map(|&(v, _)| v)
        .collect();
    // An AArch64 local's address is one `sub` from fp when its distance
    // fits 12 bits whatever saves (every callee-saved register and the
    // x19 pair) and canary the frame puts between them; an over-aligned
    // object lies in a region placed after the coloring.
    let banks = RegBanks::for_target(target);
    let slots16 = |n: usize| u64::from(emit_common::slots16(n as u32));
    let a64_saves = slots16(banks.callee_gprs.len())
        + slots16(banks.callee_fprs.len())
        + 16
        + u64::from(crate::badc_codegen::CANARY_REGION_BYTES);
    let one = |v: ValueId, inst: &Inst| match *inst {
        Inst::Imm(k) => {
            target.is_x86_64() || crate::badc_codegen::aarch64::encode::imm64_insts(k as u64) == 1
        }
        Inst::LocalAddr(off) if target.is_aarch64() => {
            off < 0
                && off.unsigned_abs() * 8 + a64_saves < 1 << 12
                && !func.over_aligned.iter().any(|m| m.slot == off)
        }
        // An AArch64 data or code address is two instructions.
        _ => target.is_x86_64() && !bound.contains(&v),
    };
    // Per value: the reading calls' arguments, whether each is set at no
    // cost over a register holding it, and the last one's block.
    let mut readers: alloc::collections::BTreeMap<ValueId, (u32, bool, usize)> =
        alloc::collections::BTreeMap::new();
    for (b, blk) in func.blocks.iter().enumerate() {
        for pc in blk.inst_range.clone() {
            let inst = &func.insts[pc as usize];
            let Some((args, fp, plan)) = call_plan(func, inst, target) else {
                continue;
            };
            for (i, (&v, p)) in args.iter().zip(&plan.placements).enumerate() {
                let here = blk.inst_range.contains(&v);
                let cheap = match (func.insts.get(v as usize), p) {
                    (Some(Inst::Imm(_)), ArgPlacement::Stack(_)) => true,
                    (
                        Some(
                            def @ (Inst::Imm(_)
                            | Inst::LocalAddr(_)
                            | Inst::ImmData(_)
                            | Inst::ImmCode(_)),
                        ),
                        ArgPlacement::IntReg(_) | ArgPlacement::Stack(_),
                    ) => here || one(v, def),
                    (Some(_), ArgPlacement::IntReg(_) | ArgPlacement::Stack(_)) => false,
                    _ => continue,
                };
                if !fp.has(i) && !func.is_f32(v) {
                    let r = readers.entry(v).or_insert((0, true, b));
                    *r = (r.0 + 1, r.1 && cheap, b);
                }
            }
        }
    }
    let as_often = |v: ValueId, reader: usize| {
        let def = func
            .blocks
            .iter()
            .position(|blk| blk.inst_range.contains(&v));
        def.is_some_and(|d| depths[reader] <= depths[d])
    };
    readers
        .into_iter()
        .filter(|&(v, (n, cheap, b))| {
            use_counts.get(v as usize) == Some(&n) && (cheap || n == 1 && as_often(v, b))
        })
        .filter_map(|(v, _)| match func.insts[v as usize] {
            Inst::Imm(k) => Some((v, ArgSet::Imm(k))),
            Inst::LocalAddr(off) if off < 0 => Some((v, ArgSet::Local(off))),
            Inst::ImmData(off) => Some((v, ArgSet::Data(off))),
            Inst::ImmCode(pc) => Some((v, ArgSet::Code(pc))),
            _ => None,
        })
        .collect()
}

/// AArch64: the constants every reader of which is an integer select's
/// arm, which the select sets ([`FoldedOperands::select_set`]): zero, which it
/// reads as `xzr`, and a constant one instruction sets that one select
/// reads in a block of no deeper loop, set there instead of at its
/// definition.
pub(super) fn select_set_arms(
    func: &FunctionSsa,
    target: Target,
    use_counts: &[u32],
    depths: &[u32],
) -> alloc::collections::BTreeSet<ValueId> {
    let mut readers: alloc::collections::BTreeMap<ValueId, (u32, usize)> =
        alloc::collections::BTreeMap::new();
    if !target.is_aarch64() {
        return alloc::collections::BTreeSet::new();
    }
    for (b, blk) in func.blocks.iter().enumerate() {
        for pc in blk.inst_range.clone() {
            let Inst::Select {
                a, b: other, kind, ..
            } = func.insts[pc as usize]
            else {
                continue;
            };
            // A select nothing reads issues nothing and reads no arm.
            if matches!(kind, LoadKind::F32 | LoadKind::F64) || use_counts[pc as usize] == 0 {
                continue;
            }
            for arm in [a, other] {
                if matches!(func.insts.get(arm as usize), Some(Inst::Imm(_))) {
                    let r = readers.entry(arm).or_insert((0, b));
                    *r = (r.0 + 1, b);
                }
            }
        }
    }
    let as_often = |v: ValueId, reader: usize| {
        let def = (func.blocks.iter()).position(|blk| blk.inst_range.contains(&v));
        def.is_some_and(|d| depths[reader] <= depths[d])
    };
    (readers.into_iter())
        .filter(|&(v, (n, b))| {
            let Inst::Imm(k) = func.insts[v as usize] else {
                return false;
            };
            use_counts.get(v as usize) == Some(&n)
                && (k == 0
                    || crate::badc_codegen::aarch64::encode::imm64_insts(k as u64) == 1
                        && n == 1
                        && as_often(v, b))
        })
        .map(|(v, _)| v)
        .collect()
}

/// x86-64: the floating loads, through a pointer, a scaled index or the
/// unit's data addressed off rip (`pc_rel`), whose one reader is the next
/// instruction that emits code, a floating add, subtract, multiply or
/// divide of the load's precision that takes it as its second operand, or a
/// fused multiply-add. The reader takes the load as its memory operand and
/// the load emits nothing. The address holds at the reader: only floating
/// values are defined at the load and at the reader, and a spilled result
/// is stored after the read. With the literals, which no register holds.
pub(super) fn fp_memory_operands(
    func: &FunctionSsa,
    use_counts: &[u32],
    literals: alloc::collections::BTreeSet<ValueId>,
) -> alloc::collections::BTreeSet<ValueId> {
    let mut out: alloc::collections::BTreeSet<ValueId> =
        fp_memory_loads(func, use_counts, &literals)
            .map(|(load, _)| load)
            .collect();
    out.extend(literals);
    out
}

/// The loads [`fp_memory_operands`] folds, each with its reader.
pub(super) fn fp_memory_loads<'a>(
    func: &'a FunctionSsa,
    use_counts: &'a [u32],
    literals: &'a alloc::collections::BTreeSet<ValueId>,
) -> impl Iterator<Item = (ValueId, ValueId)> + 'a {
    let f32 = |v: usize| func.is_f32(v as ValueId);
    let mut out = Vec::new();
    for block in &func.blocks {
        for v in block.inst_range.start..block.inst_range.end.saturating_sub(1) {
            let v = v as usize;
            let kind = match func.insts[v] {
                Inst::Load {
                    kind,
                    volatile: false,
                    align: 0,
                    ..
                } => kind,
                Inst::LoadIndexed {
                    kind,
                    index_ext: crate::badc_codegen::ir::IndexExt::None,
                    scale: 1 | 2 | 4 | 8,
                    abs_base: false,
                    ..
                } => kind,
                _ => continue,
            };
            let single = match kind {
                LoadKind::F64 => false,
                LoadKind::F32 => true,
                _ => continue,
            };
            if single != f32(v) || use_counts.get(v) != Some(&1) {
                continue;
            }
            let Some(r) = (v + 1..block.inst_range.end as usize).find(|&i| {
                !emit_common::is_dead_pure_counts(func, &func.insts[i], i as ValueId, use_counts)
            }) else {
                continue;
            };
            let v = v as ValueId;
            let reads = match func.insts[r] {
                Inst::Binop { op, lhs, rhs } => {
                    crate::badc_codegen::ir::is_fp_arith_op(op)
                        && lhs != rhs
                        && (rhs == v || (fp_commutes(op) && lhs == v))
                        && !literals.contains(&lhs)
                        && !literals.contains(&rhs)
                }
                Inst::Fma { a, b, c, .. } => {
                    [a, b, c].iter().filter(|&&o| o == v).count() == 1
                        && ![a, b, c].iter().any(|o| literals.contains(o))
                }
                _ => false,
            };
            if reads && f32(r) == single && use_counts.get(r).is_some_and(|&n| n > 0) {
                out.push((v, r as ValueId));
            }
        }
    }
    out.into_iter()
}

/// Operand width and immediate for folding a load of `kind` into
/// `cmp [mem], imm`, or `None` when the comparison needs the widened load.
pub(crate) fn x86_cmp_mem_imm(
    kind: LoadKind,
    op: BinOp,
    rhs_imm: i64,
    cmp32: bool,
) -> Option<(u8, i64)> {
    let unsigned_or_eq = matches!(
        op,
        BinOp::Eq | BinOp::Ne | BinOp::Ult | BinOp::Ule | BinOp::Ugt | BinOp::Uge
    );
    match kind {
        LoadKind::I64 if cmp32 => Some((4, i64::from(rhs_imm as i32))),
        LoadKind::I64 => i32::try_from(rhs_imm).ok().map(|k| (8, i64::from(k))),
        LoadKind::I32 => i32::try_from(rhs_imm).ok().map(|k| (4, i64::from(k))),
        LoadKind::U32 if unsigned_or_eq => u32::try_from(rhs_imm)
            .ok()
            .map(|k| (4, i64::from(k as i32))),
        LoadKind::U32 if cmp32 => i32::try_from(rhs_imm).ok().map(|k| (4, i64::from(k))),
        LoadKind::I16 => i16::try_from(rhs_imm).ok().map(|k| (2, i64::from(k))),
        LoadKind::U16 if unsigned_or_eq => u16::try_from(rhs_imm)
            .ok()
            .map(|k| (2, i64::from(k as i16))),
        LoadKind::I8 => i8::try_from(rhs_imm).ok().map(|k| (1, i64::from(k))),
        LoadKind::U8 if unsigned_or_eq => u8::try_from(rhs_imm).ok().map(|k| (1, i64::from(k))),
        _ => None,
    }
}

/// Operand width and immediate for folding a load of `kind` into a
/// branch-fused `test [mem], imm`, or `None` when the mask needs a register.
pub(crate) fn x86_test_mem_imm(kind: LoadKind, rhs_imm: i64) -> Option<(u8, i64)> {
    if x86_mask_takes_bt(rhs_imm) {
        return None;
    }
    let width = match kind {
        LoadKind::I8 | LoadKind::U8 => 1,
        LoadKind::I16 | LoadKind::U16 => 2,
        LoadKind::I32 | LoadKind::U32 => 4,
        LoadKind::I64 => 8,
        _ => return None,
    };
    match rhs_imm {
        0..=0xFF => Some((1, rhs_imm)),
        0x100..=0xFFFF if width == 2 => Some((2, rhs_imm)),
        0x100..=0xFFFF_FFFF if width >= 4 => Some((4, rhs_imm)),
        _ if width == 8 => i32::try_from(rhs_imm).ok().map(|k| (8, i64::from(k))),
        _ => None,
    }
}

/// How a folded integer load is consumed on x86-64.
pub(super) enum IntMemUse {
    Inst(ValueId),
    GotoIndirect(usize),
    GotoIndirectJump(usize),
}

/// Whether jumping from `block_idx` with final load `v` to `dest` can fold `v`
/// directly into `dest`'s `GotoIndirect(phi)` without clobbering `mem_ops`.
#[allow(clippy::too_many_arguments)]
fn can_fold_goto_indirect_jump(
    func: &FunctionSsa,
    places: &[Place],
    use_counts: &[u32],
    loop_saves: &LoopSaveCode,
    block_idx: usize,
    dest: crate::badc_codegen::ir::BlockId,
    v: ValueId,
    mem_ops: [Option<ValueId>; 2],
) -> bool {
    let Some(db) = func.blocks.get(dest as usize) else {
        return false;
    };
    let Terminator::GotoIndirect { target: phi } = db.terminator else {
        return false;
    };
    if use_counts.get(phi as usize) != Some(&1)
        || loop_saves.touches(dest)
        || !loop_saves
            .loads_at_end_of(block_idx as crate::badc_codegen::ir::BlockId)
            .is_empty()
        || places.get(v as usize) != places.get(phi as usize)
    {
        return false;
    }
    let pred = block_idx as crate::badc_codegen::ir::BlockId;
    let mut matched_phi = false;
    for p in db.inst_range.clone() {
        let inst = &func.insts[p as usize];
        match inst {
            Inst::Phi { incoming, .. } => {
                if use_counts.get(p as usize).copied().unwrap_or(0) == 0 {
                    continue;
                }
                let src = incoming.iter().find(|&&(b, _)| b == pred).map(|&(_, s)| s);
                let Some(src) = src else {
                    return false;
                };
                if p == phi {
                    if src != v {
                        return false;
                    }
                    matched_phi = true;
                    continue;
                }
                let dp = places.get(p as usize).copied().unwrap_or(Place::None);
                let sp = places.get(src as usize).copied().unwrap_or(Place::None);
                if dp != sp
                    && dp != Place::None
                    && mem_ops
                        .iter()
                        .flatten()
                        .any(|&o| places.get(o as usize).copied() == Some(dp))
                {
                    return false;
                }
            }
            Inst::Undef => {}
            _ if emit_common::is_dead_pure_counts(func, inst, p, use_counts) => {}
            _ => return false,
        }
    }
    if !matched_phi {
        return false;
    }
    // `dest` must require no phi moves on its outgoing computed-goto edges.
    for &s in &func.computed_goto_targets {
        let Some(sb) = func.blocks.get(s as usize) else {
            return false;
        };
        for p in sb.inst_range.clone() {
            let Inst::Phi { incoming, .. } = &func.insts[p as usize] else {
                break;
            };
            if use_counts.get(p as usize).copied().unwrap_or(0) == 0 {
                continue;
            }
            if let Some(&(_, src)) = incoming.iter().find(|&&(b, _)| b == dest)
                && places.get(p as usize) != places.get(src as usize)
            {
                return false;
            }
        }
    }
    true
}

/// x86-64: single-use integer loads consumed immediately by an ALU op, compare,
/// branch-fused bitmask test, indirect call, or computed goto.
pub(super) fn int_memory_loads(
    func: &FunctionSsa,
    places: &[Place],
    use_counts: &[u32],
    branch_fused: &[bool],
    stack_load: &BTreeMap<ValueId, (i64, i32, LoadKind)>,
    loop_saves: &LoopSaveCode,
    high_observed: Option<&[bool]>,
) -> Vec<(ValueId, IntMemUse)> {
    let mut out = Vec::new();
    let is_spill = |u: ValueId| matches!(places.get(u as usize), Some(Place::Spill(_)));
    let in_pair = |u: ValueId| matches!(places.get(u as usize), Some(Place::IntReg(r)) if X86_SCRATCH_PAIR.contains(r));
    for (block_idx, block) in func.blocks.iter().enumerate() {
        for v in block.inst_range.clone() {
            let vi = v as usize;
            if use_counts.get(vi) != Some(&1)
                || branch_fused.get(vi) == Some(&true)
                || stack_load.contains_key(&v)
            {
                continue;
            }
            let (kind, mem_ops, mem_spills) = match func.insts[vi] {
                Inst::Load {
                    addr,
                    disp,
                    kind,
                    volatile: false,
                    align: 0,
                    pc_rel,
                } => {
                    if pc_rel {
                        let ok = crate::badc_codegen::passes::index_fold::pc_rel_data(
                            func,
                            addr,
                            i64::from(disp),
                        )
                        .is_some_and(|(d, _)| {
                            matches!(func.insts.get(d as usize), Some(Inst::ImmData(_)))
                        });
                        if !ok {
                            continue;
                        }
                        (kind, [None, None], 0usize)
                    } else {
                        (kind, [Some(addr), None], usize::from(is_spill(addr)))
                    }
                }
                Inst::LoadLocal {
                    kind,
                    volatile: false,
                    ..
                } => (kind, [None, None], 0usize),
                Inst::LoadIndexed {
                    base,
                    index,
                    index_ext: crate::badc_codegen::ir::IndexExt::None,
                    scale: 1 | 2 | 4 | 8,
                    abs_base,
                    kind,
                    ..
                } => {
                    if abs_base {
                        let mut b = base;
                        let mut ok = false;
                        for _ in 0..func.insts.len() {
                            match func.insts.get(b as usize) {
                                Some(Inst::ImmData(_)) => {
                                    ok = true;
                                    break;
                                }
                                Some(Inst::Copy { value, .. }) => b = *value,
                                _ => break,
                            }
                        }
                        if !ok {
                            continue;
                        }
                        (kind, [None, Some(index)], usize::from(is_spill(index)))
                    } else {
                        let frame_base =
                            matches!(func.insts.get(base as usize), Some(Inst::LocalAddr(_)));
                        let base_op = (!frame_base).then_some(base);
                        let spills = usize::from(base_op.is_some_and(is_spill))
                            + usize::from(is_spill(index));
                        (kind, [base_op, Some(index)], spills)
                    }
                }
                _ => continue,
            };
            if !matches!(
                kind,
                LoadKind::I8
                    | LoadKind::U8
                    | LoadKind::I16
                    | LoadKind::U16
                    | LoadKind::I32
                    | LoadKind::U32
                    | LoadKind::I64
            ) {
                continue;
            }
            let next = (v + 1..block.inst_range.end).find(|&i| {
                !emit_common::is_dead_pure_counts(func, &func.insts[i as usize], i, use_counts)
            });
            let uses_pair = mem_ops.iter().flatten().any(|&o| in_pair(o));
            let Some(r) = next else {
                if kind == LoadKind::I64 && !uses_pair {
                    match block.terminator {
                        Terminator::GotoIndirect { target } if target == v => {
                            out.push((v, IntMemUse::GotoIndirect(block_idx)));
                        }
                        Terminator::Jmp(dest)
                            if can_fold_goto_indirect_jump(
                                func, places, use_counts, loop_saves, block_idx, dest, v, mem_ops,
                            ) =>
                        {
                            out.push((v, IntMemUse::GotoIndirectJump(block_idx)));
                        }
                        _ => {}
                    }
                }
                continue;
            };
            let ri = r as usize;
            let keep = match func.insts[ri] {
                Inst::Binop { op, lhs, rhs }
                    if lhs != rhs
                        && (lhs == v || rhs == v)
                        && use_counts.get(ri).is_some_and(|&n| n > 0) =>
                {
                    let held = if rhs == v { lhs } else { rhs };
                    if matches!(
                        op,
                        BinOp::Eq
                            | BinOp::Ne
                            | BinOp::Lt
                            | BinOp::Gt
                            | BinOp::Le
                            | BinOp::Ge
                            | BinOp::Ult
                            | BinOp::Ugt
                            | BinOp::Ule
                            | BinOp::Uge
                    ) {
                        let cmp32 = crate::badc_codegen::passes::narrow::is_cmp32(&func.cmp32, r);
                        let width_ok = kind == LoadKind::I64
                            || (cmp32 && matches!(kind, LoadKind::I32 | LoadKind::U32));
                        width_ok && mem_spills + usize::from(is_spill(held)) <= 2
                    } else if matches!(
                        op,
                        BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::And | BinOp::Or | BinOp::Xor
                    ) && (rhs == v || op != BinOp::Sub)
                    {
                        let high_dead =
                            high_observed.is_none_or(|ho| !ho.get(ri).copied().unwrap_or(true));
                        let width_ok = kind == LoadKind::I64
                            || (high_dead && matches!(kind, LoadKind::I32 | LoadKind::U32));
                        let spill_ok = !is_spill(r) || mem_spills <= 1;
                        let aliases_mem = matches!(places.get(ri), Some(Place::IntReg(d)) if places.get(held as usize) != Some(&Place::IntReg(*d))
                            && mem_ops.iter().flatten().any(|&o| places.get(o as usize) == Some(&Place::IntReg(*d))));
                        width_ok && spill_ok && !aliases_mem
                    } else {
                        false
                    }
                }
                Inst::BinopI { op, lhs, rhs_imm }
                    if lhs == v && use_counts.get(ri).is_some_and(|&n| n > 0) =>
                {
                    if matches!(
                        op,
                        BinOp::Eq
                            | BinOp::Ne
                            | BinOp::Lt
                            | BinOp::Gt
                            | BinOp::Le
                            | BinOp::Ge
                            | BinOp::Ult
                            | BinOp::Ugt
                            | BinOp::Ule
                            | BinOp::Uge
                    ) {
                        let cmp32 = crate::badc_codegen::passes::narrow::is_cmp32(&func.cmp32, r);
                        x86_cmp_mem_imm(kind, op, rhs_imm, cmp32).is_some()
                    } else if op == BinOp::And && branch_fused.get(ri) == Some(&true) {
                        x86_test_mem_imm(kind, rhs_imm).is_some()
                    } else if op == BinOp::Mul {
                        let high_dead =
                            high_observed.is_none_or(|ho| !ho.get(ri).copied().unwrap_or(true));
                        let width_ok = kind == LoadKind::I64
                            || (high_dead && matches!(kind, LoadKind::I32 | LoadKind::U32));
                        let fits = i32::try_from(rhs_imm).is_ok()
                            || (high_dead && u32::try_from(rhs_imm).is_ok());
                        let pow2 = rhs_imm > 0 && (rhs_imm as u64).is_power_of_two();
                        width_ok && fits && !pow2 && !matches!(rhs_imm, 3 | 5 | 9)
                    } else {
                        false
                    }
                }
                Inst::CallIndirect { target, .. } if target == v => {
                    let may_tail = matches!(block.terminator, Terminator::Return(_))
                        && (r + 1..block.inst_range.end).all(|i| {
                            let inst = &func.insts[i as usize];
                            inst.is_lifetime_marker()
                                || matches!(inst, Inst::Phi { .. } | Inst::Undef)
                                || emit_common::is_dead_pure_counts(func, inst, i, use_counts)
                        });
                    kind == LoadKind::I64 && !uses_pair && !may_tail
                }
                _ => false,
            };
            if keep {
                out.push((v, IntMemUse::Inst(r)));
            }
        }
    }
    out
}

/// The general registers each x86-64 site reads, writes and holds across
/// ([`ScratchSites::masks`]). A reader that takes a load as its memory
/// operand addresses it there, so its site reads the load's operands.
#[allow(clippy::type_complexity)]
pub(super) fn scratch_site_masks(
    func: &FunctionSsa,
    liveness: &liveness::Liveness,
    (places, use_counts, selection, literals, stack_load, loop_saves, high_observed): (
        &[Place],
        &[u32],
        &SelectionPlan,
        &alloc::collections::BTreeSet<ValueId>,
        &BTreeMap<ValueId, (i64, i32, LoadKind)>,
        &LoopSaveCode,
        Option<&[bool]>,
    ),
    reg: &dyn Fn(ValueId) -> Option<u8>,
) -> liveness::RegisterMasks {
    let mut masks = liveness.register_masks(func, reg);
    for (load, reader) in fp_memory_loads(func, use_counts, literals) {
        masks.touched[reader as usize] |= masks.touched[load as usize];
    }
    for (load, reader) in int_memory_loads(
        func,
        places,
        use_counts,
        &selection.branch_fused,
        stack_load,
        loop_saves,
        high_observed,
    ) {
        match reader {
            IntMemUse::Inst(r) => masks.touched[r as usize] |= masks.touched[load as usize],
            IntMemUse::GotoIndirect(b) | IntMemUse::GotoIndirectJump(b) => {
                masks.block_end[b] |= masks.touched[load as usize];
            }
        }
    }
    for (&reader, memory) in &selection.vector_memory {
        for r in memory.address().filter_map(reg) {
            masks.touched[reader as usize] |= 1 << r;
        }
    }
    masks
}

fn fp_commutes(op: BinOp) -> bool {
    matches!(op, BinOp::Fadd | BinOp::Fmul | BinOp::FmulContractible)
}

/// x86-64: the floating constants other than +0.0 that every reader takes
/// as its memory operand, the read-only literal addressed off rip: a
/// floating add, subtract, multiply or divide of the constant's precision
/// reading it second, or first where the operation commutes, a fused
/// multiply-add reading it once, or a comparison reading it on the side
/// `[u]comis` takes from memory, with no other constant operand. And the
/// constant vectors that every reader takes so ([`x86_memory_sources`]),
/// other than those that one instruction makes. Such a constant takes no
/// register.
pub(crate) fn fp_literal_operands(
    func: &FunctionSsa,
    use_counts: &[u32],
) -> alloc::collections::BTreeSet<ValueId> {
    let f32 = |v: ValueId| func.is_f32(v);
    let literal = |v: ValueId| {
        let constant = match func.insts.get(v as usize) {
            Some(Inst::Imm(bits)) => *bits != 0,
            Some(Inst::VecConst { bits, .. }) => ![VecBits::ZERO, VecBits::ONES].contains(bits),
            _ => false,
        };
        constant && use_counts.get(v as usize).is_some_and(|&n| n > 0)
    };
    let reads = operands_read(func, use_counts);
    // Per value: read in a register somewhere.
    let mut held = vec![false; func.insts.len()];
    for (r, inst) in func.insts.iter().enumerate() {
        if !reads[r] {
            continue;
        }
        let folded = match *inst {
            Inst::Binop { op, lhs, rhs } if crate::badc_codegen::ir::is_fp_arith_op(op) && lhs != rhs => {
                if literal(rhs) && !literal(lhs) {
                    Some(rhs)
                } else if fp_commutes(op) && literal(lhs) && !literal(rhs) {
                    Some(lhs)
                } else {
                    None
                }
            }
            Inst::Fma { a, b, c, .. } => match [a, b, c].map(literal) {
                [true, false, false] => Some(a),
                [false, true, false] => Some(b),
                [false, false, true] => Some(c),
                _ => None,
            },
            // A compare's memory side is its second operand, the first of
            // `<` and `<=`, which the lowering swaps.
            Inst::Binop { op, lhs, rhs } if crate::badc_codegen::ir::is_fp_comparison_op(op) => {
                let swapped = matches!(crate::badc_codegen::ir::fp_relation(op), BinOp::Flt | BinOp::Fle);
                let (held, mem) = if swapped { (rhs, lhs) } else { (lhs, rhs) };
                (literal(mem) && !literal(held) && f32(mem) == f32(held)).then_some(mem)
            }
            Inst::VecBinop { .. } | Inst::SimdVal { .. } => x86_memory_sources(inst)
                .find(|s| {
                    literal(s.memory)
                        && matches!(func.insts[s.memory as usize], Inst::VecConst { bytes, .. } if bytes == s.bytes)
                })
                .map(|s| s.memory),
            _ => None,
        }
        .filter(|&c| {
            f32(c) == f32(r as ValueId)
                || matches!(*inst, Inst::Binop { op, .. } if crate::badc_codegen::ir::is_fp_comparison_op(op))
                || matches!(func.insts[c as usize], Inst::VecConst { .. })
        });
        for_each_operand(inst, |o| {
            if Some(o) != folded
                && let Some(h) = held.get_mut(o as usize)
            {
                *h = true;
            }
        });
    }
    for block in &func.blocks {
        block.terminator.for_each_operand(|o| {
            if let Some(h) = held.get_mut(o as usize) {
                *h = true;
            }
        });
    }
    (0..func.insts.len() as ValueId)
        .filter(|&v| literal(v) && !held[v as usize])
        .collect()
}

/// A source of a vector operation that x86-64 can read from memory, `bytes`
/// wide, and the other one, which it reads from a register.
pub(crate) struct MemorySource {
    pub(crate) memory: ValueId,
    pub(crate) held: ValueId,
    pub(crate) bytes: u8,
}

/// The last source of a vector operation, and the first where the operation
/// gives the same result with the two swapped.
pub(crate) fn x86_memory_sources(inst: &Inst) -> impl Iterator<Item = MemorySource> {
    use crate::badc_codegen::{simd, x86_64};
    let two = match *inst {
        Inst::VecBinop {
            op,
            bytes: bytes @ (16 | 32),
            lhs,
            rhs,
            ..
        } => {
            let commutes = matches!(
                op,
                BinOp::Add | BinOp::Mul | BinOp::And | BinOp::Or | BinOp::Xor
            );
            Some(([lhs, rhs], [bytes; 2], commutes))
        }
        Inst::SimdVal {
            op,
            imm: None,
            ref args,
        } if x86_64::emit::reads_memory(simd::get(op)) => {
            let row = simd::get(op);
            let bytes = [0, 1].map(|i| row.arg_bytes(i));
            Some(([args[0], args[1]], bytes, row.sem.commutes()))
        }
        _ => None,
    };
    let sources = two
        .into_iter()
        .flat_map(|([a, b], [first, last], commutes)| {
            let source = |memory, held, bytes| MemorySource {
                memory,
                held,
                bytes,
            };
            let swapped = commutes.then(|| source(a, b, first));
            core::iter::once(source(b, a, last)).chain(swapped)
        });
    sources.filter(|s| s.memory != s.held)
}

/// The integer `LoadLocal`s whose one reader is an argument a call in the
/// same block places on the stack, with no instruction between the load
/// and the call that writes memory or ends a lifetime: the slot holds the
/// loaded bytes at the call, so its marshaling reads them there
/// (`Allocation::stack_load`). An over-aligned object, whose base may be
/// sp, stays out.
pub(super) fn stack_arg_loads(
    func: &FunctionSsa,
    target: Target,
    use_counts: &[u32],
) -> alloc::collections::BTreeMap<ValueId, (i64, i32, LoadKind)> {
    let mut out = alloc::collections::BTreeMap::new();
    for blk in &func.blocks {
        for pc in blk.inst_range.clone() {
            let inst = &func.insts[pc as usize];
            let Some((args, fp, plan)) = call_plan(func, inst, target) else {
                continue;
            };
            for (i, (&v, p)) in args.iter().zip(&plan.placements).enumerate() {
                let Some(&Inst::LoadLocal {
                    off,
                    disp,
                    kind,
                    volatile: false,
                }) = func.insts.get(v as usize)
                else {
                    continue;
                };
                if matches!(p, crate::badc_codegen::ArgPlacement::Stack(_))
                    && !fp.has(i)
                    && off < 0
                    && !matches!(
                        kind,
                        LoadKind::F32
                            | LoadKind::F64
                            | LoadKind::F80
                            | LoadKind::F128
                            | LoadKind::V128
                            | LoadKind::V256
                            | LoadKind::V512
                    )
                    && !func.over_aligned.iter().any(|m| m.slot == off)
                    && use_counts.get(v as usize) == Some(&1)
                    && blk.inst_range.contains(&v)
                    && v < pc
                    && ((v + 1)..pc).all(|w| func.is_pure(&func.insts[w as usize]))
                {
                    out.insert(v, (off, disp, kind));
                }
            }
        }
    }
    out
}
