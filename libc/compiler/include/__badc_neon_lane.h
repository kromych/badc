/* The lane-indexed forms: each lane combined with lane __n, a constant in
 * the range of the vector it comes from, of the last operand (_lane from a
 * 64-bit vector, _laneq from a 128-bit one); the _n forms take a scalar as
 * that lane. vmla and vmls on floats multiply and add in two roundings,
 * vfma and vfms in one. */
#define __BADC_NEON_ELEM2(R, T, V, stem, __a, __v, __n) __extension__({     \
    T __ea = (__a);                                                       \
    V __ev = (__v);                                                       \
    __BADC_NEON_LANE(__n, __BADC_NEON_NLANES(__ev));                      \
    (R)stem(__ea, __ev, __n);                                             \
})
#define __BADC_NEON_ELEM3(R, A, T, V, stem, __r, __a, __v, __n) __extension__({ \
    A __er = (__r);                                                       \
    T __ea = (__a);                                                       \
    V __ev = (__v);                                                       \
    __BADC_NEON_LANE(__n, __BADC_NEON_NLANES(__ev));                      \
    (R)stem(__er, __ea, __ev, __n);                                       \
})
#define vmul_lane_s16(__a, __v, __n) __BADC_NEON_ELEM2(int16x4_t, int16x4_t, int16x4_t, __builtin_neon_mul_lane_4h, __a, __v, __n)
#define vmulq_lane_s16(__a, __v, __n) __BADC_NEON_ELEM2(int16x8_t, int16x8_t, int16x4_t, __builtin_neon_mul_lane_8h, __a, __v, __n)
#define vmul_laneq_s16(__a, __v, __n) __BADC_NEON_ELEM2(int16x4_t, int16x4_t, int16x8_t, __builtin_neon_mul_laneq_4h, __a, __v, __n)
#define vmulq_laneq_s16(__a, __v, __n) __BADC_NEON_ELEM2(int16x8_t, int16x8_t, int16x8_t, __builtin_neon_mul_laneq_8h, __a, __v, __n)
#define vmla_lane_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int16x4_t, int16x4_t, int16x4_t, int16x4_t, __builtin_neon_mla_lane_4h, __r, __a, __v, __n)
#define vmlaq_lane_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int16x8_t, int16x8_t, int16x8_t, int16x4_t, __builtin_neon_mla_lane_8h, __r, __a, __v, __n)
#define vmla_laneq_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int16x4_t, int16x4_t, int16x4_t, int16x8_t, __builtin_neon_mla_laneq_4h, __r, __a, __v, __n)
#define vmlaq_laneq_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int16x8_t, int16x8_t, int16x8_t, int16x8_t, __builtin_neon_mla_laneq_8h, __r, __a, __v, __n)
#define vmls_lane_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int16x4_t, int16x4_t, int16x4_t, int16x4_t, __builtin_neon_mls_lane_4h, __r, __a, __v, __n)
#define vmlsq_lane_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int16x8_t, int16x8_t, int16x8_t, int16x4_t, __builtin_neon_mls_lane_8h, __r, __a, __v, __n)
#define vmls_laneq_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int16x4_t, int16x4_t, int16x4_t, int16x8_t, __builtin_neon_mls_laneq_4h, __r, __a, __v, __n)
#define vmlsq_laneq_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int16x8_t, int16x8_t, int16x8_t, int16x8_t, __builtin_neon_mls_laneq_8h, __r, __a, __v, __n)
#define vmul_lane_s32(__a, __v, __n) __BADC_NEON_ELEM2(int32x2_t, int32x2_t, int32x2_t, __builtin_neon_mul_lane_2s, __a, __v, __n)
#define vmulq_lane_s32(__a, __v, __n) __BADC_NEON_ELEM2(int32x4_t, int32x4_t, int32x2_t, __builtin_neon_mul_lane_4s, __a, __v, __n)
#define vmul_laneq_s32(__a, __v, __n) __BADC_NEON_ELEM2(int32x2_t, int32x2_t, int32x4_t, __builtin_neon_mul_laneq_2s, __a, __v, __n)
#define vmulq_laneq_s32(__a, __v, __n) __BADC_NEON_ELEM2(int32x4_t, int32x4_t, int32x4_t, __builtin_neon_mul_laneq_4s, __a, __v, __n)
#define vmla_lane_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x2_t, int32x2_t, int32x2_t, int32x2_t, __builtin_neon_mla_lane_2s, __r, __a, __v, __n)
#define vmlaq_lane_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int32x4_t, int32x2_t, __builtin_neon_mla_lane_4s, __r, __a, __v, __n)
#define vmla_laneq_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x2_t, int32x2_t, int32x2_t, int32x4_t, __builtin_neon_mla_laneq_2s, __r, __a, __v, __n)
#define vmlaq_laneq_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int32x4_t, int32x4_t, __builtin_neon_mla_laneq_4s, __r, __a, __v, __n)
#define vmls_lane_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x2_t, int32x2_t, int32x2_t, int32x2_t, __builtin_neon_mls_lane_2s, __r, __a, __v, __n)
#define vmlsq_lane_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int32x4_t, int32x2_t, __builtin_neon_mls_lane_4s, __r, __a, __v, __n)
#define vmls_laneq_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x2_t, int32x2_t, int32x2_t, int32x4_t, __builtin_neon_mls_laneq_2s, __r, __a, __v, __n)
#define vmlsq_laneq_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int32x4_t, int32x4_t, __builtin_neon_mls_laneq_4s, __r, __a, __v, __n)
#define vmul_lane_u16(__a, __v, __n) __BADC_NEON_ELEM2(uint16x4_t, uint16x4_t, uint16x4_t, __builtin_neon_mul_lane_4h, __a, __v, __n)
#define vmulq_lane_u16(__a, __v, __n) __BADC_NEON_ELEM2(uint16x8_t, uint16x8_t, uint16x4_t, __builtin_neon_mul_lane_8h, __a, __v, __n)
#define vmul_laneq_u16(__a, __v, __n) __BADC_NEON_ELEM2(uint16x4_t, uint16x4_t, uint16x8_t, __builtin_neon_mul_laneq_4h, __a, __v, __n)
#define vmulq_laneq_u16(__a, __v, __n) __BADC_NEON_ELEM2(uint16x8_t, uint16x8_t, uint16x8_t, __builtin_neon_mul_laneq_8h, __a, __v, __n)
#define vmla_lane_u16(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint16x4_t, uint16x4_t, uint16x4_t, uint16x4_t, __builtin_neon_mla_lane_4h, __r, __a, __v, __n)
#define vmlaq_lane_u16(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint16x8_t, uint16x8_t, uint16x8_t, uint16x4_t, __builtin_neon_mla_lane_8h, __r, __a, __v, __n)
#define vmla_laneq_u16(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint16x4_t, uint16x4_t, uint16x4_t, uint16x8_t, __builtin_neon_mla_laneq_4h, __r, __a, __v, __n)
#define vmlaq_laneq_u16(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint16x8_t, uint16x8_t, uint16x8_t, uint16x8_t, __builtin_neon_mla_laneq_8h, __r, __a, __v, __n)
#define vmls_lane_u16(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint16x4_t, uint16x4_t, uint16x4_t, uint16x4_t, __builtin_neon_mls_lane_4h, __r, __a, __v, __n)
#define vmlsq_lane_u16(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint16x8_t, uint16x8_t, uint16x8_t, uint16x4_t, __builtin_neon_mls_lane_8h, __r, __a, __v, __n)
#define vmls_laneq_u16(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint16x4_t, uint16x4_t, uint16x4_t, uint16x8_t, __builtin_neon_mls_laneq_4h, __r, __a, __v, __n)
#define vmlsq_laneq_u16(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint16x8_t, uint16x8_t, uint16x8_t, uint16x8_t, __builtin_neon_mls_laneq_8h, __r, __a, __v, __n)
#define vmul_lane_u32(__a, __v, __n) __BADC_NEON_ELEM2(uint32x2_t, uint32x2_t, uint32x2_t, __builtin_neon_mul_lane_2s, __a, __v, __n)
#define vmulq_lane_u32(__a, __v, __n) __BADC_NEON_ELEM2(uint32x4_t, uint32x4_t, uint32x2_t, __builtin_neon_mul_lane_4s, __a, __v, __n)
#define vmul_laneq_u32(__a, __v, __n) __BADC_NEON_ELEM2(uint32x2_t, uint32x2_t, uint32x4_t, __builtin_neon_mul_laneq_2s, __a, __v, __n)
#define vmulq_laneq_u32(__a, __v, __n) __BADC_NEON_ELEM2(uint32x4_t, uint32x4_t, uint32x4_t, __builtin_neon_mul_laneq_4s, __a, __v, __n)
#define vmla_lane_u32(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint32x2_t, uint32x2_t, uint32x2_t, uint32x2_t, __builtin_neon_mla_lane_2s, __r, __a, __v, __n)
#define vmlaq_lane_u32(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint32x4_t, uint32x4_t, uint32x4_t, uint32x2_t, __builtin_neon_mla_lane_4s, __r, __a, __v, __n)
#define vmla_laneq_u32(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint32x2_t, uint32x2_t, uint32x2_t, uint32x4_t, __builtin_neon_mla_laneq_2s, __r, __a, __v, __n)
#define vmlaq_laneq_u32(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint32x4_t, uint32x4_t, uint32x4_t, uint32x4_t, __builtin_neon_mla_laneq_4s, __r, __a, __v, __n)
#define vmls_lane_u32(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint32x2_t, uint32x2_t, uint32x2_t, uint32x2_t, __builtin_neon_mls_lane_2s, __r, __a, __v, __n)
#define vmlsq_lane_u32(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint32x4_t, uint32x4_t, uint32x4_t, uint32x2_t, __builtin_neon_mls_lane_4s, __r, __a, __v, __n)
#define vmls_laneq_u32(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint32x2_t, uint32x2_t, uint32x2_t, uint32x4_t, __builtin_neon_mls_laneq_2s, __r, __a, __v, __n)
#define vmlsq_laneq_u32(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint32x4_t, uint32x4_t, uint32x4_t, uint32x4_t, __builtin_neon_mls_laneq_4s, __r, __a, __v, __n)
#define vqdmulh_lane_s16(__a, __v, __n) __BADC_NEON_ELEM2(int16x4_t, int16x4_t, int16x4_t, __builtin_neon_sqdmulh_lane_4h, __a, __v, __n)
#define vqdmulhq_lane_s16(__a, __v, __n) __BADC_NEON_ELEM2(int16x8_t, int16x8_t, int16x4_t, __builtin_neon_sqdmulh_lane_8h, __a, __v, __n)
#define vqdmulh_laneq_s16(__a, __v, __n) __BADC_NEON_ELEM2(int16x4_t, int16x4_t, int16x8_t, __builtin_neon_sqdmulh_laneq_4h, __a, __v, __n)
#define vqdmulhq_laneq_s16(__a, __v, __n) __BADC_NEON_ELEM2(int16x8_t, int16x8_t, int16x8_t, __builtin_neon_sqdmulh_laneq_8h, __a, __v, __n)
#define vqrdmulh_lane_s16(__a, __v, __n) __BADC_NEON_ELEM2(int16x4_t, int16x4_t, int16x4_t, __builtin_neon_sqrdmulh_lane_4h, __a, __v, __n)
#define vqrdmulhq_lane_s16(__a, __v, __n) __BADC_NEON_ELEM2(int16x8_t, int16x8_t, int16x4_t, __builtin_neon_sqrdmulh_lane_8h, __a, __v, __n)
#define vqrdmulh_laneq_s16(__a, __v, __n) __BADC_NEON_ELEM2(int16x4_t, int16x4_t, int16x8_t, __builtin_neon_sqrdmulh_laneq_4h, __a, __v, __n)
#define vqrdmulhq_laneq_s16(__a, __v, __n) __BADC_NEON_ELEM2(int16x8_t, int16x8_t, int16x8_t, __builtin_neon_sqrdmulh_laneq_8h, __a, __v, __n)
#define vqrdmlah_lane_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int16x4_t, int16x4_t, int16x4_t, int16x4_t, __builtin_neon_sqrdmlah_lane_4h, __r, __a, __v, __n)
#define vqrdmlahq_lane_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int16x8_t, int16x8_t, int16x8_t, int16x4_t, __builtin_neon_sqrdmlah_lane_8h, __r, __a, __v, __n)
#define vqrdmlah_laneq_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int16x4_t, int16x4_t, int16x4_t, int16x8_t, __builtin_neon_sqrdmlah_laneq_4h, __r, __a, __v, __n)
#define vqrdmlahq_laneq_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int16x8_t, int16x8_t, int16x8_t, int16x8_t, __builtin_neon_sqrdmlah_laneq_8h, __r, __a, __v, __n)
#define vqrdmlsh_lane_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int16x4_t, int16x4_t, int16x4_t, int16x4_t, __builtin_neon_sqrdmlsh_lane_4h, __r, __a, __v, __n)
#define vqrdmlshq_lane_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int16x8_t, int16x8_t, int16x8_t, int16x4_t, __builtin_neon_sqrdmlsh_lane_8h, __r, __a, __v, __n)
#define vqrdmlsh_laneq_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int16x4_t, int16x4_t, int16x4_t, int16x8_t, __builtin_neon_sqrdmlsh_laneq_4h, __r, __a, __v, __n)
#define vqrdmlshq_laneq_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int16x8_t, int16x8_t, int16x8_t, int16x8_t, __builtin_neon_sqrdmlsh_laneq_8h, __r, __a, __v, __n)
#define vqdmulh_lane_s32(__a, __v, __n) __BADC_NEON_ELEM2(int32x2_t, int32x2_t, int32x2_t, __builtin_neon_sqdmulh_lane_2s, __a, __v, __n)
#define vqdmulhq_lane_s32(__a, __v, __n) __BADC_NEON_ELEM2(int32x4_t, int32x4_t, int32x2_t, __builtin_neon_sqdmulh_lane_4s, __a, __v, __n)
#define vqdmulh_laneq_s32(__a, __v, __n) __BADC_NEON_ELEM2(int32x2_t, int32x2_t, int32x4_t, __builtin_neon_sqdmulh_laneq_2s, __a, __v, __n)
#define vqdmulhq_laneq_s32(__a, __v, __n) __BADC_NEON_ELEM2(int32x4_t, int32x4_t, int32x4_t, __builtin_neon_sqdmulh_laneq_4s, __a, __v, __n)
#define vqrdmulh_lane_s32(__a, __v, __n) __BADC_NEON_ELEM2(int32x2_t, int32x2_t, int32x2_t, __builtin_neon_sqrdmulh_lane_2s, __a, __v, __n)
#define vqrdmulhq_lane_s32(__a, __v, __n) __BADC_NEON_ELEM2(int32x4_t, int32x4_t, int32x2_t, __builtin_neon_sqrdmulh_lane_4s, __a, __v, __n)
#define vqrdmulh_laneq_s32(__a, __v, __n) __BADC_NEON_ELEM2(int32x2_t, int32x2_t, int32x4_t, __builtin_neon_sqrdmulh_laneq_2s, __a, __v, __n)
#define vqrdmulhq_laneq_s32(__a, __v, __n) __BADC_NEON_ELEM2(int32x4_t, int32x4_t, int32x4_t, __builtin_neon_sqrdmulh_laneq_4s, __a, __v, __n)
#define vqrdmlah_lane_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x2_t, int32x2_t, int32x2_t, int32x2_t, __builtin_neon_sqrdmlah_lane_2s, __r, __a, __v, __n)
#define vqrdmlahq_lane_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int32x4_t, int32x2_t, __builtin_neon_sqrdmlah_lane_4s, __r, __a, __v, __n)
#define vqrdmlah_laneq_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x2_t, int32x2_t, int32x2_t, int32x4_t, __builtin_neon_sqrdmlah_laneq_2s, __r, __a, __v, __n)
#define vqrdmlahq_laneq_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int32x4_t, int32x4_t, __builtin_neon_sqrdmlah_laneq_4s, __r, __a, __v, __n)
#define vqrdmlsh_lane_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x2_t, int32x2_t, int32x2_t, int32x2_t, __builtin_neon_sqrdmlsh_lane_2s, __r, __a, __v, __n)
#define vqrdmlshq_lane_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int32x4_t, int32x2_t, __builtin_neon_sqrdmlsh_lane_4s, __r, __a, __v, __n)
#define vqrdmlsh_laneq_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x2_t, int32x2_t, int32x2_t, int32x4_t, __builtin_neon_sqrdmlsh_laneq_2s, __r, __a, __v, __n)
#define vqrdmlshq_laneq_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int32x4_t, int32x4_t, __builtin_neon_sqrdmlsh_laneq_4s, __r, __a, __v, __n)
#define vmul_lane_f32(__a, __v, __n) __BADC_NEON_ELEM2(float32x2_t, float32x2_t, float32x2_t, __builtin_neon_fmul_lane_2s, __a, __v, __n)
#define vmulq_lane_f32(__a, __v, __n) __BADC_NEON_ELEM2(float32x4_t, float32x4_t, float32x2_t, __builtin_neon_fmul_lane_4s, __a, __v, __n)
#define vmul_laneq_f32(__a, __v, __n) __BADC_NEON_ELEM2(float32x2_t, float32x2_t, float32x4_t, __builtin_neon_fmul_laneq_2s, __a, __v, __n)
#define vmulq_laneq_f32(__a, __v, __n) __BADC_NEON_ELEM2(float32x4_t, float32x4_t, float32x4_t, __builtin_neon_fmul_laneq_4s, __a, __v, __n)
#define vmulx_lane_f32(__a, __v, __n) __BADC_NEON_ELEM2(float32x2_t, float32x2_t, float32x2_t, __builtin_neon_fmulx_lane_2s, __a, __v, __n)
#define vmulxq_lane_f32(__a, __v, __n) __BADC_NEON_ELEM2(float32x4_t, float32x4_t, float32x2_t, __builtin_neon_fmulx_lane_4s, __a, __v, __n)
#define vmulx_laneq_f32(__a, __v, __n) __BADC_NEON_ELEM2(float32x2_t, float32x2_t, float32x4_t, __builtin_neon_fmulx_laneq_2s, __a, __v, __n)
#define vmulxq_laneq_f32(__a, __v, __n) __BADC_NEON_ELEM2(float32x4_t, float32x4_t, float32x4_t, __builtin_neon_fmulx_laneq_4s, __a, __v, __n)
#define vfma_lane_f32(__r, __a, __v, __n) __BADC_NEON_ELEM3(float32x2_t, float32x2_t, float32x2_t, float32x2_t, __builtin_neon_fmla_lane_2s, __r, __a, __v, __n)
#define vfmaq_lane_f32(__r, __a, __v, __n) __BADC_NEON_ELEM3(float32x4_t, float32x4_t, float32x4_t, float32x2_t, __builtin_neon_fmla_lane_4s, __r, __a, __v, __n)
#define vfma_laneq_f32(__r, __a, __v, __n) __BADC_NEON_ELEM3(float32x2_t, float32x2_t, float32x2_t, float32x4_t, __builtin_neon_fmla_laneq_2s, __r, __a, __v, __n)
#define vfmaq_laneq_f32(__r, __a, __v, __n) __BADC_NEON_ELEM3(float32x4_t, float32x4_t, float32x4_t, float32x4_t, __builtin_neon_fmla_laneq_4s, __r, __a, __v, __n)
#define vfms_lane_f32(__r, __a, __v, __n) __BADC_NEON_ELEM3(float32x2_t, float32x2_t, float32x2_t, float32x2_t, __builtin_neon_fmls_lane_2s, __r, __a, __v, __n)
#define vfmsq_lane_f32(__r, __a, __v, __n) __BADC_NEON_ELEM3(float32x4_t, float32x4_t, float32x4_t, float32x2_t, __builtin_neon_fmls_lane_4s, __r, __a, __v, __n)
#define vfms_laneq_f32(__r, __a, __v, __n) __BADC_NEON_ELEM3(float32x2_t, float32x2_t, float32x2_t, float32x4_t, __builtin_neon_fmls_laneq_2s, __r, __a, __v, __n)
#define vfmsq_laneq_f32(__r, __a, __v, __n) __BADC_NEON_ELEM3(float32x4_t, float32x4_t, float32x4_t, float32x4_t, __builtin_neon_fmls_laneq_4s, __r, __a, __v, __n)
#define vmul_lane_f64(__a, __v, __n) __BADC_NEON_ELEM2(float64x1_t, float64x1_t, float64x1_t, __builtin_neon_fmul_lane_d, __a, __v, __n)
#define vmulq_lane_f64(__a, __v, __n) __BADC_NEON_ELEM2(float64x2_t, float64x2_t, float64x1_t, __builtin_neon_fmul_lane_2d, __a, __v, __n)
#define vmul_laneq_f64(__a, __v, __n) __BADC_NEON_ELEM2(float64x1_t, float64x1_t, float64x2_t, __builtin_neon_fmul_laneq_d, __a, __v, __n)
#define vmulq_laneq_f64(__a, __v, __n) __BADC_NEON_ELEM2(float64x2_t, float64x2_t, float64x2_t, __builtin_neon_fmul_laneq_2d, __a, __v, __n)
#define vmulx_lane_f64(__a, __v, __n) __BADC_NEON_ELEM2(float64x1_t, float64x1_t, float64x1_t, __builtin_neon_fmulx_lane_d, __a, __v, __n)
#define vmulxq_lane_f64(__a, __v, __n) __BADC_NEON_ELEM2(float64x2_t, float64x2_t, float64x1_t, __builtin_neon_fmulx_lane_2d, __a, __v, __n)
#define vmulx_laneq_f64(__a, __v, __n) __BADC_NEON_ELEM2(float64x1_t, float64x1_t, float64x2_t, __builtin_neon_fmulx_laneq_d, __a, __v, __n)
#define vmulxq_laneq_f64(__a, __v, __n) __BADC_NEON_ELEM2(float64x2_t, float64x2_t, float64x2_t, __builtin_neon_fmulx_laneq_2d, __a, __v, __n)
#define vfma_lane_f64(__r, __a, __v, __n) __BADC_NEON_ELEM3(float64x1_t, float64x1_t, float64x1_t, float64x1_t, __builtin_neon_fmla_lane_d, __r, __a, __v, __n)
#define vfmaq_lane_f64(__r, __a, __v, __n) __BADC_NEON_ELEM3(float64x2_t, float64x2_t, float64x2_t, float64x1_t, __builtin_neon_fmla_lane_2d, __r, __a, __v, __n)
#define vfma_laneq_f64(__r, __a, __v, __n) __BADC_NEON_ELEM3(float64x1_t, float64x1_t, float64x1_t, float64x2_t, __builtin_neon_fmla_laneq_d, __r, __a, __v, __n)
#define vfmaq_laneq_f64(__r, __a, __v, __n) __BADC_NEON_ELEM3(float64x2_t, float64x2_t, float64x2_t, float64x2_t, __builtin_neon_fmla_laneq_2d, __r, __a, __v, __n)
#define vfms_lane_f64(__r, __a, __v, __n) __BADC_NEON_ELEM3(float64x1_t, float64x1_t, float64x1_t, float64x1_t, __builtin_neon_fmls_lane_d, __r, __a, __v, __n)
#define vfmsq_lane_f64(__r, __a, __v, __n) __BADC_NEON_ELEM3(float64x2_t, float64x2_t, float64x2_t, float64x1_t, __builtin_neon_fmls_lane_2d, __r, __a, __v, __n)
#define vfms_laneq_f64(__r, __a, __v, __n) __BADC_NEON_ELEM3(float64x1_t, float64x1_t, float64x1_t, float64x2_t, __builtin_neon_fmls_laneq_d, __r, __a, __v, __n)
#define vfmsq_laneq_f64(__r, __a, __v, __n) __BADC_NEON_ELEM3(float64x2_t, float64x2_t, float64x2_t, float64x2_t, __builtin_neon_fmls_laneq_2d, __r, __a, __v, __n)
#define vmla_lane_f32(__r, __a, __v, __n) vadd_f32((__r), vmul_lane_f32(__a, __v, __n))
#define vmlaq_lane_f32(__r, __a, __v, __n) vaddq_f32((__r), vmulq_lane_f32(__a, __v, __n))
#define vmla_laneq_f32(__r, __a, __v, __n) vadd_f32((__r), vmul_laneq_f32(__a, __v, __n))
#define vmlaq_laneq_f32(__r, __a, __v, __n) vaddq_f32((__r), vmulq_laneq_f32(__a, __v, __n))
#define vmls_lane_f32(__r, __a, __v, __n) vsub_f32((__r), vmul_lane_f32(__a, __v, __n))
#define vmlsq_lane_f32(__r, __a, __v, __n) vsubq_f32((__r), vmulq_lane_f32(__a, __v, __n))
#define vmls_laneq_f32(__r, __a, __v, __n) vsub_f32((__r), vmul_laneq_f32(__a, __v, __n))
#define vmlsq_laneq_f32(__r, __a, __v, __n) vsubq_f32((__r), vmulq_laneq_f32(__a, __v, __n))
#define vmull_lane_s16(__a, __v, __n) __BADC_NEON_ELEM2(int32x4_t, int16x4_t, int16x4_t, __builtin_neon_smull_lane_4h, __a, __v, __n)
#define vmull_laneq_s16(__a, __v, __n) __BADC_NEON_ELEM2(int32x4_t, int16x4_t, int16x8_t, __builtin_neon_smull_laneq_4h, __a, __v, __n)
#define vmull_high_lane_s16(__a, __v, __n) __BADC_NEON_ELEM2(int32x4_t, int16x8_t, int16x4_t, __builtin_neon_smull2_lane_8h, __a, __v, __n)
#define vmull_high_laneq_s16(__a, __v, __n) __BADC_NEON_ELEM2(int32x4_t, int16x8_t, int16x8_t, __builtin_neon_smull2_laneq_8h, __a, __v, __n)
#define vmlal_lane_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int16x4_t, int16x4_t, __builtin_neon_smlal_lane_4h, __r, __a, __v, __n)
#define vmlal_laneq_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int16x4_t, int16x8_t, __builtin_neon_smlal_laneq_4h, __r, __a, __v, __n)
#define vmlal_high_lane_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int16x8_t, int16x4_t, __builtin_neon_smlal2_lane_8h, __r, __a, __v, __n)
#define vmlal_high_laneq_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int16x8_t, int16x8_t, __builtin_neon_smlal2_laneq_8h, __r, __a, __v, __n)
#define vmlsl_lane_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int16x4_t, int16x4_t, __builtin_neon_smlsl_lane_4h, __r, __a, __v, __n)
#define vmlsl_laneq_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int16x4_t, int16x8_t, __builtin_neon_smlsl_laneq_4h, __r, __a, __v, __n)
#define vmlsl_high_lane_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int16x8_t, int16x4_t, __builtin_neon_smlsl2_lane_8h, __r, __a, __v, __n)
#define vmlsl_high_laneq_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int16x8_t, int16x8_t, __builtin_neon_smlsl2_laneq_8h, __r, __a, __v, __n)
#define vmull_lane_s32(__a, __v, __n) __BADC_NEON_ELEM2(int64x2_t, int32x2_t, int32x2_t, __builtin_neon_smull_lane_2s, __a, __v, __n)
#define vmull_laneq_s32(__a, __v, __n) __BADC_NEON_ELEM2(int64x2_t, int32x2_t, int32x4_t, __builtin_neon_smull_laneq_2s, __a, __v, __n)
#define vmull_high_lane_s32(__a, __v, __n) __BADC_NEON_ELEM2(int64x2_t, int32x4_t, int32x2_t, __builtin_neon_smull2_lane_4s, __a, __v, __n)
#define vmull_high_laneq_s32(__a, __v, __n) __BADC_NEON_ELEM2(int64x2_t, int32x4_t, int32x4_t, __builtin_neon_smull2_laneq_4s, __a, __v, __n)
#define vmlal_lane_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int64x2_t, int64x2_t, int32x2_t, int32x2_t, __builtin_neon_smlal_lane_2s, __r, __a, __v, __n)
#define vmlal_laneq_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int64x2_t, int64x2_t, int32x2_t, int32x4_t, __builtin_neon_smlal_laneq_2s, __r, __a, __v, __n)
#define vmlal_high_lane_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int64x2_t, int64x2_t, int32x4_t, int32x2_t, __builtin_neon_smlal2_lane_4s, __r, __a, __v, __n)
#define vmlal_high_laneq_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int64x2_t, int64x2_t, int32x4_t, int32x4_t, __builtin_neon_smlal2_laneq_4s, __r, __a, __v, __n)
#define vmlsl_lane_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int64x2_t, int64x2_t, int32x2_t, int32x2_t, __builtin_neon_smlsl_lane_2s, __r, __a, __v, __n)
#define vmlsl_laneq_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int64x2_t, int64x2_t, int32x2_t, int32x4_t, __builtin_neon_smlsl_laneq_2s, __r, __a, __v, __n)
#define vmlsl_high_lane_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int64x2_t, int64x2_t, int32x4_t, int32x2_t, __builtin_neon_smlsl2_lane_4s, __r, __a, __v, __n)
#define vmlsl_high_laneq_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int64x2_t, int64x2_t, int32x4_t, int32x4_t, __builtin_neon_smlsl2_laneq_4s, __r, __a, __v, __n)
#define vmull_lane_u16(__a, __v, __n) __BADC_NEON_ELEM2(uint32x4_t, uint16x4_t, uint16x4_t, __builtin_neon_umull_lane_4h, __a, __v, __n)
#define vmull_laneq_u16(__a, __v, __n) __BADC_NEON_ELEM2(uint32x4_t, uint16x4_t, uint16x8_t, __builtin_neon_umull_laneq_4h, __a, __v, __n)
#define vmull_high_lane_u16(__a, __v, __n) __BADC_NEON_ELEM2(uint32x4_t, uint16x8_t, uint16x4_t, __builtin_neon_umull2_lane_8h, __a, __v, __n)
#define vmull_high_laneq_u16(__a, __v, __n) __BADC_NEON_ELEM2(uint32x4_t, uint16x8_t, uint16x8_t, __builtin_neon_umull2_laneq_8h, __a, __v, __n)
#define vmlal_lane_u16(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint32x4_t, uint32x4_t, uint16x4_t, uint16x4_t, __builtin_neon_umlal_lane_4h, __r, __a, __v, __n)
#define vmlal_laneq_u16(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint32x4_t, uint32x4_t, uint16x4_t, uint16x8_t, __builtin_neon_umlal_laneq_4h, __r, __a, __v, __n)
#define vmlal_high_lane_u16(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint32x4_t, uint32x4_t, uint16x8_t, uint16x4_t, __builtin_neon_umlal2_lane_8h, __r, __a, __v, __n)
#define vmlal_high_laneq_u16(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint32x4_t, uint32x4_t, uint16x8_t, uint16x8_t, __builtin_neon_umlal2_laneq_8h, __r, __a, __v, __n)
#define vmlsl_lane_u16(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint32x4_t, uint32x4_t, uint16x4_t, uint16x4_t, __builtin_neon_umlsl_lane_4h, __r, __a, __v, __n)
#define vmlsl_laneq_u16(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint32x4_t, uint32x4_t, uint16x4_t, uint16x8_t, __builtin_neon_umlsl_laneq_4h, __r, __a, __v, __n)
#define vmlsl_high_lane_u16(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint32x4_t, uint32x4_t, uint16x8_t, uint16x4_t, __builtin_neon_umlsl2_lane_8h, __r, __a, __v, __n)
#define vmlsl_high_laneq_u16(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint32x4_t, uint32x4_t, uint16x8_t, uint16x8_t, __builtin_neon_umlsl2_laneq_8h, __r, __a, __v, __n)
#define vmull_lane_u32(__a, __v, __n) __BADC_NEON_ELEM2(uint64x2_t, uint32x2_t, uint32x2_t, __builtin_neon_umull_lane_2s, __a, __v, __n)
#define vmull_laneq_u32(__a, __v, __n) __BADC_NEON_ELEM2(uint64x2_t, uint32x2_t, uint32x4_t, __builtin_neon_umull_laneq_2s, __a, __v, __n)
#define vmull_high_lane_u32(__a, __v, __n) __BADC_NEON_ELEM2(uint64x2_t, uint32x4_t, uint32x2_t, __builtin_neon_umull2_lane_4s, __a, __v, __n)
#define vmull_high_laneq_u32(__a, __v, __n) __BADC_NEON_ELEM2(uint64x2_t, uint32x4_t, uint32x4_t, __builtin_neon_umull2_laneq_4s, __a, __v, __n)
#define vmlal_lane_u32(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint64x2_t, uint64x2_t, uint32x2_t, uint32x2_t, __builtin_neon_umlal_lane_2s, __r, __a, __v, __n)
#define vmlal_laneq_u32(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint64x2_t, uint64x2_t, uint32x2_t, uint32x4_t, __builtin_neon_umlal_laneq_2s, __r, __a, __v, __n)
#define vmlal_high_lane_u32(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint64x2_t, uint64x2_t, uint32x4_t, uint32x2_t, __builtin_neon_umlal2_lane_4s, __r, __a, __v, __n)
#define vmlal_high_laneq_u32(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint64x2_t, uint64x2_t, uint32x4_t, uint32x4_t, __builtin_neon_umlal2_laneq_4s, __r, __a, __v, __n)
#define vmlsl_lane_u32(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint64x2_t, uint64x2_t, uint32x2_t, uint32x2_t, __builtin_neon_umlsl_lane_2s, __r, __a, __v, __n)
#define vmlsl_laneq_u32(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint64x2_t, uint64x2_t, uint32x2_t, uint32x4_t, __builtin_neon_umlsl_laneq_2s, __r, __a, __v, __n)
#define vmlsl_high_lane_u32(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint64x2_t, uint64x2_t, uint32x4_t, uint32x2_t, __builtin_neon_umlsl2_lane_4s, __r, __a, __v, __n)
#define vmlsl_high_laneq_u32(__r, __a, __v, __n) __BADC_NEON_ELEM3(uint64x2_t, uint64x2_t, uint32x4_t, uint32x4_t, __builtin_neon_umlsl2_laneq_4s, __r, __a, __v, __n)
#define vqdmull_lane_s16(__a, __v, __n) __BADC_NEON_ELEM2(int32x4_t, int16x4_t, int16x4_t, __builtin_neon_sqdmull_lane_4h, __a, __v, __n)
#define vqdmull_laneq_s16(__a, __v, __n) __BADC_NEON_ELEM2(int32x4_t, int16x4_t, int16x8_t, __builtin_neon_sqdmull_laneq_4h, __a, __v, __n)
#define vqdmull_high_lane_s16(__a, __v, __n) __BADC_NEON_ELEM2(int32x4_t, int16x8_t, int16x4_t, __builtin_neon_sqdmull2_lane_8h, __a, __v, __n)
#define vqdmull_high_laneq_s16(__a, __v, __n) __BADC_NEON_ELEM2(int32x4_t, int16x8_t, int16x8_t, __builtin_neon_sqdmull2_laneq_8h, __a, __v, __n)
#define vqdmlal_lane_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int16x4_t, int16x4_t, __builtin_neon_sqdmlal_lane_4h, __r, __a, __v, __n)
#define vqdmlal_laneq_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int16x4_t, int16x8_t, __builtin_neon_sqdmlal_laneq_4h, __r, __a, __v, __n)
#define vqdmlal_high_lane_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int16x8_t, int16x4_t, __builtin_neon_sqdmlal2_lane_8h, __r, __a, __v, __n)
#define vqdmlal_high_laneq_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int16x8_t, int16x8_t, __builtin_neon_sqdmlal2_laneq_8h, __r, __a, __v, __n)
#define vqdmlsl_lane_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int16x4_t, int16x4_t, __builtin_neon_sqdmlsl_lane_4h, __r, __a, __v, __n)
#define vqdmlsl_laneq_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int16x4_t, int16x8_t, __builtin_neon_sqdmlsl_laneq_4h, __r, __a, __v, __n)
#define vqdmlsl_high_lane_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int16x8_t, int16x4_t, __builtin_neon_sqdmlsl2_lane_8h, __r, __a, __v, __n)
#define vqdmlsl_high_laneq_s16(__r, __a, __v, __n) __BADC_NEON_ELEM3(int32x4_t, int32x4_t, int16x8_t, int16x8_t, __builtin_neon_sqdmlsl2_laneq_8h, __r, __a, __v, __n)
#define vqdmull_lane_s32(__a, __v, __n) __BADC_NEON_ELEM2(int64x2_t, int32x2_t, int32x2_t, __builtin_neon_sqdmull_lane_2s, __a, __v, __n)
#define vqdmull_laneq_s32(__a, __v, __n) __BADC_NEON_ELEM2(int64x2_t, int32x2_t, int32x4_t, __builtin_neon_sqdmull_laneq_2s, __a, __v, __n)
#define vqdmull_high_lane_s32(__a, __v, __n) __BADC_NEON_ELEM2(int64x2_t, int32x4_t, int32x2_t, __builtin_neon_sqdmull2_lane_4s, __a, __v, __n)
#define vqdmull_high_laneq_s32(__a, __v, __n) __BADC_NEON_ELEM2(int64x2_t, int32x4_t, int32x4_t, __builtin_neon_sqdmull2_laneq_4s, __a, __v, __n)
#define vqdmlal_lane_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int64x2_t, int64x2_t, int32x2_t, int32x2_t, __builtin_neon_sqdmlal_lane_2s, __r, __a, __v, __n)
#define vqdmlal_laneq_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int64x2_t, int64x2_t, int32x2_t, int32x4_t, __builtin_neon_sqdmlal_laneq_2s, __r, __a, __v, __n)
#define vqdmlal_high_lane_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int64x2_t, int64x2_t, int32x4_t, int32x2_t, __builtin_neon_sqdmlal2_lane_4s, __r, __a, __v, __n)
#define vqdmlal_high_laneq_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int64x2_t, int64x2_t, int32x4_t, int32x4_t, __builtin_neon_sqdmlal2_laneq_4s, __r, __a, __v, __n)
#define vqdmlsl_lane_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int64x2_t, int64x2_t, int32x2_t, int32x2_t, __builtin_neon_sqdmlsl_lane_2s, __r, __a, __v, __n)
#define vqdmlsl_laneq_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int64x2_t, int64x2_t, int32x2_t, int32x4_t, __builtin_neon_sqdmlsl_laneq_2s, __r, __a, __v, __n)
#define vqdmlsl_high_lane_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int64x2_t, int64x2_t, int32x4_t, int32x2_t, __builtin_neon_sqdmlsl2_lane_4s, __r, __a, __v, __n)
#define vqdmlsl_high_laneq_s32(__r, __a, __v, __n) __BADC_NEON_ELEM3(int64x2_t, int64x2_t, int32x4_t, int32x4_t, __builtin_neon_sqdmlsl2_laneq_4s, __r, __a, __v, __n)
__BADC_INTRIN int16x4_t vmul_n_s16(int16x4_t __a, int16_t __b) { return vmul_lane_s16(__a, ((int16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN int16x8_t vmulq_n_s16(int16x8_t __a, int16_t __b) { return vmulq_lane_s16(__a, ((int16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN int16x4_t vmla_n_s16(int16x4_t __r, int16x4_t __a, int16_t __b) { return vmla_lane_s16(__r, __a, ((int16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN int16x8_t vmlaq_n_s16(int16x8_t __r, int16x8_t __a, int16_t __b) { return vmlaq_lane_s16(__r, __a, ((int16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN int16x4_t vmls_n_s16(int16x4_t __r, int16x4_t __a, int16_t __b) { return vmls_lane_s16(__r, __a, ((int16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN int16x8_t vmlsq_n_s16(int16x8_t __r, int16x8_t __a, int16_t __b) { return vmlsq_lane_s16(__r, __a, ((int16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN int32x2_t vmul_n_s32(int32x2_t __a, int32_t __b) { return vmul_lane_s32(__a, ((int32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN int32x4_t vmulq_n_s32(int32x4_t __a, int32_t __b) { return vmulq_lane_s32(__a, ((int32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN int32x2_t vmla_n_s32(int32x2_t __r, int32x2_t __a, int32_t __b) { return vmla_lane_s32(__r, __a, ((int32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN int32x4_t vmlaq_n_s32(int32x4_t __r, int32x4_t __a, int32_t __b) { return vmlaq_lane_s32(__r, __a, ((int32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN int32x2_t vmls_n_s32(int32x2_t __r, int32x2_t __a, int32_t __b) { return vmls_lane_s32(__r, __a, ((int32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN int32x4_t vmlsq_n_s32(int32x4_t __r, int32x4_t __a, int32_t __b) { return vmlsq_lane_s32(__r, __a, ((int32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN uint16x4_t vmul_n_u16(uint16x4_t __a, uint16_t __b) { return vmul_lane_u16(__a, ((uint16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN uint16x8_t vmulq_n_u16(uint16x8_t __a, uint16_t __b) { return vmulq_lane_u16(__a, ((uint16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN uint16x4_t vmla_n_u16(uint16x4_t __r, uint16x4_t __a, uint16_t __b) { return vmla_lane_u16(__r, __a, ((uint16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN uint16x8_t vmlaq_n_u16(uint16x8_t __r, uint16x8_t __a, uint16_t __b) { return vmlaq_lane_u16(__r, __a, ((uint16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN uint16x4_t vmls_n_u16(uint16x4_t __r, uint16x4_t __a, uint16_t __b) { return vmls_lane_u16(__r, __a, ((uint16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN uint16x8_t vmlsq_n_u16(uint16x8_t __r, uint16x8_t __a, uint16_t __b) { return vmlsq_lane_u16(__r, __a, ((uint16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN uint32x2_t vmul_n_u32(uint32x2_t __a, uint32_t __b) { return vmul_lane_u32(__a, ((uint32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN uint32x4_t vmulq_n_u32(uint32x4_t __a, uint32_t __b) { return vmulq_lane_u32(__a, ((uint32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN uint32x2_t vmla_n_u32(uint32x2_t __r, uint32x2_t __a, uint32_t __b) { return vmla_lane_u32(__r, __a, ((uint32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN uint32x4_t vmlaq_n_u32(uint32x4_t __r, uint32x4_t __a, uint32_t __b) { return vmlaq_lane_u32(__r, __a, ((uint32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN uint32x2_t vmls_n_u32(uint32x2_t __r, uint32x2_t __a, uint32_t __b) { return vmls_lane_u32(__r, __a, ((uint32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN uint32x4_t vmlsq_n_u32(uint32x4_t __r, uint32x4_t __a, uint32_t __b) { return vmlsq_lane_u32(__r, __a, ((uint32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN float32x2_t vmul_n_f32(float32x2_t __a, float32_t __b) { return vmul_lane_f32(__a, ((float32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN float32x4_t vmulq_n_f32(float32x4_t __a, float32_t __b) { return vmulq_lane_f32(__a, ((float32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN float32x2_t vmla_n_f32(float32x2_t __r, float32x2_t __a, float32_t __b) { return vmla_lane_f32(__r, __a, ((float32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN float32x4_t vmlaq_n_f32(float32x4_t __r, float32x4_t __a, float32_t __b) { return vmlaq_lane_f32(__r, __a, ((float32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN float32x2_t vmls_n_f32(float32x2_t __r, float32x2_t __a, float32_t __b) { return vmls_lane_f32(__r, __a, ((float32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN float32x4_t vmlsq_n_f32(float32x4_t __r, float32x4_t __a, float32_t __b) { return vmlsq_lane_f32(__r, __a, ((float32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN float64x1_t vmul_n_f64(float64x1_t __a, float64_t __b) { return vmul_lane_f64(__a, ((float64x1_t){__BADC_NEON_N_d(__b)}), 0); }
__BADC_INTRIN float64x2_t vmulq_n_f64(float64x2_t __a, float64_t __b) { return vmulq_lane_f64(__a, ((float64x1_t){__BADC_NEON_N_d(__b)}), 0); }
__BADC_INTRIN float32x2_t vfma_n_f32(float32x2_t __r, float32x2_t __a, float32_t __b) { return vfma_lane_f32(__r, __a, ((float32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN float32x4_t vfmaq_n_f32(float32x4_t __r, float32x4_t __a, float32_t __b) { return vfmaq_lane_f32(__r, __a, ((float32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN float32x2_t vfms_n_f32(float32x2_t __r, float32x2_t __a, float32_t __b) { return vfms_lane_f32(__r, __a, ((float32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN float32x4_t vfmsq_n_f32(float32x4_t __r, float32x4_t __a, float32_t __b) { return vfmsq_lane_f32(__r, __a, ((float32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN float64x1_t vfma_n_f64(float64x1_t __r, float64x1_t __a, float64_t __b) { return vfma_lane_f64(__r, __a, ((float64x1_t){__BADC_NEON_N_d(__b)}), 0); }
__BADC_INTRIN float64x2_t vfmaq_n_f64(float64x2_t __r, float64x2_t __a, float64_t __b) { return vfmaq_lane_f64(__r, __a, ((float64x1_t){__BADC_NEON_N_d(__b)}), 0); }
__BADC_INTRIN float64x1_t vfms_n_f64(float64x1_t __r, float64x1_t __a, float64_t __b) { return vfms_lane_f64(__r, __a, ((float64x1_t){__BADC_NEON_N_d(__b)}), 0); }
__BADC_INTRIN float64x2_t vfmsq_n_f64(float64x2_t __r, float64x2_t __a, float64_t __b) { return vfmsq_lane_f64(__r, __a, ((float64x1_t){__BADC_NEON_N_d(__b)}), 0); }
__BADC_INTRIN int32x4_t vmull_n_s16(int16x4_t __a, int16_t __b) { return vmull_lane_s16(__a, ((int16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN int32x4_t vmull_high_n_s16(int16x8_t __a, int16_t __b) { return vmull_high_lane_s16(__a, ((int16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN int32x4_t vmlal_n_s16(int32x4_t __r, int16x4_t __a, int16_t __b) { return vmlal_lane_s16(__r, __a, ((int16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN int32x4_t vmlal_high_n_s16(int32x4_t __r, int16x8_t __a, int16_t __b) { return vmlal_high_lane_s16(__r, __a, ((int16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN int32x4_t vmlsl_n_s16(int32x4_t __r, int16x4_t __a, int16_t __b) { return vmlsl_lane_s16(__r, __a, ((int16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN int32x4_t vmlsl_high_n_s16(int32x4_t __r, int16x8_t __a, int16_t __b) { return vmlsl_high_lane_s16(__r, __a, ((int16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN int64x2_t vmull_n_s32(int32x2_t __a, int32_t __b) { return vmull_lane_s32(__a, ((int32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN int64x2_t vmull_high_n_s32(int32x4_t __a, int32_t __b) { return vmull_high_lane_s32(__a, ((int32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN int64x2_t vmlal_n_s32(int64x2_t __r, int32x2_t __a, int32_t __b) { return vmlal_lane_s32(__r, __a, ((int32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN int64x2_t vmlal_high_n_s32(int64x2_t __r, int32x4_t __a, int32_t __b) { return vmlal_high_lane_s32(__r, __a, ((int32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN int64x2_t vmlsl_n_s32(int64x2_t __r, int32x2_t __a, int32_t __b) { return vmlsl_lane_s32(__r, __a, ((int32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN int64x2_t vmlsl_high_n_s32(int64x2_t __r, int32x4_t __a, int32_t __b) { return vmlsl_high_lane_s32(__r, __a, ((int32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN uint32x4_t vmull_n_u16(uint16x4_t __a, uint16_t __b) { return vmull_lane_u16(__a, ((uint16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN uint32x4_t vmull_high_n_u16(uint16x8_t __a, uint16_t __b) { return vmull_high_lane_u16(__a, ((uint16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN uint32x4_t vmlal_n_u16(uint32x4_t __r, uint16x4_t __a, uint16_t __b) { return vmlal_lane_u16(__r, __a, ((uint16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN uint32x4_t vmlal_high_n_u16(uint32x4_t __r, uint16x8_t __a, uint16_t __b) { return vmlal_high_lane_u16(__r, __a, ((uint16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN uint32x4_t vmlsl_n_u16(uint32x4_t __r, uint16x4_t __a, uint16_t __b) { return vmlsl_lane_u16(__r, __a, ((uint16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN uint32x4_t vmlsl_high_n_u16(uint32x4_t __r, uint16x8_t __a, uint16_t __b) { return vmlsl_high_lane_u16(__r, __a, ((uint16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN uint64x2_t vmull_n_u32(uint32x2_t __a, uint32_t __b) { return vmull_lane_u32(__a, ((uint32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN uint64x2_t vmull_high_n_u32(uint32x4_t __a, uint32_t __b) { return vmull_high_lane_u32(__a, ((uint32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN uint64x2_t vmlal_n_u32(uint64x2_t __r, uint32x2_t __a, uint32_t __b) { return vmlal_lane_u32(__r, __a, ((uint32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN uint64x2_t vmlal_high_n_u32(uint64x2_t __r, uint32x4_t __a, uint32_t __b) { return vmlal_high_lane_u32(__r, __a, ((uint32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN uint64x2_t vmlsl_n_u32(uint64x2_t __r, uint32x2_t __a, uint32_t __b) { return vmlsl_lane_u32(__r, __a, ((uint32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN uint64x2_t vmlsl_high_n_u32(uint64x2_t __r, uint32x4_t __a, uint32_t __b) { return vmlsl_high_lane_u32(__r, __a, ((uint32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN int16x4_t vqdmulh_n_s16(int16x4_t __a, int16_t __b) { return vqdmulh_lane_s16(__a, ((int16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN int16x8_t vqdmulhq_n_s16(int16x8_t __a, int16_t __b) { return vqdmulhq_lane_s16(__a, ((int16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN int16x4_t vqrdmulh_n_s16(int16x4_t __a, int16_t __b) { return vqrdmulh_lane_s16(__a, ((int16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN int16x8_t vqrdmulhq_n_s16(int16x8_t __a, int16_t __b) { return vqrdmulhq_lane_s16(__a, ((int16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN int32x4_t vqdmull_n_s16(int16x4_t __a, int16_t __b) { return vqdmull_lane_s16(__a, ((int16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN int32x4_t vqdmull_high_n_s16(int16x8_t __a, int16_t __b) { return vqdmull_high_lane_s16(__a, ((int16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN int32x4_t vqdmlal_n_s16(int32x4_t __r, int16x4_t __a, int16_t __b) { return vqdmlal_lane_s16(__r, __a, ((int16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN int32x4_t vqdmlal_high_n_s16(int32x4_t __r, int16x8_t __a, int16_t __b) { return vqdmlal_high_lane_s16(__r, __a, ((int16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN int32x4_t vqdmlsl_n_s16(int32x4_t __r, int16x4_t __a, int16_t __b) { return vqdmlsl_lane_s16(__r, __a, ((int16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN int32x4_t vqdmlsl_high_n_s16(int32x4_t __r, int16x8_t __a, int16_t __b) { return vqdmlsl_high_lane_s16(__r, __a, ((int16x4_t){__BADC_NEON_N_4h(__b)}), 0); }
__BADC_INTRIN int32x2_t vqdmulh_n_s32(int32x2_t __a, int32_t __b) { return vqdmulh_lane_s32(__a, ((int32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN int32x4_t vqdmulhq_n_s32(int32x4_t __a, int32_t __b) { return vqdmulhq_lane_s32(__a, ((int32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN int32x2_t vqrdmulh_n_s32(int32x2_t __a, int32_t __b) { return vqrdmulh_lane_s32(__a, ((int32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN int32x4_t vqrdmulhq_n_s32(int32x4_t __a, int32_t __b) { return vqrdmulhq_lane_s32(__a, ((int32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN int64x2_t vqdmull_n_s32(int32x2_t __a, int32_t __b) { return vqdmull_lane_s32(__a, ((int32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN int64x2_t vqdmull_high_n_s32(int32x4_t __a, int32_t __b) { return vqdmull_high_lane_s32(__a, ((int32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN int64x2_t vqdmlal_n_s32(int64x2_t __r, int32x2_t __a, int32_t __b) { return vqdmlal_lane_s32(__r, __a, ((int32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN int64x2_t vqdmlal_high_n_s32(int64x2_t __r, int32x4_t __a, int32_t __b) { return vqdmlal_high_lane_s32(__r, __a, ((int32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN int64x2_t vqdmlsl_n_s32(int64x2_t __r, int32x2_t __a, int32_t __b) { return vqdmlsl_lane_s32(__r, __a, ((int32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
__BADC_INTRIN int64x2_t vqdmlsl_high_n_s32(int64x2_t __r, int32x4_t __a, int32_t __b) { return vqdmlsl_high_lane_s32(__r, __a, ((int32x2_t){__BADC_NEON_N_2s(__b)}), 0); }
