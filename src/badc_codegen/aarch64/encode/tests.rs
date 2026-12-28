//! Encoder tests. Expected byte sequences were cross-checked against
//! `clang -c -arch arm64` + `otool -d` on Apple Silicon -- if you
//! change a constant here, run the same trip and confirm.
//!
//! Bytes are read in the order they appear in `otool -d`, which is
//! the in-memory order (little-endian word).

use super::*;
use alloc::vec;

fn one(word: u32) -> [u8; 4] {
    word.to_le_bytes()
}

#[test]
fn tbz_and_tbnz_forms() {
    // tbz w4, #0, .+8; tbnz w4, #0, .+8; tbz x3, #40, .-4;
    // tbnz x0, #63, .+32764; tbz w30, #31, .-32768
    assert_eq!(enc_tbz(Reg(4), 0, 2).word, 0x3600_0044);
    assert_eq!(enc_tbnz(Reg(4), 0, 2).word, 0x3700_0044);
    assert_eq!(enc_tbz(Reg(3), 40, -1).word, 0xB647_FFE3);
    assert_eq!(enc_tbnz(Reg::X0, 63, 8191).word, 0xB7FB_FFE0);
    assert_eq!(enc_tbz(Reg(30), 31, -8192).word, 0x36FC_001E);
}

#[test]
fn movz_x0_42() {
    // movz x0, #42  ->  0xD2800540
    assert_eq!(enc_movz(Reg::X0, 42, 0).word, 0xD280_0540);
}

#[test]
fn byte_and_half_vector_loads_and_lane_widths() {
    // ushll v0.8h, v0.8b, #0; ushll v0.4s, v0.4h, #0; ushll v3.8h, v5.8b, #0;
    // xtn v0.8b, v0.8h; xtn v0.4h, v0.4s; xtn v3.8b, v5.8h
    assert_eq!(enc_uxtl(0, 0, 1).word, 0x2F08_A400);
    assert_eq!(enc_uxtl(0, 0, 2).word, 0x2F10_A400);
    assert_eq!(enc_uxtl(3, 5, 1).word, 0x2F08_A4A3);
    assert_eq!(enc_xtn(0, 0, 1).word, 0x0E21_2800);
    assert_eq!(enc_xtn(0, 0, 2).word, 0x0E61_2800);
    assert_eq!(enc_xtn(3, 5, 1).word, 0x0E21_28A3);
    // ldr b0, [x0]; ldr h0, [x0, #2]; str b1, [x3, #1]; str h1, [x3, #2];
    // ldur b0, [x0, #-1]; stur h1, [x3, #-2]
    assert_eq!(enc_ldr_bh_imm(1, 0, Reg::X0, 0).word, 0x3D40_0000);
    assert_eq!(enc_ldr_bh_imm(2, 0, Reg::X0, 2).word, 0x7D40_0400);
    assert_eq!(enc_str_bh_imm(1, 1, Reg(3), 1).word, 0x3D00_0461);
    assert_eq!(enc_str_bh_imm(2, 1, Reg(3), 2).word, 0x7D00_0461);
    assert_eq!(
        enc_mem(LDR_B, 0, Reg::X0, LDR_B.unscaled(-1)).word,
        0x3C5F_F000
    );
    assert_eq!(
        enc_mem(STR_H, 1, Reg(3), STR_H.unscaled(-2)).word,
        0x7C1F_E061
    );
}

#[test]
fn fp_immediate_forms() {
    // fmov d0, #1.0; fmov s0, #1.0; fmov d17, #-2.5; movi d3, #0
    assert_eq!(enc_fmov_imm(0, 0x70, false).word, 0x1E6E_1000);
    assert_eq!(enc_fmov_imm(0, 0x70, true).word, 0x1E2E_1000);
    assert_eq!(enc_fmov_imm(17, 0x84, false).word, 0x1E70_9011);
    assert_eq!(enc_movi_d_zero(3).word, 0x2F00_E403);
}

/// The immediate is found by pattern, so a float's pattern read as a
/// double's, or the reverse, has none; neither zero has one.
#[test]
fn fp_imm8_matches_the_pattern_of_its_own_precision() {
    assert_eq!(fp_imm8(1.0f64.to_bits(), false), Some(0x70));
    assert_eq!(fp_imm8(u64::from(1.0f32.to_bits()), true), Some(0x70));
    assert_eq!(fp_imm8(u64::from(1.0f32.to_bits()), false), None);
    assert_eq!(fp_imm8(1.0f64.to_bits() & 0xFFFF_FFFF, true), None);
    assert_eq!(fp_imm8((-2.5f64).to_bits(), false), Some(0x84));
    for single in [false, true] {
        assert_eq!(fp_imm8(0, single), None);
        let neg_zero = if single { 1 << 31 } else { 1 << 63 };
        assert_eq!(fp_imm8(neg_zero, single), None);
    }
    assert_eq!(fp_imm8(0.001f64.to_bits(), false), None);
    assert_eq!(fp_imm8(u64::from(0.1f32.to_bits()), true), None);
    for imm8 in 0..=u8::MAX {
        let d = f64::from_bits(vfp_expand_imm(imm8, false));
        let s = f32::from_bits(vfp_expand_imm(imm8, true) as u32);
        assert_eq!(d, f64::from(s), "imm8 {imm8:#x}");
    }
}

#[test]
fn rev_and_lsr32_forms() {
    // rev x0, x1 -> 0xDAC00C20; rev w2, w3 -> 0x5AC00862;
    // lsr w0, w0, #16 -> 0x53107C00
    assert_eq!(enc_rev64(Reg::X0, Reg(1)).word, 0xDAC0_0C20);
    assert_eq!(enc_rev32(Reg(2), Reg(3)).word, 0x5AC0_0862);
    assert_eq!(enc_lsr32_imm(Reg::X0, Reg::X0, 16).word, 0x5310_7C00);
}

#[test]
fn bit_count_forms() {
    assert_eq!(enc_clz32(Reg(1), Reg(2)).word, 0x5AC0_1041);
    assert_eq!(enc_clz(Reg(1), Reg(2)).word, 0xDAC0_1041);
    assert_eq!(enc_rbit32(Reg(1), Reg(2)).word, 0x5AC0_0041);
    assert_eq!(enc_rbit64(Reg(1), Reg(2)).word, 0xDAC0_0041);
    assert_eq!(enc_cnt_8b(16, 17).word, 0x0E20_5A30);
    assert_eq!(enc_addv_8b(16, 17).word, 0x0E31_BA30);
    assert_eq!(enc_fmov_s_to_w(Reg(1), 16).word, 0x1E26_0201);
    assert_eq!(enc_fmov_w_to_s(16, Reg(1)).word, 0x1E27_0030);
    let (r1, r2, r3) = (Reg(1), Reg(2), Reg(3));
    assert_eq!(enc_addsub_lsr(false, r1, r2, r3, 4, true).word, 0x8B43_1041);
    assert_eq!(
        enc_addsub_lsr(false, r1, r2, r3, 4, false).word,
        0x0B43_1041
    );
    assert_eq!(enc_addsub_lsr(true, r1, r2, r3, 1, true).word, 0xCB43_0441);
    assert_eq!(enc_addsub_lsr(true, r1, r2, r3, 1, false).word, 0x4B43_0441);
    assert_eq!(enc_mul32(r1, r2, r3).word, 0x1B03_7C41);
}

#[test]
fn movz_x0_abcd_lsl16() {
    // movz x0, #0xABCD, lsl #16  ->  0xD2B579A0
    assert_eq!(enc_movz(Reg::X0, 0xABCD, 1).word, 0xD2B5_79A0);
}

#[test]
fn movk_x0_1234_lsl32() {
    // movk x0, #0x1234, lsl #32  ->  0xF2C24680
    assert_eq!(enc_movk(Reg::X0, 0x1234, 2).word, 0xF2C2_4680);
}

#[test]
fn ins_vector_element_from_gpr() {
    // ins v0.b[0], w17 / v0.b[1], w17 / v3.b[7], w16
    assert_eq!(enc_ins_gen(0, 1, 0, Reg(17)).word, 0x4E01_1E20);
    assert_eq!(enc_ins_gen(0, 1, 1, Reg(17)).word, 0x4E03_1E20);
    assert_eq!(enc_ins_gen(3, 1, 7, Reg(16)).word, 0x4E0F_1E03);
    // ins v1.h[1], w17 / v2.s[1], w17 / v5.d[1], x9
    assert_eq!(enc_ins_gen(1, 2, 1, Reg(17)).word, 0x4E06_1E21);
    assert_eq!(enc_ins_gen(2, 4, 1, Reg(17)).word, 0x4E0C_1E22);
    assert_eq!(enc_ins_gen(5, 8, 1, Reg(9)).word, 0x4E18_1D25);
}

#[test]
fn umov_gpr_from_vector_element() {
    // umov w1, v0.b[15] / w5, v7.h[3] / w3, v2.s[2] / x0, v1.d[1]
    assert_eq!(enc_umov_gen(Reg(1), 0, 1, 15).word, 0x0E1F_3C01);
    assert_eq!(enc_umov_gen(Reg(5), 7, 2, 3).word, 0x0E0E_3CE5);
    assert_eq!(enc_umov_gen(Reg(3), 2, 4, 2).word, 0x0E14_3C43);
    assert_eq!(enc_umov_gen(Reg(0), 1, 8, 1).word, 0x4E18_3C20);
}

#[test]
fn smov_ins_and_dup_vector_elements() {
    // smov x2, v3.b[5] / x0, v1.h[7] / x9, v4.s[3]
    assert_eq!(enc_smov_gen(Reg(2), 3, 1, 5).word, 0x4E0B_2C62);
    assert_eq!(enc_smov_gen(Reg(0), 1, 2, 7).word, 0x4E1E_2C20);
    assert_eq!(enc_smov_gen(Reg(9), 4, 4, 3).word, 0x4E1C_2C89);
    // mov v1.s[2], v5.s[0] / v0.d[1], v7.d[0]
    assert_eq!(enc_ins_elem(1, 4, 2, 5).word, 0x6E14_04A1);
    assert_eq!(enc_ins_elem(0, 8, 1, 7).word, 0x6E18_04E0);
    // ld1 {v0.b}[15], [x2]; ld1 {v3.h}[6], [x1]; ld1 {v2.d}[1], [x3];
    // st1 {v0.s}[3], [x0]; st1 {v5.d}[1], [sp]
    assert_eq!(enc_ld1_st1_lane(true, 0, 1, 15, Reg(2)).word, 0x4D40_1C40);
    assert_eq!(enc_ld1_st1_lane(true, 3, 2, 6, Reg(1)).word, 0x4D40_5023);
    assert_eq!(enc_ld1_st1_lane(true, 2, 8, 1, Reg(3)).word, 0x4D40_8462);
    assert_eq!(enc_ld1_st1_lane(false, 0, 4, 3, Reg(0)).word, 0x4D00_9000);
    assert_eq!(enc_ld1_st1_lane(false, 5, 8, 1, Reg(31)).word, 0x4D00_87E5);
    // ror w0, w1, #2; rorv w0, w1, w2
    assert_eq!(enc_ror_imm_w(Reg(0), Reg(1), 2).word, 0x1381_0820);
    assert_eq!(enc_rorv_w(Reg(0), Reg(1), Reg(2)).word, 0x1AC2_2C20);
    // mov v1.d[1], v2.d[1]; zip1 v3.2d, v4.2d, v5.2d
    assert_eq!(enc_ins_elem_from(1, 8, 1, 2, 1).word, 0x6E18_4441);
    assert_eq!(enc_zip1_2d(3, 4, 5).word, 0x4EC5_3883);
    // mov s0, v2.s[3] / d6, v1.d[1]
    assert_eq!(enc_dup_elem_scalar(0, 2, 4, 3).word, 0x5E1C_0440);
    assert_eq!(enc_dup_elem_scalar(6, 1, 8, 1).word, 0x5E18_0426);
}

#[test]
fn ret_x30() {
    // ret  ->  0xD65F03C0
    assert_eq!(enc_ret(Reg::X30).word, 0xD65F_03C0);
}

#[test]
fn bl_backwards_one_insn() {
    // bl . - 4 (-1 instruction)  ->  0x97FFFFFF
    // (covers the "two's-complement masking is right" case)
    assert_eq!(enc_bl(-1).word, 0x97FF_FFFF);
}

#[test]
fn bl_backwards_four_insns() {
    // bl . - 16 (-4 instructions)  ->  0x97FFFFFC
    assert_eq!(enc_bl(-4).word, 0x97FF_FFFC);
}

#[test]
fn bl_forwards() {
    // bl . + 8 (+2 instructions)  ->  0x94000002
    assert_eq!(enc_bl(2).word, 0x9400_0002);
}

#[test]
fn stp_pre_fp_lr_minus_16() {
    // stp x29, x30, [sp, #-16]!  ->  0xA9BF7BFD
    assert_eq!(
        enc_stp_pre(Reg::X29, Reg::X30, Reg::SP, -16).word,
        0xA9BF_7BFD
    );
}

#[test]
fn ldp_post_fp_lr_plus_16() {
    // ldp x29, x30, [sp], #16  ->  0xA8C17BFD
    assert_eq!(
        enc_ldp_post(Reg::X29, Reg::X30, Reg::SP, 16).word,
        0xA8C1_7BFD
    );
}

/// The pair forms at both widths and the post-indexed narrow loads.
#[test]
fn pair_and_post_indexed_unit_forms() {
    let (x1, x2, x3) = (Reg(1), Reg(2), Reg(3));
    // ldp w1, w2, [x3, #8]; stp w1, w2, [x3, #-8]
    assert_eq!(enc_ldp_unit_off(4, x1, x2, x3, 8).word, 0x2941_0861);
    assert_eq!(enc_stp_unit_off(4, x1, x2, x3, -8).word, 0x293F_0861);
    // ldp x16, x17, [x1, #504]
    assert_eq!(
        enc_ldp_unit_off(8, Reg(16), Reg(17), x1, 504).word,
        0xA95F_C430
    );
    // ldp x1, x2, [x3], #16; stp x1, x2, [x3], #16
    assert_eq!(enc_ldp_unit_post(8, x1, x2, x3, 16).word, 0xA8C1_0861);
    assert_eq!(enc_stp_unit_post(8, x1, x2, x3, 16).word, 0xA881_0861);
    // ldp w1, w2, [x3], #8; stp w1, w2, [x3], #8
    assert_eq!(enc_ldp_unit_post(4, x1, x2, x3, 8).word, 0x28C1_0861);
    assert_eq!(enc_stp_unit_post(4, x1, x2, x3, 8).word, 0x2881_0861);
    // ldr w1, [x3], #4; ldrh w1, [x3], #2; ldrb w1, [x3], #1
    assert_eq!(enc_ldr_w_post(4, x1, x3, 4).word, 0xB840_4461);
    assert_eq!(enc_ldr_w_post(2, x1, x3, 2).word, 0x7840_2461);
    assert_eq!(enc_ldr_w_post(1, x1, x3, 1).word, 0x3840_1461);
}

#[test]
fn mov_x0_x19() {
    // mov x0, x19  =  orr x0, xzr, x19  ->  0xAA1303E0
    assert_eq!(enc_mov_reg(Reg::X0, Reg::X19).word, 0xAA13_03E0);
}

#[test]
fn emit_mov_reg_elides_self_move() {
    // mov x19, x19 -- the lowering wrapper drops the encoding,
    // since the target == source. Distinct registers still emit
    // the full 4-byte word.
    let mut code = CodeBuf::default();
    emit_mov_reg(&mut code, Reg::X19, Reg::X19);
    assert!(code.is_empty(), "self-mov should be elided");

    emit_mov_reg(&mut code, Reg::X0, Reg::X19);
    assert_eq!(code.len(), 4, "distinct-reg mov still emits");
    assert_eq!(&code[..], &one(enc_mov_reg(Reg::X0, Reg::X19).word));
}

#[test]
fn add_x29_sp_zero() {
    // add x29, sp, #0  ->  0x910003FD  (frame-pointer setup)
    assert_eq!(enc_add_imm(Reg::X29, Reg::SP, 0).word, 0x9100_03FD);
}

#[test]
fn sub_sp_sp_16() {
    // sub sp, sp, #16  ->  0xD10043FF  (one local slot, padded)
    assert_eq!(enc_sub_imm(Reg::SP, Reg::SP, 16).word, 0xD100_43FF);
}

#[test]
fn sub_sp_sp_32() {
    // sub sp, sp, #32  ->  0xD10083FF  (covers the 12-bit shift)
    assert_eq!(enc_sub_imm(Reg::SP, Reg::SP, 32).word, 0xD100_83FF);
}

/// `LDR Xt, [Xn, Xm, LSL #3]` -- Win64 TLS lookup uses this to
/// fetch `tls_array[_tls_index]`.
#[test]
fn ldr_x16_x16_x17_lsl3() {
    // ldr x16, [x16, x17, lsl #3]  ->  0xF8717A10
    assert_eq!(
        enc_ldr_reg_lsl3(Reg::X16, Reg::X16, Reg::X17, IndexExt::None).word,
        0xF871_7A10
    );
}

/// The unscaled register-offset byte forms (`S = 0`) of the scale-1
/// indexed accesses.
#[test]
fn byte_register_offset_forms() {
    let lsl = IndexExt::None;
    assert_eq!(enc_ldrb_reg(r(0), r(1), r(2), lsl).word, 0x3862_6820);
    assert_eq!(enc_ldrsb_reg(r(0), r(1), r(2), lsl).word, 0x38A2_6820);
    assert_eq!(enc_strb_reg(r(0), r(1), r(2), lsl).word, 0x3822_6820);
    assert_eq!(enc_ldrb_reg(r(30), r(29), r(17), lsl).word, 0x3871_6BBE);
    assert_eq!(enc_ldrsb_reg(r(9), r(16), r(28), lsl).word, 0x38BC_6A09);
    assert_eq!(enc_strb_reg(r(21), r(3), r(15), lsl).word, 0x382F_6875);
    assert_eq!(enc_q_reg(true, 2, r(10), r(1)).word, 0x3CE1_6942);
    assert_eq!(enc_q_reg(false, 2, r(6), r(1)).word, 0x3CA1_68C2);
}

/// The register-offset forms over a word index, every access size with
/// and without the scaling shift, and the extended-register add of the
/// spilled-operand store.
#[test]
fn word_index_forms() {
    use IndexExt::{Sxtw, Uxtw};
    assert_eq!(enc_ldr_reg_lsl3(r(0), r(1), r(2), Sxtw).word, 0xF862_D820);
    assert_eq!(enc_ldr_reg_lsl3(r(0), r(1), r(2), Uxtw).word, 0xF862_5820);
    assert_eq!(enc_ldrsw_reg_lsl2(r(3), r(4), r(5), Sxtw).word, 0xB8A5_D883);
    assert_eq!(enc_ldr32_reg_lsl2(r(3), r(4), r(5), Uxtw).word, 0xB865_5883);
    assert_eq!(enc_ldrsh_reg_lsl1(r(6), r(7), r(8), Sxtw).word, 0x78A8_D8E6);
    assert_eq!(enc_ldrh_reg_lsl1(r(6), r(7), r(8), Uxtw).word, 0x7868_58E6);
    assert_eq!(enc_ldrsb_reg(r(9), r(10), r(11), Sxtw).word, 0x38AB_C949);
    assert_eq!(enc_ldrb_reg(r(9), r(10), r(11), Uxtw).word, 0x386B_4949);
    assert_eq!(
        enc_str_reg_lsl3(r(12), r(13), r(14), Sxtw).word,
        0xF82E_D9AC
    );
    assert_eq!(
        enc_str32_reg_lsl2(r(15), r(16), r(17), Uxtw).word,
        0xB831_5A0F
    );
    assert_eq!(
        enc_strh_reg_lsl1(r(18), r(19), r(20), Sxtw).word,
        0x7834_DA72
    );
    assert_eq!(enc_strb_reg(r(21), r(22), r(23), Uxtw).word, 0x3837_4AD5);
    assert_eq!(enc_strb_reg(r(21), r(22), r(23), Sxtw).word, 0x3837_CAD5);
    assert_eq!(
        enc_add_index(r(16), r(16), r(17), Sxtw, 3).word,
        0x8B31_CE10
    );
    assert_eq!(enc_add_index(r(16), r(1), r(2), Uxtw, 2).word, 0x8B22_4830);
    assert_eq!(
        enc_add_index(r(16), r(16), r(17), Sxtw, 0).word,
        0x8B31_C210
    );
    assert_eq!(enc_add_index(r(0), r(29), r(30), Uxtw, 1).word, 0x8B3E_47A0);
    // A full-width index keeps the shifted-register add.
    assert_eq!(
        enc_add_index(r(16), r(16), r(17), IndexExt::None, 3).word,
        enc_add_reg_lsl(r(16), r(16), r(17), 3).word
    );
}

/// The shifted-register forms of the six base words, each shift kind,
/// and the widest amount.
#[test]
fn shifted_register_forms() {
    use RegShift::{Asr, Lsl, Lsr};
    let f = enc_rrr_shifted;
    assert_eq!(f(ORR_REG, r(0), r(1), r(0), Lsl, 16), 0xAA00_4020);
    assert_eq!(f(ADD_REG, r(0), r(0), r(1), Lsl, 2), 0x8B01_0800);
    assert_eq!(f(SUB_REG, r(0), r(0), r(1), Asr, 3), 0xCB81_0C00);
    assert_eq!(f(EOR_REG, r(0), r(0), r(1), Lsr, 7), 0xCA41_1C00);
    assert_eq!(f(AND_REG, r(0), r(0), r(1), Lsr, 7), 0x8A41_1C00);
    assert_eq!(f(BIC_REG, r(13), r(13), r(13), Asr, 63), 0x8AAD_FDAD);
    assert_eq!(f(ORR_REG, r(10), r(10), r(9), Lsr, 49), 0xAA49_C54A);
    assert_eq!(f(ADD_REG, r(2), r(3), r(4), Asr, 63), 0x8B84_FC62);
}

/// `LDR Wt, [Xn, #imm]` -- 32-bit unsigned-offset load. The
/// Win64 TLS lookup uses this to read the 4-byte `_tls_index`
/// slot.
#[test]
fn ldr_w17_x17_4() {
    // ldr w17, [x17, #4]  ->  0xB9400631
    assert_eq!(enc_ldr32_imm(Reg::X17, Reg::X17, 4).word, 0xB940_0631);
}

/// `LDR Xt, [X18, #0x58]` -- the Win64 TLS lookup pulls
/// `TEB->ThreadLocalStoragePointer` out of `[x18 + 0x58]`,
/// and the encoder needs to handle x18 as a base.
#[test]
fn ldr_x16_x18_0x58() {
    // ldr x16, [x18, #0x58]  ->  0xF9402E50
    assert_eq!(enc_ldr_imm(Reg::X16, Reg::X18, 0x58).word, 0xF940_2E50);
}

/// `MRS Xt, TPIDR_EL0` -- Linux/aarch64 TLS lookup reads the
/// per-thread pointer system register here.
#[test]
fn mrs_x19_tpidr_el0() {
    // mrs x19, tpidr_el0  ->  0xD53BD053
    assert_eq!(enc_mrs_tpidr_el0(Reg::X19).word, 0xD53B_D053);
}

// Encoder spot checks.

fn r(n: u8) -> Reg {
    Reg(n)
}

#[test]
fn arith_register_forms() {
    assert_eq!(enc_add_reg(r(0), r(1), r(2)).word, 0x8B02_0020);
    assert_eq!(enc_sub_reg(r(0), r(1), r(2)).word, 0xCB02_0020);
    assert_eq!(enc_and_reg(r(0), r(1), r(2)).word, 0x8A02_0020);
    assert_eq!(enc_orr_reg(r(0), r(1), r(2)).word, 0xAA02_0020);
    assert_eq!(enc_eor_reg(r(0), r(1), r(2)).word, 0xCA02_0020);
    assert_eq!(enc_mul(r(0), r(1), r(2)).word, 0x9B02_7C20);
    assert_eq!(enc_sdiv(r(0), r(1), r(2)).word, 0x9AC2_0C20);
    assert_eq!(enc_smulh(r(0), r(1), r(2)).word, 0x9B42_7C20);
    assert_eq!(enc_umulh(r(0), r(1), r(2)).word, 0x9BC2_7C20);
    assert_eq!(enc_msub(r(0), r(1), r(2), r(3)).word, 0x9B02_8C20);
    assert_eq!(enc_madd(r(0), r(1), r(2), r(3)).word, 0x9B02_0C20);
    assert_eq!(enc_lslv(r(0), r(1), r(2)).word, 0x9AC2_2020);
    assert_eq!(enc_asrv(r(0), r(1), r(2)).word, 0x9AC2_2820);
    assert_eq!(enc_lsrv(r(0), r(1), r(2)).word, 0x9AC2_2420);
}

#[test]
fn extended_register_forms_accept_sp() {
    // sub sp, sp, x16 / add sp, sp, x16 / add x0, sp, x0
    assert_eq!(enc_sub_ext_reg(Reg::SP, Reg::SP, r(16)).word, 0xCB30_63FF);
    assert_eq!(enc_add_ext_reg(Reg::SP, Reg::SP, r(16)).word, 0x8B30_63FF);
    assert_eq!(enc_add_ext_reg(r(0), Reg::SP, r(0)).word, 0x8B20_63E0);
}

#[test]
fn sp_restore_past_immediate_reach_uses_register_form() {
    // Tearing down a frame beyond the 24-bit immediate reach materializes
    // the byte count and applies it with the extended-register form rather
    // than truncating or refusing.
    let bytes = 20_000_016u32;
    assert!(!add_sub_imm24_in_range(bytes));
    let mut add = CodeBuf::default();
    emit_add_sp_imm_scratch(&mut add, bytes, Reg(16));
    let mut want = CodeBuf::default();
    load_imm64(&mut want, Reg(16), bytes as u64);
    emit(&mut want, enc_add_ext_reg(Reg::SP, Reg::SP, Reg(16)));
    assert_eq!(*add, *want);

    // In-reach counts keep the two-instruction immediate form.
    let mut small = CodeBuf::default();
    emit_add_sp_imm_scratch(&mut small, 0x11180, Reg(16));
    let mut want_small = CodeBuf::default();
    emit_add_sp_imm(&mut want_small, 0x11180);
    assert_eq!(*small, *want_small);
}

#[test]
fn cmp_and_cset() {
    // cmp x0, x1
    assert_eq!(enc_cmp_reg(r(0), r(1)).word, 0xEB01_001F);
    // cset x0, eq / ne / lt / gt / le / ge
    assert_eq!(enc_cset(r(0), Cond::Eq).word, 0x9A9F_17E0);
    assert_eq!(enc_cset(r(0), Cond::Ne).word, 0x9A9F_07E0);
    assert_eq!(enc_cset(r(0), Cond::Lt).word, 0x9A9F_A7E0);
    assert_eq!(enc_cset(r(0), Cond::Gt).word, 0x9A9F_D7E0);
    assert_eq!(enc_cset(r(0), Cond::Le).word, 0x9A9F_C7E0);
    assert_eq!(enc_cset(r(0), Cond::Ge).word, 0x9A9F_B7E0);
}

#[test]
fn compares_with_immediates() {
    let zr = Reg::XZR;
    // cmp x0, #4095; cmp x0, #16, lsl #12; cmp w1, #4095, lsl #12
    assert_eq!(enc_subs_imm(zr, r(0), 0xFFF).word, 0xF13F_FC1F);
    assert_eq!(enc_subs_imm(zr, r(0), 0x10000).word, 0xF140_401F);
    assert_eq!(enc_subs_imm_w(zr, r(1), 0xFFF000).word, 0x717F_FC3F);
    // cmn x2, #1, lsl #12; cmn w3, #4095
    assert_eq!(enc_adds_imm(zr, r(2), 0x1000).word, 0xB140_045F);
    assert_eq!(enc_adds_imm_w(zr, r(3), 0xFFF).word, 0x313F_FC7F);
    assert!(!is_addsub_imm(0x1001) && !is_addsub_imm(0x100_0000));
}

#[test]
fn pairs_of_vectors() {
    // ldp q0, q1, [x2, #32]; ldp q3, q4, [x5, #1008]; stp q30, q31, [sp, #-1024]
    assert_eq!(enc_q_pair_off(true, 0, 1, r(2), 32).word, 0xAD41_0440);
    assert_eq!(enc_q_pair_off(true, 3, 4, r(5), 1008).word, 0xAD5F_90A3);
    assert_eq!(
        enc_q_pair_off(false, 30, 31, Reg::SP, -1024).word,
        0xAD20_7FFE
    );
}

#[test]
fn branches() {
    // b . - 44 bytes (-11 instructions)  ->  0x17FFFFF5
    assert_eq!(enc_b(-11).word, 0x17FF_FFF5);
    // cbz x19, . - 48 (-12 instructions)
    assert_eq!(enc_cbz(Reg::X19, -12).word, 0xB4FF_FE93);
    // cbnz x19, . - 52 (-13 instructions)
    assert_eq!(enc_cbnz(Reg::X19, -13).word, 0xB5FF_FE73);
    // blr x16
    assert_eq!(enc_blr(r(16)).word, 0xD63F_0200);
}

#[test]
fn b_cond_encodings() {
    // b.eq .+0  ->  0x54000000
    assert_eq!(enc_b_cond(Cond::Eq, 0).word, 0x5400_0000);
    // b.ne .+0  ->  0x54000001
    assert_eq!(enc_b_cond(Cond::Ne, 0).word, 0x5400_0001);
    // b.lt .+0  ->  0x5400000B
    assert_eq!(enc_b_cond(Cond::Lt, 0).word, 0x5400_000B);
    // b.ge .+0  ->  0x5400000A
    assert_eq!(enc_b_cond(Cond::Ge, 0).word, 0x5400_000A);
    // b.gt .+0  ->  0x5400000C
    assert_eq!(enc_b_cond(Cond::Gt, 0).word, 0x5400_000C);
    // b.le .+0  ->  0x5400000D
    assert_eq!(enc_b_cond(Cond::Le, 0).word, 0x5400_000D);
    // b.ge . - 8 (-2 instructions)  ->  0x54FFFFCA
    assert_eq!(enc_b_cond(Cond::Ge, -2).word, 0x54FF_FFCA);
}

#[test]
fn cond_flip_round_trips() {
    for c in [
        Cond::Eq,
        Cond::Ne,
        Cond::Lt,
        Cond::Ge,
        Cond::Gt,
        Cond::Le,
        Cond::Mi,
        Cond::Pl,
        Cond::Vs,
        Cond::Vc,
    ] {
        assert_eq!(c.flip().flip(), c, "double flip should be identity");
        // The architectural inversion flips bit 0 of the encoding.
        assert_eq!(c.flip() as u32, (c as u32) ^ 1);
    }
    // Spot checks of the inversion semantics.
    assert_eq!(Cond::Eq.flip(), Cond::Ne);
    assert_eq!(Cond::Lt.flip(), Cond::Ge);
    assert_eq!(Cond::Gt.flip(), Cond::Le);
    assert_eq!(Cond::Mi.flip(), Cond::Pl);
    // cset w0, vs; csinc x0, x0, xzr, le
    assert_eq!(enc_cset(r(0), Cond::Vs).word, 0x9A9F_77E0);
    assert_eq!(enc_csinc(r(0), r(0), Reg::XZR, Cond::Le).word, 0x9A9F_D400);
}

#[test]
fn loads_stores_scaled() {
    assert_eq!(enc_ldr_imm(r(0), r(1), 16).word, 0xF940_0820);
    assert_eq!(enc_str_imm(r(0), r(1), 24).word, 0xF900_0C20);
    assert_eq!(enc_ldrb_imm(r(0), r(1), 1).word, 0x3940_0420);
    assert_eq!(enc_strb_imm(r(0), r(1), 2).word, 0x3900_0820);
}

#[test]
fn loads_stores_unscaled_negative() {
    // ldur x0, [x29, #-8]  ->  0xF85F83A0
    assert_eq!(enc_ldur(r(0), Reg::X29, -8).word, 0xF85F_83A0);
    // stur x0, [x29, #-16] ->  0xF81F03A0
    assert_eq!(enc_stur(r(0), Reg::X29, -16).word, 0xF81F_03A0);
}

#[test]
fn loads_stores_unscaled_simd() {
    // size 111100 opc 0 imm9 00 Rn Rt: D size 11 and S 10 with opc 01 / 00,
    // Q size 00 with opc 11 / 10.
    let ldur = |op: MemOp, rt: u8, rn: Reg, imm: i32| enc_mem(op, rt, rn, op.unscaled(imm)).word;
    assert_eq!(ldur(LDR_D, 0, Reg::X29, -16), 0xFC5F_03A0);
    assert_eq!(ldur(STR_D, 0, Reg::X29, -16), 0xFC1F_03A0);
    assert_eq!(ldur(LDR_D, 17, r(2), 255), 0xFC4F_F051);
    assert_eq!(ldur(STR_D, 31, Reg::SP, -256), 0xFC10_03FF);
    assert_eq!(ldur(LDR_S, 0, Reg::X29, -4), 0xBC5F_C3A0);
    assert_eq!(ldur(STR_S, 0, Reg::X29, -4), 0xBC1F_C3A0);
    assert_eq!(ldur(LDR_S, 3, r(4), -256), 0xBC50_0083);
    assert_eq!(ldur(STR_S, 5, Reg::SP, 1), 0xBC00_13E5);
    assert_eq!(ldur(LDR_Q, 0, Reg::X29, -16), 0x3CDF_03A0);
    assert_eq!(ldur(STR_Q, 0, Reg::X29, -16), 0x3C9F_03A0);
    assert_eq!(ldur(LDR_Q, 6, Reg::X16, -1), 0x3CDF_F206);
    assert_eq!(ldur(STR_Q, 7, Reg::X17, 255), 0x3C8F_F227);
}

#[test]
fn load_store_offset_takes_the_form_that_holds_it() {
    let at = |op: MemOp, rt: u8, rn: Reg, disp: i64| {
        op.offset(disp).map(|o| enc_mem(op, rt, rn, o).word)
    };
    assert_eq!(at(LDR_D, 2, r(3), 32760), Some(0xFD7F_FC62));
    assert_eq!(at(STR_S, 4, r(5), 16380), Some(0xBD3F_FCA4));
    assert_eq!(at(LDR_Q, 1, r(2), 16), Some(0x3DC0_0441));
    assert_eq!(at(STR_Q, 3, r(4), 65520), Some(0x3DBF_FC83));
    assert_eq!(at(LDRB, 1, r(0), 3), Some(0x3940_0C01));
    assert_eq!(at(LDR_X, 1, r(0), 3), Some(0xF840_3001));
    assert_eq!(at(LDR_X, 0, Reg::X29, -8), Some(0xF85F_83A0));
    assert_eq!(at(LDRB, 0, r(0), 8192), None);
    assert_eq!(at(LDRH, 0, r(0), 40000), None);
    assert_eq!(at(LDR_W, 0, r(0), 40004), None);
    assert_eq!(at(LDR_X, 0, r(0), 32768), None);
    assert_eq!(at(LDR_X, 0, r(0), 257), None);
    assert_eq!(at(STR_D, 0, Reg::X29, -257), None);
}

#[test]
#[should_panic(expected = "outside the scaled 12-bit form")]
fn scaled_form_refuses_an_offset_past_its_reach() {
    enc_ldrb_imm(r(0), r(0), 8192);
}

#[test]
#[should_panic(expected = "outside the unscaled 9-bit form")]
fn unscaled_form_refuses_an_offset_past_its_reach() {
    enc_stur(r(0), Reg::X29, -257);
}

#[test]
fn pre_post_indexed_for_vm_stack() {
    // str x19, [sp, #-16]!  ->  0xF81F0FF3
    assert_eq!(enc_str_pre(Reg::X19, Reg::SP, -16).word, 0xF81F_0FF3);
    // ldr x19, [sp], #16    ->  0xF84107F3
    assert_eq!(enc_ldr_post(Reg::X19, Reg::SP, 16).word, 0xF841_07F3);
}

#[test]
fn adrp_zero_offset() {
    // adrp x0, .  ->  0x90000000
    assert_eq!(enc_adrp(r(0), 0).word, 0x9000_0000);
}

#[test]
fn emit_writes_little_endian() {
    let mut code = CodeBuf::default();
    emit(&mut code, insn!(0xDEAD_BEEF, "udf", []));
    assert_eq!(*code, vec![0xEF, 0xBE, 0xAD, 0xDE]);
}

#[test]
fn load_imm64_zero_uses_one_movz() {
    let mut code = CodeBuf::default();
    load_imm64(&mut code, Reg::X0, 0);
    assert_eq!(code.len(), 4);
    assert_eq!(&code[..], &one(enc_movz(Reg::X0, 0, 0).word));
}

#[test]
fn load_imm64_small_uses_one_movz() {
    let mut code = CodeBuf::default();
    load_imm64(&mut code, Reg::X0, 42);
    assert_eq!(code.len(), 4);
    assert_eq!(&code[..], &one(enc_movz(Reg::X0, 42, 0).word));
}

#[test]
fn load_imm64_high_lane_starts_at_movz() {
    // value 0x1234_0000 -- only one non-zero lane (lane 1). The
    // sequence should be a single `movz xN, #0x1234, lsl #16`,
    // not `movz #0; movk #0x1234, lsl #16`.
    let mut code = CodeBuf::default();
    load_imm64(&mut code, Reg::X0, 0x1234_0000);
    assert_eq!(code.len(), 4);
    assert_eq!(&code[..], &one(enc_movz(Reg::X0, 0x1234, 1).word));
}

#[test]
fn load_imm64_full_64bit_uses_movz_plus_three_movk() {
    // value with all four lanes non-zero -- 4 instructions.
    let v: u64 = 0xAAAA_BBBB_CCCC_DDDD;
    let mut code = CodeBuf::default();
    load_imm64(&mut code, Reg::X1, v);
    assert_eq!(code.len(), 16);
    let want = [
        enc_movz(Reg::X1, 0xDDDD, 0).word,
        enc_movk(Reg::X1, 0xCCCC, 1).word,
        enc_movk(Reg::X1, 0xBBBB, 2).word,
        enc_movk(Reg::X1, 0xAAAA, 3).word,
    ];
    for (i, w) in want.iter().enumerate() {
        let off = i * 4;
        assert_eq!(&code[off..off + 4], &one(*w));
    }
}

/// The value a load sequence leaves in `rd`; `None` for another word or register.
fn run_loads(code: &[u8], rd: Reg) -> Option<u64> {
    let mut x = 0u64;
    for w in code
        .chunks(4)
        .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
    {
        let (hw, imm) = (((w >> 21) & 3) * 16, u64::from((w >> 5) & 0xFFFF));
        if w & 0x1F != rd.0 as u32 {
            return None;
        }
        x = match w & 0xFF80_0000 {
            0xD280_0000 => imm << hw,
            0x9280_0000 => !(imm << hw),
            0xF280_0000 => (x & !(0xFFFF << hw)) | (imm << hw),
            _ if w & 0xFF80_03E0 == 0xB200_03E0 => decode_logical_imm((w >> 10) & 0x1FFF, true)?,
            _ => return None,
        };
    }
    Some(x)
}

#[test]
fn load_imm64_takes_the_shortest_form() {
    let fills = [0u64, 0xFFFF, 0x1234, 0x8000];
    let mut values: Vec<u64> = (0..256u32)
        .map(|i| {
            (0..4).fold(0, |v, hw| {
                v | fills[((i >> (2 * hw)) & 3) as usize] << (16 * hw)
            })
        })
        .collect();
    values.extend([
        0xF0F0_F0F0_F0F0_F0F0,
        0xFFFF_FFFF_FFFF_FFF0,
        0x7FFF_FFFF_FFFF_FFFF,
    ]);
    values.extend([
        0x0000_FFFF_FFFF_0000,
        0x5555_5555_5555_5555,
        0x0FF0_0000_0000_0000,
    ]);
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    values.extend((0..512).map(|_| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        seed
    }));
    for value in values {
        let mut code = CodeBuf::default();
        load_imm64(&mut code, Reg(9), value);
        assert_eq!(run_loads(&code, Reg(9)), Some(value), "{value:#x}");
        let n = (code.len() / 4) as u32;
        assert_eq!(n, imm64_insts(value), "{value:#x}");
        let lanes = |v: u64| {
            (0..4)
                .filter(|i| (v >> (i * 16)) & 0xFFFF != 0)
                .count()
                .max(1)
        };
        let bound = if encode_logical_imm(value, true).is_some() {
            1
        } else {
            4
        };
        assert_eq!(
            n as usize,
            lanes(value).min(lanes(!value)).min(bound),
            "{value:#x}"
        );
    }
    // One instruction prefers `movz`, then `movn`, then `orr`.
    let first = |value| {
        let mut code = CodeBuf::default();
        load_imm64(&mut code, Reg(9), value);
        u32::from_le_bytes(code[..4].try_into().unwrap())
    };
    assert_eq!(first(0xFF00), enc_movz(Reg(9), 0xFF00, 0).word);
    assert_eq!(first(!0xF), enc_movn(Reg(9), 0xF, 0).word);
    assert_eq!(first(0xFF00_FF00_FF00_FF00) & 0xFF80_03FF, 0xB200_03E9);
    assert_eq!(first(u64::MAX), enc_movn(Reg(9), 0, 0).word);
}

#[test]
fn fma_three_source_encodings() {
    // fmadd d0, d0, d1, d2  (a*b + c)
    assert_eq!(enc_fma(0, 0, 1, 2, false, false, false).word, 0x1F41_0800);
    // fnmsub d0, d0, d1, d2  (a*b - c)
    assert_eq!(enc_fma(0, 0, 1, 2, false, false, true).word, 0x1F61_8800);
    // fmsub d0, d0, d1, d2  (c - a*b)
    assert_eq!(enc_fma(0, 0, 1, 2, false, true, false).word, 0x1F41_8800);
    // fnmadd d0, d0, d1, d2  (-a*b - c)
    assert_eq!(enc_fma(0, 0, 1, 2, false, true, true).word, 0x1F61_0800);
    // Single-precision clears the type bit: fmadd s0, s0, s1, s2
    assert_eq!(enc_fma(0, 0, 1, 2, true, false, false).word, 0x1F01_0800);
}

#[test]
fn load_imm64_skips_middle_zero_lane() {
    // 0x1111_0000_2222 -- lane 0 = 0x2222, lane 1 = 0, lane 2 = 0x1111.
    // The middle zero lane would clobber the bottom if we emitted a
    // `movk #0, lsl #16`, so it MUST be skipped.
    let mut code = CodeBuf::default();
    load_imm64(&mut code, Reg::X0, 0x1111_0000_2222);
    assert_eq!(code.len(), 8);
    let want = [
        enc_movz(Reg::X0, 0x2222, 0).word,
        enc_movk(Reg::X0, 0x1111, 2).word,
    ];
    for (i, w) in want.iter().enumerate() {
        let off = i * 4;
        assert_eq!(&code[off..off + 4], &one(*w));
    }
}

// The LSE and RCpc encodings below were cross-checked against
// `clang -target aarch64-linux-gnu -march=armv8.4-a -c` + `objdump -d`.
#[test]
fn lse_rmw_orders_widths_and_operations() {
    let lse = |op, acq, rel, s, t, n, w| enc_lse(op, acq, rel, Reg(s), Reg(t), Reg(n), w).word;
    // ldadd / ldadda / ldaddl / ldaddal x1, x0, [x0]
    assert_eq!(lse(LseOp::Add, false, false, 1, 0, 0, 8), 0xF821_0000);
    assert_eq!(lse(LseOp::Add, true, false, 1, 0, 0, 8), 0xF8A1_0000);
    assert_eq!(lse(LseOp::Add, false, true, 1, 0, 0, 8), 0xF861_0000);
    assert_eq!(lse(LseOp::Add, true, true, 1, 0, 0, 8), 0xF8E1_0000);
    // ldaddalb / ldaddalh / ldaddal w3, w4, [x5]
    assert_eq!(lse(LseOp::Add, true, true, 3, 4, 5, 1), 0x38E3_00A4);
    assert_eq!(lse(LseOp::Add, true, true, 3, 4, 5, 2), 0x78E3_00A4);
    assert_eq!(lse(LseOp::Add, true, true, 3, 4, 5, 4), 0xB8E3_00A4);
    // ldclral / ldeoral / ldsetal / swpal x9, x10, [x11]
    assert_eq!(lse(LseOp::Clr, true, true, 9, 10, 11, 8), 0xF8E9_116A);
    assert_eq!(lse(LseOp::Eor, true, true, 9, 10, 11, 8), 0xF8E9_216A);
    assert_eq!(lse(LseOp::Set, true, true, 9, 10, 11, 8), 0xF8E9_316A);
    assert_eq!(lse(LseOp::Swp, true, true, 9, 10, 11, 8), 0xF8E9_816A);
    // ldsmaxb, ldsminah, ldumaxl, lduminal and the release store alias.
    assert_eq!(lse(LseOp::Smax, false, false, 9, 10, 11, 1), 0x3829_416A);
    assert_eq!(lse(LseOp::Smin, true, false, 9, 10, 11, 2), 0x78A9_516A);
    assert_eq!(lse(LseOp::Umax, false, true, 9, 10, 11, 4), 0xB869_616A);
    assert_eq!(lse(LseOp::Umin, true, true, 9, 10, 11, 8), 0xF8E9_716A);
    assert_eq!(lse(LseOp::Smin, false, true, 9, 31, 11, 4), 0xB869_517F);
    // swpb / swpah w9, w10, [x11]; swpl w9, w10, [sp]
    assert_eq!(lse(LseOp::Swp, false, false, 9, 10, 11, 1), 0x3829_816A);
    assert_eq!(lse(LseOp::Swp, true, false, 9, 10, 11, 2), 0x78A9_816A);
    assert_eq!(lse(LseOp::Swp, false, true, 9, 10, 31, 4), 0xB869_83EA);
    // stadd x1, [x0] / staddl w1, [x2]: the zero register as Rt.
    assert_eq!(lse(LseOp::Add, false, false, 1, 31, 0, 8), 0xF821_001F);
    assert_eq!(lse(LseOp::Add, false, true, 1, 31, 2, 4), 0xB861_005F);
}

#[test]
fn cas_orders_and_widths() {
    let cas = |acq, rel, s, t, n, w| enc_cas(acq, rel, Reg(s), Reg(t), Reg(n), w).word;
    // cas / casa / casl / casal x8, x2, [x0]
    assert_eq!(cas(false, false, 8, 2, 0, 8), 0xC8A8_7C02);
    assert_eq!(cas(true, false, 8, 2, 0, 8), 0xC8E8_7C02);
    assert_eq!(cas(false, true, 8, 2, 0, 8), 0xC8A8_FC02);
    assert_eq!(cas(true, true, 8, 2, 0, 8), 0xC8E8_FC02);
    // casalb / casalh / casal w8, w2, [x0]; casb w17, w16, [x15]
    assert_eq!(cas(true, true, 8, 2, 0, 1), 0x08E8_FC02);
    assert_eq!(cas(true, true, 8, 2, 0, 2), 0x48E8_FC02);
    assert_eq!(cas(true, true, 8, 2, 0, 4), 0x88E8_FC02);
    assert_eq!(cas(false, false, 17, 16, 15, 1), 0x08B1_7DF0);
}

#[test]
fn ldapr_widths() {
    assert_eq!(enc_ldapr(Reg(0), Reg(0), 8).word, 0xF8BF_C000);
    assert_eq!(enc_ldapr(Reg(1), Reg(2), 4).word, 0xB8BF_C041);
    assert_eq!(enc_ldapr(Reg(1), Reg(2), 2).word, 0x78BF_C041);
    assert_eq!(enc_ldapr(Reg(1), Reg(2), 1).word, 0x38BF_C041);
    assert_eq!(enc_ldapr(Reg(3), Reg(31), 8).word, 0xF8BF_C3E3);
}

// Cross-checked against `clang -c` + `otool -t` (aarch64):
//   ccmp x11,x13,#0,eq=fa4d0160
#[test]
fn ccmp_register() {
    assert_eq!(enc_ccmp(Reg(11), Reg(13), 0, Cond::Eq).word, 0xFA4D_0160);
}

// Cross-checked the same way:
//   ldp x1,x2,[x3]=a9400861   stp x1,x2,[x3]=a9000861
#[test]
fn ldp_stp_zero_offset() {
    assert_eq!(enc_ldp_off(Reg(1), Reg(2), Reg(3), 0).word, 0xA940_0861);
    assert_eq!(enc_stp_off(Reg(1), Reg(2), Reg(3), 0).word, 0xA900_0861);
}

/// DecodeBitMasks over a logical-immediate field; `None` when reserved.
fn decode_logical_imm(field: u32, is64: bool) -> Option<u64> {
    let (n, immr, imms) = (field >> 12, (field >> 6) & 0x3F, field & 0x3F);
    let top = (n << 6) | (!imms & 0x3F);
    if (!is64 && n != 0) || top < 2 {
        return None;
    }
    let len = 31 - top.leading_zeros();
    let levels = (1 << len) - 1;
    let (s, r, esize) = (imms & levels, immr & levels, 1u32 << len);
    if s == levels {
        return None;
    }
    let ones = (1u64 << (s + 1)) - 1;
    let elem = ((ones >> r) | (ones << ((esize - r) % esize))) & (u64::MAX >> (64 - esize));
    let width = if is64 { 64 } else { 32 };
    Some((0..width / esize).fold(0, |v, k| v | (elem << (k * esize))))
}

#[test]
fn logical_immediates_round_trip() {
    // Every run, rotation and element size: 5334 64-bit and 1302 32-bit values.
    for (is64, width, count) in [(true, 64u32, 5334), (false, 32, 1302)] {
        let mut all = alloc::collections::BTreeSet::new();
        for esize in [2u32, 4, 8, 16, 32, 64].into_iter().filter(|&e| e <= width) {
            let emask = u64::MAX >> (64 - esize);
            for run in 1..esize {
                let ones = (1u64 << run) - 1;
                for rot in 0..esize {
                    let elem = ((ones << rot) | (ones >> ((esize - rot) % esize))) & emask;
                    let value = (0..width / esize).fold(0, |v, k| v | (elem << (k * esize)));
                    let field = encode_logical_imm(value, is64);
                    let back = field.and_then(|f| decode_logical_imm(f, is64));
                    assert_eq!(back, Some(value), "{value:#x}");
                    all.insert(value);
                }
            }
        }
        assert_eq!(all.len(), count);
        // A replicated 16-bit element, zero and all ones included, encodes iff a run.
        for e in 0..=u64::from(u16::MAX) {
            let value = (0..width / 16).fold(0, |v, k| v | (e << (k * 16)));
            let taken = encode_logical_imm(value, is64).is_some();
            assert_eq!(taken, all.contains(&value), "{value:#x}");
        }
        for value in [
            0x1234_5678,
            0x8000_0002,
            0x0F0F_0F0E,
            0xFFFF_0000_FFFE,
            0x5555_5555_5555_5554,
            0x8000_0000_0000_0002,
        ] {
            assert_eq!(encode_logical_imm(value, is64), None, "{value:#x}");
        }
    }
    // The 32-bit form reads the low word under a zero or all-ones high word.
    let low = encode_logical_imm(0xFFFF_FFF0, false);
    assert!(low.is_some());
    assert_eq!(encode_logical_imm(0xFFFF_FFFF_FFFF_FFF0, false), low);
    assert_eq!(encode_logical_imm(0x1_0000_000F, false), None);
}

#[test]
fn logical_immediate_words() {
    use super::super::table::{Opnd, encode};
    // and x0, x1, #0xff; orr w5, w6, #0x1; eor x2, x3, #1 << 63; and sp, x16, #-16.
    let and = enc_logical_imm(LogicalOp::And, true, Reg(0), Reg(1), 0xFF).map(|i| i.word);
    assert_eq!(and, Some(0x9240_1C20));
    let orr = enc_logical_imm(LogicalOp::Orr, false, Reg(5), Reg(6), 1).map(|i| i.word);
    assert_eq!(orr, Some(0x3200_00C5));
    let eor = enc_logical_imm(LogicalOp::Eor, true, Reg(2), Reg(3), 1 << 63).map(|i| i.word);
    assert_eq!(eor, Some(0xD241_0062));
    assert_eq!(enc_and_align_down(Reg::SP, Reg(16), 4).word, 0x927C_EE1F);
    assert_eq!(
        enc_logical_imm(LogicalOp::And, true, Reg(0), Reg(1), 0x1234).map(|i| i.word),
        None
    );
    // Each form packs the word the assembler catalog does.
    let reg = |num, is64| Opnd::Reg {
        num,
        is64,
        sp: false,
    };
    let ops = [
        (LogicalOp::And, "and"),
        (LogicalOp::Orr, "orr"),
        (LogicalOp::Eor, "eor"),
    ];
    for (op, mnemonic) in ops {
        for (is64, value) in [
            (true, 0xFFu64),
            (true, 0xF0F0_F0F0_F0F0_F0F0),
            (false, 0x0F0F_0F0F),
            (false, 0x8000_0001),
        ] {
            let args = [reg(9, is64), reg(20, is64), Opnd::Imm(value as i64)];
            let want = encode(mnemonic, &args).ok();
            let got = enc_logical_imm(op, is64, Reg(9), Reg(20), value).map(|i| i.word);
            assert_eq!(got, want, "{mnemonic} {value:#x}");
        }
    }
}

/// Words from LLVM's assembler.
#[test]
fn csel_and_fcsel() {
    assert_eq!(enc_csel(Reg(1), Reg(2), Reg(3), Cond::Ne).word, 0x9A83_1041);
    assert_eq!(
        enc_csel(Reg(30), Reg(0), Reg(29), Cond::Lt).word,
        0x9A9D_B01E
    );
    assert_eq!(enc_fcsel(1, 2, 3, Cond::Ne, false).word, 0x1E63_1C41);
    assert_eq!(enc_fcsel(4, 5, 6, Cond::Gt, true).word, 0x1E26_CCA4);
    assert_eq!(
        enc_csinc(Reg(1), Reg(2), Reg(3), Cond::Ne).word,
        0x9A83_1441
    );
    // `cinc x5, x6, lt`.
    assert_eq!(
        enc_csinc(Reg(5), Reg(6), Reg(6), Cond::Ge).word,
        0x9A86_A4C5
    );
}

/// Words from clang's integrated assembler (`-march=armv8.4-a`).
#[test]
fn indexed_and_ordered_forms_match_the_reference_assembler() {
    let r = Reg;
    let rows = [
        (enc_str_w_post(1, r(3), r(4), 1), 0x3800_1483),
        (enc_str_w_post(2, r(3), r(4), 2), 0x7800_2483),
        (enc_str_w_post(4, r(3), r(4), -4), 0xB81F_C483),
        (enc_ldr_d_post(9, Reg::SP, 16), 0xFC41_07E9),
        (enc_str_d_pre(9, Reg::SP, -16), 0xFC1F_0FE9),
        (enc_str_pre(r(19), Reg::SP, -32), 0xF81E_0FF3),
        (enc_casp(false, false, r(0), r(2), r(5)), 0x4820_7CA2),
        (enc_casp(true, true, r(4), r(6), r(9)), 0x4864_FD26),
        (enc_ldar(r(1), r(2), 8), 0xC8DF_FC41),
        (enc_ldar(r(1), r(2), 1), 0x08DF_FC41),
        (enc_stlr(r(1), r(2), 4), 0x889F_FC41),
        (enc_stlr(r(1), r(2), 2), 0x489F_FC41),
    ];
    for (i, (insn, want)) in rows.into_iter().enumerate() {
        assert_eq!(insn.word, want, "row {i}: {:#010x}", insn.word);
    }
}
