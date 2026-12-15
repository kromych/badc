// GCC's __builtin_va_arg_pack and __builtin_va_arg_pack_len in an
// always_inline variadic function: a call ending in the pack takes the
// arguments the inlined call passes past the named parameters, with the
// placement each had there (int, double, a float promoted to double,
// long long, pointers, and structures by value), and the count is a
// constant. A pack passed on through a second inline layer, and an
// extern gnu_inline wrapper of a library function, take the arguments of
// the outermost call. clang has neither builtin.

#include <stdarg.h>
#include <stdio.h>
#include <string.h>

struct P {
    int a, b;
};

struct Q {
    double x, y, z;
};

static int sum(int n, ...) {
    va_list ap;
    va_start(ap, n);
    int s = 0;
    for (int i = 0; i < n; i++)
        s += va_arg(ap, int);
    va_end(ap);
    return s;
}

static double dsum(int n, ...) {
    va_list ap;
    va_start(ap, n);
    double s = 0;
    for (int i = 0; i < n; i++)
        s += va_arg(ap, double);
    va_end(ap);
    return s;
}

static int records(int n, ...) {
    va_list ap;
    va_start(ap, n);
    struct P p = va_arg(ap, struct P);
    struct Q q = va_arg(ap, struct Q);
    int k = va_arg(ap, int);
    va_end(ap);
    return p.a * 1000 + p.b * 100 + (int)(q.x + q.y + q.z) * 10 + k + n;
}

static inline __attribute__((always_inline)) int count(int tag, ...) {
    return tag * 100 + __builtin_va_arg_pack_len();
}

static inline __attribute__((always_inline)) int fwd_sum(int n, ...) {
    return sum(n, __builtin_va_arg_pack());
}

static inline __attribute__((always_inline)) double fwd_dsum(int n, ...) {
    return dsum(n, __builtin_va_arg_pack());
}

static inline __attribute__((always_inline)) int fwd_records(int n, ...) {
    return records(n, __builtin_va_arg_pack());
}

static inline __attribute__((always_inline)) int fmt(char *buf, size_t n, const char *f, ...) {
    return snprintf(buf, n, f, __builtin_va_arg_pack());
}

static inline __attribute__((always_inline)) int fmt64(char *buf, const char *f, ...) {
    return fmt(buf, 64, f, __builtin_va_arg_pack());
}

extern __inline __attribute__((__always_inline__, __gnu_inline__)) int
pack_snprintf(char *buf, size_t n, const char *f, ...) {
    if (__builtin_va_arg_pack_len() > 3)
        return -1;
    return snprintf(buf, n, f, __builtin_va_arg_pack());
}

int main(void) {
    char buf[64];
    if (count(3) != 300 || count(4, 1, 2.0, "x") != 403)
        return 1;
    if (fwd_sum(3, 10, 20, 30) != 60 || fwd_sum(0) != 0)
        return 2;
    if (fwd_dsum(2, 1.5, 2.25) != 3.75)
        return 3;
    if (fmt(buf, sizeof buf, "%d-%s-%.2f", 7, "ab", 0.5) != 9 || strcmp(buf, "7-ab-0.50"))
        return 4;
    if (fmt64(buf, "%c%c%d", 'h', 'i', 42) != 4 || strcmp(buf, "hi42"))
        return 5;
    if (fmt(buf, sizeof buf, "plain") != 5 || strcmp(buf, "plain"))
        return 6;
    float f = 1.25f;
    long long big = 1LL << 40;
    if (fmt(buf, sizeof buf, "%g %lld %d %d %d %d %d %d %d %d", f, big, 1, 2, 3, 4, 5, 6, 7, 8) < 0
        || strcmp(buf, "1.25 1099511627776 1 2 3 4 5 6 7 8"))
        return 7;
    struct P p = {3, 4};
    struct Q q = {1.0, 2.0, 2.0};
    if (fwd_records(0, p, q, 7) != 3457)
        return 8;
    if (pack_snprintf(buf, sizeof buf, "%d%d", 1, 2) != 2 || strcmp(buf, "12"))
        return 9;
    if (pack_snprintf(buf, sizeof buf, "%d", 1, 2, 3, 4) != -1)
        return 10;
    return 0;
}
