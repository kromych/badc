use super::*;
use crate::badc_codegen::ir::CallOperands;

#[derive(Debug, Clone, Copy)]
pub(super) struct BranchFixup {
    /// Byte offset of the displacement field in `code` (rel8 for a
    /// short branch, rel32 otherwise).
    pub(super) site: usize,
    pub(super) target: super::super::ir::BlockId,
    pub(super) kind: LocalBranchKind,
    /// `true` when the branch was emitted in the 2-byte rel8 form.
    pub(super) short: bool,
    /// `true` when the branch sits in an inline-asm template, whose bytes
    /// are emitted before relaxation runs and may not change length.
    pub(super) pinned_long: bool,
}

/// Emit a fused terminator's branch shape: the single `jcc`, or the
/// parity pair an FP `==` / `!=` needs (`JpOr` sends the unordered
/// case to `target`, `JnpAnd` to `fall_through`). The caller emits
/// the trailing `jmp fall_through` when the layout needs one.
pub(super) fn emit_fused_branch(
    code: &mut CodeBuf,
    branch_fixups: &mut alloc::vec::Vec<BranchFixup>,
    branch_short: &[bool],
    fused: FusedBranch,
    target: super::super::ir::BlockId,
    fall_through: super::super::ir::BlockId,
) {
    match fused {
        FusedBranch::Jcc(cc) => {
            emit_local_branch(
                code,
                branch_fixups,
                branch_short,
                LocalBranchKind::Jcc(cc),
                target,
            );
        }
        FusedBranch::JpOr(cc) => {
            emit_local_branch(
                code,
                branch_fixups,
                branch_short,
                LocalBranchKind::Jcc(Cc::P),
                target,
            );
            emit_local_branch(
                code,
                branch_fixups,
                branch_short,
                LocalBranchKind::Jcc(cc),
                target,
            );
        }
        FusedBranch::JnpAnd(cc) => {
            emit_local_branch(
                code,
                branch_fixups,
                branch_short,
                LocalBranchKind::Jcc(Cc::P),
                fall_through,
            );
            emit_local_branch(
                code,
                branch_fixups,
                branch_short,
                LocalBranchKind::Jcc(cc),
                target,
            );
        }
    }
}

/// Emit a local branch to `target`, choosing the 2-byte rel8 short form
/// when `branch_short[idx]` is set (idx = this branch's emission index),
/// and record the fixup. `branch_short` is empty on the first all-long
/// emission pass and is populated by `relax_branches` for the second.
pub(super) fn emit_local_branch(
    code: &mut CodeBuf,
    branch_fixups: &mut alloc::vec::Vec<BranchFixup>,
    branch_short: &[bool],
    kind: LocalBranchKind,
    target: super::super::ir::BlockId,
) {
    let idx = branch_fixups.len();
    let short = branch_short.get(idx).copied().unwrap_or(false);
    match kind {
        LocalBranchKind::Jmp => {
            // EB cb (rel8) / E9 cd (rel32): displacement follows the
            // 1-byte opcode in both forms.
            branch_fixups.push(BranchFixup {
                site: code.len() + 1,
                target,
                kind,
                short,
                pinned_long: false,
            });
            if short {
                super::encode::emit_jmp_rel8(code, 0);
            } else {
                super::encode::emit_jmp_rel32(code, 0);
            }
        }
        LocalBranchKind::Jcc(cc) => {
            // 7x cb (rel8): displacement at +1. 0F 8x cd (rel32): at +2.
            let site = if short {
                code.len() + 1
            } else {
                code.len() + 2
            };
            branch_fixups.push(BranchFixup {
                site,
                target,
                kind,
                short,
                pinned_long: false,
            });
            if short {
                super::encode::emit_jcc_rel8(code, cc, 0);
            } else {
                super::encode::emit_jcc_rel32(code, cc, 0);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LocalBranchKind {
    Jmp,
    Jcc(Cc),
}

impl LocalBranchKind {
    /// Bytes preceding the displacement field in the rel32 form: `E9` for
    /// `jmp`, `0F 8x` for `jcc`.
    pub(super) fn opcode_len(self) -> usize {
        match self {
            LocalBranchKind::Jmp => 1,
            LocalBranchKind::Jcc(_) => 2,
        }
    }
}

/// Branch shape for a fused compare's terminator. An integer compare
/// and the parity-clean FP compares take one `jcc`; `ucomisd` raises
/// PF on an unordered (NaN) compare, so `==` / `!=` need it tested by
/// a second branch (C99 6.5.9p3: `==` yields 0 on NaN, `!=` yields 1).
pub(super) enum FusedBranch {
    /// `jcc target`.
    Jcc(Cc),
    /// Taken when PF=1 or `cc` holds: `jp target ; jcc target`.
    JpOr(Cc),
    /// Taken when PF=0 and `cc` holds: `jp fall_through ; jcc target`.
    JnpAnd(Cc),
}

/// Whether an `Flt` / `Fle` compare emits `ucomisd rhs, lhs`: the swap
/// turns them into the `>` / `>=` shapes whose `A` / `Ae` (and `Be` / `B`)
/// codes are exact under the unordered flag state, so neither the `setcc`
/// nor the branch needs a parity test. The compare, its `setcc` and
/// [`fused_branch_cc`] derive it alike.
pub(super) fn fp_compare_swaps_operands(op: BinOp) -> bool {
    matches!(
        crate::badc_codegen::ir::fp_relation(op),
        BinOp::Flt | BinOp::Fle
    )
}

/// Return the branch shape to use when the terminator's cond was
/// flagged as branch-fused by the allocator. `negate` is true for
/// `Bz` (branch when comparison failed).
pub(super) fn fused_branch_cc(
    func: &super::super::ir::FunctionSsa,
    alloc: &Allocation,
    cond: super::super::ir::ValueId,
    negate: bool,
) -> Option<FusedBranch> {
    if !alloc.selection.sets_flags(cond) {
        return None;
    }
    use super::ssa::selection::x86_64::{Condition, condition};
    // The plan has already checked the width of every reader.
    let op = match condition(func, cond, false)? {
        Condition::Compare(op) => op,
        Condition::Mask { carry: true } => {
            return Some(FusedBranch::Jcc(if negate { Cc::Ae } else { Cc::B }));
        }
        Condition::Mask { carry: false } | Condition::Zero => {
            return Some(FusedBranch::Jcc(if negate { Cc::E } else { Cc::Ne }));
        }
        Condition::Code(nibble) => {
            let cc = Cc::from_nibble(nibble)?;
            return Some(FusedBranch::Jcc(if negate { cc.flip() } else { cc }));
        }
    };
    if let Some(positive) = int_cmp_cc(op) {
        // A `cmp`-set flag state is never "unordered": inverting the
        // cc is the exact negation.
        let cc = if negate { positive.flip() } else { positive };
        return Some(FusedBranch::Jcc(cc));
    }
    // FP compares: `ucomisd` leaves ZF=PF=CF=1 on NaN, so `A` / `Ae` and
    // their inversions match C99 6.5.8p6 for the operand-swapped `Flt` /
    // `Fle`; `==` / `!=` carry the parity test in the branch shape.
    Some(match crate::badc_codegen::ir::fp_relation(op) {
        BinOp::Fgt | BinOp::Flt => FusedBranch::Jcc(if negate { Cc::Be } else { Cc::A }),
        BinOp::Fge | BinOp::Fle => FusedBranch::Jcc(if negate { Cc::B } else { Cc::Ae }),
        BinOp::Feq => {
            if negate {
                FusedBranch::JpOr(Cc::Ne)
            } else {
                FusedBranch::JnpAnd(Cc::E)
            }
        }
        BinOp::Fne => {
            if negate {
                FusedBranch::JnpAnd(Cc::E)
            } else {
                FusedBranch::JpOr(Cc::Ne)
            }
        }
        BinOp::Fone => FusedBranch::Jcc(if negate { Cc::E } else { Cc::Ne }),
        BinOp::Funo => FusedBranch::Jcc(if negate { Cc::Np } else { Cc::P }),
        _ => return None,
    })
}

/// An `ImmData` naming a cross-TU symbol: its `.data` fixup becomes a named reference.
pub(super) fn name_extern_data_ref(
    cx: &mut super::ssa::emit_common::EmitCtx,
    v: super::super::ir::ValueId,
    inst: &Inst,
    extern_data_names: &alloc::collections::BTreeMap<u32, alloc::string::String>,
    fixups_before: usize,
) {
    if let Inst::ImmData(_) = inst
        && let Some(name) = extern_data_names.get(&v)
        && cx.data_fixups.len() > fixups_before
    {
        let popped = cx.data_fixups.pop().unwrap();
        cx.user_extern_data_refs.push(super::UserExternDataRef {
            instr_offset: popped.instr_offset,
            symbol_name: name.clone(),
            direct_pcrel: None,
            import_slot: false,
        });
        (cx.code).name_at(popped.instr_offset, || t::Operand::Name(name.clone()));
    }
}

pub(super) fn emit_inst(
    out: &mut Out,
    inst: &Inst,
    v: super::super::ir::ValueId,
    dst: Place,
    fcx: &FnCtx,
) -> Emit {
    let FnCtx {
        func,
        alloc,
        frame,
        abi,
        target,
        imports,
        extern_tls_names,
        tls_total_size,
        ..
    } = *fcx;
    let cx = &mut *out.cx;
    let code = &mut *cx.code;
    let plt_call_fixups = &mut *cx.plt_call_fixups;
    let data_fixups = &mut *cx.data_fixups;
    let pending_func_fixups = &mut *cx.pending_func_fixups;
    let tls_index_fixups = &mut *cx.tls_index_fixups;
    let elf_tpoff_fixups = &mut *cx.elf_tpoff_fixups;
    if let Some(mem) = alloc.selection.vector_memory.get(&v) {
        return super::intrinsic::emit_vector_memory(code, inst, mem);
    }
    if let Some(source) =
        super::ssa::reg_alloc::x86_memory_sources(inst).find(|s| alloc.fp_mem_operand(s.memory))
        && let Inst::VecConst { bits, bytes } = func.insts[source.memory as usize]
    {
        let held = place_of(alloc, source.held);
        let literal =
            super::intrinsic::emit_vector_literal(code, inst, held, (bits, bytes), dst, frame)?;
        out.literals.push(literal);
        return Ok(());
    }
    match inst {
        Inst::AllocaInit(slot) => {
            // Slot 0: this function doesn't use alloca. Non-zero:
            // the function moves rsp at runtime; `Frame::dynamic_sp`
            // carries the fact to the spill addressing, the alloca
            // intrinsics, and the epilogue. No code either way.
            let _ = slot;
            Ok(())
        }
        // A lifetime marker states a fact about storage the frame
        // already holds; `ssa::slot_coalesce` reads it and no code
        // follows from it. The return moves the parts of an `AggParts`,
        // and an inline asm statement places its `AsmOut`s. An
        // indeterminate value is whatever its place holds.
        Inst::LifetimeEnd(_) | Inst::AggParts { .. } | Inst::AsmOut { .. } | Inst::Undef => Ok(()),
        Inst::ParamRef { .. } | Inst::ParamPart { .. } | Inst::RetPart { .. } => {
            emit_incoming(code, inst, dst, v, fcx)
        }
        // The language handler leaves the code in rax.
        Inst::ExceptionCode => {
            let Some(rd) = int_or_spill_dst(code, dst) else {
                return fail("ExceptionCode: dst not int reg / spill");
            };
            emit_mov_rr(code, rd, Reg::RAX);
            spill_dst_to_slot(code, dst, rd, frame);
            Ok(())
        }
        Inst::Imm(_) if alloc.imm_held(v) => Ok(()),
        Inst::Imm(value) => {
            let Some(rd) = int_or_spill_dst(code, dst) else {
                return fail("Imm: dst not int reg / spill");
            };
            emit_mov_r_imm64(code, rd, *value);
            spill_dst_to_slot(code, dst, rd, frame);
            spill_wide_rest(code, alloc.width(v), dst, rd, frame);
            Ok(())
        }
        Inst::LocalAddr(off) => {
            let Some(rd) = int_or_spill_dst(code, dst) else {
                return fail("LocalAddr: dst not int reg / spill");
            };
            // `local_slot_base_disp` places parameter cells, locals, an over-aligned
            // object and a System V variadic callee's named parameters; the signed
            // disp32 covers any frame this compiler emits.
            let (base, bytes) = local_slot_base_disp(*off, func, frame, abi);
            let Ok(disp) = i32::try_from(bytes) else {
                return fail("LocalAddr: offset doesn't fit in disp32");
            };
            emit_lea_r_mem(code, rd, base, disp);
            spill_dst_to_slot(code, dst, rd, frame);
            Ok(())
        }
        Inst::ParentLocalAddr {
            establisher,
            parent,
            index,
        } => {
            let Some(rd) = int_or_spill_dst(code, dst) else {
                return fail("ParentLocalAddr: dst not int reg / spill");
            };
            let Some(bytes) =
                (cx.funclet_frames.get(parent)).and_then(|offsets| offsets.get(*index as usize))
            else {
                return fail("ParentLocalAddr: the filtered function's frame is not laid out");
            };
            let Ok(disp) = i32::try_from(*bytes) else {
                return fail("ParentLocalAddr: offset doesn't fit in disp32");
            };
            let Some(rn) = materialize_int(code, place_of(alloc, *establisher), rd, frame) else {
                return fail("ParentLocalAddr: frame value not int reg / spill");
            };
            emit_lea_r_mem(code, rd, rn, disp);
            spill_dst_to_slot(code, dst, rd, frame);
            Ok(())
        }
        Inst::LoadIndexed { abs_base: true, .. } if alloc.int_mem_operand(v) => Ok(()),
        Inst::LoadIndexed { abs_base: true, .. } | Inst::StoreIndexed { abs_base: true, .. } => {
            emit_abs_indexed(code, &mut *out.abs_addr_refs, inst, v, dst, fcx)
        }
        // Read by the next instruction as its memory operand.
        Inst::Load { pc_rel: true, .. } if alloc.fp_mem_operand(v) || alloc.int_mem_operand(v) => {
            Ok(())
        }
        Inst::Load { pc_rel: true, .. }
        | Inst::Store { pc_rel: true, .. }
        | Inst::SegLoad { pc_rel: true, .. }
        | Inst::SegStore { pc_rel: true, .. } => emit_pc_rel(
            code,
            data_fixups,
            &mut *out.abs_addr_refs,
            inst,
            v,
            dst,
            fcx,
        ),
        Inst::Load { .. }
        | Inst::Store { .. }
        | Inst::SegLoad { .. }
        | Inst::SegStore { .. }
        | Inst::LoadLocal { .. }
        | Inst::StoreLocal { .. }
        | Inst::LoadIndexed { .. }
        | Inst::StoreIndexed { .. } => emit_mem_inst(code, inst, v, dst, fcx),
        // A comparison reads a folded constant as its memory operand.
        Inst::Binop { op, lhs, rhs }
            if crate::badc_codegen::ir::is_fp_comparison_op(*op)
                && (alloc.fp_mem_operand(*rhs) || alloc.fp_mem_operand(*lhs)) =>
        {
            let end = super::arith::emit_fp_compare_folded(
                code, *op, v, dst, *lhs, *rhs, func, alloc, frame,
            )?;
            if let Some(end) = end {
                let folded = if alloc.fp_mem_operand(*rhs) {
                    *rhs
                } else {
                    *lhs
                };
                note_literal(&mut out.literals, end, func, folded, func.is_f32(folded));
            }
            Ok(())
        }
        // The allocator folds a commuting operation's first operand only.
        Inst::Binop { op, lhs, rhs }
            if alloc.fp_mem_operand(*rhs) || alloc.fp_mem_operand(*lhs) =>
        {
            let (held, folded) = if alloc.fp_mem_operand(*rhs) {
                (*lhs, *rhs)
            } else {
                (*rhs, *lhs)
            };
            let Some(mem) = folded_operand(code, folded, fcx) else {
                return fail("Fbinop: folded load address not int reg / spill");
            };
            let held = place_of(alloc, held);
            let end =
                super::arith::emit_fp_binop_mem(code, *op, func.is_f32(v), dst, held, mem, frame)?;
            note_folded(out, end, fcx, folded, func.is_f32(v));
            Ok(())
        }
        Inst::Binop { op, lhs, rhs }
            if alloc.int_mem_operand(*rhs) || alloc.int_mem_operand(*lhs) =>
        {
            super::arith::emit_int_binop_mem(out, *op, v, dst, *lhs, *rhs, fcx)
        }
        Inst::Binop { op, lhs, rhs } => {
            emit_binop(code, *op, v, dst, *lhs, *rhs, func, alloc, frame)
        }
        Inst::BinopI { op, lhs, rhs_imm } => {
            let imm = alloc
                .selection
                .carry_inc
                .get(&v)
                .map_or(*rhs_imm, |x| x.threshold);
            if alloc.int_mem_operand(*lhs) {
                super::arith::emit_int_binop_imm_mem(out, *op, v, dst, *lhs, imm, fcx)
            } else {
                emit_binop_imm(code, *op, v, dst, *lhs, imm, func, alloc, frame)
            }
        }
        Inst::Call { .. } | Inst::CallExt { .. } | Inst::CallIndirect { .. } => {
            emit_call_inst(out, inst, v, dst, fcx)
        }
        Inst::ImmData(offset) => emit_imm_data(code, dst, *offset, data_fixups, frame),
        Inst::ImmCode(target_ent_pc) => {
            emit_imm_code(code, dst, *target_ent_pc, pending_func_fixups, frame)
        }
        Inst::ImmExtCode(binding_idx) => {
            emit_imm_ext_code(code, dst, *binding_idx, plt_call_fixups, imports, frame)
        }
        // Inst::BlockAddr is handled in emit_function's block loop
        // (it needs the local block_offsets table for its PC-relative
        // lea fixup), so it never reaches emit_inst.
        Inst::Mcpy {
            dst: d,
            src: s,
            size,
            align,
        } => emit_mcpy(
            code,
            v,
            dst,
            *d,
            *s,
            *size,
            *align,
            fcx.bulk_xmm,
            abi.strict_align,
            alloc,
            frame,
            abi,
        ),
        Inst::Mzero {
            dst: d,
            size,
            align,
        } => emit_mzero(
            code,
            *d,
            *size,
            *align,
            fcx.bulk_xmm,
            abi.strict_align,
            alloc,
            frame,
        ),
        Inst::AtomicRmw {
            op,
            addr,
            value,
            width,
            ..
        } => emit_atomic_rmw(
            code,
            v,
            dst,
            (*op, *addr, *value, *width),
            func,
            alloc,
            frame,
            abi,
        ),
        Inst::AtomicCas {
            addr,
            expected,
            desired,
            width,
            ..
        } => emit_atomic_cas(
            code, v, dst, *addr, *expected, *desired, *width, alloc, frame,
        ),
        Inst::AtomicCas16 {
            addr,
            expected,
            desired,
            ..
        } => emit_atomic_cas16(code, v, dst, *addr, *expected, *desired, alloc, frame),
        Inst::AtomicLoad { addr, width, .. } => {
            emit_atomic_load(code, dst, *addr, *width, alloc, frame)
        }
        Inst::AtomicStore {
            addr,
            value,
            width,
            order,
        } => emit_atomic_store(code, *addr, *value, *width, *order, alloc, frame),
        Inst::Intrinsic { kind, args }
            if args.len() == 1
                && matches!(
                    crate::badc_codegen::op::Intrinsic::from_i64(*kind),
                    Some(
                        crate::badc_codegen::op::Intrinsic::Fabs
                            | crate::badc_codegen::op::Intrinsic::Fabsf
                    )
                ) =>
        {
            let literal =
                super::arith::emit_fp_sign(code, dst, v, args[0], true, func, alloc, frame)?;
            out.literals.push(literal);
            Ok(())
        }
        Inst::Intrinsic { kind, args } => {
            emit_intrinsic(code, *kind, args, dst, v, func, alloc, frame, abi)
        }
        Inst::Simd { op, imm, args } => emit_x86_simd(code, *op, *imm, args, alloc, frame),
        Inst::SimdVal { op, imm, args } => {
            let fused = alloc.selection.branch_fused.get(v as usize) == Some(&true);
            emit_x86_simd_val(code, *op, *imm, args, dst, fused, alloc, frame)
        }
        Inst::VecBinop {
            op,
            lane,
            bytes,
            lhs,
            rhs,
        } => emit_vec_binop(code, (*op, *lane, *bytes), (*lhs, *rhs), dst, alloc, frame),
        Inst::VecExtract {
            vec,
            off,
            kind,
            bytes,
        } => emit_vec_extract(code, (*vec, *off, *kind, *bytes), dst, alloc, frame),
        Inst::VecInsert {
            vec,
            value,
            off,
            kind,
            bytes,
        } => {
            // A load clears the register above its scalar.
            let is_clear = match fcx.func.insts[*value as usize] {
                Inst::Load { kind: from, .. } => matches!(
                    (from, *kind),
                    (LoadKind::F64, StoreKind::F64) | (LoadKind::F32, StoreKind::F32)
                ),
                _ => false,
            };
            let blank = match fcx.func.insts[*vec as usize] {
                Inst::Undef => Some(true),
                Inst::Imm(0) => Some(is_clear && *off == 0 && *bytes == 16),
                _ => None,
            };
            let lane = (*vec, *value, *off, *kind, *bytes);
            emit_vec_insert(code, lane, blank, dst, alloc, frame)
        }
        Inst::VecSplat { value, kind, bytes } => {
            emit_vec_splat(code, (*value, *kind, *bytes), dst, alloc, frame)
        }
        Inst::MaskedStore {
            addr,
            disp,
            mask,
            value,
            lane,
            bytes,
        } => {
            let at = (*addr, *disp, *mask, *value);
            emit_masked_store(code, at, (*lane, *bytes), alloc, frame)
        }
        Inst::VecConst { bits, bytes } => {
            (out.literals).extend(emit_vec_const(code, (*bits, *bytes), dst, frame)?);
            Ok(())
        }
        Inst::InlineAsm { .. } if !cfg!(feature = "inline-asm") => {
            Err(Unsupported::new(crate::badc_codegen::asm::NO_INLINE_ASM))
        }
        Inst::InlineAsm { asm, args } => emit_inline_asm(out, asm, args, v, fcx, None),
        Inst::Neg(value) => emit_neg(code, dst, v, *value, alloc, frame),
        Inst::Select { cond, a, b, kind } => {
            super::arith::emit_select(code, dst, (v, *cond, *a, *b, *kind), func, alloc, frame)
        }
        Inst::Fneg(value) => {
            let literal =
                super::arith::emit_fp_sign(code, dst, v, *value, false, func, alloc, frame)?;
            out.literals.push(literal);
            Ok(())
        }
        Inst::Fma {
            a,
            b,
            c,
            neg_product,
            neg_addend,
        } => {
            let folded = [*a, *b, *c].into_iter().find(|x| alloc.fp_mem_operand(*x));
            let mem = match folded {
                Some(f) => match folded_operand(code, f, fcx) {
                    Some(mem) => Some(mem),
                    None => return fail("Fma: folded load address not int reg / spill"),
                },
                None => None,
            };
            let negate = (*neg_product, *neg_addend);
            let end = emit_fma(code, dst, v, *a, *b, *c, negate, mem, func, alloc, frame)?;
            if let (Some(f), Some(end)) = (folded, end) {
                note_folded(out, end, fcx, f, func.is_f32(v));
            }
            Ok(())
        }
        Inst::MulAdd {
            a,
            b,
            c,
            neg_product,
        } => emit_mul_add(code, dst, v, *a, *b, *c, *neg_product, alloc, frame),
        Inst::Udiv128 { hi, lo, divisor } => {
            emit_udiv128(code, v, dst, *hi, *lo, *divisor, alloc, frame)
        }
        Inst::Extend { value, kind, .. } => emit_extend(code, dst, v, *value, *kind, alloc, frame),
        Inst::Bswap { value, width } => emit_bswap(code, dst, *value, *width, alloc, frame),
        Inst::BitCount { op, value, width } => emit_bit_count(
            code,
            dst,
            *op,
            *value,
            *width,
            alloc.count_nonzero(v),
            alloc,
            frame,
        ),
        Inst::Copy { value, is_fp } => emit_copy(code, dst, *value, *is_fp, alloc, frame),
        Inst::NonZero(value) => emit_copy(code, dst, *value, false, alloc, frame),
        Inst::FpCast { kind, value } => {
            emit_fp_cast(code, dst, v, *kind, *value, func, alloc, frame)
        }
        Inst::TlsAddr(offset) => emit_tls_addr(
            code,
            dst,
            *offset,
            v,
            (target, func.tls_dynamic),
            tls_index_fixups,
            elf_tpoff_fixups,
            extern_tls_names,
            tls_total_size,
            frame,
        ),
        Inst::Phi { .. } => {
            // The predecessor-exit moves before each branch into this block leave
            // the merged value in the allocated place.
            Ok(())
        }
        other => {
            let _ = frame;
            fail(alloc::format!(
                "inst variant not yet covered: {}",
                other.variant_name()
            ))
        }
    }
}

/// The load / store instructions.
fn emit_mem_inst(
    code: &mut CodeBuf,
    inst: &Inst,
    v: super::super::ir::ValueId,
    dst: Place,
    fcx: &FnCtx,
) -> Emit {
    let FnCtx {
        func,
        alloc,
        frame,
        abi,
        ..
    } = *fcx;
    if alloc
        .selection
        .branch_fused
        .get(v as usize)
        .copied()
        .unwrap_or(false)
    {
        return emit_zero_test_of_load(code, inst, fcx);
    }
    if alloc
        .folded
        .imm_store
        .get(v as usize)
        .copied()
        .unwrap_or(false)
    {
        return emit_store_of_imm(code, inst, func, alloc, frame, abi);
    }
    match inst {
        // Read by the next instruction as its memory operand.
        Inst::Load { .. } | Inst::LoadLocal { .. } | Inst::LoadIndexed { .. }
            if alloc.fp_mem_operand(v) || alloc.int_mem_operand(v) =>
        {
            Ok(())
        }
        Inst::Load {
            addr,
            disp,
            kind,
            align,
            ..
        } => emit_load(
            code,
            dst,
            *addr,
            *disp,
            *kind,
            None,
            func.is_f32(v),
            !alloc.high_dead(v),
            alloc,
            frame,
            narrow_bound(*align, abi),
        ),
        Inst::Store {
            addr,
            disp,
            value,
            kind,
            align,
            ..
        } => emit_store(
            code,
            dst,
            v,
            *addr,
            *disp,
            *value,
            *kind,
            None,
            func,
            alloc,
            frame,
            narrow_bound(*align, abi),
        ),
        Inst::SegLoad {
            addr, kind, seg, ..
        } => emit_load(
            code,
            dst,
            *addr,
            0,
            *kind,
            seg_prefix(*seg),
            func.is_f32(v),
            !alloc.high_dead(v),
            alloc,
            frame,
            None,
        ),
        Inst::SegStore {
            addr,
            value,
            kind,
            seg,
            ..
        } => emit_store(
            code,
            dst,
            v,
            *addr,
            0,
            *value,
            *kind,
            seg_prefix(*seg),
            func,
            alloc,
            frame,
            None,
        ),
        Inst::LoadLocal {
            off, disp, kind, ..
        } => emit_load_local(
            code,
            dst,
            *off,
            *disp,
            *kind,
            func.is_f32(v),
            !alloc.high_dead(v),
            frame,
            func,
            abi,
        ),
        Inst::StoreLocal {
            off,
            disp,
            value,
            kind,
            ..
        } => emit_store_local(
            code, dst, v, *off, *disp, *value, *kind, alloc, frame, func, abi,
        ),
        Inst::LoadIndexed {
            base,
            index,
            index_ext,
            scale,
            disp,
            kind,
            ..
        } => emit_load_indexed(
            code,
            dst,
            *base,
            (*index, *index_ext),
            (*scale, *disp),
            *kind,
            (!alloc.high_dead(v), func.is_f32(v)),
            alloc,
            frame,
            frame_object_base(func, *base, frame, abi),
        ),
        Inst::StoreIndexed {
            base,
            index,
            index_ext,
            scale,
            disp,
            value,
            kind,
            ..
        } => emit_store_indexed(
            code,
            dst,
            *base,
            (*index, *index_ext),
            (*scale, *disp),
            *value,
            *kind,
            func,
            alloc,
            frame,
            frame_object_base(func, *base, frame, abi),
        ),
        _ => unreachable!(),
    }
}

/// The frame register and displacement a frame object's address `base`
/// names, for an access to address off the frame directly.
pub(super) fn frame_object_base(
    func: &FunctionSsa,
    base: super::super::ir::ValueId,
    frame: Frame,
    abi: super::Abi,
) -> Option<(Reg, i32)> {
    let &Inst::LocalAddr(off) = func.insts.get(base as usize)? else {
        return None;
    };
    let (reg, bytes) = super::mem::local_slot_base_disp(off, func, frame, abi);
    Some((reg, i32::try_from(bytes).ok()?))
}

/// The memory operand a folded integer load addresses (`Allocation::int_mem_operand`),
/// materializing any spilled base or index into `s0` (and `s1` when both spill).
pub(super) fn folded_int_operand(
    code: &mut CodeBuf,
    load: super::super::ir::ValueId,
    fcx: &FnCtx,
    s0: Scratch,
    s1: Scratch,
) -> Option<(super::super::encode::Mem, LoadKind)> {
    let FnCtx {
        func,
        alloc,
        frame,
        abi,
        ..
    } = *fcx;
    match func.insts[load as usize] {
        Inst::Load {
            pc_rel: true,
            addr,
            disp,
            kind,
            ..
        } => super::super::passes::index_fold::pc_rel_data(func, addr, i64::from(disp))
            .map(|_| (super::super::encode::Mem::Rip, kind)),
        Inst::Load {
            addr, disp, kind, ..
        } => {
            let base = materialize_int(code, place_of(alloc, addr), s0, frame)?;
            Some((super::super::encode::Mem::at(base, disp), kind))
        }
        Inst::LoadLocal {
            off, disp, kind, ..
        } => {
            let (base, bytes) = super::mem::local_slot_base_disp(off, func, frame, abi);
            let total = i32::try_from(bytes + i64::from(disp)).ok()?;
            Some((super::super::encode::Mem::at(base, total), kind))
        }
        Inst::LoadIndexed {
            base,
            index,
            scale,
            disp,
            kind,
            abs_base,
            ..
        } => {
            if abs_base {
                let ri = materialize_int(code, place_of(alloc, index), s0, frame)?;
                return Some((super::super::encode::Mem::Index { index: ri, scale }, kind));
            }
            if let Some((fb, fdisp)) = frame_object_base(func, base, frame, abi) {
                let total = fdisp.checked_add(disp)?;
                let ri = materialize_int(code, place_of(alloc, index), s0, frame)?;
                return Some((
                    super::super::encode::Mem::Base {
                        base: fb,
                        index: Some((ri, scale)),
                        disp: total,
                    },
                    kind,
                ));
            }
            let bp = place_of(alloc, base);
            let ip = place_of(alloc, index);
            let (rb, ri) = match (bp, ip) {
                (Place::IntReg(b), Place::IntReg(i)) => (Reg(b), Reg(i)),
                (Place::IntReg(b), _) => (Reg(b), materialize_int(code, ip, s0, frame)?),
                (_, Place::IntReg(i)) => (materialize_int(code, bp, s0, frame)?, Reg(i)),
                _ => {
                    let rb = materialize_int(code, bp, s0, frame)?;
                    let ri = if bp == ip {
                        rb
                    } else {
                        materialize_int(code, ip, s1, frame)?
                    };
                    (rb, ri)
                }
            };
            Some((
                super::super::encode::Mem::Base {
                    base: rb,
                    index: Some((ri, scale)),
                    disp,
                },
                kind,
            ))
        }
        _ => None,
    }
}

/// Record the PC-relative or absolute-index fixup for a folded integer load
/// whose `disp32` sits at `field`.
pub(super) fn record_folded_pc_rel(
    out: &mut Out,
    field: Option<usize>,
    load: super::super::ir::ValueId,
    fcx: &FnCtx,
) {
    let Some(field) = field else {
        return;
    };
    match fcx.func.insts[load as usize] {
        Inst::Load {
            pc_rel: true,
            addr,
            disp,
            ..
        } => {
            if let Some((d, total_disp)) =
                super::super::passes::index_fold::pc_rel_data(fcx.func, addr, i64::from(disp))
            {
                super::mem::record_pc_rel_fixup(
                    out.cx.code,
                    out.cx.data_fixups,
                    out.abs_addr_refs,
                    field,
                    d,
                    total_disp,
                    fcx,
                );
            }
        }
        Inst::LoadIndexed {
            abs_base: true,
            base,
            disp,
            ..
        } => {
            if let Some(target) = super::mem::abs_base_target(fcx.func, base, fcx.extern_data_names)
            {
                out.abs_addr_refs.push(super::AbsAddrRef {
                    field_offset: field,
                    target,
                    addend: i64::from(disp),
                    pc_rel: false,
                });
            }
        }
        _ => {}
    }
}

/// The memory operand a reader takes in place of a register
/// (`Allocation::fp_mem_operand`): a load's address, a spilled base or index
/// loaded into a scratch register, a `pc_rel` load's object, or a
/// constant's read-only literal; the last two RIP-relative.
fn folded_operand(
    code: &mut CodeBuf,
    load: super::super::ir::ValueId,
    fcx: &FnCtx,
) -> Option<super::super::encode::Mem> {
    let FnCtx {
        func,
        alloc,
        frame,
        abi,
        ..
    } = *fcx;
    match func.insts[load as usize] {
        Inst::Load {
            pc_rel: true,
            addr,
            disp,
            ..
        } => super::super::passes::index_fold::pc_rel_data(func, addr, i64::from(disp))
            .map(|_| super::super::encode::Mem::Rip),
        Inst::Load { addr, disp, .. } => {
            let base = materialize_int(code, place_of(alloc, addr), S0, frame)?;
            Some(super::super::encode::Mem::at(base, disp))
        }
        Inst::LoadIndexed {
            base,
            index,
            scale,
            disp: inst_disp,
            ..
        } => {
            let (base, index, disp) = super::mem::indexed_operands(
                code,
                (place_of(alloc, base), place_of(alloc, index)),
                frame,
                frame_object_base(func, base, frame, abi),
                inst_disp,
            )?;
            Some(super::super::encode::Mem::Base {
                base,
                index: Some((index, scale)),
                disp,
            })
        }
        Inst::Imm(_) => Some(super::super::encode::Mem::Rip),
        _ => None,
    }
}

/// Records the literal of a folded constant `folded` in the disp32 of its
/// reader, which ends at `end` with no immediate after it.
fn note_literal(
    literals: &mut Vec<LiteralUse>,
    end: usize,
    func: &FunctionSsa,
    folded: super::super::ir::ValueId,
    single: bool,
) {
    if let Inst::Imm(bits) = func.insts[folded as usize] {
        literals.push(LiteralUse {
            site: end - 4,
            bits: u128::from(bits as u64),
            width: if single { 4 } else { 8 },
        });
    }
}

/// [`note_literal`], or for a folded `pc_rel` load the data fixup of its
/// object in the disp32 of its reader, which ends at `end`.
fn note_folded(
    out: &mut Out,
    end: usize,
    fcx: &FnCtx,
    folded: super::super::ir::ValueId,
    single: bool,
) {
    let func = fcx.func;
    let Inst::Load {
        pc_rel: true,
        addr,
        disp,
        ..
    } = func.insts[folded as usize]
    else {
        return note_literal(&mut out.literals, end, func, folded, single);
    };
    let Some((d, total_disp)) =
        super::super::passes::index_fold::pc_rel_data(func, addr, i64::from(disp))
    else {
        return;
    };
    if let Some(name) = fcx.extern_data_names.get(&d) {
        out.abs_addr_refs.push(super::AbsAddrRef {
            field_offset: end - 4,
            target: super::AbsAddrTarget::Extern(name.clone()),
            addend: i64::from(total_disp) - 4,
            pc_rel: true,
        });
    } else if let Some(Inst::ImmData(off)) = func.insts.get(d as usize) {
        out.cx.data_fixups.push(DataFixup {
            instr_offset: end - 4,
            data_offset: *off as u64,
            addend: i64::from(total_disp),
            part: AddrPart::Disp32,
        });
    }
}

/// The call instructions.
fn emit_call_inst(
    out: &mut Out,
    inst: &Inst,
    v: super::super::ir::ValueId,
    dst: Place,
    fcx: &FnCtx,
) -> Emit {
    let FnCtx {
        func,
        alloc,
        frame,
        abi,
        target,
        imports,
        ends_path,
        x87_routines,
        ..
    } = *fcx;
    let ends_path = ends_path[v as usize];
    let cx = &mut *out.cx;
    let fixups = &mut *out.fixups;
    let code = &mut *cx.code;
    let plt_call_fixups = &mut *cx.plt_call_fixups;
    match inst {
        Inst::Call {
            target_pc, call, ..
        } => {
            let CallOperands {
                arg_aggs,
                args,
                callee_conv,
                callee_variadic,
                fixed_args,
                fp_arg_mask,
                fp_return,
                ret_agg,
                ret_slot_local,
                ..
            } = &**call;
            emit_call(
                code,
                dst,
                (*target_pc, x87_routines.get(target_pc).copied()),
                args,
                *fixed_args,
                alloc,
                frame,
                callee_abi(abi, target, *callee_conv),
                fixups,
                *callee_variadic,
                *fp_return,
                fp_arg_mask,
                arg_aggs,
                &func.agg_descs,
                *ret_agg,
                *ret_slot_local,
                func,
                ends_path,
            )
        }
        Inst::CallExt {
            binding_idx, call, ..
        } => {
            let CallOperands {
                arg_aggs,
                args,
                callee_variadic,
                fixed_args,
                fp_arg_mask,
                ret_agg,
                ret_slot_local,
                ..
            } = &**call;
            emit_call_ext(
                code,
                dst,
                v,
                *binding_idx,
                (*callee_variadic, *fixed_args),
                args,
                fp_arg_mask,
                alloc,
                frame,
                // A libc import follows the target's convention, never the
                // caller's.
                callee_abi(abi, target, crate::badc_codegen::target::CallConv::Target),
                target,
                plt_call_fixups,
                imports,
                arg_aggs,
                &func.agg_descs,
                *ret_agg,
                *ret_slot_local,
                func,
                ends_path,
            )
        }
        Inst::CallIndirect {
            target: callee,
            call,
        } => {
            let CallOperands {
                arg_aggs,
                args,
                callee_conv,
                callee_variadic,
                fixed_args,
                fp_arg_mask,
                fp_return,
                ret_agg,
                ret_slot_local,
                ..
            } = &**call;
            emit_call_indirect(
                out,
                dst,
                *callee,
                args,
                (*callee_variadic, *fixed_args),
                callee_abi(abi, target, *callee_conv),
                *fp_return,
                fp_arg_mask,
                arg_aggs,
                &func.agg_descs,
                *ret_agg,
                *ret_slot_local,
                fcx,
                ends_path,
            )
        }
        _ => unreachable!(),
    }
}

/// `Inst::ParamRef` / `Inst::ParamPart`: the incoming register the plan
/// names into the value's place, an integer one converted from the low
/// `kind` bytes per C99 6.3.1.3. An earlier `ParamRef` may have
/// overwritten a parameter's argument register (the allocator packs
/// sequentially-live parameters into one register), so `param_from_home`
/// marks the parameters that read the home the prologue stored
/// (`param_home_off`); a stack-passed parameter always reads its home.
fn emit_incoming(
    code: &mut CodeBuf,
    inst: &Inst,
    dst: Place,
    v: super::super::ir::ValueId,
    fcx: &FnCtx,
) -> Emit {
    let FnCtx {
        func,
        alloc,
        frame,
        abi,
        target,
        param_from_home,
        param_plan,
        ..
    } = *fcx;
    let (kind, home) = match inst {
        Inst::ParamRef { idx, kind } => (*kind, Some(*idx as usize)),
        Inst::ParamPart { kind, .. } | Inst::RetPart { kind, .. } => (*kind, None),
        _ => return fail("incoming: not a register read"),
    };
    let name = inst.variant_name();
    let from_home = home.is_some_and(|i| param_from_home.get(i).copied().unwrap_or(false));
    // Only a read from the home names it; a parameter read in its register
    // may keep none.
    let home_off =
        (home.filter(|_| from_home)).map_or(0, |i| param_home_off(i, func, frame, abi) as i32);
    let incoming = super::ssa::reg_alloc::incoming_reg(param_plan, inst)
        .or_else(|| super::ssa::reg_alloc::ret_part_reg(target, inst));
    if kind == LoadKind::V256 {
        let Some((true, x)) = incoming else {
            return fail(alloc::format!(
                "{name}: vector not in an FP argument register"
            ));
        };
        mirror_wide_dst(code, VecWidth::V256, dst, Reg(x), frame);
        return Ok(());
    }
    if kind == LoadKind::V128 {
        let Some((true, x)) = incoming else {
            return fail(alloc::format!(
                "{name}: vector not in an FP argument register"
            ));
        };
        match dst {
            Place::FpReg(r) => {
                if r != x {
                    emit_movapd_xmm_xmm(code, Reg(r), Reg(x));
                }
            }
            Place::Spill(slot) => {
                let (sb, off) = v128_spill_addr(frame, slot);
                emit_movups_mem_xmm(code, sb, off, Reg(x));
            }
            _ => return fail(alloc::format!("{name}: vector dst not fp reg / spill")),
        }
        return Ok(());
    }
    if matches!(kind, LoadKind::F32 | LoadKind::F64) {
        // A `float` occupies the low 32 bits of the xmm; the body re-narrows
        // it through the f32 store the walker seeded, so a scalar copy
        // serves either width.
        let (hb, home_off) = frame.fp_addr(home_off);
        let load_home = |code: &mut CodeBuf, r: Reg| {
            if matches!(kind, LoadKind::F32) {
                emit_movss_xmm_mem(code, r, hb, home_off);
            } else {
                emit_movsd_xmm_mem(code, r, hb, home_off);
            }
        };
        if from_home {
            match dst {
                Place::FpReg(r) => load_home(code, Reg(r)),
                Place::Spill(_) => {
                    load_home(code, Reg(frame.fp_scratch[0]));
                    fp_spill_dst_to_slot(code, dst, Reg(frame.fp_scratch[0]), frame);
                }
                _ => return fail(alloc::format!("{name}: FP dst not fp reg / spill")),
            }
            return Ok(());
        }
        let Some((true, x)) = incoming else {
            return fail(alloc::format!(
                "{name}: FP value not in an FP argument register"
            ));
        };
        let xmm = Reg(x);
        match dst {
            Place::FpReg(r) => {
                if r != x {
                    emit_movapd_xmm_xmm(code, Reg(r), xmm);
                }
            }
            Place::Spill(_) => fp_spill_dst_to_slot(code, dst, xmm, frame),
            _ => return fail(alloc::format!("{name}: FP dst not fp reg / spill")),
        }
        return Ok(());
    }
    let arg_reg = match incoming {
        Some((false, r)) => Reg(r),
        _ if from_home => Reg(0),
        _ => {
            return fail(alloc::format!(
                "{name}: integer value has no incoming register"
            ));
        }
    };
    let ext = param_entry_ext(kind, v, alloc);
    let (hb, home_off) = frame.fp_addr(home_off);
    let materialize = |code: &mut CodeBuf, rd: Reg| {
        if from_home {
            match ext {
                Some(LoadKind::I8) => super::encode::emit_movsx_r_mem8(code, rd, hb, home_off),
                Some(LoadKind::I16) => super::encode::emit_movsx_r_mem16(code, rd, hb, home_off),
                Some(LoadKind::I32) => super::encode::emit_movsxd_r_mem(code, rd, hb, home_off),
                _ => emit_mov_r_mem(code, rd, hb, home_off),
            }
        } else {
            emit_sign_extend(code, rd, arg_reg, ext.unwrap_or(LoadKind::I64));
        }
    };
    match dst {
        Place::IntReg(r) => materialize(code, Reg(r)),
        Place::Spill(_) => {
            let s = scratch(code, S0);
            materialize(code, s);
            spill_dst_to_slot(code, dst, s, frame);
        }
        _ => return fail(alloc::format!("{name}: dst not int reg / spill")),
    }
    Ok(())
}
