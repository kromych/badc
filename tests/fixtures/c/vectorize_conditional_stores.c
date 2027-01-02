// A loop that stores an element on a condition writes the elements that have
// the condition and no others, as another thread may write those (C17 5.1.2.4).
// Each result is compared with a loop whose index is volatile.

#include <math.h>
#include <stdio.h>
#include <string.h>

#define NOINLINE __attribute__((noinline))
#define MOST 40
#define ROOM (2 * MOST)

// `name` and `name_ref`, with the same body.
#define LOOP(name, T, ...)                                                     \
    NOINLINE void name(int n, T *x, T *y, T k) {                               \
        for (int i = 0; i < n; i++) { __VA_ARGS__ }                            \
        (void)k;                                                               \
    }                                                                          \
    NOINLINE void name##_ref(int n, T *x, T *y, T k) {                         \
        for (volatile int at = 0; at < n; at++) { int i = at; __VA_ARGS__ }    \
        (void)k;                                                               \
    }

LOOP(raise_f64, double, if (y[i] > x[i]) x[i] = y[i];)
LOOP(raise_f32, float, if (y[i] > x[i]) x[i] = y[i];)
LOOP(raise_i32, int, if (y[i] > x[i]) x[i] = y[i];)
LOOP(raise_u32, unsigned, if (y[i] > x[i]) x[i] = y[i];)
LOOP(raise_i64, long long, if (y[i] > x[i]) x[i] = y[i];)
LOOP(raise_u64, unsigned long long, if (y[i] > x[i]) x[i] = y[i];)
LOOP(raise_i16, short, if (y[i] > x[i]) x[i] = y[i];)
LOOP(unordered_f64, double, if (!(y[i] <= x[i])) x[i] = y[i];)
LOOP(unordered_f32, float, if (y[i] >= x[i]) ; else x[i] = k;)
LOOP(unequal_f64, double, if (y[i] != k) x[i] = y[i];)
LOOP(clamp_i32, int, if (x[i] > k) x[i] = k;)
LOOP(both_f64, double, if (y[i] < x[i]) { x[i] = y[i]; y[i] = k; })
LOOP(either_f32, float, if (y[i] < x[i]) x[i] = y[i]; else y[i] = k;)

// Each iteration stores the element, on one arm or ahead of the test.
LOOP(arms_i32, int, int v = x[i]; if (y[i] > v) x[i] = y[i]; else x[i] = v - 1;)
LOOP(arms_u8, unsigned char, unsigned char v = x[i]; if (y[i] > v) x[i] = 1; else x[i] = 2;)
LOOP(reset_f32, float, float v = y[i]; x[i] = 0; if (v > k) x[i] = v;)
LOOP(reset_i16, short, short v = y[i]; x[i] = k; if (v > 9) x[i] = v; y[i] = x[i];)

// Nothing says that `y[i]` may be read where the condition is false.
LOOP(guarded_i32, int, if (x[i] > 0) x[i] = y[i];)

// No other thread can have the address of `best`.
#define BEST(name, T, INDEX)                                                   \
    NOINLINE T name(int n, const T *y) {                                       \
        T best[MOST] = { 0 }, sum = 0;                                         \
        for (int row = 0; row < n; row++)                                      \
            for (INDEX i = 0; i < MOST; i++)                                   \
                if (y[row + i] > best[i]) best[i] = y[row + i];                \
        for (INDEX i = 0; i < MOST; i++) sum = sum * 3 + best[i];              \
        return sum;                                                            \
    }
BEST(best_u32, unsigned, int)
BEST(best_u32_ref, unsigned, volatile int)
BEST(best_u8, unsigned char, int)
BEST(best_u8_ref, unsigned char, volatile int)

static void *shown;
NOINLINE void show(void *p) { shown = p; }

// Another thread may write `best`, once its address is known.
NOINLINE int best_shown(int n, const int *y) {
    int best[MOST] = { 0 };
    show(best);
    for (int row = 0; row < n; row++)
        for (int i = 0; i < MOST; i++)
            if (y[row + i] > best[i]) best[i] = y[row + i];
    show(0);
    return best[0] + best[MOST - 1];
}

static const double numbers[] = {
    1, 7, 0.0, -0.0, 3, 12, 5, 9, -4, 100, 2, 8, 6, 5, 5,
};

static double number(int k, int is_floating) {
    if (is_floating && k % 11 == 3) return NAN;
    if (is_floating && k % 13 == 5) return k % 2 ? INFINITY : -INFINITY;
    return numbers[(unsigned)k * 7 % 15];
}

// The arrays are apart, or `y` is `shift` elements behind `x`.
#define CHECK(name, T, FLOATING)                                               \
    do {                                                                       \
        static T got[3 * ROOM], want[3 * ROOM];                                \
        for (int n = -1; n <= MOST; n++)                                       \
            for (int shift = -9; shift <= 10; shift++) {                       \
                for (int i = 0; i < 3 * ROOM; i++)                             \
                    got[i] = want[i] = (T)number(i + n * 3 + shift, FLOATING); \
                int y = shift == 10 ? 2 * ROOM : 10 + shift;                   \
                name(n, got + 10, got + y, (T)5);                              \
                name##_ref(n, want + 10, want + y, (T)5);                      \
                if (memcmp(got, want, sizeof got)) {                           \
                    printf(#name ": %d elements, shift %d\n", n, shift);       \
                    return 1;                                                  \
                }                                                              \
            }                                                                  \
    } while (0)

int main(void) {
    CHECK(raise_f64, double, 1);
    CHECK(raise_f32, float, 1);
    CHECK(raise_i32, int, 0);
    CHECK(raise_u32, unsigned, 0);
    CHECK(raise_i64, long long, 0);
    CHECK(raise_u64, unsigned long long, 0);
    CHECK(raise_i16, short, 0);
    CHECK(unordered_f64, double, 1);
    CHECK(unordered_f32, float, 1);
    CHECK(unequal_f64, double, 1);
    CHECK(clamp_i32, int, 0);
    CHECK(both_f64, double, 1);
    CHECK(either_f32, float, 1);
    CHECK(arms_i32, int, 0);
    CHECK(arms_u8, unsigned char, 0);
    CHECK(reset_f32, float, 1);
    CHECK(reset_i16, short, 0);
    CHECK(guarded_i32, int, 0);
    unsigned words[ROOM];
    unsigned char bytes[ROOM];
    int ints[ROOM];
    for (int i = 0; i < ROOM; i++) {
        words[i] = i * 2654435761u;
        bytes[i] = (unsigned char)(i * 37);
        ints[i] = i + 1;
    }
    for (int n = 0; n <= MOST; n++) {
        if (best_u32(n, words) != best_u32_ref(n, words)) return 2;
        if (best_u8(n, bytes) != best_u8_ref(n, bytes)) return 3;
    }
    return best_shown(MOST, ints) == MOST + ROOM - 1 ? 0 : 4;
}
