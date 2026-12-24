/* Shifts by an immediate in [r, bits - 1 + r]: r is 0 for the left shifts,
 * 1 for the right ones. SHA accumulates into or inserts into __a; SHN
 * narrows. */
#define __BADC_NEON_SHIFT_RANGE(__n, r, __e)                              \
    _Static_assert((__n) >= (r) && (__n) < 8 * (int)sizeof(__e) + (r), "shift count out of range")
#define __BADC_NEON_SHB(T, stem, A, r, __a, __n) __extension__({          \
    T __sa = (__a);                                                       \
    __BADC_NEON_SHIFT_RANGE(__n, r, __sa[0]);                             \
    (T)__BADC_NEON_B(stem, A)(__sa, __n);                                 \
})
#define __BADC_NEON_SHA(T, stem, A, r, __a, __b, __n) __extension__({     \
    T __sa = (__a), __sb = (__b);                                         \
    __BADC_NEON_SHIFT_RANGE(__n, r, __sa[0]);                             \
    (T)__BADC_NEON_B(stem, A)(__sa, __sb, __n);                           \
})
#define __BADC_NEON_SHN(R, T, stem, RA, TA, __a, __n) __extension__({     \
    T __sa = (__a);                                                       \
    R __sr;                                                               \
    __BADC_NEON_SHIFT_RANGE(__n, 1, __sr[0]);                             \
    (R)__BADC_NEON_B(stem, TA)(__sa, __n);                                \
})

#define vshl_n_s8(__a, __n) __BADC_NEON_SHB(int8x8_t, __builtin_neon_shl, 8b, 0, __a, __n)
#define vshlq_n_s8(__a, __n) __BADC_NEON_SHB(int8x16_t, __builtin_neon_shl, 16b, 0, __a, __n)
#define vqshl_n_s8(__a, __n) __BADC_NEON_SHB(int8x8_t, __builtin_neon_sqshl_n, 8b, 0, __a, __n)
#define vqshlq_n_s8(__a, __n) __BADC_NEON_SHB(int8x16_t, __builtin_neon_sqshl_n, 16b, 0, __a, __n)
#define vshr_n_s8(__a, __n) __BADC_NEON_SHB(int8x8_t, __builtin_neon_sshr, 8b, 1, __a, __n)
#define vshrq_n_s8(__a, __n) __BADC_NEON_SHB(int8x16_t, __builtin_neon_sshr, 16b, 1, __a, __n)
#define vrshr_n_s8(__a, __n) __BADC_NEON_SHB(int8x8_t, __builtin_neon_srshr, 8b, 1, __a, __n)
#define vrshrq_n_s8(__a, __n) __BADC_NEON_SHB(int8x16_t, __builtin_neon_srshr, 16b, 1, __a, __n)
#define vsra_n_s8(__a, __b, __n) __BADC_NEON_SHA(int8x8_t, __builtin_neon_ssra, 8b, 1, __a, __b, __n)
#define vsraq_n_s8(__a, __b, __n) __BADC_NEON_SHA(int8x16_t, __builtin_neon_ssra, 16b, 1, __a, __b, __n)
#define vrsra_n_s8(__a, __b, __n) __BADC_NEON_SHA(int8x8_t, __builtin_neon_srsra, 8b, 1, __a, __b, __n)
#define vrsraq_n_s8(__a, __b, __n) __BADC_NEON_SHA(int8x16_t, __builtin_neon_srsra, 16b, 1, __a, __b, __n)

#define vshl_n_u8(__a, __n) __BADC_NEON_SHB(uint8x8_t, __builtin_neon_shl, 8b, 0, __a, __n)
#define vshlq_n_u8(__a, __n) __BADC_NEON_SHB(uint8x16_t, __builtin_neon_shl, 16b, 0, __a, __n)
#define vqshl_n_u8(__a, __n) __BADC_NEON_SHB(uint8x8_t, __builtin_neon_uqshl_n, 8b, 0, __a, __n)
#define vqshlq_n_u8(__a, __n) __BADC_NEON_SHB(uint8x16_t, __builtin_neon_uqshl_n, 16b, 0, __a, __n)
#define vshr_n_u8(__a, __n) __BADC_NEON_SHB(uint8x8_t, __builtin_neon_ushr, 8b, 1, __a, __n)
#define vshrq_n_u8(__a, __n) __BADC_NEON_SHB(uint8x16_t, __builtin_neon_ushr, 16b, 1, __a, __n)
#define vrshr_n_u8(__a, __n) __BADC_NEON_SHB(uint8x8_t, __builtin_neon_urshr, 8b, 1, __a, __n)
#define vrshrq_n_u8(__a, __n) __BADC_NEON_SHB(uint8x16_t, __builtin_neon_urshr, 16b, 1, __a, __n)
#define vsra_n_u8(__a, __b, __n) __BADC_NEON_SHA(uint8x8_t, __builtin_neon_usra, 8b, 1, __a, __b, __n)
#define vsraq_n_u8(__a, __b, __n) __BADC_NEON_SHA(uint8x16_t, __builtin_neon_usra, 16b, 1, __a, __b, __n)
#define vrsra_n_u8(__a, __b, __n) __BADC_NEON_SHA(uint8x8_t, __builtin_neon_ursra, 8b, 1, __a, __b, __n)
#define vrsraq_n_u8(__a, __b, __n) __BADC_NEON_SHA(uint8x16_t, __builtin_neon_ursra, 16b, 1, __a, __b, __n)

#define vshl_n_s16(__a, __n) __BADC_NEON_SHB(int16x4_t, __builtin_neon_shl, 4h, 0, __a, __n)
#define vshlq_n_s16(__a, __n) __BADC_NEON_SHB(int16x8_t, __builtin_neon_shl, 8h, 0, __a, __n)
#define vqshl_n_s16(__a, __n) __BADC_NEON_SHB(int16x4_t, __builtin_neon_sqshl_n, 4h, 0, __a, __n)
#define vqshlq_n_s16(__a, __n) __BADC_NEON_SHB(int16x8_t, __builtin_neon_sqshl_n, 8h, 0, __a, __n)
#define vshr_n_s16(__a, __n) __BADC_NEON_SHB(int16x4_t, __builtin_neon_sshr, 4h, 1, __a, __n)
#define vshrq_n_s16(__a, __n) __BADC_NEON_SHB(int16x8_t, __builtin_neon_sshr, 8h, 1, __a, __n)
#define vrshr_n_s16(__a, __n) __BADC_NEON_SHB(int16x4_t, __builtin_neon_srshr, 4h, 1, __a, __n)
#define vrshrq_n_s16(__a, __n) __BADC_NEON_SHB(int16x8_t, __builtin_neon_srshr, 8h, 1, __a, __n)
#define vsra_n_s16(__a, __b, __n) __BADC_NEON_SHA(int16x4_t, __builtin_neon_ssra, 4h, 1, __a, __b, __n)
#define vsraq_n_s16(__a, __b, __n) __BADC_NEON_SHA(int16x8_t, __builtin_neon_ssra, 8h, 1, __a, __b, __n)
#define vrsra_n_s16(__a, __b, __n) __BADC_NEON_SHA(int16x4_t, __builtin_neon_srsra, 4h, 1, __a, __b, __n)
#define vrsraq_n_s16(__a, __b, __n) __BADC_NEON_SHA(int16x8_t, __builtin_neon_srsra, 8h, 1, __a, __b, __n)

#define vshl_n_u16(__a, __n) __BADC_NEON_SHB(uint16x4_t, __builtin_neon_shl, 4h, 0, __a, __n)
#define vshlq_n_u16(__a, __n) __BADC_NEON_SHB(uint16x8_t, __builtin_neon_shl, 8h, 0, __a, __n)
#define vqshl_n_u16(__a, __n) __BADC_NEON_SHB(uint16x4_t, __builtin_neon_uqshl_n, 4h, 0, __a, __n)
#define vqshlq_n_u16(__a, __n) __BADC_NEON_SHB(uint16x8_t, __builtin_neon_uqshl_n, 8h, 0, __a, __n)
#define vshr_n_u16(__a, __n) __BADC_NEON_SHB(uint16x4_t, __builtin_neon_ushr, 4h, 1, __a, __n)
#define vshrq_n_u16(__a, __n) __BADC_NEON_SHB(uint16x8_t, __builtin_neon_ushr, 8h, 1, __a, __n)
#define vrshr_n_u16(__a, __n) __BADC_NEON_SHB(uint16x4_t, __builtin_neon_urshr, 4h, 1, __a, __n)
#define vrshrq_n_u16(__a, __n) __BADC_NEON_SHB(uint16x8_t, __builtin_neon_urshr, 8h, 1, __a, __n)
#define vsra_n_u16(__a, __b, __n) __BADC_NEON_SHA(uint16x4_t, __builtin_neon_usra, 4h, 1, __a, __b, __n)
#define vsraq_n_u16(__a, __b, __n) __BADC_NEON_SHA(uint16x8_t, __builtin_neon_usra, 8h, 1, __a, __b, __n)
#define vrsra_n_u16(__a, __b, __n) __BADC_NEON_SHA(uint16x4_t, __builtin_neon_ursra, 4h, 1, __a, __b, __n)
#define vrsraq_n_u16(__a, __b, __n) __BADC_NEON_SHA(uint16x8_t, __builtin_neon_ursra, 8h, 1, __a, __b, __n)

#define vshl_n_s32(__a, __n) __BADC_NEON_SHB(int32x2_t, __builtin_neon_shl, 2s, 0, __a, __n)
#define vshlq_n_s32(__a, __n) __BADC_NEON_SHB(int32x4_t, __builtin_neon_shl, 4s, 0, __a, __n)
#define vqshl_n_s32(__a, __n) __BADC_NEON_SHB(int32x2_t, __builtin_neon_sqshl_n, 2s, 0, __a, __n)
#define vqshlq_n_s32(__a, __n) __BADC_NEON_SHB(int32x4_t, __builtin_neon_sqshl_n, 4s, 0, __a, __n)
#define vshr_n_s32(__a, __n) __BADC_NEON_SHB(int32x2_t, __builtin_neon_sshr, 2s, 1, __a, __n)
#define vshrq_n_s32(__a, __n) __BADC_NEON_SHB(int32x4_t, __builtin_neon_sshr, 4s, 1, __a, __n)
#define vrshr_n_s32(__a, __n) __BADC_NEON_SHB(int32x2_t, __builtin_neon_srshr, 2s, 1, __a, __n)
#define vrshrq_n_s32(__a, __n) __BADC_NEON_SHB(int32x4_t, __builtin_neon_srshr, 4s, 1, __a, __n)
#define vsra_n_s32(__a, __b, __n) __BADC_NEON_SHA(int32x2_t, __builtin_neon_ssra, 2s, 1, __a, __b, __n)
#define vsraq_n_s32(__a, __b, __n) __BADC_NEON_SHA(int32x4_t, __builtin_neon_ssra, 4s, 1, __a, __b, __n)
#define vrsra_n_s32(__a, __b, __n) __BADC_NEON_SHA(int32x2_t, __builtin_neon_srsra, 2s, 1, __a, __b, __n)
#define vrsraq_n_s32(__a, __b, __n) __BADC_NEON_SHA(int32x4_t, __builtin_neon_srsra, 4s, 1, __a, __b, __n)

#define vshl_n_u32(__a, __n) __BADC_NEON_SHB(uint32x2_t, __builtin_neon_shl, 2s, 0, __a, __n)
#define vshlq_n_u32(__a, __n) __BADC_NEON_SHB(uint32x4_t, __builtin_neon_shl, 4s, 0, __a, __n)
#define vqshl_n_u32(__a, __n) __BADC_NEON_SHB(uint32x2_t, __builtin_neon_uqshl_n, 2s, 0, __a, __n)
#define vqshlq_n_u32(__a, __n) __BADC_NEON_SHB(uint32x4_t, __builtin_neon_uqshl_n, 4s, 0, __a, __n)
#define vshr_n_u32(__a, __n) __BADC_NEON_SHB(uint32x2_t, __builtin_neon_ushr, 2s, 1, __a, __n)
#define vshrq_n_u32(__a, __n) __BADC_NEON_SHB(uint32x4_t, __builtin_neon_ushr, 4s, 1, __a, __n)
#define vrshr_n_u32(__a, __n) __BADC_NEON_SHB(uint32x2_t, __builtin_neon_urshr, 2s, 1, __a, __n)
#define vrshrq_n_u32(__a, __n) __BADC_NEON_SHB(uint32x4_t, __builtin_neon_urshr, 4s, 1, __a, __n)
#define vsra_n_u32(__a, __b, __n) __BADC_NEON_SHA(uint32x2_t, __builtin_neon_usra, 2s, 1, __a, __b, __n)
#define vsraq_n_u32(__a, __b, __n) __BADC_NEON_SHA(uint32x4_t, __builtin_neon_usra, 4s, 1, __a, __b, __n)
#define vrsra_n_u32(__a, __b, __n) __BADC_NEON_SHA(uint32x2_t, __builtin_neon_ursra, 2s, 1, __a, __b, __n)
#define vrsraq_n_u32(__a, __b, __n) __BADC_NEON_SHA(uint32x4_t, __builtin_neon_ursra, 4s, 1, __a, __b, __n)

#define vshl_n_s64(__a, __n) __BADC_NEON_SHB(int64x1_t, __builtin_neon_shl, d, 0, __a, __n)
#define vshlq_n_s64(__a, __n) __BADC_NEON_SHB(int64x2_t, __builtin_neon_shl, 2d, 0, __a, __n)
#define vqshl_n_s64(__a, __n) __BADC_NEON_SHB(int64x1_t, __builtin_neon_sqshl_n, d, 0, __a, __n)
#define vqshlq_n_s64(__a, __n) __BADC_NEON_SHB(int64x2_t, __builtin_neon_sqshl_n, 2d, 0, __a, __n)
#define vshr_n_s64(__a, __n) __BADC_NEON_SHB(int64x1_t, __builtin_neon_sshr, d, 1, __a, __n)
#define vshrq_n_s64(__a, __n) __BADC_NEON_SHB(int64x2_t, __builtin_neon_sshr, 2d, 1, __a, __n)
#define vrshr_n_s64(__a, __n) __BADC_NEON_SHB(int64x1_t, __builtin_neon_srshr, d, 1, __a, __n)
#define vrshrq_n_s64(__a, __n) __BADC_NEON_SHB(int64x2_t, __builtin_neon_srshr, 2d, 1, __a, __n)
#define vsra_n_s64(__a, __b, __n) __BADC_NEON_SHA(int64x1_t, __builtin_neon_ssra, d, 1, __a, __b, __n)
#define vsraq_n_s64(__a, __b, __n) __BADC_NEON_SHA(int64x2_t, __builtin_neon_ssra, 2d, 1, __a, __b, __n)
#define vrsra_n_s64(__a, __b, __n) __BADC_NEON_SHA(int64x1_t, __builtin_neon_srsra, d, 1, __a, __b, __n)
#define vrsraq_n_s64(__a, __b, __n) __BADC_NEON_SHA(int64x2_t, __builtin_neon_srsra, 2d, 1, __a, __b, __n)

#define vshl_n_u64(__a, __n) __BADC_NEON_SHB(uint64x1_t, __builtin_neon_shl, d, 0, __a, __n)
#define vshlq_n_u64(__a, __n) __BADC_NEON_SHB(uint64x2_t, __builtin_neon_shl, 2d, 0, __a, __n)
#define vqshl_n_u64(__a, __n) __BADC_NEON_SHB(uint64x1_t, __builtin_neon_uqshl_n, d, 0, __a, __n)
#define vqshlq_n_u64(__a, __n) __BADC_NEON_SHB(uint64x2_t, __builtin_neon_uqshl_n, 2d, 0, __a, __n)
#define vshr_n_u64(__a, __n) __BADC_NEON_SHB(uint64x1_t, __builtin_neon_ushr, d, 1, __a, __n)
#define vshrq_n_u64(__a, __n) __BADC_NEON_SHB(uint64x2_t, __builtin_neon_ushr, 2d, 1, __a, __n)
#define vrshr_n_u64(__a, __n) __BADC_NEON_SHB(uint64x1_t, __builtin_neon_urshr, d, 1, __a, __n)
#define vrshrq_n_u64(__a, __n) __BADC_NEON_SHB(uint64x2_t, __builtin_neon_urshr, 2d, 1, __a, __n)
#define vsra_n_u64(__a, __b, __n) __BADC_NEON_SHA(uint64x1_t, __builtin_neon_usra, d, 1, __a, __b, __n)
#define vsraq_n_u64(__a, __b, __n) __BADC_NEON_SHA(uint64x2_t, __builtin_neon_usra, 2d, 1, __a, __b, __n)
#define vrsra_n_u64(__a, __b, __n) __BADC_NEON_SHA(uint64x1_t, __builtin_neon_ursra, d, 1, __a, __b, __n)
#define vrsraq_n_u64(__a, __b, __n) __BADC_NEON_SHA(uint64x2_t, __builtin_neon_ursra, 2d, 1, __a, __b, __n)

#define vsli_n_s8(__a, __b, __n) __BADC_NEON_SHA(int8x8_t, __builtin_neon_sli, 8b, 0, __a, __b, __n)
#define vsliq_n_s8(__a, __b, __n) __BADC_NEON_SHA(int8x16_t, __builtin_neon_sli, 16b, 0, __a, __b, __n)
#define vsri_n_s8(__a, __b, __n) __BADC_NEON_SHA(int8x8_t, __builtin_neon_sri, 8b, 1, __a, __b, __n)
#define vsriq_n_s8(__a, __b, __n) __BADC_NEON_SHA(int8x16_t, __builtin_neon_sri, 16b, 1, __a, __b, __n)

#define vsli_n_u8(__a, __b, __n) __BADC_NEON_SHA(uint8x8_t, __builtin_neon_sli, 8b, 0, __a, __b, __n)
#define vsliq_n_u8(__a, __b, __n) __BADC_NEON_SHA(uint8x16_t, __builtin_neon_sli, 16b, 0, __a, __b, __n)
#define vsri_n_u8(__a, __b, __n) __BADC_NEON_SHA(uint8x8_t, __builtin_neon_sri, 8b, 1, __a, __b, __n)
#define vsriq_n_u8(__a, __b, __n) __BADC_NEON_SHA(uint8x16_t, __builtin_neon_sri, 16b, 1, __a, __b, __n)

#define vsli_n_p8(__a, __b, __n) __BADC_NEON_SHA(poly8x8_t, __builtin_neon_sli, 8b, 0, __a, __b, __n)
#define vsliq_n_p8(__a, __b, __n) __BADC_NEON_SHA(poly8x16_t, __builtin_neon_sli, 16b, 0, __a, __b, __n)
#define vsri_n_p8(__a, __b, __n) __BADC_NEON_SHA(poly8x8_t, __builtin_neon_sri, 8b, 1, __a, __b, __n)
#define vsriq_n_p8(__a, __b, __n) __BADC_NEON_SHA(poly8x16_t, __builtin_neon_sri, 16b, 1, __a, __b, __n)

#define vsli_n_s16(__a, __b, __n) __BADC_NEON_SHA(int16x4_t, __builtin_neon_sli, 4h, 0, __a, __b, __n)
#define vsliq_n_s16(__a, __b, __n) __BADC_NEON_SHA(int16x8_t, __builtin_neon_sli, 8h, 0, __a, __b, __n)
#define vsri_n_s16(__a, __b, __n) __BADC_NEON_SHA(int16x4_t, __builtin_neon_sri, 4h, 1, __a, __b, __n)
#define vsriq_n_s16(__a, __b, __n) __BADC_NEON_SHA(int16x8_t, __builtin_neon_sri, 8h, 1, __a, __b, __n)

#define vsli_n_u16(__a, __b, __n) __BADC_NEON_SHA(uint16x4_t, __builtin_neon_sli, 4h, 0, __a, __b, __n)
#define vsliq_n_u16(__a, __b, __n) __BADC_NEON_SHA(uint16x8_t, __builtin_neon_sli, 8h, 0, __a, __b, __n)
#define vsri_n_u16(__a, __b, __n) __BADC_NEON_SHA(uint16x4_t, __builtin_neon_sri, 4h, 1, __a, __b, __n)
#define vsriq_n_u16(__a, __b, __n) __BADC_NEON_SHA(uint16x8_t, __builtin_neon_sri, 8h, 1, __a, __b, __n)

#define vsli_n_p16(__a, __b, __n) __BADC_NEON_SHA(poly16x4_t, __builtin_neon_sli, 4h, 0, __a, __b, __n)
#define vsliq_n_p16(__a, __b, __n) __BADC_NEON_SHA(poly16x8_t, __builtin_neon_sli, 8h, 0, __a, __b, __n)
#define vsri_n_p16(__a, __b, __n) __BADC_NEON_SHA(poly16x4_t, __builtin_neon_sri, 4h, 1, __a, __b, __n)
#define vsriq_n_p16(__a, __b, __n) __BADC_NEON_SHA(poly16x8_t, __builtin_neon_sri, 8h, 1, __a, __b, __n)

#define vsli_n_s32(__a, __b, __n) __BADC_NEON_SHA(int32x2_t, __builtin_neon_sli, 2s, 0, __a, __b, __n)
#define vsliq_n_s32(__a, __b, __n) __BADC_NEON_SHA(int32x4_t, __builtin_neon_sli, 4s, 0, __a, __b, __n)
#define vsri_n_s32(__a, __b, __n) __BADC_NEON_SHA(int32x2_t, __builtin_neon_sri, 2s, 1, __a, __b, __n)
#define vsriq_n_s32(__a, __b, __n) __BADC_NEON_SHA(int32x4_t, __builtin_neon_sri, 4s, 1, __a, __b, __n)

#define vsli_n_u32(__a, __b, __n) __BADC_NEON_SHA(uint32x2_t, __builtin_neon_sli, 2s, 0, __a, __b, __n)
#define vsliq_n_u32(__a, __b, __n) __BADC_NEON_SHA(uint32x4_t, __builtin_neon_sli, 4s, 0, __a, __b, __n)
#define vsri_n_u32(__a, __b, __n) __BADC_NEON_SHA(uint32x2_t, __builtin_neon_sri, 2s, 1, __a, __b, __n)
#define vsriq_n_u32(__a, __b, __n) __BADC_NEON_SHA(uint32x4_t, __builtin_neon_sri, 4s, 1, __a, __b, __n)

#define vsli_n_s64(__a, __b, __n) __BADC_NEON_SHA(int64x1_t, __builtin_neon_sli, d, 0, __a, __b, __n)
#define vsliq_n_s64(__a, __b, __n) __BADC_NEON_SHA(int64x2_t, __builtin_neon_sli, 2d, 0, __a, __b, __n)
#define vsri_n_s64(__a, __b, __n) __BADC_NEON_SHA(int64x1_t, __builtin_neon_sri, d, 1, __a, __b, __n)
#define vsriq_n_s64(__a, __b, __n) __BADC_NEON_SHA(int64x2_t, __builtin_neon_sri, 2d, 1, __a, __b, __n)

#define vsli_n_u64(__a, __b, __n) __BADC_NEON_SHA(uint64x1_t, __builtin_neon_sli, d, 0, __a, __b, __n)
#define vsliq_n_u64(__a, __b, __n) __BADC_NEON_SHA(uint64x2_t, __builtin_neon_sli, 2d, 0, __a, __b, __n)
#define vsri_n_u64(__a, __b, __n) __BADC_NEON_SHA(uint64x1_t, __builtin_neon_sri, d, 1, __a, __b, __n)
#define vsriq_n_u64(__a, __b, __n) __BADC_NEON_SHA(uint64x2_t, __builtin_neon_sri, 2d, 1, __a, __b, __n)

#define vsli_n_p64(__a, __b, __n) __BADC_NEON_SHA(poly64x1_t, __builtin_neon_sli, d, 0, __a, __b, __n)
#define vsliq_n_p64(__a, __b, __n) __BADC_NEON_SHA(poly64x2_t, __builtin_neon_sli, 2d, 0, __a, __b, __n)
#define vsri_n_p64(__a, __b, __n) __BADC_NEON_SHA(poly64x1_t, __builtin_neon_sri, d, 1, __a, __b, __n)
#define vsriq_n_p64(__a, __b, __n) __BADC_NEON_SHA(poly64x2_t, __builtin_neon_sri, 2d, 1, __a, __b, __n)

#define vshrn_n_s16(__a, __n) __BADC_NEON_SHN(int8x8_t, int16x8_t, __builtin_neon_shrn, 8b, 8h, __a, __n)
#define vrshrn_n_s16(__a, __n) __BADC_NEON_SHN(int8x8_t, int16x8_t, __builtin_neon_rshrn, 8b, 8h, __a, __n)
#define vshrn_n_u16(__a, __n) __BADC_NEON_SHN(uint8x8_t, uint16x8_t, __builtin_neon_shrn, 8b, 8h, __a, __n)
#define vrshrn_n_u16(__a, __n) __BADC_NEON_SHN(uint8x8_t, uint16x8_t, __builtin_neon_rshrn, 8b, 8h, __a, __n)
#define vshrn_n_s32(__a, __n) __BADC_NEON_SHN(int16x4_t, int32x4_t, __builtin_neon_shrn, 4h, 4s, __a, __n)
#define vrshrn_n_s32(__a, __n) __BADC_NEON_SHN(int16x4_t, int32x4_t, __builtin_neon_rshrn, 4h, 4s, __a, __n)
#define vshrn_n_u32(__a, __n) __BADC_NEON_SHN(uint16x4_t, uint32x4_t, __builtin_neon_shrn, 4h, 4s, __a, __n)
#define vrshrn_n_u32(__a, __n) __BADC_NEON_SHN(uint16x4_t, uint32x4_t, __builtin_neon_rshrn, 4h, 4s, __a, __n)
#define vshrn_n_s64(__a, __n) __BADC_NEON_SHN(int32x2_t, int64x2_t, __builtin_neon_shrn, 2s, 2d, __a, __n)
#define vrshrn_n_s64(__a, __n) __BADC_NEON_SHN(int32x2_t, int64x2_t, __builtin_neon_rshrn, 2s, 2d, __a, __n)
#define vshrn_n_u64(__a, __n) __BADC_NEON_SHN(uint32x2_t, uint64x2_t, __builtin_neon_shrn, 2s, 2d, __a, __n)
#define vrshrn_n_u64(__a, __n) __BADC_NEON_SHN(uint32x2_t, uint64x2_t, __builtin_neon_rshrn, 2s, 2d, __a, __n)

/* The saturating narrowing shifts: the wide lanes shifted right by an
 * immediate in [1, narrow bits], rounding in the vqr forms, saturated to
 * the narrow type (vqshrun: signed to unsigned). The _high forms place the
 * result above the first operand. */
#define vqshrn_n_s16(__a, __n) __BADC_NEON_SHN(int8x8_t, int16x8_t, __builtin_neon_sqshrn, 8b, 8h, __a, __n)
#define vqshrn_n_s32(__a, __n) __BADC_NEON_SHN(int16x4_t, int32x4_t, __builtin_neon_sqshrn, 4h, 4s, __a, __n)
#define vqshrn_n_s64(__a, __n) __BADC_NEON_SHN(int32x2_t, int64x2_t, __builtin_neon_sqshrn, 2s, 2d, __a, __n)
#define vqshrn_n_u16(__a, __n) __BADC_NEON_SHN(uint8x8_t, uint16x8_t, __builtin_neon_uqshrn, 8b, 8h, __a, __n)
#define vqshrn_n_u32(__a, __n) __BADC_NEON_SHN(uint16x4_t, uint32x4_t, __builtin_neon_uqshrn, 4h, 4s, __a, __n)
#define vqshrn_n_u64(__a, __n) __BADC_NEON_SHN(uint32x2_t, uint64x2_t, __builtin_neon_uqshrn, 2s, 2d, __a, __n)
#define vqrshrn_n_s16(__a, __n) __BADC_NEON_SHN(int8x8_t, int16x8_t, __builtin_neon_sqrshrn, 8b, 8h, __a, __n)
#define vqrshrn_n_s32(__a, __n) __BADC_NEON_SHN(int16x4_t, int32x4_t, __builtin_neon_sqrshrn, 4h, 4s, __a, __n)
#define vqrshrn_n_s64(__a, __n) __BADC_NEON_SHN(int32x2_t, int64x2_t, __builtin_neon_sqrshrn, 2s, 2d, __a, __n)
#define vqrshrn_n_u16(__a, __n) __BADC_NEON_SHN(uint8x8_t, uint16x8_t, __builtin_neon_uqrshrn, 8b, 8h, __a, __n)
#define vqrshrn_n_u32(__a, __n) __BADC_NEON_SHN(uint16x4_t, uint32x4_t, __builtin_neon_uqrshrn, 4h, 4s, __a, __n)
#define vqrshrn_n_u64(__a, __n) __BADC_NEON_SHN(uint32x2_t, uint64x2_t, __builtin_neon_uqrshrn, 2s, 2d, __a, __n)
#define vqshrun_n_s16(__a, __n) __BADC_NEON_SHN(uint8x8_t, int16x8_t, __builtin_neon_sqshrun, 8b, 8h, __a, __n)
#define vqshrun_n_s32(__a, __n) __BADC_NEON_SHN(uint16x4_t, int32x4_t, __builtin_neon_sqshrun, 4h, 4s, __a, __n)
#define vqshrun_n_s64(__a, __n) __BADC_NEON_SHN(uint32x2_t, int64x2_t, __builtin_neon_sqshrun, 2s, 2d, __a, __n)
#define vqrshrun_n_s16(__a, __n) __BADC_NEON_SHN(uint8x8_t, int16x8_t, __builtin_neon_sqrshrun, 8b, 8h, __a, __n)
#define vqrshrun_n_s32(__a, __n) __BADC_NEON_SHN(uint16x4_t, int32x4_t, __builtin_neon_sqrshrun, 4h, 4s, __a, __n)
#define vqrshrun_n_s64(__a, __n) __BADC_NEON_SHN(uint32x2_t, int64x2_t, __builtin_neon_sqrshrun, 2s, 2d, __a, __n)
#define vshrn_high_n_s16(__r, __a, __n) vcombine_s8((__r), vshrn_n_s16(__a, __n))
#define vshrn_high_n_s32(__r, __a, __n) vcombine_s16((__r), vshrn_n_s32(__a, __n))
#define vshrn_high_n_s64(__r, __a, __n) vcombine_s32((__r), vshrn_n_s64(__a, __n))
#define vshrn_high_n_u16(__r, __a, __n) vcombine_u8((__r), vshrn_n_u16(__a, __n))
#define vshrn_high_n_u32(__r, __a, __n) vcombine_u16((__r), vshrn_n_u32(__a, __n))
#define vshrn_high_n_u64(__r, __a, __n) vcombine_u32((__r), vshrn_n_u64(__a, __n))
#define vrshrn_high_n_s16(__r, __a, __n) vcombine_s8((__r), vrshrn_n_s16(__a, __n))
#define vrshrn_high_n_s32(__r, __a, __n) vcombine_s16((__r), vrshrn_n_s32(__a, __n))
#define vrshrn_high_n_s64(__r, __a, __n) vcombine_s32((__r), vrshrn_n_s64(__a, __n))
#define vrshrn_high_n_u16(__r, __a, __n) vcombine_u8((__r), vrshrn_n_u16(__a, __n))
#define vrshrn_high_n_u32(__r, __a, __n) vcombine_u16((__r), vrshrn_n_u32(__a, __n))
#define vrshrn_high_n_u64(__r, __a, __n) vcombine_u32((__r), vrshrn_n_u64(__a, __n))
#define vqshrn_high_n_s16(__r, __a, __n) vcombine_s8((__r), vqshrn_n_s16(__a, __n))
#define vqshrn_high_n_s32(__r, __a, __n) vcombine_s16((__r), vqshrn_n_s32(__a, __n))
#define vqshrn_high_n_s64(__r, __a, __n) vcombine_s32((__r), vqshrn_n_s64(__a, __n))
#define vqshrn_high_n_u16(__r, __a, __n) vcombine_u8((__r), vqshrn_n_u16(__a, __n))
#define vqshrn_high_n_u32(__r, __a, __n) vcombine_u16((__r), vqshrn_n_u32(__a, __n))
#define vqshrn_high_n_u64(__r, __a, __n) vcombine_u32((__r), vqshrn_n_u64(__a, __n))
#define vqrshrn_high_n_s16(__r, __a, __n) vcombine_s8((__r), vqrshrn_n_s16(__a, __n))
#define vqrshrn_high_n_s32(__r, __a, __n) vcombine_s16((__r), vqrshrn_n_s32(__a, __n))
#define vqrshrn_high_n_s64(__r, __a, __n) vcombine_s32((__r), vqrshrn_n_s64(__a, __n))
#define vqrshrn_high_n_u16(__r, __a, __n) vcombine_u8((__r), vqrshrn_n_u16(__a, __n))
#define vqrshrn_high_n_u32(__r, __a, __n) vcombine_u16((__r), vqrshrn_n_u32(__a, __n))
#define vqrshrn_high_n_u64(__r, __a, __n) vcombine_u32((__r), vqrshrn_n_u64(__a, __n))
#define vqshrun_high_n_s16(__r, __a, __n) vcombine_u8((__r), vqshrun_n_s16(__a, __n))
#define vqshrun_high_n_s32(__r, __a, __n) vcombine_u16((__r), vqshrun_n_s32(__a, __n))
#define vqshrun_high_n_s64(__r, __a, __n) vcombine_u32((__r), vqshrun_n_s64(__a, __n))
#define vqrshrun_high_n_s16(__r, __a, __n) vcombine_u8((__r), vqrshrun_n_s16(__a, __n))
#define vqrshrun_high_n_s32(__r, __a, __n) vcombine_u16((__r), vqrshrun_n_s32(__a, __n))
#define vqrshrun_high_n_s64(__r, __a, __n) vcombine_u32((__r), vqrshrun_n_s64(__a, __n))

/* vqshlu_n: signed lanes shifted left by an immediate in [0, bits - 1],
 * saturating to the unsigned range. */
#define __BADC_NEON_SHU(R, T, A, __a, __n) __extension__({                \
    T __sa = (__a);                                                       \
    __BADC_NEON_SHIFT_RANGE(__n, 0, __sa[0]);                             \
    (R)__builtin_neon_sqshlu_##A(__sa, __n);                              \
})
#define vqshlu_n_s8(__a, __n) __BADC_NEON_SHU(uint8x8_t, int8x8_t, 8b, __a, __n)
#define vqshluq_n_s8(__a, __n) __BADC_NEON_SHU(uint8x16_t, int8x16_t, 16b, __a, __n)
#define vqshlu_n_s16(__a, __n) __BADC_NEON_SHU(uint16x4_t, int16x4_t, 4h, __a, __n)
#define vqshluq_n_s16(__a, __n) __BADC_NEON_SHU(uint16x8_t, int16x8_t, 8h, __a, __n)
#define vqshlu_n_s32(__a, __n) __BADC_NEON_SHU(uint32x2_t, int32x2_t, 2s, __a, __n)
#define vqshluq_n_s32(__a, __n) __BADC_NEON_SHU(uint32x4_t, int32x4_t, 4s, __a, __n)
#define vqshlu_n_s64(__a, __n) __BADC_NEON_SHU(uint64x1_t, int64x1_t, d, __a, __n)
#define vqshluq_n_s64(__a, __n) __BADC_NEON_SHU(uint64x2_t, int64x2_t, 2d, __a, __n)

/* vshll_n: lanes lengthened and shifted left by an immediate in [0, bits];
 * a shift by the lane width is `shll`, the others `sshll` / `ushll`, and
 * the _high forms read the upper half. */
#define __BADC_NEON_SHLL(R, T, sstem, lstem, A, __a, __n) __extension__({  \
    T __sa = (__a);                                                       \
    _Static_assert((__n) >= 0 && (__n) <= 8 * (int)sizeof(__sa[0]), "shift count out of range"); \
    (__n) == 8 * (int)sizeof(__sa[0])                                     \
        ? (R)__BADC_NEON_B(lstem, A)(__sa, 8 * (int)sizeof(__sa[0]))      \
        : (R)__BADC_NEON_B(sstem, A)(__sa, (__n) % (8 * (int)sizeof(__sa[0]))); \
})
#define vshll_n_s8(__a, __n) \
    __BADC_NEON_SHLL(int16x8_t, int8x8_t, __builtin_neon_sshll, __builtin_neon_shll, 8b, __a, __n)
#define vshll_n_u8(__a, __n) \
    __BADC_NEON_SHLL(uint16x8_t, uint8x8_t, __builtin_neon_ushll, __builtin_neon_shll, 8b, __a, __n)
#define vshll_n_s16(__a, __n) \
    __BADC_NEON_SHLL(int32x4_t, int16x4_t, __builtin_neon_sshll, __builtin_neon_shll, 4h, __a, __n)
#define vshll_n_u16(__a, __n) \
    __BADC_NEON_SHLL(uint32x4_t, uint16x4_t, __builtin_neon_ushll, __builtin_neon_shll, 4h, __a, __n)
#define vshll_n_s32(__a, __n) \
    __BADC_NEON_SHLL(int64x2_t, int32x2_t, __builtin_neon_sshll, __builtin_neon_shll, 2s, __a, __n)
#define vshll_n_u32(__a, __n) \
    __BADC_NEON_SHLL(uint64x2_t, uint32x2_t, __builtin_neon_ushll, __builtin_neon_shll, 2s, __a, __n)
#define vshll_high_n_s8(__a, __n) \
    __BADC_NEON_SHLL(int16x8_t, int8x16_t, __builtin_neon_sshll2, __builtin_neon_shll2, 16b, __a, __n)
#define vshll_high_n_u8(__a, __n) \
    __BADC_NEON_SHLL(uint16x8_t, uint8x16_t, __builtin_neon_ushll2, __builtin_neon_shll2, 16b, __a, __n)
#define vshll_high_n_s16(__a, __n) \
    __BADC_NEON_SHLL(int32x4_t, int16x8_t, __builtin_neon_sshll2, __builtin_neon_shll2, 8h, __a, __n)
#define vshll_high_n_u16(__a, __n) \
    __BADC_NEON_SHLL(uint32x4_t, uint16x8_t, __builtin_neon_ushll2, __builtin_neon_shll2, 8h, __a, __n)
#define vshll_high_n_s32(__a, __n) \
    __BADC_NEON_SHLL(int64x2_t, int32x4_t, __builtin_neon_sshll2, __builtin_neon_shll2, 4s, __a, __n)
#define vshll_high_n_u32(__a, __n) \
    __BADC_NEON_SHLL(uint64x2_t, uint32x4_t, __builtin_neon_ushll2, __builtin_neon_shll2, 4s, __a, __n)
