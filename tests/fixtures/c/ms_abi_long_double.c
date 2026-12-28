// A `long double` of more than eight bytes under the Microsoft x64
// convention, which `__attribute__((ms_abi))` selects on x86-64: it is
// passed by reference to a copy that the caller makes, and returned through
// the hidden pointer. The attribute has no effect on the other targets, so
// every result below is the same on every target.
// snapshot-budget: exempt

#include <float.h>

#define MS __attribute__((ms_abi, noinline))

// More digits than a `double` holds, where the type has them.
#define FINE (1 + LDBL_EPSILON)

static MS double first(long double x, int a) { return (double)x * 10 + a; }
static MS double fourth(int a, double b, int c, long double x) {
    return (double)x * 1000 + a * 100 + b * 10 + c;
}
static MS double on_stack(int a, double b, int c, double d, long double x,
                          float e, long double y) {
    return (double)x * 100 + (double)y * 10 + e + (a + b + c + d) * 1000;
}
static MS int fine(int a, long double x) { return x == FINE ? a : 0; }

static MS long double half(long double x) { return x / 2; }
static MS long double pick(int first, long double x, long double y) {
    return first ? x : y;
}
static MS long double down(int n, long double x) {
    return n ? down(n - 1, x + 1) : x;
}

// The parameter is the callee's object: the caller's keeps its value.
static MS double changed(long double x) {
    x += 1;
    return (double)x;
}
static MS int misaligned(int a, long double x) {
    return (int)((unsigned long long)&x % _Alignof(long double)) + a * (x != 3);
}

// Between the conventions, in both directions.
static __attribute__((noinline)) long double outer(long double x) {
    return half(x) + 1;
}
static MS long double inner(long double x) { return outer(x) * 2; }

struct ops {
    MS long double (*unary)(long double);
    MS double (*sum)(int, double, int, long double);
};

int main(void) {
    if (first(4.0L, 2) != 42) return 1;
    if (fourth(2, 3.0, 4, 1.0L) != 1234) return 2;
    if (on_stack(1, 2.0, 3, 4.0, 5.0L, 6.0f, 7.0L) != 10576) return 3;
    if (fine(1, FINE) != 1) return 4;

    long double y = half(5.0L);
    if (y != 2.5L) return 5;
    if (half(half(half(20.0L)) + 1) != 3) return 6;
    if (pick(1, FINE, 2.0L) != FINE || pick(0, 1.0L, FINE) != FINE) return 7;
    if (down(20, FINE) != 20 + FINE) return 8;

    long double kept = 8;
    if (changed(kept) != 9 || changed(kept) != 9 || kept != 8) return 9;
    if (misaligned(1, 3.0L)) return 10;
    if (inner(6.0L) != 8 || outer(6.0L) != 4) return 11;

    struct ops ops = { half, fourth };
    struct ops *volatile p = &ops;
    long double z = p->unary(p->unary(12.0L));
    if (z != 3 || p->sum(2, 3.0, 4, z) != 3234) return 12;
    return 0;
}
