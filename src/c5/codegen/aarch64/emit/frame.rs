use super::*;
use crate::c5::ir::CallOperands;

/// Per-function stack-frame layout. Every region is an explicit byte
/// count so the prologue and epilogue read the same values.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Frame {
    /// Total frame the prologue allocates: locals + parameter cells +
    /// allocator spills + saved callee-saved registers.
    pub frame_bytes: u32,
    /// Byte distance from the frame base down to the allocator spill region.
    pub alloc_spill_base: u32,
    /// fp-relative offset of the lowest parameter cell; 0 when the region
    /// is empty.
    pub param_cells_off: i64,
    /// Some parameter is read from memory -- a cell or the incoming stack --
    /// through fp, so the function keeps a frame.
    pub param_home_needed: bool,
    /// Bytes a host-ABI variadic callee reserves above the frame record for
    /// its register save area, 0 otherwise.
    pub va_save_bytes: u32,
    /// Bytes reserved directly below the frame base for the stack-protector
    /// canary, 0 when unprotected; counted in `frame_bytes` and in
    /// `alloc_spill_base`.
    pub canary_bytes: u32,
    /// Whether the body writes x19 ([`writes_x19`]), which the frame then
    /// saves.
    pub uses_x19: bool,
    /// The body makes a call or holds an intrinsic whose lowering needs the
    /// frame record (`body_keeps_frame_record`).
    pub keeps_record: bool,
    /// No frame record (`x29`) is kept; locals, spills and incoming stack
    /// arguments address from `sp`, `x30` joins the callee-saved GPRs when
    /// `keeps_record`, and `x29` is free for allocation on Linux AArch64.
    pub omit_fp: bool,
    /// Registers `-ffixed-` keeps out of every scratch pick.
    pub fixed_regs: super::FixedRegs,
    /// The FP scratch d-registers, outside the allocator's banks; see
    /// `RegBanks::fp_scratch`.
    pub fp_scratch: [u8; super::ssa::reg_alloc::FP_SCRATCH_COUNT],
    /// The d-register a population count runs `cnt` in: none without a
    /// count, under `-mgeneral-regs-only`, or when every candidate would
    /// owe a save (`reg_alloc::free_fp_register`).
    pub count_fp: Option<u8>,
    /// The regions `frame_bytes` and `va_save_bytes` sum.
    pub parts: super::ssa::emit_common::FrameStack,
    /// The ABI the function was lowered against; the home map reads its
    /// argument-register banks.
    pub abi: super::Abi,
    /// sp does not keep its prologue value across the body: it moves at run
    /// time (`alloca`, C99 6.7.6.2 VLA), the prologue realigns it, or an
    /// inline asm statement may leave it moved (`AsmBlock::may_move_sp`), as
    /// a stack switch does. Spill slots and locals are addressed through fp,
    /// and each return's teardown takes sp from fp; a full leaf returns with
    /// sp where its asm left it.
    pub dynamic_sp: bool,
    /// Alignment the prologue forces on sp for automatic objects aligned
    /// above 16 (C11 6.7.5), or 0. The realigned region sits below the static
    /// frame; the objects live at `[sp + region_off]`.
    pub realign_align: u32,
    /// The register holding the realigned sp in its place where sp moves.
    pub region_base: Option<u8>,
    /// Byte size of the realigned region, a multiple of 16.
    pub realign_region_bytes: u32,
    /// fp-relative offset (negative) of the over-aligned region when its
    /// alignment is exactly 16, or 0: fp and every region above it are
    /// 16-byte multiples, so no sp move is needed. The objects live at
    /// `[fp + align_region_off + region_off]`.
    pub align_region_off: i64,
    /// fp-relative offset (negative) of the inline-asm scratch region
    /// (operand captures and register saves), or 0. Frame storage rather
    /// than an sp carve: an `asm goto` label reached by a run-time-patched
    /// branch bypasses every teardown path, so sp must already be balanced
    /// there. Slot `off` lives at `[sp + frame_bytes + asm_scratch_off + off]`,
    /// fp-based when `dynamic_sp`.
    pub asm_scratch_off: i64,
    /// The outgoing argument area at the frame bottom, shared by the call
    /// sites and the binary128 conversion sequences; 0 where sp may move
    /// during the body, and then each site lowers sp for its own
    /// ([`Frame::sp_lowering`]).
    pub outgoing_bytes: u32,
    /// x19 holds the frame bottom (`mov x19, sp` after the prologue), so
    /// far locals, spills and inline-asm slots address from it in one
    /// instruction. The modulo and cursor `va_arg` lowerings that take x19
    /// as a third scratch push and pop it around the use.
    pub local_base: bool,
    /// Bytes of the callee-saved block directly below the frame record, 0
    /// where the saves sit at the frame bottom. Windows on ARM64 places them
    /// there when the frame does not fold, so the prolog stores them before
    /// it sets x29 and its unwind codes describe each one.
    pub saves_top: u32,
    /// A save pair names consecutive registers, the only pairs the Windows
    /// ARM64 unwind codes `save_regp` and `save_fregp` describe.
    pub consecutive_pairs: bool,
    /// An integer division by zero raises an exception (Windows on ARM64).
    pub raises_divide_by_zero: bool,
    /// Vector and predicate slots of the VL-scaled region below the static
    /// frame (`super::sve`), and what they hold.
    pub sve_z_slots: u32,
    pub sve_p_slots: u32,
    pub sve: super::sve::SveFrame,
}

/// One callee save: `r` alone, or with `r2` in the slot above it as one
/// `stp`; a d-register when `fp`; at byte `off` of the save block.
#[derive(Debug, Clone, Copy)]
pub(super) struct Save {
    pub fp: bool,
    pub r: u8,
    pub r2: Option<u8>,
    pub off: u32,
}

/// The callee saves in slot order: the FP registers, the GPRs (plus x30
/// when a pointerless frame must preserve the link register), then x19
/// in its own 16-byte slot. Under `consecutive_pairs` each list is sorted
/// and only consecutive registers pair.
pub(super) fn save_plan(alloc: &Allocation, frame: Frame) -> Vec<Save> {
    let mut plan = Vec::new();
    let mut base = 0u32;
    for (fp, list) in [(true, &alloc.fp_used), (false, &alloc.gpr_used)] {
        let mut regs = list.clone();
        if !fp && frame.omit_fp && frame.keeps_record {
            regs.push(30);
        }
        if frame.consecutive_pairs {
            regs.sort_unstable();
        }
        let mut i = 0usize;
        while i < regs.len() {
            let pair =
                i + 1 < regs.len() && (!frame.consecutive_pairs || regs[i + 1] == regs[i] + 1);
            plan.push(Save {
                fp,
                r: regs[i],
                r2: pair.then(|| regs[i + 1]),
                off: base + i as u32 * 8,
            });
            i += 1 + usize::from(pair);
        }
        base += super::ssa::emit_common::slots16(regs.len() as u32);
    }
    if frame.uses_x19 {
        plan.push(Save {
            fp: false,
            r: 19,
            r2: None,
            off: base,
        });
    }
    plan
}

impl Frame {
    /// Vector lengths the VL-scaled region takes.
    pub(super) fn sve_region_vls(&self) -> u32 {
        self.sve_p_slots.div_ceil(8) + self.sve_z_slots
    }

    /// fp-relative shift of the locals: the save block above them, then the
    /// canary region.
    pub(super) fn locals_shift(self) -> u32 {
        self.saves_top + self.canary_bytes
    }

    /// fp-relative offset of the canary slot, the top of its region.
    pub(super) fn canary_slot_off(self) -> i32 {
        super::ssa::emit_common::CANARY_SLOT_OFF - self.saves_top as i32
    }

    /// Move the callee saves from the frame bottom to directly below the
    /// frame record; every fp-relative region under them moves down by
    /// their size, and `frame_bytes` keeps its total.
    fn lift_saves(&mut self) {
        let s = self.parts.saved_regs;
        self.saves_top = s;
        self.alloc_spill_base += s;
        for off in [
            &mut self.param_cells_off,
            &mut self.asm_scratch_off,
            &mut self.align_region_off,
        ] {
            if *off != 0 {
                *off -= i64::from(s);
            }
        }
    }

    /// sp keeps its prologue value across the body and the prologue
    /// reserved the outgoing argument area at `[sp, #0]`.
    pub(crate) fn reserves_outgoing(self) -> bool {
        !self.dynamic_sp && self.outgoing_bytes != 0
    }

    /// How far a call or binary128 sequence lowers sp to find its `need`
    /// bytes at `[sp, #0]`: not at all where the area is reserved, by
    /// `need` where it is not -- a dynamic frame, or a leaf without a
    /// frame whose inline asm may move sp.
    pub(crate) fn sp_lowering(self, need: u32) -> u32 {
        if !self.reserves_outgoing() {
            return need;
        }
        debug_assert!(
            need <= self.outgoing_bytes,
            "ICE: a site needs {need} outgoing bytes, the frame reserved {}",
            self.outgoing_bytes
        );
        0
    }
}

#[cfg(test)]
pub(crate) fn compute_frame(
    func: &FunctionSsa,
    alloc: &Allocation,
    abi: super::Abi,
    target: Target,
    max_call_scratch: u32,
) -> Frame {
    compute_frame_with_tail_calls(func, alloc, abi, target, (max_call_scratch, (0, 0)), &[])
}

/// Whether `func` on `target` may omit the x29 frame record under `native`:
/// Linux AArch64 under an explicit `-fomit-frame-pointer` only (gcc and
/// clang keep the record there by default; Apple and Microsoft ARM64 ABIs
/// require the chain), with sp fixed across the body and no construct that
/// reads x29 directly.
pub(crate) fn frame_pointer_free(
    func: &FunctionSsa,
    target: Target,
    native: &super::NativeOptions,
) -> bool {
    use crate::c5::op::Intrinsic as I;
    if target != Target::LinuxAarch64 || native.omit_frame_pointer != Some(true) {
        return false;
    }
    let abi = target.abi_for(func.conv);
    if func.is_naked
        || func.is_variadic
        || func.has_returns_twice_call
        || func.has_seh()
        || !func.funclet_slots.is_empty()
        || super::ssa::emit_common::uses_dynamic_alloca(func)
        || func.frame_align > 16
        || func.sve_pcs.is_some()
        || super::ssa::emit_common::slots16(func.locals.max(0) as u32)
            .saturating_add(func.realign_region_bytes.max(0) as u32)
            > super::ssa::emit_common::MAX_UNPROBED_STACK_STEP
    {
        return false;
    }
    func.insts.iter().all(|inst| {
        if inst.sve_kind().is_some() {
            return false;
        }
        match inst {
            Inst::InlineAsm { asm, .. } => {
                use super::super::ir::AsmConstraint;
                !asm.may_move_sp(target)
                    && !asm.references_sp()
                    && !asm.references_x29()
                    && asm.clobber_regs & (1 << 29) == 0
                    && !asm.operands.iter().any(|o| {
                        matches!(
                            o.constraint,
                            AsmConstraint::Fixed(29)
                                | AsmConstraint::Bound(29)
                                | AsmConstraint::Bound(31)
                        )
                    })
            }
            Inst::Intrinsic { kind, .. } => {
                I::from_i64(*kind).is_some_and(|i| !intrinsic_keeps_frame(i, abi) && i != I::VaArg)
            }
            _ => true,
        }
    })
}

/// `compute_frame` for a body whose calls at `tail_calls` are tail calls.
pub(crate) fn compute_frame_with_tail_calls(
    func: &FunctionSsa,
    alloc: &Allocation,
    abi: super::Abi,
    target: Target,
    (max_call_scratch, sve_copies): (u32, (u32, u32)),
    tail_calls: &[usize],
) -> Frame {
    let base = super::ssa::emit_common::compute_frame_base(func, alloc);
    let (declared_locals_bytes, alloc_spill_bytes) = (base.locals, base.spills);
    // The canary joins the top of the locals region; every fp-relative
    // offset shifts by it.
    let canary_bytes = super::ssa::emit_common::canary_bytes(func, &base, abi.stack_protect);
    let locals_bytes = declared_locals_bytes + canary_bytes;
    let saved_fpr_bytes = super::ssa::emit_common::slots16(alloc.fp_used.len() as u32);
    // sp lies below the VL-scaled region, a run-time distance from fp.
    let count_fp = count_fp_register(func, alloc, abi, target);
    let sve = super::sve::sve_frame(func, alloc, target, count_fp, sve_copies);
    let vl_region = sve.z_slots() + sve.p_slots() > 0;
    let dynamic_sp =
        super::ssa::emit_common::uses_dynamic_alloca(func) || func.frame_align > 16 || vl_region;
    let keeps_record =
        super::ssa::emit_common::body_keeps_frame_record(func, target, tail_calls, |i| {
            intrinsic_keeps_frame(i, abi)
        }) || (!func.is_naked
            && !func.has_sp_moving_asm(target)
            && shares_binary128_helper(func, alloc));
    // The parameter cells sit below the locals, whose offsets they leave
    // alone; every region below them shifts by their size.
    let param_cells_bytes = param_cells_bytes(func, alloc, abi);
    let upper_bytes = locals_bytes + param_cells_bytes;
    // x19 becomes the locals base only where sp moves at run time, the
    // prologue-end sp is a constant distance from fp (no realignment),
    // nothing in the body overwrites x19, and the one-instruction forms
    // pay for the register's save, restore and capture.
    let region_base = super::ssa::emit_common::region_base(func, target, abi.fixed_regs);
    let fixed_regs = super::ssa::emit_common::fixed_for_function(func, target, abi.fixed_regs);
    let writes_third_scratch = writes_x19(func, alloc, abi);
    let local_base = !x19_overwritten(func, fixed_regs)
        && (super::ssa::emit_common::uses_dynamic_alloca(func)
            || func.has_sp_moving_asm(target)
            || vl_region)
        && func.frame_align <= 16
        && !abi.fixed_regs.has_gpr(19)
        && local_base_wins(func, alloc, canary_bytes, upper_bytes) >= 4;
    let uses_x19 = writes_third_scratch || local_base;
    let x19_save_bytes = if uses_x19 { 16u32 } else { 0 };
    // A host variadic callee reserves its register save area above the
    // saved fp/lr, where its top edge meets the caller's stack arguments:
    // the Windows cursor `va_list` walks the two as one region. Windows on
    // ARM64 saves x0..x7 at an 8-byte stride, AAPCS64 both banks into 192
    // bytes read through `local_slot_off`.
    let va_save_bytes = if win_arm64_variadic_callee(func, abi) {
        WIN_ARM64_GR_SAVE_BYTES
    } else if aarch64_host_variadic_callee(func, abi) {
        AARCH64_VA_SAVE_BYTES
    } else {
        0
    };
    // The allocator gave x29 out on `frame_pointer_free`'s decision, which
    // rules out everything below; the frame follows that decision.
    let omit_fp = func.frees_rbp && target == Target::LinuxAarch64;
    debug_assert!(
        !omit_fp
            || !(dynamic_sp
                || local_base
                || func.is_naked
                || func.is_variadic
                || va_save_bytes != 0),
        "a function without a frame record needs a fixed sp"
    );
    let saved_gpr_bytes = super::ssa::emit_common::slots16(
        (alloc.gpr_used.len() + usize::from(omit_fp && keeps_record)) as u32,
    );
    // A region aligned exactly 16 joins the static frame between the spill
    // region and the saved registers; above 16 the prologue realigns sp.
    let region_bytes = func.realign_region_bytes.max(0) as u32;
    let static_region_bytes = base.static_region;
    // Inline-asm scratch below the spill region, sized for the largest
    // statement. A naked function has no frame and stages nothing.
    let asm_bytes = if func.is_naked {
        0
    } else {
        asm_scratch_bytes(func, alloc, fixed_regs)
    };
    // The outgoing area joins the static frame only while sp keeps its
    // prologue value across the body: `alloca`/VLA, the sp realignment
    // and an inline asm statement that may move sp leave it elsewhere, and
    // a callee reads its stack arguments at the call-time sp.
    let outgoing_bytes = if dynamic_sp || func.has_sp_moving_asm(target) {
        0
    } else {
        max_call_scratch
    };
    // The outgoing area sits at the very bottom, below the saved
    // registers, so `[sp + off]` addresses it at the call sites while the
    // other regions keep their fp-relative offsets.
    let frame_bytes = upper_bytes
        + alloc_spill_bytes
        + saved_gpr_bytes
        + saved_fpr_bytes
        + x19_save_bytes
        + asm_bytes
        + static_region_bytes
        + outgoing_bytes;
    let mut frame = Frame {
        frame_bytes,
        alloc_spill_base: upper_bytes,
        canary_bytes,
        uses_x19,
        keeps_record,
        omit_fp,
        fixed_regs,
        fp_scratch: alloc.fp_scratch,
        count_fp,
        parts: super::ssa::emit_common::FrameStack {
            record: 0,
            locals: declared_locals_bytes,
            param_cells: param_cells_bytes,
            spills: alloc_spill_bytes,
            saved_regs: saved_gpr_bytes + saved_fpr_bytes + x19_save_bytes,
            va_save: va_save_bytes,
            asm_scratch: asm_bytes,
            canary: canary_bytes,
            aligned: static_region_bytes,
            outgoing: outgoing_bytes,
        },
        param_cells_off: if param_cells_bytes > 0 {
            -(upper_bytes as i64)
        } else {
            0
        },
        param_home_needed: param_home_needed(func, alloc, abi),
        va_save_bytes,
        abi,
        dynamic_sp,
        realign_align: if func.frame_align > 16 {
            func.frame_align as u32
        } else {
            0
        },
        region_base,
        realign_region_bytes: if func.frame_align > 16 {
            region_bytes
        } else {
            0
        },
        align_region_off: if static_region_bytes > 0 {
            -((upper_bytes + alloc_spill_bytes + asm_bytes + static_region_bytes) as i64)
        } else {
            0
        },
        asm_scratch_off: if asm_bytes > 0 {
            -((upper_bytes + alloc_spill_bytes + asm_bytes) as i64)
        } else {
            0
        },
        outgoing_bytes,
        local_base,
        saves_top: 0,
        consecutive_pairs: target == Target::WindowsAarch64,
        raises_divide_by_zero: target == Target::WindowsAarch64,
        sve_z_slots: sve.z_slots(),
        sve_p_slots: sve.p_slots(),
        sve,
    };
    // A full leaf has nothing to address and no fp to restore sp from.
    frame.dynamic_sp |= func.has_sp_moving_asm(target) && !is_full_leaf(frame, alloc);
    // Microsoft, "ARM64 exception handling": the unwind codes recover sp
    // from x29 first, so a save they describe precedes the x29 setup.
    if frame.consecutive_pairs && frame.parts.saved_regs != 0 && frame_fold_bytes(alloc, frame) == 0
    {
        frame.lift_saves();
    }
    frame
}

/// Access instances the locals base turns into one instruction: a local
/// or a spill slot whose fp form lies past the unscaled +/-256 reach and
/// takes the address build, each reload of a far spill slot counting as
/// one. The base itself costs its save, restore and capture.
fn local_base_wins(
    func: &FunctionSsa,
    alloc: &Allocation,
    canary_bytes: u32,
    alloc_spill_base: u32,
) -> u32 {
    let mut wins = 0u32;
    let far = |disp: i64| disp < -256;
    for block in &func.blocks {
        for v in block.inst_range.clone() {
            let inst = &func.insts[v as usize];
            if super::ssa::emit_common::is_dead_pure(func, v, alloc) {
                continue;
            }
            match inst {
                Inst::LoadLocal { off, disp, .. } | Inst::StoreLocal { off, disp, .. }
                    if *off < 0 && far(*off * 8 + i64::from(*disp) - i64::from(canary_bytes)) =>
                {
                    wins += 1;
                }
                Inst::LocalAddr(off) if *off < 0 && far(*off * 8 - i64::from(canary_bytes)) => {
                    wins += 1;
                }
                _ => {}
            }
        }
    }
    for (v, place) in alloc.places.iter().enumerate() {
        let Place::Spill(slot) = place else {
            continue;
        };
        if far(-(i64::from(alloc_spill_base) + (i64::from(*slot) + 1) * 8)) {
            wins += alloc.use_counts.get(v).copied().unwrap_or(0);
        }
    }
    wins
}

/// Whether the body writes x19 where the locals base must survive: the
/// setjmp / longjmp helpers round-trip x19 through the jump buffer, and
/// an inline asm statement that clobbers x19 or binds an operand to it
/// runs its exits -- the fall-through and each `asm goto` trampoline --
/// off a changed x19. The modulo and cursor `va_arg` lowerings push and
/// pop x19 around their use instead.
fn x19_overwritten(func: &FunctionSsa, fixed: super::FixedRegs) -> bool {
    use crate::c5::op::Intrinsic as I;
    func.insts.iter().any(|inst| match inst {
        Inst::Intrinsic { kind, .. } => {
            I::from_i64(*kind).is_some_and(|k| matches!(k, I::SetjmpAArch64 | I::LongjmpAArch64))
        }
        Inst::InlineAsm { asm, args } => {
            asm.clobber_regs & (1 << 19) != 0
                || asm_operand_regs(func, asm, args, fixed).map_or(true, |regs| {
                    regs.iter().enumerate().any(|(i, &r)| {
                        r == Some(19)
                            && !matches!(asm.operand_class(i), super::super::ir::AsmConstraint::Fp)
                    })
                })
        }
        _ => false,
    })
}

/// The largest outgoing area the function's body needs at once: the
/// biggest call's argument area (an indirect call's staging cell
/// included) and the binary128 conversion sequences' register borrows.
/// The two never run concurrently, so the maximum covers both; a frame
/// whose sp stays put reserves it once in the prologue
/// (`compute_frame`) and every site addresses its slice at fixed
/// offsets from sp.
pub(super) fn outgoing_bytes(
    func: &FunctionSsa,
    alloc: &Allocation,
    abi: super::Abi,
    variadic_targets: &alloc::collections::BTreeSet<usize>,
    imports: &super::ResolvedImports,
) -> (u32, (u32, u32)) {
    let mut max_out = 0u32;
    let note = |m: &mut u32, n: u32| {
        if n > *m {
            *m = n;
        }
    };
    // The SVE arguments a call passes by reference take copies in the region.
    let copies = core::cell::Cell::new((0u32, 0u32));
    let note_copies = |plan: &super::CallPlan, args: &[u32]| {
        let (z, p) = super::sve::arg_copies(func, plan, args);
        let (mz, mp) = copies.get();
        copies.set((mz.max(z), mp.max(p)));
    };
    let call_scratch = |ops: super::CallSite, callee_variadic: bool, fixed_args: usize| {
        let plan = ops.plan(func, abi, callee_variadic, fixed_args);
        note_copies(&plan, ops.args);
        plan.scratch_bytes
    };
    for block in &func.blocks {
        for v in block.inst_range.clone() {
            let inst = &func.insts[v as usize];
            if super::ssa::emit_common::is_dead_pure(func, v, alloc) {
                continue;
            }
            match inst {
                Inst::Call {
                    target_pc, call, ..
                } => {
                    let CallOperands {
                        arg_aggs,
                        arg_widths,
                        args,
                        fixed_args,
                        fp_arg_mask,
                        ..
                    } = &**call;
                    note(
                        &mut max_out,
                        call_scratch(
                            super::CallSite {
                                args,
                                fp_arg_mask,
                                arg_widths: *arg_widths,
                                arg_aggs,
                                ret_agg: None,
                                ret_slot_off: 0,
                                ends_path: false,
                            },
                            variadic_targets.contains(target_pc),
                            *fixed_args,
                        ),
                    )
                }
                Inst::CallExt {
                    binding_idx, call, ..
                } => {
                    let CallOperands {
                        arg_aggs,
                        arg_widths,
                        args,
                        fp_arg_mask,
                        ..
                    } = &**call;
                    let Some(i) = imports.index_of_binding(*binding_idx) else {
                        continue;
                    };
                    let imp = &imports.imports[i];
                    note(
                        &mut max_out,
                        call_scratch(
                            super::CallSite {
                                args,
                                fp_arg_mask,
                                arg_widths: *arg_widths,
                                arg_aggs,
                                ret_agg: None,
                                ret_slot_off: 0,
                                ends_path: false,
                            },
                            imp.is_variadic,
                            imp.fixed_args,
                        ),
                    );
                }
                Inst::CallIndirect {
                    target,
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
                        ret_agg,
                        ..
                    } = &**call;
                    let ops = super::CallSite {
                        args,
                        fp_arg_mask,
                        arg_widths: *arg_widths,
                        arg_aggs,
                        ret_agg: *ret_agg,
                        ret_slot_off: 0,
                        ends_path: false,
                    };
                    let mut plan = ops.plan(func, abi, *callee_variadic, *fixed_args);
                    note_copies(&plan, args);
                    // Mirror `emit_call_indirect`'s register selection: a
                    // target no register can hold is staged in a cell above
                    // the argument slots.
                    let target_place = place_of(alloc, *target);
                    let in_place = matches!(
                        target_place,
                        Place::IntReg(r) if !matches!(r, 8 | 16 | 17 | 19)
                            && !plan.int_regs_besides(args, *target).any(|p| p == r)
                    );
                    if !in_place {
                        let arg_source_regs: alloc::vec::Vec<u8> = args
                            .iter()
                            .filter_map(|&a| {
                                alloc.places.get(a as usize).and_then(|p| p.int_reg_u8())
                            })
                            .collect();
                        let branch_scratch_free =
                            super::marshal_leaves_branch_scratch(
                                &plan,
                                args,
                                alloc,
                                *callee_variadic,
                            ) && !super::indirect_result_takes_x8(*ret_agg, &func.agg_descs);
                        let free = [16u8, 17]
                            .into_iter()
                            .filter(|_| branch_scratch_free)
                            .chain(super::TARGET_SCRATCH_CANDIDATES.iter().copied())
                            .any(|r| !arg_source_regs.contains(&r) && !abi.fixed_regs.has_gpr(r));
                        if !free {
                            plan.scratch_bytes += 16;
                        }
                    }
                    note(&mut max_out, plan.scratch_bytes);
                }
                Inst::Load {
                    kind: LoadKind::F128,
                    ..
                }
                | Inst::LoadLocal {
                    kind: LoadKind::F128,
                    ..
                } => note(&mut max_out, super::binary128::NARROW_BORROW_BYTES),
                Inst::Store {
                    kind: StoreKind::F128,
                    ..
                }
                | Inst::StoreLocal {
                    kind: StoreKind::F128,
                    ..
                } => note(&mut max_out, super::binary128::WIDEN_BORROW_BYTES),
                _ => {}
            }
        }
    }
    (max_out, copies.get())
}

/// Frame scratch bytes of one inline-asm statement: 8 per operand
/// capture and 8 per saved GP / FP register, from the same
/// `asm_save_masks` the emitter saves by. `None` when the statement
/// stages nothing or its operands do not assign.
pub(super) fn asm_stmt_bytes(
    func: &FunctionSsa,
    alloc: &Allocation,
    fixed: super::FixedRegs,
    asm: &super::super::ir::AsmBlock,
    args: &[u32],
) -> Option<u32> {
    if crate::c5::asm::asm_statement_is_noop(asm, crate::c5::asm::AsmComments::A64)
        || asm_binds_directly(func, asm, args, fixed)
    {
        return None;
    }
    let op_reg = asm_operand_regs(func, asm, args, fixed).ok()?;
    let preserve = alloc.asm_preserve;
    let (used, fp_used) = asm_save_masks(asm, &op_reg, fixed, preserve).ok()?;
    let n_cap: u32 = asm
        .operands
        .iter()
        .zip(&op_reg)
        .filter(|(_, r)| r.is_some())
        .map(|(op, _)| asm_capture_units(op) as u32)
        .sum();
    Some((((n_cap + used.count_ones() + fp_used.count_ones()) * 8) + 15) & !15)
}

/// Capture units (8 bytes each) a register operand stages.
pub(super) fn asm_capture_units(op: &super::super::ir::AsmOperand) -> usize {
    match (op.value, op.is_output && !op.is_rw) {
        (true, true) => 0,
        (true, false) if op.width == 16 => 2,
        _ => 1,
    }
}

/// [`super::ssa::emit_common::asm_scratch_bytes`] of this target's
/// statements.
pub(super) fn asm_scratch_bytes(
    func: &FunctionSsa,
    alloc: &Allocation,
    fixed: super::FixedRegs,
) -> u32 {
    super::ssa::emit_common::asm_scratch_bytes(func, |asm, args| {
        asm_stmt_bytes(func, alloc, fixed, asm, args)
    })
}

/// [`super::ssa::emit_common::asm_region_offset`] of this target's
/// statements.
pub(super) fn asm_region_offset(
    func: &FunctionSsa,
    alloc: &Allocation,
    fixed: super::FixedRegs,
    site: usize,
) -> u32 {
    super::ssa::emit_common::asm_region_offset(func, site, |asm, args| {
        asm_stmt_bytes(func, alloc, fixed, asm, args)
    })
}

/// The operand register assignment one statement's lowering makes; the
/// frame sizing, the allocator's clobber view and the emit all read it.
pub(super) fn asm_operand_regs(
    func: &FunctionSsa,
    asm: &super::super::ir::AsmBlock,
    args: &[u32],
    fixed: super::FixedRegs,
) -> Result<alloc::vec::Vec<Option<u8>>, alloc::string::String> {
    use super::super::ssa::reg_alloc::{NO_FP_SCRATCH, RegBanks};
    let is_fp = |op: &super::super::ir::AsmOperand| {
        matches!(op.constraint, super::super::ir::AsmConstraint::Fp)
    };
    let scratch = match asm.operands.iter().any(is_fp) {
        true => RegBanks::new(crate::c5::codegen::Target::LinuxAarch64, fixed)
            .fp_scratch
            .iter()
            .filter(|&&r| r != NO_FP_SCRATCH)
            .fold(0, |mask, r| mask | 1 << r),
        false => 0,
    };
    super::asm::assign_operand_regs(
        &asm.operands,
        asm.clobber_regs | fixed.kept_gpr(),
        asm.clobber_fp_regs | fixed.fpr | scratch,
        &|i| {
            args.get(i)
                .and_then(|&a| crate::c5::asm::asm_operand_const(func, a))
        },
    )
}

/// The GP / FP register masks a statement saves around its template: the
/// registers it writes -- the clobber list (minus x16 / x17 and bit 31)
/// plus every operand register -- that `preserve` names as holding
/// something across the block. A `w` operand is a scalar of 1 to 8 bytes
/// or a 16-byte vector. A `-ffixed-` register holds nothing of the
/// compiler's and is never saved.
pub(super) fn asm_save_masks(
    asm: &super::super::ir::AsmBlock,
    op_reg: &[Option<u8>],
    fixed: super::FixedRegs,
    preserve: (u32, u32),
) -> Result<(u32, u32), alloc::string::String> {
    use super::super::ir::AsmConstraint;
    let mut used: u32 = asm.clobber_regs & 0x7FFF_FFFF & !0x0003_0000;
    let mut fp_used: u32 = asm.clobber_fp_regs;
    for (i, op) in asm.operands.iter().enumerate() {
        let Some(r) = op_reg[i] else { continue };
        if matches!(asm.operand_class(i), AsmConstraint::Fp) {
            if !matches!(op.width, 1 | 2 | 4 | 8 | 16) {
                return Err(alloc::string::String::from(
                    "aarch64 inline asm: a `w` operand is 1, 2, 4, 8 or 16 bytes",
                ));
            }
            fp_used |= 1 << r;
        } else {
            used |= 1 << r;
        }
    }
    // `preserve` names the registers that hold something across the
    // block (`Allocation::asm_preserve`); the rest hold nothing the body
    // could destroy and lose their save / restore pair.
    used &= preserve.0;
    fp_used &= preserve.1;
    Ok((used & !fixed.gpr, fp_used & !fixed.fpr))
}

/// The GP / SIMD registers one inline-asm site's lowering writes: the
/// clobber list and the operand registers, or the clobber list alone when
/// the operands bind directly. A value live across the site must not sit
/// in one. `(0, 0)` when the statement emits nothing or its operands do
/// not assign, where the site writes nothing the allocator can see.
pub(crate) fn asm_site_write_masks(
    func: &FunctionSsa,
    asm: &super::super::ir::AsmBlock,
    args: &[u32],
    fixed: super::FixedRegs,
) -> (u32, u32) {
    if crate::c5::asm::asm_statement_is_noop(asm, crate::c5::asm::AsmComments::A64) {
        return (0, 0);
    }
    if asm_binds_directly(func, asm, args, fixed) {
        let gpr = asm.clobber_regs & 0x7FFF_FFFF & !0x0003_0000;
        return (gpr & !fixed.gpr, asm.clobber_fp_regs & !fixed.fpr);
    }
    let Ok(op_reg) = asm_operand_regs(func, asm, args, fixed) else {
        return (0, 0);
    };
    asm_save_masks(asm, &op_reg, fixed, (u32::MAX, u32::MAX)).unwrap_or((0, 0))
}

/// Whether a statement's register operands bind to the registers their
/// values are given, as an instruction's do: each is an input value or a
/// value output, none tied, read-write or early-clobbered, the clobbers
/// spare the frame's registers, and scratch outside them can reload every
/// input and hold every output without a register. Such a statement stages
/// nothing and writes only its clobbers. A naked function saves and spills
/// nothing, so it binds whatever a statement clobbers, a memory operand as
/// its address, and takes scratch only for an operand formed at the site.
pub(crate) fn asm_binds_directly(
    func: &FunctionSsa,
    asm: &super::super::ir::AsmBlock,
    args: &[u32],
    fixed: super::FixedRegs,
) -> bool {
    use super::super::ir::AsmConstraint as C;
    // x18, x19, x29, x30, sp, the frame's own: saved around the template.
    const RESERVED: u32 = (1 << 18) | (1 << 19) | (1 << 29) | (1 << 30) | (1 << 31);
    let naked = func.is_naked;
    if !naked
        && (func.has_sp_asm()
            || asm.references_sp()
            || asm.clobber_regs & (RESERVED | fixed.frame) != 0)
    {
        return false;
    }
    let gp_free = [16u32, 17]
        .iter()
        .filter(|&&r| asm.clobber_regs & (1 << r) == 0)
        .count();
    let banks = super::super::ssa::reg_alloc::RegBanks::new(
        crate::c5::codegen::Target::LinuxAarch64,
        fixed,
    );
    let fp_free = banks
        .fp_scratch
        .iter()
        .filter(|&&r| {
            r != super::super::ssa::reg_alloc::NO_FP_SCRATCH && asm.clobber_fp_regs & (1 << r) == 0
        })
        .count();
    let (mut gp_in, mut fp_in) = (0usize, 0usize);
    let (mut gp_out, mut fp_out) = (0usize, 0usize);
    let (mut gp_ec, mut fp_ec) = (0usize, 0usize);
    for (i, op) in asm.operands.iter().enumerate() {
        let arg = args.get(i).copied();
        let addressed = naked && matches!(op.constraint, C::Mem | C::MemBase);
        // An operand that not every register suits takes a staged one.
        if op.fp_regs != crate::c5::ir::FpRegs::Any {
            return false;
        }
        if op.is_output && !addressed {
            if !op.value {
                return false;
            }
            // A read-write operand's register is loaded before the template,
            // so its scratch is one no input shares; a pure early-clobber
            // output (`=&`) also needs a register disjoint from every input.
            let rw = usize::from(op.is_rw);
            let ec = usize::from(!op.is_rw && op.early_clobber);
            match op.constraint {
                C::Reg if op.width <= 8 => {
                    gp_out += 1;
                    gp_in += rw;
                    gp_ec += ec;
                }
                C::Fp if !op.is_rw || op.width <= 8 || op.width == 16 => {
                    fp_out += 1;
                    fp_in += rw;
                    fp_ec += ec;
                }
                _ => return false,
            }
            continue;
        }
        let formed = op.static_arg
            || arg
                .and_then(|a| crate::c5::asm::asm_operand_const(func, a))
                .is_some();
        match op.constraint {
            C::Imm => {}
            C::RegOrImm { reg: None, imm }
                if arg
                    .and_then(|a| crate::c5::asm::asm_operand_const(func, a))
                    .is_some_and(|v| crate::c5::asm::aarch64_imm_alternative_accepts(imm, v)) => {}
            C::Mem | C::MemBase if !addressed => return false,
            C::Reg | C::RegOrImm { reg: None, .. } | C::Mem | C::MemBase => {
                gp_in += usize::from(!naked || formed);
                // A link-time address with an offset forms through a second scratch.
                if op.static_arg
                    && let Some(crate::c5::asm::StaticOperand::Addr { off, .. }) =
                        arg.and_then(|a| crate::c5::asm::asm_operand_static(func, a))
                    && off != 0
                {
                    gp_in += 1;
                }
            }
            C::Fp if !op.static_arg && (op.width <= 8 || op.width == 16) => fp_in += 1,
            _ => return false,
        }
    }
    (gp_in + gp_ec).max(gp_out) <= gp_free && (fp_in + fp_ec).max(fp_out) <= fp_free
}

/// The values a directly bound statement reads or defines in their own
/// registers, which its clobbers must spare.
pub(crate) fn asm_site_bound_values(
    func: &FunctionSsa,
    asm: &super::super::ir::AsmBlock,
    args: &[u32],
    site: u32,
    fixed: super::FixedRegs,
) -> alloc::vec::Vec<u32> {
    use super::super::ir::AsmConstraint as C;
    if crate::c5::asm::asm_statement_is_noop(asm, crate::c5::asm::AsmComments::A64)
        || !asm_binds_directly(func, asm, args, fixed)
    {
        return alloc::vec::Vec::new();
    }
    let mut out: alloc::vec::Vec<u32> = asm
        .operands
        .iter()
        .zip(args)
        .filter(|(op, _)| {
            (!op.is_output || matches!(op.constraint, C::Mem | C::MemBase))
                && !op.static_arg
                && !matches!(op.constraint, C::Imm)
        })
        .map(|(_, &a)| a)
        .collect();
    out.extend(
        func.asm_output_values(site)
            .into_iter()
            .map(|(_, v)| v)
            .filter(|&v| v != super::super::ir::NO_VALUE),
    );
    out
}

/// `reg_alloc::asm_operand_hints` over a staged statement's registers.
pub(crate) fn asm_staged_hints(
    func: &FunctionSsa,
    asm: &super::super::ir::AsmBlock,
    args: &[u32],
    site: u32,
    fixed: super::FixedRegs,
) -> alloc::vec::Vec<(u32, u8)> {
    if crate::c5::asm::asm_statement_is_noop(asm, crate::c5::asm::AsmComments::A64)
        || asm_binds_directly(func, asm, args, fixed)
    {
        return alloc::vec::Vec::new();
    }
    let Ok(op_reg) = asm_operand_regs(func, asm, args, fixed) else {
        return alloc::vec::Vec::new();
    };
    super::super::ssa::reg_alloc::asm_operand_hints(func, asm, args, site, &op_reg)
}

/// The Windows-on-ARM64 integer register save area: x0..x7 at an 8-byte
/// stride above the saved fp/lr, whose top edge meets the incoming stack.
pub(super) const WIN_ARM64_GR_SAVE_BYTES: u32 = 64;

/// A variadic callee under the Microsoft ARM64 convention: named and
/// variadic arguments alike ride x0..x7 then the stack. Among the
/// aarch64 targets only Windows sets `variadic_int_only`.
pub(super) fn win_arm64_variadic_callee(func: &FunctionSsa, abi: super::Abi) -> bool {
    debug_assert!(
        !abi.variadic_int_only || matches!(abi.arch, super::Arch::Aarch64 | super::Arch::X86_64),
        "variadic_int_only is a Windows (aarch64 or x86_64) property"
    );
    func.is_variadic && abi.win_arm64_variadic()
}

/// The AAPCS64 register save area (Appendix B): x0..x7 at 8 bytes each,
/// then q0..q7 at 16 bytes each, 192 bytes above the saved fp/lr.
pub(super) const AARCH64_GR_SAVE_BYTES: u32 = 8 * 8;

const AARCH64_VR_SAVE_BYTES: u32 = 8 * 16;

pub(super) const AARCH64_VA_SAVE_BYTES: u32 = AARCH64_GR_SAVE_BYTES + AARCH64_VR_SAVE_BYTES;

/// A variadic callee under plain AAPCS64 (Linux): both argument-register
/// banks then the stack. macOS sets `variadic_on_stack` and Windows
/// `variadic_int_only`; this is the remaining target.
pub(super) fn aarch64_host_variadic_callee(func: &FunctionSsa, abi: super::Abi) -> bool {
    func.is_variadic
        && matches!(abi.arch, super::Arch::Aarch64)
        && !abi.variadic_on_stack
        && !abi.variadic_int_only
}

/// Whether the callee spills its named parameters into c5 cdecl cells
/// through the per-parameter prologue path: every non-variadic callee,
/// and the macOS variadic ABI, whose named arguments arrive in registers.
/// The Windows and Linux variadic callees read theirs from their register
/// save areas.
pub(super) fn spills_named_params_on_entry(func: &FunctionSsa, abi: super::Abi) -> bool {
    !func.is_variadic || abi.variadic_on_stack
}

/// Incoming placement per declared parameter, from `plan_call_args`;
/// empty for a callee outside the cell-spill path. The int and FP
/// argument-register banks are independent (AAPCS64 6.4.1).
pub(super) fn param_placements(
    func: &FunctionSsa,
    abi: super::Abi,
) -> alloc::vec::Vec<super::ArgPlacement> {
    if !spills_named_params_on_entry(func, abi) || func.n_params == 0 {
        return alloc::vec::Vec::new();
    }
    super::ssa::emit_common::param_placements_common(func, abi)
}

pub(super) fn va_named_plan(func: &FunctionSsa, abi: super::Abi) -> super::CallPlan {
    let named = super::named_args(abi, true, func.n_params, func.n_params);
    super::ssa::emit_common::param_plan(func, abi, named)
}

/// fp-relative offset of the memory the body reads parameter `i` from.
/// A register-carried parameter takes a 16-byte cell inside the frame at
/// [`Frame::param_cells_off`], the cells in placement order; a
/// stack-passed one is read where the caller left it, at `[fp + 16 + off]`
/// (AAPCS64 6.4.2). A host variadic callee's named parameter comes from
/// its register save area instead.
pub(super) fn param_home_off(i: usize, func: &FunctionSsa, frame: Frame) -> i64 {
    use super::ArgPlacement as P;
    let abi = frame.abi;
    if let Some(off) = va_named_home_off(i, func, abi) {
        return off;
    }
    let placements = param_placements(func, abi);
    let Some(&p) = placements.get(i) else {
        unreachable!("ICE: parameter {i} has no placement");
    };
    match p {
        P::Stack(off) | P::StructStack { off, .. } => {
            (if frame.omit_fp { 0 } else { 16 }) + off as i64
        }
        _ => {
            let cell = placements[..i]
                .iter()
                .filter(|q| register_carried(q))
                .count() as i64;
            frame.param_cells_off + 16 * cell
        }
    }
}

/// A placement that arrives in a register rather than on the incoming
/// stack.
fn register_carried(p: &super::ArgPlacement) -> bool {
    !matches!(
        p,
        super::ArgPlacement::Stack(_) | super::ArgPlacement::StructStack { .. }
    )
}

/// The register save area slot a host variadic callee reads named
/// parameter `i` from, or `None` for a callee that homes its parameters
/// itself. The area sits above the saved fp/lr: Windows on ARM64 keeps
/// x0..x7 at an 8-byte stride, AAPCS64 (Appendix B) the general bank at
/// `[fp + 16]` and the vector bank at `[fp + 80]`, with a named
/// parameter past the registers on the incoming stack above the area.
fn va_named_home_off(i: usize, func: &FunctionSsa, abi: super::Abi) -> Option<i64> {
    use super::ArgPlacement as P;
    let win = win_arm64_variadic_callee(func, abi);
    if !win && !aarch64_host_variadic_callee(func, abi) {
        return None;
    }
    let stack = 16
        + if win {
            WIN_ARM64_GR_SAVE_BYTES
        } else {
            AARCH64_VA_SAVE_BYTES
        } as i64;
    let vector = |r: u8| 16 + AARCH64_GR_SAVE_BYTES as i64 + r as i64 * 16;
    Some(match va_named_plan(func, abi).placements[i] {
        P::Stack(off) | P::StructStack { off, .. } => stack + off as i64,
        P::FpReg(r) => vector(r),
        P::StructRegs { regs, .. } if regs[0].is_fp => vector(regs[0].reg),
        P::StructRegs { regs, .. } => 16 + regs[0].reg as i64 * 8,
        P::IntReg(r) | P::StructSplit { reg: r, .. } => 16 + r as i64 * 8,
        P::PredReg(_) => unreachable!("ICE: a variadic definition takes no SVE parameter"),
    })
}

/// `mask[i]`: parameter `i` is a register-passed scalar read only through
/// a surviving `Inst::ParamRef`, so the memory home the prologue would
/// fill is unobserved and no cell is reserved for it (C99 6.2.4p2). Empty
/// for a callee that reads its named parameters from a register save area.
pub(super) fn param_elidable_mask(
    func: &FunctionSsa,
    alloc: &Allocation,
    abi: super::Abi,
) -> alloc::vec::Vec<bool> {
    param_home_masks(func, alloc, abi).0
}

/// `mask[i]`: the prologue's store of parameter `i` into its home has no
/// reader -- the home is unobserved, or the body writes the same cell at
/// the declared width before any read of it. The second case leaves the
/// cell observed, so `param_cells_bytes` and `param_home_needed` keep
/// reading [`param_elidable_mask`].
pub(super) fn param_home_store_dead(
    func: &FunctionSsa,
    alloc: &Allocation,
    abi: super::Abi,
) -> alloc::vec::Vec<bool> {
    param_home_masks(func, alloc, abi).1
}

/// [`super::ssa::emit_common::param_home_masks`] of the AArch64
/// placements. An SVE value is read through its `ParamRef` alone, its cell
/// never.
fn param_home_masks(
    func: &FunctionSsa,
    alloc: &Allocation,
    abi: super::Abi,
) -> (alloc::vec::Vec<bool>, alloc::vec::Vec<bool>) {
    let placements = param_placements(func, abi);
    if placements.is_empty() {
        return (alloc::vec::Vec::new(), alloc::vec::Vec::new());
    }
    super::ssa::emit_common::param_home_masks(func, alloc, &placements, |i| {
        super::sve::sve_param(func, i).then_some((true, true))
    })
}

/// Bytes of the parameter cell region: one cell per register-carried
/// parameter, reserved once some register scalar's home store survives so
/// the cells keep their offsets, and nothing when every one of them is
/// elidable.
fn param_cells_bytes(func: &FunctionSsa, alloc: &Allocation, abi: super::Abi) -> u32 {
    let placements = param_placements(func, abi);
    let elidable = param_elidable_mask(func, alloc, abi);
    let any_needed = placements.iter().enumerate().any(|(i, p)| {
        matches!(
            p,
            super::ArgPlacement::IntReg(_) | super::ArgPlacement::FpReg(_)
        ) && !elidable[i]
    });
    if !any_needed {
        return 0;
    }
    16 * placements.iter().filter(|p| register_carried(p)).count() as u32
}

/// [`super::ssa::emit_common::param_home_needed`] of this target's
/// placements.
fn param_home_needed(func: &FunctionSsa, alloc: &Allocation, abi: super::Abi) -> bool {
    let elidable = param_elidable_mask(func, alloc, abi);
    super::ssa::emit_common::param_home_needed(&param_placements(func, abi), &elidable)
}

/// [`super::ssa::emit_common::frame_stack`] of this target's frame, whose
/// record is 16 bytes; nothing for a function that sets up no frame.
pub(super) fn frame_stack(
    func: &FunctionSsa,
    frame: Frame,
    alloc: &Allocation,
) -> super::ssa::emit_common::FrameStack {
    if func.is_naked || is_full_leaf(frame, alloc) {
        return Default::default();
    }
    let realign = (frame.realign_align, frame.realign_region_bytes);
    let record = if frame.omit_fp { 0 } else { 16 };
    super::ssa::emit_common::frame_stack(frame.parts, record, realign)
}

/// A function with no call, no frame, no parameter read from memory and no
/// callee-saved register skips the frame record and returns off the
/// caller's lr. A pointerless frame reads stack parameters straight off sp.
pub(super) fn is_full_leaf(frame: Frame, alloc: &Allocation) -> bool {
    if frame.frame_bytes != 0
        || frame.va_save_bytes != 0
        || (frame.param_home_needed && !frame.omit_fp)
        || frame.uses_x19
    {
        return false;
    }
    // Realigning sp or reserving the VL-scaled region needs fp to restore
    // it on exit.
    if frame.realign_align != 0 || frame.sve_region_vls() != 0 {
        return false;
    }
    if !alloc.gpr_used.is_empty() || !alloc.fp_used.is_empty() {
        return false;
    }
    !frame.keeps_record
}

/// Whether the prologue saves and the epilogue restores `x30` (lr).
pub(super) fn saves_lr(frame: Frame, alloc: &Allocation) -> bool {
    !is_full_leaf(frame, alloc) && (!frame.omit_fp || frame.keeps_record)
}

/// True when the function body has at least two live binary128 conversions in
/// either direction, so sharing one `bl`-called helper sequence pays for
/// saving `x30`.
fn shares_binary128_helper(func: &FunctionSsa, alloc: &Allocation) -> bool {
    let (mut loads, mut stores) = (0u32, 0u32);
    for block in &func.blocks {
        for v in block.inst_range.clone() {
            if super::ssa::emit_common::is_dead_pure(func, v, alloc) {
                continue;
            }
            match func.insts[v as usize] {
                Inst::Load {
                    kind: LoadKind::F128,
                    ..
                }
                | Inst::LoadLocal {
                    kind: LoadKind::F128,
                    ..
                } => {
                    loads += 1;
                    if loads >= 2 {
                        return true;
                    }
                }
                Inst::Store {
                    kind: StoreKind::F128,
                    ..
                }
                | Inst::StoreLocal {
                    kind: StoreKind::F128,
                    ..
                } => {
                    stores += 1;
                    if stores >= 2 {
                        return true;
                    }
                }
                _ => {}
            }
        }
    }
    false
}

/// Whether the function signs its return address under
/// `-mbranch-protection=pac-ret`: `paciasp` before the first sp move and
/// `autiasp` after the last sp restore, the window in which sp -- the
/// modifier -- holds its entry value. A full leaf stores no return
/// address, so it signs only under `pac-ret+leaf`; a `TailExt` forwarder
/// runs no epilogue and never signs.
pub(super) fn signs_return_address(
    func: &FunctionSsa,
    frame: Frame,
    alloc: &Allocation,
    abi: super::Abi,
) -> bool {
    abi.hardening.pac_ret
        && !func.is_naked
        && (abi.hardening.pac_ret_leaf || !is_full_leaf(frame, alloc))
        && !func
            .blocks
            .iter()
            .any(|b| matches!(b.terminator, Terminator::TailExt(_)))
}

/// Whether the body writes x19, the emitter's third integer scratch: a
/// modulo or a cursor `va_arg` whose operands leave neither of the pair
/// free, and the inline setjmp / longjmp. x19 is callee-saved and outside
/// the allocator's banks, so no save list names it. Each case asks the
/// lowering's own register choice, over the instructions the emit walks.
fn writes_x19(func: &FunctionSsa, alloc: &Allocation, abi: super::Abi) -> bool {
    use crate::c5::op::Intrinsic as I;
    let scratch = ScratchPool::new();
    let place = |v: u32| place_of(alloc, v);
    func.blocks
        .iter()
        .flat_map(|b| b.inst_range.clone())
        .any(|v| {
            let inst = &func.insts[v as usize];
            if super::ssa::emit_common::is_dead_pure(func, v, alloc) {
                return false;
            }
            match inst {
                Inst::Binop {
                    op: BinOp::Mod | BinOp::Modu,
                    lhs,
                    rhs,
                } => mod_takes_third_scratch(place(v), place(*lhs), place(*rhs), &scratch),
                Inst::Intrinsic { kind, args } => match I::from_i64(*kind) {
                    Some(I::SetjmpAArch64 | I::LongjmpAArch64) => true,
                    Some(I::VaArg) if !abi.aarch64_host_variadic() => {
                        args.first().is_some_and(|&ap| {
                            va_arg_cursor_takes_third_scratch(place(ap), place(v), &scratch)
                        })
                    }
                    _ => false,
                },
                _ => false,
            }
        })
}

/// [`Frame::count_fp`].
fn count_fp_register(
    func: &FunctionSsa,
    alloc: &Allocation,
    abi: super::Abi,
    target: Target,
) -> Option<u8> {
    let counts = func.insts.iter().any(|i| {
        matches!(
            i,
            Inst::BitCount {
                op: BitCountOp::Popcount,
                ..
            }
        )
    });
    (counts && !abi.no_fp_regs)
        .then(|| super::ssa::reg_alloc::free_fp_register(func, alloc, target, abi.fixed_regs))
        .flatten()
}

/// The emitter's scratch registers: x16 (IP0) and x17 (IP1), which
/// AAPCS64 reserves for intra-procedure use, outside the allocator's
/// banks, and x19 for the lowerings the pair cannot serve.
pub(super) struct ScratchPool {
    pub(super) primary: Reg,
    pub(super) secondary: Reg,
    /// [`Self::third`] was taken, for the check against `Frame::uses_x19`.
    third_taken: core::cell::Cell<bool>,
}

impl ScratchPool {
    pub(super) fn new() -> Self {
        Self {
            primary: Reg(16),
            secondary: Reg(17),
            third_taken: core::cell::Cell::new(false),
        }
    }

    /// x19. The frame saves it for exactly the functions [`writes_x19`]
    /// names, so a lowering reaching here outside them would return with
    /// the caller's x19 destroyed.
    pub(super) fn third(&self, frame: Frame) -> Reg {
        assert!(
            frame.uses_x19,
            "ICE: x19 taken in a frame that does not save it"
        );
        self.third_taken.set(true);
        Reg(19)
    }

    pub(super) fn third_taken(&self) -> bool {
        self.third_taken.get()
    }
}
