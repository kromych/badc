use super::*;
use crate::c5::ir::CallOperands;

/// Caller-saved registers an indirect call can stage its target in; see
/// `emit_call_indirect`. The outgoing area holds it when none is free.
pub(super) const TARGET_SCRATCH_CANDIDATES: &[u8] = &[9, 10, 11, 12, 13, 14, 15];

/// AAPCS64 `va_start` (Appendix B): initialize the 32-byte `__va_list`
/// at `args[0]` (`args[1]`, `&last`, is unused; the named counts come from
/// the prototype):
///   __stack   (+0)  = first incoming stack argument
///   __gr_top  (+8)  = high edge of the general save area
///   __vr_top  (+16) = high edge of the vector save area
///   __gr_offs (+24) = -(8 - named_int) * 8   (counts up to 0)
///   __vr_offs (+28) = -(8 - named_fp) * 16
pub(super) fn emit_va_start_aapcs64(
    code: &mut CodeBuf,
    func: &FunctionSsa,
    abi: super::Abi,
    args: &[u32],
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    if args.len() != 2 {
        return fail("VaStart: expected 2 args");
    }
    let plan = va_named_plan(func, abi);
    let (named_int, named_fp) = (plan.next_gpr.min(8) as u32, plan.next_fpr.min(8) as u32);
    let Some(ap_r) = materialize_int(code, place_of(alloc, args[0]), scratch.primary, frame) else {
        return fail("VaStart: ap not int reg / spill");
    };
    // The struct pointer stays in scratch.primary across the field writes.
    let ap = if ap_r.0 != scratch.primary.0 {
        emit_mov_reg(code, scratch.primary, ap_r);
        scratch.primary
    } else {
        ap_r
    };
    // __stack: the incoming stack arguments begin above the save area at
    // [fp + 208], past the named parameters that overflowed the registers.
    emit_fp_plus_off(
        code,
        scratch.secondary,
        16 + AARCH64_VA_SAVE_BYTES + plan.stack_bytes.next_multiple_of(8),
    );
    emit(code, enc_str_imm(scratch.secondary, ap, 0));
    // __gr_top (+8) = fp + 16 + 64 (high edge of the general area).
    emit_fp_plus_off(code, scratch.secondary, 16 + AARCH64_GR_SAVE_BYTES);
    emit(code, enc_str_imm(scratch.secondary, ap, 8));
    // __vr_top (+16) = fp + 16 + 192 (high edge of the vector area).
    emit_fp_plus_off(code, scratch.secondary, 16 + AARCH64_VA_SAVE_BYTES);
    emit(code, enc_str_imm(scratch.secondary, ap, 16));
    // __gr_offs; a named parameter past the eight registers is on the
    // stack, outside this offset (as `local_slot_off` assumes).
    let gr_offs = -(((8 - named_int) * 8) as i64);
    load_imm64(code, scratch.secondary, gr_offs as u64);
    emit(code, enc_str32_imm(scratch.secondary, ap, 24));
    // __vr_offs, or 0 when the prologue skipped the vector area: exhausted.
    let vr_offs = if abi.no_fp_regs {
        0
    } else {
        -(((8 - named_fp) * 16) as i64)
    };
    load_imm64(code, scratch.secondary, vr_offs as u64);
    emit(code, enc_str32_imm(scratch.secondary, ap, 28));
    Ok(())
}

/// `__builtin_va_start(&ap, &last)` for the cursor models: `*ap` = the
/// address of the first variadic argument, computed from the frame.
/// Windows on ARM64: past the named arguments in the gr-save area at `[fp + 16 ..)`,
/// whose top edge meets the incoming stack. macOS arm64: the incoming
/// stack at `[fp + 16 ..)`, past the named arguments that overflowed the
/// registers.
pub(super) fn emit_va_start_cursor(
    code: &mut CodeBuf,
    func: &FunctionSsa,
    abi: super::Abi,
    args: &[u32],
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    if args.len() != 2 {
        return fail("VaStart: expected 2 args");
    }
    let Some(ap_r) = materialize_int(code, place_of(alloc, args[0]), scratch.primary, frame) else {
        return fail("VaStart: ap not int reg / spill");
    };
    let plan = va_named_plan(func, abi);
    let stack_end = plan.stack_bytes.next_multiple_of(8);
    if win_arm64_variadic_callee(func, abi) {
        let off = if stack_end > 0 {
            WIN_ARM64_GR_SAVE_BYTES + stack_end
        } else {
            plan.next_gpr as u32 * 8
        };
        emit_fp_plus_off(code, scratch.secondary, 16 + off);
        emit(code, enc_str_imm(scratch.secondary, ap_r, 0));
        return Ok(());
    }
    if func.is_variadic && abi.variadic_on_stack {
        emit_fp_plus_off(code, scratch.secondary, 16 + stack_end);
        emit(code, enc_str_imm(scratch.secondary, ap_r, 0));
        return Ok(());
    }
    fail("VaStart: variadic callee not matched by a host-ABI branch")
}

/// The work register and the advance temporary of a cursor `va_arg`, both
/// distinct from the cursor address `ap_r`; no advance temporary when the
/// scratch pair is taken.
fn va_arg_cursor_regs(ap_r: Reg, dst: Place, scratch: &ScratchPool) -> (Reg, Option<Reg>) {
    let rd = match dst {
        Place::IntReg(r) if r != ap_r.0 => Reg(r),
        _ if scratch.secondary.0 != ap_r.0 => scratch.secondary,
        _ => scratch.primary,
    };
    let adv = [scratch.primary, scratch.secondary]
        .into_iter()
        .find(|r| r.0 != ap_r.0 && r.0 != rd.0);
    (rd, adv)
}

/// Whether `emit_va_arg_cursor` advances through [`ScratchPool::third`].
pub(super) fn va_arg_cursor_takes_third_scratch(
    ap: Place,
    dst: Place,
    scratch: &ScratchPool,
) -> bool {
    int_operand_reg(ap, scratch.primary)
        .is_some_and(|ap_r| va_arg_cursor_regs(ap_r, dst, scratch).1.is_none())
}

/// `__builtin_va_arg(&ap)` for the cursor models (macOS and Windows
/// arm64, 8-byte stride): return `*ap` and advance it by the argument's
/// eightbyte span. The stride is the target's `va_list` layout, not the
/// current function's, so a non-variadic forwarder walks the same
/// stride. `args[1]` is the packed `VaArgDesc`.
pub(super) fn emit_va_arg_cursor(
    code: &mut CodeBuf,
    func: &FunctionSsa,
    args: &[u32],
    dst: Place,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    if args.is_empty() {
        return fail("VaArg: expected at least the ap argument");
    }
    let desc = match args.get(1).and_then(|a| func.insts.get(*a as usize)) {
        Some(super::super::ir::Inst::Imm(d)) => crate::c5::op::VaArgDesc::unpack(*d),
        _ => crate::c5::op::VaArgDesc::unpack(8),
    };
    let va_stride = if desc.by_ref {
        8
    } else {
        ((desc.size + 7) & !7).max(8)
    };
    let Some(ap_r) = materialize_int(code, place_of(alloc, args[0]), scratch.primary, frame) else {
        return fail("VaArg: ap not int reg / spill");
    };
    if desc.kind == crate::c5::op::VaArgDesc::NONE {
        return va_arg_result(code, dst, ap_r, frame);
    }
    let (rd, adv) = va_arg_cursor_regs(ap_r, dst, scratch);
    let (adv, borrowed) = match adv {
        Some(a) => (a, false),
        None if frame.local_base => {
            // x19 holds the locals base; borrow it for the advance.
            emit(code, enc_str_pre(Reg(19), Reg(31), -16));
            (Reg(19), true)
        }
        None => (scratch.third(frame), false),
    };
    emit(code, enc_ldr_imm(rd, ap_r, 0));
    // Both cursor areas start 16-aligned, so rounding aligns the slot too.
    if desc.align > 8 {
        emit(code, enc_add_imm(rd, rd, desc.align - 1));
        emit(code, enc_and_align_down(rd, rd, 4));
    }
    emit(code, enc_add_imm(adv, rd, va_stride));
    emit(code, enc_str_imm(adv, ap_r, 0));
    if borrowed {
        emit(code, enc_ldr_post(Reg(19), Reg(31), 16));
    }
    if desc.by_ref {
        emit(code, enc_ldr_imm(rd, rd, 0));
    }
    va_arg_result(code, dst, rd, frame)
}

/// Deliver the address `va_arg` computed in `src` to its result `dst`.
fn va_arg_result(code: &mut CodeBuf, dst: Place, src: Reg, frame: Frame) -> Emit {
    match dst {
        Place::IntReg(r) if r != src.0 => emit_mov_reg(code, Reg(r), src),
        Place::IntReg(_) | Place::None => {}
        Place::Spill(slot) => {
            let sp_off = spill_off(frame, slot);
            emit_spill_str_x_auto(code, frame, src, sp_off);
        }
        Place::FpReg(_) => return fail("VaArg: dst is an FP register (the result is a pointer)"),
    }
    Ok(())
}

/// AAPCS64 `va_copy`: a 32-byte `__va_list` struct copy (Appendix B),
/// three pointers plus two offsets. `args[0]` = &dst struct, `args[1]` = &src
/// struct.
pub(super) fn emit_va_copy_aapcs64(
    code: &mut CodeBuf,
    args: &[u32],
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    if args.len() != 2 {
        return fail("VaCopy: expected 2 args");
    }
    let Some(dst_r) = materialize_int(code, place_of(alloc, args[0]), scratch.primary, frame)
    else {
        return fail("VaCopy: dst not int reg / spill");
    };
    let Some(src_r) = materialize_int(code, place_of(alloc, args[1]), scratch.secondary, frame)
    else {
        return fail("VaCopy: src not int reg / spill");
    };
    // A transfer register distinct from both pointers, saved and restored
    // around the copy.
    let [borrow] = borrow_regs::<1>(&[dst_r.0, src_r.0], frame.fixed_regs, "`va_copy`")?;
    emit(code, enc_str_pre(borrow, Reg(31), -16));
    for off in [0u32, 8, 16, 24] {
        emit(code, enc_ldr_imm(borrow, src_r, off));
        emit(code, enc_str_imm(borrow, dst_r, off));
    }
    emit(code, enc_ldr_post(borrow, Reg(31), 16));
    Ok(())
}

/// `__builtin_va_copy(&dst, &src)` for the cursor models: `*dst = *src`.
pub(super) fn emit_va_copy_cursor(
    code: &mut CodeBuf,
    args: &[u32],
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    if args.len() != 2 {
        return fail("VaCopy: expected 2 args");
    }
    let Some(dst_r) = materialize_int(code, place_of(alloc, args[0]), scratch.primary, frame)
    else {
        return fail("VaCopy: dst not int reg / spill");
    };
    let Some(src_r) = materialize_int(code, place_of(alloc, args[1]), scratch.secondary, frame)
    else {
        return fail("VaCopy: src not int reg / spill");
    };
    emit(code, enc_ldr_imm(scratch.secondary, src_r, 0));
    emit(code, enc_str_imm(scratch.secondary, dst_r, 0));
    Ok(())
}

/// AAPCS64 `va_arg` (Appendix B) over the `__va_list` struct: a general
/// argument from the general save area while `__gr_offs < 0`, a
/// floating-point one from the vector area while `__vr_offs < 0`, else
/// the overflow stack. Returns the slot's address; the macro
/// dereferences it. A homogeneous aggregate's elements sit one per 16-byte
/// vector slot and are copied to the temporary `args[2]` names, whose
/// address is returned.
/// x17 holds the struct pointer, x16 the offset then the address, and a
/// register borrowed around the sequence ([`borrow_regs`]) the area top.
pub(super) fn emit_va_arg_aapcs64(
    code: &mut CodeBuf,
    args: &[u32],
    dst: Place,
    func: &FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    let descriptor = match func
        .insts
        .get(args.get(1).copied().unwrap_or(u32::MAX) as usize)
    {
        Some(Inst::Imm(d)) => *d,
        _ => {
            return fail("VaArg: descriptor operand is not a constant");
        }
    };
    let desc = crate::c5::op::VaArgDesc::unpack(descriptor);
    let homogeneous = desc.kind == crate::c5::op::VaArgDesc::HOMOGENEOUS;
    if args.len() != 2 + usize::from(homogeneous) {
        return fail("VaArg: expected (ap, descriptor) and a homogeneous aggregate's temporary");
    }
    let is_fp = desc.kind != crate::c5::op::VaArgDesc::INT;
    let ap_place = alloc
        .places
        .get(args[0] as usize)
        .copied()
        .unwrap_or(Place::None);
    let ap_r = match materialize_int(code, ap_place, scratch.secondary, frame) {
        Some(r) => r,
        None => {
            return fail("VaArg: &ap not in int reg / spill");
        }
    };
    if desc.kind == crate::c5::op::VaArgDesc::NONE {
        return va_arg_result(code, dst, ap_r, frame);
    }
    let ap = if ap_r.0 != scratch.secondary.0 {
        emit_mov_reg(code, scratch.secondary, ap_r);
        scratch.secondary
    } else {
        ap_r
    };
    // The integer bank: __gr_offs (+24), __gr_top (+8), 8-byte stride; the
    // FP bank: __vr_offs (+28), __vr_top (+16), 16-byte stride, one slot
    // per homogeneous-aggregate element (B.4).
    let (off_field, top_field, reg_step): (u32, u32, u32) =
        if is_fp { (28, 16, 16) } else { (24, 8, 8) };
    // An integer-class aggregate spans `ceil(size/8)` eightbytes.
    let size = if desc.by_ref { 8 } else { desc.size };
    let slot_bytes = ((size + 7) & !7u32).max(8);
    let reg_advance = if homogeneous {
        reg_step * u32::from(desc.elements)
    } else if is_fp {
        reg_step
    } else {
        slot_bytes
    };
    // C.4 / C.14 round the NSAA up to the argument's alignment; a double takes 8.
    let stack_align = desc.align.max(8);
    let stack_advance = if desc.kind == crate::c5::op::VaArgDesc::VECTOR {
        size.max(8)
    } else if is_fp && !homogeneous {
        8
    } else {
        slot_bytes
    };
    let reg_of = |place: Place| match place {
        Place::IntReg(r) => Some(r),
        _ => None,
    };
    let temp = args.get(2).map_or(Place::None, |&t| place_of(alloc, t));
    let busy: Vec<u8> = [dst, temp].into_iter().filter_map(reg_of).collect();
    let [borrow] = borrow_regs::<1>(&busy, frame.fixed_regs, "`va_arg`")?;
    emit(code, enc_str_pre(borrow, Reg(31), -16));
    // x16 = offs (the signed 32-bit field, sign-extended into x16).
    emit(code, enc_ldrsw_imm(scratch.primary, ap, off_field));
    // offs >= 0: the bank is exhausted, take the stack path.
    emit(code, enc_subs_imm(Reg(31), scratch.primary, 0));
    emit(code, enc_b_cond(Cond::Ge, 0));
    let to_stack = code.len() - 4;
    // --- register path ---
    // A 16-aligned argument skips the register C.10 left unused.
    if !is_fp && desc.align > 8 {
        emit(
            code,
            enc_add_imm(scratch.primary, scratch.primary, desc.align - 1),
        );
        emit(
            code,
            enc_and_align_down(scratch.primary, scratch.primary, 4),
        );
    }
    // borrow = top ; borrow = top + offs (the argument address).
    emit(code, enc_ldr_imm(borrow, ap, top_field));
    emit(code, enc_add_reg(borrow, borrow, scratch.primary));
    // x16 = offs + advance (the next offset) ; write it back (32-bit).
    emit(
        code,
        enc_add_imm(scratch.primary, scratch.primary, reg_advance),
    );
    emit(code, enc_str32_imm(scratch.primary, ap, off_field));
    // B.5: a composite whose span crosses the area's high edge (offs + span
    // > 0) was passed on the stack; the written-back offset keeps later
    // reads exhausted.
    emit(code, enc_subs_imm(Reg(31), scratch.primary, 0));
    emit(code, enc_b_cond(Cond::Gt, 0));
    let to_stack_straddle = code.len() - 4;
    if homogeneous {
        // Element k from slot k to `temp + k * width`, through x17 (the
        // struct pointer is not read again on this path).
        let Some(base) = materialize_int_shifted(code, temp, scratch.primary, frame, 16) else {
            return fail("VaArg: homogeneous aggregate temporary not int reg / spill");
        };
        let width = size / u32::from(desc.elements.max(1));
        for k in 0..u32::from(desc.elements) {
            for part in (0..width).step_by(8) {
                let (src, dst) = (16 * k + part, width * k + part);
                if width == 4 {
                    emit(code, enc_ldr32_imm(scratch.secondary, borrow, src));
                    emit(code, enc_str32_imm(scratch.secondary, base, dst));
                } else {
                    emit(code, enc_ldr_imm(scratch.secondary, borrow, src));
                    emit(code, enc_str_imm(scratch.secondary, base, dst));
                }
            }
        }
        emit_mov_reg(code, scratch.primary, base);
    } else {
        // Land the address uniformly in x16.
        emit_mov_reg(code, scratch.primary, borrow);
    }
    emit(code, enc_b(0));
    let to_done = code.len() - 4;
    // --- overflow-stack path ---
    let stack_lbl = code.len();
    let delta = ((stack_lbl - to_stack) / 4) as i32;
    patch(code, to_stack, enc_b_cond(Cond::Ge, delta));
    let delta = ((stack_lbl - to_stack_straddle) / 4) as i32;
    patch(code, to_stack_straddle, enc_b_cond(Cond::Gt, delta));
    // x16 = __stack, rounded up to the argument's alignment ; borrow =
    // that + advance (the next cursor) ; write both back.
    emit(code, enc_ldr_imm(scratch.primary, ap, 0));
    if stack_align > 8 {
        emit(
            code,
            enc_add_imm(scratch.primary, scratch.primary, stack_align - 1),
        );
        emit(
            code,
            enc_and_align_down(scratch.primary, scratch.primary, 4),
        );
    }
    emit(code, enc_add_imm(borrow, scratch.primary, stack_advance));
    emit(code, enc_str_imm(borrow, ap, 0));
    // --- done: x16 holds the argument address. ---
    let done_lbl = code.len();
    let delta = ((done_lbl - to_done) / 4) as i32;
    patch(code, to_done, enc_b(delta));
    if desc.by_ref {
        emit(code, enc_ldr_imm(scratch.primary, scratch.primary, 0));
    }
    // The borrowed register is restored before a spilled result's
    // sp-relative store.
    emit(code, enc_ldr_post(borrow, Reg(31), 16));
    va_arg_result(code, dst, scratch.primary, frame)
}

/// The operands every call form carries: the argument values, which of
/// them are floating-point, the by-value aggregate tags, and the aggregate
/// result temp when the callee returns one.
#[derive(Clone, Copy)]
pub(super) struct CallSite<'a> {
    pub(super) args: &'a [u32],
    pub(super) fp_arg_mask: &'a crate::c5::ir::FpMask,
    pub(super) arg_widths: crate::c5::ir::ArgWidths,
    pub(super) arg_aggs: &'a [Option<u32>],
    pub(super) ret_agg: Option<u32>,
    pub(super) ret_slot_off: i64,
    /// Nothing runs after the call: its lowering ends at the `bl` / `blr`.
    pub(super) ends_path: bool,
}

impl<'a> CallSite<'a> {
    /// The operands of `call`; `ends_path` when nothing runs after it.
    pub(super) fn of(call: &'a crate::c5::ir::CallOperands, ends_path: bool) -> Self {
        Self {
            args: &call.args,
            fp_arg_mask: &call.fp_arg_mask,
            arg_widths: call.arg_widths,
            arg_aggs: &call.arg_aggs,
            ret_agg: call.ret_agg,
            ret_slot_off: call.ret_slot_local,
            ends_path,
        }
    }
}

impl CallSite<'_> {
    /// The placement of the arguments, the same for every call form: the
    /// leading [`super::named_args`] of them as named, the rest by the
    /// callee convention's variadic rules. `fixed_args` is the prototype's
    /// named parameter count.
    pub(super) fn plan(
        &self,
        func: &FunctionSsa,
        abi: super::Abi,
        callee_variadic: bool,
        fixed_args: usize,
    ) -> super::CallPlan {
        let aggs = super::ssa::emit_common::build_call_aggs(func, self.args, self.arg_aggs, abi);
        let named = super::named_args(abi, callee_variadic, fixed_args, self.args.len());
        super::plan_call_args_aggs(
            self.args.len(),
            named,
            self.fp_arg_mask,
            abi,
            &aggs,
            false,
            self.arg_widths,
        )
    }
}

/// An external library call: the same marshalling as `emit_call` with a
/// `PltCallFixup` at the `bl`, patched once the trampolines are laid out.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_call_ext(
    code: &mut CodeBuf,
    dst: Place,
    v: super::super::ir::ValueId,
    fcx: &FnCtx,
    ops: CallSite,
    binding_idx: i64,
    plt_call_fixups: &mut Vec<PltCallFixup>,
) -> Emit {
    let FnCtx {
        func,
        alloc,
        frame,
        scratch,
        abi,
        target,
        imports,
        ..
    } = *fcx;
    let agg_descs = &func.agg_descs;
    let CallSite {
        args,
        arg_aggs,
        ret_agg,
        ret_slot_off,
        ..
    } = ops;
    let import_index = match imports.index_of_binding(binding_idx) {
        Some(i) => i,
        None => return fail("CallExt: binding index has no resolved import"),
    };
    let imp = &imports.imports[import_index];
    let plan = ops.plan(func, abi, imp.is_variadic, imp.fixed_args);
    // The argument area at `[sp, #0]`: the reserved one, or bytes the call
    // lowers sp by.
    let lowered = frame.sp_lowering(plan.scratch_bytes);
    emit_stack_alloc(code, lowered, None);
    marshal_args(
        code, &plan, args, alloc, scratch, frame, arg_aggs, func, abi,
    )?;
    setup_indirect_result(code, ret_agg, ret_slot_off, agg_descs, func, frame, &plan);
    if fcx.long_calls {
        plt_call_fixups.push(PltCallFixup {
            instr_offset: code.len(),
            import_index,
            is_tail: false,
            is_addr: true,
        });
        emit_adrp_add(code, Reg::X16);
        emit(code, enc_blr(Reg::X16));
    } else {
        plt_call_fixups.push(PltCallFixup {
            instr_offset: code.len(),
            import_index,
            is_tail: false,
            is_addr: false,
        });
        // The patcher rewrites only imm26, so the placeholder must be `bl`.
        emit(code, enc_bl(0));
    }
    if ops.ends_path {
        return Ok(());
    }
    emit_add_sp_imm(code, lowered);
    if ret_agg.is_some() {
        finish_call_result(
            code,
            ret_agg,
            ret_slot_off,
            agg_descs,
            dst,
            func,
            frame,
            scratch,
            false,
            abi.strict_align,
        );
        return Ok(());
    }
    if imp.returns_fp() {
        // A float / double result is FP-classed and already in d0 / s0; an f32
        // stays the single in s0, the form the F32 stores and casts consume.
        move_call_result(code, dst, frame, true);
        return Ok(());
    }
    // A sub-word integer return takes the pool path's extension.
    let ext = super::call_result_extension(imp.return_type_tag, target, alloc, v);
    emit_extend_x0_for_return(code, ext);
    if let Some(rd) = int_reg(dst) {
        if rd.0 != 0 {
            emit_mov_reg(code, rd, Reg(0));
        }
    } else if let Place::Spill(slot) = dst {
        let sp_off = spill_off(frame, slot);
        emit_spill_str_x_auto(code, frame, Reg(0), sp_off);
    }
    Ok(())
}

/// The sub-word sign / zero extension of a call result in x0;
/// `ReturnExt::None` is a no-op.
fn emit_extend_x0_for_return(code: &mut CodeBuf, ext: super::ReturnExt) {
    use super::ReturnExt;
    let x0 = Reg::X0;
    let insn = match ext {
        ReturnExt::None => return,
        ReturnExt::Sign8 => super::encode::enc_sxtb(x0, x0),
        ReturnExt::Sign16 => super::encode::enc_sxth(x0, x0),
        ReturnExt::Sign32 => super::encode::enc_sxtw(x0, x0),
        ReturnExt::Zero8 => super::encode::enc_uxt_w(x0, x0, 8),
        ReturnExt::Zero16 => super::encode::enc_uxt_w(x0, x0, 16),
        ReturnExt::Zero32 => super::encode::enc_mov_w_w(x0, x0),
    };
    emit(code, insn);
}

/// A direct call to a c5 function at `target_pc`: marshal through the
/// host ABI, `bl` a placeholder with a `Fixup::Bl` for the outer fixup
/// pass, and bridge the result to `dst`.
#[allow(clippy::too_many_arguments)]
#[derive(Clone, Copy)]
pub(super) enum IndirectStage {
    InPlace,
    BeforeMarshal,
    AfterMarshal,
}

/// The callee a tail call branches to: a function of the unit by its entry
/// pc, a library function by its import slot, or an indirect target value.
#[derive(Clone, Copy)]
pub(super) enum TailTarget {
    Local(usize),
    Import(usize),
    Indirect {
        target: u32,
        br_reg: Reg,
        stage: IndirectStage,
    },
}

#[derive(Clone, Copy)]
pub(super) struct TailCall<'a> {
    pub(super) pc: usize,
    target: TailTarget,
    ops: CallSite<'a>,
    fixed_args: usize,
}

/// The tail call `block` ends in, under the conditions x86-64's
/// `detect_tail_call` states: the arguments fit the argument registers, no
/// aggregate rides the call, neither function is variadic, both are on one
/// convention and agree on the result's extension, and nothing addresses
/// the frame. Windows on Arm describes a tail call's epilogue in its unwind
/// data as it does a return's.
#[allow(clippy::too_many_arguments)]
pub(super) fn detect_tail_call<'a>(
    func: &'a FunctionSsa,
    alloc: &Allocation,
    block: &super::super::ir::Block,
    abi: super::Abi,
    variadic_targets: &alloc::collections::BTreeSet<usize>,
    ret_tags: &alloc::collections::BTreeMap<usize, i64>,
    imports: &super::ResolvedImports,
    target: Target,
) -> Option<TailCall<'a>> {
    // A callee of another standard may change what the SVE PCS preserves.
    if !abi.sibling_calls || func.is_variadic || func.sve_pcs.is_some() {
        return None;
    }
    let (v, void) = super::ssa::emit_common::tail_call_site(func, alloc, block)?;
    let ext = |tag: i64| super::return_extension(tag, target);
    let own = ext(func.ret_type_tag?);
    let operands = |args, fp_arg_mask, arg_widths, arg_aggs| CallSite {
        args,
        fp_arg_mask,
        arg_widths,
        arg_aggs,
        ret_agg: None,
        ret_slot_off: 0,
        ends_path: false,
    };
    let (callee, ops, fixed_args) = match &func.insts[v as usize] {
        Inst::Call {
            target_pc,
            call: cop,
            ..
        } if cop.ret_agg.is_none() => {
            let CallOperands {
                arg_aggs,
                arg_widths,
                args,
                callee_conv,
                fixed_args,
                fp_arg_mask,
                ..
            } = &**cop;
            if variadic_targets.contains(target_pc)
                || *fixed_args < args.len()
                || *callee_conv != func.conv
                || (!void && ext(*ret_tags.get(target_pc)?) != own)
            {
                return None;
            }
            let ops = operands(
                args.as_slice(),
                fp_arg_mask,
                *arg_widths,
                arg_aggs.as_slice(),
            );
            (TailTarget::Local(*target_pc), ops, *fixed_args)
        }
        Inst::CallExt {
            binding_idx,
            call: cop,
            ..
        } if cop.ret_agg.is_none() => {
            let CallOperands {
                arg_aggs,
                arg_widths,
                args,
                fp_arg_mask,
                ..
            } = &**cop;
            let index = imports.index_of_binding(*binding_idx)?;
            let imp = &imports.imports[index];
            // The caller extends a library function's result, which the
            // jump skips.
            if !imp.prototyped
                || imp.is_variadic
                || func.conv != crate::c5::codegen::CallConv::Target
                || own != ReturnExt::None
                || (!void && ext(imp.return_type_tag?) != ReturnExt::None)
            {
                return None;
            }
            let ops = operands(
                args.as_slice(),
                fp_arg_mask,
                *arg_widths,
                arg_aggs.as_slice(),
            );
            (TailTarget::Import(index), ops, args.len())
        }
        Inst::CallIndirect {
            target: fn_val,
            callee_variadic,
            call: cop,
        } if cop.ret_agg.is_none() => {
            // A `BTI c` landing pad admits `br` only through x16 or x17, the
            // emitter's scratch pair, which the frame teardown writes.
            if abi.hardening.guard_cf || abi.hardening.bti {
                return None;
            }
            let CallOperands {
                arg_aggs,
                arg_widths,
                args,
                callee_conv,
                fixed_args,
                fp_arg_mask,
                fp_return,
                ..
            } = &**cop;
            if *callee_variadic
                || *fixed_args < args.len()
                || *callee_conv != func.conv
                || arg_aggs.iter().any(Option::is_some)
            {
                return None;
            }
            if !void {
                let tag = func.ret_type_tag?;
                let bare = crate::c5::compiler::types::strip_unsigned(tag);
                let is_f32_ret = crate::c5::compiler::types::is_float_ty(bare);
                if *fp_return != func.ret_is_fp || (func.ret_is_fp && func.is_f32(v) != is_f32_ret)
                {
                    return None;
                }
                if own != ReturnExt::None && !(own.high_word_only() && func.ret_low_word) {
                    return None;
                }
            }
            let free_tail = |r: u8| !abi.fixed_regs.has_gpr(r);
            let target_place = place_of(alloc, *fn_val);
            let (br_reg, stage) = match target_place {
                Place::IntReg(r) if TARGET_SCRATCH_CANDIDATES.contains(&r) && free_tail(r) => {
                    (Reg(r), IndirectStage::InPlace)
                }
                Place::Spill(_) => {
                    let r = TARGET_SCRATCH_CANDIDATES
                        .iter()
                        .copied()
                        .find(|&r| free_tail(r))?;
                    (Reg(r), IndirectStage::AfterMarshal)
                }
                Place::IntReg(r) if r >= 19 => {
                    let dst = TARGET_SCRATCH_CANDIDATES
                        .iter()
                        .copied()
                        .find(|&r| free_tail(r))?;
                    (Reg(dst), IndirectStage::AfterMarshal)
                }
                Place::IntReg(_) => {
                    let dst = TARGET_SCRATCH_CANDIDATES.iter().copied().find(|&r| {
                        free_tail(r)
                            && !args.iter().any(|&a| {
                                matches!(alloc.places.get(a as usize), Some(Place::IntReg(ar)) if *ar == r)
                            })
                    })?;
                    (Reg(dst), IndirectStage::BeforeMarshal)
                }
                _ => return None,
            };
            let ops = operands(
                args.as_slice(),
                fp_arg_mask,
                *arg_widths,
                arg_aggs.as_slice(),
            );
            (
                TailTarget::Indirect {
                    target: *fn_val,
                    br_reg,
                    stage,
                },
                ops,
                *fixed_args,
            )
        }
        _ => return None,
    };
    if ops.arg_aggs.iter().any(Option::is_some)
        || ops.args.iter().any(|&a| func.value_sve_kind(a).is_some())
    {
        return None;
    }
    // A stack argument would land in this function's incoming argument area.
    let plan = ops.plan(func, abi, false, fixed_args);
    if plan.scratch_bytes > 0
        || plan
            .placements
            .iter()
            .any(|p| matches!(p, super::ArgPlacement::Stack(_)))
    {
        return None;
    }
    super::ssa::emit_common::frame_outlives_no_address(func).then_some(TailCall {
        pc: v as usize,
        target: callee,
        ops,
        fixed_args,
    })
}

/// A tail call: `marshal_args`, the epilogue without the return, and `b` to
/// the callee, whose own return reaches this function's caller. The
/// epilogue restores only registers the convention preserves, none of
/// which carries an argument, and its canary check takes x16 / x17. Returns
/// where the epilogue's steps, pushed to `uw`, start.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_tail_call(
    code: &mut CodeBuf,
    tail: TailCall<'_>,
    fcx: &FnCtx,
    fixups: &mut Vec<Fixup>,
    plt_call_fixups: &mut Vec<PltCallFixup>,
    extern_sites: &mut Vec<super::UserExternCallSite>,
    extern_data_refs: &mut Vec<super::UserExternDataRef>,
    mut uw: Option<&mut Vec<super::A64Step>>,
) -> Result<usize, Unsupported> {
    let FnCtx {
        func,
        alloc,
        frame,
        scratch,
        abi,
        ..
    } = *fcx;
    let ops = tail.ops;
    let plan = ops.plan(func, abi, false, tail.fixed_args);
    if let TailTarget::Indirect {
        target,
        br_reg,
        stage: IndirectStage::BeforeMarshal,
    } = tail.target
        && let Place::IntReg(r) = place_of(alloc, target)
        && r != br_reg.0
    {
        emit_mov_reg(code, br_reg, Reg(r));
    }
    marshal_args(
        code,
        &plan,
        ops.args,
        alloc,
        scratch,
        frame,
        ops.arg_aggs,
        func,
        abi,
    )?;
    if let TailTarget::Indirect {
        target,
        br_reg,
        stage: IndirectStage::AfterMarshal,
    } = tail.target
    {
        let tp = place_of(alloc, target);
        let Some(src) = materialize_int(code, tp, scratch.primary, frame) else {
            return fail("TailCallIndirect: target not int reg / spill");
        };
        if src.0 != br_reg.0 {
            emit_mov_reg(code, br_reg, src);
        }
    }
    let start = emit_frame_exit(
        code,
        alloc,
        frame,
        func,
        abi,
        extern_sites,
        extern_data_refs,
        uw.as_deref_mut(),
    );
    match tail.target {
        TailTarget::Local(target_pc) => {
            if fcx.long_calls {
                fixups.push(Fixup {
                    native_offset: code.len(),
                    target_ent_pc: target_pc,
                    kind: BranchKind::LongB,
                });
                emit_adrp_add(code, Reg::X16);
                if let Some(steps) = uw {
                    steps.push(super::A64Step::Nop);
                    steps.push(super::A64Step::Nop);
                }
                emit(code, enc_br(Reg::X16));
            } else {
                fixups.push(Fixup {
                    native_offset: code.len(),
                    target_ent_pc: target_pc,
                    kind: BranchKind::B,
                });
                emit(code, enc_b(0));
            }
        }
        TailTarget::Import(import_index) => {
            if fcx.long_calls {
                plt_call_fixups.push(PltCallFixup {
                    instr_offset: code.len(),
                    import_index,
                    is_tail: true,
                    is_addr: true,
                });
                emit_adrp_add(code, Reg::X16);
                if let Some(steps) = uw {
                    steps.push(super::A64Step::Nop);
                    steps.push(super::A64Step::Nop);
                }
                emit(code, enc_br(Reg::X16));
            } else {
                plt_call_fixups.push(PltCallFixup {
                    instr_offset: code.len(),
                    import_index,
                    is_tail: true,
                    is_addr: false,
                });
                emit(code, enc_b(0));
            }
        }
        TailTarget::Indirect { br_reg, .. } => {
            emit(code, enc_br(br_reg));
        }
    }
    Ok(start)
}

pub(super) fn emit_call(
    code: &mut CodeBuf,
    dst: Place,
    fcx: &FnCtx,
    ops: CallSite,
    target_pc: usize,
    fixed_args: usize,
    fixups: &mut Vec<Fixup>,
    callee_is_variadic: bool,
    fp_return: bool,
) -> Emit {
    let FnCtx {
        func,
        alloc,
        frame,
        scratch,
        abi,
        ..
    } = *fcx;
    let agg_descs = &func.agg_descs;
    let CallSite {
        args,
        arg_aggs,
        ret_agg,
        ret_slot_off,
        ..
    } = ops;
    // A variadic callee is marshalled as a libc variadic call is: macOS
    // puts every variadic argument on the stack at an 8-byte stride,
    // Windows every argument in x0..x7 then the stack (a floating-point one
    // as its bit pattern, a named `float` its 32 bits), Linux in both banks
    // then the stack. `fp_arg_mask` comes from the argument types, since a
    // floating-point constant rides an integer register as its bit pattern.
    let plan = ops.plan(func, abi, callee_is_variadic, fixed_args);
    let lowered = frame.sp_lowering(plan.scratch_bytes);
    emit_stack_alloc(code, lowered, None);
    marshal_args(
        code, &plan, args, alloc, scratch, frame, arg_aggs, func, abi,
    )?;
    setup_indirect_result(code, ret_agg, ret_slot_off, agg_descs, func, frame, &plan);
    if fcx.long_calls {
        fixups.push(Fixup {
            native_offset: code.len(),
            target_ent_pc: target_pc,
            kind: BranchKind::LongBl,
        });
        emit_adrp_add(code, Reg::X16);
        emit(code, enc_blr(Reg::X16));
    } else {
        fixups.push(Fixup {
            native_offset: code.len(),
            target_ent_pc: target_pc,
            kind: BranchKind::Bl,
        });
        emit(code, enc_bl(0));
    }
    if ops.ends_path {
        return Ok(());
    }
    emit_add_sp_imm(code, lowered);
    finish_call_result(
        code,
        ret_agg,
        ret_slot_off,
        agg_descs,
        dst,
        func,
        frame,
        scratch,
        fp_return,
        abi.strict_align,
    );
    Ok(())
}

/// Point x8 at the caller's result temp before a call returning an
/// aggregate larger than 16 bytes (AAPCS64 6.9), after `marshal_args`
/// has set the argument registers; sp stands where the call lowered it
/// ([`Frame::sp_lowering`]), which an sp-relative slot compensates.
fn setup_indirect_result(
    code: &mut CodeBuf,
    ret_agg: Option<u32>,
    ret_slot_off: i64,
    agg_descs: &[super::super::ir::AggDesc],
    func: &FunctionSsa,
    frame: Frame,
    plan: &super::CallPlan,
) {
    if let Some(ai) = ret_agg
        && agg_descs[ai as usize].size > 16
        && super::abi_classify::fp_member_layout(&agg_descs[ai as usize], true).is_none()
    {
        // A homogeneous aggregate over 16 bytes still returns in v-registers,
        // not through x8.
        let slot =
            local_slot(ret_slot_off, func, frame).sp_lowered(frame.sp_lowering(plan.scratch_bytes));
        let _ = emit_frame_addr(code, Place::IntReg(8), slot, frame);
    }
}

/// Materialize a call's result. An aggregate of at most 16 bytes
/// arrives in x0/x1 and is stored into the result temp; a larger one
/// was written through x8 by the callee, so nothing remains. A scalar
/// return uses the standard register bridge.
#[allow(clippy::too_many_arguments)]
fn finish_call_result(
    code: &mut CodeBuf,
    ret_agg: Option<u32>,
    ret_slot_off: i64,
    agg_descs: &[super::super::ir::AggDesc],
    dst: Place,
    func: &FunctionSsa,
    frame: Frame,
    scratch: &ScratchPool,
    fp_return: bool,
    strict_align: bool,
) {
    if let Some(ai) = ret_agg {
        // No result slot: the call's `RetPart`s read the registers.
        if ret_slot_off == 0 {
            return;
        }
        let desc = &agg_descs[ai as usize];
        let size = desc.size;
        let slot = local_slot(ret_slot_off, func, frame);
        if let Some(members) = super::abi_classify::fp_member_layout(desc, true) {
            // AAPCS64 6.9: a homogeneous aggregate result arrives with element
            // k in v[k], a Short Vector result whole in v0, and a narrow one in
            // v0's low bytes once its widened lanes narrow back.
            if let Some((elem, lane)) = super::abi_classify::narrow_vector_lanes(desc) {
                let mut w = lane;
                while w > elem {
                    w /= 2;
                    emit(code, super::encode::enc_xtn(0, 0, w));
                }
            }
            let accesses = members
                .iter()
                .map(|&(off, msize)| (fp_store_op(msize), off));
            let (base, disp) = frame_object_base(code, slot, accesses, scratch.primary);
            for (k, &(off, msize)) in members.iter().enumerate() {
                emit_agg_store_fp_at(
                    code,
                    k as u8,
                    (base, disp),
                    off,
                    msize,
                    desc.align,
                    strict_align,
                    scratch.primary,
                    scratch.secondary,
                );
            }
        } else if size <= 16 {
            // The object's bytes alone, from x0 then x1: a copy elided into
            // a member points the slot at storage its neighbors share.
            let pieces = (0..size.div_ceil(8)).flat_map(|k| {
                crate::c5::codegen::access_pieces(8 * k, (size - 8 * k).min(8), 8, false)
            });
            let accesses = pieces.clone().map(|(o, w)| (int_unit_ops(w).1, o));
            let (base, disp) = frame_object_base(code, slot, accesses, scratch.primary);
            let mut shifted = [0u32; 2];
            for (o, w) in pieces {
                let (k, byte) = ((o / 8) as usize, o % 8);
                if byte > shifted[k] {
                    let r = Reg(k as u8);
                    emit(code, enc_lsr_imm(r, r, ((byte - shifted[k]) * 8) as u8));
                    shifted[k] = byte;
                }
                let (st, at) = (int_unit_ops(w).1, disp + i64::from(o));
                emit_mem(code, st, k as u8, base, at, scratch.primary);
            }
        }
        return;
    }
    move_call_result(code, dst, frame, fp_return);
}

/// Bridge a scalar call result to `dst`: an integer-classed result from
/// x0 (AAPCS64 6.4.1), a floating-point one from d0 (6.4.2; an f32 is
/// its s0 half), copied or reinterpreted into the destination's
/// register file.
fn move_call_result(code: &mut CodeBuf, dst: Place, frame: Frame, fp_return: bool) {
    if fp_return {
        match dst {
            Place::FpReg(r) => {
                if r != 0 {
                    emit(code, super::encode::enc_fmov_d_d(r, 0));
                }
            }
            Place::IntReg(r) => emit(code, enc_fmov_d_to_x(Reg(r), 0)),
            Place::Spill(slot) => {
                let sp_off = spill_off(frame, slot);
                emit_spill_str_d_auto(code, frame, 0, sp_off);
            }
            Place::None => {}
        }
        return;
    }
    match dst {
        Place::IntReg(r) => {
            if r != 0 {
                emit_mov_reg(code, Reg(r), Reg(0));
            }
        }
        Place::FpReg(r) => {
            // A non-FP call the allocator FP-classed: reinterpret x0 into d.
            emit(code, enc_fmov_x_to_d(r, Reg(0)));
        }
        Place::Spill(slot) => {
            let sp_off = spill_off(frame, slot);
            emit_spill_str_x_auto(code, frame, Reg(0), sp_off);
        }
        Place::None => {}
    }
}

/// Whether the argument marshal writes neither x16 nor x17, so a call
/// target staged there survives it: every argument already sits in its
/// planned location, and no aggregate, stack or va_list path needs the
/// pair.
pub(super) fn marshal_leaves_branch_scratch(
    plan: &super::CallPlan,
    args: &[u32],
    alloc: &Allocation,
    callee_variadic: bool,
) -> bool {
    if callee_variadic {
        return false;
    }
    plan.placements.iter().zip(args).all(|(placement, &a)| {
        let src = alloc.places.get(a as usize).copied().unwrap_or(Place::None);
        match placement {
            super::ArgPlacement::IntReg(r) => matches!(src, Place::IntReg(s) if s == *r),
            super::ArgPlacement::FpReg(r) => matches!(src, Place::FpReg(s) if s == *r),
            _ => false,
        }
    })
}

/// Whether the call's indirect result routes through x8, which the
/// address computation may reach through the scratch pair.
pub(super) fn indirect_result_takes_x8(
    ret_agg: Option<u32>,
    agg_descs: &[super::super::ir::AggDesc],
) -> bool {
    ret_agg.is_some_and(|ai| {
        agg_descs[ai as usize].size > 16
            && super::abi_classify::fp_member_layout(&agg_descs[ai as usize], true).is_none()
    })
}

/// A call through a function pointer: `blr` where the target sits when the
/// marshal fills that register with nothing else, else from x16 / x17, a
/// caller-saved scratch the marshal leaves, or a reserved stack cell.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_call_indirect(
    code: &mut CodeBuf,
    dst: Place,
    fcx: &FnCtx,
    ops: CallSite,
    target: u32,
    callee_variadic: bool,
    fixed_args: usize,
    fp_return: bool,
    extern_data_refs: &mut Vec<UserExternDataRef>,
) -> Emit {
    let FnCtx {
        func,
        alloc,
        frame,
        scratch,
        abi,
        ..
    } = *fcx;
    let agg_descs = &func.agg_descs;
    let CallSite {
        args,
        arg_aggs,
        ret_agg,
        ret_slot_off,
        ..
    } = ops;
    let target_place = place_of(alloc, target);
    // The allocator's caller-saved pool includes x9..x15, so an argument
    // source may sit in one; the target must avoid those while the marshal
    // reads them.
    let mut arg_source_regs: alloc::vec::Vec<u8> = alloc::vec::Vec::with_capacity(args.len());
    // An aggregate given as its parts reads them from their places.
    let parts = |a: u32| match func.insts.get(a as usize) {
        Some(Inst::AggParts { parts, .. }) => &parts[..],
        _ => &[],
    };
    for &a in args.iter().chain(args.iter().flat_map(|&a| parts(a))) {
        if let Some(Place::IntReg(r)) = alloc.places.get(a as usize) {
            arg_source_regs.push(*r);
        }
    }
    // A non-variadic call plans every argument as fixed, which also serves a
    // prototype the walker could not recover.
    let mut plan = ops.plan(func, abi, callee_variadic, fixed_args);
    // A target in a register the marshal does not write is called where it
    // is: no other argument lands in it, and it is neither the scratch
    // pair, x19, which a lowering may take as a third scratch, nor x8,
    // which carries an indirect result's address.
    let in_place = match target_place {
        Place::IntReg(r)
            if !matches!(r, 8 | 16 | 17 | 19)
                && !plan.int_regs_besides(args, target).any(|p| p == r) =>
        {
            Some(Reg(r))
        }
        _ => None,
    };
    // The branch registers x16 / x17 are preferred when the marshal
    // leaves them alone; the allocator's caller-saved pool follows.
    let branch_scratch_free = marshal_leaves_branch_scratch(&plan, args, alloc, callee_variadic)
        && !indirect_result_takes_x8(ret_agg, agg_descs);
    let free_target_reg = in_place.or_else(|| {
        [16u8, 17]
            .into_iter()
            .filter(|_| branch_scratch_free)
            .chain(TARGET_SCRATCH_CANDIDATES.iter().copied())
            .find(|&r| !arg_source_regs.contains(&r) && !abi.fixed_regs.has_gpr(r))
            .map(Reg)
    });
    let staged_off = match free_target_reg {
        Some(_) => None,
        None => {
            // One 16-byte cell keeps the area 16-aligned; the argument
            // slots stay below the original scratch_bytes.
            plan.scratch_bytes += 16;
            Some(plan.scratch_bytes - 16)
        }
    };
    let target_r = match materialize_int(code, target_place, scratch.primary, frame) {
        Some(r) => r,
        None => return fail("CallIndirect: target not int reg / spill"),
    };
    let target_reg = match free_target_reg {
        Some(r) => {
            if target_r.0 != r.0 {
                emit_mov_reg(code, r, target_r);
            }
            r
        }
        None => {
            if target_r.0 != scratch.primary.0 {
                emit_mov_reg(code, scratch.primary, target_r);
            }
            scratch.primary
        }
    };
    let lowered = frame.sp_lowering(plan.scratch_bytes);
    emit_stack_alloc(code, lowered, None);
    if let Some(off) = staged_off {
        emit_sp_str_x_auto(code, target_reg, off);
    }
    marshal_args(
        code, &plan, args, alloc, scratch, frame, arg_aggs, func, abi,
    )?;
    setup_indirect_result(code, ret_agg, ret_slot_off, agg_descs, func, frame, &plan);
    // The marshal consumed every argument source, so x16 is free to
    // carry the staged pointer to the blr.
    let call_reg = match staged_off {
        Some(off) => {
            emit_sp_ldr_x(code, Reg(16), off);
            Reg(16)
        }
        None => target_reg,
    };
    if abi.hardening.guard_cf {
        emit_guard_check(code, call_reg, extern_data_refs);
        emit(code, enc_blr(Reg(15)));
    } else {
        emit(code, enc_blr(call_reg));
    }
    if ops.ends_path {
        return Ok(());
    }
    emit_add_sp_imm(code, lowered);
    finish_call_result(
        code,
        ret_agg,
        ret_slot_off,
        agg_descs,
        dst,
        func,
        frame,
        scratch,
        fp_return,
        abi.strict_align,
    );
    Ok(())
}

/// The pointer `-mguard=cf` checks an indirect call's target through.
const GUARD_CHECK: &str = "__guard_check_icall_fptr";

/// `-mguard=cf`: check `target` through `__guard_check_icall_fptr`, which
/// takes it in x15 and keeps x0-x15 and the vector registers -- so the
/// argument registers, the indirect-result register and the target survive
/// it -- while x16 carries the pointer. The call then goes through x15.
fn emit_guard_check(code: &mut CodeBuf, target: Reg, refs: &mut Vec<UserExternDataRef>) {
    if target.0 != 15 {
        emit_mov_reg(code, Reg(15), target);
    }
    refs.push(UserExternDataRef {
        instr_offset: code.len(),
        symbol_name: GUARD_CHECK.into(),
        direct_pcrel: None,
        import_slot: false,
    });
    emit(code, super::encode::enc_adrp(Reg(16), 0));
    emit(code, super::encode::enc_add_imm(Reg(16), Reg(16), 0));
    emit(code, super::encode::enc_ldr_imm(Reg(16), Reg(16), 0));
    emit(code, enc_blr(Reg(16)));
}

/// The argument values of one call, for the marshalling passes.
struct CallArgs<'a> {
    plan: &'a super::CallPlan,
    args: &'a [u32],
    alloc: &'a Allocation,
    func: &'a FunctionSsa,
    scratch: &'a ScratchPool,
    frame: Frame,
    arg_aggs: &'a [Option<u32>],
    agg_descs: &'a [super::super::ir::AggDesc],
    abi: super::Abi,
    /// Per argument, its SVE kind.
    sve: Vec<Option<LoadKind>>,
}

impl CallArgs<'_> {
    fn arg_place(&self, i: usize) -> Place {
        place_of(self.alloc, self.args[i])
    }

    /// Argument `i` is an SVE value the plan passes by reference.
    fn sve_by_ref(&self, i: usize) -> bool {
        self.sve[i].is_some()
            && matches!(
                self.plan.placements[i],
                super::ArgPlacement::IntReg(_) | super::ArgPlacement::Stack(_)
            )
    }

    /// The copies of the SVE arguments passed by reference, in argument
    /// order, each with its slot; an address bound for the stack is
    /// stored there now, one for a register once the registers are set.
    fn copy_sve_args(&self, code: &mut CodeBuf, at_reg: bool) -> Emit {
        let (mut z, mut p) = (0u32, 0u32);
        for i in 0..self.args.len() {
            if !self.sve_by_ref(i) {
                continue;
            }
            let pred = self.sve[i] == Some(LoadKind::SvePredicate);
            let k = if pred { &mut p } else { &mut z };
            let slot = self.frame.sve.out_slot(pred, *k);
            *k += 1;
            let value = self.args[i];
            match (at_reg, self.plan.placements[i]) {
                (false, place) => {
                    super::sve::store_copy(code, self.frame, self.alloc, value, pred, slot)?;
                    if let super::ArgPlacement::Stack(off) = place {
                        let t = self.scratch.primary;
                        super::sve::slot_address(code, self.frame, !pred, slot, t);
                        emit_mem(
                            code,
                            super::encode::STR_X,
                            t.0,
                            Reg(31),
                            off.into(),
                            self.scratch.secondary,
                        );
                    }
                }
                (true, super::ArgPlacement::IntReg(r)) => {
                    super::sve::slot_address(code, self.frame, !pred, slot, Reg(r));
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// SVE vectors in z0-z7 and predicates in p0-p3, each file one parallel
    /// copy; a scalar FP argument joins the vectors', whose registers its
    /// own alias.
    fn marshal_sve_regs(&self, code: &mut CodeBuf) -> Emit {
        use super::ssa::reg_alloc::VecWidth;
        let mut z: Vec<(Place, Place, VecWidth)> = Vec::new();
        let mut preds = Vec::new();
        for (i, &placement) in self.plan.placements.iter().enumerate() {
            match placement {
                super::ArgPlacement::FpReg(r) => {
                    let w = if self.sve[i].is_some() {
                        VecWidth::Scalable
                    } else {
                        VecWidth::Scalar
                    };
                    let src = self.arg_place(i);
                    if matches!(src, Place::FpReg(_)) || w == VecWidth::Scalable {
                        z.push((src, Place::FpReg(r), w));
                    }
                }
                super::ArgPlacement::PredReg(r) => {
                    let Some(from) = self.alloc.sve.pred_place(self.args[i]) else {
                        return fail("Call: SVE predicate argument has no place");
                    };
                    preds.push((from, super::super::ssa::sve_alloc::PredPlace::Reg(r)));
                }
                _ => {}
            }
        }
        // A spilled vector is reloaded once the register moves read their sources.
        let (moves, loads): (Vec<_>, Vec<_>) =
            z.into_iter().partition(|m| matches!(m.0, Place::FpReg(_)));
        let mut moves = moves;
        super::ssa::emit_common::schedule_fp_place_moves(
            &super::ssa::emit_common::Aarch64Backend::default(),
            code,
            &mut moves,
            self.frame,
            self.frame.fp_scratch[1],
            self.frame.fp_scratch[0],
        );
        for (src, dst, _) in loads {
            super::sve::emit_z_copy(code, src, dst, self.frame)?;
        }
        for (i, &placement) in self.plan.placements.iter().enumerate() {
            let super::ArgPlacement::FpReg(r) = placement else {
                continue;
            };
            let ap = self.arg_place(i);
            if self.sve[i].is_some() || matches!(ap, Place::FpReg(_)) {
                continue;
            }
            let Some(src) = materialize_fp_shifted(code, ap, r, self.frame, self.sp_shift()) else {
                return fail("Call: FP arg not fp reg / spill");
            };
            if src != r {
                emit(code, super::encode::enc_fmov_d_d(r, src));
            }
        }
        super::sve::schedule_pred_moves(code, self.frame, &mut preds);
        Ok(())
    }

    /// How far the call lowered sp ([`Frame::sp_lowering`]), which an
    /// sp-relative spill reload adds.
    fn sp_shift(&self) -> u32 {
        self.frame.sp_lowering(self.plan.scratch_bytes)
    }

    /// Argument `i`'s value in an integer register, reloaded into `into`
    /// when spilled, with the call's sp lowering applied.
    fn arg_int(&self, code: &mut CodeBuf, i: usize, into: Reg) -> Option<Reg> {
        // A value the allocator left to the call (`Allocation::call_set`),
        // an sp-based address reaching over the call's sp lowering.
        match self.alloc.folded.call_set.get(&self.args[i]) {
            Some(&ArgSet::Imm(k)) => {
                load_imm64(code, into, k as u64);
                return Some(into);
            }
            Some(&ArgSet::Local(off)) => {
                let loc = local_slot(off, self.func, self.frame).sp_lowered(self.sp_shift());
                emit_frame_addr(code, Place::IntReg(into.0), loc, self.frame).ok()?;
                return Some(into);
            }
            // An `adrp` / `add` pair, relocated as the walker records.
            Some(&set @ (ArgSet::Data(_) | ArgSet::Code(_))) => {
                code.note_address(code.len(), self.args[i], set);
                emit_adrp_add(code, into);
                return Some(into);
            }
            None => {}
        }
        // A frame load it left to the call (`Allocation::stack_load`): an
        // ordinary local, read while sp stands lowered for the call.
        if let Some(&(off, disp, kind)) = self.alloc.folded.stack_load.get(&self.args[i]) {
            let op = int_load_op(kind)?;
            let fp_off =
                super::ssa::emit_common::c5_slot_to_fp_offset(off, 16, self.frame.locals_shift());
            let loc = FrameLoc::at_fp(self.frame, fp_off)
                .shifted(disp)
                .sp_lowered(self.sp_shift());
            let t = if into == self.scratch.secondary {
                self.scratch.primary
            } else {
                self.scratch.secondary
            };
            emit_frame_mem(code, op, into.0, loc, t);
            return Some(into);
        }
        materialize_int_shifted(code, self.arg_place(i), into, self.frame, self.sp_shift())
    }

    /// Stack slots first: each source is read into a scratch and stored to
    /// the host-stack overflow region, preserving any source register that
    /// a later pass touches. The region sits at `[sp + off]` in the
    /// call's argument area.
    fn marshal_stack_args(&self, code: &mut CodeBuf) -> Emit {
        for (i, &placement) in self.plan.placements.iter().enumerate() {
            let super::ArgPlacement::Stack(off) = placement else {
                continue;
            };
            if self.sve[i].is_some() {
                continue;
            }
            let ap = self.arg_place(i);
            let bytes = self.plan.stack_widths.bytes(i);
            if let Place::FpReg(_) = ap {
                let Some(dn) = materialize_fp_shifted(code, ap, 0u8, self.frame, self.sp_shift())
                else {
                    return fail("Call: FP stack arg not fp reg / spill");
                };
                let op = if bytes == 4 {
                    super::encode::STR_S
                } else {
                    super::encode::STR_D
                };
                emit_mem(code, op, dn, Reg(31), off.into(), self.scratch.primary);
            } else {
                // A zero constant the call sets is stored from xzr / wzr.
                let zero = self.alloc.folded.call_set.get(&self.args[i]) == Some(&ArgSet::Imm(0));
                let src = if zero {
                    Reg(31)
                } else {
                    let Some(src) = self.arg_int(code, i, self.scratch.primary) else {
                        return fail("Call: stack arg not int reg / spill");
                    };
                    src
                };
                let op = match bytes {
                    1 => super::encode::STRB,
                    2 => super::encode::STRH,
                    4 => super::encode::STR_W,
                    _ => super::encode::STR_X,
                };
                emit_mem(code, op, src.0, Reg(31), off.into(), self.scratch.secondary);
            }
        }
        Ok(())
    }

    /// Aggregates passed on the caller's stack (AAPCS64 5.4.2), copied to
    /// [sp + off] before the register marshal overwrites the value register
    /// that holds the source address; x16 / x17 hold no argument here.
    fn marshal_struct_stack_args(&self, code: &mut CodeBuf) -> Emit {
        for (i, &placement) in self.plan.placements.iter().enumerate() {
            // `from`: the first byte on the stack, past a split composite's register word.
            let (off, from, size, align) = match placement {
                super::ArgPlacement::StructStack { off, size, align } => (off, 0, size, align),
                super::ArgPlacement::StructSplit {
                    off, size, align, ..
                } => (off, 8, size, align),
                _ => continue,
            };
            let Some(src) = self.arg_int(code, i, self.scratch.primary) else {
                return fail("Call: struct stack arg not int reg / spill");
            };
            if src.0 != self.scratch.primary.0 {
                emit_mov_reg(code, self.scratch.primary, src);
            }
            // The slot is 8-aligned (5.4.2); the source object's alignment bounds
            // the unit.
            let unit = super::super::access_chunk(align, self.abi.strict_align, 8);
            let (temp, sbase) = (self.scratch.secondary, self.scratch.primary);
            let whole = size - (size - from) % unit;
            let units = (from..whole).step_by(unit as usize).map(|c| (c, unit));
            let tail =
                super::super::access_pieces(whole, size - whole, align, self.abi.strict_align);
            let pieces = units.chain(tail);
            let reach = |(c, w): (u32, u32)| {
                let (load, store) = int_unit_ops(w);
                load.offset(c.into()).is_some() && store.offset((off + c - from).into()).is_some()
            };
            if pieces.clone().all(reach) {
                for (c, w) in pieces {
                    emit_copy_unit(code, w, temp, sbase, c, Reg(31), off + c - from);
                }
                continue;
            }
            // Past the offset forms the destination takes a pool register,
            // saved below sp around the copy.
            let what = "a stack argument copy past the offset forms";
            let [dbase] = borrow_regs::<1>(&[], self.abi.fixed_regs, what)?;
            emit(code, enc_str_pre(dbase, Reg(31), -16));
            emit_sp_plus_off(code, dbase, off + 16);
            if from > 0 {
                emit(code, enc_add_imm(sbase, sbase, from));
            }
            emit_block_copy(code, unit, &[temp], sbase, dbase, size - from);
            emit(code, enc_ldr_post(dbase, Reg(31), 16));
        }
        Ok(())
    }

    /// FP arguments before the integer ones, since an FP value can sit in an
    /// integer register as a bit pattern the integer marshal overwrites. The
    /// d-to-d moves are a parallel copy scheduled first, with the second FP
    /// scratch breaking cycles; spilled and integer sources then
    /// materialize into their targets.
    fn marshal_fp_args(&self, code: &mut CodeBuf) -> Emit {
        if self.sve.iter().any(Option::is_some) {
            return self.marshal_sve_regs(code);
        }
        let mut fp_moves: Vec<(u8, u8)> = Vec::new();
        for (i, &placement) in self.plan.placements.iter().enumerate() {
            if let super::ArgPlacement::FpReg(r) = placement
                && let Place::FpReg(s) = self.arg_place(i)
                && s != r
            {
                fp_moves.push((s, r));
            }
        }
        schedule_dreg_moves(code, &mut fp_moves, self.frame.fp_scratch[1]);
        for (i, &placement) in self.plan.placements.iter().enumerate() {
            let super::ArgPlacement::FpReg(r) = placement else {
                continue;
            };
            let ap = self.arg_place(i);
            // Register-to-register moves were scheduled above.
            if let Place::FpReg(_) = ap {
                continue;
            }
            let Some(src) = materialize_fp_shifted(code, ap, r, self.frame, self.sp_shift()) else {
                return fail("Call: FP arg not fp reg / spill");
            };
            if src != r {
                emit(code, super::encode::enc_fmov_d_d(r, src));
            }
        }
        Ok(())
    }

    /// AAPCS64 6.8.2 HFA and HVA arguments: each member loads into its own FP
    /// register from the aggregate's address, after the scalar FP moves
    /// consumed their d-register sources and before the integer marshal
    /// overwrites the base register. Integer-class `StructRegs` take the
    /// eightbyte path.
    fn marshal_hfa_args(&self, code: &mut CodeBuf) -> Emit {
        for (i, &placement) in self.plan.placements.iter().enumerate() {
            let super::ArgPlacement::StructRegs { regs, n, align } = placement else {
                continue;
            };
            if n == 0 || !regs[0].is_fp {
                continue;
            }
            let members = self.arg_aggs.get(i).copied().flatten().and_then(|idx| {
                let d = &self.agg_descs[idx as usize];
                super::abi_classify::fp_member_layout(d, false)
            });
            let Some(base) = self.arg_int(code, i, self.scratch.primary) else {
                return fail("Call: SIMD-class arg not int reg / spill");
            };
            for (k, cr) in regs.iter().take(n as usize).enumerate() {
                let (off, msize) = members
                    .as_ref()
                    .and_then(|m| m.get(k).copied())
                    .unwrap_or(((k as u32) * 8, 8));
                emit_agg_load_fp(
                    code,
                    cr.reg,
                    base,
                    off,
                    msize,
                    align,
                    self.abi.strict_align,
                    self.scratch.secondary,
                );
            }
        }
        Ok(())
    }

    /// Integer placements and aggregate base addresses form one parallel
    /// register move: a `StructRegs` base goes into its own first eightbyte
    /// register `regs[0]` (overwritten by its own eightbyte last), never a
    /// shared scratch, so one aggregate's loads cannot clobber another's
    /// pending base. Non-register sources then materialize into their
    /// targets.
    fn marshal_int_args(&self, code: &mut CodeBuf) -> Emit {
        let mut int_moves: Vec<(u8, u8)> = Vec::new();
        for (i, &placement) in self.plan.placements.iter().enumerate() {
            let dst = match placement.register_part() {
                super::ArgPlacement::IntReg(r) => r,
                // HFA aggregates (regs[0] is an FP register) loaded already.
                super::ArgPlacement::StructRegs { regs, n, .. } if n > 0 && !regs[0].is_fp => {
                    regs[0].reg
                }
                _ => continue,
            };
            if let Place::IntReg(s) = self.arg_place(i)
                && s != dst
            {
                int_moves.push((s, dst));
            }
        }
        schedule_int_reg_moves(code, &mut int_moves, self.scratch.primary);
        for (i, &placement) in self.plan.placements.iter().enumerate() {
            let super::ArgPlacement::IntReg(r) = placement else {
                continue;
            };
            if self.sve[i].is_some() {
                continue;
            }
            let ap = self.arg_place(i);
            match ap {
                Place::IntReg(_) => {}
                Place::FpReg(dn) => {
                    emit(code, enc_fmov_d_to_x(Reg(r), dn));
                }
                Place::Spill(_) | Place::None => {
                    let Some(src) = self.arg_int(code, i, Reg(r)) else {
                        return fail("Call: int arg not int reg / spill");
                    };
                    if src.0 != r {
                        emit_mov_reg(code, Reg(r), src);
                    }
                }
            }
        }
        for (i, &placement) in self.plan.placements.iter().enumerate() {
            let super::ArgPlacement::StructRegs { regs, n, .. } = placement.register_part() else {
                continue;
            };
            if n == 0 || regs[0].is_fp || matches!(self.arg_place(i), Place::IntReg(_)) {
                continue;
            }
            let dst = regs[0].reg;
            let Some(src) = self.arg_int(code, i, Reg(dst)) else {
                return fail("Call: int arg not int reg / spill");
            };
            if src.0 != dst {
                emit_mov_reg(code, Reg(dst), src);
            }
        }
        Ok(())
    }

    /// Load each integer-class aggregate's eightbytes from the base now in
    /// `regs[0]`. The high eightbytes load first; `regs[0]` (the base) is
    /// read last, overwritten by its own eightbyte -- a composed one
    /// accumulates in scratch first.
    fn load_struct_eightbytes(&self, code: &mut CodeBuf) -> Emit {
        let strict = self.abi.strict_align;
        for (i, &placement) in self.plan.placements.iter().enumerate() {
            match placement.register_part() {
                super::ArgPlacement::StructRegs { regs, n, align } if n > 0 && !regs[0].is_fp => {
                    let base = regs[0].reg;
                    // The eightbyte at `off`, or what of it the aggregate holds.
                    let size = self
                        .arg_aggs
                        .get(i)
                        .copied()
                        .flatten()
                        .map_or(8 * u32::from(n), |ai| self.agg_descs[ai as usize].size);
                    let width = |off: u32| size.saturating_sub(off).clamp(1, 8);
                    for k in (1..n as usize).rev() {
                        let off = (k as u32) * 8;
                        emit_agg_load_int(
                            code,
                            Reg(regs[k].reg),
                            Reg(base),
                            off,
                            width(off),
                            align,
                            strict,
                            self.scratch.primary,
                        );
                    }
                    let w = width(0);
                    if w.is_power_of_two() && super::super::access_unit(0, w, align, strict) == w {
                        emit(code, enc_load_unit(w, Reg(base), Reg(base), 0));
                    } else {
                        emit_agg_load_int(
                            code,
                            self.scratch.primary,
                            Reg(base),
                            0,
                            width(0),
                            align,
                            strict,
                            self.scratch.secondary,
                        );
                        emit_mov_reg(code, Reg(base), self.scratch.primary);
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// Place every call argument into its AAPCS64 slot in an order that
/// survives source / target overlaps: each register bank is a parallel
/// copy whose residual cycles break through one scratch-mediated move.
/// Passes: the copies of the SVE arguments passed by reference, stack
/// slots, stack aggregates, FP and SVE registers, HFA members, integer
/// registers, aggregate eightbytes, the copies' addresses.
#[allow(clippy::too_many_arguments)]
/// The call with each aggregate argument given as an `Inst::AggParts`
/// (`passes::agg_parts`) as one scalar per part, in the part's register;
/// `None` when no argument is one.
#[allow(clippy::type_complexity)]
fn expand_parts(
    plan: &super::CallPlan,
    args: &[u32],
    arg_aggs: &[Option<u32>],
    insts: &[Inst],
) -> Emit<Option<(super::CallPlan, Vec<u32>, Vec<Option<u32>>)>> {
    let parts_of = |v: u32| match insts.get(v as usize) {
        Some(Inst::AggParts { parts, .. }) => Some(parts),
        _ => None,
    };
    if !args.iter().any(|&v| parts_of(v).is_some()) {
        return Ok(None);
    }
    let mut out = plan.clone();
    out.placements.clear();
    // The positions move, and a stack argument's width with its own.
    out.stack_widths = crate::c5::ir::ArgWidths::default();
    let (mut values, mut aggs) = (Vec::new(), Vec::new());
    for (i, (&v, &placement)) in args.iter().zip(&plan.placements).enumerate() {
        let Some(parts) = parts_of(v) else {
            out.stack_widths
                .set(values.len(), plan.stack_widths.bytes(i));
            values.push(v);
            aggs.push(arg_aggs.get(i).copied().flatten());
            out.placements.push(placement);
            continue;
        };
        let super::ArgPlacement::StructRegs { regs, n, .. } = placement else {
            return fail("AggParts argument: placement takes no parts");
        };
        if parts.len() != n as usize {
            return fail("AggParts argument: parts do not match its registers");
        }
        for (&part, cr) in parts.iter().zip(regs.iter()) {
            out.placements.push(match cr.is_fp {
                true => super::ArgPlacement::FpReg(cr.reg),
                false => super::ArgPlacement::IntReg(cr.reg),
            });
            values.push(part);
            aggs.push(None);
        }
    }
    Ok(Some((out, values, aggs)))
}

pub(super) fn marshal_args(
    code: &mut CodeBuf,
    plan: &super::CallPlan,
    args: &[u32],
    alloc: &Allocation,
    scratch: &ScratchPool,
    frame: Frame,
    arg_aggs: &[Option<u32>],
    func: &FunctionSsa,
    abi: super::Abi,
) -> Emit {
    let expanded = expand_parts(plan, args, arg_aggs, &func.insts)?;
    let (plan, args, arg_aggs) = match &expanded {
        Some((p, a, g)) => (p, a.as_slice(), g.as_slice()),
        None => (plan, args, arg_aggs),
    };
    let call = CallArgs {
        plan,
        args,
        alloc,
        func,
        scratch,
        frame,
        arg_aggs,
        agg_descs: &func.agg_descs,
        abi,
        sve: args.iter().map(|&a| func.value_sve_kind(a)).collect(),
    };
    call.copy_sve_args(code, false)?;
    call.marshal_stack_args(code)?;
    call.marshal_struct_stack_args(code)?;
    call.marshal_fp_args(code)?;
    call.marshal_hfa_args(code)?;
    call.marshal_int_args(code)?;
    call.load_struct_eightbytes(code)?;
    call.copy_sve_args(code, true)
}
