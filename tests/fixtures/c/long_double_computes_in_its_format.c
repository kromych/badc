// A `long double` computes in its own format (C99 5.2.4.2.2, 6.3.1.8):
// every check is relative to LDBL_MANT_DIG, so binary64, x87 extended and
// binary128 each take the same path. The exit code names the failing check.

#include <float.h>
#include <stdarg.h>

#define NOINLINE __attribute__((noinline))

static const long double third_static = 1.0L / 3;

NOINLINE static long double sum(int n, ...)
{
    va_list ap;
    va_start(ap, n);
    long double s = 0;
    for (int i = 0; i < n; i++)
        s += va_arg(ap, long double);
    va_end(ap);
    return s;
}

NOINLINE static long double id(long double x) { return x; }

int main(void)
{
    // 2^(p-1) is the last power of two whose successor is representable.
    long double top = 1;
    for (int i = 1; i < LDBL_MANT_DIG; i++)
        top *= 2;
    if (top + 1 == top)
        return 1;
    if (top * 2 + 1 != top * 2)
        return 2;
    if (1 + LDBL_EPSILON == 1 || 1 + LDBL_EPSILON / 2 != 1)
        return 3;
    // A decimal constant rounds once to the format.
    if ((0.1L != 0.1) != (LDBL_MANT_DIG > DBL_MANT_DIG))
        return 4;
    volatile long double one = 1, three = 3;
    if (third_static != one / three)
        return 5;
    // A `double` operand and an `int` one convert to `long double` first.
    double zero = 0;
    int unit = 1;
    if (top + zero + unit == top)
        return 6;
    if (sum(2, top, 1.0L) == top || id(top + 1) == top)
        return 7;
    unsigned long long big = (1ull << 63) + 1;
    if (((unsigned long long)(long double)big == big) != (LDBL_MANT_DIG >= 64))
        return 8;
    long double acc = top;
    acc += unit;
    acc++;
    if (acc - top != 2)
        return 9;
    _Atomic long double shared = top;
    shared += 1;
    if (shared == top)
        return 10;
    if (LDBL_MAX * 2 != LDBL_MAX * 4 || LDBL_MAX == LDBL_MAX * 2)
        return 11;
    if (LDBL_MIN / 2 == 0 || LDBL_MIN / 2 >= LDBL_MIN)
        return 12;
    return 0;
}
