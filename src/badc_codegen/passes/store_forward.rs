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
//! `StoreLocal` -- no `LocalAddr`, no volatile access
//! (`mem2reg::address_free_slots`), and not a call's result slot --
//! has no address value, so no `Store`,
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

use super::value_range;
use crate::badc_codegen::ir::CallOperands;
use crate::badc_codegen::ir::{
    BinOp, BlockId, FpCastKind, FunctionSsa, IndexExt, Inst, LoadKind, NO_VALUE, StoreKind, ValueId,
};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::ssa::alias::{Access, Alias, CallSummaries, Effect, Term};
use crate::badc_codegen::ssa::mem2reg::{Preds, address_free_slots};
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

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

/// Default instruction distance between the store or first load and the
/// consuming load for forwarding to fire. Forwarding removes a reload
/// but keeps the value live across this span; past a bound the extended
/// live range costs more in spills than the reload it removes, so a
/// value cheap to reload (a load from a still-valid address) is better
/// rematerialized. Sized to cover adjacent struct-field and pointer
/// re-reads while leaving the scattered re-reads of an unrolled loop to
/// reload.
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

/// A known-available memory value within the current extended block.
#[derive(Clone, Copy)]
struct Entry {
    addr: ValueId,
    disp: i32,
    width: u8,
    /// The value id that holds the location's contents.
    value: ValueId,
    /// Instruction index of the store or load that produced this entry.
    /// Forwarding is bounded by the distance from here to the consuming
    /// load.
    src_idx: u32,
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
    fn find(&self, addr: ValueId, disp: i32, width: u8) -> Option<Entry> {
        Some(self.by_addr.get(&addr)?.get(&(disp, width))?.0)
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
    src_idx: u32,
    load_kind: Option<LoadKind>,
}

/// As [`Entry`], for the segment-prefixed location `seg:addr`.
#[derive(Clone, Copy)]
struct SegEntry {
    seg: crate::badc_codegen::ir::AsmSeg,
    addr: ValueId,
    width: u8,
    value: ValueId,
    src_idx: u32,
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

/// Slots whose store -> load pairs may forward: reachable only through
/// `LoadLocal` / `StoreLocal` (`mem2reg::address_free_slots`: no `LocalAddr`,
/// no volatile access, no alloca slot), so every write but the prologue's,
/// which precede every entry, is visible in the SSA. A call writes its
/// result slot, and [`fold_const_loads`] keeps these entries across calls.
fn forwardable_slots(func: &FunctionSsa) -> BTreeSet<i64> {
    let mut slots = address_free_slots(func);
    for inst in &func.insts {
        if let Inst::Call { call, .. }
        | Inst::CallIndirect { call, .. }
        | Inst::CallExt { call, .. } = inst
        {
            let CallOperands { ret_slot_local, .. } = &**call;
            slots.remove(ret_slot_local);
        }
    }
    slots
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
            run_one_with(func, objects, summaries, limits.of(func).total[0]);
        }
    });
}

#[cfg(test)]
fn run_one(func: &mut FunctionSsa, objects: &[(i64, i64)]) {
    run_one_with(func, objects, &CallSummaries::empty(), u32::MAX);
}

fn run_one_with(
    func: &mut FunctionSsa,
    objects: &[(i64, i64)],
    summaries: &CallSummaries,
    gprs: u32,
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
    let slots = forwardable_slots(func);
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
    let span = emitted_span(func, &preds);
    use crate::badc_codegen::ssa::pressure::{GPR, Leaf};
    let mut pressure = None;
    let limit = gprs.saturating_sub(2).min(8);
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
                let Some(load) = copy_source(func, &copies, i, &span) else {
                    break;
                };
                func.insts[i] = load;
                any = true;
            }
            if let Some(dst) = copy_as_store(func, i, (&table, &slot_table), &span) {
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
                    let mut charge = None;
                    let hit = table.find(addr, disp, w).filter(|e| {
                        let distance = span(e.src_idx, i);
                        if distance <= MAX_FORWARD_DISTANCE {
                            return true;
                        }
                        if e.load_kind.is_some()
                            || distance > 3 * MAX_FORWARD_DISTANCE
                            || limit == 0
                            || reuse_for(func, e.load_kind, e.value, kind, i).is_none()
                        {
                            return false;
                        }
                        let Some(leaf) = pressure.get_or_insert_with(|| Leaf::new(func)) else {
                            return false;
                        };
                        let value = resolve(&redirect, e.value);
                        let change = leaf.extension(value, i, GPR, [0, 0]);
                        #[cfg(feature = "codegen_test")]
                        if crate::badc_codegen::ssa::pressure::profiling() {
                            std::eprintln!(
                                "pressure forward {} {value} {i} {} {} {limit}",
                                func.name,
                                change.limiting[GPR],
                                change.peak[GPR]
                            );
                        }
                        if change.peak[GPR] > limit {
                            return false;
                        }
                        charge = Some(change);
                        true
                    });
                    if let Some(e) = hit {
                        let k = fits(func, b, e.value, e.load_kind, kind);
                        let direct = take(
                            func,
                            &mut redirect,
                            &mut rewrites,
                            i,
                            e.value,
                            e.load_kind,
                            k,
                        );
                        if let (Some(Some(leaf)), Some(change)) = (&mut pressure, charge) {
                            leaf.accept(change, direct);
                        }
                        any |= direct;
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
                        &span,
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
                    any |=
                        forward_seg_load(func, &mut seg_table, at, (idx, b), &span, &mut fits, out);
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
                            src_idx: idx,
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
                        &span,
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
                            src_idx: idx,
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
    span: &impl Fn(u32, usize) -> u32,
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
    let hit = slot_table
        .iter()
        .rev()
        .find(|e| {
            same(e)
                && reuse_for(func, e.load_kind, e.value, kind, i).is_some()
                && span(e.src_idx, i) <= MAX_FORWARD_DISTANCE
        })
        .copied();
    // A lane of a vector the slot holds whole is that lane of the vector's register.
    let lane = |e: &SlotEntry| {
        let at = disp - e.disp;
        e.off == off
            && matches!(e.load_kind, Some(LoadKind::V128 | LoadKind::V256))
            && lane_kind(kind, e.width)
            && at >= 0
            && at + i32::from(w) <= i32::from(e.width)
            && at % i32::from(w) == 0
            && span(e.src_idx, i) <= MAX_FORWARD_DISTANCE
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
                    && span(e.src_idx, i) <= MAX_FORWARD_DISTANCE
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
    span: &impl Fn(u32, usize) -> u32,
    fits: &mut F,
    (redirect, rewrites): (&mut [Option<ValueId>], &mut Vec<(usize, Inst)>),
) -> bool
where
    F: FnMut(&FunctionSsa, usize, ValueId, Option<LoadKind>, LoadKind) -> (LoadKind, bool),
{
    let i = idx as usize;
    let w = kind.bytes();
    let same = |e: &SegEntry| (e.seg, e.addr, e.width) == (seg, addr, w);
    let hit = seg_table
        .iter()
        .find(|e| same(e))
        .copied()
        .filter(|e| span(e.src_idx, i) <= MAX_FORWARD_DISTANCE);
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
            src_idx: idx,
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
    span: &impl Fn(u32, usize) -> u32,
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
    let hit = indexed
        .iter()
        .find(|e| same(e))
        .copied()
        .filter(|e| span(e.src_idx, i) <= MAX_FORWARD_DISTANCE);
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
            src_idx: idx,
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
    )
}

/// Drop each store or zero fill a later one in its block overwrites, with
/// no access between that may read the bytes: nothing reads what it
/// writes. Two writes through one base ([`resolve_base_offset`](super::byteload::resolve_base_offset)), or with `slots`
/// to one frame slot, compare by their byte ranges. A load through that base or of that
/// slot keeps the stores whose bytes it reads; any other read of memory --
/// a load through another base or of another slot, a call, an asm
/// statement, a copy, a volatile or atomic access -- keeps every earlier
/// store, and a store between, which only writes, keeps none. A store whose value something reads through its id stays.
/// A function with a `__try` region, whose handlers may read memory a
/// fault between the stores leaves, keeps its stores.
pub(crate) fn drop_overwritten_stores(func: &mut FunctionSsa, slots: bool) {
    if func.has_seh() {
        return;
    }
    let uses = crate::badc_codegen::ssa::operands::compute_use_counts(func);
    let reads = |inst: &Inst| {
        matches!(
            inst,
            Inst::Load { .. }
                | Inst::LoadLocal { .. }
                | Inst::LoadIndexed { .. }
                | Inst::SegLoad { .. }
        )
    };
    // A location: a pointer base, or a frame slot by its offset.
    #[derive(Clone, Copy, PartialEq, Eq, Hash)]
    enum At {
        Base(ValueId),
        Slot(i64),
    }
    // The byte ranges the later stores of a block write, by location and
    // start. A store's range is at most 255 bytes, so the ranges that can
    // cover or overlap given bytes start within 255 of them; a zero fill's
    // may be longer, and those few are searched.
    #[derive(Default)]
    struct Written {
        near: crate::hash::HashMap<At, BTreeSet<(i64, i64)>>,
        wide: Vec<(At, i64, i64)>,
    }
    const NEAR: i64 = u8::MAX as i64;
    impl Written {
        /// Whether one range covers `w` bytes at `at` of `base`.
        fn covers(&self, base: At, at: i64, w: i64) -> bool {
            let covers = |a: i64, aw: i64| a <= at && at + w <= a + aw;
            self.wide
                .iter()
                .any(|&(b, a, aw)| b == base && covers(a, aw))
                || (0..=NEAR).contains(&w)
                    && self.near.get(&base).is_some_and(|held| {
                        let from = (at.saturating_add(w).saturating_sub(NEAR), 0);
                        held.range(from..=(at, NEAR)).any(|&(a, aw)| covers(a, aw))
                    })
        }

        fn push(&mut self, base: At, at: i64, w: i64) {
            if w > NEAR {
                self.wide.push((base, at, w));
            } else {
                self.near.entry(base).or_default().insert((at, w));
            }
        }

        /// Keep the ranges of `base` that `w` bytes at `at` do not overlap.
        fn keep_apart(&mut self, base: At, at: i64, w: i64) {
            let apart = |a: i64, aw: i64| !(a < at + w && at < a + aw);
            self.wide.retain(|&(b, a, aw)| b == base && apart(a, aw));
            self.near.retain(|b, _| *b == base);
            if w > 0
                && let Some(held) = self.near.get_mut(&base)
            {
                let window = (at.saturating_sub(NEAR), 0)..(at.saturating_add(w), 0);
                let hit: Vec<(i64, i64)> = (held.range(window))
                    .filter(|&&(a, aw)| !apart(a, aw))
                    .copied()
                    .collect();
                for r in hit {
                    held.remove(&r);
                }
            }
        }

        fn clear(&mut self) {
            self.near.clear();
            self.wide.clear();
        }
    }
    let through = |addr: ValueId, disp: i32| {
        let (base, at) = super::byteload::resolve_base_offset(func, addr, disp);
        (At::Base(base), at)
    };
    let mut dead = Vec::new();
    for block in &func.blocks {
        let mut written = Written::default();
        for i in block.inst_range.clone().rev() {
            let store = match func.insts[i as usize] {
                Inst::Store {
                    addr,
                    disp,
                    kind,
                    volatile: false,
                    pc_rel: false,
                    ..
                } => Some((
                    through(addr, disp),
                    i64::from(kind.object_bytes()),
                    uses[i as usize] > 0,
                )),
                Inst::StoreLocal {
                    off,
                    disp,
                    kind,
                    volatile: false,
                    ..
                } if slots => Some((
                    (At::Slot(off), i64::from(disp)),
                    i64::from(kind.object_bytes()),
                    uses[i as usize] > 0,
                )),
                Inst::Mzero { dst, size, .. } => Some((through(dst, 0), size, false)),
                _ => None,
            };
            if let Some(((base, at), w, used)) = store {
                if written.covers(base, at, w) {
                    if !used {
                        dead.push(i);
                    }
                } else {
                    written.push(base, at, w);
                }
                continue;
            }
            let read = match func.insts[i as usize] {
                Inst::Load {
                    addr,
                    disp,
                    kind,
                    volatile: false,
                    pc_rel: false,
                    ..
                } if uses[i as usize] > 0 => Some((through(addr, disp), kind)),
                Inst::LoadLocal {
                    off,
                    disp,
                    kind,
                    volatile: false,
                } if uses[i as usize] > 0 => Some(((At::Slot(off), i64::from(disp)), kind)),
                _ => None,
            };
            if let Some(((base, at), kind)) = read {
                let w = i64::from(kind.bytes());
                written.keep_apart(base, at, w);
                continue;
            }
            match func.insts[i as usize] {
                Inst::Store {
                    volatile: false, ..
                }
                | Inst::StoreLocal {
                    volatile: false, ..
                } => {}
                // A plain load nothing reads is not emitted.
                ref inst
                    if !writes_memory(inst)
                        && (!reads(inst) || (uses[i as usize] == 0 && func.is_pure(inst))) => {}
                _ => written.clear(),
            }
        }
    }
    for i in dead {
        func.blank(i as usize);
    }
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
    let slots = forwardable_slots(func);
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
                | Inst::AllocaInit(_) => {
                    table.clear();
                    slot_table.retain(|e| !exposed.contains(&e.off));
                }
                // A pure asm touches no memory, so every entry survives it.
                Inst::InlineAsm { ref asm, .. } if asm.is_pure_value() => {}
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
mod tests {
    use super::run_one;
    use crate::badc_codegen::ir::CallOperands;
    use crate::badc_codegen::ir::{
        Block, FpCastKind, FunctionSsa, IndexExt, Inst, LoadKind, StoreKind, Terminator,
    };
    use alloc::vec::Vec;

    fn fresh(insts: Vec<Inst>, term: Terminator) -> FunctionSsa {
        let n = insts.len();
        FunctionSsa {
            use_counts: Default::default(),
            settled: Default::default(),
            cfg: Default::default(),
            seh_scopes: Vec::new(),
            block_seh: Vec::new(),
            predicted: Vec::new(),
            funclet_slots: Vec::new(),
            name: alloc::string::String::new(),
            ent_pc: 0,
            end_pc: 0,
            locals: 0,
            ssp: crate::badc_codegen::ir::SspFacts::default(),
            n_params: 2,
            is_variadic: false,
            is_inline: false,
            is_always_inline: false,
            is_noinline: false,
            is_naked: false,
            is_noreturn: false,
            conv: crate::badc_codegen::target::CallConv::Target,
            general_regs_only: false,
            tls_dynamic: false,
            section: None,
            patchable_entry: None,
            type_hash: None,
            no_instrument: false,
            no_stack_protector: false,
            is_weak: false,
            is_internal: false,
            const_params: 0,
            restrict_params: 0,
            inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); n],
            f32_values: alloc::vec![false; n].into(),
            cmp32: Vec::new().into(),
            div32: Vec::new().into(),
            low_word_tests: Vec::new(),
            param_fp_mask: crate::badc_codegen::ir::FpMask::EMPTY,
            param_widths: crate::badc_codegen::ir::ArgWidths::default(),
            agg_descs: alloc::vec::Vec::new(),
            param_aggs: alloc::vec::Vec::new(),
            param_local_slots: alloc::vec::Vec::new(),
            ret_agg: None,
            sve_pcs: None,
            ret_is_fp: false,
            ret_type_tag: None,
            indirect_result_slot: 0,
            computed_goto_targets: Default::default(),
            label_data_relocs: Vec::new(),
            jump_tables: Default::default(),
            synthetic_base: 0,
            multi_cell_slots: Vec::new(),
            array_slots: Vec::new(),
            vector_objects: Vec::new(),
            owned_params: Vec::new(),
            over_aligned: Default::default(),
            frame_align: 0,
            realign_region_bytes: 0,
            has_returns_twice_call: false,
            did_unroll: false,
            did_inline: false,
            frees_rbp: false,
            edges_split: false,
            fenv_access: false,
            ret_low_word: false,
            insts: insts.into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n as u32,
                terminator: term,
            }]
            .into(),
            extern_call_refs: Vec::new(),
            extern_imm_code_refs: Vec::new(),
            extern_imm_data_refs: Vec::new(),
            extern_tls_refs: Vec::new(),
            extra_param_widths: alloc::vec::Vec::new(),
        }
    }

    /// `AllocaInit(off)` reserves slot `off` for the alloca bookkeeping: a
    /// load of it never forwards, while another slot's load does.
    #[test]
    fn the_slot_alloca_reserves_does_not_forward() {
        for (off, forwarded) in [(-3, false), (-2, true)] {
            let mut f = fresh(
                alloc::vec![
                    Inst::AllocaInit(-3),
                    Inst::ParamRef {
                        idx: 0,
                        kind: LoadKind::I64
                    },
                    Inst::StoreLocal {
                        off,
                        disp: 0,
                        value: 1,
                        kind: StoreKind::I64,
                        volatile: false,
                        nsw: false,
                    },
                    Inst::LoadLocal {
                        off,
                        disp: 0,
                        kind: LoadKind::I64,
                        volatile: false,
                    },
                ],
                Terminator::Return(Some(3)),
            );
            run_one(&mut f, &[]);
            let ret = if forwarded { 1 } else { 3 };
            assert!(
                matches!(f.blocks[0].terminator, Terminator::Return(Some(r)) if r == ret),
                "slot {off}: {:?}",
                f.blocks[0].terminator
            );
        }
    }

    /// A store into either half of a 16-byte slot entry invalidates it,
    /// one into a disjoint cell does not.
    #[test]
    fn a_store_overlapping_a_wide_slot_entry_invalidates_it() {
        let wide = |off| Inst::LoadLocal {
            off,
            disp: 0,
            kind: LoadKind::V128,
            volatile: false,
        };
        for (off, disp, forwarded) in [
            (-2, 9, false),
            (-1, 0, false),
            (-3, 0, true),
            (-2, 16, true),
        ] {
            let mut f = fresh(
                alloc::vec![
                    Inst::ParamRef {
                        idx: 0,
                        kind: LoadKind::I64
                    },
                    wide(-2),
                    Inst::StoreLocal {
                        off,
                        disp,
                        value: 0,
                        kind: StoreKind::I8,
                        volatile: false,
                        nsw: false,
                    },
                    wide(-2),
                ],
                Terminator::Return(Some(3)),
            );
            run_one(&mut f, &[]);
            let ret = if forwarded { 1 } else { 3 };
            assert!(
                matches!(f.blocks[0].terminator, Terminator::Return(Some(r)) if r == ret),
                "store at slot {off} + {disp}: {:?}",
                f.blocks[0].terminator
            );
        }
    }

    /// A displaced slot load forwards from its store unless a store between
    /// them, to the slot or through its address, overlaps its bytes.
    #[test]
    fn a_displaced_slot_load_forwards_from_its_store() {
        let local = |off, disp, kind| Inst::LoadLocal {
            off,
            disp,
            kind,
            volatile: false,
        };
        let store = |off, disp, value, kind| Inst::StoreLocal {
            off,
            disp,
            value,
            kind,
            volatile: false,
            nsw: false,
        };
        let through = |addr, disp, kind| Inst::Store {
            addr,
            disp,
            value: 0,
            kind,
            volatile: false,
            align: 8,
            pc_rel: false,
        };
        for (between, forwarded) in [
            (store(-4, 0, 0, StoreKind::I64), true),
            (store(-4, 12, 0, StoreKind::I32), false),
            (store(-3, 0, 0, StoreKind::I32), false),
            (store(-3, 4, 0, StoreKind::I8), false),
            (store(-4, 16, 0, StoreKind::I64), true),
            (through(1, 0, StoreKind::I64), true),
            (through(1, 12, StoreKind::I32), false),
            (through(0, 0, StoreKind::I64), false),
        ] {
            let mut f = fresh(
                alloc::vec![
                    Inst::ParamRef {
                        idx: 0,
                        kind: LoadKind::I64
                    },
                    Inst::LocalAddr(-4),
                    store(-4, 8, 0, StoreKind::I64),
                    between.clone(),
                    local(-4, 8, LoadKind::I64),
                ],
                Terminator::Return(Some(4)),
            );
            run_one(&mut f, &[]);
            let ret = if forwarded { 0 } else { 4 };
            assert!(
                matches!(f.blocks[0].terminator, Terminator::Return(Some(r)) if r == ret),
                "{between:?}: {:?}",
                f.blocks[0].terminator
            );
        }
    }

    /// An unsigned re-read of a signed store's bytes forwards from the first.
    #[test]
    fn a_slot_load_no_entry_serves_seeds_one_for_its_kind() {
        let store = |disp| Inst::StoreLocal {
            off: -2,
            disp,
            value: 0,
            kind: StoreKind::I32,
            volatile: false,
            nsw: false,
        };
        let load = Inst::LoadLocal {
            off: -2,
            disp: 0,
            kind: LoadKind::U32,
            volatile: false,
        };
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                store(0),
                load.clone(),
                store(4),
                load,
            ],
            Terminator::Return(Some(4)),
        );
        run_one(&mut f, &[]);
        assert!(
            matches!(f.blocks[0].terminator, Terminator::Return(Some(2))),
            "{:?}",
            f.blocks[0].terminator
        );
    }

    /// `*p = s; return *p;` forwards the I64 load to the stored value, so
    /// the return reads the stored register and the load goes dead.
    #[test]
    fn store_then_load_i64_redirects_to_stored_value() {
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                Inst::ParamRef {
                    idx: 1,
                    kind: LoadKind::I64
                },
                Inst::Store {
                    addr: 0,
                    disp: 0,
                    value: 1,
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
            ],
            Terminator::Return(Some(3)),
        );
        run_one(&mut f, &[]);
        assert!(
            matches!(f.blocks[0].terminator, Terminator::Return(Some(1))),
            "the I64 load should redirect to the stored value v1",
        );
    }

    /// A signed sub-width reload becomes an `Extend` of the stored value:
    /// `narrow_store` writes the low bytes, the load sign-extends them.
    #[test]
    fn signed_subwidth_load_becomes_extend() {
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                Inst::ParamRef {
                    idx: 1,
                    kind: LoadKind::I64
                },
                Inst::Store {
                    addr: 0,
                    disp: 0,
                    value: 1,
                    kind: StoreKind::I32,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
                Inst::Load {
                    addr: 0,
                    disp: 0,
                    kind: LoadKind::I32,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
            ],
            Terminator::Return(Some(3)),
        );
        run_one(&mut f, &[]);
        assert!(
            matches!(
                f.insts[3],
                Inst::Extend {
                    value: 1,
                    kind: LoadKind::I32,
                    ..
                }
            ),
            "an I32 reload of an I32 store should become Extend(stored, I32)",
        );
    }

    fn binop_imm(op: crate::badc_codegen::ir::BinOp, lhs: u32, rhs_imm: i64) -> Inst {
        Inst::BinopI { op, lhs, rhs_imm }
    }

    fn store_at(value: u32, kind: StoreKind) -> Inst {
        Inst::Store {
            addr: 0,
            disp: 0,
            value,
            kind,
            volatile: false,
            align: 0,
            pc_rel: false,
        }
    }

    fn load_at(kind: LoadKind) -> Inst {
        Inst::Load {
            addr: 0,
            disp: 0,
            kind,
            volatile: false,
            align: 0,
            pc_rel: false,
        }
    }

    /// An unsigned sub-width reload of a store at its width becomes the
    /// stored value masked to that width, the zero-extension the load
    /// performs (C17 6.3.1.3p2).
    #[test]
    fn unsigned_subwidth_load_masks_the_stored_value() {
        use crate::badc_codegen::ir::BinOp;
        for (store, load, mask) in [
            (StoreKind::I8, LoadKind::U8, 0xff),
            (StoreKind::I16, LoadKind::U16, 0xffff),
            (StoreKind::I32, LoadKind::U32, 0xffff_ffff),
        ] {
            let mut f = fresh(
                alloc::vec![param(0), param(1), store_at(1, store), load_at(load)],
                Terminator::Return(Some(3)),
            );
            run_one(&mut f, &[]);
            assert!(
                matches!(f.insts[3], Inst::BinopI { op: BinOp::And, lhs: 1, rhs_imm } if rhs_imm == mask),
                "{load:?}: {:?}",
                f.insts[3],
            );
        }
    }

    /// A narrow load after a load of the same bytes at the other signedness
    /// takes the earlier value through its own extension: the low bytes of
    /// either are the location's.
    #[test]
    fn a_narrow_load_takes_a_load_of_the_other_signedness() {
        use crate::badc_codegen::ir::BinOp;
        let mut f = fresh(
            alloc::vec![
                param(0),
                param(1),
                load_at(LoadKind::I32),
                load_at(LoadKind::U32)
            ],
            Terminator::Return(Some(3)),
        );
        run_one(&mut f, &[]);
        assert!(
            matches!(
                f.insts[3],
                Inst::BinopI {
                    op: BinOp::And,
                    lhs: 2,
                    rhs_imm: 0xffff_ffff
                }
            ),
            "{:?}",
            f.insts[3],
        );
        let mut f = fresh(
            alloc::vec![
                param(0),
                param(1),
                load_at(LoadKind::U16),
                load_at(LoadKind::I16)
            ],
            Terminator::Return(Some(3)),
        );
        run_one(&mut f, &[]);
        assert!(
            matches!(
                f.insts[3],
                Inst::Extend {
                    value: 2,
                    kind: LoadKind::I16,
                    ..
                }
            ),
            "{:?}",
            f.insts[3],
        );
    }

    /// A stored value whose range the load's extension keeps is the load's
    /// value as it stands: a reload of `x & 0x7f` at either signedness of
    /// a byte reads the masked value itself.
    #[test]
    fn a_stored_value_the_load_kind_holds_is_taken_as_it_stands() {
        use crate::badc_codegen::ir::BinOp;
        let mut f = fresh(
            alloc::vec![
                param(0),
                param(1),
                binop_imm(BinOp::And, 1, 0x7f),
                store_at(2, StoreKind::I8),
                load_at(LoadKind::U8),
                load_at(LoadKind::I8),
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: 4,
                    rhs: 5
                },
            ],
            Terminator::Return(Some(6)),
        );
        run_one(&mut f, &[]);
        assert!(
            matches!(f.insts[6], Inst::Binop { lhs: 2, rhs: 2, .. }),
            "{:?}",
            f.insts[6],
        );
    }

    /// A block copy between the store and the load clears the table: the
    /// copy can write through the destination pointer, so the reload is
    /// not forwarded.
    /// A store through `p` (v0) a later store to the same bytes overwrites
    /// goes, unless something between may read them: a load through
    /// another base `q` (v1), a volatile load, a reader of the store's own
    /// value; a narrower later store covers only part of it.
    #[test]
    fn a_store_overwritten_before_any_read_goes() {
        use crate::badc_codegen::ir::NO_VALUE;
        let store = |disp, value, kind| Inst::Store {
            addr: 0,
            disp,
            value,
            kind,
            volatile: false,
            align: 0,
            pc_rel: false,
        };
        let load = |addr, disp, volatile| Inst::Load {
            addr,
            disp,
            kind: LoadKind::I64,
            volatile,
            align: 0,
            pc_rel: false,
        };
        // Whether the first store (v4) survives `between` and a store of
        // `last` at displacement `at`; the function returns `ret`.
        let survives = |between: Option<Inst>, at: i32, last: StoreKind, ret: u32| {
            let mut insts = alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                Inst::ParamRef {
                    idx: 1,
                    kind: LoadKind::I64
                },
                Inst::Imm(1),
                Inst::Imm(2),
                store(0, 2, StoreKind::I64),
            ];
            insts.extend(between);
            insts.push(store(at, 3, last));
            let mut f = fresh(insts, Terminator::Return(Some(ret)));
            super::drop_overwritten_stores(&mut f, false);
            matches!(f.insts[4], Inst::Store { .. })
        };
        assert!(!survives(None, 0, StoreKind::I64, NO_VALUE));
        assert!(!survives(Some(load(0, 8, false)), 0, StoreKind::I64, 5));
        assert!(survives(Some(load(1, 0, false)), 0, StoreKind::I64, 5));
        assert!(survives(Some(load(0, 0, false)), 0, StoreKind::I64, 5));
        assert!(survives(
            Some(load(0, 8, true)),
            0,
            StoreKind::I64,
            NO_VALUE
        ));
        assert!(!survives(
            Some(load(1, 0, false)),
            0,
            StoreKind::I64,
            NO_VALUE
        ));
        assert!(survives(None, 4, StoreKind::I32, NO_VALUE));
        assert!(survives(None, 0, StoreKind::I64, 4));
    }

    /// A zero fill a later store covers goes, as does a store a later zero
    /// fill covers; a fill the store covers only in part stays.
    #[test]
    fn a_zero_fill_is_a_store_to_overwrite() {
        let store = |kind| Inst::Store {
            addr: 0,
            disp: 0,
            value: 1,
            kind,
            volatile: false,
            align: 0,
            pc_rel: false,
        };
        let zero = |size| Inst::Mzero {
            dst: 0,
            size,
            align: 8,
        };
        let params = || {
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                Inst::ParamRef {
                    idx: 1,
                    kind: LoadKind::I64
                },
            ]
        };
        let first_goes = |first: Inst, last: Inst| {
            let mut insts = params();
            insts.extend([first, last]);
            let mut f = fresh(insts, Terminator::Return(None));
            super::drop_overwritten_stores(&mut f, false);
            matches!(f.insts[2], Inst::Imm(0))
        };
        assert!(first_goes(zero(8), store(StoreKind::I64)));
        assert!(!first_goes(zero(16), store(StoreKind::I64)));
        assert!(first_goes(store(StoreKind::I32), zero(8)));
    }

    /// A copy of the bytes one store just wrote whole stores that value at
    /// the destination, and its value is the destination address; a copy
    /// wider than the store stays.
    #[test]
    fn a_copy_of_a_stored_word_stores_the_word() {
        let copy_of = |size| {
            let mut f = fresh(
                alloc::vec![
                    Inst::ParamRef {
                        idx: 0,
                        kind: LoadKind::I64
                    },
                    Inst::ParamRef {
                        idx: 1,
                        kind: LoadKind::I64
                    },
                    Inst::Store {
                        addr: 0,
                        disp: 0,
                        value: 1,
                        kind: StoreKind::I32,
                        volatile: false,
                        align: 0,
                        pc_rel: false,
                    },
                    Inst::Mcpy {
                        dst: 1,
                        src: 0,
                        size,
                        align: 1,
                    },
                ],
                Terminator::Return(Some(3)),
            );
            run_one(&mut f, &[]);
            f
        };
        let f = copy_of(4);
        assert!(matches!(
            f.insts[3],
            Inst::Store {
                addr: 1,
                disp: 0,
                value: 1,
                kind: StoreKind::I32,
                align: 1,
                ..
            }
        ));
        assert!(matches!(
            f.blocks[0].terminator,
            Terminator::Return(Some(1))
        ));
        assert!(matches!(copy_of(8).insts[3], Inst::Mcpy { .. }));
    }

    /// A copy of a frame slot a `StoreLocal` just wrote whole into another
    /// slot stores the value there, and a later read of the first slot
    /// still forwards: the copy wrote only the destination.
    #[test]
    fn a_copy_of_a_stored_slot_stores_the_value() {
        let mut f = fresh(
            alloc::vec![
                Inst::LocalAddr(-3),
                Inst::ParamRef {
                    idx: 1,
                    kind: LoadKind::I64
                },
                Inst::StoreLocal {
                    off: -1,
                    disp: 0,
                    value: 1,
                    kind: StoreKind::I64,
                    volatile: false,
                    nsw: false,
                },
                Inst::LocalAddr(-1),
                Inst::Mcpy {
                    dst: 0,
                    src: 3,
                    size: 8,
                    align: 8,
                },
                Inst::LoadLocal {
                    off: -1,
                    disp: 0,
                    kind: LoadKind::I64,
                    volatile: false,
                },
            ],
            Terminator::Return(Some(5)),
        );
        run_one(&mut f, &[]);
        assert!(
            matches!(
                f.insts[4],
                Inst::Store {
                    addr: 0,
                    value: 1,
                    kind: StoreKind::I64,
                    ..
                }
            ),
            "{:?}",
            f.insts[4]
        );
        assert!(matches!(
            f.blocks[0].terminator,
            Terminator::Return(Some(1))
        ));
    }

    /// Slot -1's store is dead and slot -2's object takes its cell, as slot
    /// coalescing may: a copy out of the object reads the object's bytes, so
    /// it does not forward slot -1's value.
    #[test]
    fn a_copy_out_of_an_object_forwards_no_other_slot_on_its_cell() {
        let param = |idx| Inst::ParamRef {
            idx,
            kind: LoadKind::I64,
        };
        let mut f = fresh(
            alloc::vec![
                param(0),
                Inst::StoreLocal {
                    off: -1,
                    disp: 0,
                    value: 0,
                    kind: StoreKind::I64,
                    volatile: false,
                    nsw: false,
                },
                Inst::LocalAddr(-2),
                param(1),
                Inst::Mcpy {
                    dst: 2,
                    src: 3,
                    size: 16,
                    align: 8,
                },
                param(2),
                binop_imm(crate::badc_codegen::ir::BinOp::Add, 2, 8),
                Inst::Mcpy {
                    dst: 5,
                    src: 6,
                    size: 8,
                    align: 4,
                },
            ],
            Terminator::Return(None),
        );
        run_one(&mut f, &[]);
        assert!(matches!(f.insts[7], Inst::Mcpy { .. }), "{:?}", f.insts[7]);
    }

    /// A store to another field of a 56-byte row leaves a load of row `j`'s
    /// field to forward when the row indices are bounded; unbounded, the
    /// rows' difference wraps onto any multiple of 8 and the store may reach
    /// it.
    #[test]
    fn a_store_to_another_row_field_keeps_the_load_entry() {
        let rows = |mask: i64| {
            let load = Inst::Load {
                addr: 8,
                disp: 48,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            };
            let mut f = fresh(
                alloc::vec![
                    Inst::ParamRef {
                        idx: 0,
                        kind: LoadKind::I64
                    },
                    Inst::ParamRef {
                        idx: 1,
                        kind: LoadKind::I64
                    },
                    Inst::ParamRef {
                        idx: 2,
                        kind: LoadKind::I64
                    },
                    Inst::BinopI {
                        op: crate::badc_codegen::ir::BinOp::And,
                        lhs: 1,
                        rhs_imm: mask
                    },
                    Inst::BinopI {
                        op: crate::badc_codegen::ir::BinOp::And,
                        lhs: 2,
                        rhs_imm: mask
                    },
                    Inst::BinopI {
                        op: crate::badc_codegen::ir::BinOp::Mul,
                        lhs: 3,
                        rhs_imm: 56
                    },
                    Inst::Binop {
                        op: crate::badc_codegen::ir::BinOp::Add,
                        lhs: 0,
                        rhs: 5
                    },
                    Inst::BinopI {
                        op: crate::badc_codegen::ir::BinOp::Mul,
                        lhs: 4,
                        rhs_imm: 56
                    },
                    Inst::Binop {
                        op: crate::badc_codegen::ir::BinOp::Add,
                        lhs: 0,
                        rhs: 7
                    },
                    load.clone(),
                    Inst::Store {
                        addr: 6,
                        disp: 24,
                        value: 1,
                        kind: StoreKind::I64,
                        volatile: false,
                        align: 0,
                        pc_rel: false
                    },
                    load,
                    Inst::Binop {
                        op: crate::badc_codegen::ir::BinOp::Add,
                        lhs: 9,
                        rhs: 11
                    },
                ],
                Terminator::Return(Some(12)),
            );
            run_one(&mut f, &[]);
            f.insts[12].clone()
        };
        assert!(matches!(rows(3), Inst::Binop { rhs: 9, .. }));
        assert!(matches!(rows(-1), Inst::Binop { rhs: 11, .. }));
    }

    #[test]
    fn clobber_between_store_and_load_blocks_forward() {
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                Inst::ParamRef {
                    idx: 1,
                    kind: LoadKind::I64
                },
                Inst::Store {
                    addr: 0,
                    disp: 0,
                    value: 1,
                    kind: StoreKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
                Inst::Mcpy {
                    dst: 0,
                    src: 1,
                    size: 8,
                    align: 8,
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
            Terminator::Return(Some(4)),
        );
        run_one(&mut f, &[]);
        assert!(
            matches!(f.blocks[0].terminator, Terminator::Return(Some(4))),
            "the load past a block copy must not forward",
        );
        assert!(matches!(f.insts[4], Inst::Load { .. }));
    }

    /// An `Inst::InlineAsm` is an ordering barrier (`asm
    /// volatile("" ::: "memory")`): a store before it may not satisfy
    /// a load after it.
    #[test]
    fn inline_asm_barrier_blocks_forwarding() {
        let asm = alloc::boxed::Box::new(crate::badc_codegen::ir::AsmBlock {
            template: Vec::new(),
            operands: Vec::new(),
            clobber_regs: 0,
            clobber_fp_regs: 0,
            clobber_memory: true,
            basic: false,
            volatile: true,
        });
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                Inst::ParamRef {
                    idx: 1,
                    kind: LoadKind::I64
                },
                Inst::Store {
                    addr: 0,
                    disp: 0,
                    value: 1,
                    kind: StoreKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
                Inst::InlineAsm {
                    asm,
                    args: Vec::new()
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
            Terminator::Return(Some(4)),
        );
        run_one(&mut f, &[]);
        assert!(
            matches!(f.blocks[0].terminator, Terminator::Return(Some(4))),
            "a load must not forward across an asm barrier",
        );
    }

    /// A volatile store seeds no forwarding entry: the reload after it
    /// must read memory (C99 6.7.3p6).
    #[test]
    fn volatile_store_seeds_no_forward() {
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                Inst::ParamRef {
                    idx: 1,
                    kind: LoadKind::I64
                },
                Inst::Store {
                    addr: 0,
                    disp: 0,
                    value: 1,
                    kind: StoreKind::I64,
                    volatile: true,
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
            ],
            Terminator::Return(Some(3)),
        );
        run_one(&mut f, &[]);
        assert!(
            matches!(f.blocks[0].terminator, Terminator::Return(Some(3))),
            "a load after a volatile store must not forward",
        );
        assert!(matches!(f.insts[3], Inst::Load { .. }));
    }

    /// A volatile load neither reuses an available value nor seeds one:
    /// each source-level read performs its own access (C99 5.1.2.3p2).
    #[test]
    fn volatile_load_neither_reuses_nor_seeds() {
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                Inst::ParamRef {
                    idx: 1,
                    kind: LoadKind::I64
                },
                Inst::Store {
                    addr: 0,
                    disp: 0,
                    value: 1,
                    kind: StoreKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
                Inst::Load {
                    addr: 0,
                    disp: 0,
                    kind: LoadKind::I64,
                    volatile: true,
                    align: 0,
                    pc_rel: false
                },
                Inst::Load {
                    addr: 0,
                    disp: 0,
                    kind: LoadKind::I64,
                    volatile: true,
                    align: 0,
                    pc_rel: false
                },
                Inst::Binop {
                    op: crate::badc_codegen::ir::BinOp::Add,
                    lhs: 3,
                    rhs: 4
                },
            ],
            Terminator::Return(Some(5)),
        );
        run_one(&mut f, &[]);
        assert!(
            matches!(f.insts[5], Inst::Binop { lhs: 3, rhs: 4, .. }),
            "volatile loads must not forward from the store or each other",
        );
    }

    /// `slot = s; return slot;` forwards the I64 slot reload to the
    /// stored value.
    #[test]
    fn store_local_then_load_local_redirects() {
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                Inst::StoreLocal {
                    disp: 0,
                    off: -1,
                    value: 0,
                    kind: StoreKind::I64,
                    volatile: false,
                    nsw: false,
                },
                Inst::LoadLocal {
                    disp: 0,
                    off: -1,
                    kind: LoadKind::I64,
                    volatile: false,
                },
            ],
            Terminator::Return(Some(2)),
        );
        run_one(&mut f, &[]);
        assert!(
            matches!(f.blocks[0].terminator, Terminator::Return(Some(0))),
            "the slot reload should redirect to the stored value v0",
        );
    }

    /// A whole vector stored to a slot and reloaded as the same vector kind
    /// is the stored register's value; an immediate vector, a pattern in a
    /// general register, still reads memory.
    #[test]
    fn a_vector_slot_reload_redirects_to_the_stored_vector() {
        for (value, forwards) in [
            (
                Inst::ParamPart {
                    idx: 0,
                    part: 0,
                    kind: LoadKind::V128,
                },
                true,
            ),
            (Inst::Imm(0), false),
        ] {
            let mut f = fresh(
                alloc::vec![
                    value,
                    Inst::StoreLocal {
                        disp: 0,
                        off: -2,
                        value: 0,
                        kind: StoreKind::V128,
                        volatile: false,
                        nsw: false,
                    },
                    Inst::LoadLocal {
                        disp: 0,
                        off: -2,
                        kind: LoadKind::V128,
                        volatile: false,
                    },
                ],
                Terminator::Return(Some(2)),
            );
            run_one(&mut f, &[]);
            let redirected = matches!(f.blocks[0].terminator, Terminator::Return(Some(0)));
            assert_eq!(redirected, forwards, "{:?}", f.insts[0]);
        }
    }

    /// The forward distance counts the instructions the emit performs: a
    /// run of constants nothing reads leaves the reload in reach, the same
    /// run of live arithmetic does not.
    #[test]
    fn unread_constants_add_no_forward_distance() {
        for (live, forwards) in [(false, true), (true, false)] {
            let mut insts = alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                Inst::StoreLocal {
                    disp: 0,
                    off: -1,
                    value: 0,
                    kind: StoreKind::I64,
                    volatile: false,
                    nsw: false,
                },
            ];
            for k in 0..20 {
                insts.push(if live {
                    Inst::BinopI {
                        op: crate::badc_codegen::ir::BinOp::Add,
                        lhs: if k == 0 {
                            0
                        } else {
                            insts.len() as ValueId - 1
                        },
                        rhs_imm: 1,
                    }
                } else {
                    Inst::Imm(0)
                });
            }
            let chain = insts.len() as ValueId - 1;
            insts.push(Inst::LoadLocal {
                disp: 0,
                off: -1,
                kind: LoadKind::I64,
                volatile: false,
            });
            let load = chain + 1;
            insts.push(Inst::Binop {
                op: crate::badc_codegen::ir::BinOp::Add,
                lhs: chain,
                rhs: load,
            });
            let n = insts.len() as ValueId - 1;
            let mut f = fresh(insts, Terminator::Return(Some(n)));
            run_one(&mut f, &[]);
            let forwarded = matches!(f.insts[n as usize], Inst::Binop { rhs: 0, .. });
            assert_eq!(forwarded, forwards, "live arithmetic in between: {live}");
        }
    }

    /// A frame load of bytes a block copy filled reads the copy's source at
    /// the same offset: a frame object, or the pointer the copy read
    /// through. A store after the copy keeps the frame load.
    #[test]
    fn a_load_of_copied_bytes_reads_the_copy_source() {
        for (src, stored, want) in [
            (
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64,
                },
                false,
                Inst::Load {
                    addr: 0,
                    disp: 8,
                    kind: LoadKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false,
                },
            ),
            (
                Inst::LocalAddr(-6),
                false,
                Inst::LoadLocal {
                    off: -6,
                    disp: 8,
                    kind: LoadKind::I64,
                    volatile: false,
                },
            ),
            (
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64,
                },
                true,
                Inst::LoadLocal {
                    off: -2,
                    disp: 8,
                    kind: LoadKind::I64,
                    volatile: false,
                },
            ),
        ] {
            let mut f = fresh(
                alloc::vec![
                    src,
                    Inst::LocalAddr(-2),
                    Inst::Mcpy {
                        dst: 1,
                        src: 0,
                        size: 16,
                        align: 8,
                    },
                    if stored {
                        Inst::StoreLocal {
                            disp: 0,
                            off: -4,
                            value: 0,
                            kind: StoreKind::I64,
                            volatile: false,
                            nsw: false,
                        }
                    } else {
                        Inst::Imm(0)
                    },
                    Inst::LoadLocal {
                        off: -2,
                        disp: 8,
                        kind: LoadKind::I64,
                        volatile: false,
                    },
                ],
                Terminator::Return(Some(4)),
            );
            run_one(&mut f, &[]);
            assert_eq!(format!("{:?}", f.insts[4]), format!("{want:?}"));
        }
    }

    /// Each frame object has its own number, whatever its size: a copy into
    /// the 16-byte object -2 leaves a load of object -1 reading that object.
    #[test]
    fn a_copy_into_one_object_leaves_the_next_one_alone() {
        let load = Inst::LoadLocal {
            off: -1,
            disp: 0,
            kind: LoadKind::I64,
            volatile: false,
        };
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64,
                },
                Inst::LocalAddr(-2),
                Inst::Mcpy {
                    dst: 1,
                    src: 0,
                    size: 16,
                    align: 8,
                },
                load.clone(),
            ],
            Terminator::Return(Some(3)),
        );
        run_one(&mut f, &[]);
        assert_eq!(format!("{:?}", f.insts[3]), format!("{load:?}"));
    }

    /// A call between the slot store and the reload blocks the forward:
    /// not for aliasing (the callee cannot reach the slot) but because
    /// forwarding would keep the value live across the call.
    #[test]
    fn store_local_does_not_forward_across_call() {
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                Inst::StoreLocal {
                    disp: 0,
                    off: -1,
                    value: 0,
                    kind: StoreKind::I64,
                    volatile: false,
                    nsw: false,
                },
                Inst::Call {
                    target_pc: 0,
                    call: CallOperands {
                        args: Vec::new(),
                        fixed_args: 0,
                        callee_variadic: false,
                        fp_return: false,
                        fp_arg_mask: crate::badc_codegen::ir::FpMask::EMPTY,
                        low_word_args: 0,
                        arg_widths: crate::badc_codegen::ir::ArgWidths::default(),
                        callee_conv: crate::badc_codegen::target::CallConv::Target,
                        arg_aggs: Vec::new(),
                        ret_agg: None,
                        ret_slot_local: 0,
                        parts: Vec::new(),
                        pack: false,
                        extra_arg_widths: alloc::vec::Vec::new(),
                        ret_type_tag: None,
                        must_tail: false,
                    }
                    .into()
                },
                Inst::LoadLocal {
                    disp: 0,
                    off: -1,
                    kind: LoadKind::I64,
                    volatile: false,
                },
            ],
            Terminator::Return(Some(3)),
        );
        run_one(&mut f, &[]);
        assert!(
            matches!(f.blocks[0].terminator, Terminator::Return(Some(3))),
            "a reload after a call must stay a reload",
        );
    }

    /// A slot whose address is taken anywhere in the function never
    /// forwards: a store through the pointer could sit between the
    /// slot store and the reload.
    #[test]
    fn address_taken_slot_does_not_forward() {
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                Inst::LocalAddr(-1),
                Inst::StoreLocal {
                    disp: 0,
                    off: -1,
                    value: 0,
                    kind: StoreKind::I64,
                    volatile: false,
                    nsw: false,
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
                    off: -1,
                    kind: LoadKind::I64,
                    volatile: false,
                },
            ],
            Terminator::Return(Some(4)),
        );
        run_one(&mut f, &[]);
        assert!(
            matches!(f.blocks[0].terminator, Terminator::Return(Some(4))),
            "an address-taken slot must not forward",
        );
    }

    /// A volatile slot store pins the slot: neither it nor any access
    /// of the slot forwards (C99 6.7.3p6).
    #[test]
    fn volatile_store_local_does_not_forward() {
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                Inst::StoreLocal {
                    disp: 0,
                    off: -1,
                    value: 0,
                    kind: StoreKind::I64,
                    volatile: true,
                    nsw: false,
                },
                Inst::LoadLocal {
                    disp: 0,
                    off: -1,
                    kind: LoadKind::I64,
                    volatile: false,
                },
            ],
            Terminator::Return(Some(2)),
        );
        run_one(&mut f, &[]);
        assert!(
            matches!(f.blocks[0].terminator, Terminator::Return(Some(2))),
            "a volatile-stored slot must not forward",
        );
    }

    /// A second store to the slot replaces the tracked value: the
    /// reload forwards to the newer store, not the older one.
    #[test]
    fn second_store_local_replaces_entry() {
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                Inst::ParamRef {
                    idx: 1,
                    kind: LoadKind::I64
                },
                Inst::StoreLocal {
                    disp: 0,
                    off: -1,
                    value: 0,
                    kind: StoreKind::I64,
                    volatile: false,
                    nsw: false,
                },
                Inst::StoreLocal {
                    disp: 0,
                    off: -1,
                    value: 1,
                    kind: StoreKind::I64,
                    volatile: false,
                    nsw: false,
                },
                Inst::LoadLocal {
                    disp: 0,
                    off: -1,
                    kind: LoadKind::I64,
                    volatile: false,
                },
            ],
            Terminator::Return(Some(4)),
        );
        run_one(&mut f, &[]);
        assert!(
            matches!(f.blocks[0].terminator, Terminator::Return(Some(1))),
            "the reload should forward to the second store's value",
        );
    }

    /// A signed sub-width slot reload becomes an `Extend` of the
    /// stored value, as for the pointer path.
    #[test]
    fn signed_subwidth_slot_reload_becomes_extend() {
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                Inst::StoreLocal {
                    disp: 0,
                    off: -1,
                    value: 0,
                    kind: StoreKind::I32,
                    volatile: false,
                    nsw: false,
                },
                Inst::LoadLocal {
                    disp: 0,
                    off: -1,
                    kind: LoadKind::I32,
                    volatile: false,
                },
            ],
            Terminator::Return(Some(2)),
        );
        run_one(&mut f, &[]);
        assert!(
            matches!(
                f.insts[2],
                Inst::Extend {
                    value: 0,
                    kind: LoadKind::I32,
                    ..
                }
            ),
            "an I32 slot reload of an I32 store should become Extend(stored, I32)",
        );
    }

    /// A call's aggregate-return slot is written by the call itself, so
    /// it never forwards even without a `LocalAddr`.
    #[test]
    fn call_ret_slot_does_not_forward() {
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                Inst::StoreLocal {
                    disp: 0,
                    off: -2,
                    value: 0,
                    kind: StoreKind::I64,
                    volatile: false,
                    nsw: false,
                },
                Inst::Call {
                    target_pc: 0,
                    call: CallOperands {
                        args: Vec::new(),
                        fixed_args: 0,
                        callee_variadic: false,
                        fp_return: false,
                        fp_arg_mask: crate::badc_codegen::ir::FpMask::EMPTY,
                        low_word_args: 0,
                        arg_widths: crate::badc_codegen::ir::ArgWidths::default(),
                        callee_conv: crate::badc_codegen::target::CallConv::Target,
                        arg_aggs: Vec::new(),
                        ret_agg: Some(0),
                        ret_slot_local: -2,
                        parts: Vec::new(),
                        pack: false,
                        extra_arg_widths: alloc::vec::Vec::new(),
                        ret_type_tag: None,
                        must_tail: false,
                    }
                    .into()
                },
                Inst::LoadLocal {
                    disp: 0,
                    off: -2,
                    kind: LoadKind::I64,
                    volatile: false,
                },
            ],
            Terminator::Return(Some(3)),
        );
        run_one(&mut f, &[]);
        assert!(
            matches!(f.blocks[0].terminator, Terminator::Return(Some(3))),
            "a call result slot must not forward across the call",
        );
    }

    /// Two loads of the same location with no write between: the second
    /// forwards to the first.
    #[test]
    fn load_to_load_forwards_same_kind() {
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64
                },
                Inst::ParamRef {
                    idx: 1,
                    kind: LoadKind::I64
                },
                Inst::Load {
                    addr: 0,
                    disp: 0,
                    kind: LoadKind::I64,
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
                Inst::Binop {
                    op: crate::badc_codegen::ir::BinOp::Add,
                    lhs: 2,
                    rhs: 3
                },
            ],
            Terminator::Return(Some(4)),
        );
        run_one(&mut f, &[]);
        // v3 redirects to v2, so the add reads v2 twice.
        assert!(
            matches!(f.insts[4], Inst::Binop { lhs: 2, rhs: 2, .. }),
            "the second identical load should forward to the first",
        );
    }

    fn param(idx: u8) -> Inst {
        Inst::ParamRef {
            idx: idx.into(),
            kind: LoadKind::I64,
        }
    }

    fn load_indexed(base: u32, index: u32, scale: u8, kind: LoadKind) -> Inst {
        Inst::LoadIndexed {
            base,
            index,
            index_ext: IndexExt::None,
            scale,
            disp: 0,
            kind,
            abs_base: false,
        }
    }

    fn store_indexed(base: u32, index: u32, scale: u8, value: u32, kind: StoreKind) -> Inst {
        Inst::StoreIndexed {
            base,
            index,
            index_ext: IndexExt::None,
            scale,
            disp: 0,
            value,
            kind,
            abs_base: false,
        }
    }

    /// v0 = base, v1 = index, v2 = a second index / pointer / value;
    /// v3 = `first`, then `between`, then a final `LoadIndexed` of
    /// `(v0, v1, scale 1, kind)`, which the function returns. Yields the
    /// value returned and the final load's instruction after the pass.
    fn indexed_reload(first: Inst, between: Vec<Inst>, kind: LoadKind) -> (u32, Inst) {
        let mut insts = alloc::vec![param(0), param(1), param(2), first];
        insts.extend(between);
        let last = insts.len() as u32;
        insts.push(load_indexed(0, 1, 1, kind));
        let mut f = fresh(insts, Terminator::Return(Some(last)));
        run_one(&mut f, &[]);
        let Terminator::Return(Some(v)) = f.blocks[0].terminator else {
            unreachable!()
        };
        (v, f.insts[last as usize].clone())
    }

    #[test]
    fn indexed_load_to_load_forwards_on_the_same_key() {
        let (v, _) = indexed_reload(
            load_indexed(0, 1, 1, LoadKind::U8),
            Vec::new(),
            LoadKind::U8,
        );
        assert_eq!(
            v, 3,
            "a second load of (base, index, scale, kind) reuses the first"
        );
    }

    /// A different index value, scale, base or width is another key.
    #[test]
    fn indexed_load_with_another_key_reads_memory() {
        for first in [
            load_indexed(0, 2, 1, LoadKind::U8),
            load_indexed(2, 1, 1, LoadKind::U8),
            load_indexed(0, 1, 1, LoadKind::U16),
            load_indexed(0, 1, 4, LoadKind::U32),
        ] {
            let (v, last) = indexed_reload(first.clone(), Vec::new(), LoadKind::U8);
            assert_eq!(v, 4, "{first:?} must not satisfy the load");
            assert!(matches!(last, Inst::LoadIndexed { .. }));
        }
    }

    #[test]
    fn indexed_store_forwards_by_width_and_signedness() {
        let (v, last) = indexed_reload(
            store_indexed(0, 1, 1, 2, StoreKind::I8),
            Vec::new(),
            LoadKind::I8,
        );
        assert_eq!(v, 4);
        assert!(
            matches!(
                last,
                Inst::Extend {
                    value: 2,
                    kind: LoadKind::I8,
                    ..
                }
            ),
            "a signed reload sign-extends the stored value: {last:?}"
        );
        let (v, last) = indexed_reload(
            store_indexed(0, 1, 1, 2, StoreKind::I8),
            Vec::new(),
            LoadKind::U8,
        );
        assert_eq!(v, 4);
        assert!(
            matches!(
                last,
                Inst::BinopI {
                    op: crate::badc_codegen::ir::BinOp::And,
                    lhs: 2,
                    rhs_imm: 0xff
                }
            ),
            "an unsigned sub-width reload masks the stored value: {last:?}"
        );
    }

    /// Every instruction that can write the element between the two
    /// accesses sends the second one to memory. `v2` may equal `v1` at run
    /// time, so a store through another index value is such a write.
    #[test]
    fn indexed_forward_stops_at_every_possible_write() {
        let asm = alloc::boxed::Box::new(crate::badc_codegen::ir::AsmBlock {
            template: Vec::new(),
            operands: Vec::new(),
            clobber_regs: 0,
            clobber_fp_regs: 0,
            clobber_memory: true,
            basic: false,
            volatile: true,
        });
        let plain_store = |volatile| Inst::Store {
            addr: 2,
            disp: 0,
            value: 2,
            kind: StoreKind::I8,
            volatile,
            align: 0,
            pc_rel: false,
        };
        let barriers: Vec<Inst> = alloc::vec![
            store_indexed(0, 2, 1, 2, StoreKind::I8),
            store_indexed(2, 1, 1, 2, StoreKind::I8),
            plain_store(false),
            plain_store(true),
            Inst::Mcpy {
                dst: 2,
                src: 0,
                size: 16,
                align: 1,
            },
            Inst::Mzero {
                dst: 2,
                size: 16,
                align: 1,
            },
            Inst::CallExt {
                binding_idx: 0,
                call: CallOperands {
                    args: Vec::new(),
                    fp_arg_mask: crate::badc_codegen::ir::FpMask::EMPTY,
                    low_word_args: 0,
                    arg_widths: crate::badc_codegen::ir::ArgWidths::default(),
                    fp_return: false,
                    arg_aggs: Vec::new(),
                    ret_agg: None,
                    ret_slot_local: 0,
                    ..Default::default()
                }
                .into()
            },
            Inst::InlineAsm {
                asm,
                args: Vec::new(),
            },
        ];
        for barrier in barriers {
            for first in [
                load_indexed(0, 1, 1, LoadKind::I8),
                store_indexed(0, 1, 1, 2, StoreKind::I8),
            ] {
                let (v, last) =
                    indexed_reload(first.clone(), alloc::vec![barrier.clone()], LoadKind::I8);
                assert_eq!(v, 5, "{first:?} forwarded across {barrier:?}");
                assert!(
                    matches!(last, Inst::LoadIndexed { .. }),
                    "{first:?} forwarded across {barrier:?}: {last:?}"
                );
            }
        }
        // A frame store reaches the element only where a `LocalAddr` of its
        // slot is read.
        let slot_store = Inst::StoreLocal {
            disp: 0,
            off: 8,
            value: 2,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        };
        let addressed = alloc::vec![
            Inst::LocalAddr(8),
            Inst::StoreLocal {
                disp: 0,
                off: 8,
                value: 4,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
        ];
        for (between, reaches) in [(alloc::vec![slot_store], false), (addressed, true)] {
            for first in [
                load_indexed(0, 1, 1, LoadKind::I8),
                store_indexed(0, 1, 1, 2, StoreKind::I8),
            ] {
                // A forward redirects the read or rewrites the load in place.
                let load = 4 + between.len() as u32;
                let (v, last) = indexed_reload(first.clone(), between.clone(), LoadKind::I8);
                let read = v == load && matches!(last, Inst::LoadIndexed { .. });
                assert_eq!(read, reaches, "{first:?} across {between:?}: {last:?}");
            }
        }
    }

    /// A volatile load reads only: the entries around it stay valid.
    #[test]
    fn indexed_forward_passes_a_volatile_load() {
        let volatile_load = Inst::Load {
            addr: 2,
            disp: 0,
            kind: LoadKind::I8,
            volatile: true,
            align: 0,
            pc_rel: false,
        };
        let (v, _) = indexed_reload(
            load_indexed(0, 1, 1, LoadKind::I8),
            alloc::vec![volatile_load],
            LoadKind::I8,
        );
        assert_eq!(v, 3);
    }

    /// An indexed store can write the location a pointer entry names.
    #[test]
    fn indexed_store_drops_pointer_entries() {
        let mut f = fresh(
            alloc::vec![
                param(0),
                param(1),
                Inst::Load {
                    addr: 0,
                    disp: 0,
                    kind: LoadKind::I8,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
                store_indexed(1, 0, 1, 1, StoreKind::I8),
                Inst::Load {
                    addr: 0,
                    disp: 0,
                    kind: LoadKind::I8,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
            ],
            Terminator::Return(Some(4)),
        );
        run_one(&mut f, &[]);
        assert!(matches!(
            f.blocks[0].terminator,
            Terminator::Return(Some(4))
        ));
    }

    use crate::badc_codegen::ir::{BinOp, ValueId};

    fn load_of(addr: ValueId) -> Inst {
        Inst::Load {
            addr,
            disp: 0,
            kind: LoadKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        }
    }

    /// `insts` over two blocks split at `split`, the first jumping to the
    /// second, which returns `ret`.
    fn two_blocks(insts: Vec<Inst>, split: u32, ret: ValueId) -> FunctionSsa {
        let n = insts.len() as u32;
        let mut f = fresh(insts, Terminator::Return(Some(ret)));
        let block = |r: core::ops::Range<u32>, terminator| crate::badc_codegen::ir::Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: r,
            terminator,
        };
        f.blocks = alloc::vec![
            block(0..split, Terminator::Jmp(1)),
            block(split..n, Terminator::Return(Some(ret))),
        ]
        .into();
        f
    }

    /// A block its one predecessor alone reaches reuses a load that block
    /// made.
    #[test]
    fn a_load_forwards_into_a_block_one_predecessor_reaches() {
        let param = Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64,
        };
        let add = Inst::Binop {
            op: BinOp::Add,
            lhs: 1,
            rhs: 2,
        };
        let mut f = two_blocks(alloc::vec![param, load_of(0), load_of(0), add], 2, 3);
        run_one(&mut f, &[]);
        assert!(
            matches!(f.insts[3], Inst::Binop { lhs: 1, rhs: 1, .. }),
            "{:?}",
            f.insts[3]
        );
    }

    /// A store of the value the location holds -- read from it, or stored
    /// to it, with nothing between that may write it -- goes, and a use of
    /// the store's id reads the value. A store through another base between
    /// keeps it, as does a store of another value.
    #[test]
    fn a_store_of_the_value_the_location_holds_goes() {
        let gone = |insts: Vec<Inst>, store: usize| {
            let n = insts.len() as ValueId;
            let mut f = fresh(insts, Terminator::Return(Some(n - 1)));
            run_one(&mut f, &[]);
            matches!(f.insts[store], Inst::Imm(_))
        };
        let other = Inst::Store {
            addr: 1,
            disp: 0,
            value: 2,
            kind: StoreKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        };
        let reloaded = alloc::vec![param(0), param(1), load_of(0), store_at(2, StoreKind::I64)];
        assert!(gone(reloaded.clone(), 3));
        let mut narrow = reloaded.clone();
        narrow[2] = load_at(LoadKind::U16);
        narrow[3] = store_at(2, StoreKind::I16);
        assert!(gone(narrow, 3));
        let restored = alloc::vec![
            param(0),
            param(1),
            store_at(1, StoreKind::I32),
            load_at(LoadKind::I8),
            store_at(1, StoreKind::I32),
        ];
        assert!(gone(restored, 4));
        let mut between = reloaded.clone();
        between.insert(3, other);
        assert!(!gone(between, 4));
        let mut another = reloaded;
        another[3] = store_at(1, StoreKind::I64);
        assert!(!gone(another, 3));
    }

    /// The distance a forward is bounded by runs along the path: a block
    /// laid out in the arena after unrelated instructions, as a spliced body
    /// is, continues the count of its one predecessor. Here block 2 follows
    /// block 0 directly while block 1's chain sits between them.
    #[test]
    fn the_forward_distance_runs_along_the_path_not_the_arena() {
        let mut insts = alloc::vec![param(0), load_of(0)];
        insts.extend(live_filler(2));
        let chain = insts.len() as ValueId - 1;
        let reload = insts.len() as ValueId;
        insts.extend([
            load_of(0),
            Inst::Binop {
                op: BinOp::Add,
                lhs: 1,
                rhs: reload,
            },
        ]);
        let n = insts.len() as u32;
        let mut f = fresh(insts, Terminator::Return(Some(n - 1)));
        let block = |r: core::ops::Range<u32>, terminator| crate::badc_codegen::ir::Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: r,
            terminator,
        };
        f.blocks = alloc::vec![
            block(
                0..2,
                Terminator::Bnz {
                    cond: 1,
                    target: 2,
                    fall_through: 1,
                }
            ),
            block(2..reload, Terminator::Return(Some(chain))),
            block(reload..n, Terminator::Return(Some(n - 1))),
        ]
        .into();
        run_one(&mut f, &[]);
        assert!(
            matches!(f.insts[n as usize - 1], Inst::Binop { lhs: 1, rhs: 1, .. }),
            "{:?}",
            f.insts[n as usize - 1]
        );
    }

    /// An entry too far to serve gives way to the next load of its
    /// location, which the load after it then reuses.
    #[test]
    fn a_load_stands_in_for_an_entry_too_far_to_serve() {
        let param = Inst::ParamRef {
            idx: 0,
            kind: LoadKind::I64,
        };
        let mut insts = alloc::vec![param, load_of(0)];
        insts.extend(live_filler(2));
        let near = insts.len() as ValueId;
        insts.extend([load_of(0), load_of(0)]);
        insts.push(Inst::Binop {
            op: BinOp::Sub,
            lhs: near,
            rhs: near + 1,
        });
        let ret = near + 2;
        let mut f = two_blocks(insts, 2, ret);
        run_one(&mut f, &[]);
        assert!(
            matches!(f.insts[ret as usize], Inst::Binop { lhs, rhs, .. } if lhs == near && rhs == near),
            "{:?}",
            f.insts[ret as usize]
        );
    }

    /// Arithmetic from the parameter `v0`, starting at value `start`, that
    /// the emit performs past the forward bound: each step reads the one
    /// before it.
    fn live_filler(start: ValueId) -> Vec<Inst> {
        (0..super::MAX_FORWARD_DISTANCE + 2)
            .map(|k| Inst::BinopI {
                op: BinOp::Add,
                lhs: if k == 0 { 0 } else { start + k - 1 },
                rhs_imm: 1,
            })
            .collect()
    }

    #[test]
    fn a_long_store_forward_needs_register_headroom() {
        for (params, gprs, forward) in [(2u8, 14, true), (2, 4, false), (10, 14, false)] {
            let mut insts: Vec<_> = (0..params).map(param).collect();
            insts.push(store_at(1, StoreKind::I64));
            insts.extend(live_filler(insts.len() as ValueId));
            let reload = insts.len() as ValueId;
            insts.push(load_of(0));
            insts.push(Inst::Binop {
                op: BinOp::Xor,
                lhs: reload - 1,
                rhs: reload,
            });
            // The remaining parameters are live through the entire chain.
            for rhs in 2..u32::from(params) {
                insts.push(Inst::Binop {
                    op: BinOp::Xor,
                    lhs: insts.len() as ValueId - 1,
                    rhs,
                });
            }
            let ret = insts.len() as ValueId - 1;
            let mut f = fresh(insts, Terminator::Return(Some(ret)));
            super::run_one_with(&mut f, &[], &super::CallSummaries::empty(), gprs);
            let Inst::Binop { rhs, .. } = f.insts[reload as usize + 1] else {
                panic!()
            };
            assert_eq!(rhs, if forward { 1 } else { reload });
        }
    }

    #[test]
    fn indexed_forward_is_bounded_by_distance() {
        let filler = live_filler(4);
        let (v, _) = indexed_reload(load_indexed(0, 1, 1, LoadKind::I8), filler, LoadKind::I8);
        assert_ne!(v, 3, "a reuse past the bound reloads");
    }

    /// A double stored from a floating register and read back as a 64-bit
    /// integer, or the reverse, is the bit-for-bit cast of the stored
    /// value, and an 8-byte store of that cast stores its operand.
    #[test]
    fn a_load_of_the_other_register_file_moves_the_bits() {
        for (param, stored, loaded, cast) in [
            (
                LoadKind::F64,
                StoreKind::F64,
                LoadKind::I64,
                FpCastKind::FpBits,
            ),
            (
                LoadKind::I64,
                StoreKind::I64,
                LoadKind::F64,
                FpCastKind::BitsFp,
            ),
        ] {
            let store = |off, value, kind| Inst::StoreLocal {
                off,
                disp: 0,
                value,
                kind,
                volatile: false,
                nsw: false,
            };
            let restored = if stored == StoreKind::F64 {
                StoreKind::I64
            } else {
                StoreKind::F64
            };
            let mut f = fresh(
                alloc::vec![
                    Inst::ParamRef {
                        idx: 0,
                        kind: param
                    },
                    store(-2, 0, stored),
                    Inst::LoadLocal {
                        off: -2,
                        disp: 0,
                        kind: loaded,
                        volatile: false,
                    },
                    store(-3, 2, restored),
                ],
                Terminator::Return(Some(2)),
            );
            run_one(&mut f, &[]);
            assert!(
                matches!(f.insts[2], Inst::FpCast { kind, value: 0 } if kind == cast),
                "{cast:?}: {:?}",
                f.insts[2]
            );
            assert!(
                matches!(f.insts[3], Inst::StoreLocal { value: 0, kind, .. } if kind == stored),
                "{cast:?}: {:?}",
                f.insts[3]
            );
        }
    }

    /// An integer store of a double held in an FP register writes the
    /// double's bits: an 8-byte reload of either kind reads them, and a
    /// narrower one reads memory.
    #[test]
    fn an_integer_store_of_a_double_is_the_double() {
        for (stored, loaded, want) in [
            (StoreKind::I64, LoadKind::I64, Some(FpCastKind::FpBits)),
            (StoreKind::I64, LoadKind::F64, None),
            (StoreKind::I32, LoadKind::I32, None),
        ] {
            let mut f = fresh(
                alloc::vec![
                    Inst::ParamRef {
                        idx: 0,
                        kind: LoadKind::F64
                    },
                    Inst::StoreLocal {
                        off: -2,
                        disp: 0,
                        value: 0,
                        kind: stored,
                        volatile: false,
                        nsw: false,
                    },
                    Inst::LoadLocal {
                        off: -2,
                        disp: 0,
                        kind: loaded,
                        volatile: false,
                    },
                ],
                Terminator::Return(Some(2)),
            );
            run_one(&mut f, &[]);
            let ret = match f.blocks[0].terminator {
                Terminator::Return(Some(r)) => r,
                _ => unreachable!(),
            };
            match want {
                Some(cast) => assert!(
                    ret == 2
                        && matches!(f.insts[2], Inst::FpCast { kind, value: 0 } if kind == cast),
                    "{stored:?} -> {loaded:?}: {:?}",
                    f.insts[2]
                ),
                None if stored == StoreKind::I32 => assert!(
                    ret == 2 && matches!(f.insts[2], Inst::LoadLocal { .. }),
                    "{stored:?} -> {loaded:?}: {:?}",
                    f.insts[2]
                ),
                None => assert_eq!(ret, 0, "{stored:?} -> {loaded:?} reuses the double"),
            }
        }
    }

    /// A reload rewritten to the cast or the extension of the stored value
    /// serves the next reload of its kind.
    #[test]
    fn a_rewritten_reload_serves_the_next_one() {
        for (param, stored, loaded) in [
            (LoadKind::F64, StoreKind::F64, LoadKind::I64),
            (LoadKind::I64, StoreKind::I32, LoadKind::I32),
        ] {
            let load = Inst::LoadLocal {
                off: -2,
                disp: 0,
                kind: loaded,
                volatile: false,
            };
            let mut f = fresh(
                alloc::vec![
                    Inst::ParamRef {
                        idx: 0,
                        kind: param
                    },
                    Inst::StoreLocal {
                        off: -2,
                        disp: 0,
                        value: 0,
                        kind: stored,
                        volatile: false,
                        nsw: false,
                    },
                    load.clone(),
                    load,
                ],
                Terminator::Return(Some(3)),
            );
            run_one(&mut f, &[]);
            assert!(
                matches!(
                    f.insts[2],
                    Inst::FpCast { value: 0, .. } | Inst::Extend { value: 0, .. }
                ),
                "{loaded:?}: {:?}",
                f.insts[2]
            );
            assert!(
                matches!(f.blocks[0].terminator, Terminator::Return(Some(2))),
                "{loaded:?}: {:?}",
                f.blocks[0].terminator
            );
        }
    }

    #[test]
    fn non_volatile_seg_load_forwards_and_volatile_does_not() {
        use crate::badc_codegen::ir::AsmSeg;
        let make = |volatile: bool| {
            let mut f = fresh(
                alloc::vec![
                    Inst::ParamRef {
                        idx: 0,
                        kind: LoadKind::I64,
                    },
                    Inst::SegLoad {
                        addr: 0,
                        kind: LoadKind::I64,
                        volatile,
                        seg: AsmSeg::Gs,
                        pc_rel: false,
                    },
                    Inst::SegLoad {
                        addr: 0,
                        kind: LoadKind::I64,
                        volatile,
                        seg: AsmSeg::Gs,
                        pc_rel: false,
                    },
                    Inst::Binop {
                        op: BinOp::Add,
                        lhs: 1,
                        rhs: 2,
                    },
                ],
                Terminator::Return(Some(3)),
            );
            run_one(&mut f, &[]);
            f
        };
        let f_nv = make(false);
        assert!(
            matches!(
                f_nv.insts[3],
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: 1,
                    rhs: 1
                }
            ),
            "non-volatile SegLoad should forward: {:?}",
            f_nv.insts[3]
        );
        let f_vol = make(true);
        assert!(
            matches!(
                f_vol.insts[3],
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: 1,
                    rhs: 2
                }
            ),
            "volatile SegLoad must not forward: {:?}",
            f_vol.insts[3]
        );
    }
}
