/* <math.h> declares float_t and double_t, the types float and double
 * expressions evaluate in under FLT_EVAL_METHOD 0 (C17 7.12p2), and the XSI
 * constants. Returns 0. */
#include <math.h>

int main(void) {
    float_t f = 1.5f;
    double_t d = 2.5;
    if (!_Generic(f, float: 1, default: 0) || !_Generic(d, double: 1, default: 0)) {
        return 1;
    }
    if (f + d != 4.0) {
        return 2;
    }
    if (M_PI_2 * 2 != M_PI || M_PI_4 * 4 != M_PI || M_2_PI != 2 * M_1_PI) {
        return 3;
    }
    if (fabs(M_SQRT2 * M_SQRT1_2 - 1) > 1e-15 || fabs(M_LN2 * M_LOG2E - 1) > 1e-15 ||
        fabs(M_LN10 * M_LOG10E - 1) > 1e-15 || fabs(M_2_SQRTPI * sqrt(M_PI) - 2) > 1e-15 ||
        fabs(log(M_E) - 1) > 1e-15) {
        return 4;
    }
    return 0;
}
