// A 32-bit subscript that rises with the index can wrap: an unsigned sum is
// modulo 2^32 (C17 6.2.5p9), and gcc and clang define its conversion to `int`
// (6.3.1.3p3) likewise. The bytes ahead of the wrap and behind it are 4 GiB
// apart, so a loop of vectors has to stop ahead of the wrap.

#include <stdio.h>
#include <string.h>

typedef unsigned char byte;

#define N 200
#define GIB4 (1ULL << 32)

__attribute__((noinline)) void add_u(unsigned n, unsigned j, unsigned k, byte *z, const byte *x) {
    for (unsigned i = 0; i < n; i++) z[i + j] += x[i + k];
}

__attribute__((noinline)) void add_s(int n, unsigned j, unsigned k, byte *z, const byte *x) {
    for (int i = 0; i < n; i++) z[(int)(i + j)] += x[(int)(i + k)];
}

__attribute__((noinline)) void add_from(unsigned from, unsigned n, unsigned j, byte *z,
                                        const byte *x) {
    for (unsigned i = from; i < n; i++) z[i + j] += x[i];
}

__attribute__((noinline)) unsigned sum_long(long long n, unsigned k, const byte *x) {
    unsigned sum = 0;
    for (long long i = 0; i < n; i++) sum += x[(unsigned)i + k];
    return sum;
}

__attribute__((noinline)) void down_one(unsigned n, unsigned j, byte *z) {
    for (unsigned i = 0; i < n; i++) z[i + j] = z[i + j + 1];
}

__attribute__((noinline)) void up_one(unsigned n, unsigned j, byte *z) {
    for (unsigned i = 0; i < n; i++) z[i + j + 1] = z[i + j];
}

// The bytes ahead of a wrap and those behind it.
static byte *low, *high;

static byte *at(unsigned subscript) {
    return subscript < GIB4 / 2 ? low + subscript : high + subscript;
}

static unsigned char before[4 * N], after[4 * N];

static void fill(unsigned from) {
    for (unsigned i = 0; i < 4 * N; i++) before[i] = *at(from + i) = (byte)(i * 7 + (i >> 3));
}

static int differs(unsigned from) {
    for (unsigned i = 0; i < 4 * N; i++) after[i] = *at(from + i);
    return memcmp(before, after, sizeof after) != 0;
}

static int check(unsigned cut, byte *zero, byte *middle) {
    // The subscript wraps after `cut` iterations.
    unsigned j = 0u - cut, k = j + 2 * N, sum = 0;
    fill(j);
    add_u(N, j, k, zero, zero);
    for (int i = 0; i < N; i++) before[i] += before[i + 2 * N];
    if (differs(j)) return 1;
    add_u(N, k, j, zero, zero);
    for (int i = 0; i < N; i++) before[i + 2 * N] += before[i];
    if (differs(j)) return 2;
    if (cut >= 3) {
        add_from(3, N, k, zero, zero);
        for (int i = 3; i < N; i++) before[i + 2 * N] += before[i + cut];
        if (differs(j)) return 3;
    }
    for (int i = 0; i < 4 * N; i++) sum += before[i];
    if (sum_long(4 * N, j, zero) != sum) return 4;
    down_one(N, j, zero);
    for (int i = 0; i < N; i++) before[i] = before[i + 1];
    if (differs(j)) return 5;
    up_one(N, j, zero);
    for (int i = 0; i < N; i++) before[i + 1] = before[i];
    if (differs(j)) return 6;

    // `middle` is 2^31 bytes behind the start of the low ones.
    unsigned half = 1u << 31;
    fill(j);
    add_s(N, half + j, half + k, middle, middle);
    for (int i = 0; i < N; i++) before[i] += before[i + 2 * N];
    if (differs(j)) return 7;
    return 0;
}

#if (defined(__APPLE__) || defined(__linux__)) && __SIZEOF_POINTER__ == 8
#include <sys/mman.h>

int main(void) {
    static const unsigned cuts[] = {0, 1, 3, 15, 16, 31, 33, 64, 65, 100, 127, 128, 199, 200, 500};
    unsigned long long side = 1 << 16;
    byte *all = mmap(0, GIB4 + side, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0);
    if (all == MAP_FAILED) return 0;
    if (mprotect(all, side, PROT_READ | PROT_WRITE) != 0) return 11;
    if (mprotect(all + GIB4 - side, 2 * side, PROT_READ | PROT_WRITE) != 0) return 12;
    low = high = all;
    for (unsigned i = 0; i < sizeof cuts / sizeof *cuts; i++) {
        int bad = check(cuts[i], all, all + GIB4 / 2);
        if (bad) {
            printf("cut %u: %d\n", cuts[i], bad);
            return bad;
        }
    }
    return 0;
}
#else
static byte all[8 * N];

int main(void) {
    low = all;
    return check(0, all, all + GIB4 / 2);
}
#endif
