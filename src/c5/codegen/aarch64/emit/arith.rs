use super::*;
use crate::c5::codegen::ssa::selection::aarch64::InsertStep;

/// `brk #0xf004`, which Windows on ARM64 reports as
/// STATUS_INTEGER_DIVIDE_BY_ZERO.
const BRK_DIVIDE_BY_ZERO: Insn = Insn::fixed(0xD43E_0080, "brk #0xf004");

/// `Inst::Extend { value, kind }` -- sign-extend the low bytes of a
/// GPR value to 64 bits via the `SXTB` / `SXTH` / `SXTW` aliases.
pub(super) fn emit_extend(
    code: &mut CodeBuf,
    dst: Place,
    v: super::super::ir::ValueId,
    value: u32,
    kind: LoadKind,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    let src_place = place_of(alloc, value);
    let rn = match materialize_int(code, src_place, scratch.primary, frame) {
        Some(r) => r,
        None => return fail("Extend: value not int reg / spill"),
    };
    let rd = match int_or_spill_scratch(dst, scratch) {
        Some(r) => r,
        None => {
            return fail("Extend: dst not int reg / spill");
        }
    };
    match kind {
        // With bits 32..63 unread the source already is the result.
        LoadKind::I32 if alloc.high_dead(v) => emit_mov_reg(code, rd, rn),
        LoadKind::I8 | LoadKind::I16 | LoadKind::I32 => emit_sign_extend(code, rd, rn, kind),
        _ => {
            return fail("Extend: unsupported kind");
        }
    }
    store_spilled_int(code, frame, dst, rd);
    Ok(())
}

/// `rd <- rn`, sign-extended from the width of an `I8` / `I16` / `I32`
/// `kind` (`SXTB` / `SXTH` / `SXTW`); any other kind takes the whole register.
pub(super) fn emit_sign_extend(code: &mut CodeBuf, rd: Reg, rn: Reg, kind: LoadKind) {
    match kind {
        LoadKind::I8 => emit(code, super::encode::enc_sxtb(rd, rn)),
        LoadKind::I16 => emit(code, super::encode::enc_sxth(rd, rn)),
        LoadKind::I32 => emit(code, super::encode::enc_sxtw(rd, rn)),
        _ => emit_mov_reg(code, rd, rn),
    }
}

/// `Inst::Copy`: move `value` into this instruction's place, bit-exact
/// in both banks.
pub(super) fn emit_copy(
    code: &mut CodeBuf,
    dst: Place,
    value: u32,
    is_fp: bool,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    let src_place = place_of(alloc, value);
    if src_place == dst {
        return Ok(());
    }
    if is_fp && alloc.width(value) == super::ssa::reg_alloc::VecWidth::Scalable {
        return super::sve::emit_z_copy(code, src_place, dst, frame);
    }
    // A register copied to a spill slot is stored from where it is.
    match (src_place, dst) {
        (Place::FpReg(r), Place::Spill(_)) if is_fp => {
            if alloc.is_wide(value) {
                propagate_v128(code, frame, dst, r, scratch.primary);
            } else {
                store_spilled_fp(code, frame, dst, r);
            }
            return Ok(());
        }
        (Place::IntReg(r), Place::Spill(_)) if !is_fp => {
            store_spilled_int(code, frame, dst, Reg(r));
            super::mem::store_spilled_int_rest(code, frame, alloc.width(value), dst, Reg(r));
            return Ok(());
        }
        _ => {}
    }
    // A reload lands in the destination itself.
    if is_fp && alloc.is_wide(value) {
        let Some(qd) = fp_or_spill_dst(dst, frame) else {
            return fail("Copy: dst not fp reg / spill");
        };
        let Some(qn) = materialize_v128(code, src_place, qd, frame, scratch.primary) else {
            return fail("Copy: value not fp reg / spill");
        };
        if qn != qd {
            emit(code, super::encode::enc_mov_v16b(qd, qn));
        }
        propagate_v128(code, frame, dst, qd, scratch.primary);
        return Ok(());
    }
    if is_fp {
        let dd = match dst {
            Place::FpReg(r) => r,
            Place::Spill(_) => frame.fp_scratch[0],
            _ => {
                return fail("Copy: dst not fp reg / spill");
            }
        };
        let dn = match materialize_fp(code, src_place, dd, frame) {
            Some(r) => r,
            None => {
                return fail("Copy: value not fp reg / spill");
            }
        };
        if dd != dn {
            emit(code, super::encode::enc_fmov_d_d(dd, dn));
        }
        store_spilled_fp(code, frame, dst, dd);
        return Ok(());
    }
    let rd = match int_or_spill_scratch(dst, scratch) {
        Some(r) => r,
        None => {
            return fail("Copy: dst not int reg / spill");
        }
    };
    let rn = match materialize_int(code, src_place, rd, frame) {
        Some(r) => r,
        None => {
            return fail("Copy: value not int reg / spill");
        }
    };
    if rd != rn {
        emit(code, super::encode::enc_mov_reg(rd, rn));
    }
    store_spilled_int(code, frame, dst, rd);
    super::mem::store_spilled_int_rest(code, frame, alloc.width(value), dst, rd);
    Ok(())
}

/// `Inst::Neg`: `neg Xd, Xn` (the `sub Xd, XZR, Xn` alias).
pub(super) fn emit_neg(
    code: &mut CodeBuf,
    dst: Place,
    value: u32,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    let src_place = place_of(alloc, value);
    let Some(rn) = materialize_int(code, src_place, scratch.primary, frame) else {
        return fail("Neg: value not int reg / spill");
    };
    let Some(rd) = int_or_spill_scratch(dst, scratch) else {
        return fail("Neg: dst not int reg / spill");
    };
    emit(code, super::encode::enc_neg(rd, rn));
    store_spilled_int(code, frame, dst, rd);
    Ok(())
}

/// `Inst::Select`: `csel` / `fcsel` on a fused comparison's flags or on
/// `cmp cond, #0`, read before the arms take the scratch registers; `cinc`
/// for an arm the other plus one (`Allocation::select_inc`).
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_select(
    code: &mut CodeBuf,
    dst: Place,
    (v, cond, a, b, kind): (u32, u32, u32, u32, LoadKind),
    func: &super::super::ir::FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    use super::encode::{Cond, enc_csel, enc_fcsel, enc_subs_imm};
    let fused = |t: &[bool]| t.get(cond as usize).copied().unwrap_or(false);
    let cc = match super::function::fused_branch_cond(func, alloc, cond, false) {
        Some(cc) => cc,
        None if fused(&alloc.selection.mask_tests) => Cond::Ne,
        None if fused(&alloc.selection.branch_fused) => {
            return fail("Select: fused condition has no condition code");
        }
        None => {
            let Some(rc) = materialize_int(code, place_of(alloc, cond), scratch.primary, frame)
            else {
                return fail("Select: condition not int reg / spill");
            };
            if super::super::passes::narrow::is_cmp32(&func.cmp32, v) {
                emit(code, super::encode::enc_subs_imm_w(Reg::XZR, rc, 0));
            } else {
                emit(code, enc_subs_imm(Reg::XZR, rc, 0));
            }
            Cond::Ne
        }
    };
    if matches!(kind, LoadKind::F32 | LoadKind::F64) {
        let mut regs = [0u8; 2];
        for (k, src) in [a, b].into_iter().enumerate() {
            let Some(d) = materialize_fp_for(
                code,
                src,
                place_of(alloc, src),
                frame.fp_scratch[k],
                frame,
                func,
            ) else {
                return fail("Select: arm not fp reg / spill");
            };
            regs[k] = d;
        }
        let dd = match dst {
            Place::FpReg(r) => r,
            Place::Spill(_) => frame.fp_scratch[2],
            _ => return fail("Select: dst not fp reg / spill"),
        };
        emit(
            code,
            enc_fcsel(dd, regs[0], regs[1], cc, kind == LoadKind::F32),
        );
        store_spilled_fp(code, frame, dst, dd);
        return Ok(());
    }
    // A constant the select sets (`Allocation::select_set`): zero is
    // `xzr`, another takes the scratch a spilled arm loads into.
    let arm = |code: &mut CodeBuf, x: u32, into: Reg| match func.insts[x as usize] {
        Inst::Imm(0) if alloc.folded.select_set.contains(&x) => Some(Reg(31)),
        Inst::Imm(k) if alloc.folded.select_set.contains(&x) => {
            load_imm64(code, into, k as u64);
            Some(into)
        }
        _ => materialize_int(code, place_of(alloc, x), into, frame),
    };
    if alloc
        .selection
        .select_inc
        .get(v as usize)
        .copied()
        .unwrap_or(false)
    {
        use super::encode::enc_csinc;
        // `cinc`: the arm that is not the increment, plus one when the
        // increment is chosen.
        let inc_is_a = matches!(func.insts[a as usize],
            Inst::BinopI { op: BinOp::Add, lhs, rhs_imm: 1 } if lhs == b);
        let (x, keep) = if inc_is_a { (b, cc.flip()) } else { (a, cc) };
        let Some(rx) = arm(code, x, scratch.primary) else {
            return fail("Select: arm not int reg / spill");
        };
        let Some(rd) = int_or_spill_scratch(dst, scratch) else {
            return fail("Select: dst not int reg / spill");
        };
        emit(code, enc_csinc(rd, rx, rx, keep));
        store_spilled_int(code, frame, dst, rd);
        return Ok(());
    }
    let Some(ra) = arm(code, a, scratch.primary) else {
        return fail("Select: arm not int reg / spill");
    };
    let Some(rb) = arm(code, b, scratch.secondary) else {
        return fail("Select: arm not int reg / spill");
    };
    let Some(rd) = int_or_spill_scratch(dst, scratch) else {
        return fail("Select: dst not int reg / spill");
    };
    emit(code, enc_csel(rd, ra, rb, cc));
    store_spilled_int(code, frame, dst, rd);
    Ok(())
}

/// `Inst::Bswap`: reverse the low `width` bytes, zero-extended: `rev Xd`,
/// `rev Wd` (zero-extending), or `rev Wd` then `lsr Wd, #16`, which
/// drops the reversed upper halfword.
pub(super) fn emit_bswap(
    code: &mut CodeBuf,
    dst: Place,
    value: u32,
    width: u8,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    let src_place = place_of(alloc, value);
    let rn = match materialize_int(code, src_place, scratch.primary, frame) {
        Some(r) => r,
        None => return fail("Bswap: value not int reg / spill"),
    };
    let rd = match int_or_spill_scratch(dst, scratch) {
        Some(r) => r,
        None => {
            return fail("Bswap: dst not int reg / spill");
        }
    };
    match width {
        2 => {
            emit(code, super::encode::enc_rev32(rd, rn));
            emit(code, super::encode::enc_lsr32_imm(rd, rd, 16));
        }
        4 => emit(code, super::encode::enc_rev32(rd, rn)),
        _ => emit(code, super::encode::enc_rev64(rd, rn)),
    }
    store_spilled_int(code, frame, dst, rd);
    Ok(())
}

/// `Inst::BitCount` over the low `width` bytes, in the `W` forms for 4:
/// `clz`; `cls` for the leading sign bits; `rbit` + `clz` for the trailing
/// count; `cnt` + `addv` through [`Frame::count_fp`] for the set bits, or
/// the general-register reduction when there is none.
pub(super) fn emit_bit_count(
    code: &mut CodeBuf,
    dst: Place,
    op: BitCountOp,
    value: u32,
    width: u8,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    use super::encode::{enc_cls, enc_cls32, enc_clz, enc_clz32, enc_rbit32, enc_rbit64};
    let src_place = place_of(alloc, value);
    let Some(rn) = materialize_int(code, src_place, scratch.primary, frame) else {
        return fail("BitCount: value not int reg / spill");
    };
    let Some(rd) = int_or_spill_scratch(dst, scratch) else {
        return fail("BitCount: dst not int reg / spill");
    };
    let is64 = width == 8;
    type Enc = fn(Reg, Reg) -> Insn;
    let (clz, rbit, cls): (Enc, Enc, Enc) = if is64 {
        (enc_clz, enc_rbit64, enc_cls)
    } else {
        (enc_clz32, enc_rbit32, enc_cls32)
    };
    match op {
        BitCountOp::Clz => emit(code, clz(rd, rn)),
        BitCountOp::Clrsb => emit(code, cls(rd, rn)),
        BitCountOp::Ctz => {
            emit(code, rbit(rd, rn));
            emit(code, clz(rd, rd));
        }
        BitCountOp::Popcount => match frame.count_fp {
            Some(v) => {
                let stage = if is64 {
                    enc_fmov_x_to_d(v, rn)
                } else {
                    enc_fmov_w_to_s(v, rn)
                };
                emit(code, stage);
                emit(code, super::encode::enc_cnt_8b(v, v));
                emit(code, super::encode::enc_addv_8b(v, v));
                emit(code, super::encode::enc_fmov_s_to_w(rd, v));
            }
            None => emit_popcount_gpr(code, rd, rn, scratch.secondary, is64),
        },
    }
    store_spilled_int(code, frame, dst, rd);
    Ok(())
}

/// Set bits of `rn` into `rd` in the general registers: pair, nibble and
/// byte counts (Hacker's Delight 5-1), summed into the top byte by a
/// multiply. `t` is distinct from both; `rd` may be `rn`.
fn emit_popcount_gpr(code: &mut CodeBuf, rd: Reg, rn: Reg, t: Reg, is64: bool) {
    use super::encode::{
        LogicalOp, enc_addsub_lsr, enc_logical_imm, enc_lsr_imm, enc_lsr32_imm, enc_mul32,
    };
    let imm = |op, rd, rn, pattern: u64| {
        let value = if is64 { pattern } else { pattern & 0xFFFF_FFFF };
        enc_logical_imm(op, is64, rd, rn, value).expect("a repeating pattern is a bitmask")
    };
    let and = LogicalOp::And;
    emit(code, imm(and, t, rn, 0xAAAA_AAAA_AAAA_AAAA));
    emit(code, enc_addsub_lsr(true, rd, rn, t, 1, is64));
    emit(code, imm(and, t, rd, 0xCCCC_CCCC_CCCC_CCCC));
    emit(code, imm(and, rd, rd, 0x3333_3333_3333_3333));
    emit(code, enc_addsub_lsr(false, rd, rd, t, 2, is64));
    emit(code, enc_addsub_lsr(false, rd, rd, rd, 4, is64));
    emit(code, imm(and, rd, rd, 0x0F0F_0F0F_0F0F_0F0F));
    // `mov t, #0x0101...`: `orr` from the zero register.
    emit(code, imm(LogicalOp::Orr, t, Reg(31), 0x0101_0101_0101_0101));
    if is64 {
        emit(code, enc_mul(rd, rd, t));
        emit(code, enc_lsr_imm(rd, rd, 56));
    } else {
        emit(code, enc_mul32(rd, rd, t));
        emit(code, enc_lsr32_imm(rd, rd, 24));
    }
}

/// `Inst::MulAdd`: one `madd` / `msub`, which reads all three sources
/// before writing, so `rd` may alias any of them. A spilled operand
/// reloads into the two scratches or, when all three spilled, `rd`; a
/// spilled result has no third register, so that combination takes the
/// `mul` / `sub` pair the contraction replaced.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_mul_add(
    code: &mut CodeBuf,
    dst: Place,
    a: u32,
    b: u32,
    c: u32,
    neg_product: bool,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    let (rd, spill_to) = match dst {
        Place::IntReg(r) => (Reg(r), None),
        Place::Spill(slot) => (scratch.primary, Some(slot)),
        _ => return fail("MulAdd: dst not int reg / spill"),
    };
    let place = |val: u32| place_of(alloc, val);
    let (pa, pb, pc) = (place(a), place(b), place(c));
    let spilled = [pa, pb, pc]
        .iter()
        .filter(|p| matches!(p, Place::Spill(_)))
        .count();
    if spilled == 3 && spill_to.is_some() {
        let (Some(rn), Some(rm)) = (
            materialize_int(code, pa, scratch.primary, frame),
            materialize_int(code, pb, scratch.secondary, frame),
        ) else {
            return fail("MulAdd: a / b not int reg / spill");
        };
        emit(code, enc_mul(scratch.primary, rn, rm));
        let Some(ra) = materialize_int(code, pc, scratch.secondary, frame) else {
            return fail("MulAdd: c not int reg / spill");
        };
        let word = if neg_product {
            enc_sub_reg(rd, ra, scratch.primary)
        } else {
            enc_add_reg(rd, ra, scratch.primary)
        };
        emit(code, word);
    } else {
        let mut reloads = [scratch.primary, scratch.secondary, rd].into_iter();
        let mut operand = |code: &mut CodeBuf, p: Place| -> Option<Reg> {
            match p {
                Place::IntReg(r) => Some(Reg(r)),
                Place::Spill(_) => materialize_int(code, p, reloads.next()?, frame),
                _ => None,
            }
        };
        let Some(rn) = operand(code, pa) else {
            return fail("MulAdd: a not int reg / spill");
        };
        let Some(rm) = operand(code, pb) else {
            return fail("MulAdd: b not int reg / spill");
        };
        let Some(ra) = operand(code, pc) else {
            return fail("MulAdd: c not int reg / spill");
        };
        let word = if neg_product {
            enc_msub(rd, rn, rm, ra)
        } else {
            super::encode::enc_madd(rd, rn, rm, ra)
        };
        emit(code, word);
    }
    store_spilled_int(code, frame, dst, rd);
    Ok(())
}

/// `Inst::BitField`: one SBFX / UBFX; a spilled operand reloads into a scratch.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_bit_field(
    code: &mut CodeBuf,
    dst: Place,
    value: u32,
    lsb: u8,
    width: u8,
    signed: bool,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    let Some(rd) = int_or_spill_scratch(dst, scratch) else {
        return fail("BitField: dst not int reg / spill");
    };
    let Some(rn) = materialize_int(code, place_of(alloc, value), scratch.primary, frame) else {
        return fail("BitField: value not int reg / spill");
    };
    emit(code, super::encode::enc_bfx(signed, rd, rn, lsb, width));
    store_spilled_int(code, frame, dst, rd);
    Ok(())
}

/// The ADD, SUB, AND, ORR or EOR (shifted register) form for `op`
/// and the LSL, LSR or ASR that applies `shift` (Arm ARM C6.2).
pub(super) fn shifted_reg_form(
    op: BinOp,
    shift: BinOp,
    word: bool,
) -> Option<(&'static super::table::Form, super::encode::RegShift)> {
    use super::encode::{
        ADD_REG, ADD_W, AND_REG, AND_W, EOR_REG, EOR_W, ORR_REG, ORR_W, RegShift, SUB_REG, SUB_W,
    };
    let (w, x) = match op {
        BinOp::Add => (ADD_W, ADD_REG),
        BinOp::Sub => (SUB_W, SUB_REG),
        BinOp::And => (AND_W, AND_REG),
        BinOp::Or => (ORR_W, ORR_REG),
        BinOp::Xor => (EOR_W, EOR_REG),
        _ => return None,
    };
    let base = if word { w } else { x };
    let kind = match shift {
        BinOp::Shl => RegShift::Lsl,
        BinOp::Shru => RegShift::Lsr,
        BinOp::Shr => RegShift::Asr,
        _ => return None,
    };
    Some((base, kind))
}

/// `Inst::ShiftOp`: one shifted-register instruction, which reads both
/// sources before writing `rd`; a spilled operand reloads into a scratch.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_shift_op(
    code: &mut CodeBuf,
    v: super::super::ir::ValueId,
    op: BinOp,
    lhs: u32,
    rhs: u32,
    shift: BinOp,
    amount: u8,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    let dst = place_of(alloc, v);
    let word = alloc
        .arm_forms()
        .and_then(|forms| forms.word_mask(v))
        .is_some();
    let Some((base, shift)) = shifted_reg_form(op, shift, word) else {
        return fail("ShiftOp: no shifted-register form");
    };
    let Some(rd) = int_or_spill_scratch(dst, scratch) else {
        return fail("ShiftOp: dst not int reg / spill");
    };
    let (Some(rn), Some(rm)) = (
        materialize_int(code, place_of(alloc, lhs), scratch.primary, frame),
        materialize_int(code, place_of(alloc, rhs), scratch.secondary, frame),
    ) else {
        return fail("ShiftOp: operand not int reg / spill");
    };
    let insn = match alloc.arm_forms().and_then(|f| f.insert_step(v)) {
        Some(InsertStep::Insert(right)) => {
            debug_assert_eq!(rd, rn);
            super::encode::enc_bfxil_high_w(rd, rm, right)
        }
        _ => super::encode::enc_rrr_shifted(base, rd, rn, rm, shift, u32::from(amount)),
    };
    emit(code, insn);
    store_spilled_int(code, frame, dst, rd);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn emit_binop(
    code: &mut CodeBuf,
    op: BinOp,
    v: super::super::ir::ValueId,
    dst: Place,
    lhs: u32,
    rhs: u32,
    func: &super::super::ir::FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    let lhs_place = place_of(alloc, lhs);
    let rhs_place = place_of(alloc, rhs);
    // FP arithmetic and comparison: operands in d-registers, spills
    // reloaded into the FP scratches; no integer materialization runs here.
    if fp_arith_enc(op).is_some() {
        // C99 6.3.1.8: the encoder follows the result's precision.
        let is_f32 = func.is_f32(v);
        let dn = match materialize_fp_for(code, lhs, lhs_place, frame.fp_scratch[0], frame, func) {
            Some(r) => r,
            None => return fail("Fbinop: lhs not fp reg / spill"),
        };
        let dm = match materialize_fp_for(code, rhs, rhs_place, frame.fp_scratch[1], frame, func) {
            Some(r) => r,
            None => return fail("Fbinop: rhs not fp reg / spill"),
        };
        let dd = match dst {
            Place::FpReg(r) => r,
            // The arithmetic reads dn / dm before writing dd, so a spilled result
            // may reuse the first FP scratch.
            Place::Spill(_) => frame.fp_scratch[0],
            _ => return fail("Fbinop: dst not fp reg / spill"),
        };
        let word = if is_f32 {
            match op {
                BinOp::Fadd => super::encode::enc_fadd_s(dd, dn, dm),
                BinOp::Fsub => super::encode::enc_fsub_s(dd, dn, dm),
                BinOp::Fmul | BinOp::FmulContractible => super::encode::enc_fmul_s(dd, dn, dm),
                BinOp::Fdiv => super::encode::enc_fdiv_s(dd, dn, dm),
                _ => return fail("Fbinop: op has no f32 encoding"),
            }
        } else {
            match op {
                BinOp::Fadd => enc_fadd_d(dd, dn, dm),
                BinOp::Fsub => enc_fsub_d(dd, dn, dm),
                BinOp::Fmul | BinOp::FmulContractible => enc_fmul_d(dd, dn, dm),
                BinOp::Fdiv => enc_fdiv_d(dd, dn, dm),
                _ => return fail("Fbinop: op has no f64 encoding"),
            }
        };
        emit(code, word);
        store_spilled_fp(code, frame, dst, dd);
        return Ok(());
    }
    if crate::c5::ir::is_fp_comparison_op(op) {
        // The compare width follows the operands' precision.
        let is_f32 = func.is_f32(lhs) || func.is_f32(rhs);
        let dn = match materialize_fp_for(code, lhs, lhs_place, frame.fp_scratch[0], frame, func) {
            Some(r) => r,
            None => return fail("Fcmp: lhs not fp reg / spill"),
        };
        let dm = match materialize_fp_for(code, rhs, rhs_place, frame.fp_scratch[1], frame, func) {
            Some(r) => r,
            None => return fail("Fcmp: rhs not fp reg / spill"),
        };
        let rd = match dst {
            Place::IntReg(r) => Reg(r),
            Place::Spill(_) => scratch.primary,
            _ => return fail("Fcmp: dst not int reg / spill"),
        };
        // A relational operator signals on any NaN: `fcmpe` (C99 F.3).
        let word = match (is_f32, crate::c5::ir::fp_compare_signals(op)) {
            (true, false) => enc_fcmp_s(dn, dm),
            (false, false) => enc_fcmp_d(dn, dm),
            (single, true) => super::encode::enc_fcmpe(dn, dm, single),
        };
        emit(code, word);
        // A fused branch consumes the flags; the value is dead.
        if alloc
            .selection
            .branch_fused
            .get(v as usize)
            .copied()
            .unwrap_or(false)
        {
            return Ok(());
        }
        match fp_compare_cond(op) {
            Some(cond) => emit(code, enc_cset(rd, cond)),
            None => {
                // `Fone`: less (N), or greater, which `le` excludes.
                emit(code, enc_cset(rd, Cond::Mi));
                emit(code, super::encode::enc_csinc(rd, rd, Reg::XZR, Cond::Le));
            }
        }
        store_spilled_int(code, frame, dst, rd);
        return Ok(());
    }
    // `add rd, rn, rm` reads rn before writing rd, so a result in
    // scratch.primary may alias the lhs reload.
    let Some(rd) = int_or_spill_scratch(dst, scratch) else {
        return fail("Binop: dst not int reg / spill");
    };
    // The allocator marked this Shr as the sign-narrow pair `Shl K; Shr K`
    // with K in 32 / 48 / 56: one sign-extend.
    let sxtw_source = alloc
        .selection
        .sxtw_source
        .get(v as usize)
        .copied()
        .unwrap_or(super::super::ir::NO_VALUE);
    if sxtw_source != super::super::ir::NO_VALUE {
        let src_place = place_of(alloc, sxtw_source);
        let rn = match materialize_int(code, src_place, scratch.primary, frame) {
            Some(r) => r,
            None => return fail("Binop sxtw: src not int reg / spill"),
        };
        let k = alloc.selection.sxtw_k.get(v as usize).copied().unwrap_or(0);
        let word = match k {
            32 => super::encode::enc_sxtw(rd, rn),
            48 => super::encode::enc_sxth(rd, rn),
            56 => super::encode::enc_sxtb(rd, rn),
            _ => return fail("Binop sxtw: unexpected K"),
        };
        emit(code, word);
        store_spilled_int(code, frame, dst, rd);
        return Ok(());
    }
    if let Some(&(x, y)) = alloc.selection.bit_not.get(&v) {
        let Some(rn) = materialize_int(code, place_of(alloc, x), scratch.primary, frame) else {
            return fail("Binop bit-not: lhs not int reg / spill");
        };
        let Some(rm) = materialize_int(code, place_of(alloc, y), scratch.secondary, frame) else {
            return fail("Binop bit-not: rhs not int reg / spill");
        };
        let word = match op {
            BinOp::And => super::encode::enc_bic_reg(rd, rn, rm),
            BinOp::Or => super::encode::enc_orn_reg(rd, rn, rm),
            BinOp::Xor => super::encode::enc_eon_reg(rd, rn, rm),
            _ => return fail("Binop bit-not: unexpected op"),
        };
        emit(code, word);
        store_spilled_int(code, frame, dst, rd);
        return Ok(());
    }
    let rn = match materialize_int(code, lhs_place, scratch.primary, frame) {
        Some(r) => r,
        None => return fail("Binop: lhs not int reg / spill"),
    };
    let rm = match materialize_int(code, rhs_place, scratch.secondary, frame) {
        Some(r) => r,
        None => return fail("Binop: rhs not int reg / spill"),
    };
    // Windows on ARM64: a zero divisor raises STATUS_INTEGER_DIVIDE_BY_ZERO
    // through `brk #0xf004`, as cl's code does, where `sdiv` / `udiv` would
    // yield 0.
    if frame.raises_divide_by_zero
        && matches!(op, BinOp::Div | BinOp::Divu | BinOp::Mod | BinOp::Modu)
    {
        let skip = if narrow_div(func, v) {
            super::encode::enc_cbnz_w(rm, 2)
        } else {
            super::encode::enc_cbnz(rm, 2)
        };
        emit(code, skip);
        emit(code, BRK_DIVIDE_BY_ZERO);
    }
    if let Some(cond) = compare_cond(op) {
        emit(code, cmp_reg_word(func, v, rn, rm));
        if alloc
            .selection
            .branch_fused
            .get(v as usize)
            .copied()
            .unwrap_or(false)
        {
            return Ok(());
        }
        emit(code, enc_cset(rd, cond));
        store_spilled_int(code, frame, dst, rd);
        return Ok(());
    }
    if matches!(op, BinOp::Mod | BinOp::Modu) {
        // rem = rn - (rn / rm) * rm.
        let (quot, borrowed) = match mod_quotient_reg(rn, rm, rd, scratch) {
            Some(r) => (r, false),
            None if frame.local_base => {
                // x19 holds the locals base; borrow it for the quotient.
                emit(code, enc_str_pre(Reg(19), Reg(31), -16));
                (Reg(19), true)
            }
            None => (scratch.third(frame), false),
        };
        let narrow = narrow_div(func, v);
        let divider = if matches!(op, BinOp::Mod) {
            if narrow {
                super::encode::enc_sdiv_w(quot, rn, rm)
            } else {
                enc_sdiv(quot, rn, rm)
            }
        } else if narrow {
            super::encode::enc_udiv_w(quot, rn, rm)
        } else {
            enc_udiv(quot, rn, rm)
        };
        emit(code, divider);
        emit(
            code,
            if narrow {
                super::encode::enc_msub_w(rd, quot, rm, rn)
            } else {
                enc_msub(rd, quot, rm, rn)
            },
        );
        if borrowed {
            emit(code, enc_ldr_post(Reg(19), Reg(31), 16));
        }
        store_spilled_int(code, frame, dst, rd);
        return Ok(());
    }
    if matches!(op, BinOp::Div | BinOp::Divu) && narrow_div(func, v) {
        let word = if op == BinOp::Div {
            super::encode::enc_sdiv_w(rd, rn, rm)
        } else {
            super::encode::enc_udiv_w(rd, rn, rm)
        };
        emit(code, word);
        store_spilled_int(code, frame, dst, rd);
        return Ok(());
    }
    if alloc
        .arm_forms()
        .and_then(|forms| forms.word_mask(v))
        .is_some()
    {
        let word = if op == BinOp::Mul {
            super::encode::enc_mul32(rd, rn, rm)
        } else {
            super::encode::enc_addsub_w(op == BinOp::Sub, rd, rn, rm)
        };
        emit(code, word);
        return Ok(());
    }
    let Some(word) = int_binop_word(op, rd, rn, rm) else {
        return fail("Binop: op has no register encoding");
    };
    emit(code, word);
    store_spilled_int(code, frame, dst, rd);
    Ok(())
}

/// The quotient register of a modulo, which may alias neither operand: a
/// spilled dividend sits in `scratch.primary`, a spilled divisor in
/// `scratch.secondary`. `None` when the pair and `rd` are all taken.
fn mod_quotient_reg(rn: Reg, rm: Reg, rd: Reg, scratch: &ScratchPool) -> Option<Reg> {
    [scratch.secondary, scratch.primary, rd]
        .into_iter()
        .find(|r| r.0 != rn.0 && r.0 != rm.0)
}

/// Whether `emit_binop` lowers this modulo through [`ScratchPool::third`].
pub(super) fn mod_takes_third_scratch(
    dst: Place,
    lhs: Place,
    rhs: Place,
    scratch: &ScratchPool,
) -> bool {
    let (Some(rd), Some(rn), Some(rm)) = (
        int_or_spill_scratch(dst, scratch),
        int_operand_reg(lhs, scratch.primary),
        int_operand_reg(rhs, scratch.secondary),
    ) else {
        return false;
    };
    mod_quotient_reg(rn, rm, rd, scratch).is_none()
}

/// The register-form encoding of an integer binop; `None` for a
/// comparison or a modulo.
pub(super) fn int_binop_word(op: BinOp, rd: Reg, rn: Reg, rm: Reg) -> Option<Insn> {
    Some(match op {
        BinOp::Add => enc_add_reg(rd, rn, rm),
        BinOp::Sub => enc_sub_reg(rd, rn, rm),
        BinOp::Mul => enc_mul(rd, rn, rm),
        BinOp::Mulh => super::encode::enc_smulh(rd, rn, rm),
        BinOp::Mulhu => super::encode::enc_umulh(rd, rn, rm),
        BinOp::Div => enc_sdiv(rd, rn, rm),
        BinOp::Divu => enc_udiv(rd, rn, rm),
        BinOp::And => enc_and_reg(rd, rn, rm),
        BinOp::Or => enc_orr_reg(rd, rn, rm),
        BinOp::Xor => enc_eor_reg(rd, rn, rm),
        BinOp::Shl => enc_lslv(rd, rn, rm),
        BinOp::Shr => enc_asrv(rd, rn, rm),
        BinOp::Shru => enc_lsrv(rd, rn, rm),
        BinOp::Ror => super::encode::enc_rorv(rd, rn, rm),
        BinOp::Ror32 => super::encode::enc_rorv_w(rd, rn, rm),
        _ => return None,
    })
}

/// The d-register encoder of an FP arithmetic op, `None` otherwise.
fn fp_arith_enc(op: BinOp) -> Option<fn(u8, u8, u8) -> Insn> {
    Some(match op {
        BinOp::Fadd => enc_fadd_d,
        BinOp::Fsub => enc_fsub_d,
        BinOp::Fmul | BinOp::FmulContractible => enc_fmul_d,
        BinOp::Fdiv => enc_fdiv_d,
        _ => return None,
    })
}

/// The condition of an FP comparison's `fcmp` + `cset`, `None`
/// otherwise. `Fone` has none: `less or greater` spans two conditions.
pub(super) fn fp_compare_cond(op: BinOp) -> Option<Cond> {
    Some(match crate::c5::ir::fp_relation(op) {
        BinOp::Feq => Cond::Eq,
        BinOp::Fne => Cond::Ne,
        BinOp::Flt => Cond::Mi,
        BinOp::Fgt => Cond::Gt,
        BinOp::Fle => Cond::Ls,
        BinOp::Fge => Cond::Ge,
        BinOp::Funo => Cond::Vs,
        _ => return None,
    })
}

/// Whether a comparison's flags decide a single `b.cond`, so the
/// allocator may fuse it with the branch.
pub(crate) fn compare_fuses(op: BinOp) -> bool {
    compare_cond(op).or_else(|| fp_compare_cond(op)).is_some()
}

/// Whether a comparison's flags decide a branch: one `b.cond`, or for
/// `Fone` two ([`fp_compare_cond_pair`]).
pub(crate) fn branch_fuses(op: BinOp) -> bool {
    compare_fuses(op) || fp_compare_cond_pair(op, false).is_some()
}

/// The two conditions either of which takes a branch on `Fone` after
/// `fcmp`, `less` (N) or `greater`; `negate`d, `equal` or unordered (V).
pub(super) fn fp_compare_cond_pair(op: BinOp, negate: bool) -> Option<(Cond, Cond)> {
    (crate::c5::ir::fp_relation(op) == BinOp::Fone).then_some(if negate {
        (Cond::Eq, Cond::Vs)
    } else {
        (Cond::Mi, Cond::Gt)
    })
}

/// The condition of an integer comparison's `cmp` + `cset`.
pub(super) fn compare_cond(op: BinOp) -> Option<Cond> {
    Some(match op {
        BinOp::Eq => Cond::Eq,
        BinOp::Ne => Cond::Ne,
        BinOp::Lt => Cond::Lt,
        BinOp::Gt => Cond::Gt,
        BinOp::Le => Cond::Le,
        BinOp::Ge => Cond::Ge,
        BinOp::Ult => Cond::Lo,
        BinOp::Ugt => Cond::Hi,
        BinOp::Ule => Cond::Ls,
        BinOp::Uge => Cond::Hs,
        _ => return None,
    })
}

/// A W-register comparison reads the low word. Its signed representative
/// lets CMN encode the same subtraction as CMP, including the carry flag.
pub(crate) fn cmp_imm_value(imm: i64, word: bool) -> i64 {
    if word { i64::from(imm as i32) } else { imm }
}

/// Unsigned 12-bit immediate field of `cmp Xn, #imm`, when `imm` fits.
pub(crate) fn cmp_imm12(imm: i64) -> Option<u32> {
    u32::try_from(imm).ok().filter(|v| *v < (1u32 << 12))
}

/// The magnitude of a `cmp Xn, #imm` that `cmn Xn, #magnitude` performs:
/// both set the flags of `Xn - imm`, for `imm` in -4095..=-1.
pub(crate) fn cmn_imm12(imm: i64) -> Option<u32> {
    let m = u32::try_from(imm.checked_neg()?).ok()?;
    (1..1 << 12).contains(&m).then_some(m)
}

/// The single-instruction encoding of `rd = rn op imm` when one exists:
/// shifts by 0..63, a multiply by a power of two as a shift, add / sub
/// of a 12-bit magnitude, plain or shifted by 12 (a negative immediate swaps
/// to the other form), `x ^ -1` as `mvn`, `x & 0xffffffff` as a 32-bit move, and a bitmask
/// immediate. Whether a form exists depends on `(op, imm, high_dead)` alone,
/// which `binop_imm_materializes` reads off this function.
pub(super) fn binop_imm_peephole(
    op: BinOp,
    imm: i64,
    high_dead: impl FnOnce() -> bool,
    rd: Reg,
    rn: Reg,
) -> Option<Insn> {
    let imm_u64 = imm as u64;
    let pow2_shift = if imm > 0 && imm_u64.is_power_of_two() {
        let s = imm_u64.trailing_zeros();
        if s < 64 { Some(s as u8) } else { None }
    } else {
        None
    };
    let shift_amount = if (0..64).contains(&imm) {
        Some(imm as u8)
    } else {
        None
    };
    let imm12 = cmp_imm12(imm);
    let imm12_neg = if imm < 0 {
        let m = imm.unsigned_abs();
        if m < (1u64 << 12) {
            u32::try_from(m).ok()
        } else {
            None
        }
    } else {
        None
    };
    match op {
        BinOp::Shl => shift_amount.map(|s| super::encode::enc_lsl_imm(rd, rn, s)),
        BinOp::Shr => shift_amount.map(|s| super::encode::enc_asr_imm(rd, rn, s)),
        BinOp::Shru => shift_amount.map(|s| super::encode::enc_lsr_imm(rd, rn, s)),
        BinOp::Ror => shift_amount.map(|s| super::encode::enc_ror_imm(rd, rn, s)),
        BinOp::Ror32 => shift_amount
            .filter(|&s| s < 32)
            .map(|s| super::encode::enc_ror_imm_w(rd, rn, s)),
        // `x * (2^k + 1)` is `x + (x << k)`, `x * (1 - 2^k)` is `x - (x << k)`,
        // `x * -2^k` is `-(x << k)`, and `x * -1` is `-x`.
        BinOp::Mul => pow2_shift
            .map(|s| super::encode::enc_lsl_imm(rd, rn, s))
            .or_else(|| (imm == -1).then(|| enc_neg(rd, rn)))
            .or_else(|| {
                let k = (imm > 2 && (imm_u64 - 1).is_power_of_two())
                    .then(|| (imm_u64 - 1).trailing_zeros())?;
                Some(super::encode::enc_add_reg_lsl(rd, rn, rn, k))
            })
            .or_else(|| {
                let a = imm.unsigned_abs();
                let k = (imm < -1 && a.is_power_of_two()).then(|| a.trailing_zeros())?;
                (k < 64).then(|| {
                    super::encode::enc_rrr_shifted(
                        super::encode::SUB_REG,
                        rd,
                        Reg::XZR,
                        rn,
                        super::encode::RegShift::Lsl,
                        k,
                    )
                })
            })
            .or_else(|| {
                let d = 1u64.wrapping_sub(imm_u64);
                let k = (imm < -1 && d.is_power_of_two()).then(|| d.trailing_zeros())?;
                (k < 64).then(|| {
                    super::encode::enc_rrr_shifted(
                        super::encode::SUB_REG,
                        rd,
                        rn,
                        rn,
                        super::encode::RegShift::Lsl,
                        k,
                    )
                })
            }),
        BinOp::Add => imm12
            .map(|v| enc_add_imm(rd, rn, v))
            .or_else(|| imm12_neg.map(|v| enc_sub_imm(rd, rn, v)))
            .or_else(|| page_imm(imm).map(|v| super::encode::enc_add_imm_lsl12(rd, rn, v)))
            .or_else(|| {
                page_imm(imm.wrapping_neg()).map(|v| super::encode::enc_sub_imm_lsl12(rd, rn, v))
            }),
        BinOp::Sub => imm12
            .map(|v| enc_sub_imm(rd, rn, v))
            .or_else(|| imm12_neg.map(|v| enc_add_imm(rd, rn, v)))
            .or_else(|| page_imm(imm).map(|v| super::encode::enc_sub_imm_lsl12(rd, rn, v)))
            .or_else(|| {
                page_imm(imm.wrapping_neg()).map(|v| super::encode::enc_add_imm_lsl12(rd, rn, v))
            }),
        BinOp::Xor if imm == -1 => Some(super::encode::enc_mvn(rd, rn)),
        BinOp::And if imm as u64 == 0xffff_ffff => Some(super::encode::enc_mov_w_w(rd, rn)),
        BinOp::And | BinOp::Or | BinOp::Xor => logical_imm_word(op, imm as u64, high_dead, rd, rn),
        _ => None,
    }
}

/// `imm` as `k << 12` with a 12-bit `k`: the shifted add / sub operand.
fn page_imm(imm: i64) -> Option<u32> {
    (imm > 0 && imm % 4096 == 0 && imm >> 12 < 4096).then_some((imm >> 12) as u32)
}

/// `and` / `orr` / `eor` with a bitmask immediate; the 32-bit form clears the
/// high word, so it serves an `and` mask with a clear high word or `high_dead`,
/// which the caller also sets when the operand and immediate high words are clear.
fn logical_imm_word(
    op: BinOp,
    imm: u64,
    high_dead: impl FnOnce() -> bool,
    rd: Reg,
    rn: Reg,
) -> Option<Insn> {
    use super::encode::{LogicalOp, enc_logical_imm};
    let op = match op {
        BinOp::And => LogicalOp::And,
        BinOp::Or => LogicalOp::Orr,
        _ => LogicalOp::Eor,
    };
    // Asking whether the operand has a clear high word may build
    // ranges for the entire function. Only a usable W-only encoding
    // can justify that work, and AND with a low mask needs no proof.
    enc_logical_imm(op, true, rd, rn, imm).or_else(|| {
        enc_logical_imm(op, false, rd, rn, imm & 0xffff_ffff)
            .filter(|_| (op == LogicalOp::And && imm >> 32 == 0) || high_dead())
    })
}

/// Whether lowering `Inst::BinopI { op, rhs_imm: imm }` builds the
/// immediate into a register at the site, which the loop-invariant
/// hoist can lift into a preheader; `high_dead` as the result's
/// `Allocation::high_dead`. Mod / Modu never take the immediate path.
pub(crate) fn binop_imm_materializes(op: BinOp, imm: i64, high_dead: bool) -> bool {
    if matches!(op, BinOp::Mod | BinOp::Modu) {
        return false;
    }
    if binop_imm_peephole(op, imm, || high_dead, Reg(0), Reg(0)).is_some() {
        return false;
    }
    !(compare_cond(op).is_some() && (cmp_imm12(imm).is_some() || cmn_imm12(imm).is_some()))
}

/// Whether comparison `v` reads its operands at 32 bits
/// (`passes::narrow`).
fn narrow_cmp(func: &super::super::ir::FunctionSsa, v: super::super::ir::ValueId) -> bool {
    crate::c5::codegen::passes::narrow::is_cmp32(&func.cmp32, v)
}

fn narrow_div(func: &super::super::ir::FunctionSsa, v: super::super::ir::ValueId) -> bool {
    crate::c5::codegen::passes::narrow::is_div32(&func.div32, v)
}

/// Encoding for the `cmp` of comparison `v`, in the operand width the
/// narrowing analysis settled.
fn cmp_reg_word(
    func: &super::super::ir::FunctionSsa,
    v: super::super::ir::ValueId,
    rn: Reg,
    rm: Reg,
) -> Insn {
    if narrow_cmp(func, v) {
        super::encode::enc_cmp_reg_w(rn, rm)
    } else {
        enc_cmp_reg(rn, rm)
    }
}

/// Whether this arithmetic lowering can zero the high half by writing Wd.
pub(crate) fn supports_word_output(inst: &Inst) -> bool {
    match *inst {
        // Right shifts may bring bits from the high half into the result.
        Inst::ShiftOp {
            shift: BinOp::Shl,
            amount: 1..=31,
            ..
        }
        | Inst::BinopI {
            op: BinOp::Shl,
            rhs_imm: 1..=31,
            ..
        }
        | Inst::Binop {
            op: BinOp::Add | BinOp::Sub | BinOp::Mul,
            ..
        } => true,
        // Keep shifted immediates and strength-reduced multiplies
        // on their existing paths. If a constant needs a register,
        // the final register operation can write a word too.
        Inst::BinopI {
            op: BinOp::Add | BinOp::Sub,
            rhs_imm,
            ..
        } => page_imm(rhs_imm).is_none() && page_imm(rhs_imm.wrapping_neg()).is_none(),
        Inst::BinopI {
            op: BinOp::Mul,
            rhs_imm,
            ..
        } => {
            binop_imm_materializes(BinOp::Mul, rhs_imm, true)
                && mul_imm_pair(Reg(0), Reg(0), rhs_imm, Reg(1)).is_none()
        }
        _ => false,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn emit_binop_imm(
    code: &mut CodeBuf,
    func: &FunctionSsa,
    op: BinOp,
    v: super::super::ir::ValueId,
    dst: Place,
    lhs: u32,
    rhs_imm: i64,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    // A branch-fused bit test is emitted at the branch as `tbz` / `tbnz`.
    if alloc.selection.a64_bit_test.contains_key(&v) {
        return Ok(());
    }
    // A one-bit mask the branch alone reads is the branch's `tbz` / `tbnz`;
    // one selects read sets the flags with `tst`.
    if op == BinOp::And
        && alloc
            .selection
            .branch_fused
            .get(v as usize)
            .copied()
            .unwrap_or(false)
    {
        if alloc
            .selection
            .mask_tests
            .get(v as usize)
            .copied()
            .unwrap_or(false)
        {
            use super::encode::{LogicalOp, enc_logical_imm};
            let Some(rn) = materialize_int(code, place_of(alloc, lhs), scratch.primary, frame)
            else {
                return fail("BinopI tst: lhs not int reg / spill");
            };
            let Some(w) = enc_logical_imm(LogicalOp::Ands, true, Reg(31), rn, rhs_imm as u64)
            else {
                return fail("BinopI tst: mask not a bitmask immediate");
            };
            emit(code, w);
        }
        return Ok(());
    }
    let Some(rd) = int_or_spill_scratch(dst, scratch) else {
        return fail("BinopI: dst not int reg / spill");
    };
    let lhs_place = place_of(alloc, lhs);
    // The allocator flagged this `BinopI(Shr, _, K)` as the upper half of
    // a sign-narrow pair whose Shl was DCE'd: one sign-extend of the Shl's
    // lhs.
    let sxtw_source = alloc
        .selection
        .sxtw_source
        .get(v as usize)
        .copied()
        .unwrap_or(super::super::ir::NO_VALUE);
    if sxtw_source != super::super::ir::NO_VALUE {
        let src_place = place_of(alloc, sxtw_source);
        let rn = match materialize_int(code, src_place, scratch.primary, frame) {
            Some(r) => r,
            None => return fail("BinopI sxtw: src not int reg / spill"),
        };
        let word = match rhs_imm {
            32 => super::encode::enc_sxtw(rd, rn),
            48 => super::encode::enc_sxth(rd, rn),
            56 => super::encode::enc_sxtb(rd, rn),
            _ => unreachable!(),
        };
        emit(code, word);
        store_spilled_int(code, frame, dst, rd);
        return Ok(());
    }
    if let Some(&(x, y)) = alloc.selection.bit_not.get(&v) {
        let Some(rn) = materialize_int(code, place_of(alloc, x), scratch.primary, frame) else {
            return fail("Binop bit-not: lhs not int reg / spill");
        };
        let Some(rm) = materialize_int(code, place_of(alloc, y), scratch.secondary, frame) else {
            return fail("Binop bit-not: rhs not int reg / spill");
        };
        let word = match op {
            BinOp::And => super::encode::enc_bic_reg(rd, rn, rm),
            BinOp::Or => super::encode::enc_orn_reg(rd, rn, rm),
            BinOp::Xor => super::encode::enc_eon_reg(rd, rn, rm),
            _ => return fail("Binop bit-not: unexpected op"),
        };
        emit(code, word);
        store_spilled_int(code, frame, dst, rd);
        return Ok(());
    }
    let rn = match materialize_int(code, lhs_place, scratch.primary, frame) {
        Some(r) => r,
        None => return fail("BinopI: lhs not int reg / spill"),
    };
    if matches!(op, BinOp::And | BinOp::Shl) {
        match alloc.arm_forms().and_then(|f| f.insert_step(v)) {
            Some(InsertStep::Shift(left)) => {
                emit(code, super::encode::enc_lsl32_imm(rd, rn, left));
                return Ok(());
            }
            Some(InsertStep::Skip) => return Ok(()),
            _ => {}
        }
    }
    if op == BinOp::And
        && rhs_imm == 0xffff_ffff
        && alloc.arm_forms().and_then(|forms| forms.word_mask(lhs)) == Some(v)
    {
        return Ok(());
    }
    if alloc
        .arm_forms()
        .and_then(|forms| forms.word_mask(v))
        .is_some()
    {
        let word = if op == BinOp::Shl {
            super::encode::enc_lsl32_imm(rd, rn, rhs_imm as u8)
        } else if op != BinOp::Mul && rhs_imm.unsigned_abs() < 4096 {
            let sub = (op == BinOp::Sub) ^ (rhs_imm < 0);
            super::encode::enc_addsub_imm_w(sub, rd, rn, rhs_imm.unsigned_abs() as u32)
        } else {
            let rm = scratch.secondary;
            load_imm64(code, rm, rhs_imm as u64);
            if op == BinOp::Mul {
                super::encode::enc_mul32(rd, rn, rm)
            } else {
                super::encode::enc_addsub_w(op == BinOp::Sub, rd, rn, rm)
            }
        };
        emit(code, word);
        return Ok(());
    }
    let narrow =
        || alloc.high_dead(v) || ((rhs_imm as u64) >> 32 == 0 && alloc.high_clear(func, lhs));
    if let Some(word) = binop_imm_peephole(op, rhs_imm, narrow, rd, rn) {
        emit(code, word);
        store_spilled_int(code, frame, dst, rd);
        return Ok(());
    }
    if op == BinOp::Mul
        && let Some([first, second]) = mul_imm_pair(rd, rn, rhs_imm, scratch.secondary)
    {
        emit(code, first);
        emit(code, second);
        store_spilled_int(code, frame, dst, rd);
        return Ok(());
    }
    // `cmp Xn, #imm12` covers 0..4095, `cmn Xn, #imm12` -4095..-1.
    let narrow_compare = narrow_cmp(func, v);
    let cmp_imm = cmp_imm_value(rhs_imm, narrow_compare);
    let imm_compare = cmp_imm12(cmp_imm)
        .map(|k| match narrow_compare {
            true => super::encode::enc_subs_imm_w(Reg::XZR, rn, k),
            false => enc_subs_imm(Reg::XZR, rn, k),
        })
        .or_else(|| {
            cmn_imm12(cmp_imm).map(|k| match narrow_compare {
                true => super::encode::enc_adds_imm_w(Reg::XZR, rn, k),
                false => super::encode::enc_adds_imm(Reg::XZR, rn, k),
            })
        });
    if compare_cond(op).is_some()
        && let Some(word) = imm_compare
    {
        emit(code, word);
        if alloc
            .selection
            .branch_fused
            .get(v as usize)
            .copied()
            .unwrap_or(false)
        {
            return Ok(());
        }
        let cond = compare_cond(op).unwrap();
        emit(code, enc_cset(rd, cond));
        store_spilled_int(code, frame, dst, rd);
        return Ok(());
    }
    load_imm64(code, scratch.secondary, rhs_imm as u64);
    let rm = scratch.secondary;
    if compare_cond(op).is_some() {
        emit(code, cmp_reg_word(func, v, rn, rm));
        // A fused branch consumes the flags; the value is dead.
        if alloc
            .selection
            .branch_fused
            .get(v as usize)
            .copied()
            .unwrap_or(false)
        {
            return Ok(());
        }
        let cond = compare_cond(op).unwrap();
        emit(code, enc_cset(rd, cond));
        store_spilled_int(code, frame, dst, rd);
        return Ok(());
    }
    if matches!(op, BinOp::Mod | BinOp::Modu) {
        // Mod / Modu need a third scratch; the walker does not emit them under
        // BinopI.
        return fail("BinopI: Mod / Modu take the register form");
    }
    let Some(word) = int_binop_word(op, rd, rn, rm) else {
        return fail("BinopI: op has no register encoding");
    };
    emit(code, word);
    store_spilled_int(code, frame, dst, rd);
    Ok(())
}

/// Two-instruction shift-add/sub forms for constant multiplication where
/// `binop_imm_peephole` had no one-instruction form; `tmp` must differ from `rn`.
fn mul_imm_pair(rd: Reg, rn: Reg, imm: i64, tmp: Reg) -> Option<[Insn; 2]> {
    use super::encode::{RegShift, SUB_REG, enc_add_reg_lsl, enc_lsl_imm, enc_rrr_shifted};
    if imm > 0 {
        let u = imm as u64;
        let m = u.trailing_zeros();
        let odd = u >> m;
        // `(2^k + 1) * 2^m`: e.g. 6, 10, 12, 18, 20, 24, 36, 40, 48.
        if m >= 1 && odd > 2 && (odd - 1).is_power_of_two() {
            let k = (odd - 1).trailing_zeros();
            return Some([enc_add_reg_lsl(rd, rn, rn, k), enc_lsl_imm(rd, rd, m as u8)]);
        }
        // `(2^k - 1) * 2^m`: e.g. 7, 14, 15, 28, 30, 31, 56, 60, 63, 120, 127, 255.
        if odd >= 7 && (odd + 1).is_power_of_two() {
            let k = (odd + 1).trailing_zeros();
            let sub = if m == 0 {
                enc_sub_reg(rd, tmp, rn)
            } else {
                enc_rrr_shifted(SUB_REG, rd, tmp, rn, RegShift::Lsl, m)
            };
            return Some([enc_lsl_imm(tmp, rn, (k + m) as u8), sub]);
        }
        // `(2^a + 1) * (2^b + 1)`: e.g. 25, 27, 45, 51, 81, 85, 99.
        if m == 0 {
            for a in 1u32..32 {
                let f = (1u64 << a) + 1;
                if f * f > u {
                    break;
                }
                if u.is_multiple_of(f) {
                    let q = u / f;
                    if q > 2 && (q - 1).is_power_of_two() {
                        let b = (q - 1).trailing_zeros();
                        return Some([
                            enc_add_reg_lsl(rd, rn, rn, a),
                            enc_add_reg_lsl(rd, rd, rd, b),
                        ]);
                    }
                }
            }
        }
        return None;
    }
    if imm < -1 {
        let a = imm.unsigned_abs();
        let m = a.trailing_zeros();
        let odd = a >> m;
        // `-(2^k + 1)`: e.g. -5, -9, -17, -33.
        if m == 0 && odd > 2 && (odd - 1).is_power_of_two() {
            let k = (odd - 1).trailing_zeros();
            return Some([enc_add_reg_lsl(rd, rn, rn, k), enc_neg(rd, rd)]);
        }
        // `(1 - 2^k) * 2^m`: e.g. -6, -12, -14, -24, -28, -30.
        if m >= 1 && odd >= 3 && (odd + 1).is_power_of_two() {
            let k = (odd + 1).trailing_zeros();
            return Some([
                enc_rrr_shifted(SUB_REG, rd, rn, rn, RegShift::Lsl, k),
                enc_lsl_imm(rd, rd, m as u8),
            ]);
        }
    }
    None
}
