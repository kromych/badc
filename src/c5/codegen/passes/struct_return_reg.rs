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
//! intervening call and branch still forwards. A compiler-allocated slot
//! left with no unforwarded read has its writes dropped; the outer fixed
//! point then drains the copy chain one link per round.

use crate::c5::ir::{BinOp, FunctionSsa, Inst, LoadKind, NO_VALUE, StoreKind, ValueId};
use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::vec::Vec;
use hashbrown::{HashMap, HashSet};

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
    for func in funcs.iter_mut().filter(|f| !f.has_seh()) {
        run_one(func, strict_align);
    }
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
    let preds = crate::c5::codegen::ssa::mem2reg::predecessors(func);
    let rpo: Vec<crate::c5::ir::BlockId> = crate::c5::codegen::ssa::mem2reg::postorder(func)
        .into_iter()
        .rev()
        .collect();
    let mut rounds = func.insts.len() + 1;
    while rounds > 0
        && (promote_once(func, strict_align) || promote_pieces_once(func, &preds, &rpo))
    {
        rounds -= 1;
    }
}

/// Escape-and-visibility context shared by both promotion forms.
struct SlotCtx {
    /// Dense table indexed by `ValueId`: every value naming a frame-slot
    /// byte -> `(slot, byte offset)`. With `derived` set this also holds
    /// the constant `add` / `sub` displacements built off a slot address.
    addrs: Vec<Option<(i64, i64)>>,
    has_addrs: bool,
    /// Slots accessed outside the `LocalAddr` forms modeled here:
    /// `LoadLocal` / `StoreLocal`, a call's aggregate-return result temp
    /// (written by the call itself), and the indirect-result slot.
    opaque: HashSet<i64>,
}

impl SlotCtx {
    #[inline]
    fn get_addr(&self, v: ValueId) -> Option<(i64, i64)> {
        self.addrs.get(v as usize).copied().flatten()
    }
}

fn slot_ctx(func: &FunctionSsa, derived: bool) -> SlotCtx {
    let mut addrs: Vec<Option<(i64, i64)>> = alloc::vec![None; func.insts.len()];
    let mut has_addrs = false;
    for (i, inst) in func.insts.iter().enumerate() {
        match inst {
            Inst::LocalAddr(s) => {
                addrs[i] = Some((*s, 0));
                has_addrs = true;
            }
            // Operand ids precede their use, so one forward walk resolves
            // a chain of constant displacements off a slot address.
            Inst::BinopI { op, lhs, rhs_imm } if derived => {
                let step = match op {
                    BinOp::Add => Some(*rhs_imm),
                    BinOp::Sub => rhs_imm.checked_neg(),
                    _ => None,
                };
                if let (Some(step), Some((s, off))) =
                    (step, addrs.get(*lhs as usize).copied().flatten())
                    && let Some(off) = off.checked_add(step)
                {
                    addrs[i] = Some((s, off));
                    has_addrs = true;
                }
            }
            _ => {}
        }
    }
    let mut opaque: HashSet<i64> = HashSet::new();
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
            _ => {}
        }
    }
    if func.indirect_result_slot != 0 {
        opaque.insert(func.indirect_result_slot);
    }
    SlotCtx {
        addrs,
        has_addrs,
        opaque,
    }
}

/// Slots whose address is referenced as an operand in more than one
/// block. The one-word form neutralizes its store function-wide, so a
/// read anywhere else would see the slot after the store is gone.
fn multi_block_slots(func: &FunctionSsa, addrs: &[Option<(i64, i64)>]) -> HashSet<i64> {
    let mut slot_block: HashMap<i64, u32> = HashMap::new();
    let mut multi_block: HashSet<i64> = HashSet::new();
    for (b, block) in func.blocks.iter().enumerate() {
        let b = b as u32;
        let mut record = |v: ValueId| {
            if let Some((s, _)) = addrs.get(v as usize).copied().flatten() {
                match slot_block.get(&s) {
                    Some(&bb) if bb != b => {
                        multi_block.insert(s);
                    }
                    None => {
                        slot_block.insert(s, b);
                    }
                    _ => {}
                }
            }
        };
        for idx in block.inst_range.clone() {
            if let Some(inst) = func.insts.get(idx as usize) {
                inst.for_each_operand(&mut record);
            }
        }
        if let Some(v) = block.terminator.operand() {
            record(v);
        }
    }
    multi_block
}

fn promote_once(func: &mut FunctionSsa, strict_align: bool) -> bool {
    let n = func.insts.len();
    if n == 0 {
        return false;
    }
    let ctx = slot_ctx(func, false);
    if !ctx.has_addrs {
        return false;
    }
    let multi_block = multi_block_slots(func, &ctx.addrs);
    let local_accessed = &ctx.opaque;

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
                    if let Some((s, _)) = ctx.get_addr(*addr) {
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
                    if let Some((s, _)) = ctx.get_addr(*value) {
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
                    if let Some((s, _)) = ctx.get_addr(*addr) {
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
                    if let Some((s, _)) = ctx.get_addr(*src) {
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
                    if let Some((s, _)) = ctx.get_addr(*dst) {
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
                    if let Some((s, _)) = ctx.get_addr(*dst) {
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
                        if let Some((s, _)) = ctx.get_addr(v) {
                            mark_disq(&mut slots, s);
                        }
                    });
                }
            }
        }
        // A slot address used by the block terminator escapes it.
        if let Some((s, _)) = block.terminator.operand().and_then(|v| ctx.get_addr(v)) {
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
/// its own. Shared via `Rc` so untouched slots and pass-through blocks
/// propagate in O(1) without deep-cloning the map.
type SlotPieces = Rc<BTreeMap<i64, Piece>>;
type PieceMap = BTreeMap<i64, SlotPieces>;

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
fn escaped_slots(func: &FunctionSsa, addrs: &[Option<(i64, i64)>]) -> HashSet<i64> {
    let mut escaped: HashSet<i64> = HashSet::new();
    let get = |v: ValueId| addrs.get(v as usize).copied().flatten();
    for block in func.blocks.iter() {
        for idx in block.inst_range.clone() {
            let Some(inst) = func.insts.get(idx as usize) else {
                break;
            };
            // A slot address is not itself an access; its own uses decide.
            if get(idx).is_some() {
                continue;
            }
            match inst {
                Inst::Load {
                    addr, volatile: v, ..
                } => {
                    if let Some((s, _)) = get(*addr)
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
                    if let Some((s, _)) = get(*addr)
                        && *v
                    {
                        escaped.insert(s);
                    }
                    // A stored slot address outlives the instruction.
                    if let Some((s, _)) = get(*value) {
                        escaped.insert(s);
                    }
                }
                Inst::Mcpy { dst, src, .. } => {
                    // A copy within one slot is outside the model.
                    if let (Some((d, _)), Some((s, _))) = (get(*dst), get(*src))
                        && d == s
                    {
                        escaped.insert(s);
                    }
                }
                Inst::Mzero { .. } => {}
                other => other.for_each_operand(|v| {
                    if let Some((s, _)) = get(v) {
                        escaped.insert(s);
                    }
                }),
            }
        }
        if let Some((s, _)) = block.terminator.operand().and_then(get) {
            escaped.insert(s);
        }
    }
    escaped
}

/// Linear walk of one block, tracking each tracked slot's known pieces
/// from the `pieces` state at block entry. With `acc` given, the walk
/// also records the covered loads, the writes, and the reads it could
/// not forward. When `filter_writes` is given (`acc` is `None`), writes
/// to slots outside `filter_writes` are skipped so single-block slots
/// never enter cross-block state.
fn scan_block(
    func: &FunctionSsa,
    ctx: &SlotCtx,
    escaped: &HashSet<i64>,
    block: &crate::c5::ir::Block,
    pieces: &mut Rc<PieceMap>,
    filter_writes: Option<&HashSet<i64>>,
    mut acc: Option<&mut BTreeMap<i64, PieceAcc>>,
) {
    let tracked = |v: &ValueId| -> Option<(i64, i64)> {
        ctx.get_addr(*v)
            .filter(|(s, _)| !escaped.contains(s) && !ctx.opaque.contains(s))
    };
    let track_write = |s: i64| -> bool { filter_writes.is_none_or(|fw| fw.contains(&s)) };
    for idx in block.inst_range.clone() {
        let Some(inst) = func.insts.get(idx as usize) else {
            break;
        };
        match inst {
            Inst::Store {
                addr,
                disp,
                value,
                kind,
                ..
            } => {
                if let Some((s, off)) = tracked(addr) {
                    if track_write(s) {
                        let at = off + *disp as i64;
                        let w = kind.object_bytes();
                        let m = Rc::make_mut(Rc::make_mut(pieces).entry(s).or_default());
                        clear_range(m, at, at + w as i64);
                        // An FP store leaves the range unknown: its value
                        // sits in the other register class.
                        if matches!(
                            kind,
                            StoreKind::I8 | StoreKind::I16 | StoreKind::I32 | StoreKind::I64
                        ) {
                            m.insert(
                                at,
                                Piece {
                                    width: i64::from(w),
                                    value: PieceValue::Stored(*value),
                                },
                            );
                        }
                    }
                    if let Some(acc) = acc.as_deref_mut() {
                        acc.entry(s).or_default().writes.push((idx, *value));
                    }
                }
            }
            Inst::Load {
                addr, disp, kind, ..
            } => {
                if let Some((s, off)) = tracked(addr)
                    && let Some(acc) = acc.as_deref_mut()
                {
                    let at = off + *disp as i64;
                    let fwd = pieces
                        .get(&s)
                        .and_then(|m| m.range(..=at).next_back())
                        .and_then(|(&o, p)| piece_fwd(p, at - o, *kind));
                    let a = acc.entry(s).or_default();
                    match fwd {
                        Some(f) => a.fwds.push((idx, f)),
                        None => a.live_read = true,
                    }
                }
            }
            Inst::Mzero { dst, size, .. } => {
                if let Some((ds, doff)) = tracked(dst) {
                    if track_write(ds) {
                        let m = Rc::make_mut(Rc::make_mut(pieces).entry(ds).or_default());
                        clear_range(m, doff, doff + *size);
                        if *size > 0 {
                            m.insert(
                                doff,
                                Piece {
                                    width: *size,
                                    value: PieceValue::Zero,
                                },
                            );
                        }
                    }
                    if let Some(acc) = acc.as_deref_mut() {
                        acc.entry(ds).or_default().writes.push((idx, NO_VALUE));
                    }
                }
            }
            Inst::Mcpy { dst, src, size, .. } => match (tracked(dst), tracked(src)) {
                // A copy between two tracked slots carries the source's
                // covered pieces to the destination; bytes the source
                // does not track become unknown there.
                (Some((ds, doff)), Some((ss, soff))) => {
                    if track_write(ds) {
                        let moved: Vec<(i64, Piece)> = pieces
                            .get(&ss)
                            .map(|m| {
                                m.iter()
                                    .filter(|&(&o, p)| o >= soff && o + p.width <= soff + *size)
                                    .map(|(&o, p)| (doff + (o - soff), *p))
                                    .collect()
                            })
                            .unwrap_or_default();
                        let m = Rc::make_mut(Rc::make_mut(pieces).entry(ds).or_default());
                        clear_range(m, doff, doff + *size);
                        m.extend(moved);
                    }
                    if let Some(acc) = acc.as_deref_mut() {
                        acc.entry(ss).or_default().live_read = true;
                        acc.entry(ds).or_default().writes.push((idx, *dst));
                    }
                }
                (Some((ds, doff)), None) => {
                    if track_write(ds) {
                        let m = Rc::make_mut(Rc::make_mut(pieces).entry(ds).or_default());
                        clear_range(m, doff, doff + *size);
                    }
                    if let Some(acc) = acc.as_deref_mut() {
                        acc.entry(ds).or_default().writes.push((idx, *dst));
                    }
                }
                (None, Some((ss, _))) => {
                    if let Some(acc) = acc.as_deref_mut() {
                        acc.entry(ss).or_default().live_read = true;
                    }
                }
                (None, None) => {}
            },
            _ => {}
        }
    }
}

/// Block-entry state: the pieces every reachable predecessor's exit
/// agrees on, value id included. A predecessor with no state yet is
/// skipped -- availability is a must-property, so the iteration starts
/// optimistic and shrinks to its fixed point.
///
/// A piece surviving the meet was stored on every path into the block,
/// so its single defining instruction lies on every path from the entry
/// and therefore dominates the block: the value is available at the
/// reads this seeds.
fn meet(
    preds: &[crate::c5::ir::BlockId],
    exit: &[Option<Rc<PieceMap>>],
    empty: &Rc<PieceMap>,
) -> Rc<PieceMap> {
    let mut first: Option<&Rc<PieceMap>> = None;
    let mut owned: Option<PieceMap> = None;
    for &p in preds {
        let Some(other) = exit[p as usize].as_ref() else {
            continue;
        };
        if let Some(cur) = owned.as_mut() {
            cur.retain(|s, _| other.contains_key(s));
            for (s, m) in cur.iter_mut() {
                let om = &other[s];
                if Rc::ptr_eq(m, om) {
                    continue;
                }
                Rc::make_mut(m).retain(|off, p| om.get(off).is_some_and(|q| q == p));
            }
            cur.retain(|_, m| !m.is_empty());
            if cur.is_empty() {
                return Rc::clone(empty);
            }
        } else if let Some(prev) = first {
            if Rc::ptr_eq(prev, other) {
                continue;
            }
            let mut cur = (**prev).clone();
            cur.retain(|s, _| other.contains_key(s));
            for (s, m) in cur.iter_mut() {
                let om = &other[s];
                if Rc::ptr_eq(m, om) {
                    continue;
                }
                Rc::make_mut(m).retain(|off, p| om.get(off).is_some_and(|q| q == p));
            }
            cur.retain(|_, m| !m.is_empty());
            if cur.is_empty() {
                return Rc::clone(empty);
            }
            owned = Some(cur);
        } else {
            first = Some(other);
        }
    }
    if let Some(cur) = owned {
        Rc::new(cur)
    } else if let Some(prev) = first {
        Rc::clone(prev)
    } else {
        Rc::clone(empty)
    }
}

/// Rounds the availability iteration may take before the pass gives up
/// and falls back to per-block state only. Each round can only remove
/// pieces, so convergence is bounded by the store count; the cap is a
/// backstop on compile time for a very large control-flow graph.
const MAX_AVAIL_ROUNDS: usize = 8;

fn promote_pieces_once(
    func: &mut FunctionSsa,
    preds: &crate::c5::codegen::ssa::mem2reg::Preds,
    rpo: &[crate::c5::ir::BlockId],
) -> bool {
    let n = func.insts.len();
    if n == 0 {
        return false;
    }
    let ctx = slot_ctx(func, true);
    if !ctx.has_addrs {
        return false;
    }
    let escaped = escaped_slots(func, &ctx.addrs);
    let nb = func.blocks.len();
    // Only slots referenced across multiple blocks (or when block 0 has
    // a back-edge) and actually read can ever contribute a piece through
    // `meet`; single-block slots that only flow into a `Mcpy` source are
    // tracked intra-block and stripped before saving `exit[b]`.
    let mut read_slots: HashSet<i64> = HashSet::new();
    let mut mcpy_src_slots: HashSet<i64> = HashSet::new();
    for inst in &func.insts {
        match inst {
            Inst::Load { addr, .. } => {
                if let Some((s, _)) = ctx.get_addr(*addr)
                    && !escaped.contains(&s)
                    && !ctx.opaque.contains(&s)
                {
                    read_slots.insert(s);
                }
            }
            Inst::Mcpy { src, .. } => {
                if let Some((s, _)) = ctx.get_addr(*src)
                    && !escaped.contains(&s)
                    && !ctx.opaque.contains(&s)
                {
                    read_slots.insert(s);
                    mcpy_src_slots.insert(s);
                }
            }
            _ => {}
        }
    }
    let entry_has_preds = nb > 0 && !preds[0].is_empty();
    let carry_slots: HashSet<i64> = if entry_has_preds {
        read_slots.clone()
    } else {
        let multi = multi_block_slots(func, &ctx.addrs);
        read_slots
            .iter()
            .copied()
            .filter(|s| multi.contains(s))
            .collect()
    };
    let mut track_avail = carry_slots.clone();
    for &s in &mcpy_src_slots {
        track_avail.insert(s);
    }
    let empty_map: Rc<PieceMap> = Rc::new(BTreeMap::new());
    // Per-block exit state, iterated to its fixed point. `None` is the
    // optimistic start (and the final state of an unreachable block,
    // which contributes nothing to a meet since control never comes
    // from there).
    let mut exit: Vec<Option<Rc<PieceMap>>> = alloc::vec![None; nb];
    let mut settled = false;
    if carry_slots.is_empty() {
        settled = true;
        exit.iter_mut()
            .for_each(|e| *e = Some(Rc::clone(&empty_map)));
    } else {
        for _ in 0..MAX_AVAIL_ROUNDS {
            let mut changed = false;
            for &b in rpo {
                let mut pieces = meet(&preds[b as usize], &exit, &empty_map);
                scan_block(
                    func,
                    &ctx,
                    &escaped,
                    &func.blocks[b as usize],
                    &mut pieces,
                    Some(&track_avail),
                    None,
                );
                if pieces.keys().any(|s| !carry_slots.contains(s)) {
                    Rc::make_mut(&mut pieces).retain(|s, _| carry_slots.contains(s));
                }
                if pieces.is_empty() {
                    pieces = Rc::clone(&empty_map);
                }
                let same = exit[b as usize]
                    .as_ref()
                    .is_some_and(|prev| Rc::ptr_eq(prev, &pieces) || prev == &pieces);
                if !same {
                    exit[b as usize] = Some(pieces);
                    changed = true;
                }
            }
            if !changed {
                settled = true;
                break;
            }
        }
    }
    if !settled {
        // Not a fixed point: an unsettled state may claim a piece a later
        // round would drop, so keep nothing across block boundaries.
        exit.iter_mut()
            .for_each(|e| *e = Some(Rc::clone(&empty_map)));
    }

    let mut acc: BTreeMap<i64, PieceAcc> = BTreeMap::new();
    for (block, bp) in func.blocks.iter().zip(preds.iter()) {
        let mut pieces = meet(bp, &exit, &empty_map);
        scan_block(
            func,
            &ctx,
            &escaped,
            block,
            &mut pieces,
            None,
            Some(&mut acc),
        );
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
    any |= apply_redirect(func, &redirect);
    any
}
