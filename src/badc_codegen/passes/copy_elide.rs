//! Aggregates built in a temporary and copied once, and copies of objects
//! that have no value.
//!
//! A compound literal is an object of its own (C99 6.5.2.5p5), so
//! `*a = (struct A){ ... }` fills a frame temporary and copies it into
//! place; a by-value aggregate the walker stages does the same. When the
//! temporary's whole content is written in the block that copies it,
//! before the copy, and nothing between the first write and the copy
//! touches memory at all, the writes can address the destination and the
//! copy goes with the temporary's storage. The writes take the
//! destination's address value where it is set before the first of them.
//! A declared object initialized and then copied, `T t = {0}; g = t;`,
//! has that address set only at the copy; an operand-free address -- a
//! frame slot's or an object's -- then replaces the temporary's base, and
//! any other declines.
//!
//! The window condition is what keeps the rewrite honest. Moving a write
//! earlier makes it visible to everything in between, so anything that
//! may read the destination would see the new value early, anything that
//! may write it would win where the copy used to, and an initializer
//! that reads the destination -- `*a = (struct A){ a->N, 1 }` -- would
//! read what the move already overwrote. Requiring the window to hold no
//! memory access and no call answers all three at once.
//!
//! A call returning an aggregate through a hidden result pointer writes
//! the temporary its `ret_slot_local` names -- the AArch64 x8 return, or
//! the out-pointer the call passes first on System V and Win64 -- and
//! `s = f(...)` copies that into `s`; pointing the call at `s` builds the
//! result in place. The callee then writes `s` while it runs, so it must
//! have no way to reach `s`: no escaping use of `s`'s address may execute
//! on a path to the call, the call's own operands included. A local whose
//! address first escapes after the call qualifies; a destination reached
//! through a pointer never does, since the callee may hold another
//! pointer to it. The window rule applies from the call to the copy, and
//! a function calling a returns-twice function keeps its copies: a
//! `longjmp` out of the callee would leave `s` partly written, where the
//! abstract machine left it unchanged (C99 7.13.2.1p3). A read of the
//! temporary past the copy -- one of `s` an earlier pass forwarded --
//! reads `s` instead, which holds the same bytes there when nothing else
//! writes `s` and no escape of `s` reaches the read. A call returning in
//! registers stores the result's own bytes, so its copy may fill a
//! leading member; an out-pointer call carries no result layout, so its
//! copy must cover the temporary's whole cells, which a copy of a leading
//! member cannot.
//!
//! Ahead of that, copies out of objects that nothing has written yet are
//! dropped: the bytes of such an object are indeterminate (C17 6.2.4p6), so
//! the destination may keep the ones that it has. A structure or a union is
//! never a trap representation (C17 6.2.6.1p6), and Rust copies a
//! `MaybeUninit` without a value the same way.

use super::super::ir::{BinOp, Block, BlockId, FunctionSsa, Inst, NO_VALUE, ValueId};
use crate::badc_codegen::ir::CallOperands;
use crate::badc_codegen::offset_align;
use crate::badc_codegen::ssa::operands::{accessed, operand_reads};
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

/// With `strict_align`, a write that the destination is not aligned for keeps its temporary.
pub(crate) fn run(funcs: &mut [FunctionSsa], strict_align: bool) {
    crate::badc_codegen::ssa::pool::for_each_mut(funcs, |f| {
        run_one(f, strict_align);
    });
}

/// The frame cells of the object based at `slot`: its multi-cell record's,
/// else one.
fn cells(f: &FunctionSsa, slot: i64) -> i64 {
    (f.multi_cell_slots.iter())
        .find(|&&(b, _)| b == slot)
        .map_or(1, |&(_, c)| c)
}

/// The frame slot and byte offset an address value names: a
/// `LocalAddr`, or a constant add off one.
fn base_of(f: &FunctionSsa, v: ValueId) -> Option<(i64, i64)> {
    match f.insts.get(v as usize)? {
        Inst::LocalAddr(off) if *off < 0 => Some((*off, 0)),
        Inst::BinopI {
            op: BinOp::Add,
            lhs,
            rhs_imm,
        } => base_of(f, *lhs).map(|(b, o)| (b, o.wrapping_add(*rhs_imm))),
        _ => None,
    }
}

/// What an instruction does to the objects that copies read, by their index.
enum Event {
    /// Writes the object, or gives its address to something that may.
    Write(usize),
    /// Copies an object, to one of the others or elsewhere.
    Copy(ValueId, usize, Option<usize>),
}

/// Follows the events of a block: `written` has a bit for each object that has
/// been written. Calls `is_void` for each copy of one that has not been.
fn follow(events: &[Event], written: &mut [u64], mut is_void: impl FnMut(ValueId)) {
    let mask = |i: usize| (i / 64, 1u64 << (i % 64));
    for event in events {
        match *event {
            Event::Write(i) => written[mask(i).0] |= mask(i).1,
            Event::Copy(copy, from, _) if written[mask(from).0] & mask(from).1 == 0 => {
                is_void(copy)
            }
            Event::Copy(_, _, to) => {
                if let Some(i) = to {
                    written[mask(i).0] |= mask(i).1;
                }
            }
        }
    }
}

/// The copies out of objects of the frame that no path from the entry has
/// written, nor given the address of to anything but loads, copies, and
/// address arithmetic. Such a copy writes nothing to its destination.
fn void_copies(f: &FunctionSsa) -> Vec<ValueId> {
    let mut objects: Vec<(i64, i64)> = f.multi_cell_slots.to_vec();
    objects.sort_unstable();
    // The base of the object with the cell `slot`, and its cells.
    let object = |slot: i64| {
        let after = objects.partition_point(|&(base, _)| base <= slot);
        let before = after.checked_sub(1).map(|i| objects[i]);
        (before.filter(|&(base, cells)| slot < base + cells)).unwrap_or((slot, 1))
    };
    // The object that a copy reads, if it reads nothing else.
    let source = |inst: &Inst| {
        let &Inst::Mcpy { src, size, .. } = inst else {
            return None;
        };
        let (slot, off) = base_of(f, src)?;
        let (base, cells) = object(slot);
        let start = off.checked_add((slot - base) * 8)?;
        let end = start.checked_add(size)?;
        (start >= 0 && end <= cells * 8).then_some(base)
    };
    let mut sources: Vec<i64> = f.insts.iter().filter_map(source).collect();
    if sources.is_empty() || f.has_seh() {
        return Vec::new();
    }
    sources.sort_unstable();
    sources.dedup();
    let index = |slot: i64| sources.binary_search(&object(slot).0).ok();
    let named = |v: ValueId| base_of(f, v).and_then(|(slot, _)| index(slot));
    let events_of = |block: &Block| {
        let mut events = Vec::new();
        for v in block.inst_range.clone() {
            let inst = &f.insts[v as usize];
            if let (Inst::Mcpy { dst, .. }, Some(from)) = (inst, source(inst).and_then(index)) {
                events.push(Event::Copy(v, from, named(*dst)));
                continue;
            }
            match inst {
                Inst::Load { .. } | Inst::LoadLocal { .. } | Inst::LocalAddr(_) => {}
                Inst::BinopI { op: BinOp::Add, .. } => {}
                // An end marker writes nothing. That the object has no value
                // behind it is not used.
                Inst::LifetimeEnd(_) => {}
                _ => {
                    events.extend(inst.named_local().and_then(index).map(Event::Write));
                    inst.for_each_operand(|o| events.extend(named(o).map(Event::Write)));
                }
            }
        }
        let end = &block.terminator;
        end.for_each_operand(|o| events.extend(named(o).map(Event::Write)));
        events
    };
    let events: Vec<Vec<Event>> = f.blocks.iter().map(events_of).collect();
    let words = sources.len().div_ceil(64);
    let filled = f.param_local_slots.iter().chain(&f.funclet_slots);
    let mut state = alloc::vec![0u64; words];
    for i in filled
        .chain([&f.indirect_result_slot])
        .filter_map(|&s| index(s))
    {
        state[i / 64] |= 1 << (i % 64);
    }
    // What has been written at the start of each block that a path reaches.
    let mut at: Vec<Option<Vec<u64>>> = alloc::vec![None; f.blocks.len()];
    let succ = crate::badc_codegen::ssa::mem2reg::SuccGraph::current(f);
    let mut work = Vec::new();
    if let Some(entry) = at.first_mut() {
        *entry = Some(state);
        work.push(0 as BlockId);
    }
    while let Some(b) = work.pop() {
        let Some(mut state) = at[b as usize].clone() else {
            continue;
        };
        follow(&events[b as usize], &mut state, |_| ());
        for &s in succ.of(b) {
            let known = &mut at[s as usize];
            let grows = match known {
                None => true,
                Some(known) => state.iter().zip(&*known).any(|(new, old)| new & !old != 0),
            };
            if grows {
                let known = known.get_or_insert_with(|| alloc::vec![0; words]);
                known
                    .iter_mut()
                    .zip(&state)
                    .for_each(|(old, new)| *old |= new);
                work.push(s);
            }
        }
    }
    let mut void = Vec::new();
    for (events, state) in events.iter().zip(&mut at) {
        if let Some(state) = state {
            follow(events, state, |copy| void.push(copy));
        }
    }
    void
}

/// Drops the copies of [`void_copies`]. The bytes that they read have no value
/// (C17 6.2.4p6), so the destination may keep the ones that it has.
fn drop_void_copies(f: &mut FunctionSsa) {
    let void = void_copies(f);
    if void.is_empty() {
        return;
    }
    let reads = operand_reads(f);
    for v in void {
        match f.insts[v as usize] {
            Inst::Mcpy { dst: value, .. } if reads[v as usize] != 0 => {
                let is_fp = false;
                f.insts[v as usize] = Inst::Copy { value, is_fp };
            }
            _ => f.blank(v as usize),
        }
    }
    drop_unread_addresses(f, |_| true);
}

fn run_one(f: &mut FunctionSsa, strict_align: bool) {
    if f.synthetic_base < 0 || !f.insts.iter().any(|i| matches!(i, Inst::Mcpy { .. })) {
        return;
    }
    drop_void_copies(f);
    // Where each slot is named, and by what. A slot this pass may
    // rewrite is named only by `LocalAddr`s feeding its writers and the
    // one copy that reads it. A lifetime marker accesses nothing.
    let mut named: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
    for (i, inst) in f.insts.iter().enumerate() {
        match inst {
            Inst::LocalAddr(off)
            | Inst::LoadLocal { off, .. }
            | Inst::StoreLocal { off, .. }
            | Inst::AllocaInit(off) => {
                named.entry(*off).or_default().push(i);
            }
            Inst::Call { call, .. }
            | Inst::CallIndirect { call, .. }
            | Inst::CallExt { call, .. } => {
                let CallOperands { ret_slot_local, .. } = &**call;
                named.entry(*ret_slot_local).or_default().push(i);
            }
            _ => {}
        }
    }
    // Uses of each value, so a temporary's address is known to reach
    // nothing but its writers and the copy.
    let mut users: Vec<Vec<usize>> = alloc::vec![Vec::new(); f.insts.len()];
    for (i, inst) in f.insts.iter().enumerate() {
        inst.for_each_operand(|v| {
            if let Some(u) = users.get_mut(v as usize) {
                u.push(i);
            }
        });
    }
    for blk in &f.blocks {
        let mut t = blk.terminator;
        t.for_each_operand_mut(|v| {
            if let Some(u) = users.get_mut(*v as usize) {
                u.push(usize::MAX);
            }
        });
    }

    let mut redirects: Vec<(usize, ValueId, i64)> = Vec::new();
    // Temporary bases that take the destination's own address instruction.
    let mut named_at: Vec<(usize, ValueId)> = Vec::new();
    let mut elided: Vec<(usize, ValueId)> = Vec::new();
    let mut taken: BTreeSet<i64> = BTreeSet::new();
    // Calls pointed at their destination, and the destinations taken;
    // addresses of a temporary that name the destination in its place.
    let mut retargets: Vec<(usize, i64)> = Vec::new();
    let mut renamed: Vec<(usize, i64)> = Vec::new();
    // Frame destinations taking an elided temporary of a vector type.
    let mut vector_dsts: Vec<i64> = Vec::new();
    let mut escapes = Escapes::new(f);
    for blk in &f.blocks {
        for pc in blk.inst_range.clone() {
            let i = pc as usize;
            let Some(&Inst::Mcpy {
                dst,
                src,
                size,
                align,
                ..
            }) = f.insts.get(i)
            else {
                continue;
            };
            let Some((slot, 0)) = base_of(f, src) else {
                continue;
            };
            if taken.contains(&slot) || base_of(f, dst).is_some_and(|(d, _)| d == slot) {
                continue;
            }
            let start = blk.inst_range.start as usize;
            let Some(plan) = plan_one(f, &named, &users, slot, start, i) else {
                if let Some((call, renames, reads)) =
                    call_writer(f, &named, &users, slot, start, i, size)
                    && let Some((d, 0)) = base_of(f, dst)
                    && !taken.contains(&d)
                    && !retargets.iter().any(|&(_, t)| t == slot)
                    && slot_stays_put(f, d)
                    // `d`, ordinary storage, need not have the alignment an
                    // over-aligned temporary gives the result.
                    && !f.over_aligned.iter().any(|m| m.slot == slot)
                    && !escapes.reaches(f, d, call)
                    && (reads.is_empty() || sole_writer(f, d, i))
                    && reads.iter().all(|&at| !escapes.reaches(f, d, at))
                {
                    retargets.push((call, d));
                    renamed.extend(renames.iter().map(|&a| (a, d)));
                    elided.push((i, dst));
                    taken.insert(slot);
                    if f.vector_objects.contains(&slot) && cells(f, d) == cells(f, slot) {
                        vector_dsts.push(d);
                    }
                }
                continue;
            };
            if !covers(&plan.spans, size) {
                continue;
            }
            // A frame slot is aligned for each write of up to 8 bytes.
            let place = base_of(f, dst).map_or(align, |(_, off)| offset_align(8, off));
            if strict_align
                && !plan
                    .aligns
                    .iter()
                    .all(|&(at, a)| offset_align(place, at) >= a)
            {
                continue;
            }
            let d = dst as usize;
            if !(start..i).contains(&d) || plan.redirects.iter().all(|&(r, _)| r > d) {
                redirects.extend(plan.redirects.iter().map(|&(r, off)| (r, dst, off)));
            } else if matches!(f.insts[d], Inst::LocalAddr(_) | Inst::ImmData(_)) {
                named_at.extend(plan.roots.iter().map(|&a| (a, dst)));
            } else {
                continue;
            }
            elided.push((i, dst));
            taken.insert(slot);
            if let Some((d, 0)) = base_of(f, dst)
                && f.vector_objects.contains(&slot)
                && cells(f, d) == cells(f, slot)
            {
                vector_dsts.push(d);
            }
        }
    }
    if elided.is_empty() {
        return;
    }
    for d in vector_dsts {
        if !f.vector_objects.contains(&d) {
            f.vector_objects.push(d);
        }
    }
    for (call, d) in retargets {
        match &mut f.insts[call] {
            Inst::Call { call, .. }
            | Inst::CallIndirect { call, .. }
            | Inst::CallExt { call, .. } => {
                let CallOperands { ret_slot_local, .. } = &mut **call;
                *ret_slot_local = d
            }
            _ => unreachable!("only a call is retargeted"),
        }
    }
    for (a, d) in renamed {
        f.insts[a] = Inst::LocalAddr(d);
    }
    for (a, dst) in named_at {
        f.insts[a] = f.insts[dst as usize].clone();
        if let Some(&(_, sym)) = f.extern_imm_data_refs.iter().find(|&&(v, _)| v == dst) {
            f.extern_imm_data_refs.push((a as ValueId, sym));
            f.extern_imm_data_refs.as_mut_slice().sort_unstable();
        }
    }
    // Each redirected instruction is a writer whose address is the
    // temporary's base, or an add forming an interior address, which
    // takes the destination and the offset from the base.
    for (r, dst, off) in redirects {
        match &mut f.insts[r] {
            Inst::Store { addr, .. } | Inst::Mzero { dst: addr, .. } => *addr = dst,
            Inst::BinopI { lhs, rhs_imm, .. } => {
                *lhs = dst;
                *rhs_imm = off;
            }
            _ => unreachable!("only a write or its address is redirected"),
        }
    }
    // The copy's value is the destination address, which an assignment
    // expression may yield; a `Copy` of it keeps that and emits nothing
    // where nothing reads it.
    for (i, dst) in elided {
        f.insts[i] = Inst::Copy {
            value: dst,
            is_fp: false,
        };
    }
    // The temporary's address values have no readers left.
    drop_unread_addresses(f, |slot| taken.contains(&slot));
}

/// Drops the addresses of the slots `of` that nothing reads. They emit no
/// code either way, but the frame repack keeps a slot any instruction names.
fn drop_unread_addresses(f: &mut FunctionSsa, of: impl Fn(i64) -> bool) {
    let mut live = alloc::vec![false; f.insts.len()];
    for inst in &f.insts {
        inst.for_each_operand(|v| {
            if let Some(l) = live.get_mut(v as usize) {
                *l = true;
            }
        });
    }
    for blk in &f.blocks {
        let mut t = blk.terminator;
        t.for_each_operand_mut(|v| {
            if let Some(l) = live.get_mut(*v as usize) {
                *l = true;
            }
        });
    }
    for i in 0..f.insts.len() {
        if let Inst::LocalAddr(off) = f.insts[i]
            && of(off)
            && !live[i]
        {
            f.blank(i);
        }
    }
}

/// The call that writes the temporary at `slot` whole through its
/// result pointer, when nothing else names the slot but addresses the
/// copy at `mcpy` and plain loads read, or that an out-pointer call
/// passes first, the call sits in the copy's block, and the window from
/// the call to the copy holds no memory access. With it, the addresses
/// to rename and the positions of the loads among their readers. `None`
/// for a function calling a returns-twice function.
#[allow(clippy::type_complexity)]
fn call_writer(
    f: &FunctionSsa,
    named: &BTreeMap<i64, Vec<usize>>,
    users: &[Vec<usize>],
    slot: i64,
    start: usize,
    mcpy: usize,
    size: i64,
) -> Option<(usize, Vec<usize>, Vec<usize>)> {
    if f.has_returns_twice_call {
        return None;
    }
    let mut call = None;
    for &a in named.get(&slot)? {
        let (ret_agg, args) = match f.insts.get(a)? {
            Inst::LocalAddr(_) => continue,
            Inst::Call { call: cop, .. }
            | Inst::CallIndirect { call: cop, .. }
            | Inst::CallExt { call: cop, .. }
                if cop.ret_slot_local == slot && call.is_none() =>
            {
                (&cop.ret_agg, &cop.args)
            }
            _ => return None,
        };
        let whole = match ret_agg {
            Some(ai) => f.agg_descs.get(*ai as usize)?.size as i64,
            None => {
                let &(_, cells) = f.multi_cell_slots.iter().find(|&&(b, _)| b == slot)?;
                cells * 8
            }
        };
        if whole != size {
            return None;
        }
        call = Some((
            a,
            ret_agg.is_none().then(|| args.first().copied()).flatten(),
        ));
    }
    let (call, out_arg) = call?;
    let mut renames: Vec<usize> = Vec::new();
    let mut reads: Vec<usize> = Vec::new();
    for &a in &named[&slot] {
        if !matches!(f.insts.get(a), Some(Inst::LocalAddr(_))) {
            continue;
        }
        let mut renamed = false;
        for &u in &users[a] {
            match f.insts.get(u) {
                _ if u == mcpy => {}
                Some(Inst::Load {
                    addr,
                    volatile: false,
                    ..
                }) if *addr == a as ValueId => {
                    reads.push(u);
                    renamed = true;
                }
                // The out-pointer, and in no other argument position.
                Some(Inst::Call { call: cop, .. })
                | Some(Inst::CallIndirect { call: cop, .. })
                | Some(Inst::CallExt { call: cop, .. })
                    if u == call
                        && out_arg == Some(a as ValueId)
                        && cop.args.iter().filter(|&&x| x == a as ValueId).count() == 1 =>
                {
                    renamed = true;
                }
                _ => return None,
            }
        }
        if renamed {
            renames.push(a);
        }
    }
    if out_arg.is_some_and(|o| !renames.contains(&(o as usize))) {
        return None;
    }
    if call < start || call >= mcpy || reads.iter().any(|&u| u > call && u < mcpy) {
        return None;
    }
    let quiet = ((call + 1)..mcpy).all(|i| {
        matches!(
            f.insts.get(i),
            Some(
                Inst::Imm(_)
                    | Inst::Undef
                    | Inst::ImmData(_)
                    | Inst::ImmCode(_)
                    | Inst::ImmExtCode(_)
                    | Inst::BlockAddr(_)
                    | Inst::LocalAddr(_)
                    | Inst::Binop { .. }
                    | Inst::BinopI { .. }
                    | Inst::Neg(_)
                    | Inst::Extend { .. }
                    | Inst::Copy { .. }
                    | Inst::LifetimeEnd(_)
            )
        )
    });
    quiet.then_some((call, renames, reads))
}

/// Whether the copy at `mcpy` is the only instruction writing slot `d`:
/// no store, fill or copy through its addresses and no call result
/// lands there.
fn sole_writer(f: &FunctionSsa, d: i64, mcpy: usize) -> bool {
    let into = |v: ValueId| base_of(f, v).is_some_and(|(b, _)| b == d);
    f.insts.iter().enumerate().all(|(i, inst)| match inst {
        Inst::Store { addr, .. } | Inst::StoreIndexed { base: addr, .. } => !into(*addr),
        Inst::Mcpy { dst, .. } | Inst::Mzero { dst, .. } => i == mcpy || !into(*dst),
        Inst::StoreLocal { off, .. } => *off != d,
        Inst::Call { call, .. } | Inst::CallIndirect { call, .. } | Inst::CallExt { call, .. } => {
            let CallOperands { ret_slot_local, .. } = &**call;
            *ret_slot_local != d
        }
        _ => true,
    })
}

/// Whether slot `d` is ordinary frame storage a result pointer may name:
/// not a parameter's object or the indirect-result cell, which the
/// prologue fills, not over-aligned storage the emit places elsewhere,
/// and never accessed volatile.
fn slot_stays_put(f: &FunctionSsa, d: i64) -> bool {
    if d >= 0
        || d == f.indirect_result_slot
        || f.param_local_slots.contains(&d)
        || f.over_aligned.iter().any(|m| m.slot == d)
    {
        return false;
    }
    !f.insts.iter().any(|i| match i {
        Inst::LoadLocal { off, volatile, .. } | Inst::StoreLocal { off, volatile, .. } => {
            *off == d && *volatile
        }
        Inst::AllocaInit(off) => *off == d,
        Inst::Load {
            addr,
            volatile: true,
            ..
        }
        | Inst::Store {
            addr,
            volatile: true,
            ..
        } => base_of(f, *addr).is_some_and(|(b, _)| b == d),
        _ => false,
    })
}

/// Where the address of a frame slot escapes: a use of a value naming the
/// slot other than as the address of an access or a copy, or as the base
/// of an address formed from it. Computed per slot on demand.
struct Escapes {
    block_of: Vec<BlockId>,
    succ: alloc::sync::Arc<crate::badc_codegen::ssa::mem2reg::SuccGraph>,
    done: BTreeMap<i64, Escape>,
}

/// One slot's escapes: the positions in each block, and the blocks some
/// path from an escape enters.
struct Escape {
    at: BTreeMap<BlockId, Vec<usize>>,
    entered: Vec<bool>,
}

impl Escapes {
    fn new(f: &FunctionSsa) -> Self {
        let mut block_of = alloc::vec![BlockId::MAX; f.insts.len()];
        for (b, blk) in f.blocks.iter().enumerate() {
            for v in blk.inst_range.clone() {
                block_of[v as usize] = b as BlockId;
            }
        }
        Self {
            block_of,
            succ: crate::badc_codegen::ssa::mem2reg::SuccGraph::current(f),
            done: BTreeMap::new(),
        }
    }

    /// Whether an escape of slot `d` can execute before the instruction
    /// at `at`: earlier in its block, the instruction itself, or in a
    /// block from which a path enters `at`'s block.
    fn reaches(&mut self, f: &FunctionSsa, d: i64, at: usize) -> bool {
        if !self.done.contains_key(&d) {
            let e = self.scan(f, d);
            self.done.insert(d, e);
        }
        let e = &self.done[&d];
        let b = self.block_of[at];
        e.entered[b as usize] || e.at.get(&b).is_some_and(|pos| pos.iter().any(|&u| u <= at))
    }

    fn scan(&self, f: &FunctionSsa, d: i64) -> Escape {
        let n = f.insts.len();
        // Values naming the slot: its base and the constant offsets off it.
        let mut names = alloc::vec![false; n];
        let mut changed = true;
        while changed {
            changed = false;
            for (v, inst) in f.insts.iter().enumerate() {
                let is = match inst {
                    Inst::LocalAddr(off) => *off == d,
                    Inst::BinopI {
                        op: BinOp::Add | BinOp::Sub,
                        lhs,
                        ..
                    } => names.get(*lhs as usize).copied().unwrap_or(false),
                    _ => false,
                };
                if is && !names[v] {
                    names[v] = true;
                    changed = true;
                }
            }
        }
        let named = |v: ValueId| v != NO_VALUE && names.get(v as usize).copied().unwrap_or(false);
        let mut at: BTreeMap<BlockId, Vec<usize>> = BTreeMap::new();
        for (u, inst) in f.insts.iter().enumerate() {
            let b = self.block_of[u];
            if b == BlockId::MAX {
                continue;
            }
            let escapes = match inst {
                Inst::Load { .. } | Inst::LoadIndexed { .. } | Inst::BinopI { .. } => false,
                Inst::Store { value, .. } => named(*value),
                Inst::StoreIndexed { index, value, .. } => named(*index) || named(*value),
                Inst::Mcpy { .. } | Inst::Mzero { .. } => false,
                _ => {
                    let mut any = false;
                    inst.for_each_operand(|o| any |= named(o));
                    any
                }
            };
            if escapes {
                at.entry(b).or_default().push(u);
            }
        }
        for (b, blk) in f.blocks.iter().enumerate() {
            let mut any = false;
            blk.terminator.for_each_operand(|o| any |= named(o));
            if any {
                at.entry(b as BlockId)
                    .or_default()
                    .push(blk.inst_range.end as usize);
            }
        }
        // Blocks entered by a path from an escape, over one edge or more.
        let mut entered = alloc::vec![false; f.blocks.len()];
        let mut work: Vec<BlockId> = at.keys().copied().collect();
        while let Some(b) = work.pop() {
            for &s in self.succ.of(b) {
                if !entered[s as usize] {
                    entered[s as usize] = true;
                    work.push(s);
                }
            }
        }
        Escape { at, entered }
    }
}

/// What one elision changes: the instructions whose address operand
/// becomes the destination's, with the offset from the destination they
/// address; the temporary's bases its writes reach; and the byte spans
/// the writes cover.
struct Plan {
    redirects: Vec<(usize, i64)>,
    roots: Vec<usize>,
    spans: Vec<(i64, i64)>,
    /// The offset of each write and the alignment that it needs.
    aligns: Vec<(i64, u32)>,
}

/// Whether `spans` cover `[0, size)` with nothing outside it. A byte
/// left unwritten would reach the destination holding what it held.
fn covers(spans: &[(i64, i64)], size: i64) -> bool {
    let mut spans = spans.to_vec();
    spans.sort_unstable();
    let mut at = 0i64;
    for (lo, w) in spans {
        if lo < 0 || lo + w > size || lo > at {
            return false;
        }
        at = at.max(lo + w);
    }
    at >= size
}

/// The plan for the copy at `mcpy`, when the temporary at `slot`
/// qualifies: its address reaches nothing but the writes it owns and
/// that copy, every write is in `[start, mcpy)`, and nothing else in the
/// window from the first write touches memory or calls.
fn plan_one(
    f: &FunctionSsa,
    named: &BTreeMap<i64, Vec<usize>>,
    users: &[Vec<usize>],
    slot: i64,
    start: usize,
    mcpy: usize,
) -> Option<Plan> {
    // Every value that names the temporary: its base address and the
    // constant adds off it.
    let mut addrs: BTreeMap<usize, i64> = BTreeMap::new();
    for &a in named.get(&slot)? {
        if !matches!(f.insts.get(a), Some(Inst::LocalAddr(_))) || a < start || a > mcpy {
            return None;
        }
        addrs.insert(a, 0);
    }
    for i in start..mcpy {
        if let Some(Inst::BinopI {
            op: BinOp::Add,
            lhs,
            rhs_imm,
        }) = f.insts.get(i)
            && let Some(&off) = addrs.get(&(*lhs as usize))
        {
            addrs.insert(i, off.wrapping_add(*rhs_imm));
        }
    }
    let mut redirects: Vec<(usize, i64)> = Vec::new();
    let mut roots: Vec<usize> = Vec::new();
    let mut spans: Vec<(i64, i64)> = Vec::new();
    let mut aligns: Vec<(i64, u32)> = Vec::new();
    let mut writes: Vec<usize> = Vec::new();
    for (&a, &off) in &addrs {
        let mut reached = false;
        for &u in &users[a] {
            if u == mcpy {
                continue;
            }
            match f.insts.get(u) {
                Some(Inst::Store {
                    addr,
                    disp,
                    kind,
                    volatile: false,
                    align,
                    ..
                }) if *addr == a as ValueId => {
                    let width = i64::from(kind.object_bytes());
                    let at = accessed(off, (*disp).into(), width)?.start;
                    spans.push((at, width));
                    aligns.push((
                        at,
                        if *align == 0 {
                            width as u32
                        } else {
                            u32::from(*align)
                        },
                    ));
                    writes.push(u);
                    reached = true;
                }
                Some(Inst::Mzero {
                    dst, size, align, ..
                }) if *dst == a as ValueId => {
                    let at = accessed(off, 0, *size)?.start;
                    spans.push((at, *size));
                    aligns.push((at, (*align).min(8)));
                    writes.push(u);
                    reached = true;
                }
                // An interior address formed from this one; it is in
                // `addrs` and answers for its own users.
                _ if addrs.contains_key(&u) => reached = true,
                // An address the walker formed and nothing reads.
                Some(inst) if f.is_pure(inst) && users[u].is_empty() => {}
                _ => return None,
            }
        }
        // An interior address takes the destination at its offset from
        // the base, also when formed from another interior address.
        if reached && off != 0 {
            redirects.push((a, off));
        }
        if reached && matches!(f.insts.get(a), Some(Inst::LocalAddr(_))) {
            roots.push(a);
        }
    }
    // A write through the base address takes the destination directly.
    for &w in &writes {
        let base = match f.insts.get(w) {
            Some(Inst::Store { addr, .. }) | Some(Inst::Mzero { dst: addr, .. }) => *addr as usize,
            _ => return None,
        };
        if addrs.get(&base) == Some(&0) {
            redirects.push((w, 0));
        }
    }
    if writes.is_empty() {
        return None;
    }
    writes.sort_unstable();
    let first = *writes.first()?;
    if *writes.last()? >= mcpy {
        return None;
    }
    // Between the first write and the copy only the writes themselves,
    // the addresses they take and values computed without reading
    // memory may stand.
    for i in first..mcpy {
        if writes.contains(&i) || addrs.contains_key(&i) {
            continue;
        }
        match f.insts.get(i) {
            Some(
                Inst::Imm(_)
                | Inst::Undef
                | Inst::ImmData(_)
                | Inst::ImmCode(_)
                | Inst::ImmExtCode(_)
                | Inst::BlockAddr(_)
                | Inst::TlsAddr(_)
                | Inst::LocalAddr(_)
                | Inst::Binop { .. }
                | Inst::BinopI { .. }
                | Inst::Neg(_)
                | Inst::Fneg(_)
                | Inst::Fma { .. }
                | Inst::MulAdd { .. }
                | Inst::ShiftOp { .. }
                | Inst::BitField { .. }
                | Inst::Udiv128 { .. }
                | Inst::Extend { .. }
                | Inst::Bswap { .. }
                | Inst::BitCount { .. }
                | Inst::Copy { .. }
                | Inst::FpCast { .. }
                | Inst::ParamRef { .. }
                | Inst::LifetimeEnd(_),
            ) => {}
            // An address into anything else may reach the destination.
            _ => return None,
        }
    }
    redirects.sort_unstable();
    redirects.dedup();
    Some(Plan {
        redirects,
        roots,
        spans,
        aligns,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::{Block, FunctionSsa, Inst, StoreKind, Terminator};

    /// The instruction sequence as text, so a decline is compared
    /// without `Inst` needing an equality of its own.
    fn shape(f: &FunctionSsa) -> alloc::vec::Vec<alloc::string::String> {
        f.insts.iter().map(|i| alloc::format!("{i:?}")).collect()
    }

    fn one_block(insts: Vec<Inst>, locals: i64, groups: Vec<(i64, i64)>) -> FunctionSsa {
        let n = insts.len() as u32;
        FunctionSsa {
            locals,
            synthetic_base: 1,
            multi_cell_slots: groups,
            inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); n as usize],
            f32_values: alloc::vec![false; n as usize].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n,
                terminator: Terminator::Return(None),
            }]
            .into(),
            insts: insts.into(),
            ..Default::default()
        }
    }

    /// v0 is the destination address; the temporary at -2 is filled by
    /// two stores and copied whole, so both stores take the destination
    /// and the copy goes.
    fn built_and_copied() -> FunctionSsa {
        one_block(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: crate::badc_codegen::ir::LoadKind::I64
                },
                Inst::Imm(7),
                Inst::LocalAddr(-2),
                Inst::Store {
                    addr: 2,
                    disp: 0,
                    value: 1,
                    kind: StoreKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
                Inst::LocalAddr(-2),
                Inst::Store {
                    addr: 4,
                    disp: 8,
                    value: 1,
                    kind: StoreKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
                Inst::Mcpy {
                    dst: 0,
                    src: 2,
                    size: 16,
                    align: 8,
                },
            ],
            2,
            alloc::vec![(-2, 2)],
        )
    }

    #[test]
    fn a_temporary_written_before_its_copy_is_built_in_place() {
        let mut f = built_and_copied();
        run_one(&mut f, false);
        assert!(matches!(
            f.insts[3],
            Inst::Store {
                addr: 0,
                disp: 0,
                ..
            }
        ));
        assert!(matches!(
            f.insts[5],
            Inst::Store {
                addr: 0,
                disp: 8,
                ..
            }
        ));
        assert!(matches!(f.insts[6], Inst::Copy { value: 0, .. }));
    }

    /// Under `-mstrict-align` a write keeps its width only where the destination, as aligned
    /// as the copy says, has room for it.
    #[test]
    fn a_destination_of_a_lower_alignment_keeps_the_temporary() {
        for (align, kept) in [(8, false), (4, true), (1, true)] {
            for strict_align in [false, true] {
                let mut f = built_and_copied();
                let Inst::Mcpy { align: a, .. } = &mut f.insts[6] else {
                    unreachable!("the copy");
                };
                *a = align;
                run_one(&mut f, strict_align);
                let copies = matches!(f.insts[6], Inst::Mcpy { .. });
                assert_eq!(copies, kept && strict_align, "{align} {strict_align}");
            }
        }
    }

    /// A load in the window may read the destination, which the moved
    /// stores would have overwritten.
    #[test]
    fn a_load_between_the_writes_and_the_copy_declines() {
        let mut f = built_and_copied();
        f.insts.insert(
            5,
            Inst::Load {
                addr: 0,
                disp: 0,
                kind: crate::badc_codegen::ir::LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            },
        );
        for inst in f.insts.iter_mut().skip(6) {
            inst.for_each_operand_mut(|v| {
                if *v >= 5 {
                    *v += 1;
                }
            });
        }
        f.blocks[0].inst_range = 0..f.insts.len() as u32;
        f.inst_src.push(crate::badc_codegen::ir::InstSrc::default());
        f.f32_values.push(false);
        let before = shape(&f);
        run_one(&mut f, false);
        assert_eq!(shape(&f), before, "the load bars the rewrite");
    }

    /// A copy narrower than the temporary would leave bytes of it
    /// unwritten at the destination.
    #[test]
    fn a_partial_copy_declines() {
        let mut f = built_and_copied();
        let Inst::Mcpy { size, .. } = &mut f.insts[6] else {
            unreachable!()
        };
        *size = 8;
        let before = shape(&f);
        run_one(&mut f, false);
        assert_eq!(shape(&f), before);
    }

    /// An address of the temporary that reaches anything but its own
    /// writes and the copy bars the rewrite.
    #[test]
    fn an_escaping_temporary_declines() {
        let mut f = built_and_copied();
        f.insts.push(Inst::Store {
            addr: 0,
            disp: 0,
            value: 2,
            kind: StoreKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        });
        f.blocks[0].inst_range = 0..f.insts.len() as u32;
        f.inst_src.push(crate::badc_codegen::ir::InstSrc::default());
        f.f32_values.push(false);
        let before = shape(&f);
        run_one(&mut f, false);
        assert_eq!(shape(&f), before);
    }

    /// The walker's SSA of `name` in `src` for AArch64, where a 32-byte
    /// result takes the x8 pointer the call's `ret_slot_local` names.
    fn walked(src: &str, name: &str) -> FunctionSsa {
        let target = crate::Target::LinuxAarch64;
        let program = crate::Compiler::with_target(
            alloc::format!("{src} int main(void){{ return 0; }}"),
            target,
        )
        .compile()
        .expect("compile");
        crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
            .expect("ssa")
            .into_iter()
            .find(|f| f.name == name)
            .expect("the function")
    }

    /// A copy out of an object that nothing writes goes, and so do those that
    /// would copy its bytes on. One whose source is written stays: on a path
    /// that a loop or an arm takes, in a part, by a callee, or by the prologue.
    #[test]
    fn a_copy_of_an_object_without_a_value_goes() {
        let src = "struct S { long at[8]; };
            struct S get(int k);
            void use(struct S *p);
            void never(void) { struct S a, b; b = a; use(&b); }
            void chain(void) { struct S a, b, c; b = a; c = b; b = c; use(&b); }
            void member(long i) { struct { struct S s[3]; } a; struct S b; b = a.s[1]; use(&b); }
            void through(struct S *p) { struct S a; *p = a; }
            void around(int n) {
                struct S a, b;
                for (int i = 0; i < n; i++) { if (i) { b = a; use(&b); } a.at[i & 7] = i; }
            }
            void arm(int n) { struct S a, b; if (n) a = *(struct S *)(long)n; b = a; use(&b); }
            void element(int i) { struct S a, b; a.at[i & 7] = i; b = a; use(&b); }
            void escaped(void) { struct S a, b; use(&a); b = a; use(&b); }
            void later(struct S **p) { struct S a, b; *p = &a; use(0); b = a; use(&b); }
            void onward(int k) { struct S a, b, c; a = get(k); a.at[k & 7]++; b = a; c = b; use(&c); }
            void parameter(struct S a) { struct S b; b = a; use(&b); }
            void before(void) { struct S a, b; b = a; a.at[0] = 1; use(&a); use(&b); }
            void each(int n) {
                for (int i = 0; i < n; i++) { struct S a, b; b = a; a.at[i & 7] = i; use(&a); use(&b); }
            }\n";
        let copies = |f: &FunctionSsa| {
            let is_copy = |i: &&Inst| matches!(i, Inst::Mcpy { .. });
            f.insts.iter().filter(is_copy).count()
        };
        for (name, dropped) in [
            ("never", 1),
            ("before", 1),
            ("each", 0),
            ("chain", 3),
            ("member", 1),
            ("through", 1),
            ("around", 0),
            ("arm", 0),
            ("element", 0),
            ("escaped", 0),
            ("later", 0),
            ("onward", 0),
            ("parameter", 0),
        ] {
            let mut f = walked(src, name);
            let before = copies(&f);
            assert_ne!(before, 0, "{name}: {:?}", shape(&f));
            drop_void_copies(&mut f);
            assert_eq!(before - copies(&f), dropped, "{name}: {:?}", shape(&f));
        }
    }

    /// The marker of the end of a lifetime is no write, and the pass does not take
    /// from it that the object has no value behind it.
    #[test]
    fn an_end_marker_decides_nothing_about_a_copy_behind_it() {
        let store = Inst::StoreLocal {
            off: -4,
            disp: 0,
            value: 0,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        };
        for (write, stays) in [(store, true), (Inst::Imm(1), false)] {
            let copy = Inst::Mcpy {
                dst: 0,
                src: 1,
                size: 16,
                align: 8,
            };
            let mut f = one_block(
                alloc::vec![
                    Inst::ImmData(0),
                    Inst::LocalAddr(-4),
                    write,
                    Inst::LifetimeEnd(-4),
                    copy
                ],
                4,
                alloc::vec![(-4, 2)],
            );
            drop_void_copies(&mut f);
            assert_eq!(matches!(f.insts[4], Inst::Mcpy { .. }), stays);
        }
    }

    /// Any cell of an object names it, and a copy that reads past its cells stays.
    #[test]
    fn a_copy_outside_the_cells_of_its_source_stays() {
        for (slot, size, stays) in [(-4, 16, false), (-3, 8, false), (-4, 24, true)] {
            let copy = Inst::Mcpy {
                dst: 0,
                src: 1,
                size,
                align: 8,
            };
            let mut f = one_block(
                alloc::vec![Inst::ImmData(0), Inst::LocalAddr(slot), copy],
                4,
                alloc::vec![(-4, 2)],
            );
            drop_void_copies(&mut f);
            assert_eq!(
                matches!(f.insts[2], Inst::Mcpy { .. }),
                stays,
                "{slot} {size}"
            );
        }
    }

    /// Per call returning an aggregate, in tape order: whether it now
    /// writes the slot its copy used to fill.
    fn in_place(src: &str, name: &str) -> Vec<bool> {
        let mut f = walked(src, name);
        let mut dests: Vec<(usize, i64)> = Vec::new();
        for (i, inst) in f.insts.iter().enumerate() {
            let Inst::Call { call, .. } = inst else {
                continue;
            };
            if call.ret_agg.is_none() {
                continue;
            }
            let ret_slot_local = &call.ret_slot_local;
            let dst = f.insts.iter().find_map(|m| match m {
                Inst::Mcpy { dst, src, .. } if base_of(&f, *src) == Some((*ret_slot_local, 0)) => {
                    base_of(&f, *dst).map(|(d, _)| d)
                }
                _ => None,
            });
            dests.push((i, dst.unwrap_or(0)));
        }
        run_one(&mut f, false);
        dests
            .into_iter()
            .map(
                |(i, d)| matches!(&f.insts[i], Inst::Call { call, .. } if call.ret_slot_local == d),
            )
            .collect()
    }

    const DECLS: &str = "struct S { long a, b, c, d; };\n\
        struct S make(long);\n\
        struct S take(struct S *);\n\
        long use(struct S *);\n\
        struct S *gp;\n";

    /// A fresh object and a local whose address escapes only after the
    /// call take the result pointer; an escape the call can see -- a
    /// global holding the address, the call's own argument, the address
    /// published around a loop -- keeps the temporary.
    #[test]
    fn a_result_pointer_names_a_destination_the_callee_cannot_reach() {
        let case = |body: &str, name: &str| in_place(&alloc::format!("{DECLS}{body}"), name);
        assert_eq!(
            case(
                "long f(void) { struct S s = make(1); return use(&s); }",
                "f"
            ),
            [true]
        );
        assert_eq!(
            case(
                "long f(void) { struct S s; s = make(1); return use(&s); }",
                "f"
            ),
            [true]
        );
        assert_eq!(
            case(
                "long f(void) { struct S s = make(1); gp = &s; s = make(2); return s.a; }",
                "f"
            ),
            [true, false]
        );
        assert_eq!(
            case(
                "long f(void) { struct S s = make(1); s = take(&s); return s.a; }",
                "f"
            ),
            [true, false]
        );
        assert_eq!(
            case(
                "long f(int n) { struct S s = make(0); long t = 0;\n\
                 while (n--) { s = make(n); t += use(&s); } return t; }",
                "f"
            ),
            [true, false]
        );
    }

    /// A result aligned above the frame slot keeps its temporary when the
    /// destination is ordinary storage, a packed struct's member, which the
    /// same copy of a slot-aligned result does not.
    #[test]
    fn an_over_aligned_result_keeps_its_temporary() {
        let case = |align: &str| {
            let src = alloc::format!(
                "struct A {{ {align} long a, b, c, d; }};\n\
                 struct A make(long);\n\
                 struct __attribute__((packed)) P {{ struct A m; char c; }};\n\
                 long f(void) {{ struct P p; p.c = 2; p.m = make(1); return p.m.a + p.c; }}"
            );
            in_place(&src, "f")
        };
        assert_eq!(case(""), [true]);
        assert_eq!(case("_Alignas(16)"), [false]);
    }

    /// A function calling a returns-twice function keeps its copies: a
    /// `longjmp` out of the callee would leave the destination partly
    /// written.
    #[test]
    fn a_returns_twice_caller_keeps_the_temporary() {
        let src = alloc::format!(
            "{DECLS}int setjmp(long *); long buf[32];\n\
             long f(void) {{ struct S s; if (setjmp(buf)) return 0; s = make(1); return use(&s); }}"
        );
        assert_eq!(in_place(&src, "f"), [false]);
    }

    /// Whether every operand of a one-block function precedes its use.
    fn defs_precede_uses(f: &FunctionSsa) -> bool {
        f.insts.iter().enumerate().all(|(i, inst)| {
            let mut ok = true;
            inst.for_each_operand(|v| ok &= (v as usize) < i);
            ok
        })
    }

    /// `T t = {0}; g = t;`: the base v1 is filled before v3, the destination, is set.
    fn filled_then_copied(dst: Inst) -> FunctionSsa {
        one_block(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: crate::badc_codegen::ir::LoadKind::I64
                },
                Inst::LocalAddr(-2),
                Inst::Mzero {
                    dst: 1,
                    size: 16,
                    align: 8,
                },
                dst,
                Inst::LocalAddr(-2),
                Inst::Mcpy {
                    dst: 3,
                    src: 4,
                    size: 16,
                    align: 8,
                },
            ],
            2,
            alloc::vec![(-2, 2)],
        )
    }

    /// An object's address set after the writes replaces the base, with its symbol.
    #[test]
    fn a_destination_set_after_the_writes_is_named_at_the_base() {
        let mut f = filled_then_copied(Inst::ImmData(40));
        f.extern_imm_data_refs = alloc::vec![(3, 5)].into();
        run_one(&mut f, false);
        assert!(matches!(f.insts[1], Inst::ImmData(40)), "{:?}", shape(&f));
        assert!(matches!(f.insts[2], Inst::Mzero { dst: 1, .. }));
        assert!(matches!(f.insts[5], Inst::Copy { value: 3, .. }));
        assert_eq!(f.extern_imm_data_refs, [(1, 5), (3, 5)]);
        assert!(defs_precede_uses(&f), "{:?}", shape(&f));
    }

    /// `T t = {0}; T u = t;`: the declared object's address, set after the
    /// writes, reads no memory and replaces the base.
    #[test]
    fn a_local_destination_set_after_the_writes_is_named_at_the_base() {
        let mut f = filled_then_copied(Inst::LocalAddr(-4));
        f.locals = 4;
        f.multi_cell_slots.push((-4, 2));
        run_one(&mut f, false);
        assert!(matches!(f.insts[1], Inst::LocalAddr(-4)), "{:?}", shape(&f));
        assert!(matches!(f.insts[2], Inst::Mzero { dst: 1, .. }));
        assert!(matches!(f.insts[5], Inst::Copy { value: 3, .. }));
        assert!(defs_precede_uses(&f), "{:?}", shape(&f));
    }

    /// An address computed after the writes has no earlier value; the copy stays.
    #[test]
    fn a_destination_computed_after_the_writes_declines() {
        let mut f = filled_then_copied(Inst::BinopI {
            op: BinOp::Add,
            lhs: 0,
            rhs_imm: 8,
        });
        let before = shape(&f);
        run_one(&mut f, false);
        assert_eq!(shape(&f), before);
    }

    /// `q = &t.m; q->x = 7;` stores at `dst + 12`: an address formed from an
    /// interior address keeps the offset from the base.
    #[test]
    fn an_address_formed_from_an_interior_address_keeps_its_offset() {
        let mut f = one_block(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: crate::badc_codegen::ir::LoadKind::I64
                },
                Inst::Imm(7),
                Inst::LocalAddr(-2),
                Inst::Mzero {
                    dst: 2,
                    size: 16,
                    align: 8,
                },
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: 2,
                    rhs_imm: 8,
                },
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: 4,
                    rhs_imm: 4,
                },
                Inst::Store {
                    addr: 5,
                    disp: 0,
                    value: 1,
                    kind: StoreKind::I32,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
                Inst::LocalAddr(-2),
                Inst::Mcpy {
                    dst: 0,
                    src: 7,
                    size: 16,
                    align: 8,
                },
            ],
            2,
            alloc::vec![(-2, 2)],
        );
        run_one(&mut f, false);
        assert!(matches!(f.insts[3], Inst::Mzero { dst: 0, .. }));
        assert!(matches!(
            f.insts[4],
            Inst::BinopI {
                lhs: 0,
                rhs_imm: 8,
                ..
            }
        ));
        assert!(matches!(
            f.insts[5],
            Inst::BinopI {
                lhs: 0,
                rhs_imm: 12,
                ..
            }
        ));
        assert!(matches!(f.insts[8], Inst::Copy { value: 0, .. }));
    }

    /// A declared object copied to an object after its initializer, as mem2reg
    /// leaves it: the copy goes and every operand precedes its use.
    #[test]
    fn a_declared_object_copied_to_an_object_is_built_in_place() {
        let src = "struct T { long a, b, c, d; } g;\n\
            void to_global(long v) { struct T t[1] = {{ 0, v }}; g = t[0]; }\n";
        let mut f = walked(src, "to_global");
        crate::badc_codegen::ssa::mem2reg::run(&mut f);
        run_one(&mut f, false);
        assert!(
            !f.insts.iter().any(|i| matches!(i, Inst::Mcpy { .. })),
            "{:?}",
            shape(&f)
        );
        for blk in &f.blocks {
            for pc in blk.inst_range.clone() {
                f.insts[pc as usize].for_each_operand(|v| {
                    assert!(
                        !blk.inst_range.contains(&v) || v < pc,
                        "v{pc} reads v{v} before it is set: {:?}",
                        shape(&f)
                    );
                });
            }
        }
    }

    /// A frame destination named after an interior address is formed replaces
    /// the base, so the add reads a value set before it.
    #[test]
    fn a_frame_destination_named_after_an_interior_address_takes_the_base() {
        let mut f = one_block(
            alloc::vec![
                Inst::LocalAddr(-2),
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: 0,
                    rhs_imm: 8,
                },
                Inst::LocalAddr(-4),
                Inst::Imm(7),
                Inst::Store {
                    addr: 1,
                    disp: 0,
                    value: 3,
                    kind: StoreKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
                Inst::Store {
                    addr: 0,
                    disp: 0,
                    value: 3,
                    kind: StoreKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
                Inst::LocalAddr(-2),
                Inst::Mcpy {
                    dst: 2,
                    src: 6,
                    size: 16,
                    align: 8,
                },
            ],
            4,
            alloc::vec![(-2, 2), (-4, 2)],
        );
        run_one(&mut f, false);
        assert!(matches!(f.insts[0], Inst::LocalAddr(-4)), "{:?}", shape(&f));
        assert!(matches!(
            f.insts[1],
            Inst::BinopI {
                lhs: 0,
                rhs_imm: 8,
                ..
            }
        ));
        assert!(matches!(f.insts[7], Inst::Copy { value: 2, .. }));
        assert!(defs_precede_uses(&f), "{:?}", shape(&f));
    }
}
