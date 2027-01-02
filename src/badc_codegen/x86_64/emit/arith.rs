use super::super::simd::SMnem;
use super::*;

/// The scalar operation of an FP arithmetic [`BinOp`]; `None` for any
/// other op.
fn fp_arith_op(op: BinOp) -> Option<ScalarOp> {
    Some(match op {
        BinOp::Fadd => ScalarOp::ADD,
        BinOp::Fsub => ScalarOp::SUB,
        BinOp::Fmul | BinOp::FmulContractible => ScalarOp::MUL,
        BinOp::Fdiv => ScalarOp::DIV,
        _ => return None,
    })
}

/// How a `setcc` result combines with the parity flag for the NaN
/// semantics of C99 6.5.9 / 6.5.8: `ucomisd` sets ZF=PF=CF=1 on an
/// unordered compare, where a bare `setb` / `sete` / `setbe` / `setne`
/// would be wrong.
#[derive(Clone, Copy)]
enum FpCmpNanFix {
    /// CC already evaluates to 0 on an unordered compare (Cc::A
    /// and Cc::Ae both require CF=0, which NaN never satisfies).
    None,
    /// AND with `setnp` (PF=0) to clear the result when NaN.
    /// Used by `==` per C99 6.5.9p3.
    AndNotP,
    /// OR with `setp` (PF=1) so the result is 1 on NaN. Used by
    /// `!=` per C99 6.5.9p3.
    OrP,
}

/// Map an FP comparison [`BinOp`] to the x86_64 condition code the
/// matching `ucomisd` + `setcc` pair should use plus the NaN-fix
/// needed after the `setcc`. Returns `None` for any non-FP-compare
/// op.
fn fp_compare_cc(op: BinOp) -> Option<(Cc, FpCmpNanFix)> {
    Some(match crate::badc_codegen::ir::fp_relation(op) {
        BinOp::Feq => (Cc::E, FpCmpNanFix::AndNotP),
        BinOp::Fne => (Cc::Ne, FpCmpNanFix::OrP),
        // `Flt` / `Fle` compare the swapped operands (`fp_compare_swaps_operands`).
        BinOp::Flt | BinOp::Fgt => (Cc::A, FpCmpNanFix::None),
        BinOp::Fle | BinOp::Fge => (Cc::Ae, FpCmpNanFix::None),
        // Unordered sets ZF, so `Ne` is the ordered inequality.
        BinOp::Fone => (Cc::Ne, FpCmpNanFix::None),
        BinOp::Funo => (Cc::P, FpCmpNanFix::None),
        _ => return None,
    })
}

/// Operand size in bytes for comparison `v`: 4 when the narrowing
/// analysis proved the answer is decided by the low words
/// (`passes::narrow`), 8 otherwise.
fn cmp_width(func: &super::super::ir::FunctionSsa, v: super::super::ir::ValueId) -> u8 {
    if crate::badc_codegen::passes::narrow::is_cmp32(&func.cmp32, v) {
        4
    } else {
        8
    }
}

/// Map an integer comparison [`BinOp`] to its x86_64 condition code
/// (signed L / G / LE / GE, unsigned B / A / BE / AE per C99 6.5.8).
/// `None` for any non-comparison op.
pub(super) fn int_cmp_cc(op: BinOp) -> Option<Cc> {
    Some(match op {
        BinOp::Eq => Cc::E,
        BinOp::Ne => Cc::Ne,
        BinOp::Lt => Cc::L,
        BinOp::Gt => Cc::G,
        BinOp::Le => Cc::Le,
        BinOp::Ge => Cc::Ge,
        BinOp::Ult => Cc::B,
        BinOp::Ugt => Cc::A,
        BinOp::Ule => Cc::Be,
        BinOp::Uge => Cc::Ae,
        _ => return None,
    })
}

/// `Inst::Select`: `cmov` on the flags of the condition the allocator
/// fused into the select, read as a branch on it would be, or on `test
/// cond, cond`. A floating compare's `==` and `!=` add `cmovp`. A floating
/// select moves the bits through the site's scratch pair; `mov` and `movq`
/// keep the flags.
pub(super) fn emit_select(
    code: &mut CodeBuf,
    dst: Place,
    (v, cond, a, b, kind): (u32, u32, u32, u32, LoadKind),
    func: &super::super::ir::FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
) -> Emit {
    use super::encode::{emit_cmovcc_rr, emit_movq_r_xmm, emit_movq_xmm_r};
    use super::inst::{FusedBranch, fused_branch_cc};
    let fused = alloc
        .selection
        .branch_fused
        .get(cond as usize)
        .copied()
        .unwrap_or(false);
    if let Some(inc) = alloc.selection.carry_inc.get(&cond) {
        let Place::IntReg(r) = dst else {
            return fail("carry increment without register");
        };
        debug_assert_eq!(dst, place_of(alloc, inc.base));
        let (op, imm) = if inc.on_set {
            (Mnem::Adc, 0)
        } else {
            (Mnem::Sbb, -1)
        };
        emit_ri(
            code,
            op,
            if alloc.high_dead(v) { 4 } else { 8 },
            Reg(r),
            imm,
        );
        return Ok(());
    }
    let shape = if fused {
        let Some(shape) = fused_branch_cc(func, alloc, cond, false) else {
            return fail("Select: fused condition has no condition code");
        };
        shape
    } else {
        let Some(rc) = materialize_int(code, place_of(alloc, cond), S0, frame) else {
            return fail("Select: condition not int reg / spill");
        };
        let width = if super::super::passes::narrow::is_cmp32(&func.cmp32, v) {
            4
        } else {
            8
        };
        emit_rr(code, Mnem::Test, width, rc, rc);
        FusedBranch::Jcc(Cc::Ne)
    };
    // `a` when `cc` holds, or PF is set under `parity`; else `b`.
    let (cc, parity, a_first) = match shape {
        FusedBranch::Jcc(cc) => (cc, false, true),
        FusedBranch::JpOr(cc) => (cc, true, true),
        FusedBranch::JnpAnd(cc) => (cc.flip(), true, false),
    };
    if matches!(kind, LoadKind::F32 | LoadKind::F64) {
        let fp = frame.fp_scratch[0];
        let mut pair = [Reg(0); 2];
        for (k, (src, s)) in [(a, S0), (b, S1)].into_iter().enumerate() {
            let Some(x) = materialize_fp(code, place_of(alloc, src), Reg(fp), frame) else {
                return fail("Select: arm not fp reg / spill");
            };
            pair[k] = scratch(code, s);
            emit_movq_r_xmm(code, pair[k], x);
        }
        let (t, x) = if a_first {
            (pair[1], pair[0])
        } else {
            (pair[0], pair[1])
        };
        cmov_pick(code, cc, parity, t, x);
        let Some(xd) = fp_or_spill_dst(dst, frame) else {
            return fail("Select: dst not fp reg / spill");
        };
        emit_movq_xmm_r(code, xd, t);
        fp_spill_dst_to_slot(code, dst, xd, frame);
        return Ok(());
    }
    let Some(ra) = materialize_int(code, place_of(alloc, a), S0, frame) else {
        return fail("Select: arm not int reg / spill");
    };
    let Some(rb) = materialize_int(code, place_of(alloc, b), S1, frame) else {
        return fail("Select: arm not int reg / spill");
    };
    let Some(rd) = int_or_spill_dst(code, dst) else {
        return fail("Select: dst not int reg / spill");
    };
    let (x, y) = if a_first { (ra, rb) } else { (rb, ra) };
    if rd != x {
        if rd != y {
            emit_mov_rr(code, rd, y);
        }
        cmov_pick(code, cc, parity, rd, x);
    } else {
        // `rd` holds `x` and takes `y` when neither `cc` nor, under
        // `parity`, PF holds: a scratch copy of `y` takes `x` on PF first.
        let inv = cc.flip();
        let y = if parity {
            let t = if y == scratch_reg(code, S0) || y == scratch_reg(code, S1) {
                y
            } else {
                let t = if x == scratch_reg(code, S0) {
                    scratch(code, S1)
                } else {
                    scratch(code, S0)
                };
                emit_mov_rr(code, t, y);
                t
            };
            emit_cmovcc_rr(code, Cc::P, t, x);
            t
        } else {
            y
        };
        emit_cmovcc_rr(code, inv, rd, y);
    }
    spill_dst_to_slot(code, dst, rd, frame);
    Ok(())
}

/// `t = x` when `cc` holds, or when PF is set under `parity`.
fn cmov_pick(code: &mut CodeBuf, cc: Cc, parity: bool, t: Reg, x: Reg) {
    use super::encode::emit_cmovcc_rr;
    emit_cmovcc_rr(code, cc, t, x);
    if parity {
        emit_cmovcc_rr(code, Cc::P, t, x);
    }
}

/// After a flags-setting compare: `true` when a fused branch consumes
/// the flags directly and the boolean materialization is elided, else
/// `setcc` + `movzx` the result into `rd`.
fn finish_int_cmp(
    code: &mut CodeBuf,
    v: super::super::ir::ValueId,
    cc: Cc,
    rd: Reg,
    alloc: &Allocation,
) -> bool {
    if alloc
        .selection
        .branch_fused
        .get(v as usize)
        .copied()
        .unwrap_or(false)
    {
        return true;
    }
    emit_setcc_r8(code, cc, rd);
    emit_movzx_r_r8(code, rd, rd);
    false
}

/// `Inst::Extend { value, kind }` -- sign-extend the low bytes of a
/// GPR value to 64 bits via `MOVSX` / `MOVSXD`.
pub(super) fn emit_extend(
    code: &mut CodeBuf,
    dst: Place,
    v: super::super::ir::ValueId,
    value: u32,
    kind: LoadKind,
    alloc: &Allocation,
    frame: Frame,
) -> Emit {
    let src_place = place_of(alloc, value);
    let Some(rd) = int_or_spill_dst(code, dst) else {
        return fail("Extend: dst not int reg / spill");
    };
    let Some(rn) = materialize_int(code, src_place, rd, frame) else {
        return fail("Extend: value not int reg / spill");
    };
    match kind {
        // With bits 32..63 unread the source already is the result.
        LoadKind::I32 if alloc.high_dead(v) => emit_mov_rr(code, rd, rn),
        LoadKind::I8 | LoadKind::I16 | LoadKind::I32 => emit_sign_extend(code, rd, rn, kind),
        _ => return fail("Extend: unsupported kind"),
    }
    spill_dst_to_slot(code, dst, rd, frame);
    Ok(())
}

/// `rd <- rn`, sign-extended from the width of an `I8` / `I16` / `I32`
/// `kind` (`MOVSX` / `MOVSXD`); any other kind takes the whole register.
pub(super) fn emit_sign_extend(code: &mut CodeBuf, rd: Reg, rn: Reg, kind: LoadKind) {
    match kind {
        LoadKind::I8 => super::encode::emit_movsx_r_r8(code, rd, rn),
        LoadKind::I16 => super::encode::emit_movsx_r_r16(code, rd, rn),
        LoadKind::I32 => super::encode::emit_movsxd_r_r(code, rd, rn),
        _ => emit_mov_rr(code, rd, rn),
    }
}

/// `Inst::Copy { value, is_fp }` -- move `value` into this
/// instruction's own place. Bit-exact in both banks, so a
/// single-precision operand keeps its pattern.
pub(super) fn emit_copy(
    code: &mut CodeBuf,
    dst: Place,
    value: u32,
    is_fp: bool,
    alloc: &Allocation,
    frame: Frame,
) -> Emit {
    let src_place = place_of(alloc, value);
    if src_place == dst {
        return Ok(());
    }
    let w = alloc.width(value);
    // A register copied to a spill slot is stored from where it is.
    match (src_place, dst) {
        (Place::FpReg(r), Place::Spill(_)) if is_fp && w < VecWidth::V256 => {
            if alloc.is_wide(value) {
                mirror_v128_dst(code, dst, Reg(r), frame);
            } else {
                fp_spill_dst_to_slot(code, dst, Reg(r), frame);
            }
            return Ok(());
        }
        (Place::IntReg(r), Place::Spill(_)) if !is_fp => {
            spill_dst_to_slot(code, dst, Reg(r), frame);
            spill_wide_rest(code, w, dst, Reg(r), frame);
            return Ok(());
        }
        _ => {}
    }
    if is_fp && w >= VecWidth::V256 {
        let Some(dd) = fp_or_spill_dst(dst, frame) else {
            return fail("Copy: dst not fp reg / spill");
        };
        let Some(dn) = materialize_wide(code, w, src_place, dd, frame) else {
            return fail("Copy: value not fp reg / spill / int reg");
        };
        if dn.0 != dd.0 {
            emit_wide_mov(code, w, dd, dn);
        }
        mirror_wide_dst(code, w, dst, dd, frame);
        return Ok(());
    }
    if is_fp && alloc.is_wide(value) {
        let Some(dd) = fp_or_spill_dst(dst, frame) else {
            return fail("Copy: dst not fp reg / spill");
        };
        let Some(dn) = materialize_v128(code, src_place, dd, frame) else {
            return fail("Copy: value not fp reg / spill / int reg");
        };
        if dn.0 != dd.0 {
            emit_movapd_xmm_xmm(code, dd, dn);
        }
        mirror_v128_dst(code, dst, dd, frame);
        return Ok(());
    }
    if is_fp {
        let Some(dd) = fp_or_spill_dst(dst, frame) else {
            return fail("Copy: dst not fp reg / spill");
        };
        let Some(dn) = materialize_fp(code, src_place, dd, frame) else {
            return fail("Copy: value not fp reg / spill / int reg");
        };
        if dn.0 != dd.0 {
            emit_movapd_xmm_xmm(code, dd, dn);
        }
        fp_spill_dst_to_slot(code, dst, dd, frame);
    } else {
        let Some(rd) = int_or_spill_dst(code, dst) else {
            return fail("Copy: dst not int reg / spill");
        };
        let Some(rn) = materialize_int(code, src_place, rd, frame) else {
            return fail("Copy: value not int reg / spill");
        };
        if rd != rn {
            emit_mov_rr(code, rd, rn);
        }
        spill_dst_to_slot(code, dst, rd, frame);
        spill_wide_rest(code, w, dst, rd, frame);
    }
    Ok(())
}

/// `Inst::Neg { value }` -- `negq` / `negl` of `dst`, after moving the operand
/// into `dst` when it is not already there.
pub(super) fn emit_neg(
    code: &mut CodeBuf,
    dst: Place,
    v: super::super::ir::ValueId,
    value: u32,
    alloc: &Allocation,
    frame: Frame,
) -> Emit {
    let src_place = place_of(alloc, value);
    let Some(rd) = int_or_spill_dst(code, dst) else {
        return fail("Neg: dst not int reg / spill");
    };
    let Some(rn) = materialize_int(code, src_place, rd, frame) else {
        return fail("Neg: value not int reg / spill");
    };
    let w = if alloc.high_dead(v) { 4 } else { 8 };
    if rd != rn {
        if w == 4 {
            super::encode::emit_mov_r32_r32(code, rd, rn);
        } else {
            emit_mov_rr(code, rd, rn);
        }
    }
    emit_unary_r(code, Mnem::Neg, w, rd);
    spill_dst_to_slot(code, dst, rd, frame);
    Ok(())
}

/// `Inst::Bswap { value, width }` -- reverse the low `width` bytes,
/// zero-extended. 64-bit: `bswap r64`. 32-bit: `bswap r32` (reads the
/// low dword, zero-extends). 16-bit: `movzx` clears the upper bits the
/// rotate would keep, then `rol dst16, 8` swaps the two low bytes.
pub(super) fn emit_bswap(
    code: &mut CodeBuf,
    dst: Place,
    value: u32,
    width: u8,
    alloc: &Allocation,
    frame: Frame,
) -> Emit {
    let src_place = place_of(alloc, value);
    let Some(rd) = int_or_spill_dst(code, dst) else {
        return fail("Bswap: dst not int reg / spill");
    };
    let Some(rn) = materialize_int(code, src_place, rd, frame) else {
        return fail("Bswap: value not int reg / spill");
    };
    match width {
        2 => {
            super::encode::emit_movzx_r_r16(code, rd, rn);
            emit_shift_ri(code, Mnem::Rol, 2, rd, 8);
        }
        4 => {
            if rd != rn {
                super::encode::emit_mov_r32_r32(code, rd, rn);
            }
            super::encode::emit_bswap_r(code, rd, 4);
        }
        _ => {
            emit_mov_rr(code, rd, rn);
            super::encode::emit_bswap_r(code, rd, 8);
        }
    }
    spill_dst_to_slot(code, dst, rd, frame);
    Ok(())
}

/// `Inst::BitCount` over the low `width` bytes, the 32-bit forms for 4:
/// `popcnt`; `bsf`, then `cmovz` of the bit width where ZF marks a zero
/// operand, whose destination the SDM leaves undefined; `bsr`, `cmovz` of
/// `2 * bits - 1`, then `xor bits - 1`, which takes index `i` to
/// `bits - 1 - i`. `nonzero` states that the operand cannot be zero, which
/// leaves the guard's constant and `cmovz` dead.
pub(super) fn emit_bit_count(
    code: &mut CodeBuf,
    dst: Place,
    op: BitCountOp,
    value: u32,
    width: u8,
    nonzero: bool,
    alloc: &Allocation,
    frame: Frame,
) -> Emit {
    let src_place = place_of(alloc, value);
    let Some(rd) = int_or_spill_dst(code, dst) else {
        return fail("BitCount: dst not int reg / spill");
    };
    let Some(rn) = materialize_int(code, src_place, rd, frame) else {
        return fail("BitCount: value not int reg / spill");
    };
    let bits = i32::from(width) * 8;
    match op {
        BitCountOp::Popcount => emit_rr(code, Mnem::Popcnt, width, rd, rn),
        BitCountOp::Ctz => {
            let guard = (!nonzero).then(|| scratch(code, S1));
            if let Some(t) = guard {
                emit_mov_r_imm64(code, t, i64::from(bits));
            }
            emit_rr(code, Mnem::Bsf, width, rd, rn);
            if let Some(t) = guard {
                emit_rr(code, Mnem::Cmovz, 4, rd, t);
            }
        }
        BitCountOp::Clz => {
            let guard = (!nonzero).then(|| scratch(code, S1));
            if let Some(t) = guard {
                emit_mov_r_imm64(code, t, i64::from(2 * bits - 1));
            }
            emit_rr(code, Mnem::Bsr, width, rd, rn);
            if let Some(t) = guard {
                emit_rr(code, Mnem::Cmovz, 4, rd, t);
            }
            emit_ri(code, Mnem::Xor, 4, rd, bits - 1);
        }
        // x86-64 has no leading-sign-bit count: `clz((x ^ (x << 1)) | 1)`
        // over the same width. The `or` leaves the operand non-zero, so
        // `bsr` needs no zero guard.
        BitCountOp::Clrsb => {
            let t = scratch(code, S1);
            if width == 4 {
                super::encode::emit_mov_r32_r32(code, t, rn);
            } else {
                emit_mov_rr(code, t, rn);
            }
            emit_shift_ri(code, Mnem::Shl, width, t, 1);
            emit_rr(code, Mnem::Xor, width, t, rn);
            emit_ri(code, Mnem::Or, width, t, 1);
            emit_rr(code, Mnem::Bsr, width, rd, t);
            emit_ri(code, Mnem::Xor, 4, rd, bits - 1);
        }
    }
    spill_dst_to_slot(code, dst, rd, frame);
    Ok(())
}

/// `Inst::Fma`: `dst = (neg_product ? -(a*b) : a*b) + (neg_addend ? -c : c)`
/// with one rounding (C99 6.5p8 / FP_CONTRACT), on the FMA3 baseline.
pub(super) fn emit_fma(
    code: &mut CodeBuf,
    dst: Place,
    v: super::super::ir::ValueId,
    a: u32,
    b: u32,
    c: u32,
    (neg_product, neg_addend): (bool, bool),
    mem: Option<Mem>,
    func: &super::super::ir::FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
) -> Emit<Option<usize>> {
    let is_f32 = func.is_f32(v);
    // The form with the fewest moves: into `dd`, into an xmm for vvvv, out of a gpr for r/m.
    let dd = match dst {
        Place::FpReg(r) => Reg(r),
        Place::Spill(_) => Reg(frame.fp_scratch[1]),
        _ => return fail("Fma: dst not fp reg / spill"),
    };
    // A load the instruction reads as its memory operand
    // (`Allocation::fp_mem_operand`) is the r/m operand; its register holds
    // nothing.
    let folded = [a, b, c].iter().position(|x| alloc.fp_mem_operand(*x));
    let mut ops = [a, b, c].map(|x| place_of(alloc, x));
    if let Some(k) = folded {
        ops[k] = Place::None;
    }
    let in_dd = |k: &usize| ops[*k] == Place::FpReg(dd.0);
    let vvvv_cost = |k: usize| u32::from(!matches!(ops[k], Place::FpReg(_)));
    let rm_cost = |k: usize| u32::from(matches!(ops[k], Place::IntReg(_)));
    let plan = |acc: usize| {
        let (x, y) = match acc {
            2 => (0, 1),
            m if matches!(ops[1 - m], Place::FpReg(_)) => (1 - m, 2),
            m => (2, 1 - m),
        };
        let (vv, rm) = if vvvv_cost(y) + rm_cost(x) < vvvv_cost(x) + rm_cost(y) {
            (y, x)
        } else {
            (x, y)
        };
        let cost = u32::from(!in_dd(&acc)) + vvvv_cost(vv) + rm_cost(rm);
        (cost, [acc, vv, rm])
    };
    let pinned = (0..3).any(|k| in_dd(&k));
    let dies = |val: u32| alloc.last_use.get(val as usize).copied() == Some(v);
    let order = if dies(a) {
        [0, 1, 2]
    } else if dies(b) {
        [1, 0, 2]
    } else {
        [2, 0, 1]
    };
    let chosen = match folded {
        Some(m) => order
            .into_iter()
            .filter(|&k| k != m && (!pinned || in_dd(&k)))
            .map(|acc| {
                let vv = 3 - acc - m;
                (u32::from(!in_dd(&acc)) + vvvv_cost(vv), [acc, vv, m])
            })
            .min_by_key(|p| p.0),
        None => order
            .into_iter()
            .filter(|k| !pinned || in_dd(k))
            .map(plan)
            .min_by_key(|p| p.0),
    };
    let Some((_, [acc, vv, rm])) = chosen else {
        return fail("Fma: no operand order");
    };
    let Some(ra) = materialize_fp(code, ops[acc], dd, frame) else {
        return fail("Fma: accumulator not fp reg / spill / int reg");
    };
    if ra.0 != dd.0 {
        emit_movapd_xmm_xmm(code, dd, ra);
    }
    // 231 overwrites the addend; 132 carries it in vvvv, 213 in r/m.
    let form = if acc == 2 {
        2
    } else if vv == 2 {
        0
    } else {
        1
    };
    let (vvvv_place, rm_place) = (ops[vv], ops[rm]);
    let Some(rv) = materialize_fp(code, vvvv_place, Reg(frame.fp_scratch[0]), frame) else {
        return fail("Fma: vvvv operand not fp reg / spill / int reg");
    };
    let opcode = super::encode::fma_scalar(form, neg_product, neg_addend, is_f32);
    if folded.is_some() {
        let Some(mem) = mem else {
            return fail("Fma: folded load without its memory operand");
        };
        emit_vex_fma_mem(code, opcode, dd, rv, mem);
        let end = code.len();
        fp_spill_dst_to_slot(code, dst, dd, frame);
        return Ok(Some(end));
    }
    match rm_place {
        Place::FpReg(r) => emit_vex_fma(code, opcode, dd, rv, Reg(r)),
        Place::Spill(slot) => {
            let (base, off) = spill_slot_addr(frame, slot);
            match code.holding(base.0, off, SpillWidth::Scalar) {
                Some(r) => emit_vex_fma(code, opcode, dd, rv, Reg(r)),
                None => emit_vex_fma_mem(code, opcode, dd, rv, Mem::at(base, off)),
            }
        }
        // A spilled result forms in the second scratch, so an r/m operand
        // a general register holds goes through the result's own slot,
        // which no operand reads any more.
        Place::IntReg(r) => match dst {
            Place::Spill(slot) => {
                let (base, off) = spill_slot_addr(frame, slot);
                emit_mr(code, Mnem::Mov, 8, base, off, Reg(r));
                emit_vex_fma_mem(code, opcode, dd, rv, Mem::at(base, off));
            }
            _ => {
                let rm = Reg(frame.fp_scratch[1]);
                emit_movq_xmm_r(code, rm, Reg(r));
                emit_vex_fma(code, opcode, dd, rv, rm);
            }
        },
        Place::None => return fail("Fma: r/m operand has no place"),
    }
    fp_spill_dst_to_slot(code, dst, dd, frame);
    Ok(None)
}

/// `Inst::MulAdd`: `imul` then `add` / `sub`, since x86-64 has no integer
/// multiply-accumulate. The two-operand `imul` overwrites its destination,
/// which cannot be `rd` while `c` is still to arrive, so the product forms
/// in a multiplicand's own register when this instruction is its last
/// reader, else in scratch 1.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_mul_add(
    code: &mut CodeBuf,
    dst: Place,
    v: super::super::ir::ValueId,
    a: u32,
    b: u32,
    c: u32,
    neg_product: bool,
    alloc: &Allocation,
    frame: Frame,
) -> Emit {
    let Some(rd) = int_or_spill_dst(code, dst) else {
        return fail("MulAdd: dst not int reg / spill");
    };
    let (pa, pb, pc) = (place_of(alloc, a), place_of(alloc, b), place_of(alloc, c));
    let dies_here = |val: u32| alloc.last_use.get(val as usize).copied() == Some(v);
    // `c + a*b` with the addend elsewhere multiplies into the destination;
    // `c - a*b` needs the destination for the addend.
    let into_dst = !neg_product && pc != Place::IntReg(rd.0);
    let (rp, other) = if into_dst && pb == Place::IntReg(rd.0) {
        (rd, pa)
    } else if into_dst {
        let Some(ra) = materialize_int(code, pa, rd, frame) else {
            return fail("MulAdd: a not int reg / spill");
        };
        if ra.0 != rd.0 {
            emit_mov_rr(code, rd, ra);
        }
        (rd, pb)
    } else if let Some(pair) =
        [(a, pa, pb), (b, pb, pa)]
            .into_iter()
            .find_map(|(val, place, other)| match place {
                Place::IntReg(r) if dies_here(val) && r != rd.0 && pc != Place::IntReg(r) => {
                    Some((Reg(r), other))
                }
                _ => None,
            })
    {
        pair
    } else {
        let Some(ra) = materialize_int(code, pa, S1, frame) else {
            return fail("MulAdd: a not int reg / spill");
        };
        let t = scratch(code, S1);
        if ra != t {
            emit_mov_rr(code, t, ra);
        }
        (t, pb)
    };
    let w = if alloc.high_dead(v) { 4 } else { 8 };
    let Some(rm) = materialize_int(code, other, S0, frame) else {
        return fail("MulAdd: multiplicand not int reg / spill");
    };
    emit_rr(code, Mnem::Imul, w, rp, rm);
    // With the product in the destination the addend joins it there,
    // and a spilled addend reloads into the scratch that path left
    // free; otherwise the destination takes the addend first. Either
    // way the multiplicands are already consumed.
    let landing: Stage = if rp.0 == rd.0 { S1.into() } else { rd.into() };
    let Some(rc) = materialize_int(code, pc, landing, frame) else {
        return fail("MulAdd: c not int reg / spill");
    };
    if rp.0 == rd.0 {
        emit_rr(code, Mnem::Add, w, rd, rc);
    } else {
        if rc.0 != rd.0 {
            if w == 4 {
                super::encode::emit_mov_r32_r32(code, rd, rc);
            } else {
                emit_mov_rr(code, rd, rc);
            }
        }
        emit_rr(
            code,
            if neg_product { Mnem::Sub } else { Mnem::Add },
            w,
            rd,
            rp,
        );
    }
    spill_dst_to_slot(code, dst, rd, frame);
    Ok(())
}

/// `Inst::Fneg` (`clear` false) flips the IEEE 754 sign bit, `fabs` (C99
/// 7.12.7.2, `clear` true) clears it, of a double or of a single in the low
/// dword, by one `vxorpd` / `vandpd` with a 16-byte read-only mask. Returns
/// the mask's `(displacement offset, bits, width)` for the literal pool.
pub(super) fn emit_fp_sign(
    code: &mut CodeBuf,
    dst: Place,
    v: super::super::ir::ValueId,
    value: u32,
    clear: bool,
    func: &super::super::ir::FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
) -> Emit<LiteralUse> {
    let src_place = place_of(alloc, value);
    let Some(dd) = fp_or_spill_dst(dst, frame) else {
        return fail("fp sign: dst not fp reg / spill");
    };
    let Some(dn) = materialize_fp(code, src_place, dd, frame) else {
        return fail("fp sign: value not fp reg / spill / int reg");
    };
    let sign: u64 = if func.is_f32(v) { 1 << 31 } else { 1 << 63 };
    let (op, mask) = if clear {
        (SMnem::Vandpd, (sign << 1).wrapping_sub(1) & !sign)
    } else {
        (SMnem::Vxorpd, sign)
    };
    let field = super::encode::emit_vex_pd_logic_rip(code, op, dd, dn);
    fp_spill_dst_to_slot(code, dst, dd, frame);
    Ok(LiteralUse {
        site: field,
        bits: mask.into(),
        width: 16,
    })
}

/// A unary FP intrinsic that is one instruction: `sqrtsd` / `sqrtss`, or a
/// rounding.
pub(super) fn emit_fp_unary(
    code: &mut CodeBuf,
    dst: Place,
    v: super::super::ir::ValueId,
    value: u32,
    kind: super::super::op::Intrinsic,
    func: &super::super::ir::FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
) -> Emit {
    use super::super::op::Intrinsic as I;
    use super::encode::{emit_roundsd, emit_roundss, emit_sqrtsd, emit_sqrtss};
    let src_place = place_of(alloc, value);
    let Some(dd) = fp_or_spill_dst(dst, frame) else {
        return fail("fp_unary: dst not fp reg / spill");
    };
    let Some(dn) = materialize_fp(code, src_place, dd, frame) else {
        return fail("fp_unary: value not fp reg / spill / int reg");
    };
    let is_f32 = func.is_f32(v);
    match kind {
        // The SSE scalar forms merge into the destination's other lanes and
        // so read it; apart from the source, the VEX forms take those lanes
        // from the source instead, with no wait on the destination's writer.
        I::Sqrt | I::Sqrtf if dd != dn => {
            emit_vex_fp_arith(code, ScalarOp::SQRT, is_f32, dd, dn, dn)
        }
        I::Sqrt | I::Sqrtf => {
            if is_f32 {
                emit_sqrtss(code, dd, dn);
            } else {
                emit_sqrtsd(code, dd, dn);
            }
        }
        I::Floor | I::Floorf | I::Ceil | I::Ceilf | I::Trunc | I::Truncf => {
            // ROUNDSD/ROUNDSS rounding-mode immediate, with bit 3 set to
            // suppress the precision (inexact) exception: 0x09 floor
            // (toward -inf), 0x0A ceil (toward +inf), 0x0B trunc (toward
            // zero).
            let imm: u8 = match kind {
                I::Floor | I::Floorf => 0x09,
                I::Ceil | I::Ceilf => 0x0A,
                _ => 0x0B,
            };
            if dd != dn {
                super::encode::emit_vex_round(code, is_f32, dd, dn, dn, imm);
            } else if is_f32 {
                emit_roundss(code, dd, dn, imm);
            } else {
                emit_roundsd(code, dd, dn, imm);
            }
        }
        _ => return fail("fp_unary: not a unary FP intrinsic"),
    }
    fp_spill_dst_to_slot(code, dst, dd, frame);
    Ok(())
}

/// `Inst::FpCast { kind, value }` -- int <-> f64 conversion. For
/// `IntToFp`, `CVTSI2SD` widens a signed 64-bit GPR into an xmm.
/// For `FpToInt`, `CVTTSD2SI` rounds-to-zero an xmm into a 64-bit
/// signed int.
const TWO_63_BITS: i64 = 0x43E0_0000_0000_0000;

/// `rd` = `dn` in [0, 2^64) truncated: `cvttsd2si` is signed, so at or above
/// 2^63 subtract 2^63, truncate, and set bit 63. Clobbers `dn`, `k`, and `t`.
fn emit_fp_to_u64(code: &mut CodeBuf, rd: Reg, dn: Reg, k: Reg, t: Reg) {
    emit_mov_r_imm64(code, t, TWO_63_BITS);
    emit_movq_xmm_r(code, k, t);
    emit_ucomisd(code, dn, k);
    let to_big = jump_group(code, |c| emit_jcc_rel8(c, Cc::Ae, 0));
    emit_cvttsd2si(code, rd, dn);
    let to_done = jump_group(code, |c| emit_jmp_rel8(c, 0));
    let big = code.len();
    patch_jump(code, to_big, 1, big);
    emit_subsd(code, dn, k);
    emit_cvttsd2si(code, rd, dn);
    emit_mov_r_imm64(code, t, i64::MIN);
    emit_rr(code, Mnem::Or, 8, rd, t);
    let done = code.len();
    patch_jump(code, to_done, 1, done);
}

/// `rd` = `fp_to_int_sat(dn, true)`: `cvttsd2si` gives i64::MIN for a NaN and
/// out of range, so a value at or above 2^63 and a NaN are corrected.
fn emit_fp_to_i64_sat(code: &mut CodeBuf, rd: Reg, dn: Reg, k: Reg, t: Reg) {
    emit_cvttsd2si(code, rd, dn);
    emit_mov_r_imm64(code, t, TWO_63_BITS);
    emit_movq_xmm_r(code, k, t);
    emit_ucomisd(code, dn, k);
    emit_mov_r_imm64(code, t, i64::MAX);
    emit_cmovcc_rr(code, Cc::Ae, rd, t);
    emit_rr(code, Mnem::Xor, 4, t, t);
    emit_ucomisd(code, dn, dn);
    emit_cmovcc_rr(code, Cc::P, rd, t);
}

/// `rd` = `fp_to_int_sat(dn, false)`: 0 below 0 and for a NaN, u64::MAX at or
/// above 2^64.
fn emit_fp_to_u64_sat(code: &mut CodeBuf, rd: Reg, dn: Reg, k: Reg, t: Reg) {
    emit_xorpd(code, k, k);
    emit_ucomisd(code, dn, k);
    // rel32: the padded jump groups inside can exceed a rel8's reach.
    let to_zero = jump_group(code, |c| emit_jcc_rel32(c, Cc::B, 0));
    emit_mov_r_imm64(code, t, 0x43F0_0000_0000_0000);
    emit_movq_xmm_r(code, k, t);
    emit_ucomisd(code, dn, k);
    let to_max = jump_group(code, |c| emit_jcc_rel32(c, Cc::Ae, 0));
    emit_fp_to_u64(code, rd, dn, k, t);
    let to_done = jump_group(code, |c| emit_jmp_rel8(c, 0));
    let zero = code.len();
    patch_jump(code, to_zero, 4, zero);
    emit_rr(code, Mnem::Xor, 4, rd, rd);
    let to_done2 = jump_group(code, |c| emit_jmp_rel8(c, 0));
    let max = code.len();
    patch_jump(code, to_max, 4, max);
    emit_mov_r_imm64(code, rd, -1);
    let done = code.len();
    patch_jump(code, to_done, 1, done);
    patch_jump(code, to_done2, 1, done);
}

pub(super) fn emit_fp_cast(
    code: &mut CodeBuf,
    dst: Place,
    v: super::super::ir::ValueId,
    kind: FpCastKind,
    value: u32,
    func: &super::super::ir::FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
) -> Emit {
    let src_place = place_of(alloc, value);
    match kind {
        FpCastKind::IntToFp => {
            let Some(rn) = materialize_int(code, src_place, S0, frame) else {
                return fail("FpCast IntToFp: value not int reg / spill");
            };
            let Some(dd) = fp_or_spill_dst(dst, frame) else {
                return fail("FpCast IntToFp: dst not fp reg / spill");
            };
            // Break the false dependency `cvtsi2*` carries on the
            // destination's prior contents (it merges into the low
            // element, leaving a read-after-write chain otherwise).
            emit_xorps(code, dd, dd);
            // C99 6.3.1.4: a `float` result converts directly to single
            // precision (one rounding) rather than to double + narrow.
            if func.is_f32(v) {
                emit_cvtsi2ss(code, dd, rn);
            } else {
                emit_cvtsi2sd(code, dd, rn);
            }
            fp_spill_dst_to_slot(code, dst, dd, frame);
            Ok(())
        }
        FpCastKind::UIntToFp => {
            // Unsigned 64-bit to double (SSE2 has no unsigned convert): a clear bit
            // 63 makes the signed convert exact; otherwise halve with the discarded
            // low bit as the sticky bit, convert, and double.
            let Some(src) = materialize_int(code, src_place, S0, frame) else {
                return fail("FpCast UIntToFp: value not int reg / spill");
            };
            let Some(dd) = fp_or_spill_dst(dst, frame) else {
                return fail("FpCast UIntToFp: dst not fp reg / spill");
            };
            // Modifiable scratch copies so a live source register is not
            // clobbered by the shift/and below.
            let rn = scratch(code, S0);
            let t = scratch(code, S1);
            // C99 6.3.1.4: a `float` result converts in single precision.
            let res_f32 = func.is_f32(v);
            // Break the false dependency the converts carry on `dd`;
            // covers both branch targets since it precedes the test.
            emit_xorps(code, dd, dd);
            emit_mov_rr(code, rn, src);
            let to_big = jump_group(code, |c| {
                emit_rr(c, Mnem::Test, 8, rn, rn);
                emit_jcc_rel8(c, Cc::S, 0);
            });
            if res_f32 {
                emit_cvtsi2ss(code, dd, rn);
            } else {
                emit_cvtsi2sd(code, dd, rn);
            }
            let to_done = jump_group(code, |c| emit_jmp_rel8(c, 0));
            let big = code.len();
            patch_jump(code, to_big, 1, big);
            emit_mov_rr(code, t, rn);
            emit_shift_ri(code, Mnem::Shr, 8, t, 1);
            emit_ri(code, Mnem::And, 8, rn, 1);
            emit_rr(code, Mnem::Or, 8, t, rn);
            if res_f32 {
                emit_cvtsi2ss(code, dd, t);
                emit_addss(code, dd, dd);
            } else {
                emit_cvtsi2sd(code, dd, t);
                emit_addsd(code, dd, dd);
            }
            let done = code.len();
            patch_jump(code, to_done, 1, done);
            fp_spill_dst_to_slot(code, dst, dd, frame);
            Ok(())
        }
        FpCastKind::FpToInt => {
            let Some(dn) = materialize_fp(code, src_place, Reg(frame.fp_scratch[0]), frame) else {
                return fail("FpCast FpToInt: value not fp reg / spill / int reg");
            };
            let Some(rd) = int_or_spill_dst(code, dst) else {
                return fail("FpCast FpToInt: dst not int reg / spill");
            };
            // C99 6.3.1.4: a `float` source truncates directly to the
            // integer (`cvttss2si` reads the single in the low dword)
            // rather than widening to double first.
            if func.is_f32(value) {
                emit_cvttss2si(code, rd, dn);
            } else {
                emit_cvttsd2si(code, rd, dn);
            }
            spill_dst_to_slot(code, dst, rd, frame);
            Ok(())
        }
        FpCastKind::UFpToInt => {
            let Some(src_xmm) = materialize_fp(code, src_place, Reg(frame.fp_scratch[0]), frame)
            else {
                return fail("FpCast UFpToInt: value not fp reg / spill / int reg");
            };
            let Some(rd) = int_or_spill_dst(code, dst) else {
                return fail("FpCast UFpToInt: dst not int reg / spill");
            };
            // A copy, as the conversion modifies its operand.
            let dn = Reg(frame.fp_scratch[0]);
            emit_movapd_xmm_xmm(code, dn, src_xmm);
            let t = scratch(code, S1);
            emit_fp_to_u64(code, rd, dn, Reg(frame.fp_scratch[1]), t);
            spill_dst_to_slot(code, dst, rd, frame);
            Ok(())
        }
        FpCastKind::FpToIntSat | FpCastKind::UFpToIntSat => {
            let Some(src) = materialize_fp(code, src_place, Reg(frame.fp_scratch[0]), frame) else {
                return fail("FpCast FpToIntSat: value not fp reg / spill / int reg");
            };
            let Some(rd) = int_or_spill_dst(code, dst) else {
                return fail("FpCast FpToIntSat: dst not int reg / spill");
            };
            // The unsigned conversion modifies its operand.
            let dn = Reg(frame.fp_scratch[0]);
            let x = if func.is_f32(value) {
                emit_cvtss2sd(code, dn, src);
                dn
            } else if kind == FpCastKind::FpToIntSat {
                src
            } else {
                if src != dn {
                    emit_movapd_xmm_xmm(code, dn, src);
                }
                dn
            };
            let (k, t) = (Reg(frame.fp_scratch[1]), scratch(code, S1));
            if kind == FpCastKind::FpToIntSat {
                emit_fp_to_i64_sat(code, rd, x, k, t);
            } else {
                emit_fp_to_u64_sat(code, rd, x, k, t);
            }
            spill_dst_to_slot(code, dst, rd, frame);
            Ok(())
        }
        // C99 6.3.1.5: widen single to double (`cvtss2sd`) or narrow
        // double to single (`cvtsd2ss`). The single value lives in the
        // low dword of the xmm; `cvtss2sd` reads it, `cvtsd2ss` writes
        // it, so both are register-to-register with no separate move.
        FpCastKind::F32ToF64 => {
            let Some(dn) = materialize_fp(code, src_place, Reg(frame.fp_scratch[0]), frame) else {
                return fail("FpCast F32ToF64: value not fp reg / spill / int reg");
            };
            let Some(dd) = fp_or_spill_dst(dst, frame) else {
                return fail("FpCast F32ToF64: dst not fp reg / spill");
            };
            if dd != dn {
                emit_vex_fp_arith(code, ScalarOp::CVT, true, dd, dn, dn);
            } else {
                emit_cvtss2sd(code, dd, dn);
            }
            fp_spill_dst_to_slot(code, dst, dd, frame);
            Ok(())
        }
        FpCastKind::FpBits => {
            let Some(dn) = materialize_fp(code, src_place, Reg(frame.fp_scratch[0]), frame) else {
                return fail("FpCast FpBits: value not fp reg / spill / int reg");
            };
            let Some(rd) = int_or_spill_dst(code, dst) else {
                return fail("FpCast FpBits: dst not int reg / spill");
            };
            emit_movq_r_xmm(code, rd, dn);
            spill_dst_to_slot(code, dst, rd, frame);
            Ok(())
        }
        FpCastKind::BitsFp => {
            let Some(rn) = materialize_int(code, src_place, S0, frame) else {
                return fail("FpCast BitsFp: value not int reg / spill");
            };
            let Some(dd) = fp_or_spill_dst(dst, frame) else {
                return fail("FpCast BitsFp: dst not fp reg / spill");
            };
            emit_movq_xmm_r(code, dd, rn);
            fp_spill_dst_to_slot(code, dst, dd, frame);
            Ok(())
        }
        FpCastKind::F64ToF32 => {
            let Some(dn) = materialize_fp(code, src_place, Reg(frame.fp_scratch[0]), frame) else {
                return fail("FpCast F64ToF32: value not fp reg / spill / int reg");
            };
            let Some(dd) = fp_or_spill_dst(dst, frame) else {
                return fail("FpCast F64ToF32: dst not fp reg / spill");
            };
            if dd != dn {
                emit_vex_fp_arith(code, ScalarOp::CVT, false, dd, dn, dn);
            } else {
                emit_cvtsd2ss(code, dd, dn);
            }
            fp_spill_dst_to_slot(code, dst, dd, frame);
            Ok(())
        }
    }
}

/// The two-operand ALU mnemonic of `op`; `None` for a compare, a shift or
/// an rdx:rax op.
fn alu_mnem(op: BinOp) -> Option<Mnem> {
    Some(match op {
        BinOp::Add => Mnem::Add,
        BinOp::Sub => Mnem::Sub,
        BinOp::Mul => Mnem::Imul,
        BinOp::And => Mnem::And,
        BinOp::Or => Mnem::Or,
        BinOp::Xor => Mnem::Xor,
        _ => return None,
    })
}

fn shift_mnem(op: BinOp) -> Mnem {
    match op {
        BinOp::Shl => Mnem::Shl,
        BinOp::Shr => Mnem::Sar,
        BinOp::Shru => Mnem::Shr,
        BinOp::Ror | BinOp::Ror32 => Mnem::Ror,
        _ => unreachable!("shift_mnem: non-shift op {op:?}"),
    }
}

/// The operand size of a shift or rotate: 4 for the 32-bit rotate.
fn shift_size(op: BinOp) -> u8 {
    if op == BinOp::Ror32 { 4 } else { 8 }
}

/// Stage the lhs into the destination of a two-operand op.
fn stage_lhs(code: &mut CodeBuf, rd: Reg, rn: Reg) {
    if rd.0 != rn.0 {
        emit_mov_rr(code, rd, rn);
    }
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
) -> Emit {
    let lhs_place = place_of(alloc, lhs);
    let rhs_place = place_of(alloc, rhs);
    if let Some(opcode) = fp_arith_op(op) {
        return emit_fp_binop(
            code,
            opcode,
            func.is_f32(v),
            dst,
            lhs_place,
            rhs_place,
            frame,
        );
    }
    if let Some((cc, nan_fix)) = fp_compare_cc(op) {
        return emit_fp_compare(code, op, v, dst, lhs, rhs, cc, nan_fix, func, alloc, frame)
            .map(|_| ());
    }
    let Some(rd) = int_or_spill_dst(code, dst) else {
        return fail("Binop: dst not int reg / spill");
    };
    if let Some(&(other, inv)) = alloc.selection.bit_not.get(&v) {
        let Place::IntReg(ri) = place_of(alloc, inv) else {
            return fail("Binop andn: inv not int reg");
        };
        let w64 = !alloc.high_dead(v);
        match place_of(alloc, other) {
            Place::IntReg(ro) => super::encode::emit_andn(code, w64, rd, Reg(ri), Reg(ro)),
            Place::Spill(slot) => {
                let (base, off) = spill_slot_addr(frame, slot);
                match code.holding(base.0, off, SpillWidth::Int) {
                    Some(ro) => super::encode::emit_andn(code, w64, rd, Reg(ri), Reg(ro)),
                    None => {
                        super::encode::emit_andn_mem(code, w64, rd, Reg(ri), Mem::at(base, off));
                    }
                }
            }
            _ => return fail("Binop andn: other not int reg / spill"),
        }
        spill_dst_to_slot(code, dst, rd, frame);
        return Ok(());
    }
    // The walker's sign-narrow pair `Binop(Shl, X, Imm(K)); Binop(Shr, _,
    // Imm(K))`: the allocator marked this Shr and stashed K (32 / 48 / 56),
    // so one movsxd / movsx replaces the two shifts.
    let sxtw_source = alloc
        .selection
        .sxtw_source
        .get(v as usize)
        .copied()
        .unwrap_or(super::super::ir::NO_VALUE);
    if sxtw_source != super::super::ir::NO_VALUE {
        let src_place = place_of(alloc, sxtw_source);
        let Some(src_reg) = int_operand_into_rd(code, src_place, rd, frame) else {
            return fail("Binop sxtw: src not int reg / spill");
        };
        let k = alloc.selection.sxtw_k.get(v as usize).copied().unwrap_or(0);
        match k {
            32 => super::encode::emit_movsxd_r_r(code, rd, src_reg),
            48 => super::encode::emit_movsx_r_r16(code, rd, src_reg),
            56 => super::encode::emit_movsx_r_r8(code, rd, src_reg),
            _ => return fail("Binop sxtw: unexpected K"),
        }
        spill_dst_to_slot(code, dst, rd, frame);
        return Ok(());
    }
    if let Place::Spill(rhs_slot) = rhs_place
        && let Some(done) = emit_binop_spilled_rhs(
            code, op, v, dst, rd, lhs_place, rhs_slot, func, alloc, frame,
        )
    {
        return done;
    }
    emit_int_binop(
        code, op, v, dst, rd, lhs_place, rhs_place, func, alloc, frame,
    )
}

/// Scalar FP arithmetic in xmm: the VEX row, or in place the SSE row where no longer.
fn emit_fp_binop(
    code: &mut CodeBuf,
    opcode: ScalarOp,
    is_f32: bool,
    dst: Place,
    lhs_place: Place,
    rhs_place: Place,
    frame: Frame,
) -> Emit {
    let Some(dd) = fp_or_spill_dst(dst, frame) else {
        return fail("Fbinop: dst not fp reg / spill");
    };
    if lhs_place == Place::FpReg(dd.0) && !matches!(rhs_place, Place::Spill(_)) {
        let Some(dm) = materialize_fp(code, rhs_place, Reg(frame.fp_scratch[1]), frame) else {
            return fail("Fbinop: rhs not fp reg / spill / int reg");
        };
        if dd.high() && !dm.high() {
            emit_vex_fp_arith(code, opcode, is_f32, dd, dd, dm);
        } else {
            emit_sse_fp_arith(code, opcode, is_f32, dd, dm);
        }
        fp_spill_dst_to_slot(code, dst, dd, frame);
        return Ok(());
    }
    let Some(ra) = materialize_fp(code, lhs_place, Reg(frame.fp_scratch[0]), frame) else {
        return fail("Fbinop: lhs not fp reg / spill / int reg");
    };
    match rhs_place {
        Place::FpReg(r) => emit_vex_fp_arith(code, opcode, is_f32, dd, ra, Reg(r)),
        Place::Spill(slot) => {
            let (base, off) = spill_slot_addr(frame, slot);
            match code.holding(base.0, off, SpillWidth::Scalar) {
                Some(r) => emit_vex_fp_arith(code, opcode, is_f32, dd, ra, Reg(r)),
                None => emit_vex_fp_arith_mem(code, opcode, is_f32, dd, ra, Mem::at(base, off)),
            }
        }
        Place::IntReg(r) => {
            let rb = Reg(frame.fp_scratch[1]);
            emit_movq_xmm_r(code, rb, Reg(r));
            emit_vex_fp_arith(code, opcode, is_f32, dd, ra, rb);
        }
        Place::None => return fail("Fbinop: rhs has no place"),
    }
    fp_spill_dst_to_slot(code, dst, dd, frame);
    Ok(())
}

/// [`emit_fp_binop`] with the second operand in memory
/// (`Allocation::fp_mem_operand`). Returns the end of the instruction that
/// reads it.
pub(super) fn emit_fp_binop_mem(
    code: &mut CodeBuf,
    op: BinOp,
    is_f32: bool,
    dst: Place,
    lhs_place: Place,
    mem: Mem,
    frame: Frame,
) -> Emit<usize> {
    let Some(opcode) = fp_arith_op(op) else {
        return fail("Fbinop: memory operand of a non-arithmetic op");
    };
    let Some(dd) = fp_or_spill_dst(dst, frame) else {
        return fail("Fbinop: dst not fp reg / spill");
    };
    let Some(ra) = materialize_fp(code, lhs_place, Reg(frame.fp_scratch[0]), frame) else {
        return fail("Fbinop: lhs not fp reg / spill / int reg");
    };
    emit_vex_fp_arith_mem(code, opcode, is_f32, dd, ra, mem);
    let end = code.len();
    fp_spill_dst_to_slot(code, dst, dd, frame);
    Ok(end)
}

/// A floating comparison `op` whose constant operand the allocator folds;
/// the end of that literal's displacement.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_fp_compare_folded(
    code: &mut CodeBuf,
    op: BinOp,
    v: super::super::ir::ValueId,
    dst: Place,
    lhs: u32,
    rhs: u32,
    func: &super::super::ir::FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
) -> Emit<Option<usize>> {
    let Some((cc, nan_fix)) = fp_compare_cc(op) else {
        return fail("Fcmp: no condition for the operator");
    };
    emit_fp_compare(code, op, v, dst, lhs, rhs, cc, nan_fix, func, alloc, frame)
}

/// FP comparison: `ucomisd` / `ucomiss` sets ZF / CF / PF, PF=1 signaling
/// an unordered (NaN) compare. C99 6.5.9p3 requires `==` to yield 0 on NaN
/// and `!=` to yield 1, so the cc-only `setcc` takes an explicit
/// AND-with-`setnp` / OR-with-`setp` fixup. A fused branch reads the flags
/// instead. A constant the allocator folds (`fp_mem_operand`) is the
/// compare's memory operand; the displacement's end is returned for it.
#[allow(clippy::too_many_arguments)]
fn emit_fp_compare(
    code: &mut CodeBuf,
    op: BinOp,
    v: super::super::ir::ValueId,
    dst: Place,
    lhs: u32,
    rhs: u32,
    cc: Cc,
    nan_fix: FpCmpNanFix,
    func: &super::super::ir::FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
) -> Emit<Option<usize>> {
    let (first, second) = if fp_compare_swaps_operands(op) {
        (rhs, lhs)
    } else {
        (lhs, rhs)
    };
    let Some(dn) = materialize_fp(
        code,
        place_of(alloc, first),
        Reg(frame.fp_scratch[0]),
        frame,
    ) else {
        return fail("Fcmp: first operand not fp reg / spill / int reg");
    };
    let fused = alloc
        .selection
        .branch_fused
        .get(v as usize)
        .copied()
        .unwrap_or(false);
    // The compare width follows the operands' precision (C99 6.3.1.8); a
    // relational operator signals on any NaN: `comisd` (C99 F.3).
    let f32 = func.is_f32(lhs) || func.is_f32(rhs);
    let signals = crate::badc_codegen::ir::fp_compare_signals(op);
    let mut literal = None;
    if alloc.fp_mem_operand(second) {
        super::encode::emit_comis_rip(code, !f32, signals, dn);
        literal = Some(code.len());
    } else {
        let Some(dm) = materialize_fp(
            code,
            place_of(alloc, second),
            Reg(frame.fp_scratch[1]),
            frame,
        ) else {
            return fail("Fcmp: second operand not fp reg / spill / int reg");
        };
        match (f32, signals) {
            (true, false) => emit_ucomiss(code, dn, dm),
            (false, false) => emit_ucomisd(code, dn, dm),
            (true, true) => super::encode::emit_comiss(code, dn, dm),
            (false, true) => super::encode::emit_comisd(code, dn, dm),
        }
    }
    if fused {
        return Ok(literal);
    }
    let Some(rd) = int_or_spill_dst(code, dst) else {
        return fail("Fcmp: dst not int reg / spill");
    };
    emit_setcc_r8(code, cc, rd);
    emit_movzx_r_r8(code, rd, rd);
    match nan_fix {
        FpCmpNanFix::None => {}
        FpCmpNanFix::AndNotP | FpCmpNanFix::OrP => {
            // Both operands are in xmm, so one scratch is disjoint from `rd`.
            let t = if rd == scratch_reg(code, S0) {
                scratch(code, S1)
            } else {
                scratch(code, S0)
            };
            let and_not_p = matches!(nan_fix, FpCmpNanFix::AndNotP);
            let fix_cc = if and_not_p { Cc::Np } else { Cc::P };
            emit_setcc_r8(code, fix_cc, t);
            emit_movzx_r_r8(code, t, t);
            let mnem = if and_not_p { Mnem::And } else { Mnem::Or };
            emit_rr(code, mnem, 8, rd, t);
        }
    }
    spill_dst_to_slot(code, dst, rd, frame);
    Ok(literal)
}

/// A spilled second operand of an arithmetic or compare op is read in
/// place through the op's memory-source form, so it needs no scratch
/// register (a scratch could hold a live lhs under high pressure). Shifts
/// are excluded: x86 reads the shift count from cl. `None` when the op
/// takes the register path.
///
/// The operand comes from a register instead when [`CodeBuf::holding`]
/// names the one the slot was stored from: it does so only while nothing
/// follows the store and no branch lands after it. Between that answer and
/// the read only the lhs read is emitted, which writes `rd` alone, so a
/// register other than `rd` still holds the value.
#[allow(clippy::too_many_arguments)]
fn emit_binop_spilled_rhs(
    code: &mut CodeBuf,
    op: BinOp,
    v: super::super::ir::ValueId,
    dst: Place,
    rd: Reg,
    lhs_place: Place,
    rhs_slot: u32,
    func: &super::super::ir::FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
) -> Option<Emit> {
    let (rhs_base, rhs_off) = spill_slot_addr(frame, rhs_slot);
    let cmp_cc = int_cmp_cc(op);
    let arith = matches!(
        op,
        BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::And | BinOp::Or | BinOp::Xor
    );
    if !arith && cmp_cc.is_none() {
        return None;
    }
    let held = code
        .holding(rhs_base.0, rhs_off, SpillWidth::Int)
        .filter(|&r| r != rd.0);
    let Some(rn) = int_operand_into_rd(code, lhs_place, rd, frame) else {
        return Some(fail("Binop: lhs not int reg / spill"));
    };
    if let Some(cc) = cmp_cc {
        let w = cmp_width(func, v);
        match held {
            Some(r) => emit_rr(code, Mnem::Cmp, w, rn, Reg(r)),
            None => emit_rm(code, Mnem::Cmp, w, rn, rhs_base, rhs_off),
        }
        if finish_int_cmp(code, v, cc, rd, alloc) {
            return Some(Ok(()));
        }
    } else {
        let w = if alloc.high_dead(v) { 4 } else { 8 };
        if rd.0 != rn.0 {
            if w == 4 {
                super::encode::emit_mov_r32_r32(code, rd, rn);
            } else {
                emit_mov_rr(code, rd, rn);
            }
        }
        let mnem = match op {
            BinOp::Add => Mnem::Add,
            BinOp::Sub => Mnem::Sub,
            BinOp::Mul => Mnem::Imul,
            BinOp::And => Mnem::And,
            BinOp::Or => Mnem::Or,
            BinOp::Xor => Mnem::Xor,
            _ => unreachable!(),
        };
        match held {
            Some(r) => emit_rr(code, mnem, w, rd, Reg(r)),
            None if op == BinOp::Mul => emit_imul_r_mem(code, w, rd, rhs_base, rhs_off),
            None => emit_rm(code, mnem, w, rd, rhs_base, rhs_off),
        }
    }
    spill_dst_to_slot(code, dst, rd, frame);
    Some(Ok(()))
}

/// Integer `Binop` with one operand folded from memory (`Allocation::int_mem_operand`).
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_int_binop_mem(
    out: &mut Out,
    op: BinOp,
    v: super::super::ir::ValueId,
    dst: Place,
    lhs: u32,
    rhs: u32,
    fcx: &FnCtx,
) -> Emit {
    let FnCtx {
        func, alloc, frame, ..
    } = *fcx;
    if let Some(&(other, inv)) = alloc.selection.bit_not.get(&v)
        && alloc.int_mem_operand(other)
    {
        let Place::IntReg(ri) = place_of(alloc, inv) else {
            return fail("Binop mem andn: inv not int reg");
        };
        let Some((mem, _)) = super::inst::folded_int_operand(out.cx.code, other, fcx, S0, S1)
        else {
            return fail("Binop mem andn: folded load address invalid");
        };
        let Some(rd) = int_or_spill_dst(out.cx.code, dst) else {
            return fail("Binop mem andn: dst not int reg / spill");
        };
        let w64 = !alloc.high_dead(v);
        let field = if matches!(mem, Mem::Index { .. }) {
            let tmp = scratch(out.cx.code, S0);
            let f = super::encode::emit_rm_mem(
                out.cx.code,
                Mnem::Mov,
                if w64 { 8 } else { 4 },
                tmp,
                mem,
            );
            super::encode::emit_andn(out.cx.code, w64, rd, Reg(ri), tmp);
            f
        } else {
            super::encode::emit_andn_mem(out.cx.code, w64, rd, Reg(ri), mem)
        };
        super::inst::record_folded_pc_rel(out, field, other, fcx);
        spill_dst_to_slot(out.cx.code, dst, rd, frame);
        return Ok(());
    }
    let mem_is_lhs = alloc.int_mem_operand(lhs);
    let (folded, held) = if mem_is_lhs { (lhs, rhs) } else { (rhs, lhs) };
    let held_place = place_of(alloc, held);
    if let Some(cc) = int_cmp_cc(op) {
        let (held_r, mem) = match held_place {
            Place::IntReg(r) => {
                let Some((mem, _)) =
                    super::inst::folded_int_operand(out.cx.code, folded, fcx, S0, S1)
                else {
                    return fail("Binop mem cmp: folded load address invalid");
                };
                (Reg(r), mem)
            }
            Place::Spill(_) => {
                let Some(hr) = materialize_int(out.cx.code, held_place, S0, frame) else {
                    return fail("Binop mem cmp: held operand not int reg / spill");
                };
                let Some((mem, _)) =
                    super::inst::folded_int_operand(out.cx.code, folded, fcx, S1, S1)
                else {
                    return fail("Binop mem cmp: folded load address invalid");
                };
                (hr, mem)
            }
            _ => return fail("Binop mem cmp: held operand not int reg / spill"),
        };
        let w = cmp_width(func, v);
        let field = if mem_is_lhs {
            super::encode::emit_mr_mem(out.cx.code, Mnem::Cmp, w, mem, held_r)
        } else {
            super::encode::emit_rm_mem(out.cx.code, Mnem::Cmp, w, held_r, mem)
        };
        super::inst::record_folded_pc_rel(out, field, folded, fcx);
        if alloc
            .selection
            .branch_fused
            .get(v as usize)
            .copied()
            .unwrap_or(false)
        {
            return Ok(());
        }
        let Some(rd) = int_or_spill_dst(out.cx.code, dst) else {
            return fail("Binop mem cmp: dst not int reg / spill");
        };
        emit_setcc_r8(out.cx.code, cc, rd);
        emit_movzx_r_r8(out.cx.code, rd, rd);
        spill_dst_to_slot(out.cx.code, dst, rd, frame);
        return Ok(());
    }
    let Some(mnem) = alu_mnem(op) else {
        return fail("Binop mem: unsupported op");
    };
    let w = if alloc.high_dead(v) { 4 } else { 8 };
    let stage_into = |code: &mut CodeBuf, dst_r: Reg| -> Emit {
        let Some(rn) = int_operand_into_rd(code, held_place, dst_r, frame) else {
            return fail("Binop mem: held operand not int reg / spill");
        };
        if dst_r.0 != rn.0 {
            if w == 4 {
                super::encode::emit_mov_r32_r32(code, dst_r, rn);
            } else {
                emit_mov_rr(code, dst_r, rn);
            }
        }
        Ok(())
    };
    let (rd, mem) = match dst {
        Place::IntReg(r) => {
            let rd = Reg(r);
            stage_into(out.cx.code, rd)?;
            let Some((mem, _)) = super::inst::folded_int_operand(out.cx.code, folded, fcx, S0, S1)
            else {
                return fail("Binop mem: folded load address invalid");
            };
            (rd, mem)
        }
        Place::Spill(_) => {
            let Some((mem, _)) = super::inst::folded_int_operand(out.cx.code, folded, fcx, S0, S0)
            else {
                return fail("Binop mem: folded load address invalid");
            };
            let rd = scratch(out.cx.code, S1);
            stage_into(out.cx.code, rd)?;
            (rd, mem)
        }
        _ => return fail("Binop mem: dst not int reg / spill"),
    };
    let field = super::encode::emit_rm_mem(out.cx.code, mnem, w, rd, mem);
    super::inst::record_folded_pc_rel(out, field, folded, fcx);
    spill_dst_to_slot(out.cx.code, dst, rd, frame);
    Ok(())
}

/// Integer `BinopI` with its operand folded from memory (`Allocation::int_mem_operand`).
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_int_binop_imm_mem(
    out: &mut Out,
    op: BinOp,
    v: super::super::ir::ValueId,
    dst: Place,
    lhs: u32,
    rhs_imm: i64,
    fcx: &FnCtx,
) -> Emit {
    let FnCtx {
        func, alloc, frame, ..
    } = *fcx;
    let Some((mem, kind)) = super::inst::folded_int_operand(out.cx.code, lhs, fcx, S0, S1) else {
        return fail("BinopI mem: folded load address invalid");
    };
    if let Some(cc) = int_cmp_cc(op) {
        let cmp32 = crate::badc_codegen::passes::narrow::is_cmp32(&func.cmp32, v);
        let Some((w, imm)) = super::ssa::reg_alloc::x86_cmp_mem_imm(kind, op, rhs_imm, cmp32)
        else {
            return fail("BinopI mem cmp: immediate out of range");
        };
        let field = super::encode::emit_mi_mem(out.cx.code, Mnem::Cmp, w, mem, imm);
        super::inst::record_folded_pc_rel(out, field, lhs, fcx);
        if alloc
            .selection
            .branch_fused
            .get(v as usize)
            .copied()
            .unwrap_or(false)
        {
            return Ok(());
        }
        let Some(rd) = int_or_spill_dst(out.cx.code, dst) else {
            return fail("BinopI mem cmp: dst not int reg / spill");
        };
        emit_setcc_r8(out.cx.code, cc, rd);
        emit_movzx_r_r8(out.cx.code, rd, rd);
        spill_dst_to_slot(out.cx.code, dst, rd, frame);
        return Ok(());
    }
    if op == BinOp::And
        && alloc
            .selection
            .branch_fused
            .get(v as usize)
            .copied()
            .unwrap_or(false)
    {
        let Some((w, imm)) = super::ssa::reg_alloc::x86_test_mem_imm(kind, rhs_imm) else {
            return fail("BinopI mem test: mask out of range");
        };
        let field = super::encode::emit_mi_mem(out.cx.code, Mnem::Test, w, mem, imm);
        super::inst::record_folded_pc_rel(out, field, lhs, fcx);
        return Ok(());
    }
    if op == BinOp::Mul {
        let narrow = alloc.high_dead(v);
        let w: u8 = if narrow { 4 } else { 8 };
        let imm = if narrow {
            i64::from(rhs_imm as i32)
        } else {
            rhs_imm
        };
        let Some(rd) = int_or_spill_dst(out.cx.code, dst) else {
            return fail("BinopI mem mul: dst not int reg / spill");
        };
        let field = super::encode::emit_imul_r_mem_imm(out.cx.code, w, rd, mem, imm);
        super::inst::record_folded_pc_rel(out, field, lhs, fcx);
        spill_dst_to_slot(out.cx.code, dst, rd, frame);
        return Ok(());
    }
    fail("BinopI mem: unsupported op")
}

/// The two-operand integer path: stage lhs into rd, then `OP rd, rm`.
#[allow(clippy::too_many_arguments)]
fn emit_int_binop(
    code: &mut CodeBuf,
    op: BinOp,
    v: super::super::ir::ValueId,
    dst: Place,
    rd: Reg,
    lhs_place: Place,
    rhs_place: Place,
    func: &super::super::ir::FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
) -> Emit {
    // The rhs scratch carries a spilled shift count, or preserves a register
    // rhs that aliases rd. It must not be rcx for a shift: a rotate
    // moves the count into cl while preserving a live rcx with a push / pop,
    // which a count materialized into rcx here would defeat; a scratch of the
    // site is always safe.
    let is_shift = matches!(
        op,
        BinOp::Shl | BinOp::Shr | BinOp::Shru | BinOp::Ror | BinOp::Ror32
    );
    let rd_is_scratch = rd == scratch_reg(code, S0);
    let rhs_scratch: Stage = match (is_shift, rd_is_scratch) {
        (true, true) => S1.into(),
        (false, true) => Reg::RCX.into(),
        (_, false) => S0.into(),
    };
    let rhs_aliases_rd = matches!(rhs_place, Place::IntReg(r) if r == rd.0);
    // When rhs and dst share a register and lhs is spilled, the lhs load
    // below would overwrite rhs, so rhs moves to the scratch first.
    let rhs_preserved_in_scratch = rhs_aliases_rd && matches!(lhs_place, Place::Spill(_));
    if rhs_preserved_in_scratch {
        let t = rhs_scratch.reg(code);
        emit_mov_rr(code, t, rd);
    }
    let Some(rn) = int_operand_into_rd(code, lhs_place, rd, frame) else {
        return fail("Binop: lhs not int reg / spill");
    };
    // Div / Mod / Mulh / Mulhu use the implicit rdx:rax pair and marshal
    // separately.
    if matches!(
        op,
        BinOp::Div | BinOp::Mod | BinOp::Divu | BinOp::Modu | BinOp::Mulh | BinOp::Mulhu
    ) {
        // A preserved rhs now lives in the scratch, not in its original place.
        let rhs_place = if rhs_preserved_in_scratch {
            Place::IntReg(rhs_scratch.reg(code).0)
        } else {
            rhs_place
        };
        return emit_binop_rdx_rax(code, op, v, dst, rd, rn, rhs_place, func, alloc, frame);
    }
    // `OP rd, rm` mutates rd. When rhs already sits in rd, a commutative op
    // takes `OP rd, rn` as it stands; a non-commutative one stages rhs into
    // the scratch before `mov rd, rn` overwrites it.
    let commutative = matches!(
        op,
        BinOp::Add | BinOp::Mul | BinOp::And | BinOp::Or | BinOp::Xor
    );
    let is_cmp = matches!(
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
    );
    // `rd = rn - rd` negates the subtrahend in place and adds, with no
    // scratch; nothing reads the flags a `sub` leaves.
    let w = if alloc.high_dead(v) { 4 } else { 8 };
    if op == BinOp::Sub && rhs_aliases_rd && !rhs_preserved_in_scratch && rn.0 != rd.0 {
        emit_unary_r(code, Mnem::Neg, w, rd);
        emit_rr(code, Mnem::Add, w, rd, rn);
        return Ok(());
    }
    if rhs_aliases_rd && commutative {
        // When rhs was preserved into rhs_scratch above (lhs Spill case),
        // rd now holds lhs from the spill load and the second operand
        // is rhs_scratch; otherwise rd still holds rhs and rn holds lhs.
        let other = if rhs_preserved_in_scratch {
            rhs_scratch.reg(code)
        } else {
            rn
        };
        emit_rr(code, alu_mnem(op).unwrap(), w, rd, other);
        return Ok(());
    }
    // A compare reads both operands and writes dst only through setcc, and
    // `shlx` / `shrx` / `sarx` read the count before writing rd, so neither
    // needs the staging mov nor the scratch.
    let reads_count_first = is_cmp || matches!(op, BinOp::Shl | BinOp::Shr | BinOp::Shru);
    let stage_rhs_to_scratch = rhs_aliases_rd && !reads_count_first;
    let Some(rm) = (if rhs_preserved_in_scratch {
        Some(rhs_scratch.reg(code))
    } else if stage_rhs_to_scratch {
        let t = rhs_scratch.reg(code);
        emit_mov_rr(code, t, rd);
        Some(t)
    } else if let Place::IntReg(r) = rhs_place {
        Some(Reg(r))
    } else {
        materialize_int(code, rhs_place, rhs_scratch, frame)
    }) else {
        return fail("Binop: rhs not int reg / spill");
    };
    // `lea rd, [rn + rm]` folds the staging mov and the add when the result
    // lands in another register: it reads both operands before writing rd
    // and sets no flags, which no add consumer reads.
    if matches!(op, BinOp::Add) && rd.0 != rn.0 {
        super::encode::emit_lea_r_sib_w(code, w, rd, rn, rm, 1);
        spill_dst_to_slot(code, dst, rd, frame);
        return Ok(());
    }
    // x86_64's two-operand ops mutate the destination, so stage
    // the LHS into rd first (preserves SSA semantics where the
    // result is `lhs OP rhs`). Cmp ops skip this -- they read
    // rn / rm directly and write dst via setcc+movzx.
    if !is_cmp && !is_shift && rd.0 != rn.0 {
        if w == 4 {
            super::encode::emit_mov_r32_r32(code, rd, rn);
        } else {
            emit_mov_rr(code, rd, rn);
        }
    }
    if let Some(m) = alu_mnem(op) {
        emit_rr(code, m, w, rd, rm);
    } else if let Some(cc) = int_cmp_cc(op) {
        // Write setcc into rd's own low byte rather than cl, so a live SSA
        // value parked in rcx survives.
        emit_rr(code, Mnem::Cmp, cmp_width(func, v), rn, rm);
        if finish_int_cmp(code, v, cc, rd, alloc) {
            return Ok(());
        }
    } else if is_shift {
        // The count is a register here; the shift moves the lhs from rn.
        return emit_shift_by_count_reg(
            code,
            op,
            v,
            dst,
            rd,
            rn,
            ShiftCount::Reg(rm),
            alloc,
            frame,
        );
    } else {
        // A new op variant reaching here is an IR producer / consumer
        // mismatch, not a register-pressure shape.
        panic!("Binop: unhandled integer op variant {op:?}");
    }
    spill_dst_to_slot(code, dst, rd, frame);
    Ok(())
}

/// Whether `r`, which the lowering of `v` writes besides its result, holds
/// a value that must survive it: one live across `v`, or a `-ffixed-` one.
pub(super) fn implicit_holds_live(
    alloc: &Allocation,
    v: super::super::ir::ValueId,
    r: Reg,
    frame: Frame,
) -> bool {
    frame.fixed_regs.has_gpr(r.0) || alloc.holds_live_across(v, r.0)
}

/// `BinOp::{Div,Mod,Divu,Modu,Mulh,Mulhu}`, all through the implicit
/// rdx:rax pair: IDIV / DIV read the dividend there and leave the quotient
/// in rax and the remainder in rdx; one-operand IMUL / MUL write the
/// 128-bit product to rdx:rax. A value live in rax / rdx across the
/// operation is preserved with push / pop; the transient misalignment is
/// harmless since no call intervenes. `rn` is the materialized lhs;
/// `rhs_place` routes into a scratch of the site.
#[allow(clippy::too_many_arguments)]
fn emit_binop_rdx_rax(
    code: &mut CodeBuf,
    op: BinOp,
    v: super::super::ir::ValueId,
    dst: Place,
    rd: Reg,
    rn: Reg,
    rhs_place: Place,
    func: &super::super::ir::FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
) -> Emit {
    let is_mulh = matches!(op, BinOp::Mulh | BinOp::Mulhu);
    // The high half of the product lands in rdx, as the remainder does.
    let want_rdx = is_mulh || matches!(op, BinOp::Mod | BinOp::Modu);
    let is_unsigned = matches!(op, BinOp::Divu | BinOp::Modu | BinOp::Mulhu);
    let narrow32 = !is_mulh && crate::badc_codegen::passes::narrow::is_div32(&func.div32, v);

    // rax receives the lhs and the quotient / low half, rdx the high half and
    // the remainder; a register rd overwrites anyway is not saved.
    let preserve_rax = rd.0 != Reg::RAX.0 && implicit_holds_live(alloc, v, Reg::RAX, frame);
    let preserve_rdx = rd.0 != Reg::RDX.0 && implicit_holds_live(alloc, v, Reg::RDX, frame);
    let pushed_bytes = saved_shift(frame, u32::from(preserve_rax) + u32::from(preserve_rdx));

    // The one-operand forms accept r/m64, so a spilled operand is named
    // through its slot (shifted by the pushes) and a register operand
    // outside rdx:rax stays in place; one inside is copied out first.
    enum RmOperand {
        Reg(Reg),
        Mem(Reg, i32),
    }
    let rm_operand = match rhs_place {
        Place::IntReg(r) if r != Reg::RAX.0 && r != Reg::RDX.0 => RmOperand::Reg(Reg(r)),
        Place::Spill(slot) => {
            let (sb, off) = spill_slot_addr_shifted(frame, slot, pushed_bytes);
            RmOperand::Mem(sb, off)
        }
        Place::IntReg(r) => {
            // Scratch 0 may hold a spilled lhs (a spilled dst is staged
            // there); scratch 1 never does.
            let t = if rn == scratch_reg(code, S0) {
                scratch(code, S1)
            } else {
                scratch(code, S0)
            };
            emit_mov_rr(code, t, Reg(r));
            RmOperand::Reg(t)
        }
        _ => return fail("Binop rdx:rax: rhs not int reg / spill"),
    };

    if preserve_rax {
        save_across(code, frame, Reg::RAX, keep::RAX);
    }
    if preserve_rdx {
        save_across(code, frame, Reg::RDX, keep::RDX);
    }
    // rax := lhs (dividend low half, or multiplicand).
    if rn.0 != Reg::RAX.0 {
        if narrow32 {
            super::encode::emit_mov_r32_r32(code, Reg::RAX, rn);
        } else {
            emit_mov_rr(code, Reg::RAX, rn);
        }
    }
    // A divide needs rdx seeded with the dividend's high half: signed
    // uses CQO to sign-extend rax, unsigned zero-extends with
    // `xor edx, edx`, the 32-bit form CDQ. A multiply reads only rax and
    // overwrites rdx.
    if !is_mulh {
        if is_unsigned {
            super::encode::emit_zero_r(code, Reg::RDX);
        } else if narrow32 {
            super::encode::emit_cdq(code);
        } else {
            super::encode::emit_cqo(code);
        }
    }
    let mnem = match (is_mulh, is_unsigned) {
        (true, true) => Mnem::Mul,
        (true, false) => Mnem::Imul,
        (false, true) => Mnem::Div,
        (false, false) => Mnem::Idiv,
    };
    let width = if narrow32 { 4 } else { 8 };
    match rm_operand {
        RmOperand::Reg(r) => super::encode::emit_unary_r(code, mnem, width, r),
        RmOperand::Mem(sb, off) => super::encode::emit_unary_m(code, mnem, width, sb, off),
    }
    // Capture result into rd before restoring rdx / rax.
    let result_src = if want_rdx { Reg::RDX } else { Reg::RAX };
    if rd.0 != result_src.0 {
        emit_mov_rr(code, rd, result_src);
    }
    if preserve_rdx {
        restore_across(code, frame, Reg::RDX, keep::RDX);
    }
    if preserve_rax {
        restore_across(code, frame, Reg::RAX, keep::RAX);
    }
    spill_dst_to_slot(code, dst, rd, frame);
    Ok(())
}

/// `Inst::Udiv128`: `div` of rdx:rax = `hi:lo`, whose quotient `hi < divisor`
/// keeps within rax; values live in rax / rdx across it are saved.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_udiv128(
    code: &mut CodeBuf,
    v: super::super::ir::ValueId,
    dst: Place,
    hi: super::super::ir::ValueId,
    lo: super::super::ir::ValueId,
    divisor: super::super::ir::ValueId,
    alloc: &Allocation,
    frame: Frame,
) -> Emit {
    let Some(rd) = int_or_spill_dst(code, dst) else {
        return fail("Udiv128: dst not int reg / spill");
    };
    let (hi, lo) = (place_of(alloc, hi), place_of(alloc, lo));
    let preserve_rax = rd != Reg::RAX && implicit_holds_live(alloc, v, Reg::RAX, frame);
    let preserve_rdx = rd != Reg::RDX && implicit_holds_live(alloc, v, Reg::RDX, frame);
    let pushed = saved_shift(frame, u32::from(preserve_rax) + u32::from(preserve_rdx));
    let rm = match place_of(alloc, divisor) {
        Place::IntReg(r) if r != Reg::RAX.0 && r != Reg::RDX.0 => Ok(Reg(r)),
        Place::IntReg(r) => {
            let t = scratch(code, S1);
            emit_mov_rr(code, t, Reg(r));
            Ok(t)
        }
        Place::Spill(slot) => Err(spill_slot_addr_shifted(frame, slot, pushed)),
        _ => return fail("Udiv128: divisor not int reg / spill"),
    };
    if preserve_rax {
        save_across(code, frame, Reg::RAX, keep::RAX);
    }
    if preserve_rdx {
        save_across(code, frame, Reg::RDX, keep::RDX);
    }
    let load = |code: &mut CodeBuf, to: Reg, from: Place| match from {
        Place::IntReg(r) => {
            emit_mov_rr(code, to, Reg(r));
            true
        }
        Place::Spill(slot) => {
            let (base, off) = spill_slot_addr_shifted(frame, slot, pushed);
            emit_mov_r_mem(code, to, base, off);
            true
        }
        _ => false,
    };
    let (lo_in_rdx, hi_in_rax) = (
        lo == Place::IntReg(Reg::RDX.0),
        hi == Place::IntReg(Reg::RAX.0),
    );
    let loaded = match (lo_in_rdx, hi_in_rax) {
        (true, true) => {
            super::encode::emit_xchg_rr(code, Reg::RAX, Reg::RDX);
            true
        }
        (true, false) => load(code, Reg::RAX, lo) && load(code, Reg::RDX, hi),
        _ => load(code, Reg::RDX, hi) && load(code, Reg::RAX, lo),
    };
    if !loaded {
        return fail("Udiv128: dividend not int reg / spill");
    }
    match rm {
        Ok(r) => super::encode::emit_unary_r(code, Mnem::Div, 8, r),
        Err((base, off)) => super::encode::emit_unary_m(code, Mnem::Div, 8, base, off),
    }
    emit_mov_rr(code, rd, Reg::RAX);
    if preserve_rdx {
        restore_across(code, frame, Reg::RDX, keep::RDX);
    }
    if preserve_rax {
        restore_across(code, frame, Reg::RAX, keep::RAX);
    }
    spill_dst_to_slot(code, dst, rd, frame);
    Ok(())
}

/// Source of a variable shift count for `emit_shift_by_count_reg`.
enum ShiftCount {
    /// Count already resident in a register; a rotate moves it into cl.
    Reg(Reg),
    /// Count is a compile-time immediate; loaded into cl. Reached
    /// only for an out-of-range `BinopI` shift (C99 6.5.7p3 makes
    /// such a count undefined), kept well-formed rather than bailed.
    Imm(i64),
}

/// `rd = src OP count` for a variable count. Shifts take `shlx` / `shrx`
/// / `sarx`, which read the count in whatever register holds it and
/// write no flags (BMI2, part of the x86-64-v3 baseline; a build
/// targeting below v3 selects the base forms, which stage the count
/// into cl and save a live rcx). Rotates have no BMI2 register-count
/// form, so they keep the cl path below; an out-of-range immediate
/// count (C99 6.5.7p3) does too.
#[allow(clippy::too_many_arguments)]
fn emit_shift_by_count_reg(
    code: &mut CodeBuf,
    op: BinOp,
    v: super::super::ir::ValueId,
    dst: Place,
    rd: Reg,
    src: Reg,
    count: ShiftCount,
    alloc: &Allocation,
    frame: Frame,
) -> Emit {
    if let ShiftCount::Reg(r) = count
        && matches!(op, BinOp::Shl | BinOp::Shr | BinOp::Shru)
    {
        let pp = match op {
            BinOp::Shl => 0b01,
            BinOp::Shru => 0b11,
            _ => 0b10,
        };
        super::encode::emit_vex_shift(code, pp, true, rd, src, r);
        spill_dst_to_slot(code, dst, rd, frame);
        return Ok(());
    }
    let count_reg = match count {
        ShiftCount::Reg(r) => Some(r),
        ShiftCount::Imm(_) => None,
    };
    let do_shift = |code: &mut CodeBuf, target: Reg| {
        emit_shift_cl(code, shift_mnem(op), shift_size(op), target)
    };
    if rd.0 == Reg::RCX.0 {
        // Stage the value in scratch 1, which aliases neither rd, the
        // count, a spilled source's scratch 0, nor any live value.
        let t = scratch(code, S1);
        emit_mov_rr(code, t, src);
        match count {
            ShiftCount::Reg(r) if r.0 != Reg::RCX.0 => emit_mov_rr(code, Reg::RCX, r),
            ShiftCount::Reg(_) => {}
            ShiftCount::Imm(imm) => super::encode::emit_mov_r_imm64(code, Reg::RCX, imm),
        }
        do_shift(code, t);
        emit_mov_rr(code, rd, t);
        spill_dst_to_slot(code, dst, rd, frame);
        return Ok(());
    }
    stage_lhs(code, rd, src);
    // rcx is saved for a value other than the count live in it across the
    // shift, and for `-ffixed-rcx`.
    let rcx_holds_live = count_reg.map(|r| r.0).unwrap_or(u8::MAX) != Reg::RCX.0
        && implicit_holds_live(alloc, v, Reg::RCX, frame);
    if rcx_holds_live {
        save_across(code, frame, Reg::RCX, keep::RCX);
    }
    match count {
        ShiftCount::Reg(r) if r.0 != Reg::RCX.0 => emit_mov_rr(code, Reg::RCX, r),
        ShiftCount::Reg(_) => {}
        ShiftCount::Imm(imm) => super::encode::emit_mov_r_imm64(code, Reg::RCX, imm),
    }
    do_shift(code, rd);
    if rcx_holds_live {
        restore_across(code, frame, Reg::RCX, keep::RCX);
    }
    spill_dst_to_slot(code, dst, rd, frame);
    Ok(())
}

/// Whether `imm` fits as a 32-bit operand-width immediate: signed 32-bit for
/// 64-bit ops, or either signed or unsigned 32-bit when the upper 32 bits of
/// the result are unobserved (`high_dead`).
fn fits_imm_for_width(imm: i64, high_dead: bool) -> bool {
    i32::try_from(imm).is_ok() || (high_dead && u32::try_from(imm).is_ok())
}

/// Whether `Inst::BinopI { op, rhs_imm: imm }` materializes the immediate
/// into a register, so the loop-invariant hoist can lift it into a
/// preheader; false when it rides the instruction's own field. Mirrors
/// the arm order in `emit_binop_imm`.
pub(crate) fn binop_imm_materializes(op: BinOp, imm: i64, high_dead: bool) -> bool {
    let fits_w = fits_imm_for_width(imm, high_dead);
    let fits_i32 = i32::try_from(imm).is_ok();
    match op {
        // imm8 form in range, and the cl path for a count C99 6.5.7p3
        // leaves undefined; neither materializes the immediate.
        BinOp::Shl | BinOp::Shr | BinOp::Shru | BinOp::Ror | BinOp::Ror32 => false,
        BinOp::Mod | BinOp::Modu => false,
        BinOp::Mul => !(fits_w || (imm > 0 && (imm as u64).is_power_of_two())),
        BinOp::Add | BinOp::Sub | BinOp::Or | BinOp::Xor => !fits_w,
        BinOp::And => !(fits_w || imm as u64 == 0xffff_ffff),
        _ if int_cmp_cc(op).is_some() => !fits_i32,
        // Mulh / Mulhu / Div / Divu reach the scratch path below.
        _ => true,
    }
}

/// Whether `v` is a 32-bit ALU write to a register, which clears its upper
/// word: not one with a wide immediate, a zero shift or a multiply by one.
fn writes_low_word(func: &FunctionSsa, alloc: &Allocation, v: u32) -> bool {
    if !alloc.high_dead(v) || !matches!(place_of(alloc, v), Place::IntReg(_)) {
        return false;
    }
    match func.insts[v as usize] {
        Inst::Binop { op, .. } => alu_mnem(op).is_some(),
        Inst::BinopI {
            op: BinOp::Shl,
            rhs_imm,
            ..
        } => (1..32).contains(&rhs_imm),
        Inst::BinopI { op, rhs_imm, .. } => {
            alu_mnem(op).is_some()
                && fits_imm_for_width(rhs_imm, true)
                && !(op == BinOp::Mul && rhs_imm == 1)
        }
        _ => false,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn emit_binop_imm(
    code: &mut CodeBuf,
    op: BinOp,
    v: super::super::ir::ValueId,
    dst: Place,
    lhs: u32,
    rhs_imm: i64,
    func: &super::super::ir::FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
) -> Emit {
    let Some(rd) = int_or_spill_dst(code, dst) else {
        return fail("BinopI: dst not int reg / spill");
    };
    let narrow = alloc.high_dead(v);
    let w: u8 = if narrow { 4 } else { 8 };
    let lhs_place = place_of(alloc, lhs);
    // A slot both the operand and the result live in is updated in place,
    // unless a register still holds what was just stored there.
    if let (Place::Spill(slot), true) = (dst, dst == lhs_place)
        && let (base, disp) = spill_slot_addr(frame, slot)
        && code.holding(base.0, disp, SpillWidth::Int).is_none()
        && fits_imm_for_width(rhs_imm, narrow)
        && matches!(
            op,
            BinOp::Add | BinOp::Sub | BinOp::And | BinOp::Or | BinOp::Xor
        )
        && !(op == BinOp::And
            && alloc
                .selection
                .branch_fused
                .get(v as usize)
                .copied()
                .unwrap_or(false))
    {
        super::encode::emit_mi(code, alu_mnem(op).unwrap(), w, base, disp, rhs_imm as i32);
        return Ok(());
    }
    let Some(rn) = int_operand_into_rd(code, lhs_place, rd, frame) else {
        return fail("BinopI: lhs not int reg / spill");
    };
    // A mask the branch alone reads sets its flags with the narrowest
    // `test` that holds it, or `bt` for a bit above them
    // (`branch_mask_fuses`).
    if op == BinOp::And
        && alloc
            .selection
            .branch_fused
            .get(v as usize)
            .copied()
            .unwrap_or(false)
    {
        let (mnem, width, imm) = match rhs_imm {
            _ if crate::badc_codegen::ssa::selection::x86_mask_takes_bt(rhs_imm) => {
                (Mnem::Bt, 8, (rhs_imm as u64).trailing_zeros() as i32)
            }
            0..=0xFF => (Mnem::Test, 1, rhs_imm as u8 as i8 as i32),
            0x100..=0xFFFF_FFFF => (Mnem::Test, 4, rhs_imm as u32 as i32),
            _ => (Mnem::Test, 8, rhs_imm as i32),
        };
        super::encode::emit_ri(code, mnem, width, rn, imm);
        return Ok(());
    }
    // The sign-narrow pair folds to one movsxd / movsx, as in `emit_binop`.
    let sxtw_source = alloc
        .selection
        .sxtw_source
        .get(v as usize)
        .copied()
        .unwrap_or(super::super::ir::NO_VALUE);
    if sxtw_source != super::super::ir::NO_VALUE {
        let src_place = place_of(alloc, sxtw_source);
        let Some(src_reg) = int_operand_into_rd(code, src_place, rd, frame) else {
            return fail("BinopI sxtw: src not int reg / spill");
        };
        match rhs_imm {
            32 => super::encode::emit_movsxd_r_r(code, rd, src_reg),
            48 => super::encode::emit_movsx_r_r16(code, rd, src_reg),
            56 => super::encode::emit_movsx_r_r8(code, rd, src_reg),
            _ => unreachable!(),
        }
        spill_dst_to_slot(code, dst, rd, frame);
        return Ok(());
    }
    // Forms that avoid the 10-byte `mov scratch, imm64` of the scratch path
    // below: a multiply by a power of two is a shift, by 3 / 5 / 9 one
    // `lea`, by any other in-range immediate `imul rd, rn, imm`; a shift by
    // 0..63 takes the imm8 form; an add / sub of an in-range immediate into
    // another register is one `lea`, a step of one `inc` / `dec` (the flags
    // differ only in the carry, which no consumer of a `BinopI` reads);
    // `x & 0xffffffff` is a 32-bit `mov` (or elided when `lhs` already
    // zero-extended); the other ALU ops take their imm32 form at width `w`.
    let imm_fits_i32 = i32::try_from(rhs_imm).is_ok();
    let imm_fits_w = fits_imm_for_width(rhs_imm, narrow);
    let imm_is_pow2 = rhs_imm > 0 && (rhs_imm as u64).is_power_of_two();
    let shift_amount = if (0..64).contains(&rhs_imm) {
        Some(rhs_imm as u8)
    } else {
        None
    };
    let stage = |code: &mut CodeBuf, dst_r: Reg, src_r: Reg, width: u8| {
        if dst_r.0 != src_r.0 {
            if width == 4 {
                super::encode::emit_mov_r32_r32(code, dst_r, src_r);
            } else {
                emit_mov_rr(code, dst_r, src_r);
            }
        }
    };
    let used_peephole = match op {
        BinOp::Mul if imm_is_pow2 => {
            let amt = (rhs_imm as u64).trailing_zeros() as u8;
            let sw = if narrow && amt < 32 { 4 } else { 8 };
            stage(code, rd, rn, sw);
            emit_shift_ri(code, Mnem::Shl, sw, rd, amt);
            true
        }
        // The base and index are both `rn`, so the result may reuse `rn`.
        BinOp::Mul if matches!(rhs_imm, 3 | 5 | 9) => {
            super::encode::emit_lea_r_sib_w(code, w, rd, rn, rn, (rhs_imm - 1) as u8);
            true
        }
        BinOp::Mul if imm_fits_w => {
            super::encode::emit_imul_r_r_imm32(code, w, rd, rn, rhs_imm as i32);
            true
        }
        // A rotate into another register is one `rorx` (BMI2, x86-64-v3).
        BinOp::Ror | BinOp::Ror32 if rd.0 != rn.0 && shift_amount.is_some() => {
            let w64 = op == BinOp::Ror;
            let count = shift_amount.unwrap() & if w64 { 63 } else { 31 };
            super::encode::emit_rorx(code, w64, rd, rn, count);
            true
        }
        BinOp::Shl | BinOp::Shr | BinOp::Shru | BinOp::Ror | BinOp::Ror32
            if shift_amount.is_some() =>
        {
            let amt = shift_amount.unwrap();
            let sw = if op == BinOp::Shl && narrow && amt < 32 {
                4
            } else {
                shift_size(op)
            };
            stage(code, rd, rn, sw);
            emit_shift_ri(code, shift_mnem(op), sw, rd, amt);
            true
        }
        BinOp::Add if rd.0 != rn.0 && imm_fits_w => {
            super::encode::emit_lea_r_mem_w(code, w, rd, rn, rhs_imm as i32);
            true
        }
        BinOp::Sub if rd.0 != rn.0 && imm_fits_w && (narrow || rhs_imm != i64::from(i32::MIN)) => {
            let disp = if narrow {
                0u32.wrapping_sub(rhs_imm as u32) as i32
            } else {
                -(rhs_imm as i32)
            };
            super::encode::emit_lea_r_mem_w(code, w, rd, rn, disp);
            true
        }
        BinOp::Add | BinOp::Sub if rhs_imm == 1 || rhs_imm == -1 => {
            stage(code, rd, rn, w);
            let up = (rhs_imm == 1) == matches!(op, BinOp::Add);
            let mnem = if up { Mnem::Inc } else { Mnem::Dec };
            super::encode::emit_unary_r(code, mnem, w, rd);
            true
        }
        BinOp::And if rhs_imm == 0xffff_ffff => {
            if rd != rn || !writes_low_word(func, alloc, lhs) {
                super::encode::emit_mov_r32_r32(code, rd, rn);
            }
            true
        }
        BinOp::Xor if rhs_imm == -1 || (narrow && rhs_imm as u64 == 0xffff_ffff) => {
            stage(code, rd, rn, w);
            super::encode::emit_unary_r(code, Mnem::Not, w, rd);
            true
        }
        BinOp::Add | BinOp::Sub | BinOp::And | BinOp::Or | BinOp::Xor if imm_fits_w => {
            stage(code, rd, rn, w);
            super::encode::emit_ri(code, alu_mnem(op).unwrap(), w, rd, rhs_imm as i32);
            true
        }
        _ => false,
    };
    if used_peephole {
        spill_dst_to_slot(code, dst, rd, frame);
        return Ok(());
    }
    // A compare against an i32: `cmp rn, imm32`, or against 0 the shorter
    // `test rn, rn`, whose ZF / SF / CF / OF match. A 32-bit compare reads
    // the immediate's low word alone.
    if let Some(cc) = int_cmp_cc(op)
        && (imm_fits_i32 || cmp_width(func, v) == 4)
    {
        let w = cmp_width(func, v);
        if rhs_imm == 0 {
            super::encode::emit_rr(code, Mnem::Test, w, rn, rn);
        } else {
            super::encode::emit_ri(code, Mnem::Cmp, w, rn, rhs_imm as i32);
        }
        if finish_int_cmp(code, v, cc, rd, alloc) {
            return Ok(());
        }
        spill_dst_to_slot(code, dst, rd, frame);
        return Ok(());
    }
    // A commutative op with `rd != rn` folds the staging mov into the
    // materialization: `mov rd, imm; OP rd, rn`.
    let commutative = matches!(
        op,
        BinOp::Add | BinOp::Mul | BinOp::And | BinOp::Or | BinOp::Xor
    );
    if commutative && rd.0 != rn.0 {
        super::encode::emit_mov_r_imm64(code, rd, rhs_imm);
        emit_rr(code, alu_mnem(op).unwrap(), 8, rd, rn);
        spill_dst_to_slot(code, dst, rd, frame);
        return Ok(());
    }
    // A shift by a count outside 0..63 (C99 6.5.7p3 leaves it undefined)
    // routes through cl like the register-shift path, so the emit stays
    // well-formed.
    if matches!(
        op,
        BinOp::Shl | BinOp::Shr | BinOp::Shru | BinOp::Ror | BinOp::Ror32
    ) {
        return emit_shift_by_count_reg(
            code,
            op,
            v,
            dst,
            rd,
            rn,
            ShiftCount::Imm(rhs_imm),
            alloc,
            frame,
        );
    }
    // The immediate materializes into scratch 1, which aliases neither
    // `rd` nor `rn`.
    let t = scratch(code, S1);
    super::encode::emit_mov_r_imm64(code, t, rhs_imm);
    stage_lhs(code, rd, rn);
    if let Some(m) = alu_mnem(op) {
        emit_rr(code, m, 8, rd, t);
    } else if let Some(cc) = int_cmp_cc(op) {
        emit_rr(code, Mnem::Cmp, cmp_width(func, v), rn, t);
        if finish_int_cmp(code, v, cc, rd, alloc) {
            return Ok(());
        }
    } else {
        // A new op variant reaching here is an IR producer / consumer
        // mismatch, not a register-pressure shape.
        panic!("BinopI: unhandled integer op variant {op:?}");
    }
    spill_dst_to_slot(code, dst, rd, frame);
    Ok(())
}

/// The x86-64 side of [`super::ssa::emit_common::flag_steps`]: `add` and
/// `sub` set SF, ZF, and OF, and CF on a borrow.
pub(super) struct X86Steps;

impl super::ssa::emit_common::FlagStepTarget for X86Steps {
    type Cond = Cc;
    const NEGATIVE: Cc = Cc::S;
    const NOT_NEGATIVE: Cc = Cc::Ns;
    const X86: bool = true;
    fn takes_reg(place: Place) -> bool {
        matches!(place, Place::IntReg(_))
    }
    fn encodes(k: i64) -> bool {
        i32::try_from(k).is_ok() && k != i64::from(i32::MIN)
    }
    fn compared(op: BinOp) -> Option<Cc> {
        int_cmp_cc(op)
    }
}

pub(super) type FlagStep = super::ssa::emit_common::FlagStep<Cc>;

pub(super) fn flag_steps(
    func: &FunctionSsa,
    alloc: &Allocation,
    strict_align: bool,
    plan: &super::ssa::block_plan::BlockPlan,
) -> Vec<Option<FlagStep>> {
    let entries = plan.sole_entries(func);
    super::ssa::emit_common::flag_steps::<X86Steps>(func, alloc, strict_align, &entries, |_| false)
}

/// The step or comparison [`flag_steps`] marked; `None` for any other
/// instruction.
pub(super) fn emit_flag_step(
    code: &mut CodeBuf,
    v: super::super::ir::ValueId,
    steps: &[Option<FlagStep>],
    fcx: &FnCtx,
) -> Option<Emit> {
    let w32 = match steps.get(v as usize).copied().flatten()? {
        FlagStep::Answered(_) => return Some(Ok(())),
        FlagStep::Sets { w32 } => w32,
    };
    let Inst::BinopI { op, lhs, rhs_imm } = fcx.func.insts[v as usize] else {
        return None;
    };
    let k = if op == BinOp::Sub {
        rhs_imm.checked_neg()?
    } else {
        rhs_imm
    };
    let (Place::IntReg(rd), Place::IntReg(rn)) = (place_of(fcx.alloc, v), place_of(fcx.alloc, lhs))
    else {
        return Some(fail("flag step: operand not in a register"));
    };
    let (rd, rn) = (Reg(rd), Reg(rn));
    stage_lhs(code, rd, rn);
    let (mnem, m) = if k >= 0 {
        (Mnem::Add, k)
    } else {
        (Mnem::Sub, -k)
    };
    super::encode::emit_ri(code, mnem, if w32 { 4 } else { 8 }, rd, m as i32);
    Some(Ok(()))
}

/// The condition a branch on `cond` takes off a [`flag_steps`] step's
/// flags: the comparison's answer, or the step's own zero test.
pub(super) fn flag_step_cc(
    steps: &[Option<FlagStep>],
    block: &super::super::ir::Block,
    cond: super::super::ir::ValueId,
    negate: bool,
) -> Option<Cc> {
    // [`flag_steps`] vouches for the flags at the branch ending the step's
    // own block only; a branch of another block reading the same value
    // follows code that may have set them.
    if !block.inst_range.contains(&cond) {
        return None;
    }
    let cc = match steps.get(cond as usize).copied().flatten()? {
        FlagStep::Answered(cc) => cc,
        FlagStep::Sets { .. } => Cc::Ne,
    };
    Some(if negate { cc.flip() } else { cc })
}

/// A load, an operation on it and the store of the result to the same
/// bytes, performed by one memory-destination instruction
/// ([`memory_destinations`]).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MemDest {
    /// The load or the operation: no code of its own.
    Folded,
    /// The store: `op [base + disp], imm` or `op [base + disp], reg`.
    Writes {
        mnem: Mnem,
        width: u8,
        imm: Option<i32>,
        reg: u8,
    },
}

/// The bytes a plain store writes or a plain load reads: through a pointer
/// value, in a frame slot, through a SIB-indexed address, or PC-relative.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Location {
    Ptr(super::super::ir::ValueId, i32),
    Slot(i64, i32),
    Indexed {
        base: super::super::ir::ValueId,
        index: super::super::ir::ValueId,
        scale: u8,
        disp: i32,
        abs_base: bool,
    },
    PcRel(
        super::super::ir::ValueId,
        i32,
        crate::badc_codegen::ir::AsmSeg,
    ),
}

fn stored_at(
    func: &FunctionSsa,
    inst: &Inst,
) -> Option<(Location, super::super::ir::ValueId, StoreKind)> {
    match *inst {
        Inst::Store {
            addr,
            disp,
            value,
            kind,
            volatile: false,
            align: 0,
            pc_rel: false,
        } => Some((Location::Ptr(addr, disp), value, kind)),
        Inst::Store {
            addr,
            disp,
            value,
            kind,
            volatile: false,
            align: 0,
            pc_rel: true,
        } => {
            let (d, total_disp) =
                super::super::passes::index_fold::pc_rel_data(func, addr, i64::from(disp))?;
            Some((
                Location::PcRel(d, total_disp, crate::badc_codegen::ir::AsmSeg::None),
                value,
                kind,
            ))
        }
        Inst::SegStore {
            addr,
            value,
            kind,
            seg,
            volatile: false,
            pc_rel: true,
        } => {
            let (d, total_disp) = super::super::passes::index_fold::pc_rel_data(func, addr, 0)?;
            Some((Location::PcRel(d, total_disp, seg), value, kind))
        }
        Inst::StoreLocal {
            off,
            disp,
            value,
            kind,
            volatile: false,
            ..
        } => Some((Location::Slot(off, disp), value, kind)),
        Inst::StoreIndexed {
            base,
            index,
            index_ext: crate::badc_codegen::ir::IndexExt::None,
            scale,
            disp,
            value,
            kind,
            abs_base,
        } => Some((
            Location::Indexed {
                base,
                index,
                scale,
                disp,
                abs_base,
            },
            value,
            kind,
        )),
        _ => None,
    }
}

fn loaded_at(func: &FunctionSsa, inst: &Inst) -> Option<(Location, LoadKind)> {
    match *inst {
        Inst::Load {
            addr,
            disp,
            kind,
            volatile: false,
            pc_rel: false,
            align: 0,
        } => Some((Location::Ptr(addr, disp), kind)),
        Inst::Load {
            addr,
            disp,
            kind,
            volatile: false,
            pc_rel: true,
            align: 0,
        } => {
            let (d, total_disp) =
                super::super::passes::index_fold::pc_rel_data(func, addr, i64::from(disp))?;
            Some((
                Location::PcRel(d, total_disp, crate::badc_codegen::ir::AsmSeg::None),
                kind,
            ))
        }
        Inst::SegLoad {
            addr,
            kind,
            seg,
            volatile: false,
            pc_rel: true,
        } => {
            let (d, total_disp) = super::super::passes::index_fold::pc_rel_data(func, addr, 0)?;
            Some((Location::PcRel(d, total_disp, seg), kind))
        }
        Inst::LoadLocal {
            off,
            disp,
            kind,
            volatile: false,
        } => Some((Location::Slot(off, disp), kind)),
        Inst::LoadIndexed {
            base,
            index,
            index_ext: crate::badc_codegen::ir::IndexExt::None,
            scale,
            disp,
            kind,
            abs_base,
        } => Some((
            Location::Indexed {
                base,
                index,
                scale,
                disp,
                abs_base,
            },
            kind,
        )),
        _ => None,
    }
}

/// Stores of `op(load, src)` to the bytes the load read, at the store's
/// width, where `op` is an addition, subtraction or bitwise operation, whose
/// low bytes the operands' low bytes alone decide: the load and the
/// operation each read only by the next, nothing emitted between them, and
/// no flags another instruction set read past the store. The operation may
/// also be the [`flag_steps`] step the block's branch tests for zero at the
/// store's width, whose flags the memory form sets alike.
pub(super) fn memory_destinations(
    func: &FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
    abi: super::Abi,
    steps: &[Option<FlagStep>],
) -> Vec<Option<MemDest>> {
    use super::super::ir::ValueId;
    let mut out = alloc::vec![None; func.insts.len()];
    let silent = |u: ValueId| super::ssa::emit_common::inst_emits_nothing(func, u, alloc);
    let single = |v: ValueId| alloc.use_counts.get(v as usize) == Some(&1);
    let in_reg = |v: ValueId| match place_of(alloc, v) {
        Place::IntReg(r) => Some(r),
        _ => None,
    };
    let sets_flags = |u: ValueId| {
        alloc.selection.branch_fused.get(u as usize) == Some(&true)
            || steps.get(u as usize).copied().flatten().is_some()
    };
    for block in &func.blocks {
        let range = block.inst_range.clone();
        // How many instructions of the block ahead of `s` set flags.
        let mut setters = 0usize;
        for s in range.clone() {
            let setters_ahead = setters;
            setters += usize::from(sets_flags(s));
            let Some((at, o, kind)) = stored_at(func, &func.insts[s as usize]) else {
                continue;
            };
            let width: u8 = match kind {
                StoreKind::I8 => 1,
                StoreKind::I16 => 2,
                StoreKind::I32 => 4,
                StoreKind::I64 => 8,
                _ => continue,
            };
            let addressable = match at {
                Location::Ptr(addr, _) => in_reg(addr).is_some(),
                Location::Slot(..) => true,
                Location::Indexed {
                    base,
                    index,
                    scale,
                    abs_base: true,
                    ..
                } => {
                    scale == width
                        && super::mem::abs_base_data(func, base).is_some()
                        && in_reg(index).is_some()
                }
                Location::Indexed {
                    base,
                    index,
                    scale,
                    disp,
                    abs_base: false,
                } => {
                    scale == width
                        && in_reg(index).is_some()
                        && (super::inst::frame_object_base(func, base, frame, abi)
                            .is_some_and(|(_, fb)| fb.checked_add(disp).is_some())
                            || in_reg(base).is_some())
                }
                Location::PcRel(d, ..) => {
                    matches!(func.insts.get(d as usize), Some(Inst::ImmData(_)))
                }
            };
            let tested = matches!(block.terminator,
                Terminator::Bz { cond, .. } | Terminator::Bnz { cond, .. } if cond == o)
                && alloc.use_counts.get(o as usize) == Some(&2)
                && matches!(width, 4 | 8)
                && steps.get(o as usize).copied().flatten()
                    == Some(FlagStep::Sets { w32: width == 4 });
            if place_of(alloc, s) != Place::None
                || !range.contains(&o)
                || o >= s
                || !(single(o) || tested)
                || !(o + 1..s).all(silent)
                || setters_ahead > usize::from(tested && sets_flags(o))
                || !addressable
            {
                continue;
            }
            let loaded = |l: ValueId| {
                loaded_at(func, &func.insts[l as usize])
                    .is_some_and(|(a, kind)| a == at && kind.bytes() == width)
            };
            // The immediate's low bytes at the store's width, which alone
            // decide the stored bytes.
            let narrow = |k: i64| match width {
                1 => Some(i32::from(k as i8)),
                2 => Some(i32::from(k as i16)),
                4 => Some(k as i32),
                _ => i32::try_from(k).ok(),
            };
            let (op, l, imm, reg) = match func.insts[o as usize] {
                Inst::BinopI { op, lhs, rhs_imm } => match narrow(rhs_imm) {
                    Some(k) => (op, lhs, Some(k), 0),
                    None => continue,
                },
                Inst::Binop { op, lhs, rhs } if lhs != rhs && loaded(lhs) => match in_reg(rhs) {
                    Some(r) => (op, lhs, None, r),
                    None => continue,
                },
                Inst::Binop { op, lhs, rhs }
                    if lhs != rhs
                        && loaded(rhs)
                        && matches!(op, BinOp::Add | BinOp::And | BinOp::Or | BinOp::Xor) =>
                {
                    match in_reg(lhs) {
                        Some(r) => (op, rhs, None, r),
                        None => continue,
                    }
                }
                _ => continue,
            };
            let Some(mnem) = alu_mnem(op).filter(|&m| m != Mnem::Imul) else {
                continue;
            };
            // `andn`, which takes the complement, has no memory destination.
            if alloc.selection.bit_not.contains_key(&o) {
                continue;
            }
            if !range.contains(&l) || l >= o || !single(l) || !loaded(l) || !(l + 1..o).all(silent)
            {
                continue;
            }
            out[l as usize] = Some(MemDest::Folded);
            out[o as usize] = Some(MemDest::Folded);
            out[s as usize] = Some(MemDest::Writes {
                mnem,
                width,
                imm,
                reg,
            });
        }
    }
    out
}

/// The instruction [`memory_destinations`] marked; `None` for any other.
pub(super) fn emit_memory_destination(
    out: &mut Out,
    v: super::super::ir::ValueId,
    marks: &[Option<MemDest>],
    fcx: &FnCtx,
) -> Option<Emit> {
    let (mnem, width, imm, reg) = match marks.get(v as usize).copied().flatten()? {
        MemDest::Folded => return Some(Ok(())),
        MemDest::Writes {
            mnem,
            width,
            imm,
            reg,
        } => (mnem, width, imm, reg),
    };
    let code = &mut *out.cx.code;
    match stored_at(fcx.func, &fcx.func.insts[v as usize])?.0 {
        Location::Ptr(addr, disp) => {
            let Place::IntReg(base) = place_of(fcx.alloc, addr) else {
                return Some(fail("memory destination: address not in a register"));
            };
            match imm {
                Some(k) => super::encode::emit_mi(code, mnem, width, Reg(base), disp, k),
                None => super::encode::emit_mr(code, mnem, width, Reg(base), disp, Reg(reg)),
            }
        }
        Location::Slot(off, disp) => {
            let (base, bytes) = super::mem::local_slot_base_disp(off, fcx.func, fcx.frame, fcx.abi);
            let Ok(disp) = i32::try_from(bytes + i64::from(disp)) else {
                return Some(fail("memory destination: slot offset past disp32"));
            };
            match imm {
                Some(k) => super::encode::emit_mi(code, mnem, width, base, disp, k),
                None => super::encode::emit_mr(code, mnem, width, base, disp, Reg(reg)),
            }
        }
        Location::Indexed {
            base,
            index,
            scale,
            disp,
            abs_base: true,
        } => {
            let Place::IntReg(ri) = place_of(fcx.alloc, index) else {
                return Some(fail("memory destination: index not in a register"));
            };
            let Some(target) = super::mem::abs_base_target(fcx.func, base, fcx.extern_data_names)
            else {
                return Some(fail("memory destination: abs base not a data address"));
            };
            let mem = super::encode::Disp32Mem::Index(Reg(ri), scale);
            let field = match imm {
                Some(k) => super::encode::emit_mi_disp32(code, mnem, width, mem, k),
                None => super::encode::emit_mr_disp32(code, mnem, width, mem, Reg(reg)),
            };
            out.abs_addr_refs.push(super::AbsAddrRef {
                field_offset: field,
                target,
                addend: i64::from(disp),
                pc_rel: false,
            });
        }
        Location::Indexed {
            base,
            index,
            scale,
            disp,
            abs_base: false,
        } => {
            let Place::IntReg(ri) = place_of(fcx.alloc, index) else {
                return Some(fail("memory destination: index not in a register"));
            };
            let (rbase, total_disp) =
                match super::inst::frame_object_base(fcx.func, base, fcx.frame, fcx.abi) {
                    Some((fb, fb_disp)) => match fb_disp.checked_add(disp) {
                        Some(d) => (fb, d),
                        None => {
                            return Some(fail("memory destination: frame disp overflow"));
                        }
                    },
                    None => match place_of(fcx.alloc, base) {
                        Place::IntReg(rb) => (Reg(rb), disp),
                        _ => return Some(fail("memory destination: base not in a register")),
                    },
                };
            match imm {
                Some(k) => super::encode::emit_mi_sib(
                    code,
                    mnem,
                    width,
                    (rbase, Reg(ri), scale, total_disp),
                    k,
                ),
                None => super::encode::emit_mr_sib(
                    code,
                    mnem,
                    width,
                    (rbase, Reg(ri), scale, total_disp),
                    Reg(reg),
                ),
            }
        }
        Location::PcRel(d, total_disp, seg) => {
            if let Some(p) = super::mem::seg_prefix(seg) {
                emit_seg(code, p);
            }
            let field = match imm {
                Some(k) => super::encode::emit_mi_disp32(
                    code,
                    mnem,
                    width,
                    super::encode::Disp32Mem::Rip,
                    k,
                ),
                None => super::encode::emit_mr_disp32(
                    code,
                    mnem,
                    width,
                    super::encode::Disp32Mem::Rip,
                    Reg(reg),
                ),
            };
            super::mem::record_pc_rel_fixup(
                code,
                out.cx.data_fixups,
                out.abs_addr_refs,
                field,
                d,
                total_disp,
                fcx,
            );
        }
    }
    Some(Ok(()))
}
