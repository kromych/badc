// A loop over every other element reads nothing behind the last one that it
// needs, which may be the last of a page with no other behind it. The result
// is the one of a loop in order where the arrays overlap.

#include <stdio.h>
#include <sys/mman.h>
#include <unistd.h>

#define NOINLINE __attribute__((noinline))
#define MOST 70

static long page;

// The end of two pages in front of one that may not be accessed.
static char *ending(void) {
    char *p = mmap(0, 3 * page, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (p == MAP_FAILED || mprotect(p + 2 * page, page, PROT_NONE)) return 0;
    return p + 2 * page;
}

#define TYPE(name, T)                                                          \
    struct pair_##name { T re, im; };                                          \
    NOINLINE void even_##name(T *a, const T *b, int n) {                       \
        for (int i = 0; i < n; i++) a[i] = b[2 * i];                           \
    }                                                                          \
    NOINLINE void odd_##name(T *restrict a, const T *restrict b, int from, int to) { \
        for (int i = from; i < to; i++) a[i] = b[2 * i + 1];                   \
    }                                                                          \
    NOINLINE void both_##name(T *a, const struct pair_##name *b, long n) {     \
        for (long i = 0; i < n; i++) a[i] = b[i].re * b[i].im;                 \
    }                                                                          \
    /* The elements b[i] end ahead of those of b[2 * i]. */                    \
    NOINLINE void mixed_##name(T *a, const T *b, long n) {                     \
        for (long i = 0; i < n; i++) a[i] = b[i] + b[2 * i];                   \
    }                                                                          \
    NOINLINE void one_##name(T *a, const T *b, long i) {                       \
        *(volatile T *)&a[i] = b[i] + b[2 * i];                                \
    }                                                                          \
    static int check_##name(void) {                                            \
        T *end = (T *)ending(), *to = (T *)ending() - MOST;                    \
        static T x[4 * MOST], y[4 * MOST];                                     \
        if (!end) return 1;                                                    \
        for (int i = 1; i <= 2 * MOST; i++) end[-i] = (T)(i * 7 % 11);         \
        for (int n = 1; n <= MOST; n++) {                                      \
            const T *b = end - (2 * n - 1);                                    \
            even_##name(to + MOST - n, b, n);                                  \
            for (int i = 0; i < n; i++)                                        \
                if (to[MOST - n + i] != b[2 * i]) return 2;                    \
            b = end - 2 * n;                                                   \
            for (int from = 0; from < 3 && from < n; from++) {                 \
                for (int i = 0; i < MOST; i++) to[i] = 99;                     \
                odd_##name(to + MOST - n, b, from, n);                         \
                for (int i = 0; i < n; i++)                                    \
                    if (to[MOST - n + i] != (i < from ? 99 : b[2 * i + 1])) return 3; \
            }                                                                  \
            both_##name(to, (const struct pair_##name *)b, n);                 \
            for (int i = 0; i < n; i++)                                        \
                if (to[i] != (T)(b[2 * i] * b[2 * i + 1])) return 4;           \
        }                                                                      \
        for (int at = 0; at <= 2 * MOST; at++) {                               \
            for (int i = 0; i < 4 * MOST; i++) x[i] = y[i] = (T)(i * 5 % 13);  \
            mixed_##name(x + at, x + 8, MOST);                                 \
            for (long i = 0; i < MOST; i++) one_##name(y + at, y + 8, i);      \
            for (int i = 0; i < 4 * MOST; i++)                                 \
                if (x[i] != y[i]) return 5;                                    \
        }                                                                      \
        return 0;                                                              \
    }

TYPE(f64, double)
TYPE(f32, float)
TYPE(i64, long long)
TYPE(i32, int)
TYPE(i16, short)
TYPE(i8, signed char)

int main(void) {
    page = sysconf(_SC_PAGESIZE);
    int f64 = check_f64(), f32 = check_f32(), i64 = check_i64();
    int i32 = check_i32(), i16 = check_i16(), i8 = check_i8();
    if (f64 | f32 | i64 | i32 | i16 | i8) printf("%d %d %d %d %d %d\n", f64, f32, i64, i32, i16, i8);
    return f64 | f32 | i64 | i32 | i16 | i8;
}
