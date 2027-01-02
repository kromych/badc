// Under FENV_ACCESS an operation on a condition raises nothing for an element
// whose condition is false (C17 7.6.1, F.8.1), and the ones without a condition
// raise what theirs do.

#include <fenv.h>
#include <math.h>
#pragma STDC FENV_ACCESS ON

#define NOINLINE __attribute__((noinline))
#define MOST 40

#define TYPE(name, T, ROOT)                                                    \
    NOINLINE void root_##name(T *a, const T *b, int n) {                       \
        for (int i = 0; i < n; i++)                                            \
            if (b[i] >= 0) a[i] = ROOT(b[i]);                                  \
    }                                                                          \
    NOINLINE void chosen_##name(T *a, const T *b, int n) {                     \
        for (int i = 0; i < n; i++) a[i] = b[i] >= 0 ? ROOT(b[i]) : 1;         \
    }                                                                          \
    NOINLINE void share_##name(T *a, const T *b, int n) {                      \
        for (int i = 0; i < n; i++)                                            \
            if (b[i] != 0) a[i] = 4 / b[i];                                    \
    }                                                                          \
    NOINLINE T local_##name(const T *b, int n) {                               \
        T v[MOST] = {0}, sum = 0;                                              \
        for (int i = 0; i < n; i++)                                            \
            if (b[i] != 0) v[i] = 4 / b[i];                                    \
        for (int i = 0; i < MOST; i++) sum += v[i];                            \
        return sum;                                                            \
    }                                                                          \
    NOINLINE void shares_##name(T *a, const T *b, int n) {                     \
        for (int i = 0; i < n; i++) a[i] = 4 / b[i];                           \
    }                                                                          \
    NOINLINE void roots_##name(T *a, const T *b, int n) {                      \
        for (int i = 0; i < n; i++) a[i] = ROOT(b[i]);                         \
    }                                                                          \
    static int check_##name(void) {                                            \
        static T a[MOST], roots[MOST], shares[MOST];                           \
        for (int i = 0; i < MOST; i++) {                                       \
            roots[i] = i % 3 ? 4 : -4;                                         \
            shares[i] = i % 3 ? 2 : 0;                                         \
        }                                                                      \
        for (int n = 1; n <= MOST; n++) {                                      \
            feclearexcept(FE_ALL_EXCEPT);                                      \
            root_##name(a, roots, n);                                          \
            chosen_##name(a, roots, n);                                        \
            if (fetestexcept(FE_INVALID)) return 1;                            \
            share_##name(a, shares, n);                                        \
            if (local_##name(shares, n) != 2 * (n - (n + 2) / 3)) return 2;    \
            if (fetestexcept(FE_DIVBYZERO)) return 3;                          \
            shares_##name(a, shares, n);                                       \
            if (!fetestexcept(FE_DIVBYZERO)) return 4;                         \
            roots_##name(a, roots, n);                                         \
            if (!fetestexcept(FE_INVALID)) return 5;                           \
        }                                                                      \
        return 0;                                                              \
    }

TYPE(f64, double, sqrt)
TYPE(f32, float, sqrtf)

int main(void) {
    int f64 = check_f64(), f32 = check_f32();
    return f64 ? f64 : f32 ? 10 + f32 : 0;
}
