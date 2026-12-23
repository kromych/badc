// GNU exp10, exp10f and exp10l where the C library lacks them.

#if defined(__APPLE__) || defined(_WIN32) || defined(__wasi__)

#define _GNU_SOURCE
#include <math.h>

double __c5_exp10(double x) {
#ifdef __APPLE__
    return __exp10(x);
#else
    // 10^0 through 10^22 and each partial product are exact.
    if (x >= 0 && x <= 22 && x == (int)x) {
        double r = 1;
        for (int n = (int)x; n > 0; n--)
            r *= 10;
        return r;
    }
    return pow(10, x);
#endif
}

float __c5_exp10f(float x) {
    return (float)__c5_exp10(x);
}

long double __c5_exp10l(long double x) {
#ifdef __wasi__
    return powl(10.0L, x);
#else
    return __c5_exp10((double)x);
#endif
}

extern __typeof__(__c5_exp10) exp10 __attribute__((weak, alias("__c5_exp10")));
extern __typeof__(__c5_exp10f) exp10f __attribute__((weak, alias("__c5_exp10f")));
extern __typeof__(__c5_exp10l) exp10l __attribute__((weak, alias("__c5_exp10l")));

#endif
