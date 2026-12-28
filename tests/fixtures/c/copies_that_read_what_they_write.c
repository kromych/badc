/* A copy whose source and destination overlap reads bytes that it writes, so
   a store ahead of it that fills them stays, as does one that a pointer to an
   over-aligned object may read or write in between. */
#include <stdio.h>
#include <string.h>

#define NOINLINE __attribute__((noinline))
struct two { long long a, b; };
struct three { long long v[3]; };

/* One element takes the value of the next, member by member and as a whole. */
NOINLINE static long long next_element(struct two *p, long long x) {
    p[0].a = p[0].b = -1;
    p[1].a = x;
    p[1].b = x + 1;
    *p = *(p + 1);
    p[1].a = p[1].b = 0;
    return p[0].a * 100 + p[0].b;
}

/* The bytes of the first two elements are written and read by one copy. */
NOINLINE static void down(long long *p, long long x) {
    p[0] = x;
    p[1] = x + 1;
    p[2] = x + 2;
    p[3] = x + 3;
    memmove(p, p + 1, 3 * sizeof *p);
}

NOINLINE static void up(long long *p, long long x) {
    p[0] = x;
    p[1] = x + 1;
    p[2] = x + 2;
    p[3] = 7;
    memmove(p + 1, p, 3 * sizeof *p);
}

/* A local array, where the bytes of the source are known at every subscript. */
NOINLINE static long long local_array(int i, long long x) {
    long long a[6] = { 0 };
    a[2] = x;
    a[3] = x + 1;
    a[4] = x + 2;
    memmove(a + 1, a + 2, sizeof(struct three));
    a[4] = 0;
    return a[i] + a[i + 1] * 10 + a[i + 2] * 100;
}

/* Whether `p` leads to `a` is only known when the function runs. */
NOINLINE static long long over_aligned(int in_a, long long x) {
    _Alignas(64) long long a[4] = { 1, 2, 3, 4 };
    _Alignas(64) struct { char c; _Alignas(32) long long v[4]; } b = { 5, { 6, 7, 8, 9 } };
    long long *p = in_a ? a : b.v;
    a[1] = x;
    long long before = p[1];
    a[1] = x + 1;
    b.v[1] = x + 2;
    p[1] = x + 3;
    long long after = a[1] * 100 + b.v[1];
    a[1] = b.v[1] = 0;
    return before * 10000 + after + p[1] + (p[2] - (in_a ? 3 : 8));
}

int main(void) {
    int bad = 0;
    struct two pair[2];
    if (next_element(pair, 3) != 304) bad = 1, puts("next_element");
    long long v[4];
    down(v, 10);
    if (v[0] != 11 || v[1] != 12 || v[2] != 13 || v[3] != 13) bad = 1, printf("down %lld %lld %lld %lld\n", v[0], v[1], v[2], v[3]);
    up(v, 10);
    if (v[0] != 10 || v[1] != 10 || v[2] != 11 || v[3] != 12) bad = 1, printf("up %lld %lld %lld %lld\n", v[0], v[1], v[2], v[3]);
    if (local_array(1, 2) != 432) bad = 1, printf("local_array %lld\n", local_array(1, 2));
    if (over_aligned(1, 10) != 101312) bad = 1, printf("in a: %lld\n", over_aligned(1, 10));
    if (over_aligned(0, 10) != 71113) bad = 1, printf("in b: %lld\n", over_aligned(0, 10));
    return bad;
}
