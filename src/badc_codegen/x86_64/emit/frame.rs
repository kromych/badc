use super::*;

/// Per-function stack-frame layout. Every region is an explicit byte
/// count, 16-aligned at each boundary, so the prologue and the epilogue
/// read the same values.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Frame {
    /// Total frame the prologue allocates: locals + parameter cells +
    /// allocator spills + saved callee-saved registers + any register-save
    /// area.
    pub frame_bytes: u32,
    /// Byte distance from the frame base down to the allocator spill region.
    pub alloc_spill_base: u32,
    /// The register-carried parameters, by their order among them, that
    /// keep a cell ([`param_cells`]), each 16 bytes, packed in that order.
    pub param_cells: u64,
    /// rbp-relative offset of the lowest parameter cell; 0 when the region
    /// is empty.
    pub param_cells_off: i32,
    /// Some parameter is read from memory -- a cell, the Win64 home area or
    /// the incoming stack -- through rbp, so the function keeps a frame.
    pub param_home_needed: bool,
    /// rbp-relative base of the System V register save area; 0 when unused.
    pub va_reg_save_off: i32,
    /// Win64: bytes of the callee-saved block directly below the saved
    /// rbp, the pushed GPRs, a pad to 16 and the xmm saves at its bottom,
    /// which `UNWIND_INFO` describes; every region below shifts by it. With
    /// no frame pointer ([`Frame::saves_first`]) the first push takes the
    /// saved rbp's place, so the block holds the pushes past it. 0 on System
    /// V, whose saves sit at the frame bottom.
    pub saves_top: u32,
    /// rbp-relative base of the inline-asm scratch region (operand captures
    /// plus register saves); 0 when the function has no inline asm. Frame
    /// storage rather than pushes: a setjmp-style template may save rsp and
    /// be resumed later by a longjmp-style one after the memory below rsp
    /// was reused, so nothing the block needs afterwards may live there.
    /// A statement whose template writes rbp addresses it through rsp
    /// instead, at `[rsp + frame_bytes + asm_scratch_off]`.
    pub asm_scratch_off: i32,
    /// rsp does not keep its prologue value across the body: it moves at
    /// run time (`alloca` / C99 6.7.6.2 VLA), the prologue realigns it for an
    /// automatic object aligned above 16, or an inline asm statement may leave
    /// it moved (`AsmBlock::may_move_sp`), as a stack switch does. Spill slots
    /// are addressed through rbp and the epilogue takes rsp from rbp, ahead of
    /// rsp-relative restores where there are any; a full leaf returns with rsp
    /// where its asm left it.
    pub dynamic_sp: bool,
    /// Alignment the prologue forces on rsp for automatic objects aligned
    /// above 16 (C11 6.7.5), a power of two > 16, or 0 when none. The
    /// realigned region sits below the static frame; the objects live at
    /// `[rsp + region_off]`.
    pub realign_align: u32,
    /// The register holding the realigned rsp in its place where rsp moves.
    pub region_base: Option<u8>,
    /// Byte size of the realigned region, a multiple of 16.
    pub realign_region_bytes: u32,
    /// What rsp is a multiple of ahead of each call's window: 16, or the
    /// alignment that a stack argument needs ([`super::CallPlan::sp_align`]).
    pub sp_align: u32,
    /// Bytes reserved directly below the frame base for the stack-protector
    /// canary, 0 when the function is unprotected. Counted in `frame_bytes`
    /// and in `alloc_spill_base`; every local slot sits below the region, so
    /// the canary is between the locals and the saved return address.
    pub canary_bytes: u32,
    /// rbp-relative byte offset (negative) of the over-aligned region when the
    /// region alignment is exactly 16, or 0 when none. rbp and every frame
    /// region above it are 16-byte multiples, so the region base is 16-aligned
    /// with no rsp move; its bytes are counted in `frame_bytes` and the
    /// objects live at `[rbp + align_region_off + region_off]`.
    pub align_region_off: i64,
    /// The body makes a call or holds an intrinsic whose lowering needs the
    /// frame record (`body_keeps_frame_record`).
    pub keeps_record: bool,
    /// Registers `-ffixed-` keeps out of every scratch pick.
    pub fixed_regs: super::FixedRegs,
    /// Volatile GPRs used by this body, before protecting the result.
    pub zero_gprs: u32,
    /// Includes any scratch register the instruction encoder may take.
    pub volatile_gprs: u32,
    /// The FP scratch xmm registers, outside the allocator's banks; see
    /// `RegBanks::fp_scratch`.
    pub fp_scratch: [u8; super::ssa::reg_alloc::FP_SCRATCH_COUNT],
    /// The body holds 256- or 512-bit values, so a `vzeroupper` precedes
    /// each call and return: the legacy SSE code on either side would
    /// otherwise carry the upper halves as a dependency.
    pub wide_regs: bool,
    /// The regions `frame_bytes` sums.
    pub parts: super::ssa::emit_common::FrameStack,
    /// The function keeps no frame pointer ([`frame_pointer_free`]): rbp is a
    /// callee-saved register, and the frame is addressed from rsp
    /// ([`Frame::fp_addr`]).
    pub omit_fp: bool,
    /// Code may store below rsp ([`super::Abi::red_zone`]).
    pub red_zone: bool,
    /// A frame with no pointer that holds the callee-saved pushes alone, in
    /// a body that makes no call, which needs no 16-byte rsp: the prologue
    /// allocates nothing ([`Frame::sp_alloc`]).
    pub pushes_alone: bool,
    /// The bytes the callee-saved pushes take, the area for them in
    /// `frame_bytes` rounded up to 16.
    pub pushed: u32,
    /// The outgoing-argument area at the bottom of the frame, part of
    /// `frame_bytes`: the largest stack-argument window of its calls, which
    /// store their arguments there with rsp left in place. A frame with no
    /// pointer has one below its pushes, and so does a framed Win64 frame
    /// whose rsp no allocation moves.
    pub out: u32,
    /// The keep slots ([`super::keep`]) a frame with no pointer and no red
    /// zone reserves, slot `k` at bit `k`: the ones its lowerings take,
    /// packed in slot order above the outgoing area and the System V saves.
    pub keep: u32,
    /// The spill region holds the two slots a borrowed scratch register
    /// keeps its value in (`reg_alloc::ScratchSites::borrow_slot`).
    pub borrow_area: bool,
    /// The callee-saved pushes come first and one allocation below them,
    /// then the xmm saves into it, so that each exit is `add rsp`, the pops
    /// and `ret` or `jmp`, the only epilogue the Win64 unwinder recognizes
    /// (Microsoft, "x64 exception handling"): a Win64 frame with no pointer.
    pub saves_first: bool,
}

impl Frame {
    /// Bytes between rbp and the first local: the Win64 save block, then the
    /// canary region.
    pub(crate) fn locals_shift(&self) -> u32 {
        self.saves_top + self.canary_bytes
    }

    /// rbp-relative offset of the canary slot, the top of its region.
    pub(super) fn canary_slot_off(&self) -> i32 {
        super::ssa::emit_common::CANARY_SLOT_OFF - self.saves_top as i32
    }

    /// `(base, disp)` of the frame byte `off` from rbp: through rbp, or with
    /// no frame pointer through rsp, [`Frame::sp_to_fp`] below rbp's place.
    pub(crate) fn fp_addr(&self, off: i32) -> (Reg, i32) {
        let (base, disp) = self.fp_addr64(i64::from(off));
        (base, disp as i32)
    }

    /// [`Frame::fp_addr`] at 64 bits.
    pub(crate) fn fp_addr64(&self, off: i64) -> (Reg, i64) {
        if self.omit_fp {
            (Reg::RSP, off + self.sp_to_fp())
        } else {
            (Reg::RBP, off)
        }
    }

    /// In a frame with no pointer, how far above rsp rbp would stand.
    fn sp_to_fp(&self) -> i64 {
        match self.pushes_alone {
            true => i64::from(self.pushed) - 8,
            false => i64::from(self.frame_bytes),
        }
    }

    /// What the prologue of a frame with no pointer subtracts from rsp
    /// besides the `pushed` bytes of pushes: the frame below rbp's place and
    /// the 8 bytes `push rbp` would take, less the pushes, and less the
    /// outgoing area where it follows them; or nothing.
    pub(crate) fn sp_alloc(&self, pushed: u32) -> u32 {
        match (self.pushes_alone, self.saves_first) {
            (true, _) => 0,
            (false, true) => self.frame_bytes + 8 - pushed,
            (false, false) => self.frame_bytes - self.out - pushed + 8,
        }
    }

    /// rsp displacement of keep slot `k` in the keep area.
    pub(crate) fn keep_disp(&self, k: i32) -> i32 {
        let saves = match self.saves_first {
            true => 0,
            false => self.parts.saved_regs,
        };
        let below = self.keep & ((1u32 << k) - 1);
        (self.out + saves + 8 * below.count_ones()) as i32
    }
}

/// Whether `func` keeps no frame pointer under `-fomit-frame-pointer`,
/// decided ahead of the allocation, which then gives rbp out as a
/// callee-saved register: on System V ELF and on Win64, a body that keeps
/// rsp where its prologue left it, so every frame region is addressed from
/// rsp and the call-frame information and the unwind codes follow rsp
/// through the prologue and the epilogues alone; a lowering keeps what it
/// borrows in keep slots ([`super::keep`]), in the red zone where there is
/// one and else in the frame, and a call places its stack arguments in the
/// frame's outgoing area ([`Frame::out`]). Left with one: an rsp the
/// body moves (`alloca`, a realigned region, the `va_arg` and `va_copy`
/// lowerings), a frame read as such (the frame-address intrinsics, a
/// variadic callee's save areas, `-pg`), any asm statement, which may name
/// rbp, `setjmp`, a naked body, `__try`, a foreign convention, and locals
/// or stack arguments past one unprobed allocation step.
pub(crate) fn frame_pointer_free(
    func: &FunctionSsa,
    target: Target,
    native: &super::NativeOptions,
) -> bool {
    use crate::badc_codegen::op::Intrinsic as I;
    let abi = {
        let mut a = target.abi_for(func.conv);
        let entry = super::FunctionEntry::of(func, native);
        a.mcount_frame = entry.profile.is_some_and(|call| call.after_prologue);
        a
    };
    if !matches!(target, Target::ElfX64(_) | Target::PeX64(_))
        || !native.omits_frame_pointer()
        || target.abi_row(func.conv) != target
        || abi.mcount_frame
        || super::ssa::emit_common::uses_dynamic_alloca(func)
        || func.frame_align > 16
        || super::ssa::emit_common::slots16(func.locals.max(0) as u32)
            > super::ssa::emit_common::MAX_UNPROBED_STACK_STEP
        || func.is_naked
        || func.has_returns_twice_call
        || func.has_seh()
        || sysv_variadic_callee(func, abi)
        || win64_variadic_callee(func, abi)
    {
        return false;
    }
    let mut plans = (func.insts.iter()).filter_map(|i| call_plan(func, i, abi, target));
    let most = super::ssa::emit_common::MAX_UNPROBED_STACK_STEP;
    plans.all(|p| p.scratch_bytes <= most && p.sp_align <= 16)
        && func.insts.iter().all(|inst| match inst {
            Inst::InlineAsm { asm, .. } => {
                use super::super::ir::AsmConstraint;
                !asm.may_move_sp(target)
                    && !asm.references_sp()
                    && !asm.references_bp()
                    && asm.clobber_regs & (1 << 5) == 0
                    && !asm.operands.iter().any(|o| {
                        matches!(
                            o.constraint,
                            AsmConstraint::Fixed(5)
                                | AsmConstraint::Bound(4)
                                | AsmConstraint::Bound(5)
                        )
                    })
            }
            Inst::Intrinsic { kind, .. } => {
                I::from_i64(*kind).is_some_and(|i| !intrinsic_keeps_frame(i, abi) && i != I::VaArg)
            }
            _ => true,
        })
}

/// The placement of the arguments of `inst`, a call; `None` for any other
/// instruction.
fn call_plan(
    func: &FunctionSsa,
    inst: &Inst,
    abi: super::Abi,
    target: Target,
) -> Option<super::CallPlan> {
    let call = inst.call_operands()?;
    let abi = match inst {
        Inst::CallExt { .. } => abi,
        _ => super::call::callee_abi(abi, target, call.callee_conv),
    };
    let aggs = super::ssa::emit_common::build_call_aggs(func, &call.args, &call.arg_aggs, abi);
    Some(call.plan(&aggs, abi))
}

/// The widest alignment that a call of `func` needs rsp to have.
fn call_sp_align(func: &FunctionSsa, abi: super::Abi, target: Target) -> u32 {
    if func.agg_descs.iter().all(|d| d.align <= 16) {
        return 16;
    }
    let plans = (func.insts.iter()).filter_map(|i| call_plan(func, i, abi, target));
    plans.map(|p| p.sp_align).max().unwrap_or(16)
}

#[cfg(test)]
pub(crate) fn compute_frame(
    func: &FunctionSsa,
    alloc: &Allocation,
    abi: super::Abi,
    target: Target,
) -> Frame {
    compute_frame_with_tail_calls(func, alloc, abi, target, &[], 0)
}

/// `compute_frame` for a body whose calls at `tail_calls` are tail calls,
/// reserving the keep slots `keep` names where they take frame bytes.
pub(crate) fn compute_frame_with_tail_calls(
    func: &FunctionSsa,
    alloc: &Allocation,
    abi: super::Abi,
    target: Target,
    tail_calls: &[usize],
    keep: u32,
) -> Frame {
    let base = super::ssa::emit_common::compute_frame_base(func, alloc);
    // A site that borrowed a scratch register asks for two more spill slots
    // ([`super::keep::BORROW_AREA`]).
    let borrow_area = keep >> super::keep::BORROW_AREA & 1 != 0;
    let keep = keep & !(1 << super::keep::BORROW_AREA);
    let spills = match borrow_area {
        true => super::ssa::emit_common::slots16(alloc.spill_count + 2),
        false => base.spills,
    };
    let (declared_locals_bytes, alloc_spill_bytes, saved_gpr_bytes) =
        (base.locals, spills, base.saved_gprs);
    // The canary region joins the top of the locals region, so every offset
    // measured down from rbp shifts by it and no other region formula changes.
    let canary_bytes = super::ssa::emit_common::canary_bytes(func, &base, abi.stack_protect);
    // Win64 saves the callee-saved registers above every other region, where
    // the unwind codes reach them (`emit_prologue`). With no frame pointer
    // the first push takes the place `push rbp` would.
    let saved_fpr_bytes = alloc.fp_used.len() as u32 * 16;
    let win64 = matches!(target, Target::PeX64(_));
    let saves_first = win64 && func.frees_rbp;
    let pushed = alloc.gpr_used.len() as u32 * 8;
    let saves_top = match (win64, saves_first) {
        (true, true) => {
            super::ssa::emit_common::align16(pushed.saturating_sub(8)) + saved_fpr_bytes
        }
        (true, false) => saved_gpr_bytes + saved_fpr_bytes,
        (false, _) => 0,
    };
    let locals_bytes = saves_top + declared_locals_bytes + canary_bytes;
    // The parameter cells sit below the locals, whose offsets they leave
    // alone; every region below them shifts by their size.
    let param_cells = param_cells(func, alloc, abi);
    let param_cells_bytes = 16 * param_cells.count_ones();
    let upper_bytes = locals_bytes + param_cells_bytes;
    // A System V variadic callee's register save area (ABI 3.5.7) takes the
    // lowest bytes of the frame; the rbp-relative regions above it keep
    // their offsets.
    let va_save_bytes = if sysv_variadic_callee(func, abi) {
        SYSV_REG_SAVE_BYTES
    } else {
        0
    };
    let va_reg_save_off = if va_save_bytes > 0 {
        -((upper_bytes + alloc_spill_bytes + va_save_bytes) as i32)
    } else {
        0
    };
    // The inline-asm scratch region, sized for the largest statement. A
    // naked function has no frame and stages nothing.
    let region_base = super::ssa::emit_common::region_base(func, target, abi.fixed_regs);
    let fixed_regs = super::ssa::emit_common::fixed_for_function(func, target, abi.fixed_regs);
    let asm_bytes = if func.is_naked {
        0
    } else {
        asm_scratch_bytes(func, alloc, fixed_regs, target)
    };
    let asm_scratch_off = if asm_bytes > 0 {
        -((upper_bytes + alloc_spill_bytes + va_save_bytes + asm_bytes) as i32)
    } else {
        0
    };
    // A region aligned to exactly 16 joins the static frame, whose regions
    // above it are all 16-byte multiples; above 16 the prologue realigns rsp
    // instead.
    let region_bytes = func.realign_region_bytes.max(0) as u32;
    let static_region_bytes = base.static_region;
    let bottom_saves = match win64 {
        true => 0,
        false => saved_gpr_bytes + saved_fpr_bytes,
    };
    let frame_bytes = upper_bytes
        + alloc_spill_bytes
        + bottom_saves
        + va_save_bytes
        + asm_bytes
        + static_region_bytes;
    // An automatic object aligned above 16 lives in a realigned region below
    // the static frame, addressed through rsp; the frame is then dynamic-sp
    // (C11 6.7.5). A stack argument aligned above 16 realigns rsp as well.
    let sp_align = call_sp_align(func, abi, target);
    let realign_align = match sp_align.max(func.frame_align.max(0) as u32) {
        a if a > 16 => a,
        _ => 0,
    };
    let (volatile_gprs, zero_gprs) = if abi.hardening.zero_call_used_gprs && !func.is_naked {
        super::ssa::reg_alloc::used_volatile_gprs(
            func,
            alloc,
            target,
            fixed_regs,
            &param_home_store_dead(func, alloc, abi),
        )
    } else {
        (0, 0)
    };
    let mut frame = Frame {
        zero_gprs,
        volatile_gprs,
        frame_bytes,
        alloc_spill_base: upper_bytes,
        canary_bytes,
        keeps_record: super::ssa::emit_common::body_keeps_frame_record(
            func,
            target,
            tail_calls,
            |i| intrinsic_keeps_frame(i, abi),
        ),
        fixed_regs,
        fp_scratch: alloc.fp_scratch,
        wide_regs: (0..func.insts.len() as u32).any(|v| is_wide_code(func, alloc, v)),
        parts: super::ssa::emit_common::FrameStack {
            record: 0,
            locals: declared_locals_bytes,
            param_cells: param_cells_bytes,
            spills: alloc_spill_bytes,
            saved_regs: saves_top + bottom_saves,
            va_save: va_save_bytes,
            asm_scratch: asm_bytes,
            canary: canary_bytes,
            aligned: static_region_bytes,
            outgoing: 0,
        },
        param_cells,
        param_cells_off: if param_cells_bytes > 0 {
            -(upper_bytes as i32)
        } else {
            0
        },
        param_home_needed: param_home_needed(func, alloc, abi),
        va_reg_save_off,
        saves_top,
        asm_scratch_off,
        dynamic_sp: super::ssa::emit_common::uses_dynamic_alloca(func) || realign_align > 0,
        realign_align,
        region_base,
        realign_region_bytes: if func.frame_align > 16 {
            region_bytes
        } else {
            0
        },
        sp_align,
        omit_fp: false,
        red_zone: abi.red_zone,
        pushes_alone: false,
        pushed,
        out: 0,
        keep: 0,
        borrow_area,
        saves_first: false,
        align_region_off: if static_region_bytes > 0 {
            -((upper_bytes + alloc_spill_bytes + va_save_bytes + asm_bytes + static_region_bytes)
                as i64)
        } else {
            0
        },
    };
    // A full leaf or naked body has nothing to address, no rbp to restore rsp from.
    frame.dynamic_sp |=
        func.has_sp_moving_asm(target) && !func.is_naked && !is_full_leaf(func, frame, alloc, abi);
    if func.frees_rbp && !is_full_leaf(func, frame, alloc, abi) {
        debug_assert!(
            !frame.dynamic_sp
                && (saves_first || (alloc.fp_used.is_empty() && frame.saves_top == 0))
        );
        frame.omit_fp = true;
        frame.saves_first = saves_first;
        let windows = func
            .insts
            .iter()
            .filter_map(|i| call_plan(func, i, abi, target));
        frame.out = windows.map(|p| p.scratch_bytes).max().unwrap_or(0);
        frame.frame_bytes += frame.out;
        frame.parts.outgoing += frame.out;
        if !frame.red_zone {
            let keep_bytes = super::ssa::emit_common::slots16(keep.count_ones());
            frame.keep = keep;
            frame.frame_bytes += keep_bytes;
            frame.parts.spills += keep_bytes;
        }
        // The pushes alone keep rsp 16-byte aligned at a call when they
        // take an odd number of eightbytes past the return address; xmm
        // saves need an allocation to store to.
        frame.pushes_alone = frame.parts.total() == frame.parts.saved_regs
            && alloc.fp_used.is_empty()
            && (!frame.keeps_record || frame.pushed % 16 == 8);
    }
    // Every Win64 call takes a window, its home area at least, so a framed
    // Win64 frame keeps the largest at its bottom too, where no allocation
    // moves rsp between the calls. A tail call takes none.
    if win64 && !frame.omit_fp && !frame.dynamic_sp && !func.is_naked {
        let windows = (func.insts.iter().enumerate())
            .filter(|(pc, _)| !tail_calls.contains(pc))
            .filter_map(|(_, i)| call_plan(func, i, abi, target));
        frame.out = windows.map(|p| p.scratch_bytes).max().unwrap_or(0);
        frame.frame_bytes += frame.out;
        frame.parts.outgoing += frame.out;
    }
    frame
}

/// Bytes of frame scratch one inline-asm statement needs: 16 per saved
/// xmm, 8 per saved GP register. `None` when the statement stages nothing
/// or its operands do not assign.
fn asm_stmt_bytes(
    func: &FunctionSsa,
    alloc: &Allocation,
    fixed: super::FixedRegs,
    target: Target,
    asm: &super::super::ir::AsmBlock,
    args: &[u32],
) -> Option<u32> {
    if crate::badc_codegen::asm::asm_statement_is_noop(
        asm,
        crate::badc_codegen::asm::AsmComments::X86,
    ) || asm_binds_directly(func, asm, args, fixed, target)
    {
        return None;
    }
    let op_reg = asm_operand_regs(func, asm, args, fixed, target).ok()?;
    let preserve = alloc.asm_preserve;
    let (used, fp_used, _) = asm_save_masks_and_stage(asm, &op_reg, fixed, preserve).ok()?;
    Some(fp_used.count_ones() * 16 + used.count_ones() * 8)
}

/// The constant value of operand `i`, if its argument folds to one.
pub(super) fn asm_operand_const_at(func: &FunctionSsa, args: &[u32], i: usize) -> Option<i64> {
    args.get(i)
        .and_then(|&a| crate::badc_codegen::asm::asm_operand_const(func, a))
}

/// [`super::ssa::emit_common::asm_scratch_bytes`] of this target's
/// statements.
pub(super) fn asm_scratch_bytes(
    func: &FunctionSsa,
    alloc: &Allocation,
    fixed: super::FixedRegs,
    target: Target,
) -> u32 {
    super::ssa::emit_common::asm_scratch_bytes(func, |asm, args| {
        asm_stmt_bytes(func, alloc, fixed, target, asm, args)
    })
}

/// [`super::ssa::emit_common::asm_region_offset`] of this target's
/// statements.
pub(super) fn asm_region_offset(
    func: &FunctionSsa,
    alloc: &Allocation,
    fixed: super::FixedRegs,
    target: Target,
    site: usize,
) -> u32 {
    super::ssa::emit_common::asm_region_offset(func, site, |asm, args| {
        asm_stmt_bytes(func, alloc, fixed, target, asm, args)
    })
}

/// The operand register assignment one statement's lowering makes; the
/// frame sizing, the allocator's clobber view and the emit all read it.
pub(super) fn asm_operand_regs(
    func: &FunctionSsa,
    asm: &super::super::ir::AsmBlock,
    args: &[u32],
    fixed: super::FixedRegs,
    target: Target,
) -> Result<alloc::vec::Vec<Option<u8>>, alloc::string::String> {
    use super::super::ir::AsmConstraint;
    super::asm::assign_operand_regs(
        &asm.operands,
        asm.clobber_regs | fixed.kept_gpr(),
        asm.clobber_fp_regs | fixed.fpr,
        asm.late_clobbers,
        &|i| asm_operand_const_at(func, args, i),
        &|i| {
            matches!(asm.operands[i].constraint, AsmConstraint::Mem)
                && args.get(i).is_some_and(|&a| {
                    matches!(
                        crate::badc_codegen::asm::asm_operand_static(func, a),
                        Some(crate::badc_codegen::asm::StaticOperand::Addr { .. })
                    )
                })
        },
        target,
    )
}

/// The GP / FP register masks an inline-asm statement saves around its
/// body, and the register its captures, loads and store-backs stage
/// through. The masks are the registers the statement writes -- the
/// clobber list, the operand registers and the stage -- that `preserve`
/// names as holding something across the block. The stage may not alias
/// an operand register (a `register T v asm("reg")` binding can pin one
/// to any GPR), so it is picked per statement: r10 / r11, else a
/// clobbered non-operand register, else a free allocator-visible
/// register added to the save mask. A `-ffixed-` register is neither
/// staged through nor saved, and neither is rsp: a template that lists it
/// may leave it moved, and the frame follows (`Frame::dynamic_sp`).
pub(super) fn asm_save_masks_and_stage(
    asm: &super::super::ir::AsmBlock,
    op_reg: &[Option<u8>],
    fixed: super::FixedRegs,
    preserve: (u32, u32),
) -> Result<(u32, u32, Reg), alloc::string::String> {
    use super::super::ir::AsmConstraint;
    let mut used = asm.clobber_regs;
    let mut fp_used = asm.clobber_fp_regs;
    // GP registers the stage must avoid: every operand register (bound
    // ones included -- their value is live into and out of the body).
    let mut operand_gp = 0u32;
    for (i, op) in asm.operands.iter().enumerate() {
        let Some(r) = op_reg[i] else { continue };
        if asm.operand_class(i) == AsmConstraint::Fp {
            fp_used |= 1 << r;
            continue;
        }
        operand_gp |= 1 << r;
        if !matches!(op.constraint, AsmConstraint::Bound(_)) {
            used |= 1 << r;
        }
    }
    const STAGE_CANDIDATES: [u8; 14] = [10, 11, 0, 3, 1, 2, 6, 7, 8, 9, 12, 13, 14, 15];
    let free = |r: u8| operand_gp & (1 << r) == 0 && !fixed.has_gpr(r);
    let stage = [10u8, 11]
        .into_iter()
        .find(|&r| free(r))
        .or_else(|| {
            STAGE_CANDIDATES
                .iter()
                .copied()
                .find(|&r| free(r) && asm.clobber_regs & (1 << r) != 0)
        })
        .or_else(|| STAGE_CANDIDATES.iter().copied().find(|&r| free(r)))
        .ok_or_else(|| {
            alloc::string::String::from("inline asm: no register left for operand staging")
        })?;
    if stage != 10 && stage != 11 && asm.clobber_regs & (1 << stage) == 0 {
        used |= 1 << stage;
    }
    // `preserve` names the registers that hold something across the
    // block (`Allocation::asm_preserve`); the rest hold nothing the body
    // could destroy and lose their save / restore pair.
    used &= preserve.0 & !(1 << Reg::RSP.0);
    fp_used &= preserve.1;
    Ok((used & !fixed.gpr, fp_used & !fixed.fpr, Reg(stage)))
}

/// The GP / FP registers one inline-asm site's lowering writes: the
/// clobber list, and the operand and staging registers or, when the
/// operands bind directly, the reserved scratch. A value live across the
/// site must not sit in one. `(0, 0)` when the statement emits nothing or
/// its operands do not assign, where the site writes nothing the allocator can see.
pub(crate) fn asm_site_write_masks(
    func: &FunctionSsa,
    asm: &super::super::ir::AsmBlock,
    args: &[u32],
    fixed: super::FixedRegs,
    target: Target,
    full: bool,
) -> (u32, u32) {
    if crate::badc_codegen::asm::asm_statement_is_noop(
        asm,
        crate::badc_codegen::asm::AsmComments::X86,
    ) {
        return (0, 0);
    }
    if let Some(shape) = bound_shape(func, asm, args, fixed, target) {
        return (
            (asm.clobber_regs | bound_scratch_reserved(&shape, asm, fixed, full).0) & !fixed.gpr,
            (asm.clobber_fp_regs | shape.fp_named) & !fixed.fpr,
        );
    }
    let Ok(op_reg) = asm_operand_regs(func, asm, args, fixed, target) else {
        return (0, 0);
    };
    match asm_save_masks_and_stage(asm, &op_reg, fixed, (u32::MAX, u32::MAX)) {
        Ok((used, fp_used, _)) => (used, fp_used),
        Err(_) => (0, 0),
    }
}

/// A bound statement's operand scratch: r10 and r11, outside the banks,
/// then registers volatile under both x86-64 conventions.
const BOUND_SCRATCH: [u8; 7] = [10, 11, 9, 8, 2, 1, 0];

/// The scratch a bound site reserves ahead of the allocation: from the values
/// live across it, its inputs and its read-write operand, and from its `=`
/// outputs. The floor is the first two of [`BOUND_SCRATCH`] the statement
/// neither clobbers nor `fixed` names, and none; `full`, every scratch its
/// operands can need ([`BoundShape::gp_need`], [`BoundShape::gp_in_need`]).
fn bound_scratch_reserved(
    shape: &BoundShape,
    asm: &super::super::ir::AsmBlock,
    fixed: super::FixedRegs,
    full: bool,
) -> (u32, u32) {
    let mask = |need: usize| {
        bound_gp_scratch(asm, fixed, need)
            .iter()
            .fold(0u32, |m, &r| m | 1 << r)
    };
    match full {
        true => (mask(shape.gp_need().max(2)), mask(shape.gp_in_need())),
        false => (mask(2), 0),
    }
}

/// [`BOUND_SCRATCH`] less the statement's clobbers and the `fixed` registers:
/// what a bound statement's lowering may write besides its operands.
pub(crate) fn bound_scratch_candidates(
    asm: &super::super::ir::AsmBlock,
    fixed: super::FixedRegs,
) -> u32 {
    bound_gp_scratch(asm, fixed, usize::MAX)
        .iter()
        .fold(0u32, |m, &r| m | 1 << r)
}

/// The register operands of a statement whose operands bind directly.
pub(super) struct BoundShape {
    gp_in: usize,
    fp_in: usize,
    gp_out: usize,
    fp_out: usize,
    /// The read-write value output, `Some(true)` for an `x` one.
    rw: Option<bool>,
    /// The vector registers that inputs name, each for itself.
    fp_named: u32,
}

impl BoundShape {
    /// One scratch for the read-write output (its own or a displaced
    /// input's), then one per input or `=` output, which may share.
    pub(super) fn gp_need(&self) -> usize {
        usize::from(self.rw == Some(false)) + self.gp_in.max(self.gp_out)
    }

    /// The inputs' and the read-write output's part, which no `=` output shares.
    fn gp_in_need(&self) -> usize {
        usize::from(self.rw == Some(false)) + self.gp_in
    }

    pub(super) fn fp_need(&self) -> usize {
        usize::from(self.rw == Some(true)) + self.fp_in.max(self.fp_out)
    }
}

/// The shape of a statement whose register operands bind to their values'
/// registers, as an instruction's do, or `None`: each operand is an
/// immediate, an `r` or `x` input value, an input in the vector register that
/// it alone names, or a value output, one of them at most read-write, none `&`
/// or segment-qualified; the clobbers spare rsp, rbp and the frame's own
/// register; and the scratch outside them can hold every operand that has no
/// register.
pub(super) fn bound_shape(
    func: &FunctionSsa,
    asm: &super::super::ir::AsmBlock,
    args: &[u32],
    fixed: super::FixedRegs,
    target: Target,
) -> Option<BoundShape> {
    use super::super::ir::{AsmConstraint as C, AsmSeg};
    const RESERVED: u32 = (1 << 4) | (1 << 5);
    if func.has_sp_asm() || asm.clobber_regs & (RESERVED | fixed.frame) != 0 {
        return None;
    }
    let mut shape = BoundShape {
        gp_in: 0,
        fp_in: 0,
        gp_out: 0,
        fp_out: 0,
        rw: None,
        fp_named: 0,
    };
    for (i, op) in asm.operands.iter().enumerate() {
        // A segment-qualified operand, or one that needs one of some general registers.
        if op.seg != AsmSeg::None || op.regs != 0 && op.constraint != C::Fp {
            return None;
        }
        if op.regs != 0 {
            let is_input = !op.is_output && op.value && op.width >= 16 && !op.static_arg;
            let taken = asm.clobber_fp_regs | fixed.fpr | shape.fp_named;
            if !is_input || op.regs.count_ones() != 1 || taken & op.regs != 0 {
                return None;
            }
            shape.fp_named |= op.regs;
            continue;
        }
        if op.is_output {
            if !op.value || op.early_clobber || (op.is_rw && shape.rw.is_some()) {
                return None;
            }
            let fp = match op.constraint {
                C::Reg if op.width <= 8 => false,
                C::Fp if op.width >= 16 => true,
                _ => return None,
            };
            if op.is_rw {
                shape.rw = Some(fp);
            } else if fp {
                shape.fp_out += 1;
            } else {
                shape.gp_out += 1;
            }
            continue;
        }
        match op.constraint {
            C::Imm => {}
            C::RegOrImm { reg: None, imm }
                if asm_operand_const_at(func, args, i).is_some_and(|v| {
                    crate::badc_codegen::asm::x86_imm_alternative_accepts(imm, v)
                }) => {}
            C::Reg | C::RegOrImm { reg: None, .. } if op.width <= 8 => shape.gp_in += 1,
            C::Fp if op.value && op.width >= 16 && !op.static_arg => shape.fp_in += 1,
            _ => return None,
        }
    }
    let gp = bound_gp_scratch(asm, fixed, shape.gp_need()).len();
    let fp = bound_fp_scratch(asm, fixed, target);
    let is_named = |r: &u8| shape.fp_named & (1 << r) != 0;
    (gp >= shape.gp_need() && fp.len() >= shape.fp_need() && !fp.iter().any(is_named))
        .then_some(shape)
}

/// The first `need` of [`BOUND_SCRATCH`] the statement neither clobbers
/// nor `fixed` names.
pub(super) fn bound_gp_scratch(
    asm: &super::super::ir::AsmBlock,
    fixed: super::FixedRegs,
    need: usize,
) -> alloc::vec::Vec<u8> {
    BOUND_SCRATCH
        .iter()
        .copied()
        .filter(|&r| asm.clobber_regs & (1 << r) == 0 && !fixed.has_gpr(r))
        .take(need)
        .collect()
}

/// The FP scratch outside the clobber list: the two reload registers, which
/// a function with vector work saves where they are callee-saved.
pub(super) fn bound_fp_scratch(
    asm: &super::super::ir::AsmBlock,
    fixed: super::FixedRegs,
    target: Target,
) -> alloc::vec::Vec<u8> {
    super::ssa::reg_alloc::RegBanks::new(target, fixed).fp_scratch[..2]
        .iter()
        .copied()
        .filter(|&r| {
            r != super::ssa::reg_alloc::NO_FP_SCRATCH && asm.clobber_fp_regs & (1 << r) == 0
        })
        .collect()
}

/// Whether [`bound_shape`] binds the statement's operands.
pub(crate) fn asm_binds_directly(
    func: &FunctionSsa,
    asm: &super::super::ir::AsmBlock,
    args: &[u32],
    fixed: super::FixedRegs,
    target: Target,
) -> bool {
    bound_shape(func, asm, args, fixed, target).is_some()
}

/// A bound statement's operand values with the GP and FP registers each
/// avoids ([`bound_scratch_reserved`]): an input the clobbers and the
/// reserved scratch; the read-write output the same, and its input, read
/// by the move ahead of the template, the reserved scratch; a `=` output,
/// written once the inputs are read, the clobbers and the outputs' part. A
/// vector register that an input names is for no other operand.
pub(crate) fn asm_site_bound_values(
    func: &FunctionSsa,
    asm: &super::super::ir::AsmBlock,
    args: &[u32],
    site: u32,
    fixed: super::FixedRegs,
    target: Target,
    full: bool,
) -> alloc::vec::Vec<(u32, u32, u32)> {
    use super::super::ir::AsmConstraint as C;
    let mut out = alloc::vec::Vec::new();
    if crate::badc_codegen::asm::asm_statement_is_noop(
        asm,
        crate::badc_codegen::asm::AsmComments::X86,
    ) {
        return out;
    }
    let Some(shape) = bound_shape(func, asm, args, fixed, target) else {
        return out;
    };
    let (scratch, outputs) = bound_scratch_reserved(&shape, asm, fixed, full);
    let (scratch, outputs) = (scratch & !fixed.gpr, outputs & !fixed.gpr);
    let (gpr, fpr) = (
        asm.clobber_regs & !fixed.gpr,
        (asm.clobber_fp_regs | shape.fp_named) & !fixed.fpr,
    );
    for (op, &a) in asm.operands.iter().zip(args) {
        if !op.is_output && !op.static_arg && !matches!(op.constraint, C::Imm) {
            out.push((a, gpr | scratch, fpr & !op.regs));
        } else if op.is_output && op.is_rw {
            out.push((a, scratch, 0));
        }
    }
    for (i, v) in func.asm_output_values(site) {
        if v == super::super::ir::NO_VALUE {
            continue;
        }
        let rw = asm.operands[i].is_rw;
        out.push((v, gpr | if rw { scratch } else { outputs }, fpr));
    }
    out
}

/// A bound statement's operand registers under one allocation, with the
/// inputs to load, the read-write operand's move and the outputs to store.
pub(super) struct BoundPlan {
    pub(super) op_reg: alloc::vec::Vec<Option<u8>>,
    pub(super) loads: alloc::vec::Vec<(usize, u8)>,
    pub(super) rw: Option<(usize, u8, Option<u8>)>,
    pub(super) stores: alloc::vec::Vec<(usize, u8)>,
}

/// Bind each input to the register it names, its value's, or a scratch it is
/// loaded into, and each value output to its value's register or a scratch no
/// other output holds, which a non-`&` output may share with an input (the GNU
/// C extended asm operand model). The scratch is [`BOUND_SCRATCH`] less the
/// clobbers, the `fixed` registers, `live_gp` (the registers of values live
/// across the statement) and, for an input, every operand's. `None` when it
/// runs out.
#[allow(clippy::too_many_arguments)]
pub(super) fn plan_bound_operands(
    func: &FunctionSsa,
    asm: &super::super::ir::AsmBlock,
    args: &[u32],
    places: &[Place],
    outs: &[(usize, Place)],
    live_gp: u32,
    fixed: super::FixedRegs,
    target: Target,
) -> Option<BoundPlan> {
    use super::super::ir::AsmConstraint as C;
    let n = asm.operands.len();
    let vector = |i: usize| matches!(asm.operand_class(i), C::Fp);
    let bank = |i: usize| usize::from(vector(i));
    let own = |i: usize, place: Place| match (vector(i), place) {
        (true, Place::FpReg(x)) | (false, Place::IntReg(x)) => Some(x),
        _ => None,
    };
    // The register operand `i`'s argument is in; none for a static one.
    let at = |i: usize| -> Option<u8> {
        if asm.operands[i].static_arg {
            return None;
        }
        own(i, *places.get(*args.get(i)? as usize)?)
    };
    let imm = |i: usize| match asm.operands[i].constraint {
        C::Imm => true,
        C::RegOrImm { reg: None, imm } => asm_operand_const_at(func, args, i)
            .is_some_and(|v| crate::badc_codegen::asm::x86_imm_alternative_accepts(imm, v)),
        _ => false,
    };
    let inputs: alloc::vec::Vec<usize> = (0..n)
        .filter(|&i| !asm.operands[i].is_output && !imm(i))
        .collect();
    let rw = outs.iter().copied().find(|&(i, _)| asm.operands[i].is_rw);
    let mut held: [alloc::vec::Vec<u8>; 2] = Default::default();
    for &(i, place) in outs {
        held[bank(i)].extend(own(i, place));
    }
    let mut busy = 0u32;
    for &i in inputs.iter().filter(|&&i| !vector(i)) {
        busy |= at(i).map_or(0, |r| 1 << r);
    }
    let free: alloc::vec::Vec<u8> = bound_gp_scratch(asm, fixed, usize::MAX)
        .into_iter()
        .filter(|&r| live_gp & (1 << r) == 0)
        .collect();
    let fp = bound_fp_scratch(asm, fixed, target);
    let mut pool = [
        free.iter()
            .copied()
            .filter(|r| busy & (1 << r) == 0 && !held[0].contains(r))
            .collect::<alloc::vec::Vec<u8>>(),
        fp.clone(),
    ];
    let take = |pool: &mut alloc::vec::Vec<u8>| (!pool.is_empty()).then(|| pool.remove(0));
    let mut op_reg: alloc::vec::Vec<Option<u8>> = alloc::vec![None; n];
    let mut loads = alloc::vec::Vec::new();
    let mut stores = alloc::vec::Vec::new();
    let mut rw_scratch = None;
    if let Some((i, place)) = rw {
        let b = bank(i);
        op_reg[i] = Some(match own(i, place) {
            Some(x) => x,
            None => {
                let s = take(&mut pool[b])?;
                stores.push((i, s));
                held[b].push(s);
                rw_scratch = Some(s);
                s
            }
        });
    }
    for &i in &inputs {
        let named = asm.operands[i].regs;
        op_reg[i] = Some(match at(i) {
            r if named != 0 => {
                let own = named.trailing_zeros() as u8;
                if r != Some(own) {
                    loads.push((i, own));
                }
                own
            }
            Some(r) => r,
            None => {
                let s = take(&mut pool[bank(i)])?;
                loads.push((i, s));
                s
            }
        });
    }
    let mut rw_move = None;
    if let Some((i, _)) = rw {
        let r = op_reg[i]?;
        let mut park = None;
        let displaced: alloc::vec::Vec<usize> = (0..n)
            .filter(|&j| j != i && op_reg[j] == Some(r) && vector(j) == vector(i))
            .collect();
        if at(i) != Some(r) && !displaced.is_empty() {
            let p = take(&mut pool[bank(i)])?;
            for j in displaced {
                op_reg[j] = Some(p);
            }
            park = Some(p);
        }
        rw_move = Some((i, r, park));
    }
    let out_pool = [free, fp];
    for &(i, place) in outs.iter().filter(|&&(i, _)| !asm.operands[i].is_rw) {
        let b = bank(i);
        op_reg[i] = Some(match own(i, place) {
            Some(x) => x,
            None => {
                let s = out_pool[b]
                    .iter()
                    .copied()
                    .find(|&r| Some(r) != rw_scratch && !held[b].contains(&r))?;
                held[b].push(s);
                stores.push((i, s));
                s
            }
        });
    }
    Some(BoundPlan {
        op_reg,
        loads,
        rw: rw_move,
        stores,
    })
}

/// Whether a bound statement finds its scratch under `places`, `live_gp`
/// holding the values live across it; any other statement needs none.
#[allow(clippy::too_many_arguments)]
pub(crate) fn asm_bound_scratch_suffices(
    func: &FunctionSsa,
    asm: &super::super::ir::AsmBlock,
    args: &[u32],
    places: &[Place],
    outs: &[(usize, Place)],
    live_gp: u32,
    fixed: super::FixedRegs,
    target: Target,
) -> bool {
    crate::badc_codegen::asm::asm_statement_is_noop(asm, crate::badc_codegen::asm::AsmComments::X86)
        || !asm_binds_directly(func, asm, args, fixed, target)
        || plan_bound_operands(func, asm, args, places, outs, live_gp, fixed, target).is_some()
}

/// `reg_alloc::asm_operand_hints` over a staged statement's registers, or
/// those that the operands of a bound one name.
pub(crate) fn asm_hints(
    func: &FunctionSsa,
    asm: &super::super::ir::AsmBlock,
    args: &[u32],
    site: u32,
    fixed: super::FixedRegs,
    target: Target,
) -> alloc::vec::Vec<(u32, u8)> {
    if crate::badc_codegen::asm::asm_statement_is_noop(
        asm,
        crate::badc_codegen::asm::AsmComments::X86,
    ) {
        return alloc::vec::Vec::new();
    }
    let op_reg = if asm_binds_directly(func, asm, args, fixed, target) {
        let named = |regs: u32| (regs != 0).then_some(regs.trailing_zeros() as u8);
        asm.operands.iter().map(|op| named(op.regs)).collect()
    } else {
        match asm_operand_regs(func, asm, args, fixed, target) {
            Ok(regs) => regs,
            Err(_) => return alloc::vec::Vec::new(),
        }
    };
    super::super::ssa::reg_alloc::asm_operand_hints(func, asm, args, site, &op_reg)
}

/// A variadic callee under the Win64 host variadic ABI, the only x86_64
/// `Abi` with `position_indexed_args`: the named arguments arrive in
/// registers and the variadic tail on the incoming stack at 8-byte stride.
pub(super) fn win64_variadic_callee(func: &FunctionSsa, abi: super::Abi) -> bool {
    debug_assert!(
        !abi.position_indexed_args || matches!(abi.arch, crate::badc_codegen::target::Arch::X86_64),
        "position_indexed_args is a Win64 x86_64 property"
    );
    func.is_variadic && abi.position_indexed_args
}

/// The System V AMD64 register save area (ABI 3.5.7): rdi rsi rdx rcx r8 r9
/// at `[base .. 48]`, then xmm0..xmm7 at `[base + 48 .. 176]`.
pub(super) const SYSV_GP_SAVE_BYTES: u32 = 6 * 8;
const SYSV_FP_SAVE_BYTES: u32 = 8 * 16;
pub(super) const SYSV_REG_SAVE_BYTES: u32 = SYSV_GP_SAVE_BYTES + SYSV_FP_SAVE_BYTES;

/// A variadic callee under the System V AMD64 host variadic ABI (Linux
/// x86_64): the standard register banks then the stack, the register save
/// area (ABI 3.5.7) spilled by the prologue, and `al` carrying the XMM
/// argument count.
pub(super) fn sysv_variadic_callee(func: &FunctionSsa, abi: super::Abi) -> bool {
    func.is_variadic
        && matches!(abi.arch, crate::badc_codegen::target::Arch::X86_64)
        && abi.shadow_space == 0
        && !abi.position_indexed_args
        && abi.variadic_zero_xmm_count
}

/// Registers caller-saved on both System V AMD64 and Win64 (rsi and rdi
/// are callee-saved on Win64), less the reserved r10 / r11: the pool for an
/// additional scratch, rax first as it is rarely an argument.
const CALLER_SAVED_INT_SCRATCHES: &[u8] = &[0, 1, 2, 8, 9];

/// A caller-saved GPR that is neither `rd` nor in `operand_regs`; `None`
/// when the pool is exhausted, so the caller bails rather than take a
/// callee-saved register.
pub(super) fn pick_caller_saved_scratch(
    rd: Reg,
    operand_regs: &[Reg],
    fixed: super::FixedRegs,
) -> Option<Reg> {
    for cand in CALLER_SAVED_INT_SCRATCHES {
        if *cand == rd.0 || fixed.has_gpr(*cand) {
            continue;
        }
        if operand_regs.iter().any(|r| r.0 == *cand) {
            continue;
        }
        return Some(Reg(*cand));
    }
    None
}

/// [`super::ssa::emit_common::frame_stack`] of this target's frame, whose
/// record is 8 bytes; nothing for a function that sets up no frame.
pub(super) fn frame_stack(
    func: &FunctionSsa,
    frame: Frame,
    alloc: &Allocation,
    abi: super::Abi,
) -> super::ssa::emit_common::FrameStack {
    if func.is_naked || is_full_leaf(func, frame, alloc, abi) {
        return Default::default();
    }
    let realign = (frame.realign_align, frame.realign_region_bytes);
    super::ssa::emit_common::frame_stack(frame.parts, 8, realign)
}

/// A function that needs no frame at all: nothing to reserve, no parameter
/// read from memory, no callee-saved register, no call; the return address
/// stays at the top of the stack and `ret` returns directly.
pub(super) fn is_full_leaf(
    func: &FunctionSsa,
    frame: Frame,
    alloc: &Allocation,
    abi: super::Abi,
) -> bool {
    if frame.frame_bytes != 0 || frame.param_home_needed || abi.mcount_frame {
        return false;
    }
    // Realigning rsp needs the frame pointer to restore it.
    if frame.realign_align != 0 {
        return false;
    }
    // A host variadic callee needs rbp and a frame for the home area or the
    // register save area.
    if win64_variadic_callee(func, abi) {
        return false;
    }
    if sysv_variadic_callee(func, abi) {
        return false;
    }
    if !alloc.gpr_used.is_empty() {
        return false;
    }
    if !alloc.fp_used.is_empty() {
        return false;
    }
    // With no red zone an x87 conversion takes a slot in the frame
    // ([`super::keep`]), or moves rsp, which only a frame pointer's
    // call-frame rule survives.
    if !abi.red_zone && converts_through_x87(func) {
        return false;
    }
    !frame.keeps_record
}

/// Whether `func` loads or stores an x87 extended value, which the lowering
/// converts through eight bytes of memory below rsp.
fn converts_through_x87(func: &FunctionSsa) -> bool {
    use crate::badc_codegen::ir::{LoadKind as L, StoreKind as S};
    func.insts.iter().any(|inst| {
        matches!(
            inst,
            Inst::Load { kind: L::F80, .. }
                | Inst::LoadLocal { kind: L::F80, .. }
                | Inst::LoadIndexed { kind: L::F80, .. }
                | Inst::SegLoad { kind: L::F80, .. }
                | Inst::Store { kind: S::F80, .. }
                | Inst::StoreLocal { kind: S::F80, .. }
                | Inst::StoreIndexed { kind: S::F80, .. }
                | Inst::SegStore { kind: S::F80, .. }
        )
    })
}

/// Each declared parameter's incoming placement from `plan_call_args`;
/// empty for a variadic or zero-parameter callee.
pub(super) fn param_placements(
    func: &FunctionSsa,
    abi: super::Abi,
) -> alloc::vec::Vec<super::ArgPlacement> {
    if func.is_variadic || func.n_params == 0 {
        return alloc::vec::Vec::new();
    }
    super::ssa::emit_common::param_placements_common(func, abi)
}

/// [`param_placements`] for the home map, a variadic callee included: its
/// named parameters arrive as its callers place them.
pub(super) fn param_home_placements(
    func: &FunctionSsa,
    abi: super::Abi,
) -> alloc::vec::Vec<super::ArgPlacement> {
    if func.is_variadic {
        super::ssa::emit_common::param_placements_common(func, abi)
    } else {
        param_placements(func, abi)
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

/// The caller reserved a home slot per argument register above the return
/// address (Win64); each register's slot is the one at its position.
fn home_area_callee(abi: super::Abi) -> bool {
    abi.shadow_space > 0
}

/// Position of integer argument register `r` in the ABI's order.
fn int_arg_position(r: u8, abi: super::Abi) -> i64 {
    abi.int_arg_regs
        .iter()
        .position(|&a| a == r)
        .unwrap_or_else(|| unreachable!("ICE: {r} is no argument register")) as i64
}

/// rbp-relative offset of the memory the body reads parameter `i` from.
/// A register-carried parameter of a System V callee has a 16-byte cell
/// in the frame (`Frame::param_cells_off`), the cells in placement order;
/// a System V variadic callee reads it from the register save area
/// instead (ABI 3.5.7) and a Win64 callee from its register's home slot.
/// A stack-passed parameter is read where the caller left it, at
/// `[rbp + 16 + off]`, on every ABI.
pub(super) fn param_home_off(i: usize, func: &FunctionSsa, frame: Frame, abi: super::Abi) -> i64 {
    match param_home(i, func, frame, abi) {
        Some(off) => off,
        None => unreachable!("ICE: parameter {i} has no home"),
    }
}

/// rbp-relative offset of the incoming argument the caller placed at
/// `[rsp + off]` before its `call`, which pushed the return address.
pub(super) fn incoming_arg_off(off: u32) -> i32 {
    16 + off as i32
}

/// [`param_home_off`], `None` for a register parameter that keeps no cell.
pub(super) fn param_home(
    i: usize,
    func: &FunctionSsa,
    frame: Frame,
    abi: super::Abi,
) -> Option<i64> {
    use super::ArgPlacement as P;
    let placements = param_home_placements(func, abi);
    let Some(&p) = placements.get(i) else {
        unreachable!("ICE: parameter {i} has no placement");
    };
    let before = |pred: fn(&P) -> bool| placements[..i].iter().filter(|q| pred(q)).count() as i64;
    Some(match p {
        P::Stack(off) | P::StructStack { off, .. } => incoming_arg_off(off).into(),
        P::IntReg(r) if sysv_variadic_callee(func, abi) => {
            frame.va_reg_save_off as i64 + int_arg_position(r, abi) * 8
        }
        P::FpReg(x) if sysv_variadic_callee(func, abi) => {
            frame.va_reg_save_off as i64 + SYSV_GP_SAVE_BYTES as i64 + x as i64 * 16
        }
        P::IntReg(r) if home_area_callee(abi) => 16 + 8 * int_arg_position(r, abi),
        P::FpReg(x) if home_area_callee(abi) => 16 + 8 * x as i64,
        P::StructRegs { regs, .. } if home_area_callee(abi) => {
            16 + 8 * int_arg_position(regs[0].reg, abi)
        }
        _ => {
            let k = before(register_carried);
            if frame.param_cells >> k & 1 == 0 {
                return None;
            }
            let cells_before = (frame.param_cells & ((1u64 << k) - 1)).count_ones();
            frame.param_cells_off as i64 + 16 * i64::from(cells_before)
        }
    })
}

/// The register-carried parameters, by their order among them, that keep a
/// cell in a System V callee: the scalars whose home the body reads
/// ([`param_elidable_mask`] clear). A Win64 callee homes its register
/// parameters in the caller's home area, a variadic callee in its register
/// save area, and a register-passed aggregate lives in its body local.
fn param_cells(func: &FunctionSsa, alloc: &Allocation, abi: super::Abi) -> u64 {
    if func.is_variadic || home_area_callee(abi) {
        return 0;
    }
    let elidable = param_elidable_mask(func, alloc, abi);
    let placements = param_placements(func, abi);
    let carried = placements
        .iter()
        .enumerate()
        .filter(|(_, p)| register_carried(p));
    carried.enumerate().fold(0, |mask, (k, (i, p))| {
        let scalar = matches!(
            p,
            super::ArgPlacement::IntReg(_) | super::ArgPlacement::FpReg(_)
        );
        match scalar && !elidable.get(i).copied().unwrap_or(false) {
            true => mask | 1 << k,
            false => mask,
        }
    })
}

/// [`super::ssa::emit_common::param_home_needed`] of this target's
/// placements.
fn param_home_needed(func: &FunctionSsa, alloc: &Allocation, abi: super::Abi) -> bool {
    let elidable = param_elidable_mask(func, alloc, abi);
    super::ssa::emit_common::param_home_needed(&param_placements(func, abi), &elidable)
}

/// `mask[i]`: parameter `i` is a register-passed scalar read only through
/// a surviving `Inst::ParamRef`, so the memory home the prologue would
/// fill is unobserved and no cell is reserved for it (C99 6.2.4p2). Empty
/// for a variadic or zero-parameter callee.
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

/// [`super::ssa::emit_common::param_home_masks`] of the x86-64 placements.
/// A parameter whose argument register a per-inst `ParamRef` clobbers
/// reads its home, so neither mask takes it however the cell is used; see
/// `compute_param_from_home`.
fn param_home_masks(
    func: &FunctionSsa,
    alloc: &Allocation,
    abi: super::Abi,
) -> (alloc::vec::Vec<bool>, alloc::vec::Vec<bool>) {
    let placements = param_placements(func, abi);
    if placements.is_empty() {
        return (alloc::vec::Vec::new(), alloc::vec::Vec::new());
    }
    let clobbered = param_home_clobber_set(func, alloc, abi);
    super::ssa::emit_common::param_home_masks(func, alloc, &placements, |i| {
        clobbered
            .get(i)
            .copied()
            .unwrap_or(false)
            .then_some((false, false))
    })
}

/// The register parameters the per-inst `Inst::ParamRef` path lowers
/// after an earlier `ParamRef`'s write clobbered their incoming argument
/// register. The entry parallel copy places the integer reads opening the
/// entry block (`emit_common::entry_read_run`) at once when their homes
/// are pairwise distinct; every other read is placed at its position, and
/// the marked parameters among them read their prologue-stored home. The mask depends only on `alloc.places` and the
/// `ParamRef` order, so the elidability scan and the prologue consult it
/// without a fixpoint.
fn param_home_clobber_set(
    func: &FunctionSsa,
    alloc: &Allocation,
    abi: super::Abi,
) -> alloc::vec::Vec<bool> {
    let plan = param_placements(func, abi);
    let mut mask = alloc::vec![false; plan.len()];
    if plan.is_empty() {
        return mask;
    }
    // A live parameter read: a `ParamRef`, which has a home, or a
    // `ParamPart`, which reads its register in the same order and has none.
    let live_read = |vid: usize| -> Option<(Option<usize>, LoadKind)> {
        let inst = &func.insts[vid];
        let (home, kind) = match inst {
            Inst::ParamRef { idx, kind } => (Some(*idx as usize), *kind),
            Inst::ParamPart { kind, .. } => (None, *kind),
            _ => return None,
        };
        if super::ssa::emit_common::is_dead_pure(func, vid as super::super::ir::ValueId, alloc) {
            return None;
        }
        Some((home, kind))
    };
    let incoming = |vid: usize| super::ssa::reg_alloc::incoming_reg(&plan, &func.insts[vid]);
    // FP parameters always take the per-inst path, so the same hazard
    // applies within the FP bank.
    let mut written_fp: alloc::collections::BTreeSet<u8> = alloc::collections::BTreeSet::new();
    for vid in 0..func.insts.len() {
        let Some((home, kind)) = live_read(vid) else {
            continue;
        };
        if !matches!(kind, LoadKind::F32 | LoadKind::F64) {
            continue;
        }
        let Some((true, arg_reg)) = incoming(vid) else {
            continue;
        };
        if written_fp.contains(&arg_reg)
            && let Some(i) = home
        {
            mask[i] = true;
        }
        if let Some(Place::FpReg(r)) = alloc.places.get(vid).copied() {
            written_fp.insert(r);
        }
    }
    // The entry parallel copy's eligibility and `homes_distinct` gate,
    // mirrored.
    let mut batch: alloc::vec::Vec<usize> = alloc::vec::Vec::new();
    let mut batch_homes: alloc::vec::Vec<Place> = alloc::vec::Vec::new();
    for vid in super::ssa::emit_common::entry_read_run(func, &alloc.use_counts) {
        if live_read(vid).is_none() || !matches!(incoming(vid), Some((false, _))) {
            continue;
        }
        let dst = alloc.places.get(vid).copied().unwrap_or(Place::None);
        if matches!(dst, Place::IntReg(_) | Place::Spill(_)) {
            batch.push(vid);
            batch_homes.push(dst);
        }
    }
    let homes_distinct = (0..batch_homes.len()).all(|a| {
        ((a + 1)..batch_homes.len()).all(|b| !place_same_loc(batch_homes[a], batch_homes[b]))
    });
    if !homes_distinct {
        batch.clear();
        batch_homes.clear();
    }
    // Per-inst path: a later parameter whose argument register was
    // already written, by the copy or by an earlier read's placement, is
    // clobbered before it can be read. Only integer registers take part;
    // an FP parameter's incoming xmm register is disjoint from
    // `int_arg_regs`.
    let mut written: alloc::collections::BTreeSet<u8> = batch_homes
        .iter()
        .filter_map(|&h| match h {
            Place::IntReg(r) => Some(r),
            _ => None,
        })
        .collect();
    for vid in 0..func.insts.len() {
        if batch.contains(&vid) {
            continue;
        }
        let Some((home, _)) = live_read(vid) else {
            continue;
        };
        let Some((false, arg_reg)) = incoming(vid) else {
            continue;
        };
        if written.contains(&arg_reg)
            && let Some(i) = home
        {
            mask[i] = true;
        }
        if let Some(Place::IntReg(r)) = alloc.places.get(vid).copied() {
            written.insert(r);
        }
    }
    mask
}

/// `mask[idx]`: the per-inst `Inst::ParamRef` of register parameter `idx`
/// reads its prologue-stored home instead of the incoming argument
/// register, because an earlier `ParamRef`'s destination overwrote it. The
/// set is `param_home_clobber_set`; each member is forced non-elidable, so
/// its home exists.
pub(super) fn compute_param_from_home(
    func: &FunctionSsa,
    alloc: &Allocation,
    abi: super::Abi,
) -> alloc::vec::Vec<bool> {
    param_home_clobber_set(func, alloc, abi)
}

/// Whether instruction `v` is 256- or 512-bit code: it makes a value that wide
/// or its operation is that wide. One that nothing reads is not emitted.
pub(super) fn is_wide_code(func: &FunctionSsa, alloc: &Allocation, v: u32) -> bool {
    use super::ssa::reg_alloc::VecWidth;
    let is_wide_op = || match &func.insts[v as usize] {
        Inst::Simd { op, .. } | Inst::SimdVal { op, .. } => {
            crate::badc_codegen::simd::get(*op).bytes >= 32
        }
        Inst::InlineAsm { asm, .. } => asm.has_wide_operand(),
        Inst::MaskedStore { bytes, .. } => *bytes >= 32,
        _ => false,
    };
    (alloc.width(v) >= VecWidth::V256 || is_wide_op())
        && !super::ssa::emit_common::is_dead_pure(func, v, alloc)
}
