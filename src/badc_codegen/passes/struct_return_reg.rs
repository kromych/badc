//! Promotion of a single-store address-taken slot to its stored value.
//!
//! A one-word struct return is materialized into a caller frame slot: the
//! callee's result write lands in the slot, and the caller reads it back
//! with a `disp == 0` load or copies the whole slot elsewhere with an
//! `Mcpy`. When the slot's address is taken only by those reads and the
//! slot is written by a single full-width store, the slot is redundant:
//! the stored register value is what every read produces.
//!
//! ```text
//!   Store { addr=LocalAddr(S), disp=0, value=w, kind }   # the only write
//!   ...
//!   v = Load { addr=LocalAddr(S), disp=0, kind }          # -> uses of v become w
//!   Mcpy { dst=d, src=LocalAddr(S), size }                # -> Store { addr=d, value=w }
//! ```
//!
//! After inlining a one-word-struct-returning helper this collapses the
//! store + copy/reload the return slot would otherwise keep in memory,
//! handing the value to the caller in a register instead.
//!
//! Soundness rests on three conditions checked per slot:
//!   - the slot's address escapes nowhere (every `LocalAddr(S)` use is one
//!     of the recognized reads or the single store), so no other access
//!     can read or write it;
//!   - exactly one store writes it, at `disp 0`, covering the slot's full
//!     width, so one register value is the slot's entire contents;
//!   - the store and every read sit in one block with the store first, so
//!     the store dominates the reads and the value is available at each.
//! A slot failing any condition is left in memory.
//!
//! A second, piece-level form (`promote_pieces_once`) covers the
//! multi-word struct return the inliner materializes as per-field stores
//! into the call's return slot: a linear walk of the block tracks each
//! slot's disjoint (offset, width) piece values, forwards a load a piece
//! covers exactly, and propagates pieces across a whole-slot `Mcpy` into
//! another tracked slot (`S r = f(...)` copies the return slot into r's
//! slot, then reads r's fields). The same escape / one-block /
//! `LoadLocal` disciplines apply, extended to the constant displacements
//! built off a slot address. Between blocks the pieces every reachable
//! predecessor agrees on -- same offset, width and value id -- carry
//! forward, iterated to a fixed point, so a field read past an
//! intervening call and branch still forwards. A block's entry state holds
//! only the slots a read may reach from it, and a block is scanned again
//! only when a predecessor's exit state changed. A compiler-allocated slot
//! left with no unforwarded read has its writes dropped; the outer fixed
//! point then drains the copy chain one link per round.

use crate::badc_codegen::ir::{
    BinOp, BlockId, FunctionSsa, Inst, LoadKind, NO_VALUE, StoreKind, ValueId,
};
use crate::badc_codegen::ssa::mem2reg::{Preds, SuccGraph};
use crate::badc_codegen::ssa::operands::accessed;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

/// How a `disp == 0` load of width `lw` reads back a store of `sk`.
enum LoadForward {
    /// Reuse the stored value unchanged (same width, integer).
    Direct,
    /// Sign-extend the stored value's low bytes.
    Extend(LoadKind),
    /// Not forwardable (unsigned narrow or floating; see store_forward).
    No,
}

fn forward_kind(sk: StoreKind, lk: LoadKind) -> LoadForward {
    let int_store = matches!(
        sk,
        StoreKind::I8 | StoreKind::I16 | StoreKind::I32 | StoreKind::I64
    );
    if !int_store || sk.object_bytes() != 8 {
        // The register-resident value is a full 64-bit store; a narrower
        // store leaves the upper bits of the read undefined relative to
        // the spilled image, so restrict forwarding to the 64-bit case.
        return LoadForward::No;
    }
    match lk {
        LoadKind::I64 => LoadForward::Direct,
        LoadKind::I8 | LoadKind::I16 | LoadKind::I32 => LoadForward::Extend(lk),
        // Unsigned sub-width and floating loads are not forwarded: Extend
        // sign-extends, and the float kinds reinterpret the bits.
        _ => LoadForward::No,
    }
}

/// `strict_align` withholds the promotion when the copy's proven
/// alignment is under the 8-byte store the rewrite would emit: the
/// destination is an arbitrary pointer, so a wider access than the
/// `Mcpy` itself was allowed to use is exactly the widening the flag
/// forbids.
pub(crate) fn run(funcs: &mut [FunctionSsa], strict_align: bool) {
    // A funclet reads and writes the frame while a call runs.
    crate::badc_codegen::ssa::pool::for_each_mut(funcs, |func| {
        if func.has_seh() {
            return;
        }
        run_one(func, strict_align);
    });
}

/// Per-slot accumulation while scanning a block.
struct SlotUse {
    store_idx: u32,
    word: ValueId,
    kind: StoreKind,
    loads: Vec<(u32, LoadKind)>,
    mcpys: Vec<(u32, ValueId)>, // (inst idx, dst)
    /// Compound-literal template copies and zero fills into the slot that
    /// precede the full-width store and so are dead. A compound literal
    /// `(S){.f = v}` emits one before the field store.
    templates: Vec<u32>,
    disqualified: bool,
}

impl SlotUse {
    fn empty() -> Self {
        SlotUse {
            store_idx: 0,
            word: NO_VALUE,
            kind: StoreKind::I64,
            loads: Vec::new(),
            mcpys: Vec::new(),
            templates: Vec::new(),
            disqualified: false,
        }
    }
}

fn run_one(func: &mut FunctionSsa, strict_align: bool) {
    if !func.insts.iter().any(|i| matches!(i, Inst::LocalAddr(_))) {
        return;
    }
    // A copy out of one slot can leave a second slot in the single-store
    // shape (`S r = f();` copies the return slot into r's slot, then reads
    // r). Re-run until stable so a forwarding chain fully collapses; both
    // passes are monotone (each round only removes accesses) so the
    // instruction count bounds the iterations. The one-word pass runs
    // first each round so it keeps every slot it fully handles.
    let mut rounds = func.insts.len() + 1;
    while rounds > 0 && (promote_once(func, strict_align) || promote_pieces_once(func)) {
        rounds -= 1;
    }
}

/// The frame slot and the byte offset in it that a value is the address of,
/// by value.
struct Addrs(Vec<Option<(i64, i64)>>);

impl Addrs {
    fn get(&self, v: ValueId) -> Option<(i64, i64)> {
        *self.0.get(v as usize)?
    }

    fn is_empty(&self) -> bool {
        self.0.iter().all(Option::is_none)
    }

    /// Those of slots that `keep` admits.
    fn retain(&mut self, keep: impl Fn(i64) -> bool) {
        for addr in &mut self.0 {
            *addr = addr.filter(|&(slot, _)| keep(slot));
        }
    }
}

/// Escape-and-visibility context shared by both promotion forms.
struct SlotCtx {
    /// Every value naming a frame-slot byte. With `derived` set this also
    /// holds the constant `add` / `sub` displacements built off a slot
    /// address, which the piece form resolves into an access displacement.
    addrs: Addrs,
    /// Slots accessed outside the `LocalAddr` forms modeled here:
    /// `LoadLocal` / `StoreLocal`, a call's aggregate-return result temp
    /// (written by the call itself), and the indirect-result slot.
    opaque: BTreeSet<i64>,
}

fn slot_ctx(func: &FunctionSsa, derived: bool) -> SlotCtx {
    let mut addrs = Addrs(alloc::vec![None; func.insts.len()]);
    for (i, inst) in func.insts.iter().enumerate() {
        match inst {
            Inst::LocalAddr(s) => addrs.0[i] = Some((*s, 0)),
            // Operand ids precede their use, so one forward walk resolves
            // a chain of constant displacements off a slot address.
            Inst::BinopI { op, lhs, rhs_imm } if derived => {
                let step = match op {
                    BinOp::Add => Some(*rhs_imm),
                    BinOp::Sub => rhs_imm.checked_neg(),
                    _ => None,
                };
                if let (Some(step), Some((s, off))) = (step, addrs.get(*lhs))
                    && let Some(off) = off.checked_add(step)
                {
                    addrs.0[i] = Some((s, off));
                }
            }
            _ => {}
        }
    }
    let far = |v: &ValueId, disp: i32, width: i64| {
        let (slot, off) = addrs.get(*v)?;
        accessed(off, disp.into(), width).is_none().then_some(slot)
    };
    let mut opaque: BTreeSet<i64> = BTreeSet::new();
    for inst in &func.insts {
        match inst {
            Inst::LoadLocal { off, .. } | Inst::StoreLocal { off, .. } => {
                opaque.insert(*off);
            }
            Inst::Call { call: cop, .. }
            | Inst::CallIndirect { call: cop, .. }
            | Inst::CallExt { call: cop, .. }
                if cop.ret_slot_local != 0 =>
            {
                opaque.insert(cop.ret_slot_local);
            }
            Inst::Load {
                addr, disp, kind, ..
            } => opaque.extend(far(addr, *disp, kind.bytes().into())),
            Inst::Store {
                addr, disp, kind, ..
            } => opaque.extend(far(addr, *disp, kind.object_bytes().into())),
            Inst::Mzero { dst, size, .. } => opaque.extend(far(dst, 0, *size)),
            Inst::Mcpy { dst, src, size, .. } => {
                opaque.extend([dst, src].into_iter().filter_map(|v| far(v, 0, *size)));
            }
            _ => {}
        }
    }
    if func.indirect_result_slot != 0 {
        opaque.insert(func.indirect_result_slot);
    }
    SlotCtx { addrs, opaque }
}

/// Slots whose address is referenced as an operand in more than one
/// block. The one-word form neutralizes its store function-wide, so a
/// read anywhere else would see the slot after the store is gone.
fn multi_block_slots(func: &FunctionSsa, addrs: &Addrs) -> BTreeSet<i64> {
    let mut slot_block: BTreeMap<i64, u32> = BTreeMap::new();
    let mut multi_block: BTreeSet<i64> = BTreeSet::new();
    for (b, block) in func.blocks.iter().enumerate() {
        let b = b as u32;
        let mut note = |v: ValueId| {
            if let Some((s, _)) = addrs.get(v)
                && *slot_block.entry(s).or_insert(b) != b
            {
                multi_block.insert(s);
            }
        };
        for idx in block.inst_range.clone() {
            if let Some(inst) = func.insts.get(idx as usize) {
                inst.for_each_operand(&mut note);
            }
        }
        block.terminator.operand().into_iter().for_each(note);
    }
    multi_block
}

fn promote_once(func: &mut FunctionSsa, strict_align: bool) -> bool {
    let n = func.insts.len();
    if n == 0 {
        return false;
    }
    let SlotCtx {
        addrs: la_slot,
        opaque: local_accessed,
    } = slot_ctx(func, false);
    if la_slot.is_empty() {
        return false;
    }
    let multi_block = multi_block_slots(func, &la_slot);

    let mut redirect: Vec<Option<ValueId>> = alloc::vec![None; n];
    let mut rewrites: Vec<(usize, Inst)> = Vec::new();
    let mut any = false;

    for block in &func.blocks {
        // Per-block slot bookkeeping: the store and all reads must share
        // one block, so a slot's state never crosses a block boundary.
        let mut slots: BTreeMap<i64, SlotUse> = BTreeMap::new();
        let mark_disq = |slots: &mut BTreeMap<i64, SlotUse>, s: i64| {
            slots.entry(s).or_insert_with(SlotUse::empty).disqualified = true;
        };
        for idx in block.inst_range.clone() {
            let i = idx as usize;
            if i >= func.insts.len() {
                break;
            }
            match &func.insts[i] {
                Inst::Store {
                    addr,
                    disp,
                    value,
                    kind,
                    volatile,
                    align,
                    ..
                } => {
                    if let Some((s, _)) = la_slot.get(*addr) {
                        // A write into a tracked slot. Promotable only as a
                        // single full-width non-volatile store at offset 0;
                        // any other store shape disqualifies the slot.
                        let full =
                            *disp == 0 && kind.object_bytes() == 8 && !*volatile && *align == 0;
                        let u = slots.entry(s).or_insert_with(SlotUse::empty);
                        if !u.disqualified && u.store_idx == 0 && full {
                            u.store_idx = idx;
                            u.word = *value;
                            u.kind = *kind;
                        } else {
                            u.disqualified = true;
                        }
                    }
                    // The stored value being a slot address is an escape.
                    if let Some((s, _)) = la_slot.get(*value) {
                        mark_disq(&mut slots, s);
                    }
                }
                Inst::Load {
                    addr,
                    disp,
                    kind,
                    volatile,
                    align,
                    ..
                } => {
                    if let Some((s, _)) = la_slot.get(*addr) {
                        if *disp == 0 && !*volatile && *align == 0 {
                            slots
                                .entry(s)
                                .or_insert_with(SlotUse::empty)
                                .loads
                                .push((idx, *kind));
                        } else {
                            mark_disq(&mut slots, s);
                        }
                    }
                }
                Inst::Mcpy {
                    dst,
                    src,
                    size,
                    align,
                } => {
                    // A whole-slot copy out of the slot is a read.
                    if let Some((s, _)) = la_slot.get(*src) {
                        if *size == 8 && !(strict_align && *align < 8) {
                            slots
                                .entry(s)
                                .or_insert_with(SlotUse::empty)
                                .mcpys
                                .push((idx, *dst));
                        } else {
                            mark_disq(&mut slots, s);
                        }
                    }
                    // A copy INTO the slot is a write. A full-size copy from
                    // a data-segment template (the compound-literal zero
                    // init) before the full-width store is dead; any other
                    // copy carries data the single store does not, so it
                    // disqualifies the slot.
                    if let Some((s, _)) = la_slot.get(*dst) {
                        let template = *size == 8
                            && matches!(func.insts.get(*src as usize), Some(Inst::ImmData(_)));
                        let u = slots.entry(s).or_insert_with(SlotUse::empty);
                        if template && u.store_idx == 0 && !u.disqualified {
                            u.templates.push(idx);
                        } else {
                            u.disqualified = true;
                        }
                    }
                }
                Inst::Mzero { dst, size, .. } => {
                    if let Some((s, _)) = la_slot.get(*dst) {
                        let u = slots.entry(s).or_insert_with(SlotUse::empty);
                        if *size <= 8 && u.store_idx == 0 && !u.disqualified {
                            u.templates.push(idx);
                        } else {
                            u.disqualified = true;
                        }
                    }
                }
                // Any other operand that is a slot address escapes it.
                other => {
                    other.for_each_operand(|v| {
                        if let Some((s, _)) = la_slot.get(v) {
                            mark_disq(&mut slots, s);
                        }
                    });
                }
            }
        }
        // A slot address used by the block terminator escapes it.
        if let Some((s, _)) = block.terminator.operand().and_then(|v| la_slot.get(v)) {
            mark_disq(&mut slots, s);
        }

        for (slot, u) in &slots {
            if u.disqualified
                || u.store_idx == 0
                || u.word == NO_VALUE
                || local_accessed.contains(slot)
                || multi_block.contains(slot)
                || (u.loads.is_empty() && u.mcpys.is_empty())
            {
                continue;
            }
            // Every read must follow the store in this block and forward
            // soundly. Validate before mutating so a single bad read leaves
            // the whole slot in memory.
            let mut load_actions: Vec<(u32, LoadForward)> = Vec::new();
            let mut ok = true;
            for &(lidx, lk) in &u.loads {
                if lidx <= u.store_idx || lk.bytes() > 8 {
                    ok = false;
                    break;
                }
                match forward_kind(u.kind, lk) {
                    LoadForward::No => {
                        ok = false;
                        break;
                    }
                    fwd => load_actions.push((lidx, fwd)),
                }
            }
            if !ok {
                continue;
            }
            for &(midx, _) in &u.mcpys {
                if midx <= u.store_idx {
                    ok = false;
                    break;
                }
            }
            if !ok {
                continue;
            }
            // Every template copy must precede the store so the store fully
            // overwrites it (guaranteed by construction -- templates are
            // only recorded before the store -- but checked for safety).
            if u.templates.iter().any(|&t| t >= u.store_idx) {
                continue;
            }
            // Commit. Loads forward to the stored word (directly or through
            // a sign-extend); whole-slot copies become a register store of
            // the word; the dead template copies and the now-dead store and
            // slot addresses drop out via the emit's is_dead_pure skip.
            for &t in &u.templates {
                rewrites.push((t as usize, Inst::Imm(0)));
            }
            for (lidx, fwd) in load_actions {
                match fwd {
                    LoadForward::Direct => {
                        redirect[lidx as usize] = Some(u.word);
                    }
                    LoadForward::Extend(lk) => {
                        rewrites.push((
                            lidx as usize,
                            Inst::Extend {
                                value: u.word,
                                kind: lk,
                                nsw: false,
                            },
                        ));
                    }
                    LoadForward::No => unreachable!("validated above"),
                }
            }
            for &(midx, dst) in &u.mcpys {
                rewrites.push((
                    midx as usize,
                    Inst::Store {
                        addr: dst,
                        disp: 0,
                        value: u.word,
                        kind: u.kind,
                        volatile: false,
                        align: 0,
                        pc_rel: false,
                    },
                ));
                // A reference to the copy's result reads the stored value.
                redirect[midx as usize] = Some(u.word);
            }
            // Neutralize the store; a reference to its propagated value
            // reads the stored word.
            rewrites.push((u.store_idx as usize, Inst::Imm(0)));
            redirect[u.store_idx as usize] = Some(u.word);
            any = true;
        }
    }

    for (idx, inst) in rewrites {
        func.insts[idx] = inst;
    }
    if !any {
        return false;
    }
    apply_redirect(func, &redirect);
    true
}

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

/// Rewrite every operand and terminator through `redirect`.
/// Reports whether any reference actually moved.
fn apply_redirect(func: &mut FunctionSsa, redirect: &[Option<ValueId>]) -> bool {
    func.map_operands(|v| resolve(redirect, v))
}

/// A byte range of a slot whose contents are known.
#[derive(Clone, Copy, PartialEq)]
struct Piece {
    width: i64,
    value: PieceValue,
}

/// What a piece holds: the value an integer store wrote, or zero bytes.
#[derive(Clone, Copy, PartialEq)]
enum PieceValue {
    Stored(ValueId),
    Zero,
}

/// What a load reads when a piece covers it exactly.
enum PieceFwd {
    /// Reuse the stored value unchanged (a full 64-bit integer piece).
    Direct(ValueId),
    /// Renormalize the stored value to the load's width and signedness.
    Rewrite(Inst),
}

/// Byte offset -> the piece starting there, per slot. Disjoint by
/// construction: a write clears every range it covers before recording
/// its own.
type PieceMap = BTreeMap<i64, BTreeMap<i64, Piece>>;

/// What the scan found for one slot, accumulated across blocks.
#[derive(Default)]
struct PieceAcc {
    /// (load inst, replacement) per covered load.
    fwds: Vec<(u32, PieceFwd)>,
    /// (write inst, the value its id stands for, `NO_VALUE` for a fill).
    writes: Vec<(u32, ValueId)>,
    /// A read the scan could not forward, so the writes must stay.
    live_read: bool,
}

/// Forget `[lo, hi)`: a stored value it reaches is lost whole, zero bytes outside it stay.
fn clear_range(m: &mut BTreeMap<i64, Piece>, lo: i64, hi: i64) {
    let hit: Vec<(i64, Piece)> = m
        .range(..hi)
        .filter(|&(&off, p)| off + p.width > lo)
        .map(|(&off, p)| (off, *p))
        .collect();
    for (off, p) in hit {
        m.remove(&off);
        if p.value == PieceValue::Zero {
            if off < lo {
                m.insert(
                    off,
                    Piece {
                        width: lo - off,
                        ..p
                    },
                );
            }
            if off + p.width > hi {
                m.insert(
                    hi,
                    Piece {
                        width: off + p.width - hi,
                        ..p
                    },
                );
            }
        }
    }
}

/// The value a `kind` load `at` bytes into `p` produces: a stored piece it
/// covers exactly, or zero from a fill containing it. An FP load reads
/// another register class, so it never forwards.
fn piece_fwd(p: &Piece, at: i64, kind: LoadKind) -> Option<PieceFwd> {
    let w = i64::from(kind.bytes());
    if matches!(
        kind,
        LoadKind::F32
            | LoadKind::F64
            | LoadKind::F80
            | LoadKind::F128
            | LoadKind::V128
            | LoadKind::V256
            | LoadKind::V512
    ) {
        return None;
    }
    let value = match p.value {
        PieceValue::Zero if at + w <= p.width => return Some(PieceFwd::Rewrite(Inst::Imm(0))),
        PieceValue::Stored(v) if at == 0 && p.width == w => v,
        _ => return None,
    };
    Some(match kind {
        LoadKind::I8 | LoadKind::I16 | LoadKind::I32 => PieceFwd::Rewrite(Inst::Extend {
            value,
            kind,
            nsw: false,
        }),
        // `Inst::Extend` sign-extends; an unsigned width reads back as
        // the stored value masked to its bytes.
        LoadKind::U8 | LoadKind::U16 | LoadKind::U32 => PieceFwd::Rewrite(Inst::BinopI {
            op: BinOp::And,
            lhs: value,
            rhs_imm: (1i64 << (w * 8)) - 1,
        }),
        _ => PieceFwd::Direct(value),
    })
}

/// Slots whose address reaches a use outside the modeled access forms,
/// or that carry a volatile access, anywhere in the function. Another
/// pointer may then alias the slot, so neither its contents nor its
/// writes are known.
fn escaped_slots(func: &FunctionSsa, addrs: &Addrs) -> BTreeSet<i64> {
    let mut escaped: BTreeSet<i64> = BTreeSet::new();
    for block in func.blocks.iter() {
        for idx in block.inst_range.clone() {
            let Some(inst) = func.insts.get(idx as usize) else {
                break;
            };
            // A slot address is not itself an access; its own uses decide.
            if addrs.get(idx).is_some() {
                continue;
            }
            match inst {
                Inst::Load {
                    addr, volatile: v, ..
                } => {
                    if let Some((s, _)) = addrs.get(*addr)
                        && *v
                    {
                        escaped.insert(s);
                    }
                }
                Inst::Store {
                    addr,
                    value,
                    volatile: v,
                    ..
                } => {
                    if let Some((s, _)) = addrs.get(*addr)
                        && *v
                    {
                        escaped.insert(s);
                    }
                    // A stored slot address outlives the instruction.
                    if let Some((s, _)) = addrs.get(*value) {
                        escaped.insert(s);
                    }
                }
                Inst::Mcpy { dst, src, .. } => {
                    // A copy within one slot is outside the model.
                    if let (Some((d, _)), Some((s, _))) = (addrs.get(*dst), addrs.get(*src))
                        && d == s
                    {
                        escaped.insert(s);
                    }
                }
                Inst::Mzero { .. } => {}
                other => other.for_each_operand(|v| {
                    if let Some((s, _)) = addrs.get(v) {
                        escaped.insert(s);
                    }
                }),
            }
        }
        if let Some((s, _)) = block.terminator.operand().and_then(|v| addrs.get(v)) {
            escaped.insert(s);
        }
    }
    escaped
}

/// A slot, and the byte in it where an access starts.
type At = (i64, i64);

/// An access to a tracked slot.
enum Access {
    Store {
        to: At,
        value: ValueId,
        kind: StoreKind,
    },
    Load {
        from: At,
        kind: LoadKind,
    },
    Zero {
        to: At,
        size: i64,
    },
    /// Its ends as far as they are tracked, and the value it stands for.
    Copy {
        to: Option<At>,
        from: Option<At>,
        size: i64,
        dst: ValueId,
    },
}

/// The accesses to the tracked slots, each with its instruction, block by
/// block.
struct Accesses {
    all: Vec<(u32, Access)>,
    of_block: Vec<core::ops::Range<usize>>,
}

impl Accesses {
    fn of_function(func: &FunctionSsa, tracked: &Addrs) -> Self {
        let mut all = Vec::new();
        let mut of_block = Vec::with_capacity(func.blocks.len());
        let at = |v: &ValueId, disp: i32| {
            let (slot, off) = tracked.get(*v)?;
            Some((slot, off + i64::from(disp)))
        };
        for block in &func.blocks {
            let start = all.len();
            for idx in block.inst_range.clone() {
                let Some(inst) = func.insts.get(idx as usize) else {
                    break;
                };
                let access = match *inst {
                    Inst::Store {
                        ref addr,
                        disp,
                        value,
                        kind,
                        ..
                    } => at(addr, disp).map(|to| Access::Store { to, value, kind }),
                    Inst::Load {
                        ref addr,
                        disp,
                        kind,
                        ..
                    } => at(addr, disp).map(|from| Access::Load { from, kind }),
                    Inst::Mzero { ref dst, size, .. } => {
                        at(dst, 0).map(|to| Access::Zero { to, size })
                    }
                    Inst::Mcpy {
                        dst, ref src, size, ..
                    } => {
                        let (to, from) = (at(&dst, 0), at(src, 0));
                        (to.is_some() || from.is_some()).then_some(Access::Copy {
                            to,
                            from,
                            size,
                            dst,
                        })
                    }
                    _ => None,
                };
                all.extend(access.map(|access| (idx, access)));
            }
            of_block.push(start..all.len());
        }
        Self { all, of_block }
    }

    fn of(&self, b: BlockId) -> &[(u32, Access)] {
        &self.all[self.of_block[b as usize].clone()]
    }

    fn has_writes(&self) -> bool {
        let is_write = |access: &Access| match access {
            Access::Load { .. } => false,
            Access::Copy { to, .. } => to.is_some(),
            Access::Store { .. } | Access::Zero { .. } => true,
        };
        self.all.iter().any(|(_, access)| is_write(access))
    }
}

/// Linear walk of the accesses of one block, tracking each slot's known
/// pieces from the `pieces` state at block entry. With `acc` given, the walk
/// also records the covered loads, the writes, and the reads it could
/// not forward.
fn scan_block(
    accesses: &[(u32, Access)],
    pieces: &mut PieceMap,
    mut acc: Option<&mut BTreeMap<i64, PieceAcc>>,
) {
    for &(idx, ref access) in accesses {
        match *access {
            Access::Store {
                to: (s, at),
                value,
                kind,
            } => {
                let w = i64::from(kind.object_bytes());
                let m = pieces.entry(s).or_default();
                clear_range(m, at, at + w);
                // An FP store leaves the range unknown: its value
                // sits in the other register class.
                if matches!(
                    kind,
                    StoreKind::I8 | StoreKind::I16 | StoreKind::I32 | StoreKind::I64
                ) {
                    let value = PieceValue::Stored(value);
                    m.insert(at, Piece { width: w, value });
                }
                if let Some(acc) = acc.as_deref_mut() {
                    acc.entry(s).or_default().writes.push((idx, value));
                }
            }
            Access::Load {
                from: (s, at),
                kind,
            } => {
                if let Some(acc) = acc.as_deref_mut() {
                    let fwd = pieces
                        .get(&s)
                        .and_then(|m| m.range(..=at).next_back())
                        .and_then(|(&o, p)| piece_fwd(p, at - o, kind));
                    let a = acc.entry(s).or_default();
                    match fwd {
                        Some(f) => a.fwds.push((idx, f)),
                        None => a.live_read = true,
                    }
                }
            }
            Access::Zero { to: (s, at), size } => {
                let m = pieces.entry(s).or_default();
                clear_range(m, at, at + size);
                if size > 0 {
                    let value = PieceValue::Zero;
                    m.insert(at, Piece { width: size, value });
                }
                if let Some(acc) = acc.as_deref_mut() {
                    acc.entry(s).or_default().writes.push((idx, NO_VALUE));
                }
            }
            Access::Copy {
                to,
                from,
                size,
                dst,
            } => {
                // A copy between two tracked slots carries the source's
                // covered pieces to the destination; bytes the source
                // does not track become unknown there.
                let known = to.and(from).and_then(|(s, at)| Some((pieces.get(&s)?, at)));
                let moved: Vec<(i64, Piece)> = known.map_or_else(Vec::new, |(m, at)| {
                    (m.iter())
                        .filter(|&(&o, p)| o >= at && o + p.width <= at + size)
                        .map(|(&o, p)| (o - at, *p))
                        .collect()
                });
                if let Some((s, at)) = to {
                    let m = pieces.entry(s).or_default();
                    clear_range(m, at, at + size);
                    m.extend(moved.into_iter().map(|(o, p)| (at + o, p)));
                }
                if let Some(acc) = acc.as_deref_mut() {
                    if let Some((s, _)) = from {
                        acc.entry(s).or_default().live_read = true;
                    }
                    if let Some((s, _)) = to {
                        acc.entry(s).or_default().writes.push((idx, dst));
                    }
                }
            }
        }
    }
}

/// Block-entry state of the slots in `live`: the pieces every reachable
/// predecessor's exit agrees on, value id included. A predecessor with no
/// state yet is skipped -- availability is a must-property, so the
/// iteration starts optimistic and shrinks to its fixed point.
///
/// A piece surviving the meet was stored on every path into the block,
/// so its single defining instruction lies on every path from the entry
/// and therefore dominates the block: the value is available at the
/// reads this seeds.
fn meet(preds: &[BlockId], exit: &[Option<PieceMap>], live: &[i64]) -> PieceMap {
    if live.is_empty() {
        return PieceMap::new();
    }
    let mut known = preds.iter().filter_map(|&p| exit[p as usize].as_ref());
    let Some(first) = known.next() else {
        return PieceMap::new();
    };
    let mut cur: PieceMap = (first.iter())
        .filter(|(s, m)| !m.is_empty() && live.binary_search(s).is_ok())
        .map(|(&s, m)| (s, m.clone()))
        .collect();
    for other in known {
        cur.retain(|s, m| {
            let Some(om) = other.get(s) else {
                return false;
            };
            m.retain(|off, p| om.get(off) == Some(p));
            !m.is_empty()
        });
    }
    cur
}

/// Adds `[lo, hi)` to the disjoint ranges `set`, keyed by start, and
/// returns the bytes it adds.
fn add_range(set: &mut BTreeMap<i64, i64>, mut lo: i64, mut hi: i64) -> i64 {
    let mut had = 0;
    if let Some((&a, &b)) = set.range(..=lo).next_back()
        && b >= lo
    {
        (lo, hi) = (a, hi.max(b));
        had += b - a;
        set.remove(&a);
    }
    while let Some((&a, &b)) = set.range(lo..=hi).next() {
        hi = hi.max(b);
        had += b - a;
        set.remove(&a);
    }
    set.insert(lo, hi);
    hi - lo - had
}

/// Per block, the tracked slots whose entry pieces a read may see,
/// ascending. A read -- a load, or the source of a copy -- is reachable
/// from the block's entry on a path where no block first writes every
/// byte the function writes the slot at, and a write of the slot precedes
/// the block in reverse postorder: with none before it, the path from the
/// entry in the depth-first tree passes no write, so the block holds none
/// of the slot's pieces in any round. Each slot is followed back from its
/// readers once, so the cost is the size of the sets.
fn live_slots(accesses: &Accesses, preds: &Preds, rpo: &[BlockId]) -> Vec<Vec<i64>> {
    let nb = accesses.of_block.len();
    let mut order = alloc::vec![u32::MAX; nb];
    for (i, &b) in rpo.iter().enumerate() {
        order[b as usize] = i as u32;
    }
    // (slot, first byte, end, whether it reads), a copy's read first.
    let ranges = |access: &Access| -> [Option<(i64, i64, i64, bool)>; 2] {
        let read = |(s, at): At| (s, at, at, true);
        let write = |(s, at): At, size: i64| (s, at, at + size, false);
        match *access {
            Access::Store { to, kind, .. } => {
                [Some(write(to, i64::from(kind.object_bytes()))), None]
            }
            Access::Load { from, .. } => [Some(read(from)), None],
            Access::Zero { to, size } => [Some(write(to, size)), None],
            Access::Copy { to, from, size, .. } => [from.map(read), to.map(|to| write(to, size))],
        }
    };
    let in_blocks = || {
        (accesses.of_block.iter().enumerate()).flat_map(|(b, of_block)| {
            let all = accesses.all[of_block.clone()].iter();
            all.flat_map(move |(_, access)| {
                ranges(access).into_iter().flatten().map(move |r| (b, r))
            })
        })
    };
    // Per slot, the bytes written anywhere, which hold every piece, and
    // the earliest writing block in reverse postorder.
    let mut extent: BTreeMap<i64, (BTreeMap<i64, i64>, i64, u32)> = BTreeMap::new();
    for (b, (s, lo, hi, read)) in in_blocks() {
        if !read {
            let (set, bytes, first) = extent.entry(s).or_insert((BTreeMap::new(), 0, u32::MAX));
            *bytes += add_range(set, lo, hi);
            *first = (*first).min(order[b]);
        }
    }
    // Per slot, the blocks that read it before writing all of it, and the
    // blocks that write all of it first.
    let mut ends: BTreeMap<i64, (Vec<BlockId>, Vec<BlockId>)> = BTreeMap::new();
    let mut written: BTreeMap<i64, (BTreeMap<i64, i64>, i64)> = BTreeMap::new();
    let mut decided: BTreeSet<i64> = BTreeSet::new();
    let mut last = usize::MAX;
    for (b, (s, lo, hi, read)) in in_blocks() {
        if b != last {
            (last, written, decided) = (b, BTreeMap::new(), BTreeSet::new());
        }
        let Some(&(_, all, _)) = extent.get(&s) else {
            continue;
        };
        if !decided.insert(s) {
            continue;
        }
        if read {
            ends.entry(s).or_default().0.push(b as BlockId);
            continue;
        }
        let (set, bytes) = written.entry(s).or_default();
        *bytes += add_range(set, lo, hi);
        if *bytes == all {
            ends.entry(s).or_default().1.push(b as BlockId);
        } else {
            decided.remove(&s);
        }
    }
    let mut live: Vec<Vec<i64>> = alloc::vec![Vec::new(); nb];
    let (mut seen, mut kill) = (alloc::vec![usize::MAX; nb], alloc::vec![usize::MAX; nb]);
    for (k, (s, (mut work, kills))) in ends.into_iter().enumerate() {
        let first = extent[&s].2;
        kills.iter().for_each(|&b| kill[b as usize] = k);
        let open = |b: BlockId, seen: &mut [usize]| {
            let b = b as usize;
            order[b] != u32::MAX && order[b] > first && core::mem::replace(&mut seen[b], k) != k
        };
        work.retain(|&b| open(b, &mut seen));
        while let Some(b) = work.pop() {
            live[b as usize].push(s);
            for &p in &preds[b as usize] {
                if kill[p as usize] != k && open(p, &mut seen) {
                    work.push(p);
                }
            }
        }
    }
    live
}

/// Rounds the availability iteration may take before the pass gives up
/// and falls back to per-block state only. Each round can only remove
/// pieces, so convergence is bounded by the store count; the cap is a
/// backstop on compile time for a very large control-flow graph.
const MAX_AVAIL_ROUNDS: usize = 8;

fn promote_pieces_once(func: &mut FunctionSsa) -> bool {
    let n = func.insts.len();
    if n == 0 {
        return false;
    }
    let SlotCtx {
        addrs: mut tracked,
        opaque,
    } = slot_ctx(func, true);
    if tracked.is_empty() {
        return false;
    }
    let escaped = escaped_slots(func, &tracked);
    tracked.retain(|slot| !escaped.contains(&slot) && !opaque.contains(&slot));
    // Without a write nothing is there for a read, and nothing to drop.
    let accesses = Accesses::of_function(func, &tracked);
    if !accesses.has_writes() {
        return false;
    }
    let nb = func.blocks.len();
    let graph = SuccGraph::current(func);
    let preds = graph.preds();
    let rpo: Vec<BlockId> = graph.postorder().into_iter().rev().collect();
    let live = live_slots(&accesses, &preds, &rpo);
    // Per-block exit state, iterated to its fixed point. `None` is the
    // optimistic start (and the final state of an unreachable block,
    // which contributes nothing to a meet since control never comes
    // from there). A block whose predecessors' exits are as it last read
    // them would compute the same exit, so only a `stale` one is scanned.
    let mut exit: Vec<Option<PieceMap>> = alloc::vec![None; nb];
    let mut stale = alloc::vec![true; nb];
    // Where no block reads a piece of another, none needs their exits.
    let mut settled = live.iter().all(Vec::is_empty);
    let rounds = if settled { 0 } else { MAX_AVAIL_ROUNDS };
    for _ in 0..rounds {
        let mut changed = false;
        for &b in &rpo {
            if !core::mem::take(&mut stale[b as usize]) {
                continue;
            }
            let mut pieces = meet(&preds[b as usize], &exit, &live[b as usize]);
            scan_block(accesses.of(b), &mut pieces, None);
            if exit[b as usize].as_ref() != Some(&pieces) {
                exit[b as usize] = Some(pieces);
                changed = true;
                for &s in graph.of(b) {
                    stale[s as usize] = true;
                }
            }
        }
        if !changed {
            settled = true;
            break;
        }
    }
    if !settled {
        // Not a fixed point: an unsettled state may claim a piece a later
        // round would drop, so keep nothing across block boundaries.
        exit.iter_mut().for_each(|e| *e = Some(BTreeMap::new()));
    }

    let mut acc: BTreeMap<i64, PieceAcc> = BTreeMap::new();
    for b in (0..nb).filter(|&b| !accesses.of_block[b].is_empty()) {
        let mut pieces = meet(&preds[b], &exit, &live[b]);
        scan_block(accesses.of(b as BlockId), &mut pieces, Some(&mut acc));
    }

    let mut redirect: Vec<Option<ValueId>> = alloc::vec![None; n];
    let mut rewrites: Vec<(usize, Inst)> = Vec::new();
    for (slot, u) in acc {
        for (lidx, f) in u.fwds {
            match f {
                PieceFwd::Direct(w) => redirect[lidx as usize] = Some(w),
                PieceFwd::Rewrite(inst) => rewrites.push((lidx as usize, inst)),
            }
        }
        // A compiler-allocated local whose every read forwarded is
        // unobservable: its writes drop out. A parameter cell keeps them
        // -- the prologue spill initializing it is not in the IR, so
        // "every write seen" does not hold there.
        if slot < 0 && !u.live_read {
            for (widx, rv) in u.writes {
                rewrites.push((widx as usize, Inst::Imm(0)));
                if rv != NO_VALUE {
                    redirect[widx as usize] = Some(rv);
                }
            }
        }
    }

    let mut any = !rewrites.is_empty();
    for (idx, inst) in rewrites {
        func.insts[idx] = inst;
    }
    if redirect.iter().any(Option::is_some) {
        any |= apply_redirect(func, &redirect);
    }
    any
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_adds_the_bytes_no_earlier_range_holds() {
        let mut set = BTreeMap::new();
        assert_eq!(add_range(&mut set, 8, 16), 8);
        assert_eq!(add_range(&mut set, 0, 4), 4);
        assert_eq!(add_range(&mut set, 12, 20), 4);
        assert_eq!(add_range(&mut set, 4, 8), 4);
        assert_eq!(add_range(&mut set, 2, 18), 0);
        assert_eq!(set.into_iter().collect::<Vec<_>>(), [(0, 20)]);
        let mut set = BTreeMap::new();
        for (lo, hi) in [(0, 8), (16, 24), (32, 40)] {
            add_range(&mut set, lo, hi);
        }
        assert_eq!(add_range(&mut set, 4, 36), 16);
        assert_eq!(set.into_iter().collect::<Vec<_>>(), [(0, 40)]);
    }
}
