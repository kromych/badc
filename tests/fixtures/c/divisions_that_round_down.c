/* Quotients that round down and remainders with the divisor's sign, written
   with corrections of the operators, which truncate. */
#include <limits.h>
#include <stdio.h>

#define DOWN(type, name, d)                                                   \
    __attribute__((noinline)) type div_##name(type n) {                       \
        type q = n / (d), r = n % (d);                                        \
        return q - ((r != 0) & ((r ^ (d)) < 0));                              \
    }                                                                         \
    __attribute__((noinline)) type mod_##name(type n) {                       \
        type r = n % (d);                                                     \
        return r + (-(type)((r != 0) & ((r ^ (d)) < 0)) & (d));               \
    }                                                                         \
    __attribute__((noinline)) type pos_##name(type n) {                       \
        type r = n % (d);                                                     \
        return r < 0 ? r + (d) : r;                                           \
    }                                                                         \
    static int check_##name(type n) {                                         \
        type q = div_##name(n), r = mod_##name(n), p = pos_##name(n);         \
        type t = n % (d);                                                     \
        int down = t != 0 && (t < 0) != ((d) < 0);                            \
        if (q == n / (d) - down && r == t + (down ? (d) : 0)                  \
            && p == (t < 0 ? t + (d) : t)) return 0;                          \
        printf(#name " %lld: %lld %lld %lld\n", (long long)n, (long long)q,   \
               (long long)r, (long long)p);                                   \
        return 1;                                                             \
    }

DOWN(int, i1, 1)
DOWN(int, i2, 2)
DOWN(int, i8, 8)
DOWN(int, i10, 10)
DOWN(int, i30, 1 << 30)
DOWN(int, im8, -8)
DOWN(int, im10, -10)
DOWN(long long, l2, 2LL)
DOWN(long long, l4096, 4096LL)
DOWN(long long, l62, 1LL << 62)
DOWN(long long, l1000, 1000LL)
DOWN(long long, lm16, -16LL)

int main(void) {
    static const int ints[] = { INT_MIN, INT_MIN + 1, INT_MIN + 9, -(1 << 30) - 1,
                                -(1 << 30), INT_MAX, INT_MAX - 7, 1 << 30 };
    static const long long longs[] = { LLONG_MIN, LLONG_MIN + 1, LLONG_MIN + 4097, -(1LL << 62) - 1,
                                       -(1LL << 62), LLONG_MAX, INT_MIN, 1LL << 62, 1LL << 32 };
    int bad = 0;
    for (int k = -45; k < 45 + (int)(sizeof ints / sizeof *ints); k++) {
        int n = k < 45 ? k : ints[k - 45];
        bad += check_i1(n) + check_i2(n) + check_i8(n) + check_i10(n) + check_i30(n);
        bad += check_im8(n) + check_im10(n);
    }
    for (int k = -45; k < 45 + (int)(sizeof longs / sizeof *longs); k++) {
        long long n = k < 45 ? k * 997LL : longs[k - 45];
        bad += check_l2(n) + check_l4096(n) + check_l62(n) + check_l1000(n) + check_lm16(n);
    }
    return bad != 0;
}
