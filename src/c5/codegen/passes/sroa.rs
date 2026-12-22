//! Scalar promotion of an address-taken automatic aggregate (SROA).
//!
//! Runs under `-O` after the inliner and the post-inline mem2reg. An
//! aggregate whose base address is taken (`Inst::LocalAddr`) is an
//! unanalysable pin to mem2reg, so it stays memory-resident and no fact
//! about a member survives a store that may alias it. This pass rewrites
//! every access through that address to a per-field frame slot and
//! re-runs mem2reg, which lifts the now address-free slots to SSA values
//! (with phis across any surrounding loop) that the constant folder, the
//! branch folder, and the range analysis can read.
//!
//! Admission: an object is split only when every value resolving to an
//! address inside it -- a `LocalAddr` of its base plus constant `Add` /
//! `Sub` -- is used exclusively as
//!
//!   * the address of a non-volatile `Load` / `Store` at most a machine
//!     word wide whose byte range lies inside the object, or
//!   * the address of a non-volatile `Load` whose value nothing reads,
//!     which goes with the object, or
//!   * the destination of an `Mcpy` starting at the object's first byte
//!     (a template initializer or a whole-object assignment), or
//!   * the source of an `Mcpy` whose span lies inside the object and
//!     whose destination is no candidate that splits or one naming the
//!     same fields in the span, or both ends of one onto the same bytes,
//!
//! and the accessed ranges partition the object: two accesses are the
//! same `(offset, width)` field or disjoint, so no field's storage is
//! observed at a second width. Every other use -- a stored pointer, a
//! comparison, a runtime index, a terminator operand, an atomic or
//! segment-relative access -- can reach the object through a pointer
//! this pass does not track, and declines it.
//!
//! A copy out of a split object stores each field in its span, bytes a block
//! write defined included, through its destination, or into the field's slot
//! when the destination splits too; an object holding an array, or of more
//! cells than the usable GPR file, keeps its block copies.
//!
//! An aggregate passed by value is read whole by the call's ABI transfer.
//! The call reads a copy made just ahead of it in a temporary of its own,
//! so the object reaches it only through a copy out; an object left whole
//! passes itself again and the temporary goes.
//!
//! A fixed argument of a same-unit call is admitted on what the callee
//! does with it ([`param_footprints`]): the object stays where it is,
//! keeping its storage and its base address for the callee to read, and
//! gives up the fields no callee writes. A field some callee reads keeps
//! its stored bytes up to date -- its store writes both the object and
//! the field's slot -- so the promoted value and the memory the call
//! sees never disagree; that costs a store per store, so such a field
//! moves only where its reads outnumber its writes. A parameter with no
//! footprint declines the object as any untracked use does.
//!
//! The object's storage must also be named by nothing but those address
//! expressions. A slot the emit or the callee ABI writes without an
//! instruction operand -- a by-value aggregate parameter's prologue
//! copy, the indirect-result address, an alloca base, the caller-side
//! temporary an aggregate return materializes into -- has no store in
//! the tape to redirect, and a slot a direct `LoadLocal` / `StoreLocal`
//! names is read or written under a second name that the redirect would
//! not follow. Both are excluded up front. An over-aligned object (C11
//! 6.7.5) splits like any other: a field is at most a machine word wide,
//! so a plain slot holds it, and a fully split object gives up its region
//! record.
//!
//! A field takes the object's own cell when every field starts on a
//! distinct 8-byte boundary -- what a fully unrolled constant-index
//! array produces -- and a fresh single-cell slot otherwise, since a
//! member's byte offset need not be a multiple of the slot pitch. Either
//! way the base address dies and the frame compaction reclaims what is
//! left unreferenced.

use crate::c5::ir::CallOperands;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use crate::c5::codegen::ssa::operands::for_each_operand;
use crate::c5::codegen::ssa::tape::{self, At, Insertion};
use crate::c5::ir::{BinOp, FunctionSsa, Inst, LoadKind, NO_VALUE, StoreKind, ValueId};

/// Byte ranges, relative to the object a pointer parameter points at,
/// that a body reads and writes through it. A parameter absent from
/// [`FootprintMap`] is opaque: its pointer reaches a use this analysis
/// does not model, so the callee may read, write, or retain the object
/// anywhere.
#[derive(Default, Clone)]
pub(crate) struct ParamFootprint {
    reads: Vec<(i64, i64)>,
    writes: Vec<(i64, i64)>,
}

/// Footprints by `(callee entry pc, parameter index)`.
pub(crate) type FootprintMap = BTreeMap<(usize, usize), ParamFootprint>;

/// Ranges one parameter's footprint may carry before it is treated as
/// opaque. Bounds both the analysis's memory and the intersection tests
/// the split admission runs per field.
const MAX_FOOTPRINT_RANGES: usize = 32;

/// Rounds the forwarding fixpoint may take. The lattice only grows
/// (ranges are added, then the footprint goes opaque), so this bounds a
/// call chain's depth rather than the iteration; a module that has not
/// converged by then is treated as opaque throughout.
const FOOTPRINT_ROUNDS: usize = 32;

/// What every function does with the pointer value of each of its
/// parameters, for [`run`]'s split admission: an object whose address a
/// call takes can still give up the fields that call cannot reach.
///
/// A parameter is listed only when every use of its value is an access
/// at a constant offset -- the address expressions [`resolve_base`]
/// tracks -- or a fixed argument of another same-unit call, whose
/// footprint it inherits. Any other use, a variadic body, a naked body
/// (whose asm reads the arguments where the convention left them), a
/// body that keeps a parameter in a frame cell (where the value reaches
/// its uses through memory this walk does not follow), and an aggregate
/// parameter, read through its frame object or as register parts, leave
/// the parameter out of the map.
/// A caller parameter inheriting a callee parameter's footprint,
/// shifted by the offset the argument carries.
type InheritEdge = ((usize, usize), (usize, usize), i64);

pub(crate) fn param_footprints(funcs: &[FunctionSsa]) -> FootprintMap {
    let per_func = crate::c5::codegen::ssa::parallel::map_slice_weighted(
        funcs,
        |f| f.insts.len(),
        |func| {
            if func.n_params == 0 || func.is_variadic || func.is_naked {
                return (Vec::new(), Vec::new());
            }
            let n = func.insts.len();
            let mut state: Vec<u8> = alloc::vec![0u8; n];
            let mut resolved: Vec<Option<(i64, i64)>> = alloc::vec![None; n];
            for v in 0..n {
                resolve_base(&func.insts, v as ValueId, &mut state, &mut resolved, true);
            }
            let np = func.n_params;
            let mut fps: Vec<Option<ParamFootprint>> =
                alloc::vec![Some(ParamFootprint::default()); np];
            for (fp, agg) in fps.iter_mut().zip(&func.param_aggs) {
                if agg.is_some() {
                    *fp = None;
                }
            }
            let mut used: Vec<bool> = alloc::vec![false; n];
            let mark = |v: ValueId, used: &mut Vec<bool>| {
                if let Some(u) = used.get_mut(v as usize) {
                    *u = true;
                }
            };
            for inst in &func.insts {
                for_each_operand(inst, |v| mark(v, &mut used));
            }
            for block in &func.blocks {
                let mut term = block.terminator;
                term.for_each_operand_mut(|v| mark(*v, &mut used));
            }
            for (i, inst) in func.insts.iter().enumerate() {
                let cell = match inst {
                    Inst::LocalAddr(s) => *s,
                    Inst::LoadLocal { off, volatile, .. } if used[i] || *volatile => *off,
                    _ => continue,
                };
                if cell >= 2
                    && let Some(slot) = fps.get_mut((cell - 2) as usize)
                {
                    *slot = None;
                }
            }
            let at = |v: ValueId| -> Option<(i64, i64)> {
                resolved
                    .get(v as usize)
                    .copied()
                    .flatten()
                    .filter(|&(p, _)| (p as usize) < np)
            };
            let mut f_edges: Vec<InheritEdge> = Vec::new();
            for (i, inst) in func.insts.iter().enumerate() {
                match inst {
                    Inst::BinopI {
                        op: BinOp::Add | BinOp::Sub,
                        ..
                    }
                    | Inst::Binop {
                        op: BinOp::Add | BinOp::Sub,
                        ..
                    } if resolved[i].is_some() => {}
                    Inst::ParamRef { .. } => {}
                    Inst::Load {
                        addr, disp, kind, ..
                    } => {
                        if let Some((p, off)) = at(*addr) {
                            add_range(
                                &mut fps[p as usize],
                                false,
                                off + *disp as i64,
                                i64::from(kind.bytes()),
                            );
                        }
                    }
                    Inst::Store {
                        addr,
                        disp,
                        value,
                        kind,
                        ..
                    } => {
                        if let Some((p, off)) = at(*addr) {
                            add_range(
                                &mut fps[p as usize],
                                true,
                                off + *disp as i64,
                                i64::from(kind.object_bytes()),
                            );
                        }
                        if let Some((p, _)) = at(*value) {
                            fps[p as usize] = None;
                        }
                    }
                    Inst::Mcpy { dst, src, size, .. } => {
                        if let Some((p, off)) = at(*dst) {
                            add_range(&mut fps[p as usize], true, off, *size);
                        }
                        if let Some((p, off)) = at(*src) {
                            add_range(&mut fps[p as usize], false, off, *size);
                        }
                    }
                    Inst::Mzero { dst, size, .. } => {
                        if let Some((p, off)) = at(*dst) {
                            add_range(&mut fps[p as usize], true, off, *size);
                        }
                    }
                    Inst::Call {
                        target_pc, call, ..
                    } => {
                        let CallOperands {
                            arg_aggs,
                            args,
                            fixed_args,
                            ..
                        } = &**call;
                        for (j, &a) in args.iter().enumerate() {
                            if let Some((p, off)) = at(a) {
                                if j < *fixed_args && !matches!(arg_aggs.get(j), Some(Some(_))) {
                                    if fps[p as usize].is_some() {
                                        f_edges.push((
                                            (func.ent_pc, p as usize),
                                            (*target_pc, j),
                                            off,
                                        ));
                                    }
                                } else {
                                    fps[p as usize] = None;
                                }
                            }
                        }
                    }
                    other => for_each_operand(other, |v| {
                        if let Some((p, _)) = at(v) {
                            fps[p as usize] = None;
                        }
                    }),
                }
            }
            for block in &func.blocks {
                let mut term = block.terminator;
                term.for_each_operand_mut(|v| {
                    if let Some((p, _)) = at(*v) {
                        fps[p as usize] = None;
                    }
                });
            }
            f_edges.retain(|&((_, p), _, _)| fps[p].is_some());
            let entries: Vec<((usize, usize), ParamFootprint)> = fps
                .into_iter()
                .enumerate()
                .filter_map(|(i, fp)| fp.map(|fp| ((func.ent_pc, i), fp)))
                .collect();
            (entries, f_edges)
        },
    );
    let mut local: FootprintMap = FootprintMap::new();
    let mut edges: Vec<InheritEdge> = Vec::new();
    for (entries, f_edges) in per_func {
        for (k, v) in entries {
            local.insert(k, v);
        }
        edges.extend(f_edges);
    }
    // Propagate along the forwarding edges. Monotone: a footprint only
    // gains ranges or goes opaque (removed from `local`), so the iteration settles.
    let mut converged = false;
    for _ in 0..FOOTPRINT_ROUNDS {
        let mut changed = false;
        for (from, to, off) in &edges {
            if !local.contains_key(from) {
                continue;
            }
            let Some(src) = local.get(to).cloned() else {
                local.remove(from);
                changed = true;
                continue;
            };
            let Some(dst) = local.get_mut(from) else {
                continue;
            };
            let before = dst.reads.len() + dst.writes.len();
            let mut overflow = false;
            for &(o, w) in &src.reads {
                if !add_range_direct(dst, false, o + *off, w) {
                    overflow = true;
                    break;
                }
            }
            if !overflow {
                for &(o, w) in &src.writes {
                    if !add_range_direct(dst, true, o + *off, w) {
                        overflow = true;
                        break;
                    }
                }
            }
            if overflow {
                local.remove(from);
                changed = true;
            } else if dst.reads.len() + dst.writes.len() != before {
                changed = true;
            }
        }
        if !changed {
            converged = true;
            break;
        }
    }
    drop(edges);
    if !converged {
        return FootprintMap::new();
    }
    local
}

/// Record one access range directly on `f`, returning `false` when it exceeds
/// `MAX_FOOTPRINT_RANGES` and should become opaque.
fn add_range_direct(f: &mut ParamFootprint, write: bool, off: i64, width: i64) -> bool {
    let side = if write { &mut f.writes } else { &mut f.reads };
    if !side.contains(&(off, width)) {
        side.push((off, width));
    }
    f.reads.len() + f.writes.len() <= MAX_FOOTPRINT_RANGES
}

/// Record one access range on a footprint, or make it opaque once it
/// carries more ranges than the cap.
fn add_range(fp: &mut Option<ParamFootprint>, write: bool, off: i64, width: i64) {
    let Some(f) = fp else { return };
    if !add_range_direct(f, write, off, width) {
        *fp = None;
    }
}

/// Whether two byte ranges overlap.
fn overlaps(a: (i64, i64), b: (i64, i64)) -> bool {
    a.0 < b.0 + b.1 && b.0 < a.0 + a.1
}

/// The integer registers a split may occupy, and their caller-saved part.
#[derive(Clone, Copy)]
pub(crate) struct Budget {
    pub usable: usize,
    pub caller: usize,
}

// Entries the search for objects nothing reads examines on this thread, so
// a test can bound it by count rather than by wall clock.
#[cfg(test)]
std::thread_local! {
    pub(crate) static UNREAD_SCAN: core::cell::Cell<u64> = const { core::cell::Cell::new(0) };
}

/// Split local aggregates into per-field scalar slots and re-run mem2reg
/// to promote them. Returns the base slots of objects that were fully
/// promoted (every field lifted to a register), for the debug-info
/// emitter to drop their now-stale frame location.
pub(crate) fn run(func: &mut FunctionSsa, budget: Budget, footprints: &FootprintMap) -> Vec<i64> {
    // Splitting is iterated: expanding one object's block initializer
    // consumes the copy that made its source object ineligible (a copy
    // reads the source through a pointer this pass does not model), so
    // the source becomes splittable on the next round. An object already
    // split is out of the next round's view -- its fields have their
    // slots -- so each round splits an object no earlier one did and the
    // finite object count ends the iteration. Rounds a copy chains need no
    // promotion between them and share one mem2reg re-run.
    //
    // A batch whose fields mem2reg leaves in fresh slots take no fewer cells
    // than their object had is redone with those fields kept in the object.
    let temps = copy_arguments(func);
    let mut fully: Vec<i64> = Vec::new();
    let mut settled: BTreeSet<i64> = BTreeSet::new();
    let mut retained: BTreeMap<i64, BTreeSet<(i64, i64)>> = BTreeMap::new();
    let mut batch: Vec<Split> = Vec::new();
    let mut before: Option<FunctionSsa> = None;
    loop {
        let open = func
            .multi_cell_slots
            .iter()
            .any(|&(base, _)| base < 0 && !settled.contains(&base));
        let round = if open {
            split_objects_saving(
                func,
                budget,
                footprints,
                &settled,
                &retained,
                Some(&mut before),
            )
        } else {
            Round::default()
        };
        let progress = !round.splits.is_empty();
        settled.extend(round.splits.iter().map(|s| s.base));
        batch.extend(round.splits);
        if progress && round.more {
            continue;
        }
        let Some(start) = before.take() else { break };
        if batch.is_empty() {
            break;
        }
        // The split produced address-free field slots; the mem2reg re-run
        // promotes them (a full pruned-SSA rebuild of this function).
        let promoted: BTreeSet<i64> = if batch.iter().all(|s| s.slots.is_empty()) {
            BTreeSet::new()
        } else {
            let out = crate::c5::codegen::ssa::mem2reg::run(func)
                .into_iter()
                .collect();
            func.use_counts.clear();
            func.cfg.clear();
            out
        };
        let stuck = stranded(func, &batch);
        if !stuck.is_empty() {
            *func = start;
            for s in batch.drain(..) {
                settled.remove(&s.base);
            }
            for (base, keys) in stuck {
                retained.entry(base).or_default().extend(keys);
            }
            continue;
        }
        // Report an object as promoted only when every field slot was
        // lifted; a partially promoted object keeps a live frame location
        // the debug info must still point at, and so does one whose
        // storage a call still reaches.
        for s in batch.drain(..) {
            if !s.address_live && s.slots.iter().all(|f| promoted.contains(f)) {
                fully.push(s.base);
            }
        }
    }
    uncopy_arguments(func, &temps);
    fully
}

/// Give each by-value aggregate argument naming a candidate object a copy
/// in a call-site temporary the call reads instead. The object then
/// reaches the call only through a copy out, which a split decomposes into
/// field stores; [`uncopy_arguments`] drops the copies of objects left
/// whole. Returns the temporaries.
fn copy_arguments(func: &mut FunctionSsa) -> BTreeSet<i64> {
    let mut temps = BTreeSet::new();
    let Some(cells_of) = candidate_objects(func) else {
        return temps;
    };
    if (func.insts.iter()).any(|i| matches!(i, Inst::ParentLocalAddr { .. })) {
        return temps;
    }
    // Objects something other than a call's by-value transfer reads: a load
    // or a copy out. One only written and passed gains nothing from a split,
    // whose copy into the temporary would replace the one the call makes.
    let base_of = |mut v: ValueId| {
        for _ in 0..16 {
            match func.insts.get(v as usize)? {
                Inst::LocalAddr(obj) => return Some(*obj),
                Inst::BinopI {
                    op: BinOp::Add | BinOp::Sub,
                    lhs,
                    ..
                } => v = *lhs,
                _ => return None,
            }
        }
        None
    };
    let mut read: BTreeSet<i64> = BTreeSet::new();
    for inst in &func.insts {
        let addr = match inst {
            Inst::Load { addr, .. } => *addr,
            Inst::Mcpy { src, .. } => *src,
            _ => continue,
        };
        if let Some(obj) = base_of(addr) {
            read.insert(obj);
        }
    }
    // (call, argument, object address, size, align)
    let mut sites: Vec<(usize, usize, ValueId, i64, i64)> = Vec::new();
    for (i, inst) in func.insts.iter().enumerate() {
        let (Inst::Call { call, .. }
        | Inst::CallIndirect { call, .. }
        | Inst::CallExt { call, .. }) = inst
        else {
            continue;
        };
        let CallOperands { arg_aggs, args, .. } = &**call;
        for (j, agg) in arg_aggs.iter().enumerate() {
            let (Some(d), Some(&a)) = (agg, args.get(j)) else {
                continue;
            };
            let Some(Inst::LocalAddr(obj)) = func.insts.get(a as usize) else {
                continue;
            };
            let desc = &func.agg_descs[*d as usize];
            let (size, align) = (i64::from(desc.size), i64::from(desc.align));
            if cells_of
                .get(obj)
                .is_some_and(|&c| size > 0 && size <= c * 8)
                && align <= 8
                && read.contains(obj)
            {
                sites.push((i, j, a, size, align));
            }
        }
    }
    if sites.is_empty() {
        return temps;
    }
    let base = func.insts.len() as ValueId;
    let mut ins: Vec<Insertion> = Vec::new();
    for &(i, _, a, size, align) in &sites {
        let cells = (size + 7) / 8;
        func.locals += cells;
        let t = -func.locals;
        func.multi_cell_slots.push((t, cells));
        temps.insert(t);
        let at = At::Before(i as ValueId);
        let addr = base + ins.len() as ValueId;
        for inst in [
            Inst::LocalAddr(t),
            Inst::Mcpy {
                dst: addr,
                src: a,
                size,
                align: align as u32,
            },
        ] {
            ins.push(Insertion {
                at,
                inst,
                is_f32: false,
                copy_of: None,
            });
        }
    }
    let rewrite = tape::insert(func, &ins);
    for (k, &(i, j, ..)) in sites.iter().enumerate() {
        let addr = rewrite.ids[2 * k];
        if let Inst::Call { call, .. }
        | Inst::CallIndirect { call, .. }
        | Inst::CallExt { call, .. } = &mut func.insts[rewrite.remap[i] as usize]
        {
            let CallOperands { args, .. } = &mut **call;
            args[j] = addr;
        }
    }
    temps
}

/// Undo [`copy_arguments`] where the object stayed whole: its copy into a
/// temporary is still a block copy, and the call reads the object again.
fn uncopy_arguments(func: &mut FunctionSsa, temps: &BTreeSet<i64>) {
    if temps.is_empty() {
        return;
    }
    let mut back: BTreeMap<ValueId, ValueId> = BTreeMap::new();
    let mut unused: BTreeSet<i64> = BTreeSet::new();
    for i in 0..func.insts.len() {
        if let Inst::Mcpy { dst, src, .. } = func.insts[i]
            && let Some(&Inst::LocalAddr(t)) = func.insts.get(dst as usize)
            && temps.contains(&t)
        {
            back.insert(dst, src);
            unused.insert(t);
            func.insts[i] = Inst::Imm(0);
        }
    }
    func.multi_cell_slots.retain(|(t, _)| !unused.contains(t));
    if back.is_empty() {
        return;
    }
    for inst in &mut func.insts {
        if let Inst::Call { call, .. }
        | Inst::CallIndirect { call, .. }
        | Inst::CallExt { call, .. } = inst
        {
            let CallOperands { args, .. } = &mut **call;
            for a in args.iter_mut() {
                if let Some(&src) = back.get(a) {
                    *a = src;
                }
            }
        }
    }
    for &dst in back.keys() {
        func.insts[dst as usize] = Inst::Imm(0);
    }
}

/// Fields in fresh slots mem2reg did not lift, by object, where they are no
/// fewer than the object's cells or the object keeps its storage.
fn stranded(func: &FunctionSsa, split: &[Split]) -> BTreeMap<i64, BTreeSet<(i64, i64)>> {
    let owner: BTreeMap<i64, (usize, (i64, i64))> = split
        .iter()
        .enumerate()
        .flat_map(|(i, s)| {
            let own = s.base..s.base + s.cells;
            s.slots
                .iter()
                .zip(&s.keys)
                .filter(move |(slot, _)| !own.contains(*slot))
                .map(move |(&slot, &key)| (slot, (i, key)))
        })
        .collect();
    if owner.is_empty() {
        return BTreeMap::new();
    }
    let mut used: Vec<bool> = alloc::vec![false; func.insts.len()];
    let mut mark = |v: ValueId| {
        if let Some(u) = used.get_mut(v as usize) {
            *u = true;
        }
    };
    for inst in &func.insts {
        for_each_operand(inst, &mut mark);
    }
    for block in &func.blocks {
        let mut term = block.terminator;
        term.for_each_operand_mut(|v| mark(*v));
    }
    let mut left: BTreeMap<usize, BTreeSet<(i64, i64)>> = BTreeMap::new();
    for (i, inst) in func.insts.iter().enumerate() {
        let slot = match inst {
            Inst::StoreLocal { off, .. } => off,
            Inst::LoadLocal { off, .. } if used[i] => off,
            _ => continue,
        };
        if let Some(&(o, key)) = owner.get(slot) {
            left.entry(o).or_default().insert(key);
        }
    }
    left.into_iter()
        .filter(|(o, keys)| split[*o].address_live || keys.len() as i64 >= split[*o].cells)
        .map(|(o, keys)| (split[o].base, keys))
        .collect()
}

/// The objects one round split, and whether an object it left unsplit waits
/// only on a copy this round decomposed.
#[derive(Default)]
struct Round {
    splits: Vec<Split>,
    more: bool,
}

/// One object the round split: its cells, its moved fields and their slots,
/// and whether its storage survives for a call or for a field left in it.
struct Split {
    base: i64,
    cells: i64,
    keys: Vec<(i64, i64)>,
    slots: Vec<i64>,
    address_live: bool,
}

/// A constant-offset scalar access to an object, resolved to the byte
/// range it reads or writes. `fill` carries the stored constant when the
/// access is a store of an immediate, which is the one store form that
/// can be rewritten to a narrower one.
struct Access {
    id: u32,
    base: i64,
    off: i64,
    width: i64,
    store: bool,
    fill: Option<i64>,
}

/// Where the bytes an object-granularity write moves come from.
enum InitSource {
    /// `Mcpy`; the source pointer is read off the tape at expansion.
    Copy,
    /// `Store` of the given immediate.
    Fill(i64),
}

/// A write covering a whole span of an object rather than one of its
/// fields, decomposed below into a per-field write each.
struct BlockInit {
    id: u32,
    base: i64,
    off: i64,
    size: i64,
    align: i64,
    source: InitSource,
}

/// A block copy reading `size` bytes of an object from `off`; `nop` marks
/// a copy onto the same bytes.
struct CopyOut {
    id: u32,
    base: i64,
    off: i64,
    size: i64,
    align: i64,
    nop: bool,
}

/// One field a [`BlockInit`] or [`CopyOut`] decomposes into: bytes moved
/// between `slot` and the other end at `off` -- the other end's own field
/// slot `from` when that object splits too -- or `imm` written to `slot`.
struct CopyField {
    off: i64,
    slot: i64,
    load: LoadKind,
    store: StoreKind,
    imm: Option<i64>,
    from: Option<i64>,
}

/// How a candidate object's field is accessed: `fp` / `int` when an access
/// moves it through an FP / integer register, and its reads and writes.
#[derive(Default)]
struct FieldUse {
    fp: bool,
    int: bool,
    loads: usize,
    stores: usize,
}

/// The fields of each object its surviving accesses use, and the fields
/// an object's narrower accesses fold into. An object whose accesses do not
/// partition its bytes, or whose folded field a conversion would read, is
/// `declined`.
#[allow(clippy::type_complexity)]
fn group_fields(
    func: &FunctionSsa,
    (accesses, demoted, consumed): (&[Access], &BTreeSet<u32>, &[bool]),
    declined: &mut BTreeSet<i64>,
) -> (
    BTreeMap<i64, BTreeMap<(i64, i64), FieldUse>>,
    BTreeMap<i64, BTreeSet<(i64, i64)>>,
) {
    // Group the surviving accesses into fields and check that the byte
    // ranges partition: two accesses are the same field or disjoint.
    let mut fields_of: BTreeMap<i64, BTreeMap<(i64, i64), FieldUse>> = BTreeMap::new();
    for a in accesses {
        if declined.contains(&a.base) || demoted.contains(&a.id) {
            continue;
        }
        let (fp, load) = match &func.insts[a.id as usize] {
            Inst::Load { kind, .. } => (matches!(kind, LoadKind::F32 | LoadKind::F64), true),
            Inst::Store { kind, .. } => (matches!(kind, StoreKind::F32 | StoreKind::F64), false),
            _ => (false, false),
        };
        let use_ = fields_of
            .entry(a.base)
            .or_default()
            .entry((a.off, a.width))
            .or_default();
        use_.fp |= fp;
        use_.int |= !fp;
        if load {
            use_.loads += 1;
        } else {
            use_.stores += 1;
        }
    }
    // An access inside a wider field of its object folds into it; the
    // field then moves as an integer of its width (`canonical`).
    let mut canonical: BTreeMap<i64, BTreeSet<(i64, i64)>> = BTreeMap::new();
    for (base, fields) in fields_of.iter_mut() {
        match fold_contained(fields) {
            Some(folded) if folded.is_empty() => {}
            Some(folded) => {
                canonical.insert(*base, folded);
            }
            None => {
                declined.insert(*base);
            }
        }
    }
    // A folded field takes its other accesses as conversions: a `float`
    // has no bit move, and the conversion a store becomes is not the value
    // its id names. A call's view of the object is not converted.
    for a in accesses {
        let Some(folded) = canonical.get(&a.base) else {
            continue;
        };
        let Some(&(foff, fw)) = folded
            .iter()
            .find(|&&(o, w)| o <= a.off && a.off + a.width <= o + w)
        else {
            continue;
        };
        let (fp32, fp64) = match &func.insts[a.id as usize] {
            Inst::Load { kind, .. } => (*kind == LoadKind::F32, *kind == LoadKind::F64),
            Inst::Store { kind, .. } => (*kind == StoreKind::F32, *kind == StoreKind::F64),
            _ => (false, false),
        };
        let converted_store = a.store && ((a.off, a.width) != (foff, fw) || fp64);
        if fp32 || (fp64 && fw != 8) || (converted_store && consumed[a.id as usize]) {
            declined.insert(a.base);
        }
    }

    (fields_of, canonical)
}

/// Decline each object a copy out of cannot decompose as a block
/// initializer does, and add the gap fields a copy reads to `fields_of`.
fn check_copies_out(
    (copies, inits): (&[CopyOut], &[BlockInit]),
    fields_of: &mut BTreeMap<i64, BTreeMap<(i64, i64), FieldUse>>,
    declined: &mut BTreeSet<i64>,
    (budget, caller_regs): (usize, usize),
) {
    // A copy out reads every field in its span, `gap_fields` included, and
    // must decompose as a block initializer does.
    let mut inits_of: BTreeMap<i64, Vec<&BlockInit>> = BTreeMap::new();
    for w in inits {
        inits_of.entry(w.base).or_default().push(w);
    }
    for c in copies.iter().filter(|c| !c.nop) {
        if declined.contains(&c.base) {
            continue;
        }
        let writes: &[&BlockInit] = inits_of.get(&c.base).map_or(&[], Vec::as_slice);
        let empty = BTreeMap::new();
        let known = fields_of.get(&c.base).unwrap_or(&empty);
        let Some(gaps) = gap_fields(known, writes, c, budget) else {
            declined.insert(c.base);
            continue;
        };
        let Some(fields) = (if gaps.is_empty() {
            fields_of.get_mut(&c.base)
        } else {
            Some(fields_of.entry(c.base).or_default())
        }) else {
            continue;
        };
        for key in gaps {
            fields.insert(key, FieldUse::default());
        }
        let end = c.off + c.size;
        let align = c.align.max(1);
        let filled = |off: i64, width: i64| {
            let mut under = writes
                .iter()
                .filter(|w| w.off < off + width && off < w.off + w.size)
                .peekable();
            under.peek().is_some() && under.all(|w| matches!(w.source, InitSource::Fill(_)))
        };
        let mut ok = true;
        let mut moved = 0i64;
        for (&(off, width), use_) in fields.iter_mut() {
            if off + width <= c.off || off >= end {
                continue;
            }
            if use_.stores > 0 || !filled(off, width) {
                moved += 1;
            }
            ok &= off >= c.off
                && off + width <= end
                && width <= align
                && (off - c.off) % width == 0
                && off - c.off <= i32::MAX as i64;
            use_.loads += 1;
        }
        // The destination address and each moved non-constant value are live at
        // the copy; more of them than its words and scratch registers cost saves.
        if !ok || (moved > (c.size + 7) / 8 && moved >= caller_regs as i64) {
            declined.insert(c.base);
        }
    }
}

/// What one walk over the instructions finds of each candidate object: the
/// objects declined and why not split, their accesses, block
/// initializations, copies out, the reads nothing consumes, and the objects
/// a same-unit call reaches with the ranges it reads and writes.
struct Scan {
    declined: BTreeSet<i64>,
    accesses: Vec<Access>,
    inits: Vec<BlockInit>,
    copies: Vec<CopyOut>,
    waiting: Vec<(i64, i64, usize)>,
    dead_reads: Vec<(u32, i64)>,
    address_live: BTreeSet<i64>,
    call_reads: BTreeMap<i64, Vec<(i64, i64)>>,
    call_writes: BTreeMap<i64, Vec<(i64, i64)>>,
}

/// The [`Scan`] of `func` over the objects of `cells_of`, given each
/// value's resolved address and whether anything reads it.
fn scan_objects(
    func: &FunctionSsa,
    cells_of: &BTreeMap<i64, i64>,
    resolved: &[Option<(i64, i64)>],
    consumed: &[bool],
    (budget, footprints): (usize, &FootprintMap),
) -> Scan {
    let base_of = |v: ValueId| -> Option<i64> {
        resolved
            .get(v as usize)
            .copied()
            .flatten()
            .map(|(b, _)| b)
            .filter(|b| cells_of.contains_key(b))
    };
    // A base drops out the moment any access or use fails a condition.
    let mut declined: BTreeSet<i64> = BTreeSet::new();
    let mut accesses: Vec<Access> = Vec::new();
    let mut inits: Vec<BlockInit> = Vec::new();
    let mut copies: Vec<CopyOut> = Vec::new();
    let mut waiting: Vec<(i64, i64, usize)> = Vec::new();
    // Loads nothing reads, by object: no field is observed through them.
    let mut dead_reads: Vec<(u32, i64)> = Vec::new();
    // Objects a same-unit call reaches through an argument that is their
    // address, with the byte ranges its callee reads and writes there.
    // Such an object keeps its storage and its base address; only the
    // fields no callee writes leave it, and one a callee reads keeps its
    // stored bytes up to date (`Expansion::mirror`).
    let mut address_live: BTreeSet<i64> = BTreeSet::new();
    let mut call_reads: BTreeMap<i64, Vec<(i64, i64)>> = BTreeMap::new();
    let mut call_writes: BTreeMap<i64, Vec<(i64, i64)>> = BTreeMap::new();

    for (i, inst) in func.insts.iter().enumerate() {
        match inst {
            // An address expression built by a constant Add / Sub is a
            // safe intermediate: its address operand is skipped here and
            // its result is validated through the uses of `i`.
            Inst::BinopI {
                op: BinOp::Add | BinOp::Sub,
                ..
            }
            | Inst::Binop {
                op: BinOp::Add | BinOp::Sub,
                ..
            } if resolved[i].is_some() => {}
            Inst::Load {
                addr,
                disp,
                kind,
                volatile,
                ..
            } => {
                if let Some((base, off)) = resolved.get(*addr as usize).copied().flatten()
                    && let Some(&cells) = cells_of.get(&base)
                {
                    let off = off + *disp as i64;
                    let width = i64::from(kind.bytes());
                    if !*volatile && !consumed[i] {
                        dead_reads.push((i as u32, base));
                    } else if *volatile || width > 8 || off < 0 || off + width > cells * 8 {
                        declined.insert(base);
                    } else {
                        accesses.push(Access {
                            id: i as u32,
                            base,
                            off,
                            width,
                            store: false,
                            fill: None,
                        });
                    }
                }
            }
            Inst::Store {
                addr,
                disp,
                value,
                kind,
                volatile,
                ..
            } => {
                if let Some((base, off)) = resolved.get(*addr as usize).copied().flatten()
                    && let Some(&cells) = cells_of.get(&base)
                {
                    let off = off + *disp as i64;
                    let width = i64::from(kind.object_bytes());
                    if *volatile || width > 8 || off < 0 || off + width > cells * 8 {
                        declined.insert(base);
                    } else {
                        accesses.push(Access {
                            id: i as u32,
                            base,
                            off,
                            width,
                            store: true,
                            fill: match func.insts.get(*value as usize) {
                                Some(Inst::Imm(k)) => Some(*k),
                                _ => None,
                            },
                        });
                    }
                }
                // The stored value being an address escapes that base.
                if let Some(base) = base_of(*value) {
                    declined.insert(base);
                }
            }
            Inst::Mcpy {
                dst,
                src,
                size,
                align,
            } => {
                let object = |v: ValueId| {
                    resolved
                        .get(v as usize)
                        .copied()
                        .flatten()
                        .filter(|(b, _)| cells_of.contains_key(b))
                };
                let (from, into) = (object(*src), object(*dst));
                // A copy out reads the fields in place, one onto the same bytes
                // is a no-op, and an array-bearing or large object keeps its copy.
                if let Some((base, off)) = from {
                    if *size <= 0
                        || off < 0
                        || off + *size > cells_of[&base] * 8
                        || into.is_some_and(|(to, at)| to == base && at != off)
                        || func.array_slots.contains(&base)
                        || cells_of[&base] > budget as i64
                    {
                        declined.insert(base);
                    } else {
                        if let Some((to, _)) = into.filter(|&(to, _)| to != base) {
                            waiting.push((base, to, copies.len()));
                        }
                        copies.push(CopyOut {
                            id: i as u32,
                            base,
                            off,
                            size: *size,
                            align: *align as i64,
                            nop: into == Some((base, off)),
                        });
                    }
                }
                // A copy filling the object from its first byte initializes it.
                if let Some((base, off)) = into
                    && from.map(|(b, _)| b) != Some(base)
                {
                    if off == 0 && *size > 0 {
                        inits.push(BlockInit {
                            id: i as u32,
                            base,
                            off: 0,
                            size: *size,
                            align: *align as i64,
                            source: InitSource::Copy,
                        });
                    } else {
                        declined.insert(base);
                    }
                }
            }
            // A zero fill from the object's first byte is a fill init; any
            // other span declines the object.
            Inst::Mzero { dst, size, align } => {
                if let Some((base, off)) = resolved.get(*dst as usize).copied().flatten()
                    && cells_of.contains_key(&base)
                {
                    if off == 0 && *size > 0 {
                        inits.push(BlockInit {
                            id: i as u32,
                            base,
                            off: 0,
                            size: *size,
                            align: *align as i64,
                            source: InitSource::Fill(0),
                        });
                    } else {
                        declined.insert(base);
                    }
                }
            }
            // A same-unit call reaches only what its callee's footprint
            // says; an opaque parameter, a variadic argument, and every
            // other call form decline the object as any other use does.
            Inst::Call {
                target_pc, call, ..
            } => {
                let CallOperands {
                    arg_aggs,
                    args,
                    fixed_args,
                    ..
                } = &**call;
                for (j, &a) in args.iter().enumerate() {
                    let Some((base, off)) = resolved.get(a as usize).copied().flatten() else {
                        continue;
                    };
                    if !cells_of.contains_key(&base) {
                        continue;
                    }
                    // An aggregate passed by value is marshalled from
                    // every byte of the object, not just the bytes the
                    // callee's own accesses name.
                    let by_value = matches!(arg_aggs.get(j), Some(Some(_)));
                    match footprints.get(&(*target_pc, j)) {
                        Some(fp) if j < *fixed_args && !by_value => {
                            address_live.insert(base);
                            call_reads
                                .entry(base)
                                .or_default()
                                .extend(fp.reads.iter().map(|&(o, w)| (o + off, w)));
                            call_writes
                                .entry(base)
                                .or_default()
                                .extend(fp.writes.iter().map(|&(o, w)| (o + off, w)));
                        }
                        _ => {
                            declined.insert(base);
                        }
                    }
                }
            }
            other => {
                for_each_operand(other, |v| {
                    if let Some(base) = base_of(v) {
                        declined.insert(base);
                    }
                });
            }
        }
    }
    Scan {
        declined,
        accesses,
        inits,
        copies,
        waiting,
        dead_reads,
        address_live,
        call_reads,
        call_writes,
    }
}

/// Rewrite every splittable object's accesses to per-field slots,
/// decompose its block initializer, and neutralize the dead
/// base-address instructions. Returns one [`Split`] per object actually
/// split. `budget` is the target's usable GPR file: an object whose
/// fields alone take more registers stays memory-resident -- the mem2reg
/// re-run would spill its loop-carried phis back to the frame at a net
/// loss -- and is reconsidered after the next promotion.
#[cfg_attr(not(test), allow(dead_code))]
fn split_objects(
    func: &mut FunctionSsa,
    regs: Budget,
    footprints: &FootprintMap,
    split_already: &BTreeSet<i64>,
    retained: &BTreeMap<i64, BTreeSet<(i64, i64)>>,
) -> Round {
    split_objects_saving(func, regs, footprints, split_already, retained, None)
}

fn split_objects_saving(
    func: &mut FunctionSsa,
    regs: Budget,
    footprints: &FootprintMap,
    split_already: &BTreeSet<i64>,
    retained: &BTreeMap<i64, BTreeSet<(i64, i64)>>,
    before: Option<&mut Option<FunctionSsa>>,
) -> Round {
    let budget = regs.usable;
    let Some(mut cells_of) = candidate_objects(func) else {
        return Round::default();
    };
    cells_of.retain(|base, _| !split_already.contains(base));
    if cells_of.is_empty() {
        return Round::default();
    }

    // Resolve every value to its (base_slot, byte_offset) when it is an
    // address expression rooted at a `LocalAddr` through constant Add /
    // Sub chains; None otherwise. Memoised with an in-progress guard
    // against the cyclic references the unordered SSA tape may carry.
    let n = func.insts.len();
    let mut state: Vec<u8> = alloc::vec![0u8; n];
    let mut resolved: Vec<Option<(i64, i64)>> = alloc::vec![None; n];
    for v in 0..n {
        resolve_addr(&func.insts, v as ValueId, &mut state, &mut resolved);
    }
    let base_of = |v: ValueId| -> Option<i64> {
        resolved
            .get(v as usize)
            .copied()
            .flatten()
            .map(|(b, _)| b)
            .filter(|b| cells_of.contains_key(b))
    };
    // Values an operand or a terminator reads.
    let mut consumed: Vec<bool> = alloc::vec![false; n];
    for inst in &func.insts {
        for_each_operand(inst, |v| {
            if let Some(c) = consumed.get_mut(v as usize) {
                *c = true;
            }
        });
    }
    for block in &func.blocks {
        let mut term = block.terminator;
        term.for_each_operand_mut(|v| {
            if let Some(c) = consumed.get_mut(*v as usize) {
                *c = true;
            }
        });
    }

    let Scan {
        mut declined,
        accesses,
        mut inits,
        copies,
        waiting,
        dead_reads,
        mut address_live,
        call_reads,
        call_writes,
    } = scan_objects(func, &cells_of, &resolved, &consumed, (budget, footprints));
    // A base address reaching a terminator escapes.
    for block in &func.blocks {
        if let Some(base) = block.terminator.operand().and_then(&base_of) {
            declined.insert(base);
        }
    }
    // A store of an immediate spanning more than one of the object's
    // fields is object-granularity initialization written as a store
    // rather than a copy -- what an aggregate's zero fill emits per cell
    // -- and is decomposed like one. It is recognized by strictly
    // containing another access's byte range, so a store that is itself
    // a field keeps its own width and stays a plain access.
    let mut ranges_of: BTreeMap<i64, BTreeSet<(i64, i64)>> = BTreeMap::new();
    for a in &accesses {
        ranges_of
            .entry(a.base)
            .or_default()
            .insert((a.off, a.width));
    }
    let mut demoted: BTreeSet<u32> = BTreeSet::new();
    for a in &accesses {
        let Some(k) = a.fill else { continue };
        let spans = ranges_of[&a.base].iter().any(|&(off, width)| {
            (off, width) != (a.off, a.width) && off >= a.off && off + width <= a.off + a.width
        });
        if spans {
            demoted.insert(a.id);
            inits.push(BlockInit {
                id: a.id,
                base: a.base,
                off: a.off,
                size: a.width,
                align: a.width,
                source: InitSource::Fill(k),
            });
        }
    }

    // A decomposed write's own value id must have no operand consumer:
    // the per-field writes below produce neither the copied object's
    // address nor the whole stored value.
    for (id, base) in inits
        .iter()
        .map(|w| (w.id, w.base))
        .chain(copies.iter().map(|c| (c.id, c.base)))
    {
        if consumed[id as usize] {
            declined.insert(base);
        }
    }

    let (mut fields_of, canonical) =
        group_fields(func, (&accesses, &demoted, &consumed), &mut declined);
    check_copies_out(
        (&copies, &inits),
        &mut fields_of,
        &mut declined,
        (budget, regs.caller),
    );
    // A field an earlier attempt left in a fresh slot stays in its object,
    // which keeps its storage for it.
    for (base, keep) in retained {
        if let Some(fields) = fields_of.get_mut(base) {
            fields.retain(|key, _| !keep.contains(key));
            address_live.insert(*base);
        }
    }
    declined.extend(canonical.keys().filter(|b| address_live.contains(b)));
    // A field a call can write stays in the object's storage: the callee
    // writes those bytes and a promoted copy would go stale. The rest
    // leave, and the object keeps its storage for the callee to read.
    // An object with nothing left to give up is no different from a
    // declined one.
    for base in &address_live {
        let Some(fields) = fields_of.get_mut(base) else {
            continue;
        };
        let writes = call_writes.get(base).map(Vec::as_slice).unwrap_or(&[]);
        let reads = call_reads.get(base).map(Vec::as_slice).unwrap_or(&[]);
        fields.retain(|&(off, width), u| {
            if writes.iter().any(|&w| overlaps((off, width), w)) {
                return false;
            }
            // A field the call reads keeps its memory write beside the
            // slot's, so promoting it trades one store per store for one
            // load per load. Worth it only where the reads outnumber the
            // writes that pay for them.
            !reads.iter().any(|&r| overlaps((off, width), r)) || u.loads > u.stores
        });
        if fields.is_empty() {
            declined.insert(*base);
        }
    }
    // A copy out of an object that keeps its storage would read its fields
    // from two places.
    for c in &copies {
        if address_live.contains(&c.base) {
            declined.insert(c.base);
        }
    }
    // A block initializer must decompose exactly: every field is either
    // wholly outside it, keeping its own slot's value, or wholly inside
    // it, at its natural alignment within the guarantee a copy carries. A
    // field straddling either end declines the object, and so does an FP
    // field a copy loads there, holding an FP register the budget omits.
    for init in &inits {
        let Some(fields) = fields_of.get(&init.base) else {
            continue;
        };
        let end = init.off + init.size;
        let ok = fields.iter().all(|(&(off, width), use_)| {
            if off + width <= init.off || off >= end {
                return true;
            }
            off >= init.off
                && off + width <= end
                && !(use_.fp && !use_.int && matches!(init.source, InitSource::Copy))
                && width <= init.align
                && (off - init.off) % width == 0
                && off <= i32::MAX as i64
        });
        if !ok {
            declined.insert(init.base);
        }
    }

    // A copy into a candidate no rule declines waits for that object to
    // decompose it, unless the two name the same fields in its span and can
    // split together; one into a declined candidate stores into its memory.
    let waits: Vec<(i64, i64)> = waiting
        .iter()
        .filter(|&&(_, to, _)| !declined.contains(&to))
        .filter(|&&(_, to, k)| !same_fields(&fields_of, &address_live, &copies[k], to))
        .map(|&(from, to, _)| (from, to))
        .collect();
    declined.extend(waits.iter().map(|&(from, _)| from));
    // Only a field some load reads occupies a register: one that is
    // written and never read becomes a dead def the store elimination
    // removes, so counting it would decline the split for a demand the
    // split does not create.
    let mut order: Vec<i64> = (fields_of.iter())
        .filter(|(b, fields)| {
            !declined.contains(b) && fields.values().filter(|u| u.loads > 0).count() <= budget
        })
        .map(|(&b, _)| b)
        .collect();
    let more = (waits.iter()).any(|(_, to)| order.binary_search(to).is_ok());
    // An object no access, copy or call reads gives up its storage, with its
    // address expressions and the block writes to it.
    let copied: BTreeSet<i64> = copies.iter().map(|c| c.base).collect();
    let named: BTreeSet<i64> = resolved.iter().flatten().map(|&(b, _)| b).collect();
    #[cfg(test)]
    UNREAD_SCAN.with(|n| n.set(n.get() + (copies.len() + resolved.len() + cells_of.len()) as u64));
    for &base in cells_of.keys() {
        if !declined.contains(&base)
            && !fields_of.contains_key(&base)
            && !address_live.contains(&base)
            && !copied.contains(&base)
            && named.contains(&base)
        {
            order.push(base);
        }
    }
    if order.is_empty() {
        return Round::default();
    }
    if let Some(slot) = before {
        slot.get_or_insert_with(|| func.clone());
    }
    let mut slots_of: BTreeMap<i64, BTreeMap<(i64, i64), i64>> = BTreeMap::new();
    for &base in &order {
        let Some(fields) = fields_of.get(&base) else {
            slots_of.insert(base, BTreeMap::new());
            continue;
        };
        // Reuse the object's own cells when every field starts on a
        // distinct 8-byte boundary; the frame already reserved them. An
        // object a call still reaches keeps its cells as storage, so its
        // fields take slots of their own.
        let cellwise = !address_live.contains(&base)
            && fields.keys().all(|&(off, _)| off % 8 == 0)
            && fields
                .keys()
                .map(|&(off, _)| off / 8)
                .collect::<BTreeSet<i64>>()
                .len()
                == fields.len();
        let mut assigned: BTreeMap<(i64, i64), i64> = BTreeMap::new();
        for &(off, width) in fields.keys() {
            let slot = if cellwise {
                base + off / 8
            } else {
                func.locals += 1;
                -func.locals
            };
            assigned.insert((off, width), slot);
        }
        slots_of.insert(base, assigned);
    }

    // A copy between two objects that both split moves each field from the
    // source's slot to the destination's; `same_fields` matched them.
    let split_source: BTreeMap<u32, (i64, i64)> = (copies.iter())
        .filter(|c| !c.nop && slots_of.contains_key(&c.base))
        .map(|c| (c.id, (c.off, c.base)))
        .collect();
    let split_into: BTreeSet<u32> = (inits.iter())
        .filter(|w| slots_of.contains_key(&w.base))
        .map(|w| w.id)
        .collect();
    let mut expand: BTreeMap<u32, Expansion> = BTreeMap::new();
    for init in &inits {
        let Some(assigned) = slots_of.get(&init.base) else {
            continue;
        };
        let end = init.off + init.size;
        let source = split_source.get(&init.id);
        let copies = assigned
            .iter()
            .filter(|((off, width), _)| *off >= init.off && *off + *width <= end)
            .map(|(&(off, width), &slot)| {
                let (load, store) =
                    copy_kinds(width, field_is_fp(&fields_of, init.base, off, width));
                CopyField {
                    off: off - init.off,
                    slot,
                    load,
                    store,
                    // The field takes the bytes of the stored constant
                    // that land on it, sign-extended to the register the
                    // narrowed store reads, as a direct store of the same
                    // constant to that member would produce.
                    imm: match init.source {
                        InitSource::Copy => None,
                        InitSource::Fill(k) => Some(sub_word(k, off - init.off, width)),
                    },
                    from: source.map(|&(at, from)| slots_of[&from][&(at + off - init.off, width)]),
                }
            })
            .collect();
        expand.insert(
            init.id,
            Expansion {
                keep: address_live.contains(&init.base),
                copies,
                ..Expansion::default()
            },
        );
    }

    for c in &copies {
        let Some(assigned) = slots_of.get(&c.base) else {
            continue;
        };
        if split_into.contains(&c.id) {
            continue;
        }
        let end = c.off + c.size;
        let outs = assigned
            .iter()
            .filter(|((off, width), _)| !c.nop && *off >= c.off && *off + *width <= end)
            .map(|(&(off, width), &slot)| {
                let (load, store) = copy_kinds(width, field_is_fp(&fields_of, c.base, off, width));
                CopyField {
                    off: off - c.off,
                    slot,
                    load,
                    store,
                    imm: None,
                    from: None,
                }
            })
            .collect();
        expand.insert(
            c.id,
            Expansion {
                outs,
                ..Expansion::default()
            },
        );
    }

    // Commit: rewrite each surviving access to its field slot. A demoted
    // store names no field; the expansion below replaces it. A field the
    // split left in the object keeps its access, and a store to a field
    // a call reads keeps its memory write beside the slot's.
    for a in &accesses {
        let Some(assigned) = slots_of.get(&a.base) else {
            continue;
        };
        if demoted.contains(&a.id) {
            continue;
        }
        if let Some(&(foff, fw)) = canonical.get(&a.base).and_then(|folded| {
            folded
                .iter()
                .find(|&&(o, w)| o <= a.off && a.off + a.width <= o + w)
        }) && let Some(&slot) = assigned.get(&(foff, fw))
        {
            let seq = canonical_access(&func.insts[a.id as usize], slot, a.off - foff, fw);
            expand.insert(
                a.id,
                Expansion {
                    seq,
                    ..Expansion::default()
                },
            );
            continue;
        }
        let Some(&slot) = assigned.get(&(a.off, a.width)) else {
            continue;
        };
        let read_by_call = call_reads
            .get(&a.base)
            .is_some_and(|r| r.iter().any(|&x| overlaps((a.off, a.width), x)));
        let inst = &mut func.insts[a.id as usize];
        if a.store {
            if let Inst::Store { value, kind, .. } = *inst {
                if read_by_call {
                    expand.insert(
                        a.id,
                        Expansion {
                            keep: true,
                            mirror: Some((slot, kind)),
                            ..Expansion::default()
                        },
                    );
                } else {
                    *inst = Inst::StoreLocal {
                        off: slot,
                        disp: 0,
                        value,
                        kind,
                        volatile: false,
                        nsw: false,
                    };
                }
            }
        } else if let Inst::Load { kind, .. } = *inst {
            *inst = Inst::LoadLocal {
                off: slot,
                disp: 0,
                kind,
                volatile: false,
            };
        }
    }
    // Neutralize the now-dead base-address expressions of every fully
    // split object: every consumer was a rewritten access or another
    // address expression, so the value has no live use. An object a call
    // still reaches keeps them. Before the expansion below, which
    // renumbers the tape `resolved` is indexed by.
    for (v, r) in resolved.iter().enumerate() {
        if let Some((base, _)) = r
            && slots_of.contains_key(base)
            && !address_live.contains(base)
        {
            func.insts[v] = Inst::Imm(0);
        }
    }
    for &(id, base) in &dead_reads {
        if slots_of.contains_key(&base) && !address_live.contains(&base) {
            func.insts[id as usize] = Inst::Imm(0);
        }
    }
    // A fully split over-aligned object (C11 6.7.5) has no storage left to
    // place: its fields are at most a machine word wide and live in plain
    // slots, so its region record goes, and the region with the last one.
    func.over_aligned
        .retain(|m| !slots_of.contains_key(&m.slot) || address_live.contains(&m.slot));
    if func.over_aligned.is_empty() {
        func.frame_align = 0;
        func.realign_region_bytes = 0;
    }
    if !expand.is_empty() {
        expand_writes(func, &expand);
    }
    let splits = slots_of
        .into_iter()
        .map(|(base, assigned)| Split {
            address_live: address_live.contains(&base),
            cells: cells_of[&base],
            base,
            keys: assigned.keys().copied().collect(),
            slots: assigned.into_values().collect(),
        })
        .collect();
    Round { splits, more }
}

/// Fold each field lying inside a wider one of 1, 2, 4 or 8 bytes into it,
/// returning the fields that took another; `None` when two overlap
/// otherwise.
fn fold_contained(fields: &mut BTreeMap<(i64, i64), FieldUse>) -> Option<BTreeSet<(i64, i64)>> {
    let mut keys: Vec<(i64, i64)> = fields.keys().copied().collect();
    keys.sort_by_key(|&(off, width)| (off, core::cmp::Reverse(width)));
    let mut outer: Option<(i64, i64)> = None;
    let mut folded = BTreeSet::new();
    for k in keys {
        match outer {
            Some(o) if k.0 + k.1 <= o.0 + o.1 => {
                if !matches!(o.1, 1 | 2 | 4 | 8) {
                    return None;
                }
                let u = fields.remove(&k)?;
                let into = fields.get_mut(&o)?;
                into.fp |= u.fp;
                into.int |= u.int;
                into.loads += u.loads;
                into.stores += u.stores;
                folded.insert(o);
            }
            Some(o) if k.0 < o.0 + o.1 => return None,
            _ => outer = Some(k),
        }
    }
    Some(folded)
}

/// The instructions an access `d` bytes into a folded field of `width`
/// bytes at `slot` becomes: the field read or written as an integer of its
/// width, a narrower read taken from its bytes, a `double` moved as its
/// bits, and a narrower store merged into the field.
fn canonical_access(inst: &Inst, slot: i64, d: i64, width: i64) -> Vec<Inst> {
    let (load, store) = copy_kinds(width, false);
    let read = Inst::LoadLocal {
        off: slot,
        disp: 0,
        kind: load,
        volatile: false,
    };
    let write = |value: ValueId| Inst::StoreLocal {
        off: slot,
        disp: 0,
        value,
        kind: store,
        volatile: false,
        nsw: false,
    };
    let bits = 8 * d;
    let at = |k: usize| SEQ + k as ValueId;
    match *inst {
        Inst::Load { kind, .. } => {
            let mut seq = alloc::vec![read];
            if kind == LoadKind::F64 {
                seq.push(Inst::FpCast {
                    kind: crate::c5::ir::FpCastKind::BitsFp,
                    value: at(0),
                });
                return seq;
            }
            if bits > 0 {
                seq.push(Inst::BinopI {
                    op: BinOp::Shru,
                    lhs: at(0),
                    rhs_imm: bits,
                });
            }
            let from = at(seq.len() - 1);
            let w = i64::from(kind.bytes());
            match kind {
                LoadKind::I8 | LoadKind::I16 | LoadKind::I32 => seq.push(Inst::Extend {
                    value: from,
                    kind,
                    nsw: false,
                }),
                _ if w + d < width => seq.push(Inst::BinopI {
                    op: BinOp::And,
                    lhs: from,
                    rhs_imm: (1i64 << (8 * w)) - 1,
                }),
                _ => {}
            }
            seq
        }
        Inst::Store { value, kind, .. } => {
            let w = i64::from(kind.object_bytes());
            if kind == StoreKind::F64 {
                return alloc::vec![
                    Inst::FpCast {
                        kind: crate::c5::ir::FpCastKind::FpBits,
                        value,
                    },
                    write(at(0)),
                ];
            }
            if w == width {
                return alloc::vec![write(value)];
            }
            let mask = (1i64 << (8 * w)) - 1;
            let mut seq = alloc::vec![
                read,
                Inst::BinopI {
                    op: BinOp::And,
                    lhs: at(0),
                    rhs_imm: !(mask << bits),
                },
                Inst::BinopI {
                    op: BinOp::And,
                    lhs: value,
                    rhs_imm: mask,
                },
            ];
            if bits > 0 {
                seq.push(Inst::BinopI {
                    op: BinOp::Shl,
                    lhs: at(2),
                    rhs_imm: bits,
                });
            }
            seq.push(Inst::Binop {
                op: BinOp::Or,
                lhs: at(1),
                rhs: at(seq.len() - 1),
            });
            seq.push(write(at(seq.len() - 1)));
            seq
        }
        _ => unreachable!("a field access"),
    }
}

/// Fields for the bytes a copy out reads that a block write defines and no
/// field names, as wide as the copy's and the writes' alignment allow, at
/// most a word; `None` past `limit` fields, which no register budget admits.
fn gap_fields(
    fields: &BTreeMap<(i64, i64), FieldUse>,
    writes: &[&BlockInit],
    copy: &CopyOut,
    limit: usize,
) -> Option<Vec<(i64, i64)>> {
    let end = copy.off + copy.size;
    let align = copy.align.max(1);
    let named = |p: i64| {
        fields
            .keys()
            .find(|&&(off, width)| off <= p && p < off + width)
            .map(|&(off, width)| off + width)
    };
    let under = |p: i64| {
        writes
            .iter()
            .filter(move |w| w.off <= p && p < w.off + w.size)
    };
    let mut out: Vec<(i64, i64)> = Vec::new();
    let mut p = copy.off;
    while p < end {
        if let Some(next) = named(p) {
            p = next;
            continue;
        }
        if under(p).next().is_none() {
            p = writes
                .iter()
                .map(|w| w.off)
                .filter(|&o| o > p)
                .min()
                .unwrap_or(end)
                .min(end);
            continue;
        }
        let fits = |w: i64| {
            w <= align
                && (p - copy.off) % w == 0
                && (p..p + w).all(|q| q < end && named(q).is_none() && under(q).next().is_some())
                && under(p).all(|x| w <= x.align && (p - x.off) % w == 0 && p + w <= x.off + x.size)
        };
        let w = [8, 4, 2].into_iter().find(|&w| fits(w)).unwrap_or(1);
        out.push((p, w));
        if out.len() > limit {
            return None;
        }
        p += w;
    }
    Some(out)
}

/// Local aggregates this pass may consider, as `base -> cells`. A base
/// repeated across disjoint scopes takes the smallest cell count so an
/// access is bounds-checked against every occupant. `None` when there is
/// nothing to do.
fn candidate_objects(func: &FunctionSsa) -> Option<BTreeMap<i64, i64>> {
    let mut cells_of: BTreeMap<i64, i64> = BTreeMap::new();
    for &(base, cells) in &func.multi_cell_slots {
        if base >= 0 || cells < 1 {
            continue;
        }
        cells_of
            .entry(base)
            .and_modify(|c| *c = (*c).min(cells))
            .or_insert(cells);
    }
    if cells_of.is_empty() {
        return None;
    }
    let pinned = pinned_slots(func);
    cells_of.retain(|&base, &mut cells| pinned.range(base..base + cells).next().is_none());
    if cells_of.is_empty() {
        None
    } else {
        Some(cells_of)
    }
}

/// Frame slots whose contents this pass cannot redirect, because
/// something other than the base-address expressions it rewrites reaches
/// the same storage: the emit and the callee ABI write some of it
/// without naming an instruction operand, and a direct slot access reads
/// or writes it under a second name. Redirecting only the address-based
/// accesses would leave the two views disagreeing -- or, for storage
/// with no store in the tape at all, promote an undefined value.
///
/// The set mirrors what `ssa::slot_coalesce` reserves and renumbers, the
/// one enumeration of every way a frame slot is named.
fn pinned_slots(func: &FunctionSsa) -> BTreeSet<i64> {
    let mut pinned: BTreeSet<i64> = BTreeSet::new();
    let mut add = |s: i64| {
        if s < 0 {
            pinned.insert(s);
        }
    };
    add(func.indirect_result_slot);
    for &s in &func.param_local_slots {
        add(s);
    }
    for inst in &func.insts {
        match inst {
            Inst::AllocaInit(off) | Inst::LoadLocal { off, .. } | Inst::StoreLocal { off, .. } => {
                add(*off)
            }
            Inst::Call { call, .. }
            | Inst::CallIndirect { call, .. }
            | Inst::CallExt { call, .. } => {
                let CallOperands { ret_slot_local, .. } = &**call;
                add(*ret_slot_local)
            }
            _ => {}
        }
    }
    pinned
}

/// Bytes `[off, off + width)` of the little-endian representation of
/// `k`, sign-extended to the register a store of that width reads.
fn sub_word(k: i64, off: i64, width: i64) -> i64 {
    if !(0..8).contains(&off) {
        return 0;
    }
    let shifted = ((k as u64) >> (8 * off as u32)) as i64;
    match width {
        1 => shifted as i8 as i64,
        2 => shifted as i16 as i64,
        4 => shifted as i32 as i64,
        _ => shifted,
    }
}

/// What one old instruction expands to: the original write when `keep`
/// -- an object a call still reads needs its storage written -- then the
/// slot store `mirror` names, taking the kept store's value, then the
/// per-field writes to slots in `copies` and through a copy's destination
/// in `outs`. All empty is a no-op: a write to a fully split object, or a
/// copy onto its own bytes.
#[derive(Default)]
struct Expansion {
    keep: bool,
    mirror: Option<(i64, StoreKind)>,
    copies: Vec<CopyField>,
    outs: Vec<CopyField>,
    /// The instructions an access becomes, the last taking its id; an
    /// operand at or past [`SEQ`] names the sequence's own earlier value.
    seq: Vec<Inst>,
}

/// The first operand id naming a value of an [`Expansion::seq`].
const SEQ: ValueId = ValueId::MAX - 64;

/// Replace each write named in `expand` with what it expands to,
/// renumbering the tape around the insertions.
fn expand_writes(func: &mut FunctionSsa, splits: &BTreeMap<u32, Expansion>) {
    let n = func.insts.len();
    let old_ranges: Vec<core::ops::Range<u32>> =
        func.blocks.iter().map(|b| b.inst_range.clone()).collect();
    // Layout first: an instruction's new id is the last id of its
    // replacement group, so the operand rewrite below reads a complete
    // map.
    let mut value_remap: Vec<ValueId> = alloc::vec![NO_VALUE; n];
    let mut next: u32 = 0;
    for range in &old_ranges {
        for old in range.start..range.end {
            next += group_len(splits, old);
            value_remap[old as usize] = next - 1;
        }
    }
    let total = next as usize;
    let remap = |v: ValueId| -> ValueId {
        match value_remap.get(v as usize) {
            Some(&new) if v != NO_VALUE => new,
            _ => v,
        }
    };

    let mut tape = crate::c5::codegen::ssa::tape::Rebuild::with_capacity(total);
    for (bi, range) in old_ranges.iter().enumerate() {
        let start = tape.next();
        for old in range.start..range.end {
            let loc = func.inst_src.get(old as usize).copied().unwrap_or_default();
            match splits.get(&old) {
                Some(e) if !e.seq.is_empty() => {
                    let first = tape.next();
                    for inst in &e.seq {
                        let mut inst = inst.clone();
                        inst.for_each_operand_mut(|v| {
                            *v = if *v >= SEQ && *v != NO_VALUE {
                                first + (*v - SEQ)
                            } else {
                                remap(*v)
                            };
                        });
                        tape.add(inst, loc, false);
                    }
                }
                Some(e) => {
                    let (src, dst) = match func.insts[old as usize] {
                        Inst::Mcpy { src, dst, .. } => (remap(src), remap(dst)),
                        _ => (NO_VALUE, NO_VALUE),
                    };
                    let mut kept_value = NO_VALUE;
                    if e.keep {
                        let mut inst = func.insts[old as usize].clone();
                        inst.for_each_operand_mut(|v| *v = remap(*v));
                        if let Inst::Store { value, .. } = inst {
                            kept_value = value;
                        }
                        tape.keep(func, old, inst);
                    }
                    if let Some((slot, kind)) = e.mirror {
                        let mirror = Inst::StoreLocal {
                            off: slot,
                            disp: 0,
                            value: kept_value,
                            kind,
                            volatile: false,
                            nsw: false,
                        };
                        tape.add(mirror, loc, false);
                    }
                    for c in &e.copies {
                        let (addr, disp) = (src, c.off as i32);
                        let read = match (c.imm, c.from) {
                            (Some(k), _) => Inst::Imm(k),
                            (None, Some(off)) => Inst::LoadLocal {
                                off,
                                disp: 0,
                                kind: c.load,
                                volatile: false,
                            },
                            (None, None) => Inst::Load {
                                addr,
                                disp,
                                kind: c.load,
                                volatile: false,
                                align: 0,
                                pc_rel: false,
                            },
                        };
                        let loaded = tape.add(read, loc, c.store == StoreKind::F32);
                        let write = Inst::StoreLocal {
                            off: c.slot,
                            disp: 0,
                            value: loaded,
                            kind: c.store,
                            volatile: false,
                            nsw: false,
                        };
                        tape.add(write, loc, false);
                    }
                    for c in &e.outs {
                        let read = Inst::LoadLocal {
                            off: c.slot,
                            disp: 0,
                            kind: c.load,
                            volatile: false,
                        };
                        let loaded = tape.add(read, loc, c.load == LoadKind::F32);
                        let (addr, disp) = (dst, c.off as i32);
                        let write = Inst::Store {
                            addr,
                            disp,
                            value: loaded,
                            kind: c.store,
                            volatile: false,
                            align: 0,
                            pc_rel: false,
                        };
                        tape.add(write, loc, false);
                    }
                    if !e.keep && e.mirror.is_none() && e.copies.is_empty() && e.outs.is_empty() {
                        tape.add(Inst::Imm(0), loc, false);
                    }
                }
                None => {
                    let mut inst = func.insts[old as usize].clone();
                    inst.for_each_operand_mut(|v| *v = remap(*v));
                    tape.keep(func, old, inst);
                }
            }
        }
        func.blocks[bi].inst_range = start..tape.next();
    }
    for block in func.blocks.iter_mut() {
        block.terminator.for_each_operand_mut(|v| *v = remap(*v));
    }
    tape.install(func);
}

/// Instruction count an old tape position expands to.
fn group_len(splits: &BTreeMap<u32, Expansion>, old: u32) -> u32 {
    match splits.get(&old) {
        Some(e) if !e.seq.is_empty() => e.seq.len() as u32,
        Some(e) => {
            let moves = 2 * (e.copies.len() + e.outs.len());
            (u32::from(e.keep) + u32::from(e.mirror.is_some()) + moves as u32).max(1)
        }
        None => 1,
    }
}

/// Load / store kinds moving `width` bytes of a field, FP when `fp`.
fn copy_kinds(width: i64, fp: bool) -> (LoadKind, StoreKind) {
    match (width, fp) {
        (4, true) => (LoadKind::F32, StoreKind::F32),
        (8, true) => (LoadKind::F64, StoreKind::F64),
        (1, _) => (LoadKind::U8, StoreKind::I8),
        (2, _) => (LoadKind::U16, StoreKind::I16),
        (4, _) => (LoadKind::U32, StoreKind::I32),
        _ => (LoadKind::I64, StoreKind::I64),
    }
}

/// Whether every access to the `(off, width)` field of `base` is FP.
fn field_is_fp(
    fields_of: &BTreeMap<i64, BTreeMap<(i64, i64), FieldUse>>,
    base: i64,
    off: i64,
    width: i64,
) -> bool {
    fields_of
        .get(&base)
        .and_then(|fields| fields.get(&(off, width)))
        .is_some_and(|u| u.fp && !u.int)
}

/// Whether copy `c` into `to` can move field slot to field slot: neither end
/// keeps its storage for a call, and the fields of both inside the copied span
/// match in relative offset, width and register class.
fn same_fields(
    fields_of: &BTreeMap<i64, BTreeMap<(i64, i64), FieldUse>>,
    address_live: &BTreeSet<i64>,
    c: &CopyOut,
    to: i64,
) -> bool {
    let inside = |base: i64, from: i64| {
        (fields_of.get(&base).into_iter().flatten())
            .filter(move |((off, width), _)| *off >= from && off + width <= from + c.size)
            .map(move |(&(off, width), u)| (off - from, width, u.fp && !u.int))
    };
    !address_live.contains(&c.base)
        && !address_live.contains(&to)
        && inside(c.base, c.off).eq(inside(to, 0))
}

/// Resolve `v` to `(base_slot, byte_offset)` when it is a `LocalAddr`
/// plus a chain of constant Add / Sub, else `None`. Memoised; `state`
/// holds 0 (unvisited), 1 (in progress -- a cycle, treated as None), or
/// 2 (done).
fn resolve_addr(
    insts: &[Inst],
    v: ValueId,
    state: &mut [u8],
    resolved: &mut [Option<(i64, i64)>],
) -> Option<(i64, i64)> {
    resolve_base(insts, v, state, resolved, false)
}

/// Resolve `v` to `(root, byte offset)` when it is an address expression
/// built from a root through constant `Add` / `Sub`. The root is a
/// `LocalAddr`'s slot, or -- under `param_root` -- a `ParamRef`'s
/// parameter index.
fn resolve_base(
    insts: &[Inst],
    v: ValueId,
    state: &mut [u8],
    resolved: &mut [Option<(i64, i64)>],
    param_root: bool,
) -> Option<(i64, i64)> {
    let vi = v as usize;
    if vi >= insts.len() {
        return None;
    }
    match state[vi] {
        1 => return None,
        2 => return resolved[vi],
        _ => {}
    }
    state[vi] = 1;
    let imm = |id: ValueId| -> Option<i64> {
        match insts.get(id as usize) {
            Some(Inst::Imm(k)) => Some(*k),
            _ => None,
        }
    };
    let r = match &insts[vi] {
        Inst::LocalAddr(s) if !param_root => Some((*s, 0)),
        Inst::ParamRef { idx, .. } if param_root => Some((*idx as i64, 0)),
        Inst::BinopI {
            op: BinOp::Add,
            lhs,
            rhs_imm,
        } => resolve_base(insts, *lhs, state, resolved, param_root).map(|(s, o)| (s, o + *rhs_imm)),
        Inst::BinopI {
            op: BinOp::Sub,
            lhs,
            rhs_imm,
        } => resolve_base(insts, *lhs, state, resolved, param_root).map(|(s, o)| (s, o - *rhs_imm)),
        Inst::Binop {
            op: BinOp::Add,
            lhs,
            rhs,
        } => {
            if let Some(c) = imm(*rhs) {
                resolve_base(insts, *lhs, state, resolved, param_root).map(|(s, o)| (s, o + c))
            } else if let Some(c) = imm(*lhs) {
                resolve_base(insts, *rhs, state, resolved, param_root).map(|(s, o)| (s, o + c))
            } else {
                None
            }
        }
        Inst::Binop {
            op: BinOp::Sub,
            lhs,
            rhs,
        } => {
            if let Some(c) = imm(*rhs) {
                resolve_base(insts, *lhs, state, resolved, param_root).map(|(s, o)| (s, o - c))
            } else {
                None
            }
        }
        _ => None,
    };
    state[vi] = 2;
    resolved[vi] = r;
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c5::ir::{Block, Terminator};

    /// The pass over one function with no other function in view: every
    /// call parameter is opaque, which is what the pre-footprint
    /// admission did.
    fn split_objects(func: &mut FunctionSsa, budget: usize) -> Vec<Split> {
        super::split_objects(
            func,
            regs(budget),
            &FootprintMap::new(),
            &BTreeSet::new(),
            &BTreeMap::new(),
        )
        .splits
    }

    fn run(func: &mut FunctionSsa, budget: usize) -> Vec<i64> {
        super::run(func, regs(budget), &FootprintMap::new())
    }

    fn regs(usable: usize) -> Budget {
        Budget {
            usable,
            caller: usable,
        }
    }

    fn func(insts: Vec<Inst>, term: Terminator, multi_cell: Vec<(i64, i64)>) -> FunctionSsa {
        let n = insts.len() as u32;
        FunctionSsa {
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); insts.len()],
            f32_values: alloc::vec![false; insts.len()].into(),
            insts: insts.into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n,
                terminator: term,
            }]
            .into(),
            multi_cell_slots: multi_cell,
            locals: 4,
            ..FunctionSsa::default()
        }
    }

    /// A 16-byte object of two integer eightbytes passed by value to an
    /// external call, after `extra`.
    fn passed_object(extra: Vec<Inst>) -> FunctionSsa {
        let mut insts = alloc::vec![
            Inst::LocalAddr(-2),
            Inst::Imm(7),
            store(0, 1),
            Inst::Store {
                addr: 0,
                disp: 8,
                value: 1,
                kind: StoreKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            },
        ];
        insts.extend(extra);
        insts.push(Inst::CallExt {
            binding_idx: 0,
            call: CallOperands {
                args: alloc::vec![0],
                fp_arg_mask: crate::c5::ir::FpMask::EMPTY,
                low_word_args: 0,
                arg_widths: crate::c5::ir::ArgWidths::default(),
                fp_return: false,
                arg_aggs: alloc::vec![Some(0)],
                ret_agg: None,
                ret_slot_local: 0,
                ..Default::default()
            }
            .into(),
        });
        let mut f = func(insts, Terminator::Return(None), alloc::vec![(-2, 2)]);
        f.agg_descs = alloc::vec![crate::c5::ir::AggDesc {
            size: 16,
            align: 8,
            member_align: 8,
            fields: Vec::new(),
            homogeneous: None,
            vector: false,
        }];
        f
    }

    /// An object only written and passed by value takes no argument copy:
    /// the copy would move the bytes the call's transfer moves. A call
    /// taking thousands of call results compiled for minutes under the
    /// two-register caps while sroa split them a few per round. An object
    /// also read is copied.
    #[test]
    fn only_an_object_read_besides_its_call_takes_an_argument_copy() {
        let mut f = passed_object(Vec::new());
        assert!(copy_arguments(&mut f).is_empty());
        let mut f = passed_object(alloc::vec![load(0)]);
        assert_eq!(copy_arguments(&mut f).len(), 1);
    }

    fn store(addr: ValueId, value: ValueId) -> Inst {
        Inst::Store {
            addr,
            disp: 0,
            value,
            kind: StoreKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        }
    }
    fn load(addr: ValueId) -> Inst {
        Inst::Load {
            addr,
            disp: 0,
            kind: LoadKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        }
    }
    fn add_imm(lhs: ValueId, k: i64) -> Inst {
        Inst::BinopI {
            op: BinOp::Add,
            lhs,
            rhs_imm: k,
        }
    }

    /// Two-element local array `a` at base slot -2: a[0]=v0 via
    /// LocalAddr(-2), a[1]=v3 via LocalAddr(-2)+8, then read back.
    fn two_elem_array() -> FunctionSsa {
        let insts = alloc::vec![
            Inst::Imm(5),        // v0
            Inst::LocalAddr(-2), // v1
            store(1, 0),         // v2  a[0] = 5
            Inst::Imm(7),        // v3
            Inst::LocalAddr(-2), // v4
            add_imm(4, 8),       // v5  &a[1]
            store(5, 3),         // v6  a[1] = 7
            Inst::LocalAddr(-2), // v7
            load(7),             // v8  a[0]
            Inst::LocalAddr(-2), // v9
            add_imm(9, 8),       // v10 &a[1]
            load(10),            // v11 a[1]
            Inst::Binop {
                op: BinOp::Add,
                lhs: 8,
                rhs: 11,
            }, // v12 a[0] + a[1]
        ];
        func(insts, Terminator::Return(Some(12)), alloc::vec![(-2, 2)])
    }

    #[test]
    fn const_index_array_splits_and_promotes() {
        let mut f = two_elem_array();
        let promoted = run(&mut f, 64);
        assert_eq!(promoted, alloc::vec![-2], "the array's base slot promotes");
        assert!(
            !f.insts.iter().any(|i| matches!(
                i,
                Inst::StoreLocal {
                    disp: 0,
                    off: -2 | -1,
                    ..
                }
            )),
            "promoted stores are neutralized"
        );
    }

    #[test]
    fn dead_local_addr_neutralized() {
        let mut f = two_elem_array();
        let split = split_objects(&mut f, 64);
        assert_eq!(split.len(), 1);
        assert_eq!(
            (split[0].base, split[0].slots.clone()),
            (-2, alloc::vec![-2, -1])
        );
        // Store/Load rewritten to per-element slots (-2 for a[0], -1 for a[1]).
        assert!(matches!(
            f.insts[2],
            Inst::StoreLocal {
                disp: 0,
                off: -2,
                ..
            }
        ));
        assert!(matches!(
            f.insts[6],
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                ..
            }
        ));
        assert!(matches!(
            f.insts[8],
            Inst::LoadLocal {
                disp: 0,
                off: -2,
                ..
            }
        ));
        assert!(matches!(
            f.insts[11],
            Inst::LoadLocal {
                disp: 0,
                off: -1,
                ..
            }
        ));
        // Base-address instructions (LocalAddr + Add) neutralized.
        for id in [1usize, 4, 5, 7, 9, 10] {
            assert!(
                matches!(f.insts[id], Inst::Imm(0)),
                "address expr v{id} must be neutralized, got {:?}",
                f.insts[id]
            );
        }
    }

    #[test]
    fn over_budget_object_not_split() {
        // The two-element array needs 2 register slots; a budget of 1
        // leaves it memory-resident (the re-run would spill it back).
        let mut f = two_elem_array();
        let before = alloc::format!("{:?}", f.insts);
        let split = split_objects(&mut f, 1);
        assert!(split.is_empty(), "over-budget object must not split");
        assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
    }

    /// Two objects whose joint demand exceeds the budget while each fits it
    /// split in one round: the budget bounds what one object's fields take.
    #[test]
    fn budget_bounds_each_object_not_the_round() {
        let mut insts = two_elem_array().insts;
        let k = insts.len() as ValueId;
        // One-cell object at -3: store then load one 8-byte field.
        insts.push(Inst::Imm(9)); //          v13
        insts.push(Inst::LocalAddr(-3)); //   v14
        insts.push(store(k + 1, k)); //       v15
        insts.push(Inst::LocalAddr(-3)); //   v16
        insts.push(load(k + 3)); //           v17
        insts.push(Inst::Binop {
            op: BinOp::Add,
            lhs: 12,
            rhs: k + 4,
        }); //                                v18
        let mut f = func(
            insts.to_vec(),
            Terminator::Return(Some(k + 5)),
            alloc::vec![(-2, 2), (-3, 1)],
        );
        let split = split_objects(&mut f, 2);
        assert_eq!(
            split
                .iter()
                .map(|s| (s.base, s.slots.clone()))
                .collect::<Vec<_>>(),
            alloc::vec![(-3, alloc::vec![-3]), (-2, alloc::vec![-2, -1])],
            "each object fits the budget on its own"
        );
    }

    /// A 4-byte load or store at `disp` through the address `addr`.
    fn load32(addr: ValueId, disp: i32) -> Inst {
        Inst::Load {
            addr,
            disp,
            kind: LoadKind::I32,
            volatile: false,
            align: 0,
            pc_rel: false,
        }
    }
    /// A float load of the bytes at `disp`: read where an integer store
    /// writes, the type pun keeps its field in the frame.
    fn pun(addr: ValueId, disp: i32, kind: LoadKind) -> Inst {
        Inst::Load {
            addr,
            disp,
            kind,
            volatile: false,
            align: 0,
            pc_rel: false,
        }
    }
    fn store32(addr: ValueId, disp: i32, value: ValueId) -> Inst {
        Inst::Store {
            addr,
            disp,
            value,
            kind: StoreKind::I32,
            volatile: false,
            align: 0,
            pc_rel: false,
        }
    }

    /// Two 4-byte fields share one cell, so they take fresh slots. Both are
    /// read as floats and stay in the frame after the mem2reg re-run, two
    /// cells for an object of one: the retry leaves both in the object,
    /// which has nothing left to give up, and the round's other object
    /// promotes.
    #[test]
    fn fields_stranded_past_the_object_size_stay_in_it() {
        let mut insts = two_elem_array().insts;
        let k = insts.len() as ValueId;
        insts.push(Inst::LocalAddr(-3)); // k
        insts.push(Inst::Imm(9)); //         k+1
        insts.push(pun(k, 0, LoadKind::F32)); // k+2
        insts.push(pun(k, 4, LoadKind::F32)); // k+3
        insts.push(store32(k, 0, k + 1)); // k+4
        insts.push(store32(k, 4, k + 1)); // k+5
        insts.push(Inst::Binop {
            op: BinOp::Add,
            lhs: k + 2,
            rhs: k + 3,
        }); //                               k+6
        insts.push(Inst::Binop {
            op: BinOp::Add,
            lhs: 12,
            rhs: k + 6,
        }); //                               k+7
        let mut f = func(
            insts.to_vec(),
            Terminator::Return(Some(k + 7)),
            alloc::vec![(-2, 2), (-3, 1)],
        );
        let promoted = run(&mut f, 64);
        assert_eq!(promoted, alloc::vec![-2], "the array still promotes");
        assert!(
            matches!(f.insts[k as usize], Inst::LocalAddr(-3))
                && matches!(f.insts[k as usize + 2], Inst::Load { .. })
                && matches!(f.insts[k as usize + 4], Inst::Store { .. }),
            "the object keeps its memory accesses: {:?}",
            f.insts
        );
    }

    /// One field of a one-cell object stays in a fresh slot and the other
    /// is lifted: a cell for an object of one, so the retry leaves the first
    /// field in the object and moves only the second.
    #[test]
    fn a_stranded_field_stays_in_its_object() {
        let insts = alloc::vec![
            Inst::LocalAddr(-2),      // v0
            Inst::Imm(9),             // v1
            pun(0, 0, LoadKind::F32), // v2
            store32(0, 4, 1),         // v3
            load32(0, 4),             // v4
            store32(0, 0, 1),         // v5
            Inst::Binop {
                op: BinOp::Add,
                lhs: 2,
                rhs: 4,
            }, // v6
        ];
        let mut f = func(insts, Terminator::Return(Some(6)), alloc::vec![(-2, 1)]);
        let promoted = run(&mut f, 64);
        assert!(promoted.is_empty(), "the object keeps its storage");
        assert!(
            matches!(f.insts[0], Inst::LocalAddr(-2))
                && matches!(f.insts[2], Inst::Load { disp: 0, .. })
                && matches!(f.insts[6], Inst::Binop { lhs: 2, rhs: 1, .. }),
            "the stranded field reads memory, the other its stored value: {:?}",
            f.insts
        );
    }

    /// A field read before any store holds an indeterminate value there,
    /// which mem2reg supplies: both fields lift and the object goes.
    #[test]
    fn a_field_read_before_any_store_lifts_with_its_object() {
        let insts = alloc::vec![
            Inst::LocalAddr(-2), // v0
            Inst::Imm(9),        // v1
            load32(0, 0),        // v2
            store32(0, 4, 1),    // v3
            load32(0, 4),        // v4
            store32(0, 0, 1),    // v5
            Inst::Binop {
                op: BinOp::Add,
                lhs: 2,
                rhs: 4,
            }, // v6
        ];
        let mut f = func(insts, Terminator::Return(Some(6)), alloc::vec![(-2, 1)]);
        assert_eq!(run(&mut f, 64), alloc::vec![-2]);
        assert!(
            matches!(f.insts[2], Inst::Undef)
                && matches!(f.insts[6], Inst::Binop { lhs: 2, rhs: 1, .. }),
            "{:?}",
            f.insts
        );
    }

    /// A two-cell object with one field left in a fresh slot and two lifted
    /// frees more cells than it keeps: the split stands.
    #[test]
    fn a_stranded_field_within_the_object_size_keeps_the_split() {
        let insts = alloc::vec![
            Inst::LocalAddr(-2),      // v0
            Inst::Imm(9),             // v1
            pun(0, 0, LoadKind::F32), // v2
            store32(0, 4, 1),         // v3
            add_imm(0, 8),            // v4
            store(4, 1),              // v5
            load32(0, 4),             // v6
            load(4),                  // v7
            store32(0, 0, 1),         // v8
            Inst::Binop {
                op: BinOp::Add,
                lhs: 2,
                rhs: 6,
            }, // v9
            Inst::Binop {
                op: BinOp::Add,
                lhs: 9,
                rhs: 7,
            }, // v10
        ];
        let mut f = func(insts, Terminator::Return(Some(10)), alloc::vec![(-2, 2)]);
        let promoted = run(&mut f, 64);
        assert!(promoted.is_empty(), "one field stays in the frame");
        assert!(
            matches!(f.insts[0], Inst::Imm(0))
                && matches!(f.insts[2], Inst::LoadLocal { disp: 0,  off, .. } if off < -4),
            "the object gives up its storage and the stranded field reads its slot: {:?}",
            f.insts
        );
    }

    /// A field on its object's own cell that mem2reg leaves in the frame
    /// keeps the split: the slot names the storage the field already had.
    #[test]
    fn own_cell_left_in_the_frame_keeps_its_split() {
        let insts = alloc::vec![
            Inst::LocalAddr(-2),      // v0
            pun(0, 0, LoadKind::F32), // v1
            Inst::Imm(3),             // v2
            store32(0, 0, 2),         // v3
        ];
        let mut f = func(insts, Terminator::Return(Some(1)), alloc::vec![(-2, 1)]);
        let promoted = run(&mut f, 64);
        assert!(promoted.is_empty(), "nothing is lifted");
        assert!(
            matches!(
                f.insts[1],
                Inst::LoadLocal {
                    disp: 0,
                    off: -2,
                    ..
                }
            ) && matches!(
                f.insts[3],
                Inst::StoreLocal {
                    disp: 0,
                    off: -2,
                    ..
                }
            ),
            "the field reads and writes its cell: {:?}",
            f.insts
        );
    }

    #[test]
    fn runtime_index_object_not_split() {
        // a[0]=v0 (constant), then a load at a runtime offset.
        let insts = alloc::vec![
            Inst::Imm(5),        // v0
            Inst::LocalAddr(-2), // v1
            store(1, 0),         // v2 a[0]=5
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            }, // v3 runtime k
            Inst::LocalAddr(-2), // v4
            Inst::Binop {
                op: BinOp::Add,
                lhs: 4,
                rhs: 3,
            }, // v5 &a[k] (runtime)
            load(5),             // v6
        ];
        let mut f = func(insts, Terminator::Return(Some(6)), alloc::vec![(-2, 2)]);
        let before = alloc::format!("{:?}", f.insts);
        let split = split_objects(&mut f, 64);
        assert!(split.is_empty(), "runtime-index object must not split");
        assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
    }

    #[test]
    fn escaped_address_object_not_split() {
        // Const-index stores plus the base address escaping through the
        // terminator: the whole object must stay memory-resident.
        let insts = alloc::vec![
            Inst::Imm(5),        // v0
            Inst::LocalAddr(-2), // v1
            store(1, 0),         // v2 a[0]=5
            Inst::LocalAddr(-2), // v3 escapes below
        ];
        let mut f = func(insts, Terminator::Return(Some(3)), alloc::vec![(-2, 2)]);
        let before = alloc::format!("{:?}", f.insts);
        let split = split_objects(&mut f, 64);
        assert!(split.is_empty(), "escaped-address object must not split");
        assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
    }

    #[test]
    fn function_without_candidate_objects_untouched() {
        // No multi-cell locals: nothing to scalarize, and the mem2reg
        // re-run never fires.
        let insts = alloc::vec![
            Inst::Imm(1),
            Inst::LoadLocal {
                disp: 0,
                off: 2,
                kind: LoadKind::I64,
                volatile: false,
            },
        ];
        let mut f = func(insts, Terminator::Return(Some(1)), alloc::vec![]);
        let before = alloc::format!("{:?}", f.insts);
        let promoted = run(&mut f, 64);
        assert!(promoted.is_empty());
        assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
    }

    /// A struct with a 4-byte member at offset 0 and an 8-byte member at
    /// offset 8: the fields are not slot-pitch aligned as a group, so
    /// each takes a fresh slot.
    #[test]
    fn sub_word_fields_take_fresh_slots() {
        let insts = alloc::vec![
            Inst::Imm(3),        // v0
            Inst::LocalAddr(-4), // v1
            Inst::Store {
                addr: 1,
                disp: 0,
                value: 0,
                kind: StoreKind::I32,
                volatile: false,
                align: 0,
                pc_rel: false
            }, // v2 s.state = 3
            Inst::LocalAddr(-4), // v3
            Inst::Load {
                addr: 3,
                disp: 0,
                kind: LoadKind::U32,
                volatile: false,
                align: 0,
                pc_rel: false
            }, // v4 s.state
        ];
        let mut f = func(insts, Terminator::Return(Some(4)), alloc::vec![(-4, 4)]);
        let split = split_objects(&mut f, 64);
        assert_eq!(split.len(), 1, "the struct splits");
        // Offset 0 is a lone 8-aligned field, so it reuses cell 0.
        assert!(matches!(
            f.insts[2],
            Inst::StoreLocal {
                disp: 0,
                off: -4,
                kind: StoreKind::I32,
                ..
            }
        ));
        assert!(matches!(
            f.insts[4],
            Inst::LoadLocal {
                disp: 0,
                off: -4,
                kind: LoadKind::U32,
                ..
            }
        ));
    }

    /// A one-cell aggregate splits and promotes end to end: both
    /// members are lifted and the base slot is reported fully promoted.
    #[test]
    fn one_cell_aggregate_promotes_through_run() {
        let insts = alloc::vec![
            Inst::Imm(1),        // v0
            Inst::LocalAddr(-2), // v1
            Inst::Store {
                addr: 1,
                disp: 0,
                value: 0,
                kind: StoreKind::I32,
                volatile: false,
                align: 0,
                pc_rel: false
            }, // v2
            Inst::Imm(2),        // v3
            Inst::LocalAddr(-2), // v4
            Inst::Store {
                addr: 4,
                disp: 4,
                value: 3,
                kind: StoreKind::I32,
                volatile: false,
                align: 0,
                pc_rel: false
            }, // v5
            Inst::LocalAddr(-2), // v6
            Inst::Load {
                addr: 6,
                disp: 0,
                kind: LoadKind::U32,
                volatile: false,
                align: 0,
                pc_rel: false
            }, // v7
            Inst::LocalAddr(-2), // v8
            Inst::Load {
                addr: 8,
                disp: 4,
                kind: LoadKind::U32,
                volatile: false,
                align: 0,
                pc_rel: false
            }, // v9
            Inst::Binop {
                op: BinOp::Add,
                lhs: 7,
                rhs: 9,
            }, // v10
        ];
        let mut f = func(insts, Terminator::Return(Some(10)), alloc::vec![(-2, 1)]);
        let promoted = run(&mut f, 64);
        assert_eq!(promoted, alloc::vec![-2], "the one-cell base promotes");
        assert!(
            !f.insts
                .iter()
                .any(|i| matches!(i, Inst::Store { .. } | Inst::StoreLocal { disp: 0, .. })),
            "no member store survives: {:?}",
            f.insts
        );
        // The re-run forwarded both member loads to the stored values.
        assert!(
            f.insts.iter().any(|i| matches!(
                i,
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: 0,
                    rhs: 3,
                }
            )),
            "the sum reads the stored values directly: {:?}",
            f.insts
        );
    }

    /// Two fields inside one 8-byte cell cannot reuse the object's
    /// storage; both take fresh slots below the existing frame.
    #[test]
    fn fields_sharing_a_cell_take_fresh_slots() {
        let insts = alloc::vec![
            Inst::Imm(1),        // v0
            Inst::LocalAddr(-2), // v1
            Inst::Store {
                addr: 1,
                disp: 0,
                value: 0,
                kind: StoreKind::I32,
                volatile: false,
                align: 0,
                pc_rel: false
            }, // v2
            Inst::LocalAddr(-2), // v3
            Inst::Store {
                addr: 3,
                disp: 4,
                value: 0,
                kind: StoreKind::I32,
                volatile: false,
                align: 0,
                pc_rel: false
            }, // v4
            Inst::LocalAddr(-2), // v5
            Inst::Load {
                addr: 5,
                disp: 4,
                kind: LoadKind::I32,
                volatile: false,
                align: 0,
                pc_rel: false
            }, // v6
        ];
        let mut f = func(insts, Terminator::Return(Some(6)), alloc::vec![(-2, 1)]);
        let split = split_objects(&mut f, 64);
        assert_eq!(split.len(), 1);
        let slots = &split[0].slots;
        assert!(
            slots.iter().all(|&s| s < -4),
            "fields sharing a cell take fresh slots, got {slots:?}"
        );
    }

    /// A narrower access inside a field reads the field's low bytes: the
    /// 4-byte load of an 8-byte store's bytes is the sign extension of the
    /// field's value.
    #[test]
    fn a_narrower_access_inside_a_field_reads_its_bytes() {
        let insts = alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            }, // v0
            Inst::LocalAddr(-2), // v1
            store(1, 0),         // v2 8-byte store at 0
            Inst::LocalAddr(-2), // v3
            Inst::Load {
                addr: 3,
                disp: 0,
                kind: LoadKind::I32,
                volatile: false,
                align: 0,
                pc_rel: false
            }, // v4 4-byte load at 0
        ];
        let mut f = func(insts, Terminator::Return(Some(4)), alloc::vec![(-2, 1)]);
        let split = split_objects(&mut f, 64);
        assert_eq!(split.len(), 1, "{:?}", f.insts);
        let Terminator::Return(Some(r)) = f.blocks[0].terminator else {
            panic!("{:?}", f.insts)
        };
        let Inst::Extend {
            value,
            kind: LoadKind::I32,
            ..
        } = f.insts[r as usize]
        else {
            panic!("{:?}", f.insts)
        };
        assert!(
            matches!(
                f.insts[value as usize],
                Inst::LoadLocal {
                    kind: LoadKind::I64,
                    ..
                }
            ),
            "{:?}",
            f.insts
        );
    }

    /// An access reaching past the field it starts in leaves the object in
    /// memory: the fields do not partition it.
    #[test]
    fn overlapping_widths_not_split() {
        let insts = alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64
            }, // v0
            Inst::LocalAddr(-2), // v1
            store(1, 0),         // v2 8-byte store at 0
            Inst::LocalAddr(-2), // v3
            Inst::Load {
                addr: 3,
                disp: 6,
                kind: LoadKind::I32,
                volatile: false,
                align: 0,
                pc_rel: false
            }, // v4 4-byte load at 6
        ];
        let mut f = func(insts, Terminator::Return(Some(4)), alloc::vec![(-2, 2)]);
        let before = alloc::format!("{:?}", f.insts);
        let split = split_objects(&mut f, 64);
        assert!(split.is_empty(), "overlapping widths must not split");
        assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
    }

    /// A store of an immediate spanning a narrower field is
    /// object-granularity initialization -- what an aggregate's zero
    /// fill emits per cell -- and decomposes into a store of the bytes
    /// that land on each field, which is what lets the object split.
    #[test]
    fn constant_fill_over_a_narrower_field_splits() {
        let insts = alloc::vec![
            Inst::Imm(0x9abc_def0_1234_5678u64 as i64), // v0
            Inst::LocalAddr(-2),                        // v1
            store(1, 0),                                // v2 8-byte fill at 0
            Inst::LocalAddr(-2),                        // v3
            Inst::Load {
                addr: 3,
                disp: 0,
                kind: LoadKind::I32,
                volatile: false,
                align: 0,
                pc_rel: false
            }, // v4 4-byte load at 0
            Inst::Load {
                addr: 3,
                disp: 4,
                kind: LoadKind::I32,
                volatile: false,
                align: 0,
                pc_rel: false
            }, // v5 4-byte load at 4
            Inst::Binop {
                op: BinOp::Add,
                lhs: 4,
                rhs: 5,
            }, // v6
        ];
        let mut f = func(insts, Terminator::Return(Some(6)), alloc::vec![(-2, 1)]);
        let split = split_objects(&mut f, 64);
        assert_eq!(split.len(), 1, "the fill must not block the split");
        // The fill became one immediate + store per field, little-endian:
        // the low word to the field at 0, the high word to the field at 4.
        let imms: Vec<i64> = f
            .insts
            .iter()
            .filter_map(|i| match i {
                Inst::Imm(k) => Some(*k),
                _ => None,
            })
            .collect();
        assert!(
            imms.contains(&0x1234_5678) && imms.contains(&(0x9abc_def0u32 as i32 as i64)),
            "each field takes the bytes of the constant that land on it: {imms:x?}"
        );
        assert!(
            !f.insts.iter().any(|i| matches!(i, Inst::Store { .. })),
            "no address-based store survives the split"
        );
    }

    /// A store of an immediate that is itself a field keeps its width:
    /// demotion is for a store spanning more than one field, so an
    /// ordinary constant member assignment stays a plain access.
    #[test]
    fn constant_store_matching_a_field_stays_an_access() {
        let insts = alloc::vec![
            Inst::Imm(7),        // v0
            Inst::LocalAddr(-2), // v1
            store(1, 0),         // v2 8-byte store at 0
            Inst::LocalAddr(-2), // v3
            load(3),             // v4 8-byte load at 0
        ];
        let mut f = func(insts, Terminator::Return(Some(4)), alloc::vec![(-2, 1)]);
        let split = split_objects(&mut f, 64);
        assert_eq!(split.len(), 1);
        assert!(
            f.insts.iter().any(|i| matches!(
                i,
                Inst::StoreLocal {
                    disp: 0,
                    value: 0,
                    kind: StoreKind::I64,
                    ..
                }
            )),
            "the store keeps its own value and width: {:?}",
            f.insts
        );
    }

    /// A template `Mcpy` filling the object decomposes into a per-field
    /// load from the template plus a store to the field slot.
    #[test]
    fn block_initializer_splits_into_field_copies() {
        let insts = alloc::vec![
            Inst::LocalAddr(-2), // v0
            Inst::ImmData(64),   // v1
            Inst::Mcpy {
                dst: 0,
                src: 1,
                size: 16,
                align: 8
            }, // v2
            Inst::LocalAddr(-2), // v3
            Inst::Load {
                addr: 3,
                disp: 8,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            }, // v4
        ];
        let mut f = func(insts, Terminator::Return(Some(4)), alloc::vec![(-2, 2)]);
        let split = split_objects(&mut f, 64);
        assert_eq!(split.len(), 1, "the initialized object splits");
        // The Mcpy became one load/store pair for the single live field.
        let pairs: Vec<_> = f
            .insts
            .iter()
            .enumerate()
            .filter(|(_, i)| matches!(i, Inst::StoreLocal { disp: 0, .. }))
            .collect();
        assert_eq!(pairs.len(), 1, "one field copy, got {:?}", f.insts);
        let (si, _) = pairs[0];
        assert!(
            matches!(
                f.insts[si - 1],
                Inst::Load {
                    addr: 1,
                    disp: 8,
                    kind: LoadKind::I64,
                    ..
                }
            ),
            "field copy reads the template at the field offset, got {:?}",
            f.insts[si - 1]
        );
        // The block range covers the grown tape.
        assert_eq!(f.blocks[0].inst_range, 0..f.insts.len() as u32);
    }

    /// A field past the displacement a byte load encodes keeps it; the
    /// emitter picks the address form.
    #[test]
    fn far_field_copy_reads_at_its_displacement() {
        let insts = alloc::vec![
            Inst::LocalAddr(-1126), // v0
            Inst::ImmData(64),      // v1
            Inst::Mcpy {
                dst: 0,
                src: 1,
                size: 9004,
                align: 4
            }, // v2
            Inst::LocalAddr(-1126), // v3
            Inst::Load {
                addr: 3,
                disp: 8192,
                kind: LoadKind::U8,
                volatile: false,
                align: 0,
                pc_rel: false
            }, // v4
        ];
        let mut f = func(
            insts,
            Terminator::Return(Some(4)),
            alloc::vec![(-1126, 1126)],
        );
        f.locals = 1126;
        let split = split_objects(&mut f, 64);
        assert_eq!(split.len(), 1, "the object splits");
        assert!(
            f.insts.iter().any(|i| matches!(
                i,
                Inst::Load {
                    addr: 1,
                    disp: 8192,
                    ..
                }
            )),
            "the field is read at its displacement: {:?}",
            f.insts
        );
        assert!(
            !f.insts.iter().any(|i| matches!(i, Inst::BinopI { .. })),
            "no address is added for the field: {:?}",
            f.insts
        );
    }

    /// A field copied out past the displacement a byte store encodes keeps
    /// it through the copy's destination.
    #[test]
    fn far_field_copy_out_writes_at_its_displacement() {
        let insts = alloc::vec![
            Inst::Imm(3),          // v0
            Inst::LocalAddr(-601), // v1
            Inst::Store {
                addr: 1,
                disp: 4800,
                value: 0,
                kind: StoreKind::I8,
                volatile: false,
                align: 0,
                pc_rel: false
            }, // v2
            Inst::ImmData(64),     // v3
            Inst::Mcpy {
                dst: 3,
                src: 1,
                size: 4808,
                align: 1
            }, // v4
        ];
        let mut f = func(insts, Terminator::Return(Some(3)), alloc::vec![(-601, 601)]);
        f.locals = 601;
        let split = split_objects(&mut f, 1024);
        assert_eq!(split.len(), 1, "the object splits");
        let dst = f
            .insts
            .iter()
            .position(|i| matches!(i, Inst::ImmData(64)))
            .expect("the destination") as ValueId;
        assert!(
            f.insts.iter().any(|i| matches!(
                i,
                Inst::Store {
                    addr,
                    disp: 4800,
                    ..
                } if *addr == dst
            )),
            "the field is written through the destination at its displacement: {:?}",
            f.insts
        );
        assert!(
            !f.insts.iter().any(|i| matches!(i, Inst::BinopI { .. })),
            "no address is added for the field: {:?}",
            f.insts
        );
    }

    /// A block copy reading the object stores each field in its span
    /// through the copy's destination, read from the field's slot.
    #[test]
    fn block_copy_out_of_object_stores_its_fields() {
        let insts = alloc::vec![
            Inst::LocalAddr(-2), // v0
            Inst::ImmData(64),   // v1
            Inst::Mcpy {
                dst: 1,
                src: 0,
                size: 16,
                align: 8
            }, // v2
            Inst::LocalAddr(-2), // v3
            load(3),             // v4
        ];
        let mut f = func(insts, Terminator::Return(Some(4)), alloc::vec![(-2, 2)]);
        let split = split_objects(&mut f, 64);
        assert_eq!(split.len(), 1, "the object splits");
        assert!(
            matches!(
                f.insts[2],
                Inst::LoadLocal {
                    disp: 0,
                    off: -2,
                    ..
                }
            ) && matches!(
                f.insts[3],
                Inst::Store {
                    addr: 1,
                    disp: 0,
                    kind: StoreKind::I64,
                    ..
                }
            ),
            "the field moves through the destination: {:?}",
            f.insts
        );
        assert!(!f.insts.iter().any(|i| matches!(i, Inst::Mcpy { .. })));
    }

    /// Bytes a block initializer defines and no access names take fields
    /// of their own when a copy reads them out.
    #[test]
    fn copy_out_of_initialized_bytes_takes_fields_for_them() {
        let insts = alloc::vec![
            Inst::LocalAddr(-2), // v0
            Inst::ImmData(64),   // v1
            Inst::Mcpy {
                dst: 0,
                src: 1,
                size: 16,
                align: 8
            }, // v2
            Inst::ImmData(128),  // v3
            Inst::Mcpy {
                dst: 3,
                src: 0,
                size: 16,
                align: 8
            }, // v4
        ];
        let mut f = func(insts, Terminator::Return(Some(3)), alloc::vec![(-2, 2)]);
        let split = split_objects(&mut f, 64);
        assert_eq!(split.len(), 1, "the object splits");
        let dst = f
            .insts
            .iter()
            .position(|i| matches!(i, Inst::ImmData(128)))
            .expect("the destination") as ValueId;
        let fills = f
            .insts
            .iter()
            .filter(|i| matches!(i, Inst::StoreLocal { disp: 0, .. }))
            .count();
        let outs = f
            .insts
            .iter()
            .filter(|i| matches!(i, Inst::Store { addr, .. } if *addr == dst))
            .count();
        assert_eq!(
            (fills, outs),
            (2, 2),
            "two words in, two out: {:?}",
            f.insts
        );
        assert!(!f.insts.iter().any(|i| matches!(i, Inst::Mcpy { .. })));
    }

    /// A copy onto the same bytes of the object changes nothing and goes.
    #[test]
    fn copy_onto_its_own_bytes_is_dropped() {
        let insts = alloc::vec![
            Inst::Imm(5),        // v0
            Inst::LocalAddr(-2), // v1
            store(1, 0),         // v2
            Inst::LocalAddr(-2), // v3
            Inst::Mcpy {
                dst: 3,
                src: 1,
                size: 8,
                align: 8
            }, // v4
            load(1),             // v5
        ];
        let mut f = func(insts, Terminator::Return(Some(5)), alloc::vec![(-2, 1)]);
        let split = split_objects(&mut f, 64);
        assert_eq!(split.len(), 1, "the object splits");
        assert!(
            matches!(f.insts[4], Inst::Imm(0)),
            "the copy goes: {:?}",
            f.insts
        );
    }

    /// A copy between two spans of one object is not modeled.
    #[test]
    fn copy_within_one_object_not_split() {
        let insts = alloc::vec![
            Inst::LocalAddr(-2), // v0
            add_imm(0, 8),       // v1
            Inst::Mcpy {
                dst: 1,
                src: 0,
                size: 8,
                align: 8
            }, // v2
            load(1),             // v3
        ];
        let mut f = func(insts, Terminator::Return(Some(3)), alloc::vec![(-2, 2)]);
        let before = alloc::format!("{:?}", f.insts);
        assert!(
            split_objects(&mut f, 64).is_empty(),
            "the object must not split"
        );
        assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
    }

    /// An FP field in a copy's span moves at its FP kind.
    #[test]
    fn fp_field_copied_out_moves_at_its_kind() {
        let insts = alloc::vec![
            Inst::Imm(0),        // v0
            Inst::LocalAddr(-2), // v1
            Inst::Store {
                addr: 1,
                disp: 0,
                value: 0,
                kind: StoreKind::F64,
                volatile: false,
                align: 0,
                pc_rel: false
            }, // v2
            Inst::ImmData(64),   // v3
            Inst::Mcpy {
                dst: 3,
                src: 1,
                size: 8,
                align: 8
            }, // v4
        ];
        let mut f = func(insts, Terminator::Return(Some(3)), alloc::vec![(-2, 1)]);
        assert_eq!(split_objects(&mut f, 64).len(), 1, "the object splits");
        assert!(
            f.insts.iter().any(|i| matches!(
                i,
                Inst::Store {
                    addr: 3,
                    kind: StoreKind::F64,
                    ..
                }
            )) && !f.insts.iter().any(|i| matches!(i, Inst::Mcpy { .. })),
            "the field is stored through the destination at F64: {:?}",
            f.insts
        );
    }

    /// A zero fill decomposes into a store of the zero at an FP field's kind.
    #[test]
    fn fp_field_filled_at_its_kind() {
        let insts = alloc::vec![
            Inst::LocalAddr(-2), // v0
            Inst::Mzero {
                dst: 0,
                size: 8,
                align: 8
            }, // v1
            Inst::Load {
                addr: 0,
                disp: 0,
                kind: LoadKind::F64,
                volatile: false,
                align: 0,
                pc_rel: false
            }, // v2
        ];
        let mut f = func(insts, Terminator::Return(Some(2)), alloc::vec![(-2, 1)]);
        assert_eq!(split_objects(&mut f, 64).len(), 1, "the object splits");
        assert!(
            f.insts.iter().any(|i| matches!(
                i,
                Inst::StoreLocal {
                    disp: 0,
                    kind: StoreKind::F64,
                    ..
                }
            )),
            "the zero is stored at F64: {:?}",
            f.insts
        );
    }

    /// An FP field a copy initializes keeps its object.
    #[test]
    fn fp_field_under_a_copy_keeps_its_object() {
        let insts = alloc::vec![
            Inst::LocalAddr(-2), // v0
            Inst::ImmData(64),   // v1
            Inst::Mcpy {
                dst: 0,
                src: 1,
                size: 8,
                align: 8
            }, // v2
            Inst::Load {
                addr: 0,
                disp: 0,
                kind: LoadKind::F64,
                volatile: false,
                align: 0,
                pc_rel: false
            }, // v3
        ];
        let mut f = func(insts, Terminator::Return(Some(3)), alloc::vec![(-2, 1)]);
        let before = alloc::format!("{:?}", f.insts);
        assert!(
            split_objects(&mut f, 64).is_empty(),
            "the object must not split"
        );
        assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
    }

    /// A copy into another candidate whose fields in the copied span differ
    /// from its source's keeps the source in memory: the destination splits
    /// first and decomposes the copy into its loads.
    #[test]
    fn copy_into_another_candidate_keeps_its_source_this_round() {
        let insts = alloc::vec![
            Inst::Imm(5),        // v0
            Inst::LocalAddr(-2), // v1
            store32(1, 0, 0),    // v2 source fields
            store32(1, 4, 0),    // v3
            Inst::LocalAddr(-4), // v4
            Inst::Mcpy {
                dst: 4,
                src: 1,
                size: 8,
                align: 8
            }, // v5
            load(4),             // v6 destination field
        ];
        let mut f = func(
            insts,
            Terminator::Return(Some(6)),
            alloc::vec![(-2, 1), (-4, 1)],
        );
        let split = split_objects(&mut f, 64);
        assert_eq!(
            split.iter().map(|s| s.base).collect::<Vec<_>>(),
            alloc::vec![-4],
            "only the destination splits this round"
        );
    }

    /// Two objects copied into each other with the same fields split in one
    /// round, and each copy moves the field from slot to slot: the objects
    /// of a swap through a temporary wait on no one.
    #[test]
    fn copies_between_objects_of_the_same_fields_move_slot_to_slot() {
        let swap = || {
            let insts = alloc::vec![
                Inst::Imm(5),        // v0
                Inst::LocalAddr(-2), // v1
                store(1, 0),         // v2
                Inst::LocalAddr(-4), // v3
                Inst::Mcpy {
                    dst: 3,
                    src: 1,
                    size: 8,
                    align: 8
                }, // v4 -4 = -2
                Inst::Mcpy {
                    dst: 1,
                    src: 3,
                    size: 8,
                    align: 8
                }, // v5 -2 = -4
                load(1),             // v6
                load(3),             // v7
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: 6,
                    rhs: 7,
                }, // v8
            ];
            func(
                insts,
                Terminator::Return(Some(8)),
                alloc::vec![(-2, 1), (-4, 1)],
            )
        };
        let mut f = swap();
        let split = split_objects(&mut f, 64);
        assert_eq!(
            split.iter().map(|s| s.base).collect::<Vec<_>>(),
            alloc::vec![-4, -2],
            "both objects split"
        );
        let moves: Vec<(i64, i64)> = (1..f.insts.len())
            .filter_map(|i| match (&f.insts[i - 1], &f.insts[i]) {
                (Inst::LoadLocal { off: from, .. }, Inst::StoreLocal { off: to, value, .. })
                    if *value as usize == i - 1 =>
                {
                    Some((*from, *to))
                }
                _ => None,
            })
            .collect();
        assert_eq!(moves, alloc::vec![(-2, -4), (-4, -2)], "{:?}", f.insts);
        assert!(
            !(f.insts.iter()).any(|i| matches!(
                i,
                Inst::Mcpy { .. } | Inst::Load { .. } | Inst::Store { .. } | Inst::LocalAddr(_)
            )),
            "no access reaches memory: {:?}",
            f.insts
        );
        let mut f = swap();
        assert_eq!(run(&mut f, 64), alloc::vec![-4, -2], "both promote");
    }

    /// A copy into a candidate declined for its own use (its address reaches
    /// the terminator) stores the source's fields into its memory.
    #[test]
    fn copy_into_a_declined_candidate_splits_its_source() {
        let insts = alloc::vec![
            Inst::Imm(5),        // v0
            Inst::LocalAddr(-2), // v1
            store(1, 0),         // v2 source field
            Inst::LocalAddr(-4), // v3
            Inst::Mcpy {
                dst: 3,
                src: 1,
                size: 8,
                align: 8
            }, // v4
        ];
        let mut f = func(
            insts,
            Terminator::Return(Some(3)),
            alloc::vec![(-2, 1), (-4, 1)],
        );
        let split = split_objects(&mut f, 64);
        assert_eq!(
            split.iter().map(|s| s.base).collect::<Vec<_>>(),
            alloc::vec![-2],
            "the source splits"
        );
        assert!(
            matches!(f.insts[3], Inst::LocalAddr(-4))
                && f.insts.iter().any(|i| matches!(
                    i,
                    Inst::Store {
                        addr: 3,
                        disp: 0,
                        ..
                    }
                ))
                && !f.insts.iter().any(|i| matches!(i, Inst::Mcpy { .. })),
            "the copy stores the field into the declined object: {:?}",
            f.insts
        );
    }

    /// A copy out of sixteen byte fields moves sixteen values where the block
    /// copy takes two words: past the caller-saved file it keeps the copy.
    #[test]
    fn copy_out_moving_more_values_than_scratch_registers_keeps_its_block_copy() {
        let shape = || {
            let mut insts = alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                }, // v0
                Inst::LocalAddr(-2), // v1
            ];
            for disp in 0..16 {
                insts.push(Inst::Store {
                    addr: 1,
                    disp,
                    value: 0,
                    kind: StoreKind::I8,
                    volatile: false,
                    align: 0,
                    pc_rel: false,
                });
            }
            insts.push(Inst::ImmData(64));
            let dst = insts.len() as ValueId - 1;
            insts.push(Inst::Mcpy {
                dst,
                src: 1,
                size: 16,
                align: 1,
            });
            func(insts, Terminator::Return(Some(0)), alloc::vec![(-2, 2)])
        };
        let split = |caller: usize| {
            let mut f = shape();
            let regs = Budget { usable: 64, caller };
            let n = super::split_objects(
                &mut f,
                regs,
                &FootprintMap::new(),
                &BTreeSet::new(),
                &BTreeMap::new(),
            )
            .splits
            .len();
            (n, f.insts.iter().any(|i| matches!(i, Inst::Mcpy { .. })))
        };
        assert_eq!(split(16), (0, true), "sixteen values fill the file");
        assert_eq!(
            split(17),
            (1, false),
            "with a spare register the copy splits"
        );
    }

    /// A round asks for another before promotion when an object it left waits
    /// on a copy the round decomposed, and not when nothing it declined can
    /// split without promotion.
    #[test]
    fn round_reports_work_left_for_the_next_round() {
        let more = |f: &mut FunctionSsa, budget: usize| {
            super::split_objects(
                f,
                regs(budget),
                &FootprintMap::new(),
                &BTreeSet::new(),
                &BTreeMap::new(),
            )
            .more
        };
        let chain = || {
            let insts = alloc::vec![
                Inst::Imm(5),        // v0
                Inst::LocalAddr(-2), // v1
                store32(1, 0, 0),    // v2 source fields
                store32(1, 4, 0),    // v3
                Inst::LocalAddr(-4), // v4
                Inst::Mcpy {
                    dst: 4,
                    src: 1,
                    size: 8,
                    align: 8
                }, // v5
                load(4),             // v6 destination field
            ];
            func(
                insts,
                Terminator::Return(Some(6)),
                alloc::vec![(-2, 1), (-4, 1)],
            )
        };
        assert!(more(&mut chain(), 64), "the source waits on the copy");
        let mut f = two_elem_array();
        let mut insts = f.insts.clone();
        let k = insts.len() as ValueId;
        insts.push(Inst::LocalAddr(-3)); // k
        insts.push(load(k)); //             k+1
        insts.push(Inst::Binop {
            op: BinOp::Add,
            lhs: 12,
            rhs: k + 1,
        }); //                              k+2
        f = func(
            insts.to_vec(),
            Terminator::Return(Some(k + 2)),
            alloc::vec![(-2, 2), (-3, 1)],
        );
        assert!(
            !more(&mut f, 2),
            "an object within the budget splits at once"
        );
        assert!(!more(&mut two_elem_array(), 64), "nothing is left");
    }

    /// An object whose address expressions have no consumer gives them up.
    #[test]
    fn object_nothing_reaches_gives_up_its_address() {
        let insts = alloc::vec![
            Inst::LocalAddr(-2), // v0
            add_imm(0, 8),       // v1
            Inst::Imm(1),        // v2
        ];
        let mut f = func(insts, Terminator::Return(Some(2)), alloc::vec![(-2, 2)]);
        let split = split_objects(&mut f, 64);
        assert_eq!(split.len(), 1, "the object goes");
        assert!(split[0].slots.is_empty(), "with no field to move");
        assert!(
            matches!(f.insts[0], Inst::Imm(0)) && matches!(f.insts[1], Inst::Imm(0)),
            "its address expressions are neutralized: {:?}",
            f.insts
        );
    }

    /// An object of `cells` cells written at 0 and 8, then copied out
    /// through a pointer parameter.
    fn copied_out(cells: i64) -> FunctionSsa {
        let insts = alloc::vec![
            Inst::Imm(5),        // v0
            Inst::LocalAddr(-2), // v1
            store(1, 0),         // v2
            add_imm(1, 8),       // v3
            store(3, 0),         // v4
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            }, // v5
            Inst::Mcpy {
                dst: 5,
                src: 1,
                size: 16,
                align: 8
            }, // v6
        ];
        func(insts, Terminator::Return(Some(0)), alloc::vec![(-2, cells)])
    }

    /// An object holding an array keeps its block copy out.
    #[test]
    fn array_bearing_object_keeps_its_block_copy() {
        let mut f = copied_out(2);
        f.array_slots = alloc::vec![-2];
        let before = alloc::format!("{:?}", f.insts);
        assert!(
            split_objects(&mut f, 64).is_empty(),
            "the object must not split"
        );
        assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
        let mut g = copied_out(2);
        assert_eq!(
            split_objects(&mut g, 64).len(),
            1,
            "without the array it splits"
        );
    }

    /// An object of more cells than the register budget keeps its block
    /// copy out.
    #[test]
    fn object_past_the_register_budget_keeps_its_block_copy() {
        let mut f = copied_out(4);
        let before = alloc::format!("{:?}", f.insts);
        assert!(
            split_objects(&mut f, 3).is_empty(),
            "the object must not split"
        );
        assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
        let mut g = copied_out(4);
        assert_eq!(
            split_objects(&mut g, 4).len(),
            1,
            "within the budget it splits"
        );
    }

    /// Loads nothing reads observe no field: an object holding only such
    /// loads gives up its storage with them.
    #[test]
    fn unconsumed_loads_go_with_their_object() {
        let insts = alloc::vec![
            Inst::LocalAddr(-2), // v0
            load(0),             // v1 read by nothing
            add_imm(0, 8),       // v2
            load(2),             // v3 read by nothing
            Inst::Imm(1),        // v4
        ];
        let mut f = func(insts, Terminator::Return(Some(4)), alloc::vec![(-2, 2)]);
        let split = split_objects(&mut f, 64);
        assert_eq!(split.len(), 1, "the object goes");
        assert!(split[0].slots.is_empty(), "with no field to move");
        assert!(
            f.insts[..4].iter().all(|i| matches!(i, Inst::Imm(0))),
            "its loads and address expressions are neutralized: {:?}",
            f.insts
        );
    }

    /// A block write to an object nothing reads goes with the object.
    #[test]
    fn block_write_to_an_object_nothing_reads_is_dropped() {
        let insts = alloc::vec![
            Inst::LocalAddr(-2), // v0
            Inst::ImmData(64),   // v1
            Inst::Mcpy {
                dst: 0,
                src: 1,
                size: 16,
                align: 8
            }, // v2
            load(0),             // v3 read by nothing
            Inst::Imm(1),        // v4
        ];
        let mut f = func(insts, Terminator::Return(Some(4)), alloc::vec![(-2, 2)]);
        let split = split_objects(&mut f, 64);
        assert_eq!(split.len(), 1, "the object goes");
        assert!(
            [0, 2, 3]
                .iter()
                .all(|&i| matches!(f.insts[i], Inst::Imm(0))),
            "its address, its copy and its load are neutralized: {:?}",
            f.insts
        );
    }

    /// A load nothing reads beside the accesses of a split object does not
    /// become a slot load.
    #[test]
    fn unconsumed_load_of_a_split_object_is_dropped() {
        let insts = alloc::vec![
            Inst::Imm(5),        // v0
            Inst::LocalAddr(-2), // v1
            store(1, 0),         // v2
            load(1),             // v3 read by nothing
            load(1),             // v4
        ];
        let mut f = func(insts, Terminator::Return(Some(4)), alloc::vec![(-2, 1)]);
        assert_eq!(split_objects(&mut f, 64).len(), 1, "the object splits");
        assert!(
            matches!(f.insts[3], Inst::Imm(0))
                && matches!(
                    f.insts[4],
                    Inst::LoadLocal {
                        disp: 0,
                        off: -2,
                        ..
                    }
                ),
            "only the read load reads the slot: {:?}",
            f.insts
        );
    }

    /// A volatile load is an access whether or not its value is read
    /// (C99 6.7.3p6), so it keeps the object in memory.
    #[test]
    fn unconsumed_volatile_load_keeps_its_object() {
        let insts = alloc::vec![
            Inst::LocalAddr(-2), // v0
            Inst::Load {
                addr: 0,
                disp: 0,
                kind: LoadKind::I64,
                volatile: true,
                align: 0,
                pc_rel: false
            }, // v1 read by nothing
            Inst::Imm(1),        // v2
        ];
        let mut f = func(insts, Terminator::Return(Some(2)), alloc::vec![(-2, 1)]);
        let before = alloc::format!("{:?}", f.insts);
        assert!(
            split_objects(&mut f, 64).is_empty(),
            "the object must not split"
        );
        assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
    }

    /// A by-value aggregate parameter's body slot is filled by the
    /// prologue, not by the tape, so it is never a candidate.
    #[test]
    fn aggregate_parameter_slot_not_split() {
        let insts = alloc::vec![
            Inst::LocalAddr(-2), // v0
            load(0),             // v1
        ];
        let mut f = func(insts, Terminator::Return(Some(1)), alloc::vec![(-2, 2)]);
        f.param_local_slots = alloc::vec![-2];
        let before = alloc::format!("{:?}", f.insts);
        let split = split_objects(&mut f, 64);
        assert!(split.is_empty(), "parameter storage must not split");
        assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
    }

    /// The caller-side temporary a callee's aggregate return
    /// materializes into is filled through the host ABI, named only by
    /// the call's `ret_slot_local`. Redirecting its member loads to
    /// field slots would leave them reading storage nothing wrote.
    #[test]
    fn aggregate_return_temp_not_split() {
        let insts = alloc::vec![
            Inst::Call {
                target_pc: 7,
                call: CallOperands {
                    args: Vec::new(),
                    fixed_args: 0,
                    callee_variadic: false,
                    fp_return: false,
                    fp_arg_mask: crate::c5::ir::FpMask::EMPTY,
                    low_word_args: 0,
                    arg_widths: crate::c5::ir::ArgWidths::default(),
                    callee_conv: crate::c5::codegen::CallConv::Target,
                    arg_aggs: Vec::new(),
                    ret_agg: Some(0),
                    ret_slot_local: -2,
                    parts: Vec::new()
                }
                .into()
            }, // v0
            Inst::LocalAddr(-2), // v1
            load(1),             // v2
            Inst::LocalAddr(-2), // v3
            add_imm(3, 8),       // v4
            load(4),             // v5
        ];
        let mut f = func(insts, Terminator::Return(Some(5)), alloc::vec![(-2, 2)]);
        let before = alloc::format!("{:?}", f.insts);
        let split = split_objects(&mut f, 64);
        assert!(split.is_empty(), "an aggregate-return temp must not split");
        assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
    }

    /// A cell the tape also names directly is read and written under a
    /// second name the redirect would not follow.
    #[test]
    fn cell_with_a_direct_slot_access_not_split() {
        let insts = alloc::vec![
            Inst::Imm(5), // v0
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false
            }, // v1  a[1] through the slot
            Inst::LocalAddr(-2), // v2
            store(2, 0),  // v3  a[0] through the address
            Inst::LocalAddr(-2), // v4
            add_imm(4, 8), // v5
            load(5),      // v6  a[1] through the address
        ];
        let mut f = func(insts, Terminator::Return(Some(6)), alloc::vec![(-2, 2)]);
        let before = alloc::format!("{:?}", f.insts);
        let split = split_objects(&mut f, 64);
        assert!(split.is_empty(), "a directly named cell must not split");
        assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
    }

    /// A volatile access keeps the object memory-resident (C99 6.7.3p6).
    #[test]
    fn volatile_access_not_split() {
        let insts = alloc::vec![
            Inst::Imm(1),        // v0
            Inst::LocalAddr(-2), // v1
            Inst::Store {
                addr: 1,
                disp: 0,
                value: 0,
                kind: StoreKind::I64,
                volatile: true,
                align: 0,
                pc_rel: false
            }, // v2
        ];
        let mut f = func(insts, Terminator::Return(Some(2)), alloc::vec![(-2, 1)]);
        let before = alloc::format!("{:?}", f.insts);
        let split = split_objects(&mut f, 64);
        assert!(split.is_empty(), "volatile access must not split");
        assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
    }

    /// A long double member is read and written 16 bytes wide, and a
    /// field slot is one cell: the object stays in memory.
    #[test]
    fn access_wider_than_a_word_not_split() {
        let int_store = |disp| Inst::Store {
            addr: 1,
            disp,
            value: 0,
            kind: StoreKind::I32,
            volatile: false,
            align: 0,
            pc_rel: false,
        };
        let insts = alloc::vec![
            Inst::Imm(1),        // v0
            Inst::LocalAddr(-4), // v1
            int_store(0),        // v2
            int_store(4),        // v3
            Inst::Load {
                addr: 1,
                disp: 16,
                kind: LoadKind::F80,
                volatile: false,
                align: 0,
                pc_rel: false
            }, // v4
            Inst::Store {
                addr: 1,
                disp: 16,
                value: 4,
                kind: StoreKind::F80,
                volatile: false,
                align: 0,
                pc_rel: false
            }, // v5
            Inst::Load {
                addr: 1,
                disp: 4,
                kind: LoadKind::I32,
                volatile: false,
                align: 0,
                pc_rel: false
            }, // v6
        ];
        let mut f = func(insts, Terminator::Return(Some(6)), alloc::vec![(-4, 4)]);
        let before = alloc::format!("{:?}", f.insts);
        let split = split_objects(&mut f, 64);
        assert!(split.is_empty(), "a 16-byte access must not split");
        assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
    }

    /// One-parameter callee with the given body, entered at `ent_pc`.
    fn callee(ent_pc: usize, insts: Vec<Inst>, term: Terminator) -> FunctionSsa {
        let n = insts.len() as u32;
        FunctionSsa {
            ent_pc,
            n_params: 1,
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); insts.len()],
            f32_values: alloc::vec![false; insts.len()].into(),
            insts: insts.into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n,
                terminator: term,
            }]
            .into(),
            ..FunctionSsa::default()
        }
    }

    fn param() -> Inst {
        Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64,
        }
    }

    fn call_to(target_pc: usize, args: Vec<ValueId>) -> Inst {
        Inst::Call {
            target_pc,
            call: CallOperands {
                fixed_args: args.len(),
                callee_variadic: false,
                args,
                fp_return: false,
                fp_arg_mask: crate::c5::ir::FpMask::EMPTY,
                low_word_args: 0,
                arg_widths: crate::c5::ir::ArgWidths::default(),
                callee_conv: crate::c5::codegen::CallConv::Target,
                arg_aggs: Vec::new(),
                ret_agg: None,
                ret_slot_local: 0,
                parts: Vec::new(),
            }
            .into(),
        }
    }

    /// A body reaching its pointer parameter only through constant
    /// offsets reports those ranges; the caller handing the pointer on
    /// inherits them, shifted by the argument's own offset.
    #[test]
    fn param_footprint_records_ranges_and_forwards() {
        let leaf = callee(
            100,
            alloc::vec![
                param(), // v0
                Inst::Load {
                    addr: 0,
                    disp: 8,
                    kind: LoadKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                }, // v1  reads [8, 16)
                Inst::Imm(5), // v2
                store(0, 2), // v3  writes [0, 8)
            ],
            Terminator::Return(Some(1)),
        );
        let mid = callee(
            200,
            alloc::vec![
                param(),                      // v0
                add_imm(0, 16),               // v1
                call_to(100, alloc::vec![1]), // v2
            ],
            Terminator::Return(Some(2)),
        );
        let fps = param_footprints(&[leaf, mid]);
        assert_eq!(fps[&(100, 0)].reads, alloc::vec![(8, 8)]);
        assert_eq!(fps[&(100, 0)].writes, alloc::vec![(0, 8)]);
        assert_eq!(fps[&(200, 0)].reads, alloc::vec![(24, 8)]);
        assert_eq!(fps[&(200, 0)].writes, alloc::vec![(16, 8)]);
    }

    /// A body that lets the pointer reach anything else keeps no
    /// footprint, so an object handed to it is declined as before.
    #[test]
    fn param_footprint_absent_when_the_pointer_escapes() {
        let escaping = callee(
            100,
            alloc::vec![
                param(),             // v0
                Inst::LocalAddr(-1), // v1
                store(1, 0),         // v2  the pointer itself is stored
            ],
            Terminator::Return(Some(2)),
        );
        let variadic = FunctionSsa {
            is_variadic: true,
            ..callee(200, alloc::vec![param()], Terminator::Return(Some(0)))
        };
        let naked = FunctionSsa {
            is_naked: true,
            ..callee(300, alloc::vec![Inst::Imm(0)], Terminator::Return(Some(0)))
        };
        let fps = param_footprints(&[escaping, variadic, naked]);
        assert!(!fps.contains_key(&(100, 0)), "a stored pointer is opaque");
        assert!(!fps.contains_key(&(200, 0)), "a variadic body is opaque");
        assert!(!fps.contains_key(&(300, 0)), "a naked body is opaque");
    }

    /// Caller holding a two-cell object at -2: field 0 written then
    /// read, field 8 written then read, and the object's address handed
    /// to `target`.
    fn caller_passing_object(target: usize) -> FunctionSsa {
        let insts = alloc::vec![
            Inst::Imm(1),                    // v0
            Inst::LocalAddr(-2),             // v1
            store(1, 0),                     // v2  o.a = 1
            Inst::Imm(2),                    // v3
            Inst::LocalAddr(-2),             // v4
            add_imm(4, 8),                   // v5
            store(5, 3),                     // v6  o.b = 2
            Inst::LocalAddr(-2),             // v7
            call_to(target, alloc::vec![7]), // v8
            Inst::LocalAddr(-2),             // v9
            load(9),                         // v10 o.a
            Inst::LocalAddr(-2),             // v11
            add_imm(11, 8),                  // v12
            load(12),                        // v13 o.b
            Inst::Binop {
                op: BinOp::Add,
                lhs: 10,
                rhs: 13,
            }, // v14
            Inst::LocalAddr(-2),             // v15
            add_imm(15, 8),                  // v16
            load(16),                        // v17 o.b again: two reads, one write
            Inst::Binop {
                op: BinOp::Add,
                lhs: 14,
                rhs: 17,
            }, // v18
        ];
        func(insts, Terminator::Return(Some(18)), alloc::vec![(-2, 2)])
    }

    /// An object a call reaches gives up the fields that call cannot
    /// write: the written field keeps its storage and its accesses, the
    /// other moves to a slot, and the base address survives for the
    /// callee to read.
    #[test]
    fn call_argument_object_splits_the_fields_the_callee_cannot_write() {
        let writer = callee(
            100,
            alloc::vec![param(), Inst::Imm(9), store(0, 1)],
            Terminator::Return(Some(2)),
        );
        let fps = param_footprints(&[writer]);
        let mut f = caller_passing_object(100);
        let split =
            super::split_objects(&mut f, regs(64), &fps, &BTreeSet::new(), &BTreeMap::new()).splits;
        assert_eq!(split.len(), 1, "the object splits partially");
        assert!(split[0].address_live, "its storage stays for the callee");
        assert!(
            matches!(f.insts[1], Inst::LocalAddr(-2)),
            "the base address must survive"
        );
        assert!(
            matches!(f.insts[10], Inst::Load { .. }),
            "the written field keeps its memory read"
        );
        assert!(
            matches!(f.insts[13], Inst::LoadLocal { disp: 0, .. }),
            "the untouched field reads its slot"
        );
        assert!(
            matches!(f.insts[6], Inst::StoreLocal { disp: 0, .. }),
            "and writes it, with no memory write left"
        );
    }

    /// A field the callee only reads still moves to a slot, and its
    /// store writes both, so the bytes the call sees stay current.
    #[test]
    fn a_field_the_callee_reads_keeps_its_memory_write() {
        let reader = callee(
            100,
            alloc::vec![
                param(),
                Inst::Load {
                    addr: 0,
                    disp: 8,
                    kind: LoadKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
            ],
            Terminator::Return(Some(1)),
        );
        let fps = param_footprints(&[reader]);
        let mut f = caller_passing_object(100);
        let split =
            super::split_objects(&mut f, regs(64), &fps, &BTreeSet::new(), &BTreeMap::new()).splits;
        assert_eq!(split.len(), 1);
        assert!(split[0].address_live);
        let stores = f
            .insts
            .iter()
            .enumerate()
            .filter(|(_, i)| matches!(i, Inst::Store { .. } | Inst::StoreLocal { disp: 0, .. }))
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        assert_eq!(
            stores.len(),
            3,
            "the read field's store is mirrored into its slot: {:?}",
            f.insts
        );
        assert!(
            matches!(f.insts[stores[1]], Inst::Store { .. })
                && matches!(f.insts[stores[2]], Inst::StoreLocal { disp: 0, .. }),
            "the memory write comes first, then the slot's"
        );
    }

    /// The mirror is not free: a field the call reads whose writes match
    /// its reads pays a store for every load it saves, so it stays in
    /// the object.
    #[test]
    fn a_read_field_with_no_reuse_stays_in_the_object() {
        let reader = callee(
            100,
            alloc::vec![
                param(),
                Inst::Load {
                    addr: 0,
                    disp: 8,
                    kind: LoadKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
            ],
            Terminator::Return(Some(1)),
        );
        let fps = param_footprints(&[reader]);
        let mut f = caller_passing_object(100);
        // Drop the second read of the field, leaving one of each.
        f.insts[17] = Inst::Imm(0);
        let split =
            super::split_objects(&mut f, regs(64), &fps, &BTreeSet::new(), &BTreeMap::new()).splits;
        assert_eq!(split.len(), 1);
        assert!(
            matches!(f.insts[13], Inst::Load { .. }),
            "the mirrored field must not pay for itself"
        );
        assert!(
            matches!(f.insts[10], Inst::LoadLocal { disp: 0, .. }),
            "the untouched field still promotes"
        );
    }

    /// An opaque parameter declines the object, as every other use this
    /// pass does not model does.
    #[test]
    fn call_with_an_opaque_parameter_declines_the_object() {
        let mut f = caller_passing_object(100);
        let before = alloc::format!("{:?}", f.insts);
        let split = super::split_objects(
            &mut f,
            regs(64),
            &FootprintMap::new(),
            &BTreeSet::new(),
            &BTreeMap::new(),
        )
        .splits;
        assert!(split.is_empty(), "an unsummarised callee declines");
        assert_eq!(before, alloc::format!("{:?}", f.insts), "tape unchanged");
    }

    /// An over-aligned object splits like any other and, fully split,
    /// gives up its region record; one a call still reaches keeps its
    /// storage and the record with it.
    #[test]
    fn over_aligned_object_splits_and_drops_its_region_record() {
        let member = |slot| crate::c5::ir::RegionMember {
            slot,
            off: 0,
            align: 16,
            size: 16,
        };
        let mut f = two_elem_array();
        f.over_aligned = alloc::vec![member(-2)];
        f.frame_align = 16;
        f.realign_region_bytes = 16;
        let split = split_objects(&mut f, 64);
        assert_eq!(split.len(), 1, "the region object splits");
        assert!(
            f.over_aligned.is_empty(),
            "a split object has no storage to place"
        );
        assert_eq!(f.frame_align, 0);
        assert_eq!(f.realign_region_bytes, 0);

        let reader = callee(
            100,
            alloc::vec![
                param(),
                Inst::Load {
                    addr: 0,
                    disp: 8,
                    kind: LoadKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
            ],
            Terminator::Return(Some(1)),
        );
        let fps = param_footprints(&[reader]);
        let mut f = caller_passing_object(100);
        let base = f.multi_cell_slots[0].0;
        f.over_aligned = alloc::vec![member(base)];
        f.frame_align = 16;
        f.realign_region_bytes = 16;
        let split =
            super::split_objects(&mut f, regs(64), &fps, &BTreeSet::new(), &BTreeMap::new()).splits;
        assert_eq!(split.len(), 1);
        assert!(split[0].address_live);
        assert_eq!(
            f.over_aligned,
            alloc::vec![member(base)],
            "an object a call reaches keeps its region storage"
        );
        assert_eq!(f.frame_align, 16);
    }
}
