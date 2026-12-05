use super::*;

/// `Inst::Intrinsic` lowering, operands from the allocator's `Place`s.
pub(super) fn emit_intrinsic(
    code: &mut CodeBuf,
    func: &FunctionSsa,
    abi: super::Abi,
    kind: i64,
    args: &[u32],
    dst: Place,
    v: super::super::ir::ValueId,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    use crate::c5::op::Intrinsic as I;
    let Some(intrinsic) = I::from_i64(kind) else {
        return fail("intrinsic: unknown discriminant");
    };
    match intrinsic {
        // Resolved to an `Imm` before lowering; reaching here is a
        // pass-ordering bug.
        I::ConstantP | I::ObjectSize | I::SubobjectBound | I::BuiltinArg => {
            fail("a deferred builtin must be resolved before lowering")
        }
        I::VaStart if aarch64_host_variadic_callee(func, abi) => {
            emit_va_start_aapcs64(code, func, abi, args, alloc, frame, scratch)
        }
        I::VaStart => emit_va_start_cursor(code, func, abi, args, alloc, frame, scratch),
        // The `__va_list` struct is the target's `va_list` whether or not the
        // current function is variadic: a non-variadic forwarder walks it too,
        // so the gate is the ABI, not `func.is_variadic`.
        I::VaArg if abi.aarch64_host_variadic() => {
            emit_va_arg_aapcs64(code, args, dst, func, alloc, frame, scratch)
        }
        I::VaArg => emit_va_arg_cursor(code, func, args, dst, alloc, frame, scratch),
        // No teardown for the cursor model. args[0] is unused.
        I::VaEnd => Ok(()),
        I::VaCopy if abi.aarch64_host_variadic() => {
            emit_va_copy_aapcs64(code, args, alloc, frame, scratch)
        }
        I::VaCopy => emit_va_copy_cursor(code, args, alloc, frame, scratch),
        I::Alloca => emit_alloca(code, args, dst, alloc, frame, scratch),
        I::SveVlBytes | I::SvePlBytes => {
            let Some(rd) = int_or_spill_scratch(dst, scratch) else {
                return fail("SVE length: dst not int reg / spill");
            };
            // `cntb xd` or `cntd xd`: the vector bytes, or the doublewords,
            // which are the predicate bytes.
            let (base, mnem) = if intrinsic == I::SveVlBytes {
                (0x0420_E3E0, "cntb")
            } else {
                (0x04E0_E3E0, "cntd")
            };
            emit(code, insn!(base | u32::from(rd.0), mnem, [text::x(rd)]));
            store_spilled_int(code, frame, dst, rd);
            Ok(())
        }
        I::SveLoadZ | I::SveLoadP | I::SveStoreZ | I::SveStoreP => {
            super::sve::emit_sve_access(code, intrinsic, (args, v, dst), alloc, frame, scratch)
        }
        I::SveLd1B
        | I::SveLd1H
        | I::SveLd1W
        | I::SveLd1D
        | I::SveSt1B
        | I::SveSt1H
        | I::SveSt1W
        | I::SveSt1D => super::sve_rows::emit_governed_access(
            code,
            intrinsic,
            (args, dst),
            alloc,
            frame,
            scratch,
        ),
        I::AllocaSave => emit_alloca_save(code, dst, frame, scratch),
        I::AllocaRestore => emit_alloca_restore(code, args, alloc, frame, scratch),
        I::SetjmpAArch64 => emit_setjmp(code, args, dst, alloc, frame, scratch),
        I::LongjmpAArch64 => emit_longjmp(code, args, alloc, frame, scratch),
        I::CoroInit => emit_coro_init(code, args, alloc, frame, abi),
        I::CoroSwitch => emit_coro_switch(code, args, alloc, frame, abi),
        // fma / fmaf lower to Inst::Fma at the call site, so they never
        // reach the Inst::Intrinsic dispatch.
        I::Fma | I::Fmaf => fail("intrinsic: fma / fmaf lower to Inst::Fma, not Inst::Intrinsic"),
        // `brk #0` raises a breakpoint / illegal-state exception.
        I::Trap => {
            emit(code, super::encode::enc_brk(0));
            Ok(())
        }
        // `yield`, the AArch64 spin-loop hint.
        I::CpuRelax => {
            emit(code, insn!(0xD503_203F, "yield", []));
            Ok(())
        }
        // `dmb ish`, a full barrier across the inner shareable domain:
        // the seq_cst, release and acq_rel thread fences (C11 7.17.4.1).
        I::AtomicThreadFence | I::AtomicReleaseFence => {
            emit(code, insn!(0xD503_3BBF, "dmb", [text::lit("ish")]));
            Ok(())
        }
        // `dmb ishld`: the acquire fence orders earlier loads before
        // later loads and stores.
        I::AtomicAcquireFence => {
            emit(code, insn!(0xD503_39BF, "dmb", [text::lit("ishld")]));
            Ok(())
        }
        // A signal fence (C11 7.17.4.2) needs no instruction.
        I::AtomicSignalFence => Ok(()),
        // The x86-only forms; the source gates each on the target.
        I::X87StoreControlWord | I::X87LoadControlWord => {
            fail("x87 control word intrinsic is x86-only")
        }
        I::X86FxSave | I::X86FxRestore => fail("fxsave / fxrstor intrinsic is x86-only"),
        I::X86Sgdt
        | I::X86Sidt
        | I::X86Sldt
        | I::X86Str
        | I::X86Lgdt
        | I::X86Lidt
        | I::X86Lldt
        | I::X86Clflush => fail("descriptor-table intrinsic is x86-only"),
        I::Divq128 => fail("divq intrinsic is x86-64 only"),
        // `dsb ish`: data synchronization barrier over the inner shareable
        // domain.
        I::AArch64DsbIsh => {
            emit(code, insn!(0xD503_3B9F, "dsb", [text::lit("ish")]));
            Ok(())
        }
        // `isb`: instruction synchronization barrier.
        I::AArch64Isb => {
            emit(code, insn!(0xD503_3FDF, "isb", []));
            Ok(())
        }
        I::AArch64DcCvau | I::AArch64IcIvau => {
            emit_cache_op(code, intrinsic, args, alloc, frame, scratch)
        }
        I::AArch64ReadCacheType => emit_read_cache_type(code, args, alloc, frame, scratch),
        I::Atomic128CmpXchg | I::Atomic128Xchg | I::Atomic128FetchAnd | I::Atomic128FetchOr => {
            emit_atomic128(code, intrinsic, args, alloc, frame, scratch)
        }
        I::Atomic128Load | I::Atomic128Store | I::Atomic128LoadEx | I::Atomic128StoreEx => {
            emit_atomic128_ldst(code, intrinsic, args, alloc, frame, scratch)
        }
        I::Atomic128StoreInsert => emit_atomic128_store_insert(code, args, alloc, frame, scratch),
        I::Sqrt
        | I::Sqrtf
        | I::Fabs
        | I::Fabsf
        | I::Floor
        | I::Floorf
        | I::Ceil
        | I::Ceilf
        | I::Trunc
        | I::Truncf => emit_unary_fp(code, intrinsic, args, dst, v, func, alloc, frame),
        // __builtin_frame_address(0); a level above 0 adds a load chain.
        I::FrameAddress => emit_frame_register(code, dst, frame, Reg(29), "FrameAddress"),
        I::FuncletFrame => emit_frame_register(code, dst, frame, Reg(29), "FuncletFrame"),
        // The frame record tops the frame, below a variadic callee's
        // register save area.
        I::EstablisherFrame => {
            let Some(rd) = int_or_spill_scratch(dst, scratch) else {
                return fail("EstablisherFrame: dst not int reg / spill");
            };
            let above = 16 + i64::from(frame.va_save_bytes);
            super::mem::emit_reg_disp(code, rd, Reg(29), above);
            store_spilled_int(code, frame, dst, rd);
            Ok(())
        }
        // A `register T v asm("sp")` read; `add` reads register 31 as sp.
        I::StackPointer => emit_frame_register(code, dst, frame, Reg(31), "StackPointer"),
        // A `register T v asm("x18")` read: the allocator never assigns
        // x18, so it holds the value the OS put there.
        I::PlatformRegister => emit_frame_register(code, dst, frame, Reg(18), "PlatformRegister"),
        I::ReturnAddress => emit_return_address(code, args, dst, alloc, frame, scratch),
        I::FunctionPrefix => {
            let (rd, [target]) = (int_or_spill_scratch(dst, scratch), args) else {
                return fail("FunctionPrefix: expected 1 arg");
            };
            let Some(rd) = rd else {
                return fail("FunctionPrefix: dst not int reg / spill");
            };
            let Some(r) = materialize_int(code, place_of(alloc, *target), scratch.primary, frame)
            else {
                return fail("FunctionPrefix: target not int reg / spill");
            };
            emit(code, super::encode::enc_ldur(rd, r, -8));
            store_spilled_int(code, frame, dst, rd);
            Ok(())
        }
        // The walker lowers the bit-count and byte-swap builtins to
        // `Inst::BitCount` / `Inst::Bswap`; they never reach codegen as an
        // `Inst::Intrinsic`.
        I::Clz
        | I::Ctz
        | I::Popcount
        | I::Clzll
        | I::Ctzll
        | I::Popcountll
        | I::Clrsb
        | I::Clrsbll
        | I::Parity
        | I::Parityll
        | I::Ffs
        | I::Ffsll
        | I::Bswap16
        | I::Bswap32
        | I::Bswap64 => fail("intrinsic: bit builtin reached codegen"),
    }
}

/// Whether the lowering of `intrinsic` needs the frame record: it reads
/// fp, moves sp, or overwrites x30. The rest are register and memory
/// instructions that run on the caller's frame. No lowering calls a
/// helper. The match names every intrinsic, so a new one states its answer.
pub(super) fn intrinsic_keeps_frame(intrinsic: crate::c5::op::Intrinsic, abi: super::Abi) -> bool {
    use crate::c5::op::Intrinsic as I;
    match intrinsic {
        // fp-relative: the variadic areas, the frame address, the record's
        // return slot (staged through x30). A read of sp observes the same
        // frame, below its record.
        I::VaStart
        | I::FrameAddress
        | I::ReturnAddress
        | I::StackPointer
        | I::FuncletFrame
        | I::EstablisherFrame => true,
        // sp moves for the rest of the function, or to another frame.
        I::Alloca
        | I::AllocaSave
        | I::AllocaRestore
        | I::SetjmpAArch64
        | I::LongjmpAArch64
        | I::CoroInit
        | I::CoroSwitch => true,
        I::SveVlBytes
        | I::SvePlBytes
        | I::SveLoadZ
        | I::SveLoadP
        | I::SveStoreZ
        | I::SveStoreP
        | I::SveLd1B
        | I::SveLd1H
        | I::SveLd1W
        | I::SveLd1D
        | I::SveSt1B
        | I::SveSt1H
        | I::SveSt1W
        | I::SveSt1D
        | I::FunctionPrefix => false,
        // The AAPCS64 `va_list` forms borrow a register around a push / pop;
        // the cursor forms are loads and stores.
        I::VaArg | I::VaCopy => abi.aarch64_host_variadic(),
        // The working registers are pushed around the exclusive loop.
        I::Atomic128CmpXchg
        | I::Atomic128Xchg
        | I::Atomic128FetchAnd
        | I::Atomic128FetchOr
        | I::Atomic128Load
        | I::Atomic128Store
        | I::Atomic128LoadEx
        | I::Atomic128StoreEx
        | I::Atomic128StoreInsert => true,
        I::VaEnd
        | I::Trap
        | I::CpuRelax
        | I::AtomicThreadFence
        | I::AtomicAcquireFence
        | I::AtomicReleaseFence
        | I::AtomicSignalFence
        | I::AArch64DsbIsh
        | I::AArch64Isb
        | I::AArch64DcCvau
        | I::AArch64IcIvau
        | I::AArch64ReadCacheType
        | I::PlatformRegister
        | I::Sqrt
        | I::Sqrtf
        | I::Fabs
        | I::Fabsf
        | I::Floor
        | I::Floorf
        | I::Ceil
        | I::Ceilf
        | I::Trunc
        | I::Truncf => false,
        // No lowering on this target; `emit_intrinsic` refuses them.
        I::ConstantP
        | I::ObjectSize
        | I::SubobjectBound
        | I::BuiltinArg
        | I::Fma
        | I::Fmaf
        | I::Clz
        | I::Ctz
        | I::Popcount
        | I::Clzll
        | I::Ctzll
        | I::Popcountll
        | I::Clrsb
        | I::Clrsbll
        | I::Parity
        | I::Parityll
        | I::Ffs
        | I::Ffsll
        | I::Bswap16
        | I::Bswap32
        | I::Bswap64
        | I::X87StoreControlWord
        | I::X87LoadControlWord
        | I::X86FxSave
        | I::X86FxRestore
        | I::X86Sgdt
        | I::X86Sidt
        | I::X86Sldt
        | I::X86Str
        | I::X86Lgdt
        | I::X86Lidt
        | I::X86Lldt
        | I::X86Clflush
        | I::Divq128 => true,
    }
}

/// `alloca(n)`: move sp down by `n` rounded up to 16 bytes (AAPCS64
/// 5.2.2.1) and return the new sp. The frame's spill slots and locals stay
/// reachable through fp (`Frame::dynamic_sp`); the storage is reclaimed by
/// the epilogue's `sub sp, fp, #frame_bytes`, or earlier by an
/// `AllocaRestore` closing a VLA scope (C99 6.2.4p2).
fn emit_alloca(
    code: &mut CodeBuf,
    args: &[u32],
    dst: Place,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    if !frame.dynamic_sp {
        return fail("Alloca: AllocaInit didn't run for this function");
    }
    if args.len() != 1 {
        return fail("Alloca: expected 1 arg");
    }
    let Some(rd) = int_or_spill_scratch(dst, scratch) else {
        return fail("Alloca: dst not int reg / spill");
    };
    let Some(n) = materialize_int(code, place_of(alloc, args[0]), scratch.primary, frame) else {
        return fail("Alloca: size not int reg / spill");
    };
    // x17 = (n + 15) & ~15 -- the 16-byte-aligned size.
    emit(code, enc_add_imm(scratch.secondary, n, 15));
    emit(
        code,
        super::encode::enc_and_align_down(scratch.secondary, scratch.secondary, 4),
    );
    // rd is an allocator register or x16, never x17, which holds the size.
    emit(code, enc_add_imm(rd, Reg(31), 0));
    emit(code, enc_sub_reg(rd, rd, scratch.secondary));
    // Descend a page at a time with a probe each, as `emit_stack_alloc`,
    // over a run-time size; x17 carries the page count. The size is
    // 16-aligned, so the final `mov` covers at most MAX_UNPROBED_STACK_STEP
    // past the last probe.
    emit(
        code,
        super::encode::enc_lsr_imm(scratch.secondary, scratch.secondary, 12),
    );
    emit(code, enc_cbz(scratch.secondary, 5));
    emit(code, super::encode::enc_sub_imm_lsl12(Reg(31), Reg(31), 1));
    emit_stack_probe(code);
    emit(
        code,
        super::encode::enc_subs_imm(scratch.secondary, scratch.secondary, 1),
    );
    emit(code, super::encode::enc_b_cond(super::encode::Cond::Ne, -3));
    emit(code, enc_add_imm(Reg(31), rd, 0));
    store_spilled_int(code, frame, dst, rd);
    Ok(())
}

/// Snapshot sp for a VLA block (C99 6.2.4p2).
fn emit_alloca_save(code: &mut CodeBuf, dst: Place, frame: Frame, scratch: &ScratchPool) -> Emit {
    if !frame.dynamic_sp {
        return fail("AllocaSave: AllocaInit didn't run for this function");
    }
    let Some(rd) = int_or_spill_scratch(dst, scratch) else {
        return fail("AllocaSave: dst not int reg / spill");
    };
    emit(code, enc_add_imm(rd, Reg(31), 0));
    store_spilled_int(code, frame, dst, rd);
    Ok(())
}

/// Restore the saved sp on VLA block exit, reclaiming the block's VLA
/// storage (per iteration for a loop body).
fn emit_alloca_restore(
    code: &mut CodeBuf,
    args: &[u32],
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    if !frame.dynamic_sp {
        return fail("AllocaRestore: AllocaInit didn't run for this function");
    }
    if args.len() != 1 {
        return fail("AllocaRestore: expected 1 arg");
    }
    let Some(v) = materialize_int(code, place_of(alloc, args[0]), scratch.primary, frame) else {
        return fail("AllocaRestore: arg not int reg / spill / fp");
    };
    emit(code, enc_add_imm(Reg(31), v, 0));
    Ok(())
}

/// c5 binds <setjmp.h>'s setjmp() to this intrinsic on Windows aarch64,
/// where msvcrt's longjmp routes through SEH and refuses a CRT-free
/// `jmp_buf`. The inline expansion mirrors the pool path: 25 AArch64 words
/// that save x19-x28, x29, the resume PC, sp, and d8-d15 into [env].
fn emit_setjmp(
    code: &mut CodeBuf,
    args: &[u32],
    dst: Place,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    if args.len() != 1 {
        return fail("Setjmp: expected 1 arg");
    }
    let Some(env_r) = materialize_int(code, place_of(alloc, args[0]), scratch.primary, frame)
    else {
        return fail("Setjmp: env not int reg / spill / fp");
    };
    // The helper reads env from x19 and leaves its result there.
    let x19 = scratch.third(frame);
    emit_mov_reg(code, x19, env_r);
    emit_setjmp_aarch64(code);
    // x19 holds 0 on the initial pass and the longjmp value on a return;
    // the helper's saved PC points past its last instruction, so the
    // longjmp `br` lands here.
    let Some(rd) = int_or_spill_scratch(dst, scratch) else {
        return fail("Setjmp: dst not int reg / spill");
    };
    emit_mov_reg(code, rd, x19);
    store_spilled_int(code, frame, dst, rd);
    Ok(())
}

/// c5 binds <setjmp.h>'s longjmp() to this intrinsic on Windows aarch64.
/// `args[0]` = env, `args[1]` = val. The helper restores the saved register
/// set, materializes x19 = (val != 0) ? val : 1 per C99 7.13.2.1p2, and
/// branches to the saved PC.
fn emit_longjmp(
    code: &mut CodeBuf,
    args: &[u32],
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    if args.len() != 2 {
        return fail("Longjmp: expected 2 args");
    }
    let Some(env_r) = materialize_int(code, place_of(alloc, args[0]), Reg(16), frame) else {
        return fail("Longjmp: env not int reg / spill / fp");
    };
    if env_r.0 != 16 {
        emit_mov_reg(code, Reg(16), env_r);
    }
    // Stash val in x17 before the upcoming restores clobber x19.
    let Some(val_r) = materialize_int(code, place_of(alloc, args[1]), Reg(17), frame) else {
        return fail("Longjmp: val not int reg / spill / fp");
    };
    if val_r.0 != 17 {
        emit_mov_reg(code, Reg(17), val_r);
    }
    // Restore x19-x28 + x29 from [x16 + offset].
    for (i, off) in (JB_X19_OFF..JB_X29_OFF).step_by(8).enumerate() {
        emit(code, enc_ldr_imm(Reg(19 + i as u8), Reg(16), off));
    }
    emit(code, enc_ldr_imm(Reg(29), Reg(16), JB_X29_OFF));
    // Two caller-saved temporaries, unsaved: the sequence does not return.
    // x18, the Windows TEB pointer, stays untouched.
    let [sp_at, pc_at] = borrow_regs::<2>(&[], frame.fixed_regs, "`longjmp`")?;
    emit(code, enc_ldr_imm(pc_at, Reg(16), JB_PC_OFF));
    emit(code, enc_ldr_imm(sp_at, Reg(16), JB_SP_OFF));
    emit(code, enc_add_imm(Reg(31), sp_at, 0));
    for (i, off) in (JB_D8_OFF..JB_D8_OFF + 64).step_by(8).enumerate() {
        emit(code, enc_ldr_d_imm(8 + i as u8, Reg(16), off));
    }
    // cmp val, #0 ; cinc x19, val, eq -- 0 becomes 1, anything else passes
    // through unchanged.
    emit(code, enc_subs_imm(Reg(31), Reg(17), 0));
    emit(code, enc_cinc(scratch.third(frame), Reg(17), Cond::Eq));
    emit(code, enc_br(pc_at));
    Ok(())
}

/// Initialize a 200-byte AArch64 coroutine context at `args[0]` (`ctx`)
/// pointing at `args[1]` (`entry_fn`) with stack inside `[args[2], args[2] + args[3])`.
/// Offsets: 0..96 x19..x30, 96 sp, 104 resume pc, 112..176 d8..d15, 176
/// FPCR; on Windows 184 and 192 the TEB stack base and limit.
fn emit_coro_init(
    code: &mut CodeBuf,
    args: &[u32],
    alloc: &Allocation,
    frame: Frame,
    abi: super::Abi,
) -> Emit {
    if args.len() != 4 {
        return fail("CoroInit: expected 4 args");
    }
    let Some(work_r) = materialize_int(code, place_of(alloc, args[2]), Reg(16), frame) else {
        return fail("CoroInit: workspace not int reg / spill");
    };
    if work_r.0 != 16 {
        emit_mov_reg(code, Reg(16), work_r);
    }
    let Some(size_r) = materialize_int(code, place_of(alloc, args[3]), Reg(17), frame) else {
        return fail("CoroInit: size not int reg / spill");
    };
    emit(code, super::encode::enc_add_reg(Reg(16), Reg(16), size_r));
    emit(code, super::encode::enc_lsr_imm(Reg(16), Reg(16), 4));
    emit(code, super::encode::enc_lsl_imm(Reg(16), Reg(16), 4));
    let Some(ctx_r) = materialize_int(code, place_of(alloc, args[0]), Reg(17), frame) else {
        return fail("CoroInit: ctx not int reg / spill");
    };
    if ctx_r.0 != 17 {
        emit_mov_reg(code, Reg(17), ctx_r);
    }
    // Zero callee-saved slots x19..x30 and d8..d15.
    for off in (0..176u32).step_by(8) {
        emit(code, enc_str_imm(Reg(31), Reg(17), off));
    }
    emit(code, enc_str_imm(Reg(16), Reg(17), 96));
    if abi.teb_stack_bounds() {
        emit(code, enc_str_imm(Reg(16), Reg(17), 184));
        let Some(work_r) = materialize_int(code, place_of(alloc, args[2]), Reg(16), frame) else {
            return fail("CoroInit: workspace not int reg / spill");
        };
        emit(code, enc_str_imm(work_r, Reg(17), 192));
    }
    // A new context starts with the creator's floating-point control state.
    emit(code, mrs_fpcr(Reg(16)));
    emit(code, enc_str_imm(Reg(16), Reg(17), 176));
    let Some(entry_r) = materialize_int(code, place_of(alloc, args[1]), Reg(16), frame) else {
        return fail("CoroInit: entry not int reg / spill");
    };
    emit(code, enc_str_imm(entry_r, Reg(17), 104));
    Ok(())
}

/// `mrs Xt, fpcr`.
fn mrs_fpcr(rt: Reg) -> super::encode::Insn {
    insn!(
        0xD53B_4400 | rt.0 as u32,
        "mrs",
        [text::x(rt), text::lit("fpcr")]
    )
}

/// `msr fpcr, Xt`.
fn msr_fpcr(rt: Reg) -> super::encode::Insn {
    insn!(
        0xD51B_4400 | rt.0 as u32,
        "msr",
        [text::lit("fpcr"), text::x(rt)]
    )
}

/// Switch from coroutine context `args[0]` (`from_ctx`) to `args[1]` (`to_ctx`).
/// Saves/restores x19..x30, sp, resume pc, and d8..d15; leaves x18 untouched.
fn emit_coro_switch(
    code: &mut CodeBuf,
    args: &[u32],
    alloc: &Allocation,
    frame: Frame,
    abi: super::Abi,
) -> Emit {
    if args.len() != 2 {
        return fail("CoroSwitch: expected 2 args");
    }
    let Some(from_r) = materialize_int(code, place_of(alloc, args[0]), Reg(16), frame) else {
        return fail("CoroSwitch: from_ctx not int reg / spill");
    };
    if from_r.0 != 16 {
        emit_mov_reg(code, Reg(16), from_r);
    }
    let Some(to_r) = materialize_int(code, place_of(alloc, args[1]), Reg(17), frame) else {
        return fail("CoroSwitch: to_ctx not int reg / spill");
    };
    if to_r.0 != 17 {
        emit_mov_reg(code, Reg(17), to_r);
    }
    let [tmp0] = borrow_regs::<1>(&[], frame.fixed_regs, "`coro_switch`")?;
    for i in 0..10u8 {
        emit(code, enc_str_imm(Reg(19 + i), Reg(16), u32::from(i) * 8));
    }
    emit(code, enc_str_imm(Reg(29), Reg(16), 80));
    emit(code, enc_str_imm(Reg(30), Reg(16), 88));
    emit(code, enc_add_imm(tmp0, Reg(31), 0));
    emit(code, enc_str_imm(tmp0, Reg(16), 96));
    let adr_at = code.len();
    emit(code, super::encode::enc_adr(tmp0, 0));
    emit(code, enc_str_imm(tmp0, Reg(16), 104));
    for i in 0..8u8 {
        emit(code, enc_str_d_imm(8 + i, Reg(16), 112 + u32::from(i) * 8));
    }
    emit(code, mrs_fpcr(tmp0));
    emit(code, enc_str_imm(tmp0, Reg(16), 176));
    if abi.teb_stack_bounds() {
        // NT_TIB StackBase and StackLimit through the TEB in x18.
        for (teb, off) in [(8, 184), (16, 192)] {
            emit(code, enc_ldr_imm(tmp0, Reg(18), teb));
            emit(code, enc_str_imm(tmp0, Reg(16), off));
        }
    }

    for i in 0..10u8 {
        emit(code, enc_ldr_imm(Reg(19 + i), Reg(17), u32::from(i) * 8));
    }
    emit(code, enc_ldr_imm(Reg(29), Reg(17), 80));
    emit(code, enc_ldr_imm(Reg(30), Reg(17), 88));
    emit(code, enc_ldr_imm(tmp0, Reg(17), 176));
    emit(code, msr_fpcr(tmp0));
    if abi.teb_stack_bounds() {
        for (teb, off) in [(8, 184), (16, 192)] {
            emit(code, enc_ldr_imm(tmp0, Reg(17), off));
            emit(code, enc_str_imm(tmp0, Reg(18), teb));
        }
    }
    emit(code, enc_ldr_imm(tmp0, Reg(17), 96));
    emit(code, enc_add_imm(Reg(31), tmp0, 0));
    // Branch through x16 so BTI-enabled targets accept both `bti c` (fresh
    // coroutine entry) and `bti j` (resume landing pad below).
    emit(code, enc_ldr_imm(Reg(16), Reg(17), 104));
    for i in 0..8u8 {
        emit(code, enc_ldr_d_imm(8 + i, Reg(17), 112 + u32::from(i) * 8));
    }
    emit(code, enc_br(Reg(16)));
    let end_at = code.len();
    if abi.hardening.bti {
        emit(code, super::encode::BTI_J);
    }
    super::encode::patch(
        code,
        adr_at,
        super::encode::enc_adr(tmp0, (end_at - adr_at) as i32),
    );
    code.note_branch();
    Ok(())
}

/// `dc cvau, Xt` / `ic ivau, Xt`: clean the data cache / invalidate the
/// instruction cache to the point of unification for the address in Xt.
fn emit_cache_op(
    code: &mut CodeBuf,
    intrinsic: crate::c5::op::Intrinsic,
    args: &[u32],
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    if args.len() != 1 {
        return fail("dc/ic cache op: expected 1 arg");
    }
    let Some(rt) = materialize_int(code, place_of(alloc, args[0]), scratch.primary, frame) else {
        return fail("dc/ic cache op: address not int reg / spill");
    };
    let (base, mnem, op) = if matches!(intrinsic, crate::c5::op::Intrinsic::AArch64DcCvau) {
        (0xD50B_7B20u32, "dc", "cvau")
    } else {
        (0xD50B_7520u32, "ic", "ivau")
    };
    emit(
        code,
        insn!(base | (rt.0 as u32), mnem, [text::lit(op), text::x(rt)]),
    );
    Ok(())
}

/// `mrs Xt, ctr_el0` reads the cache type register; store it to the output
/// operand's address (arg 0).
fn emit_read_cache_type(
    code: &mut CodeBuf,
    args: &[u32],
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    if args.len() != 1 {
        return fail("mrs ctr_el0: expected 1 arg");
    }
    let Some(addr) = materialize_int(code, place_of(alloc, args[0]), scratch.primary, frame) else {
        return fail("mrs ctr_el0: address not int reg / spill");
    };
    let tmp = if addr.0 == scratch.secondary.0 {
        scratch.primary
    } else {
        scratch.secondary
    };
    // CTR_EL0: op0 3, op1 3, CRn 0, CRm 0, op2 1.
    emit(code, super::encode::enc_mrs(tmp, 0xD801));
    emit(code, enc_str_imm(tmp, addr, 0));
    Ok(())
}

/// The unary floating-point builtins: one instruction in the result's
/// precision, a spilled result staged through the second FP scratch.
fn emit_unary_fp(
    code: &mut CodeBuf,
    intrinsic: crate::c5::op::Intrinsic,
    args: &[u32],
    dst: Place,
    v: super::super::ir::ValueId,
    func: &super::super::ir::FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
) -> Emit {
    use super::encode::{
        enc_fabs_d, enc_fabs_s, enc_frintm_d, enc_frintm_s, enc_frintp_d, enc_frintp_s,
        enc_frintz_d, enc_frintz_s, enc_fsqrt_d, enc_fsqrt_s,
    };
    use crate::c5::op::Intrinsic as I;
    if args.len() != 1 {
        return fail("unary FP intrinsic: expected 1 arg");
    }
    let is_f32 = func.is_f32(v);
    let Some(dn) = materialize_fp_for(
        code,
        args[0],
        place_of(alloc, args[0]),
        frame.fp_scratch[0],
        frame,
        func,
    ) else {
        return fail("unary FP intrinsic: arg not fp reg / spill");
    };
    let dd = match dst {
        Place::FpReg(r) => r,
        Place::Spill(_) => frame.fp_scratch[1],
        _ => return fail("unary FP intrinsic: dst not fp reg / spill"),
    };
    let inst = match intrinsic {
        I::Sqrt | I::Sqrtf if is_f32 => enc_fsqrt_s(dd, dn),
        I::Sqrt | I::Sqrtf => enc_fsqrt_d(dd, dn),
        I::Fabs | I::Fabsf if is_f32 => enc_fabs_s(dd, dn),
        I::Fabs | I::Fabsf => enc_fabs_d(dd, dn),
        I::Floor | I::Floorf if is_f32 => enc_frintm_s(dd, dn),
        I::Floor | I::Floorf => enc_frintm_d(dd, dn),
        I::Ceil | I::Ceilf if is_f32 => enc_frintp_s(dd, dn),
        I::Ceil | I::Ceilf => enc_frintp_d(dd, dn),
        _ if is_f32 => enc_frintz_s(dd, dn),
        _ => enc_frintz_d(dd, dn),
    };
    emit(code, inst);
    store_spilled_fp(code, frame, dst, dd);
    Ok(())
}

/// `rd = base` for the frame pointer or the stack pointer, through the
/// scratch when the destination spilled.
fn emit_frame_register(
    code: &mut CodeBuf,
    dst: Place,
    frame: Frame,
    base: Reg,
    what: &str,
) -> Emit {
    let rd = match dst {
        Place::IntReg(r) => Reg(r),
        Place::Spill(_) => Reg(16),
        _ => {
            return fail(alloc::format!("{what}: dst not int reg / spill"));
        }
    };
    emit(code, enc_add_imm(rd, base, 0));
    store_spilled_int(code, frame, dst, rd);
    Ok(())
}

/// __builtin_return_address: the return address at [fp + 8] of the
/// current frame record, or of the frame an operand walked to. Under
/// pac-ret the slot holds a signed pointer; `XPACLRI` strips x30 and no
/// other register, so the value stages there (the epilogue reloads x30,
/// since the intrinsic keeps the function off the full-leaf path). The
/// hint is unconditional: a NOP without FEAT_PAuth.
fn emit_return_address(
    code: &mut CodeBuf,
    args: &[u32],
    dst: Place,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    let rd = match dst {
        Place::IntReg(r) => Reg(r),
        Place::Spill(_) => Reg(16),
        _ => {
            return fail("ReturnAddress: dst not int reg / spill");
        }
    };
    let fp = match args {
        [] => Reg(29),
        [walked] => match materialize_int(code, place_of(alloc, *walked), scratch.primary, frame) {
            Some(r) => r,
            None => {
                return fail("ReturnAddress: frame not int reg / spill");
            }
        },
        _ => {
            return fail("ReturnAddress: expected at most 1 arg");
        }
    };
    emit(code, enc_ldr_imm(Reg(30), fp, 8));
    emit(code, super::encode::XPACLRI);
    emit_mov_reg(code, rd, Reg(30));
    store_spilled_int(code, frame, dst, rd);
    Ok(())
}

/// Zero `size` bytes at `dst_val` with the zero register, a pair per 16
/// bytes or one store per unit below 8. Up to `MAX_MEM_FILL_ACCESSES`
/// stores are written in place; a larger fill loops a cursor in the primary
/// scratch to an end in the secondary, then writes the tail.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_mzero(
    code: &mut CodeBuf,
    dst_val: u32,
    size: i64,
    align: u32,
    strict_align: bool,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    if size < 0 {
        return fail("Mzero: negative size");
    }
    let Some(mut base) = materialize_int(code, place_of(alloc, dst_val), scratch.primary, frame)
    else {
        return fail("Mzero: dst not int reg / spill");
    };
    let unit = super::super::access_chunk(align, strict_align, 8);
    let widest = if unit >= 8 { 16 } else { unit };
    let zero = Reg(31);
    let width = |left: u32| {
        let mut w = widest;
        while w > left {
            w /= 2;
        }
        w
    };
    let store = |code: &mut CodeBuf, w: u32, base: Reg, off: u32| match w {
        16 => emit(code, enc_stp_off(zero, zero, base, off as i32)),
        8 => emit(code, enc_str_imm(zero, base, off)),
        4 => emit(code, enc_str32_imm(zero, base, off)),
        2 => emit(code, enc_strh_imm(zero, base, off)),
        _ => emit(code, enc_strb_imm(zero, base, off)),
    };
    let total = size as u64;
    let stores = total / u64::from(widest) + u64::from((total % u64::from(widest)).count_ones());
    if stores <= crate::c5::ast::MAX_MEM_FILL_ACCESSES as u64 {
        let total = total as u32;
        let mut pos = 0u32;
        let mut off = 0u32;
        while pos < total {
            let w = width(total - pos);
            // The pair's signed offset reaches 504; the single stores reach
            // further, but one `add` per window keeps the sequence uniform.
            if off + w > 504 {
                emit(code, enc_add_imm(scratch.secondary, base, off));
                base = scratch.secondary;
                off = 0;
            }
            store(code, w, base, off);
            pos += w;
            off += w;
        }
        return Ok(());
    }
    let (cursor, end) = (scratch.primary, scratch.secondary);
    if base.0 != cursor.0 {
        emit_mov_reg(code, cursor, base);
    }
    // Two pairs per iteration: the cursor increment caps a loop near one iteration per cycle.
    let step = if unit >= 8 { 32 } else { unit };
    let tail = (total % u64::from(step)) as u32;
    let bytes = total - u64::from(tail);
    if bytes < 4096 {
        emit(code, enc_add_imm(end, cursor, bytes as u32));
    } else {
        load_imm64(code, end, bytes);
        emit(code, enc_add_reg(end, cursor, end));
    }
    let back = if unit >= 8 {
        emit(code, enc_stp_off(zero, zero, cursor, 16));
        emit(code, super::encode::enc_stp_post(zero, zero, cursor, 32));
        -3
    } else {
        let post = enc_str_w_post(unit as u8, zero, cursor, unit as i32);
        emit(code, post);
        -2
    };
    emit(code, enc_cmp_reg(cursor, end));
    emit(code, enc_b_cond(Cond::Ne, back));
    let mut off = 0u32;
    while off < tail {
        let w = width(tail - off);
        store(code, w, cursor, off);
        off += w;
    }
    Ok(())
}

/// The registers a copy takes its temporaries among, in order: the encoder
/// scratch, which holds no value, then the caller-saved bank. x18 is the
/// platform register.
const COPY_TEMPS: [u8; 18] = [16, 17, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7, 8];

/// Copy `size` bytes from `src_val` to `dst_val` through registers free at
/// the site ([`SiteRegs`]): a pair per two units where the pair forms take
/// the unit, the tail through halving widths. Up to `MAX_MEM_FILL_ACCESSES`
/// accesses are written in place; a larger copy loops cursors over the
/// whole units and copies the tail past them. A base whose register holds
/// nothing after the copy, or a spill's reload, serves as its own cursor.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_mcpy(
    code: &mut CodeBuf,
    v: super::super::ir::ValueId,
    dst_place: Place,
    dst_val: u32,
    src_val: u32,
    size: i64,
    align: u32,
    strict_align: bool,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    let Ok(bytes) = u32::try_from(size) else {
        return fail("Mcpy: size outside 32 bits");
    };
    let dst_in = place_of(alloc, dst_val);
    let src_in = place_of(alloc, src_val);
    let Some(dst_r) = materialize_int(code, dst_in, scratch.primary, frame) else {
        return fail("Mcpy: dst not int reg / spill");
    };
    let Some(src_r) = materialize_int(code, src_in, scratch.secondary, frame) else {
        return fail("Mcpy: src not int reg / spill");
    };
    let unit = super::super::access_chunk(align, strict_align, 8);
    let pairs = pair_bytes(unit).is_some();
    let widest = copy_widest(unit, if pairs { 2 } else { 1 });
    let taken = [dst_r.0, src_r.0];
    let mut regs = SiteRegs::new(alloc, v, &COPY_TEMPS, &taken, frame.fixed_regs);
    let inline = super::ssa::emit_common::transfer_accesses(bytes, widest)
        <= crate::c5::ast::MAX_MEM_FILL_ACCESSES as u32;
    // The copy's value is the destination; a cursor run over a spilled one
    // reloads it.
    let mut reload = false;
    if inline {
        let Some(t1) = regs.take(code) else {
            return fail("Mcpy: no register for the copy");
        };
        let mut temps = [t1, t1];
        let mut n = 1;
        if pairs && let Some(t2) = regs.free() {
            temps[1] = t2;
            n = 2;
        }
        emit_block_copy(code, unit, &temps[..n], src_r, dst_r, bytes);
    } else {
        let step = widest;
        let looped = bytes - bytes % step;
        let dead = |place: Place, r: Reg| {
            matches!(place, Place::Spill(_))
                || (!alloc.holds_live_across(v, r.0) && !frame.fixed_regs.has_gpr(r.0))
        };
        let cursor = |code: &mut CodeBuf, regs: &mut SiteRegs, base: Reg| {
            let c = regs.take(code)?;
            emit_mov_reg(code, c, base);
            Some(c)
        };
        let s = if src_r.0 != dst_r.0 && dead(src_in, src_r) {
            src_r
        } else {
            let Some(s) = cursor(code, &mut regs, src_r) else {
                return fail("Mcpy: no register for the copy");
            };
            s
        };
        let d = if dead(dst_in, dst_r)
            && (dst_place == Place::None || matches!(dst_in, Place::Spill(_)))
        {
            dst_r
        } else {
            let Some(d) = cursor(code, &mut regs, dst_r) else {
                return fail("Mcpy: no register for the copy");
            };
            d
        };
        let (Some(e), Some(t1)) = (regs.take(code), regs.take(code)) else {
            return fail("Mcpy: no register for the copy");
        };
        if looped < 4096 {
            emit(code, enc_add_imm(e, s, looped));
        } else {
            load_imm64(code, e, u64::from(looped));
            emit(code, enc_add_reg(e, s, e));
        }
        if pairs {
            let Some(t2) = regs.take(code) else {
                return fail("Mcpy: no register for the copy");
            };
            emit(code, enc_ldp_unit_post(unit, t1, t2, s, step as i32));
            emit(code, enc_stp_unit_post(unit, t1, t2, d, step as i32));
        } else {
            emit(code, enc_ldr_w_post(unit as u8, t1, s, step as i32));
            emit(code, enc_str_w_post(unit as u8, t1, d, step as i32));
        }
        emit(code, enc_cmp_reg(s, e));
        emit(code, enc_b_cond(Cond::Ne, -3));
        emit_block_copy(code, unit, &[t1], s, d, bytes - looped);
        reload = d.0 == dst_r.0 && dst_place != Place::None;
    }
    regs.restore(code);
    let result = if reload {
        materialize_int(code, dst_in, scratch.primary, frame).unwrap_or(dst_r)
    } else {
        dst_r
    };
    if let Some(rd) = int_reg(dst_place) {
        if rd.0 != result.0 {
            emit_mov_reg(code, rd, result);
        }
    } else {
        store_spilled_int(code, frame, dst_place, result);
    }
    Ok(())
}

/// The registers the atomic lowering at `v` may borrow: the scratch and
/// the caller-saved bank ([`COPY_TEMPS`]) less the operands' and result's
/// registers in `taken`, a free one first, else one saved below sp.
fn atomic_regs(
    alloc: &Allocation,
    v: super::super::ir::ValueId,
    taken: &[Reg],
    frame: Frame,
) -> SiteRegs {
    let taken: Vec<u8> = taken.iter().map(|r| r.0).collect();
    SiteRegs::new(alloc, v, &COPY_TEMPS, &taken, frame.fixed_regs)
}

/// Write the atomic result `r` to `dst` and restore what `regs` saved. A
/// result in a saved register leaves through the encoder scratch, which
/// the consumed operands no longer need.
fn finish_atomic(
    code: &mut CodeBuf,
    regs: &SiteRegs,
    dst: Place,
    r: Reg,
    frame: Frame,
    scratch: &ScratchPool,
) {
    let r = if regs.borrowed(r) {
        emit_mov_reg(code, scratch.primary, r);
        scratch.primary
    } else {
        r
    };
    regs.restore(code);
    super::ssa::emit_common::write_atomic_result(
        &super::ssa::emit_common::Aarch64Backend::default(),
        code,
        dst,
        r.0,
        frame,
    );
}

/// C11 7.17.7.2 load of `width` bytes, zero-extended, by order (ARM's
/// C/C++11 mappings): a plain load for relaxed, the RCpc `LDAPR`
/// (FEAT_LRCPC) for acquire, and `LDAR` for seq_cst, which stays after
/// an earlier `STLR`. The address rides its own register or x16; the
/// result lands in `dst`'s register or x16.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_atomic_load(
    code: &mut CodeBuf,
    dst: Place,
    addr: super::super::ir::ValueId,
    width: u8,
    order: super::super::ir::MemOrder,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    use super::super::ir::MemOrder;
    let Some(a) = materialize_int_shifted(code, place_of(alloc, addr), scratch.primary, frame, 0)
    else {
        return fail("AtomicLoad: address not int reg / spill");
    };
    let rd = int_reg(dst).unwrap_or(scratch.primary);
    let word = match order {
        MemOrder::Relaxed => match width {
            1 => enc_ldrb_imm(rd, a, 0),
            2 => enc_ldrh_imm(rd, a, 0),
            4 => enc_ldr32_imm(rd, a, 0),
            _ => enc_ldr_imm(rd, a, 0),
        },
        MemOrder::Acquire => enc_ldapr(rd, a, width),
        _ => enc_ldar(rd, a, width),
    };
    emit(code, word);
    store_spilled_int(code, frame, dst, rd);
    Ok(())
}

/// C11 7.17.7.1 store of the low `width` bytes of `value`: `stlr` for
/// release and seq_cst (ARM ARM C6.2), a plain store for relaxed. The
/// operands ride their own registers or x16 / x17.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_atomic_store(
    code: &mut CodeBuf,
    addr: super::super::ir::ValueId,
    value: super::super::ir::ValueId,
    width: u8,
    order: super::super::ir::MemOrder,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    use super::super::ir::MemOrder;
    let a = materialize_int_shifted(code, place_of(alloc, addr), scratch.primary, frame, 0);
    let v = materialize_int_shifted(code, place_of(alloc, value), scratch.secondary, frame, 0);
    let (Some(a), Some(v)) = (a, v) else {
        return fail("AtomicStore: operand not int reg / spill");
    };
    let word = if order == MemOrder::Relaxed {
        match width {
            1 => enc_strb_imm(v, a, 0),
            2 => enc_strh_imm(v, a, 0),
            4 => enc_str32_imm(v, a, 0),
            _ => enc_str_imm(v, a, 0),
        }
    } else {
        enc_stlr(v, a, width)
    };
    emit(code, word);
    Ok(())
}

/// C11 7.17.7.2-7.17.7.5 read-modify-write as one LSE instruction (ARM
/// ARM C6.2): `SWP`, `LDADD`, `LDSET`, `LDEOR`, and `LDADD` of the
/// negated operand for subtraction, `LDCLR` of the complemented one for
/// conjunction. The order sets the acquire and release bits, seq_cst
/// both (ARM's C/C++11 mappings). An unread result goes to the zero
/// register unless the order acquires: a load into the zero register
/// does not.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_atomic_rmw(
    code: &mut CodeBuf,
    v: super::super::ir::ValueId,
    dst: Place,
    op: super::super::ir::AtomicRmwOp,
    addr: super::super::ir::ValueId,
    value: super::super::ir::ValueId,
    width: u8,
    order: super::super::ir::MemOrder,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    use super::super::ir::AtomicRmwOp as Op;
    use super::encode::LseOp;
    let a = materialize_int(code, place_of(alloc, addr), scratch.primary, frame);
    let x = materialize_int(code, place_of(alloc, value), scratch.secondary, frame);
    let (Some(a), Some(x)) = (a, x) else {
        return fail("AtomicRmw: operand not int reg / spill");
    };
    let rd = int_reg(dst);
    let mut taken = alloc::vec![a, x];
    taken.extend(rd);
    let mut regs = atomic_regs(alloc, v, &taken, frame);
    let (lse, rs) = match op {
        Op::Xchg => (LseOp::Swp, x),
        Op::Add => (LseOp::Add, x),
        Op::Or => (LseOp::Set, x),
        Op::Xor => (LseOp::Eor, x),
        Op::Sub | Op::And => {
            let Some(t) = regs.take(code) else {
                return fail("AtomicRmw: no register for the operand");
            };
            if op == Op::Sub {
                emit(code, enc_neg(t, x));
                (LseOp::Add, t)
            } else {
                emit(code, enc_mvn(t, x));
                (LseOp::Clr, t)
            }
        }
    };
    let rt = match rd {
        Some(r) => r,
        None if dst == Place::None && !order.acquires() => Reg(31),
        None => {
            let Some(t) = regs.take(code) else {
                return fail("AtomicRmw: no register for the result");
            };
            t
        }
    };
    emit(
        code,
        enc_lse(lse, order.acquires(), order.releases(), rs, rt, a, width),
    );
    finish_atomic(code, &regs, dst, rt, frame, scratch);
    Ok(())
}

/// C11 7.17.7.4 compare-and-exchange as the LSE `CAS` (ARM ARM C6.2),
/// the order setting its acquire and release bits: the comparand goes
/// into the result's register, which the instruction compares with the
/// object and overwrites with the prior contents.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_atomic_cas(
    code: &mut CodeBuf,
    v: super::super::ir::ValueId,
    dst: Place,
    addr: super::super::ir::ValueId,
    expected: super::super::ir::ValueId,
    desired: super::super::ir::ValueId,
    width: u8,
    order: super::super::ir::MemOrder,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    let a = materialize_int(code, place_of(alloc, addr), scratch.primary, frame);
    let d = materialize_int(code, place_of(alloc, desired), scratch.secondary, frame);
    let (Some(a), Some(d)) = (a, d) else {
        return fail("AtomicCas: operand not int reg / spill");
    };
    let e_place = place_of(alloc, expected);
    let rd = int_reg(dst).filter(|&r| r != a && r != d);
    let mut taken = alloc::vec![a, d];
    taken.extend(rd);
    taken.extend(int_reg(e_place));
    let mut regs = atomic_regs(alloc, v, &taken, frame);
    let rs = match rd {
        Some(r) => r,
        None => {
            let Some(t) = regs.take(code) else {
                return fail("AtomicCas: no register for the comparand");
            };
            t
        }
    };
    let Some(e) = materialize_int_shifted(code, e_place, rs, frame, regs.saved_bytes()) else {
        return fail("AtomicCas: comparand not int reg / spill");
    };
    emit_mov_reg(code, rs, e);
    emit(
        code,
        enc_cas(order.acquires(), order.releases(), rs, d, a, width),
    );
    finish_atomic(code, &regs, dst, rs, frame, scratch);
    Ok(())
}

/// C11 7.17.7.4 on 16 bytes as the LSE `CASP` (ARM ARM C6.2), the order
/// setting its acquire and release bits: the comparand and the
/// replacement load into two even register pairs from their objects, the
/// first pair leaves with the prior contents, and a mismatch writes them
/// over the comparand's object. The value is whether it matched.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_atomic_cas16(
    code: &mut CodeBuf,
    dst: Place,
    addr: super::super::ir::ValueId,
    expected: super::super::ir::ValueId,
    desired: super::super::ir::ValueId,
    order: super::super::ir::MemOrder,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    use super::encode::{Cond, enc_casp, enc_ccmp, enc_cset, enc_ldp_off, enc_stp_off};
    let w = atomic128_save_working(code, frame)?;
    let Some((s, t)) = even_pairs(&w) else {
        return fail("AtomicCas16: no two even register pairs among x0..x15");
    };
    let rest: alloc::vec::Vec<Reg> = (w.iter().copied())
        .filter(|r| ![s, s + 1, t, t + 1].contains(&r.0))
        .collect();
    let (ptr, ep, dp) = (rest[0], rest[1], rest[2]);
    for (value, r) in [(addr, ptr), (expected, ep), (desired, dp)] {
        if !atomic128_operand_into(code, value, r, &w, frame, alloc) {
            return fail("AtomicCas16: operand not int reg / spill");
        }
    }
    let (s, t) = (Reg(s), Reg(t));
    let (s1, t1) = (Reg(s.0 + 1), Reg(t.0 + 1));
    emit(code, enc_ldp_off(s, s1, ep, 0));
    emit(code, enc_ldp_off(t, t1, dp, 0));
    emit(
        code,
        enc_casp(order.acquires(), order.releases(), s, t, ptr),
    );
    emit(code, enc_ldp_off(t, t1, ep, 0));
    emit(code, enc_cmp_reg(s, t));
    emit(code, enc_ccmp(s1, t1, 0, Cond::Eq));
    let flag = scratch.primary;
    emit(code, enc_cset(flag, Cond::Eq));
    emit(code, enc_b_cond(Cond::Eq, 2));
    emit(code, enc_stp_off(s, s1, ep, 0));
    atomic128_restore_working(code, &w);
    super::ssa::emit_common::write_atomic_result(
        &super::ssa::emit_common::Aarch64Backend::default(),
        code,
        dst,
        flag.0,
        frame,
    );
    Ok(())
}

/// Two even register pairs among the working registers, by first number,
/// leaving three of them besides.
fn even_pairs(w: &Work) -> Option<(u8, u8)> {
    let has = |r: u8| w.iter().any(|x| x.0 == r);
    let mut pairs = (0..15u8).step_by(2).filter(|&r| has(r) && has(r + 1));
    Some((pairs.next()?, pairs.next()?))
}

/// The save area of the seven borrowed working registers.
const ATOMIC128_SAVE_BYTES: u32 = 64;

/// A 128-bit atomic's working registers, saved at `[sp + 8 * index]`: the
/// pointer, the halves read, then four for the inputs and the new value.
type Work = [Reg; 7];

/// Borrow and save the working registers.
fn atomic128_save_working(code: &mut CodeBuf, frame: Frame) -> Emit<Work> {
    use super::encode::{enc_stp_off, enc_stp_pre};
    let w = borrow_regs::<7>(&[], frame.fixed_regs, "a 16-byte atomic")?;
    emit(
        code,
        enc_stp_pre(w[0], w[1], Reg(31), -(ATOMIC128_SAVE_BYTES as i32)),
    );
    emit(code, enc_stp_off(w[2], w[3], Reg(31), 16));
    emit(code, enc_stp_off(w[4], w[5], Reg(31), 32));
    emit(code, enc_str_imm(w[6], Reg(31), 48));
    Ok(w)
}

/// Restore the working registers, after the prior value is written back.
fn atomic128_restore_working(code: &mut CodeBuf, w: &Work) {
    use super::encode::{enc_ldp_off, enc_ldp_post};
    emit(code, enc_ldr_imm(w[6], Reg(31), 48));
    emit(code, enc_ldp_off(w[4], w[5], Reg(31), 32));
    emit(code, enc_ldp_off(w[2], w[3], Reg(31), 16));
    emit(
        code,
        enc_ldp_post(w[0], w[1], Reg(31), ATOMIC128_SAVE_BYTES as i32),
    );
}

/// Materialize an operand into `target`, reading the saved copy when the
/// allocator placed it in a working register that an earlier operand move
/// may already have clobbered.
fn atomic128_operand_into(
    code: &mut CodeBuf,
    value: super::super::ir::ValueId,
    target: Reg,
    work: &Work,
    frame: Frame,
    alloc: &Allocation,
) -> bool {
    let place = place_of(alloc, value);
    if let Place::IntReg(r) = place
        && let Some(i) = work.iter().position(|w| w.0 == r)
    {
        emit_sp_ldr_x(code, target, i as u32 * 8);
        return true;
    }
    match materialize_int_shifted(code, place, target, frame, ATOMIC128_SAVE_BYTES) {
        Some(r) => {
            if r.0 != target.0 {
                emit_mov_reg(code, target, r);
            }
            true
        }
        None => false,
    }
}

/// 128-bit read-modify-write: an LDAXP / STLXP retry loop (ARM ARM
/// B2.9), the shape aarch64 code uses for `Int128` atomics. `args` is
/// `[ptr, &oldl, &oldh, in...]` with `(cmpl, cmph, newl, newh)` for
/// `CmpXchg` and `(newl, newh)` otherwise; the prior value is written
/// back through `&oldl` / `&oldh` and there is no register result.
fn emit_atomic128(
    code: &mut CodeBuf,
    kind: super::super::op::Intrinsic,
    args: &[u32],
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    use super::super::op::Intrinsic as I;
    use super::encode::{Cond, enc_ccmp, enc_ldaxp, enc_orr_reg, enc_stlxp};
    let n_in = if matches!(kind, I::Atomic128CmpXchg) {
        4
    } else {
        2
    };
    if args.len() != 3 + n_in {
        return fail("atomic128: wrong operand count");
    }
    let status = scratch.secondary; // x17
    let w = atomic128_save_working(code, frame)?;
    let (ptr, oldl, oldh, input) = (w[0], w[1], w[2], &w[3..]);
    if !atomic128_operand_into(code, args[0], ptr, &w, frame, alloc) {
        return fail("atomic128: ptr operand not int reg / spill");
    }
    // Inputs land in the last four in declaration order.
    for (&a, &r) in args[3..].iter().zip(input) {
        if !atomic128_operand_into(code, a, r, &w, frame, alloc) {
            return fail("atomic128: input operand not int reg / spill");
        }
    }
    let loop_start = code.len();
    emit(code, enc_ldaxp(oldl, oldh, ptr));
    let (src_l, src_h, to_done) = match kind {
        I::Atomic128CmpXchg => {
            // Two-word equality: compare low, then high only when low matched.
            emit(code, enc_cmp_reg(oldl, input[0]));
            emit(code, enc_ccmp(oldh, input[1], 0, Cond::Eq));
            emit(code, enc_b_cond(Cond::Ne, 0));
            (input[2], input[3], Some(code.len() - 4))
        }
        I::Atomic128Xchg => (input[0], input[1], None),
        I::Atomic128FetchAnd => {
            emit(code, enc_and_reg(input[2], oldl, input[0]));
            emit(code, enc_and_reg(input[3], oldh, input[1]));
            (input[2], input[3], None)
        }
        I::Atomic128FetchOr => {
            emit(code, enc_orr_reg(input[2], oldl, input[0]));
            emit(code, enc_orr_reg(input[3], oldh, input[1]));
            (input[2], input[3], None)
        }
        _ => {
            return fail("atomic128: unexpected kind");
        }
    };
    emit(code, enc_stlxp(status, src_l, src_h, ptr));
    let back = ((loop_start as i64) - (code.len() as i64)) / 4;
    emit(code, enc_cbnz(status, back as i32));
    // CmpXchg's mismatch branch lands here, past the store/retry.
    if let Some(to_done) = to_done {
        let delta = ((code.len() - to_done) / 4) as i32;
        patch(code, to_done, enc_b_cond(Cond::Ne, delta));
    }
    // Write the prior value back through &oldl / &oldh.
    atomic128_writeback(code, args[1], oldl, &w, frame, alloc, scratch.primary)?;
    atomic128_writeback(code, args[2], oldh, &w, frame, alloc, scratch.primary)?;
    atomic128_restore_working(code, &w);
    Ok(())
}

/// Store `src` (a loaded old half) through the output address operand
/// `addr_val`, materialized into `addr_tmp`.
fn atomic128_writeback(
    code: &mut CodeBuf,
    addr_val: super::super::ir::ValueId,
    src: Reg,
    work: &Work,
    frame: Frame,
    alloc: &Allocation,
    addr_tmp: Reg,
) -> Emit {
    if !atomic128_operand_into(code, addr_val, addr_tmp, work, frame, alloc) {
        return fail("atomic128: output address not int reg / spill");
    }
    emit(code, enc_str_imm(src, addr_tmp, 0));
    Ok(())
}

/// 128-bit atomic load / store without LSE2: `Load` / `Store` are plain
/// `LDP` / `STP`, `LoadEx` / `StoreEx` an `LDXP` / `STXP` retry loop (ARM
/// ARM B2.9). `args` is `[ptr, &l, &h]` for the loads (the value is
/// written back through `&l` / `&h`) and `[ptr, l, h]` for the stores;
/// no register result.
fn emit_atomic128_ldst(
    code: &mut CodeBuf,
    kind: super::super::op::Intrinsic,
    args: &[u32],
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    use super::super::op::Intrinsic as I;
    use super::encode::{enc_ldxp, enc_stxp};
    if args.len() != 3 {
        return fail("atomic128 ldst: wrong operand count");
    }
    let status = scratch.secondary; // x17
    let w = atomic128_save_working(code, frame)?;
    let (ptr, lo, hi, vl, vh) = (w[0], w[1], w[2], w[3], w[4]);
    if !atomic128_operand_into(code, args[0], ptr, &w, frame, alloc) {
        return fail("atomic128 ldst: ptr operand not int reg / spill");
    }
    let is_load = matches!(kind, I::Atomic128Load | I::Atomic128LoadEx);
    match kind {
        // A plain load never faults on a read-only mapping.
        I::Atomic128Load => emit(code, enc_ldp_off(lo, hi, ptr, 0)),
        // The loop stores the value it read back unchanged.
        I::Atomic128LoadEx => {
            let loop_start = code.len();
            emit(code, enc_ldxp(lo, hi, ptr));
            emit(code, enc_stxp(status, lo, hi, ptr));
            let back = ((loop_start as i64) - (code.len() as i64)) / 4;
            emit(code, enc_cbnz(status, back as i32));
        }
        // Plain STP: materialize the two halves and store the pair.
        I::Atomic128Store => {
            if !atomic128_operand_into(code, args[1], vl, &w, frame, alloc)
                || !atomic128_operand_into(code, args[2], vh, &w, frame, alloc)
            {
                return fail("atomic128 ldst: store value not int reg / spill");
            }
            emit(code, enc_stp_off(vl, vh, ptr, 0));
        }
        // The new value sits apart from the LDXP destinations.
        I::Atomic128StoreEx => {
            if !atomic128_operand_into(code, args[1], vl, &w, frame, alloc)
                || !atomic128_operand_into(code, args[2], vh, &w, frame, alloc)
            {
                return fail("atomic128 ldst: store value not int reg / spill");
            }
            let loop_start = code.len();
            emit(code, enc_ldxp(lo, hi, ptr));
            emit(code, enc_stxp(status, vl, vh, ptr));
            let back = ((loop_start as i64) - (code.len() as i64)) / 4;
            emit(code, enc_cbnz(status, back as i32));
        }
        _ => {
            return fail("atomic128 ldst: unexpected kind");
        }
    }
    // Loads publish the read value through &l / &h.
    if is_load {
        atomic128_writeback(code, args[1], lo, &w, frame, alloc, scratch.primary)?;
        atomic128_writeback(code, args[2], hi, &w, frame, alloc, scratch.primary)?;
    }
    atomic128_restore_working(code, &w);
    Ok(())
}

/// 128-bit masked store-insert `*mem = (*mem & ~msk) | val` as an
/// `LDXP` / `BIC` / `ORR` / `STXP` retry loop. `args` is
/// `[ptr, vl, vh, ml, mh]`; no register result.
fn emit_atomic128_store_insert(
    code: &mut CodeBuf,
    args: &[u32],
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    use super::encode::{enc_bic_reg, enc_ldxp, enc_orr_reg, enc_stxp};
    if args.len() != 5 {
        return fail("atomic128 store-insert: wrong operand count");
    }
    let status = scratch.secondary; // x17
    let w = atomic128_save_working(code, frame)?;
    let (ptr, lo, hi) = (w[0], w[1], w[2]);
    let (vl, vh, ml, mh) = (w[3], w[4], w[5], w[6]);
    if !atomic128_operand_into(code, args[0], ptr, &w, frame, alloc) {
        return fail("atomic128 store-insert: ptr operand not int reg / spill");
    }
    for (r, &a) in [vl, vh, ml, mh].iter().zip(&args[1..]) {
        if !atomic128_operand_into(code, a, *r, &w, frame, alloc) {
            return fail("atomic128 store-insert: input operand not int reg / spill");
        }
    }
    let loop_start = code.len();
    emit(code, enc_ldxp(lo, hi, ptr));
    emit(code, enc_bic_reg(lo, lo, ml)); // lo &= ~ml
    emit(code, enc_bic_reg(hi, hi, mh)); // hi &= ~mh
    emit(code, enc_orr_reg(lo, lo, vl)); // lo |= vl
    emit(code, enc_orr_reg(hi, hi, vh)); // hi |= vh
    emit(code, enc_stxp(status, lo, hi, ptr));
    let back = ((loop_start as i64) - (code.len() as i64)) / 4;
    emit(code, enc_cbnz(status, back as i32));
    atomic128_restore_working(code, &w);
    Ok(())
}
