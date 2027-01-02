// The binary128 (TF) and x87 extended (XF) routines of libgcc and
// compiler-rt, offered on demand like divti3.c. A binary128 value crosses a
// call as a 16-byte vector, where the psABI passes `_Float128`, and on
// Windows x64 as a structure, by address both ways as with gcc. As libgcc's
// soft-fp, each operation rounds in the dynamic direction and raises the
// IEEE flags, in the FPCR and FPSR, the MXCSR, or under the interpreter
// (`__BADC_INTERP__`) through <fenv.h>. Nothing is offered without FP
// registers (-mgeneral-regs-only, -mno-sse).

#if defined(__SIZEOF_INT128__) && (defined __SSE2__ || defined __ARM_FP || defined __wasm__)

typedef unsigned long long __bq_u64;
typedef long long __bq_s64;
typedef unsigned __int128 __bq_u128;
typedef __int128 __bq_s128;
#if defined(__wasm__)
typedef long double __bq_tf;
#elif defined(_WIN32) && defined(__x86_64__)
typedef struct {
    __bq_u64 w[2];
} __bq_tf;
#else
typedef __bq_u64 __bq_tf __attribute__((vector_size(16)));
#define __BQ_VECTOR 1
#endif

// A format: precision with the leading bit, exponent bias and width.
struct __bq_fmt {
    int prec, bias, ew;
};

static const struct __bq_fmt __bq_q = {113, 16383, 15};
static const struct __bq_fmt __bq_d = {53, 1023, 11};
static const struct __bq_fmt __bq_s = {24, 127, 8};
static const struct __bq_fmt __bq_h = {11, 15, 5};
// The x87 extended format with its integer bit implicit (`__bx_in`).
static const struct __bq_fmt __bq_x = {64, 16383, 15};

// The sign bit's position in an image of `f`.
static int __bq_sp(struct __bq_fmt f) { return f.prec - 1 + f.ew; }

// The rounding directions, and the flags in the FPSR's order.
enum { __BQ_RN, __BQ_RU, __BQ_RD, __BQ_RZ };
enum { __BQ_FV = 1, __BQ_FZ = 2, __BQ_FO = 4, __BQ_FU = 8, __BQ_FX = 16 };

#if defined(__wasm__)
static int __bq_mode(void) { return __BQ_RN; }
static void __bq_raise(int flags) { (void)flags; }
#elif defined(__BADC_INTERP__)
#include <fenv.h>
static int __bq_mode(void) {
    int r = fegetround();
    return r == FE_UPWARD ? __BQ_RU : r == FE_DOWNWARD ? __BQ_RD : r == FE_TOWARDZERO ? __BQ_RZ : __BQ_RN;
}
static void __bq_raise(int flags) {
    int e = (flags & __BQ_FV ? FE_INVALID : 0) | (flags & __BQ_FZ ? FE_DIVBYZERO : 0) |
            (flags & __BQ_FO ? FE_OVERFLOW : 0) | (flags & __BQ_FU ? FE_UNDERFLOW : 0) |
            (flags & __BQ_FX ? FE_INEXACT : 0);
    feraiseexcept(e);
}
#elif defined(__aarch64__)
static int __bq_mode(void) {
    __bq_u64 fpcr;
    __asm__ volatile("mrs %0, fpcr" : "=r"(fpcr));
    return (int)(fpcr >> 22) & 3;
}
static void __bq_raise(int flags) {
    __bq_u64 fpsr;
    __asm__ volatile("mrs %0, fpsr" : "=r"(fpsr));
    fpsr |= (__bq_u64)flags;
    __asm__ volatile("msr fpsr, %0" : : "r"(fpsr));
}
#else
// The MXCSR orders down before up, and its denormal flag follows invalid.
static int __bq_mode(void) {
    unsigned int csr;
    __asm__ volatile("stmxcsr %0" : "=m"(csr));
    int rc = (int)(csr >> 13) & 3;
    return rc == 1 ? __BQ_RD : rc == 2 ? __BQ_RU : rc;
}
static void __bq_raise(int flags) {
    unsigned int csr;
    __asm__ volatile("stmxcsr %0" : "=m"(csr));
    csr |= (unsigned int)((flags & __BQ_FV) | (flags & ~__BQ_FV) << 1);
    __asm__ volatile("ldmxcsr %0" : : "m"(csr));
}
#endif

// As libgcc's soft-fp: x86-64 detects tininess after rounding, its default
// NaN is negative with the quiet bit alone, and of two NaNs the larger
// fraction propagates. AArch64 detects it before rounding, its default NaN
// is positive with every fraction bit set, and a signaling second NaN
// propagates over a quiet first one.
#if defined(__x86_64__)
#define __BQ_X86 1
#else
#define __BQ_X86 0
#endif

// Whether `q` rounds away from zero in `mode`; `half` and `rest` dropped.
static int __bq_away(int mode, int sign, __bq_u128 q, int half, int rest) {
    switch (mode) {
    case __BQ_RN:
        return half && (rest || (q & 1));
    case __BQ_RU:
        return !sign && (half | rest);
    case __BQ_RD:
        return sign && (half | rest);
    }
    return 0;
}

// A value: sign, class, and for a finite nonzero one sig * 2^exp.
enum { __BQ_ZERO, __BQ_FINITE, __BQ_INF, __BQ_NAN };
struct __bq_val {
    int sign, cls, exp;
    __bq_u128 sig;
};

#ifndef __BQ_VECTOR
static __bq_u128 __bq_bits(__bq_tf v) {
    union {
        __bq_tf f;
        __bq_u128 u;
    } x;
    x.f = v;
    return x.u;
}

static __bq_tf __bq_vec(__bq_u128 u) {
    union {
        __bq_tf f;
        __bq_u128 u;
    } x;
    x.u = u;
    return x.f;
}
#else
static __bq_u128 __bq_bits(__bq_tf v) { return (__bq_u128)v[1] << 64 | v[0]; }

static __bq_tf __bq_vec(__bq_u128 u) {
    __bq_tf v = {(__bq_u64)u, (__bq_u64)(u >> 64)};
    return v;
}
#endif

static int __bq_bitlen(__bq_u128 x) {
    int n = 0;
    if (x >> 64) {
        n = 64;
        x >>= 64;
    }
    __bq_u64 w = (__bq_u64)x;
    while (w) {
        n++;
        w >>= 1;
    }
    return n;
}

static struct __bq_val __bq_unpack(__bq_u128 img, struct __bq_fmt f) {
    int fw = f.prec - 1, emax = (1 << f.ew) - 1;
    struct __bq_val r;
    int e = (int)(img >> fw) & emax;
    __bq_u128 frac = img & (((__bq_u128)1 << fw) - 1);
    r.sign = (int)(img >> (fw + f.ew)) & 1;
    r.sig = frac;
    r.exp = 0;
    if (e == emax)
        r.cls = frac ? __BQ_NAN : __BQ_INF;
    else if (e == 0 && frac == 0)
        r.cls = __BQ_ZERO;
    else {
        r.cls = __BQ_FINITE;
        if (e)
            r.sig |= (__bq_u128)1 << fw;
        r.exp = (e ? e : 1) - f.bias - fw;
    }
    return r;
}

static __bq_u128 __bq_inf(int sign, struct __bq_fmt f) {
    int fw = f.prec - 1;
    return (__bq_u128)sign << (fw + f.ew) | (__bq_u128)((1 << f.ew) - 1) << fw;
}

// An overflow: infinity, or the largest finite value rounding toward zero.
static __bq_u128 __bq_overflow(int sign, int mode, struct __bq_fmt f) {
    __bq_raise(__BQ_FO | __BQ_FX);
    if (mode == __BQ_RN || mode == (sign ? __BQ_RD : __BQ_RU))
        return __bq_inf(sign, f);
    return __bq_inf(sign, f) - 1;
}

// Whether the NaN `v` of format `f` is signaling: its quiet bit is clear.
static int __bq_signaling(struct __bq_val v, struct __bq_fmt f) { return !((v.sig >> (f.prec - 2)) & 1); }

// `v` quieted in format `f`, its sign and leading payload bits kept.
static __bq_u128 __bq_nan(struct __bq_val v, struct __bq_fmt from, struct __bq_fmt f) {
    if (__bq_signaling(v, from))
        __bq_raise(__BQ_FV);
    int shift = from.prec - f.prec;
    __bq_u128 payload = shift >= 0 ? v.sig >> shift : v.sig << -shift;
    return __bq_inf(v.sign, f) | (__bq_u128)1 << (f.prec - 2) | payload;
}

// The NaN result of `a op b`, one of them a NaN, quieted; either one
// signaling raises invalid. Of two with equal fractions x86-64 takes `a`
// for a sum or a product, `b` otherwise (`b_on_tie`). Elsewhere XF takes
// `a`, as compiler-rt does.
static __bq_u128 __bq_nan2(struct __bq_val a, struct __bq_val b, int b_on_tie, struct __bq_fmt f) {
    if (a.cls != __BQ_NAN || b.cls != __BQ_NAN)
        return __bq_nan(a.cls == __BQ_NAN ? a : b, f, f);
    int sa = __bq_signaling(a, f), sb = __bq_signaling(b, f);
    if (sa || sb)
        __bq_raise(__BQ_FV);
    int take_b = __BQ_X86 ? b.sig > a.sig || (b.sig == a.sig && b_on_tie) : f.prec != __bq_x.prec && !sa && sb;
    struct __bq_val n = take_b ? b : a;
    return __bq_inf(n.sign, f) | (__bq_u128)1 << (f.prec - 2) | n.sig;
}

// The result of an invalid operation: the 387's on x86, compiler-rt's for
// XF and libgcc's for TF elsewhere.
static __bq_u128 __bq_default_nan(struct __bq_fmt f) {
    __bq_raise(__BQ_FV);
    if (__BQ_X86 || f.prec == __bq_x.prec)
        return __bq_inf(__BQ_X86, f) | (__bq_u128)1 << (f.prec - 2);
    return __bq_inf(0, f) | (((__bq_u128)1 << (f.prec - 1)) - 1);
}

// sig * 2^exp, with `sticky` for nonzero bits below sig, rounded to `f`.
static __bq_u128 __bq_round(int sign, int exp, __bq_u128 sig, int sticky, struct __bq_fmt f) {
    int fw = f.prec - 1, emax = (1 << f.ew) - 1;
    if (sig == 0)
        return (__bq_u128)sign << (fw + f.ew);
    int n = __bq_bitlen(sig), keep = f.prec + 2;
    if (n > keep) {
        int sh = n - keep;
        sticky |= (sig & (((__bq_u128)1 << sh) - 1)) != 0;
        sig >>= sh;
        exp += sh;
    } else {
        sig <<= keep - n;
        exp -= keep - n;
    }
    // The leading bit's biased exponent.
    int biased = exp + f.prec + 1 + f.bias, mode = __bq_mode();
    if (biased >= emax)
        return __bq_overflow(sign, mode, f);
    // Tiny before rounding, or after it at an unbounded exponent.
    int tiny = biased < 1;
    if (__BQ_X86 && biased == 0 && __bq_away(mode, sign, sig >> 2, (int)(sig >> 1) & 1, (int)(sig & 1) | sticky))
        tiny = ((sig >> 2) + 1) >> f.prec == 0;
    if (biased < 1) {
        int sh = 1 - biased;
        if (sh > keep) {
            sticky |= sig != 0;
            sig = 0;
        } else {
            sticky |= (sig & (((__bq_u128)1 << sh) - 1)) != 0;
            sig >>= sh;
        }
        biased = 0;
    }
    __bq_u128 q = sig >> 2;
    int half = (int)(sig >> 1) & 1, rest = (int)(sig & 1) | sticky;
    if (__bq_away(mode, sign, q, half, rest))
        q++;
    if (half | rest)
        __bq_raise(tiny ? __BQ_FU | __BQ_FX : __BQ_FX);
    if (biased == 0 && q >> fw)
        biased = 1;
    if (q >> f.prec) {
        q >>= 1;
        biased++;
    }
    if (biased >= emax)
        return __bq_overflow(sign, mode, f);
    return (__bq_u128)sign << (fw + f.ew) | (__bq_u128)biased << fw | (q & (((__bq_u128)1 << fw) - 1));
}

// `v` converted to `f`, rounded once.
static __bq_u128 __bq_convert(struct __bq_val v, struct __bq_fmt from, struct __bq_fmt f) {
    switch (v.cls) {
    case __BQ_ZERO:
        return (__bq_u128)v.sign << (f.prec - 1 + f.ew);
    case __BQ_INF:
        return __bq_inf(v.sign, f);
    case __BQ_NAN:
        return __bq_nan(v, from, f);
    }
    return __bq_round(v.sign, v.exp, v.sig, 0, f);
}

static struct __bq_val __bq_normalize(struct __bq_val v, int prec) {
    int n = __bq_bitlen(v.sig);
    v.sig <<= prec - n;
    v.exp -= prec - n;
    return v;
}

static __bq_u128 __bq_add(__bq_u128 x, __bq_u128 y, int negate_y, struct __bq_fmt f) {
    struct __bq_val a = __bq_unpack(x, f), b = __bq_unpack(y, f);
    // A NaN keeps its sign (IEEE 754 6.3).
    b.sign ^= negate_y && b.cls != __BQ_NAN;
    if (a.cls == __BQ_NAN || b.cls == __BQ_NAN)
        return __bq_nan2(a, b, negate_y, f);
    if (a.cls == __BQ_INF)
        return b.cls == __BQ_INF && a.sign != b.sign ? __bq_default_nan(f) : __bq_inf(a.sign, f);
    if (b.cls == __BQ_INF)
        return __bq_inf(b.sign, f);
    // An exact zero sum is +0 but in the downward direction (IEEE 754 6.3).
    int down = __bq_mode() == __BQ_RD;
    if (a.cls == __BQ_ZERO && b.cls == __BQ_ZERO)
        return (__bq_u128)(down ? a.sign | b.sign : a.sign & b.sign) << __bq_sp(f);
    if (a.cls == __BQ_ZERO)
        return __bq_round(b.sign, b.exp, b.sig, 0, f);
    if (b.cls == __BQ_ZERO)
        return __bq_round(a.sign, a.exp, a.sig, 0, f);
    a = __bq_normalize(a, f.prec);
    b = __bq_normalize(b, f.prec);
    if (a.exp < b.exp || (a.exp == b.exp && a.sig < b.sig)) {
        struct __bq_val t = a;
        a = b;
        b = t;
    }
    // Three guard bits; the bits shifted past them are sticky in bit 0.
    __bq_u128 sa = a.sig << 3, sb = b.sig << 3;
    int d = a.exp - b.exp;
    if (d > f.prec + 3)
        sb = 1;
    else if (d) {
        int sticky = (sb & (((__bq_u128)1 << d) - 1)) != 0;
        sb = sb >> d | (__bq_u128)sticky;
    }
    __bq_u128 s = a.sign == b.sign ? sa + sb : sa - sb;
    if (s == 0)
        return (__bq_u128)down << __bq_sp(f);
    return __bq_round(a.sign, a.exp - 3, s, 0, f);
}

static __bq_u128 __bq_mul(__bq_u128 x, __bq_u128 y, struct __bq_fmt f) {
    struct __bq_val a = __bq_unpack(x, f), b = __bq_unpack(y, f);
    int sign = a.sign ^ b.sign;
    if (a.cls == __BQ_NAN || b.cls == __BQ_NAN)
        return __bq_nan2(a, b, 0, f);
    if (a.cls == __BQ_INF || b.cls == __BQ_INF)
        return a.cls == __BQ_ZERO || b.cls == __BQ_ZERO ? __bq_default_nan(f) : __bq_inf(sign, f);
    if (a.cls == __BQ_ZERO || b.cls == __BQ_ZERO)
        return (__bq_u128)sign << __bq_sp(f);
    a = __bq_normalize(a, f.prec);
    b = __bq_normalize(b, f.prec);
    // The 226-bit product as hi:lo.
    __bq_u64 a0 = (__bq_u64)a.sig, a1 = (__bq_u64)(a.sig >> 64);
    __bq_u64 b0 = (__bq_u64)b.sig, b1 = (__bq_u64)(b.sig >> 64);
    __bq_u128 p00 = (__bq_u128)a0 * b0, p01 = (__bq_u128)a0 * b1;
    __bq_u128 p10 = (__bq_u128)a1 * b0, p11 = (__bq_u128)a1 * b1;
    __bq_u128 mid = (p00 >> 64) + (__bq_u64)p01 + (__bq_u64)p10;
    __bq_u128 lo = (__bq_u64)p00 | mid << 64;
    __bq_u128 hi = p11 + (p01 >> 64) + (p10 >> 64) + (mid >> 64);
    // Keep the top 128 bits, the rest sticky.
    int n = hi ? 128 + __bq_bitlen(hi) : __bq_bitlen(lo);
    int sh = n > 128 ? n - 128 : 0;
    __bq_u128 top = sh ? hi << (128 - sh) | lo >> sh : lo;
    int sticky = sh && (lo & (((__bq_u128)1 << sh) - 1)) != 0;
    return __bq_round(sign, a.exp + b.exp + sh, top, sticky, f);
}

static __bq_u128 __bq_div(__bq_u128 x, __bq_u128 y, struct __bq_fmt f) {
    struct __bq_val a = __bq_unpack(x, f), b = __bq_unpack(y, f);
    int sign = a.sign ^ b.sign;
    if (a.cls == __BQ_NAN || b.cls == __BQ_NAN)
        return __bq_nan2(a, b, 1, f);
    if (a.cls == __BQ_INF)
        return b.cls == __BQ_INF ? __bq_default_nan(f) : __bq_inf(sign, f);
    if (b.cls == __BQ_INF)
        return (__bq_u128)sign << __bq_sp(f);
    if (b.cls == __BQ_ZERO) {
        if (a.cls == __BQ_ZERO)
            return __bq_default_nan(f);
        __bq_raise(__BQ_FZ);
        return __bq_inf(sign, f);
    }
    if (a.cls == __BQ_ZERO)
        return (__bq_u128)sign << __bq_sp(f);
    a = __bq_normalize(a, f.prec);
    b = __bq_normalize(b, f.prec);
    int exp = a.exp - b.exp;
    __bq_u128 r = a.sig, q = 0;
    if (r < b.sig) {
        r <<= 1;
        exp--;
    }
    int n = f.prec + 2;
    for (int i = 0; i < n; i++) {
        q <<= 1;
        if (r >= b.sig) {
            r -= b.sig;
            q |= 1;
        }
        r <<= 1;
    }
    return __bq_round(sign, exp - (n - 1), q, r != 0, f);
}

// -1, 0 or 1 for an ordered pair, 2 when either is a NaN.
static int __bq_cmp(__bq_u128 x, __bq_u128 y, struct __bq_fmt f) {
    if (__bq_unpack(x, f).cls == __BQ_NAN || __bq_unpack(y, f).cls == __BQ_NAN)
        return 2;
    int sp = __bq_sp(f);
    __bq_u128 mask = ~((__bq_u128)1 << sp);
    if (((x | y) & mask) == 0)
        return 0;
    __bq_s128 kx = x >> sp ? -(__bq_s128)(x & mask) : (__bq_s128)x;
    __bq_s128 ky = y >> sp ? -(__bq_s128)(y & mask) : (__bq_s128)y;
    return kx < ky ? -1 : kx > ky;
}

// The integer part of `x`; `*over` past `bits` bits or not finite. Out of
// range, a NaN included, saturates by the sign and raises invalid alone.
static __bq_u128 __bq_to_int(__bq_u128 x, int bits, int *neg, int *over, int *inexact, struct __bq_fmt f) {
    struct __bq_val v = __bq_unpack(x, f);
    *neg = v.sign;
    *over = v.cls == __BQ_INF || v.cls == __BQ_NAN;
    *inexact = 0;
    if (v.cls != __BQ_FINITE)
        return 0;
    if (v.exp >= 0) {
        *over = __bq_bitlen(v.sig) + v.exp > bits;
        return *over ? 0 : v.sig << v.exp;
    }
    __bq_u128 m = v.exp <= -f.prec ? 0 : v.sig >> -v.exp;
    *over = __bq_bitlen(m) > bits;
    *inexact = v.exp <= -f.prec || (v.sig & (((__bq_u128)1 << -v.exp) - 1)) != 0;
    return m;
}

static __bq_s128 __bq_to_signed(__bq_u128 x, int bits, struct __bq_fmt f) {
    int neg, over, inexact;
    __bq_u128 m = __bq_to_int(x, bits, &neg, &over, &inexact, f);
    __bq_u128 lim = (__bq_u128)1 << (bits - 1);
    if (over || m > lim || (m == lim && !neg)) {
        __bq_raise(__BQ_FV);
        return neg ? -(__bq_s128)(lim - 1) - 1 : (__bq_s128)(lim - 1);
    }
    if (inexact)
        __bq_raise(__BQ_FX);
    return neg ? -(__bq_s128)m : (__bq_s128)m;
}

static __bq_u128 __bq_to_unsigned(__bq_u128 x, int bits, struct __bq_fmt f) {
    int neg, over, inexact;
    __bq_u128 m = __bq_to_int(x, bits, &neg, &over, &inexact, f);
    if (over || (neg && m)) {
        __bq_raise(__BQ_FV);
        return neg ? 0 : bits == 128 ? ~(__bq_u128)0 : ((__bq_u128)1 << bits) - 1;
    }
    if (inexact)
        __bq_raise(__BQ_FX);
    return neg ? 0 : m;
}

static __bq_u128 __bq_from_int(int sign, __bq_u128 m, struct __bq_fmt f) { return __bq_round(sign, 0, m, 0, f); }

// `x` rounded to an integer: toward zero, down, up, or to nearest with
// ties away from zero.
enum { __BQ_TRUNC, __BQ_FLOOR, __BQ_CEIL, __BQ_ROUND };
static __bq_u128 __bq_integral(__bq_u128 x, int mode, struct __bq_fmt f) {
    struct __bq_val v = __bq_unpack(x, f);
    if (v.cls == __BQ_NAN)
        return __bq_nan(v, f, f);
    if (v.cls != __BQ_FINITE || v.exp >= 0)
        return x;
    int sh = -v.exp;
    __bq_u128 ip = sh > f.prec ? 0 : v.sig >> sh;
    __bq_u128 frac = sh > f.prec ? v.sig : v.sig & (((__bq_u128)1 << sh) - 1);
    int up = 0;
    if (frac) {
        if (mode == __BQ_FLOOR)
            up = v.sign;
        else if (mode == __BQ_CEIL)
            up = !v.sign;
        else if (mode == __BQ_ROUND)
            up = sh <= f.prec && (frac >> (sh - 1)) & 1;
    }
    ip += up;
    if (ip == 0)
        return (__bq_u128)v.sign << __bq_sp(f);
    return __bq_round(v.sign, 0, ip, 0, f);
}

// The square root, digit by digit over the significand scaled to an even
// exponent, with the remainder as sticky.
static __bq_u128 __bq_sqrt(__bq_u128 x, struct __bq_fmt f) {
    struct __bq_val v = __bq_unpack(x, f);
    if (v.cls == __BQ_NAN)
        return __bq_nan(v, f, f);
    if (v.cls == __BQ_ZERO || (v.cls == __BQ_INF && !v.sign))
        return x;
    if (v.sign)
        return __bq_default_nan(f);
    v = __bq_normalize(v, f.prec);
    // sig in [2^(p-1), 2^p): take p + 3 result bits from sig * 2^e2 with
    // the exponent left even, so the root has its leading bit at 2^(p+2).
    int e2 = f.prec + 5 + ((v.exp + f.prec + 5) & 1);
    __bq_u128 root = 0;
    // Consume the radicand sig << e2 two bits at a time from the top.
    int total = f.prec + e2;
    if (total & 1)
        total++;
    __bq_u128 rem = 0;
    for (int i = total - 2; i >= 0; i -= 2) {
        int pos = i - e2;
        __bq_u128 pair = pos >= 0 ? (v.sig >> pos) & 3 : pos == -1 ? (v.sig << 1) & 3 : 0;
        rem = rem << 2 | pair;
        __bq_u128 t = root << 2 | 1;
        root <<= 1;
        if (rem >= t) {
            rem -= t;
            root |= 1;
        }
    }
    return __bq_round(0, (v.exp - e2) / 2, root, rem != 0, f);
}

// fmod: the exact remainder of x / y with the sign of x.
static __bq_u128 __bq_fmod(__bq_u128 x, __bq_u128 y, struct __bq_fmt f) {
    struct __bq_val a = __bq_unpack(x, f), b = __bq_unpack(y, f);
    if (a.cls == __BQ_NAN || b.cls == __BQ_NAN)
        return __bq_nan2(a, b, 0, f);
    if (a.cls == __BQ_INF || b.cls == __BQ_ZERO)
        return __bq_default_nan(f);
    if (a.cls == __BQ_ZERO || b.cls == __BQ_INF)
        return x;
    a = __bq_normalize(a, f.prec);
    b = __bq_normalize(b, f.prec);
    if (a.exp < b.exp || (a.exp == b.exp && a.sig < b.sig))
        return x;
    __bq_u128 r = a.sig >= b.sig ? a.sig - b.sig : a.sig;
    for (int d = a.exp - b.exp; d > 0; d--) {
        r <<= 1;
        if (r >= b.sig)
            r -= b.sig;
    }
    if (r == 0)
        return (__bq_u128)a.sign << __bq_sp(f);
    return __bq_round(a.sign, b.exp, r, 0, f);
}

// A 256-bit magnitude.
struct __bq_wide {
    __bq_u128 hi, lo;
};

static struct __bq_wide __bq_wshr_jam(struct __bq_wide x, int n) {
    if (n == 0)
        return x;
    if (n >= 256) {
        x.lo = (x.hi | x.lo) != 0;
        x.hi = 0;
        return x;
    }
    int sticky;
    if (n >= 128) {
        sticky = x.lo != 0 || (n > 128 && (x.hi & (((__bq_u128)1 << (n - 128)) - 1)) != 0);
        x.lo = (n == 128 ? x.hi : x.hi >> (n - 128)) | (__bq_u128)sticky;
        x.hi = 0;
        return x;
    }
    sticky = (x.lo & (((__bq_u128)1 << n) - 1)) != 0;
    x.lo = (x.lo >> n | x.hi << (128 - n)) | (__bq_u128)sticky;
    x.hi >>= n;
    return x;
}

static struct __bq_wide __bq_wshl(struct __bq_wide x, int n) {
    if (n >= 128) {
        x.hi = x.lo << (n - 128);
        x.lo = 0;
    } else if (n) {
        x.hi = x.hi << n | x.lo >> (128 - n);
        x.lo <<= n;
    }
    return x;
}

static int __bq_wlen(struct __bq_wide x) { return x.hi ? 128 + __bq_bitlen(x.hi) : __bq_bitlen(x.lo); }

// The fused multiply-add x * y + z, rounded once.
static __bq_u128 __bq_fma(__bq_u128 x, __bq_u128 y, __bq_u128 z, struct __bq_fmt f) {
    struct __bq_val a = __bq_unpack(x, f), b = __bq_unpack(y, f), c = __bq_unpack(z, f);
    int ps = a.sign ^ b.sign;
    if (a.cls == __BQ_NAN || b.cls == __BQ_NAN || c.cls == __BQ_NAN) {
        if (c.cls == __BQ_NAN && __bq_signaling(c, f))
            __bq_raise(__BQ_FV);
        return a.cls == __BQ_NAN || b.cls == __BQ_NAN ? __bq_nan2(a, b, 0, f) : __bq_nan(c, f, f);
    }
    if (a.cls == __BQ_INF || b.cls == __BQ_INF) {
        if (a.cls == __BQ_ZERO || b.cls == __BQ_ZERO || (c.cls == __BQ_INF && c.sign != ps))
            return __bq_default_nan(f);
        return __bq_inf(ps, f);
    }
    if (c.cls == __BQ_INF)
        return z;
    if (a.cls == __BQ_ZERO || b.cls == __BQ_ZERO)
        return c.cls == __BQ_ZERO ? (__bq_u128)(__bq_mode() == __BQ_RD ? ps | c.sign : ps & c.sign) << __bq_sp(f) : z;
    a = __bq_normalize(a, f.prec);
    b = __bq_normalize(b, f.prec);
    __bq_u64 a0 = (__bq_u64)a.sig, a1 = (__bq_u64)(a.sig >> 64);
    __bq_u64 b0 = (__bq_u64)b.sig, b1 = (__bq_u64)(b.sig >> 64);
    __bq_u128 p00 = (__bq_u128)a0 * b0, p01 = (__bq_u128)a0 * b1;
    __bq_u128 p10 = (__bq_u128)a1 * b0, p11 = (__bq_u128)a1 * b1;
    __bq_u128 mid = (p00 >> 64) + (__bq_u64)p01 + (__bq_u64)p10;
    struct __bq_wide p = {p11 + (p01 >> 64) + (p10 >> 64) + (mid >> 64), (__bq_u64)p00 | mid << 64};
    int pexp = a.exp + b.exp;
    if (c.cls == __BQ_ZERO) {
        int sh = __bq_wlen(p) - 128;
        struct __bq_wide t = __bq_wshr_jam(p, sh);
        return __bq_round(ps, pexp + sh, t.lo, 0, f);
    }
    c = __bq_normalize(c, f.prec);
    struct __bq_wide q = {0, c.sig};
    // Each operand's leading bit goes to bit 253; the smaller shifts right.
    int pl = __bq_wlen(p), lead_p = pexp + pl - 1, lead_c = c.exp + f.prec - 1;
    p = __bq_wshl(p, 254 - pl);
    q = __bq_wshl(q, 254 - f.prec);
    int sign = ps, e0;
    struct __bq_wide big = p, small = q;
    if (lead_c > lead_p || (lead_c == lead_p && (q.hi > p.hi || (q.hi == p.hi && q.lo > p.lo)))) {
        big = q;
        small = p;
        sign = c.sign;
        e0 = lead_c - 253;
        small = __bq_wshr_jam(small, lead_c - lead_p);
    } else {
        e0 = lead_p - 253;
        small = __bq_wshr_jam(small, lead_p - lead_c);
    }
    struct __bq_wide r;
    if (ps == c.sign) {
        r.lo = big.lo + small.lo;
        r.hi = big.hi + small.hi + (r.lo < big.lo);
    } else {
        r.lo = big.lo - small.lo;
        r.hi = big.hi - small.hi - (big.lo < small.lo);
    }
    if ((r.hi | r.lo) == 0)
        return (__bq_u128)(__bq_mode() == __BQ_RD) << __bq_sp(f);
    int sh = __bq_wlen(r) - 128;
    if (sh > 0)
        r = __bq_wshr_jam(r, sh);
    else
        sh = 0;
    return __bq_round(sign, e0 + sh, r.lo, 0, f);
}

// The binary128 routines.
__bq_tf __addtf3(__bq_tf a, __bq_tf b) { return __bq_vec(__bq_add(__bq_bits(a), __bq_bits(b), 0, __bq_q)); }
__bq_tf __subtf3(__bq_tf a, __bq_tf b) { return __bq_vec(__bq_add(__bq_bits(a), __bq_bits(b), 1, __bq_q)); }
__bq_tf __multf3(__bq_tf a, __bq_tf b) { return __bq_vec(__bq_mul(__bq_bits(a), __bq_bits(b), __bq_q)); }
__bq_tf __divtf3(__bq_tf a, __bq_tf b) { return __bq_vec(__bq_div(__bq_bits(a), __bq_bits(b), __bq_q)); }
__bq_tf __negtf2(__bq_tf a) { return __bq_vec(__bq_bits(a) ^ (__bq_u128)1 << 127); }

// libgcc's comparisons: an unordered pair fails the routine's relation.
// A relation signals on any NaN, equality on a signaling one.
static int __bq_cmp_or(__bq_u128 a, __bq_u128 b, int unordered, int signals, struct __bq_fmt f) {
    struct __bq_val x = __bq_unpack(a, f), y = __bq_unpack(b, f);
    int c = __bq_cmp(a, b, f);
    if (c == 2 && (signals || (x.cls == __BQ_NAN && __bq_signaling(x, f)) ||
                   (y.cls == __BQ_NAN && __bq_signaling(y, f))))
        __bq_raise(__BQ_FV);
    return c == 2 ? unordered : c;
}
#define __BQ_CMP(name, t, in, unordered, signals, f) \
    int name(t a, t b) { return __bq_cmp_or(in(a), in(b), unordered, signals, f); }
__BQ_CMP(__cmptf2, __bq_tf, __bq_bits, 1, 0, __bq_q)
__BQ_CMP(__eqtf2, __bq_tf, __bq_bits, 1, 0, __bq_q)
__BQ_CMP(__netf2, __bq_tf, __bq_bits, 1, 0, __bq_q)
__BQ_CMP(__lttf2, __bq_tf, __bq_bits, 1, 1, __bq_q)
__BQ_CMP(__letf2, __bq_tf, __bq_bits, 1, 1, __bq_q)
__BQ_CMP(__gttf2, __bq_tf, __bq_bits, -1, 1, __bq_q)
__BQ_CMP(__getf2, __bq_tf, __bq_bits, -1, 1, __bq_q)
int __unordtf2(__bq_tf a, __bq_tf b) { return __bq_cmp_or(__bq_bits(a), __bq_bits(b), 2, 0, __bq_q) == 2; }

static __bq_u128 __bq_recode(__bq_u128 img, struct __bq_fmt from, struct __bq_fmt to) {
    return __bq_convert(__bq_unpack(img, from), from, to);
}

// A `_Float16` crosses a call in the low 16 bits of a `float`'s register.
union __bq_f32 {
    float f;
    unsigned int u;
};
union __bq_f64 {
    double f;
    __bq_u64 u;
};
static __bq_u128 __bq_of_f32(float a, struct __bq_fmt f) {
    union __bq_f32 v = {a};
    return f.prec == 11 ? v.u & 0xffff : v.u;
}
static __bq_u128 __bq_of_f64(double a) {
    union __bq_f64 v = {a};
    return v.u;
}
static float __bq_f32_of(__bq_u128 img) {
    union __bq_f32 v;
    v.u = (unsigned int)img;
    return v.f;
}
static double __bq_f64_of(__bq_u128 img) {
    union __bq_f64 v;
    v.u = (__bq_u64)img;
    return v.f;
}

__bq_tf __extendhftf2(float a) { return __bq_vec(__bq_recode(__bq_of_f32(a, __bq_h), __bq_h, __bq_q)); }
__bq_tf __extendsftf2(float a) { return __bq_vec(__bq_recode(__bq_of_f32(a, __bq_s), __bq_s, __bq_q)); }
__bq_tf __extenddftf2(double a) { return __bq_vec(__bq_recode(__bq_of_f64(a), __bq_d, __bq_q)); }
float __trunctfhf2(__bq_tf a) { return __bq_f32_of(__bq_recode(__bq_bits(a), __bq_q, __bq_h)); }
float __trunctfsf2(__bq_tf a) { return __bq_f32_of(__bq_recode(__bq_bits(a), __bq_q, __bq_s)); }
double __trunctfdf2(__bq_tf a) { return __bq_f64_of(__bq_recode(__bq_bits(a), __bq_q, __bq_d)); }

// The sign and magnitude of an integer for `__bq_from_int`.
#define __BQ_SIGNED(a) (a) < 0, (a) < 0 ? -(__bq_u128)(a) : (__bq_u128)(a)
__bq_tf __floatsitf(int a) { return __bq_vec(__bq_from_int(__BQ_SIGNED(a), __bq_q)); }
__bq_tf __floatditf(__bq_s64 a) { return __bq_vec(__bq_from_int(__BQ_SIGNED(a), __bq_q)); }
__bq_tf __floattitf(__bq_s128 a) { return __bq_vec(__bq_from_int(__BQ_SIGNED(a), __bq_q)); }
__bq_tf __floatunsitf(unsigned int a) { return __bq_vec(__bq_from_int(0, a, __bq_q)); }
__bq_tf __floatunditf(__bq_u64 a) { return __bq_vec(__bq_from_int(0, a, __bq_q)); }
__bq_tf __floatuntitf(__bq_u128 a) { return __bq_vec(__bq_from_int(0, a, __bq_q)); }

int __fixtfsi(__bq_tf a) { return (int)__bq_to_signed(__bq_bits(a), 32, __bq_q); }
__bq_s64 __fixtfdi(__bq_tf a) { return (__bq_s64)__bq_to_signed(__bq_bits(a), 64, __bq_q); }
__bq_s128 __fixtfti(__bq_tf a) { return __bq_to_signed(__bq_bits(a), 128, __bq_q); }
unsigned int __fixunstfsi(__bq_tf a) { return (unsigned int)__bq_to_unsigned(__bq_bits(a), 32, __bq_q); }
__bq_u64 __fixunstfdi(__bq_tf a) { return (__bq_u64)__bq_to_unsigned(__bq_bits(a), 64, __bq_q); }
__bq_u128 __fixunstfti(__bq_tf a) { return __bq_to_unsigned(__bq_bits(a), 128, __bq_q); }

// The conversions of 128-bit integers that gcc and clang call for `float`, `double`, and `_Float16`.
#define __BQ_TI(h, t, in, out, f) \
    t __floatti##h(__bq_s128 a) { return out(__bq_from_int(__BQ_SIGNED(a), f)); } \
    t __floatunti##h(__bq_u128 a) { return out(__bq_from_int(0, a, f)); } \
    __bq_s128 __fix##h##ti(t a) { return __bq_to_signed(in, 128, f); } \
    __bq_u128 __fixuns##h##ti(t a) { return __bq_to_unsigned(in, 128, f); }
__BQ_TI(hf, float, __bq_of_f32(a, __bq_h), __bq_f32_of, __bq_h)
__BQ_TI(sf, float, __bq_of_f32(a, __bq_s), __bq_f32_of, __bq_s)
__BQ_TI(df, double, __bq_of_f64(a), __bq_f64_of, __bq_d)

__bq_tf truncq(__bq_tf a) { return __bq_vec(__bq_integral(__bq_bits(a), __BQ_TRUNC, __bq_q)); }
__bq_tf floorq(__bq_tf a) { return __bq_vec(__bq_integral(__bq_bits(a), __BQ_FLOOR, __bq_q)); }
__bq_tf ceilq(__bq_tf a) { return __bq_vec(__bq_integral(__bq_bits(a), __BQ_CEIL, __bq_q)); }
__bq_tf roundq(__bq_tf a) { return __bq_vec(__bq_integral(__bq_bits(a), __BQ_ROUND, __bq_q)); }
__bq_tf sqrtq(__bq_tf a) { return __bq_vec(__bq_sqrt(__bq_bits(a), __bq_q)); }
__bq_tf fmodq(__bq_tf x, __bq_tf y) { return __bq_vec(__bq_fmod(__bq_bits(x), __bq_bits(y), __bq_q)); }
__bq_tf fmaq(__bq_tf x, __bq_tf y, __bq_tf z) {
    return __bq_vec(__bq_fma(__bq_bits(x), __bq_bits(y), __bq_bits(z), __bq_q));
}

// The XF routines. On x86-64 Linux a value crosses a call as `long double`,
// elsewhere as compiler-rt's soft `f80`, a 16-byte structure. The engine
// keeps the integer bit implicit: an unnormal, a pseudo-NaN and a
// pseudo-infinity are NaNs, as the 387 takes them.
#if defined(__x86_64__) && defined(__linux__)
typedef long double __bx_t;
#else
typedef struct {
    __bq_u64 mantissa;
    unsigned short exponent;
} __bx_t;
#endif

union __bx_img {
    __bx_t v;
    __bq_u128 u;
};

static __bq_u128 __bx_in(__bx_t a) {
    union __bx_img i;
    i.v = a;
    __bq_u64 m = (__bq_u64)i.u, frac = m & ~((__bq_u64)1 << 63);
    unsigned int se = (unsigned int)(i.u >> 64) & 0xffff, e = se & 0x7fff;
    __bq_u128 sign = (__bq_u128)(se >> 15) << 78;
    int j = (int)(m >> 63);
    if (e != 0 && !j)
        return __bq_default_nan(__bq_x);
    if (e == 0 && j)
        e = 1;
    return sign | (__bq_u128)e << 63 | frac;
}

static __bx_t __bx_out(__bq_u128 v) {
    union __bx_img i;
    unsigned int e = (unsigned int)(v >> 63) & 0x7fff;
    __bq_u64 m = (__bq_u64)v & ~((__bq_u64)1 << 63);
    if (e)
        m |= (__bq_u64)1 << 63;
    i.u = (__bq_u128)((unsigned int)(v >> 78) << 15 | e) << 64 | m;
    return i.v;
}

__bx_t __addxf3(__bx_t a, __bx_t b) { return __bx_out(__bq_add(__bx_in(a), __bx_in(b), 0, __bq_x)); }
__bx_t __subxf3(__bx_t a, __bx_t b) { return __bx_out(__bq_add(__bx_in(a), __bx_in(b), 1, __bq_x)); }
__bx_t __mulxf3(__bx_t a, __bx_t b) { return __bx_out(__bq_mul(__bx_in(a), __bx_in(b), __bq_x)); }
__bx_t __divxf3(__bx_t a, __bx_t b) { return __bx_out(__bq_div(__bx_in(a), __bx_in(b), __bq_x)); }
__BQ_CMP(__eqxf2, __bx_t, __bx_in, 1, 0, __bq_x)
__BQ_CMP(__nexf2, __bx_t, __bx_in, 1, 0, __bq_x)
__BQ_CMP(__ltxf2, __bx_t, __bx_in, 1, 1, __bq_x)
__BQ_CMP(__lexf2, __bx_t, __bx_in, 1, 1, __bq_x)
__BQ_CMP(__gtxf2, __bx_t, __bx_in, -1, 1, __bq_x)
__BQ_CMP(__gexf2, __bx_t, __bx_in, -1, 1, __bq_x)
int __unordxf2(__bx_t a, __bx_t b) { return __bq_cmp_or(__bx_in(a), __bx_in(b), 2, 0, __bq_x) == 2; }
__bx_t __extendsfxf2(float a) { return __bx_out(__bq_recode(__bq_of_f32(a, __bq_s), __bq_s, __bq_x)); }
__bx_t __extenddfxf2(double a) { return __bx_out(__bq_recode(__bq_of_f64(a), __bq_d, __bq_x)); }
float __truncxfsf2(__bx_t a) { return __bq_f32_of(__bq_recode(__bx_in(a), __bq_x, __bq_s)); }
double __truncxfdf2(__bx_t a) { return __bq_f64_of(__bq_recode(__bx_in(a), __bq_x, __bq_d)); }
__bx_t __floatdixf(__bq_s64 a) { return __bx_out(__bq_from_int(__BQ_SIGNED(a), __bq_x)); }
__bx_t __floatundixf(__bq_u64 a) { return __bx_out(__bq_from_int(0, a, __bq_x)); }
__bq_s64 __fixxfdi(__bx_t a) { return (__bq_s64)__bq_to_signed(__bx_in(a), 64, __bq_x); }
__bq_u64 __fixunsxfdi(__bx_t a) { return (__bq_u64)__bq_to_unsigned(__bx_in(a), 64, __bq_x); }
__BQ_CMP(__cmpxf2, __bx_t, __bx_in, 1, 0, __bq_x)
__bx_t __extendhfxf2(float a) { return __bx_out(__bq_recode(__bq_of_f32(a, __bq_h), __bq_h, __bq_x)); }
float __truncxfhf2(__bx_t a) { return __bq_f32_of(__bq_recode(__bx_in(a), __bq_x, __bq_h)); }
__bq_tf __extendxftf2(__bx_t a) { return __bq_vec(__bq_recode(__bx_in(a), __bq_x, __bq_q)); }
__bx_t __trunctfxf2(__bq_tf a) { return __bx_out(__bq_recode(__bq_bits(a), __bq_q, __bq_x)); }
__bx_t __floatsixf(int a) { return __bx_out(__bq_from_int(__BQ_SIGNED(a), __bq_x)); }
__bx_t __floattixf(__bq_s128 a) { return __bx_out(__bq_from_int(__BQ_SIGNED(a), __bq_x)); }
__bx_t __floatunsixf(unsigned int a) { return __bx_out(__bq_from_int(0, a, __bq_x)); }
__bx_t __floatuntixf(__bq_u128 a) { return __bx_out(__bq_from_int(0, a, __bq_x)); }
int __fixxfsi(__bx_t a) { return (int)__bq_to_signed(__bx_in(a), 32, __bq_x); }
__bq_s128 __fixxfti(__bx_t a) { return __bq_to_signed(__bx_in(a), 128, __bq_x); }
unsigned int __fixunsxfsi(__bx_t a) { return (unsigned int)__bq_to_unsigned(__bx_in(a), 32, __bq_x); }
__bq_u128 __fixunsxfti(__bx_t a) { return __bq_to_unsigned(__bx_in(a), 128, __bq_x); }

// Zig's compiler-rt names for the `f80` rounding and remainder functions.
__bx_t __truncx(__bx_t a) { return __bx_out(__bq_integral(__bx_in(a), __BQ_TRUNC, __bq_x)); }
__bx_t __floorx(__bx_t a) { return __bx_out(__bq_integral(__bx_in(a), __BQ_FLOOR, __bq_x)); }
__bx_t __ceilx(__bx_t a) { return __bx_out(__bq_integral(__bx_in(a), __BQ_CEIL, __bq_x)); }
__bx_t __roundx(__bx_t a) { return __bx_out(__bq_integral(__bx_in(a), __BQ_ROUND, __bq_x)); }
__bx_t __sqrtx(__bx_t a) { return __bx_out(__bq_sqrt(__bx_in(a), __bq_x)); }
__bx_t __fmodx(__bx_t x, __bx_t y) { return __bx_out(__bq_fmod(__bx_in(x), __bx_in(y), __bq_x)); }
__bx_t __fmax(__bx_t x, __bx_t y, __bx_t z) { return __bx_out(__bq_fma(__bx_in(x), __bx_in(y), __bx_in(z), __bq_x)); }

#endif
