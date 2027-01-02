// A loop that computes each element of an array from the elements of others
// gives the same bits with vectors, also for NaN, infinities, and the signs of
// zeros. Each result is compared with a loop whose index is volatile.

#include <math.h>
#include <stdio.h>
#include <string.h>

#define NOINLINE __attribute__((noinline))
#define MOST 40

// `name` and `name_ref` store `__VA_ARGS__` to each element of `x`.
#define LOOP(name, T, FROM, ...)                                               \
    NOINLINE void name(int n, T *restrict x, const FROM *restrict y, T k) {    \
        for (int i = 0; i < n; i++) x[i] = __VA_ARGS__;                        \
        (void)k;                                                               \
    }                                                                          \
    NOINLINE void name##_ref(int n, T *restrict x, const FROM *restrict y, T k) { \
        for (volatile int at = 0; at < n; at++) {                              \
            int i = at;                                                        \
            x[i] = __VA_ARGS__;                                                \
        }                                                                      \
        (void)k;                                                               \
    }

// Of two zeros or where one is a NaN, `<` and `>` choose the second one.
LOOP(larger_f64, double, double, y[i] > x[i] ? y[i] : x[i])
LOOP(smaller_f64, double, double, y[i] < x[i] ? y[i] : x[i])
LOOP(other_f64, double, double, y[i] > x[i] ? x[i] : y[i])
LOOP(at_least_f64, double, double, y[i] >= x[i] ? y[i] : x[i])
LOOP(not_above_f64, double, double, !(y[i] > x[i]) ? y[i] : x[i])
LOOP(not_below_f64, double, double, !(y[i] <= x[i]) ? y[i] : x[i])
LOOP(equal_f64, double, double, y[i] == x[i] ? k : x[i])
LOOP(larger_f32, float, float, y[i] > x[i] ? y[i] : x[i])
LOOP(clamped_f32, float, float, y[i] < 0 ? 0 : y[i] > k ? k : y[i])
LOOP(larger_i32, int, int, y[i] > x[i] ? y[i] : x[i])
LOOP(larger_u32, unsigned, unsigned, x[i] > y[i] ? x[i] : y[i])
LOOP(smaller_i16, short, short, y[i] >= x[i] ? x[i] : y[i])
LOOP(smaller_u8, unsigned char, unsigned char, y[i] > 200 ? 200 : y[i])
LOOP(larger_i64, long long, long long, y[i] > x[i] ? y[i] : x[i])

static const double floating[] = {
    0.0, -0.0, 1, NAN, -1, INFINITY, 0.0, 7.5, -INFINITY, -0.0, 5, 1e-310, -3.25,
};
static const long long integers[] = {
    0, -1, 1, 5, 127, -128, 200, 255, 32767, -32768, 2147483647, -2147483647 - 1,
};

#define NUMBER_f(k) floating[(unsigned)(k) % 13]
#define NUMBER_i(k) integers[(unsigned)(k) % 12]

// Each number of `x` meets each of `y`.
#define CHECK(name, T, FROM, KIND)                                             \
    do {                                                                       \
        static T got[MOST + 1], want[MOST + 1];                                \
        static FROM from[MOST + 1];                                            \
        for (int n = -1; n <= MOST; n++)                                       \
            for (int shift = 0; shift < 13; shift++) {                         \
                for (int i = 0; i <= MOST; i++) {                              \
                    got[i] = want[i] = (T)NUMBER_##KIND(i);                    \
                    from[i] = (FROM)NUMBER_##KIND(i * 5 + shift);              \
                }                                                              \
                name(n, got, from, (T)5);                                      \
                name##_ref(n, want, from, (T)5);                               \
                if (memcmp(got, want, sizeof got)) {                           \
                    printf(#name ": %d elements, shift %d\n", n, shift);       \
                    return 1;                                                  \
                }                                                              \
            }                                                                  \
    } while (0)

int main(void) {
    CHECK(larger_f64, double, double, f);
    CHECK(smaller_f64, double, double, f);
    CHECK(other_f64, double, double, f);
    CHECK(at_least_f64, double, double, f);
    CHECK(not_above_f64, double, double, f);
    CHECK(not_below_f64, double, double, f);
    CHECK(equal_f64, double, double, f);
    CHECK(larger_f32, float, float, f);
    CHECK(clamped_f32, float, float, f);
    CHECK(larger_i32, int, int, i);
    CHECK(larger_u32, unsigned, unsigned, i);
    CHECK(smaller_i16, short, short, i);
    CHECK(smaller_u8, unsigned char, unsigned char, i);
    CHECK(larger_i64, long long, long long, i);
    return 0;
}
