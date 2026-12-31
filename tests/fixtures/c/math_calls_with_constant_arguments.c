// A call of a function of <math.h> with constant arguments has the value that
// the library gives for the same arguments at run time, within its accuracy.

#include <float.h>
#include <math.h>
#include <stdio.h>

static int failures;

static void near(const char *what, double constant, double computed, double epsilon) {
    if (!(fabs(constant - computed) <= 4 * epsilon * fabs(computed))) {
        printf("%s: %.17g and %.17g\n", what, constant, computed);
        failures++;
    }
}

#define ONE(fn, x)                                                                \
    do {                                                                          \
        volatile double v = x;                                                    \
        volatile float w = x;                                                     \
        near(#fn, fn(x), fn(v), DBL_EPSILON);                                     \
        near(#fn "f", fn##f((float)(x)), fn##f(w), FLT_EPSILON);                  \
    } while (0)

#define TWO(fn, x, y)                                                             \
    do {                                                                          \
        volatile double v = x, u = y;                                             \
        volatile float w = x, z = y;                                              \
        near(#fn, fn(x, y), fn(v, u), DBL_EPSILON);                               \
        near(#fn "f", fn##f((float)(x), (float)(y)), fn##f(w, z), FLT_EPSILON);   \
    } while (0)

static double cube(double x) { return pow(x, 3); }

int main(void) {
    ONE(acos, 0.3);
    ONE(acosh, 2.5);
    ONE(asin, -0.7);
    ONE(asinh, 1.25);
    ONE(atan, 3.0);
    ONE(atanh, 0.5);
    ONE(cbrt, 10.0);
    ONE(cos, 2.0);
    ONE(cosh, -1.5);
    ONE(erf, 0.4);
    ONE(erfc, 1.1);
    ONE(exp, 3.5);
    ONE(exp2, 0.3);
    ONE(expm1, 0.01);
    ONE(log, 7.0);
    ONE(log10, 3.0);
    ONE(log1p, 0.02);
    ONE(log2, 5.0);
    ONE(sin, 1.0);
    ONE(sinh, 0.5);
    ONE(sqrt, 2.0);
    ONE(tan, 0.9);
    ONE(tanh, 0.6);
    ONE(tgamma, 4.5);
    ONE(floor, -2.5);
    ONE(ceil, -2.5);
    ONE(trunc, -2.5);
    ONE(fabs, -2.5);
    TWO(pow, 3.25, 2.5);
    TWO(atan2, -1.0, -2.0);

    // Exact values, one of them after the call is inlined.
    if (pow(3, 4) != 81 || pow(2, -3) != 0.125 || cube(5) != 125) failures++;
    if (sqrt(4) != 2 || log2(8) != 3 || log10(1000) != 3) failures++;
    if (exp(0) != 1 || log(1) != 0 || pow(-2, 3) != -8 || sqrtf(6.25f) != 2.5f) failures++;
    // A zero keeps its sign.
    if (!signbit(sin(-0.0)) || signbit(sin(0.0)) || !signbit(floor(-0.0))) failures++;

    // Outside of the domain, at a pole, and out of the range of the type.
    if (!isnan(log(-1.0)) || !isnan(acos(2.0)) || !isnan(pow(-8.0, 0.5))) failures++;
    if (!isinf(log(0.0)) || !isinf(pow(0.0, -1.0)) || !isinf(exp(1000.0)) || !isinf(expf(100.0f))) failures++;
    if (exp(-1000.0) != 0 || pow(2.0, -1074.0) <= 0 || atan(INFINITY) < 1.5) failures++;
    return failures;
}
