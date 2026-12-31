//! Execute x86 inline assembly and SIMD instructions.

use super::{
    C5Error, Frame, LoadKind, Memory, StoreKind, ValueId, format, host_index, load_from_memory,
    store_to_memory,
};

/// Ask the native encoder to check the operand forms before the register
/// model indexes any of them or writes to the guest's memory.
fn validate_instructions(
    insns: &[crate::badc_codegen::x86_64::asm::AsmInsn],
    block: &crate::badc_codegen::ir::AsmBlock,
    regs: &[Option<u8>],
    constant: impl Fn(usize) -> Option<i64>,
) -> Result<(), alloc::string::String> {
    use crate::badc_codegen::ir::{AsmConstraint, AsmRegSize};
    use crate::badc_codegen::x86_64::asm::{self, AsmOpnd, Concrete, Mnemonic};
    use crate::badc_codegen::x86_64::{emit::asm_mem_size, table::Mode};

    let mut operands = alloc::vec::Vec::new();
    let mut bytes = alloc::vec::Vec::new();
    for insn in insns {
        if matches!(
            insn.mnemonic,
            Mnemonic::RawBytes | Mnemonic::Data(_) | Mnemonic::Skip
        ) {
            continue;
        }
        operands.clear();
        for op in &insn.operands {
            operands.push(match *op {
                AsmOpnd::Reg { reg, size } => Concrete::Reg { reg, size },
                AsmOpnd::HighReg(r) => Concrete::HighReg(r),
                AsmOpnd::HighRef(i) => asm::resolve_high_ref(i, &block.operands, regs)?,
                AsmOpnd::Imm(v) => Concrete::Imm(v),
                AsmOpnd::RefConst { idx, .. } => Concrete::Imm(
                    constant(idx as usize)
                        .ok_or_else(|| format!("inline asm: non-constant operand `%{idx}`"))?,
                ),
                AsmOpnd::Ref { idx, size } => {
                    let i = idx as usize;
                    let op = &block.operands[i];
                    let width = AsmRegSize::from_width(op.width);
                    match regs[i] {
                        Some(base) if op.constraint == AsmConstraint::Mem => Concrete::Mem {
                            base,
                            index: None,
                            scale: 1,
                            disp: 0,
                            size: asm_mem_size(size, insn, &block.operands, regs).unwrap_or(width),
                        },
                        Some(reg) => Concrete::Reg {
                            reg,
                            size: size.unwrap_or(width),
                        },
                        None => Concrete::Imm(
                            constant(i).ok_or("inline asm: non-constant immediate operand")?,
                        ),
                    }
                }
                _ => return Err("inline asm: unsupported operand under --interp".into()),
            });
        }
        bytes.clear();
        asm::encode(
            &mut bytes,
            asm::addr_size(insn, Mode::Bits64),
            insn.mnemonic,
            insn.suffix,
            &operands,
        )?;
        if let Some(rex) = insn.rex {
            asm::splice_rex(&mut bytes, 0, rex)?;
        }
    }
    Ok(())
}

/// Evaluate a GNU C extended-asm statement (`Inst::InlineAsm`) in the
/// interpreter. The template is parsed into instructions and executed
/// against a 16-entry model register file seeded from the operand
/// values; the results are stored through the output addresses, a value
/// output into the statement's own register `site`. This reproduces the
/// semantics the native encoding runs on hardware, so a fixture
/// round-trips identically on any host. Non-deterministic reads
/// (timestamp counter) yield zero, matching the native fallback in
/// value tests.
pub(super) fn run_inline_asm(
    mem: &mut Memory,
    frame: &mut Frame<'_>,
    asm: &crate::badc_codegen::ir::AsmBlock,
    args: &[ValueId],
    site: ValueId,
) -> Result<(), C5Error> {
    use crate::badc_codegen::ir::AsmRegSize;
    use crate::badc_codegen::x86_64::asm::{AsmOpnd, Mnemonic, parse_template};

    // Rejections from the shared parser and encoder are compiler
    // diagnostics. Valid forms the VM cannot model remain runtime errors.
    let invalid = |reason| {
        use crate::badc_codegen::ssa::emit_common::{Unsupported, unsupported_error};
        unsupported_error(&Unsupported::new(reason), "x86_64", &frame.func.name, None)
    };

    // `%zN` prints operand N's size suffix into its mnemonic, as the
    // native lowering resolves it before parsing.
    let text = core::str::from_utf8(&asm.template).map_err(|_| {
        C5Error::Runtime(alloc::string::String::from("inline asm: non-UTF8 template"))
    })?;
    let sized = crate::badc_codegen::asm::expand_size_suffix_refs(text, &|idx| {
        asm.operands
            .get(idx as usize)
            .and_then(|op| crate::badc_codegen::x86_64::asm::att_size_suffix(op.width))
    })
    .map_err(invalid)?;
    let insns = parse_template(sized.as_deref().unwrap_or(text).as_bytes()).map_err(invalid)?;
    // A cache line write-back or prefetch leaves the interpreter's memory as
    // it is, whatever its operand.
    let insns: alloc::vec::Vec<_> = (insns.into_iter())
        .filter(|i| {
            !matches!(
                i.mnemonic,
                Mnemonic::Table("clflush" | "clflushopt" | "clwb" | "prefetchw" | "prefetchwt1")
            )
        })
        .collect();
    // An `asm goto` label branch transfers control between blocks,
    // which this per-instruction evaluator cannot model.
    if insns.iter().any(|i| {
        i.operands
            .iter()
            .any(|o| matches!(o, AsmOpnd::GotoLabel(_)))
    }) {
        return Err(C5Error::Runtime(alloc::string::String::from(
            "inline asm: asm goto is not supported under --interp",
        )));
    }
    // Explicit `disp(%reg)` references and label addresses touch machine
    // memory / code layout the register model does not carry.
    if insns.iter().any(|i| {
        i.operands.iter().any(|o| {
            matches!(
                o,
                AsmOpnd::Mem { .. }
                    | AsmOpnd::AbsMem { .. }
                    | AsmOpnd::AbsMemRef { .. }
                    | AsmOpnd::IndexMem { .. }
                    | AsmOpnd::Vsib { .. }
                    | AsmOpnd::SymMem { .. }
                    | AsmOpnd::SymRipRel { .. }
                    | AsmOpnd::RipRel { .. }
                    | AsmOpnd::RipRelRef { .. }
                    | AsmOpnd::LabelAddr { .. }
                    | AsmOpnd::ImmLabel { .. }
                    | AsmOpnd::ImmSym { .. }
            )
        })
    }) {
        return Err(C5Error::Runtime(alloc::string::String::from(
            "inline asm: explicit memory operands are not supported under --interp",
        )));
    }
    crate::badc_codegen::x86_64::asm::check_operand_refs(&insns, asm.operands.len())
        .map_err(invalid)?;
    let constant = |i: usize| {
        args.get(i)
            .and_then(|&a| crate::badc_codegen::asm::asm_operand_const(frame.func, a))
    };
    let op_reg = crate::badc_codegen::x86_64::asm::assign_operand_regs(
        &asm.operands,
        asm.clobber_regs,
        asm.clobber_fp_regs,
        asm.late_clobbers,
        &constant,
        // The register model holds every memory operand's address.
        &|_| false,
        mem.target,
    )
    .map_err(invalid)?;
    // The interpreter models only the 16 GPRs; an `x` (xmm) operand carries a
    // 128-bit SSE value that has no modeled slot. Such asm also uses SSE
    // instructions, refused below -- reject the operand up front with a clear
    // message rather than mis-model it as a GPR.
    if asm
        .operands
        .iter()
        .any(|op| matches!(op.constraint, crate::badc_codegen::ir::AsmConstraint::Fp))
    {
        return Err(C5Error::Runtime(alloc::string::String::from(
            "inline asm: `x` (xmm) register operands are not supported under --interp",
        )));
    }
    // The interpreter carries no condition-flag state across template
    // instructions, so a flag output has nothing to read.
    if asm.operands.iter().any(|op| {
        matches!(
            op.constraint,
            crate::badc_codegen::ir::AsmConstraint::Flags(_)
        )
    }) {
        return Err(C5Error::Runtime(alloc::string::String::from(
            "inline asm: `=@cc` flag outputs are not supported under --interp",
        )));
    }
    validate_instructions(&insns, asm, &op_reg, constant).map_err(invalid)?;
    // Model register file; operand `%N` reads / writes its assigned slot. A
    // memory operand's slot holds the object's value, read before the
    // template runs and, for an output, stored after it, when the template
    // names the operand.
    let mut xregs = [0i64; 16];
    let mut named = alloc::vec![false; asm.operands.len()];
    for o in insns.iter().flat_map(|i| &i.operands) {
        if let AsmOpnd::Ref { idx, .. } | AsmOpnd::HighRef(idx) | AsmOpnd::RefConst { idx, .. } = *o
            && let Some(n) = named.get_mut(idx as usize)
        {
            *n = true;
        }
    }
    let in_memory = |i: usize| {
        matches!(
            asm.operands[i].constraint,
            crate::badc_codegen::ir::AsmConstraint::Mem
        )
    };
    for (i, op) in asm.operands.iter().enumerate() {
        let Some(r) = op_reg[i] else { continue };
        // A bound operand is the stack or frame pointer itself: seed the
        // modeled slot with the proxy `StackPointer` / `FrameAddress` read,
        // and never treat it as a destination address.
        if let crate::badc_codegen::ir::AsmConstraint::Bound(b) = op.constraint {
            let rsp = crate::badc_codegen::x86_64::asm::reg_by_name("rsp").map(|(n, _)| n);
            xregs[r as usize] = if Some(b) == rsp {
                frame.stack_base
            } else {
                frame.record
            } as i64;
            continue;
        }
        if in_memory(i) && !named[i] {
            continue;
        }
        if in_memory(i) && !op.is_output {
            let addr = host_index(frame.regs[args[i] as usize]);
            xregs[r as usize] = load_from_memory(mem, addr, width_load_kind(op.width))?;
        } else if !op.is_output || (op.is_rw && op.value) {
            xregs[r as usize] = frame.regs[args[i] as usize];
        } else if op.is_rw {
            let addr = host_index(frame.regs[args[i] as usize]);
            xregs[r as usize] = load_from_memory(mem, addr, width_load_kind(op.width))?;
        }
    }

    // Resolve one template operand to its current value and its width.
    let value_of = |o: &AsmOpnd, xregs: &[i64; 16]| -> (i64, AsmRegSize) {
        match *o {
            AsmOpnd::Imm(v) => (v, AsmRegSize::Long),
            // Only the 16 GPRs are modeled; MMX / control / debug / segment
            // registers (marked with register numbers >= 16) read as zero.
            AsmOpnd::Reg { reg, size } if (reg as usize) < 16 => (xregs[reg as usize], size),
            AsmOpnd::Reg { size, .. } => (0, size),
            // The high byte of one of the first four GPRs.
            AsmOpnd::HighReg(n) => ((xregs[n as usize - 4] >> 8) & 0xff, AsmRegSize::Byte),
            AsmOpnd::HighRef(idx) => match op_reg[idx as usize] {
                Some(r) if r < 4 => ((xregs[r as usize] >> 8) & 0xff, AsmRegSize::Byte),
                _ => (0, AsmRegSize::Byte),
            },
            AsmOpnd::Ref { idx, size } => {
                let sz = size.unwrap_or(AsmRegSize::from_width(asm.operands[idx as usize].width));
                match op_reg[idx as usize] {
                    Some(r) => (xregs[r as usize], sz),
                    None => (frame.regs[args[idx as usize] as usize], sz),
                }
            }
            // `%cN` / `%PN`: the operand's value, as an immediate.
            AsmOpnd::RefConst { idx, .. } => (
                frame.regs[args[idx as usize] as usize],
                AsmRegSize::from_width(asm.operands[idx as usize].width),
            ),
            // Label, vector, and memory references are refused before this loop.
            AsmOpnd::Label { .. }
            | AsmOpnd::LabelAddr { .. }
            | AsmOpnd::ImmLabel { .. }
            | AsmOpnd::ImmSym { .. }
            | AsmOpnd::GotoLabel(_)
            | AsmOpnd::VectorRef { .. }
            | AsmOpnd::Mem { .. }
            | AsmOpnd::AbsMem { .. }
            | AsmOpnd::AbsMemRef { .. }
            | AsmOpnd::IndexMem { .. }
            | AsmOpnd::Vsib { .. }
            | AsmOpnd::SymMem { .. }
            | AsmOpnd::SymRipRel { .. }
            | AsmOpnd::RipRel { .. }
            | AsmOpnd::RipRelRef { .. } => (0, AsmRegSize::Long),
        }
    };
    // The model register a destination operand writes into.
    let dst_reg = |o: &AsmOpnd| -> Option<usize> {
        match *o {
            // A write into an unmodelled register (MMX / control / debug /
            // segment, marked >= 16) has no modeled slot: no-op.
            AsmOpnd::Reg { reg, .. } => (reg < 16).then_some(reg as usize),
            AsmOpnd::Ref { idx, .. } => op_reg[idx as usize].map(|r| r as usize),
            // A high-byte write updates bits 8..16 of its GPR, which the
            // model's whole-register slots do not express: no-op.
            AsmOpnd::HighReg(_)
            | AsmOpnd::HighRef(_)
            | AsmOpnd::Imm(_)
            | AsmOpnd::RefConst { .. }
            | AsmOpnd::Label { .. }
            | AsmOpnd::LabelAddr { .. }
            | AsmOpnd::ImmLabel { .. }
            | AsmOpnd::ImmSym { .. }
            | AsmOpnd::GotoLabel(_)
            | AsmOpnd::VectorRef { .. }
            | AsmOpnd::Mem { .. }
            | AsmOpnd::AbsMem { .. }
            | AsmOpnd::AbsMemRef { .. }
            | AsmOpnd::IndexMem { .. }
            | AsmOpnd::Vsib { .. }
            | AsmOpnd::SymMem { .. }
            | AsmOpnd::SymRipRel { .. }
            | AsmOpnd::RipRel { .. }
            | AsmOpnd::RipRelRef { .. } => None,
        }
    };

    for insn in &insns {
        let ops = &insn.operands;
        if let Some(name) = fp_state_insn(&insn.mnemonic) {
            let AsmOpnd::Ref { idx, .. } = ops[0] else {
                return Err(C5Error::Runtime(alloc::format!(
                    "inline asm: `{name}` needs a memory operand under --interp"
                )));
            };
            let idx = idx as usize;
            let addr = in_memory(idx).then(|| host_index(frame.regs[args[idx] as usize]));
            let slot = op_reg[idx].map(|r| &mut xregs[r as usize]);
            run_fp_state(name, slot, addr, mem)?;
            continue;
        }
        match insn.mnemonic {
            // Literal machine bytes, emit-time data directives, `.skip`
            // padding, and `.align` padding are opaque to the register model,
            // like the privileged / port ops below: no modeled effect under
            // the VM.
            Mnemonic::RawBytes | Mnemonic::Data(_) | Mnemonic::Skip => {}
            // The interpreter is not a CPU emulator: a mnemonic reached through
            // the catalog is refused rather than modeled. Such inline asm is
            // an ahead-of-time / JIT construct, executed natively there.
            // The interpreter is single-threaded: a fence orders nothing.
            Mnemonic::Table("mfence" | "lfence" | "sfence") => {}
            Mnemonic::Table("xchg") => {
                let (a, size) = value_of(&ops[0], &xregs);
                let (b, _) = value_of(&ops[1], &xregs);
                let w = insn.suffix.unwrap_or(size);
                for (to, value) in [(&ops[0], b), (&ops[1], a)] {
                    if let Some(r) = dst_reg(to) {
                        xregs[r] = merge_width(xregs[r], value, w);
                    }
                }
            }
            Mnemonic::Table(name @ ("shld" | "shrd")) => {
                let (count, _) = value_of(&ops[0], &xregs);
                let (src, _) = value_of(&ops[1], &xregs);
                let (dst, dsz) = value_of(&ops[2], &xregs);
                let w = insn.suffix.unwrap_or(dsz);
                let res = double_shift(name == "shld", dst, src, count, w);
                if let Some(r) = dst_reg(&ops[2]) {
                    xregs[r] = merge_width(xregs[r], res, w);
                }
            }
            Mnemonic::Table(name @ ("div" | "idiv")) => {
                let (d, dsz) = value_of(&ops[0], &xregs);
                let w = insn.suffix.unwrap_or(dsz);
                let Some((q, r)) = divide(name == "idiv", xregs[0], xregs[2], d, w) else {
                    return Err(C5Error::Runtime(alloc::format!(
                        "inline asm: `{name}` raises a divide error"
                    )));
                };
                if w.bytes() == 1 {
                    xregs[0] = xregs[0] & !0xffff | (r & 0xff) << 8 | q & 0xff;
                } else {
                    xregs[0] = merge_width(xregs[0], q, w);
                    xregs[2] = merge_width(xregs[2], r, w);
                }
            }
            Mnemonic::Table(name) | Mnemonic::ExtMov { name, .. } => {
                return Err(C5Error::Runtime(alloc::format!(
                    "inline asm: `{name}` is not supported under --interp"
                )));
            }
            Mnemonic::Avx512 { .. } | Mnemonic::Simd(_) => {
                // The interpreter has no XMM register file; SSE inline asm is a
                // native / JIT construct, refused here rather than mis-modeled.
                return Err(C5Error::Runtime(alloc::string::String::from(
                    "inline asm: SSE register ops are not supported under --interp",
                )));
            }
            Mnemonic::Crc32 => {
                let (data, size) = value_of(&ops[0], &xregs);
                let (acc, _) = value_of(&ops[1], &xregs);
                let bytes = insn.suffix.unwrap_or(size).bytes() as u32;
                if let Some(r) = dst_reg(&ops[1]) {
                    xregs[r] = i64::from(crc32(acc as u32, data as u64, bytes, true));
                }
            }
            Mnemonic::Nop | Mnemonic::Rdtsc | Mnemonic::Rdtscp => {
                // No host clock: the timestamp read produces zero in the
                // registers it defines (rax/rdx, and rcx for rdtscp).
                if !matches!(insn.mnemonic, Mnemonic::Nop) {
                    xregs[0] = 0;
                    xregs[2] = 0;
                    xregs[1] = 0;
                }
            }
            Mnemonic::Cpuid => {
                // No host CPUID: the identification read produces zero
                // (feature-absent) in rax/rbx/rcx/rdx.
                xregs[0] = 0;
                xregs[3] = 0;
                xregs[1] = 0;
                xregs[2] = 0;
            }
            Mnemonic::Xgetbv => {
                // No extended control registers: the read produces zero
                // in rax/rdx.
                xregs[0] = 0;
                xregs[2] = 0;
            }
            Mnemonic::Bswap => {
                let (val, size) = value_of(&ops[0], &xregs);
                let w = insn.suffix.unwrap_or(size);
                let sw = byte_swap(val, w);
                if let Some(r) = dst_reg(&ops[0]) {
                    xregs[r] = sw;
                }
            }
            Mnemonic::In => {
                // No I/O ports under the VM (port access is firmware, never
                // a sandboxed fixture): a read yields zero in the accumulator.
                if let Some(r) = dst_reg(&ops[0]) {
                    xregs[r] = 0;
                }
            }
            Mnemonic::Out => {
                // Port write is a no-op: no hardware to receive it.
            }
            Mnemonic::Pause | Mnemonic::SizedNullary { .. } | Mnemonic::Int => {
                // Spin-hint / flags-push / breakpoint: no observable effect
                // on the VM's register model (a debugger is not attached).
            }
            Mnemonic::Rdmsr | Mnemonic::Rdpmc => {
                // No MSRs / performance counters under the VM: the eax:edx
                // result reads as zero.
                xregs[0] = 0;
                xregs[2] = 0;
            }
            Mnemonic::Cli
            | Mnemonic::Sti
            | Mnemonic::Invd
            | Mnemonic::Wbinvd
            | Mnemonic::Wrmsr
            | Mnemonic::Monitor
            | Mnemonic::Mwait
            | Mnemonic::AddrReg { .. }
            | Mnemonic::Hlt
            | Mnemonic::Prefix(_)
            | Mnemonic::WidthPrefix(..) => {
                // Interrupt-flag / cache / MSR-write / monitor-wait / halt
                // control and the legacy prefixes: no observable effect on
                // the VM's register model.
            }
            // The string primitives step %rsi / %rdi and access guest memory,
            // and the x87 and far-branch forms have no register-model
            // equivalent. Rejecting keeps the VM from silently skipping a
            // memory effect the caller depends on.
            Mnemonic::X87 { .. } | Mnemonic::StringOp { .. } | Mnemonic::FarBranch { .. } => {
                return Err(C5Error::Runtime(alloc::string::String::from(
                    "inline asm: string / x87 / far-branch / system instruction is not supported under the VM",
                )));
            }
            Mnemonic::Inc | Mnemonic::Dec => {
                let (v, sz) = value_of(&ops[0], &xregs);
                let w = insn.suffix.unwrap_or(sz);
                let res = if insn.mnemonic == Mnemonic::Inc {
                    v.wrapping_add(1)
                } else {
                    v.wrapping_sub(1)
                };
                if let Some(r) = dst_reg(&ops[0]) {
                    xregs[r] = merge_width(xregs[r], res, w);
                }
            }
            Mnemonic::Xadd => {
                // `xadd src, dst`: dst gets dst+src, src gets the old dst.
                let (src, ssz) = value_of(&ops[0], &xregs);
                let (dst, dsz) = value_of(&ops[1], &xregs);
                let w = insn.suffix.unwrap_or(dsz);
                let sum = dst.wrapping_add(src);
                if let Some(r) = dst_reg(&ops[1]) {
                    xregs[r] = merge_width(xregs[r], sum, w);
                }
                if let Some(r) = dst_reg(&ops[0]) {
                    xregs[r] = merge_width(xregs[r], dst, insn.suffix.unwrap_or(ssz));
                }
            }
            Mnemonic::Cmpxchg => {
                // `cmpxchg src, dst`: if the accumulator equals dst, dst gets
                // src; otherwise the accumulator gets dst.
                let (src, _) = value_of(&ops[0], &xregs);
                let (dst, dsz) = value_of(&ops[1], &xregs);
                let w = insn.suffix.unwrap_or(dsz);
                if mask_width(xregs[0], w) == mask_width(dst, w) {
                    if let Some(r) = dst_reg(&ops[1]) {
                        xregs[r] = merge_width(xregs[r], src, w);
                    }
                } else {
                    xregs[0] = merge_width(xregs[0], dst, w);
                }
            }
            Mnemonic::Shl | Mnemonic::Shr | Mnemonic::Sar => {
                let (dst, dsz) = value_of(ops.last().unwrap(), &xregs);
                let w = insn.suffix.unwrap_or(dsz);
                let count = if ops.len() == 2 {
                    value_of(&ops[0], &xregs).0
                } else {
                    1
                };
                let res = single_shift(insn.mnemonic, dst, count, w);
                if let Some(r) = dst_reg(ops.last().unwrap()) {
                    xregs[r] = merge_width(xregs[r], res, w);
                }
            }
            Mnemonic::Or
            | Mnemonic::And
            | Mnemonic::Add
            | Mnemonic::Sub
            | Mnemonic::Xor
            | Mnemonic::Mov => {
                let (src, _) = value_of(&ops[0], &xregs);
                let (dst, dsz) = value_of(&ops[1], &xregs);
                let w = insn.suffix.unwrap_or(dsz);
                let res = match insn.mnemonic {
                    Mnemonic::Or => dst | src,
                    Mnemonic::And => dst & src,
                    Mnemonic::Add => dst.wrapping_add(src),
                    Mnemonic::Sub => dst.wrapping_sub(src),
                    Mnemonic::Xor => dst ^ src,
                    _ => src,
                };
                if let Some(r) = dst_reg(&ops[1]) {
                    xregs[r] = merge_width(xregs[r], res, w);
                }
            }
        }
    }

    // Store the outputs back through their destination addresses; a value
    // output is the register of the statement or of its `AsmOut`.
    let values = frame.func.asm_output_values(site);
    for (i, op) in asm.operands.iter().enumerate() {
        if op.is_output
            && !matches!(
                op.constraint,
                crate::badc_codegen::ir::AsmConstraint::Bound(_)
            )
            && !(in_memory(i) && !named[i])
            && let Some(r) = op_reg[i]
        {
            if op.value {
                if let Some(&(_, dst)) = values
                    .iter()
                    .find(|&&(k, d)| k == i && d != crate::badc_codegen::ir::NO_VALUE)
                {
                    frame.regs[dst as usize] = xregs[r as usize];
                }
                continue;
            }
            let addr = host_index(frame.regs[args[i] as usize]);
            store_to_memory(mem, addr, xregs[r as usize], width_store_kind(op.width))?;
        }
    }
    Ok(())
}

/// The x86 instructions that save or load the floating-point control and
/// status state through a memory operand.
fn fp_state_insn(m: &crate::badc_codegen::x86_64::asm::Mnemonic) -> Option<&'static str> {
    use crate::badc_codegen::x86_64::asm::Mnemonic;
    use crate::badc_codegen::x86_64::simd::SMnem;
    match *m {
        Mnemonic::X87 { op, .. } if matches!(op.name, "fnstcw" | "fstcw" | "fldcw") => {
            Some(op.name)
        }
        Mnemonic::Simd(SMnem::Stmxcsr) => Some("stmxcsr"),
        Mnemonic::Simd(SMnem::Ldmxcsr) => Some("ldmxcsr"),
        Mnemonic::Table(name @ ("fxsave" | "fxsave64" | "fxrstor" | "fxrstor64")) => Some(name),
        _ => None,
    }
}

/// Run [`fp_state_insn`] `name` on the modeled environment. `slot` is the
/// operand's model register, which holds the object's value and is stored
/// back to it; `addr` is the object's address when it is in memory. FXSAVE
/// writes the modeled header and a zero register area, as no x87 or XMM
/// register outlives a statement.
fn run_fp_state(
    name: &str,
    slot: Option<&mut i64>,
    addr: Option<usize>,
    mem: &mut Memory,
) -> Result<(), C5Error> {
    let unmodeled = |what: &str| {
        C5Error::Runtime(alloc::format!(
            "inline asm: `{name}`: the {what}, which the interpreter does not model"
        ))
    };
    if let ("fxsave" | "fxsave64" | "fxrstor" | "fxrstor64", Some(addr)) = (name, addr) {
        if name.starts_with("fxsave") {
            let mut area = [0u8; 512];
            area[..32].copy_from_slice(&mem.fp.fxsave_header());
            mem.write_bytes(addr, &area)?;
            if let Some(v) = slot {
                *v = i64::from_le_bytes(area[..8].try_into().unwrap());
            }
            return Ok(());
        }
        let header = mem.read_bytes(addr, 32)?.to_vec();
        return mem.fp.fxrstor_header(&header).map_err(unmodeled);
    }
    let Some(v) = slot else {
        return Err(C5Error::Runtime(alloc::format!(
            "inline asm: `{name}` needs a memory operand under --interp"
        )));
    };
    match name {
        "fnstcw" | "fstcw" => *v = i64::from(mem.fp.x87_control()),
        "stmxcsr" => *v = i64::from(mem.fp.mxcsr()),
        "fldcw" => mem
            .fp
            .set_x87_control(*v as u32 & 0xffff)
            .map_err(unmodeled)?,
        "ldmxcsr" => mem.fp.set_mxcsr(*v as u32).map_err(unmodeled)?,
        _ => {
            return Err(C5Error::Runtime(alloc::format!(
                "inline asm: `{name}` needs a memory operand under --interp"
            )));
        }
    }
    Ok(())
}

/// `div` / `idiv` at width `w` of the dividend `hi:lo` (`lo` alone, as `ax`,
/// for a byte) by `d`: the quotient and remainder, `None` for the #DE fault.
fn divide(
    signed: bool,
    lo: i64,
    hi: i64,
    d: i64,
    w: crate::badc_codegen::ir::AsmRegSize,
) -> Option<(i64, i64)> {
    let bits = w.bytes() as u32 * 8;
    let low = |v: i64| v as u64 as u128 & (u128::MAX >> (128 - bits));
    let num = if bits == 8 {
        lo as u64 as u128 & 0xffff
    } else {
        low(hi) << bits | low(lo)
    };
    let sext = |v: u128, n: u32| ((v << (128 - n)) as i128) >> (128 - n);
    let (q, r) = if signed {
        let (n, d) = (sext(num, 2 * bits), sext(low(d), bits));
        (n.checked_div(d)?, n.checked_rem(d)?)
    } else {
        let d = low(d);
        ((num.checked_div(d)?) as i128, (num % d) as i128)
    };
    let lim = 1i128 << (bits - u32::from(signed));
    (q < lim && q >= if signed { -lim } else { 0 }).then_some((q as i64, r as i64))
}

/// Mask a value to `w`'s low bits (an infinite-precision result is
/// truncated to the operand width before it lands in a register).
fn mask_width(v: i64, w: crate::badc_codegen::ir::AsmRegSize) -> i64 {
    match w.bytes() {
        1 => v & 0xFF,
        2 => v & 0xFFFF,
        4 => v & 0xFFFF_FFFF,
        _ => v,
    }
}

/// Write a result into a model register with x86 destination semantics: a
/// byte or word operation leaves the upper bits of the destination intact,
/// a 32-bit operation zero-extends to 64.
fn merge_width(prev: i64, res: i64, w: crate::badc_codegen::ir::AsmRegSize) -> i64 {
    match w.bytes() {
        1 => (prev & !0xFFi64) | (res & 0xFF),
        2 => (prev & !0xFFFFi64) | (res & 0xFFFF),
        _ => mask_width(res, w),
    }
}

/// Byte-reverse the low `w` bytes of `v` (BSWAP).
/// The reflected CRC-32 of `data`'s low `bytes`, accumulated onto `acc` with
/// no inversion, as the CRC32 instructions compute it: the IEEE polynomial,
/// or Castagnoli's (x86 CRC32, AArch64 CRC32C*).
pub(in super::super) fn crc32(mut acc: u32, data: u64, bytes: u32, castagnoli: bool) -> u32 {
    let poly = if castagnoli { 0x82F6_3B78 } else { 0xEDB8_8320 };
    for k in 0..bytes {
        acc ^= u32::from((data >> (8 * k)) as u8);
        for _ in 0..8 {
            acc = (acc >> 1) ^ (poly & (acc & 1).wrapping_neg());
        }
    }
    acc
}

fn byte_swap(v: i64, w: crate::badc_codegen::ir::AsmRegSize) -> i64 {
    match w.bytes() {
        8 => v.swap_bytes(),
        _ => (v as u32).swap_bytes() as i64,
    }
}

/// Double-precision shift (SHLD / SHRD): shift `dst` by `count`,
/// feeding in bits from `src`. `w` is the operand bit width.
fn double_shift(
    left: bool,
    dst: i64,
    src: i64,
    count: i64,
    w: crate::badc_codegen::ir::AsmRegSize,
) -> i64 {
    let bits = (w.bytes() as u32) * 8;
    let n = (count as u64 as u32) % bits;
    let dst = mask_width(dst, w) as u64;
    let src = mask_width(src, w) as u64;
    if n == 0 {
        return mask_width(dst as i64, w);
    }
    let r = if left {
        (dst << n) | (src >> (bits - n))
    } else {
        (dst >> n) | (src << (bits - n))
    };
    mask_width(r as i64, w)
}

/// Single-operand shift (SHL / SHR / SAR).
fn single_shift(
    m: crate::badc_codegen::x86_64::asm::Mnemonic,
    dst: i64,
    count: i64,
    w: crate::badc_codegen::ir::AsmRegSize,
) -> i64 {
    use crate::badc_codegen::x86_64::asm::Mnemonic;
    let bits = (w.bytes() as u32) * 8;
    let n = (count as u64 as u32) & (bits - 1);
    let val = mask_width(dst, w) as u64;
    match m {
        Mnemonic::Shl => (val << n) as i64,
        Mnemonic::Shr => (val >> n) as i64,
        _ => {
            // Arithmetic: sign-extend from the operand width, then shift.
            let signed = sign_extend(dst, w);
            signed >> n
        }
    }
}

/// Sign-extend the low `w` bits of `v` to a full i64.
fn sign_extend(v: i64, w: crate::badc_codegen::ir::AsmRegSize) -> i64 {
    match w.bytes() {
        1 => v as i8 as i64,
        2 => v as i16 as i64,
        4 => v as i32 as i64,
        _ => v,
    }
}

pub(super) fn width_load_kind(width: u8) -> LoadKind {
    match width {
        1 => LoadKind::U8,
        2 => LoadKind::U16,
        4 => LoadKind::U32,
        _ => LoadKind::I64,
    }
}

pub(super) fn width_store_kind(width: u8) -> StoreKind {
    match width {
        1 => StoreKind::I8,
        2 => StoreKind::I16,
        4 => StoreKind::I32,
        _ => StoreKind::I64,
    }
}

/// Evaluate one x86 SIMD instruction on the interpreter's memory. The
/// operand images are read from and written back to the addresses the
/// walker passed, so the result placement matches the native lowering.
pub(super) fn run_x86_simd(
    mem: &mut Memory,
    frame: &mut Frame<'_>,
    op: u32,
    imm: Option<u8>,
    args: &[ValueId],
) -> Result<(), C5Error> {
    use crate::badc_codegen::simd::{self, Form};
    let row = simd::get(op);
    if row.bytes >= 32 || row.form.is_opmask() {
        return run_x86_simd_wide(mem, frame, row, imm, args);
    }
    let reg = |i: usize| host_index(frame.regs[args[i] as usize]);
    // An MMX form reads and writes the low `row.bytes` of each image; a
    // widening or narrowing one its operands' and its result's widths.
    let n = usize::from(row.bytes);
    let read_n = |mem: &Memory, addr: usize, n: usize| -> Result<[u8; 16], C5Error> {
        let mut v = [0u8; 16];
        v[..n].copy_from_slice(mem.read_bytes(addr, n)?);
        Ok(v)
    };
    let read = |mem: &Memory, addr: usize| read_n(mem, addr, n);
    let arg = |mem: &Memory, k: usize| read_n(mem, reg(k + 1), usize::from(row.arg_bytes(k)));
    let ret_n = usize::from(row.ret_bytes()).max(1);
    // The destination plus the sources, less what the node carries as an
    // immediate: the folded `imm8` and a constant shift count.
    let want = if row.form == Form::Store {
        2
    } else {
        row.form.arity() + 1
            - usize::from(row.form.takes_imm())
            - usize::from(row.form == Form::Shift && imm.is_some())
    };
    if args.len() < want {
        return Err(C5Error::Runtime(format!(
            "vm_ssa: {} expects {want} operands",
            row.name
        )));
    }
    let imm8 = imm.unwrap_or(0);
    match row.form {
        Form::Vvv | Form::VvvI
            if row.bytes <= 16 && (row.form == Form::Vvv || row.base_sem() != row.sem) =>
        {
            let (acc, a, b) = (arg(mem, 0)?, arg(mem, 1)?, arg(mem, 2)?);
            let (sem, b, _) = simd::by_element(row.sem, &b, imm8);
            let out = simd::eval_float_acc(&mut mem.fp, sem, (&acc, &a, &b), n)
                .or_else(|| simd::eval_acc(sem, &acc, &a, &b));
            let Some(out) = out else {
                return Err(C5Error::Runtime(format!(
                    "vm_ssa: {} has no 16-byte form",
                    row.name
                )));
            };
            mem.write_bytes(reg(0), &out[..ret_n])?;
        }
        Form::Vvv
        | Form::VvvI
        | Form::CmpMask
        | Form::MaskBlend
        | Form::MaskLoad
        | Form::MaskStore
        | Form::Narrow
        | Form::Widen
        | Form::Zext
        | Form::Sve(_) => {
            return Err(C5Error::Runtime(format!(
                "vm_ssa: {} has no 16-byte form",
                row.name
            )));
        }
        Form::Vv | Form::VvI => {
            let (a, b) = (arg(mem, 0)?, arg(mem, 1)?);
            let (sem, b, imm8) = simd::by_element(row.sem, &b, imm8);
            let out = simd::eval_float_in(&mut mem.fp, sem, &a, &b, imm8, n).unwrap_or_else(|| {
                if n == 8 && ret_n == 8 {
                    simd::eval64(sem, &a, &b, imm8, 0)
                } else {
                    simd::eval(sem, &a, &b, imm8, 0)
                }
            });
            mem.write_bytes(reg(0), &out[..ret_n])?;
        }
        Form::V | Form::VI => {
            let a = arg(mem, 0)?;
            let out = simd::eval_float_in(&mut mem.fp, row.sem, &a, &[0u8; 16], imm8, n)
                .unwrap_or_else(|| simd::eval(row.sem, &a, &[0u8; 16], imm8, 0));
            mem.write_bytes(reg(0), &out[..ret_n])?;
        }
        Form::Shift => {
            let a = read(mem, reg(1))?;
            // A non-constant count arrives as a value; the instruction
            // reads it as an unsigned 64-bit quantity.
            let count = match imm {
                Some(n) => n as u64,
                None => frame.regs[args[2] as usize] as u64,
            };
            let out = simd::eval(row.sem, &a, &[0u8; 16], 0, count);
            mem.write_bytes(reg(0), &out[..ret_n])?;
        }
        Form::Count => {
            let (a, count) = (arg(mem, 0)?, arg(mem, 1)?);
            let count = u64::from_le_bytes(count[..8].try_into().unwrap());
            let out = simd::eval(row.sem, &a, &[0u8; 16], 0, count);
            mem.write_bytes(reg(0), &out[..ret_n])?;
        }
        Form::FromInt => {
            let a = arg(mem, 0)?;
            let x = frame.regs[args[2] as usize];
            let x = if row.int_width == 4 {
                i64::from(x as i32)
            } else {
                x
            };
            let out = simd::x86::eval_from_int(&mut mem.fp, row.sem, &a, x);
            mem.write_bytes(reg(0), &out[..ret_n])?;
        }
        Form::Flag => {
            let holds = eval_flag(mem, row, reg(1), reg(2))?;
            mem.write_bytes(reg(0), &i32::from(holds).to_le_bytes())?;
        }
        Form::Load => {
            let a = read(mem, reg(1))?;
            mem.write_bytes(reg(0), &a)?;
        }
        Form::Store => {
            let a = read(mem, reg(1))?;
            mem.write_bytes(reg(0), &a)?;
        }
        Form::ToInt => {
            let a = read(mem, reg(1))?;
            let bits = 8 * u32::from(row.int_width);
            let x = simd::eval_to_int(&mut mem.fp, row.sem, &a, bits).unwrap_or(0);
            mem.write_bytes(reg(0), &x.to_le_bytes()[..row.int_width as usize])?;
        }
        Form::Extract => {
            let a = read(mem, reg(1))?;
            let x = simd::eval_extract(&a, row.int_width, imm8);
            mem.write_bytes(reg(0), &(x as i64).to_le_bytes())?;
        }
        Form::MoveMask => {
            let a = read(mem, reg(1))?;
            let x = match row.sem {
                simd::Sem::SignBits(w) => {
                    let mut whole = [0u8; 64];
                    whole[..16].copy_from_slice(&a);
                    simd::x86::eval_sign_bits(&whole, w, n)
                }
                _ => simd::eval_movemask(&a),
            };
            mem.write_bytes(reg(0), &(x as i64).to_le_bytes())?;
        }
        Form::Insert => {
            let a = read(mem, reg(1))?;
            let x = frame.regs[args[2] as usize] as u64;
            let out = simd::eval_insert(&a, row.int_width, imm8, x);
            mem.write_bytes(reg(0), &out)?;
        }
        Form::RdRand => {
            // The interpreter has no entropy source. `rdrand` reports the
            // failure the ISA defines for that state -- a zero destination
            // and a clear carry -- which callers must already handle.
            let n = row.int_width as usize;
            mem.write_bytes(reg(1), &0u64.to_le_bytes()[..n])?;
            mem.write_bytes(reg(0), &0i64.to_le_bytes())?;
        }
    }
    Ok(())
}

/// The condition of a `Form::Flag` row over the vectors at `a` and `b`.
fn eval_flag(
    mem: &Memory,
    row: &crate::badc_codegen::x86_simd::SimdOp,
    a: usize,
    b: usize,
) -> Result<bool, C5Error> {
    let n = usize::from(row.bytes);
    let mut operands = [[0u8; 64]; 2];
    for (v, at) in operands.iter_mut().zip([a, b]) {
        v[..n].copy_from_slice(mem.read_bytes(at, n)?);
    }
    let [a, b] = &operands;
    Ok(crate::badc_codegen::simd::x86::eval_flag(row.sem, a, b, n))
}

/// [`run_x86_simd`] for an AVX2 or AVX-512 form over 32- or 64-byte vectors
/// ([`crate::badc_codegen::simd::eval_wide`]).
fn run_x86_simd_wide(
    mem: &mut Memory,
    frame: &mut Frame<'_>,
    row: &crate::badc_codegen::x86_simd::SimdOp,
    imm: Option<u8>,
    args: &[ValueId],
) -> Result<(), C5Error> {
    use crate::badc_codegen::simd::{self, Form};
    let n = usize::from(row.bytes);
    let operand = |i: usize| -> Result<usize, C5Error> {
        args.get(i)
            .map(|&a| host_index(frame.regs[a as usize]))
            .ok_or_else(|| C5Error::Runtime(format!("vm_ssa: {} lacks operand {i}", row.name)))
    };
    let read_n = |mem: &Memory, addr: usize, n: usize| -> Result<[u8; 64], C5Error> {
        let mut v = [0u8; 64];
        v[..n].copy_from_slice(mem.read_bytes(addr, n)?);
        Ok(v)
    };
    let read = |mem: &Memory, addr: usize| read_n(mem, addr, n);
    let (imm8, zero) = (imm.unwrap_or(0), [0u8; 64]);
    let eval = |a: &[u8; 64], b: &[u8; 64], c: &[u8; 64], count: u64| {
        simd::eval_wide(row.sem, (a, b, c), imm8, count, n)
    };
    let out = match row.form {
        Form::Vv | Form::VvI => {
            let part = |mem: &Memory, i: usize| {
                read_n(mem, operand(i + 1)?, usize::from(row.arg_bytes(i)))
            };
            let (a, b) = (part(mem, 0)?, part(mem, 1)?);
            // A floating-point row runs on each 16-byte part in the
            // interpreter's floating-point environment.
            let mut out = [0u8; 64];
            let mut float = true;
            for k in (0..n).step_by(16) {
                let part = |v: &[u8; 64]| -> [u8; 16] { v[k..k + 16].try_into().unwrap() };
                match simd::eval_float(&mut mem.fp, row.sem, &part(&a), &part(&b), imm8) {
                    Some(o) => out[k..k + 16].copy_from_slice(&o),
                    None => float = false,
                }
            }
            if float { out } else { eval(&a, &b, &zero, 0) }
        }
        Form::Vvv | Form::VvvI => {
            let (a, b, c) = (
                read(mem, operand(1)?)?,
                read(mem, operand(2)?)?,
                read(mem, operand(3)?)?,
            );
            let mut out = [0u8; 64];
            let mut float = true;
            for k in (0..n).step_by(16) {
                let part = |v: &[u8; 64]| -> [u8; 16] { v[k..k + 16].try_into().unwrap() };
                let abc = (&part(&a), &part(&b), &part(&c));
                match simd::eval_float_acc(&mut mem.fp, row.sem, abc, 16) {
                    Some(o) => out[k..k + 16].copy_from_slice(&o),
                    None => float = false,
                }
            }
            if float { out } else { eval(&a, &b, &c, 0) }
        }
        Form::V | Form::VI if row.arg_bytes(0) != row.ret_bytes() => {
            let a = read_n(mem, operand(1)?, usize::from(row.arg_bytes(0)))?;
            match simd::x86::eval_resized(&mut mem.fp, row.sem, &a, imm8, n) {
                Some(out) => out,
                None => return Err(unknown(row, n)),
            }
        }
        Form::V | Form::VI => {
            let a = read(mem, operand(1)?)?;
            let mut out = [0u8; 64];
            let mut float = true;
            for k in (0..n).step_by(16) {
                let part: [u8; 16] = a[k..k + 16].try_into().unwrap();
                match simd::eval_float(&mut mem.fp, row.sem, &part, &[0; 16], imm8) {
                    Some(o) => out[k..k + 16].copy_from_slice(&o),
                    None => float = false,
                }
            }
            if float {
                out
            } else {
                eval(&a, &zero, &zero, 0)
            }
        }
        Form::Shift => {
            let count = match imm {
                Some(n) => u64::from(n),
                None => frame.regs[args[2] as usize] as u64,
            };
            eval(&read(mem, operand(1)?)?, &zero, &zero, count)
        }
        Form::Count => {
            let count = read_n(mem, operand(2)?, 8)?;
            let count = u64::from_le_bytes(count[..8].try_into().unwrap());
            eval(&read(mem, operand(1)?)?, &zero, &zero, count)
        }
        Form::Flag => {
            let holds = eval_flag(mem, row, operand(1)?, operand(2)?)?;
            return mem.write_bytes(operand(0)?, &i32::from(holds).to_le_bytes());
        }
        Form::Load | Form::Store => read(mem, operand(1)?)?,
        Form::Narrow => {
            let (a, p) = (read(mem, operand(1)?)?, usize::from(row.int_width));
            let k = usize::from(imm8) % (n / p);
            return mem.write_bytes(operand(0)?, &a[k * p..k * p + p]);
        }
        Form::Widen => {
            let (mut out, p) = (read(mem, operand(1)?)?, usize::from(row.int_width));
            let k = usize::from(imm8) % (n / p);
            out[k * p..k * p + p].copy_from_slice(mem.read_bytes(operand(2)?, p)?);
            out
        }
        Form::Zext => {
            let (mut out, p) = ([0u8; 64], usize::from(row.int_width));
            out[..p].copy_from_slice(mem.read_bytes(operand(1)?, p)?);
            out
        }
        Form::CmpMask => {
            let (a, b) = (read(mem, operand(1)?)?, read(mem, operand(2)?)?);
            let m = simd::eval_cmp_mask(row.sem, &a, &b, imm8, n);
            mem.write_bytes(operand(0)?, &(m as i64).to_le_bytes())?;
            return Ok(());
        }
        Form::MaskBlend => {
            let (mut out, m, a) = (
                read(mem, operand(1)?)?,
                operand(2)? as u64,
                read(mem, operand(3)?)?,
            );
            let w = usize::from(row.int_width);
            for i in (0..n / w).filter(|&i| m >> i & 1 != 0) {
                out[i * w..i * w + w].copy_from_slice(&a[i * w..i * w + w]);
            }
            out
        }
        // Only the selected lanes are read or written, as the instruction
        // suppresses faults in the others.
        Form::MaskLoad => {
            let (m, p, w) = (operand(1)? as u64, operand(2)?, usize::from(row.int_width));
            let mut out = [0u8; 64];
            for i in (0..n / w).filter(|&i| m >> i & 1 != 0) {
                out[i * w..i * w + w].copy_from_slice(mem.read_bytes(p + i * w, w)?);
            }
            out
        }
        Form::MaskStore => {
            let (p, m, v) = (operand(0)?, operand(1)? as u64, read(mem, operand(2)?)?);
            let w = usize::from(row.int_width);
            for i in (0..n / w).filter(|&i| m >> i & 1 != 0) {
                mem.write_bytes(p + i * w, &v[i * w..i * w + w])?;
            }
            return Ok(());
        }
        Form::MoveMask => {
            let a = read(mem, operand(1)?)?;
            let width = match row.sem {
                simd::Sem::SignBits(w) => w,
                _ => 1,
            };
            let m = simd::x86::eval_sign_bits(&a, width, n);
            mem.write_bytes(operand(0)?, &(m as i64).to_le_bytes())?;
            return Ok(());
        }
        _ => return Err(unknown(row, n)),
    };
    mem.write_bytes(operand(0)?, &out[..usize::from(row.ret_bytes())])
}

fn unknown(row: &crate::badc_codegen::x86_simd::SimdOp, bytes: usize) -> C5Error {
    C5Error::Runtime(format!("vm_ssa: {} has no {bytes}-byte form", row.name))
}
