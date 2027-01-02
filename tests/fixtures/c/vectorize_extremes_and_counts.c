// The largest and the smallest integer of an array are the same in any order,
// whatever the value is that the search starts with, which may be out of the
// range of the elements. Each result is compared with a loop whose index is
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

#define CHECK(name, M, T)                                                      \
    do {                                                                       \
        T a[MOST];                                                             \
        for (int n = -1; n <= MOST; n++)                                       \
            for (int s = 0; s < 12; s++) {                                     \
                int wide = s & 1 ? 200 : 0;                                    \
                for (int i = 0; i < MOST; i++)                                 \
                    a[i] = (T)(wide ? next() % wide - 100 : next() << 20 ^ next()); \
                M got = name(n, a, (M)starts[s]), want = name##_ref(n, a, (M)starts[s]); \
                if (got != want) {                                             \
                    printf(#name ": %d elements, start %lld: %lld, not %lld\n", n, \
                           starts[s], (long long)got, (long long)want);        \
                    return 1;                                                  \
                }                                                              \
            }                                                                  \
    } while (0)

#define CHECK_EXTREMES(name, T)                                                \
    CHECK(largest_##name, T, T);                                               \
    CHECK(smallest_##name, T, T);                                              \
    CHECK(last_largest_##name, T, T);                                          \
    CHECK(chosen_smallest_##name, T, T);

int main(void) {
    EACH(CHECK_EXTREMES)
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
    }
    return 0;
}
