/* The long double functions of <math.h> against table.h's mpfr values. A
 * row further than its function's bound in units in the last place is
 * printed; so is a zero, an infinity or a NaN that is not the value's. With
 * an argument, prints each function's largest distance instead. */
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

typedef union { long double f; struct { uint64_t lo, hi; } i; } bits;

/* The function, its argument count, and its bound; a bound of -1 checks
 * nothing. */
#define FUNCS(X) \
    X(sinl, 1, 1) X(cosl, 1, 1) X(tanl, 1, 1) X(asinl, 1, -1) X(acosl, 1, -1) \
    X(atanl, 1, -1) X(atan2l, 2, -1) X(exp2l, 1, -1) X(cbrtl, 1, -1) X(hypotl, 2, -1) \
    X(expl, 1, -1) X(expm1l, 1, -1) X(logl, 1, -1) X(log2l, 1, -1) X(log10l, 1, -1) \
    X(log1pl, 1, -1) X(powl, 2, -1) X(sinhl, 1, -1) X(coshl, 1, -1) X(tanhl, 1, -1) \
    X(asinhl, 1, -1) X(acoshl, 1, -1) X(atanhl, 1, -1) X(erfl, 1, -1) X(erfcl, 1, -1) \
    X(lgammal, 1, -1) X(tgammal, 1, -1)

#define ENUM(f, n, b) F_##f,
enum { FUNCS(ENUM) NFUNCS };
#define NAME(f, n, b) {#f, b},
static const struct { const char *name; int bound; } fns[] = {FUNCS(NAME)};

static long double call(int f, long double x, long double y) {
    switch (f) {
#define CALL(f, n, b) case F_##f: return n == 1 ? ((long double (*)(long double))f)(x) \
                                                : ((long double (*)(long double, long double))f)(x, y);
        FUNCS(CALL)
    }
    return 0;
}

static const struct row { int f; uint64_t xh, xl, yh, yl, rh, rl; } rows[] = {
#define T(f, xh, xl, yh, yl, rh, rl) {F_##f, xh, xl, yh, yl, rh, rl},
#include "table.h"
};

/* The distance in units in the last place, or UINT64_MAX where a zero, an
 * infinity or a NaN on either side is not on both. */
static uint64_t ulps(bits got, bits want) {
    const uint64_t sign = 1ULL << 63, exp = 0x7fffULL << 48;
    int nan_g = (got.i.hi & ~sign) > exp || ((got.i.hi & ~sign) == exp && got.i.lo);
    int nan_w = (want.i.hi & ~sign) > exp || ((want.i.hi & ~sign) == exp && want.i.lo);
    if (nan_g || nan_w) return nan_g && nan_w ? 0 : UINT64_MAX;
    if (got.i.hi == want.i.hi && got.i.lo == want.i.lo) return 0;
    int edge_g = !(got.i.hi & ~sign) && !got.i.lo, edge_w = !(want.i.hi & ~sign) && !want.i.lo;
    if (edge_g || edge_w || (got.i.hi & exp) == exp || (want.i.hi & exp) == exp)
        return UINT64_MAX;
    if ((got.i.hi ^ want.i.hi) & sign) return UINT64_MAX;
    unsigned __int128 g = (unsigned __int128)(got.i.hi & ~sign) << 64 | got.i.lo;
    unsigned __int128 w = (unsigned __int128)(want.i.hi & ~sign) << 64 | want.i.lo;
    unsigned __int128 d = g > w ? g - w : w - g;
    return d >> 64 ? UINT64_MAX : (uint64_t)d;
}

int main(int argc, char **argv) {
    (void)argv;
    uint64_t worst[NFUNCS] = {0};
    for (unsigned i = 0; i < sizeof rows / sizeof rows[0]; i++) {
        const struct row *r = &rows[i];
        bits x = {.i = {r->xl, r->xh}}, y = {.i = {r->yl, r->yh}}, want = {.i = {r->rl, r->rh}};
        bits got = {call(r->f, x.f, y.f)};
        uint64_t d = ulps(got, want);
        if (d > worst[r->f]) worst[r->f] = d;
        if (argc == 1 && fns[r->f].bound >= 0 && d > (uint64_t)fns[r->f].bound)
            printf("%s(%016llx%016llx, %016llx%016llx) = %016llx%016llx, not %016llx%016llx\n",
                   fns[r->f].name, (unsigned long long)r->xh, (unsigned long long)r->xl,
                   (unsigned long long)r->yh, (unsigned long long)r->yl,
                   (unsigned long long)got.i.hi, (unsigned long long)got.i.lo,
                   (unsigned long long)r->rh, (unsigned long long)r->rl);
    }
    if (argc > 1)
        for (int f = 0; f < NFUNCS; f++)
            printf("%s %llu\n", fns[f].name, (unsigned long long)worst[f]);
    return 0;
}
