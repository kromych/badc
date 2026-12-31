/* A bound that is the smaller of two values, tested against either of them,
   and loops whose next test compares what the last one compared, computed
   anew: by an extension of the counter, or behind a computed goto. */
#include <stdio.h>

#define NOINLINE __attribute__((noinline))
#define MIN(a, b) ((a) < (b) ? (a) : (b))
#define MAX(a, b) ((a) > (b) ? (a) : (b))

static int traps;
static void trap(void) { traps++; }

/* Neither test of the clamped length can fail. */
NOINLINE static long prefix(const int *p, unsigned long n, unsigned long at, unsigned long most) {
    long sum = 0;
    unsigned long from = MIN(at, n);
    if (from > n) trap();
    unsigned long length = MIN(most, n - from);
    if (length > n - from) trap();
    for (unsigned long i = 0; i < length; i++) sum += p[from + i];
    return sum;
}

/* Tests in the other order, and of the low words. */
NOINLINE static int mixed(long a, long b) {
    long low = MIN(a, b), high = MAX(a, b);
    int bits = (unsigned long)low <= (unsigned long)b;
    bits |= (low <= b) << 1 | (high >= a) << 2 | (low < b) << 3 | (high != a) << 4;
    if ((int)low <= (int)b) bits |= 32;
    if ((unsigned)high >= (unsigned)a) bits |= 64;
    return bits;
}
NOINLINE static int mixed_ref(volatile long a, volatile long b) {
    volatile long low = a < b ? a : b, high = a > b ? a : b;
    int bits = (unsigned long)low <= (unsigned long)b;
    bits |= (low <= b) << 1 | (high >= a) << 2 | (low < b) << 3 | (high != a) << 4;
    if ((int)low <= (int)b) bits |= 32;
    if ((unsigned)high >= (unsigned)a) bits |= 64;
    return bits;
}

NOINLINE static int steps(int n) {
    void *labels[2] = { &&even, &&odd };
    int sum = 0;
    short i = 0;
next:
    if (i >= n) return sum;
    goto *labels[i & 1];
even:
    sum += 2;
    i++;
    goto next;
odd:
    sum += 1;
    i++;
    goto next;
}

NOINLINE static int narrow_counter(int n, const signed char *keep) {
    int seen = 0;
    for (signed char i = 0; i < n; i++) {
        if (keep[i]) continue;
        seen = seen * 2 + 1;
    }
    return seen;
}

int main(void) {
    static const int values[] = { 1, 2, 4, 8, 16, 32, 64, 128 };
    static const long at[] = { 0, 1, -1, 5, 1L << 31, 1L << 32, (1L << 32) + 5, -(1L << 31), 1L << 62, -(1L << 62) };
    enum { N = sizeof at / sizeof *at };
    int failures = 0;
    if (prefix(values, 8, 2, 3) != 28 || prefix(values, 8, 6, 9) != 192 || prefix(values, 8, 9, 1) != 0)
        failures++, puts("prefix");
    if (traps) failures++, puts("trap");
    for (int i = 0; i < N * N; i++) {
        long a = at[i / N], b = at[i % N];
        if (mixed(a, b) != mixed_ref(a, b)) failures++, printf("mixed(%ld, %ld): %x\n", a, b, mixed(a, b));
    }
    for (int n = 0; n < 6; n++)
        if (steps(n) != n + (n + 1) / 2) failures++, printf("steps(%d): %d\n", n, steps(n));
    static const signed char keep[] = { 0, 1, 0, 0, 1 };
    if (narrow_counter(5, keep) != 7 || narrow_counter(0, keep) != 0) failures++, puts("narrow");
    return failures != 0;
}
