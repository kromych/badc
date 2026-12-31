//! A unit's machine-code buffer and the spill store its bytes end with.
//!
//! An instruction whose result is placed in a spill slot computes it into a
//! scratch register and stores it. The scratch still holds the value at the
//! end of the store, so an operand read of that slot by the next instruction
//! can take the register instead of a load. That holds while nothing was
//! emitted after the store, no block starts there, and no branch the storing
//! instruction emitted lands there; the buffer records the store and every
//! branch so the emitters can tell. It also records the frame slots the
//! lowerings borrowed, which the frame then reserves.

use alloc::vec::Vec;

use super::super::listing::{Operand, Text};

/// The register class and width of a spill store, which a reload must match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SpillWidth {
    /// A general-purpose register, all of it.
    Int,
    /// The low 8 bytes of a vector register, holding a scalar.
    Scalar,
    /// A whole vector register of this many bytes.
    Vector(u8),
}

#[derive(Clone, Copy)]
pub(crate) struct SpillStore {
    /// Where the store's bytes end, and their copy.
    end: usize,
    bytes: [u8; 16],
    len: u8,
    base: u8,
    disp: i32,
    reg: u8,
    width: SpillWidth,
}

impl SpillStore {
    const EMPTY: Self = Self {
        end: 0,
        bytes: [0; 16],
        len: 0,
        base: 0,
        disp: 0,
        reg: 0,
        width: SpillWidth::Int,
    };

    fn byte_width(self) -> i32 {
        match self.width {
            SpillWidth::Int | SpillWidth::Scalar => 8,
            SpillWidth::Vector(n) => i32::from(n),
        }
    }
}

/// Snapshot of the trailing consecutive spill stores and register copies in a [`CodeBuf`].
#[derive(Clone, Copy)]
pub(crate) struct StoredSnapshot {
    entries: [SpillStore; 8],
    len: u8,
    at: usize,
    copies: [(u8, u8); 8],
    copies_len: u8,
    copies_at: usize,
}

impl Default for StoredSnapshot {
    fn default() -> Self {
        Self {
            entries: [SpillStore::EMPTY; 8],
            len: 0,
            at: 0,
            copies: [(0, 0); 8],
            copies_len: 0,
            copies_at: 0,
        }
    }
}

/// The scratch registers a site's lowering may write, and for each one that
/// holds a value live across the site, the frame slot `(base, disp)` that
/// keeps the value while the lowering borrows the register.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ScratchPlan {
    pub(crate) regs: [u8; 2],
    pub(crate) keep: [Option<(u8, i32)>; 2],
}

/// A borrowed scratch register and the slot `(base, disp)` keeping its value.
pub(crate) type Borrowed = (u8, (u8, i32));

impl ScratchPlan {
    /// Two registers that hold no value at any site.
    pub(crate) const fn free(regs: [u8; 2]) -> Self {
        Self {
            regs,
            keep: [None; 2],
        }
    }
}

pub struct CodeBuf {
    bytes: Vec<u8>,
    stored: [SpillStore; 8],
    stored_len: u8,
    stored_at: usize,
    /// Trailing consecutive GPR-to-GPR copies `(dst, src)` still live at `copies_at`.
    copies: [(u8, u8); 8],
    copies_len: u8,
    copies_at: usize,
    /// A branch was emitted since the current instruction began.
    branched: bool,
    /// Where the current instruction's bytes begin.
    inst_start: usize,
    /// Behind the last call instruction, where the callee returns, and whether the call's
    /// arguments lie below where the body keeps the stack pointer.
    call_end: (usize, bool),
    /// The keep slots the lowerings took since [`Self::take_kept`], one bit each.
    kept: u32,
    /// The current site's plan; the target's default with none set.
    scratch: Option<ScratchPlan>,
    /// The plan outside the sites, which a site's end restores.
    between: Option<ScratchPlan>,
    /// The borrowed scratch registers whose values the site has stored.
    scratch_kept: [bool; 2],
    /// The site took a scratch register its plan has none for, or borrowed
    /// one after a branch, where the store keeping its value would not run
    /// on every path.
    fault: bool,
    /// The registers ended sites borrowed and did not reload yet: their
    /// values are in the slots until a later site or a flush reloads them.
    pending: [Option<Borrowed>; 2],
    /// The x86-64 function being emitted keeps its control transfers off
    /// 32-byte boundaries.
    pub(crate) windows: BranchWindows,
    /// x86-64: 256-bit code may have run since the last `vzeroupper`, so a
    /// call or return clears the upper halves first.
    pub(crate) upper_dirty: bool,
    /// x86-64: the function being emitted holds 256- or 512-bit values, so
    /// its SSE instructions take their VEX forms. A legacy one merges the
    /// bits above 128 of its destination, which stalls some cores on every
    /// such instruction while 256-bit code has those bits in use.
    pub(crate) vex: bool,
    /// x86-64 scratch allocated while encoding, in addition to the
    /// registers the SSA allocation names. Only tracked under used-gpr.
    pub(crate) emitted_gprs: Option<u32>,
    /// Each instruction's text, when a listing is asked for.
    #[cfg(feature = "listing")]
    listing: Option<alloc::boxed::Box<super::super::listing::Listing>>,
    /// The data and code addresses a lowering set from their encoding, as
    /// `(offset, value, address)`, whose relocations the walker records.
    addresses: Vec<(usize, u32, super::reg_alloc::ArgSet)>,
}

impl Default for CodeBuf {
    fn default() -> Self {
        Self {
            bytes: Vec::new(),
            stored: [SpillStore::EMPTY; 8],
            stored_len: 0,
            stored_at: 0,
            copies: [(0, 0); 8],
            copies_len: 0,
            copies_at: 0,
            branched: false,
            inst_start: 0,
            call_end: (0, false),
            kept: 0,
            scratch: None,
            between: None,
            scratch_kept: [false; 2],
            fault: false,
            pending: [None; 2],
            windows: BranchWindows::default(),
            upper_dirty: false,
            vex: false,
            emitted_gprs: None,
            #[cfg(feature = "listing")]
            listing: None,
            addresses: Vec::new(),
        }
    }
}

/// x86-64 branch groups padded so that none crosses or ends on a 32-byte
/// boundary, which a core with the update for Intel erratum SKX102 decodes
/// on every pass through: a jump, or the flag-setting instruction a
/// conditional jump fuses with through the jump, everywhere under
/// `-mbranches-within-32B-boundaries` and under `-O` in the blocks that run
/// repeatedly; a call or a return in those blocks under either. The cost
/// falls where a transfer repeats, and most calls and returns elsewhere run
/// once. Function entries are 32-byte aligned, so the offset in the buffer
/// places the boundaries.
#[derive(Default)]
pub(crate) struct BranchWindows {
    pub(crate) on: bool,
    /// Per local-branch group, keyed by its first branch's emission index,
    /// its length in the previous pass less what `relax_branches` saves in
    /// it, which is its length in this pass; 0 where unknown. A call, a
    /// return or a jump out of the function has one length.
    pub(crate) prev: Vec<u8>,
    /// This pass's lengths, and how many local branches each group holds.
    pub(crate) now: Vec<u8>,
    pub(crate) branches: Vec<u8>,
    /// Each group's run start, its start, and the padding it can take
    /// between the two, in this pass's layout, in order.
    pub(crate) starts: Vec<(usize, usize, usize)>,
    /// Where the open group starts, and its index among this pass's opens.
    pub(crate) open: Option<usize>,
    pub(crate) open_index: usize,
    /// This pass's opens so far.
    pub(crate) opens: usize,
    /// Per open, in the order the pass opens them, whether a branch closed
    /// it: a group opened at a flag-setting instruction is left when its
    /// block ends without the jump. Only an open the previous pass closed
    /// pads, so every padding is one `relax_branches` counted, where it
    /// counted it.
    pub(crate) closed_prev: Vec<bool>,
    pub(crate) closed_now: Vec<bool>,
    /// Per block, whether its jumps are padded, and whether its calls and
    /// returns are; empty pads every block.
    pub(crate) pad: Vec<bool>,
    pub(crate) pad_calls: Vec<bool>,
    /// Whether the code being emitted pads its jumps, and its calls and
    /// returns.
    pub(crate) here: bool,
    pub(crate) here_calls: bool,
    /// An epilogue is being emitted, which takes no padding.
    pub(crate) quiet: bool,
    /// Where the open group's prefixes may start, in an earlier block.
    pub(crate) open_from: Option<usize>,
    pub(crate) prefixes: super::super::x86_64::prefix_pad::PrefixPads,
}

impl CodeBuf {
    /// Notes that the instruction before this offset is a call, for which the stack pointer
    /// was lowered if `is_lowered`.
    pub(crate) fn end_call(&mut self, is_lowered: bool) {
        self.call_end = (self.bytes.len(), is_lowered);
    }

    /// The last call if it is among the instructions from `start` on.
    pub(crate) fn call_end_since(&self, start: usize) -> Option<(usize, bool)> {
        Some(self.call_end).filter(|&(at, _)| at > start)
    }
}

impl BranchWindows {
    /// Block `b` begins: no group is open but one that a step ahead of it
    /// opened for its jump, and its own flags decide.
    pub(crate) fn enter_block(&mut self, b: usize, step_ahead: bool) {
        if !step_ahead {
            self.open = None;
            self.open_from = None;
        }
        self.here = self.pad.get(b).copied().unwrap_or(true);
        self.here_calls = self.pad_calls.get(b).copied().unwrap_or(true);
    }
}

impl CodeBuf {
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    /// A buffer that records each instruction's text when `listing` is set.
    pub(crate) fn listed(listing: bool) -> Self {
        #[allow(unused_mut)]
        let mut code = Self::default();
        #[cfg(feature = "listing")]
        if listing {
            code.listing = Some(alloc::boxed::Box::default());
        }
        let _ = listing;
        code
    }

    /// An empty buffer to try an encoding in, recording text when this one
    /// does; [`Self::append`] keeps what it took.
    pub(crate) fn probe(&self) -> Self {
        let mut probe = Self::listed(self.listing());
        probe.emitted_gprs = self.emitted_gprs.map(|_| 0);
        probe.vex = self.vex;
        probe
    }

    /// An empty buffer that gives code the length it has in this one.
    pub(crate) fn measure(&self) -> Self {
        Self {
            vex: self.vex,
            ..Self::default()
        }
    }

    /// Append `other`'s bytes and their text.
    pub(crate) fn append(&mut self, other: CodeBuf) {
        if let Some(used) = &mut self.emitted_gprs {
            *used |= other.emitted_gprs.unwrap_or(0);
        }
        self.copies_len = 0;
        #[cfg(feature = "listing")]
        if let (Some(l), Some(o)) = (self.listing.as_deref_mut(), other.listing) {
            l.append(*o, self.bytes.len());
        }
        self.bytes.extend_from_slice(&other.bytes);
    }

    /// The text recorded so far, which the buffer stops recording.
    #[cfg(feature = "listing")]
    pub(crate) fn take_listing(&mut self) -> Option<super::super::listing::Listing> {
        self.listing.take().map(|l| *l)
    }

    /// Whether each instruction's text is recorded.
    #[inline(always)]
    pub fn listing(&self) -> bool {
        #[cfg(feature = "listing")]
        return self.listing.is_some();
        #[cfg(not(feature = "listing"))]
        false
    }

    /// The instruction whose bytes run from `at` to the end reads `text`.
    #[inline(always)]
    pub(crate) fn describe<T: Into<Text>>(&mut self, at: usize, text: impl FnOnce() -> T) {
        if self.windows.prefixes.tracking() {
            self.windows.prefixes.described(&self.bytes, at);
        }
        #[cfg(feature = "listing")]
        if let Some(l) = self.listing.as_deref_mut() {
            l.push(at, self.bytes.len(), text().into());
        }
        #[cfg(not(feature = "listing"))]
        let _ = (at, text);
    }

    /// The operand slot of the instruction last described names `operand`.
    #[inline(always)]
    pub(crate) fn name_last(&mut self, operand: impl FnOnce() -> Operand) {
        #[cfg(feature = "listing")]
        if let Some(l) = self.listing.as_deref_mut() {
            l.name_last(operand());
        }
        #[cfg(not(feature = "listing"))]
        let _ = operand;
    }

    /// The bytes from `at` on are a prefix of the next instruction described,
    /// whose text `amend` rewrites with `arg`.
    #[inline(always)]
    pub(crate) fn prefix_next(&mut self, at: usize, amend: super::super::listing::Amend, arg: u8) {
        #[cfg(feature = "listing")]
        if let Some(l) = self.listing.as_deref_mut() {
            l.prefix_next(at, amend, arg);
        }
        #[cfg(not(feature = "listing"))]
        let _ = (at, amend, arg);
    }

    /// The operand slot of the instruction at `at` names `operand`.
    #[inline(always)]
    pub(crate) fn name_at(&mut self, at: usize, operand: impl FnOnce() -> Operand) {
        #[cfg(feature = "listing")]
        if let Some(l) = self.listing.as_deref_mut() {
            l.name_at(at, operand());
        }
        #[cfg(not(feature = "listing"))]
        let _ = (at, operand);
    }

    /// The instruction whose bytes run from `at` to `end` reads `text`.
    #[inline(always)]
    pub(crate) fn describe_range<T: Into<Text>>(
        &mut self,
        at: usize,
        end: usize,
        text: impl FnOnce() -> T,
    ) {
        #[cfg(feature = "listing")]
        if let Some(l) = self.listing.as_deref_mut() {
            l.push(at, end, text().into());
        }
        #[cfg(not(feature = "listing"))]
        let _ = (at, end, text);
    }

    /// The instruction at `at` was rewritten into one reading `text`.
    #[cfg(feature = "listing")]
    #[inline(always)]
    pub(crate) fn redescribe<T: Into<Text>>(&mut self, at: usize, text: impl FnOnce() -> T) {
        if let Some(l) = self.listing.as_deref_mut() {
            l.replace(at, text().into());
        }
    }

    /// Block `block` begins here.
    #[inline(always)]
    pub(crate) fn label_block(&mut self, block: u32) {
        #[cfg(feature = "listing")]
        if let Some(l) = self.listing.as_deref_mut() {
            l.label(self.bytes.len(), block);
        }
        #[cfg(not(feature = "listing"))]
        let _ = block;
    }

    /// An instruction's lowering begins: branches before it land nowhere in it.
    pub(crate) fn begin_instruction(&mut self) {
        self.branched = false;
        self.inst_start = self.bytes.len();
    }

    /// The 4-byte words the current instruction emitted ahead of `end`, for
    /// a target of fixed-width instructions to find its branches among.
    pub(crate) fn instruction_words(&self, end: usize) -> impl Iterator<Item = u32> + '_ {
        let from = self.inst_start.min(end);
        self.bytes[from..end]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&w| u32::from_le_bytes(w))
    }

    /// A function begins, whose code does not depend on what precedes it.
    pub(crate) fn begin_function(&mut self) {
        let before = core::mem::take(self);
        self.bytes = before.bytes;
        self.inst_start = self.bytes.len();
        #[cfg(feature = "listing")]
        {
            self.listing = before.listing;
        }
    }

    /// A block begins here, which a branch may enter.
    pub(crate) fn begin_block(&mut self) {
        self.stored_len = 0;
        self.begin_body();
    }

    /// The code behind a prologue begins: branches before it, also those of
    /// the function ahead in the buffer, land nowhere in what follows.
    pub(crate) fn begin_body(&mut self) {
        self.copies_len = 0;
        self.branched = false;
    }

    /// The offset a later branch of the current lowering jumps back to: like
    /// a block start, it ends the tracked spill stores and register copies.
    pub(crate) fn loop_head(&mut self) -> usize {
        self.stored_len = 0;
        self.copies_len = 0;
        self.bytes.len()
    }

    pub(crate) fn snapshot_stored(&self) -> StoredSnapshot {
        StoredSnapshot {
            entries: self.stored,
            len: self.stored_len,
            at: self.stored_at,
            copies: self.copies,
            copies_len: self.copies_len,
            copies_at: self.copies_at,
        }
    }

    pub(crate) fn restore_stored(&mut self, snap: StoredSnapshot) {
        self.stored = snap.entries;
        self.stored_len = snap.len;
        self.stored_at = snap.at;
        self.copies = snap.copies;
        self.copies_len = snap.copies_len;
        self.copies_at = snap.copies_at;
    }

    /// True when the immediately preceding consecutive GPR-to-GPR copies leave
    /// `dst` and `src` holding the same 64-bit value.
    pub(crate) fn has_reg_copy(&self, dst: u8, src: u8) -> bool {
        if self.branched || self.bytes.len() != self.copies_at || self.copies_len == 0 {
            return false;
        }
        // The bounded list is a forest of equalities. A later copy
        // can read either endpoint of an older one.
        let mut known = 1u64 << dst;
        for &(a, b) in self.copies[..self.copies_len as usize].iter().rev() {
            let pair = (1u64 << a) | (1u64 << b);
            if known & pair != 0 {
                known |= pair;
            }
        }
        // Descend into siblings of the source reached above.
        for &(a, b) in &self.copies[..self.copies_len as usize] {
            let pair = (1u64 << a) | (1u64 << b);
            if known & pair != 0 {
                known |= pair;
            }
        }
        known & (1u64 << src) != 0
    }

    /// Record a 64-bit GPR-to-GPR move `dst <- src` that started at `before_len`.
    pub(crate) fn record_reg_copy(&mut self, before_len: usize, dst: u8, src: u8) {
        if self.branched {
            self.copies_len = 0;
            return;
        }
        // A register copy keeps the spill facts except those of `dst` or based on it.
        if self.stored_len > 0 && self.stored_at == before_len {
            let mut kept = 0;
            for i in 0..usize::from(self.stored_len) {
                let st = self.stored[i];
                if st.base != dst && !(st.width == SpillWidth::Int && st.reg == dst) {
                    self.stored[kept] = st;
                    kept += 1;
                }
            }
            self.stored_len = kept as u8;
            self.stored_at = self.bytes.len();
        }
        if before_len != self.copies_at {
            self.copies_len = 0;
        }
        let mut write = 0usize;
        for i in 0..self.copies_len as usize {
            let pair = self.copies[i];
            if pair.0 != dst && pair.1 != dst {
                self.copies[write] = pair;
                write += 1;
            }
        }
        self.copies_len = write as u8;
        if (self.copies_len as usize) < self.copies.len() {
            self.copies[self.copies_len as usize] = (dst, src);
            self.copies_len += 1;
        }
        self.copies_at = self.bytes.len();
    }

    pub(crate) fn clear_reg_copies(&mut self) {
        self.copies_len = 0;
    }

    pub(crate) fn note_branch(&mut self) {
        self.branched = true;
        self.copies_len = 0;
    }

    /// A lowering keeps a register in keep slot `k`.
    pub(crate) fn note_kept(&mut self, k: u32) {
        self.kept |= 1 << k;
    }

    /// The keep slots taken since the last call, which it clears.
    pub(crate) fn take_kept(&mut self) -> u32 {
        core::mem::take(&mut self.kept)
    }

    /// The instruction at `at` sets `value`, a data or code address, from
    /// its encoding.
    pub(crate) fn note_address(
        &mut self,
        at: usize,
        value: u32,
        address: super::reg_alloc::ArgSet,
    ) {
        self.addresses.push((at, value, address));
    }

    /// The addresses noted since the last call, which it clears.
    pub(crate) fn take_addresses(&mut self) -> Vec<(usize, u32, super::reg_alloc::ArgSet)> {
        core::mem::take(&mut self.addresses)
    }

    pub(crate) fn scratch_plan(&self) -> Option<ScratchPlan> {
        self.scratch
    }

    /// The plan of the site whose lowering follows, until its end: a
    /// branch ahead of it lands nowhere in it.
    pub(crate) fn set_scratch(&mut self, plan: Option<ScratchPlan>) {
        self.scratch = plan;
        self.branched = false;
    }

    /// The plan outside the sites of the code that follows.
    pub(crate) fn set_scratch_between(&mut self, plan: Option<ScratchPlan>) {
        self.between = plan;
        self.scratch = plan;
        self.pending = [None; 2];
    }

    /// The borrowed registers not reloaded yet, which the caller reloads or
    /// carries into the next site.
    pub(crate) fn take_pending(&mut self) -> [Option<Borrowed>; 2] {
        core::mem::take(&mut self.pending)
    }

    pub(crate) fn pending(&self) -> [Option<Borrowed>; 2] {
        self.pending
    }

    /// The slot of the pending borrow of register `reg`, which it no
    /// longer is.
    pub(crate) fn take_pending_reg(&mut self, reg: u8) -> Option<(u8, i32)> {
        let p = self
            .pending
            .iter_mut()
            .find(|p| p.is_some_and(|(r, _)| r == reg))?;
        p.take().map(|(_, slot)| slot)
    }

    /// The register of the pending borrow keeping its value in `slot`,
    /// which it no longer is.
    pub(crate) fn take_pending_slot(&mut self, slot: (u8, i32)) -> Option<u8> {
        let p = (self.pending.iter_mut()).find(|p| p.is_some_and(|(_, s)| s == slot))?;
        p.take().map(|(r, _)| r)
    }

    pub(crate) fn set_pending(&mut self, pending: [Option<Borrowed>; 2]) {
        self.pending = pending;
    }

    /// Scratch `k` of the site already keeps the value its register held, a
    /// register an earlier site borrowed into the same slot.
    pub(crate) fn carry_scratch(&mut self, k: usize) {
        self.scratch_kept[k] = true;
    }

    /// Scratch `k` is taken: true when its register is borrowed and its value
    /// still has to be stored, which must precede any branch of the site.
    pub(crate) fn take_scratch(&mut self, k: usize) -> bool {
        if self.scratch.is_none_or(|p| p.keep[k].is_none()) || self.scratch_kept[k] {
            return false;
        }
        self.scratch_kept[k] = true;
        self.fault |= self.branched;
        true
    }

    /// The site took a scratch register its plan has none for.
    pub(crate) fn scratch_fault(&mut self) {
        self.fault = true;
    }

    /// End the site: the borrowed scratch registers it stored, which its end
    /// reloads, and whether it faulted.
    pub(crate) fn end_scratch(&mut self) -> ([Option<Borrowed>; 2], bool) {
        let mut out = [None; 2];
        for (k, o) in out.iter_mut().enumerate() {
            if self.scratch_kept[k]
                && let Some(p) = self.scratch
            {
                *o = p.keep[k].map(|slot| (p.regs[k], slot));
            }
        }
        let fault = self.fault;
        self.scratch_kept = [false; 2];
        self.fault = false;
        self.scratch = self.between;
        (out, fault)
    }

    /// The bytes from `start` to the end are a store of register `reg` to
    /// `[base + disp]`. A branch emitted earlier in the instruction may land
    /// after the store, so the register is known to hold the slot only when
    /// there was none.
    pub(crate) fn spill_stored(
        &mut self,
        start: usize,
        base: u8,
        disp: i32,
        reg: u8,
        width: SpillWidth,
    ) {
        self.spill_stored_inner(start, base, disp, reg, width, true);
    }

    /// Variant of [`Self::spill_stored`] specifying whether the store left
    /// all registers intact (allowing consecutive stores to accumulate).
    pub(crate) fn spill_stored_with_chain(
        &mut self,
        start: usize,
        base: u8,
        disp: i32,
        reg: u8,
        width: SpillWidth,
        pure_store: bool,
    ) {
        self.spill_stored_inner(start, base, disp, reg, width, pure_store);
    }

    fn spill_stored_inner(
        &mut self,
        start: usize,
        base: u8,
        disp: i32,
        reg: u8,
        width: SpillWidth,
        pure_store: bool,
    ) {
        let end = self.bytes.len();
        let len = end - start;
        if self.branched || len > 16 {
            self.stored_len = 0;
            return;
        }
        let mut bytes = [0u8; 16];
        bytes[..len].copy_from_slice(&self.bytes[start..end]);
        let entry = SpillStore {
            end,
            bytes,
            len: len as u8,
            base,
            disp,
            reg,
            width,
        };
        if pure_store && self.stored_len > 0 && self.stored_at == start {
            let new_lo = disp;
            let new_hi = disp.saturating_add(entry.byte_width());
            let mut keep = 0usize;
            for i in 0..usize::from(self.stored_len) {
                let s = self.stored[i];
                let old_lo = s.disp;
                let old_hi = s.disp.saturating_add(s.byte_width());
                let overlaps = s.base == base && old_lo < new_hi && new_lo < old_hi;
                if !overlaps {
                    self.stored[keep] = s;
                    keep += 1;
                }
            }
            if keep == self.stored.len() {
                self.stored.copy_within(1.., 0);
                keep -= 1;
            }
            self.stored[keep] = entry;
            self.stored_len = (keep + 1) as u8;
            self.stored_at = end;
        } else {
            self.stored[0] = entry;
            self.stored_len = 1;
            self.stored_at = end;
        }
    }

    /// The register the trailing store run wrote to `[base + disp]` at `width`.
    pub(crate) fn holding(&self, base: u8, disp: i32, width: SpillWidth) -> Option<u8> {
        if self.stored_len == 0 || self.stored_at != self.bytes.len() {
            return None;
        }
        for s in self.stored[..usize::from(self.stored_len)].iter().rev() {
            if (s.base, s.disp, s.width) == (base, disp, width) {
                let len = usize::from(s.len);
                if self.bytes.get(s.end - len..s.end) == Some(&s.bytes[..len]) {
                    return Some(s.reg);
                }
            }
        }
        None
    }

    /// The prefixes branch-group padding puts ahead of `insn`.
    pub(crate) fn prefixed(&mut self, insn: &[u8]) {
        let at = self.bytes.len();
        let (n, byte) = self.windows.prefixes.begin_insn(at, insn);
        if n > 0 {
            self.pad(|code| {
                code.bytes
                    .extend(core::iter::repeat_n(byte, usize::from(n)))
            });
            self.prefix_next(at, super::super::x86_64::text::pad_prefix, byte);
        }
    }

    /// Emit padding that executes as no-ops, which leaves a register's
    /// content as it was.
    pub(crate) fn pad(&mut self, emit: impl FnOnce(&mut CodeBuf)) {
        let from = self.bytes.len();
        emit(self);
        let to = self.bytes.len();
        if self.copies_len > 0 && self.copies_at == from {
            self.copies_at = to;
        }
        if self.stored_len > 0 && self.stored_at == from {
            self.stored_at = to;
        }
    }

    /// Drop the bytes from `len` on, and the text of each instruction in them.
    pub(crate) fn truncate(&mut self, len: usize) {
        self.windows.prefixes.truncated(len);
        self.stored_len = 0;
        self.copies_len = 0;
        self.bytes.truncate(len);
        #[cfg(feature = "listing")]
        if let Some(l) = self.listing.as_deref_mut() {
            l.truncate(len);
        }
    }

    /// The bytes from `at` on, which leave the buffer with their text.
    pub(crate) fn split_off(&mut self, at: usize) -> Vec<u8> {
        self.stored_len = 0;
        self.copies_len = 0;
        #[cfg(feature = "listing")]
        if let Some(l) = self.listing.as_deref_mut() {
            l.truncate(at);
        }
        self.bytes.split_off(at)
    }
}

impl From<Vec<u8>> for CodeBuf {
    fn from(bytes: Vec<u8>) -> Self {
        CodeBuf {
            bytes,
            ..Self::default()
        }
    }
}

impl core::fmt::Debug for CodeBuf {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.bytes.fmt(f)
    }
}

impl core::ops::Deref for CodeBuf {
    type Target = Vec<u8>;
    fn deref(&self) -> &Vec<u8> {
        &self.bytes
    }
}

impl core::ops::DerefMut for CodeBuf {
    fn deref_mut(&mut self) -> &mut Vec<u8> {
        &mut self.bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stored_at(code: &mut CodeBuf) {
        let start = code.len();
        code.extend_from_slice(&[0x4c, 0x89, 0x54, 0x24, 0x40]);
        code.spill_stored(start, 4, 0x40, 10, SpillWidth::Int);
    }

    #[test]
    fn a_spill_store_holds_until_anything_follows() {
        let mut code = CodeBuf::default();
        stored_at(&mut code);
        assert_eq!(code.holding(4, 0x40, SpillWidth::Int), Some(10));
        assert_eq!(code.holding(4, 0x48, SpillWidth::Int), None);
        assert_eq!(code.holding(4, 0x40, SpillWidth::Scalar), None);
        code.pad(|b| b.push(0x90));
        assert_eq!(code.holding(4, 0x40, SpillWidth::Int), Some(10));
        code.push(0x90);
        assert_eq!(code.holding(4, 0x40, SpillWidth::Int), None);
    }

    #[test]
    fn a_branch_or_a_block_start_forgets_the_store() {
        let mut code = CodeBuf::default();
        code.begin_instruction();
        code.note_branch();
        stored_at(&mut code);
        assert_eq!(code.holding(4, 0x40, SpillWidth::Int), None);
        code.begin_instruction();
        stored_at(&mut code);
        code.begin_block();
        assert_eq!(code.holding(4, 0x40, SpillWidth::Int), None);
    }

    #[test]
    fn rewritten_bytes_forget_the_store() {
        let mut code = CodeBuf::default();
        stored_at(&mut code);
        let n = code.len();
        code[n - 1] = 0x48;
        assert_eq!(code.holding(4, 0x40, SpillWidth::Int), None);
        code[n - 1] = 0x40;
        code.truncate(n - 1);
        code.push(0x40);
        assert_eq!(code.holding(4, 0x40, SpillWidth::Int), None);
    }

    #[test]
    fn consecutive_spill_stores_all_stay_held() {
        let mut code = CodeBuf::default();
        let s1 = code.len();
        code.extend_from_slice(&[0x48, 0x89, 0x54, 0x24, 0x40]);
        code.spill_stored(s1, 4, 0x40, 2, SpillWidth::Int);
        let s2 = code.len();
        code.extend_from_slice(&[0x48, 0x89, 0x74, 0x24, 0x48]);
        code.spill_stored(s2, 4, 0x48, 6, SpillWidth::Int);
        assert_eq!(code.holding(4, 0x40, SpillWidth::Int), Some(2));
        assert_eq!(code.holding(4, 0x48, SpillWidth::Int), Some(6));
        code.push(0x90);
        assert_eq!(code.holding(4, 0x40, SpillWidth::Int), None);
        assert_eq!(code.holding(4, 0x48, SpillWidth::Int), None);
    }

    #[test]
    fn reg_copies_hold_across_consecutive_moves_until_broken() {
        let mut code = CodeBuf::default();
        let s1 = code.len();
        code.extend_from_slice(&[0x48, 0x89, 0xC1]);
        code.record_reg_copy(s1, 1, 0);
        assert!(code.has_reg_copy(0, 1));
        assert!(code.has_reg_copy(1, 0));
        let s2 = code.len();
        code.extend_from_slice(&[0x48, 0x89, 0xCA]);
        code.record_reg_copy(s2, 2, 1);
        assert!(code.has_reg_copy(0, 1));
        assert!(code.has_reg_copy(1, 2));
        assert!(code.has_reg_copy(0, 2));
        code.pad(|code| code.push(0x90));
        assert!(code.has_reg_copy(2, 0));
        let s3 = code.len();
        code.extend_from_slice(&[0x48, 0x89, 0xD1]);
        code.record_reg_copy(s3, 1, 2);
        assert!(!code.has_reg_copy(0, 1));
        assert!(code.has_reg_copy(1, 2));
        code.begin_block();
        assert!(!code.has_reg_copy(1, 2));
        code.begin_instruction();
        code.note_branch();
        let s4 = code.len();
        code.extend_from_slice(&[0x48, 0x89, 0xC1]);
        code.record_reg_copy(s4, 1, 0);
        assert!(!code.has_reg_copy(0, 1));
    }

    #[test]
    fn spill_facts_survive_only_unrelated_register_writes() {
        for dst in [1, 4, 10] {
            let mut code = CodeBuf::default();
            stored_at(&mut code);
            let at = code.len();
            code.extend_from_slice(&[0x48, 0x89, 0xc1]);
            code.record_reg_copy(at, dst, 0);
            assert_eq!(
                code.holding(4, 0x40, SpillWidth::Int),
                (dst == 1).then_some(10)
            );
        }
    }

    #[test]
    fn a_function_begins_with_nothing_of_the_one_before_it() {
        let mut code = CodeBuf::default();
        code.begin_instruction();
        code.extend_from_slice(&[0xc3, 0, 0, 0]);
        code.note_branch();
        code.begin_function();
        assert_eq!(code.len(), 4);
        assert_eq!(code.instruction_words(4).count(), 0);
        stored_at(&mut code);
        assert_eq!(code.holding(4, 0x40, SpillWidth::Int), Some(10));
    }

    #[test]
    fn a_body_and_a_block_begin_behind_every_branch() {
        for (begin, is_known) in [
            (CodeBuf::begin_body as fn(&mut CodeBuf), true),
            (CodeBuf::begin_block, true),
            (|code| _ = code.loop_head(), false),
        ] {
            let mut code = CodeBuf::default();
            code.note_branch();
            begin(&mut code);
            code.extend_from_slice(&[0x48, 0x89, 0xC1]);
            code.record_reg_copy(0, 1, 0);
            assert_eq!(code.has_reg_copy(0, 1), is_known);
        }
    }

    #[test]
    fn a_loop_head_ends_the_copy_run() {
        let mut code = CodeBuf::default();
        let s = code.len();
        code.extend_from_slice(&[0x48, 0x89, 0xC1]);
        code.record_reg_copy(s, 1, 0);
        assert_eq!(code.loop_head(), 3);
        assert!(!code.has_reg_copy(0, 1));
    }
}
