// GCC's classification builtins classify a real floating operand in its
// own format and evaluate it once; constant operands fold. A signaling
// NaN is a NaN, and so is an x87 encoding whose integer bit is clear under
// a non-zero exponent; a pseudo-denormal is normal.

#include <float.h>
#include <string.h>

enum { NAN_C = 10, INF_C, NORMAL_C, SUBNORMAL_C, ZERO_C };
#define CLASS(x) __builtin_fpclassify(NAN_C, INF_C, NORMAL_C, SUBNORMAL_C, ZERO_C, x)

_Static_assert(__builtin_isinf(__builtin_inf()) && !__builtin_isinf(1.0), "isinf");
_Static_assert(__builtin_isinf_sign(-__builtin_inff()) == -1, "isinf_sign");
_Static_assert(__builtin_isinf_sign(__builtin_infl()) == 1, "isinf_sign");
_Static_assert(__builtin_isnan(__builtin_nanf("")) && !__builtin_isfinite(__builtin_nan("")), "NaN");
_Static_assert(CLASS(1e-40f) == SUBNORMAL_C && CLASS((double)1e-40f) == NORMAL_C, "own format");
_Static_assert(CLASS(-0.0) == ZERO_C && __builtin_signbit(-0.0) && !__builtin_signbit(0.0L), "zero");
_Static_assert(__builtin_isnormal(LDBL_MIN) && CLASS(LDBL_MIN / 2) == SUBNORMAL_C, "long double");
_Static_assert(__builtin_signbitf(-1) && __builtin_signbitl(-2.0), "converted");

static const int folded[] = {__builtin_isnan(__builtin_nan("")), CLASS(DBL_MIN)};

struct row {
    int nan, inf, inf_sign, finite, normal, sign, class;
};

#define ROW(x)                                                                         \
    ((struct row){__builtin_isnan(x), __builtin_isinf(x), __builtin_isinf_sign(x),     \
                  __builtin_isfinite(x), __builtin_isnormal(x), __builtin_signbit(x) != 0, \
                  CLASS(x)})

static int checked, failed;

static void expect(struct row got, struct row want) {
    checked++;
    if (!failed && memcmp(&got, &want, sizeof got) != 0)
        failed = checked;
}

#define EXPECT(x, ...) expect(ROW(x), (struct row){__VA_ARGS__})
#define C_ZERO(s) 0, 0, 0, 1, 0, s, ZERO_C
#define C_SUB(s) 0, 0, 0, 1, 0, s, SUBNORMAL_C
#define C_NORMAL(s) 0, 0, 0, 1, 1, s, NORMAL_C
#define C_INF(s) 0, 1, (s) ? -1 : 1, 0, 0, s, INF_C
#define C_NAN(s) 1, 0, 0, 0, 0, s, NAN_C

static int calls;

static double once(double v) {
    calls++;
    return v;
}

int main(void) {
    volatile float fz = 0.0f, fsub = 1e-40f, fmin = FLT_MIN, fmax = FLT_MAX;
    volatile float finf = __builtin_inff(), fnan = __builtin_nanf("");
    EXPECT(fz, C_ZERO(0));
    EXPECT(-fz, C_ZERO(1));
    EXPECT(fsub, C_SUB(0));
    EXPECT((double)fsub, C_NORMAL(0));
    EXPECT(-fmin, C_NORMAL(1));
    EXPECT(fmax, C_NORMAL(0));
    EXPECT(finf, C_INF(0));
    EXPECT(-finf, C_INF(1));
    EXPECT(fnan, C_NAN(0));
    EXPECT(-fnan, C_NAN(1));

    volatile double dz = 0.0, dsub = DBL_MIN / 4, dmin = DBL_MIN, dmax = DBL_MAX;
    volatile double dinf = __builtin_inf(), dnan = __builtin_nan("");
    EXPECT(-dz, C_ZERO(1));
    EXPECT(dsub, C_SUB(0));
    EXPECT(-dsub, C_SUB(1));
    EXPECT(dmin, C_NORMAL(0));
    EXPECT(-dmax, C_NORMAL(1));
    EXPECT(dinf, C_INF(0));
    EXPECT(-dinf, C_INF(1));
    EXPECT(-dnan, C_NAN(1));

    volatile long double lz = 0.0L, lsub = LDBL_MIN / 4, lmin = LDBL_MIN, lmax = LDBL_MAX;
    volatile long double linf = __builtin_infl(), lnan = -__builtin_nan("");
    EXPECT(-lz, C_ZERO(1));
    EXPECT(lsub, C_SUB(0));
    EXPECT(lmin, C_NORMAL(0));
    EXPECT(-lmax, C_NORMAL(1));
    EXPECT(-linf, C_INF(1));
    EXPECT(lnan, C_NAN(1));
    if (failed)
        return failed;

    unsigned int fbits = 0x7fa00000u;
    unsigned long long dbits = 0x7ff4000000000000ull;
    float fsnan;
    double dsnan;
    memcpy(&fsnan, &fbits, sizeof fsnan);
    memcpy(&dsnan, &dbits, sizeof dsnan);
    EXPECT(fsnan, C_NAN(0));
    EXPECT(dsnan, C_NAN(0));
    if (failed)
        return 100 + failed;

    if (LDBL_MANT_DIG == 64) {
        // Pseudo-infinity, unnormal and pseudo-denormal.
        static const unsigned short exps[] = {0x7fff, 0x3fff, 0};
        static const unsigned long long sigs[] = {0, 1ull << 62, 1ull << 63};
        static const int classes[] = {NAN_C, NAN_C, NORMAL_C};
        for (int i = 0; i < 3; i++) {
            union {
                long double l;
                unsigned char b[sizeof(long double)];
            } u;
            memset(&u, 0, sizeof u);
            memcpy(u.b, &sigs[i], 8);
            memcpy(u.b + 8, &exps[i], 2);
            if (CLASS(u.l) != classes[i] || __builtin_isnan(u.l) != (classes[i] == NAN_C))
                return 160 + i;
        }
    }

    calls = 0;
    if (__builtin_isnan(once(1.0)) || CLASS(once(2.0)) != NORMAL_C ||
        __builtin_isinf_sign(once(3.0)) || __builtin_signbit(once(-4.0)) == 0 || calls != 4)
        return 170;
    return folded[0] == 1 && folded[1] == NORMAL_C ? 0 : 180;
}
