// A `long double` constant is rounded once, from its digits, to the
// target's `long double` format (C99 6.4.4.2p3, F.5), and a constant
// expression of type `long double` is evaluated in that format (6.6p5).
// Each static object's image is decoded and compared with the value
// rounded to LDBL_MANT_DIG bits by an integer model, so one expectation
// holds for binary64, x87 extended and binary128. The exit code names
// the failing object.

#include <float.h>
#include <string.h>

typedef unsigned long long u64;

// A finite long double: the significand with its leading bit, as
// hi:lo, and the exponent of that bit. A subnormal reads exponent 0.
struct parts {
    u64 hi, lo;
    int exp;
};

static struct parts decode(const long double *p)
{
    unsigned char b[sizeof(long double)];
    u64 w0 = 0, w1 = 0;
    memcpy(b, p, sizeof b);
    for (int i = 0; i < 8; i++)
        w0 |= (u64)b[i] << 8 * i;
    for (int i = 8; i < (int)sizeof b; i++)
        w1 |= (u64)b[i] << 8 * (i - 8);
    struct parts r = {0, 0, 0};
#if LDBL_MANT_DIG == 53
    int e = (int)(w0 >> 52 & 0x7ff);
    r.lo = (w0 & ((1ull << 52) - 1)) | (u64)(e != 0) << 52;
    r.exp = e ? e - 1023 : 0;
#elif LDBL_MANT_DIG == 64
    int e = (int)(w1 & 0x7fff);
    r.lo = w0;
    r.exp = e ? e - 16383 : 0;
#else
    int e = (int)(w1 >> 48 & 0x7fff);
    r.hi = (w1 & ((1ull << 48) - 1)) | (u64)(e != 0) << 48;
    r.lo = w0;
    r.exp = e ? e - 16383 : 0;
#endif
    return r;
}

// The quotient num/den, in [1, 2), rounded to `p` bits, ties to even.
static struct parts ratio(u64 num, u64 den, int p, int exp)
{
    struct parts r = {0, 0, exp};
    u64 rem = num;
    for (int i = 0; i < p; i++) {
        r.hi = r.hi << 1 | r.lo >> 63;
        r.lo <<= 1;
        if (rem >= den) {
            r.lo |= 1;
            rem -= den;
        }
        rem <<= 1;
    }
    int half = rem >= den;
    int sticky = rem != den && rem != 0;
    if (half && (sticky || (r.lo & 1))) {
        r.hi += ++r.lo == 0;
    }
    return r;
}

static int same(struct parts a, struct parts b)
{
    return a.hi == b.hi && a.lo == b.lo && a.exp == b.exp;
}

// The significand of all `p` bits set.
static struct parts ones(int p, int exp)
{
    struct parts r = {p > 64 ? (1ull << (p - 64)) - 1 : 0, p >= 64 ? ~0ull : (1ull << p) - 1, exp};
    return r;
}

// 2^exp with `p` bits of significand.
static struct parts pow2(int p, int exp)
{
    struct parts r = {p > 64 ? 1ull << (p - 65) : 0, p > 64 ? 0 : 1ull << (p - 1), exp};
    return r;
}

static const long double tenth = 0.1L;
static const long double neg_tenth = -0.1L;
static const long double third = 1.0L / 3;
static const long double hex_tenth = 0x1.999999999999999999999999999ap-4L;
static const long double near_two = 0x1.ffffffffffffffffffffffffffffp0L;
static const long double max = LDBL_MAX;
static const long double eps = LDBL_EPSILON;
static const long double min = LDBL_MIN;
static const long double true_min = __LDBL_DENORM_MIN__;
static const long double from_double = 0.1;
static const long double from_u64 = 0xffffffffffffffffull;
static const long double arr[] = {0.1L, 2.0L / 3};
static const int wider = 0.1L != 0.1;

int main(void)
{
    const int p = LDBL_MANT_DIG;
    if (!same(decode(&tenth), ratio(8, 5, p, -4)))
        return 1;
    struct parts n = decode(&neg_tenth);
    unsigned char b[sizeof(long double)];
    memcpy(b, &neg_tenth, sizeof b);
    int sign_byte = p == 53 ? 7 : p == 64 ? 9 : 15;
    if (!same(n, ratio(8, 5, p, -4)) || !(b[sign_byte] & 0x80))
        return 2;
    if (!same(decode(&third), ratio(4, 3, p, -2)))
        return 3;
    // The hexadecimal digits hold 0.1 to 112 fraction bits, which every
    // format rounds the way it rounds 0.1 itself.
    if (!same(decode(&hex_tenth), ratio(8, 5, p, -4)))
        return 4;
    // 2 - 2^-112 is exact in binary128 and rounds up to 2 elsewhere.
    if (!same(decode(&near_two), p == 113 ? ones(p, 0) : pow2(p, 1)))
        return 5;
    if (!same(decode(&max), ones(p, LDBL_MAX_EXP - 1)))
        return 6;
    if (!same(decode(&eps), pow2(p, 1 - p)))
        return 7;
    if (!same(decode(&min), pow2(p, LDBL_MIN_EXP - 1)))
        return 8;
    struct parts t = decode(&true_min);
    if (t.hi != 0 || t.lo != 1 || t.exp != 0)
        return 9;
    // A double constant converts exactly: 0.1 at 53 bits, widened.
    struct parts d = ratio(8, 5, 53, -4);
    struct parts w = decode(&from_double);
    if (p > 64 ? (w.hi != d.lo >> (117 - p) || w.lo != d.lo << (p - 53)) : w.lo != d.lo << (p - 53))
        return 10;
    if (w.exp != -4)
        return 10;
    // 2^64 - 1 is exact with 64 bits or more and rounds up to 2^64 below.
    struct parts u = p == 113 ? (struct parts){(1ull << 49) - 1, ~0ull << 49, 63}
                   : p == 64  ? ones(64, 63)
                              : pow2(p, 64);
    if (!same(decode(&from_u64), u))
        return 11;
    if (!same(decode(&arr[0]), ratio(8, 5, p, -4)) || !same(decode(&arr[1]), ratio(4, 3, p, -1)))
        return 12;
    if (wider != (p > 53))
        return 13;
    return 0;
}
