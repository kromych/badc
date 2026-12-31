/* Loops that end where one of several tests fails, and loops that step
   pointers to an end. What they compute, and where they stop, is that of one
   iteration at a time, whichever end comes first. */
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#define SIZE 80
#define NOINLINE __attribute__((noinline))
typedef unsigned long long word;

static double x[SIZE], y[SIZE], x_ref[SIZE];
static long long w[SIZE], w_ref[SIZE];
static unsigned u[SIZE];
static int failures;

static void check(const char *what, word a, word b, word got, word expected) {
    if (got == expected && !memcmp(x, x_ref, sizeof x) && !memcmp(w, w_ref, sizeof w)) return;
    printf("%s(%llu, %llu): %llu, expected %llu\n", what, a, b, got, expected);
    failures++;
}

static void fill(void) {
    for (int i = 0; i < SIZE; i++) {
        x[i] = x_ref[i] = i * 0.5;
        y[i] = 100 - i;
        w[i] = w_ref[i] = i * 3;
        u[i] = 0xf0000000u + (unsigned)i * 77;
    }
}

/* Either end may be the first. */
NOINLINE static word add_checked(double *to, const double *from, word n, word len) {
    word i;
    for (i = 0; i < n; i++) {
        if (i >= len) break;
        to[i] += from[i];
    }
    return i;
}

/* A test behind the write, for equality. */
NOINLINE static word scale_through(double *to, word n, word last) {
    word i;
    for (i = 0; i < n; i++) {
        to[i] *= 3;
        if (i == last) break;
    }
    return i;
}

/* Tests at offsets, one of which wraps where the loop starts at 0. */
NOINLINE static word neighbors(double *to, const double *from, word start, word n, word len) {
    for (word i = start; i < n; i++) {
        if (i - 1 >= len) return i;
        if (i + 1 >= len) return i + 1000;
        to[i] = from[i - 1] - from[i + 1];
    }
    return 5000;
}

/* Signed ends, with an index from below zero. */
NOINLINE static long long signed_ends(long long *to, long long start, long long n, long long end) {
    long long i;
    for (i = start; i < n; i++) {
        if (i >= end) break;
        to[i - start] += 5;
    }
    return i;
}

/* A sum, and where it stopped. */
NOINLINE static word sum_checked(const unsigned *from, word n, word len) {
    unsigned sum = 1;
    word i;
    for (i = 0; i < n; i++) {
        if (!(i < len)) break;
        sum += from[i];
    }
    return sum + (i << 32);
}

/* The distance is `n * 8` modulo 2^64. */
NOINLINE static word sum_words(uintptr_t p, word n) {
    uintptr_t end = p + (uintptr_t)(n << 3);
    word sum = 0;
    while (p != end) {
        sum += *(word *)p;
        p += 8;
    }
    return sum;
}

/* Two pointers, each with an end, and one that is read behind the loop. */
NOINLINE static word zipped(double *to, const double *from, word n, word len) {
    double *start = to, *end = to + n;
    const double *from_end = from + len;
    while (to != end) {
        if (from == from_end) break;
        *to++ += *from++;
    }
    return (word)(to - start);
}

NOINLINE static double *to_fixed_end(double *to) {
    for (double *end = to + 48; to != end; to++) *to += 1;
    return to;
}

int main(void) {
    static const word ends[] = { 0, 1, 2, 3, 4, 5, 7, 8, 9, 15, 16, 17, 31, 33, 48, SIZE - 2 };
    enum { COUNT = sizeof ends / sizeof *ends };
    for (int k = 0; k < COUNT * COUNT; k++) {
        word n = ends[k / COUNT], m = ends[k % COUNT], least = n < m ? n : m, sum;
        fill();
        for (word i = 0; i < least; i++) x_ref[i] += y[i];
        check("add_checked", n, m, add_checked(x, y, n, m), least);
        for (word i = 0; i < least; i++) x_ref[i] += y[i];
        check("zipped", n, m, zipped(x, y, n, m), least);
        for (word i = 0; i < n && i <= m; i++) x_ref[i] *= 3;
        check("scale_through", n, m, scale_through(x, n, m), least);

        word expected = 5000;
        for (word i = 1; i < n; i++) {
            if (i - 1 >= m || i + 1 >= m) {
                expected = i - 1 >= m ? i : i + 1000;
                break;
            }
            x_ref[i] = y[i - 1] - y[i + 1];
        }
        check("neighbors from 1", n, m, neighbors(x, y, 1, n, m), expected);
        check("neighbors from 0", n, m, neighbors(x, y, 0, n, m), n ? 0 : 5000);

        long long from = -(long long)(n / 2), to = (long long)(least / 2);
        for (long long i = from; i < to; i++) w_ref[i - from] += 5;
        check("signed_ends", n, m, (word)signed_ends(w, from, (long long)(n / 2), (long long)(m / 2)),
              (word)(from < to ? to : from));
        check("signed_ends below", n, m, (word)signed_ends(w, 3, (long long)n, LLONG_MIN), 3);

        sum = 1;
        for (word i = 0; i < least; i++) sum += u[i];
        check("sum_checked", n, m, sum_checked(u, n, m), (unsigned)sum + (least << 32));
        sum = 0;
        for (word i = 0; i < n; i++) sum += (word)w[i];
        check("sum_words", n, 0, sum_words((uintptr_t)w, n), sum);
        check("sum_words", n, 1, sum_words((uintptr_t)w, n + (5ull << 61)), sum);
    }
    fill();
    for (int i = 0; i < 48; i++) x_ref[i] += 1;
    check("to_fixed_end", 0, 0, (word)(to_fixed_end(x) - x), 48);
    return failures != 0;
}
