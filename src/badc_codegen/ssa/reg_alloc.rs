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

#[cfg(test)]
use super::selection::branch_mask_fuses;
use super::selection::{SelectionPlan, plan_selection, x86_mask_takes_bt};

mod color;
mod constraints;
mod fold;
mod hints;
mod registers;
mod results;
#[cfg(any(
    feature = "codegen_test",
    all(debug_assertions, any(feature = "std", test))
))]
mod verify;
mod weights;

pub(crate) use constraints::*;
pub(crate) use fold::*;
pub(crate) use hints::*;
pub(crate) use registers::*;
pub(crate) use results::*;
#[cfg(any(
    feature = "codegen_test",
    all(debug_assertions, any(feature = "std", test))
))]
use verify::*;
pub(crate) use weights::*;

#[cfg(test)]
use color::color_once;
use color::{ColorPlan, ColorReason, ColorWork, Coloring, RetryMasks, color_graph, color_order};

use super::operands::{compute_use_counts, for_each_operand, operand_reads, operands_read};
use crate::badc_codegen::ir::CallOperands;
use alloc::collections::{BTreeMap, BinaryHeap};
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Reverse;

use super::super::ir::{
    AtomicRmwOp, BinOp, FpCastKind, FunctionSsa, Inst, LoadKind, NO_VALUE, StoreKind, Terminator,
    ValueId, VecBits,
};
use super::FixedRegs;
use crate::badc_codegen::target::Target;

/// Where the allocator placed an SSA value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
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
pub struct Allocation {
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
pub enum ArgSet {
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
pub struct LoopSaveCode {
    /// Per block: saves stored at its end, ahead of its phi moves.
    pub stores: Vec<(crate::badc_codegen::ir::BlockId, Vec<CallSave>)>,
    /// Per block: saves stored at its start, past its loads there.
    pub stores_at_start: Vec<(crate::badc_codegen::ir::BlockId, Vec<CallSave>)>,
    /// Per block: saves loaded at its start.
    pub loads_at_start: Vec<(crate::badc_codegen::ir::BlockId, Vec<CallSave>)>,
    /// Per block: saves loaded at its end, past its phi moves.
    pub loads_at_end: Vec<(crate::badc_codegen::ir::BlockId, Vec<CallSave>)>,
}

impl LoopSaveCode {
    fn of(
        list: &[(crate::badc_codegen::ir::BlockId, Vec<CallSave>)],
        b: crate::badc_codegen::ir::BlockId,
    ) -> &[CallSave] {
        (list.binary_search_by_key(&b, |&(x, _)| x)).map_or(&[][..], |i| list[i].1.as_slice())
    }

    pub(crate) fn stores_at(&self, b: crate::badc_codegen::ir::BlockId) -> &[CallSave] {
        Self::of(&self.stores, b)
    }

    pub(crate) fn stores_at_start_of(&self, b: crate::badc_codegen::ir::BlockId) -> &[CallSave] {
        Self::of(&self.stores_at_start, b)
    }

    pub(crate) fn loads_at_start_of(&self, b: crate::badc_codegen::ir::BlockId) -> &[CallSave] {
        Self::of(&self.loads_at_start, b)
    }

    pub(crate) fn loads_at_end_of(&self, b: crate::badc_codegen::ir::BlockId) -> &[CallSave] {
        Self::of(&self.loads_at_end, b)
    }

    /// Whether block `b` holds any of this code.
    pub(crate) fn touches(&self, b: crate::badc_codegen::ir::BlockId) -> bool {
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
pub struct CallSave {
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
pub struct EmitOnly {
    arm_forms: super::selection::aarch64::Forms,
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

    /// x86-64: apply `f` to the values whose registers the code of `v` reads:
    /// its operands, and those of the loads it takes as its memory operand.
    pub(crate) fn for_each_read(&self, func: &FunctionSsa, v: ValueId, mut f: impl FnMut(ValueId)) {
        if let Some(memory) = self.selection.vector_memory.get(&v) {
            memory.address().for_each(&mut f);
        }
        func.insts[v as usize].for_each_operand(|u| {
            f(u);
            if self.fp_mem_operand(u) || self.int_mem_operand(u) {
                func.insts[u as usize].for_each_operand(&mut f);
            }
        });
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
        use crate::badc_codegen::passes::{drop_redundant_extend, value_range};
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
                arm_forms: self.folded.arm.resolve(self, &high_observed),
                imm_held: imm_already_held(
                    func,
                    &self.places,
                    &self.use_counts,
                    self.scratch_sites.as_ref(),
                    target,
                ),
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

    pub(crate) fn arm_forms(&self) -> Option<&super::selection::aarch64::Forms> {
        self.emit_only.get().map(|e| &e.arm_forms)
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
        use crate::badc_codegen::passes::drop_redundant_extend::compute_high_clear;
        let table = self.high_clear.get_or_init(|| compute_high_clear(func));
        table.get(v as usize).copied().unwrap_or(false)
    }

    /// [`super::mem2reg::MergeIndex::position`] over `func`, which this
    /// allocates.
    pub(crate) fn incoming_at(
        &self,
        func: &FunctionSsa,
        pred: crate::badc_codegen::ir::BlockId,
        succ: crate::badc_codegen::ir::BlockId,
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
            // A call that places its arguments in the integer bank reads each there.
            let int_bank = inst.call_operands().is_some_and(|c| {
                crate::badc_codegen::int_bank_call(target.abi_for(c.callee_conv), c.callee_variadic)
            });
            operand_files(func, inst, &mut |v, file| {
                note(v, file.fp_reg() && !int_bank)
            });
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

/// [`allocate_in`] with the conservative context of a test.
#[cfg(test)]
pub(crate) fn allocate(func: &FunctionSsa, target: Target, fixed: FixedRegs) -> Allocation {
    allocate_in(func, super::selection::Context::conservative(target, fixed))
}

/// Allocate physical placements for every value in `func`. See
/// the module docs for the algorithm.
pub(crate) fn allocate_in(func: &FunctionSsa, cx: super::selection::Context<'_>) -> Allocation {
    let alloc = allocate_rounds(func, cx);
    #[cfg(any(
        feature = "codegen_test",
        all(debug_assertions, any(feature = "std", test))
    ))]
    verify_scratch_sites(func, cx.target, &alloc);
    alloc
}

/// [`check_scratch_sites`] where [`verify_allocation`] checks.
#[cfg(any(
    feature = "codegen_test",
    all(debug_assertions, any(feature = "std", test))
))]
fn verify_scratch_sites(func: &FunctionSsa, target: Target, alloc: &Allocation) {
    if cfg!(debug_assertions)
        || super::thread_state::settings().check_allocations
        || std::env::var_os("BADC_VERIFY_ALLOC").is_some()
    {
        check_scratch_sites(func, target, alloc);
        if let Some(msg) = call_read_overwritten(func, target, alloc) {
            eprintln!(
                "VERIFY-VIOLATION fn={} ent_pc={}: {msg}",
                func.name, func.ent_pc
            );
            panic!("ICE: allocation check: `{}`: {msg}", func.name);
        }
    }
}

/// The first value a call's marshalling reads -- an argument, the parts of
/// an aggregate argument, an indirect call's target -- that is not in its
/// register at the call: another value takes the register between its
/// definition and the call, or, on x86-64, the register is one of
/// [`X86_SCRATCH_PAIR`], which the call's lowering writes.
#[cfg(any(
    feature = "codegen_test",
    all(debug_assertions, any(feature = "std", test))
))]
fn call_read_overwritten(
    func: &FunctionSsa,
    target: Target,
    alloc: &Allocation,
) -> Option<alloc::string::String> {
    let block_of = crate::badc_codegen::passes::constfold_branch::block_index(func);
    let place = |v: ValueId| alloc.places.get(v as usize).copied().unwrap_or(Place::None);
    let tls = tls_addr_is_call(target, func);
    for (c, inst) in func.insts.iter().enumerate() {
        let (Inst::Call { call, .. }
        | Inst::CallIndirect { call, .. }
        | Inst::CallExt { call, .. }) = inst
        else {
            continue;
        };
        if !is_call_site(inst, tls) || block_of[c] == crate::badc_codegen::ir::BlockId::MAX {
            continue;
        }
        let start = func.blocks[block_of[c] as usize].inst_range.start;
        let target_read = match inst {
            Inst::CallIndirect { target, .. } => Some(*target),
            _ => None,
        };
        let reads = (call.args.iter().copied())
            .filter(|&a| !matches!(func.insts.get(a as usize), Some(Inst::AggParts { .. })))
            .chain(call.bundled_parts(&func.insts))
            .chain(target_read);
        for r in reads {
            let held = place(r);
            if !matches!(held, Place::IntReg(_) | Place::FpReg(_)) {
                continue;
            }
            if target.is_x86_64()
                && matches!(held, Place::IntReg(g) if X86_SCRATCH_PAIR.contains(&g))
            {
                return Some(alloc::format!(
                    "call v{c} reads v{r} from {held:?}, which its lowering takes as scratch"
                ));
            }
            let from = (r + 1).max(start) as usize;
            let over = (from..c).find(|&w| {
                place(w as ValueId) == held
                    && !matches!(func.insts[w], Inst::Copy { value, .. } if value == r)
                    && !super::emit_common::is_dead_pure(func, w as ValueId, alloc)
            });
            if let Some(w) = over {
                return Some(alloc::format!(
                    "call v{c} reads v{r} from {held:?}, which v{w} takes ahead of the call"
                ));
            }
        }
    }
    None
}

/// What [`allocate_in`] leaves true on x86-64: no value holds a register of
/// [`X86_SCRATCH_PAIR`] at a site whose plan then has fewer than two
/// scratch registers, so a site borrows the pair at worst.
#[cfg(any(
    feature = "codegen_test",
    all(debug_assertions, any(feature = "std", test))
))]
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

/// Immutable tables needed by scratch checks and then by the emitter.
/// A rejected candidate returns them to the next round.
struct RoundTables {
    folded: FoldedOperands,
    fp_const: Vec<bool>,
    wide: Vec<VecWidth>,
    last_use: Vec<u32>,
}

impl From<Allocation> for RoundTables {
    fn from(a: Allocation) -> Self {
        Self {
            folded: a.folded,
            fp_const: a.fp_const,
            wide: a.wide,
            last_use: a.last_use,
        }
    }
}

/// The rounds of [`allocate_in`]: `keeping` colors `func` with the values it
/// is handed kept off [`X86_SCRATCH_PAIR`].
fn scratch_rounds(
    func: &FunctionSsa,
    target: Target,
    depths: &[u32],
    mut tables: RoundTables,
    mut keeping: impl FnMut(&[bool], RoundTables) -> Allocation,
) -> Allocation {
    let mut pair_off: Vec<bool> = Vec::new();
    for round in 1..=SCRATCH_ROUNDS {
        let alloc = keeping(&pair_off, tables);
        let Some(sites) = alloc.scratch_sites.as_ref() else {
            return alloc;
        };
        let mut fresh = false;
        if round < SCRATCH_ROUNDS {
            let broad = round > PRECISE_SCRATCH_ROUNDS;
            let mut starved = x86_scratch_starved(func, target, &alloc, sites, broad);
            starved.extend(x86_scratch_borrowed_in_loops(
                func, target, &alloc, sites, broad, depths,
            ));
            pair_off.resize(func.insts.len(), false);
            for v in starved {
                fresh |= !core::mem::replace(&mut pair_off[v as usize], true);
            }
        }
        // Marks move the values that take a color. One that only an unread
        // phi reads has the register of its class without a color, so a
        // site can stay starved with no value left to mark.
        if !fresh && x86_scratch_starved(func, target, &alloc, sites, false).is_empty() {
            return alloc;
        }
        tables = alloc.into();
        if !fresh {
            break;
        }
    }
    // A site the rounds left starved has no register to borrow, as its own
    // values hold the rest: with every value off the pair, each site takes
    // it free.
    keeping(&vec![true; func.insts.len()], tables)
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

/// [`allocate_in`]: what no round changes, from liveness to each node's costs,
/// is found once, and each round of [`scratch_rounds`] colors over it.
fn allocate_rounds(func: &FunctionSsa, cx: super::selection::Context<'_>) -> Allocation {
    let (target, fixed) = (cx.target, cx.fixed);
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
    let arm = if target.is_aarch64() {
        super::selection::aarch64::Candidates::collect(func, &use_counts)
    } else {
        Default::default()
    };
    drop_unread_incomes(func, &mut use_counts);
    // Lowering discounts encoded operands in its own mutable copy.
    let mut use_counts = super::operands::owned_counts(use_counts);
    let depths = crate::badc_codegen::passes::layout::loop_depths(func);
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
    let banks = function_banks(func, target, fixed);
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
    super::thread_state::count(|w| w.alloc_analyses += 1);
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
                    let candidates = x86_two_address(inst);
                    // A recurrence's phi read on the loop exit need not die here.
                    let recurrent = |&o: &ValueId| {
                        use_counts[v] == 1
                            && matches!(&func.insts[o as usize],
                            Inst::Phi { incoming, .. } if incoming.len() == 2
                            && incoming.iter().any(|&(_,src)| src == v as ValueId + 1))
                            && func.insts.get(v + 1).is_some_and(|next| {
                                x86_two_address(next).contains(&Some(v as ValueId))
                            })
                    };
                    candidates
                        .into_iter()
                        .flatten()
                        .find(recurrent)
                        .or_else(|| candidates.into_iter().flatten().find(|&o| dies(o, v)))?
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
        arm,
        imm_store,
        call_set,
        select_set,
        stack_load,
        fp_literals,
    };
    let input = RoundInput {
        func,
        cx,
        conv_target,
        fixed,
        region_base,
        pair_mask,
        max_gpr,
        max_fpr,
        use_counts: &use_counts,
        banks: &banks,
        liveness: &liveness,
        crowded: &crowded,
        value_interference: &value_interference,
        calls_after_def: &calls_after_def,
        node_of: &node_of,
        apart: &apart,
        asm_live: &asm_live,
        crossings: &crossings,
        node_cons: &node_cons,
        colored: &colored,
        freqs: &freqs,
        plan: ColorPlan::new(&node_of, &node_cons, &spill_weights),
        loops: &loops,
        density_order: core::cell::OnceCell::new(),
        use_density: core::cell::Cell::new(None),
    };
    let mut work = ColorWork::new(n_insts);
    let mut masks = RetryMasks::default();
    let tables = RoundTables {
        folded,
        fp_const,
        wide,
        last_use,
    };
    let mut alloc = scratch_rounds(func, target, &depths, tables, |off, tables| {
        input.keeping(off, tables, &mut work, &mut masks)
    });
    alloc.block_weights = weights;
    #[cfg(test)]
    {
        alloc.hints = hints;
    }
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

/// The banks [`allocate_in`] colors `func` from, `fixed` its own reservations.
pub(crate) fn function_banks(func: &FunctionSsa, target: Target, fixed: FixedRegs) -> RegBanks {
    if func.sve_pcs.is_some() && !super::sve_alloc::reaches_other_pcs(func, target) {
        RegBanks::sve_pcs(target, fixed)
    } else {
        RegBanks::new(target, fixed).with_free_rbp(func, target, fixed)
    }
}

/// What a round of [`allocate_rounds`] reads: the function's analysis,
/// found once, from liveness to each node's constraints and costs.
struct RoundInput<'a> {
    func: &'a FunctionSsa,
    cx: super::selection::Context<'a>,
    conv_target: Target,
    fixed: FixedRegs,
    region_base: Option<u8>,
    pair_mask: u64,
    max_gpr: usize,
    max_fpr: usize,
    use_counts: &'a Vec<u32>,
    banks: &'a RegBanks,
    liveness: &'a super::liveness::Liveness,
    crowded: &'a Vec<bool>,
    value_interference: &'a super::liveness::Interference,
    calls_after_def: &'a Vec<bool>,
    node_of: &'a Vec<u32>,
    apart: &'a Vec<Vec<u32>>,
    asm_live: &'a Vec<AsmSite>,
    crossings: &'a Vec<(u32, Vec<u32>)>,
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
    fn keeping(
        &self,
        pair_off: &[bool],
        tables: RoundTables,
        work: &mut ColorWork,
        masks: &mut RetryMasks,
    ) -> Allocation {
        let target = self.cx.target;
        let RoundInput {
            func,
            cx,
            conv_target,
            fixed,
            region_base,
            pair_mask,
            max_gpr,
            max_fpr,
            use_counts,
            banks,
            liveness,
            crowded,
            value_interference,
            calls_after_def,
            node_of,
            apart,
            asm_live,
            crossings,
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
        super::thread_state::count(|w| w.alloc_colorings += 1);
        let RoundTables {
            folded,
            fp_const,
            wide,
            last_use,
        } = tables;
        let mut asm_live = alloc::borrow::Cow::Borrowed(asm_live.as_slice());
        let mut use_counts = use_counts.clone();
        masks.reset();
        for (v, _) in pair_off
            .iter()
            .enumerate()
            .filter(|&(v, &off)| off && colored[v])
        {
            masks.forbid(node_of[v] as usize, pair_mask);
        }
        let color_with =
            |work: &mut ColorWork, masks: &RetryMasks, order: &[usize], reason: ColorReason| {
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
                    masks,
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
        let mut coloring = color_with(work, masks, active_order, ColorReason::Initial);
        if use_density.get().is_none() && coloring.spill_count != 0 {
            let order = get_density().as_slice();
            let best_cost = coloring_cost(&coloring, node_cons, banks, loops.as_ref());
            let mut alt = color_with(work, masks, order, ColorReason::Density);
            let alt_cost = coloring_cost(&alt, node_cons, banks, loops.as_ref());
            #[cfg(test)]
            super::thread_state::count(|w| w.alloc_density_trial = Some((best_cost, alt_cost)));
            use_density.set(Some(alt_cost < best_cost));
            if alt_cost < best_cost {
                active_order = order;
                core::mem::swap(&mut coloring, &mut alt);
            }
            work.recycle(alt);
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
                        let free =
                            (saved[bank] >> r) & 1 != 0 || (masks.withheld[bank] >> r) & 1 != 0;
                        if cost > 0 && cost < open && !free {
                            masks.withheld[bank] |= 1 << r;
                            more = true;
                        }
                    }
                }
                if !more {
                    break;
                }
                work.recycle(coloring);
                coloring = color_with(work, masks, active_order, ColorReason::Callee);
            }
        }
        // A bound x86-64 statement short of scratch under this coloring reserves
        // its whole need, which any coloring leaves free, and colors again.
        while target.is_x86_64() {
            let mut widened = false;
            for i in 0..asm_live.len() {
                let s = &asm_live[i];
                if !s.full
                    && !asm_scratch_suffices(func, s, &coloring.places, &use_counts, fixed, target)
                {
                    let s = &mut asm_live.to_mut()[i];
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
                if let Some(entry) = node_cons[root] {
                    masks.forbid(root, u64::from(if entry.is_fp { fpr } else { gpr }));
                }
            }
            work.recycle(coloring);
            coloring = color_with(work, masks, active_order, ColorReason::Asm);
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
            (&coloring.saved, node_cons, &places),
            (&store_in, &|b, v| liveness.block_liveness().live_out(b, v)),
            &mut spill_count,
        );
        let loop_code = loop_save_code(
            loops.as_ref(),
            &coloring.loop_saved,
            (node_cons, &places),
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
        let selection = plan_selection(func, cx, &mut use_counts, &mut places, &loop_code);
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
        #[cfg(any(
            feature = "codegen_test",
            all(debug_assertions, any(feature = "std", test))
        ))]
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
                node_of,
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
                        &selection,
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
            block_weights: Vec::new(),
            last_use,
            selection,
            folded,
            fp_const,
            implicit_live,
            #[cfg(test)]
            hints: Vec::new(),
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

/// The operands their readers take without a place: from the instruction's
/// own encoding, from memory, or set by a call's or a select's marshaling.
/// They are decided before coloring, so the values they cover take no
/// register.
#[derive(Debug, Clone, Default)]
pub struct FoldedOperands {
    pub arm: super::selection::aarch64::Candidates,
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
) -> Vec<Option<crate::badc_codegen::ir::BlockId>> {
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
            *out = Some(b as crate::badc_codegen::ir::BlockId);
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
        &[Option<crate::badc_codegen::ir::BlockId>],
        &dyn Fn(crate::badc_codegen::ir::BlockId, ValueId) -> bool,
    ),
    spill_count: &mut u32,
) -> (
    Vec<(ValueId, Vec<CallSave>)>,
    Vec<(crate::badc_codegen::ir::BlockId, CallSave)>,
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
    let mut at_def: Vec<(u32, u32, crate::badc_codegen::ir::BlockId, usize)> = Vec::new();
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
    def_stores: Vec<(crate::badc_codegen::ir::BlockId, CallSave)>,
    spill_count: &mut u32,
) -> LoopSaveCode {
    type Lists = BTreeMap<crate::badc_codegen::ir::BlockId, Vec<CallSave>>;
    let [
        mut stores,
        mut stores_at_start,
        mut loads_at_start,
        mut loads_at_end,
    ] = [(); 4].map(|_| Lists::new());
    let mut slots: BTreeMap<ValueId, u32> = BTreeMap::new();
    let at = |list: &mut Lists, b: crate::badc_codegen::ir::BlockId, save: CallSave| {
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
        let (Some(reloads), Some(store)) = (info.reloads(l, node), info.store(l)) else {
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
        for &r in &reloads {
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
fn late_read_args(
    asm: &crate::badc_codegen::ir::AsmBlock,
    args: &[u32],
    values: &mut Vec<ValueId>,
) {
    use crate::badc_codegen::ir::AsmConstraint;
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
    asm: &crate::badc_codegen::ir::AsmBlock,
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

/// Run `f` with every allocation on this thread checked, as under
/// `BADC_VERIFY_ALLOC`: a violation panics.
#[cfg(all(test, feature = "codegen_test"))]
pub(crate) fn with_allocation_check<R>(f: impl FnOnce() -> R) -> R {
    super::thread_state::with_settings(|s| s.check_allocations = true, f)
}

/// Run `f` on the whole register file in its default order, which the
/// pressure caps and `BADC_X86_SCRATCH_FIRST` change otherwise: for a test
/// that asserts on the registers or bytes an allocation gives.
#[cfg(test)]
pub(crate) fn with_default_registers<R>(f: impl FnOnce() -> R) -> R {
    with_pool_size_override(usize::MAX, usize::MAX, f)
}

/// Run `f` with the per-thread register-pressure caps set to
/// `(max_gpr, max_fpr)`, restoring the prior value on return or unwind.
#[cfg(test)]
pub(crate) fn with_pool_size_override<R>(
    max_gpr: usize,
    max_fpr: usize,
    f: impl FnOnce() -> R,
) -> R {
    super::thread_state::with_settings(|s| s.register_caps = Some((max_gpr, max_fpr)), f)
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
        super::thread_state::settings().register_caps.is_none()
            && std::env::var_os("BADC_X86_SCRATCH_FIRST").is_some()
    }
    #[cfg(not(feature = "codegen_test"))]
    {
        false
    }
}

fn pool_size_limits() -> (usize, usize) {
    if let Some(caps) = super::thread_state::settings().register_caps {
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

/// More values live at once than an interference graph is built over: a
/// graph has an edge per pair of them, so its size grows with the square of
/// the widest point. At 128 values live at once, building and coloring the
/// graph costs as much per instruction as the rest of the allocation, and
/// the point is four times the width of the largest register file.
const CROWD_BOUND: usize = 128;

/// The values live at once past which a phi or a phi's income leaves the
/// graph too. In it they share a place, so they stay until the graph is
/// eight times its usual width; a loop carrying thousands has no other.
const PHI_CROWD_BOUND: usize = 8 * CROWD_BOUND;

/// Run `f` with this thread's crowd bounds set, as
/// [`with_pool_size_override`] sets the register caps.
#[cfg(test)]
pub(crate) fn with_crowd_bounds<R>(bounds: (usize, usize), f: impl FnOnce() -> R) -> R {
    super::thread_state::with_settings(|s| s.crowd_bounds = Some(bounds), f)
}

/// [`CROWD_BOUND`] and [`PHI_CROWD_BOUND`], or a thread's override, or
/// under `codegen_test` the `<n>,<m>` of `BADC_CROWD_BOUNDS`.
fn crowd_bounds() -> (usize, usize) {
    if let Some(bounds) = super::thread_state::settings().crowd_bounds {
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
    super::thread_state::count(|w| {
        w.alloc_phis_crowded += out.iter().zip(&phi_side).filter(|&(o, p)| *o && *p).count() as u64;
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
    let block_of = crate::badc_codegen::passes::constfold_branch::block_index(func);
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
            .for_each_live_out(b as crate::badc_codegen::ir::BlockId, |v| {
                cover(v, end, false)
            });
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
        live.for_each_live_out(b as crate::badc_codegen::ir::BlockId, |v| {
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
mod tests;
