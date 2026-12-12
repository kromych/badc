// libgcc's and compiler-rt's half-precision conversions, which gcc and clang
// call for `_Float16` on x86-64, offered on demand like divti3.c. A
// `_Float16` is passed and returned in the low 16 bits of a `float`'s
// register; the helpers carry the binary16 bits there. A NaN is quieted.

#if defined(__x86_64__)

typedef unsigned short __bcrt_u16;
typedef unsigned int __bcrt_u32;
typedef unsigned long long __bcrt_u64;

static __bcrt_u16 __bcrt_half_bits(float a) {
    union { float f; __bcrt_u32 u; } v = {a};
    return (__bcrt_u16)v.u;
}

static float __bcrt_half_value(__bcrt_u16 h) {
    union { __bcrt_u32 u; float f; } v = {h};
    return v.f;
}

static float __bcrt_from_half(__bcrt_u16 h) {
    union { __bcrt_u32 u; float f; } v;
    __bcrt_u32 sign = (__bcrt_u32)(h & 0x8000) << 16, exp = h >> 10 & 0x1f, man = h & 0x3ff;
    if (exp == 0x1f)
        v.u = sign | 0x7f800000 | (man ? 0x400000 | man << 13 : 0);
    else if (exp)
        v.u = sign | (exp + 112) << 23 | man << 13;
    else {
        v.f = (float)man / 16777216.0f;
        v.u |= sign;
    }
    return v.f;
}

static __bcrt_u16 __bcrt_to_half(double d) {
    union { double f; __bcrt_u64 u; } v = {d};
    __bcrt_u16 sign = (__bcrt_u16)(v.u >> 48 & 0x8000);
    __bcrt_u64 a = v.u & 0x7fffffffffffffffULL;
    int e = (int)(a >> 52) - 1023;
    if (e == 1024)
        return sign | 0x7c00 | (a << 12 ? 0x200 | (__bcrt_u16)(a >> 42 & 0x3ff) : 0);
    if (e > 15)
        return sign | 0x7c00;
    int lsb = e < -14 ? -24 : e - 10, shift = 52 + lsb - e;
    if (shift > 53)
        return sign;
    __bcrt_u64 m = (a & 0xfffffffffffffULL) | 1ULL << 52;
    __bcrt_u64 q = m >> shift, rem = m & ((1ULL << shift) - 1), half = 1ULL << (shift - 1);
    if (rem > half || (rem == half && (q & 1)))
        q++;
    return sign | (__bcrt_u16)(e < -14 ? q : ((__bcrt_u64)(e + 14) << 10) + q);
}

float __extendhfsf2(float a) { return __bcrt_from_half(__bcrt_half_bits(a)); }
double __extendhfdf2(float a) { return __bcrt_from_half(__bcrt_half_bits(a)); }
float __truncsfhf2(float a) { return __bcrt_half_value(__bcrt_to_half(a)); }
float __truncdfhf2(double a) { return __bcrt_half_value(__bcrt_to_half(a)); }

#endif // __x86_64__
