/* GNU exp10, exp10f and exp10l and BSD index and rindex through the bundled
** headers: 10^0 to 10^22 exact in double and 10^0 to 10^10 in float, exp10l
** to double's precision, as glibc's binary128 one is inexact, the overflow,
** the underflow into the subnormals and to zero, NaN and both infinities;
** isnan stays the header's macro and function. */

#define _GNU_SOURCE
#include <math.h>
#include <stdio.h>
#include <string.h>
#include <strings.h>

static const double p10[] = {1e0,  1e1,  1e2,  1e3,  1e4,  1e5,  1e6,  1e7,
                             1e8,  1e9,  1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
                             1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22};

static int fail(const char *what, double got) {
    printf("%s: %a\n", what, got);
    return 1;
}

int main(void) {
    volatile double inf = INFINITY, nan = NAN, one = 1;
    char name[32];
    for (int n = 0; n <= 22; n++) {
        snprintf(name, sizeof name, "exp10(%d)", n);
        if (exp10(n * one) != p10[n])
            return fail(name, exp10(n * one));
        snprintf(name, sizeof name, "exp10f(%d)", n);
        if (n <= 10 && exp10f((float)(n * one)) != (float)p10[n])
            return fail(name, exp10f((float)(n * one)));
        snprintf(name, sizeof name, "exp10l(%d)", n);
        if ((double)exp10l(n * one) != p10[n])
            return fail(name, (double)exp10l(n * one));
    }
#ifdef __wasi__
    volatile long double wide = 400.0L, tiny = 0x1p-80L;
    if (!(exp10l(wide) > 1e399L && exp10l(wide) < 1e401L && exp10l(-wide) > 0.0L))
        return fail("exp10l range", (double)exp10l(wide));
    if (!(exp10l(tiny) > 1.0L && exp10l(tiny) < 1.0L + 3.0L * tiny))
        return fail("exp10l precision", (double)exp10l(tiny));
#endif
    if (exp10(308.3 * one) != inf || exp10f(38.6f * (float)one) != inf)
        return fail("overflow", exp10(308.3 * one));
    double sub = exp10(-310 * one);
    if (fpclassify(sub) != FP_SUBNORMAL || fabs(sub / 1e-310 - 1) > 1e-9)
        return fail("exp10(-310)", sub);
    float subf = exp10f(-40 * (float)one);
    if (fpclassify(subf) != FP_SUBNORMAL || fabsf(subf / 1e-40f - 1) > 1e-2f)
        return fail("exp10f(-40)", subf);
    if (exp10(-324 * one) != 0 || exp10f(-46 * (float)one) != 0)
        return fail("underflow", exp10(-324 * one));
    if (!isnan(exp10(nan)) || !isnan(exp10f((float)nan)) || !isnan(exp10l(nan)))
        return fail("NaN", exp10(nan));
    if (exp10(inf) != inf || exp10(-inf) != 0 || exp10f((float)inf) != inf ||
        exp10f((float)-inf) != 0 || exp10l(inf) != inf || exp10l(-inf) != 0)
        return fail("infinity", exp10(-inf));
    const char *s = "a/b/c";
    if (strcmp(index(s, '/'), "/b/c") || strcmp(rindex(s, '/'), "/c") || index(s, 'z') ||
        rindex(s, 0) != s + 5)
        return fail("index", 0);
    int (*isnan_fn)(double) = &isnan;
    if (!(isnan)(nan) || (isnan)(one) || !isnan_fn(nan) || isnan_fn(one))
        return fail("isnan", nan);
    printf("ok\n");
    return 0;
}
