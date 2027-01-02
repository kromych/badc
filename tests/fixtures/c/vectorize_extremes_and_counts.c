// The largest and the smallest integer of an array are the same in any order,
// whatever the value is that the search starts with, which may be out of the
// range of the elements. So is the number of elements with a property, which
// wraps in the type of the counter. Each result is compared with a loop whose index is
// volatile.

#include <stdio.h>

#define NOINLINE __attribute__((noinline))
#define MOST 70

// `name` and `name_ref` start with `m` and take one step for each element.
#define LOOP(name, M, T, ...)                                                  \
    NOINLINE M name(int n, const T *a, M m) {                                  \
        for (int i = 0; i < n; i++) { __VA_ARGS__ }                            \
        return m;                                                              \
    }                                                                          \
    NOINLINE M name##_ref(int n, const T *a, M m) {                            \
        for (volatile int at = 0; at < n; at++) { int i = at; __VA_ARGS__ }    \
        return m;                                                              \
    }

#define EACH(X)                                                                \
    X(i8, signed char) X(u8, unsigned char) X(i16, short) X(u16, unsigned short) \
    X(i32, int) X(u32, unsigned) X(i64, long long) X(u64, unsigned long long)

#define EXTREMES(name, T)                                                      \
    LOOP(largest_##name, T, T, if (a[i] > m) m = a[i];)                        \
    LOOP(smallest_##name, T, T, if (a[i] < m) m = a[i];)                       \
    LOOP(last_largest_##name, T, T, if (m <= a[i]) m = a[i];)                  \
    LOOP(chosen_smallest_##name, T, T, m = a[i] >= m ? m : a[i];)
EACH(EXTREMES)

// The start is of a wider type than the elements.
LOOP(largest_i32_of_i16, int, short, if (a[i] > m) m = a[i];)
LOOP(smallest_i32_of_u8, int, unsigned char, if (a[i] < m) m = a[i];)
LOOP(largest_i64_of_i32, long long, int, if (a[i] > m) m = a[i];)

#define COUNTS(name, T)                                                        \
    LOOP(above_##name, unsigned, T, m += a[i] > 3;)                            \
    LOOP(upto_##name, unsigned, T, if (a[i] <= 3) m++;)                        \
    LOOP(above_int_##name, int, T, m += a[i] > 3;)                             \
    LOOP(upto_int_##name, int, T, if (!(a[i] > 3)) m++;)                       \
    LOOP(above_long_##name, unsigned long long, T, m += a[i] > 3;)             \
    LOOP(upto_long_##name, unsigned long long, T, if (a[i] <= 3) m++;)         \
    LOOP(above_short_##name, unsigned short, T, if (a[i] > 3) m++;)            \
    LOOP(above_char_##name, signed char, T, m += a[i] > 3;)
EACH(COUNTS)
COUNTS(f32, float)
COUNTS(f64, double)

// The quotient of two zeros is a NaN, which is neither.
LOOP(zeros_f32, int, float, m += !(a[i] / a[i] >= 1);)
LOOP(zeros_f64, int, double, if (!(a[i] / a[i] >= 1)) m++;)
LOOP(nonzeros_i32, int, int, if (a[i]) m++;)
LOOP(pairs_i32, int, int, m += a[i] < a[n - 1 - i];)
LOOP(twos_i32, int, int, if (a[i] > 3) m += 2;)
LOOP(below_start_i32, int, int, if (a[i] < m) m++;)

// 2^32 elements and more overflow a count of 32 bits, unless the counter does.
NOINLINE unsigned long long wide_count(unsigned long long n, const int *a, unsigned long long m) {
    for (unsigned long long i = 0; i < n; i++) m += a[i] > 3;
    return m;
}
NOINLINE unsigned low_count(unsigned long long n, const int *a, unsigned m) {
    for (unsigned long long i = 0; i < n; i++) m += a[i] > 3;
    return m;
}

// Neither is one of the two extremes.
LOOP(last_unequal_i32, int, int, if (a[i] != m) m = a[i];)
LOOP(half_largest_i32, int, int, if (a[i] > m) m = a[i] / 2;)

NOINLINE int range_i32(int n, const int *a) {
    int low = a[0], high = a[0];
    for (int i = 1; i < n; i++) {
        if (a[i] < low) low = a[i];
        if (a[i] > high) high = a[i];
    }
    return high - low;
}

// `high` is read before the end of the loop.
NOINLINE int highs_i32(int n, const int *a, int *out) {
    int high = -1000;
    for (int i = 0; i < n; i++) {
        if (a[i] > high) high = a[i];
        out[i] = high;
    }
    return high;
}

// An element with the condition also says where it is.
NOINLINE int where_i32(int n, const int *a) {
    int high = -1000, at = -1;
    for (int i = 0; i < n; i++)
        if (a[i] > high) { high = a[i]; at = i; }
    return at;
}

static const long long starts[] = {
    0, -1, 1, 77, -100, 127, 255, -32769, 40000, 0x7fffffffLL, -0x7fffffffLL - 1, 1LL << 33,
};

static unsigned long long next(void) {
    static unsigned long long seed = 1;
    seed = seed * 6364136223846793005u + 1442695040888963407u;
    return seed >> 21;
}

#define CHECK(name, M, T) CHECK_FROM(name, M, T, (M)starts[s])
#define CHECK_FROM(name, M, T, START)                                          \
    do {                                                                       \
        T a[MOST];                                                             \
        for (int n = -1; n <= MOST; n++)                                       \
            for (int s = 0; s < 12; s++) {                                     \
                int wide = s & 1 ? 200 : 0;                                    \
                for (int i = 0; i < MOST; i++)                                 \
                    a[i] = (T)(wide ? (long long)(next() % wide) - 100         \
                                    : (long long)(next() << 20 ^ next()));     \
                M start = START;                                               \
                M got = name(n, a, start), want = name##_ref(n, a, start);     \
                if (got != want) {                                             \
                    printf(#name ": %d elements, start %lld: %lld, not %lld\n", n, \
                           (long long)start, (long long)got, (long long)want);        \
                    return 1;                                                  \
                }                                                              \
            }                                                                  \
    } while (0)

#define CHECK_EXTREMES(name, T)                                                \
    CHECK(largest_##name, T, T);                                               \
    CHECK(smallest_##name, T, T);                                              \
    CHECK(last_largest_##name, T, T);                                          \
    CHECK(chosen_smallest_##name, T, T);

// A signed counter does not overflow.
#define CHECK_COUNTS(name, T)                                                  \
    CHECK(above_##name, unsigned, T);                                          \
    CHECK(upto_##name, unsigned, T);                                           \
    CHECK_FROM(above_int_##name, int, T, (int)(starts[s] / 2));                \
    CHECK_FROM(upto_int_##name, int, T, (int)(starts[s] / 2));                 \
    CHECK(above_long_##name, unsigned long long, T);                           \
    CHECK(upto_long_##name, unsigned long long, T);                            \
    CHECK(above_short_##name, unsigned short, T);                              \
    CHECK(above_char_##name, signed char, T);

int main(void) {
    EACH(CHECK_EXTREMES)
    EACH(CHECK_COUNTS)
    CHECK_COUNTS(f32, float)
    CHECK_COUNTS(f64, double)
    CHECK_FROM(zeros_f32, int, float, s);
    CHECK_FROM(zeros_f64, int, double, s);
    CHECK_FROM(nonzeros_i32, int, int, s);
    CHECK_FROM(pairs_i32, int, int, s);
    CHECK_FROM(twos_i32, int, int, s);
    CHECK_FROM(below_start_i32, int, int, s);
    CHECK(largest_i32_of_i16, int, short);
    CHECK(smallest_i32_of_u8, int, unsigned char);
    CHECK(largest_i64_of_i32, long long, int);
    CHECK(last_unequal_i32, int, int);
    CHECK(half_largest_i32, int, int);

    int a[MOST], out[MOST];
    for (int i = 0; i < MOST; i++) a[i] = (i * 37 + 11) % 101 - 50;
    for (int n = 1; n <= MOST; n++) {
        int low = a[0], high = a[0], at = 0;
        highs_i32(n, a, out);
        for (volatile int j = 0; j < n; j++) {
            int i = j;
            if (a[i] < low) low = a[i];
            if (a[i] > high) { high = a[i]; at = i; }
            if (out[i] != high) return 2;
        }
        if (range_i32(n, a) != high - low) return 3;
        if (where_i32(n, a) != at) return 4;
        unsigned long long start = 0xfffffffeu, above = above_long_i32_ref(n, a, start);
        if (wide_count(n, a, start) != above) return 5;
        if (low_count(n, a, (unsigned)start) != (unsigned)above) return 6;
    }
    return 0;
}
