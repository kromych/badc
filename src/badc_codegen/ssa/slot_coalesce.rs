//! Stack-slot coalescing.
//!
//! The SSA builder reserves a fresh frame slot per synthetic temporary
//! (`alloc_synthetic_local`, the phi substitute at every control-flow merge)
//! and never reuses one, and the parser assigns each declared local a slot by
//! lexical scope rather than by live range. A function with many merges, or
//! many lexically-coexisting but live-disjoint locals -- a large `switch`,
//! say -- thus accumulates a frame far larger than its peak live slot count.
//! A frame whose per-call growth exceeds a caller's stack-overflow margin
//! defeats any recursion guard built on that margin.
//!
//! This pass reuses storage whose live ranges do not overlap and compacts the
//! frame. Two slot populations share:
//!
//!   * scalar slots, referenced only by `LoadLocal` / `StoreLocal`, colored
//!     over exact gen/kill liveness;
//!   * address-taken objects (declared aggregates, aggregate-return
//!     temporaries, `LocalAddr`-reached scalars), colored as whole cell
//!     groups over a coarser lifetime: a group is live from its first
//!     store or address-take to its last load. All its accesses must be
//!     accounted for, so a group is admitted only when every value derived
//!     from its address resolves to a load / store / copy / by-value call
//!     argument inside the object. Any other flow of the address -- a plain
//!     pointer call argument, a stored pointer, asm, an atomic, a phi --
//!     escapes the object. An escaped object whose lifetime ends are marked
//!     (`Inst::LifetimeEnd`) is live from the first escape on a path to a
//!     point, or an escape still ahead of it, to its end; one without
//!     markers is pinned for the whole function.
//!
//! Reserved storage keeps a dedicated block: escaped objects, volatile
//! slots, over-aligned region members, and slots the emit reaches through a
//! `FunctionSsa` field rather than an instruction (`indirect_result_slot`,
//! `param_local_slots`, both written by the prologue, and `funclet_slots`,
//! which filter funclets reach).
//!
//! The pass also fixes where each unit of storage lands, so it is where a
//! protected frame's ordering constraint applies: storage holding an array
//! (`FunctionSsa::array_slots`, an array or an aggregate with an array
//! member at any depth) is placed above all other storage, the canary
//! being above that again. A linear overflow of any array then reaches the
//! canary before it reaches another object. An address-taken scalar is
//! ordinary storage here: what the order guards it against is the overflow,
//! not the address.
//!
//! The pass always coalesces the whole movable frame (declared locals
//! included) so the emitted machine code is independent of whether debug
//! info is requested. `run` returns, per function, where each original
//! movable slot went ([`Moves`]), which the DWARF emitter consumes: an
//! EXCLUSIVE slot (the new offset backs exactly one original slot) carries
//! `Some(new_off)` and its location is rewritten to the new offset; a
//! SHARED slot (the new offset backs disjoint-lifetime storage) carries
//! `None` and its location is dropped, since no single frame address holds
//! it for the whole scope.

use super::super::ir::{BinOp, BlockId, FunctionSsa, Inst, RegionMember, ValueId};
use super::mem2reg::SuccGraph;
use super::operands::accessed;
use crate::badc_codegen::ir::CallOperands;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

/// Where each function's original movable slots went, by its `ent_pc`:
/// the post-coalesce DWARF classification of a slot is `Some(new_off)`
/// (exclusive) or `None` (shared).
pub(crate) type CoalesceDwarf = BTreeMap<usize, Moves<Option<i64>>>;

/// The slot that still holds this variable for its entire lifetime.
/// Promotion and slot sharing leave no single address for a debugger.
pub fn debug_slot(
    moves: &CoalesceDwarf,
    promoted: &BTreeMap<usize, Vec<i64>>,
    ent_pc: usize,
    slot: i64,
) -> Option<i64> {
    if promoted
        .get(&ent_pc)
        .is_some_and(|slots| slots.contains(&slot))
    {
        return None;
    }
    moves
        .get(&ent_pc)
        .and_then(|m| m.get(slot))
        .unwrap_or(Some(slot))
}

/// Drops the ends of lifetimes. The coalescing is the last to read them.
pub(crate) fn drop_markers(func: &mut FunctionSsa) {
    for v in 0..func.insts.len() {
        if func.insts[v].is_lifetime_marker() {
            func.blank(v);
        }
    }
}

/// `compact` (the -O post-inline mode) repacks the frame even when fewer
/// than two slots can share: slots whose every access mem2reg promoted or
/// the branch folds pruned are dropped and the survivors are renumbered
/// densely, so a spliced-then-promoted callee region stops occupying the
/// frame. Without it (the -O0 mode) a function that has nothing to share
/// is left untouched.
///
/// `ssp` is the run's `-fstack-protector*` selection. A function it
/// protects has its storage ordered as well as packed, so the repack runs
/// for such a function even when it can share nothing and frees no slot.
pub(crate) fn run(
    funcs: &mut [FunctionSsa],
    compact: bool,
    ssp: super::super::StackProtect,
) -> CoalesceDwarf {
    run_with_parameters(funcs, compact, ssp, &[])
}

/// Some frontends copy parameters into ordinary negative frame slots.
/// At -O0 keep those homes available throughout the function for the
/// debugger, like a parameter in a caller-provided argument cell.
pub(crate) fn run_with_parameters(
    funcs: &mut [FunctionSsa],
    compact: bool,
    ssp: super::super::StackProtect,
    variables: &[crate::badc_codegen::program::VariableInfo],
) -> CoalesceDwarf {
    let mut homes: BTreeMap<usize, Vec<i64>> = BTreeMap::new();
    for v in variables {
        if v.is_parameter && v.fp_slot < 0 {
            homes
                .entry(v.function_bc_pc as usize)
                .or_default()
                .push(v.fp_slot);
        }
    }
    let moves = super::pool::map_mut(funcs, |f| {
        // `has_frame` is true here: a function with storage to order has one.
        let protected = super::emit_common::protected(f, ssp, true);
        let params = homes.get(&f.ent_pc).map_or(&[][..], Vec::as_slice);
        (
            f.ent_pc,
            coalesce_with_parameters(f, compact, protected, params),
        )
    });
    moves.into_iter().filter(|(_, m)| !m.is_empty()).collect()
}

/// One block of the compacted frame, in the order the blocks are placed.
/// A group and a single keep storage of their own; a color is one block
/// its live-disjoint members share.
#[derive(Clone, Copy)]
enum Unit {
    Group(usize),
    Single(i64),
    GroupColor(usize),
    ScalarColor(usize),
}

/// What a value means to the frame: an address into a movable object's
/// cells (`Some(byte_off)` when the offset from the base is a constant),
/// or nothing this pass tracks.
#[derive(Clone, Copy, PartialEq)]
enum Ref {
    Ptr(i64, Option<i64>),
    Other,
}

/// The bases whose address flows where this pass does not follow, and the
/// instruction each flow happens at.
#[derive(Default)]
struct Escapes {
    bases: BTreeSet<i64>,
    at: Vec<(u32, i64)>,
}

impl Escapes {
    fn insert(&mut self, pc: u32, base: i64) {
        self.bases.insert(base);
        self.at.push((pc, base));
    }
}

/// Resolve `v` to a [`Ref`], memoised, with an in-progress guard against
/// the cyclic references the unordered SSA tape may carry (a cycle
/// resolves to `Other`; the phi feeding it escapes its operands through
/// the use scan). Address arithmetic that cannot stay inside one object
/// records the operand bases in `escaped`: adding two addresses, or
/// subtracting addresses of different objects (C99 6.5.6p9 defines the
/// difference only within one array). A same-object difference is an
/// integer with no reconstructible address, so it neither escapes nor
/// propagates.
fn resolve(
    insts: &[Inst],
    v: ValueId,
    movable: &impl Fn(i64) -> bool,
    state: &mut [u8],
    memo: &mut [Ref],
    escaped: &mut Escapes,
) -> Ref {
    let vi = v as usize;
    if vi >= insts.len() {
        return Ref::Other;
    }
    match state[vi] {
        1 => return Ref::Other,
        2 => return memo[vi],
        _ => {}
    }
    state[vi] = 1;
    let imm = |id: ValueId| match insts.get(id as usize) {
        Some(Inst::Imm(k)) => Some(*k),
        _ => None,
    };
    let r = match &insts[vi] {
        Inst::LocalAddr(s) if movable(*s) => Ref::Ptr(*s, Some(0)),
        Inst::Copy {
            value,
            is_fp: false,
        } => resolve(insts, *value, movable, state, memo, escaped),
        Inst::BinopI {
            op: op @ (BinOp::Add | BinOp::Sub),
            lhs,
            rhs_imm,
        } => match resolve(insts, *lhs, movable, state, memo, escaped) {
            Ref::Ptr(b, o) => {
                let k = if *op == BinOp::Add {
                    *rhs_imm
                } else {
                    rhs_imm.wrapping_neg()
                };
                Ref::Ptr(b, o.map(|o| o.wrapping_add(k)))
            }
            _ => Ref::Other,
        },
        Inst::Binop {
            op: BinOp::Add,
            lhs,
            rhs,
        } => {
            let rl = resolve(insts, *lhs, movable, state, memo, escaped);
            let rr = resolve(insts, *rhs, movable, state, memo, escaped);
            match (rl, rr) {
                (Ref::Ptr(a, _), Ref::Ptr(b, _)) => {
                    escaped.insert(v, a);
                    escaped.insert(v, b);
                    Ref::Other
                }
                (Ref::Ptr(b, o), _) => {
                    Ref::Ptr(b, o.and_then(|o| imm(*rhs).map(|k| o.wrapping_add(k))))
                }
                (_, Ref::Ptr(b, o)) => {
                    Ref::Ptr(b, o.and_then(|o| imm(*lhs).map(|k| o.wrapping_add(k))))
                }
                _ => Ref::Other,
            }
        }
        Inst::Binop {
            op: BinOp::Sub,
            lhs,
            rhs,
        } => {
            let rl = resolve(insts, *lhs, movable, state, memo, escaped);
            let rr = resolve(insts, *rhs, movable, state, memo, escaped);
            match (rl, rr) {
                (Ref::Ptr(a, _), Ref::Ptr(b, _)) => {
                    if a != b {
                        escaped.insert(v, a);
                        escaped.insert(v, b);
                    }
                    Ref::Other
                }
                (Ref::Ptr(b, o), _) => {
                    Ref::Ptr(b, o.and_then(|o| imm(*rhs).map(|k| o.wrapping_sub(k))))
                }
                (_, Ref::Ptr(b, _)) => {
                    escaped.insert(v, b);
                    Ref::Other
                }
                _ => Ref::Other,
            }
        }
        _ => Ref::Other,
    };
    state[vi] = 2;
    memo[vi] = r;
    r
}

/// Whether the pass may give two of `f`'s slots one storage: not across a
/// returns-twice call or stack-pointer asm (see `coalesce`).
pub(crate) fn shares_storage(f: &FunctionSsa) -> bool {
    !(f.has_returns_twice_call || f.has_sp_asm())
}

/// Group event kinds. `START` (address take) begins the lifetime but
/// touches no memory, so it never interferes by itself.
const READ: u8 = 1;
const WRITE: u8 = 2;
const START: u8 = 4;
/// End of the object's lifetime (`Inst::LifetimeEnd`). Not a read: it
/// closes a scoped group's busy range instead of extending it.
const END: u8 = 8;
/// The address flows where this pass does not follow, until the end marker.
const ESCAPE: u8 = 16;

/// What the use scan finds: each base's byte extent from its constant
/// accesses, the group events by pc (`raw_events`, a direct slot event
/// carrying its cell offset until groups form), and each
/// `Inst::LifetimeEnd` as `(pc, base)` in tape order.
struct UseScan {
    extent: BTreeMap<i64, i64>,
    raw_events: Vec<(u32, i64, u8)>,
    end_events: Vec<(u32, i64)>,
}

/// Use scan: classify every reference to a resolved address, extending
/// each base's byte extent from constant-offset accesses (a parser
/// temporary -- a struct call result, a compound literal -- carries no
/// recorded size) and collecting per-instruction group events. Anything
/// outside the whitelist escapes the base. A variable-offset access
/// stays inside its object (C99 6.5.6p8), so it is admitted only for a
/// base whose size is recorded; an unrecorded base gives it no bound.
fn use_scan(
    f: &FunctionSsa,
    (in_block, refs, recorded): (&[bool], &[Ref], &BTreeMap<i64, i64>),
    movable: &impl Fn(i64) -> bool,
    (escaped, sole): (&mut Escapes, &mut BTreeSet<i64>),
) -> UseScan {
    let base_of = |v: ValueId| match refs.get(v as usize) {
        Some(Ref::Ptr(b, o)) => Some((*b, *o)),
        _ => None,
    };
    let mut extent: BTreeMap<i64, i64> = BTreeMap::new();
    let mut raw_events: Vec<(u32, i64, u8)> = Vec::new();
    let mut end_events: Vec<(u32, i64)> = Vec::new();
    // Constant access at `base+off..+width`: extend the extent; a range
    // reaching below the base, or further than any object, leaves the
    // object and escapes it.
    let touch = |extent: &mut BTreeMap<i64, i64>,
                 escaped: &mut Escapes,
                 pc: u32,
                 base: i64,
                 off: Option<i64>,
                 width: i64| {
        match off {
            Some(o) if o >= 0 && accessed(o, 0, width).is_some() => {
                let e = extent.entry(base).or_insert(0);
                *e = (*e).max(o + width);
                true
            }
            Some(_) => {
                escaped.insert(pc, base);
                false
            }
            None => {
                if recorded.contains_key(&base) {
                    true
                } else {
                    escaped.insert(pc, base);
                    false
                }
            }
        }
    };
    for (i, inst) in f.insts.iter().enumerate().filter(|(i, _)| in_block[*i]) {
        let pc = i as u32;
        match inst {
            // Address arithmetic and copies already consumed by `resolve`.
            Inst::Copy { is_fp: false, .. }
            | Inst::BinopI {
                op: BinOp::Add | BinOp::Sub,
                ..
            }
            | Inst::Binop {
                op: BinOp::Add | BinOp::Sub,
                ..
            } => {}
            // A pointer comparison reads no memory and its result
            // carries no reconstructible address (C99 6.5.8), but it
            // observes the object's identity: two objects whose
            // addresses are compared must both hold their storage at
            // that point (C99 6.5.9p6), so each operand's object is
            // in use there.
            Inst::Binop {
                op:
                    BinOp::Eq
                    | BinOp::Ne
                    | BinOp::Lt
                    | BinOp::Gt
                    | BinOp::Le
                    | BinOp::Ge
                    | BinOp::Ult
                    | BinOp::Ugt
                    | BinOp::Ule
                    | BinOp::Uge,
                lhs,
                rhs,
            } => {
                for v in [*lhs, *rhs] {
                    if let Some((base, _)) = base_of(v) {
                        raw_events.push((pc, base, READ));
                    }
                }
            }
            Inst::Load {
                addr,
                disp,
                kind,
                volatile,
                ..
            } => {
                if let Some((base, off)) = base_of(*addr) {
                    // A volatile object must keep its own storage across
                    // control transfers the CFG does not model.
                    if *volatile {
                        sole.insert(base);
                    } else if touch(
                        &mut extent,
                        escaped,
                        pc,
                        base,
                        off.map(|o| o.wrapping_add(i64::from(*disp))),
                        i64::from(kind.bytes()),
                    ) {
                        raw_events.push((pc, base, READ));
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
                if let Some((base, off)) = base_of(*addr) {
                    if *volatile {
                        sole.insert(base);
                    } else if touch(
                        &mut extent,
                        escaped,
                        pc,
                        base,
                        off.map(|o| o.wrapping_add(i64::from(*disp))),
                        i64::from(kind.object_bytes()),
                    ) {
                        raw_events.push((pc, base, WRITE));
                    }
                }
                // A stored address flows to memory this pass does not
                // follow.
                if let Some((base, _)) = base_of(*value) {
                    escaped.insert(pc, base);
                }
            }
            Inst::Mzero { dst, size, .. } => {
                if let Some((base, off)) = base_of(*dst) {
                    if off.is_some() && touch(&mut extent, escaped, pc, base, off, *size) {
                        raw_events.push((pc, base, WRITE));
                    } else if off.is_none() {
                        escaped.insert(pc, base);
                    }
                }
            }
            Inst::Mcpy { dst, src, size, .. } => {
                if let Some((base, off)) = base_of(*dst) {
                    // A variable-offset block write has no field bound;
                    // decline it rather than trust the recorded size.
                    if off.is_some() && touch(&mut extent, escaped, pc, base, off, *size) {
                        raw_events.push((pc, base, WRITE));
                    } else if off.is_none() {
                        escaped.insert(pc, base);
                    }
                }
                if let Some((base, off)) = base_of(*src) {
                    if off.is_some() && touch(&mut extent, escaped, pc, base, off, *size) {
                        raw_events.push((pc, base, READ));
                    } else if off.is_none() {
                        escaped.insert(pc, base);
                    }
                }
            }
            Inst::Call { call, .. }
            | Inst::CallIndirect { call, .. }
            | Inst::CallExt { call, .. } => {
                let CallOperands {
                    arg_aggs,
                    args,
                    ret_agg,
                    ret_slot_local,
                    ..
                } = &**call;
                for (k, &a) in args.iter().enumerate() {
                    let Some((base, off)) = base_of(a) else {
                        continue;
                    };
                    // The out-pointer of an aggregate return outside the
                    // host ABI addresses the recorded result temporary the
                    // callee writes whole, bounded by the call as the host
                    // ABI's result slot is below.
                    if k == 0
                        && ret_agg.is_none()
                        && base == *ret_slot_local
                        && off == Some(0)
                        && let Some(&cells) = recorded.get(&base)
                    {
                        if touch(&mut extent, escaped, pc, base, off, cells * 8) {
                            raw_events.push((pc, base, WRITE));
                        }
                        continue;
                    }
                    // A by-value aggregate argument is read (and, on the
                    // memory-passed ABIs, scratched) during the call and
                    // the callee's copy dies at its return, so the call
                    // is a bounded access. A plain pointer argument the
                    // callee may retain escapes.
                    match arg_aggs.get(k).copied().flatten() {
                        Some(ai) if off.is_some() => {
                            let size = f
                                .agg_descs
                                .get(ai as usize)
                                .map(|d| d.size as i64)
                                .unwrap_or(0);
                            if touch(&mut extent, escaped, pc, base, off, size) {
                                raw_events.push((pc, base, READ | WRITE));
                            }
                        }
                        _ => {
                            escaped.insert(pc, base);
                        }
                    }
                }
                if let Inst::CallIndirect { target, .. } = inst
                    && let Some((base, _)) = base_of(*target)
                {
                    escaped.insert(pc, base);
                }
                // An aggregate return writes its whole result through
                // the out-pointer; the pointer is emit-internal (never a
                // C-level lvalue address), so the call bounds it.
                // One that hands on the caller's own pointer only reads its slot.
                if let Some(ai) = ret_agg
                    && movable(*ret_slot_local)
                    && *ret_slot_local != f.indirect_result_slot
                    && let Some(d) = f.agg_descs.get(*ai as usize)
                {
                    let e = extent.entry(*ret_slot_local).or_insert(0);
                    *e = (*e).max(d.size as i64);
                    raw_events.push((pc, *ret_slot_local, WRITE));
                }
            }
            Inst::LocalAddr(base) if movable(*base) => {
                raw_events.push((pc, *base, START));
            }
            // The front end states where the object's lifetime ends.
            // Whether the group takes it as an event is decided once
            // the groups are formed, below.
            Inst::LifetimeEnd(off) if movable(*off) => {
                end_events.push((pc, *off));
            }
            Inst::LoadLocal { off, volatile, .. } if movable(*off) => {
                raw_events.push((pc, *off, READ));
                if *volatile {
                    sole.insert(*off);
                }
            }
            Inst::StoreLocal {
                off,
                value,
                volatile,
                ..
            } if movable(*off) => {
                raw_events.push((pc, *off, WRITE));
                if *volatile {
                    sole.insert(*off);
                }
                if let Some((base, _)) = base_of(*value) {
                    escaped.insert(pc, base);
                }
            }
            other => {
                // Everything else -- asm, atomics, intrinsics, phis,
                // segment accesses, non-address arithmetic -- launders
                // or retains the address.
                super::operands::for_each_operand(other, |v| {
                    if let Some((base, _)) = base_of(v) {
                        escaped.insert(pc, base);
                    }
                });
            }
        }
    }
    UseScan {
        extent,
        raw_events,
        end_events,
    }
}

/// Which groups may share storage, which need a lifetime marker to bound
/// them, and which are an over-aligned region member's whole block.
struct GroupSplit {
    shareable: Vec<bool>,
    needs_bound: Vec<bool>,
    region_group: Vec<bool>,
}

/// Split the groups: a group is shareable only when nothing pins it and
/// its every access is on the event tape. An event-free group (all
/// accesses promoted or pruned) is reserved so the compact repack can
/// drop it whole.
///
/// `bounded_by_markers` says whether the lifetime markers speak for the
/// cells `lo..=hi`; the slots of `escaped_bases`, `sole`, `field_slots`
/// and `region_slots` pin the groups that hold them.
#[allow(clippy::type_complexity)]
fn split_groups(
    groups: &[(i64, i64)],
    raw_events: &[(u32, i64, u8)],
    bounded_by_markers: impl Fn(i64, i64) -> bool,
    (escaped_bases, region_cells, named): (&BTreeSet<i64>, &BTreeMap<i64, i64>, &BTreeSet<i64>),
    (dedicated, sole, field_slots, region_slots): (
        bool,
        &BTreeSet<i64>,
        &BTreeSet<i64>,
        &BTreeSet<i64>,
    ),
) -> GroupSplit {
    let ng = groups.len();
    let mut shareable = alloc::vec![false; ng];
    let mut has_events = alloc::vec![false; ng];
    // A group whose address no live value names is storage the emit
    // reaches only through the cells the events already account for; it
    // takes no lifetime marker, so the repack can still drop it whole.
    let mut has_addr = alloc::vec![false; ng];
    for &(_, base, kind) in raw_events {
        if let Some(g) = group_containing(groups, base) {
            has_events[g] |= kind != START;
            has_addr[g] |= kind == START;
        }
    }
    // Which groups the markers may speak for, and which need them. A
    // group whose every access is on the tape is already bounded by
    // those accesses; giving it the marker as well would only stretch
    // its range to the end of its block.
    let mut bounded = alloc::vec![false; ng];
    let mut needs_bound = alloc::vec![false; ng];
    for (g, &(lo, hi)) in groups.iter().enumerate() {
        // Sharing storage between two objects costs both their debug
        // locations, since no single frame address holds either for its
        // whole scope and badc's DWARF has no lexical-block DIE to place
        // them in. At -O0 the declared objects keep their locations and
        // the frame keeps their slots; the repack mode takes the frame.
        bounded[g] = bounded_by_markers(lo, hi);
        needs_bound[g] = has_addr[g] && (!has_events[g] || any_in(escaped_bases, lo, hi));
    }
    // An interior cell another object names keeps the group ordinary
    // storage: the -O0 front end reuses a full expression's temporary cells
    // for a later declaration.
    let region_group: Vec<bool> = groups
        .iter()
        .map(|&(lo, hi)| {
            region_cells.get(&lo).is_some_and(|&c| hi == lo + c - 1)
                && (lo == hi || !any_in(named, lo + 1, hi))
        })
        .collect();
    for (g, &(lo, hi)) in groups.iter().enumerate() {
        if needs_bound[g] && bounded[g] {
            has_events[g] = true;
        }
        let pinned = dedicated
            || !has_events[g]
            || (needs_bound[g] && !bounded[g])
            || any_in(sole, lo, hi)
            || any_in(field_slots, lo, hi)
            || (!region_group[g] && any_in(region_slots, lo, hi));
        shareable[g] = !pinned;
    }
    GroupSplit {
        shareable,
        needs_bound,
        region_group,
    }
}

/// The directly accessed cells outside every group: the ones that keep a
/// slot of their own (volatile, region and field slots, and every one under
/// `dedicated`) and the scalar candidates for sharing.
#[allow(clippy::type_complexity)]
fn scalar_slots(
    f: &FunctionSsa,
    (in_block, movable, groups): (&[bool], &impl Fn(i64) -> bool, &[(i64, i64)]),
    (region_slots, field_slots): (&BTreeSet<i64>, &BTreeSet<i64>),
    dedicated: bool,
) -> (BTreeSet<i64>, BTreeSet<i64>) {
    let mut reserved_single: BTreeSet<i64> = BTreeSet::new();
    let mut candidates: BTreeSet<i64> = BTreeSet::new();
    for (_, inst) in f.insts.iter().enumerate().filter(|(i, _)| in_block[*i]) {
        if let Inst::LoadLocal { off, volatile, .. } | Inst::StoreLocal { off, volatile, .. } = inst
            && movable(*off)
            && group_containing(groups, *off).is_none()
        {
            if *volatile || region_slots.contains(off) || field_slots.contains(off) {
                reserved_single.insert(*off);
            } else {
                candidates.insert(*off);
            }
        }
    }
    for &off in field_slots {
        if group_containing(groups, off).is_none() {
            reserved_single.insert(off);
        }
    }
    candidates.retain(|off| !reserved_single.contains(off));
    // Under `dedicated` no slot may share storage; every candidate keeps its
    // own offset through the reserved path, which drops the unreferenced.
    if dedicated {
        reserved_single.append(&mut candidates);
    }
    (reserved_single, candidates)
}

/// The index of the group, of `groups` sorted by their first cell, that
/// holds cell `off`.
fn group_containing(groups: &[(i64, i64)], off: i64) -> Option<usize> {
    match groups.binary_search_by(|g| g.0.cmp(&off)) {
        Ok(i) => Some(i),
        Err(i) => (i > 0 && groups[i - 1].1 >= off).then(|| i - 1),
    }
}

/// The shareable groups (`sidx`, with their index `sg_of` by group) and
/// which of them interfere, as `sidx.len()` rows of `gwords` words.
struct GroupInterference {
    sidx: Vec<usize>,
    sg_of: BTreeMap<usize, usize>,
    gwords: usize,
    g_interfere: Vec<u64>,
}

/// The part of the events of a block that the groups of each word are in.
type Spans = BTreeMap<usize, core::ops::Range<usize>>;

/// Group lifetime: a shareable group is busy from its first event (a
/// store, or the address take that every access data-depends on) to its
/// last read. Partial stores cannot kill a group, so reads gen and
/// nothing kills: two reachability relations bound the busy range, "a
/// read is still reachable" (backward) and "some event has happened"
/// (forward), and two groups interfere when one has an access inside
/// the other's busy range. The busy ranges of 64 groups at a time are
/// computed, so the tables have a word for each block.
#[allow(clippy::type_complexity)]
fn group_interference(
    f: &FunctionSsa,
    graph: &SuccGraph,
    groups: &[(i64, i64)],
    (shareable, scoped): (&[bool], &[bool]),
    (raw_events, term_escapes): (&[(u32, i64, u8)], &[(usize, i64)]),
) -> GroupInterference {
    let sidx: Vec<usize> = (0..groups.len()).filter(|&g| shareable[g]).collect();
    let sg_of: BTreeMap<usize, usize> = sidx.iter().enumerate().map(|(i, &g)| (g, i)).collect();
    let nsg = sidx.len();
    let gwords = nsg.div_ceil(64);
    let nb = f.blocks.len();
    let group_of = |off: i64| group_containing(groups, off);
    // Per-block event tape over the shareable groups, in pc order.
    let mut block_events: Vec<Vec<(u32, usize, u8)>> = alloc::vec![Vec::new(); nb];
    {
        let mut events_at: BTreeMap<u32, Vec<(usize, u8)>> = BTreeMap::new();
        for &(pc, base, kind) in raw_events {
            if let Some(g) = group_of(base)
                && let Some(&sg) = sg_of.get(&g)
            {
                events_at.entry(pc).or_default().push((sg, kind));
            }
        }
        for (b, blk) in f.blocks.iter().enumerate() {
            for (&pc, evs) in events_at.range(blk.inst_range.start..blk.inst_range.end) {
                for &(sg, kind) in evs {
                    block_events[b].push((pc, sg, kind));
                }
            }
        }
        for &(b, base) in term_escapes {
            if let Some(g) = group_of(base)
                && let Some(&sg) = sg_of.get(&g)
            {
                let end = f.blocks[b].inst_range.end;
                block_events[b].push((end, sg, ESCAPE));
            }
        }
    }
    let mut g_interfere = alloc::vec![0u64; nsg * gwords];
    let paths = Paths::new(graph);
    let spans: Vec<Spans> = (block_events.iter())
        .map(|evs| {
            let mut spans = BTreeMap::new();
            for (i, &(_, sg, _)) in evs.iter().enumerate() {
                spans.entry(sg / 64).or_insert(i..i).end = i + 1;
            }
            spans
        })
        .collect();
    for word in 0..gwords {
        // The scoped ones among the groups of this word.
        let scoped_mask = (sidx.iter().skip(word * 64).take(64).enumerate())
            .fold(0, |mask, (i, &g)| mask | u64::from(scoped[g]) << i);
        mark_interference(
            &paths,
            &block_events,
            &spans,
            (word, scoped_mask),
            (gwords, &mut g_interfere),
        );
    }
    symmetrize(&mut g_interfere, nsg, gwords);
    GroupInterference {
        sidx,
        sg_of,
        gwords,
        g_interfere,
    }
}

/// The orders of a graph's blocks and components that [`mark_interference`]
/// follows.
struct Paths<'a> {
    graph: &'a SuccGraph,
    rpo: Vec<BlockId>,
    comp: Vec<u32>,
    comp_off: Vec<u32>,
    comp_blocks: Vec<BlockId>,
}

impl<'a> Paths<'a> {
    fn new(graph: &'a SuccGraph) -> Self {
        let mut rpo = graph.postorder();
        rpo.reverse();
        let (comp, ncomp) = graph.scc();
        let (comp_off, comp_blocks) = SuccGraph::blocks_by_comp(&comp, ncomp);
        Paths {
            graph,
            rpo,
            comp,
            comp_off,
            comp_blocks,
        }
    }

    /// The blocks that `b` goes to, or with `forward` those that go to it.
    fn sources(&self, b: BlockId, forward: bool) -> &[BlockId] {
        if forward {
            self.graph.preds_of(b)
        } else {
            self.graph.of(b)
        }
    }

    /// Per component the bits that its blocks have in `own`, and those of
    /// every block that it reaches, or with `forward` that reaches it.
    /// Reachability is constant over a strongly connected component, so the
    /// condensation settles in one sweep over the components in the id order
    /// that `scc` guarantees: no fixed point, no dependence on the visit
    /// order, and no re-visit when a bit arrives late.
    fn reach(&self, own: &[u64], forward: bool) -> Vec<u64> {
        let ncomp = self.comp_off.len() - 1;
        let mut all = alloc::vec![0u64; ncomp];
        for (bits, &c) in own.iter().zip(&self.comp) {
            all[c as usize] |= bits;
        }
        for i in 0..ncomp {
            // Ids ascend towards the sources and descend towards the sinks.
            let c = if forward { ncomp - 1 - i } else { i };
            let blocks = self.comp_off[c] as usize..self.comp_off[c + 1] as usize;
            for &b in &self.comp_blocks[blocks] {
                all[c] |= self.at(&all, b, forward);
            }
        }
        all
    }

    /// The bits of `all`, from [`Self::reach`], at the edges of `b`.
    fn at(&self, all: &[u64], b: BlockId, forward: bool) -> u64 {
        (self.sources(b, forward).iter())
            .fold(0, |bits, &t| bits | all[self.comp[t as usize] as usize])
    }
}

/// Mark which groups interfere with those that the bits of `word` stand for:
/// in the row of each group that has an access, `gwords` words in all.
fn mark_interference(
    paths: &Paths<'_>,
    block_events: &[Vec<(u32, usize, u8)>],
    spans: &[Spans],
    (word, scoped_mask): (usize, u64),
    (gwords, g_interfere): (usize, &mut [u64]),
) {
    // No bit for a group of another word.
    let bit_of = |sg: usize| u64::from(sg / 64 == word) << (sg % 64);
    let span = |b: usize| spans[b].get(&word).cloned().unwrap_or(0..0);
    let nb = block_events.len();
    let mut g_read = alloc::vec![0u64; nb];
    let mut g_event = alloc::vec![0u64; nb];
    let mut g_escape = alloc::vec![0u64; nb];
    // Per block: the groups whose last event in it is the end marker.
    let mut g_end_last = alloc::vec![0u64; nb];
    for (b, evs) in block_events.iter().enumerate() {
        for &(_, sg, kind) in &evs[span(b)] {
            let bit = bit_of(sg);
            g_event[b] |= bit;
            if kind & READ != 0 {
                g_read[b] |= bit;
            }
            if kind & ESCAPE != 0 {
                g_escape[b] |= bit;
            }
            if kind & END != 0 {
                g_end_last[b] |= bit;
            } else {
                g_end_last[b] &= !bit;
            }
        }
    }
    // A scoped group's storage is reached through addresses this pass
    // does not follow, so only the end of the object's lifetime bounds
    // it. `dead_in[b]` is the must-relation "on every path to `b` the end
    // marker ran after the group's last event, or none ran": a path that
    // never entered the object's block carries nothing of it, and the
    // function's entry edge carries nothing at all. Greatest fixed point,
    // swept in reverse postorder until stable -- a gen/kill problem settles
    // in a pass per loop level plus two, where a worklist re-walks the
    // blocks after each late bit; an unreachable block keeps the top.
    let dead_out = |dead_in: &[u64], b: usize| (dead_in[b] & !g_event[b]) | g_end_last[b];
    let mut dead_in = alloc::vec![u64::MAX; nb];
    let mut changed = scoped_mask != 0;
    while changed {
        changed = false;
        for &b in &paths.rpo {
            let preds = paths.graph.preds_of(b).iter();
            let dead = preds.fold(u64::MAX, |d, &p| d & dead_out(&dead_in, p as usize));
            changed |= dead != dead_in[b as usize];
            dead_in[b as usize] = dead;
        }
    }
    let c_read = paths.reach(&g_read, false);
    let c_escape_ahead = paths.reach(&g_escape, false);
    let c_event = paths.reach(&g_event, true);
    let c_escape = paths.reach(&g_escape, true);
    // Group interference: walk each block's events backward; `live` holds
    // the groups still busy at the pc -- a later read reaches them, or,
    // for a scoped group, their end marker has not run yet -- and
    // `first_ev` the pc of each group's first in-block event. An access
    // of g at pc interferes with every other live group already started
    // at pc; two groups accessed by the same instruction interfere
    // directly.
    for (b, evs) in block_events.iter().enumerate() {
        if evs.is_empty() {
            continue;
        }
        let at = |all: &[u64], forward| paths.at(all, b as BlockId, forward);
        let x_in = at(&c_escape, true);
        // A scoped group dead at the exit has no value a later read can
        // see: past its end marker a read is of a new instance (C17 6.2.4p6).
        // It is busy at the exit unless dead there, once escaped on a path
        // here or with an escape ahead.
        let dead = scoped_mask & dead_out(&dead_in, b);
        let escaped = x_in | g_escape[b] | at(&c_escape_ahead, false);
        let mut live = (at(&c_read, false) | (scoped_mask & escaped)) & !dead;
        if live | g_event[b] == 0 {
            continue;
        }
        let s_in = at(&c_event, true);
        let mut first_ev: BTreeMap<usize, u32> = BTreeMap::new();
        let mut first_escape: BTreeMap<usize, u32> = BTreeMap::new();
        // The events that start a scoped group's instance: its first after
        // its end marker, or in a block it enters dead, when that event
        // writes or takes the address. Before one, the group holds nothing
        // a later read can see. A read or escape there is of the instance
        // that ended: a `Return` reads the returned object past its marker.
        let mut fresh: BTreeSet<(u32, usize)> = BTreeSet::new();
        let mut ended = dead_in[b];
        let own = span(b);
        for &(pc, sg, kind) in evs[own.clone()].iter().filter(|e| bit_of(e.1) != 0) {
            let bit = bit_of(sg);
            first_ev.entry(sg).or_insert(pc);
            if kind & ESCAPE != 0 {
                first_escape.entry(sg).or_insert(pc);
            }
            if scoped_mask & ended & bit != 0 && kind & (END | READ | ESCAPE) == 0 {
                fresh.insert((pc, sg));
            }
            ended = if kind & END != 0 {
                ended | bit
            } else {
                ended & !bit
            };
        }
        // The groups whose first event in the block precedes the pc.
        let mut before = g_event[b];
        let mut firsts: Vec<(u32, usize)> = first_ev.iter().map(|(&sg, &pc)| (pc, sg)).collect();
        firsts.sort_unstable();
        // None of the groups is busy behind the last of their events if none is
        // at the exit, nor ahead of the first one if none has started before.
        let (from, mut i) = (
            if s_in == 0 { own.start } else { 0 },
            if live == 0 { own.end } else { evs.len() },
        );
        while i > 0 && i < evs.len() && evs[i].0 == evs[i - 1].0 {
            i += 1;
        }
        while i > from {
            let hi = i;
            let pc = evs[i - 1].0;
            while i > 0 && evs[i - 1].0 == pc {
                i -= 1;
            }
            while let Some(&(_, sg)) = firsts.last().filter(|&&(fp, _)| fp >= pc) {
                before &= !bit_of(sg);
                firsts.pop();
            }
            let at_pc = &evs[i..hi];
            let accesses = || at_pc.iter().filter(|e| e.2 != START).map(|e| e.1);
            let busy = accesses().fold(live & (s_in | before), |bits, sg| bits | bit_of(sg));
            if busy != 0 {
                for sg in accesses() {
                    g_interfere[sg * gwords + word] |= busy & !bit_of(sg);
                }
            }
            for &(_, sg, kind) in at_pc.iter().filter(|e| bit_of(e.1) != 0) {
                let bit = bit_of(sg);
                if kind & (READ | ESCAPE) != 0 {
                    live |= bit;
                }
                // Before its marker the scoped group is busy, unless dead on
                // entry to the block with no earlier event in it, or not yet
                // escaped.
                let earlier = |at: &BTreeMap<usize, u32>| at.get(&sg).is_some_and(|&p| p < pc);
                if kind & END != 0
                    && (dead_in[b] & bit == 0 || earlier(&first_ev))
                    && (x_in & bit != 0 || earlier(&first_escape))
                {
                    live |= bit;
                }
                if fresh.contains(&(pc, sg)) {
                    live &= !bit;
                }
            }
        }
    }
}

#[cfg(test)]
fn coalesce(f: &mut FunctionSsa, compact: bool, protected: bool) -> Moves<Option<i64>> {
    coalesce_with_parameters(f, compact, protected, &[])
}

fn coalesce_with_parameters(
    f: &mut FunctionSsa,
    compact: bool,
    protected: bool,
    params: &[i64],
) -> Moves<Option<i64>> {
    let dedicated = !shares_storage(f);
    place_slots(f, compact, dedicated, protected, params)
}

/// Drop the slots that nothing names and number the others densely. No two
/// come to share storage, so an object that stays keeps its extent, which
/// the passes that split and promote objects read.
pub(crate) fn drop_unreferenced(f: &mut FunctionSsa) {
    let objects = f.multi_cell_slots.clone();
    let moves = place_slots(f, true, true, false, &[]);
    if moves.is_empty() {
        return;
    }
    let kept = objects.into_iter().filter_map(|(base, cells)| {
        let to = moves.get(base).unwrap_or(Some(base));
        to.map(|to| (to, cells))
    });
    f.multi_cell_slots = kept.collect();
}

fn place_slots(
    f: &mut FunctionSsa,
    compact: bool,
    dedicated: bool,
    protected: bool,
    params: &[i64],
) -> Moves<Option<i64>> {
    // A returns-twice call (setjmp family / vfork) re-enters the frame after
    // the first-return path ran, and stack-pointer asm (longjmp / stack-switch
    // idioms) parks an activation the CFG does not model. Live ranges from
    // ordinary liveness do not bound slot lifetime in either case (C99
    // 7.13.2.1p3), so no two slots may share storage -- the same rule the
    // register allocator applies to spill slots. Sharing is what liveness
    // justifies; keeping a slot no instruction and no `FunctionSsa` field
    // names is not, so such a function still drops its unreferenced slots and
    // renumbers the survivors one-to-one below.
    // A non-negative `synthetic_base` marks a walker-built function, one
    // with no declared locals included; hand-built SSA (sys-trampolines)
    // carries -1 and is left alone -- its slot model is not the walker's.
    let synth_base = f.synthetic_base;
    let total = f.locals;
    if synth_base < 0 || total <= 0 {
        return Moves::default();
    }
    // The whole movable frame is coalesced; a slot at offset 0 is not movable.
    let floor = 0;
    if total <= floor {
        return Moves::default();
    }
    let movable = |off: i64| off < 0 && -off > floor && -off <= total;
    // Without -O a debugger finds each of these variables in its own storage.
    let variables = match compact {
        true => Default::default(),
        false => f.unshared.clone(),
    };

    // A dynamic-sp function (alloca / VLA) coalesces like any other: the
    // runtime allocations are sp-carved below the frame, disjoint from the
    // fp-relative locals, and a pointer into them resolves to no slot base.
    // The alloca-top slot named by `AllocaInit` is reserved with the
    // prologue-written slots below.
    let alloca_top = f
        .insts
        .iter()
        .find_map(|i| match i {
            Inst::AllocaInit(off) if *off < 0 => Some(*off),
            _ => None,
        })
        .unwrap_or(0);

    // Instructions covered by a block: the emitted tape. Branch folding
    // deletes blocks but leaves their instructions in `insts`; an access
    // reachable through no block never executes and must not reserve or
    // keep a slot.
    let mut in_block = alloc::vec![false; f.insts.len()];
    for blk in &f.blocks {
        for pc in blk.inst_range.clone() {
            if let Some(b) = in_block.get_mut(pc as usize) {
                *b = true;
            }
        }
    }

    let ni = f.insts.len();
    let mut state = alloc::vec![0u8; ni];
    let mut memo = alloc::vec![Ref::Other; ni];
    let mut escaped = Escapes::default();
    // Slots no lifetime bound may unpin: a volatile object must keep its
    // own storage across the control transfers the CFG does not model
    // (C99 5.1.2.3p2).
    let mut sole: BTreeSet<i64> = BTreeSet::new();
    for v in 0..ni {
        resolve(
            &f.insts,
            v as ValueId,
            &movable,
            &mut state,
            &mut memo,
            &mut escaped,
        );
    }
    let refs = memo;
    let base_of = |v: ValueId| match refs.get(v as usize) {
        Some(Ref::Ptr(b, o)) => Some((*b, *o)),
        _ => None,
    };

    // Recorded object sizes: declared aggregates and struct-by-value
    // parameter copies (seeded from the parser) plus synthetic aggregates
    // (`alloc_synthetic_struct`). Pooled inline regions overlay different
    // callees' objects at one base, so the max size bounds every access.
    let mut recorded: BTreeMap<i64, i64> = BTreeMap::new();
    for &(base, cells) in &f.multi_cell_slots {
        if movable(base) && cells >= 1 {
            let e = recorded.entry(base).or_insert(0);
            *e = (*e).max(cells);
        }
    }

    let UseScan {
        extent,
        mut raw_events,
        end_events,
    } = use_scan(
        f,
        (&in_block, &refs, &recorded),
        &movable,
        (&mut escaped, &mut sole),
    );
    // An address reaching a terminator escapes, at the end of its block.
    let mut term_escapes: Vec<(usize, i64)> = Vec::new();
    for (b, blk) in f.blocks.iter().enumerate() {
        let mut t = blk.terminator;
        t.for_each_operand_mut(|v| {
            if let Some((base, _)) = base_of(*v) {
                escaped.bases.insert(base);
                term_escapes.push((b, base));
            }
        });
    }
    for &(pc, base) in &escaped.at {
        raw_events.push((pc, base, ESCAPE));
    }
    // Group formation: one cell interval per address-reached object, from
    // the recorded sizes, the derived extents, and a one-cell interval per
    // bare taken address. Overlapping intervals merge (pooled inline
    // regions overlay objects at one base); adjacent distinct objects stay
    // distinct so they can share.
    let mut ranges: Vec<(i64, i64)> = Vec::new();
    for (&base, &cells) in &recorded {
        ranges.push((base, base + cells - 1));
    }
    // A zero-byte access, as of an empty record, reaches no cell.
    for (&base, &bytes) in extent.iter().filter(|e| *e.1 > 0) {
        ranges.push((base, base + (bytes + 7) / 8 - 1));
    }
    for r in refs.iter() {
        if let Ref::Ptr(b, _) = r {
            ranges.push((*b, *b));
        }
    }
    ranges.retain(|&(lo, _)| movable(lo));
    for r in &mut ranges {
        r.1 = r.1.min(-1 - floor);
    }
    ranges.sort_unstable();
    let mut groups: Vec<(i64, i64)> = Vec::new();
    for (lo, hi) in ranges {
        match groups.last_mut() {
            Some(g) if lo <= g.1 => g.1 = g.1.max(hi),
            _ => groups.push((lo, hi)),
        }
    }
    let group_of = |off: i64| group_containing(&groups, off);

    // Slots the emit reaches only through a `FunctionSsa` field, never an
    // instruction: the prologue stores of the indirect-result pointer, of a
    // narrow float parameter, and of a by-value aggregate parameter all
    // land here, so their lifetime starts at entry, as a filter funclet's
    // access does. The variables of an unoptimized frame stay with them.
    let mut field_slots: BTreeSet<i64> = BTreeSet::new();
    if movable(f.indirect_result_slot) {
        field_slots.insert(f.indirect_result_slot);
    }
    for &s in f
        .param_local_slots
        .iter()
        .chain(&f.funclet_slots)
        .chain(params)
        .chain(&variables)
    {
        if movable(s) {
            field_slots.insert(s);
        }
    }
    // The alloca-top slot stays dedicated. Its `AllocaInit` operand is a
    // positive slot index the emit reads only as a dynamic-sp flag, so it
    // is not renumbered.
    if movable(alloca_top) {
        field_slots.insert(alloca_top);
    }
    // An over-aligned region member's storage is its region block, so its
    // cells here hold nothing: a group that is exactly a member's cells is
    // keyed past the storage below, and shares only with other members. A
    // group reaching past a member's cells stays ordinary storage.
    let region_slots: BTreeSet<i64> = f.over_aligned.iter().map(|m| m.slot).collect();
    let region_cells: BTreeMap<i64, i64> = f
        .over_aligned
        .iter()
        .map(|m| (m.slot, (m.size + 7) / 8))
        .collect();

    // Cells whose object states the end of its lifetime (C99 6.2.4p2).
    // The object's footprint is what the pass already derived for it: its
    // recorded cell count and the extent its own accesses reach, both of
    // which stay inside the object -- an access below the base escapes it
    // and one past the recorded size widened the group the same way.
    let mut ends: Vec<(i64, i64)> = Vec::new();
    for &(_, base) in &end_events {
        let cells = recorded
            .get(&base)
            .copied()
            .unwrap_or(0)
            .max(extent.get(&base).map_or(0, |&b| (b + 7) / 8))
            .max(1);
        ends.push((base.max(-total), (base + cells - 1).min(-1 - floor)));
    }
    ends.sort_unstable();
    let mut joined: Vec<(i64, i64)> = Vec::new();
    for (lo, hi) in ends.into_iter().filter(|r| r.0 <= r.1) {
        match joined.last_mut() {
            Some(r) if lo <= r.1 + 1 => r.1 = r.1.max(hi),
            _ => joined.push((lo, hi)),
        }
    }
    let all_bounded = |lo: i64, hi: i64| {
        let at = joined.partition_point(|r| r.0 <= lo);
        at > 0 && joined[at - 1].1 >= hi
    };

    let ng = groups.len();
    let GroupSplit {
        shareable,
        needs_bound,
        region_group,
    } = split_groups(
        &groups,
        &raw_events,
        |lo, hi| compact && all_bounded(lo, hi),
        (&escaped.bases, &region_cells, &named_cells(f)),
        (dedicated, &sole, &field_slots, &region_slots),
    );
    // An escaped object is accessed through addresses this pass does not
    // follow, so nothing bounds its storage but the end of its lifetime:
    // take each marker as a read of the group, which runs its busy range
    // from its first event to the marker. Two groups whose ranges overlap
    // then always put one range's endpoint event inside the other's, which
    // is what the interference walk below marks on.
    let mut scoped = alloc::vec![false; ng];
    for &(pc, base) in &end_events {
        if let Some(g) = group_of(base)
            && shareable[g]
            && needs_bound[g]
        {
            scoped[g] = true;
            raw_events.push((pc, base, END));
        }
    }

    let (reserved_single, candidates) = scalar_slots(
        f,
        (&in_block, &movable, &groups),
        (&region_slots, &field_slots),
        dedicated,
    );
    let n_shareable = shareable.iter().filter(|&&s| s).count();
    // Nothing to share leaves the -O0 frame untouched; the compact mode
    // still repacks so unreferenced slots are dropped, a protected frame so
    // the ordering below is applied, and a region member so its cells go.
    if !compact && !protected && region_cells.is_empty() && candidates.len() < 2 && n_shareable < 2
    {
        return Moves::default();
    }

    let slots: Vec<i64> = candidates.iter().copied().collect();
    let slot_bit: BTreeMap<i64, usize> = slots.iter().enumerate().map(|(i, &o)| (o, i)).collect();
    let graph = SuccGraph::current(f);
    let (color, ncolors) = color_slots(f, &graph, &slot_bit);

    let GroupInterference {
        sidx,
        sg_of,
        gwords,
        g_interfere,
    } = group_interference(
        f,
        &graph,
        &groups,
        (&shareable, &scoped),
        (&raw_events, &term_escapes),
    );
    let nsg = sidx.len();
    // Color the shareable groups, widest first, so a color's width is
    // fixed by its first member and later members always fit.
    let mut order: Vec<usize> = (0..nsg).collect();
    let width = |sg: usize| {
        let (lo, hi) = groups[sidx[sg]];
        hi - lo + 1
    };
    order.sort_by_key(|&sg| (-width(sg), groups[sidx[sg]].0));
    let mut greedy = Greedy::new(nsg);
    let mut g_color_width: Vec<i64> = Vec::new();
    // Region members and frame storage take separate colors.
    let mut g_color_region: Vec<bool> = Vec::new();
    for &sg in &order {
        let region = region_group[sidx[sg]];
        let row = &g_interfere[sg * gwords..(sg + 1) * gwords];
        let c = greedy.color(sg, row, |c| g_color_region[c] == region);
        if c == g_color_width.len() {
            g_color_width.push(width(sg));
            g_color_region.push(region);
        }
    }
    let g_ncolors = g_color_width.len();
    let g_color = greedy.color;

    // Compact the movable region. Magnitudes are assigned just past the
    // floor: reserved groups first (each a contiguous block, order
    // preserved so the base stays the lowest address and interior pointer
    // arithmetic still lands), then reserved singles, then one block per
    // group color with every member packed against its high end, then one
    // slot per scalar color. Slots at or below the floor and the
    // parameter slots (positive offsets) are not in the map and keep their
    // offset.
    // In compact mode a reserved group no live instruction or
    // `FunctionSsa` field reaches -- every access was promoted or sits in
    // a deleted block -- is dropped rather than repacked.
    let mut referenced: BTreeSet<i64> = field_slots.clone();
    if compact {
        let emitted = f.insts.iter().enumerate().filter(|(i, _)| in_block[*i]);
        referenced.extend(emitted.filter_map(|(_, inst)| inst.named_local()));
    }
    // The units in placement order. A protected frame reorders this list
    // and nothing else, so the two orders differ only in where array
    // storage sits.
    let mut units: Vec<Unit> = Vec::new();
    let group_live = |g: usize| {
        let (lo, hi) = groups[g];
        !compact || any_in(&referenced, lo, hi)
    };
    for g in 0..ng {
        if !shareable[g] && !region_group[g] && group_live(g) {
            units.push(Unit::Group(g));
        }
    }
    let region_single = |off: i64| region_cells.contains_key(&off) && group_of(off).is_none();
    units.extend(
        reserved_single
            .iter()
            .filter(|&&off| !region_single(off))
            .map(|&off| Unit::Single(off)),
    );
    units.extend(
        (0..g_ncolors)
            .filter(|&c| !g_color_region[c])
            .map(Unit::GroupColor),
    );
    {
        let mut seen = alloc::vec![false; ncolors];
        for &c in color.iter() {
            if !seen[c] {
                seen[c] = true;
                units.push(Unit::ScalarColor(c));
            }
        }
    }
    // A protected frame moves array storage above the rest. The partition
    // is stable, so every other placement decision above survives it and
    // the result is a function of the input alone.
    let mut reordered = false;
    if protected {
        // An array is an aggregate, so its base always forms a group; the
        // single and scalar-color cases below cost nothing and keep the
        // classification total.
        let mut group_holds = alloc::vec![false; ng];
        let mut single_holds: BTreeSet<i64> = BTreeSet::new();
        for &base in &f.array_slots {
            if !movable(base) {
                continue;
            }
            match group_of(base) {
                Some(g) => group_holds[g] = true,
                None => {
                    single_holds.insert(base);
                }
            }
        }
        let mut gcolor_holds = alloc::vec![false; g_ncolors];
        for sg in 0..nsg {
            gcolor_holds[g_color[sg]] |= group_holds[sidx[sg]];
        }
        let mut scolor_holds = alloc::vec![false; ncolors];
        for (i, &off) in slots.iter().enumerate() {
            scolor_holds[color[i]] |= single_holds.contains(&off);
        }
        let holds_array = |u: &Unit| match *u {
            Unit::Group(g) => group_holds[g],
            Unit::Single(off) => single_holds.contains(&off),
            Unit::GroupColor(c) => gcolor_holds[c],
            Unit::ScalarColor(c) => scolor_holds[c],
        };
        reordered = units
            .windows(2)
            .any(|w| !holds_array(&w[0]) && holds_array(&w[1]));
        units.sort_by_key(|u| !holds_array(u));
    }
    let mut new_off = Moves::<i64>::default();
    let mut next_mag = floor;
    let mut g_color_mag: Vec<i64> = alloc::vec![0; g_ncolors];
    let mut color_off: Vec<i64> = alloc::vec![0; ncolors];
    for u in &units {
        match *u {
            Unit::Group(g) => {
                let (lo, hi) = groups[g];
                new_off.insert_run((lo, hi), -(next_mag + 1 + (hi - lo)));
                next_mag += hi - lo + 1;
            }
            Unit::Single(off) => {
                next_mag += 1;
                new_off.insert(off, -next_mag);
            }
            Unit::GroupColor(c) => {
                g_color_mag[c] = next_mag;
                next_mag += g_color_width[c];
            }
            Unit::ScalarColor(c) => {
                next_mag += 1;
                color_off[c] = -next_mag;
            }
        }
    }
    // Cells of a color's shared block map to the members' original
    // offsets; whether any is exclusive is decided per color below.
    let mut shared_cells: BTreeSet<i64> = BTreeSet::new();
    let mut shared_runs: BTreeSet<i64> = BTreeSet::new();
    let mut g_members = alloc::vec![0usize; g_ncolors];
    for sg in 0..nsg {
        g_members[g_color[sg]] += 1;
    }
    for sg in 0..nsg {
        if region_group[sidx[sg]] {
            continue;
        }
        let (lo, hi) = groups[sidx[sg]];
        let w = hi - lo + 1;
        let mag = g_color_mag[g_color[sg]];
        new_off.insert_run((lo, hi), -(mag + 1 + (hi - lo)));
        if g_members[g_color[sg]] > 1 {
            shared_runs.insert(lo);
        }
        debug_assert!(w <= g_color_width[g_color[sg]]);
    }
    for (i, &off) in slots.iter().enumerate() {
        new_off.insert(off, color_off[color[i]]);
    }
    let new_locals = next_mag;
    // Each region member is keyed past the original frame, so the key names
    // its region block and neither a frame cell nor any slot the debug info
    // still knows by its old offset; nothing names the member's interior
    // cells. An unreferenced member takes no key and drops with its entry.
    let keyed_group = |off: i64| group_of(off).filter(|&g| region_group[g] && groups[g].0 == off);
    let mut next_key = total;
    for m in &f.over_aligned {
        let live = match keyed_group(m.slot) {
            Some(g) => group_live(g),
            None => region_single(m.slot) && (!compact || referenced.contains(&m.slot)),
        };
        if live {
            next_key += 1;
            new_off.insert(m.slot, -next_key);
        }
    }
    debug_assert!(
        f.insts.iter().all(|i| match *i {
            Inst::LocalAddr(off)
            | Inst::LoadLocal { off, .. }
            | Inst::StoreLocal { off, .. }
            | Inst::LifetimeEnd(off) => {
                keyed_group(off).is_some() || group_of(off).is_none_or(|g| !region_group[g])
            }
            _ => true,
        }),
        "an instruction names an interior cell of an over-aligned region member"
    );
    // A repack that frees no slot is discarded: the churn buys nothing.
    // A protected frame still applies one that reordered its storage,
    // which is the point of the repack there and is size-neutral.
    if new_locals > total || (new_locals == total && !reordered) {
        return Moves::default();
    }
    retarget_slots(f, &new_off, &movable);
    let color_of = |off: i64| keyed_group(off).and_then(|g| sg_of.get(&g).map(|&sg| g_color[sg]));
    shared_cells.extend(relayout_region(f, &new_off, &movable, color_of));
    // No object keeps its extent, but the storage that several share does: two
    // of them may have different first cells there.
    f.multi_cell_slots = (0..g_ncolors)
        .filter(|&c| g_members[c] > 1 && !g_color_region[c])
        .map(|c| (-(g_color_mag[c] + g_color_width[c]), g_color_width[c]))
        .collect();
    f.locals = new_locals;

    dwarf_moves(&new_off, (&shared_cells, &shared_runs), (total, floor))
}

// An extended-precision access covers 10 bytes of the 16 its ABI object
// reserves; the reserved size is the figure here, since a wider extent
// only adds interference and the pass lets no store kill a group.

/// Interfering slots take distinct colors: greedily in slot order over
/// the interference matrix, or by spans where the matrix would not fit.
/// Gives each candidate its color and the number of colors.
fn color_slots(
    f: &FunctionSsa,
    graph: &SuccGraph,
    slot_bit: &BTreeMap<i64, usize>,
) -> (Vec<usize>, usize) {
    let n = slot_bit.len();
    let words = n.div_ceil(64);
    let accesses = Accesses::of(f, slot_bit);
    if n.saturating_mul(words) > MATRIX_MAX || super::thread_state::settings().spans {
        #[cfg(test)]
        super::thread_state::count(|w| w.coalesce_spanned += 1);
        color_by_spans(f, graph, &accesses)
    } else {
        let interfere = scalar_interference(graph, &accesses);
        let mut greedy = Greedy::new(n);
        for i in 0..n {
            greedy.color(i, &interfere[i * words..(i + 1) * words], |_| true);
        }
        (greedy.color, greedy.size.len())
    }
}

/// The slots live out of each block, for 64 of them at a time, so that the
/// tables have a word for each block. Most slots of a large function are live
/// in a few blocks. A walk from the loads of a slot finds these blocks; one
/// that finds too many is given up, and the slot is left to a sweep over the
/// whole graph, which it shares with the others of its word.
struct LiveOut<'a> {
    graph: &'a SuccGraph,
    accesses: &'a Accesses,
    /// Per block the slots of the word that it stores, those live into it,
    /// and those live out of it.
    stored: Vec<u64>,
    ins: Vec<u64>,
    out: Vec<u64>,
    /// The blocks that have a bit in one of the tables.
    blocks: Vec<BlockId>,
    /// The order of the sweeps, once there was one.
    order: Vec<BlockId>,
}

impl<'a> LiveOut<'a> {
    fn new(graph: &'a SuccGraph, accesses: &'a Accesses) -> Self {
        let nb = accesses.of_block.len() - 1;
        LiveOut {
            graph,
            accesses,
            stored: alloc::vec![0; nb],
            ins: alloc::vec![0; nb],
            out: alloc::vec![0; nb],
            blocks: Vec::new(),
            order: Vec::new(),
        }
    }

    /// To call before a block gets a bit.
    fn note(&mut self, b: BlockId) {
        let at = b as usize;
        if self.stored[at] | self.ins[at] | self.out[at] == 0 {
            self.blocks.push(b);
        }
    }

    /// Fill the tables for the slots `word * 64` and up.
    fn take(&mut self, word: usize) {
        for b in self.blocks.drain(..) {
            let b = b as usize;
            (self.stored[b], self.ins[b], self.out[b]) = (0, 0, 0);
        }
        let slots = word * 64..self.accesses.exposed.len().min((word + 1) * 64);
        let mut wide = 0;
        for slot in slots {
            let bit = 1u64 << (slot % 64);
            for &b in &self.accesses.stores[slot] {
                self.note(b);
                self.stored[b as usize] |= bit;
            }
            if !self.walk(slot, bit) {
                wide |= bit;
            }
        }
        if wide != 0 {
            self.sweep(wide);
        }
    }

    /// Mark the blocks that `slot` is live in, back from the loads that no
    /// store of it precedes in their block. `false` if the walk was given up.
    fn walk(&mut self, slot: usize, bit: u64) -> bool {
        let mut left = self.out.len() / 64 + 64;
        let mut work = self.accesses.exposed[slot].clone();
        for &b in &work {
            self.note(b);
            self.ins[b as usize] |= bit;
        }
        let graph = self.graph;
        while let Some(b) = work.pop() {
            for &p in graph.preds_of(b) {
                let at = p as usize;
                if self.out[at] & bit != 0 {
                    continue;
                }
                if left == 0 {
                    return false;
                }
                left -= 1;
                self.note(p);
                self.out[at] |= bit;
                if (self.stored[at] | self.ins[at]) & bit == 0 {
                    self.ins[at] |= bit;
                    work.push(p);
                }
            }
        }
        true
    }

    /// Mark all blocks that the slots `wide` are live in, from what their
    /// walks marked: the loads, and blocks that belong to the result. In
    /// postorder a sweep for each level of loops and two more settle it.
    fn sweep(&mut self, wide: u64) {
        #[cfg(test)]
        super::thread_state::count(|w| w.coalesce_swept += 1);
        if self.order.is_empty() {
            self.order = self.graph.backward_worklist();
            self.order.reverse();
        }
        self.blocks.clear();
        self.blocks.extend(0..self.out.len() as BlockId);
        let mut changed = true;
        while changed {
            changed = false;
            for &b in &self.order {
                let at = b as usize;
                let after = (self.graph.of(b).iter()).fold(0, |l, &s| l | self.ins[s as usize]);
                self.out[at] |= after & wide;
                let ins = self.ins[at] | (after & wide & !self.stored[at]);
                changed |= ins != self.ins[at];
                self.ins[at] = ins;
            }
        }
    }
}

/// Point every instruction and `FunctionSsa` field that names a moved slot
/// at its new offset.
fn retarget_slots(f: &mut FunctionSsa, new_off: &Moves<i64>, movable: &impl Fn(i64) -> bool) {
    for inst in &mut f.insts {
        match inst {
            Inst::LocalAddr(off)
            | Inst::AllocaInit(off)
            | Inst::LoadLocal { off, .. }
            | Inst::StoreLocal { off, .. } => {
                if let Some(nn) = new_off.get(*off) {
                    *off = nn;
                }
            }
            // A marker follows its storage. One whose storage the repack
            // dropped names slot 0, which is outside the movable frame and
            // so speaks for no object.
            Inst::LifetimeEnd(off) => {
                if movable(*off) {
                    *off = new_off.get(*off).unwrap_or(0);
                }
            }
            Inst::Call { call, .. }
            | Inst::CallIndirect { call, .. }
            | Inst::CallExt { call, .. } => {
                let CallOperands { ret_slot_local, .. } = &mut **call;
                if let Some(nn) = new_off.get(*ret_slot_local) {
                    *ret_slot_local = nn;
                }
            }
            _ => {}
        }
    }
    if let Some(nn) = new_off.get(f.indirect_result_slot) {
        f.indirect_result_slot = nn;
    }
    for s in f.param_local_slots.iter_mut().chain(&mut f.funclet_slots) {
        if let Some(nn) = new_off.get(*s) {
            *s = nn;
        }
    }
    // The array-holding objects follow their storage. A base the compact
    // repack dropped goes with it; a base that shares a color's block
    // keeps naming the cell it was given, which is inside that block.
    f.array_slots
        .retain(|&s| !movable(s) || new_off.get(s).is_some());
    for s in &mut f.array_slots {
        if let Some(nn) = new_off.get(*s) {
            *s = nn;
        }
    }
    // So do the objects of a vector type.
    f.vector_objects
        .retain(|&s| !movable(s) || new_off.get(s).is_some());
    for s in &mut f.vector_objects {
        if let Some(nn) = new_off.get(*s) {
            *s = nn;
        }
    }
}

/// Lay the region out again over the members that survive. The members
/// of one color share a block, as disjoint lifetimes share frame storage;
/// a movable member absent from `new_off` was dropped and frees its bytes.
/// Gives the original slots of each block that several members share: such
/// a block has no single object behind it for the debug location.
fn relayout_region(
    f: &mut FunctionSsa,
    new_off: &Moves<i64>,
    movable: &impl Fn(i64) -> bool,
    color_of: impl Fn(i64) -> Option<usize>,
) -> Vec<i64> {
    let mut blocks: Vec<Vec<RegionMember>> = Vec::new();
    let mut color_block: BTreeMap<usize, usize> = BTreeMap::new();
    let mut block_slots: Vec<Vec<i64>> = Vec::new();
    for m in &f.over_aligned {
        let slot = match new_off.get(m.slot) {
            Some(nn) => nn,
            None if movable(m.slot) => continue,
            None => m.slot,
        };
        let color = color_of(m.slot);
        let b = match color.and_then(|c| color_block.get(&c).copied()) {
            Some(b) => b,
            None => {
                if let Some(c) = color {
                    color_block.insert(c, blocks.len());
                }
                blocks.push(Vec::new());
                block_slots.push(Vec::new());
                blocks.len() - 1
            }
        };
        blocks[b].push(RegionMember { slot, ..*m });
        block_slots[b].push(m.slot);
    }
    (f.over_aligned, f.frame_align, f.realign_region_bytes) = if blocks.is_empty() {
        Default::default()
    } else {
        super::super::ir::place_region(blocks)
    };
    block_slots
        .into_iter()
        .filter(|s| s.len() > 1)
        .flatten()
        .collect()
}

/// Classify each original movable slot for the DWARF emitter: exclusive
/// where its new offset backs it alone, shared in a multi-member scalar
/// color or in a run of a multi-member group color.
fn dwarf_moves(
    new_off: &Moves<i64>,
    (shared_cells, shared_runs): (&BTreeSet<i64>, &BTreeSet<i64>),
    (total, floor): (i64, i64),
) -> Moves<Option<i64>> {
    let mut reverse_count: BTreeMap<i64, usize> = BTreeMap::new();
    for &new in new_off.cells.values() {
        *reverse_count.entry(new).or_insert(0) += 1;
    }
    let cells = new_off.cells.iter().map(|(&orig, &new)| {
        let alone = reverse_count[&new] == 1 && !shared_cells.contains(&orig);
        (orig, alone.then_some(new))
    });
    let runs = (new_off.runs.iter())
        .map(|(&lo, &(hi, new))| (lo, (hi, (!shared_runs.contains(&lo)).then_some(new))));
    Moves {
        cells: cells.collect(),
        runs: runs.collect(),
        movable: Some((-total, -1 - floor)),
    }
}

/// A load or a store of a scalar slot.
#[derive(Clone, Copy)]
struct Access {
    at: u32,
    slot: u32,
    is_store: bool,
}

/// The accesses to the scalar slots, which are numbered.
struct Accesses {
    /// In the order of the blocks, and where those of each block begin.
    all: Vec<Access>,
    of_block: Vec<usize>,
    /// Per slot the blocks with a load of it before any store of it there,
    /// and the blocks that store it.
    exposed: Vec<Vec<BlockId>>,
    stores: Vec<Vec<BlockId>>,
}

impl Accesses {
    fn of(f: &FunctionSsa, slot_bit: &BTreeMap<i64, usize>) -> Self {
        let n = slot_bit.len();
        let mut exposed: Vec<Vec<BlockId>> = alloc::vec![Vec::new(); n];
        let mut stores: Vec<Vec<BlockId>> = alloc::vec![Vec::new(); n];
        let (mut all, mut of_block) = (Vec::new(), alloc::vec![0]);
        for (b, blk) in f.blocks.iter().enumerate() {
            let b = b as BlockId;
            for at in blk.inst_range.clone() {
                let (off, is_store) = match &f.insts[at as usize] {
                    Inst::LoadLocal { off, .. } => (off, false),
                    Inst::StoreLocal { off, .. } => (off, true),
                    _ => continue,
                };
                let Some(&slot) = slot_bit.get(off) else {
                    continue;
                };
                if stores[slot].last() != Some(&b) {
                    if is_store {
                        stores[slot].push(b);
                    } else if exposed[slot].last() != Some(&b) {
                        exposed[slot].push(b);
                    }
                }
                all.push(Access {
                    at,
                    slot: slot as u32,
                    is_store,
                });
            }
            of_block.push(all.len());
        }
        Accesses {
            all,
            of_block,
            exposed,
            stores,
        }
    }

    fn slots(&self) -> usize {
        self.exposed.len()
    }

    fn in_block(&self, b: BlockId) -> &[Access] {
        let b = b as usize;
        &self.all[self.of_block[b]..self.of_block[b + 1]]
    }
}

/// Where the cells of a frame went: a cell that moved alone, or a run of
/// cells `lo..=hi` that moved in order to `to` and above, as an aggregate
/// does. In the pass's report `T` is `None` where storage is shared.
#[derive(Debug, Default)]
pub struct Moves<T> {
    cells: BTreeMap<i64, T>,
    runs: BTreeMap<i64, (i64, T)>,
    /// In the report, the movable slots `lo..=hi`: one with no entry was
    /// dropped and has no storage.
    movable: Option<(i64, i64)>,
}

impl<T: Copy> Moves<T> {
    fn insert(&mut self, off: i64, to: T) {
        self.cells.insert(off, to);
    }

    fn insert_run(&mut self, (lo, hi): (i64, i64), to: T) {
        self.runs.insert(lo, (hi, to));
    }

    /// Where the entry holding `off` went and how far into it `off` is. A
    /// cell moved alone is where it was put, whatever run holds it.
    fn find(&self, off: i64) -> Option<(T, i64)> {
        if let Some(&to) = self.cells.get(&off) {
            return Some((to, 0));
        }
        let (&lo, &(hi, to)) = self.runs.range(..=off).next_back()?;
        (off <= hi).then_some((to, off - lo))
    }

    /// Whether the pass left the frame as it was. A repack that kept no
    /// slot still reports the ones it dropped.
    pub(crate) fn is_empty(&self) -> bool {
        self.cells.is_empty() && self.runs.is_empty() && self.movable.is_none()
    }
}

impl Moves<i64> {
    fn get(&self, off: i64) -> Option<i64> {
        self.find(off).map(|(to, k)| to + k)
    }
}

impl Moves<Option<i64>> {
    /// `None` for a slot the pass left where it was, `Some(None)` for one
    /// with no frame address of its own: on shared storage, or dropped.
    pub(crate) fn get(&self, off: i64) -> Option<Option<i64>> {
        let dropped = || {
            self.movable
                .filter(|&(lo, hi)| (lo..=hi).contains(&off))
                .map(|_| None)
        };
        self.find(off)
            .map(|(to, k)| to.map(|to| to + k))
            .or_else(dropped)
    }
}

/// The cells an instruction or a `FunctionSsa` field names.
fn named_cells(f: &FunctionSsa) -> BTreeSet<i64> {
    let mut named: BTreeSet<i64> = BTreeSet::new();
    for inst in &f.insts {
        match *inst {
            Inst::LifetimeEnd(off) => named.extend([off]),
            _ => named.extend(inst.named_local()),
        }
    }
    named.insert(f.indirect_result_slot);
    named.extend(f.param_local_slots.iter().chain(&f.funclet_slots));
    named
}

/// Whether `set` holds a cell of `lo..=hi`.
fn any_in(set: &BTreeSet<i64>, lo: i64, hi: i64) -> bool {
    set.range(lo..=hi).next().is_some()
}

/// The numbers of the bits of a word, from the lowest.
fn bits(mut word: u64) -> impl Iterator<Item = usize> {
    core::iter::from_fn(move || {
        let bit = (word != 0).then(|| word.trailing_zeros() as usize)?;
        word &= word - 1;
        Some(bit)
    })
}

/// Limit the scalar interference matrix in [`coalesce_with_parameters`]
/// to 32 MiB (16,384 slots). Larger functions use span-based coloring.
const MATRIX_MAX: usize = 1 << 22;

/// Run `f` with this thread coloring every function's scalar slots by
/// spans, as a function past [`MATRIX_MAX`] is.
#[cfg(any(feature = "std", test))]
#[allow(dead_code)]
pub(crate) fn with_spans<R>(f: impl FnOnce() -> R) -> R {
    super::thread_state::with_settings(|s| s.spans = true, f)
}

/// The scalar slots' interference, a symmetric bit row a slot. For each word
/// of a row, each block is walked backward from the slots of the word that are
/// live out of it: a store's slot interferes with every other live slot and
/// leaves the set; a load's joins it.
fn scalar_interference(graph: &SuccGraph, accesses: &Accesses) -> Vec<u64> {
    let n = accesses.slots();
    let words = n.div_ceil(64);
    let mut interfere = alloc::vec![0u64; n * words];
    let mut live_out = LiveOut::new(graph, accesses);
    for word in 0..words {
        live_out.take(word);
        for &b in &live_out.blocks {
            let mut live = live_out.out[b as usize];
            for a in accesses.in_block(b).iter().rev() {
                let slot = a.slot as usize;
                let own = u64::from(slot / 64 == word) << (slot % 64);
                live &= !own;
                if a.is_store {
                    interfere[slot * words + word] |= live;
                } else {
                    live |= own;
                }
            }
        }
    }
    symmetrize(&mut interfere, n, words);
    interfere
}

/// Color the scalar slots by their spans of the tape, with no matrix: from
/// a slot's first access to its last, out to the start of each block it is
/// live into (an exposed load, or live out and not stored) and the end of
/// each it is live out of. A store of a slot lies in the span of each slot
/// live there, so interfering slots overlap; by span start each takes the
/// lowest color no overlapping span holds. Returns the colors and their count.
fn color_by_spans(f: &FunctionSsa, graph: &SuccGraph, accesses: &Accesses) -> (Vec<usize>, usize) {
    use alloc::collections::BinaryHeap;
    use core::cmp::Reverse;
    let n = accesses.slots();
    let mut span = alloc::vec![(u32::MAX, 0u32); n];
    let mut touch = |s: usize, at: u32| span[s] = (span[s].0.min(at), span[s].1.max(at));
    for a in &accesses.all {
        touch(a.slot as usize, a.at);
    }
    let mut live_out = LiveOut::new(graph, accesses);
    for word in 0..n.div_ceil(64) {
        live_out.take(word);
        for &b in &live_out.blocks {
            let (b, range) = (b as usize, &f.blocks[b as usize].inst_range);
            for bit in bits(live_out.out[b]) {
                touch(word * 64 + bit, range.end);
            }
            for bit in bits(live_out.ins[b] | live_out.out[b] & !live_out.stored[b]) {
                touch(word * 64 + bit, range.start);
            }
        }
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_unstable_by_key(|&s| (span[s].0, s));
    let mut color = alloc::vec![usize::MAX; n];
    let mut busy: BinaryHeap<Reverse<(u32, usize)>> = BinaryHeap::new();
    let mut free: BTreeSet<usize> = BTreeSet::new();
    let mut ncolors = 0;
    for s in order {
        while let Some(&Reverse((end, c))) = busy.peek()
            && end < span[s].0
        {
            busy.pop();
            free.insert(c);
        }
        let c = free.pop_first().unwrap_or_else(|| {
            ncolors += 1;
            ncolors - 1
        });
        color[s] = c;
        busy.push(Reverse((span[s].1, c)));
    }
    (color, ncolors)
}

/// Transpose a 64x64 bit block: bit `k` of `a[i]` moves to bit `i` of `a[k]`.
fn transpose64(a: &mut [u64; 64]) {
    let mut j = 32;
    let mut m: u64 = 0x0000_0000_FFFF_FFFF;
    while j != 0 {
        for k in (0..64).filter(|k| k & j == 0) {
            let t = ((a[k] >> j) ^ a[k + j]) & m;
            a[k] ^= t << j;
            a[k + j] ^= t;
        }
        j >>= 1;
        m ^= m << j;
    }
}

/// Make the `n`-node relation in `rows` (`words` words a row) symmetric:
/// each row gains the column of its node, one 64x64 block at a time.
fn symmetrize(rows: &mut [u64], n: usize, words: usize) {
    let mut block = [0u64; 64];
    for bi in 0..words {
        for bj in bi..words {
            for (k, slot) in block.iter_mut().enumerate() {
                let r = bi * 64 + k;
                *slot = if r < n { rows[r * words + bj] } else { 0 };
            }
            transpose64(&mut block);
            for (k, &bits) in block.iter().enumerate() {
                let r = bj * 64 + k;
                if r < n {
                    rows[r * words + bi] |= bits;
                }
            }
            if bi != bj {
                for (k, slot) in block.iter_mut().enumerate() {
                    let r = bj * 64 + k;
                    *slot = if r < n { rows[r * words + bi] } else { 0 };
                }
                transpose64(&mut block);
                for (k, &bits) in block.iter().enumerate() {
                    let r = bi * 64 + k;
                    if r < n {
                        rows[r * words + bj] |= bits;
                    }
                }
            }
        }
    }
}

/// Greedy coloring over a symmetric interference relation: each node takes
/// the lowest color the caller accepts that none of its colored neighbors
/// holds. A node's colored neighbors or its colored non-neighbors are
/// walked, whichever are fewer: a color is free exactly when every member
/// is a non-neighbor, so a dense row costs no more than a sparse one.
struct Greedy {
    color: Vec<usize>,
    colored: Vec<u64>,
    size: Vec<usize>,
    seen: Vec<u32>,
    tally: Vec<usize>,
    round: u32,
}

impl Greedy {
    fn new(n: usize) -> Self {
        Greedy {
            color: alloc::vec![usize::MAX; n],
            colored: alloc::vec![0; n.div_ceil(64)],
            size: Vec::new(),
            seen: Vec::new(),
            tally: Vec::new(),
            round: 0,
        }
    }

    /// Color `node`, whose row is `row`; `ok` admits an existing color.
    fn color(&mut self, node: usize, row: &[u64], ok: impl Fn(usize) -> bool) -> usize {
        self.round += 1;
        let round = self.round;
        let ncolors = self.size.len();
        self.seen.resize(ncolors, 0);
        self.tally.resize(ncolors, 0);
        let (mut adjacent, mut apart) = (0u32, 0u32);
        for (&r, &c) in row.iter().zip(&self.colored) {
            adjacent += (r & c).count_ones();
            apart += (!r & c).count_ones();
        }
        let mut pick = ncolors;
        if adjacent <= apart {
            for (w, (&r, &c)) in row.iter().zip(&self.colored).enumerate() {
                let mut bits = r & c;
                while bits != 0 {
                    let j = w * 64 + bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    self.seen[self.color[j]] = round;
                }
            }
            pick = (0..ncolors)
                .find(|&c| self.seen[c] != round && ok(c))
                .unwrap_or(ncolors);
        } else {
            let mut touched = Vec::new();
            for (w, (&r, &c)) in row.iter().zip(&self.colored).enumerate() {
                let mut bits = !r & c;
                while bits != 0 {
                    let j = w * 64 + bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    let c = self.color[j];
                    if self.seen[c] != round {
                        self.seen[c] = round;
                        self.tally[c] = 0;
                        touched.push(c);
                    }
                    self.tally[c] += 1;
                }
            }
            for c in touched {
                if self.tally[c] == self.size[c] && c < pick && ok(c) {
                    pick = c;
                }
            }
        }
        self.color[node] = pick;
        self.colored[node / 64] |= 1 << (node % 64);
        match self.size.get_mut(pick) {
            Some(s) => *s += 1,
            None => self.size.push(1),
        }
        pick
    }
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::{Block, LoadKind, NO_VALUE, StoreKind, Terminator};

    fn one_block(insts: Vec<Inst>, ret: ValueId, locals: i64) -> FunctionSsa {
        let n = insts.len() as u32;
        FunctionSsa {
            synthetic_base: 1,
            locals,
            inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); n as usize],
            f32_values: alloc::vec![false; n as usize].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n,
                terminator: Terminator::Return(Some(ret)),
            }]
            .into(),
            insts: insts.into(),
            ..Default::default()
        }
    }

    /// Compact mode drops slots and multi-cell groups with no remaining
    /// reference and renumbers the survivor; the -O0 mode leaves a
    /// function with fewer than two shareable scalars untouched.
    #[test]
    fn compact_drops_unreferenced_slots_and_groups() {
        let build = || {
            let mut f = one_block(
                alloc::vec![
                    Inst::LocalAddr(-7),
                    Inst::Load {
                        addr: 0,
                        disp: 0,
                        kind: LoadKind::I64,
                        volatile: false,
                        align: 0,
                        pc_rel: false
                    },
                ],
                1,
                10,
            );
            f.multi_cell_slots = alloc::vec![(-5, 2)];
            f
        };
        let mut f = build();
        let map = coalesce(&mut f, true, false);
        assert_eq!(f.locals, 1);
        assert!(matches!(f.insts[0], Inst::LocalAddr(-1)));
        assert_eq!(map.get(-7), Some(Some(-1)));
        assert_eq!(
            [-5, -4, -1].map(|slot| map.get(slot)),
            [Some(None); 3],
            "dropped"
        );
        assert_eq!(map.cells.len() + map.runs.len(), 1);

        let mut f = build();
        assert!(coalesce(&mut f, false, false).is_empty());
        assert_eq!(f.locals, 10);
    }

    /// The slots left keep storage of their own, and an object its extent.
    #[test]
    fn dropping_unreferenced_slots_keeps_the_objects() {
        let load = |addr| Inst::Load {
            addr,
            disp: 0,
            kind: LoadKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        };
        let insts = alloc::vec![Inst::LocalAddr(-9), load(0), Inst::LocalAddr(-3), load(2)];
        let mut f = one_block(insts, 3, 12);
        f.multi_cell_slots = alloc::vec![(-12, 2), (-9, 3), (-5, 2)];
        drop_unreferenced(&mut f);
        assert_eq!(f.locals, 4);
        let slots: Vec<i64> = (f.insts.iter())
            .filter_map(|i| match i {
                Inst::LocalAddr(slot) => Some(*slot),
                _ => None,
            })
            .collect();
        assert_eq!(f.multi_cell_slots, [(slots[0], 3)]);
        assert!(!(slots[0]..slots[0] + 3).contains(&slots[1]), "{slots:?}");
    }

    /// A region member is keyed past the original frame and keeps no locals
    /// cell, at 16 and in a realigning frame alike; a dropped member's entry
    /// goes and frees its region bytes, and an emptied region clears the
    /// frame fields.
    #[test]
    fn region_members_are_keyed_outside_the_locals() {
        let member = |slot, off, align| RegionMember {
            slot,
            off,
            align,
            size: 8,
        };
        for align in [16, 32] {
            let mut f = one_block(
                alloc::vec![
                    Inst::LocalAddr(-7),
                    Inst::Load {
                        addr: 0,
                        disp: 0,
                        kind: LoadKind::I64,
                        volatile: false,
                        align: 0,
                        pc_rel: false
                    },
                ],
                1,
                10,
            );
            // Slot -7 is live (the region member); slot -3's member has no
            // reference left and drops under compact.
            f.over_aligned = alloc::vec![member(-7, 0, align), member(-3, align, align)].into();
            f.frame_align = align;
            f.realign_region_bytes = 2 * align;
            coalesce(&mut f, true, false);
            assert!(matches!(f.insts[0], Inst::LocalAddr(-11)), "{align}");
            assert_eq!(f.locals, 0, "{align}");
            assert_eq!(f.over_aligned, alloc::vec![member(-11, 0, align)]);
            assert_eq!((f.frame_align, f.realign_region_bytes), (align, align));
        }

        // Every member dropped: the region clears entirely.
        let mut f = one_block(alloc::vec![Inst::Imm(0)], 0, 4);
        f.over_aligned = alloc::vec![member(-2, 0, 16)].into();
        f.frame_align = 16;
        f.realign_region_bytes = 16;
        coalesce(&mut f, true, false);
        assert!(f.over_aligned.is_empty());
        assert_eq!((f.frame_align, f.realign_region_bytes), (0, 0));
    }

    /// A scalar whose cell is a region member's interior cell (-O0 reuses
    /// a released temporary's cell for a later block's object) keeps a frame
    /// cell of its own, apart from the member's region storage.
    #[test]
    fn a_member_interior_cell_named_by_another_object_stays_in_the_frame() {
        let build = || {
            let mut f = one_block(
                alloc::vec![
                    Inst::Imm(5),
                    Inst::StoreLocal {
                        disp: 0,
                        off: -3,
                        value: 0,
                        kind: StoreKind::I64,
                        volatile: false,
                        nsw: false,
                    },
                    Inst::LoadLocal {
                        disp: 0,
                        off: -3,
                        kind: LoadKind::I64,
                        volatile: false,
                    },
                    Inst::LocalAddr(-4),
                    Inst::Load {
                        addr: 3,
                        disp: 0,
                        kind: LoadKind::I64,
                        volatile: false,
                        align: 0,
                        pc_rel: false
                    },
                ],
                4,
                4,
            );
            f.multi_cell_slots = alloc::vec![(-4, 2)];
            f.over_aligned = alloc::vec![RegionMember {
                slot: -4,
                off: 0,
                align: 16,
                size: 16,
            }]
            .into();
            f.frame_align = 16;
            f.realign_region_bytes = 16;
            f
        };
        for compact in [false, true] {
            let mut f = build();
            coalesce(&mut f, compact, false);
            let Inst::StoreLocal { off, .. } = f.insts[1] else {
                panic!("{:?}", f.insts[1]);
            };
            assert!((-f.locals..=-1).contains(&off), "{compact}: {off}");
            assert!(matches!(f.insts[2], Inst::LoadLocal { off: o, .. } if o == off));
            let Inst::LocalAddr(member) = f.insts[3] else {
                panic!("{:?}", f.insts[3]);
            };
            assert_eq!(f.over_aligned.len(), 1, "{compact}");
            assert_eq!(f.over_aligned[0].slot, member, "{compact}");
            assert_ne!(member, off, "{compact}");
        }
    }

    /// A protected frame puts array storage above every other local, so a
    /// linear overflow reaches the canary before another object. The
    /// function below places a volatile scalar (a reserved single, which
    /// the default order puts first) above a two-cell array group; under
    /// protection the two swap and the array takes the top of the frame.
    #[test]
    fn protected_frame_places_array_storage_above_the_rest() {
        let build = || {
            let mut f = one_block(
                alloc::vec![
                    Inst::LocalAddr(-3),
                    Inst::Imm(7),
                    Inst::Store {
                        addr: 0,
                        disp: 0,
                        value: 1,
                        kind: StoreKind::I8,
                        volatile: false,
                        align: 0,
                        pc_rel: false
                    },
                    Inst::LoadLocal {
                        disp: 0,
                        off: -1,
                        kind: LoadKind::I64,
                        volatile: true,
                    },
                ],
                3,
                6,
            );
            f.multi_cell_slots = alloc::vec![(-3, 2)];
            f.array_slots = alloc::vec![-3].into();
            f
        };
        let mut f = build();
        coalesce(&mut f, true, false);
        assert!(
            matches!(f.insts[0], Inst::LocalAddr(-3)),
            "unprotected: the scalar keeps the top of the frame"
        );

        let mut f = build();
        coalesce(&mut f, true, true);
        assert!(
            matches!(f.insts[0], Inst::LocalAddr(-2)),
            "protected: the array group takes cells -2 and -1"
        );
        assert!(
            matches!(
                f.insts[3],
                Inst::LoadLocal {
                    disp: 0,
                    off: -3,
                    ..
                }
            ),
            "protected: the scalar sits below the array"
        );
        assert_eq!(f.array_slots, alloc::vec![-2], "the base follows its group");
    }

    /// Stack-pointer asm bars slot sharing -- resume points and parked
    /// activations make CFG liveness under-approximate lifetime -- but not
    /// the compact drop, which rests on no instruction naming the slot. Two
    /// live-disjoint scalars that share without the asm stay dedicated with
    /// it, while the slots nothing names are dropped either way. -O0 leaves
    /// such a function untouched.
    #[test]
    fn sp_asm_keeps_slots_dedicated() {
        use crate::badc_codegen::ir::AsmBlock;
        let build = |sp: bool| {
            one_block(
                alloc::vec![
                    Inst::InlineAsm {
                        asm: alloc::boxed::Box::new(AsmBlock {
                            template: if sp {
                                b"mov %%rsp, (%%rdx)".to_vec()
                            } else {
                                b"nop".to_vec()
                            },
                            operands: alloc::vec![],
                            clobber_regs: 0,
                            clobber_fp_regs: 0,
                            late_clobbers: (0, 0),
                            clobber_memory: true,
                            basic: false,
                            volatile: true,
                        }),
                        args: alloc::vec![],
                    },
                    Inst::LoadLocal {
                        disp: 0,
                        off: -9,
                        kind: LoadKind::I64,
                        volatile: false,
                    },
                    Inst::StoreLocal {
                        disp: 0,
                        off: -8,
                        value: 1,
                        kind: StoreKind::I64,
                        volatile: false,
                        nsw: false,
                    },
                ],
                1,
                10,
            )
        };
        let slot_offs = |f: &FunctionSsa| -> Vec<i64> {
            f.insts
                .iter()
                .filter_map(|i| match i {
                    Inst::LoadLocal { disp: 0, off, .. }
                    | Inst::StoreLocal { disp: 0, off, .. } => Some(*off),
                    _ => None,
                })
                .collect()
        };
        // Without the stack-pointer reference the two disjoint scalars share.
        let mut plain = build(false);
        coalesce(&mut plain, true, false);
        assert_eq!(plain.locals, 1);
        let po = slot_offs(&plain);
        assert_eq!(po[0], po[1]);

        // With it each keeps its own slot; the eight unnamed ones still go.
        let mut f = build(true);
        coalesce(&mut f, true, false);
        assert_eq!(f.locals, 2);
        let o = slot_offs(&f);
        assert_ne!(o[0], o[1]);

        // -O0 has nothing to share and leaves the frame as emitted.
        let mut f0 = build(true);
        assert!(coalesce(&mut f0, false, false).is_empty());
        assert_eq!(f0.locals, 10);
    }

    /// An access left in the tape by block deletion (covered by no block)
    /// neither reserves nor keeps its slot.
    #[test]
    fn orphan_inst_does_not_keep_slot() {
        let mut f = one_block(
            alloc::vec![
                Inst::LocalAddr(-7),
                Inst::Load {
                    addr: 0,
                    disp: 0,
                    kind: LoadKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
                Inst::StoreLocal {
                    disp: 0,
                    off: -2,
                    value: 1,
                    kind: StoreKind::I64,
                    volatile: false,
                    nsw: false,
                },
            ],
            1,
            10,
        );
        f.blocks[0].inst_range = 0..2;
        coalesce(&mut f, true, false);
        assert_eq!(f.locals, 1);
    }

    /// A constant-Add field address extends an unrecorded temporary's
    /// extent, so its interior cell rides with the base as one group and
    /// a shared scalar never lands on it. Locked in the -O0 mode.
    #[test]
    fn binopi_field_address_extends_group() {
        let mut f = one_block(
            alloc::vec![
                Inst::LocalAddr(-3),
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: 0,
                    rhs_imm: 8,
                },
                Inst::Store {
                    addr: 1,
                    disp: 0,
                    value: 0,
                    kind: StoreKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
                Inst::LoadLocal {
                    disp: 0,
                    off: -9,
                    kind: LoadKind::I64,
                    volatile: false,
                },
                Inst::StoreLocal {
                    disp: 0,
                    off: -8,
                    value: 3,
                    kind: StoreKind::I64,
                    volatile: false,
                    nsw: false,
                },
            ],
            3,
            9,
        );
        let map = coalesce(&mut f, false, false);
        assert_eq!(f.locals, 3);
        assert!(matches!(f.insts[0], Inst::LocalAddr(-2)));
        assert!(matches!(
            f.insts[3],
            Inst::LoadLocal {
                disp: 0,
                off: -3,
                ..
            }
        ));
        assert!(matches!(
            f.insts[4],
            Inst::StoreLocal {
                disp: 0,
                off: -3,
                ..
            }
        ));
        assert_eq!(
            [-9, -8, -3, -2].map(|slot| map.get(slot)),
            [Some(None), Some(None), Some(Some(-2)), Some(Some(-1))]
        );
        assert_eq!((map.cells.len(), map.runs.len()), (2, 1));
    }

    /// A compact repack that keeps no slot still reports the slots it
    /// dropped, so their debug locations go rather than name the frame
    /// that no longer holds them.
    #[test]
    fn a_repack_that_keeps_no_slot_reports_the_dropped_ones() {
        let mut f = one_block(alloc::vec![Inst::Imm(0)], 0, 3);
        let map = coalesce(&mut f, true, false);
        assert_eq!(f.locals, 0);
        assert!(!map.is_empty());
        assert_eq!([-3, -2, -1].map(|slot| map.get(slot)), [Some(None); 3]);
        assert_eq!([0, -4].map(|slot| map.get(slot)), [None; 2], "not movable");
    }

    /// An aggregate is one entry of the report whatever its size, and each
    /// of its cells is found through it: an array with storage of its own at
    /// -O0, and two arrays that share a block.
    #[test]
    fn an_aggregate_moves_as_one_run() {
        const CELLS: i64 = 1 << 22;
        let load = |addr| Inst::Load {
            addr,
            disp: 0,
            kind: LoadKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        };
        let store = |addr| Inst::Store {
            addr,
            disp: 0,
            value: 0,
            kind: StoreKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        };
        let local = |off| Inst::LoadLocal {
            disp: 0,
            off,
            kind: LoadKind::I64,
            volatile: false,
        };
        // The two scalars share a cell, so the array moves up one.
        let insts = alloc::vec![
            local(-2),
            Inst::LocalAddr(-CELLS - 2),
            store(1),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
        ];
        let mut f = one_block(insts, 0, CELLS + 2);
        f.multi_cell_slots = alloc::vec![(-CELLS - 2, CELLS)];
        let map = coalesce(&mut f, false, false);
        assert_eq!(f.locals, CELLS + 1);
        assert!(matches!(f.insts[1], Inst::LocalAddr(off) if off == -CELLS));
        assert_eq!((map.cells.len(), map.runs.len()), (2, 1));
        for k in [0, 12_345, CELLS - 1] {
            assert_eq!(map.get(-CELLS - 2 + k), Some(Some(-CELLS + k)));
        }
        assert_eq!([-2, -1].map(|slot| map.get(slot)), [Some(None); 2]);
        assert_eq!(map.get(-CELLS - 3), None);

        let arr = |slot: i64, at: ValueId| {
            let index = Inst::Binop {
                op: BinOp::Add,
                lhs: at,
                rhs: 0,
            };
            [Inst::LocalAddr(slot), index, store(at + 1), load(at + 1)]
        };
        let mut insts = alloc::vec![local(2)];
        insts.extend(arr(-2 * CELLS, 1));
        insts.extend(arr(-CELLS, 5));
        let mut f = one_block(insts, 8, 2 * CELLS);
        f.multi_cell_slots = alloc::vec![(-2 * CELLS, CELLS), (-CELLS, CELLS)];
        let map = coalesce(&mut f, true, false);
        assert_eq!(f.locals, CELLS);
        assert_eq!((map.cells.len(), map.runs.len()), (0, 2));
        assert_eq!(
            [-2 * CELLS, -CELLS - 1, -CELLS, -1].map(|slot| map.get(slot)),
            [Some(None); 4]
        );
    }

    /// Two arrays with variable-index accesses in disjoint program ranges
    /// share one block; interleaving their accesses keeps them apart.
    #[test]
    fn disjoint_groups_share_and_overlap_does_not() {
        let arr = |la_slot: i64, base: ValueId| -> Vec<Inst> {
            alloc::vec![
                Inst::LocalAddr(la_slot),
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: base,
                    rhs: 0,
                },
                Inst::Store {
                    addr: base + 1,
                    disp: 0,
                    value: 0,
                    kind: StoreKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
                Inst::Load {
                    addr: base + 1,
                    disp: 0,
                    kind: LoadKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
            ]
        };
        // v0 is the variable index (a param-slot load).
        let mut insts = alloc::vec![Inst::LoadLocal {
            disp: 0,
            off: 2,
            kind: LoadKind::I64,
            volatile: false,
        }];
        insts.extend(arr(-8, 1));
        insts.extend(arr(-4, 5));
        let mut f = one_block(insts, 8, 8);
        f.multi_cell_slots = alloc::vec![(-8, 4), (-4, 4)];
        let map = coalesce(&mut f, true, false);
        assert_eq!(f.locals, 4, "disjoint 4-cell arrays share one block");
        assert!(matches!(f.insts[1], Inst::LocalAddr(-4)));
        assert!(matches!(f.insts[5], Inst::LocalAddr(-4)));
        assert_eq!(map.get(-8), Some(None), "shared storage drops the location");

        // Interleaved: A write, B write, A read, B read.
        let mut insts = alloc::vec![Inst::LoadLocal {
            disp: 0,
            off: 2,
            kind: LoadKind::I64,
            volatile: false,
        }];
        insts.extend(alloc::vec![
            Inst::LocalAddr(-8),
            Inst::Binop {
                op: BinOp::Add,
                lhs: 1,
                rhs: 0,
            },
            Inst::Store {
                addr: 2,
                disp: 0,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
            Inst::LocalAddr(-4),
            Inst::Binop {
                op: BinOp::Add,
                lhs: 4,
                rhs: 0,
            },
            Inst::Store {
                addr: 5,
                disp: 0,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
            Inst::Load {
                addr: 2,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
            Inst::Load {
                addr: 5,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
        ]);
        let mut f = one_block(insts, 8, 9);
        f.multi_cell_slots = alloc::vec![(-8, 4), (-4, 4)];
        coalesce(&mut f, true, false);
        assert_eq!(f.locals, 8, "overlapping lifetimes keep both blocks");
        let (a, b) = match (&f.insts[1], &f.insts[4]) {
            (Inst::LocalAddr(a), Inst::LocalAddr(b)) => (*a, *b),
            _ => unreachable!(),
        };
        assert_ne!(a, b);
    }

    /// A copy of an address names the same object: an access through it
    /// is bounded, and the object still shares.
    #[test]
    fn an_address_copy_is_followed_not_escaped() {
        let store = |addr: ValueId| Inst::Store {
            addr,
            disp: 0,
            value: 0,
            kind: StoreKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        };
        let load = |addr: ValueId| Inst::Load {
            addr,
            disp: 0,
            kind: LoadKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        };
        let insts = alloc::vec![
            Inst::Imm(7),
            Inst::LocalAddr(-8),
            Inst::Copy {
                value: 1,
                is_fp: false,
            },
            store(2),
            load(2),
            Inst::LocalAddr(-4),
            store(5),
            load(5),
        ];
        let mut f = one_block(insts, 7, 8);
        f.multi_cell_slots = alloc::vec![(-8, 4), (-4, 4)];
        coalesce(&mut f, true, false);
        assert_eq!(f.locals, 4, "disjoint objects share one block");
        assert!(matches!(f.insts[1], Inst::LocalAddr(-4)));
        assert!(matches!(f.insts[5], Inst::LocalAddr(-4)));
    }

    /// A by-value aggregate call argument is a bounded access, so the
    /// object still shares; a plain pointer argument escapes it and pins
    /// dedicated storage for the whole function.
    #[test]
    fn call_argument_escape_is_by_value_aware() {
        use crate::badc_codegen::ir::AggDesc;
        let build = |by_value: bool| {
            let mut f = one_block(
                alloc::vec![
                    Inst::LoadLocal {
                        disp: 0,
                        off: 2,
                        kind: LoadKind::I64,
                        volatile: false,
                    },
                    Inst::LocalAddr(-8),
                    Inst::Binop {
                        op: BinOp::Add,
                        lhs: 1,
                        rhs: 0,
                    },
                    Inst::Store {
                        addr: 2,
                        disp: 0,
                        value: 0,
                        kind: StoreKind::I64,
                        volatile: false,
                        align: 0,
                        pc_rel: false
                    },
                    Inst::CallExt {
                        binding_idx: 0,
                        call: CallOperands {
                            args: alloc::vec![1],
                            fp_arg_mask: crate::badc_codegen::ir::FpMask::EMPTY,
                            low_word_args: 0,
                            arg_widths: crate::badc_codegen::ir::ArgWidths::default(),
                            fp_return: false,
                            arg_aggs: if by_value {
                                alloc::vec![Some(0)].into()
                            } else {
                                Default::default()
                            },
                            ret_agg: None,
                            ret_slot_local: 0,
                            ..Default::default()
                        }
                        .into()
                    },
                    Inst::LocalAddr(-4),
                    Inst::Binop {
                        op: BinOp::Add,
                        lhs: 5,
                        rhs: 0,
                    },
                    Inst::Store {
                        addr: 6,
                        disp: 0,
                        value: 0,
                        kind: StoreKind::I64,
                        volatile: false,
                        align: 0,
                        pc_rel: false
                    },
                    Inst::Load {
                        addr: 6,
                        disp: 0,
                        kind: LoadKind::I64,
                        volatile: false,
                        align: 0,
                        pc_rel: false
                    },
                ],
                8,
                9,
            );
            f.multi_cell_slots = alloc::vec![(-8, 4), (-4, 4)];
            f.agg_descs = alloc::vec![AggDesc {
                size: 32,
                align: 8,
                member_align: 8,
                fields: alloc::vec![],
                homogeneous: None,
                kind: crate::badc_codegen::ir::AggKind::Composite,
            }];
            f
        };
        let mut f = build(true);
        coalesce(&mut f, true, false);
        assert_eq!(f.locals, 4, "a by-value argument does not escape");

        let mut f = build(false);
        coalesce(&mut f, true, false);
        assert_eq!(
            f.locals, 8,
            "a pointer argument escapes for the whole function"
        );
    }

    /// The address take anchors the start of a group's lifetime: a take
    /// hoisted above another group's access forbids sharing, the same
    /// shape with the take after it shares. Locks the escape-independent
    /// half of the lifetime rule.
    #[test]
    fn address_take_starts_lifetime() {
        let seq = |take_first: bool| {
            let (b_take, a) = if take_first { (0, 1) } else { (4, 0) };
            let mut insts = alloc::vec![Inst::Imm(7); 6];
            insts[b_take] = Inst::LocalAddr(-8);
            insts[a] = Inst::LocalAddr(-4);
            insts[a + 1] = Inst::Store {
                addr: a as ValueId,
                disp: 0,
                value: (a + 3) as ValueId % 6,
                kind: StoreKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            };
            insts[a + 2] = Inst::Load {
                addr: a as ValueId,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            };
            insts[5] = Inst::Load {
                addr: b_take as ValueId,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            };
            let mut f = one_block(insts, 5, 9);
            f.multi_cell_slots = alloc::vec![(-8, 4), (-4, 4)];
            f
        };
        // Store value operand must not be an address; keep it an Imm cell.
        let mut early = seq(true);
        if let Inst::Store { value, .. } = &mut early.insts[2] {
            *value = 3;
        }
        coalesce(&mut early, true, false);
        assert_eq!(
            early.locals, 8,
            "a take before the other group's store interferes"
        );

        let mut late = seq(false);
        if let Inst::Store { value, .. } = &mut late.insts[1] {
            *value = 3;
        }
        coalesce(&mut late, true, false);
        assert_eq!(
            late.locals, 4,
            "a take after the other group's last read shares"
        );
    }

    /// A pointer stored to memory escapes its object, and groups of
    /// different sizes pack against their color's high end so interior
    /// offsets keep their meaning.
    #[test]
    fn stored_pointer_escapes_and_sizes_pack() {
        let mut f = one_block(
            alloc::vec![
                Inst::LocalAddr(-8),
                Inst::StoreLocal {
                    disp: 0,
                    off: -10,
                    value: 0,
                    kind: StoreKind::I64,
                    volatile: false,
                    nsw: false,
                },
                Inst::Load {
                    addr: 0,
                    disp: 0,
                    kind: LoadKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
            ],
            2,
            10,
        );
        f.multi_cell_slots = alloc::vec![(-8, 4)];
        coalesce(&mut f, true, false);
        assert_eq!(f.locals, 5, "escaped 4-cell block plus the pointer cell");
        assert!(matches!(f.insts[0], Inst::LocalAddr(-4)));

        // A 4-cell and a 2-cell disjoint pair: one 4-cell block, the small
        // group at the high end.
        let mut f = one_block(
            alloc::vec![
                Inst::LocalAddr(-8),
                Inst::Store {
                    addr: 0,
                    disp: 0,
                    value: 4,
                    kind: StoreKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
                Inst::Load {
                    addr: 0,
                    disp: 0,
                    kind: LoadKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
                Inst::LocalAddr(-2),
                Inst::Imm(7),
                Inst::Store {
                    addr: 3,
                    disp: 8,
                    value: 4,
                    kind: StoreKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
                Inst::Load {
                    addr: 3,
                    disp: 8,
                    kind: LoadKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
            ],
            6,
            9,
        );
        f.multi_cell_slots = alloc::vec![(-8, 4), (-2, 2)];
        coalesce(&mut f, true, false);
        assert_eq!(f.locals, 4);
        assert!(matches!(f.insts[0], Inst::LocalAddr(-4)));
        assert!(
            matches!(f.insts[3], Inst::LocalAddr(-2)),
            "the 2-cell group packs against the color's high end"
        );
        assert_eq!(f.multi_cell_slots, [(-4, 4)], "the storage the two share");
    }

    /// A multi-block function whose blocks are the given instruction
    /// ranges and terminators.
    fn multi_block(
        insts: Vec<Inst>,
        blocks: Vec<(u32, u32, Terminator)>,
        locals: i64,
    ) -> FunctionSsa {
        let n = insts.len();
        FunctionSsa {
            synthetic_base: 1,
            locals,
            inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); n],
            f32_values: alloc::vec![false; n].into(),
            blocks: blocks
                .into_iter()
                .map(|(lo, hi, terminator)| Block {
                    start_pc: lo as usize,
                    term_src: Default::default(),
                    inst_range: lo..hi,
                    terminator,
                })
                .collect(),
            insts: insts.into(),
            ..Default::default()
        }
    }

    /// Store to, then load from, a 2-cell object at `slot`. Emitted at
    /// value index `base`; occupies four instructions.
    fn touch_group(slot: i64, base: ValueId) -> Vec<Inst> {
        alloc::vec![
            Inst::Imm(0),
            Inst::LocalAddr(slot),
            Inst::Store {
                addr: base + 1,
                disp: 0,
                value: base,
                kind: StoreKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
            Inst::Load {
                addr: base + 1,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
        ]
    }

    /// A group's lifetime runs over the CFG, not over the instruction
    /// tape: an object written before a loop and read after it is busy
    /// inside the loop, so an object the loop body owns cannot take its
    /// storage. With no such reader the two are disjoint and share.
    #[test]
    fn loop_carried_group_lifetime_prevents_sharing() {
        // B0 writes A, B1 (the loop body) touches B, B2 closes the loop,
        // B3 reads A when `outer_read` is set.
        let build = |outer_read: bool| {
            let mut insts = alloc::vec![
                Inst::Imm(0),
                Inst::LocalAddr(-8),
                Inst::Store {
                    addr: 1,
                    disp: 0,
                    value: 0,
                    kind: StoreKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
            ];
            insts.extend(touch_group(-4, 3));
            let tail: Vec<Inst> = if outer_read {
                alloc::vec![Inst::Load {
                    addr: 1,
                    disp: 0,
                    kind: LoadKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                }]
            } else {
                alloc::vec![Inst::Imm(1)]
            };
            insts.extend(tail);
            let mut f = multi_block(
                insts,
                alloc::vec![
                    (0, 3, Terminator::Jmp(1)),
                    (3, 7, Terminator::Jmp(2)),
                    (
                        7,
                        7,
                        Terminator::Bz {
                            cond: NO_VALUE,
                            target: 1,
                            fall_through: 3,
                        },
                    ),
                    (7, 8, Terminator::Return(None)),
                ],
                8,
            );
            f.multi_cell_slots = alloc::vec![(-8, 4), (-4, 4)];
            f
        };
        let mut live = build(true);
        coalesce(&mut live, true, false);
        assert_eq!(
            live.locals, 8,
            "a read after the loop keeps the pre-loop object busy inside it"
        );
        let mut dead = build(false);
        coalesce(&mut dead, true, false);
        assert_eq!(dead.locals, 4, "with no later read the two objects share");
    }

    /// Two escaped objects, each bounded by its end marker. B's lifetime lies
    /// in the entry block; A starts in the block after it and ends only on
    /// the exit, so on the loop's back edge into the entry A is still live
    /// where B is: they keep separate storage. With A ended on that edge
    /// too, they share.
    #[test]
    fn a_back_edge_into_the_entry_carries_a_live_object() {
        let escape = |addr: ValueId| Inst::Store {
            addr,
            disp: 0,
            value: addr,
            kind: StoreKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        };
        let build = |end_on_back_edge: bool| {
            let mut insts = alloc::vec![
                Inst::LocalAddr(-8),
                escape(0),
                Inst::LifetimeEnd(-8),
                Inst::LocalAddr(-4),
                escape(3),
            ];
            if end_on_back_edge {
                insts.push(Inst::LifetimeEnd(-4));
            }
            let back = insts.len() as u32;
            insts.push(Inst::LifetimeEnd(-4));
            let blocks = alloc::vec![
                (0, 3, Terminator::Jmp(1)),
                (
                    3,
                    back,
                    Terminator::Bz {
                        cond: NO_VALUE,
                        target: 0,
                        fall_through: 2,
                    },
                ),
                (back, back + 1, Terminator::Return(None)),
            ];
            let mut f = multi_block(insts, blocks, 8);
            f.multi_cell_slots = alloc::vec![(-8, 4), (-4, 4)];
            f
        };
        let mut live = build(false);
        coalesce(&mut live, true, false);
        assert_eq!(live.locals, 8, "A is live in the entry block's second run");
        let mut ended = build(true);
        coalesce(&mut ended, true, false);
        assert_eq!(
            ended.locals, 4,
            "ended before the back edge, A shares with B"
        );
    }

    /// A, written at entry, escapes only on the path B's block is not on,
    /// so the two share; escaped at entry, A is busy in B's block.
    #[test]
    fn an_object_not_yet_escaped_is_free_where_no_escape_is_ahead() {
        let escape = |addr: ValueId| Inst::Store {
            addr,
            disp: 0,
            value: addr,
            kind: StoreKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        };
        let write = |addr: ValueId, value: ValueId| Inst::Store {
            addr,
            disp: 0,
            value,
            kind: StoreKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        };
        let build = |escape_at_entry: bool| {
            let mut insts = alloc::vec![Inst::Imm(0), Inst::LocalAddr(-8), write(1, 0)];
            if escape_at_entry {
                insts.push(escape(1));
            }
            let b1 = insts.len() as u32;
            insts.extend([
                Inst::LocalAddr(-4),
                escape(b1),
                Inst::LifetimeEnd(-4),
                Inst::LifetimeEnd(-8),
            ]);
            let b2 = insts.len() as u32;
            insts.extend([Inst::LocalAddr(-8), escape(b2), Inst::LifetimeEnd(-8)]);
            let end = insts.len() as u32;
            let blocks = alloc::vec![
                (
                    0,
                    b1,
                    Terminator::Bz {
                        cond: NO_VALUE,
                        target: 2,
                        fall_through: 1,
                    },
                ),
                (b1, b2, Terminator::Return(None)),
                (b2, end, Terminator::Return(None)),
            ];
            let mut f = multi_block(insts, blocks, 8);
            f.multi_cell_slots = alloc::vec![(-8, 4), (-4, 4)];
            f
        };
        let mut apart = build(false);
        coalesce(&mut apart, true, false);
        assert_eq!(apart.locals, 4, "A is free in B's block, so the two share");
        let mut escaped = build(true);
        coalesce(&mut escaped, true, false);
        assert_eq!(escaped.locals, 8, "A escaped at entry is live in B's block");
    }

    /// Group lifetimes are reachability relations, settled by one sweep
    /// over the CFG's condensation. Iterating them to a fixed point
    /// instead costs a re-visit per bit that arrives late, which on an
    /// interpreter dispatch loop -- thousands of blocks, an object per
    /// handler -- turned one translation unit's compile into fifteen
    /// seconds. The shape below is that one in miniature: a long chain
    /// closed into a cycle, with objects in its head. The work is counted
    /// in CFG edge-list reads, which no host load moves: the sweep reads
    /// 56 per block here, the bound is four times that, and the fixed
    /// point took about 120 times the sweep's time on the same shape.
    #[test]
    fn group_lifetimes_do_not_iterate_per_block() {
        const BLOCKS: usize = 16000;
        const GROUPS: usize = 1024;
        let mut insts: Vec<Inst> = Vec::with_capacity(GROUPS * 4);
        let mut blocks: Vec<(u32, u32, Terminator)> = Vec::with_capacity(BLOCKS);
        let mut cells: Vec<(i64, i64)> = Vec::with_capacity(GROUPS);
        for b in 0..BLOCKS {
            let base = insts.len() as ValueId;
            if b < GROUPS {
                let slot = -2 - 2 * b as i64;
                insts.extend(touch_group(slot, base));
                cells.push((slot, 2));
            }
            // The last block closes the chain into a cycle, so the whole
            // function is one strongly connected component.
            let term = if b + 1 == BLOCKS {
                Terminator::Bz {
                    cond: NO_VALUE,
                    target: 0,
                    fall_through: 0,
                }
            } else {
                Terminator::Jmp((b + 1) as BlockId)
            };
            blocks.push((base, insts.len() as u32, term));
        }
        let mut f = multi_block(insts, blocks, 2 * GROUPS as i64);
        f.multi_cell_slots = cells;
        let before = crate::badc_codegen::ssa::thread_state::work().edge_list_reads;
        coalesce(&mut f, true, false);
        let reads = crate::badc_codegen::ssa::thread_state::work().edge_list_reads - before;
        // Every object is live around the cycle, so none share.
        assert_eq!(f.locals, 2 * GROUPS as i64);
        assert!(
            reads <= 4 * 56 * BLOCKS as u64,
            "{BLOCKS} blocks took {reads} edge-list reads: the group lifetimes \
             are being iterated rather than swept over the condensation"
        );
    }

    /// The relation of objects in different words of a row is that of objects
    /// in one: those that are written first and read last keep apart from each
    /// other and from those in between, which share one storage.
    #[test]
    fn many_objects_share_or_keep_their_storage() {
        const OUTER: usize = 150;
        const INNER: usize = 250;
        let slot = |i: usize| -2 - 2 * i as i64;
        // The kinds alternate, so each word has both.
        let (outer, inner): (Vec<usize>, Vec<usize>) =
            (0..OUTER + INNER).partition(|&i| i < 2 * OUTER && i % 2 == 0);
        let mut insts: Vec<Inst> = Vec::new();
        for &i in &outer {
            let base = insts.len() as ValueId;
            insts.extend(touch_group(slot(i), base).drain(..3));
        }
        for &i in &inner {
            let base = insts.len() as ValueId;
            insts.extend(touch_group(slot(i), base));
        }
        for k in 0..outer.len() {
            insts.push(Inst::Load {
                addr: 3 * k as ValueId + 1,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            });
        }
        let ret = insts.len() as ValueId - 1;
        let mut f = one_block(insts, ret, 2 * (OUTER + INNER) as i64);
        f.multi_cell_slots = (0..OUTER + INNER).map(|i| (slot(i), 2)).collect();
        coalesce(&mut f, true, false);
        assert_eq!(f.locals, 2 * (OUTER + 1) as i64);
        let addresses: BTreeSet<i64> = (f.insts.iter())
            .filter_map(|i| match i {
                Inst::LocalAddr(slot) => Some(*slot),
                _ => None,
            })
            .collect();
        assert_eq!(addresses.len(), OUTER + 1);
    }

    fn local(off: i64, store: bool) -> Inst {
        match store {
            true => Inst::StoreLocal {
                disp: 0,
                off,
                value: 0,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            false => Inst::LoadLocal {
                disp: 0,
                off,
                kind: LoadKind::I64,
                volatile: false,
            },
        }
    }

    /// Walks and sweeps find what the equations of liveness give, taken over
    /// all blocks until nothing changes, on graphs with and without slots that
    /// are live in too many blocks for a walk.
    #[test]
    fn slots_live_out_of_blocks_solve_the_equations() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = move |bound: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % bound as u64) as usize
        };
        let swept = || crate::badc_codegen::ssa::thread_state::work().coalesce_swept;
        let (before, mut words, mut live) = (swept(), 0, 0);
        for round in 0..300 {
            let (nb, n) = (1 + next([9, 90, 900][round % 3]), 1 + next(150));
            // A block with no access of most slots makes long ranges.
            let accesses = [4, 40, 1][round / 3 % 3] * n / nb.max(8) + 2;
            let mut insts = alloc::vec![Inst::Imm(0)];
            let mut blocks = Vec::new();
            for b in 0..nb {
                let lo = insts.len() as u32 - u32::from(b == 0);
                for _ in 0..next(accesses) {
                    insts.push(local(-1 - next(n) as i64, next(2) == 0));
                }
                let near = |k: usize| (b + k).min(nb - 1) as BlockId;
                let end = match next(9) {
                    0 => Terminator::Return(None),
                    1..=4 => Terminator::Jmp(near(1)),
                    k => Terminator::Bz {
                        cond: 0,
                        target: if k == 5 {
                            next(nb) as BlockId
                        } else {
                            near(1 + next(4))
                        },
                        fall_through: near(1),
                    },
                };
                blocks.push((lo, insts.len() as u32, end));
            }
            let f = multi_block(insts, blocks, n as i64);
            let slot_bit: BTreeMap<i64, usize> = (0..n).map(|k| (-1 - k as i64, k)).collect();
            let graph = SuccGraph::new(&f);
            let accesses = Accesses::of(&f, &slot_bit);
            let mut found = LiveOut::new(&graph, &accesses);
            for word in 0..n.div_ceil(64) {
                let member = |of: &[Vec<BlockId>], slot: usize, b: usize| {
                    of[slot].binary_search(&(b as BlockId)).is_ok()
                };
                let slots = word * 64..n.min(word * 64 + 64);
                let (mut ins, mut out) = (alloc::vec![0u64; nb], alloc::vec![0u64; nb]);
                loop {
                    let was = (ins.clone(), out.clone());
                    for (b, slot) in (0..nb).flat_map(|b| slots.clone().map(move |s| (b, s))) {
                        let bit = 1u64 << (slot % 64);
                        out[b] |= (graph.of(b as BlockId).iter())
                            .fold(0, |l, &s| l | ins[s as usize] & bit);
                        let passes = out[b] & bit != 0 && !member(&accesses.stores, slot, b);
                        if passes || member(&accesses.exposed, slot, b) {
                            ins[b] |= bit;
                        }
                    }
                    if was == (ins.clone(), out.clone()) {
                        break;
                    }
                }
                found.take(word);
                assert!(found.ins == ins && found.out == out, "round {round}");
                let listed: BTreeSet<BlockId> = found.blocks.iter().copied().collect();
                assert_eq!(listed.len(), found.blocks.len(), "round {round}");
                let marked = |b: &usize| ins[*b] | out[*b] | found.stored[*b] != 0;
                assert!(
                    (0..nb)
                        .filter(marked)
                        .all(|b| listed.contains(&(b as BlockId)))
                );
                live += out.iter().map(|w| w.count_ones()).sum::<u32>();
                words += 1;
            }
        }
        let swept = swept() - before;
        assert!(swept > 50 && swept < words - 50, "{swept} of {words} words");
        assert!(live > 100_000, "{live} members");
    }

    /// Random flow graphs of loads and stores of up to 12 slots: two slots
    /// the interference matrix has apart never take one color by spans.
    #[test]
    fn spans_keep_interfering_slots_apart() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = move |bound: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % bound as u64) as usize
        };
        for round in 0..4000 {
            let (nb, n) = (1 + next(8), 2 + next(11));
            let mut insts = alloc::vec![Inst::Imm(0)];
            let mut blocks = Vec::new();
            for b in 0..nb {
                let lo = insts.len() as u32 - u32::from(b == 0);
                for _ in 0..next(7) {
                    insts.push(local(-1 - next(n) as i64, next(2) == 0));
                }
                let to = |b: usize| b as BlockId;
                let end = match next(3) {
                    _ if b + 1 == nb => Terminator::Return(None),
                    0 => Terminator::Jmp(to(next(nb))),
                    _ => Terminator::Bz {
                        cond: 0,
                        target: to(next(nb)),
                        fall_through: to(next(nb)),
                    },
                };
                blocks.push((lo, insts.len() as u32, end));
            }
            let f = multi_block(insts, blocks, n as i64);
            let slot_bit: BTreeMap<i64, usize> = (0..n).map(|k| (-1 - k as i64, k)).collect();
            let graph = SuccGraph::new(&f);
            let accesses = Accesses::of(&f, &slot_bit);
            let apart = scalar_interference(&graph, &accesses);
            let (color, ncolors) = color_by_spans(&f, &graph, &accesses);
            for (i, j) in (0..n).flat_map(|i| (0..n).map(move |j| (i, j))) {
                assert!(color[i] < ncolors);
                if apart[i] >> j & 1 == 1 {
                    assert_ne!(color[i], color[j], "round {round}: slots {i} and {j}");
                }
            }
        }
    }

    /// More scalar slots in one block than the interference matrix is built
    /// for: 9,000 stored and loaded at once, 9,000 held to the end. They are
    /// colored by spans, and the first 9,000 share a slot.
    #[test]
    fn slots_past_the_matrix_are_colored_by_spans() {
        const N: i64 = 9000;
        let mut insts = alloc::vec![Inst::Imm(0)];
        insts.extend((0..N).map(|k| local(-1 - k, true)));
        insts.extend((0..N).flat_map(|k| [local(-1 - N - k, true), local(-1 - N - k, false)]));
        insts.extend((0..N).map(|k| local(-1 - k, false)));
        let end = insts.len() as u32;
        let mut f = multi_block(
            insts,
            alloc::vec![(0, end, Terminator::Return(None))],
            2 * N,
        );
        crate::badc_codegen::ssa::thread_state::count(|w| w.coalesce_spanned = 0);
        coalesce(&mut f, false, false);
        assert_eq!(
            crate::badc_codegen::ssa::thread_state::work().coalesce_spanned,
            1
        );
        assert_eq!(f.locals, N + 1);
    }

    /// A relation of `n` nodes, each pair related with chance `1/odds`.
    fn relation(n: usize, odds: u64, seed: u64) -> Vec<u64> {
        let words = n.div_ceil(64);
        let mut rows = alloc::vec![0u64; n * words];
        let mut x = seed;
        for r in 0..n {
            for c in 0..n {
                x = x
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                if r != c && (x >> 33).is_multiple_of(odds) {
                    rows[r * words + c / 64] |= 1 << (c % 64);
                }
            }
        }
        rows
    }

    /// The blocked symmetrization adds exactly the transpose, across a node
    /// count that leaves a partial block.
    #[test]
    fn symmetrize_adds_the_transpose() {
        let n: usize = 150;
        let words = n.div_ceil(64);
        let rows = relation(n, 5, 7);
        let mut got = rows.clone();
        symmetrize(&mut got, n, words);
        let bit = |m: &[u64], r: usize, c: usize| m[r * words + c / 64] >> (c % 64) & 1 == 1;
        for r in 0..n {
            for c in 0..n {
                assert_eq!(
                    bit(&got, r, c),
                    bit(&rows, r, c) || bit(&rows, c, r),
                    "({r}, {c})"
                );
            }
        }
    }

    /// The greedy coloring picks what marking every colored neighbor picks,
    /// on sparse, half-dense and dense relations.
    #[test]
    fn greedy_coloring_matches_marking_every_neighbor() {
        for (odds, seed) in [(9, 1), (2, 2), (1, 3)] {
            let n: usize = 200;
            let words = n.div_ceil(64);
            let mut rows = relation(n, odds, seed);
            symmetrize(&mut rows, n, words);
            let mut greedy = Greedy::new(n);
            let mut plain: Vec<usize> = alloc::vec![usize::MAX; n];
            for i in 0..n {
                let row = &rows[i * words..(i + 1) * words];
                let ok = |c: usize| c % 3 != 1;
                let got = greedy.color(i, row, ok);
                let used: BTreeSet<usize> = (0..i)
                    .filter(|&j| row[j / 64] >> (j % 64) & 1 == 1)
                    .map(|j| plain[j])
                    .collect();
                let colors = plain[..i].iter().copied().max().map_or(0, |m| m + 1);
                plain[i] = (0..colors)
                    .find(|&c| !used.contains(&c) && ok(c))
                    .unwrap_or(colors);
                assert_eq!(got, plain[i], "node {i} at odds {odds}");
            }
        }
    }
}
