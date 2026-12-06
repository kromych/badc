#include "math_utils.h"

int g_math_calls = 0;

int64_t gcd_i64(int64_t a, int64_t b) {
    g_math_calls++;
    if (a < 0) a = -a;
    if (b < 0) b = -b;
    while (b != 0) {
        int64_t t = a % b;
        a = b;
        b = t;
    }
    return a;
}

int64_t ipow_i64(int64_t base, int exp) {
    g_math_calls++;
    int64_t res = 1;
    while (exp > 0) {
        if (exp & 1) res *= base;
        base *= base;
        exp >>= 1;
    }
    return res;
}
