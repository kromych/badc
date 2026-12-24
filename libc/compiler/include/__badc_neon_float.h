/* Floating vectors. The float64x1_t arithmetic is the scalar d-register
 * instruction; its compares and integer conversions are C on the one lane.
 * ARITH2 and ARITH1 call the rows of `stem`. */
#define __BADC_NEON_ARITH2(op, stem)                                      \
    __BADC_NEON_B2(op##_f32, float32x2_t, float32x2_t, float32x2_t, s, stem, stem, 2s) \
    __BADC_NEON_B2(op##q_f32, float32x4_t, float32x4_t, float32x4_t, s, stem, stem, 4s) \
    __BADC_NEON_B2(op##q_f64, float64x2_t, float64x2_t, float64x2_t, s, stem, stem, 2d) \
    __BADC_NEON_B2(op##_f64, float64x1_t, float64x1_t, float64x1_t, s, stem, stem, d)
#define __BADC_NEON_ARITH1(op, stem)                                      \
    __BADC_NEON_B1(op##_f32, float32x2_t, float32x2_t, s, stem, stem, 2s) \
    __BADC_NEON_B1(op##q_f32, float32x4_t, float32x4_t, s, stem, stem, 4s) \
    __BADC_NEON_B1(op##q_f64, float64x2_t, float64x2_t, s, stem, stem, 2d) \
    __BADC_NEON_B1(op##_f64, float64x1_t, float64x1_t, s, stem, stem, d)
/* A compare, operands in B's order; C on the one lane of float64x1_t. */
#define __BADC_NEON_CMP(op, B, stem, rel)                                 \
    B(op##_f32, uint32x2_t, float32x2_t, float32x2_t, s, stem, stem, 2s)  \
    B(op##q_f32, uint32x4_t, float32x4_t, float32x4_t, s, stem, stem, 4s) \
    B(op##q_f64, uint64x2_t, float64x2_t, float64x2_t, s, stem, stem, 2d) \
    __BADC_INTRIN uint64x1_t op##_f64(float64x1_t __a, float64x1_t __b) { \
        return (uint64x1_t){-(uint64_t)(__a[0] rel __b[0])};              \
    }

__BADC_NEON_ARITH2(vadd, __builtin_neon_fadd)
__BADC_NEON_ARITH2(vsub, __builtin_neon_fsub)
__BADC_NEON_ARITH2(vmul, __builtin_neon_fmul)
__BADC_NEON_ARITH2(vdiv, __builtin_neon_fdiv)
__BADC_NEON_ARITH2(vmax, __builtin_neon_fmax)
__BADC_NEON_ARITH2(vmin, __builtin_neon_fmin)
__BADC_NEON_ARITH1(vabs, __builtin_neon_fabs)
__BADC_NEON_ARITH1(vneg, __builtin_neon_fneg)
__BADC_NEON_ARITH1(vsqrt, __builtin_neon_fsqrt)

/* The reciprocal and reciprocal square root estimates, and their
 * Newton-Raphson steps: vrecps is 2 - a * b, vrsqrts (3 - a * b) / 2. The
 * scalar forms are lane 0 of the vector ones; the u32 estimates read each
 * lane as a fraction below 1. */
__BADC_NEON_ARITH1(vrecpe, __builtin_neon_frecpe)
__BADC_NEON_ARITH1(vrsqrte, __builtin_neon_frsqrte)
__BADC_NEON_ARITH2(vrecps, __builtin_neon_frecps)
__BADC_NEON_ARITH2(vrsqrts, __builtin_neon_frsqrts)
#define __BADC_NEON_EST_SCALAR(op)                                        \
    __BADC_INTRIN float32_t op##s_f32(float32_t __a) { return op##_f32((float32x2_t){__a})[0]; } \
    __BADC_INTRIN float64_t op##d_f64(float64_t __a) { return op##_f64((float64x1_t){__a})[0]; }
#define __BADC_NEON_STEP_SCALAR(op)                                       \
    __BADC_INTRIN float32_t op##s_f32(float32_t __a, float32_t __b) {     \
        return op##_f32((float32x2_t){__a}, (float32x2_t){__b})[0];       \
    }                                                                     \
    __BADC_INTRIN float64_t op##d_f64(float64_t __a, float64_t __b) {     \
        return op##_f64((float64x1_t){__a}, (float64x1_t){__b})[0];       \
    }
__BADC_NEON_EST_SCALAR(vrecpe)
__BADC_NEON_EST_SCALAR(vrsqrte)
__BADC_NEON_STEP_SCALAR(vrecps)
__BADC_NEON_STEP_SCALAR(vrsqrts)

/* The floating absolute difference |a - b|, fmaxnm and fminnm (a lone
 * quiet NaN loses), and fmulx (infinity times zero is 2); the scalar forms
 * are lane 0 of the vector ones. */
__BADC_NEON_ARITH2(vabd, __builtin_neon_fabd)
__BADC_NEON_ARITH2(vmaxnm, __builtin_neon_fmaxnm)
__BADC_NEON_ARITH2(vminnm, __builtin_neon_fminnm)
__BADC_NEON_ARITH2(vmulx, __builtin_neon_fmulx)
__BADC_NEON_STEP_SCALAR(vabd)
__BADC_NEON_STEP_SCALAR(vmulx)

/* Rounding to an integral value: toward zero (vrnd), to nearest with ties
 * to even (vrndn) or away (vrnda), toward -infinity (vrndm) or +infinity
 * (vrndp), and in the current direction raising inexact (vrndx) or not
 * (vrndi). vrnd32 and vrnd64 round toward zero (z) or in the current
 * direction (x) to a value an integer of that width holds, its minimum
 * for a NaN, an infinity or a value out of range. */
__BADC_NEON_ARITH1(vrnd, __builtin_neon_frintz)
__BADC_NEON_ARITH1(vrndn, __builtin_neon_frintn)
__BADC_NEON_ARITH1(vrnda, __builtin_neon_frinta)
__BADC_NEON_ARITH1(vrndm, __builtin_neon_frintm)
__BADC_NEON_ARITH1(vrndp, __builtin_neon_frintp)
__BADC_NEON_ARITH1(vrndx, __builtin_neon_frintx)
__BADC_NEON_ARITH1(vrndi, __builtin_neon_frinti)
__BADC_NEON_ARITH1(vrnd32z, __builtin_neon_frint32z)
__BADC_NEON_ARITH1(vrnd32x, __builtin_neon_frint32x)
__BADC_NEON_ARITH1(vrnd64z, __builtin_neon_frint64z)
__BADC_NEON_ARITH1(vrnd64x, __builtin_neon_frint64x)
__BADC_INTRIN float32_t vrndns_f32(float32_t __a) { return vrndn_f32((float32x2_t){__a})[0]; }

/* Pairwise: the pairs of the first operand, then of the second. A scalar
 * pairwise or across-lane form is lane 0 of the pairwise one of the vector
 * with itself; vaddvq_f32 adds the pairs' sums, and vmaxvq_f32 and its
 * kin are one reduction. */
#define __BADC_NEON_FPAIR(op, stem, d64)                                  \
    __BADC_NEON_B2(op##_f32, float32x2_t, float32x2_t, float32x2_t, s, stem, stem, 2s) \
    __BADC_NEON_B2(op##q_f32, float32x4_t, float32x4_t, float32x4_t, s, stem, stem, 4s) \
    __BADC_NEON_B2(op##q_f64, float64x2_t, float64x2_t, float64x2_t, s, stem, stem, 2d) \
    __BADC_INTRIN float32_t op##s_f32(float32x2_t __a) { return op##_f32(__a, __a)[0]; } \
    __BADC_INTRIN float64_t d64(float64x2_t __a) { return op##q_f64(__a, __a)[0]; }
__BADC_NEON_FPAIR(vpadd, __builtin_neon_faddp, vpaddd_f64)
__BADC_NEON_FPAIR(vpmax, __builtin_neon_fmaxp, vpmaxqd_f64)
__BADC_NEON_FPAIR(vpmin, __builtin_neon_fminp, vpminqd_f64)
__BADC_NEON_FPAIR(vpmaxnm, __builtin_neon_fmaxnmp, vpmaxnmqd_f64)
__BADC_NEON_FPAIR(vpminnm, __builtin_neon_fminnmp, vpminnmqd_f64)
#define __BADC_NEON_FACROSS(op, pair, stem)                               \
    __BADC_INTRIN float32_t op##_f32(float32x2_t __a) { return pair##_f32(__a, __a)[0]; } \
    __BADC_INTRIN float32_t op##q_f32(float32x4_t __a) { return __builtin_neon_##stem##_4s(__a)[0]; } \
    __BADC_INTRIN float64_t op##q_f64(float64x2_t __a) { return pair##q_f64(__a, __a)[0]; }
__BADC_NEON_FACROSS(vmaxv, vpmax, fmaxv)
__BADC_NEON_FACROSS(vminv, vpmin, fminv)
__BADC_NEON_FACROSS(vmaxnmv, vpmaxnm, fmaxnmv)
__BADC_NEON_FACROSS(vminnmv, vpminnm, fminnmv)
__BADC_INTRIN float32_t vaddv_f32(float32x2_t __a) { return vpadds_f32(__a); }
__BADC_INTRIN float32_t vaddvq_f32(float32x4_t __a) {
    return vpadds_f32(vget_low_f32(vpaddq_f32(__a, __a)));
}
__BADC_INTRIN float64_t vaddvq_f64(float64x2_t __a) { return vpaddd_f64(__a); }
__BADC_NEON_B1(vrecpe_u32, uint32x2_t, uint32x2_t, s, __builtin_neon_urecpe, _, 2s)
__BADC_NEON_B1(vrecpeq_u32, uint32x4_t, uint32x4_t, s, __builtin_neon_urecpe, _, 4s)
__BADC_NEON_B1(vrsqrte_u32, uint32x2_t, uint32x2_t, s, __builtin_neon_ursqrte, _, 2s)
__BADC_NEON_B1(vrsqrteq_u32, uint32x4_t, uint32x4_t, s, __builtin_neon_ursqrte, _, 4s)

/* vfma: a + b * c, vfms: a - b * c, each rounded once. */
#define __BADC_NEON_FUSED(op, stem)                                       \
    __BADC_NEON_B3(op##_f32, float32x2_t, s, stem, stem, 2s)              \
    __BADC_NEON_B3(op##q_f32, float32x4_t, s, stem, stem, 4s)             \
    __BADC_NEON_B3(op##q_f64, float64x2_t, s, stem, stem, 2d)
__BADC_NEON_FUSED(vfma, __builtin_neon_fmla)
__BADC_NEON_FUSED(vfms, __builtin_neon_fmls)
__BADC_INTRIN float64x1_t vfma_f64(float64x1_t __a, float64x1_t __b, float64x1_t __c) {
    return (float64x1_t){__builtin_fma(__b[0], __c[0], __a[0])};
}
__BADC_INTRIN float64x1_t vfms_f64(float64x1_t __a, float64x1_t __b, float64x1_t __c) {
    return (float64x1_t){__builtin_fma(-__b[0], __c[0], __a[0])};
}

__BADC_NEON_CMP(vceq, __BADC_NEON_B2, __builtin_neon_fcmeq, ==)
__BADC_NEON_CMP(vcge, __BADC_NEON_B2, __builtin_neon_fcmge, >=)
__BADC_NEON_CMP(vcgt, __BADC_NEON_B2, __builtin_neon_fcmgt, >)
__BADC_NEON_CMP(vcle, __BADC_NEON_B2R, __builtin_neon_fcmge, <=)
__BADC_NEON_CMP(vclt, __BADC_NEON_B2R, __builtin_neon_fcmgt, <)

/* Compares against zero: all-ones lanes where the relation to 0 holds.
 * The scalar forms are lane 0 of the vector ones. */
#define __BADC_NEON_F_CMPZ(op, stem, sfx, k, E, D, Q, AD, AQ, UD, UQ, ...) \
    __BADC_NEON_B1(op##_##sfx, UD, D, s, stem, stem, AD)                  \
    __BADC_NEON_B1(op##q_##sfx, UQ, Q, s, stem, stem, AQ)
#define __BADC_NEON_CMPZ(op, istem, fstem)                                \
    __BADC_NEON_SINT(__BADC_NEON_F_CMPZ, op, istem)                       \
    __BADC_NEON_R_f32(__BADC_NEON_F_CMPZ, op, fstem)                      \
    __BADC_NEON_R_f64(__BADC_NEON_F_CMPZ, op, fstem)                      \
    __BADC_INTRIN uint64_t op##d_s64(int64_t __a) { return op##_s64((int64x1_t){__a})[0]; } \
    __BADC_INTRIN uint32_t op##s_f32(float32_t __a) { return op##_f32((float32x2_t){__a})[0]; } \
    __BADC_INTRIN uint64_t op##d_f64(float64_t __a) { return op##_f64((float64x1_t){__a})[0]; }
__BADC_NEON_CMPZ(vceqz, __builtin_neon_cmeqz, __builtin_neon_fcmeqz)
__BADC_NEON_CMPZ(vcgez, __builtin_neon_cmgez, __builtin_neon_fcmgez)
__BADC_NEON_CMPZ(vcgtz, __builtin_neon_cmgtz, __builtin_neon_fcmgtz)
__BADC_NEON_CMPZ(vclez, __builtin_neon_cmlez, __builtin_neon_fcmlez)
__BADC_NEON_CMPZ(vcltz, __builtin_neon_cmltz, __builtin_neon_fcmltz)
#define __BADC_NEON_F_CMPZU(_, sfx, k, E, D, Q, AD, AQ, UD, UQ, ...)      \
    __BADC_NEON_F_CMPZ(vceqz, __builtin_neon_cmeqz, sfx, k, E, D, Q, AD, AQ, UD, UQ)
__BADC_NEON_R_u8(__BADC_NEON_F_CMPZU, _)
__BADC_NEON_R_u16(__BADC_NEON_F_CMPZU, _)
__BADC_NEON_R_u32(__BADC_NEON_F_CMPZU, _)
__BADC_NEON_R_u64(__BADC_NEON_F_CMPZU, _)
__BADC_NEON_R_p8(__BADC_NEON_F_CMPZU, _)
__BADC_NEON_R_p64(__BADC_NEON_F_CMPZU, _)
__BADC_INTRIN uint64_t vceqzd_u64(uint64_t __a) { return vceqz_u64((uint64x1_t){__a})[0]; }

/* Integer <-> floating lanes of one width; to integer truncates toward
 * zero and saturates. */
#define __BADC_NEON_CVT(name, R, T, insn, A)                               \
    __BADC_INTRIN R name(T __a) { return (R)__builtin_neon_##insn##_##A(__a); }
__BADC_NEON_CVT(vcvt_f32_s32, float32x2_t, int32x2_t, scvtf, 2s)
__BADC_NEON_CVT(vcvtq_f32_s32, float32x4_t, int32x4_t, scvtf, 4s)
__BADC_NEON_CVT(vcvt_f32_u32, float32x2_t, uint32x2_t, ucvtf, 2s)
__BADC_NEON_CVT(vcvtq_f32_u32, float32x4_t, uint32x4_t, ucvtf, 4s)
__BADC_NEON_CVT(vcvtq_f64_s64, float64x2_t, int64x2_t, scvtf, 2d)
__BADC_NEON_CVT(vcvtq_f64_u64, float64x2_t, uint64x2_t, ucvtf, 2d)
__BADC_NEON_CVT(vcvt_s32_f32, int32x2_t, float32x2_t, fcvtzs, 2s)
__BADC_NEON_CVT(vcvtq_s32_f32, int32x4_t, float32x4_t, fcvtzs, 4s)
__BADC_NEON_CVT(vcvt_u32_f32, uint32x2_t, float32x2_t, fcvtzu, 2s)
__BADC_NEON_CVT(vcvtq_u32_f32, uint32x4_t, float32x4_t, fcvtzu, 4s)
__BADC_NEON_CVT(vcvtq_s64_f64, int64x2_t, float64x2_t, fcvtzs, 2d)
__BADC_NEON_CVT(vcvtq_u64_f64, uint64x2_t, float64x2_t, fcvtzu, 2d)
/* The 64-bit one-lane truncating conversions are C, which converts on
 * AArch64 as the instructions do. */
__BADC_INTRIN float64x1_t vcvt_f64_s64(int64x1_t __a) { return (float64x1_t){(float64_t)__a[0]}; }
__BADC_INTRIN float64x1_t vcvt_f64_u64(uint64x1_t __a) { return (float64x1_t){(float64_t)__a[0]}; }
__BADC_INTRIN int64x1_t vcvt_s64_f64(float64x1_t __a) { return (int64x1_t){(int64_t)__a[0]}; }
__BADC_INTRIN uint64x1_t vcvt_u64_f64(float64x1_t __a) { return (uint64x1_t){(uint64_t)__a[0]}; }

/* Conversions to integers rounding to nearest with ties to even (vcvtn)
 * or away (vcvta), toward -infinity (vcvtm) or +infinity (vcvtp),
 * saturating; to and from fixed point with an immediate count of fraction
 * bits in [1, lane bits] (vcvt_n), toward zero to an integer. The scalar
 * forms are lane 0 of the vector ones. */
__BADC_NEON_CVT(vcvtn_s32_f32, int32x2_t, float32x2_t, fcvtns, 2s)
__BADC_NEON_CVT(vcvtnq_s32_f32, int32x4_t, float32x4_t, fcvtns, 4s)
__BADC_NEON_CVT(vcvtn_u32_f32, uint32x2_t, float32x2_t, fcvtnu, 2s)
__BADC_NEON_CVT(vcvtnq_u32_f32, uint32x4_t, float32x4_t, fcvtnu, 4s)
__BADC_NEON_CVT(vcvtnq_s64_f64, int64x2_t, float64x2_t, fcvtns, 2d)
__BADC_NEON_CVT(vcvtnq_u64_f64, uint64x2_t, float64x2_t, fcvtnu, 2d)
__BADC_NEON_CVT(vcvtn_s64_f64, int64x1_t, float64x1_t, fcvtns, d)
__BADC_NEON_CVT(vcvtn_u64_f64, uint64x1_t, float64x1_t, fcvtnu, d)
__BADC_NEON_CVT(vcvtm_s32_f32, int32x2_t, float32x2_t, fcvtms, 2s)
__BADC_NEON_CVT(vcvtmq_s32_f32, int32x4_t, float32x4_t, fcvtms, 4s)
__BADC_NEON_CVT(vcvtm_u32_f32, uint32x2_t, float32x2_t, fcvtmu, 2s)
__BADC_NEON_CVT(vcvtmq_u32_f32, uint32x4_t, float32x4_t, fcvtmu, 4s)
__BADC_NEON_CVT(vcvtmq_s64_f64, int64x2_t, float64x2_t, fcvtms, 2d)
__BADC_NEON_CVT(vcvtmq_u64_f64, uint64x2_t, float64x2_t, fcvtmu, 2d)
__BADC_NEON_CVT(vcvtm_s64_f64, int64x1_t, float64x1_t, fcvtms, d)
__BADC_NEON_CVT(vcvtm_u64_f64, uint64x1_t, float64x1_t, fcvtmu, d)
__BADC_NEON_CVT(vcvtp_s32_f32, int32x2_t, float32x2_t, fcvtps, 2s)
__BADC_NEON_CVT(vcvtpq_s32_f32, int32x4_t, float32x4_t, fcvtps, 4s)
__BADC_NEON_CVT(vcvtp_u32_f32, uint32x2_t, float32x2_t, fcvtpu, 2s)
__BADC_NEON_CVT(vcvtpq_u32_f32, uint32x4_t, float32x4_t, fcvtpu, 4s)
__BADC_NEON_CVT(vcvtpq_s64_f64, int64x2_t, float64x2_t, fcvtps, 2d)
__BADC_NEON_CVT(vcvtpq_u64_f64, uint64x2_t, float64x2_t, fcvtpu, 2d)
__BADC_NEON_CVT(vcvtp_s64_f64, int64x1_t, float64x1_t, fcvtps, d)
__BADC_NEON_CVT(vcvtp_u64_f64, uint64x1_t, float64x1_t, fcvtpu, d)
__BADC_NEON_CVT(vcvta_s32_f32, int32x2_t, float32x2_t, fcvtas, 2s)
__BADC_NEON_CVT(vcvtaq_s32_f32, int32x4_t, float32x4_t, fcvtas, 4s)
__BADC_NEON_CVT(vcvta_u32_f32, uint32x2_t, float32x2_t, fcvtau, 2s)
__BADC_NEON_CVT(vcvtaq_u32_f32, uint32x4_t, float32x4_t, fcvtau, 4s)
__BADC_NEON_CVT(vcvtaq_s64_f64, int64x2_t, float64x2_t, fcvtas, 2d)
__BADC_NEON_CVT(vcvtaq_u64_f64, uint64x2_t, float64x2_t, fcvtau, 2d)
__BADC_NEON_CVT(vcvta_s64_f64, int64x1_t, float64x1_t, fcvtas, d)
__BADC_NEON_CVT(vcvta_u64_f64, uint64x1_t, float64x1_t, fcvtau, d)
__BADC_INTRIN int32_t vcvts_s32_f32(float32_t __a) { return vcvt_s32_f32((float32x2_t){__a})[0]; }
__BADC_INTRIN uint32_t vcvts_u32_f32(float32_t __a) { return vcvt_u32_f32((float32x2_t){__a})[0]; }
__BADC_INTRIN int64_t vcvtd_s64_f64(float64_t __a) { return (int64_t)__a; }
__BADC_INTRIN uint64_t vcvtd_u64_f64(float64_t __a) { return (uint64_t)__a; }
__BADC_INTRIN int32_t vcvtns_s32_f32(float32_t __a) { return vcvtn_s32_f32((float32x2_t){__a})[0]; }
__BADC_INTRIN uint32_t vcvtns_u32_f32(float32_t __a) { return vcvtn_u32_f32((float32x2_t){__a})[0]; }
__BADC_INTRIN int64_t vcvtnd_s64_f64(float64_t __a) { return vcvtn_s64_f64((float64x1_t){__a})[0]; }
__BADC_INTRIN uint64_t vcvtnd_u64_f64(float64_t __a) { return vcvtn_u64_f64((float64x1_t){__a})[0]; }
__BADC_INTRIN int32_t vcvtms_s32_f32(float32_t __a) { return vcvtm_s32_f32((float32x2_t){__a})[0]; }
__BADC_INTRIN uint32_t vcvtms_u32_f32(float32_t __a) { return vcvtm_u32_f32((float32x2_t){__a})[0]; }
__BADC_INTRIN int64_t vcvtmd_s64_f64(float64_t __a) { return vcvtm_s64_f64((float64x1_t){__a})[0]; }
__BADC_INTRIN uint64_t vcvtmd_u64_f64(float64_t __a) { return vcvtm_u64_f64((float64x1_t){__a})[0]; }
__BADC_INTRIN int32_t vcvtps_s32_f32(float32_t __a) { return vcvtp_s32_f32((float32x2_t){__a})[0]; }
__BADC_INTRIN uint32_t vcvtps_u32_f32(float32_t __a) { return vcvtp_u32_f32((float32x2_t){__a})[0]; }
__BADC_INTRIN int64_t vcvtpd_s64_f64(float64_t __a) { return vcvtp_s64_f64((float64x1_t){__a})[0]; }
__BADC_INTRIN uint64_t vcvtpd_u64_f64(float64_t __a) { return vcvtp_u64_f64((float64x1_t){__a})[0]; }
__BADC_INTRIN int32_t vcvtas_s32_f32(float32_t __a) { return vcvta_s32_f32((float32x2_t){__a})[0]; }
__BADC_INTRIN uint32_t vcvtas_u32_f32(float32_t __a) { return vcvta_u32_f32((float32x2_t){__a})[0]; }
__BADC_INTRIN int64_t vcvtad_s64_f64(float64_t __a) { return vcvta_s64_f64((float64x1_t){__a})[0]; }
__BADC_INTRIN uint64_t vcvtad_u64_f64(float64_t __a) { return vcvta_u64_f64((float64x1_t){__a})[0]; }
__BADC_INTRIN float32_t vcvts_f32_s32(int32_t __a) { return (float32_t)__a; }
__BADC_INTRIN float32_t vcvts_f32_u32(uint32_t __a) { return (float32_t)__a; }
__BADC_INTRIN float64_t vcvtd_f64_s64(int64_t __a) { return (float64_t)__a; }
__BADC_INTRIN float64_t vcvtd_f64_u64(uint64_t __a) { return (float64_t)__a; }
#define __BADC_NEON_CVTN(R, T, insn, A, bits, __a, __n) __extension__({      \
    T __ca = (__a);                                                       \
    _Static_assert((__n) >= 1 && (__n) <= (bits), "fraction bits out of range"); \
    (R)__builtin_neon_##insn##_n_##A(__ca, __n);                          \
})
#define vcvt_n_f32_s32(__a, __n) __BADC_NEON_CVTN(float32x2_t, int32x2_t, scvtf, 2s, 32, __a, __n)
#define vcvtq_n_f32_s32(__a, __n) __BADC_NEON_CVTN(float32x4_t, int32x4_t, scvtf, 4s, 32, __a, __n)
#define vcvt_n_f32_u32(__a, __n) __BADC_NEON_CVTN(float32x2_t, uint32x2_t, ucvtf, 2s, 32, __a, __n)
#define vcvtq_n_f32_u32(__a, __n) __BADC_NEON_CVTN(float32x4_t, uint32x4_t, ucvtf, 4s, 32, __a, __n)
#define vcvt_n_f64_s64(__a, __n) __BADC_NEON_CVTN(float64x1_t, int64x1_t, scvtf, d, 64, __a, __n)
#define vcvtq_n_f64_s64(__a, __n) __BADC_NEON_CVTN(float64x2_t, int64x2_t, scvtf, 2d, 64, __a, __n)
#define vcvt_n_f64_u64(__a, __n) __BADC_NEON_CVTN(float64x1_t, uint64x1_t, ucvtf, d, 64, __a, __n)
#define vcvtq_n_f64_u64(__a, __n) __BADC_NEON_CVTN(float64x2_t, uint64x2_t, ucvtf, 2d, 64, __a, __n)
#define vcvt_n_s32_f32(__a, __n) __BADC_NEON_CVTN(int32x2_t, float32x2_t, fcvtzs, 2s, 32, __a, __n)
#define vcvtq_n_s32_f32(__a, __n) __BADC_NEON_CVTN(int32x4_t, float32x4_t, fcvtzs, 4s, 32, __a, __n)
#define vcvt_n_u32_f32(__a, __n) __BADC_NEON_CVTN(uint32x2_t, float32x2_t, fcvtzu, 2s, 32, __a, __n)
#define vcvtq_n_u32_f32(__a, __n) __BADC_NEON_CVTN(uint32x4_t, float32x4_t, fcvtzu, 4s, 32, __a, __n)
#define vcvt_n_s64_f64(__a, __n) __BADC_NEON_CVTN(int64x1_t, float64x1_t, fcvtzs, d, 64, __a, __n)
#define vcvtq_n_s64_f64(__a, __n) __BADC_NEON_CVTN(int64x2_t, float64x2_t, fcvtzs, 2d, 64, __a, __n)
#define vcvt_n_u64_f64(__a, __n) __BADC_NEON_CVTN(uint64x1_t, float64x1_t, fcvtzu, d, 64, __a, __n)
#define vcvtq_n_u64_f64(__a, __n) __BADC_NEON_CVTN(uint64x2_t, float64x2_t, fcvtzu, 2d, 64, __a, __n)
#define vcvts_n_f32_s32(__a, __n) (vcvt_n_f32_s32((int32x2_t){(int32_t)(__a)}, __n)[0])
#define vcvts_n_f32_u32(__a, __n) (vcvt_n_f32_u32((uint32x2_t){(uint32_t)(__a)}, __n)[0])
#define vcvtd_n_f64_s64(__a, __n) (vcvt_n_f64_s64((int64x1_t){(int64_t)(__a)}, __n)[0])
#define vcvtd_n_f64_u64(__a, __n) (vcvt_n_f64_u64((uint64x1_t){(uint64_t)(__a)}, __n)[0])
#define vcvts_n_s32_f32(__a, __n) (vcvt_n_s32_f32((float32x2_t){(float32_t)(__a)}, __n)[0])
#define vcvts_n_u32_f32(__a, __n) (vcvt_n_u32_f32((float32x2_t){(float32_t)(__a)}, __n)[0])
#define vcvtd_n_s64_f64(__a, __n) (vcvt_n_s64_f64((float64x1_t){(float64_t)(__a)}, __n)[0])
#define vcvtd_n_u64_f64(__a, __n) (vcvt_n_u64_f64((float64x1_t){(float64_t)(__a)}, __n)[0])

/* Single <-> double: the lower lanes, or with _high the upper ones. */
__BADC_INTRIN float64x2_t vcvt_f64_f32(float32x2_t __a) {
    return (float64x2_t)__builtin_neon_fcvtl_2s(__a);
}
__BADC_INTRIN float64x2_t vcvt_high_f64_f32(float32x4_t __a) {
    return (float64x2_t)__builtin_neon_fcvtl2_4s(__a);
}
__BADC_INTRIN float32x2_t vcvt_f32_f64(float64x2_t __a) {
    return (float32x2_t)__builtin_neon_fcvtn_2d(__a);
}
__BADC_INTRIN float32x4_t vcvt_high_f32_f64(float32x2_t __lo, float64x2_t __a) {
    return vcombine_f32(__lo, vcvt_f32_f64(__a));
}
