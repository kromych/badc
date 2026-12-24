// C17 7.12p8: ilogb returns FP_ILOGB0 for a zero and FP_ILOGBNAN for a NaN,
// integer constant expressions whose values are INT_MIN or -INT_MAX, and
// INT_MAX or INT_MIN. The status has one bit per wrong result.
#include <limits.h>
#include <math.h>

_Static_assert(FP_ILOGB0 == INT_MIN || FP_ILOGB0 == -INT_MAX, "FP_ILOGB0");
_Static_assert(FP_ILOGBNAN == INT_MAX || FP_ILOGBNAN == INT_MIN, "FP_ILOGBNAN");

int main(void) {
    volatile double z = 0.0, n = NAN;
    volatile float zf = 0.0f, nf = NAN;
    volatile long double zl = 0.0L, nl = NAN;
    return (ilogb(z) != FP_ILOGB0) | (ilogb(n) != FP_ILOGBNAN) << 1 |
           (ilogbf(zf) != FP_ILOGB0) << 2 | (ilogbf(nf) != FP_ILOGBNAN) << 3 |
           (ilogbl(zl) != FP_ILOGB0) << 4 | (ilogbl(nl) != FP_ILOGBNAN) << 5;
}
