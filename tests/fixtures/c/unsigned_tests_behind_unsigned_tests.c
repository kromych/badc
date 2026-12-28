/* Unsigned comparisons behind a branch on another one, of the same value, of
   the value plus or minus a constant, and of the two that the branch compared.
   Each gives what it gives for a copy that the compiler knows nothing of. */
#include <stdio.h>

#define NOINLINE __attribute__((noinline))
typedef unsigned long long word;

/* One bit per test. */
#define TESTS(x, y)                                                          \
    (((x) < 1) | ((x) != 0) << 1 | ((x) > 3) << 2 | ((x) >= 4) << 3          \
     | ((x) + 1 < (x)) << 4 | ((x) + 1 > (x)) << 5 | ((x) - 1 >= 3) << 6     \
     | ((x) - 4 < 10) << 7 | ((x) + 3 == 7) << 8 | ((x) <= (y)) << 9         \
     | ((x) != (y)) << 10 | ((y) != 0) << 11 | ((y) - 1 < (y)) << 12         \
     | ((x) == ~0ull) << 13 | ((long long)(x) < 0) << 14                     \
     | ((x) >> 63) << 15 | ((y) + 1 == 0) << 16)

#define BEHIND(name, condition)                                              \
    NOINLINE static word name(word x, word y) {                              \
        if (condition) return TESTS(x, y);                                   \
        return TESTS(x, y) | 1ull << 40;                                     \
    }                                                                        \
    NOINLINE static word name##_ref(word x, word y) {                        \
        volatile word a = x, b = y;                                          \
        word bits = TESTS(a, b);                                             \
        return (condition) ? bits : bits | 1ull << 40;                       \
    }

BEHIND(at_least_4, x >= 4)
BEHIND(above_3, x > 3)
BEHIND(below_4, x < 4)
BEHIND(above_a_negative, x > (word)-3)
BEHIND(at_least_2_63, x >= 1ull << 63)
BEHIND(less, x < y)
BEHIND(at_most, x <= y)
BEHIND(equal, x == y)
BEHIND(not_zero, x)
BEHIND(not_all_ones, x != ~0ull)
BEHIND(next_not_zero, x + 1)
BEHIND(signed_less, (long long)x < (long long)y)

/* The bound outlives neither a write to what it was read from ... */
static word shared;
NOINLINE static void set(word v) { shared = v; }
NOINLINE static int reread(word v) {
    if (shared < 4) return 0;
    int first = shared < 2;
    set(v);
    return first * 2 + (shared < 2);
}

/* ... nor a step of the loop that it holds in. */
NOINLINE static int count_down(word n) {
    int steps = 0;
    while (n >= 4) {
        n -= 3;
        steps += n < 4 ? 100 : 1;
    }
    return steps;
}

int main(void) {
    static const word values[] = { 0, 1, 2, 3, 4, 5, 6, 13, 14, 15, 1ull << 31, 1ull << 32,
                                   (1ull << 63) - 1, 1ull << 63, (1ull << 63) + 1,
                                   (word)-5, (word)-4, (word)-3, (word)-2, (word)-1 };
    static const struct { const char *name; word (*f)(word, word), (*ref)(word, word); } all[] = {
#define ROW(name) { #name, name, name##_ref }
        ROW(at_least_4), ROW(above_3), ROW(below_4), ROW(above_a_negative), ROW(at_least_2_63), ROW(less),
        ROW(at_most), ROW(equal), ROW(not_zero), ROW(not_all_ones), ROW(next_not_zero), ROW(signed_less),
    };
    enum { VALUES = sizeof values / sizeof *values, ALL = sizeof all / sizeof *all };
    int failures = 0;
    for (int f = 0; f < ALL; f++)
        for (int i = 0; i < VALUES * VALUES; i++) {
            word x = values[i / VALUES], y = values[i % VALUES];
            word got = all[f].f(x, y), expected = all[f].ref(x, y);
            if (got != expected) {
                printf("%s(%llu, %llu): %llx, expected %llx\n", all[f].name, x, y, got, expected);
                failures++;
            }
        }
    shared = 4;
    if (reread(1) != 1) failures++, puts("reread");
    if (count_down(20) != 105 || count_down((word)3) != 0) failures++, printf("count_down %d\n", count_down(20));
    return failures != 0;
}
