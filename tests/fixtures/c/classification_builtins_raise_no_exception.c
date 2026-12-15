// The classification builtins read the operand's encoding, so a signaling
// NaN raises no FE_INVALID (IEC 60559 5.7.2), where a comparison raises it.

#include <fenv.h>
#include <float.h>
#include <string.h>
#pragma STDC FENV_ACCESS ON

#define TESTS(x)                                                                   \
    (__builtin_isnan(x) + __builtin_isinf(x) + __builtin_isfinite(x) +             \
     __builtin_isnormal(x) + __builtin_isinf_sign(x) + (__builtin_signbit(x) != 0) + \
     (__builtin_fpclassify(1, 2, 3, 4, 5, x) == 1))

int main(void) {
    unsigned int fbits = 0x7fa00000u;
    unsigned long long dbits = 0x7ff4000000000000ull;
    // The x87 form keeps its integer bit explicit; binary128 and binary64
    // clear the quiet bit below the exponent.
    unsigned long long lbits[2] = {LDBL_MANT_DIG == 64 ? 0xa000000000000000ull : 0,
                                   LDBL_MANT_DIG == 64 ? 0x7fff : 0x7fff400000000000ull};
    float f;
    double d;
    long double l;
    memcpy(&f, &fbits, sizeof f);
    memcpy(&d, &dbits, sizeof d);
    if (LDBL_MANT_DIG == DBL_MANT_DIG)
        memcpy(&l, &dbits, sizeof l);
    else
        memcpy(&l, lbits, sizeof l);
    volatile float vf = f;
    volatile double vd = d;
    volatile long double vl = l;
    feclearexcept(FE_ALL_EXCEPT);
    if (TESTS(vf) != 2 || TESTS(vd) != 2 || TESTS(vl) != 2)
        return 1;
    return fetestexcept(FE_INVALID) ? 2 : 0;
}
