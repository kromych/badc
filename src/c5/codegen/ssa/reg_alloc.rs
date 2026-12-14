//! Graph-coloring register allocator over the [`FunctionSsa`] output
//! of [`super::ssa`]. Produces a per-`Inst` [`Place`] (a host
//! register or a spill slot) that the per-arch SSA emit
//! (`aarch64/emit` / `x86_64/emit`) consumes when emitting native
//! instructions.
//!
//! ## Algorithm
//!
//! 1. Solve CFG liveness for emitted reads, then compute last uses.
//! 2. Build interference over *values*. Pre-spill crowded values to
//!    bound the graph width.
//! 3. Merge compatible phi inputs and dying two-address operands only
//!    when their classes do not interfere. Map neighboring values to
//!    their class roots during coloring.
//! 4. Derive per-value constraints -- register bank (int vs FP), a
//!    must-be-callee-saved flag when the live range crosses a call,
//!    and a coalescing hint from the return / parameter / phi /
//!    call-argument / call-result hint passes.
//! 5. Color the graph greedily (`color_graph`): for each node forbid
//!    the registers held by its live neighbors, then take the hinted
//!    register if free, else a free register of the right bank
//!    (caller-saved first unless the value must survive a call), else
//!    a fresh spill slot -- or, for a value surviving calls whose
//!    loop-weighted saves cost less than its spill, a caller-saved
//!    register each of those calls stores and reloads around itself
//!    ([`Allocation::call_saves`]), or, for a value lying in a loop or a
//!    branch arm, a register only values living through it hold, saved
//!    around it ([`super::loop_saves`]). Pre-coloring of call arguments
//!    into the host argument registers is left to the per-arch emit pass.
//!
//! The output is intentionally minimal: each `Place` is either
//! one of the host's GPRs / FP regs or a stack slot's byte offset
//! relative to the function's locals area. The per-arch emit pass
//! is responsible for the actual code emission (load / store /
//! reg-to-reg move / call-site marshalling).

use super::operands::{compute_use_counts, for_each_operand, operand_reads, operands_read};
use crate::c5::ir::CallOperands;
use alloc::collections::{BTreeMap, BinaryHeap};
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Reverse;

use super::super::ir::{
    AtomicRmwOp, BinOp, FpCastKind, FunctionSsa, Inst, LoadKind, NO_VALUE, StoreKind, Terminator,
    ValueId,
};
use super::{FixedRegs, Target};

/// Where the allocator placed an SSA value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    /// Integer / pointer GPR, by its architectural number.
    IntReg(u8),
    /// Floating-point register (d-reg on aarch64, xmm on x86_64).
    FpReg(u8),
    /// Frame slot at byte offset `n * 8` from the start of the
    /// SSA spill region. The emit pass adds the per-function
    /// base offset to land on a real `[fp - X]`.
    Spill(u32),
    /// No defined value (Store, AllocaInit, ...).
    None,
}

impl Place {
    /// Integer-register index when the place is `IntReg`, else
    /// `None`. The per-arch backends wrap the returned `u8` in
    /// their own `Reg` newtype before encoding.
    pub(crate) fn int_reg_u8(self) -> Option<u8> {
        if let Place::IntReg(r) = self {
            Some(r)
        } else {
            None
        }
    }

    /// FP-register index when the place is `FpReg`, else `None`.
    pub(crate) fn fp_reg_u8(self) -> Option<u8> {
        if let Place::FpReg(r) = self {
            Some(r)
        } else {
            None
        }
    }

    /// Spill-slot index when the place is `Spill`, else `None`.
    #[cfg(test)]
    pub(crate) fn spill_slot(self) -> Option<u32> {
        if let Place::Spill(s) = self {
            Some(s)
        } else {
            None
        }
    }
}

/// Per-function allocation result. Indexed by `ValueId`.
#[derive(Debug, Clone)]
pub(crate) struct Allocation {
    /// Where each SSA value lives.
    pub places: Vec<Place>,
    /// Total spill slots reserved (in 8-byte units). The emit
    /// pass adds `vstack_slots * 8 + 8 * spill_count` bytes to
    /// the function's `locals_bytes` reservation.
    pub spill_count: u32,
    /// Callee-saved GPRs the emitted code writes: the places of the
    /// values the emit pass lowers (dead-pure values are skipped and
    /// write nothing). The prologue saves exactly this list.
    pub gpr_used: Vec<u8>,
    /// FP counterpart of `gpr_used`, plus the callee-saved FP scratch
    /// the body touches.
    pub fp_used: Vec<u8>,
    /// The emit pass's FP scratch registers for this compilation; see
    /// [`RegBanks::fp_scratch`].
    pub fp_scratch: [u8; FP_SCRATCH_COUNT],
    /// Number of consumers of each value. Used by the emit pass to
    /// skip pure-with-no-uses insts (dead-code elimination). A value
    /// with zero uses and no side effects produces no machine code.
    pub use_counts: Vec<u32>,
    /// [`block_weights`] of the function allocated, which prices a
    /// placement's traffic per block.
    pub block_weights: Vec<u64>,
    /// Highest PC index that names each value as an operand, raised
    /// across back edges by `extend_last_use_across_blocks`. A value
    /// defined at PC `i` is live throughout `[i, last_use[i]]`. The
    /// coalescing hints read it to avoid sending a value that outlives
    /// a call into a caller-saved register the call would clobber.
    pub last_use: Vec<u32>,
    /// What the emitter selects from the coloring rather than reads
    /// off it.
    pub selection: SelectionPlan,
    /// The operands their readers take without a place: [`FoldedOperands`].
    pub folded: FoldedOperands,
    /// Per value: an `Imm` placed in the FP file ([`fp_constants`]).
    pub fp_const: Vec<bool>,
    /// Per instruction whose lowering writes registers besides its result,
    /// the mask of those holding a value live across it: the fixed registers
    /// of an x86-64 shift or division ([`x86_implicit_writes`]), a count
    /// left in rcx excepted, which the emitter saves when named; every
    /// register for a copy, which takes its temporaries among the free ones;
    /// a bound x86-64 asm statement's scratch candidates.
    pub implicit_live: Vec<u32>,
    /// The register each value would rather take, as the coalescing
    /// pre-passes left it; the coloring reads its own copy.
    #[cfg(test)]
    pub hints: Vec<Option<u8>>,
    /// What only emission reads, filled once by [`Allocation::prepare_emit`]
    /// for the allocation that is emitted: a trial allocation, which LICM
    /// and range splitting weigh by its places and saves, never computes it.
    pub emit_only: core::cell::OnceCell<EmitOnly>,
    /// Per value: a clear high word by range; unknown values are not clear.
    /// Filled when first asked for ([`Allocation::high_clear`]): one aarch64
    /// lowering reads it, and only of the allocation that is emitted.
    pub high_clear: core::cell::OnceCell<Vec<bool>>,
    /// The wide merges' positions, filled by [`Allocation::incoming_at`].
    pub merge_at: core::cell::OnceCell<super::mem2reg::MergeIndex>,
    /// Per value: its vector width ([`wide_values`]).
    pub wide: Vec<VecWidth>,
    /// Registers an `Inst::InlineAsm` statement must preserve around its
    /// body, as `(gpr_mask, fp_mask)`. The emit saves and restores the
    /// registers a block writes that this names and leaves the rest
    /// alone: they hold nothing at that point. See
    /// [`asm_preserve_masks`].
    pub asm_preserve: (u32, u32),
    /// Per call, in site order: the caller-saved registers holding values
    /// live across it, each stored to its slot ahead of the call and
    /// loaded back after it.
    pub call_saves: Vec<(ValueId, Vec<CallSave>)>,
    /// The registers saved around loops and branch arms.
    pub loop_saves: LoopSaveCode,
    /// The SVE predicates' places and the VL-scaled slots.
    pub sve: super::sve_alloc::SveAlloc,
    /// x86-64, when a value holds a register of [`X86_SCRATCH_PAIR`]: the
    /// registers of the values at each point, from which the emitter plans
    /// each site's scratch, and the first of the two spill slots a
    /// borrowed scratch register keeps its value in.
    pub scratch_sites: Option<ScratchSites>,
}

/// What a call's marshaling sets an argument from ([`FoldedOperands::call_set`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArgSet {
    /// A constant.
    Imm(i64),
    /// The address of the local at this slot offset.
    Local(i64),
    /// The address of the unit's data at this offset (`Inst::ImmData`).
    Data(i64),
    /// The address of the function at this entry (`Inst::ImmCode`).
    Code(usize),
}

/// The code the saves around loops and branch arms add at block boundaries
/// ([`super::loop_saves`]), with the stores of the values saved around
/// calls that store once where they are defined ([`save_store_blocks`]).
/// Each list is in ascending block order.
#[derive(Clone, Debug, Default)]
pub(crate) struct LoopSaveCode {
    /// Per block: saves stored at its end, ahead of its phi moves.
    pub stores: Vec<(crate::c5::ir::BlockId, Vec<CallSave>)>,
    /// Per block: saves stored at its start, past its loads there.
    pub stores_at_start: Vec<(crate::c5::ir::BlockId, Vec<CallSave>)>,
    /// Per block: saves loaded at its start.
    pub loads_at_start: Vec<(crate::c5::ir::BlockId, Vec<CallSave>)>,
    /// Per block: saves loaded at its end, past its phi moves.
    pub loads_at_end: Vec<(crate::c5::ir::BlockId, Vec<CallSave>)>,
}

impl LoopSaveCode {
    fn of(
        list: &[(crate::c5::ir::BlockId, Vec<CallSave>)],
        b: crate::c5::ir::BlockId,
    ) -> &[CallSave] {
        (list.binary_search_by_key(&b, |&(x, _)| x)).map_or(&[][..], |i| list[i].1.as_slice())
    }

    pub(crate) fn stores_at(&self, b: crate::c5::ir::BlockId) -> &[CallSave] {
        Self::of(&self.stores, b)
    }

    pub(crate) fn stores_at_start_of(&self, b: crate::c5::ir::BlockId) -> &[CallSave] {
        Self::of(&self.stores_at_start, b)
    }

    pub(crate) fn loads_at_start_of(&self, b: crate::c5::ir::BlockId) -> &[CallSave] {
        Self::of(&self.loads_at_start, b)
    }

    pub(crate) fn loads_at_end_of(&self, b: crate::c5::ir::BlockId) -> &[CallSave] {
        Self::of(&self.loads_at_end, b)
    }

    /// Whether block `b` holds any of this code.
    pub(crate) fn touches(&self, b: crate::c5::ir::BlockId) -> bool {
        !(self.stores_at(b).is_empty()
            && self.stores_at_start_of(b).is_empty()
            && self.loads_at_start_of(b).is_empty()
            && self.loads_at_end_of(b).is_empty())
    }

    fn all(&self) -> impl Iterator<Item = &CallSave> {
        (self.stores.iter())
            .chain(&self.stores_at_start)
            .chain(&self.loads_at_start)
            .chain(&self.loads_at_end)
            .flat_map(|(_, s)| s)
    }
}

/// A register a call saves and restores around itself ([`Allocation::call_saves`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CallSave {
    pub reg: u8,
    pub is_fp: bool,
    pub wide: VecWidth,
    pub slot: u32,
    /// The slot holds the value already: the call only reloads it.
    pub stored: bool,
}

/// Each value output of the asm statement at `site` with its place;
/// `Place::None` for one nothing reads, whose place may be another's.
fn asm_output_places(
    func: &FunctionSsa,
    site: ValueId,
    places: &[Place],
    use_counts: &[u32],
) -> Vec<(usize, Place)> {
    func.asm_output_values(site)
        .into_iter()
        .map(|(i, v)| {
            let unread = use_counts.get(v as usize).is_some_and(|&n| n == 0);
            let place = if v == NO_VALUE || unread {
                Place::None
            } else {
                places.get(v as usize).copied().unwrap_or(Place::None)
            };
            (i, place)
        })
        .collect()
}

/// The analyses only emission reads ([`Allocation::emit_only`]).
#[derive(Debug, Clone)]
pub(crate) struct EmitOnly {
    /// Per value: an `Imm` whose register already holds its constant
    /// ([`imm_already_held`]), which emits nothing.
    imm_held: Vec<bool>,
    /// x86-64: the floating loads the next instruction reads as its memory
    /// operand ([`fp_memory_operands`]). Such a load emits nothing.
    fp_mem_operand: alloc::collections::BTreeSet<ValueId>,
    /// x86-64: the integer loads the next instruction or terminator reads as
    /// its memory operand ([`int_memory_loads`]). Such a load emits nothing.
    int_mem_operand: alloc::collections::BTreeSet<ValueId>,
    /// x86-64: per block ending in `Jmp(d)` to a repeatable `GotoIndirect(phi)`
    /// block, the folded load supplying `phi` on that edge.
    goto_indirect_fold: BTreeMap<usize, ValueId>,
    /// Per-value upper-bit observation
    /// (`drop_redundant_extend::compute_high_observed`): a value no reader
    /// observes above bit 31 skips a sign extension. Unknown values count
    /// as observed.
    high_observed: Vec<bool>,
    /// x86-64, per `Inst::BitCount`: its operand cannot be zero.
    count_nonzero: Vec<bool>,
}
impl Allocation {
    /// [`asm_output_places`] under this allocation.
    pub(crate) fn asm_output_places(
        &self,
        func: &FunctionSsa,
        site: ValueId,
    ) -> Vec<(usize, Place)> {
        asm_output_places(func, site, &self.places, &self.use_counts)
    }

    /// True when the `Inst::BitCount` at `v` reads an operand that cannot
    /// be zero, so the lowering may drop its zero guard.
    pub(crate) fn count_nonzero(&self, v: ValueId) -> bool {
        self.emitted()
            .count_nonzero
            .get(v as usize)
            .copied()
            .unwrap_or(false)
    }

    /// Whether the `Imm` at `v` finds its constant in its register already.
    pub(crate) fn imm_held(&self, v: ValueId) -> bool {
        self.emitted()
            .imm_held
            .get(v as usize)
            .copied()
            .unwrap_or(false)
    }

    /// x86-64: whether the floating load at `v` is the next instruction's
    /// memory operand.
    pub(crate) fn fp_mem_operand(&self, v: ValueId) -> bool {
        self.emitted().fp_mem_operand.contains(&v)
    }

    /// x86-64: whether the integer load at `v` is folded into its sole consumer
    /// as a memory operand.
    pub(crate) fn int_mem_operand(&self, v: ValueId) -> bool {
        self.emitted().int_mem_operand.contains(&v)
    }

    /// x86-64: when block `b` folds its final load directly into a jump to a
    /// repeatable `GotoIndirect` merge block, returns that load.
    pub(crate) fn goto_indirect_fold(&self, b: usize) -> Option<ValueId> {
        self.emitted().goto_indirect_fold.get(&b).copied()
    }

    /// [`Self::goto_indirect_fold`] when emission analyses have been prepared,
    /// or `None` otherwise (e.g. unit tests of `BlockPlan` without `prepare_emit`).
    pub(crate) fn goto_indirect_fold_opt(&self, b: usize) -> Option<ValueId> {
        self.emit_only
            .get()
            .and_then(|e| e.goto_indirect_fold.get(&b).copied())
    }

    /// Compute what only emission reads, once, for `func`, which this
    /// allocates for `target`.
    pub(crate) fn prepare_emit(&self, func: &FunctionSsa, target: Target) {
        use crate::c5::codegen::passes::{drop_redundant_extend, value_range};
        self.emit_only.get_or_init(|| {
            let high_observed = drop_redundant_extend::compute_high_observed(func);
            let mut int_mem_operand = alloc::collections::BTreeSet::new();
            let mut goto_indirect_fold = BTreeMap::new();
            if target.is_x86_64() {
                for (load, use_kind) in int_memory_loads(
                    func,
                    &self.places,
                    &self.use_counts,
                    &self.selection.branch_fused,
                    &self.folded.stack_load,
                    &self.loop_saves,
                    Some(&high_observed),
                ) {
                    int_mem_operand.insert(load);
                    if let IntMemUse::GotoIndirectJump(b) = use_kind {
                        goto_indirect_fold.insert(b, load);
                    }
                }
            }
            EmitOnly {
                imm_held: imm_already_held(func, &self.places, &self.use_counts, target),
                fp_mem_operand: if target.is_x86_64() {
                    fp_memory_operands(func, &self.use_counts, self.folded.fp_literals.clone())
                } else {
                    alloc::collections::BTreeSet::new()
                },
                int_mem_operand,
                goto_indirect_fold,
                high_observed,
                count_nonzero: if target.is_x86_64() {
                    value_range::counts_over_nonzero(func)
                } else {
                    Vec::new()
                },
            }
        });
    }

    fn emitted(&self) -> &EmitOnly {
        (self.emit_only.get()).expect("an allocation is prepared for emission before it is emitted")
    }

    pub(crate) fn is_wide(&self, v: ValueId) -> bool {
        self.width(v) != VecWidth::Scalar
    }

    pub(crate) fn width(&self, v: ValueId) -> VecWidth {
        self.wide.get(v as usize).copied().unwrap_or_default()
    }

    /// Whether `v`, the value of `inst`, lives in the FP file.
    pub(crate) fn is_fp_value(&self, inst: &Inst, v: ValueId) -> bool {
        produces_fp_result(inst) || self.fp_const.get(v as usize).copied().unwrap_or(false)
    }

    /// Whether `v` is a scalar where an instruction reads it as a vector
    /// operand: its place holds 8 bytes, the low lane, and a scalar load of
    /// it clears the lanes above. A 16-byte load of its slot reads another
    /// value's cell.
    pub(crate) fn scalar_as_vector(&self, v: ValueId) -> bool {
        self.wide.get(v as usize) == Some(&VecWidth::Scalar)
    }

    /// True when no consumer of `v` reads its bits above bit 31, so a
    /// 32-bit widening of it produces bits nothing observes. Unknown
    /// values count as observed.
    pub(crate) fn high_dead(&self, v: ValueId) -> bool {
        self.emit_only
            .get()
            .is_some_and(|e| !e.high_observed.get(v as usize).copied().unwrap_or(true))
    }

    /// Whether `v`, a value of the `func` this allocates, has a clear high
    /// word by range.
    pub(crate) fn high_clear(&self, func: &FunctionSsa, v: ValueId) -> bool {
        use crate::c5::codegen::passes::drop_redundant_extend::compute_high_clear;
        let table = self.high_clear.get_or_init(|| compute_high_clear(func));
        table.get(v as usize).copied().unwrap_or(false)
    }

    /// [`super::mem2reg::MergeIndex::position`] over `func`, which this
    /// allocates.
    pub(crate) fn incoming_at(
        &self,
        func: &FunctionSsa,
        pred: crate::c5::ir::BlockId,
        succ: crate::c5::ir::BlockId,
    ) -> Option<usize> {
        let index = self
            .merge_at
            .get_or_init(|| super::mem2reg::MergeIndex::new(func));
        index.position(succ, pred)
    }

    /// True when no instruction and no terminator reads `v`. Unknown
    /// values count as read.
    pub(crate) fn is_unread(&self, v: ValueId) -> bool {
        self.use_counts.get(v as usize).is_some_and(|&n| n == 0)
    }

    /// Whether register `r`, which the lowering of `v` may write, holds a
    /// value live across `v` (`implicit_live`). Without the record any
    /// value placed in `r` counts.
    pub(crate) fn holds_live_across(&self, v: ValueId, r: u8) -> bool {
        match self.implicit_live.get(v as usize) {
            Some(&regs) => (regs >> r) & 1 != 0,
            None => self.places.contains(&Place::IntReg(r)),
        }
    }
}

/// Whether `inst`'s lowering leaves the host flags intact. On x86_64
/// every integer ALU op writes them, a zero immediate materializes as
/// `xor r, r`, and the unsigned FP converts test the sign bit with
/// flag-setting arithmetic; scalar SSE and the mov / lea / movzx
/// families do not. On aarch64 only the comparisons reach a
/// flag-setting form (`subs` / `fcmp`).
pub(crate) fn flags_survive(inst: &Inst, is_x86: bool) -> bool {
    match inst {
        Inst::Imm(k) => !(is_x86 && *k == 0),
        // Under strict alignment a packed access can split into pieces.
        // The x86 shifts and ORs assembling them write the flags.
        Inst::Load { align, .. } | Inst::Store { align, .. } => !is_x86 || *align == 0,
        Inst::Undef
        | Inst::ExceptionCode
        | Inst::ParentLocalAddr { .. }
        | Inst::ImmData(_)
        | Inst::ImmCode(_)
        | Inst::ImmExtCode(_)
        | Inst::BlockAddr(_)
        | Inst::LocalAddr(_)
        | Inst::AllocaInit(_)
        | Inst::LifetimeEnd(_)
        | Inst::ParamRef { .. }
        | Inst::ParamPart { .. }
        | Inst::Phi { .. }
        | Inst::LoadLocal { .. }
        | Inst::LoadIndexed { .. }
        | Inst::SegLoad { .. }
        | Inst::StoreLocal { .. }
        | Inst::StoreIndexed { .. }
        | Inst::SegStore { .. }
        | Inst::Extend { .. }
        | Inst::Copy { .. }
        | Inst::AsmOut { .. }
        | Inst::Fneg(_)
        | Inst::Fma { .. } => true,
        // 16-bit bswap lowers to `rol` on x86-64 (modifies CF/OF); 32/64-bit
        // `bswap` and all AArch64 `rev` forms leave flags intact.
        Inst::Bswap { width, .. } => !is_x86 || *width != 2,
        Inst::FpCast { kind, .. } => {
            !(is_x86 && matches!(kind, FpCastKind::UFpToInt | FpCastKind::UIntToFp))
        }
        // x86-64 `neg` sets the flags; the aarch64 `sub Xd,XZR,Xn` it
        // lowers to does not, nor do MADD, MSUB, SBFM, UBFM and a
        // shifted-register ADD, SUB, AND, ORR or EOR.
        Inst::Neg(_)
        | Inst::BitCount { .. }
        | Inst::MulAdd { .. }
        | Inst::ShiftOp { .. }
        | Inst::BitField { .. } => !is_x86,
        Inst::Binop { op, .. } | Inst::BinopI { op, .. } => {
            if is_x86 {
                crate::c5::ir::is_fp_arith_op(*op)
            } else {
                !crate::c5::ir::is_comparison_op(*op)
            }
        }
        Inst::TlsAddr(_)
        | Inst::Udiv128 { .. }
        | Inst::Call { .. }
        | Inst::CallIndirect { .. }
        | Inst::CallExt { .. }
        | Inst::Mzero { .. }
        | Inst::Mcpy { .. }
        | Inst::AtomicRmw { .. }
        | Inst::AtomicCas { .. }
        | Inst::AtomicCas16 { .. }
        | Inst::AtomicLoad { .. }
        | Inst::AtomicStore { .. }
        | Inst::Intrinsic { .. }
        | Inst::Simd { .. }
        | Inst::SimdVal { .. }
        | Inst::VecBinop { .. }
        | Inst::VecInsert { .. }
        | Inst::VecSplat { .. }
        | Inst::VecConst { .. }
        | Inst::VecExtract { .. }
        | Inst::Select { .. }
        | Inst::InlineAsm { .. }
        | Inst::RetPart { .. }
        | Inst::AggParts { .. } => false,
    }
}

/// An integer load whose zero test is a compare of its memory operand:
/// one access of the load's own width, which a volatile load, one split
/// under a proven alignment, a segment load and a widening index rule out.
fn zero_testable_load(inst: &Inst) -> bool {
    let kind = match inst {
        Inst::Load {
            kind,
            volatile: false,
            align: 0,
            ..
        }
        | Inst::LoadLocal {
            kind,
            volatile: false,
            ..
        }
        | Inst::LoadIndexed {
            kind,
            index_ext: super::super::ir::IndexExt::None,
            ..
        }
        | Inst::SegLoad {
            kind,
            volatile: false,
            ..
        } => *kind,
        _ => return false,
    };
    !matches!(
        kind,
        LoadKind::F32
            | LoadKind::F64
            | LoadKind::F80
            | LoadKind::F128
            | LoadKind::V128
            | LoadKind::V256
            | LoadKind::V512
    )
}

/// The `Imm` a store can write without materializing it into a register
/// on `target`: x86-64 has `mov mem, imm` at 1, 2, 4 and 8 bytes, which
/// stores the constant's low bytes, the quadword form sign-extending 32
/// bits; AArch64 has no store immediate but reads zero out of xzr / wzr,
/// so it takes the zero constant alone. A floating store qualifies when it
/// writes the constant's own bits, not a conversion of them to the other
/// width.
fn store_immediate(func: &FunctionSsa, inst: &Inst, target: Target) -> Option<ValueId> {
    if let Inst::AtomicRmw {
        op, value, width, ..
    } = *inst
    {
        return (target.is_x86_64() && op != AtomicRmwOp::Xchg)
            .then(|| atomic_immediate(func, value, width))
            .flatten()
            .map(|_| value);
    }
    let (value, kind) = match inst {
        Inst::Store { value, kind, .. }
        | Inst::StoreLocal { value, kind, .. }
        | Inst::StoreIndexed { value, kind, .. }
        | Inst::SegStore { value, kind, .. } => (*value, *kind),
        _ => return None,
    };
    let Some(Inst::Imm(k)) = func.insts.get(value as usize) else {
        return None;
    };
    let is_f32 = func.is_f32(value);
    // What the sub-word and the full-width forms reach on this target.
    let (narrow, wide) = if target.is_x86_64() {
        (true, i32::try_from(*k).is_ok())
    } else if target.is_aarch64() {
        (*k == 0, *k == 0)
    } else {
        (false, false)
    };
    let fits = match kind {
        StoreKind::I8 | StoreKind::I16 | StoreKind::I32 => narrow,
        StoreKind::F32 => is_f32 && narrow,
        StoreKind::I64 => wide,
        StoreKind::F64 => !is_f32 && wide,
        StoreKind::F80 | StoreKind::F128 | StoreKind::V128 | StoreKind::V256 | StoreKind::V512 => {
            false
        }
    };
    fits.then_some(value)
}

/// Per value: an `Imm` each reader of which takes in an FP register, where
/// the allocation places it. `reads` as for `operands_read`.
pub(crate) fn fp_constants(func: &FunctionSsa, target: Target, reads: &[bool]) -> Vec<bool> {
    let n = func.insts.len();
    if !target.is_aarch64() && !target.is_x86_64() {
        return vec![false; n];
    }
    let mut seen = vec![(false, false); n];
    let mut note = |v: ValueId, fp: bool| {
        if let Some(Inst::Imm(_)) = func.insts.get(v as usize) {
            let s = &mut seen[v as usize];
            if fp { s.0 = true } else { s.1 = true }
        }
    };
    for (i, inst) in func.insts.iter().enumerate() {
        if reads.get(i).copied().unwrap_or(true) {
            operand_files(func, inst, &mut note);
        }
    }
    let fp_return = func.ret_is_fp && func.ret_agg.is_none();
    for block in &func.blocks {
        match block.terminator {
            Terminator::Return(Some(v)) => note(v, fp_return),
            ref t => t.for_each_operand(|v| note(v, false)),
        }
    }
    seen.iter().map(|&(fp, int)| fp && !int).collect()
}

/// `f(v, fp)` per operand `v` of `inst`: `fp` when the lowering reads
/// `v` in an FP register at `v`'s precision. Rebuilt phi incomes are skipped.
fn operand_files(func: &FunctionSsa, inst: &Inst, f: &mut impl FnMut(ValueId, bool)) {
    let single = |v: ValueId| func.is_f32(v);
    // A float store takes either precision; a wider store a double.
    let fp_store = |kind: StoreKind, v: ValueId| match kind {
        StoreKind::F32 => true,
        StoreKind::F64 | StoreKind::F128 => !single(v),
        _ => false,
    };
    fn fp_args(
        args: &[ValueId],
        mask: &super::super::ir::FpMask,
        aggs: &[Option<u32>],
        f: &mut impl FnMut(ValueId, bool),
    ) {
        for (i, &a) in args.iter().enumerate() {
            f(a, mask.has(i) && aggs.get(i).copied().flatten().is_none());
        }
    }
    match inst {
        Inst::Binop { op, lhs, rhs } => {
            let fp =
                super::super::ir::is_fp_comparison_op(*op) || crate::c5::ir::is_fp_arith_op(*op);
            f(*lhs, fp);
            f(*rhs, fp);
        }
        Inst::Neg(v) => f(*v, false),
        Inst::Fneg(v) => f(*v, true),
        Inst::Fma { a, b, c, .. } => {
            f(*a, true);
            f(*b, true);
            f(*c, true);
        }
        Inst::FpCast { kind, value } => f(
            *value,
            match kind {
                FpCastKind::FpToInt | FpCastKind::UFpToInt | FpCastKind::FpBits => true,
                FpCastKind::F32ToF64 => single(*value),
                FpCastKind::F64ToF32 => !single(*value),
                FpCastKind::IntToFp | FpCastKind::UIntToFp | FpCastKind::BitsFp => false,
            },
        ),
        Inst::Store {
            addr,
            value,
            kind,
            pc_rel,
            ..
        }
        | Inst::SegStore {
            addr,
            value,
            kind,
            pc_rel,
            ..
        } => {
            if !pc_rel {
                f(*addr, false);
            }
            f(*value, fp_store(*kind, *value));
        }
        Inst::StoreLocal { value, kind, .. } => f(*value, fp_store(*kind, *value)),
        Inst::Copy { value, is_fp } => f(*value, *is_fp),
        Inst::Call { call, .. } | Inst::CallExt { call, .. } => {
            let CallOperands {
                arg_aggs,
                args,
                fp_arg_mask,
                ..
            } = &**call;
            fp_args(args, fp_arg_mask, arg_aggs, f)
        }
        Inst::CallIndirect { target, call, .. } => {
            let CallOperands {
                arg_aggs,
                args,
                fp_arg_mask,
                ..
            } = &**call;
            f(*target, false);
            fp_args(args, fp_arg_mask, arg_aggs, f);
        }
        Inst::Intrinsic { kind, args }
            if super::super::op::Intrinsic::from_i64(*kind).is_some_and(|i| i.is_fp_unary()) =>
        {
            args.iter().for_each(|&a| f(a, true));
        }
        Inst::Phi { incoming, kind } => {
            for &(_, v) in incoming {
                if !super::emit_common::phi_income_reads_no_place(func, *kind, v) {
                    f(v, produces_fp_result(inst));
                }
            }
        }
        Inst::AggParts { parts, fp_mask, .. } => {
            for (k, &p) in parts.iter().enumerate() {
                f(p, fp_mask >> k & 1 != 0);
            }
        }
        Inst::Select { cond, a, b, kind } => {
            let fp = matches!(kind, LoadKind::F32 | LoadKind::F64);
            f(*cond, false);
            f(*a, fp);
            f(*b, fp);
        }
        Inst::VecSplat { value, kind, .. } => {
            let fp = match *kind {
                StoreKind::F32 => single(*value),
                StoreKind::F64 => !single(*value),
                _ => false,
            };
            f(*value, fp);
        }
        Inst::SimdVal { op, args, .. } => match crate::c5::simd::get(*op).sem {
            crate::c5::simd::Sem::ByElement(
                crate::c5::simd::Sem::Float(_, w, _) | crate::c5::simd::Sem::FloatFma(w, ..),
                _,
            ) if !args.is_empty() => {
                let last = args.len() - 1;
                for &a in &args[..last] {
                    f(a, false);
                }
                let e = args[last];
                f(e, if *w == 4 { single(e) } else { !single(e) });
            }
            _ => for_each_operand(inst, |v| f(v, false)),
        },
        _ => for_each_operand(inst, |v| f(v, false)),
    }
}

/// Take the phi incomes whose edge move reads no place off the use counts.
pub(crate) fn drop_unread_incomes(func: &FunctionSsa, use_counts: &mut alloc::sync::Arc<Vec<u32>>) {
    for (i, inst) in func.insts.iter().enumerate() {
        // Dead phis contributed no reads, even of a shared literal.
        if use_counts[i] == 0 {
            continue;
        }
        let Inst::Phi { incoming, kind } = inst else {
            continue;
        };
        for &(_, v) in incoming {
            if super::emit_common::phi_income_reads_no_place(func, *kind, v) {
                let c = &mut alloc::sync::Arc::make_mut(use_counts)[v as usize];
                *c = c.saturating_sub(1);
            }
        }
    }
}

/// The x86-64 registers some lowerings use implicitly.
const X86_RAX: u8 = 0;
const X86_RCX: u8 = 1;
const X86_RDX: u8 = 2;

/// A shift or rotate.
fn is_shift_op(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Shl | BinOp::Shr | BinOp::Shru | BinOp::Ror | BinOp::Ror32
    )
}

/// A rotate, whose variable count x86-64 reads in cl: the shifts take
/// the BMI2 `shlx` / `shrx` / `sarx` forms instead, which read the
/// count in any register.
fn is_cl_shift_op(op: BinOp) -> bool {
    matches!(op, BinOp::Ror | BinOp::Ror32)
}

/// The accumulator operand of an accumulating SIMD instruction, if any.
fn simd_accum_operand(inst: &Inst, target: Target) -> Option<ValueId> {
    match inst {
        Inst::SimdVal { op, args, .. } => {
            let row = crate::c5::simd::get(*op);
            let is_acc = match row.sem {
                crate::c5::simd::Sem::Eor3 | crate::c5::simd::Sem::Bcax => false,
                crate::c5::simd::Sem::BlendVar(_) if target.is_x86_64() => false,
                crate::c5::simd::Sem::PairAddLongAcc(..) => true,
                _ => matches!(
                    row.form,
                    crate::c5::simd::Form::Vvv | crate::c5::simd::Form::VvvI
                ),
            };
            is_acc.then(|| args.first().copied()).flatten()
        }
        _ => None,
    }
}

/// The vector operand of a lane-0 floating-point extract, which shares its
/// register number when the vector dies at the extract.
fn low_fp_extract_operand(inst: &Inst) -> Option<ValueId> {
    match *inst {
        Inst::VecExtract {
            vec,
            off: 0,
            kind: LoadKind::F32 | LoadKind::F64,
            ..
        } => Some(vec),
        _ => None,
    }
}

/// The operands x86-64 may write the result of `inst` over, in its two-address
/// forms; an `add` takes `lea`, a shift by a register BMI2's `shlx` family.
fn x86_two_address(inst: &Inst) -> [Option<ValueId>; 3] {
    let (op, lhs, rhs) = match *inst {
        Inst::Binop { op, lhs, rhs } => (op, lhs, Ok(rhs)),
        Inst::BinopI { op, lhs, rhs_imm } => (op, lhs, Err(rhs_imm)),
        // `cmov` overwrites its destination, which may hold either arm:
        // the lowering inverts the condition for the other.
        Inst::Select { a, b, kind, .. } if !matches!(kind, LoadKind::F32 | LoadKind::F64) => {
            return [Some(a), Some(b), None];
        }
        Inst::SimdVal { .. } => return [simd_accum_operand(inst, Target::LinuxX64), None, None],
        // The 132, 213 and 231 forms write any of the three operands.
        Inst::Fma { a, b, c, .. } => return [Some(c), Some(a), Some(b)],
        _ => return [None; 3],
    };
    let fits = |k: i64| i32::try_from(k).is_ok();
    match (op, rhs) {
        (BinOp::And | BinOp::Or | BinOp::Xor | BinOp::Mul, Ok(r)) => [Some(lhs), Some(r), None],
        (BinOp::Sub, Ok(_)) => [Some(lhs), None, None],
        (BinOp::Shl | BinOp::Shr | BinOp::Shru | BinOp::Ror, Err(k)) if (0..64).contains(&k) => {
            [Some(lhs), None, None]
        }
        (BinOp::Ror32, Err(k)) if (0..32).contains(&k) => [Some(lhs), None, None],
        (BinOp::Or | BinOp::Xor, Err(k)) if fits(k) => [Some(lhs), None, None],
        (BinOp::And, Err(k)) if fits(k) && k != 0xffff_ffff => [Some(lhs), None, None],
        (BinOp::Mul, Err(k)) if k > 0 && (k as u64).is_power_of_two() => [Some(lhs), None, None],
        _ => [None; 3],
    }
}

/// A division, a remainder or a high multiply, which x86-64 computes in
/// rdx:rax.
fn is_rdx_rax_op(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Div | BinOp::Divu | BinOp::Mod | BinOp::Modu | BinOp::Mulh | BinOp::Mulhu
    )
}

/// The registers x86-64's lowering of `inst` writes besides its result, as
/// a mask: rcx for a rotate or an out-of-range immediate shift, rdx:rax
/// for a division, a remainder, a high multiply and `Udiv128`, rax for
/// the `CMPXCHG` of a compare-exchange and of a bitwise read-modify-write.
pub(crate) fn x86_implicit_writes(inst: &Inst) -> u16 {
    match *inst {
        Inst::Binop { op, .. } if is_cl_shift_op(op) => 1 << X86_RCX,
        Inst::BinopI { op, rhs_imm, .. } if is_shift_op(op) && !(0..64).contains(&rhs_imm) => {
            1 << X86_RCX
        }
        Inst::Binop { op, .. } if is_rdx_rax_op(op) => (1 << X86_RAX) | (1 << X86_RDX),
        Inst::Udiv128 { .. } => (1 << X86_RAX) | (1 << X86_RDX),
        Inst::AtomicCas { .. } => 1 << X86_RAX,
        Inst::AtomicRmw { op, .. } if cmpxchg_rmw(op) => 1 << X86_RAX,
        _ => 0,
    }
}

/// Keep an atomic's result off the registers of the operands its lowering
/// reads after writing the result's register: a compare-exchange puts its
/// comparand there ahead of reading the address and the desired value,
/// and on x86-64 a read-modify-write stages its operand there ahead of
/// reading the address, and a `CMPXCHG` retry rereads the operand.
fn atomic_apart(
    func: &FunctionSsa,
    target: Target,
    node_of: &[ValueId],
    apart: &mut Vec<Vec<ValueId>>,
) {
    for (v, inst) in func.insts.iter().enumerate() {
        let (first, second) = match *inst {
            Inst::AtomicCas { addr, desired, .. } => (addr, desired),
            Inst::AtomicRmw {
                op, addr, value, ..
            } if target.is_x86_64() => (addr, if cmpxchg_rmw(op) { value } else { addr }),
            _ => continue,
        };
        if apart.is_empty() {
            apart.resize(func.insts.len(), Vec::new());
        }
        let a = node_of[v];
        for o in [first, second] {
            let b = node_of[o as usize];
            if a != b && !apart[a as usize].contains(&b) {
                apart[a as usize].push(b);
                apart[b as usize].push(a);
            }
        }
    }
}

/// Keep an accumulating SIMD instruction's result off its non-accumulator
/// operands so neither backend bounces through a scratch vector register.
fn simd_accum_apart(
    func: &FunctionSsa,
    target: Target,
    node_of: &[ValueId],
    apart: &mut Vec<Vec<ValueId>>,
) {
    let n = func.insts.len();
    for (v, inst) in func.insts.iter().enumerate() {
        let Inst::SimdVal { args, .. } = inst else {
            continue;
        };
        let Some(acc) = simd_accum_operand(inst, target) else {
            continue;
        };
        if (acc as usize) >= n || args.len() < 2 {
            continue;
        }
        if apart.is_empty() {
            apart.resize(n, Vec::new());
        }
        let (a, tied) = (node_of[v], node_of[acc as usize]);
        for &arg in &args[1..] {
            if (arg as usize) >= n {
                continue;
            }
            let b = node_of[arg as usize];
            if a != b && b != tied && !apart[a as usize].contains(&b) {
                apart[a as usize].push(b);
                apart[b as usize].push(a);
            }
        }
    }
}

/// Keep intervening pure defs off the stored register of a pairable AArch64
/// store so the emitter can sink the first store into `stp`.
fn a64_store_pair_apart(
    func: &FunctionSsa,
    use_counts: &[u32],
    imm_store: &[bool],
    node_of: &[ValueId],
    apart: &mut Vec<Vec<ValueId>>,
) {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Base {
        Addr(ValueId),
        Local,
    }
    let pair_store = |v: ValueId| -> Option<(Base, i64, StoreKind, i64, ValueId)> {
        if use_counts[v as usize] != 0 {
            return None;
        }
        let width = |kind: StoreKind, value: ValueId| -> Option<i64> {
            match kind {
                StoreKind::I64 | StoreKind::F64 => Some(8),
                StoreKind::I32 => Some(4),
                StoreKind::F32 if func.is_f32(value) => Some(4),
                _ => None,
            }
        };
        match func.insts[v as usize] {
            Inst::Store {
                addr,
                disp,
                value,
                kind,
                volatile: false,
                align: 0,
                pc_rel: false,
            } => Some((
                Base::Addr(addr),
                i64::from(disp),
                kind,
                width(kind, value)?,
                value,
            )),
            Inst::StoreLocal {
                off,
                disp,
                value,
                kind,
                volatile: false,
                ..
            } => Some((
                Base::Local,
                off + i64::from(disp),
                kind,
                width(kind, value)?,
                value,
            )),
            _ => None,
        }
    };
    let is_pure = |inst: &Inst| match inst {
        Inst::Imm(_)
        | Inst::ImmData(_)
        | Inst::ImmCode(_)
        | Inst::ImmExtCode(_)
        | Inst::LocalAddr(_)
        | Inst::Copy { .. }
        | Inst::Extend { .. }
        | Inst::Neg(_)
        | Inst::Fneg(_)
        | Inst::Bswap { .. }
        | Inst::BitCount { .. }
        | Inst::BitField { .. }
        | Inst::ShiftOp { .. }
        | Inst::MulAdd { .. }
        | Inst::Fma { .. }
        | Inst::Select { .. } => true,
        Inst::Binop { op, .. } | Inst::BinopI { op, .. } => {
            !matches!(op, BinOp::Div | BinOp::Mod | BinOp::Divu | BinOp::Modu)
        }
        _ => false,
    };
    let n = func.insts.len();
    for block in &func.blocks {
        let end = block.inst_range.end;
        for v1 in block.inst_range.clone() {
            if imm_store[v1 as usize] {
                continue;
            }
            let Some((base1, off1, kind1, w1, val1)) = pair_store(v1) else {
                continue;
            };
            let limit = end.min(v1 + 7);
            for v2 in (v1 + 1)..limit {
                if let Some((base2, off2, kind2, w2, _)) = pair_store(v2) {
                    if base1 == base2 && kind1 == kind2 && w1 == w2 && (off2 - off1).abs() == w1 {
                        let min_off = off1.min(off2);
                        let in_range = match base1 {
                            Base::Addr(_) => {
                                min_off % w1 == 0 && (-64..64).contains(&(min_off / w1))
                            }
                            Base::Local => min_off % w1 == 0,
                        };
                        if in_range {
                            if apart.is_empty() {
                                apart.resize(n, Vec::new());
                            }
                            let a = node_of[val1 as usize];
                            for u in (v1 + 1)..v2 {
                                if produces_value(&func.insts[u as usize]) {
                                    let b = node_of[u as usize];
                                    if a != b && !apart[a as usize].contains(&b) {
                                        apart[a as usize].push(b);
                                        apart[b as usize].push(a);
                                    }
                                }
                            }
                        }
                    }
                    break;
                }
                if !is_pure(&func.insts[v2 as usize]) {
                    break;
                }
            }
        }
    }
}

/// Each value output of an asm statement, and each input carrying a value
/// into a register, with its register in `op_reg`.
pub(crate) fn asm_operand_hints(
    func: &FunctionSsa,
    asm: &crate::c5::ir::AsmBlock,
    args: &[ValueId],
    site: ValueId,
    op_reg: &[Option<u8>],
) -> Vec<(ValueId, u8)> {
    use crate::c5::ir::AsmConstraint as C;
    let inputs = asm
        .operands
        .iter()
        .zip(args)
        .enumerate()
        .filter(|(_, (op, _))| {
            !op.is_output
                && !op.static_arg
                && matches!(
                    op.constraint,
                    C::Reg | C::Fixed(_) | C::Match(_) | C::RegOrImm { .. } | C::Fp
                )
        })
        .map(|(i, (_, &a))| (i, a));
    func.asm_output_values(site)
        .into_iter()
        .chain(inputs)
        .filter(|&(_, v)| v != NO_VALUE)
        .filter_map(|(i, v)| op_reg.get(i).copied().flatten().map(|r| (v, r)))
        .collect()
}

/// Hint staged asm operands to their registers ([`asm_operand_hints`]).
fn populate_asm_operand_hints(
    func: &FunctionSsa,
    target: Target,
    fixed: FixedRegs,
    hints: &mut [Option<u8>],
) {
    for (site, inst) in func.insts.iter().enumerate() {
        let Inst::InlineAsm { asm, args } = inst else {
            continue;
        };
        let site = site as ValueId;
        let outs = if target.is_aarch64() {
            super::super::aarch64::emit::asm_staged_hints(func, asm, args, site, fixed)
        } else {
            super::super::x86_64::emit::asm_staged_hints(func, asm, args, site, fixed, target)
        };
        for (v, r) in outs {
            hints[v as usize].get_or_insert(r);
        }
    }
}

/// Keep a bound x86-64 inline asm statement's read-write output off its
/// other inputs' registers, which its input's move would copy aside first.
fn asm_rw_apart(
    func: &FunctionSsa,
    target: Target,
    fixed: FixedRegs,
    node_of: &[ValueId],
    apart: &mut Vec<Vec<ValueId>>,
) {
    use crate::c5::ir::AsmConstraint;
    for (site, inst) in func.insts.iter().enumerate() {
        let Inst::InlineAsm { asm, args } = inst else {
            continue;
        };
        let Some((k, v)) = func
            .asm_output_values(site as ValueId)
            .into_iter()
            .find(|&(k, v)| asm.operands[k].is_rw && v != NO_VALUE)
        else {
            continue;
        };
        if !super::super::x86_64::emit::asm_binds_directly(func, asm, args, fixed, target) {
            continue;
        }
        if apart.is_empty() {
            apart.resize(func.insts.len(), Vec::new());
        }
        let (a, tied) = (node_of[v as usize], node_of[args[k] as usize]);
        for (op, &arg) in asm.operands.iter().zip(args) {
            if op.is_output || op.static_arg || matches!(op.constraint, AsmConstraint::Imm) {
                continue;
            }
            let b = node_of[arg as usize];
            if a != b && b != tied && !apart[a as usize].contains(&b) {
                apart[a as usize].push(b);
                apart[b as usize].push(a);
            }
        }
    }
}

/// Per value: an `Imm` placed in the register an earlier `Imm` of the same
/// constant in its block was placed in, with only instructions between
/// whose lowering writes no register but its result's, none of them that
/// one: the register still holds the constant. Also a zero only the
/// inserts of a lane of 4 bytes or more at byte 0 read, as their vector:
/// their lowering clears the bytes above the lane and reads no zero.
fn imm_already_held(
    func: &FunctionSsa,
    places: &[Place],
    use_counts: &[u32],
    target: Target,
) -> Vec<bool> {
    let mut held = vec![false; func.insts.len()];
    let mut base_reads = vec![0u32; func.insts.len()];
    for (i, inst) in func.insts.iter().enumerate() {
        if let Inst::VecInsert {
            vec, off: 0, kind, ..
        } = *inst
            && use_counts.get(i).copied().unwrap_or(0) > 0
            && matches!(
                kind,
                StoreKind::I32 | StoreKind::F32 | StoreKind::I64 | StoreKind::F64 | StoreKind::V128
            )
            && let Some(n) = base_reads.get_mut(vec as usize)
        {
            *n += 1;
        }
    }
    let place = |v: usize| places.get(v).copied().unwrap_or(Place::None);
    for block in &func.blocks {
        // The registers known to hold a constant, with it.
        let mut known: Vec<(u8, i64)> = Vec::new();
        for v in block.inst_range.clone().map(|v| v as usize) {
            let inst = &func.insts[v];
            if use_counts.get(v).copied().unwrap_or(0) == 0 && inst.is_pure() {
                continue;
            }
            if matches!(inst, Inst::Imm(0)) && base_reads[v] > 0 && base_reads[v] == use_counts[v] {
                held[v] = true;
                continue;
            }
            if let (&Inst::Imm(k), Place::IntReg(r)) = (inst, place(v)) {
                held[v] = known.contains(&(r, k));
                known.retain(|e| e.0 != r);
                known.push((r, k));
                continue;
            }
            let quiet = matches!(
                inst,
                Inst::ImmData(_)
                    | Inst::ImmCode(_)
                    | Inst::LocalAddr(_)
                    | Inst::Load { .. }
                    | Inst::LoadLocal { .. }
                    | Inst::LoadIndexed { .. }
                    | Inst::Store { .. }
                    | Inst::StoreLocal { .. }
                    | Inst::StoreIndexed { .. }
                    | Inst::Binop { .. }
                    | Inst::BinopI { .. }
                    | Inst::Extend { .. }
                    | Inst::Copy { .. }
                    | Inst::Neg(_)
                    | Inst::Select { .. }
            ) || inst.is_lifetime_marker();
            if !quiet {
                known.clear();
                continue;
            }
            let implicit = if target.is_x86_64() {
                x86_implicit_writes(inst)
            } else {
                0
            };
            let written = match place(v) {
                Place::IntReg(r) => Some(r),
                _ => None,
            };
            known.retain(|&(r, _)| Some(r) != written && u64::from(implicit) >> r & 1 == 0);
        }
    }
    held
}

/// The immediate an x86-64 locked operation on `width` bytes encodes for
/// the `Imm` `value`: its low bytes, sign-extended from 32 bits at 8.
pub(crate) fn atomic_immediate(func: &FunctionSsa, value: ValueId, width: u8) -> Option<i32> {
    let Some(&Inst::Imm(k)) = func.insts.get(value as usize) else {
        return None;
    };
    match width {
        1 => Some(k as i8 as i32),
        2 => Some(k as i16 as i32),
        4 => Some(k as i32),
        _ => i32::try_from(k).ok(),
    }
}

/// Whether x86-64 lowers a read-modify-write of `op` whose prior contents
/// are read as a `CMPXCHG` retry: the bitwise operators, which have no
/// fetching locked form.
pub(crate) fn cmpxchg_rmw(op: AtomicRmwOp) -> bool {
    matches!(op, AtomicRmwOp::And | AtomicRmwOp::Or | AtomicRmwOp::Xor)
}

/// x86-64 register preferences the colorer honors among free caller-saved
/// registers. `apart[root]` keeps the result of a non-commutative `op dst,
/// rhs` (`sub`, `subsd`, `divsd`, a rotate) off the register of `rhs`, which
/// the emitter would copy aside first. A rotate reads a register count in
/// cl: the count is hinted to rcx, and `avoid[v]` holds rcx for the
/// rotate's result and operand. A division takes its dividend in rax and
/// leaves the quotient there and the remainder in rdx, which the hints
/// follow; its divisor avoids rdx:rax. The values live across an
/// instruction avoid the registers it writes
/// ([`x86_implicit_writes`]), a count excepted for rcx.
fn x86_preferences(
    func: &FunctionSsa,
    liveness: &super::liveness::Liveness,
    node_of: &[ValueId],
    depth: &[u32],
    hints: &mut [Option<u8>],
) -> (Vec<Vec<ValueId>>, Vec<u64>, Vec<u64>) {
    let n = func.insts.len();
    let binop = |inst: &Inst| match *inst {
        Inst::Binop { op, lhs, rhs } if (lhs as usize) < n && (rhs as usize) < n => {
            Some((op, lhs, rhs))
        }
        _ => None,
    };
    let mut is_count = vec![false; n];
    let mut udiv_divisors: Vec<ValueId> = Vec::new();
    for (v, inst) in func.insts.iter().enumerate() {
        // A `CMPXCHG` leaves the prior contents in rax; `div` reads rdx:rax.
        // A result's fixed register outranks a reader's hint: either saves
        // one move, and only the result's can always be taken.
        match *inst {
            Inst::AtomicCas { .. } => {
                hints[v] = Some(X86_RAX);
            }
            Inst::Udiv128 { hi, lo, divisor }
                if [hi, lo, divisor].iter().all(|&o| (o as usize) < n) =>
            {
                hints[v] = Some(X86_RAX);
                hints[lo as usize].get_or_insert(X86_RAX);
                hints[hi as usize].get_or_insert(X86_RDX);
                udiv_divisors.push(divisor);
            }
            Inst::AtomicRmw { op, .. } if cmpxchg_rmw(op) => {
                hints[v] = Some(X86_RAX);
            }
            _ => {}
        }
        let Some((op, lhs, rhs)) = binop(inst) else {
            continue;
        };
        if is_cl_shift_op(op) {
            is_count[rhs as usize] = true;
            hints[rhs as usize].get_or_insert(X86_RCX);
        } else if is_rdx_rax_op(op) {
            hints[lhs as usize].get_or_insert(X86_RAX);
            let high = matches!(op, BinOp::Mod | BinOp::Modu | BinOp::Mulh | BinOp::Mulhu);
            hints[v] = Some(if high { X86_RDX } else { X86_RAX });
        }
    }
    let mut apart: Vec<Vec<ValueId>> = vec![Vec::new(); n];
    let mut avoid: Vec<u64> = vec![0; n];
    let rcx = 1u64 << X86_RCX;
    let rdx_rax = (1u64 << X86_RAX) | (1u64 << X86_RDX);
    let mut keep_out = |u: ValueId, regs: u64| {
        let regs = if is_count[u as usize] {
            regs & !rcx
        } else {
            regs
        };
        if !produces_fp_result(&func.insts[u as usize]) {
            avoid[u as usize] |= regs;
        }
    };
    for &d in &udiv_divisors {
        keep_out(d, rdx_rax);
    }
    for (v, inst) in func.insts.iter().enumerate() {
        let Some((op, lhs, rhs)) = binop(inst) else {
            continue;
        };
        if is_rdx_rax_op(op) {
            keep_out(rhs, rdx_rax);
        }
        if !is_cl_shift_op(op) && !matches!(op, BinOp::Sub | BinOp::Fsub | BinOp::Fdiv) {
            continue;
        }
        let (a, b) = (node_of[v], node_of[rhs as usize]);
        if a != b && !apart[a as usize].contains(&b) {
            apart[a as usize].push(b);
            apart[b as usize].push(a);
        }
        if is_cl_shift_op(op) {
            keep_out(v as ValueId, rcx);
            keep_out(lhs, rcx);
        }
    }
    let writes = |inst: &Inst| x86_implicit_writes(inst) != 0;
    let block_of = crate::c5::codegen::passes::constfold_branch::block_index(func);
    let mut in_loop: Vec<u64> = vec![0; n];
    for (site, live) in liveness.values_live_after(func, &writes) {
        let regs = u64::from(x86_implicit_writes(&func.insts[site as usize]));
        let looped = (block_of.get(site as usize))
            .and_then(|&b| depth.get(b as usize))
            .is_some_and(|&d| d > 0);
        for u in live {
            keep_out(u, regs);
            if looped && !produces_fp_result(&func.insts[u as usize]) {
                in_loop[u as usize] |= regs;
            }
        }
    }
    (apart, avoid, in_loop)
}

/// Floating-point scratch registers the emit pass needs: two operand
/// reloads, and on AArch64 a third for the fused multiply-add.
pub(crate) const FP_SCRATCH_COUNT: usize = 3;

/// The [`FP_SCRATCH_COUNT`] entries `target`'s lowering writes: x86-64
/// forms a spilled fused multiply-add in the second.
fn fp_scratch_count(target: Target) -> usize {
    if target.is_x86_64() {
        2
    } else {
        FP_SCRATCH_COUNT
    }
}
/// `RegBanks::fp_scratch` entry left when `-ffixed-` reserved every
/// candidate; a function that needs it is refused at the emit.
pub(crate) const NO_FP_SCRATCH: u8 = u8::MAX;

/// Registers the allocator may hand out for one compilation: the
/// target's banks minus the `-ffixed-` reservations. The emit pass keys
/// off this to map allocator indices to encoding bits.
#[derive(Debug, Clone)]
pub(crate) struct RegBanks {
    /// Callee-saved GPRs available for general use (excluding
    /// fp, lr, sp, scratch).
    pub callee_gprs: Vec<u8>,
    /// Caller-saved GPRs available. Live ranges that cross a
    /// call instruction must NOT be assigned here -- the
    /// allocator spills them to memory instead.
    pub caller_gprs: Vec<u8>,
    /// Callee-saved FP regs the allocator may use. AAPCS64 marks
    /// d8..d15 callee-saved; Win64 marks xmm6..xmm15 non-volatile and
    /// the x86_64 prologue/epilogue save and restore the full 128
    /// bits of each one the body uses. SysV AMD64 marks no xmm
    /// callee-saved.
    pub callee_fprs: Vec<u8>,
    /// Caller-saved FP regs (d0..d7 on aarch64; xmm0..xmm15 on
    /// x86_64).
    pub caller_fprs: Vec<u8>,
    /// FP registers the emit pass writes within one instruction's
    /// lowering, outside every bank; see [`FP_SCRATCH_COUNT`].
    pub fp_scratch: [u8; FP_SCRATCH_COUNT],
    /// A callee-saved FP register preserves only its low 64 bits
    /// across a call (AAPCS64 6.1.2), so a 128-bit value live across
    /// one cannot take the callee bank. False where the convention
    /// preserves the whole register, Win64 xmm6..xmm15 included.
    pub callee_fpr_low64_only: bool,
    /// What a callee-saved register costs in [`cost_weights`] units: the
    /// prologue's save and the epilogue's restore, once per call of the
    /// function. AArch64 saves the registers in pairs, so each costs half.
    pub open_cost: u64,
    /// The coloring is repeated with each callee-saved register whose
    /// holders' spills cost less than its opening withheld (x86-64), so a
    /// node may open one at no cost of its own.
    pub withholds: bool,
}

impl RegBanks {
    /// The banks with nothing reserved.
    pub fn for_target(target: Target) -> Self {
        Self::new(target, FixedRegs::NONE)
    }

    /// The target's banks minus `fixed`. The FP scratch takes the first
    /// unreserved candidates of the target's row, and the row's other
    /// volatile registers join the caller-saved bank; when fewer than
    /// [`FP_SCRATCH_COUNT`] remain it takes the callee-saved FP bank's
    /// tail out of the bank, and the prologue saves what the body
    /// touches ([`fp_scratch_demand`]). What is still missing is
    /// [`NO_FP_SCRATCH`].
    pub fn new(target: Target, fixed: FixedRegs) -> Self {
        Self::with_fp_saved(target, fixed, |r| fp_callee_saved(target, r))
    }

    /// With the frame pointer (`rbp` on x86-64, `x29` on Linux AArch64) as a
    /// callee-saved register where `func` keeps no frame pointer
    /// (`FunctionSsa::frees_rbp`) and `-ffixed-` leaves it.
    pub(crate) fn with_free_rbp(
        mut self,
        func: &FunctionSsa,
        target: Target,
        fixed: FixedRegs,
    ) -> Self {
        if !func.frees_rbp {
            return self;
        }
        if target.is_x86_64() {
            if !fixed.has_gpr(5) {
                let pos = self
                    .callee_gprs
                    .iter()
                    .position(|&r| r >= 8)
                    .unwrap_or(self.callee_gprs.len());
                self.callee_gprs.insert(pos, 5);
            }
        } else if target == Target::LinuxAarch64 && !fixed.has_gpr(29) {
            self.callee_gprs.push(29);
        }
        self
    }

    /// The banks of an SVE-PCS function that reaches no code of another
    /// standard: z16-z23 are callee-saved as z8-z15 are (AAPCS64 6.1.3), so
    /// z24-z31 come first after z0-z7. A base-PCS callee may change z16-z31.
    pub fn sve_pcs(target: Target, fixed: FixedRegs) -> Self {
        Self::with_fp_saved(target, fixed, |r| (8..=23).contains(&r))
    }

    /// The banks where `fp_saved` names the callee-saved FP registers.
    fn with_fp_saved(target: Target, fixed: FixedRegs, fp_saved: impl Fn(u8) -> bool) -> Self {
        let rows = Rows::for_target(target);
        let keep = |bank: &[u8], reserved: fn(FixedRegs, u8) -> bool| -> Vec<u8> {
            bank.iter()
                .copied()
                .filter(|&r| !reserved(fixed, r))
                .collect()
        };
        let mut callee_fprs = keep(rows.callee_fprs, FixedRegs::has_fpr);
        let mut caller_fprs = keep(rows.caller_fprs, FixedRegs::has_fpr);
        let mut fp_scratch = [NO_FP_SCRATCH; FP_SCRATCH_COUNT];
        let count = fp_scratch_count(target);
        let mut n = 0usize;
        for r in rows
            .fp_scratch
            .iter()
            .copied()
            .filter(|&r| !fixed.has_fpr(r))
        {
            if n < count {
                fp_scratch[n] = r;
                n += 1;
            } else if !fp_saved(r) {
                caller_fprs.push(r);
            } else if !callee_fprs.contains(&r) {
                callee_fprs.push(r);
            }
        }
        while n < count {
            let Some(r) = callee_fprs.pop() else { break };
            fp_scratch[n] = r;
            n += 1;
        }
        let mut caller_gprs = keep(rows.caller_gprs, FixedRegs::has_gpr);
        if target.is_x86_64() && scratch_pair_first() {
            caller_gprs.sort_by_key(|r| !X86_SCRATCH_PAIR.contains(r));
        }
        Self {
            callee_gprs: keep(rows.callee_gprs, FixedRegs::has_gpr),
            caller_gprs,
            callee_fprs,
            caller_fprs,
            fp_scratch,
            callee_fpr_low64_only: !target.is_x86_64(),
            open_cost: if target.is_aarch64() { 1 } else { 2 } * (FREQ_ONE + STATIC_COST),
            withholds: target.is_x86_64(),
        }
    }
}

/// True when the target's ABI requires a callee to preserve FP register
/// `r`: d8..d15 under AAPCS64, xmm6..xmm15 under Win64, none under
/// System V.
pub(crate) fn fp_callee_saved(target: Target, r: u8) -> bool {
    match target {
        Target::MacOSAarch64 | Target::LinuxAarch64 | Target::WindowsAarch64 => {
            (8..=15).contains(&r)
        }
        Target::WindowsX64 => (6..=15).contains(&r),
        Target::LinuxX64 => false,
    }
}

/// Whether a callee-saved FP register of `target` keeps a value of `width`
/// across a call: Win64 saves the whole of xmm6..xmm15, AAPCS64 the low 64
/// bits of v8..v15, System V none, and no convention a wider register.
pub(crate) fn callee_saved_keeps(target: Target, width: VecWidth) -> bool {
    match width {
        VecWidth::Scalar => (0..32).any(|r| fp_callee_saved(target, r)),
        VecWidth::V128 => target == Target::WindowsX64,
        _ => false,
    }
}

/// `row`'s callee-saved `(gpr, fpr)` masks less the `-ffixed-` registers.
fn preserved_regs(row: Target, fixed: FixedRegs) -> (u32, u32) {
    let gpr = Rows::for_target(row)
        .callee_gprs
        .iter()
        .fold(0u32, |m, &r| m | 1 << r);
    let fpr = (0..u32::BITS as u8)
        .filter(|&r| fp_callee_saved(row, r))
        .fold(0u32, |m, r| m | 1 << r);
    (gpr & !fixed.gpr, fpr & !fixed.fpr)
}

/// The `(gpr, fpr)` masks a naked function's code leaves alone: the
/// callee-saved ones, which no prologue saves, and those its arguments
/// arrive in, every one if variadic, with al (AMD64 psABI 3.5.7).
pub(crate) fn naked_kept_regs(func: &FunctionSsa, target: Target) -> (u32, u32) {
    use crate::c5::codegen::ArgPlacement as P;
    let row = target.abi_row(func.conv);
    let abi = row.abi();
    let (mut gpr, mut fpr) = preserved_regs(row, FixedRegs::NONE);
    let int_mask = |regs: &[u8]| regs.iter().fold(0u32, |m, &r| m | 1 << r);
    if func.is_variadic {
        gpr |= int_mask(abi.int_arg_regs) | u32::from(row == Target::LinuxX64);
        fpr |= (1u32 << if abi.position_indexed_args { 4 } else { 8 }) - 1;
    }
    if func.indirect_result_slot != 0 {
        gpr |= if target.is_aarch64() {
            1 << 8
        } else {
            int_mask(&abi.int_arg_regs[..1])
        };
    }
    for p in super::emit_common::param_placements_common(func, abi) {
        match p {
            P::IntReg(r) => gpr |= 1 << r,
            P::FpReg(r) => fpr |= 1 << r,
            P::StructRegs { regs, n, .. } => {
                for c in &regs[..n as usize] {
                    *if c.is_fp { &mut fpr } else { &mut gpr } |= 1 << c.reg;
                }
            }
            _ => {}
        }
    }
    (gpr, fpr)
}

/// The registers of `kept`'s preserved set that the call `inst` may change:
/// those its callee's convention leaves volatile (AMD64 psABI 3.2.1).
pub(crate) fn call_clobbers(
    inst: &Inst,
    target: Target,
    kept: Target,
    fixed: FixedRegs,
) -> (u32, u32) {
    let Some(conv) = inst.call_conv() else {
        return (0, 0);
    };
    let callee = target.abi_row(conv);
    if callee == kept {
        return (0, 0);
    }
    let (kg, kf) = preserved_regs(kept, fixed);
    let (cg, cf) = preserved_regs(callee, fixed);
    (kg & !cg, kf & !cf)
}

/// The registers of `kept`'s preserved set one of the calls may change; under
/// `general_regs_only`, of the vector registers only the marshal's.
fn call_saves(func: &FunctionSsa, target: Target, kept: Target, fixed: FixedRegs) -> (u32, u32) {
    if func.is_naked {
        return (0, 0);
    }
    func.insts.iter().fold((0, 0), |(g, f), inst| {
        let (cg, mut cf) = call_clobbers(inst, target, kept, fixed);
        if func.general_regs_only {
            cf &= (1u32 << fp_arg_count(inst).min(8)) - 1;
        }
        (g | cg, f | cf)
    })
}

/// Per phi-class root, the [`call_clobbers`] of the calls the value lives
/// across.
fn call_forbid_masks(
    func: &FunctionSsa,
    liveness: &super::liveness::Liveness,
    target: Target,
    fixed: FixedRegs,
    node_of: &[ValueId],
) -> Vec<(u32, u32)> {
    let clobbers = |inst: &Inst| call_clobbers(inst, target, target, fixed);
    let is_site = |inst: &Inst| clobbers(inst) != (0, 0);
    if !func.insts.iter().any(is_site) {
        return Vec::new();
    }
    let mut out = alloc::vec![(0u32, 0u32); func.insts.len()];
    for (site, live) in liveness.values_live_after(func, &is_site) {
        let (gpr, fpr) = clobbers(&func.insts[site as usize]);
        for v in live {
            let entry = &mut out[node_of[v as usize] as usize];
            entry.0 |= gpr;
            entry.1 |= fpr;
        }
    }
    out
}

/// The values in [`X86_SCRATCH_PAIR`] at the x86-64 sites whose lowering
/// would find fewer than two scratch registers ([`scratch_room`]): an
/// instruction's operands and result, the phi moves of an edge that stage
/// through scratch, the parameters an entry places. Kept off the pair,
/// they leave it to the site, which then borrows it at worst. With `broad`,
/// every integer value a starved instruction reads or writes, whatever its
/// place.
fn x86_scratch_starved(
    func: &FunctionSsa,
    target: Target,
    alloc: &Allocation,
    sites: &ScratchSites,
    broad: bool,
) -> Vec<ValueId> {
    let in_pair = |v: ValueId| matches!(alloc.places.get(v as usize), Some(Place::IntReg(r)) if X86_SCRATCH_PAIR.contains(r));
    let starved = |order: &[u8], touched: u16| scratch_room(order, sites.writable, touched) < 2;
    let int = |u: ValueId| {
        (u as usize) < func.insts.len() && !alloc.is_fp_value(&func.insts[u as usize], u)
    };
    let kept = |u: ValueId| if broad { int(u) } else { in_pair(u) };
    let tls = tls_addr_is_call(target, func);
    let mut out = Vec::new();
    for (v, inst) in func.insts.iter().enumerate() {
        let v = v as ValueId;
        if matches!(inst, Inst::Phi { .. })
            || is_call_site(inst, tls)
            || super::emit_common::is_dead_pure(func, v, alloc)
            || !starved(&X86_SCRATCH_ORDER, sites.masks.touched[v as usize])
        {
            continue;
        }
        if produces_value(inst) && kept(v) {
            out.push(v);
        }
        for_each_operand(inst, |op| {
            if kept(op) {
                out.push(op);
            }
            if matches!(
                func.insts.get(op as usize),
                Some(Inst::Load { .. } | Inst::LoadIndexed { .. })
            ) && alloc.use_counts.get(op as usize) == Some(&1)
            {
                for_each_operand(&func.insts[op as usize], |w| {
                    if kept(w) {
                        out.push(w);
                    }
                });
            }
        });
    }
    let reg = |v: ValueId| match alloc.places.get(v as usize) {
        Some(&Place::IntReg(r)) => 1u16 << r,
        _ => 0,
    };
    for b in 0..func.blocks.len() {
        let b = b as crate::c5::ir::BlockId;
        let (staged, moved) = super::super::x86_64::emit::edge_moves_of(func, alloc, b);
        let touched = moved.iter().fold(0, |m, &v| m | reg(v));
        if staged && starved(&X86_MOVE_ORDER, touched) {
            out.extend(moved.into_iter().filter(|&v| in_pair(v)));
        }
    }
    let args = target.abi_for(func.conv).int_arg_regs;
    let params: Vec<ValueId> = (0..func.insts.len() as ValueId)
        .filter(|&v| {
            matches!(
                func.insts[v as usize],
                Inst::ParamRef { .. } | Inst::ParamPart { .. }
            )
        })
        .collect();
    let touched = params
        .iter()
        .fold(args.iter().fold(0u16, |m, &r| m | 1 << r), |m, &v| {
            m | reg(v)
        });
    if starved(&X86_MOVE_ORDER, touched) {
        out.extend(params.into_iter().filter(|&v| in_pair(v)));
    }
    out
}

/// The values in [`X86_SCRATCH_PAIR`] that an instruction inside a loop
/// would borrow the register of: one reading or writing a spill slot, which
/// stages through scratch, where no two scratch registers are free. A
/// borrow there stores and reloads on every iteration; kept off the pair,
/// the value leaves the pair to the staging, as with 13 registers. With
/// `broad`, every integer value living through such a site.
fn x86_scratch_borrowed_in_loops(
    func: &FunctionSsa,
    target: Target,
    alloc: &Allocation,
    sites: &ScratchSites,
    broad: bool,
    depth: &[u32],
) -> Vec<ValueId> {
    let tls = tls_addr_is_call(target, func);
    let block_of = crate::c5::codegen::passes::constfold_branch::block_index(func);
    let spilled = |v: ValueId| matches!(alloc.places.get(v as usize), Some(Place::Spill(_)));
    let mut sites_in: Vec<(ValueId, u16)> = Vec::new();
    for (v, inst) in func.insts.iter().enumerate() {
        let looped = (block_of.get(v))
            .and_then(|&b| depth.get(b as usize))
            .is_some_and(|&d| d > 0);
        let through = sites.masks.through[v];
        if !looped
            || matches!(inst, Inst::Phi { .. })
            || is_call_site(inst, tls)
            || super::emit_common::is_dead_pure(func, v as ValueId, alloc)
            || scratch_room(
                &X86_SCRATCH_ORDER,
                sites.writable,
                sites.masks.touched[v] | through,
            ) >= 2
        {
            continue;
        }
        let mut stages = spilled(v as ValueId);
        for_each_operand(inst, |op| stages |= spilled(op));
        let pair = X86_SCRATCH_PAIR.iter().fold(0u16, |m, &r| m | 1 << r) & through;
        if stages && pair != 0 {
            sites_in.push((v as ValueId, pair));
        }
    }
    // A value lives over `[v, last_use[v]]` (`Allocation::last_use`).
    let mut out = Vec::new();
    for (u, inst) in func
        .insts
        .iter()
        .enumerate()
        .filter(|_| !sites_in.is_empty())
    {
        if !produces_value(inst) || alloc.is_fp_value(inst, u as ValueId) {
            continue;
        }
        let held = match alloc.places[u] {
            Place::IntReg(r) if X86_SCRATCH_PAIR.contains(&r) => 1u16 << r,
            _ if broad => u16::MAX,
            _ => continue,
        };
        let end = alloc.last_use.get(u).copied().unwrap_or(0);
        let next = sites_in.partition_point(|&(v, _)| v <= u as ValueId);
        if (sites_in[next..].iter())
            .take_while(|&&(v, _)| v <= end)
            .any(|&(_, pair)| pair & held != 0)
        {
            out.push(u as ValueId);
        }
    }
    out
}

/// How many registers of `order` an x86-64 site may take as scratch:
/// writable, and neither read nor written by the site.
pub(crate) fn scratch_room(order: &[u8], writable: u16, touched: u16) -> usize {
    order
        .iter()
        .filter(|&&r| writable >> r & 1 != 0 && touched >> r & 1 == 0)
        .count()
}

/// x86-64 values kept off [`X86_SCRATCH_PAIR`] where a lowering takes
/// that pair as scratch and cannot borrow it from a value: the operands of
/// a call, whose marshal moves rsp before it stages; the operands and
/// outputs of an inline-asm statement and the values live across it, whose
/// lowering stages through the pair; and the values live out of a block
/// whose terminator jumps through a register, and its operands, as no code
/// runs past the jump to give a borrowed register back.
fn x86_scratch_pair_forbid(
    func: &FunctionSsa,
    liveness: &super::liveness::Liveness,
    target: Target,
) -> Vec<bool> {
    if !target.is_x86_64() {
        return Vec::new();
    }
    let n = func.insts.len();
    let tls = tls_addr_is_call(target, func);
    let mut out = vec![false; n];
    let mark = |v: ValueId, out: &mut Vec<bool>| {
        if (v as usize) < n {
            out[v as usize] = true;
        }
    };
    for (v, inst) in func.insts.iter().enumerate() {
        if is_call_site(inst, tls) || matches!(inst, Inst::InlineAsm { .. }) {
            for_each_operand(inst, |op| {
                mark(op, &mut out);
                // A call reads an aggregate argument's parts in place.
                if let Some(parts @ Inst::AggParts { .. }) = func.insts.get(op as usize) {
                    for_each_operand(parts, |p| mark(p, &mut out));
                }
            });
        }
        if matches!(inst, Inst::AsmOut { .. }) {
            mark(v as ValueId, &mut out);
        }
    }
    let asm = |inst: &Inst| matches!(inst, Inst::InlineAsm { .. });
    for (_, live) in liveness.values_live_after(func, &asm) {
        for u in live {
            mark(u, &mut out);
        }
    }
    for (b, blk) in func.blocks.iter().enumerate() {
        if matches!(
            blk.terminator,
            Terminator::JumpTable { .. } | Terminator::GotoIndirect { .. }
        ) {
            liveness
                .block_liveness()
                .for_each_live_out(b as crate::c5::ir::BlockId, |v| mark(v, &mut out));
            blk.terminator.for_each_operand(|v| mark(v, &mut out));
        }
    }
    out
}

/// Each call with the values live across it, for the saves around calls;
/// empty where the function may not save around one: it calls a
/// returns-twice function, has a `__try` region, or has no frame.
fn call_crossings(
    func: &FunctionSsa,
    liveness: &super::liveness::Liveness,
    target: Target,
) -> Vec<(ValueId, Vec<ValueId>)> {
    if func.has_returns_twice_call || func.has_seh() || func.is_naked {
        return Vec::new();
    }
    let tls = tls_addr_is_call(target, func);
    liveness.values_live_after(func, &|inst: &Inst| is_call_site(inst, tls))
}

/// Per phi-class root, the result registers the `RetPart`s of a call it
/// lives across read: a save around that call is restored into its
/// register before they are read.
fn ret_part_crossing_forbid(
    func: &FunctionSsa,
    target: Target,
    crossings: &[(ValueId, Vec<ValueId>)],
    node_of: &[ValueId],
) -> Vec<(u64, u64)> {
    let read = ret_part_reads(func, target);
    if read.is_empty() {
        return Vec::new();
    }
    let mut out = alloc::vec![(0u64, 0u64); func.insts.len()];
    for (site, live) in crossings {
        if let Some(&(gpr, fpr)) = read.get(site) {
            for &v in live {
                let entry = &mut out[node_of[v as usize] as usize];
                entry.0 |= gpr;
                entry.1 |= fpr;
            }
        }
    }
    out
}

/// Per call followed by `RetPart`s, the result registers they read, as
/// integer and floating-point masks.
fn ret_part_reads(func: &FunctionSsa, target: Target) -> BTreeMap<ValueId, (u64, u64)> {
    let tls = tls_addr_is_call(target, func);
    let mut read: BTreeMap<ValueId, (u64, u64)> = BTreeMap::new();
    for block in &func.blocks {
        let mut site = None;
        for v in block.inst_range.clone() {
            let inst = &func.insts[v as usize];
            if is_call_site(inst, tls) {
                site = Some(v);
            } else if let (Some(s), Some((fp, reg))) = (site, ret_part_reg(target, inst)) {
                let entry = read.entry(s).or_default();
                if fp {
                    entry.1 |= 1 << reg;
                } else {
                    entry.0 |= 1 << reg;
                }
            }
        }
    }
    read
}

/// Per phi-class root, what keeping it in a caller-saved register across
/// the calls it lives across ([`call_crossings`]) costs: a store and a
/// load at each, by the call block's `weights` ([`cost_weights`]).
fn call_save_costs(
    func: &FunctionSsa,
    crossings: &[(ValueId, Vec<ValueId>)],
    node_of: &[ValueId],
    weights: &[u64],
) -> Vec<u64> {
    let mut cost = alloc::vec![0u64; func.insts.len()];
    if crossings.is_empty() {
        return cost;
    }
    let mut block_of = alloc::vec![0usize; func.insts.len()];
    for (b, block) in func.blocks.iter().enumerate() {
        for v in block.inst_range.clone() {
            block_of[v as usize] = b;
        }
    }
    for (site, live) in crossings {
        let b = block_of[*site as usize];
        let w = weights[b].saturating_mul(2);
        let mut roots: Vec<ValueId> = live.iter().map(|&v| node_of[v as usize]).collect();
        roots.sort_unstable();
        roots.dedup();
        for r in roots {
            cost[r as usize] = cost[r as usize].saturating_add(w);
        }
    }
    cost
}

/// The target's full register banks.
struct Rows {
    callee_gprs: &'static [u8],
    caller_gprs: &'static [u8],
    callee_fprs: &'static [u8],
    caller_fprs: &'static [u8],
    /// FP scratch candidates in preference order: the registers the
    /// default configuration uses, then the ones a reserved scratch
    /// moves to, which otherwise join the caller-saved bank when
    /// volatile.
    fp_scratch: &'static [u8],
}

impl Rows {
    /// Pick the register set for the target. Concrete register
    /// numbers match the per-arch encoders' Reg(N) constants;
    /// the allocator only needs the IDs to record placement
    /// decisions.
    fn for_target(target: Target) -> Self {
        match target {
            Target::MacOSAarch64 | Target::LinuxAarch64 | Target::WindowsAarch64 => Self {
                // AAPCS64 caller-saved (volatile) registers: x0..x7
                // are the arg / return regs, x8 is the indirect-return
                // slot, x9..x15 are general scratch. A single flat
                // caller-saved pool lets the coalescing-hint pass
                // place a call-argument value directly in its target
                // arg register so the `mov x0..x7, xN` setup
                // disappears. x16 / x17 are the encoder scratch
                // (large-immediate and adrp / add fixups), x18 is the
                // Windows platform register, x19 is the emit pass's third
                // scratch (`ScratchPool::third`); all stay reserved.
                // AAPCS64 callee-saved (non-volatile) GPRs are
                // x19..x28, so the bank starts at x20 and runs through
                // x28.
                callee_gprs: &[20, 21, 22, 23, 24, 25, 26, 27, 28],
                caller_gprs: &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
                callee_fprs: &[8, 9, 10, 11, 12, 13, 14, 15],
                caller_fprs: &[0, 1, 2, 3, 4, 5, 6, 7],
                // d16..d18 are the emit pass's scratch; d19..d31 join the
                // caller-saved bank (`RegBanks::new`).
                fp_scratch: &[
                    16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
                ],
            },
            Target::LinuxX64 => Self {
                // System V x86_64. Callee-saved: rbx, r12, r13, r14,
                // r15. Caller-saved: rax, the argument registers rdi,
                // rsi, rdx, rcx, r8, r9, and r10 and r11 last, which a
                // lowering takes first as scratch when no value holds
                // them (`ScratchPlan`).
                callee_gprs: &[3, 14, 15, 13, 12],
                caller_gprs: &[0, 1, 2, 6, 7, 8, 9, 10, 11],
                callee_fprs: &[],
                caller_fprs: &[0, 1, 2, 3, 4, 5, 6, 7],
                // xmm14 / xmm15 are the emit pass's scratch; xmm8..xmm13
                // join the caller-saved bank (`RegBanks::new`).
                fp_scratch: &[14, 15, 8, 9, 10, 11, 12, 13],
            },
            Target::WindowsX64 => Self {
                // Win64 callee-saved GPRs: rbx, rsi, rdi, r12, r13, r14,
                // r15. Caller-saved: rax, the argument registers rcx,
                // rdx, r8, r9, and r10 and r11 last, as on System V.
                callee_gprs: &[3, 6, 7, 14, 15, 13, 12],
                caller_gprs: &[0, 1, 2, 8, 9, 10, 11],
                // Win64 marks xmm6..xmm15 non-volatile (callee-saved);
                // the prologue and every epilogue path save and restore
                // the full 128 bits of each one the body uses, so the
                // allocator may hold a live-across-call FP value there.
                callee_fprs: &[6, 7, 8, 9, 10, 11, 12, 13, 14],
                caller_fprs: &[0, 1, 2, 3],
                fp_scratch: &[4, 5, 15],
            },
        }
    }
}

/// The registers an x86-64 lowering takes as scratch, in order: the pair,
/// then r9 and r8, then r15 and r14. Each is one of r8-r15 other than r12
/// and r13, which an encoding names through REX bits with no SIB byte or
/// displacement.
pub(crate) const X86_SCRATCH_ORDER: [u8; 6] = [10, 11, 9, 8, 15, 14];

/// The registers an x86-64 parallel copy of places takes as scratch, in
/// order: its moves encode any general register, so every one other than
/// rsp and rbp serves.
pub(crate) const X86_MOVE_ORDER: [u8; 14] = [10, 11, 9, 8, 0, 1, 2, 6, 7, 3, 12, 13, 14, 15];

/// What the x86-64 emitter plans each site's scratch from
/// ([`Allocation::scratch_sites`]).
#[derive(Debug, Clone)]
pub(crate) struct ScratchSites {
    pub masks: super::liveness::RegisterMasks,
    /// The first of the two spill slots past the allocation's own that a
    /// borrowed scratch register keeps its value in, which the frame adds
    /// once a site borrows one.
    pub borrow_slot: u32,
    /// The general registers a lowering may write: the convention's
    /// caller-saved ones and the callee-saved ones the prologue saves.
    pub writable: u16,
}

/// The x86-64 registers a lowering takes first as scratch
/// (`ScratchPlan`), which the caller-saved banks list last.
pub(crate) const X86_SCRATCH_PAIR: [u8; 2] = [10, 11];

/// General-purpose registers the allocator may use for `target`, after
/// the codegen-test bank caps (`BADC_MAX_GPR` / the per-thread override).
/// The scalar-promotion pass (`passes::sroa`) uses this as the ceiling on
/// how many array element slots it lifts to registers: promoting more
/// loop-carried values than the file holds spills them back to the frame
/// at a net loss, so an array whose element count would overflow the file
/// stays memory-resident.
pub(crate) fn usable_gpr_count(target: Target, fixed: FixedRegs) -> usize {
    let banks = RegBanks::new(target, fixed);
    let (max_gpr, _) = pool_size_limits();
    (banks.caller_gprs.len() + banks.callee_gprs.len()).min(max_gpr)
}

/// The caller-saved part of [`usable_gpr_count`].
pub(crate) fn caller_gpr_count(target: Target, fixed: FixedRegs) -> usize {
    let banks = RegBanks::new(target, fixed);
    let (max_gpr, _) = pool_size_limits();
    banks.caller_gprs.len().min(max_gpr)
}

/// Registers `color_graph` may hand out, indexed `[integer, FP]`, after
/// the bank size caps. `callee` is the subset a value whose live range
/// spans a call must come from. `passes::cse` compares the live-value
/// counts a merge would raise against these.
#[derive(Clone, Copy)]
pub(crate) struct BankCapacity {
    pub total: [u32; 2],
    pub callee: [u32; 2],
}

pub(crate) fn bank_capacity(target: Target, fixed: FixedRegs) -> BankCapacity {
    let banks = RegBanks::new(target, fixed);
    let (max_gpr, max_fpr) = pool_size_limits();
    let cap = |bank: &[u8], max: usize| bank.len().min(max) as u32;
    BankCapacity {
        total: [
            cap(&banks.callee_gprs, max_gpr) + cap(&banks.caller_gprs, max_gpr),
            cap(&banks.callee_fprs, max_fpr) + cap(&banks.caller_fprs, max_fpr),
        ],
        callee: [
            cap(&banks.callee_gprs, max_gpr),
            cap(&banks.callee_fprs, max_fpr),
        ],
    }
}

/// Which entries of `RegBanks::fp_scratch` the body can write. The
/// handlers stage spilled FP destinations and materialized operands
/// through the first, break FP move cycles / build sign masks / narrow
/// f64->f32 through the second, and the FMA lowering uses the third as
/// its accumulator slot. Every use of the first two materializes or
/// produces an FP value, so any FP-classed value implies the demand.
/// A scratch the target's ABI marks callee-saved (the AAPCS64
/// d8..d15 tail taken under `-ffixed-`, or a Win64 fallback off a
/// reserved volatile scratch) then joins the prologue's save list, so
/// a foreign caller holding a live value there across a call into this
/// code does not see it corrupted. A zero fill or a population count
/// writes no scratch that owes a save ([`free_fp_register`]).
pub(crate) fn fp_scratch_demand(func: &FunctionSsa, target: Target) -> [bool; FP_SCRATCH_COUNT] {
    // Tail-call forwarders jmp out with no epilogue, so a saved register
    // could never be restored; they touch no FP scratch either.
    if func
        .blocks
        .iter()
        .any(|b| matches!(b.terminator, Terminator::TailExt(_)))
    {
        return [false; FP_SCRATCH_COUNT];
    }
    let simd = func.insts.iter().any(|i| matches!(i, Inst::Simd { .. }));
    let fp_work = simd || func.insts.iter().any(produces_fp_result);
    let fma = func.insts.iter().any(|i| matches!(i, Inst::Fma { .. }));
    [fp_work, fp_work, fma && fp_scratch_count(target) > 2]
}

/// Why `func` cannot be emitted with `fp_scratch`: an entry it needs
/// ([`fp_scratch_demand`]) is [`NO_FP_SCRATCH`]. `None` when it can.
pub(crate) fn fp_scratch_shortfall(
    func: &FunctionSsa,
    target: Target,
    fp_scratch: [u8; FP_SCRATCH_COUNT],
) -> Option<&'static str> {
    let demand = fp_scratch_demand(func, target);
    (0..FP_SCRATCH_COUNT)
        .any(|i| demand[i] && fp_scratch[i] == NO_FP_SCRATCH)
        .then_some(
            "`-ffixed-` leaves no floating-point scratch register for the \
             function's floating-point work",
        )
}

/// An FP register one instruction's lowering may write without a save: the scratch if
/// volatile or already saved, else a volatile bank register holding no value of the function.
pub(crate) fn free_fp_register(
    func: &FunctionSsa,
    alloc: &Allocation,
    target: Target,
    fixed: FixedRegs,
) -> Option<u8> {
    let conv_target = target.abi_row(func.conv);
    let volatile = |r: u8| !fp_callee_saved(target, r) && !fp_callee_saved(conv_target, r);
    let scratch = alloc.fp_scratch[0];
    if scratch != NO_FP_SCRATCH && (volatile(scratch) || alloc.fp_used.contains(&scratch)) {
        return Some(scratch);
    }
    // A tail-call forwarder passes its incoming FP arguments on in the bank.
    if func
        .blocks
        .iter()
        .any(|b| matches!(b.terminator, Terminator::TailExt(_)))
    {
        return None;
    }
    RegBanks::new(target, fixed)
        .caller_fprs
        .iter()
        .rev()
        .copied()
        .find(|&r| volatile(r) && !alloc.places.contains(&Place::FpReg(r)))
}

/// Allocate physical placements for every value in `func`. See
/// the module docs for the algorithm.
pub(crate) fn allocate(func: &FunctionSsa, target: Target, fixed: FixedRegs) -> Allocation {
    let alloc = allocate_rounds(func, target, fixed);
    #[cfg(any(feature = "codegen_test", all(debug_assertions, feature = "std")))]
    verify_scratch_sites(func, target, &alloc);
    alloc
}

/// [`check_scratch_sites`] where [`verify_allocation`] checks.
#[cfg(any(feature = "codegen_test", all(debug_assertions, feature = "std")))]
fn verify_scratch_sites(func: &FunctionSsa, target: Target, alloc: &Allocation) {
    if cfg!(debug_assertions)
        || ALLOCATION_CHECK.with(|c| c.get())
        || std::env::var_os("BADC_VERIFY_ALLOC").is_some()
    {
        check_scratch_sites(func, target, alloc);
    }
}

/// What [`allocate`] leaves true on x86-64: no value holds a register of
/// [`X86_SCRATCH_PAIR`] at a site whose plan then has fewer than two
/// scratch registers, so a site borrows the pair at worst.
#[cfg(any(feature = "codegen_test", all(debug_assertions, feature = "std")))]
fn check_scratch_sites(func: &FunctionSsa, target: Target, alloc: &Allocation) {
    let Some(sites) = alloc.scratch_sites.as_ref() else {
        return;
    };
    if let Some(&v) = x86_scratch_starved(func, target, alloc, sites, false).first() {
        let msg = alloc::format!(
            "scratch: v{v} holds {:?} at a site left fewer than two scratch registers",
            alloc.places[v as usize]
        );
        eprintln!(
            "VERIFY-VIOLATION fn={} ent_pc={}: {msg}",
            func.name, func.ent_pc
        );
        panic!("ICE: allocation check: `{}`: {msg}", func.name);
    }
}

// The analyses and scratch rounds of this thread's allocations, for a test.
#[cfg(test)]
std::thread_local! {
    pub(crate) static ROUND_WORK: core::cell::Cell<(u64, u64)> = const { core::cell::Cell::new((0, 0)) };
    /// The use-weight and density costs of the last density trial.
    pub(crate) static DENSITY_TRIAL: core::cell::Cell<Option<(u64, u64)>> = const { core::cell::Cell::new(None) };
}

/// The rounds of [`allocate`]: `keeping` colors `func` with the values it
/// is handed kept off [`X86_SCRATCH_PAIR`].
fn scratch_rounds(
    func: &FunctionSsa,
    target: Target,
    depths: &[u32],
    mut keeping: impl FnMut(&[bool]) -> Allocation,
) -> Allocation {
    let mut pair_off: Vec<bool> = Vec::new();
    for round in 1..=SCRATCH_ROUNDS {
        let alloc = keeping(&pair_off);
        let Some(sites) = alloc.scratch_sites.as_ref() else {
            return alloc;
        };
        if round == SCRATCH_ROUNDS {
            if x86_scratch_starved(func, target, &alloc, sites, false).is_empty() {
                return alloc;
            }
            break;
        }
        let broad = round > PRECISE_SCRATCH_ROUNDS;
        let mut starved = x86_scratch_starved(func, target, &alloc, sites, broad);
        starved.extend(x86_scratch_borrowed_in_loops(
            func, target, &alloc, sites, broad, depths,
        ));
        pair_off.resize(func.insts.len(), false);
        let mut fresh = false;
        for v in starved {
            fresh |= !core::mem::replace(&mut pair_off[v as usize], true);
        }
        if !fresh {
            return alloc;
        }
    }
    // A site the rounds left starved has no register to borrow, as its own
    // values hold the rest: with every value off the pair, each site takes
    // it free.
    keeping(&vec![true; func.insts.len()])
}

/// x86-64 allocations that keep off [`X86_SCRATCH_PAIR`] only the values
/// holding it at a starved site ([`x86_scratch_starved`]). Each lets other
/// values into the pair there, so a block whose values all live through
/// such sites moved a few per allocation, up to 93 times; past these, an
/// allocation keeps off the pair every integer value a starved site reads
/// or writes or a looped one stages through. At eight the C fixtures', the
/// perf corpus's and sqlite's Linux objects keep their bytes; at five,
/// blake2b's compression grows by 10 instructions and 15 stack accesses.
const PRECISE_SCRATCH_ROUNDS: usize = 8;

/// Allocations that mark values, the broad ones settling within two. The
/// last stands with its looped sites borrowing their scratch, unless a
/// site is still starved: one more then keeps every value off the pair.
const SCRATCH_ROUNDS: usize = PRECISE_SCRATCH_ROUNDS + 3;

/// Work over all allocations in this process. A scratch round can color
/// several times while choosing the order and tightening constraints.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AllocationStats {
    pub allocations: usize,
    pub rounds: usize,
    pub most_rounds: usize,
    pub colorings: usize,
    pub most_colorings: usize,
    pub density_trials: usize,
    pub callee_retries: usize,
    pub asm_retries: usize,
}

static ALLOCATIONS: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);
static ROUNDS: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);
static MOST_ROUNDS: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

static COLORINGS: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);
static MOST_COLORINGS: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);
static DENSITY_TRIALS: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);
static CALLEE_RETRIES: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);
static ASM_RETRIES: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

/// [`AllocationStats`] so far.
pub fn allocation_stats() -> AllocationStats {
    use core::sync::atomic::Ordering::Relaxed;
    AllocationStats {
        allocations: ALLOCATIONS.load(Relaxed),
        rounds: ROUNDS.load(Relaxed),
        most_rounds: MOST_ROUNDS.load(Relaxed),
        colorings: COLORINGS.load(Relaxed),
        most_colorings: MOST_COLORINGS.load(Relaxed),
        density_trials: DENSITY_TRIALS.load(Relaxed),
        callee_retries: CALLEE_RETRIES.load(Relaxed),
        asm_retries: ASM_RETRIES.load(Relaxed),
    }
}

/// [`allocate`]: what no round changes, from liveness to each node's costs,
/// is found once, and each round of [`scratch_rounds`] colors over it.
fn allocate_rounds(func: &FunctionSsa, target: Target, fixed: FixedRegs) -> Allocation {
    let region_base = super::emit_common::region_base(func, target, fixed);
    let fixed = super::emit_common::fixed_for_function(func, target, fixed);
    let n_insts = func.insts.len();
    let mut hints: Vec<Option<u8>> = vec![None; n_insts];
    // The definition's own convention decides where its arguments arrive
    // and what it must give back to its caller
    // (`__attribute__((ms_abi))` / `((sysv_abi))`).
    let conv_target = target.abi_row(func.conv);
    // An instruction the emitters skip reads nothing, so it keeps no
    // operand live and weighs on no spill decision.
    let mut use_counts = compute_use_counts(func);
    drop_unread_incomes(func, &mut use_counts);
    // Lowering discounts encoded operands in its own mutable copy.
    let mut use_counts = alloc::sync::Arc::unwrap_or_clone(use_counts);
    let depths = crate::c5::codegen::passes::layout::loop_depths(func);
    let weights = block_weights_at(func, &depths);
    // Unread, an argument its call sets is unemitted, and the liveness
    // reading only emitted values keeps it out of the coloring.
    let call_set = call_set_arguments(func, target, &use_counts, &depths);
    let stack_load = stack_arg_loads(func, target, &use_counts);
    // Read off its literal by every reader, a floating constant is unemitted.
    let fp_literals = if target.is_x86_64() {
        fp_literal_operands(func, &use_counts)
    } else {
        alloc::collections::BTreeSet::new()
    };
    let select_set = select_set_arms(func, target, &use_counts, &depths);
    for &v in (call_set.keys().chain(stack_load.keys()))
        .chain(&fp_literals)
        .chain(&select_set)
    {
        use_counts[v as usize] = 0;
    }
    // A store whose own value is unread can take a constant from its
    // encoding. When every reader of an `Imm` is such a store, the stores
    // are marked and the `Imm` loses its readers, so it is never
    // materialized and takes no place; ahead of the branch fusion, a dead
    // `Imm(0)` no longer counts as a flag-writing `xor`.
    let candidates: Vec<(usize, ValueId)> = func
        .insts
        .iter()
        .enumerate()
        .filter(|&(v, _)| use_counts[v] == 0)
        .filter_map(|(v, inst)| Some((v, store_immediate(func, inst, target)?)))
        .collect();
    let mut imm_readers: Vec<u32> = vec![0; func.insts.len()];
    for &(_, c) in &candidates {
        imm_readers[c as usize] += 1;
    }
    let mut imm_store: Vec<bool> = vec![false; func.insts.len()];
    for &(v, c) in &candidates {
        imm_store[v] = imm_readers[c as usize] == use_counts[c as usize];
    }
    for &(v, c) in &candidates {
        if imm_store[v] {
            use_counts[c as usize] = 0;
        }
    }
    // Likewise a constant the SVE rows reading it take from their encoding.
    if target.is_aarch64() {
        super::sve_alloc::drop_encoded_reads(func, &mut use_counts);
    }
    let reads = operands_read(func, &use_counts);
    let fp_const = fp_constants(func, target, &reads);
    populate_return_hints(func, conv_target, &fp_const, &mut hints);
    populate_param_ref_hints(func, conv_target, &mut hints);
    populate_ret_part_hints(func, target, &mut hints);
    populate_phi_hints(func, &mut hints);
    populate_asm_operand_hints(func, target, fixed, &mut hints);
    // The allocation banks stay the target's own, not the convention's:
    // a value live across a call has to sit in a register the *callee*
    // preserves, and this function's callees follow the target's
    // convention unless they say otherwise. Only the prologue's save
    // list grows for a foreign convention -- see `conv_banks` below.
    let banks = if func.sve_pcs.is_some() && !super::sve_alloc::reaches_other_pcs(func, target) {
        RegBanks::sve_pcs(target, fixed)
    } else {
        RegBanks::new(target, fixed).with_free_rbp(func, target, fixed)
    };
    if n_insts == 0 {
        return Allocation {
            places: Vec::new(),
            spill_count: 0,
            gpr_used: Vec::new(),
            fp_used: Vec::new(),
            fp_scratch: banks.fp_scratch,
            use_counts: Vec::new(),
            block_weights: weights,
            last_use: Vec::new(),
            selection: SelectionPlan::unfolded(0),
            folded: FoldedOperands::default(),
            fp_const,
            implicit_live: Vec::new(),
            #[cfg(test)]
            hints,
            emit_only: core::cell::OnceCell::new(),
            high_clear: Vec::new().into(),
            merge_at: Default::default(),
            wide: Vec::new(),
            asm_preserve: (u32::MAX, u32::MAX),
            call_saves: Vec::new(),
            loop_saves: LoopSaveCode::default(),
            sve: Default::default(),
            scratch_sites: None,
        };
    }

    // Phi class union-find: every phi result and its incoming sources
    // join one equivalence class. The allocator places the first-
    // allocated member of a class, then routes every other member to
    // the same `Place`. For a function with no phis every class is a
    // singleton and the lookup degenerates to identity, so the path
    // collapses to today's per-value behavior. Class-level
    // last-use is the max over all members so a value stays live
    // until every member of its class is dead.
    let emitted = reads.clone();
    #[cfg(test)]
    ROUND_WORK.with(|c| c.set((c.get().0 + 1, c.get().1)));
    let liveness = super::emit_common::time_pass("ssa::liveness::Liveness::compute", || {
        super::liveness::Liveness::compute_reading(func, reads)
    });
    // Reads the block-level live-out sets the analysis above solved.
    let last_use = compute_last_use(func, &liveness);
    // Interference over individual values, the relation the coalescer
    // tests classes against. `node_of` is the identity here because no
    // class exists yet; the colourer's graph below is the same sweep over
    // the class roots this produces.
    let crowded = crowded_values(func, &liveness, &emitted);
    let value_of: Vec<ValueId> = (0..func.insts.len() as ValueId)
        .map(|v| if crowded[v as usize] { NO_VALUE } else { v })
        .collect();
    let value_interference = liveness.interference(func, &value_of);
    // Two-address results join the class of an operand dying at them, the
    // one the lowering writes the result over, when no member of one class
    // interferes with the other: the chain shares one register and the copy
    // ahead of each step goes. `Form::Vvv` / `Form::VvvI` SIMD rows
    // accumulate into `args[0]` on both x86-64 and AArch64.
    let dies = |o: ValueId, v: usize| {
        last_use.get(o as usize) == Some(&(v as u32)) && use_counts[o as usize] > 0
    };
    let joined: Vec<(ValueId, ValueId)> = (func.insts.iter().enumerate())
        .filter_map(|(v, inst)| {
            let o = match *inst {
                Inst::SimdVal { .. } => simd_accum_operand(inst, target).filter(|&o| dies(o, v))?,
                Inst::Binop { .. } | Inst::BinopI { .. } if target.is_x86_64() => {
                    x86_two_address(inst)
                        .into_iter()
                        .flatten()
                        .find(|&o| dies(o, v))?
                }
                Inst::Fma { c, .. }
                    if target.is_x86_64()
                        && dies(c, v)
                        && matches!(func.insts[c as usize], Inst::Fma { .. }) =>
                {
                    c
                }
                _ => return None,
            };
            Some((v as ValueId, o))
        })
        .filter(|&(v, o)| !crowded[v as usize] && !crowded[o as usize])
        .collect();
    let mut calls_after_def =
        super::emit_common::time_pass("ssa::liveness::values_live_across_calls", || {
            compute_calls_after_def(func, &liveness, target)
        });
    let mut classes = super::phi_class::PhiClasses::build_with(
        func,
        &value_interference,
        (&joined, &calls_after_def),
    );
    // Promote per-value `calls_after_def` to the class: members share
    // one register, so a member whose own range does not cross a call
    // still needs a callee-saved home when another member's does.
    promote_calls_after_def_to_classes(&mut classes, &mut calls_after_def);
    // Call-argument coalescing hints. Run after `last_use` and
    // `calls_after_def` so the per-value safety guards can read them.
    // The prior unconditional ABI-hint pass was reverted in commit
    // 1609bbc after it sent a value to a caller-saved arg register
    // even when the value's interval extended past the call --
    // a later use then read the call-clobbered register. Restrict
    // the hint to values whose last use is exactly this call so the
    // call consumes them and there is no surviving live range to
    // protect.
    populate_call_arg_hints(
        func,
        target,
        &last_use,
        &calls_after_def,
        &fp_const,
        &mut hints,
    );
    populate_call_result_hints(func, target, &calls_after_def, &mut hints);

    // Build the interference graph over phi-congruence-class roots and
    // color it. Two values ever simultaneously live (per CFG
    // liveness) get distinct registers; a value with no free register
    // in its bank spills. Unlike a pc-interval linear scan this models
    // a value live across a back-edge passthrough block, whose live
    // range wraps the pc axis.
    let node_of: Vec<ValueId> = (0..func.insts.len() as ValueId)
        .map(|v| classes.find(v))
        .collect();
    let (mut apart, avoid, loop_avoid) = if target.is_x86_64() {
        x86_preferences(func, &liveness, &node_of, &depths, &mut hints)
    } else {
        (Vec::new(), Vec::new(), Vec::new())
    };
    atomic_apart(func, target, &node_of, &mut apart);
    simd_accum_apart(func, target, &node_of, &mut apart);
    if target.is_x86_64() {
        asm_rw_apart(func, target, fixed, &node_of, &mut apart);
    } else {
        a64_store_pair_apart(func, &use_counts, &imm_store, &node_of, &mut apart);
    }
    let value_is_fp: Vec<bool> = func
        .insts
        .iter()
        .enumerate()
        .map(|(v, inst)| produces_fp_result(inst) || fp_const[v])
        .collect();
    let param_incoming_forbid = compute_param_incoming_forbid(func, conv_target, &value_is_fp);
    let call_target_forbid = compute_call_target_forbid(func, target);
    // Values live across an inline-asm block, and the registers each
    // block's lowering writes. A value kept out of that set survives the
    // block untouched, so the emit needs no save / restore pair for it.
    let asm_live = asm_live_values(func, &liveness, target, fixed);
    let asm_forbid = asm_forbid_masks(func, &asm_live, &node_of);
    let call_forbid = call_forbid_masks(func, &liveness, target, fixed, &node_of);
    let pair_forbid = x86_scratch_pair_forbid(func, &liveness, target);
    let crossings = call_crossings(func, &liveness, target);
    let ret_part_forbid = ret_part_crossing_forbid(func, target, &crossings, &node_of);
    let mut wide = wide_values(func);
    widen_vector_zeros(func, &mut wide);
    let mut node_cons: Vec<Option<NodeConstraints>> = vec![None; func.insts.len()];
    let pair_mask = X86_SCRATCH_PAIR.iter().fold(0, |m, &r| m | 1 << r);
    // The values that take a place.
    let mut colored = vec![false; func.insts.len()];
    for (v, inst) in func.insts.iter().enumerate() {
        // An instruction the emitters skip writes no register and no slot.
        if !produces_value(inst) || produces_pred_result(inst) || !emitted[v] || crowded[v] {
            continue;
        }
        let root = node_of[v] as usize;
        let entry = node_cons[root].get_or_insert(NodeConstraints {
            is_fp: false,
            must_callee: false,
            call_forbid: 0,
            save_cost: 0,
            spill_cost: 0,
            level_cost: 0,
            hint: None,
            forbid: 0,
            avoid: 0,
            loop_avoid: 0,
            wide: VecWidth::Scalar,
            follow: [None; 4],
        });
        entry.is_fp = produces_fp_result(inst) || fp_const[v];
        entry.wide = entry.wide.max(wide[v]);
        entry.must_callee |= calls_after_def[v];
        if entry.hint.is_none() {
            entry.hint = hints[v];
        }
        entry.forbid |= param_incoming_forbid[v] | call_target_forbid[v];
        if pair_forbid.get(v) == Some(&true) {
            entry.forbid |= pair_mask;
        }
        colored[v] = true;
        entry.avoid |= avoid.get(v).copied().unwrap_or(0);
        entry.loop_avoid |= loop_avoid.get(v).copied().unwrap_or(0);
        if let Some(&(gpr, fpr)) = asm_forbid.get(root) {
            entry.forbid |= u64::from(if entry.is_fp { fpr } else { gpr });
        }
        if let Some(&(gpr, fpr)) = ret_part_forbid.get(root) {
            entry.forbid |= if entry.is_fp { fpr } else { gpr };
        }
        if let Some(&(gpr, fpr)) = call_forbid.get(root) {
            entry.call_forbid |= u64::from(if entry.is_fp { fpr } else { gpr });
        }
    }
    // Every cost the coloring weighs is in these units: an instruction's
    // executions and its size.
    let freqs = cost_weights(func, &depths, &weights);
    let save_costs = call_save_costs(func, &crossings, &node_of, &freqs);
    let spill_weights = use_weights(func, &node_of, &liveness, &freqs);
    let level_weights = level_use_weights(func, &node_of, &liveness, &freqs, &depths);
    let defs = def_weights(func, &node_of, &use_counts, &freqs);
    for (root, c) in node_cons.iter_mut().enumerate() {
        if let Some(c) = c {
            c.save_cost = save_costs[root];
            c.spill_cost = spill_weights[root].saturating_add(defs[root]);
            c.level_cost = level_weights[root].saturating_add(defs[root]);
        }
    }
    // A two-address result and an operand dying at it follow each other;
    // an unread operand, a constant read off its literal, holds no register.
    if target.is_x86_64() || target.is_aarch64() {
        for (v, inst) in func.insts.iter().enumerate() {
            let candidates = if let Some(vec) = low_fp_extract_operand(inst) {
                [Some(vec), None, None]
            } else if target.is_x86_64() {
                x86_two_address(inst)
            } else {
                [simd_accum_operand(inst, target), None, None]
            };
            for (k, operand) in candidates.into_iter().enumerate() {
                let Some(o) = operand.filter(|&o| {
                    last_use.get(o as usize) == Some(&(v as u32)) && use_counts[o as usize] > 0
                }) else {
                    continue;
                };
                let (a, b) = (node_of[v], node_of[o as usize]);
                if a == b {
                    continue;
                }
                for (x, y, slot) in [(a, b, 1 + k), (b, a, 0)] {
                    if let Some(entry) = node_cons[x as usize].as_mut() {
                        entry.follow[slot].get_or_insert(y);
                    }
                }
            }
        }
    }
    let (max_gpr, max_fpr) = pool_size_limits();
    let loops = (!func.has_returns_twice_call)
        .then(|| super::loop_saves::analyze(func, &liveness, &node_of, &freqs));
    let folded = FoldedOperands {
        imm_store,
        call_set,
        select_set,
        stack_load,
        fp_literals,
    };
    let input = RoundInput {
        func,
        target,
        conv_target,
        fixed,
        region_base,
        pair_mask,
        max_gpr,
        max_fpr,
        #[cfg(test)]
        hints: &hints,
        use_counts: &use_counts,
        weights: &weights,
        folded: &folded,
        fp_const: &fp_const,
        banks: &banks,
        liveness: &liveness,
        last_use: &last_use,
        crowded: &crowded,
        value_interference: &value_interference,
        calls_after_def: &calls_after_def,
        classes: &classes,
        node_of: &node_of,
        apart: &apart,
        asm_live: &asm_live,
        crossings: &crossings,
        wide: &wide,
        node_cons: &node_cons,
        colored: &colored,
        freqs: &freqs,
        plan: ColorPlan::new(&node_of, &node_cons, &spill_weights),
        loops: &loops,
        density_order: core::cell::OnceCell::new(),
        use_density: core::cell::Cell::new(None),
    };
    let mut work = ColorWork::new(n_insts);
    let alloc = scratch_rounds(func, target, &depths, |off| input.keeping(off, &mut work));
    let stats = work.stats;
    debug_assert_eq!(
        stats.colorings,
        stats.rounds + stats.density_trials + stats.callee_retries + stats.asm_retries
    );
    use core::sync::atomic::Ordering::Relaxed;
    ALLOCATIONS.fetch_add(1, Relaxed);
    ROUNDS.fetch_add(stats.rounds, Relaxed);
    MOST_ROUNDS.fetch_max(stats.rounds, Relaxed);
    COLORINGS.fetch_add(stats.colorings, Relaxed);
    MOST_COLORINGS.fetch_max(stats.colorings, Relaxed);
    for (counter, n) in [
        (&DENSITY_TRIALS, stats.density_trials),
        (&CALLEE_RETRIES, stats.callee_retries),
        (&ASM_RETRIES, stats.asm_retries),
    ] {
        if n != 0 {
            counter.fetch_add(n, Relaxed);
        }
    }
    alloc
}

/// What a round of [`allocate_rounds`] reads: the function's analysis,
/// found once, from liveness to each node's constraints and costs.
struct RoundInput<'a> {
    func: &'a FunctionSsa,
    target: Target,
    conv_target: Target,
    fixed: FixedRegs,
    region_base: Option<u8>,
    pair_mask: u64,
    max_gpr: usize,
    max_fpr: usize,
    #[cfg(test)]
    hints: &'a Vec<Option<u8>>,
    use_counts: &'a Vec<u32>,
    weights: &'a Vec<u64>,
    folded: &'a FoldedOperands,
    fp_const: &'a Vec<bool>,
    banks: &'a RegBanks,
    liveness: &'a super::liveness::Liveness,
    last_use: &'a Vec<u32>,
    crowded: &'a Vec<bool>,
    value_interference: &'a super::liveness::Interference,
    calls_after_def: &'a Vec<bool>,
    classes: &'a super::phi_class::PhiClasses,
    node_of: &'a Vec<u32>,
    apart: &'a Vec<Vec<u32>>,
    asm_live: &'a Vec<AsmSite>,
    crossings: &'a Vec<(u32, Vec<u32>)>,
    wide: &'a Vec<VecWidth>,
    node_cons: &'a Vec<Option<NodeConstraints>>,
    colored: &'a Vec<bool>,
    freqs: &'a Vec<u64>,
    plan: ColorPlan,
    loops: &'a Option<super::loop_saves::LoopSaves<'a>>,
    density_order: core::cell::OnceCell<Vec<usize>>,
    use_density: core::cell::Cell<Option<bool>>,
}

impl RoundInput<'_> {
    /// One round: the values `pair_off` marks kept off the scratch pair,
    /// the graph colored, and the allocation built from the coloring.
    fn keeping(&self, pair_off: &[bool], work: &mut ColorWork) -> Allocation {
        let RoundInput {
            func,
            target,
            conv_target,
            fixed,
            region_base,
            pair_mask,
            max_gpr,
            max_fpr,
            use_counts,
            weights,
            folded,
            fp_const,
            banks,
            liveness,
            last_use,
            crowded,
            value_interference,
            calls_after_def,
            classes,
            node_of,
            apart,
            asm_live,
            crossings,
            wide,
            node_cons,
            colored,
            freqs,
            ref plan,
            loops,
            ref density_order,
            ref use_density,
            ..
        } = *self;
        #[cfg(test)]
        ROUND_WORK.with(|c| c.set((c.get().0, c.get().1 + 1)));
        let mut asm_live = asm_live.clone();
        let mut classes = classes.clone();
        let fp_const = fp_const.clone();
        let last_use = last_use.clone();
        let mut use_counts = use_counts.clone();
        let wide = wide.clone();
        let mut node_cons = node_cons.clone();
        for (v, _) in pair_off
            .iter()
            .enumerate()
            .filter(|&(v, &off)| off && colored[v])
        {
            if let Some(entry) = node_cons[node_of[v] as usize].as_mut() {
                entry.forbid |= pair_mask;
            }
        }
        let mut color_with =
            |node_cons: &[Option<NodeConstraints>], order: &[usize], reason: ColorReason| {
                match reason {
                    ColorReason::Initial => work.stats.rounds += 1,
                    ColorReason::Density => work.stats.density_trials += 1,
                    ColorReason::Callee => work.stats.callee_retries += 1,
                    ColorReason::Asm => work.stats.asm_retries += 1,
                }
                color_graph(
                    value_interference,
                    node_of,
                    node_cons,
                    banks,
                    max_gpr,
                    max_fpr,
                    func.has_returns_twice_call,
                    plan,
                    work,
                    order,
                    apart,
                    loops.as_ref(),
                )
            };
        // Decide once per function between use-weight and live-extent density
        // ordering on the first spilling round; reuse that order across
        // callee-saved withholding, bound-asm retries, and scratch rounds.
        let get_density = || {
            density_order.get_or_init(|| {
                let extents = live_extents(func, node_of, liveness, freqs);
                let mut d = vec![0u64; func.insts.len()];
                for (root, c) in self.node_cons.iter().enumerate() {
                    if let Some(c) = c {
                        let cost = u128::from(c.spill_cost);
                        let ext = u128::from(extents[root].max(1));
                        d[root] = ((cost * cost) / ext).min(u128::from(u64::MAX)) as u64;
                    }
                }
                color_order(self.node_cons, &d)
            })
        };
        let primary = plan.order.as_slice();
        let mut active_order = if use_density.get() == Some(true) {
            get_density().as_slice()
        } else {
            primary
        };
        let mut coloring = color_with(&node_cons, active_order, ColorReason::Initial);
        if use_density.get().is_none() && coloring.spill_count != 0 {
            let order = get_density().as_slice();
            let best_cost = coloring_cost(&coloring, &node_cons, banks, loops.as_ref());
            let alt = color_with(&node_cons, order, ColorReason::Density);
            let alt_cost = coloring_cost(&alt, &node_cons, banks, loops.as_ref());
            #[cfg(test)]
            DENSITY_TRIAL.with(|c| c.set(Some((best_cost, alt_cost))));
            use_density.set(Some(alt_cost < best_cost));
            if alt_cost < best_cost {
                active_order = order;
                coloring = alt;
            }
        }
        // A callee-saved register costs its save and its restore at every
        // exit past the prologue, unless a call or an asm block saves it
        // anyway; one whose holders would cost less in spill slots -- a store
        // at each definition, a load at each use, by loop weight -- is
        // withheld and the graph colored again. x86-64 only: AArch64 saves
        // registers in pairs folded into the frame's own setup and teardown.
        if banks.withholds {
            let exits = (func.blocks.iter())
                .filter(|b| matches!(b.terminator, Terminator::Return(_) | Terminator::TailExt(_)))
                .count() as u64;
            let early = super::early_exit::early_exit(func, &param_incoming_plan(func, target));
            let exits = exits - u64::from(early.is_some());
            let conv_banks = RegBanks::new(conv_target, fixed);
            let (call_gpr, call_fpr) = call_saves(func, target, conv_target, fixed);
            let (asm_gpr, asm_fpr) =
                asm_callee_saved(func, &asm_live, &conv_banks, target, conv_target);
            let base = region_base.map_or(0, |r| 1u32 << r);
            let saved = [call_gpr | asm_gpr | base, call_fpr | asm_fpr].map(u64::from);
            // A call runs the save and one restore, whichever exit it leaves
            // by; each exit's restore lengthens the function.
            let open = 2 * FREQ_ONE + (exits + 1) * STATIC_COST;
            let mut withheld = [0u64; 2];
            loop {
                let mut held = [[0u64; 64]; 2];
                for (node, c) in node_cons.iter().enumerate() {
                    let Some(c) = c else { continue };
                    let r = match coloring.places[node] {
                        Place::IntReg(r) if !c.is_fp && banks.callee_gprs.contains(&r) => r,
                        Place::FpReg(r) if c.is_fp && banks.callee_fprs.contains(&r) => r,
                        _ => continue,
                    };
                    let cost = c.spill_cost;
                    let h = &mut held[usize::from(c.is_fp)][r as usize];
                    *h = h.saturating_add(cost);
                }
                let mut more = false;
                for (bank, regs) in held.iter().enumerate() {
                    for (r, &cost) in regs.iter().enumerate() {
                        let free = (saved[bank] >> r) & 1 != 0 || (withheld[bank] >> r) & 1 != 0;
                        if cost > 0 && cost < open && !free {
                            withheld[bank] |= 1 << r;
                            more = true;
                        }
                    }
                }
                if !more {
                    break;
                }
                for c in node_cons.iter_mut().flatten() {
                    c.forbid |= withheld[usize::from(c.is_fp)];
                }
                coloring = color_with(&node_cons, active_order, ColorReason::Callee);
            }
        }
        // A bound x86-64 statement short of scratch under this coloring reserves
        // its whole need, which any coloring leaves free, and colors again.
        while target.is_x86_64() {
            let mut widened = false;
            for s in asm_live.iter_mut() {
                if !s.full
                    && !asm_scratch_suffices(func, s, &coloring.places, &use_counts, fixed, target)
                {
                    *s = asm_site(
                        func,
                        s.site,
                        core::mem::take(&mut s.live),
                        target,
                        fixed,
                        true,
                    );
                    widened = true;
                }
            }
            if !widened {
                break;
            }
            for (root, &(gpr, fpr)) in asm_forbid_masks(func, &asm_live, node_of)
                .iter()
                .enumerate()
            {
                if let Some(entry) = node_cons[root].as_mut() {
                    entry.forbid |= u64::from(if entry.is_fp { fpr } else { gpr });
                }
            }
            coloring = color_with(&node_cons, active_order, ColorReason::Asm);
        }
        let mut places = coloring.places;
        for &v in (folded.call_set.keys())
            .chain(folded.stack_load.keys())
            .chain(&folded.select_set)
        {
            places[v as usize] = Place::None;
        }
        let mut spill_count = coloring.spill_count;
        place_crowded(
            func,
            liveness,
            crowded,
            &wide,
            &mut places,
            &mut spill_count,
        );
        let store_in = save_store_blocks(func, (crossings, node_of), &coloring.saved, freqs);
        let (saves_at, def_stores) = call_save_lists(
            (crossings, node_of),
            (&coloring.saved, &node_cons, &places),
            (&store_in, &|b, v| liveness.block_liveness().live_out(b, v)),
            &mut spill_count,
        );
        let loop_code = loop_save_code(
            loops.as_ref(),
            &coloring.loop_saved,
            (&node_cons, &places),
            def_stores,
            &mut spill_count,
        );
        // A copy or an atomic read-modify-write may take any register as a
        // temporary, so its record covers them all; the x86-64 shift and
        // division records cover the registers they write.
        let site_regs = |inst: &Inst| -> u32 {
            if matches!(
                inst,
                Inst::Mcpy { .. }
                    | Inst::AtomicRmw { .. }
                    | Inst::AtomicCas { .. }
                    | Inst::AtomicCas16 { .. }
            ) {
                u32::MAX
            } else if target.is_x86_64() {
                u32::from(x86_implicit_writes(inst))
            } else {
                0
            }
        };
        let mut implicit_live: Vec<u32> = vec![0; func.insts.len()];
        let is_site = |inst: &Inst| site_regs(inst) != 0;
        for (site, live) in liveness.values_live_after(func, &is_site) {
            let inst = &func.insts[site as usize];
            // A rotate reads its count in cl and leaves it there.
            let kept = match *inst {
                Inst::Binop { op, rhs, .. } if is_cl_shift_op(op) && target.is_x86_64() => rhs,
                _ => NO_VALUE,
            };
            let regs = site_regs(inst);
            for u in live.into_iter().filter(|&u| u != kept) {
                if let Place::IntReg(r) = places[u as usize]
                    && (regs >> r) & 1 != 0
                {
                    implicit_live[site as usize] |= 1u32 << r;
                }
            }
        }
        // A bound x86-64 statement's scratch: the candidates no live value holds.
        for s in asm_live.iter().filter(|_| target.is_x86_64()) {
            if let Inst::InlineAsm { asm, args } = &func.insts[s.site as usize]
                && super::super::x86_64::emit::asm_binds_directly(func, asm, args, fixed, target)
            {
                implicit_live[s.site as usize] = asm_live_gprs(s, &places)
                    & super::super::x86_64::emit::bound_scratch_candidates(asm, fixed);
            }
        }
        let selection = plan_selection(func, target, &mut use_counts, &mut places, &loop_code);
        // The used-register sets are collected per value from the final
        // places and use counts, skipping the values the emit skips
        // (`is_dead_pure`): a skipped value writes no register, so its
        // color alone must not force a prologue save. A node shared by a
        // live and a dead value still contributes through the live one.
        // Runs after the folds above, which zero the counts of values they
        // make dead. Registers written outside a value's place -- the
        // writer's fixed scratch -- are covered by the aarch64 frame's x19
        // decision and the Win64 xmm listing below, and phi-predecessor
        // moves write the phi's own place, which is reached through the
        // phi's row (a live phi is never dead-pure; a dead one holds no
        // place). The spill region likewise ends after the last slot a live
        // value holds.
        let mut slots_end = 0u32;
        let mut gpr_used: alloc::collections::BTreeSet<u8> = alloc::collections::BTreeSet::new();
        let mut fp_used: alloc::collections::BTreeSet<u8> = alloc::collections::BTreeSet::new();
        for (v, inst) in func.insts.iter().enumerate() {
            if super::emit_common::is_dead_pure_counts(func, inst, v as ValueId, &use_counts) {
                continue;
            }
            match places[v] {
                Place::IntReg(r) => {
                    gpr_used.insert(r);
                }
                Place::FpReg(r) => {
                    fp_used.insert(r);
                }
                Place::Spill(s) => {
                    // A crowded value makes no node: its own width sizes its slot.
                    let width = match crowded[v] {
                        true => wide[v],
                        false => {
                            node_cons[node_of[v] as usize].map_or(VecWidth::Scalar, |c| c.wide)
                        }
                    };
                    slots_end = slots_end.max(s + width.units());
                }
                Place::None => {}
            }
        }
        for save in (saves_at.iter().flat_map(|(_, saves)| saves)).chain(loop_code.all()) {
            slots_end = slots_end.max(save.slot + save.wide.units());
        }
        let spill_count = spill_count.min(slots_end);
        // Only callee-saved registers need prologue / epilogue
        // save and restore. Caller-saved registers are preserved
        // by the caller across the function's call sites (via the
        // `must_be_callee` filter above the allocator only places
        // live-across-call values into callee-saved registers, so a
        // caller-saved register's value never needs to survive past
        // the function's own emit). Filtering here keeps the
        // prologue's `str xN, [sp, ...]` sequence to exactly the
        // registers AAPCS64 / SysV / Win64 require the callee to
        // preserve.
        // The set is the definition's own convention's (`conv_target`).
        let conv_banks = RegBanks::new(conv_target, fixed).with_free_rbp(func, conv_target, fixed);
        let mut gpr_used_callee: Vec<u8> = gpr_used
            .into_iter()
            .filter(|r| conv_banks.callee_gprs.contains(r))
            .collect();
        // The x86_64 writer's scratch is caller-saved or a register the
        // prologue saves anyway. The aarch64 writer's callee-saved x19 is saved
        // through `Frame::uses_x19`, not this list.
        let mut fp_used_callee: Vec<u8> = fp_used
            .into_iter()
            .filter(|r| fp_callee_saved(conv_target, *r))
            .collect();
        let (call_gpr, call_fpr) = call_saves(func, target, conv_target, fixed);
        for r in 0..u32::BITS as u8 {
            if call_gpr & (1 << r) != 0 && !gpr_used_callee.contains(&r) {
                gpr_used_callee.push(r);
            }
            if call_fpr & (1 << r) != 0 && !fp_used_callee.contains(&r) {
                fp_used_callee.push(r);
            }
        }
        // The FP scratch sits outside `callee_fprs` (never an allocator
        // value), so the filter above drops it; a callee-saved scratch the
        // body touches joins the list here so the prologue / epilogue's
        // FP-save loop preserves it, mirroring the r13 GPR handling above.
        let demand = fp_scratch_demand(func, target);
        for (i, &r) in banks.fp_scratch.iter().enumerate() {
            if demand[i]
                && r != NO_FP_SCRATCH
                && fp_callee_saved(conv_target, r)
                && !fp_used_callee.contains(&r)
            {
                fp_used_callee.push(r);
            }
        }
        // A callee-saved register an inline-asm block writes joins the save
        // list, so the prologue preserves it and the epilogue restores it.
        let (asm_gpr, asm_fpr) =
            asm_callee_saved(func, &asm_live, &conv_banks, target, conv_target);
        for r in 0..u32::BITS as u8 {
            if asm_gpr & (1 << r) != 0 && !gpr_used_callee.contains(&r) {
                gpr_used_callee.push(r);
            }
            if asm_fpr & (1 << r) != 0 && !fp_used_callee.contains(&r) {
                fp_used_callee.push(r);
            }
        }
        if let Some(r) = region_base.filter(|r| !gpr_used_callee.contains(r)) {
            gpr_used_callee.push(r);
        }
        #[cfg(any(feature = "codegen_test", all(debug_assertions, feature = "std")))]
        verify_allocation(
            func,
            &places,
            (target, banks),
            liveness,
            &fp_const,
            &use_counts,
            (
                &|a: ValueId, b: ValueId| {
                    let Some(info) = loops.as_ref() else {
                        return false;
                    };
                    let (na, nb) = (node_of[a as usize], node_of[b as usize]);
                    let lies = |x: ValueId, saved: ValueId| {
                        info.inside(x).is_some_and(|inner| {
                            (coloring.loop_saved.iter())
                                .any(|&(l, n)| n == saved && info.encloses(l, inner))
                        })
                    };
                    lies(na, nb) || lies(nb, na)
                },
                &saves_at,
            ),
        );

        let (mut saves_at, mut loop_code, mut spill_count) = (saves_at, loop_code, spill_count);
        let sve = super::sve_alloc::place(
            func,
            super::sve_alloc::Colored {
                places: &mut places,
                call_saves: &mut saves_at,
                loop_saves: &mut loop_code,
                spill_count: &mut spill_count,
            },
            super::sve_alloc::Facts {
                interference: value_interference,
                classes: &mut classes,
                crosses_call: calls_after_def,
                width: &|v| {
                    node_cons[node_of[v as usize] as usize].map_or(VecWidth::Scalar, |c| c.wide)
                },
                emitted: &|v| {
                    !super::emit_common::is_dead_pure_counts(
                        func,
                        &func.insts[v as usize],
                        v,
                        &use_counts,
                    )
                },
            },
        );
        let asm_preserve = asm_preserve_masks(func, target, region_base);
        let pair_held = target.is_x86_64()
            && places
                .iter()
                .any(|p| matches!(p, Place::IntReg(r) if X86_SCRATCH_PAIR.contains(r)));
        let scratch_sites = pair_held.then(|| {
            let reg = |v: ValueId| match places[v as usize] {
                Place::IntReg(r) => Some(r),
                _ => None,
            };
            let bits = |regs: &[u8]| regs.iter().fold(0u16, |m, &r| m | 1 << r);
            ScratchSites {
                masks: scratch_site_masks(
                    func,
                    liveness,
                    (
                        &places,
                        &use_counts,
                        &selection.branch_fused,
                        &folded.fp_literals,
                        &folded.stack_load,
                        &loop_code,
                        None,
                    ),
                    &reg,
                ),
                borrow_slot: spill_count,
                writable: bits(&conv_banks.caller_gprs) | bits(&gpr_used_callee),
            }
        });
        Allocation {
            places,
            spill_count,
            fp_scratch: banks.fp_scratch,
            gpr_used: gpr_used_callee,
            fp_used: fp_used_callee,
            use_counts,
            block_weights: weights.clone(),
            last_use,
            selection,
            folded: folded.clone(),
            fp_const,
            implicit_live,
            #[cfg(test)]
            hints: self.hints.clone(),
            emit_only: core::cell::OnceCell::new(),
            high_clear: core::cell::OnceCell::new(),
            merge_at: core::cell::OnceCell::new(),
            wide,
            asm_preserve,
            call_saves: saves_at,
            loop_saves: loop_code,
            sve,
            scratch_sites,
        }
    }
}

/// What the emitter selects from a coloring rather than reads off it: the
/// sign-narrowing shifts it folds, the increments an aarch64 select alone
/// reads, the comparisons fused into their branch, and the mask tests.
#[derive(Debug, Clone)]
pub(crate) struct SelectionPlan {
    /// For `BinopI(Shr, X, K)` insts the allocator recognized as
    /// the upper half of a sign-narrow `Shl K; Shr K` pair (K in
    /// {32, 48, 56}), the original pre-narrow value (the Shl's
    /// lhs). NO_VALUE for any other inst. The emit pass collapses
    /// the pair into a single sxtw / sxth / sxtb (aarch64) or
    /// movsxd / movsx (x86_64); the upstream Shl loses its only
    /// consumer through the matching use_count decrement, so DCE
    /// kills it.
    pub sxtw_source: Vec<ValueId>,
    /// Parallel to `sxtw_source`. When `sxtw_source[i] != NO_VALUE`
    /// this holds the matching K (32 / 48 / 56) so the emit pass
    /// can pick the right sign-extend width without re-walking the
    /// inst's operands.
    pub sxtw_k: Vec<i64>,
    /// True for `Binop` / `BinopI` comparison insts (integer and FP),
    /// and on x86-64 for integer loads ([`zero_testable_load`]),
    /// that the allocator recognized as the source of a `Bz` / `Bnz`
    /// terminator's cond, with cond consumed only by that terminator
    /// and every instruction between the compare and the block's end
    /// leaving the host flags untouched; also a comparison only selects
    /// after it in its block read, under the same window. The emit pass
    /// skips the `cset` / `setcc` materialization and the terminator
    /// emits `b.cond` (aarch64) or `j.cond` (x86_64), a select `csel` or
    /// `cmov`, directly off the flags the compare set. The compare's
    /// value keeps its place: on x86_64 the destination register doubles
    /// as the operand-staging scratch, so its color stays in the used sets.
    pub branch_fused: Vec<bool>,
    /// Per value: a mask in `branch_fused` that selects read, which sets
    /// the flags with aarch64 `tst` where a branch's mask is its `tbz`.
    pub mask_tests: Vec<bool>,
    /// Per value: an aarch64 select one of whose arms is the other plus
    /// one, which its `csinc` forms; that increment, read by nothing else,
    /// is never materialized.
    pub select_inc: Vec<bool>,
    /// AArch64: branch-fused bit tests lowered as `tbz` / `tbnz`, mapping the
    /// condition value to `(tested_value, bit_index, invert)`.
    pub a64_bit_test: BTreeMap<ValueId, (ValueId, u8, bool)>,
    /// Bitwise-not folds (`bic` / `orn` / `eon` on AArch64, BMI1 `andn` on
    /// x86-64), mapping the binop to `(lhs, unnegated_rhs)`.
    pub bit_not: BTreeMap<ValueId, (ValueId, ValueId)>,
}

impl SelectionPlan {
    /// Nothing folded or fused, for `n` values.
    pub(crate) fn unfolded(n: usize) -> Self {
        SelectionPlan {
            sxtw_source: alloc::vec![NO_VALUE; n],
            sxtw_k: alloc::vec![0; n],
            branch_fused: alloc::vec![false; n],
            mask_tests: alloc::vec![false; n],
            select_inc: alloc::vec![false; n],
            a64_bit_test: BTreeMap::new(),
            bit_not: BTreeMap::new(),
        }
    }
}

/// The operands their readers take without a place: from the instruction's
/// own encoding, from memory, or set by a call's or a select's marshaling.
/// They are decided before coloring, so the values they cover take no
/// register.
#[derive(Debug, Clone, Default)]
pub(crate) struct FoldedOperands {
    /// True for a store, or an x86-64 locked read-modify-write, that takes
    /// its operand, an `Imm`, from its own encoding ([`store_immediate`]).
    /// Every reader of that `Imm` is such an instruction, so its use count
    /// is zero and it is never materialized; the instruction's own value
    /// is unread.
    pub imm_store: Vec<bool>,
    /// The constants and local addresses the calls reading them set
    /// ([`call_set_arguments`]). Such a value takes no place: the call's
    /// marshaling sets it from its encoding, so it holds no register ahead
    /// of the call.
    pub call_set: alloc::collections::BTreeMap<ValueId, ArgSet>,
    /// AArch64: the constants the integer selects reading them set as an
    /// arm ([`select_set_arms`]), taking no place as `call_set` does.
    pub select_set: alloc::collections::BTreeSet<ValueId>,
    /// The frame loads ([`stack_arg_loads`]) the call's marshaling performs
    /// itself, as `(slot, disp, kind)`, taking no place as `call_set` does.
    pub stack_load: alloc::collections::BTreeMap<ValueId, (i64, i32, LoadKind)>,
    /// x86-64: the floating constants every reader takes from memory
    /// ([`fp_literal_operands`]).
    pub fp_literals: alloc::collections::BTreeSet<ValueId>,
}

/// Whether `tp` stays intact from `from + 1` through `to` (exclusive) on
/// AArch64, skipping `skip`.
#[allow(clippy::too_many_arguments)]
fn place_survives(
    func: &FunctionSsa,
    target: Target,
    places: &[Place],
    use_counts: &[u32],
    from: ValueId,
    to: ValueId,
    skip: ValueId,
    tp: Place,
    tls: bool,
) -> bool {
    if !matches!(tp, Place::IntReg(_) | Place::Spill(_)) {
        return false;
    }
    let is_x86 = target.is_x86_64();
    let callee_or_spill = match tp {
        Place::Spill(_) => true,
        Place::IntReg(r) if target.is_aarch64() => (20..=28).contains(&r),
        Place::IntReg(r) if target == Target::LinuxX64 => matches!(r, 3 | 5 | 12..=15),
        Place::IntReg(r) if target == Target::WindowsX64 => matches!(r, 3 | 5 | 6 | 7 | 12..=15),
        _ => false,
    };
    for p in (from + 1)..to {
        if p == skip {
            continue;
        }
        let inst = &func.insts[p as usize];
        if inst.is_lifetime_marker()
            || matches!(inst, Inst::Phi { .. } | Inst::Undef)
            || super::emit_common::is_dead_pure_counts(func, inst, p, use_counts)
        {
            continue;
        }
        if places[p as usize] == tp {
            return false;
        }
        if let Place::IntReg(r) = tp {
            if matches!(inst, Inst::InlineAsm { .. }) {
                return false;
            }
            if is_x86 {
                if (x86_implicit_writes(inst) >> r) & 1 != 0 {
                    return false;
                }
                if matches!(
                    inst,
                    Inst::Mcpy { .. } | Inst::Mzero { .. } | Inst::AtomicCas16 { .. }
                ) {
                    return false;
                }
            }
        }
        if !callee_or_spill && is_call_site(inst, tls) {
            return false;
        }
    }
    true
}

/// [`SelectionPlan`] of a round's coloring. A folded shift or a fused
/// comparison no longer reads its operands, so their use counts and places
/// change with it.
fn plan_selection(
    func: &FunctionSsa,
    target: Target,
    use_counts: &mut [u32],
    places: &mut [Place],
    loop_saves: &LoopSaveCode,
) -> SelectionPlan {
    let (sxtw_source, sxtw_k) = plan_sign_narrow(func, target, use_counts, places);
    // Likewise the increment an aarch64 select alone reads, of its other arm.
    let mut select_inc: Vec<bool> = vec![false; func.insts.len()];
    for (s, inst) in func.insts.iter().enumerate() {
        let Inst::Select {
            a,
            b,
            kind: LoadKind::I64,
            ..
        } = *inst
        else {
            continue;
        };
        if !target.is_aarch64() || use_counts[s] == 0 {
            continue;
        }
        for (inc, x) in [(a, b), (b, a)] {
            if use_counts[inc as usize] == 1
                && matches!(func.insts[inc as usize],
                Inst::BinopI { op: BinOp::Add, lhs, rhs_imm: 1 } if lhs == x)
            {
                use_counts[inc as usize] = 0;
                use_counts[x as usize] -= 1;
                select_inc[s] = true;
                break;
            }
        }
    }
    // Recognize comparison-feeding-branch sites. The terminator's cond
    // must be a Binop / BinopI comparison defined in the same block
    // with the terminator as its single consumer (except for selects
    // sharing x86 asm flags, below), and every following
    // instruction the emit produces code for must leave the host flags
    // untouched, so the branch reads the flags the comparison set. The
    // emit drops the `cset` / `setcc` materialization and the
    // terminator branches on the condition directly (`b.cond` / `jcc`,
    // with the per-arch FP forms covering the unordered cases). The
    // phi predecessor moves emitted between the body and the
    // terminator use only flag-transparent instructions (mov / xchg /
    // spill load / store / movz / fmov) except the case guarded below.
    let is_compare_op = crate::c5::ir::is_comparison_op;
    let is_x86 = target.is_x86_64();
    let tls = tls_addr_is_call(target, func);
    let bit_not = plan_bit_not(func, target, places, use_counts, tls);
    let flags_survive = |inst: &Inst| flags_survive(inst, is_x86);
    // Whether the edge `pred -> succ` carries an FP-classed phi income
    // that is the integer constant zero: its predecessor-exit move
    // re-materializes the bits through the integer scratch, which on
    // x86_64 is a flag-writing `xor`.
    let fp_zero_phi_income =
        |succ: super::super::ir::BlockId, pred: super::super::ir::BlockId| -> bool {
            let Some(block) = func.blocks.get(succ as usize) else {
                return false;
            };
            for i in block.inst_range.clone() {
                let Some(Inst::Phi { incoming, kind }) = func.insts.get(i as usize) else {
                    break;
                };
                if !matches!(kind, LoadKind::F32 | LoadKind::F64) {
                    continue;
                }
                if incoming.iter().any(|&(p, s)| {
                    p == pred && matches!(func.insts.get(s as usize), Some(Inst::Imm(0)))
                }) {
                    return true;
                }
            }
            false
        };
    let mut branch_fused: Vec<bool> = vec![false; func.insts.len()];
    let mut a64_bit_test: BTreeMap<ValueId, (ValueId, u8, bool)> = BTreeMap::new();
    let mut preds = None;
    for (bidx, block) in func.blocks.iter().enumerate() {
        let (cond, target_blk, fall_through) = match block.terminator {
            super::super::ir::Terminator::Bz {
                cond,
                target,
                fall_through,
            }
            | super::super::ir::Terminator::Bnz {
                cond,
                target,
                fall_through,
            } => (cond, target, fall_through),
            _ => continue,
        };
        let Some(&readers) = use_counts.get(cond as usize) else {
            continue;
        };
        let local = block.inst_range.contains(&cond);
        // An inline-asm flag output can feed both cmov and jcc. The
        // select lowering can leave the branch in a separate block.
        // Only cross an unconditional edge with one predecessor and
        // no phi moves. Check both halves of the flag lifetime below.
        let mut before = 0..0;
        let mut after = block.inst_range.clone();
        if !local || readers != 1 {
            if !is_x86 || asm_flag_output_nibble(func, cond).is_none() {
                continue;
            }
            if !local {
                let preds = preds.get_or_insert_with(|| super::mem2reg::predecessors(func));
                let Some(&[pred]) = preds.get(bidx) else {
                    continue;
                };
                let parent = &func.blocks[pred as usize];
                if bidx == 0
                    || !matches!(parent.terminator, Terminator::Jmp(to) if to as usize == bidx)
                    || !parent.inst_range.contains(&cond)
                    || after
                        .clone()
                        .any(|p| matches!(func.insts[p as usize], Inst::Phi { .. }))
                {
                    continue;
                }
                before = cond + 1..parent.inst_range.end;
            }
        }
        if local {
            after.start = cond + 1;
        }
        let low_word = func.low_word_tests.get(bidx).copied().unwrap_or(false);
        // AArch64: test a single bit with `tbz` / `tbnz` without clobbering
        // NZCV, allowing intervening instructions that keep the tested value.
        if !is_x86 {
            let bit_cand = match func.insts.get(cond as usize) {
                Some(&Inst::BinopI {
                    op: BinOp::And,
                    lhs,
                    rhs_imm,
                }) if branch_mask_fuses(rhs_imm, low_word, false) => {
                    Some((lhs, (rhs_imm as u64).trailing_zeros() as u8, false, None))
                }
                Some(&Inst::BitField {
                    value,
                    lsb,
                    width: 1,
                    ..
                }) if lsb < 64 => Some((value, lsb, false, None)),
                Some(&Inst::BinopI {
                    op: BinOp::Lt,
                    lhs,
                    rhs_imm: 0,
                }) => {
                    let bit = if crate::c5::codegen::passes::narrow::is_cmp32(&func.cmp32, cond) {
                        31
                    } else {
                        63
                    };
                    Some((lhs, bit, false, None))
                }
                Some(&Inst::BinopI {
                    op: BinOp::Ge,
                    lhs,
                    rhs_imm: 0,
                }) => {
                    let bit = if crate::c5::codegen::passes::narrow::is_cmp32(&func.cmp32, cond) {
                        31
                    } else {
                        63
                    };
                    Some((lhs, bit, true, None))
                }
                Some(&Inst::BinopI {
                    op: op @ (BinOp::Eq | BinOp::Ne),
                    lhs: and_v,
                    rhs_imm,
                }) if block.inst_range.contains(&and_v)
                    && and_v < cond
                    && use_counts[and_v as usize] == 1
                    && branch_mask_fuses(rhs_imm, low_word, false) =>
                {
                    match func.insts[and_v as usize] {
                        Inst::BinopI {
                            op: BinOp::And,
                            lhs,
                            rhs_imm: m,
                        } if m == rhs_imm => Some((
                            lhs,
                            (m as u64).trailing_zeros() as u8,
                            op == BinOp::Ne,
                            Some(and_v),
                        )),
                        _ => None,
                    }
                }
                _ => None,
            };
            if let Some((tested, bit, invert, extra_dead)) = bit_cand {
                let tp = places[tested as usize];
                let from = extra_dead.unwrap_or(cond);
                let pred = bidx as super::super::ir::BlockId;
                let phi_clobbers = [target_blk, fall_through].into_iter().any(|succ| {
                    func.blocks.get(succ as usize).is_some_and(|sb| {
                        sb.inst_range.clone().any(|p| {
                            let Inst::Phi { incoming, .. } = &func.insts[p as usize] else {
                                return false;
                            };
                            use_counts[p as usize] > 0
                                && places[p as usize] == tp
                                && incoming
                                    .iter()
                                    .find(|&&(b, _)| b == pred)
                                    .is_some_and(|&(_, s)| places[s as usize] != tp)
                        })
                    })
                });
                let save_clobbers = loop_saves
                    .loads_at_end_of(pred)
                    .iter()
                    .any(|s| !s.is_fp && Place::IntReg(s.reg) == tp);
                if !phi_clobbers
                    && !save_clobbers
                    && place_survives(
                        func,
                        target,
                        places,
                        use_counts,
                        from,
                        block.inst_range.end,
                        cond,
                        tp,
                        tls,
                    )
                {
                    if let Some(dead) = extra_dead {
                        use_counts[dead as usize] = 0;
                    }
                    branch_fused[cond as usize] = true;
                    a64_bit_test.insert(cond, (tested, bit, invert));
                    continue;
                }
            }
        }
        // A comparison sets the flags; so do x86-64's `cmp $0, mem` in
        // place of a load that only the branch reads -- at the load's
        // width, so not for a quadword the branch tests the low word of --
        // and its `test $imm` in place of a mask.
        let sets_flags = match func.insts.get(cond as usize) {
            Some(Inst::BinopI {
                op: BinOp::And,
                rhs_imm,
                ..
            }) => is_x86 && branch_mask_fuses(*rhs_imm, low_word, true),
            Some(Inst::Binop { op, .. } | Inst::BinopI { op, .. }) => {
                is_compare_op(*op)
                    && (is_x86 || crate::c5::codegen::aarch64::emit::branch_fuses(*op))
            }
            Some(_) if is_x86 && asm_flag_output_nibble(func, cond).is_some() => true,
            Some(inst) => {
                let quad = matches!(
                    inst,
                    Inst::Load {
                        kind: LoadKind::I64,
                        ..
                    } | Inst::LoadLocal {
                        kind: LoadKind::I64,
                        ..
                    } | Inst::LoadIndexed {
                        kind: LoadKind::I64,
                        ..
                    } | Inst::SegLoad {
                        kind: LoadKind::I64,
                        ..
                    }
                );
                is_x86 && zero_testable_load(inst) && !(low_word && quad)
            }
            None => false,
        };
        if !sets_flags {
            continue;
        }
        let mut accounted = 1; // the terminator
        let window_ok = before.chain(after).all(|p| {
            let inst = &func.insts[p as usize];
            if matches!(*inst, Inst::Select { cond: c, .. } if c == cond)
                && use_counts[p as usize] != 0
            {
                accounted += 1;
                return true;
            }
            // A dead pure inst and a lifetime marker emit no code.
            inst.is_lifetime_marker()
                || (func.is_pure(inst) && use_counts[p as usize] == 0)
                || flags_survive(inst)
        });
        if !window_ok || accounted != readers {
            continue;
        }
        if is_x86
            && (fp_zero_phi_income(target_blk, bidx as super::super::ir::BlockId)
                || fp_zero_phi_income(fall_through, bidx as super::super::ir::BlockId))
        {
            continue;
        }
        branch_fused[cond as usize] = true;
    }
    // Likewise a comparison, a mask one `test` / `bt` or aarch64 `tst`
    // holds, or an x86-64 load compared with zero in memory, that only later
    // selects in its block read.
    let mut mask_tests: Vec<bool> = vec![false; func.insts.len()];
    // Only inspect conditions actually read by a later select. Track
    // the number of uses, the end of the flags window and whether any
    // reader tests the low word. No list per condition is needed.
    #[derive(Default)]
    struct SelectUses {
        count: u32,
        last: ValueId,
        low_word: bool,
    }
    let mut selects_of = BTreeMap::<ValueId, SelectUses>::new();
    for block in &func.blocks {
        for p in block.inst_range.clone() {
            if let Inst::Select { cond, .. } = func.insts[p as usize]
                && block.inst_range.contains(&cond)
                && cond < p
            {
                let uses = selects_of.entry(cond).or_default();
                uses.count += 1;
                uses.last = p;
                uses.low_word |= super::super::passes::narrow::is_cmp32(&func.cmp32, p);
            }
        }
    }
    for (c, uses) in selects_of {
        if branch_fused[c as usize] || use_counts[c as usize] != uses.count {
            continue;
        }
        let (fuses, tests) = match func.insts[c as usize] {
            Inst::BinopI {
                op: BinOp::And,
                rhs_imm,
                ..
            } if is_x86 => (branch_mask_fuses(rhs_imm, false, true), false),
            Inst::BinopI {
                op: BinOp::And,
                rhs_imm,
                ..
            } => {
                let tst =
                    crate::c5::codegen::aarch64::encode::encode_logical_imm(rhs_imm as u64, true);
                (tst.is_some(), true)
            }
            Inst::Binop { op, .. } | Inst::BinopI { op, .. } => (
                is_compare_op(op)
                    && (is_x86 || crate::c5::codegen::aarch64::emit::compare_fuses(op)),
                false,
            ),
            ref load if is_x86 && zero_testable_load(load) => (true, false),
            _ if is_x86 && asm_flag_output_nibble(func, c).is_some() => (true, false),
            _ => (false, false),
        };
        if !fuses {
            continue;
        }
        // `cmp $0, mem` tests a load at its width, not a quadword's low
        // word a select tests.
        let quad = matches!(
            func.insts[c as usize],
            Inst::Load {
                kind: LoadKind::I64,
                ..
            } | Inst::LoadLocal {
                kind: LoadKind::I64,
                ..
            } | Inst::LoadIndexed {
                kind: LoadKind::I64,
                ..
            } | Inst::SegLoad {
                kind: LoadKind::I64,
                ..
            }
        );
        if quad && uses.low_word {
            continue;
        }
        let reads =
            |p: ValueId| matches!(func.insts[p as usize], Inst::Select { cond, .. } if cond == c);
        let window_ok = ((c + 1)..uses.last).all(|p| {
            let inst = &func.insts[p as usize];
            reads(p)
                || inst.is_lifetime_marker()
                || (func.is_pure(inst) && use_counts[p as usize] == 0)
                || flags_survive(inst)
        });
        if window_ok {
            branch_fused[c as usize] = true;
            mask_tests[c as usize] = tests;
        }
    }
    // Drop the "value-also-in-acc" propagate slot for stores and copies
    // whose defined value is unread. c5 store ops leave the stored value
    // in the accumulator and a copy yields its destination; if nothing
    // downstream reads it, the emit path's mov-to-dst is dead work.
    // Setting the Place to None makes the propagate skip. An atomic's
    // unread prior contents take no register either, which lets a bitwise
    // read-modify-write keep none. A phi nothing reads has no reader to
    // place either: None drops its predecessor-exit moves in
    // `edge_moves`.
    for (v, inst) in func.insts.iter().enumerate() {
        if use_counts[v] == 0
            && matches!(
                inst,
                Inst::Store { .. }
                    | Inst::StoreLocal { .. }
                    | Inst::StoreIndexed { .. }
                    | Inst::SegStore { .. }
                    | Inst::Mcpy { .. }
                    | Inst::AtomicRmw { .. }
                    | Inst::AtomicCas { .. }
                    | Inst::AtomicCas16 { .. }
                    | Inst::Phi { .. }
            )
        {
            places[v] = Place::None;
        }
    }
    SelectionPlan {
        sxtw_source,
        sxtw_k,
        select_inc,
        branch_fused,
        mask_tests,
        a64_bit_test,
        bit_not,
    }
}

/// The sign-narrow shift pairs the emit folds into one sign extension, as
/// [`SelectionPlan::sxtw_source`] and [`SelectionPlan::sxtw_k`].
fn plan_sign_narrow(
    func: &FunctionSsa,
    target: Target,
    use_counts: &mut [u32],
    places: &[Place],
) -> (Vec<ValueId>, Vec<i64>) {
    // Recognize the c5 sign-narrow shape:
    //   Shl(X, K) ; Shr(_, K)   with K in {32, 48, 56}
    // The shift's rhs may arrive either as a `BinopI` (with the
    // immediate folded into the inst) or as a `Binop` whose `rhs`
    // names an `Imm(K)` value -- the walker produces the latter
    // because the parser emits the narrow as wrapping `Expr::Binary`
    // nodes carrying an `IntLit(K)` rhs. Decrement the producer
    // counts so DCE removes the Shl, the Shr, and the Imm(s);
    // the emit pass picks sxtw / sxth / sxtb via `sxtw_source`.
    let mut sxtw_source: Vec<ValueId> = vec![NO_VALUE; func.insts.len()];
    let mut sxtw_k: Vec<i64> = vec![0; func.insts.len()];
    let shift_shape = |inst: &Inst| -> Option<(BinOp, ValueId, i64, Option<ValueId>)> {
        match inst {
            Inst::BinopI { op, lhs, rhs_imm } => Some((*op, *lhs, *rhs_imm, None)),
            Inst::Binop { op, lhs, rhs } => {
                if let Some(Inst::Imm(k)) = func.insts.get(*rhs as usize) {
                    Some((*op, *lhs, *k, Some(*rhs)))
                } else {
                    None
                }
            }
            _ => None,
        }
    };
    // The fold reads `places[shl_src]` when the Shr is emitted, past the
    // source's coloring-visible live range (its last use is the Shl). It
    // is sound only when nothing between the pair can change that place:
    // both insts in one block, every intervening inst free of fixed
    // emit-level clobbers (calls, div/mod, register-count shifts,
    // atomics, mcpy), and no intervening definition colored onto the
    // same place.
    let mut block_of: Vec<u32> = vec![0; func.insts.len()];
    for (b, blk) in func.blocks.iter().enumerate() {
        for v in blk.inst_range.clone() {
            block_of[v as usize] = b as u32;
        }
    }
    let clobber_free = |inst: &Inst| -> bool {
        match inst {
            Inst::Imm(_)
            | Inst::Undef
            | Inst::ExceptionCode
            | Inst::ParentLocalAddr { .. }
            | Inst::ImmData(_)
            | Inst::ImmCode(_)
            | Inst::ImmExtCode(_)
            | Inst::BlockAddr(_)
            | Inst::LocalAddr(_)
            | Inst::Extend { .. }
            | Inst::Bswap { .. }
            | Inst::BitCount { .. }
            | Inst::Copy { .. }
            | Inst::FpCast { .. }
            | Inst::Neg(_)
            | Inst::Fneg(_)
            | Inst::Fma { .. }
            | Inst::ShiftOp { .. }
            | Inst::BitField { .. }
            | Inst::Load { .. }
            | Inst::LoadLocal { .. }
            | Inst::LoadIndexed { .. }
            | Inst::Store { .. }
            | Inst::StoreLocal { .. }
            | Inst::StoreIndexed { .. }
            | Inst::SegLoad { .. }
            | Inst::SegStore { .. }
            | Inst::SimdVal { .. }
            | Inst::VecBinop { .. }
            | Inst::VecInsert { .. }
            | Inst::VecSplat { .. }
            | Inst::VecConst { .. }
            | Inst::VecExtract { .. }
            | Inst::Select { .. } => true,
            // AArch64 `madd` / `msub` write only the result; the x86-64
            // lowering may form the product in a multiplicand's register.
            Inst::MulAdd { .. } => !target.is_x86_64(),
            Inst::BinopI { op, .. } => {
                !matches!(op, BinOp::Div | BinOp::Divu | BinOp::Mod | BinOp::Modu)
            }
            // Mulh / Mulhu join the divides: on x86_64 all six hijack
            // rdx:rax and push / pop around the sequence.
            Inst::Binop { op, .. } => !matches!(
                op,
                BinOp::Div
                    | BinOp::Divu
                    | BinOp::Mod
                    | BinOp::Modu
                    | BinOp::Mulh
                    | BinOp::Mulhu
                    | BinOp::Shl
                    | BinOp::Shr
                    | BinOp::Shru
            ),
            Inst::TlsAddr(_)
            | Inst::Udiv128 { .. }
            | Inst::Call { .. }
            | Inst::CallIndirect { .. }
            | Inst::CallExt { .. }
            | Inst::Mzero { .. }
            | Inst::Mcpy { .. }
            | Inst::AtomicRmw { .. }
            | Inst::AtomicCas { .. }
            | Inst::AtomicCas16 { .. }
            | Inst::AtomicLoad { .. }
            | Inst::AtomicStore { .. }
            | Inst::Intrinsic { .. }
            | Inst::Simd { .. }
            | Inst::InlineAsm { .. }
            | Inst::AllocaInit(_)
            | Inst::LifetimeEnd(_)
            | Inst::ParamRef { .. }
            | Inst::ParamPart { .. }
            | Inst::RetPart { .. }
            | Inst::AsmOut { .. }
            | Inst::AggParts { .. }
            | Inst::Phi { .. } => false,
        }
    };
    let fold_preserves_source = |shl_pc: ValueId, shr_pc: ValueId| -> bool {
        if block_of[shl_pc as usize] != block_of[shr_pc as usize] {
            return false;
        }
        let src_place = match func.insts.get(shl_pc as usize) {
            Some(inst) => match shift_shape(inst) {
                Some((_, src, _, _)) => places.get(src as usize).copied().unwrap_or(Place::None),
                None => return false,
            },
            None => return false,
        };
        for p in (shl_pc + 1)..shr_pc {
            let inst_p = &func.insts[p as usize];
            if !clobber_free(inst_p) {
                return false;
            }
            if produces_value(inst_p)
                && places.get(p as usize).copied().unwrap_or(Place::None) == src_place
            {
                return false;
            }
        }
        true
    };
    for (i, inst) in func.insts.iter().enumerate() {
        let Some((shr_op, shr_lhs, shr_k, shr_imm_v)) = shift_shape(inst) else {
            continue;
        };
        // An unread `Shr` is not emitted; the one reader the `Shl`'s count
        // then holds is another instruction.
        if shr_op != BinOp::Shr || !matches!(shr_k, 32 | 48 | 56) || use_counts[i] == 0 {
            continue;
        }
        let Some(shl_inst) = func.insts.get(shr_lhs as usize) else {
            continue;
        };
        let Some((shl_op, shl_src, shl_k, shl_imm_v)) = shift_shape(shl_inst) else {
            continue;
        };
        if shl_op != BinOp::Shl || shl_k != shr_k {
            continue;
        }
        if use_counts.get(shr_lhs as usize).copied().unwrap_or(0) != 1 {
            continue;
        }
        if !fold_preserves_source(shr_lhs, i as ValueId) {
            continue;
        }
        sxtw_source[i] = shl_src;
        sxtw_k[i] = shr_k;
        use_counts[shr_lhs as usize] = 0;
        if let Some(v) = shl_imm_v {
            let slot = &mut use_counts[v as usize];
            *slot = slot.saturating_sub(1);
        }
        if let Some(v) = shr_imm_v {
            let slot = &mut use_counts[v as usize];
            *slot = slot.saturating_sub(1);
        }
    }
    (sxtw_source, sxtw_k)
}

/// The single-use `y ^ -1` operands folded into `bic` / `orn` / `eon` (AArch64)
/// or `andn` (x86-64), as [`SelectionPlan::bit_not`]; a folded not's use count
/// drops to zero.
fn plan_bit_not(
    func: &FunctionSsa,
    target: Target,
    places: &[Place],
    use_counts: &mut [u32],
    tls: bool,
) -> BTreeMap<ValueId, (ValueId, ValueId)> {
    let is_x86 = target.is_x86_64();
    let mut bit_not = BTreeMap::new();
    for block in &func.blocks {
        for v in block.inst_range.clone() {
            if use_counts[v as usize] == 0 {
                continue;
            }
            let Inst::Binop { op, lhs, rhs } = func.insts[v as usize] else {
                continue;
            };
            let eligible = if is_x86 {
                op == BinOp::And
            } else {
                matches!(op, BinOp::And | BinOp::Or | BinOp::Xor)
            };
            if !eligible || lhs == rhs {
                continue;
            }
            for (not_v, other) in [(rhs, lhs), (lhs, rhs)] {
                if !block.inst_range.contains(&not_v)
                    || not_v >= v
                    || use_counts[not_v as usize] != 1
                {
                    continue;
                }
                let Inst::BinopI {
                    op: BinOp::Xor,
                    lhs: y,
                    rhs_imm: -1,
                } = func.insts[not_v as usize]
                else {
                    continue;
                };
                let tp = places[y as usize];
                if is_x86 {
                    let Place::IntReg(r) = tp else {
                        continue;
                    };
                    if X86_SCRATCH_PAIR.contains(&r) {
                        continue;
                    }
                }
                if place_survives(
                    func, target, places, use_counts, not_v, v, NO_VALUE, tp, tls,
                ) {
                    use_counts[not_v as usize] = 0;
                    bit_not.insert(v, (other, y));
                    break;
                }
            }
        }
    }
    bit_not
}

/// If `v` is an x86-64 `=@cc*` inline-asm flag output whose statement has no
/// non-value register store-backs that could clobber flags on exit, return its
/// condition-code nibble.
pub(crate) fn asm_flag_output_nibble(func: &FunctionSsa, v: ValueId) -> Option<u8> {
    use super::super::ir::AsmConstraint;
    let (site, op_idx) = match func.insts.get(v as usize)? {
        Inst::InlineAsm { asm, .. } => {
            let first = asm.operands.iter().position(|o| o.value && o.is_output)?;
            (v, first)
        }
        Inst::AsmOut { op, .. } => {
            let mut s = v.checked_sub(1)?;
            loop {
                match func.insts.get(s as usize)? {
                    Inst::InlineAsm { .. } => break (s, *op as usize),
                    Inst::AsmOut { .. } => s = s.checked_sub(1)?,
                    _ => return None,
                }
            }
        }
        _ => return None,
    };
    let Inst::InlineAsm { asm, .. } = func.insts.get(site as usize)? else {
        return None;
    };
    let AsmConstraint::Flags(nibble) = asm.operands.get(op_idx)?.constraint else {
        return None;
    };
    let has_mem_storeback = asm.operands.iter().any(|o| {
        o.is_output
            && !o.value
            && !matches!(
                o.constraint,
                AsmConstraint::Mem | AsmConstraint::MemBase | AsmConstraint::Bound(_)
            )
    });
    if has_mem_storeback {
        return None;
    }
    Some(nibble)
}

/// The block whose end stores each node the coloring saved around calls,
/// in place of a store ahead of each call: a node of one value whose
/// defining block holds none of the calls it crosses and, by the per-block
/// `weights`, runs less often than one of them alone, as outside a loop
/// holding the call. A sum over the calls would count calls that exclude
/// one another, as on the paths past an early return; a tie is no
/// evidence, as the estimate stops dividing past a nesting depth.
fn save_store_blocks(
    func: &FunctionSsa,
    (crossings, node_of): (&[(ValueId, Vec<ValueId>)], &[ValueId]),
    saved: &[bool],
    weights: &[u64],
) -> Vec<Option<crate::c5::ir::BlockId>> {
    let mut out = alloc::vec![None; saved.len()];
    if !saved.iter().any(|&s| s) {
        return out;
    }
    let mut block_of = alloc::vec![0usize; func.insts.len()];
    for (b, block) in func.blocks.iter().enumerate() {
        for v in block.inst_range.clone() {
            block_of[v as usize] = b;
        }
    }
    let mut members = alloc::vec![0u32; saved.len()];
    for &root in node_of {
        members[root as usize] += 1;
    }
    let mut hottest_call = alloc::vec![0u64; saved.len()];
    let mut in_def_block = alloc::vec![false; saved.len()];
    for (site, live) in crossings {
        let b = block_of[*site as usize];
        for &v in live {
            let root = node_of[v as usize] as usize;
            if saved[root] && members[root] == 1 {
                hottest_call[root] = hottest_call[root].max(weights[b]);
                in_def_block[root] |= block_of[root] == b;
            }
        }
    }
    for (root, out) in out.iter_mut().enumerate() {
        let b = block_of[root];
        if hottest_call[root] > weights[b] && !in_def_block[root] {
            *out = Some(b as crate::c5::ir::BlockId);
        }
    }
    out
}

/// Each call a node the coloring saved crosses, with the caller-saved
/// registers of those nodes and their slots, which the reservation grows
/// by, and the block-end stores of the nodes [`save_store_blocks`] places.
/// Nodes saved at no common call share a slot: one stored ahead of a call
/// holds its value only around it, and one stored where it is defined
/// is live across each call between. Two of the latter share it when
/// neither is live where the other is stored (`live_out`).
#[allow(clippy::type_complexity)]
fn call_save_lists(
    (crossings, node_of): (&[(ValueId, Vec<ValueId>)], &[ValueId]),
    (saved, node_cons, places): (&[bool], &[Option<NodeConstraints>], &[Place]),
    (store_in, live_out): (
        &[Option<crate::c5::ir::BlockId>],
        &dyn Fn(crate::c5::ir::BlockId, ValueId) -> bool,
    ),
    spill_count: &mut u32,
) -> (
    Vec<(ValueId, Vec<CallSave>)>,
    Vec<(crate::c5::ir::BlockId, CallSave)>,
) {
    if !saved.iter().any(|&s| s) {
        return (Vec::new(), Vec::new());
    }
    let store_in = |node: usize| store_in.get(node).copied().flatten();
    let in_reg = |v: ValueId| matches!(places[v as usize], Place::IntReg(_) | Place::FpReg(_));
    let mut sites_of: Vec<Vec<usize>> = alloc::vec![Vec::new(); saved.len()];
    for (k, (_, live)) in crossings.iter().enumerate() {
        for &v in live {
            let root = node_of[v as usize] as usize;
            if saved[root] && in_reg(v) && sites_of[root].last() != Some(&k) {
                sites_of[root].push(k);
            }
        }
    }
    // The units taken at each call, by the nodes placed so far.
    let mut taken: Vec<Vec<u32>> = alloc::vec![Vec::new(); crossings.len()];
    let mut slot = alloc::vec![u32::MAX; saved.len()];
    let mut end = 0u32;
    // The nodes stored where they are defined: slot, units, block, node.
    let mut at_def: Vec<(u32, u32, crate::c5::ir::BlockId, usize)> = Vec::new();
    for (node, sites) in sites_of.iter().enumerate().filter(|(_, s)| !s.is_empty()) {
        let units = node_cons[node].map_or(1, |c| c.wide.units());
        let def = store_in(node);
        let clash = |s: u32| {
            def.is_some_and(|b| {
                (at_def.iter()).any(|&(s2, u2, b2, n2)| {
                    s < s2 + u2
                        && s2 < s + units
                        && (live_out(b2, node as ValueId) || live_out(b, n2 as ValueId))
                })
            })
        };
        let free = |s: u32| {
            (sites.iter()).all(|&k| (s..s + units).all(|u| !taken[k].contains(&u))) && !clash(s)
        };
        let s = (0..).find(|&s| free(s)).unwrap_or(0);
        for &k in sites {
            taken[k].extend(s..s + units);
        }
        if let Some(b) = def {
            at_def.push((s, units, b, node));
        }
        slot[node] = *spill_count + s;
        end = end.max(s + units);
    }
    *spill_count += end;
    let mut out = Vec::new();
    for (site, live) in crossings {
        let mut saves: Vec<CallSave> = Vec::new();
        for &v in live {
            let root = node_of[v as usize] as usize;
            if !saved[root] || saves.iter().any(|s| s.slot == slot[root]) {
                continue;
            }
            let (reg, is_fp) = match places[v as usize] {
                Place::IntReg(r) => (r, false),
                Place::FpReg(r) => (r, true),
                _ => continue,
            };
            let wide = node_cons[root].map_or(VecWidth::Scalar, |c| c.wide);
            saves.push(CallSave {
                reg,
                is_fp,
                wide,
                slot: slot[root],
                stored: store_in(root).is_some(),
            });
        }
        if !saves.is_empty() {
            out.push((*site, saves));
        }
    }
    out.sort_unstable_by_key(|&(site, _)| site);
    let mut stores = Vec::new();
    for (node, b) in (0..saved.len()).filter_map(|n| Some((n, store_in(n)?))) {
        let (reg, is_fp) = match places[node] {
            Place::IntReg(r) => (r, false),
            Place::FpReg(r) => (r, true),
            _ => continue,
        };
        if sites_of[node].is_empty() {
            continue;
        }
        let wide = node_cons[node].map_or(VecWidth::Scalar, |c| c.wide);
        let slot = slot[node];
        stores.push((
            b,
            CallSave {
                reg,
                is_fp,
                wide,
                slot,
                stored: false,
            },
        ));
    }
    (out, stores)
}

/// The stores and loads of the saves around regions the coloring chose, with a
/// slot per node, which the reservation grows by, and the stores at the end
/// of a block of the values saved around calls, `def_stores`.
fn loop_save_code(
    loops: Option<&super::loop_saves::LoopSaves<'_>>,
    saved: &[(u32, ValueId)],
    (node_cons, places): (&[Option<NodeConstraints>], &[Place]),
    def_stores: Vec<(crate::c5::ir::BlockId, CallSave)>,
    spill_count: &mut u32,
) -> LoopSaveCode {
    type Lists = BTreeMap<crate::c5::ir::BlockId, Vec<CallSave>>;
    let [
        mut stores,
        mut stores_at_start,
        mut loads_at_start,
        mut loads_at_end,
    ] = [(); 4].map(|_| Lists::new());
    let mut slots: BTreeMap<ValueId, u32> = BTreeMap::new();
    let at = |list: &mut Lists, b: crate::c5::ir::BlockId, save: CallSave| {
        let saves = list.entry(b).or_default();
        if !saves.contains(&save) {
            saves.push(save);
        }
    };
    for &(l, node) in saved {
        let Some(info) = loops else { break };
        let (reg, is_fp) = match places[node as usize] {
            Place::IntReg(r) => (r, false),
            Place::FpReg(r) => (r, true),
            _ => continue,
        };
        let (Some(t), Some(store)) = (info.through(l, node), info.store(l)) else {
            continue;
        };
        let wide = node_cons[node as usize].map_or(VecWidth::Scalar, |c| c.wide);
        let slot = *slots.entry(node).or_insert_with(|| {
            let s = *spill_count;
            *spill_count += wide.units();
            s
        });
        let save = CallSave {
            reg,
            is_fp,
            wide,
            slot,
            stored: false,
        };
        match store {
            super::loop_saves::Store::End(b) => at(&mut stores, b, save),
            super::loop_saves::Store::Start(b) => at(&mut stores_at_start, b, save),
        }
        for &r in &t.reloads {
            match r {
                super::loop_saves::Reload::Start(b) => at(&mut loads_at_start, b, save),
                super::loop_saves::Reload::End(b) => at(&mut loads_at_end, b, save),
            }
        }
    }
    for (b, save) in def_stores {
        stores.entry(b).or_default().push(save);
    }
    LoopSaveCode {
        stores: stores.into_iter().collect(),
        stores_at_start: stores_at_start.into_iter().collect(),
        loads_at_start: loads_at_start.into_iter().collect(),
        loads_at_end: loads_at_end.into_iter().collect(),
    }
}

/// Values live across each `Inst::InlineAsm` site, paired with the
/// registers that site's lowering writes. Empty for a function with no
/// inline asm, the common case, where the sweep is skipped entirely.
fn asm_live_values(
    func: &FunctionSsa,
    liveness: &super::liveness::Liveness,
    target: Target,
    fixed: FixedRegs,
) -> Vec<AsmSite> {
    if !func
        .insts
        .iter()
        .any(|inst| matches!(inst, Inst::InlineAsm { .. }))
    {
        return Vec::new();
    }
    let live = liveness.values_live_after(func, &|inst| matches!(inst, Inst::InlineAsm { .. }));
    live.into_iter()
        .map(|(site, mut live)| {
            if let Inst::InlineAsm { asm, args } = &func.insts[site as usize] {
                late_read_args(asm, args, &mut live);
            }
            asm_site(func, site, live, target, fixed, false)
        })
        .collect()
}

/// The [`AsmSite`] of `site`, `live` the values live across it.
fn asm_site(
    func: &FunctionSsa,
    site: ValueId,
    live: Vec<ValueId>,
    target: Target,
    fixed: FixedRegs,
    full: bool,
) -> AsmSite {
    let Inst::InlineAsm { asm, args } = &func.insts[site as usize] else {
        return AsmSite {
            site,
            live,
            full,
            gpr: 0,
            fpr: 0,
            values: Vec::new(),
        };
    };
    let (gpr, fpr) = asm_write_masks(func, asm, args, target, fixed, full);
    let mut values: Vec<(ValueId, u32, u32)> = live.iter().map(|&v| (v, gpr, fpr)).collect();
    if target.is_aarch64() {
        values.extend(
            super::super::aarch64::emit::asm_site_bound_values(func, asm, args, site, fixed)
                .into_iter()
                .map(|v| (v, gpr, fpr)),
        );
    } else {
        values.extend(super::super::x86_64::emit::asm_site_bound_values(
            func, asm, args, site, fixed, target, full,
        ));
    }
    values.sort_unstable();
    values.dedup();
    AsmSite {
        site,
        live,
        full,
        gpr,
        fpr,
        values,
    }
}

/// The GP registers `places` gives the values live across `s`.
fn asm_live_gprs(s: &AsmSite, places: &[Place]) -> u32 {
    s.live.iter().fold(0, |m, &v| match places[v as usize] {
        Place::IntReg(r) => m | 1 << r,
        _ => m,
    })
}

/// Whether a bound x86-64 statement finds its scratch among the registers
/// `places` leaves free at `s`.
fn asm_scratch_suffices(
    func: &FunctionSsa,
    s: &AsmSite,
    places: &[Place],
    use_counts: &[u32],
    fixed: FixedRegs,
    target: Target,
) -> bool {
    let Inst::InlineAsm { asm, args } = &func.insts[s.site as usize] else {
        return true;
    };
    super::super::x86_64::emit::asm_bound_scratch_suffices(
        func,
        asm,
        args,
        places,
        &asm_output_places(func, s.site, places, use_counts),
        asm_live_gprs(s, places),
        fixed,
        target,
    )
}

/// Join the arguments a site reads after its template -- an output's
/// address, an `i`-class value -- to the values live across it.
fn late_read_args(asm: &crate::c5::ir::AsmBlock, args: &[u32], values: &mut Vec<ValueId>) {
    use crate::c5::ir::AsmConstraint;
    for (op, &a) in asm.operands.iter().zip(args) {
        let late = match op.constraint {
            AsmConstraint::Bound(_) | AsmConstraint::Mem | AsmConstraint::MemBase => false,
            AsmConstraint::Imm => true,
            _ => op.is_output,
        };
        if late && !op.static_arg && !op.value && !values.contains(&a) {
            values.push(a);
        }
    }
    values.sort_unstable();
}

/// One inline-asm site: the values live across it, the registers its
/// lowering writes, and each value kept out of some of them with its masks:
/// all for those live across it, the target's choice for bound operands.
#[derive(Clone)]
struct AsmSite {
    site: ValueId,
    live: Vec<ValueId>,
    /// A bound x86-64 statement reserves its whole scratch need.
    full: bool,
    gpr: u32,
    fpr: u32,
    values: Vec<(ValueId, u32, u32)>,
}

/// The registers an inline-asm statement's lowering writes on `target`:
/// the clobber list, the operand registers and, on x86_64, the operand
/// staging register or a bound statement's reserved scratch.
fn asm_write_masks(
    func: &FunctionSsa,
    asm: &crate::c5::ir::AsmBlock,
    args: &[u32],
    target: Target,
    fixed: FixedRegs,
    full: bool,
) -> (u32, u32) {
    if target.is_aarch64() {
        super::super::aarch64::emit::asm_site_write_masks(func, asm, args, fixed)
    } else {
        super::super::x86_64::emit::asm_site_write_masks(func, asm, args, fixed, target, full)
    }
}

/// Union of the register masks the inline-asm sites give a value
/// ([`AsmSite`]), by phi-congruence-class root: the colorer must not place
/// the class in one, or a block would destroy the value. Indexed by root
/// rather than by value because a class shares one place, and a member
/// whose own instruction yields no result still reads that place. Empty
/// when no site writes a register.
fn asm_forbid_masks(func: &FunctionSsa, sites: &[AsmSite], node_of: &[ValueId]) -> Vec<(u32, u32)> {
    if sites.iter().all(|s| s.gpr == 0 && s.fpr == 0) {
        return Vec::new();
    }
    let mut out = alloc::vec![(0u32, 0u32); func.insts.len()];
    for s in sites {
        for &(v, gpr, fpr) in &s.values {
            let entry = &mut out[node_of[v as usize] as usize];
            entry.0 |= gpr;
            entry.1 |= fpr;
        }
    }
    out
}

/// Registers no allocation and no lowering of this compiler leaves dead:
/// the stack and frame pointers, and on AArch64 the link register, the
/// platform register and x19, the emit pass's third scratch. An
/// inline-asm block naming one preserves it around its body.
fn abi_reserved_gprs(target: Target) -> u32 {
    if target.is_aarch64() {
        (1 << 18) | (1 << 19) | (1 << 29) | (1 << 30) | (1 << 31)
    } else {
        (1 << 4) | (1 << 5)
    }
}

/// The callee-saved registers an inline-asm block writes, which the
/// prologue saves and the epilogue restores, as `(gpr, fpr)` masks.
///
/// Preserving one at the site instead is a save mid-function. The edges
/// that leave the block without running its restore -- an `asm goto`
/// label the exception table branches to, and any other reference to a
/// label that is not a branch of the template -- then carry the register
/// saved where the rest carry it live, so its location differs between
/// the paths that join, which a per-address unwind table such as DWARF
/// CFI has no form for, and the value the site saved is never read back.
/// The prologue's save is the form such a table expresses and it costs
/// the function one pair rather than one per site.
///
/// The registers [`abi_reserved_gprs`] names are excluded: the frame
/// owns them, and a naked function has no prologue at all, so their
/// sites preserve them.
fn asm_callee_saved(
    func: &FunctionSsa,
    sites: &[AsmSite],
    conv_banks: &RegBanks,
    target: Target,
    conv_target: Target,
) -> (u32, u32) {
    if func.is_naked {
        return (0, 0);
    }
    let mask = |regs: &[u8]| regs.iter().fold(0u32, |m, &r| m | 1 << r);
    let callee_gpr = mask(&conv_banks.callee_gprs) & !abi_reserved_gprs(target);
    let callee_fpr = (0u8..u32::BITS as u8)
        .filter(|&r| fp_callee_saved(conv_target, r))
        .fold(0u32, |m, r| m | 1 << r);
    let (gpr, fpr) = sites
        .iter()
        .fold((0u32, 0u32), |(g, f), s| (g | s.gpr, f | s.fpr));
    (gpr & callee_gpr, fpr & callee_fpr)
}

/// Registers an inline-asm statement preserves around its body, for
/// [`Allocation::asm_preserve`]: the ABI-reserved ones, which hold what
/// the function runs on and which no prologue save list covers, and the
/// realigned frame's base (`emit_common::region_base`).
///
/// A save at the site is restored on the statement's own exits -- the
/// fall-through and one trampoline per `asm goto` label -- and on no
/// other edge. So nothing else belongs here:
///
/// * the callee-saved registers a block writes ride the prologue's save
///   list ([`asm_callee_saved`]), where the epilogue restores them on
///   every path out of the function;
/// * a value live across the site does not sit in a register the site
///   writes at all ([`asm_forbid_masks`]); the colorer spills it
///   instead, and a spilled value's location is the same on every edge
///   that reaches a reader.
///
/// A naked function preserves nothing: it has no prologue, no epilogue
/// and no frame, the compiler emits nothing around the statement that
/// reads a register, and a save at the site would address storage that
/// does not exist.
fn asm_preserve_masks(func: &FunctionSsa, target: Target, region_base: Option<u8>) -> (u32, u32) {
    if func.is_naked {
        return (0, 0);
    }
    (
        abi_reserved_gprs(target) | region_base.map_or(0, |r| 1 << r),
        0,
    )
}

/// What [`check_allocation`] reads of the saves: whether two values share
/// a register, and the saves around each call.
#[cfg(any(feature = "codegen_test", all(debug_assertions, feature = "std")))]
type SavesRead<'a> = (
    &'a dyn Fn(ValueId, ValueId) -> bool,
    &'a [(ValueId, Vec<CallSave>)],
);

/// [`check_allocation`] of every allocation in a debug build, and in a
/// `codegen_test` build of those `BADC_VERIFY_ALLOC` or the thread asks
/// for.
#[cfg(any(feature = "codegen_test", all(debug_assertions, feature = "std")))]
fn verify_allocation(
    func: &FunctionSsa,
    places: &[Place],
    (target, banks): (Target, &RegBanks),
    liveness: &super::liveness::Liveness,
    fp_const: &[bool],
    use_counts: &[u32],
    saves: SavesRead<'_>,
) {
    if cfg!(debug_assertions)
        || ALLOCATION_CHECK.with(|c| c.get())
        || std::env::var_os("BADC_VERIFY_ALLOC").is_some()
    {
        check_allocation(
            func,
            places,
            (target, banks),
            liveness,
            fp_const,
            use_counts,
            saves,
        );
    }
}

/// Check the register-allocation correctness invariants against the
/// CFG liveness. Prints each violating value, the invariant it broke,
/// and the function's entry pc, then stops the compile naming the
/// first, as the SSA checks do. It is intentionally O(n^2) within a
/// physical location -- correctness, not speed, is the goal here.
///
/// Invariants checked:
///
/// * Distinct location: two values that interfere (overlapping live
///   ranges) must not share a physical location (register or spill slot).
/// * Cross-call discipline: a value whose live range spans a call must
///   be callee-saved or spilled, never caller-saved (the call clobbers
///   the caller bank).
/// * Register class: a value's place must match its register class (FP
///   value in an FP register, integer value in an integer register or
///   slot).
/// * FP phi class: a phi's register class must match every operand's,
///   apart from the float constant the phi lowering re-materializes.
/// * Block coverage: no instruction or terminator inside a block reads a
///   value covered by no block's `inst_range`.
/// * Asm outputs: an `AsmOut` follows its statement in its block.
/// * Scratch pair: on x86-64, no value a call, an inline-asm statement or
///   a jump through a register reads, and none living across the statement
///   or out of that block, holds a register of [`X86_SCRATCH_PAIR`]: those
///   lowerings take the pair unasked.
///
/// The placement invariants are checked over the covered values only --
/// the tape the emit walks. `prune_unreachable` leaves a deleted block's
/// instructions in `insts` as inert immediates; nothing emits them, so
/// their place names no register any code writes. The coverage check is
/// what establishes that per function rather than assuming it.
/// Two values `shares` names may hold one register while both are live: one
/// lies in a loop the other's register is saved around. A register a call
/// saves around itself (`call_saves`) holds a value across it.
#[cfg(any(feature = "codegen_test", all(debug_assertions, feature = "std")))]
fn check_allocation(
    func: &FunctionSsa,
    places: &[Place],
    (target, banks): (Target, &RegBanks),
    liveness: &super::liveness::Liveness,
    fp_const: &[bool],
    use_counts: &[u32],
    (shares, call_saves): SavesRead<'_>,
) {
    let first = core::cell::RefCell::new(None::<alloc::string::String>);
    let report = |msg: alloc::string::String| {
        eprintln!(
            "VERIFY-VIOLATION fn={} ent_pc={}: {msg}",
            func.name, func.ent_pc
        );
        first.borrow_mut().get_or_insert(msg);
    };
    let covered = |v: usize| liveness.in_cfg(v as ValueId);
    // An instruction the emit skips writes no register.
    let skipped = |v: usize| {
        super::emit_common::is_dead_pure_counts(func, &func.insts[v], v as ValueId, use_counts)
    };

    // Block coverage: a value no block's `inst_range` covers must have no
    // reader inside one.
    for (b, blk) in func.blocks.iter().enumerate() {
        let read = |user: &str, v: ValueId| {
            if v != NO_VALUE && (v as usize) < func.insts.len() && !covered(v as usize) {
                report(alloc::format!(
                    "block coverage: {user} reads v{v}, which no block's inst_range covers"
                ));
            }
        };
        for idx in blk.inst_range.clone() {
            for_each_operand(&func.insts[idx as usize], |op| {
                read(&alloc::format!("v{idx}"), op)
            });
        }
        let term = alloc::format!("b{b}'s terminator");
        blk.terminator.for_each_operand(|v| read(&term, v));
    }

    // Register class: a value's place must match its register file. A value
    // the emit does not issue -- a constant its readers take as an immediate
    // -- leaves its place unread, and the coloring sets it no class.
    let emitted = operands_read(func, use_counts);
    for (v, inst) in func.insts.iter().enumerate() {
        if !covered(v) || !produces_value(inst) || !emitted[v] {
            continue;
        }
        let is_fp = produces_fp_result(inst) || fp_const[v];
        match places.get(v).copied().unwrap_or(Place::None) {
            Place::FpReg(_) if !is_fp => report(alloc::format!(
                "class: integer v{v} placed in an fp register"
            )),
            Place::IntReg(_) if is_fp => report(alloc::format!(
                "class: fp v{v} placed in an integer register"
            )),
            _ => {}
        }
    }

    // FP phi class: a phi's register class must match every operand's.
    // An FP phi is permitted (its root and operands all live in the FP
    // file), but a phi must never merge an FP value with an integer one
    // -- the predecessor-exit move that lowers the phi copies within one
    // register file, so a class-crossing operand would emit a bit-
    // reinterpreting move into the wrong file.
    for (v, inst) in func.insts.iter().enumerate() {
        let Inst::Phi { incoming, kind } = inst else {
            continue;
        };
        if !covered(v) {
            continue;
        }
        let phi_fp = produces_fp_result(inst);
        for &(_, src) in incoming {
            if (src as usize) >= func.insts.len() {
                continue;
            }
            // `result_kind` classes every `Imm` in the integer file, so a
            // float constant reaches an FP phi integer-classed;
            // `emit_phi_predecessor_moves` re-materializes it into the FP
            // destination rather than copying within a file. An
            // indeterminate income takes no move.
            if super::emit_common::phi_income_reads_no_place(func, *kind, src) {
                continue;
            }
            let op_fp = produces_fp_result(&func.insts[src as usize]);
            if op_fp != phi_fp {
                report(alloc::format!(
                    "phi class: phi v{v} (fp={phi_fp}) merges operand v{src} (fp={op_fp}) of a different register class"
                ));
            }
        }
    }

    // Cross-call discipline and distinct location, from the values live
    // just after each call and each definition: a caller-saved register
    // does not survive a call, and a value's place holds no other value
    // live where it is written. One sweep, so the check costs what the
    // interference graph does and not the square of a place's values.
    let key = |p: Place| -> Option<(u8, u32)> {
        match p {
            Place::IntReg(r) => Some((0, r as u32)),
            Place::FpReg(r) => Some((1, r as u32)),
            Place::Spill(s) => Some((2, s)),
            Place::None => None,
        }
    };
    let key_of = |v: ValueId| key(places.get(v as usize).copied().unwrap_or(Place::None));
    let mut shared: Vec<(ValueId, ValueId)> = Vec::new();
    // Scratch pair: the x86-64 lowering of a call, of an inline-asm
    // statement and of a jump through a register takes the pair without
    // asking who holds it, so no value such a site reads, and none living
    // across an asm statement or out of such a block, holds it.
    let in_pair = |v: ValueId| match places.get(v as usize) {
        Some(&Place::IntReg(r)) if target.is_x86_64() && covered(v as usize) => {
            X86_SCRATCH_PAIR.contains(&r).then_some(r)
        }
        _ => None,
    };
    let pair_free = |v: ValueId, held: &str| {
        if let Some(r) = in_pair(v) {
            report(alloc::format!(
                "scratch: v{v} holds r{r} of the scratch pair, {held}"
            ));
        }
    };
    let tls = tls_addr_is_call(target, func);
    liveness.for_each_point(func, |at, live| {
        let inst = &func.insts[at as usize];
        let asm = matches!(inst, Inst::InlineAsm { .. });
        if asm || is_call_site(inst, tls) {
            let held = alloc::format!("which the lowering of v{at} takes: it reads the value");
            for_each_operand(inst, |op| {
                pair_free(op, &held);
                if let Some(parts @ Inst::AggParts { .. }) = func.insts.get(op as usize) {
                    for_each_operand(parts, |p| pair_free(p, &held));
                }
            });
        }
        if asm {
            let held = alloc::format!("which the asm statement v{at} takes: it lives across it");
            live.for_each(|w| {
                if w != at {
                    pair_free(w, &held);
                }
            });
        }
        if matches!(inst, Inst::AsmOut { .. }) {
            pair_free(at, "which its asm statement takes");
        }
        if inst.call_conv().is_some() {
            let (gpr, fpr) = call_clobbers(inst, target, target, FixedRegs::NONE);
            // A register the call saves and restores around itself.
            let kept = (call_saves.iter())
                .find(|(site, _)| *site == at)
                .map_or(&[][..], |(_, s)| s.as_slice());
            let kept = |r: u8, fp: bool| kept.iter().any(|s| s.reg == r && s.is_fp == fp);
            live.for_each(|v| {
                if v == at || !covered(v as usize) {
                    return;
                }
                match places.get(v as usize).copied().unwrap_or(Place::None) {
                    Place::IntReg(r) if kept(r, false) => {}
                    Place::FpReg(r) if kept(r, true) => {}
                    Place::IntReg(r) if banks.caller_gprs.contains(&r) || gpr & (1 << r) != 0 => {
                        report(alloc::format!(
                            "cross-call: v{v} in int reg {r}, which the call at v{at} may \
                             change, is live across it"
                        ))
                    }
                    Place::FpReg(r) if banks.caller_fprs.contains(&r) || fpr & (1 << r) != 0 => {
                        report(alloc::format!(
                            "cross-call: v{v} in fp reg {r}, which the call at v{at} may \
                             change, is live across it"
                        ))
                    }
                    _ => {}
                }
            });
        }
        let Some(k) = key_of(at) else {
            return;
        };
        live.for_each(|w| {
            let pair = (at.min(w), at.max(w));
            if w == at
                || !covered(w as usize)
                || key_of(w) != Some(k)
                || (k.0 < 2 && shares(pair.0, pair.1))
                || shared.contains(&pair)
            {
                return;
            }
            shared.push(pair);
            report(alloc::format!(
                "interference: v{} and v{} share place {k:?} yet interfere",
                pair.0,
                pair.1
            ));
        });
    });

    for (b, blk) in func.blocks.iter().enumerate() {
        if matches!(
            blk.terminator,
            Terminator::JumpTable { .. } | Terminator::GotoIndirect { .. }
        ) {
            let held = alloc::format!("which b{b}'s jump through a register takes");
            (liveness.block_liveness())
                .for_each_live_out(b as crate::c5::ir::BlockId, |v| pair_free(v, &held));
            blk.terminator.for_each_operand(|v| pair_free(v, &held));
        }
    }

    // Parameter shuffle clobber: the entry placement moves each
    // parameter from its distinct incoming argument register to its home.
    // When the homes of the reads opening the entry block
    // (`emit_common::entry_read_run`) are distinct the emit runs them as a
    // parallel copy that reads every source before any write, so a home
    // equal to another parameter's incoming register is harmless. Every
    // other read -- all of them when two of those homes coincide -- is
    // placed at its position, and then any value defined before it -- an
    // earlier parameter, a constant -- whose register is its incoming
    // register overwrites it before it is read. This models that exact
    // condition (the witnesses are the four-parameter
    // `param_incoming_reg_clobber.c` shape, the constant of
    // `param_incoming_reg_constant_clobber.c` and the parts of
    // `struct_multi_byval.c`).
    if !func.is_variadic {
        let mut used = alloc::vec![false; func.insts.len()];
        for (v, inst) in func.insts.iter().enumerate() {
            if !covered(v) {
                continue;
            }
            for_each_operand(inst, |op| {
                if (op as usize) < used.len() {
                    used[op as usize] = true;
                }
            });
        }
        for block in &func.blocks {
            block.terminator.for_each_operand(|op| {
                if (op as usize) < used.len() {
                    used[op as usize] = true;
                }
            });
        }
        let plan = param_incoming_plan(func, target);
        // (value index, home, incoming register) for each used integer
        // `ParamRef` / `ParamPart` placed in a register or spill slot.
        let mut params: Vec<(usize, Place, u8)> = Vec::new();
        for (vid, inst) in func.insts.iter().enumerate() {
            // An unread read emits nothing.
            if !used[vid] || !covered(vid) || use_counts.get(vid) == Some(&0) {
                continue;
            }
            let Some((false, incoming)) = incoming_reg(&plan, inst) else {
                continue;
            };
            let home = places.get(vid).copied().unwrap_or(Place::None);
            if matches!(home, Place::IntReg(_) | Place::Spill(_)) {
                params.push((vid, home, incoming));
            }
        }
        let run = super::emit_common::entry_read_run(func, use_counts);
        let batch: Vec<Place> = params
            .iter()
            .filter(|p| run.contains(&p.0))
            .map(|p| p.1)
            .collect();
        let batched = (0..batch.len())
            .all(|a| ((a + 1)..batch.len()).all(|b| key(batch[a]) != key(batch[b])));
        for &(vid, _, incoming) in &params {
            if batched && run.contains(&vid) {
                continue;
            }
            let writes = |v: &usize| covered(*v) && produces_value(&func.insts[*v]) && !skipped(*v);
            for v in (0..vid).filter(writes) {
                let home = places.get(v).copied().unwrap_or(Place::None);
                if matches!(home, Place::IntReg(r) if r == incoming) {
                    report(alloc::format!(
                        "param-shuffle-clobber: v{} home {:?} is the incoming register \
                         of later ParamRef v{}; per-inst placement clobbers it",
                        v,
                        home,
                        vid
                    ));
                }
            }
        }
    }

    // Result-register read: a `RetPart` follows a call in its block, and
    // nothing between them sits in or implicitly writes its register.
    let tls_call = tls_addr_is_call(target, func);
    for block in &func.blocks {
        for v in block.inst_range.clone() {
            let Some((fp, reg)) = ret_part_reg(target, &func.insts[v as usize]) else {
                continue;
            };
            let mut after_call = false;
            for u in (block.inst_range.start..v).rev() {
                let inst = &func.insts[u as usize];
                if is_call_site(inst, tls_call) {
                    after_call = true;
                    break;
                }
                let held = match places.get(u as usize).copied().unwrap_or(Place::None) {
                    Place::IntReg(r) => !fp && r == reg,
                    Place::FpReg(r) => fp && r == reg,
                    _ => false,
                };
                let implicit =
                    target.is_x86_64() && !fp && x86_implicit_writes(inst) >> reg & 1 != 0;
                if ((held && produces_value(inst)) || implicit) && !skipped(u as usize) {
                    report(alloc::format!(
                        "ret-part-clobber: v{u} writes the result register RetPart v{v} reads"
                    ));
                }
            }
            if !after_call {
                report(alloc::format!(
                    "ret-part: v{v} follows no call in its block"
                ));
            }
        }
    }
    for (site, saves) in call_saves {
        let held = match places.get(*site as usize) {
            Some(&Place::IntReg(r)) => Some((false, r)),
            Some(&Place::FpReg(r)) => Some((true, r)),
            _ => None,
        };
        if saves.iter().any(|s| Some((s.is_fp, s.reg)) == held) {
            report(alloc::format!(
                "call-save-result: call v{site} restores the register its result is placed in"
            ));
        }
    }
    let reads = ret_part_reads(func, target);
    for (site, saves) in call_saves {
        let Some(&(gpr, fpr)) = reads.get(site) else {
            continue;
        };
        for s in saves {
            if (if s.is_fp { fpr } else { gpr }) >> s.reg & 1 != 0 {
                report(alloc::format!(
                    "ret-part-restore: call v{site} restores the result register its RetPart reads"
                ));
            }
        }
    }

    for block in &func.blocks {
        for v in block.inst_range.clone() {
            if !matches!(func.insts[v as usize], Inst::AsmOut { .. }) {
                continue;
            }
            let at = (block.inst_range.start..v)
                .rev()
                .find(|&u| !matches!(func.insts[u as usize], Inst::AsmOut { .. }));
            if !at.is_some_and(|u| matches!(func.insts[u as usize], Inst::InlineAsm { .. })) {
                report(alloc::format!(
                    "asm-out: v{v} follows no inline asm statement in its block"
                ));
            }
        }
    }
    if let Some(msg) = first.into_inner() {
        panic!("ICE: allocation check: `{}`: {msg}", func.name);
    }
}

/// Coloring constraints for one allocation node (a phi-congruence
/// root). Absent for values that are not the root of their class or
/// that define no placed value.
#[derive(Clone, Copy)]
pub(crate) struct NodeConstraints {
    /// The node's value lives in the FP register file.
    pub is_fp: bool,
    /// The node's live range crosses a call, so a caller-saved
    /// register would be clobbered; it must take a callee-saved
    /// register, spill, or be saved around each call it crosses.
    pub must_callee: bool,
    /// The registers the calls the node crosses clobber.
    pub call_forbid: u64,
    /// What saving a caller-saved register around those calls costs
    /// ([`call_save_costs`]), against a spill and against opening a
    /// callee-saved register, which saves it once per call of the function.
    /// Zero takes no caller-saved register.
    pub save_cost: u64,
    /// What spilling costs: a load at each use and a store at each
    /// definition, by block frequency and size ([`cost_weights`]).
    pub spill_cost: u64,
    /// The part of `spill_cost` at the definitions and at the uses no loop
    /// holds that does not hold the definition ([`level_use_weights`]).
    pub level_cost: u64,
    /// Preferred register, honored when free and bank-legal.
    pub hint: Option<u8>,
    /// Physical registers (in this node's bank) the colorer must not
    /// assign, beyond interference. Bit `r` set forbids register `r`.
    /// Used to keep a `ParamRef` off the incoming argument register of a
    /// later same-bank `ParamRef`, whose incoming value is still live.
    pub forbid: u64,
    /// Registers (in this node's bank) the colorer passes over, the hint
    /// included, for another free caller-saved one ([`x86_preferences`]).
    pub avoid: u64,
    /// The part of `avoid` an instruction in a loop writes while the node
    /// is live: the emit saves and restores it around that instruction at
    /// every iteration, so a callee-saved register is taken first.
    pub loop_avoid: u64,
    /// The vector width, whose spill takes two or four units.
    pub wide: VecWidth,
    /// Nodes whose register, or hint while uncolored, this one prefers next.
    pub follow: [Option<ValueId>; 4],
}

/// Result of coloring the interference graph. Which of the colored
/// registers the emitted code actually writes is decided by `allocate`,
/// which reads the final use counts the coloring cannot know.
pub(crate) struct Coloring {
    /// Placement per value. Non-root values inherit their root's
    /// placement; nodes with no constraint stay `Place::None`.
    pub places: Vec<Place>,
    pub spill_count: u32,
    /// Per node: in a caller-saved register saved around the calls it
    /// crosses.
    pub saved: Vec<bool>,
    /// `(loop, node)`: a node whose register is saved around a loop
    /// ([`super::loop_saves`]).
    pub loop_saved: Vec<(u32, ValueId)>,
}

#[cfg(any(feature = "codegen_test", all(debug_assertions, feature = "std")))]
thread_local! {
    /// Per-thread request for the allocation check `BADC_VERIFY_ALLOC`
    /// enables, set by [`with_allocation_check`].
    static ALLOCATION_CHECK: core::cell::Cell<bool> = const { core::cell::Cell::new(false) };
}

/// Run `f` with every allocation on this thread checked, as under
/// `BADC_VERIFY_ALLOC`: a violation panics.
#[cfg(all(test, feature = "codegen_test"))]
pub(crate) fn with_allocation_check<R>(f: impl FnOnce() -> R) -> R {
    let prior = ALLOCATION_CHECK.with(|c| c.replace(true));
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            ALLOCATION_CHECK.with(|c| c.set(self.0));
        }
    }
    let _restore = Restore(prior);
    f()
}

#[cfg(feature = "std")]
thread_local! {
    /// Per-thread override for the register-pressure caps. `Some((g, f))`
    /// forces the integer / FP bank caps; `None` (the default) consults
    /// the environment. Tests that need a specific pressure level set this
    /// via [`with_pool_size_override`] so a parallel test on another thread
    /// does not see the change.
    static POOL_SIZE_OVERRIDE: core::cell::Cell<Option<(usize, usize)>> =
        const { core::cell::Cell::new(None) };
}

/// Run `f` on the whole register file in its default order, which the
/// pressure caps and `BADC_X86_SCRATCH_FIRST` change otherwise: for a test
/// that asserts on the registers or bytes an allocation gives.
#[cfg(all(test, feature = "std"))]
pub(crate) fn with_default_registers<R>(f: impl FnOnce() -> R) -> R {
    with_pool_size_override(usize::MAX, usize::MAX, f)
}

/// Run `f` with the per-thread register-pressure caps set to
/// `(max_gpr, max_fpr)`, restoring the prior value on return or unwind.
#[cfg(all(test, feature = "std"))]
pub(crate) fn with_pool_size_override<R>(
    max_gpr: usize,
    max_fpr: usize,
    f: impl FnOnce() -> R,
) -> R {
    let prior = POOL_SIZE_OVERRIDE.with(|cell| cell.replace(Some((max_gpr, max_fpr))));
    struct Restore(Option<(usize, usize)>);
    impl Drop for Restore {
        fn drop(&mut self) {
            POOL_SIZE_OVERRIDE.with(|cell| cell.set(self.0));
        }
    }
    let _restore = Restore(prior);
    f()
}

/// Per-bank register count caps. Both default to `usize::MAX` (no cap),
/// so a production build allocates over the full register file. The
/// per-thread override (set by `with_pool_size_override`) always
/// takes precedence. Under the `codegen_test` feature the
/// `BADC_MAX_GPR` / `BADC_MAX_FPR` environment variables truncate the
/// integer / FP banks; without the feature they are ignored.
/// Whether the codegen-test environment asks for the x86-64 scratch pair
/// at the front of the caller-saved bank (`BADC_X86_SCRATCH_FIRST`), so
/// every lowering that takes scratch meets a register a value holds. A
/// test that sets the bank sizes (`with_pool_size_override`) keeps the
/// order.
fn scratch_pair_first() -> bool {
    #[cfg(feature = "codegen_test")]
    {
        POOL_SIZE_OVERRIDE.with(|cell| cell.get()).is_none()
            && std::env::var_os("BADC_X86_SCRATCH_FIRST").is_some()
    }
    #[cfg(not(feature = "codegen_test"))]
    {
        false
    }
}

fn pool_size_limits() -> (usize, usize) {
    #[cfg(feature = "std")]
    if let Some(caps) = POOL_SIZE_OVERRIDE.with(|cell| cell.get()) {
        return caps;
    }
    #[cfg(feature = "codegen_test")]
    {
        let read = |name: &str| -> usize {
            std::env::var(name)
                .ok()
                .and_then(|v| v.parse::<usize>().ok())
                .map(|n| n.max(1))
                .unwrap_or(usize::MAX)
        };
        (read("BADC_MAX_GPR"), read("BADC_MAX_FPR"))
    }
    #[cfg(not(feature = "codegen_test"))]
    {
        (usize::MAX, usize::MAX)
    }
}

/// Values of each congruence class, keyed by the class root and laid
/// out CSR: row `r` is `values[offsets[r]..offsets[r + 1]]`, ascending.
fn class_members(node_of: &[ValueId]) -> (Vec<u32>, Vec<ValueId>) {
    let n = node_of.len();
    let mut offsets = vec![0u32; n + 1];
    for &r in node_of {
        offsets[r as usize + 1] += 1;
    }
    for i in 0..n {
        offsets[i + 1] += offsets[i];
    }
    let mut cursor = offsets[..n].to_vec();
    let mut values = vec![0 as ValueId; n];
    for (v, &r) in node_of.iter().enumerate() {
        values[cursor[r as usize] as usize] = v as ValueId;
        cursor[r as usize] += 1;
    }
    (offsets, values)
}

/// Only forbidden registers change between attempts. Membership, hints,
/// widths and ordering by spill cost stay fixed for this allocation.
struct ColorPlan {
    memb_off: Vec<u32>,
    memb_val: Vec<ValueId>,
    hint_of: Vec<u8>,
    units_of: Vec<u8>,
    order: Vec<usize>,
}

impl ColorPlan {
    fn new(node_of: &[ValueId], constraints: &[Option<NodeConstraints>], weights: &[u64]) -> Self {
        // `interference` is over individual values, so a node's neighboring
        // nodes are its members' neighbors mapped through `node_of`. Members
        // by root, CSR, so the walk is one pass over the node's own rows
        // rather than a second graph built over the roots.
        let (memb_off, memb_val) = class_members(node_of);
        // What the neighbor scan reads of another node, packed apart from the
        // constraints so the scan stays in cache: an uncolored node's hint with
        // its bank in the top bit, a spilled node's slot count.
        let (hint_of, units_of): (Vec<u8>, Vec<u8>) = (constraints.iter())
            .map(|c| match c {
                Some(c) => (
                    c.hint.map_or(NO_HINT, |h| h | u8::from(c.is_fp) << 7),
                    c.wide.units() as u8,
                ),
                None => (NO_HINT, 1),
            })
            .unzip();
        Self {
            memb_off,
            memb_val,
            hint_of,
            units_of,
            order: color_order(constraints, weights),
        }
    }
}

fn color_order(constraints: &[Option<NodeConstraints>], weights: &[u64]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..constraints.len())
        .filter(|&i| constraints[i].is_some())
        .collect();
    if !weights.is_empty() {
        order.sort_unstable_by(|&a, &b| weights[b].cmp(&weights[a]).then(a.cmp(&b)));
    }
    order
}

enum ColorReason {
    Initial,
    Density,
    Callee,
    Asm,
}

/// Scratch never escapes into a coloring. Each attempt starts uncolored,
/// and the marking arrays use a fresh stamp per node across attempts.
struct ColorWork {
    stats: AllocationStats,
    color: Vec<Place>,
    slot_used: Vec<u32>,
    holder_seen: Vec<u32>,
    holders: Vec<(u8, ValueId)>,
    stamp: u32,
}

impl ColorWork {
    fn new(n: usize) -> Self {
        Self {
            stats: AllocationStats::default(),
            color: vec![Place::None; n],
            slot_used: vec![0; 2 * n + 2],
            holder_seen: vec![0; n],
            holders: Vec::new(),
            stamp: 0,
        }
    }

    fn begin(&mut self, nodes: usize) {
        if self.stats.colorings != 0 {
            self.color.fill(Place::None);
        }
        self.stats.colorings += 1;
        if u32::MAX - self.stamp < nodes as u32 {
            self.holder_seen.fill(0);
            self.slot_used.fill(0);
            self.stamp = 0;
        }
    }
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn color_once(
    interference: &super::liveness::Interference,
    node_of: &[ValueId],
    constraints: &[Option<NodeConstraints>],
    banks: &RegBanks,
    max_gpr: usize,
    max_fpr: usize,
    no_slot_share: bool,
    weights: &[u64],
    apart: &[Vec<ValueId>],
    loops: Option<&super::loop_saves::LoopSaves<'_>>,
) -> Coloring {
    let plan = ColorPlan::new(node_of, constraints, weights);
    color_graph(
        interference,
        node_of,
        constraints,
        banks,
        max_gpr,
        max_fpr,
        no_slot_share,
        &plan,
        &mut ColorWork::new(node_of.len()),
        &plan.order,
        apart,
        loops,
    )
}

/// Assign a register or spill slot to every constrained node so that
/// no two interfering nodes share a register, then propagate each
/// node's placement to its class members. Greedy coloring: nodes are
/// processed in the selected use-weight or density order, with ties
/// broken by ascending node id for host-independent output. A node takes its hint when bank-legal, free and
/// outside its `avoid` set, otherwise the first in bank order of the free
/// registers its `follow` nodes hold or are hinted to, otherwise a
/// caller-saved register (to avoid a prologue save) unless it must be
/// callee-saved -- one outside its `avoid` set and apart from its `apart`
/// neighbors (their registers, or the hints of those not yet colored) when
/// one is free, else its hint -- otherwise a callee-saved register, and
/// spills when its bank offers no free register. Because the coldest
/// remaining node is colored last, it is the one left to spill when a
/// bank fills. `interference` (built from CFG liveness) is the sole
/// source of conflicts, so a value live across a back-edge passthrough
/// block is never given a register that block reuses; it holds the
/// relation over individual values, and a node's conflicts are its
/// members' rows mapped through `node_of`.
#[allow(clippy::too_many_arguments)]
fn color_graph(
    interference: &super::liveness::Interference,
    node_of: &[ValueId],
    constraints: &[Option<NodeConstraints>],
    banks: &RegBanks,
    max_gpr: usize,
    max_fpr: usize,
    no_slot_share: bool,
    plan: &ColorPlan,
    work: &mut ColorWork,
    order: &[usize],
    apart: &[Vec<ValueId>],
    loops: Option<&super::loop_saves::LoopSaves<'_>>,
) -> Coloring {
    let n = node_of.len();
    work.begin(order.len());
    let ColorPlan {
        memb_off,
        memb_val,
        hint_of,
        units_of,
        ..
    } = plan;
    let ColorWork {
        color,
        slot_used,
        holder_seen,
        holders,
        ..
    } = work;
    let mut saved: Vec<bool> = vec![false; n];
    // Callee-saved registers some node holds, by bank: the prologue saves
    // each once, so another node takes it at no further cost.
    let mut opened = [0u64; 2];
    let mut loop_saved = RegionSaves::new(n);
    let mut spill_count: u32 = 0;
    for &node in order {
        let Some(c) = constraints[node] else {
            continue;
        };
        work.stamp += 1;
        let stamp = work.stamp;
        // The registers this node may not take, one bit each.
        let mut forbidden: u64 = 0;
        // The hints of interfering neighbors still to be colored: a node
        // that cannot take its own hint leaves those registers to them.
        let mut hinted: u64 = 0;
        // A spill slot is 8 bytes shared by both banks (a 128-bit value holds
        // two), so a slot an interfering neighbor holds is off-limits.
        for &m in &memb_val[memb_off[node] as usize..memb_off[node + 1] as usize] {
            for &nb in interference.neighbors(m) {
                let root = node_of[nb as usize];
                if root as usize == node {
                    continue;
                }
                match color[root as usize] {
                    Place::IntReg(r) if !c.is_fp => forbidden |= 1 << r,
                    Place::FpReg(r) if c.is_fp => forbidden |= 1 << r,
                    Place::Spill(s) => {
                        for u in s..s + u32::from(units_of[root as usize]) {
                            slot_used[u as usize] = stamp;
                        }
                    }
                    Place::None => {
                        let h = hint_of[root as usize];
                        if h != NO_HINT && (h >> 7 != 0) == c.is_fp {
                            hinted |= 1 << (h & 0x3f);
                        }
                    }
                    _ => {}
                }
            }
        }
        // Registers excluded beyond interference: the incoming argument
        // registers of later same-bank `ParamRef`s whose values are still
        // live at this node's definition. The forbid mask is in this
        // node's bank (set only for matching `is_fp`).
        forbidden |= c.forbid;
        // What only the calls the node crosses rule out, which a save
        // around each of them gives back.
        let unsaved = forbidden;
        forbidden |= c.call_forbid;
        // Bank size cap: BADC_MAX_GPR / BADC_MAX_FPR truncate each bank
        // to raise register pressure across the suite. Off (usize::MAX)
        // by default. The first `max` entries of each bank are kept so a
        // single value still has a non-empty palette to spill out of.
        let cap = if c.is_fp { max_fpr } else { max_gpr };
        let (callee_full, caller_full) = if c.is_fp {
            (&banks.callee_fprs[..], &banks.caller_fprs[..])
        } else {
            (&banks.callee_gprs[..], &banks.caller_gprs[..])
        };
        // A callee-saved register of a low64-only convention keeps just
        // its low 64 bits across a call, so a 128-bit value live across
        // one spills; Win64 saves the whole xmm register and takes it, but
        // no convention keeps a ymm register's upper half.
        let low64 = banks.callee_fpr_low64_only;
        let callee = if c.is_fp
            && c.must_callee
            && (c.wide >= VecWidth::V256 || (c.wide == VecWidth::V128 && low64))
        {
            &callee_full[..0]
        } else {
            &callee_full[..callee_full.len().min(cap)]
        };
        let caller = &caller_full[..caller_full.len().min(cap)];
        let free = |r: u8| (forbidden >> r) & 1 == 0;
        // A callee-saved register another node holds: the prologue saves it
        // once, so this node takes it at no further cost.
        let open = |r: &u8| free(*r) && (opened[usize::from(c.is_fp)] >> *r) & 1 != 0;
        let mut avoid = c.avoid | hinted;
        for &o in apart.get(node).map_or(&[][..], Vec::as_slice) {
            match (color[o as usize], constraints[o as usize]) {
                (Place::IntReg(r), _) if !c.is_fp => avoid |= 1 << r,
                (Place::FpReg(r), _) if c.is_fp => avoid |= 1 << r,
                (Place::None, Some(oc)) if oc.is_fp == c.is_fp => {
                    avoid |= oc.hint.map_or(0, |h| 1 << h);
                }
                _ => {}
            }
        }
        let legal =
            |r: u8| free(r) && (callee.contains(&r) || (!c.must_callee && caller.contains(&r)));
        let hint = c.hint.filter(|&h| legal(h));
        let followed = c.follow.iter().flatten().fold(0u64, |m, &o| {
            let r = match (color[o as usize], constraints[o as usize]) {
                (Place::IntReg(r), _) if !c.is_fp => Some(r),
                (Place::FpReg(r), _) if c.is_fp => Some(r),
                (Place::None, Some(oc)) if oc.is_fp == c.is_fp => oc.hint,
                _ => None,
            };
            r.filter(|&r| legal(r) && (avoid >> r) & 1 == 0)
                .map_or(m, |r| m | 1 << r)
        });
        let follow = caller
            .iter()
            .chain(callee)
            .copied()
            .find(|&r| (followed >> r) & 1 != 0);
        let pick = hint
            .filter(|&h| (c.avoid >> h) & 1 == 0)
            .or(follow)
            .or_else(|| {
                let kept = |r: &u8| free(*r) && (avoid >> *r) & 1 == 0;
                (!c.must_callee)
                    .then(|| caller.iter().copied().find(kept))
                    .flatten()
            })
            .or_else(|| {
                let kept = |r: &u8| free(*r) && (avoid >> *r) & 1 == 0;
                (c.loop_avoid != 0)
                    .then(|| callee.iter().copied().find(kept))
                    .flatten()
            })
            .or(hint)
            .or_else(|| {
                if c.must_callee {
                    // An open callee-saved register, else a new one unless
                    // saving a caller-saved register around the calls costs
                    // less than the save and restore it takes per call of
                    // the function, which the spill fallback weighs.
                    let saves = c.save_cost > 0
                        && c.save_cost < banks.open_cost
                        && c.save_cost < c.spill_cost
                        && caller.iter().any(|&r| (unsaved >> r) & 1 == 0);
                    callee.iter().copied().find(open).or_else(|| {
                        (!saves && (c.spill_cost == 0 || c.spill_cost >= banks.open_cost))
                            .then(|| callee.iter().copied().find(|&r| free(r)))
                            .flatten()
                    })
                } else {
                    caller.iter().copied().find(|&r| free(r)).or_else(|| {
                        callee.iter().copied().find(open).or_else(|| {
                            (c.spill_cost == 0 || c.spill_cost >= banks.open_cost)
                                .then(|| callee.iter().copied().find(|&r| free(r)))
                                .flatten()
                        })
                    })
                }
            });
        // Left to spill, a node crossing calls whose saves cost less than
        // its spill takes a caller-saved register saved around them.
        let pick = pick.or_else(|| {
            if c.save_cost == 0 || c.save_cost >= c.spill_cost {
                return None;
            }
            // Its own hint first -- a parameter stays in its argument
            // register -- unless an instruction it lives across writes it,
            // then one no neighbor is hinted to, then any.
            let savable = |r: &u8| caller.contains(r) && (unsaved >> *r) & 1 == 0;
            let r = (c.hint.filter(|h| savable(h) && (c.avoid >> h) & 1 == 0))
                .or_else(|| {
                    caller
                        .iter()
                        .copied()
                        .find(|&r| savable(&r) && (avoid >> r) & 1 == 0)
                })
                .or_else(|| caller.iter().copied().find(savable))?;
            saved[node] = true;
            Some(r)
        });
        // Left to spill, a node lying in a loop or a branch arm takes a
        // register only values living through the region hold, saved around
        // it or a region around it, when the saves cost less than its spill.
        let pick = pick.or_else(|| {
            let info = loops?;
            let inner = info.inside(node as ValueId)?;
            holders.clear();
            for &m in &memb_val[memb_off[node] as usize..memb_off[node + 1] as usize] {
                for &nb in interference.neighbors(m) {
                    let root = node_of[nb as usize];
                    let r = match color[root as usize] {
                        Place::IntReg(r) if !c.is_fp => r,
                        Place::FpReg(r) if c.is_fp => r,
                        _ => continue,
                    };
                    if root as usize != node && holder_seen[root as usize] != stamp {
                        holder_seen[root as usize] = stamp;
                        holders.push((r, root));
                    }
                }
            }
            // A callee-saved register no value holds yet costs its opening,
            // unless the coloring is repeated without it when its holders
            // cost less.
            let mut base = [0u64; 64];
            for &r in callee.iter().filter(|_| !banks.withholds) {
                if (opened[usize::from(c.is_fp)] >> r) & 1 == 0 {
                    base[r as usize] = banks.open_cost;
                }
            }
            let mut best: Option<(u64, u32, u8)> = None;
            for l in info.chain(inner) {
                let limit = if info.is_loop(l) {
                    c.spill_cost
                } else {
                    c.level_cost
                };
                let mut cost = base;
                let mut blocked = [false; 64];
                for (r, b) in blocked.iter_mut().enumerate() {
                    *b = ((c.forbid | c.call_forbid) >> r) & 1 != 0;
                }
                for &(r, root) in holders.iter() {
                    // A value saved around calls stores and reloads its
                    // register at each, also inside the region.
                    if saved[root as usize] {
                        blocked[r as usize] = true;
                        continue;
                    }
                    if loop_saved.around(root, info.span(l)) {
                        continue;
                    }
                    match info.through(l, root) {
                        Some(t) => cost[r as usize] = cost[r as usize].saturating_add(t.cost),
                        None => blocked[r as usize] = true,
                    }
                }
                let found = (caller.iter().filter(|_| !c.must_callee))
                    .chain(callee)
                    .copied()
                    .filter(|&r| !blocked[r as usize])
                    .min_by_key(|&r| cost[r as usize])
                    .filter(|&r| cost[r as usize] < limit);
                if let Some(r) = found
                    && best.is_none_or(|(b, _, _)| cost[r as usize] < b)
                {
                    best = Some((cost[r as usize], l, r));
                }
            }
            let (_, l, r) = best?;
            for &(_, root) in holders.iter().filter(|&&(hr, _)| hr == r) {
                if !loop_saved.around(root, info.span(l)) {
                    loop_saved.save(root, l, info.span(l));
                }
            }
            Some(r)
        });
        if let Some(r) = pick.filter(|r| callee.contains(r)) {
            opened[usize::from(c.is_fp)] |= 1 << r;
        }
        color[node] = match pick {
            Some(r) if c.is_fp => Place::FpReg(r),
            Some(r) => Place::IntReg(r),
            None => {
                // Reuse the lowest existing slot held by no interfering
                // neighbor; allocate a fresh slot only when every one
                // collides. Two values share a slot only when no
                // interference edge joins them -- i.e. they are never
                // simultaneously live -- so the slot holds at most one
                // live value at any point. Edges are bidirectional, so a
                // later-colored value that interferes excludes this
                // slot, preserving distinct storage for live ranges that
                // overlap.
                //
                // `no_slot_share` (the caller invokes a returns-twice
                // function): liveness no longer bounds slot lifetime. A
                // value dead on the first-return path is still read
                // after the second return -- C99 7.13.2.1p3 for setjmp,
                // and under vfork the child's writes land on the
                // parent's shared stack -- so every value gets a
                // dedicated slot.
                let units = c.wide.units();
                let slot_free = |s: u32| {
                    (s..s + units).all(|u| u >= spill_count || slot_used[u as usize] != stamp)
                };
                let slot = if no_slot_share {
                    None
                } else {
                    (0..spill_count).find(|&s| slot_free(s))
                }
                .unwrap_or(spill_count);
                spill_count = spill_count.max(slot + units);
                Place::Spill(slot)
            }
        };
    }

    let mut places: Vec<Place> = vec![Place::None; n];
    for v in 0..n {
        let root = node_of[v] as usize;
        if constraints[root].is_some() {
            places[v] = color[root];
        }
    }
    Coloring {
        places,
        spill_count,
        saved,
        loop_saved: loop_saved.into_list(),
    }
}

/// The values the colorer saved around regions, in the order it saved
/// them. The regions one value is saved around are disjoint -- a save
/// around a region replaces those inside it, and none is made inside
/// another -- so they are kept by the start of their preorder spans: the
/// one holding a region is the last to start at or before it.
struct RegionSaves {
    list: Vec<(u32, ValueId)>,
    dropped: Vec<bool>,
    /// Per node: span start to span end and the save's index in `list`.
    by_node: Vec<BTreeMap<u32, (u32, usize)>>,
}

impl RegionSaves {
    fn new(nodes: usize) -> Self {
        RegionSaves {
            list: Vec::new(),
            dropped: Vec::new(),
            by_node: vec![BTreeMap::new(); nodes],
        }
    }

    /// Whether `node` is saved around the region of preorder span
    /// `(at, _)` or one holding it.
    fn around(&self, node: ValueId, (at, _): (u32, u32)) -> bool {
        (self.by_node[node as usize].range(..=at).next_back())
            .is_some_and(|(_, &(end, _))| at < end)
    }

    /// Saves `node` around region `l`, of span `(a, b)`, in place of its
    /// saves inside it.
    fn save(&mut self, node: ValueId, l: u32, (a, b): (u32, u32)) {
        let saves = &mut self.by_node[node as usize];
        while let Some((&k, &(_, i))) = saves.range(a..b).next() {
            saves.remove(&k);
            self.dropped[i] = true;
        }
        saves.insert(a, (b, self.list.len()));
        self.list.push((l, node));
        self.dropped.push(false);
    }

    fn into_list(self) -> Vec<(u32, ValueId)> {
        (self.list.into_iter().zip(self.dropped))
            .filter_map(|(save, dropped)| (!dropped).then_some(save))
            .collect()
    }
}

/// [`color_graph`]'s packed hint of a node with none.
const NO_HINT: u8 = u8::MAX;

/// Per-loop-level use-weight multiplier. A use in a block nested `d`
/// loops deep counts `LOOP_WEIGHT^d` times so a value live in a hot
/// loop outranks one used the same number of times at function scope.
const LOOP_WEIGHT: u64 = 10;
/// Cap on the loop depth fed to the weight exponent. Depth beyond this
/// is bounded so a pathologically nested CFG cannot overflow the u64
/// weight; the relative order of hot vs cold values is unaffected.
const LOOP_DEPTH_CAP: u32 = 6;

/// Per-block execution-frequency estimate: `LOOP_WEIGHT` raised to the
/// block's loop nesting depth, one level less for a block only an arm
/// predicted against reaches, capped at `LOOP_DEPTH_CAP`.
/// Shared by the spill-cost ordering and the split's traffic metric so
/// both rank blocks the same way.
pub(crate) fn block_weights(func: &FunctionSsa) -> Vec<u64> {
    block_weights_at(func, &crate::c5::codegen::passes::layout::loop_depths(func))
}

/// [`block_weights`] over the blocks' loop depths.
fn block_weights_at(func: &FunctionSsa, depths: &[u32]) -> Vec<u64> {
    let cold = crate::c5::codegen::passes::layout::cold_blocks(func);
    depths
        .iter()
        .zip(cold)
        .map(|(&d, cold)| {
            LOOP_WEIGHT.saturating_pow(d.saturating_sub(u32::from(cold)).min(LOOP_DEPTH_CAP))
        })
        .collect()
}

/// The scale of [`block_frequencies`]: the entry block's frequency.
pub(crate) const FREQ_ONE: u64 = 1 << 8;

/// What an instruction's size costs in [`block_frequencies`] units, beside
/// its executions: a spill, save or restore added at a site no path runs
/// often still lengthens the function.
const STATIC_COST: u64 = FREQ_ONE / 4;

/// [`block_frequencies`] of `func` as it stands.
#[cfg(test)]
pub(crate) fn frequencies_of(func: &FunctionSsa) -> Vec<u64> {
    let depths = crate::c5::codegen::passes::layout::loop_depths(func);
    block_frequencies(func, &depths, &block_weights_at(func, &depths))
}

/// Per block, what an instruction placed there costs: its frequency and
/// its size ([`STATIC_COST`]).
pub(crate) fn cost_weights(func: &FunctionSsa, depths: &[u32], weights: &[u64]) -> Vec<u64> {
    block_frequencies(func, depths, weights)
        .into_iter()
        .map(|f| f + STATIC_COST)
        .collect()
}

/// Per-block execution-frequency estimate relative to the entry, at
/// [`FREQ_ONE`]: [`block_weights`] (a factor of `LOOP_WEIGHT` per loop level)
/// halved for each step up the dominator tree from the block to the entry
/// at which the block does not post-dominate its immediate dominator -- one
/// arm of a branch runs on part of the paths through the branch. A block
/// that reaches no exit is not halved, nor one in the loop of a dominator
/// that leaves it: the loop's iterations take that arm.
pub(crate) fn block_frequencies(func: &FunctionSsa, depths: &[u32], weights: &[u64]) -> Vec<u64> {
    use super::mem2reg::{SuccGraph, dominators, post_dominators_of};
    use crate::c5::ir::BlockId;
    let graph = SuccGraph::current(func);
    let leaves_loop: Vec<bool> = (0..func.blocks.len())
        .map(|b| (graph.of(b as BlockId).iter()).any(|&s| depths[s as usize] < depths[b]))
        .collect();
    let idom = dominators(func);
    let ipdom = post_dominators_of(&graph);
    let n = func.blocks.len();
    // The post-dominator forest by DFS intervals: `a` post-dominates `b`
    // when it is a proper ancestor of `b`, or when `b`'s root reaches no
    // exit (no block post-dominates it, every one is taken to).
    let parent = |b: usize| ipdom.get(b).copied().filter(|&p| (p as usize) < n);
    let mut children: Vec<Vec<BlockId>> = alloc::vec![Vec::new(); n];
    for b in 0..n {
        if let Some(p) = parent(b) {
            children[p as usize].push(b as BlockId);
        }
    }
    let (mut enter, mut leave) = (alloc::vec![0u32; n], alloc::vec![0u32; n]);
    let mut endless = alloc::vec![false; n];
    let mut clock = 0u32;
    for root in (0..n).filter(|&b| parent(b).is_none()) {
        let open = ipdom.get(root) == Some(&BlockId::MAX);
        let mut stack: Vec<(usize, usize)> = alloc::vec![(root, 0)];
        enter[root] = clock;
        clock += 1;
        while let Some(&mut (b, ref mut next)) = stack.last_mut() {
            endless[b] = open;
            if let Some(&c) = children[b].get(*next) {
                *next += 1;
                enter[c as usize] = clock;
                clock += 1;
                stack.push((c as usize, 0));
            } else {
                leave[b] = clock;
                stack.pop();
            }
        }
    }
    let post_dominates = |a: BlockId, b: BlockId| {
        let (a, b) = (a as usize, b as usize);
        endless[b] || a != b && enter[a] < enter[b] && leave[b] <= leave[a]
    };
    // A block's halvings are its dominator's plus one for its own step to
    // it, unless that dominator is post-dominated by the block or leaves a
    // loop the block continues; filled down each dominator chain once.
    let step = |x: usize, d: usize| {
        let continues = leaves_loop[d] && depths[x] >= depths[d];
        u32::from(!post_dominates(x as BlockId, d as BlockId) && !continues)
    };
    let mut halvings: Vec<Option<u32>> = alloc::vec![None; n];
    let mut path: Vec<usize> = Vec::new();
    for b in 0..n {
        let mut x = b;
        let base = loop {
            if let Some(h) = halvings[x] {
                break h;
            }
            match idom.get(x).copied() {
                Some(d) if d as usize != x && d != BlockId::MAX && (d as usize) < n => {
                    path.push(x);
                    x = d as usize;
                }
                _ => {
                    halvings[x] = Some(0);
                    break 0;
                }
            }
        };
        let mut h = base;
        while let Some(x) = path.pop() {
            h = h.saturating_add(step(x, idom[x] as usize));
            halvings[x] = Some(h);
        }
    }
    (0..n)
        .map(|b| weights[b].saturating_mul(FREQ_ONE) >> halvings[b].unwrap_or(0).min(8))
        .collect()
}

/// What spilling each interference node costs its uses, keyed by node id
/// (the phi-congruence-class root): each use site of any class member
/// contributes its block's [`cost_weights`], the reload's executions and
/// its size. `color_graph` colors highest-weight nodes first, so the
/// coldest values are the ones that spill when a bank fills. The
/// allocator reads [`use_weights`] with the weights it shares out.
#[cfg(test)]
fn compute_spill_weights(
    func: &FunctionSsa,
    node_of: &[ValueId],
    liveness: &super::liveness::Liveness,
) -> Vec<u64> {
    let depths = crate::c5::codegen::passes::layout::loop_depths(func);
    let weights = block_weights_at(func, &depths);
    use_weights(
        func,
        node_of,
        liveness,
        &cost_weights(func, &depths, &weights),
    )
}

/// Total weighted spill, call-save, loop-save, and callee-saved opening cost
/// of a coloring, used to select among competing coloring orders when spilling.
fn coloring_cost(
    coloring: &Coloring,
    constraints: &[Option<NodeConstraints>],
    banks: &RegBanks,
    loops: Option<&super::loop_saves::LoopSaves<'_>>,
) -> u64 {
    let mut total: u64 = 0;
    let mut used_callee_gpr: u64 = 0;
    let mut used_callee_fpr: u64 = 0;
    for (root, c) in constraints.iter().enumerate() {
        let Some(c) = c else {
            continue;
        };
        match coloring.places[root] {
            Place::Spill(_) => {
                total = total.saturating_add(c.spill_cost);
            }
            Place::IntReg(r) => {
                if coloring.saved[root] {
                    total = total.saturating_add(c.save_cost);
                } else if banks.callee_gprs.contains(&r) {
                    used_callee_gpr |= 1u64 << r;
                }
            }
            Place::FpReg(r) => {
                if coloring.saved[root] {
                    total = total.saturating_add(c.save_cost);
                } else if banks.callee_fprs.contains(&r) {
                    used_callee_fpr |= 1u64 << r;
                }
            }
            Place::None => {}
        }
    }
    if let Some(info) = loops {
        for &(l, holder) in &coloring.loop_saved {
            if let Some(t) = info.through(l, holder) {
                total = total.saturating_add(t.cost);
            }
        }
    }
    let opened = u64::from(used_callee_gpr.count_ones() + used_callee_fpr.count_ones());
    total.saturating_add(opened.saturating_mul(banks.open_cost))
}

/// Per phi-class root, the execution-frequency-weighted instruction extent
/// across every block where a member of the class is live.
fn live_extents(
    func: &FunctionSsa,
    node_of: &[ValueId],
    liveness: &super::liveness::Liveness,
    freqs: &[u64],
) -> Vec<u64> {
    let n = func.insts.len();
    let bl = liveness.block_liveness();
    let mut extent = vec![0u64; n];
    let mut stamp: Vec<u32> = vec![0; n];
    let mut lo: Vec<u32> = vec![0; n];
    let mut hi: Vec<u32> = vec![0; n];
    let mut touched: Vec<ValueId> = Vec::new();

    for (b, block) in func.blocks.iter().enumerate() {
        let start = block.inst_range.start;
        let end = block.inst_range.end;
        let wb = freqs[b];
        let cur_stamp = b as u32 + 1;
        touched.clear();
        let mut mark = |v: ValueId, at: u32| {
            let vi = v as usize;
            if vi >= n {
                return;
            }
            if stamp[vi] != cur_stamp {
                stamp[vi] = cur_stamp;
                lo[vi] = at;
                hi[vi] = at;
                touched.push(v);
            } else {
                if at < lo[vi] {
                    lo[vi] = at;
                }
                if at > hi[vi] {
                    hi[vi] = at;
                }
            }
        };
        let bid = b as crate::c5::ir::BlockId;
        bl.for_each_live_in(bid, |v| mark(v, start));
        bl.for_each_live_out(bid, |v| mark(v, end));
        for i in start..end {
            mark(i, i);
            if liveness.reads(i) {
                for_each_operand(&func.insts[i as usize], |op| {
                    if op != NO_VALUE {
                        mark(op, i);
                    }
                });
            }
        }
        block.terminator.for_each_operand(|op| {
            if op != NO_VALUE {
                mark(op, end);
            }
        });
        for &v in &touched {
            let vi = v as usize;
            let span = u64::from((hi[vi] - lo[vi]).max(1));
            let root = node_of[vi] as usize;
            extent[root] = extent[root].saturating_add(wb.saturating_mul(span));
        }
    }
    extent
}

/// What spilling each interference node costs its uses, by the per-block
/// weights `block_weight`.
fn use_weights(
    func: &FunctionSsa,
    node_of: &[ValueId],
    liveness: &super::liveness::Liveness,
    block_weight: &[u64],
) -> Vec<u64> {
    let n = func.insts.len();
    let mut w: Vec<u64> = vec![0u64; n];
    for (b, block) in func.blocks.iter().enumerate() {
        let wb = block_weight[b];
        for i in block.inst_range.clone() {
            if !liveness.reads(i) {
                continue;
            }
            let inst = &func.insts[i as usize];
            for_each_operand(inst, |op| {
                if op != NO_VALUE && (op as usize) < n {
                    let root = node_of[op as usize] as usize;
                    w[root] = w[root].saturating_add(wb);
                }
            });
        }
        let mut bump_term = |v: ValueId| {
            if v != NO_VALUE && (v as usize) < n {
                let root = node_of[v as usize] as usize;
                w[root] = w[root].saturating_add(wb);
            }
        };
        block.terminator.for_each_operand(&mut bump_term);
    }
    w
}

/// [`use_weights`] over the uses in no loop the used value's definition
/// lies outside of. A save around a branch arm runs once per entry of the
/// arm, and a loop inside the arm runs per entry a number of times the
/// static estimate does not know, so the arm weighs its own uses alone.
fn level_use_weights(
    func: &FunctionSsa,
    node_of: &[ValueId],
    liveness: &super::liveness::Liveness,
    block_weight: &[u64],
    depths: &[u32],
) -> Vec<u64> {
    let n = func.insts.len();
    let mut depth_of = vec![u32::MAX; n];
    for (b, block) in func.blocks.iter().enumerate() {
        for v in block.inst_range.clone() {
            depth_of[v as usize] = depths[b];
        }
    }
    let mut w: Vec<u64> = vec![0u64; n];
    for (b, block) in func.blocks.iter().enumerate() {
        let (wb, db) = (block_weight[b], depths[b]);
        let mut bump = |v: ValueId| {
            if v != NO_VALUE && (v as usize) < n && db <= depth_of[v as usize] {
                let root = node_of[v as usize] as usize;
                w[root] = w[root].saturating_add(wb);
            }
        };
        for i in block.inst_range.clone() {
            if liveness.reads(i) {
                for_each_operand(&func.insts[i as usize], &mut bump);
            }
        }
        block.terminator.for_each_operand(&mut bump);
    }
    w
}

/// What storing each interference node's emitted definitions to a spill
/// slot costs, by the per-block weights `block_weight`.
fn def_weights(
    func: &FunctionSsa,
    node_of: &[ValueId],
    use_counts: &[u32],
    block_weight: &[u64],
) -> Vec<u64> {
    let mut w: Vec<u64> = vec![0u64; func.insts.len()];
    for (b, block) in func.blocks.iter().enumerate() {
        for v in block.inst_range.clone() {
            let inst = &func.insts[v as usize];
            if super::emit_common::is_dead_pure_counts(func, inst, v, use_counts) {
                continue;
            }
            if let Some(&root) = node_of.get(v as usize) {
                w[root as usize] = w[root as usize].saturating_add(block_weight[b]);
            }
        }
    }
    w
}

/// Whether a branch on `x & imm`, the mask read by that branch alone,
/// tests the bits in place: x86-64 with a `test` whose immediate holds
/// the mask (a byte, a zero-extended word, or a sign-extended word) or
/// with `bt` for one bit, aarch64 with `tbz` / `tbnz` for one bit. A
/// low-word branch reads the mask's low 32 bits, which a mask with a bit
/// above 31 does not give.
pub(crate) fn branch_mask_fuses(imm: i64, low_word: bool, is_x86: bool) -> bool {
    let low = (0..=u32::MAX as i64).contains(&imm);
    let one_bit = (imm as u64).is_power_of_two();
    let in_place = one_bit || (is_x86 && (low || i32::try_from(imm).is_ok()));
    in_place && (low || !low_word)
}

/// Whether x86-64 tests the fused mask `imm` with `bt`: its one bit is
/// out of every `test` immediate's reach.
pub(crate) fn x86_mask_takes_bt(imm: i64) -> bool {
    !(0..=u32::MAX as i64).contains(&imm) && i32::try_from(imm).is_err()
}

/// Whether `inst` is the inline setjmp intrinsic. A longjmp back to
/// the setjmp site restores only the jmp_buf register set (x19-x28,
/// x29, sp, d8-d15), so for allocation the site clobbers the
/// caller-saved banks exactly like a call (C99 7.13.2.1p3 requires
/// values unmodified since setjmp to survive the second return).
pub(crate) fn is_setjmp_barrier(inst: &Inst) -> bool {
    matches!(
        inst,
        Inst::Intrinsic { kind, .. }
            if *kind == crate::c5::op::Intrinsic::SetjmpAArch64 as i64
                || *kind == crate::c5::op::Intrinsic::CoroSwitch as i64
    )
}

/// Whether the lowering of `inst` leaves the caller-saved registers
/// undefined, so a value live across it needs a callee-saved one: a
/// call, the inline setjmp, and a TLS address where the target's
/// lowering calls ([`tls_addr_is_call`]).
pub(crate) fn is_call_site(inst: &Inst, tls_addr_is_call: bool) -> bool {
    matches!(
        inst,
        Inst::Call { .. } | Inst::CallIndirect { .. } | Inst::CallExt { .. }
    ) || (tls_addr_is_call && matches!(inst, Inst::TlsAddr(_)))
        || is_setjmp_barrier(inst)
}

/// Whether an instruction defines an int / FP value or none at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResultKind {
    Int,
    Fp,
    /// An SVE predicate, which [`super::sve_alloc`] places.
    Pred,
    None,
}

/// Whether an instruction's result lives in the FP register file.
/// Used by `ssa_mem2reg` to keep a register-file-consistent rewrite:
/// an `I64` slot load is integer-classed, so a slot may be promoted
/// only when its stored values are integer-classed too.
pub(crate) fn produces_fp_result(inst: &Inst) -> bool {
    matches!(result_kind(inst), ResultKind::Fp)
}

/// Whether an instruction defines a value that needs a register or
/// spill slot. `Store` / `AllocaInit` and other side-effect-only insts
/// produce no placed value.
pub(crate) fn produces_value(inst: &Inst) -> bool {
    !matches!(result_kind(inst), ResultKind::None)
}

/// Whether an instruction's result is an SVE predicate, which the
/// coloring of the integer and FP files leaves to [`super::sve_alloc`].
pub(crate) fn produces_pred_result(inst: &Inst) -> bool {
    matches!(result_kind(inst), ResultKind::Pred)
}

/// The width of an FP-file value: a scalar, or a vector that spills to
/// two (128-bit) or four (256-bit) units. A `Scalable` value, an SVE
/// vector, takes one unit of the coloring; its slot then lies in the
/// VL-scaled region ([`super::sve_alloc`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum VecWidth {
    #[default]
    Scalar,
    V128,
    V256,
    V512,
    Scalable,
}

impl VecWidth {
    pub(crate) fn of_bytes(bytes: u8) -> Self {
        match bytes {
            16 => VecWidth::V128,
            32 => VecWidth::V256,
            64 => VecWidth::V512,
            _ => VecWidth::Scalar,
        }
    }

    pub(crate) fn of_load(kind: LoadKind) -> Self {
        match kind {
            LoadKind::V128 => VecWidth::V128,
            LoadKind::V256 => VecWidth::V256,
            LoadKind::V512 => VecWidth::V512,
            LoadKind::SveVector => VecWidth::Scalable,
            _ => VecWidth::Scalar,
        }
    }

    /// Spill units (8 bytes each) a value of this width takes.
    pub(crate) fn units(self) -> u32 {
        match self {
            VecWidth::Scalar | VecWidth::Scalable => 1,
            VecWidth::V128 => 2,
            VecWidth::V256 => 4,
            VecWidth::V512 => 8,
        }
    }
}

/// `Inst::Imm(0)` stands for the zero of every width, a vector's included.
/// A zero read as a vector operand -- a SIMD row's, a vector operation's, a
/// vector store's or phi's -- takes the widest such width, so a spill keeps
/// the whole vector: its slot is that wide, and the lowering zeroes every
/// cell of it. Readers of the scalar find zero in the slot's first cell as
/// before; in a register the vector forms extend it (`vmovq`, `fmov`).
fn widen_vector_zeros(func: &FunctionSsa, wide: &mut [VecWidth]) {
    let zero = |v: ValueId| matches!(func.insts.get(v as usize), Some(Inst::Imm(0)));
    let demand = |v: ValueId, w: VecWidth, wide: &mut [VecWidth]| {
        if w > VecWidth::Scalar && zero(v) && w > wide[v as usize] {
            wide[v as usize] = w;
        }
    };
    let store_width = |kind: StoreKind| match kind {
        StoreKind::V128 => VecWidth::V128,
        StoreKind::V256 => VecWidth::V256,
        StoreKind::V512 => VecWidth::V512,
        _ => VecWidth::Scalar,
    };
    for inst in &func.insts {
        match inst {
            Inst::SimdVal { op, args, .. } => {
                let w = VecWidth::of_bytes(crate::c5::simd::get(*op).bytes);
                for &a in args {
                    demand(a, w, wide);
                }
            }
            Inst::VecBinop {
                bytes, lhs, rhs, ..
            } => {
                demand(*lhs, VecWidth::of_bytes(*bytes), wide);
                demand(*rhs, VecWidth::of_bytes(*bytes), wide);
            }
            Inst::VecInsert { vec, bytes, .. } | Inst::VecExtract { vec, bytes, .. } => {
                demand(*vec, VecWidth::of_bytes(*bytes), wide);
            }
            Inst::Store { value, kind, .. } | Inst::StoreLocal { value, kind, .. } => {
                demand(*value, store_width(*kind), wide);
            }
            Inst::Phi { incoming, kind } => {
                for &(_, v) in incoming {
                    demand(v, VecWidth::of_load(*kind), wide);
                }
            }
            _ => {}
        }
    }
    // A copy of a widened zero is as wide.
    let mut changed = true;
    while changed {
        changed = false;
        for (v, inst) in func.insts.iter().enumerate() {
            if let Inst::Copy { value, .. } = inst
                && let Some(&w) = wide.get(*value as usize)
                && w > wide[v]
            {
                wide[v] = w;
                changed = true;
            }
        }
    }
}

/// Per value: its vector width.
pub(crate) fn wide_values(func: &FunctionSsa) -> Vec<VecWidth> {
    let mut wide: Vec<VecWidth> = func
        .insts
        .iter()
        .map(|inst| match inst {
            Inst::Load { kind, .. }
            | Inst::LoadLocal { kind, .. }
            | Inst::Phi { kind, .. }
            | Inst::AsmOut { kind, .. }
            | Inst::ParamRef { kind, .. }
            | Inst::ParamPart { kind, .. }
            | Inst::RetPart { kind, .. } => VecWidth::of_load(*kind),
            Inst::Store { kind, .. } | Inst::StoreLocal { kind, .. } => match kind {
                StoreKind::V128 => VecWidth::V128,
                StoreKind::V256 => VecWidth::V256,
                StoreKind::V512 => VecWidth::V512,
                _ => VecWidth::Scalar,
            },
            Inst::InlineAsm { asm, .. } => asm
                .operands
                .iter()
                .find(|o| o.value && o.is_output)
                .filter(|o| o.width == 16)
                .map_or(VecWidth::Scalar, |_| VecWidth::V128),
            Inst::SimdVal { op, .. } => {
                let row = crate::c5::simd::get(*op);
                if crate::c5::simd::sve_result(*op).is_some() {
                    VecWidth::of_load(crate::c5::simd::sve_result(*op).unwrap_or(LoadKind::I64))
                } else if row.form.returns_vector() {
                    VecWidth::of_bytes(row.ret_bytes())
                } else {
                    VecWidth::Scalar
                }
            }
            Inst::VecBinop { bytes, .. }
            | Inst::VecInsert { bytes, .. }
            | Inst::VecSplat { bytes, .. }
            | Inst::VecConst { bytes, .. } => VecWidth::of_bytes(*bytes),
            Inst::VecExtract { kind, .. } => VecWidth::of_load(*kind),
            Inst::Intrinsic { kind, .. } => super::sve_alloc::intrinsic_width(*kind),
            _ => VecWidth::Scalar,
        })
        .collect();
    // A copy may precede its source on the tape.
    let mut changed = true;
    while changed {
        changed = false;
        for (v, inst) in func.insts.iter().enumerate() {
            if let Inst::Copy { value, .. } = inst
                && let Some(&w) = wide.get(*value as usize)
                && w > wide[v]
            {
                wide[v] = w;
                changed = true;
            }
        }
    }
    wide
}

fn result_kind(inst: &Inst) -> ResultKind {
    use Inst::*;
    match inst {
        Imm(_)
        | Undef
        | ImmData(_)
        | ImmCode(_)
        | ImmExtCode(_)
        | BlockAddr(_)
        | LocalAddr(_)
        | TlsAddr(_)
        | ExceptionCode
        | ParentLocalAddr { .. } => ResultKind::Int,
        // A parameter seeded with an FP load kind arrives in an FP
        // argument register; classify it accordingly so the seed and
        // its consumers share the FP register file.
        ParamRef { kind, .. }
        | ParamPart { kind, .. }
        | RetPart { kind, .. }
        | AsmOut { kind, .. } => match kind {
            LoadKind::F32
            | LoadKind::F64
            | LoadKind::F80
            | LoadKind::F128
            | LoadKind::V128
            | LoadKind::V256
            | LoadKind::V512
            | LoadKind::SveVector => ResultKind::Fp,
            LoadKind::SvePredicate => ResultKind::Pred,
            _ => ResultKind::Int,
        },
        AggParts { .. } => ResultKind::None,
        Phi { kind, .. } => match kind {
            LoadKind::F32
            | LoadKind::F64
            | LoadKind::F80
            | LoadKind::F128
            | LoadKind::V128
            | LoadKind::V256
            | LoadKind::V512
            | LoadKind::SveVector => ResultKind::Fp,
            LoadKind::SvePredicate => ResultKind::Pred,
            _ => ResultKind::Int,
        },
        Copy { is_fp, .. } => {
            if *is_fp {
                ResultKind::Fp
            } else {
                ResultKind::Int
            }
        }
        Load { kind, .. } | LoadLocal { kind, .. } | SegLoad { kind, .. } => match kind {
            LoadKind::F32
            | LoadKind::F64
            | LoadKind::F80
            | LoadKind::F128
            | LoadKind::V128
            | LoadKind::V256
            | LoadKind::V512
            | LoadKind::SveVector => ResultKind::Fp,
            LoadKind::SvePredicate => ResultKind::Pred,
            _ => ResultKind::Int,
        },
        Store {
            kind:
                StoreKind::F32
                | StoreKind::F64
                | StoreKind::F80
                | StoreKind::F128
                | StoreKind::V128
                | StoreKind::V256
                | StoreKind::V512,
            ..
        }
        | StoreLocal {
            kind:
                StoreKind::F32
                | StoreKind::F64
                | StoreKind::F80
                | StoreKind::F128
                | StoreKind::V128
                | StoreKind::V256
                | StoreKind::V512,
            ..
        }
        | SegStore {
            kind:
                StoreKind::F32
                | StoreKind::F64
                | StoreKind::F80
                | StoreKind::F128
                | StoreKind::V128
                | StoreKind::V256
                | StoreKind::V512,
            ..
        } => ResultKind::Fp,
        Simd { .. } => ResultKind::None,
        VecBinop { .. } | VecInsert { .. } | VecSplat { .. } | VecConst { .. } => ResultKind::Fp,
        VecExtract { kind, .. } => match kind {
            LoadKind::F32 | LoadKind::F64 | LoadKind::V128 => ResultKind::Fp,
            _ => ResultKind::Int,
        },
        Select { kind, .. } => match kind {
            LoadKind::F32 | LoadKind::F64 => ResultKind::Fp,
            _ => ResultKind::Int,
        },
        SimdVal { op, .. } => match crate::c5::simd::sve_result(*op) {
            Some(LoadKind::SvePredicate) => ResultKind::Pred,
            _ if crate::c5::simd::get(*op).form.returns_vector() => ResultKind::Fp,
            _ if crate::c5::simd::sve_float_result(*op) => ResultKind::Fp,
            _ => ResultKind::Int,
        },
        Store { .. } | StoreLocal { .. } | StoreIndexed { .. } | SegStore { .. } => ResultKind::Int,
        LoadIndexed { kind, .. } => match kind {
            LoadKind::F32
            | LoadKind::F64
            | LoadKind::F80
            | LoadKind::F128
            | LoadKind::V128
            | LoadKind::V256
            | LoadKind::V512
            | LoadKind::SveVector => ResultKind::Fp,
            LoadKind::SvePredicate => ResultKind::Pred,
            _ => ResultKind::Int,
        },
        Binop { op, .. } | BinopI { op, .. } => match op {
            BinOp::Fadd | BinOp::Fsub | BinOp::Fmul | BinOp::FmulContractible | BinOp::Fdiv => {
                ResultKind::Fp
            }
            // FP comparisons return an integer 0/1.
            _ => ResultKind::Int,
        },
        Neg(_) => ResultKind::Int,
        Fneg(_) => ResultKind::Fp,
        Fma { .. } => ResultKind::Fp,
        MulAdd { .. } | ShiftOp { .. } | BitField { .. } | Udiv128 { .. } => ResultKind::Int,
        Extend { .. } => ResultKind::Int,
        Bswap { .. } | BitCount { .. } => ResultKind::Int,
        FpCast { kind, .. } => match kind {
            FpCastKind::FpToInt | FpCastKind::UFpToInt | FpCastKind::FpBits => ResultKind::Int,
            FpCastKind::IntToFp
            | FpCastKind::UIntToFp
            | FpCastKind::F32ToF64
            | FpCastKind::F64ToF32
            | FpCastKind::BitsFp => ResultKind::Fp,
        },
        // C99 6.2.5p10: a call returning a floating-point scalar
        // delivers its value in the FP return register (xmm0 / d0),
        // so the call's result is FP-classed. `fp_return` is set by
        // the walker from the callee's return type.
        Call { call, .. } | CallIndirect { call, .. } => {
            let CallOperands { fp_return, .. } = &**call;
            if *fp_return {
                ResultKind::Fp
            } else {
                ResultKind::Int
            }
        }
        CallExt { call, .. } => {
            let CallOperands { fp_return, .. } = &**call;
            if *fp_return {
                ResultKind::Fp
            } else {
                ResultKind::Int
            }
        }
        Mcpy { .. } => ResultKind::Int,
        Mzero { .. } => ResultKind::None,
        // C11 7.17.7: the prior value (RMW) / boolean success (CAS) is
        // an integer scalar.
        AtomicRmw { .. } | AtomicCas { .. } | AtomicCas16 { .. } | AtomicLoad { .. } => {
            ResultKind::Int
        }
        AtomicStore { .. } => ResultKind::None,
        Intrinsic { kind, .. } => {
            use super::super::op::Intrinsic as I;
            // The unary FP math intrinsics (sqrt / fabs / floor / ceil /
            // trunc, C99 7.12.7 / 7.12.9) produce an FP value; the rest
            // yield an integer / pointer, but for the SVE accesses.
            match I::from_i64(*kind) {
                Some(i) if i.is_fp_unary() => ResultKind::Fp,
                Some(i) => match i.sve_result() {
                    Some(LoadKind::SveVector) => ResultKind::Fp,
                    Some(_) => ResultKind::Pred,
                    None if matches!(
                        i,
                        I::SveStoreZ | I::SveStoreP | I::CoroInit | I::CoroSwitch
                    ) =>
                    {
                        ResultKind::None
                    }
                    None if i.sve_lanes().is_some() => ResultKind::None,
                    None => ResultKind::Int,
                },
                None => ResultKind::Int,
            }
        }
        AllocaInit(_) | LifetimeEnd(_) => ResultKind::None,
        // A value output is the one register value an asm statement defines.
        InlineAsm { asm, .. } => match asm.operands.iter().find(|o| o.value && o.is_output) {
            Some(o) if matches!(o.constraint, crate::c5::ir::AsmConstraint::Fp) => ResultKind::Fp,
            Some(_) => ResultKind::Int,
            None => ResultKind::None,
        },
    }
}

/// A call's arguments and their placements. An import's variadic count
/// is unknown here, so its arguments plan as fixed; the emitter, which
/// knows it, may place a variadic one differently.
fn call_plan<'f>(
    func: &FunctionSsa,
    inst: &'f Inst,
    target: Target,
) -> Option<(
    &'f [ValueId],
    &'f crate::c5::ir::FpMask,
    crate::c5::codegen::CallPlan,
)> {
    let (args, callee_variadic, fixed_args, fp_arg_mask, arg_aggs, widths) = match inst {
        Inst::Call { call, .. } | Inst::CallExt { call, .. } => {
            let CallOperands {
                arg_aggs,
                arg_widths,
                args,
                callee_variadic,
                fixed_args,
                fp_arg_mask,
                ..
            } = &**call;
            (
                args,
                *callee_variadic,
                *fixed_args,
                fp_arg_mask,
                arg_aggs,
                *arg_widths,
            )
        }
        Inst::CallIndirect {
            callee_variadic,
            call,
            ..
        } => {
            let CallOperands {
                arg_aggs,
                arg_widths,
                args,
                fixed_args,
                fp_arg_mask,
                ..
            } = &**call;
            let variadic = *callee_variadic || call.callee_variadic;
            (
                args,
                variadic,
                *fixed_args,
                fp_arg_mask,
                arg_aggs,
                *arg_widths,
            )
        }
        _ => return None,
    };
    let abi = target.abi_for(inst.call_conv()?);
    let fixed = crate::c5::codegen::named_args(abi, callee_variadic, fixed_args, args.len());
    let aggs = super::emit_common::build_call_aggs(func, args, arg_aggs, abi);
    let plan = crate::c5::codegen::plan_call_args_aggs(
        args.len(),
        fixed,
        fp_arg_mask,
        abi,
        &aggs,
        false,
        widths,
    );
    Some((args, fp_arg_mask, plan))
}

/// More values live at once than an interference graph is built over: a
/// graph has an edge per pair of them, so its size grows with the square of
/// the widest point. At 128 values live at once, building and coloring the
/// graph costs as much per instruction as the rest of the allocation, and
/// the point is four times the width of the largest register file.
const CROWD_BOUND: usize = 128;

// The phis and phi incomes this thread took out of the graph, for a test.
#[cfg(test)]
std::thread_local! {
    pub(crate) static PHIS_CROWDED: core::cell::Cell<u64> = const { core::cell::Cell::new(0) };
}

/// The values live at once past which a phi or a phi's income leaves the
/// graph too. In it they share a place, so they stay until the graph is
/// eight times its usual width; a loop carrying thousands has no other.
const PHI_CROWD_BOUND: usize = 8 * CROWD_BOUND;

#[cfg(feature = "std")]
std::thread_local! {
    static CROWD_OVERRIDE: core::cell::Cell<Option<(usize, usize)>> =
        const { core::cell::Cell::new(None) };
}

/// Run `f` with this thread's crowd bounds set, as
/// [`with_pool_size_override`] sets the register caps.
#[cfg(all(test, feature = "std"))]
pub(crate) fn with_crowd_bounds<R>(bounds: (usize, usize), f: impl FnOnce() -> R) -> R {
    let prior = CROWD_OVERRIDE.with(|cell| cell.replace(Some(bounds)));
    struct Restore(Option<(usize, usize)>);
    impl Drop for Restore {
        fn drop(&mut self) {
            CROWD_OVERRIDE.with(|cell| cell.set(self.0));
        }
    }
    let _restore = Restore(prior);
    f()
}

/// [`CROWD_BOUND`] and [`PHI_CROWD_BOUND`], or a thread's override, or
/// under `codegen_test` the `<n>,<m>` of `BADC_CROWD_BOUNDS`.
fn crowd_bounds() -> (usize, usize) {
    #[cfg(feature = "std")]
    if let Some(bounds) = CROWD_OVERRIDE.with(|cell| cell.get()) {
        return bounds;
    }
    #[cfg(feature = "codegen_test")]
    if let Ok(v) = std::env::var("BADC_CROWD_BOUNDS")
        && let Some((n, m)) = v.split_once(',')
        && let (Ok(n), Ok(m)) = (n.parse(), m.parse())
    {
        return (n, m);
    }
    (CROWD_BOUND, PHI_CROWD_BOUND)
}

/// The values spilled ahead of the coloring: where more than
/// [`CROWD_BOUND`] values are live, the first-defined of them
/// ([`super::liveness::Liveness::crowded`]). Taken out of the graph, they
/// bound its width; phis and their incomes stay in it up to
/// [`PHI_CROWD_BOUND`], scalable vectors and predicates always.
fn crowded_values(
    func: &FunctionSsa,
    liveness: &super::liveness::Liveness,
    emitted: &[bool],
) -> Vec<bool> {
    let n = func.insts.len();
    // Per phi-side value, the first-defined of its web, which leaves whole.
    let mut web: Vec<ValueId> = (0..n as ValueId).collect();
    let mut phi_side = alloc::vec![false; n];
    fn first(web: &mut [ValueId], mut v: ValueId) -> ValueId {
        while web[v as usize] != v {
            web[v as usize] = web[web[v as usize] as usize];
            v = web[v as usize];
        }
        v
    }
    for (v, inst) in func.insts.iter().enumerate() {
        if let Inst::Phi { incoming, .. } = inst {
            phi_side[v] = true;
            for &(_, u) in incoming.iter().filter(|&&(_, u)| (u as usize) < n) {
                phi_side[u as usize] = true;
                let (a, b) = (first(&mut web, v as ValueId), first(&mut web, u));
                web[a.max(b) as usize] = a.min(b);
            }
        }
    }
    let web: Vec<ValueId> = (0..n as ValueId).map(|v| first(&mut web, v)).collect();
    let placed_alone = |v: ValueId| {
        let (i, inst) = (v as usize, &func.insts[v as usize]);
        emitted[i]
            && produces_value(inst)
            && !produces_pred_result(inst)
            && func.value_sve_kind(v).is_none()
            && !matches!(inst, Inst::AsmOut { .. } | Inst::InlineAsm { .. })
    };
    let eligible = |v: ValueId| !phi_side[v as usize] && placed_alone(v);
    let last = |v: ValueId| (phi_side[v as usize] && placed_alone(v)).then(|| web[v as usize]);
    let (bound, wide) = crowd_bounds();
    let out = liveness.crowded(func, bound, &eligible, (wide, &last));
    #[cfg(test)]
    PHIS_CROWDED.with(|c| {
        let phis = out.iter().zip(&phi_side).filter(|&(o, p)| *o && *p).count();
        c.set(c.get() + phis as u64);
    });
    out
}

/// Slots past `spill_count` for the [`crowded_values`]. A value's span is
/// the stretch of the tape from its first to its last point: its
/// definition, its reads, and the ends of the blocks it is live across. A
/// phi and an income whose spans keep clear are one unit with one slot. A
/// unit takes the slot of one whose span ended before its own begins, so
/// the frame grows with the crowded values live at once; a caller of a
/// returns-twice function shares no slot, as in [`color_graph`].
fn place_crowded(
    func: &FunctionSsa,
    liveness: &super::liveness::Liveness,
    crowded: &[bool],
    wide: &[VecWidth],
    places: &mut [Place],
    spill_count: &mut u32,
) {
    let n = func.insts.len();
    let mut span = vec![(u32::MAX, 0u32); n];
    // Per crowded value and block, its last read there.
    let mut last_read: BTreeMap<(ValueId, u32), u32> = BTreeMap::new();
    let block_of = crate::c5::codegen::passes::constfold_branch::block_index(func);
    for (b, blk) in func.blocks.iter().enumerate() {
        let (start, end) = (blk.inst_range.start, blk.inst_range.end);
        // A value defined elsewhere is live from the block's start.
        let mut cover = |v: ValueId, at: u32, read: bool| {
            if (v as usize) < n && crowded[v as usize] {
                let s = &mut span[v as usize];
                let from = if block_of[v as usize] as usize == b {
                    at
                } else {
                    start
                };
                *s = (s.0.min(from), s.1.max(at));
                if read {
                    last_read.insert((v, b as u32), at);
                }
            }
        };
        for idx in blk.inst_range.clone() {
            cover(idx, idx, false);
            let inst = &func.insts[idx as usize];
            if !matches!(inst, Inst::Phi { .. }) {
                for_each_operand(inst, |op| cover(op, idx, liveness.reads(idx)));
            }
        }
        blk.terminator.for_each_operand(|op| cover(op, end, true));
        liveness
            .block_liveness()
            .for_each_live_out(b as crate::c5::ir::BlockId, |v| cover(v, end, false));
    }
    // Each crowded value's unit and its members, at most `UNIT_MAX`.
    const UNIT_MAX: usize = 8;
    let mut unit: Vec<u32> = (0..n as u32).collect();
    let mut members: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    // Whether `x` is live just past the definition of `y`: a phi's is its
    // block's entry. Two values interfere when either is, of the other.
    let blocks = liveness.block_liveness();
    let is_phi = |v: u32| matches!(func.insts[v as usize], Inst::Phi { .. });
    let live_past = |x: u32, y: u32| {
        let (bx, by) = (block_of[x as usize], block_of[y as usize]);
        if bx == by {
            if is_phi(x) && is_phi(y) {
                return true;
            }
            if x > y {
                return false;
            }
        } else if !blocks.live_in(by, x) {
            return false;
        }
        blocks.live_out(by, x) || last_read.get(&(x, by)).is_some_and(|&at| at > y)
    };
    let clear = |a: u32, b: u32| {
        let apart = !live_past(a, b) && !live_past(b, a);
        #[cfg(test)]
        assert_eq!(apart, !liveness.interfere(func, a, b), "v{a} and v{b}");
        apart
    };
    for (v, inst) in func.insts.iter().enumerate() {
        let Inst::Phi { incoming, .. } = inst else {
            continue;
        };
        for &(_, src) in incoming.iter().filter(|_| crowded[v]) {
            let s = src as usize;
            let (a, b) = match crowded.get(s) {
                Some(true) if wide[s] == wide[v] => (unit[v], unit[s]),
                _ => continue,
            };
            let of = |u: u32| members.get(&u).map_or(alloc::vec![u], Vec::clone);
            let (ma, mb) = (of(a), of(b));
            let apart = || ma.iter().all(|&x| mb.iter().all(|&y| clear(x, y)));
            let fits = a != b && ma.len() + mb.len() <= UNIT_MAX;
            if fits && !func.has_returns_twice_call && apart() {
                mb.iter().for_each(|&y| unit[y as usize] = a);
                members.remove(&b);
                members.insert(a, [ma, mb].concat());
            }
        }
    }
    let hull = |u: u32| {
        let of = members.get(&u).map_or(&[u][..], Vec::as_slice).to_vec();
        let spans = of.iter().map(|&m| span[m as usize]);
        spans.fold((u32::MAX, 0), |h, s| (h.0.min(s.0), h.1.max(s.1)))
    };
    let mut order: Vec<(u32, u32, u32)> = (0..n as u32)
        .filter(|&v| crowded[v as usize] && unit[v as usize] == v)
        .map(|u| (hull(u).0, u, hull(u).1))
        .collect();
    order.sort_unstable();
    let mut active: BinaryHeap<Reverse<(u32, u32, u32)>> = BinaryHeap::new();
    let mut free: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut slot_of: BTreeMap<u32, u32> = BTreeMap::new();
    for (first, u, last) in order {
        while let Some(&Reverse((ended, slot, units))) = active.peek()
            && ended < first
        {
            active.pop();
            free.entry(units).or_default().push(slot);
        }
        let units = wide[u as usize].units();
        let reused = (!func.has_returns_twice_call)
            .then(|| free.get_mut(&units).and_then(Vec::pop))
            .flatten();
        let slot = reused.unwrap_or_else(|| {
            *spill_count += units;
            *spill_count - units
        });
        slot_of.insert(u, slot);
        active.push(Reverse((last, slot, units)));
    }
    for v in (0..n).filter(|&v| crowded[v]) {
        places[v] = Place::Spill(slot_of[&unit[v]]);
    }
}

/// The constants and the local, data and code addresses every reader of
/// which is an integer argument of a call that sets it
/// ([`FoldedOperands::call_set`]): a constant the call places on the stack; a
/// value the call sets in one instruction, the move a register holding it
/// would take; a value whose reading calls lie in its own block, which
/// sets it as often; or a value one call reads once, in a block of no
/// deeper loop, set there instead of at its definition.
fn call_set_arguments(
    func: &FunctionSsa,
    target: Target,
    use_counts: &[u32],
    depths: &[u32],
) -> alloc::collections::BTreeMap<ValueId, ArgSet> {
    use crate::c5::codegen::ArgPlacement;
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
    let slots16 = |n: usize| u64::from(super::emit_common::slots16(n as u32));
    let a64_saves = slots16(banks.callee_gprs.len())
        + slots16(banks.callee_fprs.len())
        + 16
        + u64::from(crate::c5::codegen::CANARY_REGION_BYTES);
    let one = |v: ValueId, inst: &Inst| match *inst {
        Inst::Imm(k) => {
            target.is_x86_64() || crate::c5::codegen::aarch64::encode::imm64_insts(k as u64) == 1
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
fn select_set_arms(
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
            if matches!(kind, LoadKind::F32 | LoadKind::F64) {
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
                    || crate::c5::codegen::aarch64::encode::imm64_insts(k as u64) == 1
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
fn fp_memory_operands(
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
fn fp_memory_loads<'a>(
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
                    index_ext: super::super::ir::IndexExt::None,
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
                !super::emit_common::is_dead_pure_counts(
                    func,
                    &func.insts[i],
                    i as ValueId,
                    use_counts,
                )
            }) else {
                continue;
            };
            let v = v as ValueId;
            let reads = match func.insts[r] {
                Inst::Binop { op, lhs, rhs } => {
                    crate::c5::ir::is_fp_arith_op(op)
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
enum IntMemUse {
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
    dest: crate::c5::ir::BlockId,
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
            .loads_at_end_of(block_idx as crate::c5::ir::BlockId)
            .is_empty()
        || places.get(v as usize) != places.get(phi as usize)
    {
        return false;
    }
    let pred = block_idx as crate::c5::ir::BlockId;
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
            _ if super::emit_common::is_dead_pure_counts(func, inst, p, use_counts) => {}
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
fn int_memory_loads(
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
                        let ok = crate::c5::codegen::passes::index_fold::pc_rel_data(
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
                    index_ext: super::super::ir::IndexExt::None,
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
                !super::emit_common::is_dead_pure_counts(
                    func,
                    &func.insts[i as usize],
                    i,
                    use_counts,
                )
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
                        let cmp32 = crate::c5::codegen::passes::narrow::is_cmp32(&func.cmp32, r);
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
                        let cmp32 = crate::c5::codegen::passes::narrow::is_cmp32(&func.cmp32, r);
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
                                || super::emit_common::is_dead_pure_counts(
                                    func, inst, i, use_counts,
                                )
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
fn scratch_site_masks(
    func: &FunctionSsa,
    liveness: &super::liveness::Liveness,
    (places, use_counts, branch_fused, literals, stack_load, loop_saves, high_observed): (
        &[Place],
        &[u32],
        &[bool],
        &alloc::collections::BTreeSet<ValueId>,
        &BTreeMap<ValueId, (i64, i32, LoadKind)>,
        &LoopSaveCode,
        Option<&[bool]>,
    ),
    reg: &dyn Fn(ValueId) -> Option<u8>,
) -> super::liveness::RegisterMasks {
    let mut masks = liveness.register_masks(func, reg);
    for (load, reader) in fp_memory_loads(func, use_counts, literals) {
        masks.touched[reader as usize] |= masks.touched[load as usize];
    }
    for (load, reader) in int_memory_loads(
        func,
        places,
        use_counts,
        branch_fused,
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
/// `[u]comis` takes from memory, with no other constant operand. Such a
/// constant takes no register.
pub(crate) fn fp_literal_operands(
    func: &FunctionSsa,
    use_counts: &[u32],
) -> alloc::collections::BTreeSet<ValueId> {
    let f32 = |v: ValueId| func.is_f32(v);
    let literal = |v: ValueId| {
        matches!(func.insts.get(v as usize), Some(Inst::Imm(bits)) if *bits != 0)
            && use_counts.get(v as usize).is_some_and(|&n| n > 0)
    };
    let reads = operands_read(func, use_counts);
    // Per value: read in a register somewhere.
    let mut held = vec![false; func.insts.len()];
    for (r, inst) in func.insts.iter().enumerate() {
        if !reads[r] {
            continue;
        }
        let folded = match *inst {
            Inst::Binop { op, lhs, rhs } if crate::c5::ir::is_fp_arith_op(op) && lhs != rhs => {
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
            Inst::Binop { op, lhs, rhs } if crate::c5::ir::is_fp_comparison_op(op) => {
                let swapped = matches!(crate::c5::ir::fp_relation(op), BinOp::Flt | BinOp::Fle);
                let (held, mem) = if swapped { (rhs, lhs) } else { (lhs, rhs) };
                (literal(mem) && !literal(held) && f32(mem) == f32(held)).then_some(mem)
            }
            _ => None,
        }
        .filter(|&c| {
            f32(c) == f32(r as ValueId)
                || matches!(*inst, Inst::Binop { op, .. } if crate::c5::ir::is_fp_comparison_op(op))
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

/// The integer `LoadLocal`s whose one reader is an argument a call in the
/// same block places on the stack, with no instruction between the load
/// and the call that writes memory or ends a lifetime: the slot holds the
/// loaded bytes at the call, so its marshaling reads them there
/// (`Allocation::stack_load`). An over-aligned object, whose base may be
/// sp, stays out.
fn stack_arg_loads(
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
                if matches!(p, crate::c5::codegen::ArgPlacement::Stack(_))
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

/// Populate per-call-argument coalescing hints. The i-th integer or
/// FP argument value at each `Inst::Call*` is hinted to the matching
/// host argument register so the allocator parks the value there from
/// its definition and the c5 emit's pre-call mov drops out.
///
/// Safety guards (mirrors `populate_return_hints`'s leaf gate):
///
/// * `last_use[v] == call_pc` -- v must die at this call. If v survives,
///   it would need either a callee-saved register or a spill, and the
///   caller-saved arg-register hint would clobber it.
/// * `!calls_after_def[v]` -- no intervening call between v's def and
///   the call site. compute_calls_after_def reports those that would
///   force callee-saved placement; the hint's caller-saved choice is
///   incompatible.
/// * v must not already carry a different hint (the existing
///   ParamRef / Return / Phi passes take precedence).
fn populate_call_arg_hints(
    func: &FunctionSsa,
    target: Target,
    last_use: &[u32],
    calls_after_def: &[bool],
    fp_const: &[bool],
    hints: &mut [Option<u8>],
) {
    use crate::c5::codegen::ArgPlacement;
    let incoming: Vec<Option<(bool, u8)>> = param_incoming_plan(func, target)
        .iter()
        .map(|p| match *p {
            ArgPlacement::IntReg(r) => Some((false, r)),
            ArgPlacement::FpReg(r) => Some((true, r)),
            _ => None,
        })
        .collect();
    for (pc, inst) in func.insts.iter().enumerate() {
        let Some((args, _, plan)) = call_plan(func, inst, target) else {
            continue;
        };
        let Some(conv) = inst.call_conv() else {
            continue;
        };
        let abi = target.abi_for(conv);
        // An aggregate address: its first integer slot's register, else a free one.
        let taken = plan
            .placements
            .iter()
            .fold(0u64, |m, p| match p.register_part() {
                ArgPlacement::IntReg(r) => m | (1 << r),
                ArgPlacement::StructRegs { regs, n, .. } => regs[..n as usize]
                    .iter()
                    .filter(|c| !c.is_fp)
                    .fold(m, |m, c| m | (1 << c.reg)),
                _ => m,
            });
        let spare = abi
            .int_arg_regs
            .iter()
            .rev()
            .copied()
            .find(|&r| taken & (1 << r) == 0);
        let pc = pc as u32;
        for (&v, placement) in args.iter().zip(&plan.placements) {
            let vu = v as usize;
            // An aggregate given as its parts takes each in its register.
            if let (Some(Inst::AggParts { parts, .. }), ArgPlacement::StructRegs { regs, n, .. }) =
                (func.insts.get(vu), placement.register_part())
                && parts.len() == usize::from(n)
            {
                for (&p, c) in parts.iter().zip(&regs) {
                    let pu = p as usize;
                    let fp = fp_const.get(pu).copied().unwrap_or(false)
                        || result_kind(&func.insts[pu]) == ResultKind::Fp;
                    if fp == c.is_fp && last_use[pu] == pc && !calls_after_def[pu] {
                        hints[pu].get_or_insert(c.reg);
                    }
                }
                continue;
            }
            let (r, fp) = match placement.register_part() {
                ArgPlacement::IntReg(r) => (Some(r), false),
                ArgPlacement::FpReg(r) => (Some(r), true),
                ArgPlacement::StructRegs { regs, n, .. } => (
                    regs[..n as usize]
                        .iter()
                        .find(|c| !c.is_fp)
                        .map(|c| c.reg)
                        .or(spare),
                    false,
                ),
                ArgPlacement::StructStack { .. } => (spare, false),
                _ => (None, false),
            };
            let Some(r) = r else {
                continue;
            };
            // A constant the FP bank holds is a floating-point value.
            let in_fp = vu < hints.len()
                && (result_kind(&func.insts[vu]) == ResultKind::Fp
                    || fp_const.get(vu).copied().unwrap_or(false));
            if vu >= hints.len()
                || in_fp != fp
                || (!fp && result_kind(&func.insts[vu]) != ResultKind::Int)
            {
                continue;
            }
            // Each argument value's last use must be exactly this call,
            // and no other call may sit between its definition and this
            // call. Otherwise the caller-saved arg-register hint races
            // the intervening clobber.
            if last_use[vu] != pc || calls_after_def[vu] {
                continue;
            }
            // An existing hint stands, except the param-ref pass's home
            // hint for a parameter that is this call's argument: the
            // marshal reads the home, so the marshal's own register
            // governs, sparing the marshal the scratch swap a source
            // parked in another argument's register forces. The
            // later-parameter guard below keeps the entry hazard out.
            // The override never applies when the register is another
            // parameter's incoming register: that parameter's own home
            // hint pins it there, so the override would not be honored
            // and would displace the parameter's home instead -- the
            // marshal's cycle-breaking swap (`xchg` on x86-64, the
            // scratch on aarch64) is the cheaper route.
            let own_incoming = match &func.insts[vu] {
                Inst::ParamRef { idx: pi, .. } | Inst::ParamPart { idx: pi, .. } => incoming
                    .get(*pi as usize)
                    .copied()
                    .flatten()
                    .filter(|&(f, _)| f == fp)
                    .map(|(_, reg)| reg),
                _ => None,
            };
            if let Some(h) = hints[vu]
                && !(matches!(
                    &func.insts[vu],
                    Inst::ParamRef { idx: pi, .. } | Inst::ParamPart { idx: pi, .. }
                        if incoming.get(*pi as usize).copied().flatten()
                            == Some((fp, h))
                ) && !incoming
                    .iter()
                    .flatten()
                    .any(|&(f, reg)| f == fp && reg == r && Some(reg) != own_incoming))
            {
                continue;
            }
            // Never into a later parameter's still unread incoming register.
            if let Inst::ParamRef { idx: pi, .. } | Inst::ParamPart { idx: pi, .. } = func.insts[vu]
                && incoming[(pi as usize + 1).min(incoming.len())..].contains(&Some((fp, r)))
            {
                continue;
            }
            hints[vu] = Some(r);
        }
    }
}

/// Hint each `Inst::Call*`'s defined value to the ABI return register
/// so the post-call capture mov drops out when the result's interval
/// is call-clobber-free. Guarded by `!calls_after_def[idx]` -- a
/// caller-saved return register would be clobbered by any later call's
/// prologue or arg setup.
fn populate_call_result_hints(
    func: &FunctionSsa,
    target: Target,
    calls_after_def: &[bool],
    hints: &mut [Option<u8>],
) {
    let (ret_int, ret_fp) = match target {
        Target::MacOSAarch64
        | Target::LinuxAarch64
        | Target::WindowsAarch64
        | Target::LinuxX64
        | Target::WindowsX64 => (0u8, 0u8),
    };
    for (idx, inst) in func.insts.iter().enumerate() {
        if !matches!(
            inst,
            Inst::Call { .. } | Inst::CallIndirect { .. } | Inst::CallExt { .. }
        ) {
            continue;
        }
        if idx >= hints.len() || hints[idx].is_some() {
            continue;
        }
        if calls_after_def.get(idx).copied().unwrap_or(false) {
            continue;
        }
        match result_kind(inst) {
            ResultKind::Int => hints[idx] = Some(ret_int),
            ResultKind::Fp => hints[idx] = Some(ret_fp),
            ResultKind::Pred | ResultKind::None => {}
        }
    }
}

/// Populate coalescing hints for ABI-fixed registers so the linear
/// scan lands call arguments directly in their ABI register, captures
/// a call result in the return register, and keeps a Return-value in
/// the return register. The pick-reg path honors each hint only when
/// the register is free and live-across-call-compatible, so a missed
/// hint falls back to the default policy.
fn populate_return_hints(
    func: &FunctionSsa,
    target: Target,
    fp_const: &[bool],
    hints: &mut [Option<u8>],
) {
    // Hint the value feeding `Terminator::Return` to the ABI return
    // register so the exit move drops out. Two cases are honored:
    //
    //   * Leaf functions (no call site, `is_call_site`, anywhere).
    //     Empirically safe -- no call can clobber the caller-saved
    //     return register.
    //   * A value defined in the return block after its last call.
    //     Even in a function with other calls the live range to this
    //     return crosses neither a call nor an edge into another block.
    //     Leave phis and parameters to edge and incoming ABI hints.
    let call = |inst: &Inst| is_call_site(inst, tls_addr_is_call(target, func));
    let has_call = func.insts.iter().any(call);
    let (ret_int, ret_fp) = match target {
        Target::MacOSAarch64
        | Target::LinuxAarch64
        | Target::WindowsAarch64
        | Target::LinuxX64
        | Target::WindowsX64 => (0u8, 0u8),
    };

    fn try_set(hints: &mut [Option<u8>], id: ValueId, reg: u8) {
        let slot = id as usize;
        if slot < hints.len() && hints[slot].is_none() {
            hints[slot] = Some(reg);
        }
    }

    for block in &func.blocks {
        let Terminator::Return(Some(v)) = block.terminator else {
            continue;
        };
        if (v as usize) >= func.insts.len() {
            continue;
        }
        let (start, end) = (block.inst_range.start, block.inst_range.end);
        let hintable = |v: ValueId| {
            !has_call
                || (v >= start
                    && v < end
                    && !matches!(
                        func.insts[v as usize],
                        Inst::Phi { .. } | Inst::ParamRef { .. }
                    )
                    && !(v + 1..end).any(|pc| call(&func.insts[pc as usize])))
        };
        // A return in registers takes each part in its class's register.
        if let Inst::AggParts { parts, fp_mask, .. } = &func.insts[v as usize] {
            let regs = agg_part_regs(*fp_mask, parts.len(), agg_return_regs(target));
            for (&p, &(_, r)) in parts.iter().zip(&regs) {
                if hintable(p) {
                    try_set(hints, p, r);
                }
            }
            continue;
        }
        if !hintable(v) {
            continue;
        }
        let kind = if fp_const[v as usize] {
            ResultKind::Fp
        } else {
            result_kind(&func.insts[v as usize])
        };
        match kind {
            ResultKind::Int => try_set(hints, v, ret_int),
            ResultKind::Fp => try_set(hints, v, ret_fp),
            ResultKind::Pred | ResultKind::None => {}
        }
    }
}

/// How many floating-point arguments a call instruction passes, so the
/// caller can tell which of the FP argument registers its marshalling
/// reaches. Zero for anything that is not a call.
fn fp_arg_count(inst: &Inst) -> usize {
    match inst {
        Inst::Call { call, .. } | Inst::CallIndirect { call, .. } | Inst::CallExt { call, .. } => {
            let CallOperands { fp_arg_mask, .. } = &**call;
            fp_arg_mask.count()
        }
        _ => 0,
    }
}

/// The parameter placements the prologue and every call site share.
fn param_incoming_plan(
    func: &FunctionSsa,
    target: Target,
) -> Vec<crate::c5::codegen::ArgPlacement> {
    let abi = target.abi_row(func.conv).abi();
    super::emit_common::param_placements_common(func, abi)
}

/// The argument register `inst` reads at entry, as `(is_fp, reg)`: a
/// `ParamRef`'s parameter register or a `ParamPart`'s part register.
/// `None` for anything else, a stack-passed parameter included.
pub(crate) fn incoming_reg(
    plan: &[crate::c5::codegen::ArgPlacement],
    inst: &Inst,
) -> Option<(bool, u8)> {
    use crate::c5::codegen::ArgPlacement as P;
    match inst {
        Inst::ParamRef { idx, .. } => match plan.get(*idx as usize)? {
            P::IntReg(r) => Some((false, *r)),
            P::FpReg(r) => Some((true, *r)),
            _ => None,
        },
        Inst::ParamPart { idx, part, .. } => match plan.get(*idx as usize)? {
            P::StructRegs { regs, n, .. } if *part < *n => {
                let c = regs[*part as usize];
                Some((c.is_fp, c.reg))
            }
            _ => None,
        },
        _ => None,
    }
}

/// The result register an `Inst::RetPart` reads, as `(is_fp, reg)`.
pub(crate) fn ret_part_reg(target: Target, inst: &Inst) -> Option<(bool, u8)> {
    let Inst::RetPart { slot, kind } = inst else {
        return None;
    };
    // A predicate result's p0 is placed by `sve_alloc`.
    if *kind == LoadKind::SvePredicate {
        return None;
    }
    let (ints, fps) = agg_return_regs(target);
    let fp = matches!(
        kind,
        LoadKind::F32
            | LoadKind::F64
            | LoadKind::V128
            | LoadKind::V256
            | LoadKind::V512
            | LoadKind::SveVector
    );
    let bank = if fp { fps } else { ints };
    bank.get(*slot as usize).map(|&r| (fp, r))
}

/// The registers a return in registers delivers its parts in: the integer
/// ones and the floating-point ones, each in part order.
pub(crate) fn agg_return_regs(target: Target) -> (&'static [u8], &'static [u8]) {
    if target.is_x86_64() {
        (&[X86_RAX, X86_RDX], &[0, 1])
    } else {
        (&[0, 1], &[0, 1, 2, 3])
    }
}

/// Per part of an `AggParts` of `n` parts, `(is_fp, reg)` over the
/// integer and floating-point return registers ([`agg_return_regs`]).
pub(crate) fn agg_part_regs(
    fp_mask: u64,
    n: usize,
    (ints, fps): (&[u8], &[u8]),
) -> Vec<(bool, u8)> {
    let (mut int_i, mut fp_i) = (0usize, 0usize);
    (0..n)
        .map(|k| {
            if fp_mask >> k & 1 != 0 {
                fp_i += 1;
                (true, fps[(fp_i - 1).min(fps.len() - 1)])
            } else {
                int_i += 1;
                (false, ints[(int_i - 1).min(ints.len() - 1)])
            }
        })
        .collect()
}

/// Per-value mask of physical registers the colorer must not assign,
/// to keep every value defined before a `Inst::ParamRef` off that
/// parameter's incoming argument register. A `ParamRef` reads its
/// incoming register, which stays live from function entry until the
/// `ParamRef` materializes, in value-id order; any earlier definition
/// placed in that register -- an earlier `ParamRef`, a constant, a load
/// -- overwrites it before the `ParamRef` reads it. The own-incoming-
/// register hint ([`populate_param_ref_hints`]) keeps a `ParamRef` in
/// place at full register pressure, but is rejected once the incoming
/// register falls beyond a truncated bank, and a constant defined between
/// two `ParamRef`s has no such hint at all. Forbid the placement: the
/// colorer then picks a free register or spills, and a spilled `ParamRef`
/// stores its incoming register straight to the slot, which never
/// clobbers. `value_is_fp[v]` names each value's bank; the mask is set
/// only for values in the incoming register's bank.
fn compute_param_incoming_forbid(
    func: &FunctionSsa,
    target: Target,
    value_is_fp: &[bool],
) -> Vec<u64> {
    let mut forbid = alloc::vec![0u64; func.insts.len()];
    // Only protect parameters that are read: an unused `ParamRef` is not
    // materialized, so its incoming register need not survive.
    let used = operand_reads(func);
    // A `RetPart` reads its call's result register, which stays live from
    // the call to the part: a value defined between them stays off it.
    let tls_call = tls_addr_is_call(target, func);
    for block in &func.blocks {
        for v in block.inst_range.clone() {
            let Some((fp, reg)) = ret_part_reg(target, &func.insts[v as usize]) else {
                continue;
            };
            if used[v as usize] == 0 {
                continue;
            }
            for u in (block.inst_range.start..v).rev() {
                let inst = &func.insts[u as usize];
                if is_call_site(inst, tls_call) {
                    break;
                }
                if produces_value(inst) && value_is_fp[u as usize] == fp {
                    forbid[u as usize] |= 1u64 << reg;
                }
            }
        }
    }
    if func.is_variadic {
        return forbid;
    }
    let plan = param_incoming_plan(func, target);
    // (value id, is_fp, incoming register) for each used `ParamRef` /
    // `ParamPart`, in value-id (materialization) order.
    let mut params: Vec<(usize, bool, u8)> = Vec::new();
    for (vid, inst) in func.insts.iter().enumerate() {
        if used[vid] == 0 {
            continue;
        }
        if let Some((is_fp, r)) = incoming_reg(&plan, inst) {
            params.push((vid, is_fp, r));
        }
    }
    for &(vid, fp, reg) in &params {
        for v in 0..vid {
            if produces_value(&func.insts[v]) && value_is_fp[v] == fp {
                forbid[v] |= 1u64 << reg;
            }
        }
    }
    forbid
}

/// Keep each `CallIndirect` target off the registers the same call
/// marshals its arguments into: the emit would otherwise move the
/// target aside before the argument setup. The registers mirror the
/// per-arch emit's blocked set -- the integer registers the callee's
/// convention fills with another value, the aarch64 indirect-result slot,
/// and `al` for a System V variadic call, whose XMM count the marshal
/// writes just before the branch.
fn compute_call_target_forbid(func: &FunctionSsa, target: Target) -> Vec<u64> {
    use crate::c5::codegen::{plan_call_args_aggs, plan_mirrored_call};
    let mut forbid = alloc::vec![0u64; func.insts.len()];
    for inst in &func.insts {
        let Inst::CallIndirect {
            target: t,
            callee_variadic,
            call,
            ..
        } = inst
        else {
            continue;
        };
        let CallOperands {
            arg_aggs,
            arg_widths,
            args,
            callee_conv,
            fixed_args,
            fp_arg_mask,
            ..
        } = &**call;
        let abi = target.abi_for(*callee_conv);
        if (*t as usize) >= forbid.len() {
            continue;
        }
        let aggs = super::emit_common::build_call_aggs(func, args, arg_aggs, abi);
        let plan = if target.is_x86_64() && *callee_variadic && abi.position_indexed_args {
            plan_mirrored_call(args.len(), fp_arg_mask, abi, &aggs)
        } else if target.is_aarch64() {
            let named =
                crate::c5::codegen::named_args(abi, *callee_variadic, *fixed_args, args.len());
            plan_call_args_aggs(
                args.len(),
                named,
                fp_arg_mask,
                abi,
                &aggs,
                false,
                *arg_widths,
            )
        } else {
            plan_call_args_aggs(
                args.len(),
                args.len(),
                fp_arg_mask,
                abi,
                &aggs,
                false,
                crate::c5::ir::ArgWidths::default(),
            )
        };
        let mut mask = 0u64;
        for r in plan.int_regs_besides(args, *t) {
            mask |= 1u64 << r;
        }
        if target.is_aarch64() {
            // The indirect-result slot: the emit never calls through it.
            mask |= 1u64 << 8;
        } else if *callee_variadic && abi.sysv_host_variadic() {
            // The marshal sets `al` to the XMM count just before the branch.
            mask |= 1u64 << X86_RAX;
        }
        forbid[*t as usize] |= mask;
    }
    forbid
}

fn populate_param_ref_hints(func: &FunctionSsa, target: Target, hints: &mut [Option<u8>]) {
    // Hint each `Inst::ParamRef(i)` to its incoming integer-argument
    // register. The per-arch emit reads the argument register
    // directly (`movsxd dst, int_arg_regs[i]`); when the allocator
    // parks a later ParamRef's destination on an earlier ParamRef's
    // arg-register, the in-place sign-extend clobbers the source the
    // later ParamRef still needs to read. Hinting each ParamRef's
    // destination to its matching arg register collapses the read +
    // write into a single self-update and removes the hazard.
    //
    // Variadic callees skip this pass: the va_start / va_arg
    // intrinsics read `&last` (a `LocalAddr` of the named final
    // parameter) and walk forward by 16-byte c5 cdecl strides; the
    // parameter slot the hint would move the ParamRef toward isn't
    // the slot va_start expects to read from.
    if func.is_variadic {
        return;
    }
    // The cross-clobber hazard is register-pressure driven, not a
    // function of the parameter count: whenever the allocator runs out
    // of non-arg-register candidates it can park an earlier ParamRef's
    // destination on a later ParamRef's incoming arg register, and the
    // later ParamRef's in-place read then sources a clobbered register.
    // Hinting every integer ParamRef to its own incoming register homes
    // each parameter in place, so the materialization is a self-update
    // and no ParamRef can land on another's source. The incoming arg
    // registers are caller-saved and free at entry, so the hint is
    // honored whenever the parameter is not forced elsewhere (live
    // across a call, or competing for the same register).
    let plan = param_incoming_plan(func, target);
    for (idx, inst) in func.insts.iter().enumerate() {
        if let Some((_, r)) = incoming_reg(&plan, inst)
            && idx < hints.len()
            && hints[idx].is_none()
        {
            hints[idx] = Some(r);
        }
    }
}

/// Hint each `Inst::RetPart` to the result register it reads, so the part
/// stays where the call left it.
fn populate_ret_part_hints(func: &FunctionSsa, target: Target, hints: &mut [Option<u8>]) {
    for (idx, inst) in func.insts.iter().enumerate() {
        if let Some((_, r)) = ret_part_reg(target, inst)
            && idx < hints.len()
            && hints[idx].is_none()
        {
            hints[idx] = Some(r);
        }
    }
}

/// Propagate a single register hint across each `Inst::Phi`'s
/// result and every incoming source so the allocator prefers the
/// same physical register for the whole group. When the placement
/// succeeds, the per-arch predecessor-exit move from incoming to
/// phi result drops to a self-move that `schedule_int_reg_moves`
/// drops outright, eliminating the move.
///
/// The pass is a fixpoint over the phis: a phi whose incoming is
/// itself a phi inherits through the chain. Visiting a phi picks the
/// first existing hint within its group and assigns it to every
/// still-unhinted member.
///
/// A hint is written once, so a phi whose group members all kept their
/// hint since its last visit cannot change anything. Only the phis a
/// write reached are therefore revisited, ordered by instruction index
/// within a sweep and deferred to the next sweep once the sweep has
/// passed them -- the visit order a rescan of every phi per sweep
/// produces, without its cost on a long propagation chain. The order
/// decides which hint a group keeps when two reach it.
///
/// The allocator's hint policy is advisory; an unsuitable hint
/// (register live elsewhere at the pick site) falls through to the
/// default policy without compromising correctness.
///
/// Returns the number of phi visits, which is the cost measure that
/// separates the worklist from the rescan.
fn populate_phi_hints(func: &FunctionSsa, hints: &mut [Option<u8>]) -> usize {
    let phis: Vec<usize> = func
        .insts
        .iter()
        .enumerate()
        .filter(|(_, i)| matches!(i, Inst::Phi { .. }))
        .map(|(v, _)| v)
        .collect();
    if phis.is_empty() {
        return 0;
    }
    let n = func.insts.len();
    let lim = hints.len().min(n);
    let operand = move |src: &ValueId| *src != NO_VALUE && (*src as usize) < lim;
    // Phis a write to a given value can unblock, CSR by value: the phis
    // naming it as an incoming, plus the value's own phi.
    let mut watch_off = vec![0u32; n + 1];
    for &v in &phis {
        let Inst::Phi { incoming, .. } = &func.insts[v] else {
            continue;
        };
        watch_off[v + 1] += 1;
        for (_, src) in incoming.iter().filter(|(_, s)| operand(s)) {
            watch_off[*src as usize + 1] += 1;
        }
    }
    for i in 0..n {
        watch_off[i + 1] += watch_off[i];
    }
    let mut cursor = watch_off[..n].to_vec();
    let mut watchers = vec![0u32; watch_off[n] as usize];
    for (rank, &v) in phis.iter().enumerate() {
        let Inst::Phi { incoming, .. } = &func.insts[v] else {
            continue;
        };
        let mut put = |slot: usize| {
            watchers[cursor[slot] as usize] = rank as u32;
            cursor[slot] += 1;
        };
        put(v);
        for (_, src) in incoming.iter().filter(|(_, s)| operand(s)) {
            put(*src as usize);
        }
    }
    // Two rank-ordered queues: the sweep in progress and the next one.
    // A phi ahead of the cursor rejoins the current sweep, one already
    // passed waits for the next.
    let mut cur: BinaryHeap<Reverse<u32>> = (0..phis.len() as u32).map(Reverse).collect();
    let mut next: BinaryHeap<Reverse<u32>> = BinaryHeap::new();
    let mut queued = vec![true; phis.len()];
    let mut queued_next = vec![false; phis.len()];
    let mut visits = 0usize;
    loop {
        while let Some(Reverse(rank)) = cur.pop() {
            visits += 1;
            queued[rank as usize] = false;
            let v = phis[rank as usize];
            let Inst::Phi { incoming, .. } = &func.insts[v] else {
                continue;
            };
            let group_hint = hints[v].or_else(|| {
                incoming
                    .iter()
                    .filter(|(_, s)| operand(s))
                    .find_map(|(_, src)| hints[*src as usize])
            });
            let Some(r) = group_hint else { continue };
            let mut wake = |slot: usize,
                            cur: &mut BinaryHeap<Reverse<u32>>,
                            next: &mut BinaryHeap<Reverse<u32>>| {
                for &w in &watchers[watch_off[slot] as usize..watch_off[slot + 1] as usize] {
                    if w > rank {
                        if !queued[w as usize] {
                            queued[w as usize] = true;
                            cur.push(Reverse(w));
                        }
                    } else if !queued_next[w as usize] {
                        queued_next[w as usize] = true;
                        next.push(Reverse(w));
                    }
                }
            };
            if hints[v].is_none() {
                hints[v] = Some(r);
                wake(v, &mut cur, &mut next);
            }
            for (_, src) in incoming.iter().filter(|(_, s)| operand(s)) {
                if hints[*src as usize].is_none() {
                    hints[*src as usize] = Some(r);
                    wake(*src as usize, &mut cur, &mut next);
                }
            }
        }
        if next.is_empty() {
            break;
        }
        core::mem::swap(&mut cur, &mut next);
        core::mem::swap(&mut queued, &mut queued_next);
    }
    visits
}

/// Rescan every phi per sweep until no hint changes. Same relation as
/// [`populate_phi_hints`], including the visit order that decides which
/// hint a group keeps; this is the reference the tests below hold the
/// worklist to. Returns its phi visits on the same measure.
#[cfg(test)]
fn populate_phi_hints_by_rescan(func: &FunctionSsa, hints: &mut [Option<u8>]) -> usize {
    let phis: Vec<usize> = func
        .insts
        .iter()
        .enumerate()
        .filter(|(_, i)| matches!(i, Inst::Phi { .. }))
        .map(|(v, _)| v)
        .collect();
    let mut visits = 0usize;
    loop {
        let mut changed = false;
        for &v in &phis {
            visits += 1;
            let Inst::Phi { incoming, .. } = &func.insts[v] else {
                continue;
            };
            let mut group_hint = hints[v];
            if group_hint.is_none() {
                for (_, src) in incoming {
                    if *src == NO_VALUE || (*src as usize) >= hints.len() {
                        continue;
                    }
                    if let Some(r) = hints[*src as usize] {
                        group_hint = Some(r);
                        break;
                    }
                }
            }
            let Some(r) = group_hint else { continue };
            if hints[v].is_none() {
                hints[v] = Some(r);
                changed = true;
            }
            for (_, src) in incoming {
                if *src == NO_VALUE || (*src as usize) >= hints.len() {
                    continue;
                }
                if hints[*src as usize].is_none() {
                    hints[*src as usize] = Some(r);
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    visits
}

/// For each value, the PC index of its last use across the
/// function. Defaults to the value's own PC (so a value with no
/// uses still has a single-PC interval).
fn compute_last_use(func: &FunctionSsa, liveness: &super::liveness::Liveness) -> Vec<u32> {
    let n = func.insts.len();
    let mut last_use: Vec<u32> = (0..n as u32).collect();
    for (idx, inst) in func.insts.iter().enumerate() {
        let pc = idx as u32;
        if !liveness.reads(pc) {
            continue;
        }
        for_each_operand(inst, |target| {
            if target != NO_VALUE
                && (target as usize) < last_use.len()
                && last_use[target as usize] < pc
            {
                last_use[target as usize] = pc;
            }
        });
    }
    // A terminator reads its operand at the end of the block. Bump it to
    // `end_pc` so a value defined inside the block but read only by the
    // terminator (the common Return-value case) has its interval cover
    // any intervening call. Without this the forward scan leaves
    // `last_use[v]` at v's own def PC and a downstream coalescing hint,
    // which guards on `last_use`, can place `v` in a caller-saved
    // register that the call clobbers.
    for b in &func.blocks {
        let end_pc = b.inst_range.end;
        b.terminator.for_each_operand(|v| {
            if (v as usize) < last_use.len() && last_use[v as usize] < end_pc {
                last_use[v as usize] = end_pc;
            }
        });
    }
    extend_last_use_across_blocks(func, liveness.block_liveness(), &mut last_use);
    last_use
}

/// Extend each value's last-use index to cover every block where it
/// stays live. The forward scan's `last_use` is the highest index
/// that names the value as an operand, which is a lower bound: a value
/// defined before a loop and read inside it is live across the back
/// edge, so its register must be held through the loop body even
/// though no later instruction index references it. Block-level
/// liveness over the control-flow graph captures that. The pass only
/// raises `last_use`, so a value that is not live across a back edge
/// or an out-of-order block keeps the range the scan computed.
fn extend_last_use_across_blocks(
    func: &FunctionSsa,
    live: &super::liveness::BlockLiveness,
    last_use: &mut [u32],
) {
    if func.blocks.is_empty() {
        return;
    }
    // A value live-out of a block must survive to the end of that
    // block's instruction range.
    for (b, blk) in func.blocks.iter().enumerate() {
        let end = blk.inst_range.end;
        live.for_each_live_out(b as crate::c5::ir::BlockId, |v| {
            if last_use[v as usize] < end {
                last_use[v as usize] = end;
            }
        });
    }
}

/// For each value, mark whether its live range spans a call. Such a
/// value must be in a callee-saved register (or spilled), since a
/// caller-saved register would be clobbered by the call. The answer
/// comes from the CFG live range (`Liveness::values_live_across_calls`),
/// the same view the interference graph is built from, so the two
/// agree on which values cross a call.
///
/// `Inst::TlsAddr` is treated as a call on targets whose TLS
/// lowering issues an indirect call: Mach-O/AArch64 reads a TLV
/// descriptor and invokes its bootstrap routine through `blr x16`,
/// which clobbers the AAPCS64 caller-saved registers. Linux's
/// variant-1 (TPIDR_EL0 + add) and Windows' (gs/x18 + 0x58 table
/// walk) reach the per-thread storage without leaving the
/// instruction stream, so they stay outside the call set.
fn compute_calls_after_def(
    func: &FunctionSsa,
    liveness: &super::liveness::Liveness,
    target: Target,
) -> Vec<bool> {
    // A value crosses a call when its live range spans the call, a
    // property of the control-flow graph rather than the linear pc
    // order: a value live across a call only on a branch or back-edge
    // path has that call outside its `[def, last_use]` pc interval, so
    // a pc-interval test misses it.
    liveness.values_live_across_calls(func, tls_addr_is_call(target, func))
}

/// Whether `func`'s `Inst::TlsAddr` lowering issues a call: Mach-O invokes
/// the TLV descriptor's routine through `blr`, and Linux `-fPIC` code its
/// TLS descriptor's.
pub(crate) fn tls_addr_is_call(target: Target, func: &FunctionSsa) -> bool {
    matches!(target, Target::MacOSAarch64) || func.tls_dynamic
}

/// Promote each phi class's `calls_after_def` flag so every member
/// inherits the class's combined call-crossing status: the class flag
/// is the OR of the members' CFG-precise per-value flags. Class
/// members share one register, so if any member is live across a call
/// the shared register must be callee-saved. Where no member is live
/// the shared register holds nothing a call could clobber, so the
/// class stays eligible for a caller-saved home.
fn promote_calls_after_def_to_classes(
    classes: &mut super::phi_class::PhiClasses,
    calls_after_def: &mut [bool],
) {
    // Roots index the flag directly: the class ids are value ids, so an
    // array covers them without the per-value map node an ordered map
    // costs.
    let mut class_must_callee = alloc::vec![false; calls_after_def.len()];
    for (v, &crosses) in calls_after_def.iter().enumerate() {
        let root = classes.find(v as ValueId);
        class_must_callee[root as usize] |= crosses;
    }
    for (v, entry) in calls_after_def.iter_mut().enumerate() {
        if class_must_callee[classes.find(v as ValueId) as usize] {
            *entry = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Compiler;
    use std::path::PathBuf;

    fn lift(path: &str) -> Vec<FunctionSsa> {
        let src =
            std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap();
        let program = Compiler::new(src).compile().expect("compile");
        crate::c5::codegen::ssa::shadow::produce_ssa_funcs(&program, Target::host(), false, true)
            .expect("produce_ssa_funcs")
    }

    use super::super::liveness::Interference;

    /// The saves kept by span answer as the list of every save does, over
    /// random region trees and save orders.
    #[test]
    fn region_saves_answer_as_the_list_of_saves() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = |n: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % u64::from(n)) as u32
        };
        for _ in 0..200 {
            let regions = 1 + next(30) as usize;
            let parent: Vec<Option<usize>> = (0..regions)
                .map(|r| (r > 0 && next(4) != 0).then(|| next(r as u32) as usize))
                .collect();
            // Preorder spans, as the regions are numbered.
            let mut span = vec![(0u32, 0u32); regions];
            let mut clock = 0;
            fn visit(r: usize, parent: &[Option<usize>], span: &mut [(u32, u32)], clock: &mut u32) {
                span[r].0 = *clock;
                *clock += 1;
                for k in (0..parent.len()).filter(|&k| parent[k] == Some(r)) {
                    visit(k, parent, span, clock);
                }
                span[r].1 = *clock;
            }
            for r in (0..regions).filter(|&r| parent[r].is_none()) {
                visit(r, &parent, &mut span, &mut clock);
            }
            let encloses = |o: usize, l: usize| (span[o].0..span[o].1).contains(&span[l].0);
            let (mut saves, mut list) = (RegionSaves::new(4), Vec::<(u32, ValueId)>::new());
            for _ in 0..60 {
                let (node, l) = (next(4), next(regions as u32));
                let want = list
                    .iter()
                    .any(|&(o, n)| n == node && encloses(o as usize, l as usize));
                assert_eq!(saves.around(node, span[l as usize]), want);
                if !want {
                    list.retain(|&(o, n)| !(n == node && encloses(l as usize, o as usize)));
                    list.push((l, node));
                    saves.save(node, l, span[l as usize]);
                }
            }
            assert_eq!(saves.into_list(), list);
        }
    }

    // A tiny register file for coloring tests: two callee-saved and
    // two caller-saved integer registers, no FP.
    fn tiny_banks() -> RegBanks {
        RegBanks {
            callee_gprs: vec![20, 21],
            caller_gprs: vec![0, 1],
            callee_fprs: Vec::new(),
            caller_fprs: Vec::new(),
            fp_scratch: [NO_FP_SCRATCH; FP_SCRATCH_COUNT],
            callee_fpr_low64_only: true,
            open_cost: 2 * FREQ_ONE,
            withholds: false,
        }
    }

    fn allocate(func: &FunctionSsa, target: Target) -> Allocation {
        super::allocate(func, target, FixedRegs::NONE)
    }

    fn int_node(must_callee: bool, hint: Option<u8>) -> Option<NodeConstraints> {
        Some(NodeConstraints {
            is_fp: false,
            must_callee,
            call_forbid: 0,
            save_cost: 0,
            spill_cost: 0,
            level_cost: 0,
            hint,
            forbid: 0,
            avoid: 0,
            loop_avoid: 0,
            wide: VecWidth::Scalar,
            follow: [None; 4],
        })
    }

    fn fp_node(must_callee: bool, wide: bool) -> Option<NodeConstraints> {
        let wide = if wide {
            VecWidth::V128
        } else {
            VecWidth::Scalar
        };
        Some(NodeConstraints {
            is_fp: true,
            must_callee,
            call_forbid: 0,
            save_cost: 0,
            spill_cost: 0,
            level_cost: 0,
            hint: None,
            forbid: 0,
            avoid: 0,
            loop_avoid: 0,
            wide,
            follow: [None; 4],
        })
    }

    /// Interfering spills never share a unit; a 128-bit one takes two.
    #[test]
    fn wide_spills_take_two_units() {
        let g = Interference::from_edges(3, &[(0, 1), (0, 2), (1, 2)]);
        let node_of = [0u32, 1, 2];
        let cons = vec![
            fp_node(false, true),
            fp_node(false, false),
            fp_node(false, true),
        ];
        let r = color_once(
            &g,
            &node_of,
            &cons,
            &tiny_banks(),
            usize::MAX,
            usize::MAX,
            false,
            &[],
            &[],
            None,
        );
        assert_eq!(
            r.places,
            vec![Place::Spill(0), Place::Spill(2), Place::Spill(3)]
        );
        assert_eq!(r.spill_count, 5);
    }

    /// A double live across a call takes a callee-saved register; a vector spills.
    #[test]
    fn wide_value_across_a_call_takes_no_callee_saved_register() {
        let g = Interference::from_edges(2, &[]);
        let node_of = [0u32, 1];
        let banks = RegBanks {
            callee_fprs: vec![8],
            ..tiny_banks()
        };
        let cons = vec![fp_node(true, false), fp_node(true, true)];
        let r = color_once(
            &g,
            &node_of,
            &cons,
            &banks,
            usize::MAX,
            usize::MAX,
            false,
            &[],
            &[],
            None,
        );
        assert_eq!(r.places, vec![Place::FpReg(8), Place::Spill(0)]);
    }

    /// No value live across an inline-asm site takes a register the
    /// site's lowering writes, so a site whose registers are all
    /// caller-saved preserves nothing and costs no save / restore pair.
    /// The fixture spans a value across a block on a branch arm and
    /// across a back edge, the two shapes a linear live interval
    /// misses.
    #[test]
    fn no_value_lives_in_a_register_an_asm_block_writes() {
        for target in [Target::LinuxX64, Target::LinuxAarch64] {
            let funcs = crate::c5::codegen::ssa::shadow::produce_ssa_funcs(
                &Compiler::with_target(
                    std::fs::read_to_string(
                        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                            .join("tests/fixtures/c/inline_asm_clobber_live_values.c"),
                    )
                    .unwrap(),
                    target,
                )
                .compile()
                .expect("compile"),
                target,
                false,
                true,
            )
            .expect("produce_ssa_funcs");
            let (mut sites, mut free_sites) = (0, 0);
            for func in &funcs {
                let alloc = super::allocate(func, target, FixedRegs::NONE);
                let live = super::super::liveness::Liveness::compute(func)
                    .values_live_after(func, &|inst| matches!(inst, Inst::InlineAsm { .. }));
                for (site, values) in live {
                    let Inst::InlineAsm { asm, args } = &func.insts[site as usize] else {
                        unreachable!("ICE: an asm site names a non-asm inst");
                    };
                    let (w_gpr, w_fpr) =
                        asm_write_masks(func, asm, args, target, FixedRegs::NONE, false);
                    sites += 1;
                    for v in values {
                        let held = match alloc.places[v as usize] {
                            Place::IntReg(r) => w_gpr & (1 << r),
                            Place::FpReg(r) => w_fpr & (1 << r),
                            _ => 0,
                        };
                        assert_eq!(
                            held, 0,
                            "{target:?}: v{v} is live across the asm at v{site} in a \
                             register it writes ({:?})",
                            alloc.places[v as usize],
                        );
                    }
                    let (p_gpr, p_fpr) = alloc.asm_preserve;
                    if (w_gpr & p_gpr, w_fpr & p_fpr) == (0, 0) {
                        free_sites += 1;
                    }
                }
                // Which is why nothing but the ABI-reserved set is
                // preserved at a site: a save there is restored on the
                // statement's own exits and on no other edge, so it
                // cannot stand for a value the allocator placed.
                assert_eq!(
                    alloc.asm_preserve,
                    (abi_reserved_gprs(target), 0),
                    "{target:?}: {} preserves more than the ABI-reserved set",
                    func.name,
                );
            }
            assert!(sites > 0, "{target:?}: the fixture has inline-asm sites");
            assert!(
                free_sites > 0,
                "{target:?}: no site's registers came out free of a save",
            );
        }
    }

    /// The sweep the allocation check walks gives, at each definition, the
    /// values the pairwise reference says are live there: over the functions
    /// of five fixtures with loops, switches, computed gotos, and calls, the
    /// pairs it finds are the pairs [`Liveness::interfere`] answers.
    #[test]
    fn the_point_sweep_finds_the_pairs_the_reference_answers() {
        use super::super::liveness::Liveness;
        let mut pairs_checked = 0usize;
        for path in [
            "tests/fixtures/c/quicksort.c",
            "tests/fixtures/c/computed_goto_dispatch_phis.c",
            "tests/fixtures/c/values_saved_around_branch_arms.c",
            "tests/fixtures/c/scope_exit_storage.c",
            "tests/fixtures/c/c4.c",
        ] {
            for func in lift(path) {
                let n = func.insts.len() as ValueId;
                if n > 700 {
                    continue;
                }
                let live = Liveness::compute(&func);
                let value = |v: ValueId| produces_value(&func.insts[v as usize]);
                let mut swept = alloc::collections::BTreeSet::new();
                live.for_each_point(&func, |at, set| {
                    if value(at) {
                        set.for_each(|w| {
                            if w != at {
                                swept.insert((at.min(w), at.max(w)));
                            }
                        });
                    }
                });
                let mut answered = alloc::collections::BTreeSet::new();
                for a in (0..n).filter(|&a| value(a)) {
                    for b in ((a + 1)..n).filter(|&b| value(b)) {
                        if live.interfere(&func, a, b) {
                            answered.insert((a, b));
                        }
                    }
                }
                let only_swept: Vec<_> = swept.difference(&answered).take(4).collect();
                let only_answered: Vec<_> = answered.difference(&swept).take(4).collect();
                assert!(
                    only_swept.is_empty() && only_answered.is_empty(),
                    "{path} `{}`: swept only {only_swept:?}, answered only {only_answered:?}",
                    func.name
                );
                pairs_checked += answered.len();
            }
        }
        assert!(pairs_checked > 2_000, "{pairs_checked} pairs compared");
    }

    /// A constant the emit does not issue, its readers taking it as an
    /// immediate, leaves its place unread: the class check passes it in
    /// whatever register its node took, and still reports an issued FP
    /// value in an integer register.
    #[cfg(any(feature = "codegen_test", debug_assertions))]
    #[test]
    fn the_class_check_reads_only_what_the_emit_issues() {
        let target = Target::LinuxX64;
        let src = "double f(double *p, double d) { p[0] = 0.0; return d * 2.0; }\n\
                   int main(void) { double x; return (int)f(&x, 2.0); }\n";
        let funcs = crate::c5::codegen::ssa::shadow::produce_ssa_funcs(
            &Compiler::with_target(src.into(), target)
                .compile()
                .expect("compile"),
            target,
            false,
            true,
        )
        .expect("produce_ssa_funcs");
        let func = funcs.iter().find(|f| f.name == "f").expect("f");
        let alloc = super::allocate(func, target, FixedRegs::NONE);
        let reads = operands_read(func, &alloc.use_counts);
        let fp_const = fp_constants(func, target, &reads);
        let liveness = super::super::liveness::Liveness::compute_reading(func, reads.clone());
        let banks = RegBanks::new(target, FixedRegs::NONE);
        let check = |places: &[Place]| {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                check_allocation(
                    func,
                    places,
                    (target, &banks),
                    &liveness,
                    &fp_const,
                    &alloc.use_counts,
                    (&|_, _| false, &alloc.call_saves),
                )
            }))
        };
        let folded = (0..func.insts.len())
            .find(|&v| matches!(func.insts[v], Inst::Imm(_)) && fp_const[v] && !reads[v])
            .expect("a constant read only as an immediate");
        // A register no other value holds, so only the class is in question.
        let free = (banks.caller_gprs.iter())
            .copied()
            .find(|&r| !alloc.places.contains(&Place::IntReg(r)))
            .expect("a free register");
        let mut placed = alloc.places.clone();
        placed[folded] = Place::IntReg(free);
        assert!(
            check(&placed).is_ok(),
            "an unissued constant's place is unread"
        );
        let issued = (0..func.insts.len())
            .find(|&v| reads[v] && matches!(alloc.places[v], Place::FpReg(_)))
            .expect("an issued FP value");
        let mut broken = alloc.places.clone();
        broken[issued] = Place::IntReg(banks.caller_gprs[0]);
        assert!(
            check(&broken).is_err(),
            "an issued FP value in an integer register"
        );
    }

    /// The allocation check passes what the allocator places and stops
    /// the compile on a placement that breaks an invariant: here an
    /// integer value moved to an FP register.
    #[cfg(any(feature = "codegen_test", debug_assertions))]
    #[test]
    fn the_allocation_check_stops_a_broken_placement() {
        let target = Target::LinuxX64;
        let src = "long f(long a, long b) { return a * b + a; }\n\
                   int main(void) { return (int)f(2, 3); }\n";
        let funcs = crate::c5::codegen::ssa::shadow::produce_ssa_funcs(
            &Compiler::with_target(src.into(), target)
                .compile()
                .expect("compile"),
            target,
            false,
            true,
        )
        .expect("produce_ssa_funcs");
        let func = funcs.iter().find(|f| f.name == "f").expect("f");
        let alloc = super::allocate(func, target, FixedRegs::NONE);
        let reads = operands_read(func, &alloc.use_counts);
        let fp_const = fp_constants(func, target, &reads);
        let liveness = super::super::liveness::Liveness::compute_reading(func, reads);
        let banks = RegBanks::new(target, FixedRegs::NONE);
        let check = |places: &[Place]| {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                check_allocation(
                    func,
                    places,
                    (target, &banks),
                    &liveness,
                    &fp_const,
                    &alloc.use_counts,
                    (&|_, _| false, &alloc.call_saves),
                )
            }))
        };
        assert!(
            check(&alloc.places).is_ok(),
            "the allocator's own placement is reported"
        );
        let mut broken = alloc.places.clone();
        let v = broken
            .iter()
            .position(|p| matches!(p, Place::IntReg(_)))
            .expect("an integer register value");
        broken[v] = Place::FpReg(0);
        let message = check(&broken).expect_err("a broken placement passes");
        let text = message
            .downcast_ref::<alloc::string::String>()
            .map(|s| s.as_str())
            .unwrap_or_default();
        assert!(text.starts_with("ICE: allocation check: `f`:"), "{text}");
    }

    /// A debug build checks every allocation without being asked: the
    /// gate the allocator calls stops a broken placement.
    #[cfg(debug_assertions)]
    #[test]
    fn a_debug_build_checks_every_allocation() {
        let target = Target::LinuxX64;
        let src = "long f(long a, long b) { return a * b + a; }\n\
                   int main(void) { return (int)f(2, 3); }\n";
        let funcs = crate::c5::codegen::ssa::shadow::produce_ssa_funcs(
            &Compiler::with_target(src.into(), target)
                .compile()
                .expect("compile"),
            target,
            false,
            true,
        )
        .expect("produce_ssa_funcs");
        let func = funcs.iter().find(|f| f.name == "f").expect("f");
        let alloc = super::allocate(func, target, FixedRegs::NONE);
        let reads = operands_read(func, &alloc.use_counts);
        let fp_const = fp_constants(func, target, &reads);
        let liveness = super::super::liveness::Liveness::compute_reading(func, reads);
        let banks = RegBanks::new(target, FixedRegs::NONE);
        let mut broken = alloc.places.clone();
        let v = (broken.iter())
            .position(|p| matches!(p, Place::IntReg(_)))
            .expect("an integer register value");
        broken[v] = Place::FpReg(0);
        let stopped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            verify_allocation(
                func,
                &broken,
                (target, &banks),
                &liveness,
                &fp_const,
                &alloc.use_counts,
                (&|_, _| false, &alloc.call_saves),
            )
        }));
        assert!(stopped.is_err(), "the broken placement went unchecked");
    }

    /// The check's sweep reports two values live at once in one register,
    /// and a value in a caller-saved register across a call.
    #[cfg(any(feature = "codegen_test", debug_assertions))]
    #[test]
    fn the_allocation_check_reports_a_shared_register_and_a_value_across_a_call() {
        let target = Target::LinuxX64;
        let src = "long g(long);\n\
                   long f(long a, long b) { return a * b + g(a); }\n\
                   int main(void) { return (int)f(2, 3); }\n";
        let funcs = crate::c5::codegen::ssa::shadow::produce_ssa_funcs(
            &Compiler::with_target(src.into(), target)
                .compile()
                .expect("compile"),
            target,
            false,
            true,
        )
        .expect("produce_ssa_funcs");
        let func = funcs.iter().find(|f| f.name == "f").expect("f");
        let alloc = super::allocate(func, target, FixedRegs::NONE);
        let reads = operands_read(func, &alloc.use_counts);
        let fp_const = fp_constants(func, target, &reads);
        let liveness = super::super::liveness::Liveness::compute_reading(func, reads);
        let banks = RegBanks::new(target, FixedRegs::NONE);
        let check = |places: &[Place]| {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                check_allocation(
                    func,
                    places,
                    (target, &banks),
                    &liveness,
                    &fp_const,
                    &alloc.use_counts,
                    (&|_, _| false, &alloc.call_saves),
                )
            }))
            .map_err(|m| {
                m.downcast_ref::<alloc::string::String>()
                    .cloned()
                    .unwrap_or_default()
            })
        };
        assert_eq!(check(&alloc.places), Ok(()));
        // The product's operands are live together, and the product
        // across the call.
        let n = func.insts.len() as ValueId;
        let in_reg = |v: ValueId| matches!(alloc.places[v as usize], Place::IntReg(_));
        let (a, b) = (0..n)
            .flat_map(|a| ((a + 1)..n).map(move |b| (a, b)))
            .find(|&(a, b)| in_reg(a) && in_reg(b) && liveness.interfere(func, a, b))
            .expect("two register values live together");
        let mut shared = alloc.places.clone();
        shared[b as usize] = shared[a as usize];
        let text = check(&shared).expect_err("two live values in one place pass");
        assert!(text.contains("interference:"), "{text}");
        let across = liveness.values_live_after(func, &|inst| inst.call_conv().is_some());
        let (site, kept) = across.first().expect("a call");
        let v = (kept.iter().copied())
            .find(|v| v != site && in_reg(*v))
            .expect("a register value across the call");
        let mut clobbered = alloc.places.clone();
        clobbered[v as usize] = Place::IntReg(banks.caller_gprs[0]);
        let text = check(&clobbered).expect_err("a caller-saved value across a call passes");
        assert!(text.contains("cross-call: v"), "{text}");
        // The call's lowering takes the scratch pair without asking who
        // holds it: an operand there is one it would overwrite.
        let mut operand = None;
        for_each_operand(&func.insts[*site as usize], |op| {
            if operand.is_none() && in_reg(op) && !kept.contains(&op) {
                operand = Some(op);
            }
        });
        let mut taken = alloc.places.clone();
        taken[operand.expect("a register operand") as usize] = Place::IntReg(X86_SCRATCH_PAIR[0]);
        let text = check(&taken).expect_err("a call operand in the scratch pair passes");
        assert!(
            text.contains("scratch: v") && text.contains("of the scratch pair"),
            "{text}"
        );
    }

    /// A reader that takes a floating load as its memory operand addresses
    /// the load there, so its site reads the load's address: a scratch the
    /// site takes to reload a spilled index is not the base's register.
    #[test]
    fn a_folded_load_s_address_is_read_at_its_reader() {
        let target = Target::LinuxX64;
        let src = "float f(const float *t, float *o, int n, unsigned k) {\n\
                   for (int i = 0; i < n; i++) o[i] = o[i] * t[(k + i) & 255];\n\
                   return o[0]; }\n\
                   int main(void) { return 0; }\n";
        let funcs = crate::c5::codegen::ssa::shadow::produce_ssa_funcs(
            &Compiler::with_target(src.into(), target)
                .compile()
                .expect("compile"),
            target,
            true,
            true,
        )
        .expect("produce_ssa_funcs");
        let func = funcs.iter().find(|f| f.name == "f").expect("f");
        let alloc = with_default_registers(|| super::allocate(func, target, FixedRegs::NONE));
        let reads = operands_read(func, &alloc.use_counts);
        let liveness = super::super::liveness::Liveness::compute_reading(func, reads);
        let (load, reader) = fp_memory_loads(func, &alloc.use_counts, &alloc.folded.fp_literals)
            .next()
            .expect("a folded load");
        let mut address = None;
        for_each_operand(&func.insts[load as usize], |op| {
            address.get_or_insert(op);
        });
        let address = address.expect("the load's address");
        let first = X86_SCRATCH_PAIR[0];
        let reg = |v: ValueId| (v == address).then_some(first);
        let high_observed =
            crate::c5::codegen::passes::drop_redundant_extend::compute_high_observed(func);
        let masks = scratch_site_masks(
            func,
            &liveness,
            (
                &alloc.places,
                &alloc.use_counts,
                &alloc.selection.branch_fused,
                &alloc.folded.fp_literals,
                &alloc.folded.stack_load,
                &alloc.loop_saves,
                Some(&high_observed),
            ),
            &reg,
        );
        assert_ne!(
            masks.touched[reader as usize] & 1 << first,
            0,
            "the reader v{reader} of v{load} leaves its address's register free"
        );
    }

    /// A value in the scratch pair at a site whose own values leave it
    /// fewer than two scratch registers is what the allocation rounds end
    /// without; the check reports one.
    #[cfg(any(feature = "codegen_test", debug_assertions))]
    #[test]
    fn the_allocation_check_reports_a_value_in_the_pair_at_a_starved_site() {
        let target = Target::LinuxX64;
        let names: Vec<String> = (0..12).map(|i| alloc::format!("v{i}")).collect();
        let loads: String = (names.iter().enumerate())
            .map(|(i, n)| alloc::format!("long {n} = p[{i}]; "))
            .collect();
        let src = alloc::format!(
            "long f(long *p) {{ {loads}return ({}) ^ ({}); }}\n\
             int main(void) {{ return 0; }}\n",
            names.join(" + "),
            names.join(" * ")
        );
        let funcs = crate::c5::codegen::ssa::shadow::produce_ssa_funcs(
            &Compiler::with_target(src, target)
                .compile()
                .expect("compile"),
            target,
            true,
            true,
        )
        .expect("produce_ssa_funcs");
        let func = funcs.iter().find(|f| f.name == "f").expect("f");
        // The whole register file, whatever caps the run sets: the pair is
        // reached only past the other registers.
        let whole = || super::allocate(func, target, FixedRegs::NONE);
        let mut alloc = with_pool_size_override(usize::MAX, usize::MAX, whole);
        check_scratch_sites(func, target, &alloc);
        let in_pair = |p: &Place| matches!(p, Place::IntReg(r) if X86_SCRATCH_PAIR.contains(r));
        let v = (alloc.places.iter().enumerate())
            .find(|(v, p)| in_pair(p) && produces_value(&func.insts[*v]))
            .map(|(v, _)| v)
            .expect("twelve values live at once reach the pair");
        // Every register read or written at the site: no scratch is left.
        alloc.scratch_sites.as_mut().expect("sites").masks.touched[v] = u16::MAX;
        let stopped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            check_scratch_sites(func, target, &alloc)
        }));
        let text = stopped.expect_err("a starved site passes");
        let text = text
            .downcast_ref::<alloc::string::String>()
            .cloned()
            .unwrap_or_default();
        assert!(text.contains("fewer than two scratch registers"), "{text}");
    }

    /// A definition the emit skips writes no register: homed in the
    /// incoming register of a parameter read placed after it, it clobbers
    /// nothing, where the same definition with a reader does. A dead
    /// member of a class holds the class's register this way.
    #[cfg(any(feature = "codegen_test", debug_assertions))]
    #[test]
    fn the_allocation_check_counts_no_write_for_a_skipped_definition() {
        let target = Target::LinuxX64;
        let param = |idx| Inst::ParamRef {
            idx,
            kind: LoadKind::I64,
        };
        let add = |lhs, rhs| Inst::Binop {
            op: BinOp::Add,
            lhs,
            rhs,
        };
        // v1 is the definition. v2 is read, which ends the entry read run,
        // so v3 is placed at its own position.
        let build = |read: bool| {
            let mut insts = vec![param(0), Inst::Imm(5), Inst::Imm(9), param(1)];
            insts.extend([add(0, 3), add(4, 2)]);
            if read {
                insts.push(add(5, 1));
            }
            let n = insts.len();
            FunctionSsa {
                name: "f".into(),
                n_params: 2,
                inst_src: vec![crate::c5::ir::InstSrc::default(); n],
                f32_values: vec![false; n].into(),
                blocks: vec![crate::c5::ir::Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 0..n as u32,
                    terminator: Terminator::Return(Some(n as u32 - 1)),
                }]
                .into(),
                insts: insts.into(),
                ..Default::default()
            }
        };
        let verdict = |read: bool| {
            let func = build(read);
            let alloc =
                with_pool_size_override(1, 1, || super::allocate(&func, target, FixedRegs::NONE));
            let (_, incoming) = incoming_reg(&param_incoming_plan(&func, target), &func.insts[3])
                .expect("an incoming register");
            let mut places = alloc.places.clone();
            places[1] = Place::IntReg(incoming);
            let reads = operands_read(&func, &alloc.use_counts);
            let fp_const = fp_constants(&func, target, &reads);
            let liveness = super::super::liveness::Liveness::compute_reading(&func, reads);
            let banks = RegBanks::new(target, FixedRegs::NONE);
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                check_allocation(
                    &func,
                    &places,
                    (target, &banks),
                    &liveness,
                    &fp_const,
                    &alloc.use_counts,
                    (&|_, _| false, &alloc.call_saves),
                )
            }))
            .map_err(|m| {
                m.downcast_ref::<alloc::string::String>()
                    .cloned()
                    .unwrap_or_default()
            })
        };
        let text = verdict(true).expect_err("a read definition in the incoming register passes");
        assert!(text.contains("param-shuffle-clobber: v1"), "{text}");
        assert_eq!(verdict(false), Ok(()));
    }

    /// A callee-saved register an inline-asm block writes rides the
    /// prologue's save list, not a store at the site: the epilogue then
    /// restores it on every path out of the function, including the ones
    /// that leave the block without reaching a restore of its own.
    #[test]
    fn an_asm_block_s_callee_saved_registers_ride_the_prologue() {
        for target in [Target::LinuxX64, Target::LinuxAarch64] {
            let banks = RegBanks::for_target(target);
            let callee_gpr = banks.callee_gprs.iter().fold(0u32, |m, &r| m | 1 << r)
                & !abi_reserved_gprs(target);
            let callee_fpr = (0u8..u32::BITS as u8)
                .filter(|&r| fp_callee_saved(target, r))
                .fold(0u32, |m, r| m | 1 << r);
            let mut covered = 0;
            for name in [
                "inline_asm_clobber_live_values.c",
                "inline_asm_goto_callee_saved_exits.c",
            ] {
                let funcs = crate::c5::codegen::ssa::shadow::produce_ssa_funcs(
                    &Compiler::with_target(
                        std::fs::read_to_string(
                            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                                .join("tests/fixtures/c")
                                .join(name),
                        )
                        .unwrap(),
                        target,
                    )
                    .compile()
                    .expect("compile"),
                    target,
                    false,
                    true,
                )
                .expect("produce_ssa_funcs");
                for func in &funcs {
                    let alloc = super::allocate(func, target, FixedRegs::NONE);
                    let saved_gpr = alloc.gpr_used.iter().fold(0u32, |m, &r| m | 1 << r);
                    let saved_fpr = alloc.fp_used.iter().fold(0u32, |m, &r| m | 1 << r);
                    for (site, inst) in func.insts.iter().enumerate() {
                        let Inst::InlineAsm { asm, args } = inst else {
                            continue;
                        };
                        let (w_gpr, w_fpr) =
                            asm_write_masks(func, asm, args, target, FixedRegs::NONE, false);
                        let (p_gpr, p_fpr) = alloc.asm_preserve;
                        covered +=
                            (w_gpr & callee_gpr).count_ones() + (w_fpr & callee_fpr).count_ones();
                        assert_eq!(
                            w_gpr & callee_gpr & !saved_gpr,
                            0,
                            "{target:?}: {name}: the asm at v{site} writes a \
                             callee-saved GPR the prologue does not save",
                        );
                        assert_eq!(
                            w_fpr & callee_fpr & !saved_fpr,
                            0,
                            "{target:?}: {name}: the asm at v{site} writes a \
                             callee-saved FP register the prologue does not save",
                        );
                        assert_eq!(
                            (w_gpr & callee_gpr & p_gpr, w_fpr & callee_fpr & p_fpr),
                            (0, 0),
                            "{target:?}: {name}: the asm at v{site} preserves a \
                             callee-saved register at the site",
                        );
                    }
                }
            }
            assert!(
                covered > 0,
                "{target:?}: no asm site in the corpus writes a callee-saved register",
            );
        }
    }

    /// The caller-saved FP bank is every volatile register of the target
    /// but the emit pass's scratch, argument registers first.
    #[test]
    fn caller_saved_fp_bank_is_every_volatile_register_but_the_scratch() {
        for (target, count) in [
            (Target::LinuxAarch64, 32),
            (Target::MacOSAarch64, 32),
            (Target::WindowsAarch64, 32),
            (Target::LinuxX64, 16),
            (Target::WindowsX64, 16),
        ] {
            let banks = RegBanks::for_target(target);
            let want: Vec<u8> = (0..count)
                .filter(|&r| !fp_callee_saved(target, r) && !banks.fp_scratch.contains(&r))
                .collect();
            assert_eq!(banks.caller_fprs, want, "{target:?}");
        }
    }

    #[test]
    fn sysv_exposes_no_callee_saved_fp_and_win64_the_nonvolatile_xmm() {
        // SysV AMD64 marks no xmm callee-saved; Win64 marks xmm6..xmm15
        // non-volatile, and the scratch is the volatile xmm4 / xmm5.
        assert!(
            RegBanks::for_target(Target::LinuxX64)
                .callee_fprs
                .is_empty()
        );
        let win = RegBanks::for_target(Target::WindowsX64);
        assert_eq!(win.callee_fprs, [6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
        assert_eq!(win.caller_fprs, [0, 1, 2, 3]);
        assert_eq!(win.fp_scratch, [4, 5, NO_FP_SCRATCH]);
    }

    #[test]
    fn win64_fp_value_live_across_a_call_takes_a_callee_saved_xmm() {
        // An FP local live across a call takes a Win64 non-volatile xmm.
        let src = r#"
double g(double);
double sink;
double f(double a, double b, double c, double d, double e, double h) {
    double s = a + b + c + d + e + h;
    sink = g(a);
    sink = g(b);
    return s + g(c);
}
int main(void) { return 0; }
"#;
        let program = Compiler::new(src.to_string()).compile().expect("compile");
        let funcs = crate::c5::codegen::ssa::shadow::produce_ssa_funcs(
            &program,
            Target::WindowsX64,
            false,
            true,
        )
        .expect("produce_ssa_funcs");
        for func in &funcs {
            let alloc = allocate(func, Target::WindowsX64);
            let mut saved_any = false;
            for place in &alloc.places {
                if let Place::FpReg(r) = place {
                    if *r >= 6 {
                        assert!(
                            alloc.fp_used.contains(r),
                            "Win64 allocation parked an FP value in non-volatile xmm{r} \
                             ({}) outside the save list",
                            func.name
                        );
                        saved_any = true;
                    } else {
                        assert!(
                            *r <= 3,
                            "Win64 allocation parked an FP value in the scratch xmm{r} ({})",
                            func.name
                        );
                    }
                }
            }
            if func.name == "f" {
                assert!(
                    saved_any,
                    "the sum live across the g() calls must take a callee-saved xmm"
                );
            }
            // The volatile scratch owes no save; only allocator-assigned
            // non-volatile xmms reach the list.
            for &r in &alloc.fp_used {
                assert!(
                    (6..=15).contains(&r),
                    "Win64 fp_used in {} lists the volatile xmm{r}",
                    func.name
                );
            }
        }
    }

    #[test]
    fn win64_fp_scratch_is_saved_where_it_is_written() {
        // A spilled FMA result forms in the volatile scratch, which owes
        // no save; a reserved volatile scratch falls back to the
        // callee-saved tail, which is saved.
        let fp_src = r#"
double f(double a, double b, double c, double d, double e, double h) {
    return (a * b + c) + ((d * e + h) + (a * d + e));
}
int main(void) { return 0; }
"#;
        let program = Compiler::new(fp_src.to_string())
            .compile()
            .expect("compile");
        let mut funcs = crate::c5::codegen::ssa::shadow::produce_ssa_funcs(
            &program,
            Target::WindowsX64,
            false,
            true,
        )
        .expect("ssa");
        crate::c5::codegen::passes::fma::run(&mut funcs, false);
        let f = funcs.iter().find(|f| f.name == "f").expect("f");
        assert!(f.insts.iter().any(|i| matches!(i, Inst::Fma { .. })));
        let spills_an_fma = |alloc: &Allocation| {
            f.insts
                .iter()
                .zip(&alloc.places)
                .any(|(i, p)| matches!(i, Inst::Fma { .. }) && matches!(p, Place::Spill(_)))
        };
        // The whole banks, whatever caps the run sets.
        let alloc =
            with_pool_size_override(usize::MAX, usize::MAX, || allocate(f, Target::WindowsX64));
        assert!(!spills_an_fma(&alloc), "{:?}", alloc.places);
        assert!(
            !alloc.fp_used.iter().any(|&r| matches!(r, 4 | 5 | 15)),
            "a Win64 FP function saves no scratch it leaves alone: {:?}",
            alloc.fp_used
        );
        assert_eq!(alloc.fp_scratch, [4, 5, NO_FP_SCRATCH]);
        let alloc = with_pool_size_override(usize::MAX, 1, || allocate(f, Target::WindowsX64));
        assert!(spills_an_fma(&alloc), "{:?}", alloc.places);
        assert!(
            !alloc.fp_used.iter().any(|&r| matches!(r, 4 | 5)),
            "a spilled FMA result owes no save: {:?}",
            alloc.fp_used
        );
        let fixed = FixedRegs {
            fpr: (1 << 3) | (1 << 4) | (1 << 5),
            ..FixedRegs::NONE
        };
        let alloc = super::allocate(f, Target::WindowsX64, fixed);
        assert_eq!(alloc.fp_scratch, [15, 14, NO_FP_SCRATCH]);
        assert!(
            alloc.fp_used.contains(&14) && alloc.fp_used.contains(&15),
            "the fallback scratch xmm14/15 must join the save list: {:?}",
            alloc.fp_used
        );

        // A non-FP function reports no FP scratch even on Win64.
        let int_src = "int g(int a, int b) { return a * b + a; }\nint main(void){return 0;}";
        let program = Compiler::new(int_src.to_string())
            .compile()
            .expect("compile");
        let funcs = crate::c5::codegen::ssa::shadow::produce_ssa_funcs(
            &program,
            Target::WindowsX64,
            false,
            true,
        )
        .expect("ssa");
        let g = funcs.iter().find(|f| f.name == "g").expect("g");
        assert!(
            allocate(g, Target::WindowsX64).fp_used.is_empty(),
            "a non-FP Win64 function must save no FP scratch"
        );
    }

    #[test]
    fn interfering_nodes_get_distinct_registers() {
        // Triangle: nodes 0,1,2 mutually interfere -> three colors.
        let g = Interference::from_edges(3, &[(0, 1), (1, 2), (0, 2)]);
        let node_of = [0u32, 1, 2];
        let cons = [
            int_node(false, None),
            int_node(false, None),
            int_node(false, None),
        ];
        let r = color_once(
            &g,
            &node_of,
            &cons,
            &tiny_banks(),
            usize::MAX,
            usize::MAX,
            false,
            &[],
            &[],
            None,
        );
        assert_eq!(r.spill_count, 0);
        let regs: Vec<Place> = r.places.clone();
        assert_ne!(regs[0], regs[1]);
        assert_ne!(regs[1], regs[2]);
        assert_ne!(regs[0], regs[2]);
    }

    #[test]
    fn over_pressure_spills_one_node() {
        // Five mutually interfering nodes, four registers -> one spill.
        let edges: Vec<(u32, u32)> = (0..5u32)
            .flat_map(|a| (a + 1..5u32).map(move |b| (a, b)))
            .collect();
        let g = Interference::from_edges(5, &edges);
        let node_of = [0u32, 1, 2, 3, 4];
        let cons: Vec<Option<NodeConstraints>> = (0..5).map(|_| int_node(false, None)).collect();
        let r = color_once(
            &g,
            &node_of,
            &cons,
            &tiny_banks(),
            usize::MAX,
            usize::MAX,
            false,
            &[],
            &[],
            None,
        );
        assert_eq!(
            r.spill_count, 1,
            "four registers, five live values -> one spill"
        );
        let spilled = r
            .places
            .iter()
            .filter(|p| matches!(p, Place::Spill(_)))
            .count();
        assert_eq!(spilled, 1);
    }

    /// Over each target's own banks, mutually interfering values spill
    /// only once their bank is full: as many call-crossing values as the
    /// callee-saved bank holds take every register of it and one more
    /// spills one; values crossing no call take the caller-saved bank and
    /// then the callee-saved one, and spill only past both.
    #[test]
    fn a_value_spills_only_once_its_bank_is_full() {
        for target in [Target::LinuxAarch64, Target::LinuxX64] {
            let banks = RegBanks::for_target(target);
            let color = |n: usize, must_callee: bool| {
                let edges: Vec<(u32, u32)> = (0..n as u32)
                    .flat_map(|a| (a + 1..n as u32).map(move |b| (a, b)))
                    .collect();
                let node_of: Vec<ValueId> = (0..n as ValueId).collect();
                let cons: Vec<Option<NodeConstraints>> =
                    (0..n).map(|_| int_node(must_callee, None)).collect();
                color_once(
                    &Interference::from_edges(n, &edges),
                    &node_of,
                    &cons,
                    &banks,
                    usize::MAX,
                    usize::MAX,
                    false,
                    &[],
                    &[],
                    None,
                )
            };
            let callee = banks.callee_gprs.len();
            let full = color(callee, true);
            let mut taken: Vec<u8> = full.places.iter().filter_map(|p| p.int_reg_u8()).collect();
            taken.sort_unstable();
            let mut bank = banks.callee_gprs.clone();
            bank.sort_unstable();
            assert_eq!((full.spill_count, taken), (0, bank), "{target:?}");
            assert_eq!(color(callee + 1, true).spill_count, 1, "{target:?}");
            let all = callee + banks.caller_gprs.len();
            assert_eq!(color(all, false).spill_count, 0, "{target:?}");
            assert_eq!(color(all + 1, false).spill_count, 1, "{target:?}");
        }
    }

    #[test]
    fn returns_twice_caller_never_shares_spill_slots() {
        // Nodes 0-3 fill the four registers; 4 and 5 both spill and do
        // not interfere with each other, so slot sharing would give
        // them one slot. A returns-twice caller (setjmp / vfork) must
        // keep the slots distinct: the value dead on the first-return
        // path is still read after the second return (C99 7.13.2.1p3).
        let mut edges: Vec<(u32, u32)> = (0..4u32)
            .flat_map(|a| (a + 1..4u32).map(move |b| (a, b)))
            .collect();
        for spilled in [4u32, 5] {
            edges.extend((0..4u32).map(|r| (r, spilled)));
        }
        let g = Interference::from_edges(6, &edges);
        let node_of = [0u32, 1, 2, 3, 4, 5];
        let cons: Vec<Option<NodeConstraints>> = (0..6).map(|_| int_node(false, None)).collect();
        let shared = color_once(
            &g,
            &node_of,
            &cons,
            &tiny_banks(),
            usize::MAX,
            usize::MAX,
            false,
            &[],
            &[],
            None,
        );
        assert_eq!(shared.spill_count, 1, "non-interfering spills share");
        assert_eq!(shared.places[4], shared.places[5]);
        let r = color_once(
            &g,
            &node_of,
            &cons,
            &tiny_banks(),
            usize::MAX,
            usize::MAX,
            true,
            &[],
            &[],
            None,
        );
        assert_eq!(r.spill_count, 2, "returns-twice: one slot per value");
        assert_eq!(r.places[4], Place::Spill(0));
        assert_eq!(r.places[5], Place::Spill(1));
    }

    #[test]
    fn must_callee_node_avoids_caller_saved() {
        // A single call-crossing node must land in a callee-saved
        // register even though caller-saved are free and preferred.
        let g = Interference::from_edges(1, &[]);
        let node_of = [0u32];
        let cons = [int_node(true, None)];
        let r = color_once(
            &g,
            &node_of,
            &cons,
            &tiny_banks(),
            usize::MAX,
            usize::MAX,
            false,
            &[],
            &[],
            None,
        );
        assert!(
            matches!(r.places[0], Place::IntReg(20) | Place::IntReg(21)),
            "call-crossing value must take a callee-saved register, got {:?}",
            r.places[0],
        );
    }

    /// A call-crossing node left without a callee-saved register takes a
    /// caller-saved one, saved around its calls, when the saves cost less
    /// than its spill; otherwise it spills.
    #[test]
    fn a_call_crossing_node_saves_a_caller_saved_register_when_cheaper() {
        let g = Interference::from_edges(3, &[(0, 1), (0, 2), (1, 2)]);
        let node_of = [0u32, 1, 2];
        for (save_cost, saved) in [(5, true), (50, false)] {
            let mut cons = [int_node(true, None); 3];
            if let Some(c) = cons[2].as_mut() {
                c.save_cost = save_cost;
                c.spill_cost = 20;
            }
            let r = color_once(
                &g,
                &node_of,
                &cons,
                &tiny_banks(),
                usize::MAX,
                usize::MAX,
                false,
                &[30, 20, 10],
                &[],
                None,
            );
            let want = if saved {
                matches!(r.places[2], Place::IntReg(0 | 1))
            } else {
                matches!(r.places[2], Place::Spill(_))
            };
            assert!(want && r.saved[2] == saved, "{save_cost}: {:?}", r.places);
            assert!(!r.saved[0] && !r.saved[1]);
        }
    }

    #[test]
    fn caller_saved_preferred_when_no_call_crossing() {
        // No constraint forces callee-saved, so a caller-saved
        // register is chosen to avoid a prologue save.
        let g = Interference::from_edges(1, &[]);
        let node_of = [0u32];
        let cons = [int_node(false, None)];
        let r = color_once(
            &g,
            &node_of,
            &cons,
            &tiny_banks(),
            usize::MAX,
            usize::MAX,
            false,
            &[],
            &[],
            None,
        );
        assert!(
            matches!(r.places[0], Place::IntReg(0) | Place::IntReg(1)),
            "non-crossing value should prefer caller-saved, got {:?}",
            r.places[0],
        );
    }

    #[test]
    fn hint_is_honored_when_free() {
        let g = Interference::from_edges(2, &[(0, 1)]);
        let node_of = [0u32, 1];
        let cons = [int_node(false, Some(21)), int_node(false, None)];
        let r = color_once(
            &g,
            &node_of,
            &cons,
            &tiny_banks(),
            usize::MAX,
            usize::MAX,
            false,
            &[],
            &[],
            None,
        );
        assert_eq!(
            r.places[0],
            Place::IntReg(21),
            "free hinted register must be used"
        );
        assert_ne!(r.places[1], Place::IntReg(21));
    }

    #[test]
    fn coalesced_members_inherit_root_placement() {
        // Values 0 and 1 share one node (root 0); both get the same
        // register, value 2 interferes and gets a different one.
        let g = Interference::from_edges(3, &[(0, 2)]);
        let node_of = [0u32, 0, 2];
        let cons = [int_node(false, None), None, int_node(false, None)];
        let r = color_once(
            &g,
            &node_of,
            &cons,
            &tiny_banks(),
            usize::MAX,
            usize::MAX,
            false,
            &[],
            &[],
            None,
        );
        assert_eq!(r.places[0], r.places[1], "class members share a register");
        assert_ne!(r.places[0], r.places[2]);
    }

    #[test]
    fn hot_node_colored_before_cold_node() {
        // Three mutually interfering values, two registers (max_gpr 1
        // keeps one caller-saved and one callee-saved slot). The
        // coldest value is the one left to spill. With node 0 weighted
        // lowest it spills; reversing the weights keeps it in a
        // register and spills a colder value instead. This is the
        // qsort shape: a once-used value must not hold a register while
        // a loop-carried value spills.
        let g = Interference::from_edges(3, &[(0, 1), (1, 2), (0, 2)]);
        let node_of = [0u32, 1, 2];
        let cons: Vec<Option<NodeConstraints>> = (0..3).map(|_| int_node(false, None)).collect();
        let cold = color_once(
            &g,
            &node_of,
            &cons,
            &tiny_banks(),
            1,
            usize::MAX,
            false,
            &[1, 100, 100],
            &[],
            None,
        );
        assert_eq!(cold.spill_count, 1);
        assert!(
            matches!(cold.places[0], Place::Spill(_)),
            "the coldest value must spill, got {:?}",
            cold.places[0]
        );
        assert!(matches!(cold.places[1], Place::IntReg(_)));
        assert!(matches!(cold.places[2], Place::IntReg(_)));
        let hot = color_once(
            &g,
            &node_of,
            &cons,
            &tiny_banks(),
            1,
            usize::MAX,
            false,
            &[100, 1, 1],
            &[],
            None,
        );
        assert!(
            matches!(hot.places[0], Place::IntReg(_)),
            "the hottest value must hold a register, got {:?}",
            hot.places[0]
        );
        assert_eq!(
            hot.places
                .iter()
                .filter(|p| matches!(p, Place::Spill(_)))
                .count(),
            1
        );
    }

    #[test]
    fn coloring_order_is_deterministic_and_ties_break_by_id() {
        // Five mutually interfering values, four registers -> one spill.
        // Equal weights fall back to ascending-id order, so the highest
        // id spills; the choice is stable across runs.
        let edges: Vec<(u32, u32)> = (0..5u32)
            .flat_map(|a| (a + 1..5u32).map(move |b| (a, b)))
            .collect();
        let g = Interference::from_edges(5, &edges);
        let node_of = [0u32, 1, 2, 3, 4];
        let cons: Vec<Option<NodeConstraints>> = (0..5).map(|_| int_node(false, None)).collect();
        let equal = [7u64; 5];
        let a = color_once(
            &g,
            &node_of,
            &cons,
            &tiny_banks(),
            usize::MAX,
            usize::MAX,
            false,
            &equal,
            &[],
            None,
        );
        let b = color_once(
            &g,
            &node_of,
            &cons,
            &tiny_banks(),
            usize::MAX,
            usize::MAX,
            false,
            &equal,
            &[],
            None,
        );
        assert_eq!(
            a.places, b.places,
            "same input must yield the same coloring"
        );
        assert!(
            matches!(a.places[4], Place::Spill(_)),
            "equal weights spill the highest id, got {:?}",
            a.places[4]
        );
        for place in &a.places[..4] {
            assert!(matches!(place, Place::IntReg(_)));
        }
    }

    #[test]
    fn density_coloring_beats_raw_weights_for_long_range_crossing_short_temps() {
        // Two short-lived temps inside a single block interfere with a
        // long-lived value spanning the whole block, with 1 register free
        // (`max_gpr = 1` gives 1 caller + 1 callee = 2 regs; 2 long-lived
        // values + 2 disjoint short temps that each have 2 reads).
        let src = r#"
long f(long a, long b, long c, long d, int n) {
    long acc = 0;
    for (int i = 0; i < n; i++) {
        long t1 = (a ^ i) * 3;
        long t2 = (t1 + b) ^ (t1 >> 2);
        long t3 = (t2 + c) ^ (t2 >> 3);
        acc += t3 + d + a + b + c;
    }
    return acc;
}
"#;
        let program = Compiler::with_options(
            src.to_string(),
            Target::LinuxX64,
            crate::CompileOptions::default()
                .with_no_entry_point(true)
                .with_optimize(true),
        )
        .compile()
        .expect("compile");
        let funcs = crate::c5::codegen::ssa::shadow::produce_ssa_funcs(
            &program,
            Target::LinuxX64,
            false,
            true,
        )
        .expect("ssa");
        let f = funcs.iter().find(|f| f.name == "f").expect("f");
        DENSITY_TRIAL.with(|c| c.set(None));
        let alloc = with_pool_size_override(2, usize::MAX, || allocate(f, Target::LinuxX64));
        assert!(alloc.spill_count > 0, "pressure cap should force spills");
        let (weights, density) = DENSITY_TRIAL.with(|c| c.get()).expect("a density trial");
        assert!(
            density < weights,
            "density {density} should beat use weights {weights}"
        );
    }

    #[test]
    fn loop_depths_and_weights_reflect_nesting() {
        use crate::c5::codegen::passes::layout::loop_depths;
        // Straight-line function: no loop, every block at depth 0, and
        // no use weight reaches the loop multiplier (a use costs its
        // reload's one execution and its size).
        let sl = lift("tests/fixtures/c/quicksort.c");
        let swap = sl.iter().find(|f| f.name == "swap").expect("swap");
        assert!(
            loop_depths(swap).iter().all(|&d| d == 0),
            "a loop-free function must report loop depth 0 for every block"
        );
        let node_of: Vec<ValueId> = (0..swap.insts.len() as ValueId).collect();
        assert!(
            compute_spill_weights(
                swap,
                &node_of,
                &super::super::liveness::Liveness::compute(swap)
            )
            .iter()
            .all(|&w| w < LOOP_WEIGHT * FREQ_ONE),
            "a loop-free function weights every use at depth 0"
        );
        // Loop function: the loop body sits at depth >= 1 and a
        // loop-carried value's weight reaches the loop multiplier.
        let lp = lift("tests/fixtures/c/loop_iv_spill_priority.c");
        let hot = lp.iter().find(|f| f.name == "hot").expect("hot");
        assert!(
            loop_depths(hot).iter().any(|&d| d >= 1),
            "a loop body must report depth >= 1"
        );
        let node_of: Vec<ValueId> = (0..hot.insts.len() as ValueId).collect();
        assert!(
            compute_spill_weights(
                hot,
                &node_of,
                &super::super::liveness::Liveness::compute(hot)
            )
            .iter()
            .any(|&w| w >= LOOP_WEIGHT * FREQ_ONE),
            "a loop-carried value must outweigh a function-scope value"
        );
    }

    /// Allocate every function in quicksort.c on aarch64. The
    /// fixture has straight-line control flow and short
    /// expressions; the allocator should never spill.
    #[test]
    fn unused_volatile_reads_survive_dead_pure_skip() {
        // C99 5.1.2.3p2: a volatile read is a side effect. The emit's
        // dead-code skip must keep the unused loads and their address
        // chains at every optimization level.
        let funcs = lift("tests/fixtures/c/volatile_unused_read.c");
        let main = funcs.iter().find(|f| f.name == "main").expect("main");
        let alloc = allocate(main, Target::host());
        let mut volatile_loads = 0;
        for (v, inst) in main.insts.iter().enumerate() {
            match inst {
                Inst::Load {
                    volatile: true,
                    addr,
                    ..
                } => {
                    volatile_loads += 1;
                    assert!(
                        !super::super::emit_common::is_dead_pure(main, v as ValueId, &alloc),
                        "volatile Load v{v} must not be skipped as dead"
                    );
                    assert_ne!(
                        alloc.use_counts[*addr as usize], 0,
                        "the volatile load's address chain must stay live"
                    );
                }
                Inst::LoadLocal { volatile: true, .. } => {
                    volatile_loads += 1;
                    assert!(
                        !super::super::emit_common::is_dead_pure(main, v as ValueId, &alloc),
                        "volatile LoadLocal v{v} must not be skipped as dead"
                    );
                }
                _ => {}
            }
        }
        assert!(
            volatile_loads >= 2,
            "expected the global and the local volatile reads in SSA, saw {volatile_loads}"
        );
    }

    /// The allocator's use-count fixed point and the emit's dead-value
    /// skip read one purity predicate, so an inst whose operands stop
    /// being counted is also skipped. Two lists let a variant be pure to
    /// the allocator alone: its address operand was dropped as unread
    /// while the access itself was still emitted, reading through
    /// whatever the register held.
    #[test]
    fn dead_pure_insts_drop_together_with_their_operands() {
        use crate::c5::ir::{AsmSeg, Block};
        let f = FunctionSsa {
            insts: vec![
                Inst::Imm(0x1000),
                Inst::SegLoad {
                    addr: 0,
                    kind: LoadKind::I64,
                    volatile: false,
                    seg: AsmSeg::Gs,
                    pc_rel: false,
                },
                Inst::Imm(0),
                Inst::Fma {
                    a: 2,
                    b: 2,
                    c: 2,
                    neg_product: false,
                    neg_addend: false,
                },
                Inst::ImmExtCode(0),
                Inst::Imm(0),
            ]
            .into(),
            blocks: vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..6,
                terminator: Terminator::Return(Some(5)),
            }]
            .into(),
            ..Default::default()
        };
        let alloc = allocate(&f, Target::LinuxX64);
        for v in [0usize, 1, 3, 4] {
            assert!(
                super::super::emit_common::is_dead_pure(&f, v as ValueId, &alloc),
                "v{v} is dead and pure, so emit must skip it: {:?}",
                f.insts[v]
            );
        }
        assert_eq!(
            alloc.use_counts[0], 0,
            "the dead segment read stops counting its address operand"
        );
    }

    /// `t = x << 32; (void)(t >> 32); return a + t;`: the sign-narrowing
    /// pair folds into one extension only for a read `Shr`. Folding the
    /// unread one dropped the `Shl` as unread, and the add read a
    /// register nothing wrote.
    #[test]
    fn an_unread_narrowing_shift_leaves_its_shl_to_the_other_reader() {
        use crate::c5::ir::Block;
        let n = 5;
        let f = FunctionSsa {
            n_params: 2,
            inst_src: vec![crate::c5::ir::InstSrc::default(); n],
            f32_values: vec![false; n].into(),
            insts: vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64,
                },
                Inst::ParamRef {
                    idx: 1,
                    kind: LoadKind::I64,
                },
                Inst::BinopI {
                    op: BinOp::Shl,
                    lhs: 0,
                    rhs_imm: 32,
                },
                Inst::BinopI {
                    op: BinOp::Shr,
                    lhs: 2,
                    rhs_imm: 32,
                },
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: 1,
                    rhs: 2,
                },
            ]
            .into(),
            blocks: vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n as u32,
                terminator: Terminator::Return(Some(4)),
            }]
            .into(),
            ..Default::default()
        };
        for target in [Target::LinuxAarch64, Target::LinuxX64] {
            let alloc = allocate(&f, target);
            assert_eq!(alloc.use_counts[3], 0, "{target:?}: the Shr is unread");
            assert_eq!(
                alloc.selection.sxtw_source[3], NO_VALUE,
                "{target:?}: no fold"
            );
            assert_eq!(alloc.use_counts[2], 1, "{target:?}: the add reads the Shl");
        }
    }

    /// A value the emit skips writes no register, so its color must not
    /// reach the prologue's save list. Ten simultaneously-live
    /// immediates exhaust the seven-entry x86_64 caller bank; the dead
    /// shift among them colors last (zero weight) and lands on a
    /// callee-saved register that nothing ever writes.
    /// A constant chain with an unread shift of its first link; returns the
    /// function and the shift.
    fn dead_shift_chain() -> (FunctionSsa, ValueId) {
        use crate::c5::ir::Block;
        let mut insts: Vec<Inst> = (0..10).map(Inst::Imm).collect();
        let dead = insts.len() as ValueId;
        insts.push(Inst::BinopI {
            op: BinOp::Shl,
            lhs: 0,
            rhs_imm: 8,
        });
        let mut acc: ValueId = 0;
        for k in 1..10 {
            insts.push(Inst::Binop {
                op: BinOp::Add,
                lhs: acc,
                rhs: k,
            });
            acc = insts.len() as ValueId - 1;
        }
        let n = insts.len() as u32;
        let f = FunctionSsa {
            insts: insts.into(),
            blocks: vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n,
                terminator: Terminator::Return(Some(acc)),
            }]
            .into(),
            ..Default::default()
        };
        (f, dead)
    }

    /// x86-64: a value crossing one call before several returns spills, as a
    /// store and a load cost less than a push and a pop at every exit; one
    /// read on every trip of a loop keeps its callee-saved register.
    #[test]
    fn a_callee_saved_register_is_kept_only_where_its_save_costs_less_than_spilling() {
        let src = r#"
            int g(int);
            int once(int a, int b) {
                int k = a * 3;
                int r = g(b);
                if (r == 1) return g(11);
                if (r == 2) return g(12);
                if (r == 3) return g(13);
                return r + k;
            }
            int looped(int a, int n) {
                int k = a * 3, s = 0;
                for (int i = 0; i < n; i++)
                    s += g(i) * k;
                if (s == 1) return g(11);
                return s;
            }
            int main(void) { return once(1, 2) + looped(3, 4); }
        "#;
        let target = Target::LinuxX64;
        let opts = crate::CompileOptions::default().with_optimize(true);
        let program = Compiler::with_options(src.to_string(), target, opts)
            .compile()
            .expect("compile");
        let funcs =
            crate::c5::codegen::ssa::shadow::produce_ssa_funcs(&program, target, true, true)
                .expect("produce_ssa_funcs");
        let alloc_of = |name: &str| {
            let mut func = funcs.iter().find(|f| f.name == name).expect(name).clone();
            super::super::mem2reg::run(&mut func);
            with_pool_size_override(usize::MAX, usize::MAX, || allocate(&func, target))
        };
        let once = alloc_of("once");
        assert!(once.gpr_used.is_empty(), "once saves {:?}", once.gpr_used);
        assert!(once.spill_count > 0);
        assert!(!alloc_of("looped").gpr_used.is_empty());
    }

    /// An unread value is no node of the coloring: under two registers it
    /// takes no slot, and the spill region ends after the live values'.
    #[test]
    fn a_dead_value_takes_no_slot() {
        let (f, dead) = dead_shift_chain();
        let alloc = with_pool_size_override(2, 2, || allocate(&f, Target::LinuxX64));
        assert_eq!(alloc.places[dead as usize], Place::None);
        let live_end = (f.insts.iter().enumerate())
            .filter(|&(v, _)| !super::super::emit_common::is_dead_pure(&f, v as ValueId, &alloc))
            .filter_map(|(v, _)| match alloc.places[v] {
                Place::Spill(s) => Some(s + 1),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        assert_eq!(alloc.spill_count, live_end);
    }

    /// An unread value takes no register, so none is saved for it; every
    /// saved register has an emitted writer.
    #[test]
    fn a_dead_value_takes_no_register() {
        let (f, dead) = dead_shift_chain();
        let alloc =
            with_pool_size_override(usize::MAX, usize::MAX, || allocate(&f, Target::LinuxX64));
        assert!(
            super::super::emit_common::is_dead_pure(&f, dead, &alloc),
            "the unread shift must be dead-pure"
        );
        assert_eq!(alloc.places[dead as usize], Place::None);
        for &r in &alloc.gpr_used {
            assert!(
                f.insts.iter().enumerate().any(|(v, _)| {
                    alloc.places[v] == Place::IntReg(r)
                        && !super::super::emit_common::is_dead_pure(&f, v as ValueId, &alloc)
                }),
                "gpr {r} in the save list with no emitted writer"
            );
        }
    }

    /// The zero fill's FP register owes no save: the System V scratch,
    /// a bank register when the scratch is reserved, and the volatile
    /// Win64 scratch (xmm4) whether or not the body does FP work.
    #[test]
    fn a_zero_fill_takes_an_fp_register_that_owes_no_save() {
        let src = "struct S { long long w[4]; };\n\
                   void plain(struct S *p) { *p = (struct S){0}; }\n\
                   double fp(struct S *p, double x) { *p = (struct S){0}; return x * 2.5; }\n";
        let pick = |target: Target, name: &str, fixed: FixedRegs| {
            let copts = crate::CompileOptions {
                no_entry_point: true,
                ..Default::default()
            };
            let program = Compiler::with_options(String::from(src), target, copts)
                .compile()
                .expect("compile");
            let funcs =
                crate::c5::codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                    .expect("produce_ssa_funcs");
            let f = funcs.iter().find(|f| f.name == name).expect(name);
            let alloc = super::allocate(f, target, fixed);
            (free_fp_register(f, &alloc, target, fixed), alloc.fp_used)
        };
        let scratch_fixed = FixedRegs {
            fpr: 0xFF00,
            ..FixedRegs::NONE
        };
        assert_eq!(pick(Target::LinuxX64, "plain", FixedRegs::NONE).0, Some(14));
        assert_eq!(pick(Target::LinuxX64, "fp", FixedRegs::NONE).0, Some(14));
        assert_eq!(pick(Target::LinuxX64, "plain", scratch_fixed).0, Some(7));
        // The Win64 scratch (xmm4) is volatile, so it needs no save
        // whether or not the body does FP work.
        assert_eq!(
            pick(Target::WindowsX64, "plain", FixedRegs::NONE),
            (Some(4), Vec::new())
        );
        let (r, saved) = pick(Target::WindowsX64, "fp", FixedRegs::NONE);
        assert!(r == Some(4) && saved.is_empty(), "{r:?} {saved:?}");
    }

    /// A struct copy yields its destination as the assignment expression's
    /// value; the walker reads the destination again instead, so the
    /// value is unread and takes no place, and the emit propagates
    /// nothing. The read case is `mcpy_dst_coalesce_fires_when_dst_dies_at_mcpy`.
    #[test]
    fn an_unread_copy_result_takes_no_place() {
        let program = Compiler::new(String::from(
            "struct A { long long s; long n; };\n\
             void copy(struct A *a, struct A *b) { *a = *b; }\n\
             int main(void) { return 0; }\n",
        ))
        .compile()
        .expect("compile");
        let funcs = crate::c5::codegen::ssa::shadow::produce_ssa_funcs(
            &program,
            Target::host(),
            false,
            true,
        )
        .expect("produce_ssa_funcs");
        let f = funcs.iter().find(|f| f.name == "copy").expect("copy");
        let alloc = allocate(f, Target::LinuxAarch64);
        let (v, _) = f
            .insts
            .iter()
            .enumerate()
            .find(|(_, i)| matches!(i, Inst::Mcpy { .. }))
            .expect("a copy");
        assert_eq!(alloc.use_counts[v], 0);
        assert_eq!(alloc.places[v], Place::None);
    }

    #[test]
    fn allocate_quicksort_no_spill() {
        let funcs = lift("tests/fixtures/c/quicksort.c");
        for f in &funcs {
            let alloc = allocate(f, Target::MacOSAarch64);
            assert_eq!(
                alloc.places.len(),
                f.insts.len(),
                "allocation count mismatch for fn at pc {}",
                f.ent_pc
            );
        }
    }

    /// The per-block walk up the dominator tree the frequencies were once
    /// computed by, each step testing post-dominance by walking the
    /// post-dominator chain: the reference the linear form must match.
    fn frequencies_by_walking(func: &FunctionSsa) -> Vec<u64> {
        use super::super::mem2reg::{EXIT, dominators, post_dominators, successors};
        use crate::c5::ir::BlockId;
        let weights = block_weights(func);
        let depths = crate::c5::codegen::passes::layout::loop_depths(func);
        let leaves_loop: Vec<bool> = (func.blocks.iter().enumerate())
            .map(|(b, block)| {
                successors(
                    &block.terminator,
                    &func.computed_goto_targets,
                    &func.jump_tables,
                )
                .iter()
                .any(|&s| depths[s as usize] < depths[b])
            })
            .collect();
        let idom = dominators(func);
        let ipdom = post_dominators(func);
        let post_dominates = |a: BlockId, mut b: BlockId| loop {
            match ipdom.get(b as usize).copied() {
                Some(p) if p == a => return true,
                Some(EXIT) | None => return false,
                Some(p) if p == BlockId::MAX => return true,
                Some(p) => b = p,
            }
        };
        (0..func.blocks.len())
            .map(|b| {
                let mut halvings = 0u32;
                let mut x = b as BlockId;
                while let Some(&d) = idom.get(x as usize) {
                    if d == x || d == BlockId::MAX {
                        break;
                    }
                    let continues =
                        leaves_loop[d as usize] && depths[x as usize] >= depths[d as usize];
                    if !post_dominates(x, d) && !continues {
                        halvings += 1;
                    }
                    x = d;
                }
                weights[b].saturating_mul(FREQ_ONE) >> halvings.min(8)
            })
            .collect()
    }

    /// The frequencies filled down the dominator tree equal the per-block
    /// walk on every function of the self-host and quicksort fixtures.
    #[test]
    fn block_frequencies_match_the_dominator_walk() {
        for path in ["tests/fixtures/c/c4.c", "tests/fixtures/c/quicksort.c"] {
            for f in lift(path) {
                assert_eq!(
                    frequencies_of(&f),
                    frequencies_by_walking(&f),
                    "{path}: {}",
                    f.name
                );
            }
        }
    }

    /// Function `f` of `src` lifted for `target`, its vector and scalar
    /// locals promoted.
    fn promoted(src: &str, target: Target) -> FunctionSsa {
        let program =
            Compiler::with_target(format!("{src}int main(void) {{ return 0; }}\n"), target)
                .compile()
                .expect("compile");
        let mut funcs =
            crate::c5::codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("produce_ssa_funcs");
        crate::c5::codegen::passes::simd_values::run(&mut funcs);
        let mut f = funcs.into_iter().find(|f| f.name == "f").expect("f");
        super::super::vector_slots::run(&mut f);
        super::super::mem2reg::run(&mut f);
        f
    }

    /// The thread's CPU time for `run` on `reps` copies of `f`, in one
    /// interval: a thread clock that advances in scheduler ticks (15.6 ms
    /// on Windows) reads a short run as zero or a whole tick.
    #[cfg(not(debug_assertions))]
    fn cpu_cost(
        f: &FunctionSsa,
        reps: u32,
        run: &impl Fn(&mut FunctionSsa),
    ) -> core::time::Duration {
        let mut copies: Vec<FunctionSsa> = (0..reps).map(|_| f.clone()).collect();
        let start = crate::c5::tests::thread_cpu_time();
        for g in &mut copies {
            with_pool_size_override(usize::MAX, usize::MAX, || run(g));
        }
        crate::c5::tests::thread_cpu_time() - start
    }

    /// A function of `n` conditional updates: a chain of `n` diamonds.
    #[cfg(not(debug_assertions))]
    fn conditional_updates(n: usize) -> String {
        let body: String = (0..n)
            .map(|i| format!("    if (p[{}] > x + {i}) s += {i};\n", i % 64))
            .collect();
        format!("long f(const long *p, long x) {{\n    long s = 0;\n{body}    return s;\n}}\n")
    }

    /// One block of `n` values live at once: loads, then products each
    /// reading two of them, then stores, as scalars or as vectors.
    #[cfg(not(debug_assertions))]
    fn values_live_at_once(n: usize, vector: bool) -> String {
        let ty = if vector { "v4u" } else { "long" };
        let mut s = String::from("typedef unsigned v4u __attribute__((vector_size(16)));\n");
        s += &format!("void f(const {ty} *p, {ty} *q) {{\n");
        for k in 0..n {
            s += &format!("    {ty} a{k} = p[{k}];\n");
        }
        for k in 0..n {
            s += &format!("    {ty} b{k} = a{k} * a{};\n", (k * 7 + 1) % n);
        }
        for k in 0..n {
            s += &format!("    q[{k}] = b{k};\n");
        }
        s + "}\n"
    }

    /// `large`, `times` the input of `small`, allocates in under `bound`
    /// times its time: the thread's CPU time, which waiting for a core does
    /// not advance, the least of eight rounds that alternate `times` runs of
    /// `small` with one of `large`. The tests running beside it only add to
    /// a side's CPU time, through the caches and memory they share, so the
    /// least round of each side is the one they disturbed least.
    #[cfg(not(debug_assertions))]
    fn assert_scales(
        what: &str,
        (small, large, times): (&FunctionSsa, &FunctionSsa, u32),
        bound: f64,
        run: impl Fn(&mut FunctionSsa),
    ) {
        let growth = crate::c5::tests::cpu_growth(
            (8, times),
            || cpu_cost(small, times, &run),
            || cpu_cost(large, 1, &run),
        );
        assert!(
            growth < bound,
            "{what}: {times} times the input took {growth:.1}x"
        );
    }

    /// The tests that time a pass against a larger input; the test runner
    /// runs them apart from the rest, one at a time.
    #[cfg(not(debug_assertions))]
    mod scaling {
        use super::*;

        /// Allocation time grows with the blocks, not their square: sixteen
        /// times the conditional updates take under sixty-four times as long
        /// (26-33 alone, 33-39 beside the rest of the suite), where a walk per
        /// block up the dominator chain took a hundred alone.
        /// Release-only: the debug assertions' cost is not the allocator's.
        #[test]
        #[cfg(not(debug_assertions))]
        fn allocation_time_grows_with_the_blocks_not_their_square() {
            for target in [Target::LinuxX64, Target::LinuxAarch64] {
                let (small, large) = (
                    promoted(&conditional_updates(1000), target),
                    promoted(&conditional_updates(16000), target),
                );
                let what = format!("{target:?} updates");
                assert_scales(&what, (&small, &large, 16), 64.0, |f| {
                    core::hint::black_box(super::super::allocate(f, target, FixedRegs::NONE));
                });
            }
        }

        /// Allocation time grows with the values live at once, not their
        /// square, through the -O0 allocation and the -O one with its hoisting
        /// and range-splitting retries, on both targets, for scalars and
        /// vectors: eight times the values take under twenty-four times as
        /// long (7-10 alone, 4-12 beside the rest of the suite), where an edge
        /// per pair of them took fifty-eight. Past [`CROWD_BOUND`] values the
        /// graph has no edge per pair. Release-only: the debug assertions' cost
        /// is not the allocator's.
        #[test]
        #[cfg(not(debug_assertions))]
        fn allocation_time_grows_with_the_values_live_at_once_not_their_square() {
            for target in [Target::LinuxX64, Target::LinuxAarch64] {
                for vector in [false, true] {
                    let (small, large) = (
                        promoted(&values_live_at_once(250, vector), target),
                        promoted(&values_live_at_once(2000, vector), target),
                    );
                    let what = format!("{target:?} vector={vector}");
                    let pair = (&small, &large, 8);
                    assert_scales(&format!("{what} -O0"), pair, 24.0, |f| {
                        core::hint::black_box(super::super::allocate(f, target, FixedRegs::NONE));
                    });
                    assert_scales(&format!("{what} -O"), pair, 24.0, |f| {
                        core::hint::black_box(super::super::super::licm::allocate_hoisted(
                            f,
                            target,
                            FixedRegs::NONE,
                            0,
                            &[],
                        ));
                    });
                }
            }
        }
    }

    /// `n` values live across a loop whose body defines `n` more from them
    /// and folds both into a sum, in an order that keeps them live together,
    /// so the loop stages its spills through scratch on every iteration.
    fn values_live_across_a_loop(n: usize) -> String {
        let mut s = String::from("unsigned long f(const unsigned long *p, int n) {\n");
        for k in 0..n {
            s += &format!("    unsigned long a{k} = p[{k}] * {} + {k};\n", 2 * k + 1);
        }
        s += "    unsigned long s = 0;\n    for (int i = 0; i < n; i++) {\n";
        for k in 0..n {
            s += &format!(
                "        unsigned long b{k} = p[(i + {k}) % 256] ^ a{};\n",
                (k * 7 + 1) % n
            );
        }
        for k in 0..n {
            s += &format!("        s = s * 31 + b{k};\n");
        }
        for k in (0..n).rev() {
            s += &format!("        s = s * 37 + b{k} + a{k};\n");
        }
        s + "    }\n    return s;\n}\n"
    }

    /// Allocating values that live across a loop through sites starved of
    /// scratch takes x86-64 under 24 times as long as AArch64 (11.3
    /// measured, in at most [`SCRATCH_ROUNDS`] allocations), where each
    /// allocation keeping only the scratch pair's holders off it let others
    /// in, and the rounds took 69 times as long.
    #[test]
    #[cfg(not(debug_assertions))]
    fn x86_scratch_rounds_are_bounded() {
        let src = values_live_across_a_loop(200);
        let (x86, a64) = (
            promoted(&src, Target::LinuxX64),
            promoted(&src, Target::LinuxAarch64),
        );
        let (mut tx, mut ta) = (core::time::Duration::ZERO, core::time::Duration::ZERO);
        for _ in 0..4 {
            tx += cpu_cost(&x86, 1, &|f: &mut FunctionSsa| {
                core::hint::black_box(super::allocate(f, Target::LinuxX64, FixedRegs::NONE));
            });
            ta += cpu_cost(&a64, 1, &|f: &mut FunctionSsa| {
                core::hint::black_box(super::allocate(f, Target::LinuxAarch64, FixedRegs::NONE));
            });
        }
        let ratio = tx.as_secs_f64() / ta.as_secs_f64();
        assert!(ratio < 24.0, "x86-64 {tx:?}, AArch64 {ta:?} ({ratio:.1}x)");
    }

    /// The statistics count an allocation's scratch rounds: more than one on
    /// x86-64 for values living across a loop through sites starved of
    /// scratch, one on AArch64, where no site is.
    #[test]
    fn the_statistics_count_scratch_rounds_and_recolorings() {
        let src = values_live_across_a_loop(200);
        let colorings = |f: &FunctionSsa, target: Target| {
            let before = ROUND_WORK.with(|c| c.get().1);
            with_default_registers(|| super::allocate(f, target, FixedRegs::NONE));
            ROUND_WORK.with(|c| c.get().1) - before
        };
        let before = super::allocation_stats();
        let x86 = colorings(&promoted(&src, Target::LinuxX64), Target::LinuxX64);
        let a64 = colorings(&promoted(&src, Target::LinuxAarch64), Target::LinuxAarch64);
        let after = super::allocation_stats();
        assert!(x86 > 1 && a64 == 1, "x86-64 {x86}, AArch64 {a64}");
        assert!(x86 as usize <= SCRATCH_ROUNDS + 1);
        // Other tests allocate meanwhile, so the totals grow by at least as much.
        assert!(after.allocations >= before.allocations + 2);
        assert!(after.rounds >= before.rounds + (x86 + a64) as usize);
        assert!(after.most_rounds >= x86 as usize);
        // On ARM64 the crowded loop spills on its first attempt, so the
        // density order is tried within that single scratch round.
        assert!(after.density_trials > before.density_trials);
        assert!(after.colorings > before.colorings + (x86 + a64) as usize);
        assert!(after.most_colorings >= 2);
    }

    /// Allocate every function in c4.c. Exercises the cross-block
    /// vstack threading + spill paths. We don't assert the
    /// spill_count -- only that the allocator terminates and
    /// produces a place for every value.
    #[test]
    fn allocate_c4_self_host() {
        let funcs = lift("tests/fixtures/c/c4.c");
        for f in &funcs {
            let alloc = allocate(f, Target::MacOSAarch64);
            assert_eq!(alloc.places.len(), f.insts.len());
            for (i, p) in alloc.places.iter().enumerate() {
                // Every Inst that produces a value must have a
                // non-None place, except for store-class insts
                // whose "side-output" value (the propagated acc)
                // is unread -- the allocator nulls those out so
                // the emit pass skips the dst-propagate step --
                // and a phi nothing reads, whose edge moves are
                // dropped. A value its call sets, or a local a stack argument
                // reads in place, takes none either: the call's marshaling does.
                // Nor does a value the emitters skip.
                let kind = result_kind(&f.insts[i]);
                let read_by_call = alloc.folded.call_set.contains_key(&(i as u32))
                    || alloc.folded.stack_load.contains_key(&(i as u32));
                if read_by_call {
                    assert_eq!(*p, Place::None, "inst {i} is read by its call");
                    continue;
                }
                if super::super::emit_common::is_dead_pure(f, i as ValueId, &alloc) {
                    continue;
                }
                let dead_dst = alloc.use_counts.get(i).copied().unwrap_or(0) == 0
                    && matches!(
                        f.insts[i],
                        Inst::Store { .. }
                            | Inst::StoreLocal { .. }
                            | Inst::StoreIndexed { .. }
                            | Inst::SegStore { .. }
                            | Inst::Mcpy { .. }
                            | Inst::AtomicRmw { .. }
                            | Inst::AtomicCas { .. }
                            | Inst::AtomicCas16 { .. }
                            | Inst::Phi { .. }
                    );
                match kind {
                    ResultKind::Pred | ResultKind::None => assert_eq!(*p, Place::None),
                    ResultKind::Int | ResultKind::Fp => {
                        if dead_dst {
                            continue;
                        }
                        assert!(
                            !matches!(p, Place::None),
                            "inst {i} produced a value but got Place::None"
                        );
                    }
                }
            }
        }
    }

    /// Mach-O / AArch64 reaches a thread-local through a TLV
    /// descriptor whose bootstrap routine is invoked via `blr x16`
    /// inside `emit_tls_addr`. The bootstrap clobbers every
    /// AAPCS64 caller-saved register, so any SSA value live across
    /// an `Inst::TlsAddr` must be flagged must-be-callee on that
    /// target. Linux's `mrs TPIDR_EL0` and Windows' `[x18, 0x58]`
    /// lookup don't leave the instruction stream, so the flag
    /// stays off.
    #[test]
    fn compute_calls_after_def_flags_tls_addr_on_macos_aarch64() {
        use crate::c5::codegen::ssa::build::SsaBuilder;
        use crate::c5::ir::StoreKind;

        let mut b = SsaBuilder::new(0, 0, false);
        let v_imm = b.imm(42);
        let v_tls = b.tls_addr(0);
        b.store(v_tls, v_imm, StoreKind::I32);
        b.return_(v_imm);
        let func = b.finish();

        let v_imm_idx = v_imm as usize;
        let v_tls_idx = v_tls as usize;
        assert!(v_imm_idx < v_tls_idx, "v_imm must be defined before v_tls");

        let last_use = compute_last_use(
            &func,
            &crate::c5::codegen::ssa::liveness::Liveness::compute(&func),
        );
        assert!(
            last_use[v_imm_idx] > v_tls_idx as u32,
            "v_imm's last use ({}) must cross the TlsAddr at pc {v_tls_idx}",
            last_use[v_imm_idx],
        );

        let liveness = crate::c5::codegen::ssa::liveness::Liveness::compute(&func);

        let on_macos = compute_calls_after_def(&func, &liveness, Target::MacOSAarch64);
        assert!(
            on_macos[v_imm_idx],
            "TlsAddr's hidden blr should flag a value live across it on MacOSAarch64",
        );

        let on_linux = compute_calls_after_def(&func, &liveness, Target::LinuxAarch64);
        assert!(
            !on_linux[v_imm_idx],
            "Linux AArch64 TLS reads mrs TPIDR_EL0 -- no call, no flag",
        );

        let on_win = compute_calls_after_def(&func, &liveness, Target::WindowsAarch64);
        assert!(
            !on_win[v_imm_idx],
            "Windows AArch64 TLS walks the TEB -- no call, no flag",
        );

        let on_linux_x64 = compute_calls_after_def(&func, &liveness, Target::LinuxX64);
        assert!(
            !on_linux_x64[v_imm_idx],
            "Linux x86_64 TLS reads fs:[0] -- no call, no flag",
        );

        let on_win_x64 = compute_calls_after_def(&func, &liveness, Target::WindowsX64);
        assert!(
            !on_win_x64[v_imm_idx],
            "Windows x86_64 TLS walks the TEB -- no call, no flag",
        );
    }

    /// A value whose definition has a higher instruction index than a
    /// call it is live across -- the call is laid out at a lower pc in a
    /// successor block that the value is live into. The earlier
    /// `def < call_pc < last_use` interval could not see such a call: it
    /// only searched for the first call pc above the definition, so a
    /// call below the definition pc (but inside the value's CFG live
    /// range) was missed and the value was left in a caller-saved
    /// register the call clobbered. `compute_calls_after_def` must use
    /// the CFG live range, where the value is live across the call
    /// regardless of pc order. This is the block-layout shape a
    /// computed-dispatch loop hits: a promoted value defined in a
    /// late-laid-out block, live into an earlier-laid-out block that
    /// makes a call.
    #[test]
    fn calls_after_def_flags_value_across_call_at_lower_pc() {
        use crate::c5::codegen::ssa::build::SsaBuilder;

        let mut b = SsaBuilder::new(0, 0, false);
        let mid = b.new_block();
        let body = b.new_block();
        let exit = b.new_block();
        // entry: jmp mid. CFG order is entry -> mid -> body -> exit.
        b.jmp(mid);
        // body is switched to first, so its instructions take the lower
        // pc range: it just makes a call and falls to exit. v is live
        // across that call (defined in mid, used in exit), but the call
        // pc is below v's definition pc.
        b.switch_to(body);
        let _ = b.call(
            0,
            alloc::vec::Vec::new(),
            0,
            false,
            crate::c5::ir::FpMask::EMPTY,
            crate::c5::codegen::CallConv::Target,
        );
        b.jmp(exit);
        // mid: v = 7; jmp body. Laid out after body, so def(v) pc is
        // above the call pc.
        b.switch_to(mid);
        let v = b.imm(7);
        b.jmp(body);
        // exit: return v -- keeps v live through body across the call.
        b.switch_to(exit);
        b.return_(v);
        let func = b.finish();

        let v_idx = v as usize;
        let call_pc = func
            .insts
            .iter()
            .position(|i| matches!(i, Inst::Call { .. }))
            .expect("a call") as u32;
        assert!(
            (v_idx as u32) > call_pc,
            "test shape requires v's def pc ({v_idx}) above the call pc ({call_pc})",
        );

        let liveness = crate::c5::codegen::ssa::liveness::Liveness::compute(&func);
        let flags = compute_calls_after_def(&func, &liveness, Target::LinuxX64);
        assert!(
            flags[v_idx],
            "a value live across a call laid out at a lower pc must be flagged must-be-callee",
        );
    }

    /// For commutative Binops (Add, Mul, And, Or, Xor) the in-loop
    /// coalesce hint targets rhs when lhs lives past pc and rhs dies
    /// at pc. The x86_64 emit's `rhs_aliases_rd && commutative` fast
    /// path then folds the staging mov to `OP rd, lhs` directly.
    #[test]
    fn binop_rhs_coalesce_fires_when_lhs_outlives_rhs() {
        use crate::c5::codegen::ssa::build::SsaBuilder;
        use crate::c5::ir::StoreKind;

        // v_lhs lives past the binop (consumed by the Store addr and
        // also returned). v_rhs dies at the binop. The binop is Add
        // (commutative). Return v_lhs (not v_sum) so the return hint
        // does not steal the binop's slot.
        let mut b = SsaBuilder::new(0, 0, false);
        let v_lhs = b.imm(7);
        let v_rhs = b.imm(11);
        let v_sum = b.binop(super::super::super::ir::BinOp::Add, v_lhs, v_rhs);
        b.store(v_lhs, v_sum, StoreKind::I64);
        b.return_(v_lhs);
        let func = b.finish();

        let alloc = allocate(&func, Target::LinuxX64);
        let rhs_place = alloc.places[v_rhs as usize];
        let sum_place = alloc.places[v_sum as usize];
        assert_eq!(
            sum_place, rhs_place,
            "v_sum should reuse v_rhs's freed register",
        );
    }

    /// `Inst::Load { addr }` reads `addr` and writes the result into
    /// the same bank. When `addr` dies at the load, the dst hint
    /// targets its register so the x86_64 `mov rd, [rd]` and aarch64
    /// `ldr rd, [rd]` shapes self-elide the staging mov. The stored
    /// address and the returned value are distinct constants used once
    /// each, so no value outweighs the load-addr coalesce pair in the
    /// loop-depth-weighted coloring order and the coalesce fires.
    #[test]
    fn load_addr_coalesce_fires_when_addr_dies_at_load() {
        use crate::c5::codegen::ssa::build::SsaBuilder;
        use crate::c5::ir::LoadKind;
        use crate::c5::ir::StoreKind;

        let mut b = SsaBuilder::new(0, 0, false);
        let v_addr = b.imm(0x1000);
        let v_load = b.load(v_addr, LoadKind::I64);
        let v_dst = b.imm(0);
        b.store(v_dst, v_load, StoreKind::I64);
        let v_ret = b.imm(5);
        b.return_(v_ret);
        let func = b.finish();

        // x86_64 `mov rd, [rd]` and aarch64 `ldr rd, [rd]` both read
        // the addr operand before writing the result, so the coalesce
        // arm fires identically across targets.
        for target in [
            Target::MacOSAarch64,
            Target::LinuxAarch64,
            Target::WindowsAarch64,
            Target::LinuxX64,
            Target::WindowsX64,
        ] {
            let alloc = allocate(&func, target);
            let addr_place = alloc.places[v_addr as usize];
            let load_place = alloc.places[v_load as usize];
            assert_eq!(
                load_place, addr_place,
                "v_load should reuse v_addr's freed register on {target:?}",
            );
        }
    }

    /// An allocation computes what only emission reads when it is prepared
    /// for emission, and once: a trial that LICM or range splitting weighs
    /// and drops never does.
    #[test]
    fn the_emit_only_analyses_wait_for_emission() {
        use crate::c5::codegen::ssa::build::SsaBuilder;
        let mut b = SsaBuilder::new(0, 0, false);
        let k = b.imm(7);
        b.return_(k);
        let func = b.finish();
        for target in [Target::LinuxX64, Target::LinuxAarch64] {
            let alloc = allocate(&func, target);
            assert!(alloc.emit_only.get().is_none(), "{target:?}");
            alloc.prepare_emit(&func, target);
            let first = alloc.emit_only.get().map(|e| e as *const EmitOnly);
            alloc.prepare_emit(&func, target);
            assert!(first.is_some(), "{target:?}");
            assert_eq!(alloc.emit_only.get().map(|e| e as *const EmitOnly), first);
        }
    }

    /// `Inst::Mcpy { dst, src, size }` yields its `dst` pointer. Unread,
    /// the value takes no place and the emit propagates nothing; read,
    /// and with `dst` dying at the copy, it reuses `dst`'s register so
    /// the final `mov result, dst` self-elides. Both hold on every
    /// target: each Mcpy emit reads the dst-pointer operand once and
    /// never overwrites it.
    #[test]
    fn mcpy_dst_coalesce_fires_when_dst_dies_at_mcpy() {
        super::with_default_registers(|| {
            use crate::c5::codegen::ssa::build::SsaBuilder;

            let targets = [
                Target::MacOSAarch64,
                Target::LinuxAarch64,
                Target::WindowsAarch64,
                Target::LinuxX64,
                Target::WindowsX64,
            ];
            let mut b = SsaBuilder::new(0, 0, false);
            let v_dst = b.imm(0x2000);
            let v_src = b.imm(0x3000);
            let v_copy = b.mcpy(v_dst, v_src, 8, 8);
            let v_zero = b.imm(0);
            b.return_(v_zero);
            let unread = b.finish();
            for target in targets {
                let alloc = allocate(&unread, target);
                assert_eq!(
                    alloc.places[v_copy as usize],
                    Place::None,
                    "an unread Mcpy result takes no place on {target:?}",
                );
            }

            let mut b = SsaBuilder::new(0, 0, false);
            let v_dst = b.imm(0x2000);
            let v_src = b.imm(0x3000);
            let v_copy = b.mcpy(v_dst, v_src, 8, 8);
            b.return_(v_copy);
            let read = b.finish();
            for target in targets {
                let alloc = allocate(&read, target);
                assert_eq!(
                    alloc.places[v_copy as usize], alloc.places[v_dst as usize],
                    "Mcpy result should reuse v_dst's freed register on {target:?}",
                );
            }
        })
    }

    /// A loop header `phi(v_init, v_back)` with `v_back` defined in the
    /// loop body shares a single physical register with the phi result.
    /// Without this coalesce, the passthrough block between v_back's
    /// def and the loop header phi (the for-loop step or any
    /// terminator-only block) is free to clobber `v_back`'s register
    /// for unrelated values, and the predecessor-exit move at the back
    /// edge reads the wrong value.
    #[test]
    fn phi_back_edge_source_coalesces_with_phi_result() {
        use crate::c5::ir::{Block, FunctionSsa};
        // CFG:
        //   b0 -> b1
        //   b1: phi(b0:v_zero, b2:v_step); Bz exit b2
        //   b2: v_step = v_phi + 1; Jmp b1
        //   b3 (exit): Return v_phi
        let insts = alloc::vec![
            // block 0: v0 = Imm(0)
            Inst::Imm(0),
            // block 1: v1 = Phi { incoming=[b0:v0, b2:v3] }
            Inst::Phi {
                incoming: alloc::vec![(0, 0), (2, 3)],
                kind: LoadKind::I64,
            },
            // block 2: v2 = Imm(1); v3 = v1 + v2
            Inst::Imm(1),
            Inst::Binop {
                op: BinOp::Add,
                lhs: 1,
                rhs: 2,
            },
            // block 3 (exit): no inst; Return v1
        ];
        let blocks = alloc::vec![
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..1,
                terminator: Terminator::Jmp(1),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 1..2,
                terminator: Terminator::Bz {
                    cond: 1,
                    target: 3,
                    fall_through: 2,
                },
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 2..4,
                terminator: Terminator::Jmp(1),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 4..4,
                terminator: Terminator::Return(Some(1)),
            },
        ];
        let func = FunctionSsa {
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
            ssp: crate::c5::ir::SspFacts::default(),
            n_params: 0,
            is_variadic: false,
            is_inline: false,
            is_always_inline: false,
            is_noinline: false,
            is_naked: false,
            is_noreturn: false,
            conv: crate::c5::codegen::CallConv::Target,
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
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); insts.len()],
            f32_values: alloc::vec![false; insts.len()].into(),
            cmp32: Vec::new().into(),
            div32: Vec::new().into(),
            low_word_tests: Vec::new(),
            param_fp_mask: crate::c5::ir::FpMask::EMPTY,
            param_widths: crate::c5::ir::ArgWidths::default(),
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
            fenv_access: false,
            ret_low_word: false,
            insts: insts.into(),
            blocks: blocks.into(),
            extern_call_refs: Vec::new(),
            extern_imm_code_refs: Vec::new(),
            extern_imm_data_refs: Vec::new(),
            extern_tls_refs: Vec::new(),
        };
        for target in [
            Target::MacOSAarch64,
            Target::LinuxAarch64,
            Target::WindowsAarch64,
            Target::LinuxX64,
            Target::WindowsX64,
        ] {
            let alloc = allocate(&func, target);
            let phi_place = alloc.places[1];
            let step_place = alloc.places[3];
            assert_eq!(
                phi_place, step_place,
                "phi result (v1) and its back-edge source (v3) must coalesce on {target:?}",
            );
        }
    }

    /// When the spill path picks a victim that belongs to a phi
    /// class with more than one member, it must mark the class root
    /// as `Place::Spill` so the realign post-pass propagates the
    /// spill to every member. Without that propagation, realign
    /// walks the spilled value back to the (unchanged) root and
    /// copies the root's stale `IntReg` over the spill, leaving the
    /// new owner's class and the victim's class both claiming the
    /// same physical register.
    ///
    /// Post-condition: across the whole function, no two distinct
    /// non-singleton class roots share an `IntReg` or `FpReg`.
    /// Singleton classes naturally reuse registers across
    /// non-overlapping live ranges, so the check filters them out.
    /// c4.c is large enough to drive the AArch64 + SysV callee-
    /// saved budget into the spill path with phi classes.
    #[test]
    fn distinct_phi_class_roots_never_share_a_register() {
        let funcs = lift("tests/fixtures/c/c4.c");
        for target in [
            Target::MacOSAarch64,
            Target::LinuxAarch64,
            Target::WindowsAarch64,
            Target::LinuxX64,
            Target::WindowsX64,
        ] {
            for f in &funcs {
                let alloc = allocate(f, target);
                let live = crate::c5::codegen::ssa::liveness::Liveness::compute(f);
                let ids: Vec<ValueId> = (0..f.insts.len() as ValueId).collect();
                let mut classes = crate::c5::codegen::ssa::phi_class::PhiClasses::build(
                    f,
                    &live.interference(f, &ids),
                );
                let mut non_singleton_root = alloc::vec![false; f.insts.len()];
                for v in 0..f.insts.len() {
                    let root = classes.find(v as ValueId) as usize;
                    if root != v {
                        non_singleton_root[root] = true;
                    }
                }
                let mut int_owner: [Option<ValueId>; 64] = [None; 64];
                let mut fp_owner: [Option<ValueId>; 64] = [None; 64];
                for (v, &is_root) in non_singleton_root.iter().enumerate() {
                    if !is_root {
                        continue;
                    }
                    let (slot_table, reg) = match alloc.places[v] {
                        Place::IntReg(r) => (&mut int_owner, r),
                        Place::FpReg(r) => (&mut fp_owner, r),
                        _ => continue,
                    };
                    let slot = &mut slot_table[reg as usize];
                    if let Some(prev) = *slot {
                        panic!(
                            "fn at pc {} on {target:?}: non-singleton class roots \
                             v{prev} and v{v} both claim register {reg}",
                            f.ent_pc,
                        );
                    }
                    *slot = Some(v as ValueId);
                }
            }
        }
    }

    /// A phi tape holding `chain` links plus `extra` hint sources, in
    /// the shape the walker emits for a chain of loops: phi `k` names
    /// phi `k - 1` as an incoming.
    fn phi_chain(chain: usize) -> FunctionSsa {
        let mut insts: Vec<Inst> = alloc::vec![Inst::Imm(0)];
        for k in 0..chain {
            let prev = k as ValueId; // Imm at 0, then phi k - 1
            insts.push(Inst::Phi {
                incoming: alloc::vec![(0, prev), (1, (k + 1) as ValueId)],
                kind: crate::c5::ir::LoadKind::I64,
            });
        }
        let n = insts.len();
        FunctionSsa {
            inst_src: alloc::vec![crate::c5::ir::InstSrc::default(); n],
            f32_values: alloc::vec![false; n].into(),
            cmp32: Vec::new().into(),
            div32: Vec::new().into(),
            low_word_tests: Vec::new(),
            insts: insts.into(),
            blocks: alloc::vec![crate::c5::ir::Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n as u32,
                terminator: Terminator::Return(None),
            }]
            .into(),
            ..FunctionSsa::default()
        }
    }

    /// The worklist must reproduce the rescan's assignment exactly: the
    /// hint a group keeps depends on which candidate reaches it first,
    /// so any visit-order drift changes register assignments.
    #[test]
    fn phi_hints_match_the_rescan_reference() {
        for chain in [0usize, 1, 2, 5, 17, 64] {
            let func = phi_chain(chain);
            let n = func.insts.len();
            // Seed competing hints at several positions, including one
            // past the chain's head, so propagation runs both with and
            // against the sweep direction.
            for seed in [
                alloc::vec![],
                alloc::vec![(0usize, 3u8)],
                alloc::vec![(n - 1, 7u8)],
                {
                    let mut v = alloc::vec![(0usize, 3u8)];
                    if n > 2 {
                        v.push((n / 2, 5u8));
                    }
                    v.push((n - 1, 7u8));
                    v
                },
            ] {
                let mut a: Vec<Option<u8>> = alloc::vec![None; n];
                let mut b: Vec<Option<u8>> = alloc::vec![None; n];
                for &(i, r) in &seed {
                    a[i] = Some(r);
                    b[i] = Some(r);
                }
                populate_phi_hints(&func, &mut a);
                populate_phi_hints_by_rescan(&func, &mut b);
                assert_eq!(a, b, "chain={chain} seed={seed:?}");
            }
        }
    }

    /// The rescan costs the function's phi count per propagation hop, so
    /// a chain of N phis costs N^2; the worklist visits a phi only when
    /// a write reached it. Both are measured in phi visits -- the
    /// operation count the two differ in -- so the bound holds whatever
    /// the machine is doing. Seeding the far end of the chain makes
    /// propagation run against the sweep direction, the shape that costs
    /// the rescan one sweep per hop.
    #[test]
    fn phi_hint_propagation_is_not_quadratic_in_the_chain() {
        let visits = |chain: usize| -> (usize, usize) {
            let func = phi_chain(chain);
            let n = func.insts.len();
            let (mut a, mut b) = (alloc::vec![None; n], alloc::vec![None; n]);
            a[n - 1] = Some(7u8);
            b[n - 1] = Some(7u8);
            let worklist = populate_phi_hints(&func, &mut a);
            let rescan = populate_phi_hints_by_rescan(&func, &mut b);
            assert!(a.iter().all(|h| h.is_some()), "chain={chain} unpropagated");
            assert_eq!(a, b, "chain={chain} assignments differ");
            (worklist, rescan)
        };
        let (small, small_rescan) = visits(500);
        let (large, large_rescan) = visits(2000);
        assert!(
            large < small * 6,
            "4x the chain cost {large} phi visits against {small}, \
             past the 6x headroom over linear",
        );
        // The reference the worklist replaced fails the same bound at
        // the same sizes, so the bound separates the two algorithms.
        assert!(
            large_rescan >= small_rescan * 6,
            "the rescan reference no longer costs a sweep per hop \
             ({small_rescan} -> {large_rescan} visits); the bound above \
             no longer proves anything",
        );
    }

    fn func_with(insts: Vec<Inst>, blocks: Vec<super::super::super::ir::Block>) -> FunctionSsa {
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
            ssp: crate::c5::ir::SspFacts::default(),
            n_params: 0,
            is_variadic: false,
            is_inline: false,
            is_always_inline: false,
            is_noinline: false,
            is_naked: false,
            is_noreturn: false,
            conv: crate::c5::codegen::CallConv::Target,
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
            inst_src: vec![crate::c5::ir::InstSrc::default(); n],
            f32_values: vec![false; n].into(),
            cmp32: Vec::new().into(),
            div32: Vec::new().into(),
            low_word_tests: Vec::new(),
            param_fp_mask: crate::c5::ir::FpMask::EMPTY,
            param_widths: crate::c5::ir::ArgWidths::default(),
            agg_descs: Vec::new(),
            param_aggs: Vec::new(),
            param_local_slots: Vec::new(),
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
            fenv_access: false,
            ret_low_word: false,
            insts: insts.into(),
            blocks: blocks.into(),
            extern_call_refs: Vec::new(),
            extern_imm_code_refs: Vec::new(),
            extern_imm_data_refs: Vec::new(),
            extern_tls_refs: Vec::new(),
        }
    }

    /// One block holding `insts` and branching on `cond`, plus the two
    /// empty successors.
    fn branch_func(insts: Vec<Inst>, cond: ValueId) -> FunctionSsa {
        use super::super::super::ir::Block;
        let n = insts.len() as u32;
        func_with(
            insts,
            vec![
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: 0..n,
                    terminator: Terminator::Bz {
                        cond,
                        target: 1,
                        fall_through: 2,
                    },
                },
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: n..n,
                    terminator: Terminator::Return(None),
                },
                Block {
                    start_pc: 0,
                    term_src: Default::default(),
                    inst_range: n..n,
                    terminator: Terminator::Return(None),
                },
            ],
        )
    }

    fn load_i64() -> Inst {
        Inst::LoadLocal {
            disp: 0,
            off: 2,
            kind: LoadKind::I64,
            volatile: false,
        }
    }

    /// An indirect call reads its target once: the operand walk yields
    /// it, and nothing counts it again.
    #[test]
    fn indirect_call_target_is_read_once() {
        let call = Inst::CallIndirect {
            target: 0,
            callee_variadic: false,
            call: CallOperands {
                args: vec![1],
                fixed_args: 1,
                callee_variadic: false,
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
        };
        let f = branch_func(vec![load_i64(), load_i64(), call], 2);
        assert_eq!(compute_use_counts(&f)[..2], [1, 1]);
    }

    /// A phi nothing reads is dead, and so, transitively, are the pure
    /// values only it read: the phi's incoming values lose the phi's
    /// read. A cycle of phis reading only one another dies as a whole;
    /// a phi a terminator reads stays alive with its incomes counted.
    #[test]
    fn dead_phi_releases_its_incoming_values() {
        use super::super::super::ir::Block;
        // b0: v0=Imm(0); Jmp b1
        // b1: v1=Phi[b0:v0, b1:v2]; v2=Phi[b0:v0, b1:v1]  (dead cycle)
        //     v3=Phi[b0:v0, b1:v4]; v4=add v3, 1; v5=add v3, v4
        //     ; Bz v5 -> b1 else b2
        // b2: Return v3
        let insts = vec![
            Inst::Imm(0),
            Inst::Phi {
                incoming: vec![(0, 0), (1, 2)],
                kind: LoadKind::I64,
            },
            Inst::Phi {
                incoming: vec![(0, 0), (1, 1)],
                kind: LoadKind::I64,
            },
            Inst::Phi {
                incoming: vec![(0, 0), (1, 4)],
                kind: LoadKind::I64,
            },
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 3,
                rhs_imm: 1,
            },
            Inst::Binop {
                op: BinOp::Add,
                lhs: 3,
                rhs: 4,
            },
        ];
        let blocks = vec![
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..1,
                terminator: Terminator::Jmp(1),
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 1..6,
                terminator: Terminator::Bz {
                    cond: 5,
                    target: 1,
                    fall_through: 2,
                },
            },
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 6..6,
                terminator: Terminator::Return(Some(3)),
            },
        ];
        let f = func_with(insts, blocks);
        let counts = compute_use_counts(&f);
        assert_eq!(counts[1], 0, "the dead cycle's phis read nothing");
        assert_eq!(counts[2], 0, "the dead cycle's phis read nothing");
        assert_eq!(counts[0], 1, "only the live phi reads the entry value");
        assert_eq!(counts[3], 3, "v3: v4, v5 and the return");
        assert_eq!(counts[4], 2, "v4: v5 and the phi's back edge");
        assert_eq!(counts[5], 1, "v5: the branch");
    }

    fn store_of(value: ValueId) -> Inst {
        Inst::StoreLocal {
            disp: 0,
            off: -1,
            value,
            kind: StoreKind::I64,
            volatile: false,
            nsw: false,
        }
    }

    /// An immediate between the compare and the branch: on aarch64 the
    /// materialization (`movz`) leaves the flags alone and the compare
    /// fuses; on x86_64 a zero immediate lowers to a flag-writing
    /// `xor r, r` and the compare must stay materialized.
    #[test]
    fn branch_fusion_window_is_target_flag_aware() {
        let build = || {
            branch_func(
                vec![
                    load_i64(),
                    Inst::BinopI {
                        op: BinOp::Lt,
                        lhs: 0,
                        rhs_imm: 5,
                    },
                    Inst::Imm(0),
                    Inst::Copy {
                        value: 2,
                        is_fp: false,
                    },
                    store_of(3),
                ],
                1,
            )
        };
        let a64 = allocate(&build(), Target::LinuxAarch64);
        assert!(a64.selection.branch_fused[1]);
        let x64 = allocate(&build(), Target::LinuxX64);
        assert!(!x64.selection.branch_fused[1]);
    }

    /// A zero that only a store reads is written from the store's
    /// encoding on x86_64 and never materialized, so it writes no flags.
    #[test]
    fn zero_stored_as_an_immediate_leaves_the_flags_alone() {
        let func = branch_func(
            vec![
                load_i64(),
                Inst::BinopI {
                    op: BinOp::Lt,
                    lhs: 0,
                    rhs_imm: 5,
                },
                Inst::Imm(0),
                store_of(2),
            ],
            1,
        );
        let x64 = allocate(&func, Target::LinuxX64);
        assert!(x64.folded.imm_store[3] && x64.is_unread(2));
        assert!(x64.selection.branch_fused[1]);
    }

    /// One block storing `insts`' values and returning `ret`.
    fn store_func(insts: Vec<Inst>, ret: ValueId) -> FunctionSsa {
        use super::super::super::ir::Block;
        let n = insts.len() as u32;
        func_with(
            insts,
            vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n,
                terminator: Terminator::Return(Some(ret)),
            }],
        )
    }

    fn store_kind(addr: ValueId, value: ValueId, kind: StoreKind) -> Inst {
        Inst::Store {
            addr,
            disp: 0,
            value,
            kind,
            volatile: false,
            align: 0,
            pc_rel: false,
        }
    }

    /// x86-64 stores a constant from the instruction at every width: the
    /// low bytes at 1, 2 and 4, a sign-extended imm32 at 8, and a floating
    /// constant's own bits. Each `Imm` dies. AArch64 marks nothing.
    #[test]
    fn store_of_an_encodable_constant_takes_it_from_the_instruction() {
        let build = || {
            let mut f = store_func(
                vec![
                    load_i64(),
                    Inst::Imm(0x1_0000),
                    store_kind(0, 1, StoreKind::I8),
                    Inst::Imm(-1),
                    store_kind(0, 3, StoreKind::I16),
                    Inst::Imm(0x8000_0001),
                    store_kind(0, 5, StoreKind::I32),
                    Inst::Imm(i64::from(i32::MIN)),
                    store_kind(0, 7, StoreKind::I64),
                    Inst::Imm(0x3fc0_0000),
                    store_kind(0, 9, StoreKind::F32),
                    Inst::Imm(0),
                    store_kind(0, 11, StoreKind::F64),
                    Inst::Imm(9),
                    Inst::StoreLocal {
                        disp: 0,
                        off: -1,
                        value: 13,
                        kind: StoreKind::I32,
                        volatile: true,
                        nsw: false,
                    },
                    store_kind(0, 13, StoreKind::I64),
                ],
                NO_VALUE,
            );
            f.f32_values[9] = true;
            f
        };
        let x64 = allocate(&build(), Target::LinuxX64);
        for (store, imm) in [(2, 1), (4, 3), (6, 5), (8, 7), (10, 9), (12, 11), (14, 13)] {
            assert!(x64.folded.imm_store[store], "store v{store}");
            assert!(x64.is_unread(imm), "v{imm}");
            assert_eq!(
                x64.places[imm as usize],
                Place::None,
                "v{imm} holds a place"
            );
        }
        assert!(x64.folded.imm_store[15]);
        // AArch64 has no store immediate, but reads zero out of xzr / wzr,
        // so the F64 store of `Imm(0)` is the one store it marks.
        let a64 = allocate(&build(), Target::LinuxAarch64);
        let marked: alloc::vec::Vec<usize> = a64
            .folded
            .imm_store
            .iter()
            .enumerate()
            .filter(|&(_, &m)| m)
            .map(|(i, _)| i)
            .collect();
        assert_eq!(marked, [12]);
        assert!(a64.is_unread(11));
        assert_eq!(a64.places[11], Place::None);
        assert_eq!(a64.use_counts[13], 2);
    }

    /// The constant stays in a register when a store cannot encode it (a
    /// quadword beyond imm32, a floating store that converts it, an x87 or
    /// vector store), when it has another reader (the return value, the
    /// store's address), and when the store's own value is read.
    #[test]
    fn store_keeps_a_register_where_the_constant_cannot_be_encoded() {
        let mut f = store_func(
            vec![
                load_i64(),
                Inst::Imm(0x8000_0000),
                store_kind(0, 1, StoreKind::I64),
                Inst::Imm(-0x8000_0001),
                store_kind(0, 3, StoreKind::I64),
                Inst::Imm(0x3ff0_0000_0000_0000),
                store_kind(0, 5, StoreKind::F64),
                Inst::Imm(0x3f80_0000),
                store_kind(0, 7, StoreKind::F64),
                Inst::Imm(0),
                store_kind(0, 9, StoreKind::F32),
                Inst::Imm(0),
                store_kind(0, 11, StoreKind::F80),
                Inst::Imm(5),
                store_kind(0, 13, StoreKind::I32),
                Inst::Imm(64),
                store_kind(15, 15, StoreKind::I64),
                Inst::Imm(7),
                store_kind(0, 17, StoreKind::I32),
                store_kind(0, 18, StoreKind::I64),
            ],
            13,
        );
        f.f32_values[7] = true;
        let x64 = allocate(&f, Target::LinuxX64);
        for store in [2, 4, 6, 8, 10, 12, 14, 16, 18, 19] {
            assert!(!x64.folded.imm_store[store], "store v{store}");
        }
        for imm in [1, 3, 5, 7, 9, 11, 13, 15, 17] {
            assert!(!x64.is_unread(imm), "v{imm}");
        }
        // The same on AArch64, where only zero has a register-free form:
        // the F32 store of `Imm(0)` is not f32-marked and the F80 store has
        // no single-register form at all.
        let a64 = allocate(&f, Target::LinuxAarch64);
        for store in [2, 4, 6, 8, 10, 12, 14, 16, 18, 19] {
            assert!(!a64.folded.imm_store[store], "store v{store}");
        }
    }

    fn color_nodes(
        g: &Interference,
        cons: &[Option<NodeConstraints>],
        weights: &[u64],
        apart: &[Vec<ValueId>],
    ) -> Vec<Place> {
        let node_of: Vec<ValueId> = (0..cons.len() as ValueId).collect();
        let banks = tiny_banks();
        color_once(
            g,
            &node_of,
            cons,
            &banks,
            usize::MAX,
            usize::MAX,
            false,
            weights,
            apart,
            None,
        )
        .places
    }

    /// A node without a usable hint takes a free caller-saved register
    /// apart from its keep-apart neighbors: the register of one already
    /// colored, the hint of one not yet colored.
    #[test]
    fn keep_apart_steers_a_node_off_its_neighbor() {
        let g = Interference::from_edges(2, &[]);
        let cons = [int_node(false, None), int_node(false, Some(0))];
        let apart = vec![vec![1], vec![0]];
        let (r0, r1) = (Place::IntReg(0), Place::IntReg(1));
        assert_eq!(color_nodes(&g, &cons, &[], &[]), [r0, r0]);
        assert_eq!(color_nodes(&g, &cons, &[], &apart), [r1, r0]);
        assert_eq!(color_nodes(&g, &cons, &[1, 5], &apart), [r1, r0]);
    }

    /// The preference never displaces a node's own hint and never moves a
    /// must-callee node; with no other caller-saved register free, the
    /// avoided one is taken before a callee-saved one.
    #[test]
    fn keep_apart_yields_to_the_hint_and_to_the_bank() {
        let (r0, r1) = (Place::IntReg(0), Place::IntReg(1));
        let none = Interference::from_edges(2, &[]);
        let apart = vec![vec![1], vec![0]];
        let hinted = [int_node(false, Some(0)), int_node(false, Some(0))];
        assert_eq!(color_nodes(&none, &hinted, &[1, 5], &apart), [r0, r0]);
        let callee = [int_node(true, None), int_node(true, None)];
        let r20 = Place::IntReg(20);
        assert_eq!(color_nodes(&none, &callee, &[], &apart), [r20, r20]);
        // Node 2 interferes with node 0 (r0) and keeps apart from node 1 (r1).
        let g = Interference::from_edges(3, &[(0, 1), (0, 2)]);
        let free = [
            int_node(false, None),
            int_node(false, None),
            int_node(false, None),
        ];
        let apart = vec![vec![], vec![2], vec![1]];
        assert_eq!(color_nodes(&g, &free, &[], &apart), [r0, r1, r1]);
    }

    /// With no other caller-saved register free, a node avoiding a register
    /// takes it rather than a callee-saved one, unless an instruction in a
    /// loop writes it while the node is live: its save and restore would
    /// run at every iteration, a callee-saved register's once per call.
    #[test]
    fn a_register_a_loop_writes_yields_to_a_callee_saved_one() {
        // Node 0 holds r1 and interferes with node 1, which avoids r0.
        let g = Interference::from_edges(2, &[(0, 1)]);
        let avoiding = |looped: bool| {
            let mut node = int_node(false, Some(0));
            if let Some(c) = node.as_mut() {
                c.avoid = 1;
                c.loop_avoid = if looped { 1 } else { 0 };
            }
            color_nodes(&g, &[int_node(false, Some(1)), node], &[], &[])[1]
        };
        assert_eq!(avoiding(false), Place::IntReg(0));
        assert_eq!(avoiding(true), Place::IntReg(20));
    }

    /// A node's own avoid set outranks its hint: the hint is taken only
    /// when no other caller-saved register is free.
    #[test]
    fn avoid_set_outranks_the_hint() {
        let mut node = int_node(false, Some(0));
        if let Some(c) = node.as_mut() {
            c.avoid = 1;
        }
        let alone = Interference::from_edges(1, &[]);
        assert_eq!(color_nodes(&alone, &[node], &[], &[]), [Place::IntReg(1)]);
        // Node 0 holds r1 and interferes with node 1.
        let g = Interference::from_edges(2, &[(0, 1)]);
        let cons = [int_node(false, Some(1)), node];
        assert_eq!(
            color_nodes(&g, &cons, &[], &[]),
            [Place::IntReg(1), Place::IntReg(0)]
        );
    }

    /// On x86-64 a rotate's count takes rcx, its result and a value live
    /// across it keep out, and no save is recorded; a shift (SHLX) records
    /// no implicit write and leaves the count wherever it is. A difference
    /// keeps its result apart from its subtrahend. AArch64 records nothing.
    #[test]
    fn variable_shift_leaves_rcx_to_the_rotate() {
        let local = |off| Inst::LoadLocal {
            disp: 0,
            off,
            kind: LoadKind::I64,
            volatile: false,
        };
        let build = |op| {
            store_func(
                vec![
                    local(2),
                    local(3),
                    local(4),
                    Inst::Binop { op, lhs: 0, rhs: 1 },
                    Inst::Binop {
                        op: BinOp::Sub,
                        lhs: 2,
                        rhs: 3,
                    },
                ],
                4,
            )
        };
        let full = |target, op| {
            with_pool_size_override(usize::MAX, usize::MAX, || allocate(&build(op), target))
        };
        let x64 = full(Target::LinuxX64, BinOp::Ror);
        let rcx = Place::IntReg(X86_RCX);
        assert_eq!(x64.places[1], rcx);
        for v in [0, 2, 3] {
            assert_ne!(x64.places[v], rcx, "v{v}");
        }
        assert_ne!(x64.places[4], x64.places[3]);
        assert!(!x64.holds_live_across(3, X86_RCX));
        // A shift writes nothing besides its result: the count rides
        // whatever register holds it and rcx stays unrecorded.
        let shl = full(Target::LinuxX64, BinOp::Shl);
        assert!(shl.implicit_live.iter().all(|&m| m == 0));
        let a64 = full(Target::LinuxAarch64, BinOp::Shl);
        assert!(a64.implicit_live.iter().all(|&m| m == 0));
    }

    /// With two caller-saved registers a value live across a rotate ends
    /// in rcx, and the allocation records it for the emitter's save.
    #[test]
    fn rcx_held_across_a_rotate_is_recorded() {
        let local = |off| Inst::LoadLocal {
            disp: 0,
            off,
            kind: LoadKind::I64,
            volatile: false,
        };
        let add = |lhs, rhs| Inst::Binop {
            op: BinOp::Add,
            lhs,
            rhs,
        };
        let func = store_func(
            vec![
                local(2),
                local(3),
                local(4),
                local(5),
                Inst::Binop {
                    op: BinOp::Ror,
                    lhs: 0,
                    rhs: 3,
                },
                add(4, 1),
                add(5, 2),
            ],
            6,
        );
        let x64 = with_pool_size_override(2, usize::MAX, || allocate(&func, Target::LinuxX64));
        assert_eq!(x64.places[1], Place::IntReg(X86_RCX));
        assert!(x64.holds_live_across(4, X86_RCX));
    }

    fn local_i64(off: i64) -> Inst {
        Inst::LoadLocal {
            disp: 0,
            off,
            kind: LoadKind::I64,
            volatile: false,
        }
    }

    /// `(v0 op v1) + v2`, returned: `v2` is live across the operation.
    fn rdx_rax_func(op: BinOp) -> FunctionSsa {
        store_func(
            vec![
                local_i64(2),
                local_i64(3),
                local_i64(4),
                Inst::Binop { op, lhs: 0, rhs: 1 },
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: 3,
                    rhs: 2,
                },
            ],
            4,
        )
    }

    /// A value read after a call only by an instruction no emitter lowers
    /// (a sum nothing reads) does not cross the call: unread itself, it
    /// takes no place, and the function saves nothing.
    #[test]
    fn a_read_by_a_skipped_instruction_crosses_no_call() {
        let func = store_func(
            vec![
                local_i64(2),
                Inst::Call {
                    target_pc: 0,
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
                        ret_agg: None,
                        ret_slot_local: 0,
                        parts: Vec::new(),
                    }
                    .into(),
                },
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: 0,
                    rhs: 1,
                },
            ],
            1,
        );
        for target in [Target::LinuxX64, Target::LinuxAarch64] {
            let a = with_pool_size_override(usize::MAX, usize::MAX, || allocate(&func, target));
            assert_eq!(a.places[0], Place::None, "{target:?}");
            assert!(a.gpr_used.is_empty(), "{target:?}: {:?}", a.gpr_used);
            assert_eq!(a.last_use[0], 0, "{target:?}: no emitted read");
        }
        let live = super::super::liveness::Liveness::compute(&func);
        let node_of: Vec<ValueId> = (0..3).collect();
        assert_eq!(compute_spill_weights(&func, &node_of, &live)[0], 0);
    }

    /// On x86-64 a division takes its dividend in rax and leaves its
    /// quotient there, its remainder or high product in rdx; the divisor
    /// and a value live across it keep out of rdx:rax, and no save is
    /// recorded. AArch64 records nothing.
    #[test]
    fn division_leaves_rdx_rax_to_its_operation() {
        let (rax, rdx) = (Place::IntReg(X86_RAX), Place::IntReg(X86_RDX));
        for (op, result) in [
            (BinOp::Div, rax),
            (BinOp::Divu, rax),
            (BinOp::Mod, rdx),
            (BinOp::Modu, rdx),
            (BinOp::Mulh, rdx),
            (BinOp::Mulhu, rdx),
        ] {
            let x64 = with_pool_size_override(usize::MAX, usize::MAX, || {
                allocate(&rdx_rax_func(op), Target::LinuxX64)
            });
            assert_eq!((x64.places[0], x64.places[3]), (rax, result), "{op:?}");
            for v in [1, 2] {
                assert!(![rax, rdx].contains(&x64.places[v]), "{op:?} v{v}");
            }
            assert!(!x64.holds_live_across(3, X86_RAX) && !x64.holds_live_across(3, X86_RDX));
            let a64 = allocate(&rdx_rax_func(op), Target::LinuxAarch64);
            assert!(a64.implicit_live.iter().all(|&m| m == 0));
        }
    }

    /// A remainder that feeds a loop phi stays in rdx when the phi's own
    /// register is busy at the division: the phi's hint cannot be taken
    /// there, and any other register costs a move after the `idiv`.
    #[test]
    fn a_remainder_feeding_a_phi_stays_in_rdx() {
        let f = promoted(
            "long f(long a, long b) { while (b) { long t = a % b; a = b; b = t; } return a; }\n",
            Target::LinuxX64,
        );
        let rem = (0..f.insts.len())
            .find(|&v| matches!(f.insts[v], Inst::Binop { op: BinOp::Mod, .. }))
            .expect("a remainder");
        let x64 = super::with_default_registers(|| allocate(&f, Target::LinuxX64));
        assert_eq!(x64.places[rem], Place::IntReg(X86_RDX));
    }

    /// Over the caller-saved rax, rcx and rdx, three values live across a
    /// division -- its divisor among them -- leave one in rdx:rax, and the
    /// record names exactly the registers such values hold.
    #[test]
    fn value_held_in_rdx_rax_across_a_division_is_recorded() {
        let add = |lhs, rhs| Inst::Binop {
            op: BinOp::Add,
            lhs,
            rhs,
        };
        let func = store_func(
            vec![
                local_i64(2),
                local_i64(3),
                local_i64(4),
                local_i64(5),
                Inst::Binop {
                    op: BinOp::Div,
                    lhs: 0,
                    rhs: 1,
                },
                add(4, 1),
                add(5, 2),
                add(6, 3),
            ],
            7,
        );
        let x64 = with_pool_size_override(3, usize::MAX, || allocate(&func, Target::LinuxX64));
        let held = |r: u8| [1, 2, 3].iter().any(|&u| x64.places[u] == Place::IntReg(r));
        assert!(held(X86_RAX) || held(X86_RDX), "{:?}", x64.places);
        for r in [X86_RAX, X86_RDX] {
            assert_eq!(x64.holds_live_across(4, r), held(r), "{:?}", x64.places);
        }
    }

    /// A copy's record names the registers of the values live after it on
    /// either target -- the destination read again, two values read past
    /// the copy -- and not the source's, which the copy may take as a
    /// temporary.
    #[test]
    fn registers_held_across_a_copy_are_recorded() {
        let add = |lhs, rhs| Inst::Binop {
            op: BinOp::Add,
            lhs,
            rhs,
        };
        let func = store_func(
            vec![
                local_i64(2),
                local_i64(3),
                local_i64(4),
                local_i64(5),
                Inst::Mcpy {
                    dst: 0,
                    src: 1,
                    size: 16,
                    align: 8,
                },
                add(2, 3),
                add(5, 0),
            ],
            6,
        );
        for target in [Target::LinuxX64, Target::LinuxAarch64] {
            let a = with_pool_size_override(usize::MAX, usize::MAX, || allocate(&func, target));
            let reg_of = |v: usize| match a.places[v] {
                Place::IntReg(r) => r,
                p => panic!("{target:?}: v{v} {p:?}"),
            };
            for v in [0, 2, 3] {
                assert!(a.holds_live_across(4, reg_of(v)), "{target:?}: v{v}");
            }
            assert!(!a.holds_live_across(4, reg_of(1)), "{target:?}: the source");
            assert_eq!(
                a.implicit_live[4].count_ones(),
                3,
                "{target:?}: {:?}",
                a.places
            );
        }
    }

    /// A `RetPart` names the `slot`-th result register of its bank, and a
    /// value defined between the call and the part stays off that
    /// register while one defined ahead of the call does not.
    #[test]
    fn a_result_register_stays_free_until_its_part() {
        for (target, ints, fps) in [
            (Target::LinuxAarch64, [0u8, 1], [0u8, 1]),
            (Target::LinuxX64, [X86_RAX, X86_RDX], [0, 1]),
        ] {
            let part = |slot, kind| Inst::RetPart { slot, kind };
            assert_eq!(
                ret_part_reg(target, &part(1, LoadKind::I64)),
                Some((false, ints[1]))
            );
            assert_eq!(
                ret_part_reg(target, &part(1, LoadKind::F64)),
                Some((true, fps[1]))
            );
            let call = Inst::Call {
                target_pc: 0,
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
                    ret_agg: None,
                    ret_slot_local: 0,
                    parts: Vec::new(),
                }
                .into(),
            };
            let func = store_func(
                vec![
                    local_i64(2),
                    call,
                    Inst::Imm(9),
                    part(0, LoadKind::I64),
                    part(1, LoadKind::I64),
                    Inst::Binop {
                        op: BinOp::Add,
                        lhs: 3,
                        rhs: 4,
                    },
                    Inst::Binop {
                        op: BinOp::Add,
                        lhs: 5,
                        rhs: 2,
                    },
                    Inst::Binop {
                        op: BinOp::Add,
                        lhs: 6,
                        rhs: 0,
                    },
                ],
                7,
            );
            let is_fp = vec![false; func.insts.len()];
            let forbid = compute_param_incoming_forbid(&func, target, &is_fp);
            let both = (1u64 << ints[0]) | (1u64 << ints[1]);
            assert_eq!(forbid[2] & both, both, "{target:?}: the constant between");
            assert_eq!(
                forbid[3] & (1u64 << ints[1]),
                1u64 << ints[1],
                "{target:?}: part 0"
            );
            assert_eq!(forbid[0] & both, 0, "{target:?}: a value ahead of the call");
            let a = with_pool_size_override(usize::MAX, usize::MAX, || allocate(&func, target));
            assert_eq!(
                a.places[3],
                Place::IntReg(ints[0]),
                "{target:?}: {:?}",
                a.places
            );
            assert_eq!(
                a.places[4],
                Place::IntReg(ints[1]),
                "{target:?}: {:?}",
                a.places
            );
        }
    }

    /// The parts of a call's result live across a second call and take
    /// callee-saved registers, which leaves the result registers to the
    /// values saved around the first call: none is saved in one, which its
    /// restore would overwrite before the part is read.
    #[test]
    fn a_value_saved_around_a_call_stays_off_its_result_registers() {
        let bin = |op, lhs, rhs| Inst::Binop { op, lhs, rhs };
        let call = Inst::Call {
            target_pc: 0,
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
                ret_agg: None,
                ret_slot_local: 0,
                parts: Vec::new(),
            }
            .into(),
        };
        let part = |slot| Inst::RetPart {
            slot,
            kind: LoadKind::I64,
        };
        // Stores rank a value: the more it has, the dearer its spill.
        let stores = |insts: &mut Vec<Inst>, values: &[ValueId], n: i64| {
            for off in 4..4 + n {
                for &value in values {
                    insts.push(Inst::StoreLocal {
                        off,
                        disp: 0,
                        value,
                        kind: StoreKind::I64,
                        volatile: false,
                        nsw: false,
                    });
                }
            }
        };
        // v2 lives across the second call too, v3 and v4 across the first.
        let mut insts = vec![
            local_i64(2),
            local_i64(3),
            bin(BinOp::Sub, 0, 1),
            bin(BinOp::Xor, 0, 1),
            bin(BinOp::Add, 0, 1),
        ];
        stores(&mut insts, &[2], 12);
        stores(&mut insts, &[3], 8);
        stores(&mut insts, &[4], 4);
        let site = insts.len() as ValueId;
        insts.extend([call.clone(), part(0), part(1), bin(BinOp::Add, 3, 4), call]);
        stores(&mut insts, &[site + 1, site + 2], 16);
        let sum = insts.len() as ValueId;
        insts.extend([
            bin(BinOp::Add, site + 1, site + 2),
            bin(BinOp::Add, sum, site + 3),
            bin(BinOp::Add, sum + 1, 2),
        ]);
        let func = store_func(insts, sum + 2);
        let mut saved = 0;
        for (target, results) in [
            (Target::LinuxAarch64, [0u8, 1]),
            (Target::LinuxX64, [X86_RAX, X86_RDX]),
        ] {
            for cap in 1..5 {
                let a = with_pool_size_override(cap, usize::MAX, || allocate(&func, target));
                for (_, saves) in a.call_saves.iter().filter(|(at, _)| *at == site) {
                    saved += saves.len();
                    for s in saves {
                        assert!(
                            !results.contains(&s.reg),
                            "{target:?} {cap}: {:?} {:?}",
                            a.places,
                            a.call_saves
                        );
                    }
                }
            }
        }
        assert!(saved > 0);
    }

    /// A call-save slot holds its value only around one call, so values
    /// saved at no common call share it, and the reservation grows by what
    /// the calls need at once.
    #[test]
    fn values_saved_at_no_common_call_share_a_slot() {
        let cons = |wide| {
            Some(NodeConstraints {
                is_fp: false,
                must_callee: true,
                call_forbid: 0,
                save_cost: 0,
                spill_cost: 0,
                level_cost: 0,
                hint: None,
                forbid: 0,
                avoid: 0,
                loop_avoid: 0,
                wide,
                follow: [None; 4],
            })
        };
        // v0 lives across the call at v3, v1 across the one at v4, v2 across
        // both.
        let crossings: Vec<(ValueId, Vec<ValueId>)> = vec![(3, vec![0, 2]), (4, vec![1, 2])];
        let node_of: Vec<ValueId> = (0..5).collect();
        let saved = [true, true, true, false, false];
        let places = [9, 10, 11]
            .map(Place::IntReg)
            .into_iter()
            .chain([Place::None; 2])
            .collect::<Vec<_>>();
        for (wide, grown) in [(VecWidth::Scalar, 2), (VecWidth::V128, 3)] {
            let node_cons = [
                cons(VecWidth::Scalar),
                cons(VecWidth::Scalar),
                cons(wide),
                None,
                None,
            ];
            let mut count = 7;
            let (lists, stores) = call_save_lists(
                (&crossings, &node_of),
                (&saved, &node_cons, &places),
                (&[], &|_, _| false),
                &mut count,
            );
            assert!(stores.is_empty());
            let slot = |site: ValueId, reg: u8| {
                let (_, saves) = lists.iter().find(|(s, _)| *s == site).expect("site");
                saves.iter().find(|c| c.reg == reg).expect("save").slot
            };
            assert_eq!(slot(3, 9), slot(4, 10), "{wide:?}: v0 and v1 share");
            assert_eq!(slot(3, 11), slot(4, 11), "{wide:?}: v2 keeps one slot");
            assert_ne!(slot(3, 9), slot(3, 11), "{wide:?}: v0 and v2 do not");
            assert_eq!(count, 7 + grown, "{wide:?}");
        }
    }

    /// The parts of a return in registers are hinted to their class's
    /// registers on both targets, and a `ParamPart` to its incoming
    /// register, so a function passing a pair straight through moves
    /// nothing.
    #[test]
    fn register_parts_take_their_abi_registers() {
        assert_eq!(
            agg_part_regs(0b10, 2, agg_return_regs(Target::LinuxX64)),
            alloc::vec![(false, X86_RAX), (true, 0)]
        );
        assert_eq!(
            agg_part_regs(0, 2, agg_return_regs(Target::LinuxAarch64)),
            alloc::vec![(false, 0), (false, 1)]
        );
        let src = "struct P { long a, b; }; struct P id(struct P v) { return v; }\n\
            struct P swap(struct P v) { struct P r; r.a = v.b; r.b = v.a; return r; }";
        for target in [Target::LinuxAarch64, Target::LinuxX64] {
            let program = crate::Compiler::with_target(
                alloc::format!("{src} int main(void){{ return 0; }}"),
                target,
            )
            .compile()
            .expect("compile");
            let mut funcs =
                crate::c5::codegen::ssa::shadow::produce_ssa_funcs(&program, target, true, true)
                    .expect("ssa");
            super::super::super::passes::agg_parts::run(&mut funcs, target);
            let ints = agg_return_regs(target).0;
            let args = target.abi().int_arg_regs;
            for (name, straight) in [("id", true), ("swap", false)] {
                let f = funcs.iter().find(|f| f.name == name).expect(name);
                let a = with_pool_size_override(usize::MAX, usize::MAX, || allocate(f, target));
                let parts: Vec<ValueId> = f
                    .insts
                    .iter()
                    .enumerate()
                    .filter(|(_, i)| matches!(i, Inst::ParamPart { .. }))
                    .map(|(v, _)| v as ValueId)
                    .collect();
                assert_eq!(parts.len(), 2, "{target:?} {name}");
                for (k, &p) in parts.iter().enumerate() {
                    let plan = param_incoming_plan(f, target);
                    let reg = incoming_reg(&plan, &f.insts[p as usize]).map(|r| r.1);
                    assert_eq!(reg, Some(args[k]), "{target:?} {name}: part {k}");
                    assert_eq!(a.hints[p as usize], reg, "{target:?} {name}: part {k} hint");
                    if straight {
                        assert_eq!(
                            a.places[p as usize],
                            Place::IntReg(args[k]),
                            "{target:?} {name}"
                        );
                    }
                }
                let Terminator::Return(Some(r)) = f.blocks[0].terminator else {
                    panic!("{target:?} {name}")
                };
                let Inst::AggParts { parts: ret, .. } = &f.insts[r as usize] else {
                    panic!("{target:?} {name}")
                };
                for (k, &p) in ret.iter().enumerate() {
                    assert_eq!(
                        a.hints[p as usize],
                        Some(ints[k]),
                        "{target:?} {name}: ret {k}"
                    );
                }
            }
        }
    }

    /// Integer ALU work between the compare and the branch writes
    /// RFLAGS on x86_64 but not NZCV on aarch64.
    #[test]
    fn alu_in_the_window_blocks_fusion_on_x86_64_only() {
        let build = || {
            branch_func(
                vec![
                    load_i64(),
                    Inst::BinopI {
                        op: BinOp::Lt,
                        lhs: 0,
                        rhs_imm: 5,
                    },
                    Inst::BinopI {
                        op: BinOp::Add,
                        lhs: 0,
                        rhs_imm: 7,
                    },
                    store_of(2),
                ],
                1,
            )
        };
        assert!(
            allocate(&build(), Target::LinuxAarch64)
                .selection
                .branch_fused[1]
        );
        assert!(!allocate(&build(), Target::LinuxX64).selection.branch_fused[1]);
    }

    /// A mask the branch alone reads fuses into it: x86-64 tests it in
    /// place and needs the flags to survive to the branch; aarch64 takes
    /// one bit with `tbz`, which reads the register at the branch, so any
    /// emitted instruction in between keeps the mask.
    #[test]
    fn mask_feeding_a_branch_fuses() {
        let build = |imm: i64, between: bool| {
            let mut insts = vec![
                load_i64(),
                Inst::BinopI {
                    op: BinOp::And,
                    lhs: 0,
                    rhs_imm: imm,
                },
            ];
            if between {
                insts.push(Inst::BinopI {
                    op: BinOp::Add,
                    lhs: 0,
                    rhs_imm: 7,
                });
                insts.push(store_of(2));
            }
            branch_func(insts, 1)
        };
        let fused = |t, imm, between| allocate(&build(imm, between), t).selection.branch_fused[1];
        assert!(fused(Target::LinuxAarch64, 4, false));
        assert!(!fused(Target::LinuxAarch64, 4, true));
        assert!(!fused(Target::LinuxAarch64, 6, false));
        assert!(fused(Target::LinuxX64, 6, false));
        assert!(!fused(Target::LinuxX64, 6, true));
    }

    /// x86-64 compares a load the branch alone reads in memory at the
    /// load's width; a branch that tests the low word of a quadword keeps
    /// the load in a register, where it tests four bytes.
    #[test]
    fn low_word_test_of_a_quadword_is_not_compared_in_memory() {
        let build = |kind: LoadKind, low_word: bool| {
            let mut f = branch_func(
                vec![Inst::LoadLocal {
                    disp: 0,
                    off: 2,
                    kind,
                    volatile: false,
                }],
                0,
            );
            f.low_word_tests = vec![low_word, false, false];
            allocate(&f, Target::LinuxX64).selection.branch_fused[0]
        };
        assert!(build(LoadKind::I64, false));
        assert!(!build(LoadKind::I64, true));
        assert!(build(LoadKind::I32, true));
    }

    /// The masks each target tests in place, and the ones a low-word
    /// branch cannot: its test reads bits 0..31 of the mask only.
    #[test]
    fn masks_a_branch_tests_in_place() {
        for (imm, low_word, x86, a64) in [
            (0xFF, false, true, false),
            (0xFFFF_FFFF, true, true, false),
            (-8, false, true, false),
            (-8, true, false, false),
            (1 << 40, false, true, true),
            (1 << 40, true, false, false),
            (3 << 40, false, false, false),
            (i64::MIN, false, true, true),
            (1 << 31, true, true, true),
        ] {
            assert_eq!(
                branch_mask_fuses(imm, low_word, true),
                x86,
                "{imm:#x} {low_word}"
            );
            assert_eq!(
                branch_mask_fuses(imm, low_word, false),
                a64,
                "{imm:#x} {low_word}"
            );
        }
    }

    /// A compare with a second consumer keeps its materialization on
    /// both targets.
    #[test]
    fn multi_use_compare_stays_materialized() {
        let build = || {
            branch_func(
                vec![
                    load_i64(),
                    Inst::BinopI {
                        op: BinOp::Lt,
                        lhs: 0,
                        rhs_imm: 5,
                    },
                    store_of(1),
                ],
                1,
            )
        };
        assert!(
            !allocate(&build(), Target::LinuxAarch64)
                .selection
                .branch_fused[1]
        );
        assert!(!allocate(&build(), Target::LinuxX64).selection.branch_fused[1]);
    }

    /// FP comparisons fuse like the integer ones; the per-arch
    /// terminators cover the unordered cases.
    #[test]
    fn fp_compare_feeding_a_branch_fuses() {
        let build = || {
            branch_func(
                vec![
                    Inst::LoadLocal {
                        disp: 0,
                        off: 2,
                        kind: LoadKind::F64,
                        volatile: false,
                    },
                    Inst::LoadLocal {
                        disp: 0,
                        off: 3,
                        kind: LoadKind::F64,
                        volatile: false,
                    },
                    Inst::Binop {
                        op: BinOp::Flt,
                        lhs: 0,
                        rhs: 1,
                    },
                ],
                2,
            )
        };
        assert!(
            allocate(&build(), Target::LinuxAarch64)
                .selection
                .branch_fused[2]
        );
        assert!(allocate(&build(), Target::LinuxX64).selection.branch_fused[2]);
    }

    /// A lifetime marker between the compare and its branch emits no code.
    #[test]
    fn a_lifetime_marker_in_the_window_keeps_the_fusion() {
        let f = branch_func(
            vec![
                load_i64(),
                Inst::BinopI {
                    op: BinOp::Lt,
                    lhs: 0,
                    rhs_imm: 5,
                },
                Inst::LifetimeEnd(-1),
            ],
            1,
        );
        for target in [Target::LinuxAarch64, Target::LinuxX64] {
            assert!(allocate(&f, target).selection.branch_fused[1], "{target:?}");
        }
    }

    /// A dead pure inst in the window emits no code, so it cannot
    /// clobber flags; the fused compare keeps its single terminator
    /// use and its place, so its color stays in the used sets the
    /// prologue saves from.
    #[test]
    fn dead_window_insts_do_not_block_fusion() {
        let f = branch_func(
            vec![
                load_i64(),
                Inst::BinopI {
                    op: BinOp::Lt,
                    lhs: 0,
                    rhs_imm: 5,
                },
                // Dead renormalize left by the branch-cond fold.
                Inst::BinopI {
                    op: BinOp::Ne,
                    lhs: 1,
                    rhs_imm: 0,
                },
            ],
            1,
        );
        for target in [Target::LinuxAarch64, Target::LinuxX64] {
            let alloc = allocate(&f, target);
            assert!(alloc.selection.branch_fused[1]);
            assert_eq!(alloc.use_counts[1], 1);
            assert!(matches!(alloc.places[1], Place::IntReg(_)));
        }
    }
}
