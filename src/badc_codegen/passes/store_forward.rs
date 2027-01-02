//! Intra-block store-to-load and load-to-load forwarding.
//!
//! A value stored to a memory location and then loaded back from the
//! same location, with nothing between that can write or alias that
//! location, makes the load redundant: the value is already in a
//! register. The same holds for two loads of one location. Forwarding
//! replaces the second access with the value already computed, and the
//! now-unreferenced load drops out through the emit's `is_dead_pure`
//! skip.
//!
//! ```text
//!   Store { addr=p, value=s, kind=I64 }
//!   ...                                  # nothing writes or aliases *p
//!   v = Load { addr=p, kind=I64 }        # -> uses of v become uses of s
//! ```
//!
//! The tables run over an extended basic block: a block that one
//! predecessor alone reaches starts from that block's tables at its end,
//! and any other block starts empty. A merge would need per-path
//! availability and is left out.
//!
//! Aliasing is tracked conservatively. Two locations are known distinct
//! when they share the same address value and their byte ranges do not
//! overlap, or when the alias query ([`Alias`]) keeps a non-volatile store
//! apart from the entry's access; any other store clears the entries it
//! cannot prove disjoint. A call, an indexed or local store, a block copy,
//! or an alloca clears the whole table, since each can write through a
//! pointer the pass does not model.
//!
//! An indexed access is one location per `(base, index, scale)` of value
//! ids and index extension, and forwards on an exact match. Two index values can hold the same
//! number, so no two indexed locations are known distinct: any store
//! drops all of them, and an indexed store drops every pointer entry.
//!
//! Width and signedness. The forwarded value must equal what the load
//! would have produced from memory:
//!   - An `I64` load of an `I64` store reuses the stored value directly.
//!   - A signed sub-width load (`I8`/`I16`/`I32`) of a same-width store
//!     becomes `Extend { value=s, kind }`; `narrow_store` writes the low
//!     bytes and the load sign-extends them, which `Extend` reproduces.
//!   - An `F64` load of an `F64` store from a floating register reuses the
//!     stored value; an `F64` load of an 8-byte integer store, or an `I64`
//!     load of such an `F64` store, becomes the bit-for-bit `FpCast`
//!     (`BitsFp`, `FpBits`).
//!   - An unsigned sub-width load becomes `BinopI { And, mask }`, the
//!     zero-extension the load performs. An `F32` load is not forwarded:
//!     it widens.
//!   - A whole vector load of a store of the same vector kind reuses the
//!     stored register, unless the stored value is an immediate.
//! A load forwards from an earlier load of the same kind as it stands,
//! and from a narrow integer load of the other signedness through its own
//! extension, as the low bytes of either value are the location's.
//!
//! Frame slots (`StoreLocal` / `LoadLocal`) are tracked in a second
//! table keyed by slot index and displacement, with the same width, volatile, and
//! distance discipline. A slot reachable only through `LoadLocal` /
//! `StoreLocal` -- no `LocalAddr`, no volatile access, no call's result
//! (`mem2reg::address_free_slots`) -- has no address value, so no `Store`,
//! `Mcpy`, or atomic can write it; its entries survive those
//! instructions and die at an overlapping `StoreLocal`, at a
//! call (a reload after the call is cheaper than keeping the value live
//! across it), or where control merges. An address-exposed slot
//! (`LocalAddr` taken, e.g. by an asm output) still forwards, under a
//! stricter discipline: any instruction that can write memory through a
//! pointer also kills its entries. A volatile access neither forwards
//! nor seeds on either discipline. An entry serves only an access through
//! its own slot: slot coalescing gives a dead slot's cells to a later
//! object, whose writes an address-free slot's entries survive.

use super::layout::natural_loops;
use super::value_range;
use crate::badc_codegen::ir::{
    BinOp, Block, BlockId, FpCastKind, FunctionSsa, IndexExt, Inst, LoadKind, NO_VALUE, StoreKind,
    ValueId,
};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::ssa::alias::{Access, Alias, CallSummaries, Effect, Storage, Term};
use crate::badc_codegen::ssa::mem2reg::{Preds, address_free_slots};
use crate::badc_codegen::ssa::operands::{accessed, compute_use_counts, operands_read};
use crate::badc_codegen::ssa::pressure::{Pressure, Regions, pressure};
use crate::badc_codegen::ssa::reg_alloc::{BankCapacity, produces_fp_result};
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;
use core::cell::OnceCell;

/// True for the integer store kinds the pass forwards from. Floating
/// stores still clear aliasing entries but never seed a forward, so an
/// integer load that punned the same address reads memory.
fn is_int_store(kind: StoreKind) -> bool {
    matches!(
        kind,
        StoreKind::I64 | StoreKind::I32 | StoreKind::I16 | StoreKind::I8
    )
}

/// The origin an entry seeded by a store of `kind` carries: an integer
/// store's value describes the loads [`reuse`] lists (`Some(None)`); a
/// whole vector's or a double's FP register holds the bytes a load of that
/// kind reads back; `None` for a store that seeds nothing.
fn store_origin(func: &FunctionSsa, kind: StoreKind, value: ValueId) -> Option<Option<LoadKind>> {
    let Some(inst) = func.insts.get(value as usize) else {
        return is_int_store(kind).then_some(None);
    };
    let fp = crate::badc_codegen::ssa::reg_alloc::produces_fp_result(inst);
    // A single-precision value is not the double a load reads back.
    let single = func.is_f32(value);
    let double = fp && !single && !matches!(inst, Inst::Imm(_));
    let vector = match kind {
        // An integer store of an FP register's value writes its bits: an
        // 8-byte one those of the double, a narrower one serves no load.
        StoreKind::I64 | StoreKind::I32 | StoreKind::I16 | StoreKind::I8 if !fp => {
            return Some(None);
        }
        // A native single-precision FP register reads back the same 32 bits.
        StoreKind::F32 if fp && single && !matches!(inst, Inst::Imm(_)) => {
            return Some(Some(LoadKind::F32));
        }
        StoreKind::V128 => LoadKind::V128,
        StoreKind::V256 => LoadKind::V256,
        StoreKind::V512 => LoadKind::V512,
        // A double from an FP register reads back the same 64 bits.
        StoreKind::F64 | StoreKind::I64 => LoadKind::F64,
        _ => return None,
    };
    double.then_some(Some(vector))
}

/// Whether a load of `kind` reads a lane of a `bytes`-byte vector the
/// targets extract: an integer or floating scalar, or a 16-byte half.
fn lane_kind(kind: LoadKind, bytes: u8) -> bool {
    match kind {
        LoadKind::V128 => bytes == 32,
        LoadKind::F80 | LoadKind::F128 | LoadKind::V256 | LoadKind::V512 => false,
        _ => true,
    }
}

/// The distance in instructions from the store or first load to the consuming
/// load within which a forward costs nothing. Forwarding removes a reload but
/// keeps the value live across this span, which past the bound can cost more
/// in spills than the reload ([`Reach`]).
const MAX_FORWARD_DISTANCE: u32 = 16;

/// Distance between two instruction indices in emitted instructions:
/// the bound above is about the live range the forward extends, and
/// neither a lifetime marker nor a pure value nothing reads adds any. The
/// count runs along the extended block [`run_one_with`] walks, as `preds` gives
/// it: a block one earlier predecessor alone reaches continues that
/// block's count, whatever lies between the two in the instruction arena
/// (a spliced body is appended to it). Returns a closure over a position
/// per instruction so each query is O(1).
fn emitted_span(func: &FunctionSsa, preds: &Preds) -> impl Fn(u32, usize) -> u32 + use<> {
    let mut used = alloc::vec![false; func.insts.len()];
    let mut mark = |v: ValueId| {
        if let Some(u) = used.get_mut(v as usize) {
            *u = true;
        }
    };
    func.insts
        .iter()
        .for_each(|inst| inst.for_each_operand(&mut mark));
    func.blocks
        .iter()
        .for_each(|b| b.terminator.for_each_operand(&mut mark));
    let mut at: Vec<u32> = alloc::vec![0; func.insts.len()];
    let mut ends: Vec<u32> = Vec::with_capacity(func.blocks.len());
    for (b, block) in func.blocks.iter().enumerate() {
        let mut n = match preds.get(b) {
            Some(&[p]) if (p as usize) < b => ends[p as usize],
            _ => 0,
        };
        for i in block.inst_range.clone() {
            let (Some(inst), Some(&used)) = (func.insts.get(i as usize), used.get(i as usize))
            else {
                break;
            };
            at[i as usize] = n;
            n += u32::from(!inst.is_lifetime_marker() && (used || !func.is_pure(inst)));
        }
        ends.push(n);
    }
    move |from: u32, to: usize| {
        let (a, b) = (
            at.get(from as usize).copied().unwrap_or(0),
            at.get(to).copied().unwrap_or(0),
        );
        b.saturating_sub(a)
    }
}

/// The free registers that a value kept for a far read leaves.
const FAR_HEADROOM: u32 = 2;

/// Decides whether a value stays in its register up to a read of the location
/// that holds it.
struct Reach<'a, S> {
    /// The distance of two instructions ([`emitted_span`]).
    span: S,
    preds: &'a Preds,
    block_of: &'a [BlockId],
    /// The registers of the target; without them only a near read qualifies.
    banks: Option<BankCapacity>,
    /// What is live at each point, and the loops around each block, measured
    /// for the first far read.
    measured: &'a OnceCell<(Pressure, Vec<u32>)>,
    regions: Option<Regions<'a>>,
}

impl<S: Fn(u32, usize) -> u32> Reach<'_, S> {
    /// Whether `value`, which is kept up to instruction `until`, serves the read
    /// `idx` in block `b`: a constant or a near one always, a far one if a
    /// register is free on the way, without a call. The value then counts as
    /// live up to that read.
    fn serves(
        &mut self,
        func: &FunctionSsa,
        value: ValueId,
        until: &mut u32,
        (idx, b): (ValueId, usize),
    ) -> bool {
        let inst = &func.insts[value as usize];
        if matches!(inst, Inst::Imm(_)) || (self.span)(*until, idx as usize) <= MAX_FORWARD_DISTANCE
        {
            return true;
        }
        let Some(banks) = self.banks else {
            return false;
        };
        let (p, depth) = (self.measured).get_or_init(|| measure(func));
        let regions = (self.regions).get_or_insert_with(|| Regions::new(p, self.preds, depth));
        let start = self.block_of[*until as usize];
        let Some(cost) = regions.region_cost(func, start, b as BlockId, *until, idx) else {
            return false;
        };
        let bank = usize::from(produces_fp_result(inst));
        // A register that the function has to save pays in a loop alone.
        let saved = if depth[b] == 0 { banks.callee[bank] } else { 0 };
        let has_call = cost.call_peak.is_some() || cost.empty_call_peak.is_some();
        if has_call || cost.peak[bank] + 1 + FAR_HEADROOM > banks.total[bank] - saved {
            return false;
        }
        regions.charge(bank);
        *until = idx;
        true
    }
}

/// A known-available memory value within the current extended block.
#[derive(Clone, Copy)]
struct Entry {
    addr: ValueId,
    disp: i32,
    width: u8,
    /// The value id that holds the location's contents.
    value: ValueId,
    /// Instruction index of the store or load that produced this entry.
    src_idx: u32,
    /// The last instruction that `value` is kept for, `src_idx` at first.
    /// Forwarding is bounded by the distance from here to the consuming
    /// load.
    until: u32,
    /// `Some(kind)` for a load-origin entry, whose value carries that
    /// load kind's extension; `None` for a store-origin entry, whose
    /// value is the raw stored register.
    load_kind: Option<LoadKind>,
}

/// A pointer entry's place: its address, displacement and width.
type Place = (ValueId, i32, u8);
/// The terms of an address form (`Access::terms`).
type Terms = alloc::rc::Rc<[(Term, i64)]>;
/// An entry with its address form's terms and constant, when it has one.
type Held = (Entry, Option<(Terms, i64)>);

/// The pointer entries of a block. A location has one entry, found by its
/// place. A store drops what it may write: the entries of its address are
/// ordered by the bytes they name, and the entries whose address form has
/// the store's terms by the form's constant, so the store examines those
/// its bytes can overlap and the entries of other forms, not every entry.
#[derive(Clone, Default)]
struct PtrTable {
    by_addr: crate::hash::HashMap<ValueId, BTreeMap<(i32, u8), Held>>,
    /// The places of the entries with an address form, by its terms and
    /// then its constant.
    by_form: BTreeMap<Terms, BTreeSet<(i64, Place)>>,
    /// The places of the entries without one.
    formless: BTreeSet<Place>,
}

impl PtrTable {
    fn find(&mut self, addr: ValueId, disp: i32, width: u8) -> Option<&mut Entry> {
        let held = self.by_addr.get_mut(&addr)?.get_mut(&(disp, width))?;
        Some(&mut held.0)
    }

    /// The entries at `addr` with displacement `disp`, of any width.
    fn at(&self, addr: ValueId, disp: i32) -> impl Iterator<Item = &Entry> {
        (self.by_addr.get(&addr).into_iter())
            .flat_map(move |m| m.range((disp, 0)..=(disp, u8::MAX)))
            .map(|(_, held)| &held.0)
    }

    /// Hold `e`, which `access` reads or writes, for its location, in place
    /// of what was held for it.
    fn record(&mut self, e: Entry, access: Option<&Access>) {
        let place = (e.addr, e.disp, e.width);
        self.remove(place);
        let form = access.map(|a| {
            let terms = match self.by_form.get_key_value(a.terms()) {
                Some((terms, _)) => terms.clone(),
                None => Terms::from(a.terms()),
            };
            (self.by_form.entry(terms.clone()).or_default()).insert((a.constant(), place));
            (terms, a.constant())
        });
        if form.is_none() {
            self.formless.insert(place);
        }
        (self.by_addr.entry(e.addr).or_default()).insert((e.disp, e.width), (e, form));
    }

    fn remove(&mut self, place: Place) {
        let Some(held) = self.by_addr.get_mut(&place.0) else {
            return;
        };
        let Some((_, form)) = held.remove(&(place.1, place.2)) else {
            return;
        };
        if held.is_empty() {
            self.by_addr.remove(&place.0);
        }
        match form {
            Some((terms, c)) => {
                if let Some(group) = self.by_form.get_mut(&terms) {
                    group.remove(&(c, place));
                    if group.is_empty() {
                        self.by_form.remove(&terms);
                    }
                }
            }
            None => {
                self.formless.remove(&place);
            }
        }
    }

    /// Drop what a store of `width` bytes at `addr + disp` may write. An
    /// entry stays when it names other bytes of `addr`, or when `apart`,
    /// which is asked only of an entry with an address form, says the
    /// store, whose access is `written`, cannot reach it. An entry whose
    /// form has the store's terms is apart unless its constant is within a
    /// width of the store's, modulo 2^64 (`Alias::disjoint`).
    fn kill(
        &mut self,
        (addr, disp, width): Place,
        written: Option<&Access>,
        mut apart: impl FnMut(&Entry) -> bool,
    ) {
        let other_bytes = |p: Place| p.0 == addr && !overlaps(p.1, p.2, disp, width);
        let mut gone: Vec<Place> = Vec::new();
        let Some(s) = written else {
            for (&a, held) in &self.by_addr {
                gone.extend(
                    (held.keys())
                        .map(|&(d, w)| (a, d, w))
                        .filter(|&p| !other_bytes(p)),
                );
            }
            for p in gone {
                self.remove(p);
            }
            return;
        };
        gone.extend(self.formless.iter().copied().filter(|&p| !other_bytes(p)));
        // The entries `apart` is asked of.
        let mut asked: Vec<Place> = Vec::new();
        for (terms, group) in &self.by_form {
            if **terms != *s.terms() {
                asked.extend(group.iter().map(|&(_, p)| p));
                continue;
            }
            // An entry is at most 255 bytes wide.
            let lo = s.constant().wrapping_sub(i64::from(u8::MAX));
            let hi = s.constant().wrapping_add(s.width() as i64);
            let (first, last) = ((0, i32::MIN, 0), (ValueId::MAX, i32::MAX, u8::MAX));
            if lo <= hi {
                asked.extend(group.range((lo, first)..=(hi, last)).map(|&(_, p)| p));
            } else {
                asked.extend(group.range((lo, first)..).map(|&(_, p)| p));
                asked.extend(group.range(..=(hi, last)).map(|&(_, p)| p));
            }
        }
        for p in asked {
            if !other_bytes(p) && !apart(&self.by_addr[&p.0][&(p.1, p.2)].0) {
                gone.push(p);
            }
        }
        // The rule, asked of every entry.
        #[cfg(debug_assertions)]
        {
            let mut all: BTreeSet<Place> = BTreeSet::new();
            for (&a, held) in &self.by_addr {
                for (&(d, w), (e, form)) in held {
                    if !other_bytes((a, d, w)) && !(form.is_some() && apart(e)) {
                        all.insert((a, d, w));
                    }
                }
            }
            debug_assert_eq!(all, gone.iter().copied().collect::<BTreeSet<Place>>());
        }
        for p in gone {
            self.remove(p);
        }
    }

    fn clear(&mut self) {
        self.by_addr.clear();
        self.by_form.clear();
        self.formless.clear();
    }

    fn retain(&mut self, mut keep: impl FnMut(&Entry) -> bool) {
        let mut gone: Vec<Place> = Vec::new();
        for (&a, held) in &self.by_addr {
            for (&(d, w), (e, _)) in held {
                if !keep(e) {
                    gone.push((a, d, w));
                }
            }
        }
        for p in gone {
            self.remove(p);
        }
    }
}

/// A known-available frame-slot value within the current extended block: the
/// `width` bytes at `disp` past slot `off`'s base, which may reach the next cell.
#[derive(Clone, Copy)]
struct SlotEntry {
    off: i64,
    disp: i32,
    width: u8,
    value: ValueId,
    src_idx: u32,
    until: u32,
    /// As [`Entry::load_kind`].
    load_kind: Option<LoadKind>,
}

/// As [`Entry`], for the location `base + index * scale`.
#[derive(Clone, Copy)]
struct IndexedEntry {
    base: ValueId,
    index: ValueId,
    index_ext: IndexExt,
    scale: u8,
    width: u8,
    value: ValueId,
    until: u32,
    load_kind: Option<LoadKind>,
}

/// As [`Entry`], for the segment-prefixed location `seg:addr`.
#[derive(Clone, Copy)]
struct SegEntry {
    seg: crate::badc_codegen::ir::AsmSeg,
    addr: ValueId,
    width: u8,
    value: ValueId,
    until: u32,
    load_kind: Option<LoadKind>,
}

/// How a load takes a location's available value: as it stands,
/// sign- or zero-extended from the load's width, or its 64 bits moved to
/// the other register file.
#[derive(Clone, Copy)]
enum Reuse {
    Direct,
    Extended,
    Masked,
    Bits(FpCastKind),
}

/// The extension a narrow integer load of `kind` applies to the bytes it
/// reads; `None` for any other kind.
fn narrow_reuse(kind: LoadKind) -> Option<Reuse> {
    match kind {
        LoadKind::I8 | LoadKind::I16 | LoadKind::I32 => Some(Reuse::Extended),
        LoadKind::U8 | LoadKind::U16 | LoadKind::U32 => Some(Reuse::Masked),
        _ => None,
    }
}

/// The reuse open to a load of `kind` from an entry of origin `origin`
/// ([`Entry::load_kind`]), per the module note; `None` reads memory. The
/// caller matches widths, so a narrow origin holds the same bytes.
fn reuse(origin: Option<LoadKind>, kind: LoadKind) -> Option<Reuse> {
    match origin {
        None => match kind {
            LoadKind::I64 => Some(Reuse::Direct),
            LoadKind::F64 => Some(Reuse::Bits(FpCastKind::BitsFp)),
            _ => narrow_reuse(kind),
        },
        Some(LoadKind::F64) if kind == LoadKind::I64 => Some(Reuse::Bits(FpCastKind::FpBits)),
        Some(k) if k == kind => Some(Reuse::Direct),
        Some(k) => narrow_reuse(k).and(narrow_reuse(kind)),
    }
}

/// [`reuse`] accounting for single-precision representation (`f32_values`):
/// native `f32` loads forward directly from native `f32` sources, and widening
/// `f32` loads convert via `F32ToF64` from native `f32` sources.
fn reuse_for(
    func: &FunctionSsa,
    origin: Option<LoadKind>,
    value: ValueId,
    kind: LoadKind,
    load_idx: usize,
) -> Option<Reuse> {
    if kind == LoadKind::F32 || origin == Some(LoadKind::F32) {
        if origin != Some(LoadKind::F32) || kind != LoadKind::F32 {
            return None;
        }
        let src_f32 = func.is_f32(value);
        let dst_f32 = func.is_f32(load_idx as ValueId);
        return match (src_f32, dst_f32) {
            (true, true) | (false, false) => Some(Reuse::Direct),
            (true, false) => Some(Reuse::Bits(FpCastKind::F32ToF64)),
            (false, true) => None,
        };
    }
    reuse(origin, kind)
}

/// Slots outside `forwardable` that still forward under the stricter
/// exposed discipline (every pointer write kills): any slot the body
/// accesses through `LoadLocal` / `StoreLocal` or takes the address of,
/// but the alloca slot.
fn exposed_slots(func: &FunctionSsa, forwardable: &BTreeSet<i64>) -> BTreeSet<i64> {
    let reserved: BTreeSet<i64> = func
        .insts
        .iter()
        .filter_map(|i| match i {
            Inst::AllocaInit(off) if *off < 0 => Some(*off),
            _ => None,
        })
        .collect();
    func.insts
        .iter()
        .filter_map(|i| match i {
            Inst::LoadLocal { off, .. } | Inst::StoreLocal { off, .. } | Inst::LocalAddr(off) => {
                Some(*off)
            }
            _ => None,
        })
        .filter(|off| !forwardable.contains(off) && !reserved.contains(off))
        .collect()
}

/// Byte ranges `[a, a+aw)` and `[b, b+bw)` overlap.
fn overlaps(a: i32, aw: u8, b: i32, bw: u8) -> bool {
    let a_end = a as i64 + aw as i64;
    let b_end = b as i64 + bw as i64;
    (a as i64) < b_end && (b as i64) < a_end
}

/// Apply [`reuse`] to load `i`; true when it recorded a redirect. With
/// `fits` the value already holds what the load's extension produces.
fn take(
    func: &FunctionSsa,
    redirect: &mut [Option<ValueId>],
    rewrites: &mut Vec<(usize, Inst)>,
    i: usize,
    value: ValueId,
    origin: Option<LoadKind>,
    (kind, fits): (LoadKind, bool),
) -> bool {
    match reuse_for(func, origin, value, kind, i) {
        Some(Reuse::Direct) => {
            redirect[i] = Some(value);
            true
        }
        Some(Reuse::Extended | Reuse::Masked) if fits => {
            redirect[i] = Some(value);
            true
        }
        Some(Reuse::Extended) => {
            rewrites.push((
                i,
                Inst::Extend {
                    value,
                    kind,
                    nsw: false,
                },
            ));
            false
        }
        Some(Reuse::Masked) => {
            let rhs_imm = (1i64 << (8 * kind.bytes())) - 1;
            rewrites.push((
                i,
                Inst::BinopI {
                    op: BinOp::And,
                    lhs: value,
                    rhs_imm,
                },
            ));
            false
        }
        Some(Reuse::Bits(kind)) => {
            rewrites.push((i, Inst::FpCast { kind, value }));
            false
        }
        None => false,
    }
}

/// An 8-byte store of a bit-for-bit `FpCast` writes the same bytes from
/// the cast's operand, in that operand's register file.
fn store_bits_directly(func: &mut FunctionSsa) {
    for i in 0..func.insts.len() {
        let (Inst::Store { value, kind, .. }
        | Inst::StoreLocal { value, kind, .. }
        | Inst::StoreIndexed { value, kind, .. }) = &func.insts[i]
        else {
            continue;
        };
        let retyped = match (*kind, &func.insts[*value as usize]) {
            (
                StoreKind::I64,
                &Inst::FpCast {
                    kind: FpCastKind::FpBits,
                    value,
                },
            ) => (StoreKind::F64, value),
            (
                StoreKind::F64,
                &Inst::FpCast {
                    kind: FpCastKind::BitsFp,
                    value,
                },
            ) => (StoreKind::I64, value),
            _ => continue,
        };
        if let Inst::Store { value, kind, .. }
        | Inst::StoreLocal { value, kind, .. }
        | Inst::StoreIndexed { value, kind, .. } = &mut func.insts[i]
        {
            (*kind, *value) = retyped;
        }
    }
}

/// Per block, the blocks yet to start from what it ends with: those it
/// alone reaches, so it dominates them and no other path enters.
struct Heirs(Vec<u32>);

impl Heirs {
    fn new(preds: &Preds) -> Self {
        let mut left = alloc::vec![0u32; preds.len()];
        for (b, p) in preds.iter().enumerate() {
            if let [p] = p
                && *p as usize != b
            {
                left[*p as usize] += 1;
            }
        }
        Heirs(left)
    }

    /// What block `b` starts with: its one predecessor's exit state, taken
    /// by the last block to start from it and copied by the others, so a
    /// line of blocks hands one state along.
    fn start<T: Clone + Default>(&mut self, exits: &mut [Option<T>], preds: &Preds, b: usize) -> T {
        let [p] = &preds[b] else {
            return T::default();
        };
        let p = *p as usize;
        if p == b {
            return T::default();
        }
        self.0[p] -= 1;
        let state = match self.0[p] {
            0 => exits[p].take(),
            _ => {
                #[cfg(test)]
                crate::badc_codegen::ssa::thread_state::count(|w| {
                    w.store_forward_state_copies += 1
                });
                exits[p].clone()
            }
        };
        state.unwrap_or_default()
    }

    /// Whether a block is yet to start from `b`'s exit state.
    fn awaited(&self, b: usize) -> bool {
        self.0[b] != 0
    }
}

pub(crate) fn run_with_summaries(
    funcs: &mut [FunctionSsa],
    objects: &[(i64, i64)],
    summaries: &CallSummaries,
    limits: crate::badc_codegen::ssa::pressure::Limits,
) {
    // A `__try` region's stores are the handler's to read.
    crate::badc_codegen::ssa::pool::for_each_mut(funcs, |func| {
        if !func.has_seh() {
            run_one_with(func, objects, summaries, Some(limits.of(func)));
        }
    });
}

/// The forwarding within one function whose blocks have changed. Its calls may write anything.
pub(crate) fn run_again(
    func: &mut FunctionSsa,
    objects: &[(i64, i64)],
    limits: &crate::badc_codegen::ssa::pressure::Limits,
) {
    if !func.has_seh() {
        let banks = Some(limits.of(func));
        run_one_with(func, objects, &CallSummaries::empty(), banks);
    }
}

/// What is live at each point of `func`, and the loops around each block.
fn measure(func: &FunctionSsa) -> (Pressure, Vec<u32>) {
    let reads = operands_read(func, &compute_use_counts(func));
    let loops = natural_loops(func);
    let depth = |b| loops.iter().filter(|l| l.contains(b)).count() as u32;
    let depths = (0..func.blocks.len() as BlockId).map(depth).collect();
    (pressure(func, &reads), depths)
}

/// The forwarding within one function, whose calls may write anything.
pub(super) fn run_one(func: &mut FunctionSsa, objects: &[(i64, i64)]) {
    run_one_with(func, objects, &CallSummaries::empty(), None);
}

fn run_one_with(
    func: &mut FunctionSsa,
    objects: &[(i64, i64)],
    summaries: &CallSummaries,
    banks: Option<BankCapacity>,
) {
    let n = func.insts.len();
    if n == 0 {
        return;
    }
    // Loads that reuse an earlier value: the load's id maps to that
    // value, and the operand rewrite at the end redirects every use.
    let mut redirect: Vec<Option<ValueId>> = alloc::vec![None; n];
    // Loads replaced in place by an `Extend` of the stored value.
    let mut rewrites: Vec<(usize, Inst)> = Vec::new();
    let mut any = false;
    let slots = address_free_slots(func);
    let exposed = exposed_slots(func, &slots);
    let mut alias = Alias::with_summaries(func, objects, summaries);
    // Per instruction, its access once asked for: an entry's source is
    // never rewritten after it seeds the entry.
    let mut accesses: Vec<Option<Option<Access>>> = alloc::vec![None; n];
    let mut block_of: Vec<BlockId> = alloc::vec![0; n];
    for (b, block) in func.blocks.iter().enumerate() {
        for v in block.inst_range.clone() {
            block_of[v as usize] = b as BlockId;
        }
    }
    // A block one predecessor alone reaches starts from what that block
    // ended with: the predecessor dominates it, and no other path enters.
    let preds = crate::badc_codegen::ssa::mem2reg::predecessors(func);
    let measured = OnceCell::new();
    let mut reach = Reach {
        span: emitted_span(func, &preds),
        preds: &preds,
        block_of: &block_of,
        banks,
        measured: &measured,
        regions: None,
    };
    // Whether `value` read where block `b` reads it already holds what an
    // extension to `kind` would produce: computed on the first narrow
    // forward.
    let mut ranges: Option<value_range::Ranges> = None;
    let mut fits = |func: &FunctionSsa, b: usize, value: ValueId, origin, kind| {
        let narrow = matches!(reuse(origin, kind), Some(Reuse::Extended | Reuse::Masked));
        let fit = narrow
            && ranges
                .get_or_insert_with(|| value_range::Ranges::compute(func, &[]))
                .at(b as BlockId, value)
                .fits(kind);
        (kind, fit)
    };
    type Tables = (
        PtrTable,
        Vec<IndexedEntry>,
        Vec<SlotEntry>,
        Vec<Copied>,
        Vec<SegEntry>,
    );
    let mut exits: Vec<Option<Tables>> = alloc::vec![None; func.blocks.len()];
    let mut heirs = Heirs::new(&preds);
    for b in 0..func.blocks.len() {
        let range = func.blocks[b].inst_range.clone();
        let (mut table, mut indexed, mut slot_table, mut copies, mut seg_table) =
            heirs.start(&mut exits, &preds, b);
        let mut blk_last_use: Option<crate::hash::HashMap<ValueId, ValueId>> = None;
        for idx in range.clone() {
            let i = idx as usize;
            if i >= func.insts.len() {
                break;
            }
            // A copy of a copy reads the first source; the load then
            // forwards from what that source holds.
            for _ in 0..copies.len() {
                let Some(load) = copy_source(func, &copies, i, &reach.span) else {
                    break;
                };
                func.insts[i] = load;
                any = true;
            }
            if let Some(dst) = copy_as_store(func, i, (&table, &slot_table), &reach.span) {
                redirect[i] = Some(dst);
                any = true;
            }
            if writes_memory(&func.insts[i]) {
                copies.clear();
            }
            copies.extend(copied_into_frame(func, i));
            match &func.insts[i] {
                // A volatile load must perform its own memory access
                // (C99 5.1.2.3p2 / 6.7.3p6): it neither reuses an
                // available value nor seeds one. It reads only, so
                // existing entries stay valid.
                Inst::Load { volatile: true, .. } => {}
                Inst::Load {
                    addr,
                    disp,
                    kind,
                    volatile: false,
                    ..
                } => {
                    let addr = *addr;
                    let disp = *disp;
                    let kind = *kind;
                    let w = kind.bytes();
                    let hit = table.find(addr, disp, w).and_then(|e| {
                        let serves = reuse_for(func, e.load_kind, e.value, kind, i).is_some()
                            && reach.serves(func, e.value, &mut e.until, (idx, b));
                        serves.then_some((e.value, e.load_kind))
                    });
                    if let Some((value, load_kind)) = hit {
                        let k = fits(func, b, value, load_kind, kind);
                        any |= take(func, &mut redirect, &mut rewrites, i, value, load_kind, k);
                    }
                    // Record this load so a later identical one forwards:
                    // one that did not forward stands in for an entry too
                    // far to serve; one that did leaves the entry it reused.
                    if redirect[i].is_none() {
                        let read = accesses[i]
                            .get_or_insert_with(|| alias.access(func, idx, b as BlockId))
                            .clone();
                        table.record(
                            Entry {
                                addr,
                                disp,
                                width: w,
                                value: i as ValueId,
                                src_idx: idx,
                                until: idx,
                                load_kind: Some(kind),
                            },
                            read.as_ref(),
                        );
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
                    let addr = *addr;
                    let disp = *disp;
                    let value = *value;
                    let kind = *kind;
                    let volatile = *volatile;
                    let w = kind.object_bytes();
                    // A store of the bytes an entry says the location holds
                    // writes nothing: it goes, and nothing it would clear
                    // changes.
                    let held = resolve(&redirect, value);
                    if !volatile
                        && is_int_store(kind)
                        && table.find(addr, disp, w).is_some_and(|e| {
                            resolve(&redirect, e.value) == held
                                && e.load_kind
                                    .is_none_or(|k| k == LoadKind::I64 || narrow_reuse(k).is_some())
                        })
                    {
                        rewrites.push((i, Inst::Imm(0)));
                        redirect[i] = Some(value);
                        any = true;
                        continue;
                    }
                    // Drop every entry not provably disjoint from the
                    // written range: other bytes of the same address, or bytes
                    // [`Alias`] keeps apart. An exposed slot's address is a
                    // value, so the write can reach it, off its own address
                    // the bytes named.
                    let written = alias.access(func, idx, b as BlockId);
                    table.kill((addr, disp, w), written.as_ref(), |e| {
                        written.as_ref().is_some_and(|s| {
                            let v = e.src_idx as usize;
                            let at = block_of[v];
                            let a = accesses[v]
                                .get_or_insert_with(|| alias.access(func, v as ValueId, at));
                            a.as_ref().is_some_and(|a| alias.disjoint(func, a, s))
                        })
                    });
                    indexed.clear();
                    seg_table.clear();
                    match slot_bytes(func, addr, disp) {
                        Some(at) => slot_table
                            .retain(|e| !overlaps64(e.off * 8 + i64::from(e.disp), e.width, at, w)),
                        None => slot_table.retain(|e| !exposed.contains(&e.off)),
                    }
                    // A volatile store invalidates like any store but
                    // seeds no forward: a later load of the location
                    // must read memory (C99 6.7.3p6).
                    if let Some(origin) = store_origin(func, kind, value).filter(|_| !volatile) {
                        let e = Entry {
                            addr,
                            disp,
                            width: w,
                            value,
                            src_idx: idx,
                            until: idx,
                            load_kind: origin,
                        };
                        accesses[i].get_or_insert_with(|| written.clone());
                        table.record(e, written.as_ref());
                    }
                }
                // A volatile slot access neither forwards nor seeds
                // (C99 6.7.3p6). A volatile load reads only, so
                // existing entries stay valid.
                Inst::LoadLocal { volatile: true, .. } => {}
                Inst::LoadLocal {
                    off,
                    disp,
                    kind,
                    volatile: false,
                } => {
                    let (off, disp, kind) = (*off, *disp, *kind);
                    if !slots.contains(&off) && !exposed.contains(&off) {
                        continue;
                    }
                    let out = (&mut redirect[..], &mut rewrites);
                    any |= forward_slot_load(
                        func,
                        &mut slot_table,
                        (off, disp, kind),
                        (idx, b),
                        &mut reach,
                        &mut fits,
                        out,
                    );
                }
                Inst::StoreLocal {
                    off,
                    disp,
                    value,
                    kind,
                    volatile,
                    ..
                } => {
                    let off = *off;
                    let disp = *disp;
                    let value = *value;
                    let kind = *kind;
                    let volatile = *volatile;
                    // A frame write aliases a tracked pointer entry only
                    // where a `LocalAddr` of its slot is read: a slot no
                    // pointer reaches keeps the pointer tables.
                    if !slots.contains(&off) {
                        table.clear();
                        indexed.clear();
                    }
                    let at = off * 8 + i64::from(disp);
                    let w = kind.object_bytes();
                    slot_table
                        .retain(|e| !overlaps64(e.off * 8 + i64::from(e.disp), e.width, at, w));
                    if let Some(origin) = store_origin(func, kind, value)
                        .filter(|_| (slots.contains(&off) || exposed.contains(&off)) && !volatile)
                    {
                        slot_table.push(SlotEntry {
                            off,
                            disp,
                            width: kind.object_bytes(),
                            value,
                            src_idx: idx,
                            until: idx,
                            load_kind: origin,
                        });
                    }
                }
                // Non-volatile segment-prefixed loads forward from earlier
                // accesses to the same `(seg, addr, width)` within the live
                // range bound; any generic store, call, asm, or atomic clears
                // `seg_table` conservatively.
                Inst::SegLoad { volatile: true, .. } => {}
                Inst::SegLoad {
                    addr,
                    kind,
                    volatile: false,
                    seg,
                    ..
                } => {
                    let at = (*seg, *addr, *kind);
                    let out = (&mut redirect[..], &mut rewrites);
                    any |= forward_seg_load(
                        func,
                        &mut seg_table,
                        at,
                        (idx, b),
                        &mut reach,
                        &mut fits,
                        out,
                    );
                }
                Inst::SegStore {
                    addr,
                    value,
                    kind,
                    volatile,
                    seg,
                    ..
                } => {
                    let (addr, value, kind, volatile, seg) =
                        (*addr, *value, *kind, *volatile, *seg);
                    seg_table.retain(|e| e.seg != seg);
                    if let Some(origin) = store_origin(func, kind, value).filter(|_| !volatile) {
                        seg_table.push(SegEntry {
                            seg,
                            addr,
                            width: kind.object_bytes(),
                            value,
                            until: idx,
                            load_kind: origin,
                        });
                    }
                }
                // Reads and pure computes the pass does not model: no
                // clobber, no entry.
                Inst::Imm(_)
                | Inst::Undef
                | Inst::ExceptionCode
                | Inst::ParentLocalAddr { .. }
                | Inst::ImmData(_)
                | Inst::ImmCode(_)
                | Inst::ImmExtCode(_)
                | Inst::BlockAddr(_)
                | Inst::LocalAddr(_)
                | Inst::TlsAddr(_)
                | Inst::LifetimeEnd(_)
                | Inst::Binop { .. }
                | Inst::SimdVal { .. }
                | Inst::VecBinop { .. }
                | Inst::VecInsert { .. }
                | Inst::VecSplat { .. }
                | Inst::VecConst { .. }
                | Inst::VecExtract { .. }
                | Inst::Select { .. }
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
                | Inst::NonZero(_)
                | Inst::FpCast { .. }
                | Inst::ParamRef { .. }
                | Inst::ParamPart { .. }
                | Inst::RetPart { .. }
                | Inst::AsmOut { .. }
                | Inst::AggParts { .. }
                | Inst::Phi { .. } => {}
                Inst::LoadIndexed {
                    base,
                    index,
                    index_ext,
                    scale,
                    kind,
                    ..
                } => {
                    let at = (*base, *index, *index_ext, *scale, *kind);
                    let out = (&mut redirect[..], &mut rewrites);
                    any |= forward_indexed_load(
                        func,
                        &mut indexed,
                        at,
                        (idx, b),
                        &mut reach,
                        &mut fits,
                        out,
                    );
                }
                // No other location is known distinct from the written
                // one (see the module note).
                Inst::StoreIndexed {
                    base,
                    index,
                    index_ext,
                    scale,
                    value,
                    kind,
                    ..
                } => {
                    table.clear();
                    indexed.clear();
                    seg_table.clear();
                    slot_table.retain(|e| !exposed.contains(&e.off));
                    if let Some(origin) = store_origin(func, *kind, *value) {
                        indexed.push(IndexedEntry {
                            base: *base,
                            index: *index,
                            index_ext: *index_ext,
                            scale: *scale,
                            width: kind.object_bytes(),
                            value: *value,
                            until: idx,
                            load_kind: origin,
                        });
                    }
                }
                // A zero alloca slot marks a function with no alloca: it
                // writes nothing.
                Inst::AllocaInit(0) => {}
                // Anything that can write through a pointer the pass
                // does not track clears the pointer tables. Forwardable
                // slot entries survive (no address value); exposed slot
                // entries die.
                Inst::Mcpy { .. }
                | Inst::Mzero { .. }
                | Inst::AtomicRmw { .. }
                | Inst::AtomicCas { .. }
                | Inst::AtomicCas16 { .. }
                | Inst::AtomicLoad { .. }
                | Inst::AtomicStore { .. }
                | Inst::MaskedStore { .. }
                | Inst::AllocaInit(_) => {
                    table.clear();
                    indexed.clear();
                    seg_table.clear();
                    slot_table.retain(|e| !exposed.contains(&e.off));
                }
                // A pure asm touches no memory, so every entry survives it.
                Inst::InlineAsm { asm, .. } if asm.is_pure_value() => {}
                Inst::Call { .. } | Inst::CallExt { .. } => {
                    let tables = (&mut table, &mut indexed, &mut slot_table, &mut seg_table);
                    keep_across_call(
                        func,
                        &mut alias,
                        (idx, b),
                        &mut blk_last_use,
                        &exposed,
                        tables,
                    );
                }
                inst if inst.is_fp_unary() => {}
                Inst::CallIndirect { .. }
                | Inst::Intrinsic { .. }
                | Inst::Simd { .. }
                | Inst::InlineAsm { .. } => {
                    table.clear();
                    indexed.clear();
                    slot_table.clear();
                    seg_table.clear();
                }
            }
        }
        if heirs.awaited(b) {
            exits[b] = Some((table, indexed, slot_table, copies, seg_table));
        }
    }
    for (idx, inst) in rewrites {
        func.insts[idx] = inst;
    }
    store_bits_directly(func);
    if !any {
        return;
    }

    apply_redirects(func, &redirect);
}

/// Forwards slot load `idx` of `kind` at `disp` past slot `off`: from an entry
/// of `slot_table` it can take, from two doubles that make up a 16-byte vector,
/// or as a lane of a vector the slot holds whole; a load none serves seeds an
/// entry. True when it recorded a redirect.
fn forward_slot_load<F>(
    func: &FunctionSsa,
    slot_table: &mut Vec<SlotEntry>,
    (off, disp, kind): (i64, i32, LoadKind),
    (idx, b): (ValueId, usize),
    reach: &mut Reach<'_, impl Fn(u32, usize) -> u32>,
    fits: &mut F,
    (redirect, rewrites): (&mut [Option<ValueId>], &mut Vec<(usize, Inst)>),
) -> bool
where
    F: FnMut(&FunctionSsa, usize, ValueId, Option<LoadKind>, LoadKind) -> (LoadKind, bool),
{
    let i = idx as usize;
    let w = kind.bytes();
    let same = |e: &SlotEntry| e.off == off && e.disp == disp && e.width == w;
    // A load no entry serves seeds one for the next load of its kind.
    let hit = slot_table.iter_mut().rev().find_map(|e| {
        let serves = same(e)
            && reuse_for(func, e.load_kind, e.value, kind, i).is_some()
            && reach.serves(func, e.value, &mut e.until, (idx, b));
        serves.then_some(*e)
    });
    let near = |e: &SlotEntry| (reach.span)(e.until, i) <= MAX_FORWARD_DISTANCE;
    // A lane of a vector the slot holds whole is that lane of the vector's register.
    let lane = |e: &SlotEntry| {
        let at = disp - e.disp;
        e.off == off
            && matches!(e.load_kind, Some(LoadKind::V128 | LoadKind::V256))
            && lane_kind(kind, e.width)
            && at >= 0
            && at + i32::from(w) <= i32::from(e.width)
            && at % i32::from(w) == 0
            && near(e)
    };
    // Two doubles the slot holds side by side are a 16-byte vector: the high one
    // inserted over the low one's register.
    let half = |at: i32| {
        slot_table
            .iter()
            .rev()
            .find(|e| {
                e.off == off
                    && e.disp == at
                    && e.width == 8
                    && e.load_kind == Some(LoadKind::F64)
                    && near(e)
            })
            .copied()
    };
    let pair = (kind == LoadKind::V128)
        .then(|| half(disp).zip(half(disp + 8)))
        .flatten();
    if let Some(e) = hit {
        let k = fits(func, b, e.value, e.load_kind, kind);
        let direct = take(func, redirect, rewrites, i, e.value, e.load_kind, k);
        // A load rewritten to an extension or a cast serves the next load of its kind.
        if !direct {
            slot_table.push(SlotEntry {
                off,
                disp,
                width: w,
                value: i as ValueId,
                src_idx: idx,
                until: idx,
                load_kind: Some(kind),
            });
        }
        return direct;
    }
    if let Some((lo, hi)) = pair {
        rewrites.push((
            i,
            Inst::VecInsert {
                vec: lo.value,
                value: hi.value,
                off: 8,
                kind: StoreKind::F64,
                bytes: 16,
            },
        ));
    } else if let Some(e) = slot_table.iter().rev().find(|e| lane(e)).copied() {
        rewrites.push((
            i,
            Inst::VecExtract {
                vec: e.value,
                off: (disp - e.disp) as u8,
                kind,
                bytes: e.width,
            },
        ));
    } else {
        slot_table.retain(|e| !(same(e) && e.load_kind == Some(kind)));
        slot_table.push(SlotEntry {
            off,
            disp,
            width: w,
            value: i as ValueId,
            src_idx: idx,
            until: idx,
            load_kind: Some(kind),
        });
    }
    false
}

/// Forwards segment-prefixed load `idx` of `kind` at `seg:addr` from the entry
/// of `seg_table` for the same bytes; a load not redirected replaces that
/// entry. True when it recorded a redirect.
fn forward_seg_load<F>(
    func: &FunctionSsa,
    seg_table: &mut Vec<SegEntry>,
    (seg, addr, kind): (crate::badc_codegen::ir::AsmSeg, ValueId, LoadKind),
    (idx, b): (ValueId, usize),
    reach: &mut Reach<'_, impl Fn(u32, usize) -> u32>,
    fits: &mut F,
    (redirect, rewrites): (&mut [Option<ValueId>], &mut Vec<(usize, Inst)>),
) -> bool
where
    F: FnMut(&FunctionSsa, usize, ValueId, Option<LoadKind>, LoadKind) -> (LoadKind, bool),
{
    let i = idx as usize;
    let w = kind.bytes();
    let same = |e: &SegEntry| (e.seg, e.addr, e.width) == (seg, addr, w);
    let hit = seg_table.iter_mut().find(|e| same(e)).and_then(|e| {
        let serves = reuse_for(func, e.load_kind, e.value, kind, i).is_some()
            && reach.serves(func, e.value, &mut e.until, (idx, b));
        serves.then_some(*e)
    });
    let mut direct = false;
    if let Some(e) = hit {
        let k = fits(func, b, e.value, e.load_kind, kind);
        direct = take(func, redirect, rewrites, i, e.value, e.load_kind, k);
    }
    if redirect[i].is_none() {
        seg_table.retain(|e| !same(e));
        seg_table.push(SegEntry {
            seg,
            addr,
            width: w,
            value: i as ValueId,
            until: idx,
            load_kind: Some(kind),
        });
    }
    direct
}

/// As [`forward_seg_load`], for indexed load `idx` of `kind` at
/// `base + index * scale`.
fn forward_indexed_load<F>(
    func: &FunctionSsa,
    indexed: &mut Vec<IndexedEntry>,
    (base, index, ext, scale, kind): (ValueId, ValueId, IndexExt, u8, LoadKind),
    (idx, b): (ValueId, usize),
    reach: &mut Reach<'_, impl Fn(u32, usize) -> u32>,
    fits: &mut F,
    (redirect, rewrites): (&mut [Option<ValueId>], &mut Vec<(usize, Inst)>),
) -> bool
where
    F: FnMut(&FunctionSsa, usize, ValueId, Option<LoadKind>, LoadKind) -> (LoadKind, bool),
{
    let i = idx as usize;
    let w = kind.bytes();
    let same = |e: &IndexedEntry| {
        (e.base, e.index, e.index_ext, e.scale, e.width) == (base, index, ext, scale, w)
    };
    let hit = indexed.iter_mut().find(|e| same(e)).and_then(|e| {
        let serves = reuse_for(func, e.load_kind, e.value, kind, i).is_some()
            && reach.serves(func, e.value, &mut e.until, (idx, b));
        serves.then_some(*e)
    });
    let mut direct = false;
    if let Some(e) = hit {
        let k = fits(func, b, e.value, e.load_kind, kind);
        direct = take(func, redirect, rewrites, i, e.value, e.load_kind, k);
    }
    if redirect[i].is_none() {
        indexed.retain(|e| !same(e));
        indexed.push(IndexedEntry {
            base,
            index,
            index_ext: ext,
            scale,
            width: w,
            value: i as ValueId,
            until: idx,
            load_kind: Some(kind),
        });
    }
    direct
}

/// Drops the entries call `idx` in block `b` may disturb. A call with a
/// bounded write summary keeps the constant and already-live-across-call
/// entries whose bytes it cannot write; the others go, so forwarding does not
/// pin a new value in a callee-saved register across the call. `last_use`
/// holds, once built, each value's last reader in `b`.
fn keep_across_call(
    func: &FunctionSsa,
    alias: &mut Alias<'_>,
    (idx, b): (ValueId, usize),
    last_use: &mut Option<crate::hash::HashMap<ValueId, ValueId>>,
    exposed: &BTreeSet<i64>,
    (table, indexed, slot_table, seg_table): (
        &mut PtrTable,
        &mut Vec<IndexedEntry>,
        &mut Vec<SlotEntry>,
        &mut Vec<SegEntry>,
    ),
) {
    let eff = alias.effect(func, idx, b as BlockId);
    match eff {
        Effect::None | Effect::Call(..) => {
            let last_use = last_use.get_or_insert_with(|| {
                let mut map = crate::hash::HashMap::default();
                for u in func.blocks[b].inst_range.clone() {
                    if let Some(inst) = func.insts.get(u as usize) {
                        inst.for_each_operand(|op| {
                            map.insert(op, u);
                        });
                    }
                }
                func.blocks[b].terminator.for_each_operand(|op| {
                    map.insert(op, ValueId::MAX);
                });
                map
            });
            let free_across = |v: ValueId| {
                matches!(func.insts.get(v as usize), Some(Inst::Imm(_)))
                    || last_use.get(&v).copied().unwrap_or(0) > idx
            };
            if matches!(eff, Effect::None) {
                table.retain(|e| free_across(e.value));
                indexed.retain(|e| free_across(e.value));
                slot_table.retain(|e| free_across(e.value));
                seg_table.retain(|e| free_across(e.value));
            } else {
                table.retain(|e| {
                    free_across(e.value)
                        && alias.effect_disjoint(
                            func,
                            &alias.slice(
                                func,
                                e.addr,
                                i64::from(e.disp),
                                u64::from(e.width),
                                b as BlockId,
                                false,
                            ),
                            &eff,
                        )
                });
                indexed.clear();
                seg_table.clear();
                slot_table.retain(|e| {
                    if !free_across(e.value) {
                        return false;
                    }
                    if !exposed.contains(&e.off) {
                        return true;
                    }
                    let acc = alias.slot_slice(
                        e.off,
                        i64::from(e.disp),
                        u64::from(e.width),
                        b as BlockId,
                    );
                    alias.effect_disjoint(func, &acc, &eff)
                });
            }
        }
        Effect::Write(_) | Effect::Unknown => {
            table.clear();
            indexed.clear();
            slot_table.clear();
            seg_table.clear();
        }
    }
}

/// A copy at `i` whose source bytes one store wrote whole -- through the
/// source address, or into the frame slot it names -- becomes a store of
/// that value at the destination. Gives the destination address, which is
/// the copy's value.
fn copy_as_store(
    func: &mut FunctionSsa,
    i: usize,
    (table, slot_table): (&PtrTable, &[SlotEntry]),
    span: &impl Fn(u32, usize) -> u32,
) -> Option<ValueId> {
    let whole = |kind: StoreKind, src_idx: u32| {
        kind != StoreKind::F80 && span(src_idx, i) <= MAX_FORWARD_DISTANCE
    };
    if let Inst::Mcpy {
        dst,
        src,
        size,
        align,
    } = func.insts[i]
        && let Some((value, kind)) = table
            .at(src, 0)
            .find_map(|e| {
                let Inst::Store {
                    addr, value, kind, ..
                } = func.insts[e.src_idx as usize]
                else {
                    return None;
                };
                (e.addr == src
                    && addr == src
                    && e.disp == 0
                    && value == e.value
                    && i64::from(kind.object_bytes()) == size
                    && whole(kind, e.src_idx))
                .then_some((value, kind))
            })
            .or_else(|| {
                let (off, at) = slot_access(func, src, 0)?;
                slot_table.iter().find_map(|e| {
                    let Inst::StoreLocal { value, kind, .. } = func.insts[e.src_idx as usize]
                    else {
                        return None;
                    };
                    (e.off == off
                        && e.off * 8 + i64::from(e.disp) == at
                        && value == e.value
                        && i64::from(kind.object_bytes()) == size
                        && whole(kind, e.src_idx))
                    .then_some((value, kind))
                })
            })
    {
        func.insts[i] = Inst::Store {
            addr: dst,
            disp: 0,
            value,
            kind,
            volatile: false,
            align: if i64::from(align) >= size {
                0
            } else {
                align as u8
            },
            pc_rel: false,
        };
        return Some(dst);
    }
    None
}

/// A copy at `i` into a frame slot, for a later copy out of that slot.
fn copied_into_frame(func: &FunctionSsa, i: usize) -> Option<Copied> {
    let Inst::Mcpy {
        dst,
        src,
        size,
        align,
    } = func.insts[i]
    else {
        return None;
    };
    let (base, at) = super::byteload::resolve_base_offset(func, dst, 0);
    accessed(at, 0, size)?;
    let &Inst::LocalAddr(off) = func.insts.get(base as usize)? else {
        return None;
    };
    Some(Copied {
        off,
        at,
        size,
        src,
        align,
        idx: i as u32,
    })
}

/// The value `v`'s chain of redirects ends at; a cycle stops where it is.
fn resolve(redirect: &[Option<ValueId>], mut v: ValueId) -> ValueId {
    let mut guard = 0u32;
    while v != NO_VALUE && (v as usize) < redirect.len() {
        match redirect[v as usize] {
            Some(t) if t != v => {
                v = t;
                guard += 1;
                if guard > redirect.len() as u32 {
                    break;
                }
            }
            _ => break,
        }
    }
    v
}

/// Rewrite every operand to the value its chain of redirects ends at.
fn apply_redirects(func: &mut FunctionSsa, redirect: &[Option<ValueId>]) {
    func.map_operands(|v| resolve(redirect, v));
}

/// The value a load of `kind` yields from a location whose low bytes
/// hold `bits`, canonically extended per C99 6.3.1.3. `None` for a
/// floating load, whose value an integer immediate does not describe.
fn const_for_load(bits: i64, kind: LoadKind) -> Option<i64> {
    match kind {
        LoadKind::I64 => Some(bits),
        LoadKind::I32 => Some(bits as i32 as i64),
        LoadKind::U32 => Some(bits as u32 as i64),
        LoadKind::I16 => Some(bits as i16 as i64),
        LoadKind::U16 => Some(bits as u16 as i64),
        LoadKind::I8 => Some(bits as i8 as i64),
        LoadKind::U8 => Some(bits as u8 as i64),
        LoadKind::F32
        | LoadKind::F64
        | LoadKind::F80
        | LoadKind::F128
        | LoadKind::V128
        | LoadKind::V256
        | LoadKind::V512
        | LoadKind::SveVector
        | LoadKind::SvePredicate => None,
    }
}

/// Byte ranges `[a, a+aw)` and `[b, b+bw)` overlap, at the widened
/// displacements [`resolve_base_offset`](super::byteload::resolve_base_offset) produces.
fn overlaps64(a: i64, aw: u8, b: i64, bw: u8) -> bool {
    a < b + bw as i64 && b < a + aw as i64
}

/// The slot byte an access through a slot's `LocalAddr` plus constants names.
fn slot_bytes(func: &FunctionSsa, addr: ValueId, disp: i32) -> Option<i64> {
    slot_access(func, addr, disp).map(|(_, at)| at)
}

/// The slot and the slot byte an access through a slot's `LocalAddr` plus
/// constants names.
fn slot_access(func: &FunctionSsa, addr: ValueId, disp: i32) -> Option<(i64, i64)> {
    let (base, at) = super::byteload::resolve_base_offset(func, addr, disp);
    match func.insts.get(base as usize)? {
        &Inst::LocalAddr(off) => Some((off, off.checked_mul(8)?.checked_add(at)?)),
        _ => None,
    }
}

/// `size` bytes of frame object `off` from byte `at` on, copied from `src`
/// at the copy's alignment `align`, while nothing has written memory since:
/// a load of the range reads the source.
#[derive(Clone, Copy, Debug)]
struct Copied {
    off: i64,
    at: i64,
    size: i64,
    src: ValueId,
    align: u32,
    /// The copy's own index.
    idx: u32,
}

/// The load of the copy source a frame load `i` within one of `copies`
/// becomes: the same bytes of it, at an alignment the copy proves at that
/// offset. A source behind a pointer keeps the pointer live to the load,
/// so it is read there only within [`MAX_FORWARD_DISTANCE`] of the copy.
fn copy_source(
    func: &FunctionSsa,
    copies: &[Copied],
    i: usize,
    span: &impl Fn(u32, usize) -> u32,
) -> Option<Inst> {
    let Inst::LoadLocal {
        off,
        disp,
        kind,
        volatile: false,
    } = func.insts[i]
    else {
        return None;
    };
    let (at, w) = (i64::from(disp), i64::from(kind.bytes()));
    let c = copies
        .iter()
        .rev()
        .find(|c| c.off == off && at >= c.at && at + w <= c.at + c.size)?;
    let delta = at - c.at;
    let proven = match delta {
        0 => c.align,
        d => c.align.min(1 << d.trailing_zeros()),
    };
    let (s, sat) = super::byteload::resolve_base_offset(func, c.src, i32::try_from(delta).ok()?);
    match func.insts.get(s as usize)? {
        &Inst::LocalAddr(off) if i64::from(proven) >= w => Some(Inst::LoadLocal {
            off,
            disp: i32::try_from(sat).ok()?,
            kind,
            volatile: false,
        }),
        Inst::LocalAddr(_) => None,
        _ if span(c.idx, i) <= MAX_FORWARD_DISTANCE => Some(Inst::Load {
            addr: s,
            disp: i32::try_from(sat).ok()?,
            kind,
            volatile: false,
            align: if i64::from(proven) >= w {
                0
            } else {
                proven as u8
            },
            pc_rel: false,
        }),
        _ => None,
    }
}

/// Whether `inst` may change memory: any store, fill, copy, call, atomic,
/// asm statement, alloca, lifetime end or SIMD instruction with a memory
/// destination.
fn writes_memory(inst: &Inst) -> bool {
    !matches!(
        inst,
        Inst::Load { .. }
            | Inst::LoadLocal { .. }
            | Inst::LoadIndexed { .. }
            | Inst::SegLoad { .. }
            | Inst::Imm(_)
            | Inst::Undef
            | Inst::ImmData(_)
            | Inst::ImmCode(_)
            | Inst::ImmExtCode(_)
            | Inst::BlockAddr(_)
            | Inst::LocalAddr(_)
            | Inst::TlsAddr(_)
            | Inst::AllocaInit(0)
            | Inst::Binop { .. }
            | Inst::BinopI { .. }
            | Inst::Neg(_)
            | Inst::Fneg(_)
            | Inst::Fma { .. }
            | Inst::MulAdd { .. }
            | Inst::ShiftOp { .. }
            | Inst::BitField { .. }
            | Inst::Extend { .. }
            | Inst::Bswap { .. }
            | Inst::BitCount { .. }
            | Inst::Copy { .. }
            | Inst::FpCast { .. }
            | Inst::ParamRef { .. }
            | Inst::ParamPart { .. }
            | Inst::SimdVal { .. }
            | Inst::VecBinop { .. }
            | Inst::VecInsert { .. }
            | Inst::VecSplat { .. }
            | Inst::VecConst { .. }
            | Inst::VecExtract { .. }
            | Inst::Select { .. }
            | Inst::Phi { .. }
    ) && !inst.is_fp_unary()
}

/// The locations with writes that a read is compared with; past them it keeps
/// every store.
const MOST_WRITTEN: usize = 64;

/// What the offsets of a write count from: a pointer, cell 0 of the frame for
/// a write of a local object or of an argument, named by its first cell, or a
/// member of the over-aligned region, whose slot is only a name.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum At {
    Pointer(ValueId),
    Frame(i64),
    Member(i64),
}

/// The byte ranges `(start, width)` that the later stores of a block write to
/// one location. A store's range is at most [`NEAR`] bytes, so the ranges that
/// can cover or overlap given bytes start within that of them; a fill's or a
/// copy's may be longer, and those few are searched.
struct Written {
    storage: Storage,
    near: BTreeSet<(i64, i64)>,
    wide: Vec<(i64, i64)>,
}

const NEAR: i64 = u8::MAX as i64;

impl Written {
    fn new(storage: Storage) -> Self {
        Self {
            storage,
            near: BTreeSet::new(),
            wide: Vec::new(),
        }
    }

    /// Whether one range covers `w` bytes at `at`.
    fn covers(&self, at: i64, w: i64) -> bool {
        let covers = |&(a, aw): &(i64, i64)| a <= at && at + w <= a + aw;
        let from = (at.saturating_add(w).saturating_sub(NEAR), 0);
        self.wide.iter().any(covers)
            || (0..=NEAR).contains(&w) && self.near.range(from..=(at, NEAR)).any(covers)
    }

    fn push(&mut self, at: i64, w: i64) {
        if w > NEAR {
            self.wide.push((at, w));
        } else {
            self.near.insert((at, w));
        }
    }

    /// Keep the ranges that `w` bytes at `at` do not overlap.
    fn keep_apart(&mut self, at: i64, w: i64) {
        let meets = |&(a, aw): &(i64, i64)| a < at.saturating_add(w) && at < a + aw;
        self.wide.retain(|r| !meets(r));
        if w > 0 {
            let window = (at.saturating_sub(NEAR), 0)..(at.saturating_add(w), 0);
            let hit: Vec<_> = self
                .near
                .range(window)
                .filter(|r| meets(r))
                .copied()
                .collect();
            for r in hit {
                self.near.remove(&r);
            }
        }
    }
}

/// Drop each store, fill, or copy a later one in its block overwrites, with
/// no access between that may read the bytes: nothing reads what it writes.
/// Two writes compare by their byte ranges if they go through one base
/// ([`resolve_base_offset`](super::byteload::resolve_base_offset)) or to one
/// local object, `slots` including those that name a frame slot. A load or
/// the source of a copy keeps the writes of the bytes it reads and of storage
/// it may be in ([`Alias::storage`]); any other read of memory -- a call, an
/// asm statement, a volatile or atomic access -- keeps every earlier write,
/// and a store between, which only writes, keeps none. A store whose value
/// something reads through its id stays. A function with a `__try` region,
/// whose handlers may read memory a fault between the stores leaves, keeps its
/// stores.
pub(crate) fn drop_overwritten_stores(func: &mut FunctionSsa, slots: bool) {
    let is_write = |i: &Inst| {
        matches!(
            i,
            Inst::Store { .. } | Inst::Mzero { .. } | Inst::Mcpy { .. }
        ) || slots && matches!(i, Inst::StoreLocal { .. })
    };
    let has_two = |b: &Block| {
        let insts = b.inst_range.start as usize..b.inst_range.end as usize;
        func.insts[insts]
            .iter()
            .filter(|i| is_write(i))
            .nth(1)
            .is_some()
    };
    if func.has_seh() || !func.blocks.iter().any(has_two) {
        return;
    }
    let uses = crate::badc_codegen::ssa::operands::compute_use_counts(func);
    let alias = Alias::new(func, &[]);
    let members: BTreeSet<i64> = func.over_aligned.iter().map(|m| m.slot).collect();
    let in_frame = |off: i64, at: i64| match members.contains(&off) {
        true => (At::Member(off), at),
        false => (At::Frame(alias.local_of(off)), off * 8 + at),
    };
    let through = |addr: ValueId, disp: i32| {
        let (base, at) = super::byteload::resolve_base_offset(func, addr, disp);
        match func.insts.get(base as usize) {
            Some(&Inst::LocalAddr(off)) => in_frame(off, at),
            _ => (At::Pointer(base), at),
        }
    };
    let mut dead = Vec::new();
    for (b, block) in (func.blocks.iter().enumerate()).filter(|(_, block)| has_two(block)) {
        let storage = |at: At| match at {
            At::Frame(off) | At::Member(off) => alias.storage_of_slot(off),
            At::Pointer(base) => {
                let access = alias.slice(func, base, 0, 1, b as BlockId, true);
                alias.storage(func, &access)
            }
        };
        let mut written: crate::hash::HashMap<At, Written> = Default::default();
        for i in block.inst_range.clone().rev() {
            let used = uses[i as usize] > 0;
            let store = match func.insts[i as usize] {
                Inst::Store {
                    addr,
                    disp,
                    kind,
                    volatile: false,
                    pc_rel: false,
                    ..
                } => Some((through(addr, disp), i64::from(kind.object_bytes()))),
                Inst::StoreLocal {
                    off,
                    disp,
                    kind,
                    volatile: false,
                    ..
                } if slots => Some((
                    in_frame(off, i64::from(disp)),
                    i64::from(kind.object_bytes()),
                )),
                Inst::Mzero { dst, size, .. } | Inst::Mcpy { dst, size, .. } => {
                    Some((through(dst, 0), size))
                }
                _ => None,
            };
            if let Some(((base, at), w)) = store {
                let held = (written.entry(base)).or_insert_with(|| Written::new(storage(base)));
                if held.covers(at, w) {
                    if !used {
                        dead.push(i);
                        continue;
                    }
                } else {
                    held.push(at, w);
                }
            }
            // The bytes that a read is of, or the storage where that is all
            // that its address tells.
            let read = match func.insts[i as usize] {
                Inst::Load {
                    addr,
                    disp,
                    kind,
                    volatile: false,
                    pc_rel: false,
                    ..
                } if used => Some((through(addr, disp), i64::from(kind.bytes()))),
                Inst::LoadLocal {
                    off,
                    disp,
                    kind,
                    volatile: false,
                } if used => Some((in_frame(off, i64::from(disp)), i64::from(kind.bytes()))),
                Inst::Mcpy { src, size, .. } => Some((through(src, 0), size)),
                _ => None,
            };
            let from = match read {
                Some(((base, _), _)) => storage(base),
                None => match &func.insts[i as usize] {
                    Inst::LoadIndexed { .. } if used => (alias.access(func, i, b as BlockId))
                        .map_or(Storage::Unknown, |a| alias.storage(func, &a)),
                    Inst::Mzero { .. }
                    | Inst::Store {
                        volatile: false, ..
                    }
                    | Inst::StoreLocal {
                        volatile: false, ..
                    } => continue,
                    // A plain load nothing reads is not emitted.
                    inst if !writes_memory(inst)
                        && (!reads_memory(inst) || !used && func.is_pure(inst)) =>
                    {
                        continue;
                    }
                    _ => {
                        written.clear();
                        continue;
                    }
                },
            };
            if written.len() > MOST_WRITTEN {
                written.clear();
            }
            written.retain(|base, held| {
                let same = read.filter(|((of, _), _)| of == base);
                if let Some(((_, at), w)) = same {
                    held.keep_apart(at, w);
                }
                same.is_some() || held.storage.is_apart(from)
            });
        }
    }
    for i in dead {
        func.blank(i as usize);
    }
}

fn reads_memory(inst: &Inst) -> bool {
    matches!(
        inst,
        Inst::Load { .. }
            | Inst::LoadLocal { .. }
            | Inst::LoadIndexed { .. }
            | Inst::SegLoad { .. }
    )
}

/// A location the block prefix has written a known constant to.
#[derive(Clone, Copy, PartialEq)]
struct ConstEntry {
    addr: ValueId,
    disp: i64,
    width: u8,
    /// The stored constant. A load reads its low `width` bytes.
    bits: i64,
}

/// As [`ConstEntry`], for frame slot `off` from slot byte `at` on.
#[derive(Clone, Copy, PartialEq)]
struct ConstSlotEntry {
    off: i64,
    at: i64,
    width: u8,
    bits: i64,
}

/// The constant the tables hold for `width` bytes at `addr + disp`.
fn known_const(
    func: &FunctionSsa,
    table: &[ConstEntry],
    slot_table: &[ConstSlotEntry],
    (addr, disp): (ValueId, i32),
    width: u8,
) -> Option<i64> {
    if let Some((off, at)) = slot_access(func, addr, disp) {
        return (slot_table.iter())
            .find(|e| e.off == off && e.at == at && e.width == width)
            .map(|e| e.bits);
    }
    let (addr, disp) = super::byteload::resolve_base_offset(func, addr, disp);
    (table.iter())
        .find(|e| e.addr == addr && e.disp == disp && e.width == width)
        .map(|e| e.bits)
}

/// The constant an integer store writes, if it writes one.
fn stored_const(
    func: &FunctionSsa,
    value: ValueId,
    kind: StoreKind,
    volatile: bool,
) -> Option<i64> {
    if volatile || !is_int_store(kind) {
        return None;
    }
    match func.insts.get(value as usize) {
        Some(Inst::Imm(k)) => Some(*k),
        _ => None,
    }
}

/// Rewrite every load that reads back a constant this function stored
/// into the location, and report whether anything changed.
///
/// This is the memory half of constant propagation: the value a load
/// yields is decided by the store that last wrote the location, so a
/// location the function itself initialized with a constant makes the
/// load a constant (C99 6.5p2 -- the store and the load are separated
/// by a sequence point and nothing between them writes the object).
/// It runs inside the [`super::simplify_branches`] fixed point beside
/// the const-object load fold, so a build-time assertion written on a
/// member the function just assigned decides its branch and the
/// unreachable call goes away with the block.
///
/// The aliasing and volatile discipline is the one the module documents.
/// Two differences follow from the value being a constant rather than a
/// register: there is no live-range bound, since an immediate
/// rematerializes wherever it is read; and the availability carries
/// into a block with a single predecessor, whose only path in is
/// through that predecessor's exit state. A load-origin entry is not
/// recorded -- only a store seeds a constant here -- so a load left
/// alone stays a load.
pub(crate) fn fold_const_loads(func: &mut FunctionSsa) -> bool {
    // A funclet writes the frame while a call runs, with no address in
    // the tape; the handler reads what the region left.
    if func.has_seh()
        || func.blocks.is_empty()
        || !func
            .insts
            .iter()
            .any(|i| matches!(i, Inst::Store { .. } | Inst::StoreLocal { .. }))
    {
        return false;
    }
    let slots = address_free_slots(func);
    let exposed = exposed_slots(func, &slots);
    let preds = crate::badc_codegen::ssa::mem2reg::predecessors(func);
    let rpo = super::layout::rpo_numbers(func);
    // Blocks in reverse postorder, so a block's single predecessor is
    // already processed when the block is reached.
    let mut order: Vec<usize> = (0..func.blocks.len()).collect();
    order.sort_by_key(|&b| rpo[b]);

    let mut exit_tables: Vec<Option<(Vec<ConstEntry>, Vec<ConstSlotEntry>)>> =
        alloc::vec![None; func.blocks.len()];
    let mut folds: Vec<(usize, i64)> = Vec::new();

    let mut heirs = Heirs::new(&preds);
    for b in order {
        let (mut table, mut slot_table) = heirs.start(&mut exit_tables, &preds, b);
        let range = func.blocks[b].inst_range.clone();
        for idx in range {
            let i = idx as usize;
            if i >= func.insts.len() {
                break;
            }
            match func.insts[i] {
                Inst::Load { volatile: true, .. } | Inst::LoadLocal { volatile: true, .. } => {}
                Inst::Load {
                    addr, disp, kind, ..
                } => {
                    if let Some(c) =
                        known_const(func, &table, &slot_table, (addr, disp), kind.bytes())
                            .and_then(|bits| const_for_load(bits, kind))
                    {
                        folds.push((i, c));
                    }
                }
                Inst::LoadLocal {
                    off,
                    disp,
                    kind,
                    volatile: false,
                } => {
                    let (at, w) = (off * 8 + i64::from(disp), kind.bytes());
                    let held = |e: &&ConstSlotEntry| e.off == off && e.at == at && e.width == w;
                    if let Some(e) = slot_table.iter().find(held)
                        && let Some(c) = const_for_load(e.bits, kind)
                    {
                        folds.push((i, c));
                    }
                }
                // A store through a slot's own address writes that slot's
                // bytes only; one through any other pointer may write any
                // exposed slot.
                Inst::Store {
                    addr,
                    disp,
                    value,
                    kind,
                    volatile,
                    ..
                } => {
                    let slot = slot_access(func, addr, disp);
                    let (addr, disp) = super::byteload::resolve_base_offset(func, addr, disp);
                    let w = kind.object_bytes();
                    table.retain(|e| e.addr == addr && !overlaps64(e.disp, e.width, disp, w));
                    let bits = stored_const(func, value, kind, volatile);
                    match slot {
                        Some((off, at)) => {
                            slot_table.retain(|e| !overlaps64(e.at, e.width, at, w));
                            if let Some(bits) = bits.filter(|_| exposed.contains(&off)) {
                                slot_table.push(ConstSlotEntry {
                                    off,
                                    at,
                                    width: w,
                                    bits,
                                });
                            }
                        }
                        None => {
                            slot_table.retain(|e| !exposed.contains(&e.off));
                            if let Some(bits) = bits {
                                table.push(ConstEntry {
                                    addr,
                                    disp,
                                    width: w,
                                    bits,
                                });
                            }
                        }
                    }
                }
                Inst::StoreLocal {
                    off,
                    disp,
                    value,
                    kind,
                    volatile,
                    ..
                } => {
                    table.clear();
                    let at = off * 8 + i64::from(disp);
                    let w = kind.object_bytes();
                    slot_table.retain(|e| !overlaps64(e.at, e.width, at, w));
                    if (slots.contains(&off) || exposed.contains(&off))
                        && let Some(bits) = stored_const(func, value, kind, volatile)
                    {
                        slot_table.push(ConstSlotEntry {
                            off,
                            at,
                            width: w,
                            bits,
                        });
                    }
                }
                // `__builtin_constant_p(*p)`, deferred as the address and
                // the width: a constant the tables hold there answers 1.
                Inst::Intrinsic { kind, ref args } if Intrinsic::is_deferred_query(kind) => {
                    if kind == Intrinsic::ConstantP as i64
                        && let [addr, width] = args[..]
                        && let Some(&Inst::Imm(width)) = func.insts.get(width as usize)
                        && let Ok(width) = u8::try_from(width)
                        && known_const(func, &table, &slot_table, (addr, 0), width).is_some()
                    {
                        folds.push((i, 1));
                    }
                }
                Inst::SegLoad { .. }
                | Inst::SegStore { .. }
                | Inst::LoadIndexed { .. }
                | Inst::Imm(_)
                | Inst::Undef
                | Inst::ExceptionCode
                | Inst::ParentLocalAddr { .. }
                | Inst::ImmData(_)
                | Inst::ImmCode(_)
                | Inst::ImmExtCode(_)
                | Inst::BlockAddr(_)
                | Inst::LocalAddr(_)
                | Inst::TlsAddr(_)
                | Inst::LifetimeEnd(_)
                | Inst::Binop { .. }
                | Inst::SimdVal { .. }
                | Inst::VecBinop { .. }
                | Inst::VecInsert { .. }
                | Inst::VecSplat { .. }
                | Inst::VecConst { .. }
                | Inst::VecExtract { .. }
                | Inst::Select { .. }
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
                | Inst::NonZero(_)
                | Inst::FpCast { .. }
                | Inst::ParamRef { .. }
                | Inst::ParamPart { .. }
                | Inst::RetPart { .. }
                | Inst::AsmOut { .. }
                | Inst::AggParts { .. }
                | Inst::Phi { .. } => {}
                Inst::AllocaInit(0) => {}
                Inst::StoreIndexed { .. }
                | Inst::Mcpy { .. }
                | Inst::Mzero { .. }
                | Inst::AtomicRmw { .. }
                | Inst::AtomicCas { .. }
                | Inst::AtomicCas16 { .. }
                | Inst::AtomicLoad { .. }
                | Inst::AtomicStore { .. }
                | Inst::MaskedStore { .. }
                | Inst::AllocaInit(_) => {
                    table.clear();
                    slot_table.retain(|e| !exposed.contains(&e.off));
                }
                // A pure asm touches no memory, so every entry survives it.
                Inst::InlineAsm { ref asm, .. } if asm.is_pure_value() => {}
                ref inst if inst.is_fp_unary() => {}
                // A call can write any location a pointer reaches, so
                // the pointer table dies. A forwardable slot has no
                // address value for a callee to write through, and an
                // immediate costs nothing to keep available, so its
                // entries survive; an exposed slot's do not.
                Inst::Call { .. }
                | Inst::CallIndirect { .. }
                | Inst::CallExt { .. }
                | Inst::Intrinsic { .. }
                | Inst::Simd { .. }
                | Inst::InlineAsm { .. } => {
                    table.clear();
                    slot_table.retain(|e| !exposed.contains(&e.off));
                }
            }
        }
        if heirs.awaited(b) {
            exit_tables[b] = Some((table, slot_table));
        }
    }

    if folds.is_empty() {
        return false;
    }
    for (i, c) in folds {
        func.insts[i] = Inst::Imm(c);
    }
    true
}

#[cfg(test)]
mod tests;
