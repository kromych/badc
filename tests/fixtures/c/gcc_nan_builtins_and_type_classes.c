// GCC's NaN builtins in each width put the payload in the significand's
// low bits; `nans` clears the quiet bit and, for a payload of 0, sets the
// bit below it. `__builtin_classify_type` classifies an expression it
// does not evaluate, converted as a variadic argument is. clang's
// `__builtin_flt_rounds` reads the rounding direction as `FLT_ROUNDS`
// numbers it, and `__builtin_assume` does not evaluate its operand.

#include <fenv.h>
#include <float.h>
#include <string.h>

typedef int v4 __attribute__((vector_size(16)));
struct s {
    int a;
};
union u {
    int a;
    float f;
};
enum e { E0 };

static const double sd = __builtin_nans("");
static const float sf = __builtin_nansf("0x5");
static const long double sl = __builtin_nansl("");
static const long double ql = __builtin_nanl("0x123");

_Static_assert(__builtin_classify_type(1.0f) == 8, "real");
_Static_assert(__builtin_classify_type((char)0) == 1, "promoted");
_Static_assert(__builtin_classify_type("x") == 5, "decayed");

static unsigned long long bits64(double v) {
    unsigned long long b;
    memcpy(&b, &v, sizeof b);
    return b;
}

static unsigned bits32(float v) {
    unsigned b;
    memcpy(&b, &v, sizeof b);
    return b;
}

// The low and the high eight bytes of a `long double`, past its size zero.
static void bits128(long double v, unsigned long long out[2]) {
    unsigned char b[16] = {0};
    memcpy(b, &v, LDBL_MANT_DIG == 64 ? 10 : sizeof v);
    memcpy(out, b, 16);
}

static int long_double_is(long double v, unsigned long long lo, unsigned long long hi) {
    unsigned long long b[2];
    bits128(v, b);
    return b[0] == lo && b[1] == hi;
}

int main(void) {
    if (bits64(sd) != 0x7ff4000000000000ull || bits64(__builtin_nans("")) != 0x7ff4000000000000ull)
        return 1;
    if (bits64(__builtin_nans("0x8000000000005")) != 0x7ff0000000000005ull)
        return 2;
    if (bits64(__builtin_nan("0x8000000000005")) != 0x7ff8000000000005ull)
        return 3;
    if (bits32(sf) != 0x7f800005u || bits32(__builtin_nansf("")) != 0x7fa00000u)
        return 4;
    if (bits32(__builtin_nanf("0x3")) != 0x7fc00003u)
        return 5;
    if (LDBL_MANT_DIG == 64) {
        if (!long_double_is(sl, 0xa000000000000000ull, 0x7fff) ||
            !long_double_is(ql, 0xc000000000000123ull, 0x7fff))
            return 6;
    } else if (LDBL_MANT_DIG == 113) {
        if (!long_double_is(sl, 0, 0x7fff400000000000ull) ||
            !long_double_is(ql, 0x123, 0x7fff800000000000ull))
            return 7;
    } else if (bits64(sl) != 0x7ff4000000000000ull || bits64(ql) != 0x7ff8000000000123ull) {
        return 8;
    }

    char c = 0;
    int i = 0, arr[2] = {0};
    enum e en = E0;
    long double ld = 0;
    struct s st = {0};
    union u un = {0};
    v4 vec = {0};
    void *vp = 0;
    int classes[] = {
        __builtin_classify_type(c),   __builtin_classify_type(i++), __builtin_classify_type(en),
        __builtin_classify_type(ld),  __builtin_classify_type(arr), __builtin_classify_type(main),
        __builtin_classify_type(st),  __builtin_classify_type(un),  __builtin_classify_type(vec),
        __builtin_classify_type(vp),
    };
    static const int want[] = {1, 1, 1, 8, 5, 5, 12, 13, 19, 5};
    if (memcmp(classes, want, sizeof want) != 0)
        return 9;
    if (i != 0)
        return 10;
#if __has_builtin(__builtin_flt_rounds)
    static const int modes[] = {FE_TOWARDZERO, FE_TONEAREST, FE_UPWARD, FE_DOWNWARD};
    for (int k = 0; k < 4; k++) {
        if (fesetround(modes[k]) != 0)
            return 11;
        if (__builtin_flt_rounds() != k)
            return 12 + k;
    }
    fesetround(FE_TONEAREST);
#endif
#if __has_builtin(__builtin_assume)
    __builtin_assume(i++ == 0);
    if (i != 0)
        return 20;
#endif
    return 0;
}
