/* AES single rounds (FEAT_AES): AddRoundKey + SubBytes + ShiftRows (aese /
 * aesd) and the [inverse] MixColumns (aesmc / aesimc). */
__BADC_INTRIN uint8x16_t vaeseq_u8(uint8x16_t __d, uint8x16_t __k) {
    return (uint8x16_t)__builtin_neon_aese_16b(__d, __k);
}
__BADC_INTRIN uint8x16_t vaesdq_u8(uint8x16_t __d, uint8x16_t __k) {
    return (uint8x16_t)__builtin_neon_aesd_16b(__d, __k);
}
__BADC_INTRIN uint8x16_t vaesmcq_u8(uint8x16_t __d) {
    return (uint8x16_t)__builtin_neon_aesmc_16b(__d);
}
__BADC_INTRIN uint8x16_t vaesimcq_u8(uint8x16_t __d) {
    return (uint8x16_t)__builtin_neon_aesimc_16b(__d);
}

/* Carry-less (polynomial) products, each lane twice as wide: 8x8->16 on
 * the bytes, and 64x64->128 (FEAT_PMULL); the _high forms take the upper
 * half of each source. */
__BADC_INTRIN poly16x8_t vmull_p8(poly8x8_t __a, poly8x8_t __b) {
    return (poly16x8_t)__builtin_neon_pmull_8b(__a, __b);
}
__BADC_INTRIN poly16x8_t vmull_high_p8(poly8x16_t __a, poly8x16_t __b) {
    return (poly16x8_t)__builtin_neon_pmull2_16b(__a, __b);
}
__BADC_INTRIN poly128_t vmull_p64(poly64_t __a, poly64_t __b) {
    return (poly128_t)__builtin_neon_pmull_1d((poly64x1_t){__a}, (poly64x1_t){__b});
}
__BADC_INTRIN poly128_t vmull_high_p64(poly64x2_t __a, poly64x2_t __b) {
    return (poly128_t)__builtin_neon_pmull2_2d(__a, __b);
}

/* SHA-1 and SHA-256 (FEAT_SHA1, FEAT_SHA256): the hash updates take the
 * running state as a q register, SHA-1's e as an s register; the schedule
 * updates accumulate into their first operand. */
#define __BADC_NEON_SHA1H(name, insn)                                       \
    __BADC_INTRIN uint32x4_t name(uint32x4_t __abcd, uint32_t __e, uint32x4_t __wk) { \
        return (uint32x4_t)__builtin_neon_##insn##_4s(__abcd, (uint32x4_t){__e}, __wk); \
    }
__BADC_NEON_SHA1H(vsha1cq_u32, sha1c)
__BADC_NEON_SHA1H(vsha1pq_u32, sha1p)
__BADC_NEON_SHA1H(vsha1mq_u32, sha1m)
/* sha1h is the rotation of e left by 30, which a general register does. */
__BADC_INTRIN uint32_t vsha1h_u32(uint32_t __e) { return __e << 30 | __e >> 2; }
__BADC_INTRIN uint32x4_t vsha1su0q_u32(uint32x4_t __a, uint32x4_t __b, uint32x4_t __c) {
    return (uint32x4_t)__builtin_neon_sha1su0_4s(__a, __b, __c);
}
__BADC_INTRIN uint32x4_t vsha1su1q_u32(uint32x4_t __a, uint32x4_t __b) {
    return (uint32x4_t)__builtin_neon_sha1su1_4s(__a, __b);
}
__BADC_INTRIN uint32x4_t vsha256hq_u32(uint32x4_t __abcd, uint32x4_t __efgh, uint32x4_t __wk) {
    return (uint32x4_t)__builtin_neon_sha256h_4s(__abcd, __efgh, __wk);
}
__BADC_INTRIN uint32x4_t vsha256h2q_u32(uint32x4_t __efgh, uint32x4_t __abcd, uint32x4_t __wk) {
    return (uint32x4_t)__builtin_neon_sha256h2_4s(__efgh, __abcd, __wk);
}
__BADC_INTRIN uint32x4_t vsha256su0q_u32(uint32x4_t __a, uint32x4_t __b) {
    return (uint32x4_t)__builtin_neon_sha256su0_4s(__a, __b);
}
__BADC_INTRIN uint32x4_t vsha256su1q_u32(uint32x4_t __a, uint32x4_t __b, uint32x4_t __c) {
    return (uint32x4_t)__builtin_neon_sha256su1_4s(__a, __b, __c);
}

/* SHA-512 and SHA3 (FEAT_SHA512, FEAT_SHA3): the hash and schedule
 * updates, the three-way xor `eor3`, `bcax` (a ^ (b & ~c)), `rax1`
 * (a ^ rol(b, 1)) and `xar` (ror(a ^ b, imm)). */
__BADC_INTRIN uint64x2_t vsha512hq_u64(uint64x2_t __a, uint64x2_t __b, uint64x2_t __c) {
    return (uint64x2_t)__builtin_neon_sha512h_2d(__a, __b, __c);
}
__BADC_INTRIN uint64x2_t vsha512h2q_u64(uint64x2_t __a, uint64x2_t __b, uint64x2_t __c) {
    return (uint64x2_t)__builtin_neon_sha512h2_2d(__a, __b, __c);
}
__BADC_INTRIN uint64x2_t vsha512su0q_u64(uint64x2_t __a, uint64x2_t __b) {
    return (uint64x2_t)__builtin_neon_sha512su0_2d(__a, __b);
}
__BADC_INTRIN uint64x2_t vsha512su1q_u64(uint64x2_t __a, uint64x2_t __b, uint64x2_t __c) {
    return (uint64x2_t)__builtin_neon_sha512su1_2d(__a, __b, __c);
}
#define __BADC_NEON_XOR3(name, T, insn)                                     \
    __BADC_INTRIN T name(T __a, T __b, T __c) {                             \
        return (T)__builtin_neon_##insn##_16b(__a, __b, __c);               \
    }
__BADC_NEON_XOR3(veor3q_u8, uint8x16_t, eor3)
__BADC_NEON_XOR3(vbcaxq_u8, uint8x16_t, bcax)
__BADC_NEON_XOR3(veor3q_u16, uint16x8_t, eor3)
__BADC_NEON_XOR3(vbcaxq_u16, uint16x8_t, bcax)
__BADC_NEON_XOR3(veor3q_u32, uint32x4_t, eor3)
__BADC_NEON_XOR3(vbcaxq_u32, uint32x4_t, bcax)
__BADC_NEON_XOR3(veor3q_u64, uint64x2_t, eor3)
__BADC_NEON_XOR3(vbcaxq_u64, uint64x2_t, bcax)
__BADC_NEON_XOR3(veor3q_s8, int8x16_t, eor3)
__BADC_NEON_XOR3(vbcaxq_s8, int8x16_t, bcax)
__BADC_NEON_XOR3(veor3q_s16, int16x8_t, eor3)
__BADC_NEON_XOR3(vbcaxq_s16, int16x8_t, bcax)
__BADC_NEON_XOR3(veor3q_s32, int32x4_t, eor3)
__BADC_NEON_XOR3(vbcaxq_s32, int32x4_t, bcax)
__BADC_NEON_XOR3(veor3q_s64, int64x2_t, eor3)
__BADC_NEON_XOR3(vbcaxq_s64, int64x2_t, bcax)
__BADC_INTRIN uint64x2_t vrax1q_u64(uint64x2_t __a, uint64x2_t __b) {
    return (uint64x2_t)__builtin_neon_rax1_2d(__a, __b);
}
#define vxarq_u64(__a, __b, __n) __extension__({                            \
    uint64x2_t __xa = (__a), __xb = (__b);                                  \
    _Static_assert((__n) >= 0 && (__n) < 64, "rotate count out of range"); \
    (uint64x2_t)__builtin_neon_xar_2d(__xa, __xb, __n);                     \
})

/* SM3 and SM4 (FEAT_SM3, FEAT_SM4). */
__BADC_INTRIN uint32x4_t vsm3ss1q_u32(uint32x4_t __a, uint32x4_t __b, uint32x4_t __c) {
    uint32x4_t __r;
    __asm__("sm3ss1 %0.4s, %1.4s, %2.4s, %3.4s"
            : "=w"(__r) : "w"(__a), "w"(__b), "w"(__c));
    return __r;
}
#define __BADC_NEON_SM3TT(insn, __a, __b, __c, __n) __extension__({         \
    uint32x4_t __ta = (__a), __tb = (__b), __tc = (__c);                    \
    __BADC_NEON_LANE(__n, 4);                                               \
    __asm__(insn " %0.4s, %1.4s, %2.s[%3]"                                  \
            : "+w"(__ta) : "w"(__tb), "w"(__tc), "i"(__n));                 \
    __ta;                                                                   \
})
#define vsm3tt1aq_u32(__a, __b, __c, __n) __BADC_NEON_SM3TT("sm3tt1a", __a, __b, __c, __n)
#define vsm3tt1bq_u32(__a, __b, __c, __n) __BADC_NEON_SM3TT("sm3tt1b", __a, __b, __c, __n)
#define vsm3tt2aq_u32(__a, __b, __c, __n) __BADC_NEON_SM3TT("sm3tt2a", __a, __b, __c, __n)
#define vsm3tt2bq_u32(__a, __b, __c, __n) __BADC_NEON_SM3TT("sm3tt2b", __a, __b, __c, __n)
__BADC_NEON_FN3(vsm3partw1q_u32, uint32x4_t, uint32x4_t, uint32x4_t,
                __BADC_NEON_I3("sm3partw1", 4s, 4s, 4s))
__BADC_NEON_FN3(vsm3partw2q_u32, uint32x4_t, uint32x4_t, uint32x4_t,
                __BADC_NEON_I3("sm3partw2", 4s, 4s, 4s))
__BADC_INTRIN uint32x4_t vsm4eq_u32(uint32x4_t __a, uint32x4_t __b) {
    __asm__("sm4e %0.4s, %1.4s" : "+w"(__a) : "w"(__b));
    return __a;
}
__BADC_NEON_FN2(vsm4ekeyq_u32, uint32x4_t, uint32x4_t, uint32x4_t,
                __BADC_NEON_I3("sm4ekey", 4s, 4s, 4s))
