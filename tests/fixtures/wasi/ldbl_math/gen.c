/* Writes table.h: inputs of the long double functions of <math.h> that
 * check.c tests, with each one's value from mpfr at 260 bits rounded to
 * binary128 with subnormals, all as bits. Run where long double is
 * binary128 and mpfr is installed (AArch64 Linux):
 *   cc -O2 gen.c -lmpfr -lgmp && ./a.out > table.h */
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <mpfr.h>

_Static_assert(__LDBL_MANT_DIG__ == 113, "binary128 long double");

typedef union { long double f; struct { uint64_t lo, hi; } i; } bits;

static uint64_t st;
static uint64_t rnd(void) { st ^= st << 13; st ^= st >> 7; st ^= st << 17; return st; }

/* sign * [1,2) * 2^e, e uniform in [lo, hi]; neg 0 positive, 1 negative, 2 either. */
static long double gen(int lo, int hi, int neg) {
    bits u;
    int e = lo + (int)(rnd() % (uint64_t)(hi - lo + 1));
    u.i.lo = rnd();
    u.i.hi = (rnd() & 0x0000ffffffffffffULL) | (uint64_t)(e + 16383) << 48;
    if (neg == 1 || (neg == 2 && (rnd() & 1))) u.i.hi |= 1ULL << 63;
    return u.f;
}

/* x moved by n units in the last place, n of either sign, x finite and nonzero. */
static long double step(long double x, int n) {
    bits u = {x};
    for (; n > 0; n--) u.i.hi += ++u.i.lo == 0;
    for (; n < 0; n++) u.i.hi -= u.i.lo-- == 0;
    return u.f;
}

#define PIO2L 0x1.921fb54442d18469898cc51701b8p+0L
#define INF __builtin_infl()
#define NAN_ __builtin_nanl("")

enum { RAND, NEAR_ONE, NEAR_MINUS_ONE, PIO2, NEAR_V, POW_EDGE, NEAR_NEGINT };
/* A region: its inputs follow from its index in REGIONS alone. */
static const struct region {
    const char *fn;
    int kind, lo, hi, neg, lo2, hi2, neg2;
    long double v;
} REGIONS[] = {
    {"sinl", RAND, -30, 70, 2}, {"sinl", PIO2, 0, 60},
    {"cosl", RAND, -30, 70, 2}, {"cosl", PIO2, 0, 60},
    {"tanl", RAND, -30, 70, 2}, {"tanl", PIO2, 0, 60},
    {"asinl", RAND, -60, -1, 2}, {"acosl", RAND, -60, -1, 2}, {"atanl", RAND, -200, 200, 2},
    {"atan2l", RAND, -200, 200, 2, -200, 200, 2},
    {"exp2l", RAND, -60, 13, 2}, {"cbrtl", RAND, -2000, 2000, 2},
    {"hypotl", RAND, -8000, 8000, 2, -8000, 8000, 2},
    {"expl", RAND, -60, 13, 2},
    /* ln(2^16384), ln(2^-16382) and ln(2^-16494): overflow, the smallest
     * normal and the smallest subnormal. */
    {"expl", NEAR_V, -40, 3, 2, 0, 0, 0, 0x1.62e42fefa39ef35793c7673007e6p+13L},
    {"expl", NEAR_V, -40, 3, 2, 0, 0, 0, -0x1.62d918ce2421d65ff90ac8f4ce66p+13L},
    {"expl", NEAR_V, -40, 3, 2, 0, 0, 0, -0x1.6546282207802c89d24d65e96274p+13L},
    {"expm1l", RAND, -60, 13, 2}, {"expm1l", RAND, -120, -1, 2},
    {"logl", RAND, -16000, 16000, 0}, {"logl", NEAR_ONE, 1, 112},
    {"log2l", RAND, -16000, 16000, 0}, {"log2l", NEAR_ONE, 1, 112},
    {"log10l", RAND, -16000, 16000, 0}, {"log10l", NEAR_ONE, 1, 112},
    {"log1pl", RAND, -100, 100, 0}, {"log1pl", RAND, -120, -1, 2}, {"log1pl", NEAR_MINUS_ONE, 1, 112},
    {"sinhl", RAND, -60, 13, 2}, {"coshl", RAND, -60, 13, 2}, {"tanhl", RAND, -60, 6, 2},
    {"asinhl", RAND, -2000, 2000, 2}, {"acoshl", RAND, 0, 16000, 0}, {"acoshl", NEAR_ONE, 1, 112},
    {"atanhl", RAND, -60, -1, 2},
    {"erfl", RAND, -60, 3, 2}, {"erfcl", RAND, -60, 6, 2},
    {"lgammal", RAND, -60, 20, 0}, {"lgammal", RAND, -4, 10, 1},
    {"tgammal", RAND, -60, 10, 0}, {"tgammal", NEAR_NEGINT, 1, 1800},
    {"tgammal", NEAR_V, -40, 0, 2, 0, 0, 0, 1755.5L}, {"tgammal", RAND, -16000, -10, 2},
    {"powl", RAND, -50, 50, 0, -60, 10, 2}, {"powl", POW_EDGE, 1, 14},
};
#define PER_REGION 10

/* Each argument the change of a formula depends on, met from both sides. */
static const struct { const char *fn; long double at; } BOUNDS[] = {
    {"log1pl", 0x1p-32L}, {"log1pl", 0x1p-56L}, {"log1pl", 0x1p-113L},
    {"erfl", 0x1p-57L}, {"erfl", 0x1p-40L}, {"erfl", 0x1p-16373L},
    {"erfcl", 0x1p-115L}, {"erfcl", 0x1p-34L},
};

/* Inputs the measurement of 45,038 found hardest for one of the sources. */
static const struct { const char *fn; uint64_t xh, xl, yh, yl; } HARD[] = {
    {"sinl", 0xc01a7d2220e21115ULL, 0x71fcab1f6908b9e6ULL, 0, 0},
    {"sinl", 0xc0307687f73fcae4ULL, 0x4891d191288245afULL, 0, 0},
    {"sinl", 0x402cd5698dba4660ULL, 0xf8114c6501045b56ULL, 0, 0},
    {"sinl", 0x403921075a8754ddULL, 0xb7aeff4db51cd3faULL, 0, 0},
    {"cosl", 0x400e63c424615724ULL, 0x1db821b25792ed7eULL, 0, 0},
    {"cosl", 0xc02be39695eb569cULL, 0xd2965afad65471bfULL, 0, 0},
    {"cosl", 0x401f6e10c699969fULL, 0x9ba0948a730266d2ULL, 0, 0},
    {"cosl", 0xc032ae8e8d74062fULL, 0x6d20c2c4f53584a6ULL, 0, 0},
    {"cosl", 0xc035f6ec7da19eceULL, 0xce902ffc31c7c348ULL, 0, 0},
    {"tanl", 0xc0283bbaa98e6d9eULL, 0x4b0f48f5ae8ca25aULL, 0, 0},
    {"tanl", 0x403221e1ba057cadULL, 0x63f48d74f06a02a8ULL, 0, 0},
    {"tanl", 0x400686e92d3e8c38ULL, 0xb57c547af0d023bfULL, 0, 0},
    {"tanl", 0x4038944422529c10ULL, 0xc05225ba7e7c7f6eULL, 0, 0},
    {"asinl", 0x3ff96374d2c1a30eULL, 0xbeec71357220208fULL, 0, 0},
    {"asinl", 0x3ffe0ae05fb25b9dULL, 0x86c6057864da507dULL, 0, 0},
    {"asinl", 0x3ffedfc2bc8cacffULL, 0x3cd90eb83c6d901fULL, 0, 0},
    {"acosl", 0x3ffd181e9ed9dd6cULL, 0x8a3649412c2c0bbbULL, 0, 0},
    {"acosl", 0xbffda8595da934faULL, 0xbaa85f380b3c03bdULL, 0, 0},
    {"acosl", 0x3ffea1a116a2fd38ULL, 0x9eb8c3f1b0f4121cULL, 0, 0},
    {"atanl", 0xc001fcf9eeae0249ULL, 0xa46143aa195795e2ULL, 0, 0},
    {"atanl", 0x3f85b2609b94daebULL, 0x0fb2513ca29a99d8ULL, 0, 0},
    {"atanl", 0xbf8dcc07328cafcaULL, 0x56c6f188426d25c1ULL, 0, 0},
    {"atan2l", 0x3f75bb859e9cb940ULL, 0xcfedf77490148040ULL, 0x3f82fa4eb82703e3ULL, 0x3082e21f2ce4a3a4ULL},
    {"atan2l", 0x3f78bc68acbc1bdfULL, 0x5a5ea3eb70e0284fULL, 0xbf7479ec3f11086fULL, 0xd9aa9d0d68fb191dULL},
    {"atan2l", 0x3f8ea858ae2d39bbULL, 0x9fa4d1f7baa10677ULL, 0xbf6523ecb1b15c2bULL, 0xe3b431e08c12036dULL},
    {"exp2l", 0x3fc655ce554af122ULL, 0x98ecde554b443e9fULL, 0, 0},
    {"exp2l", 0x3fff5238a92d9b16ULL, 0x54f55806f9986b81ULL, 0, 0},
    {"exp2l", 0xc0062a19a7a49d05ULL, 0x6f50fbad02f3cd5fULL, 0, 0},
    {"cbrtl", 0x3e3275e7bc748a89ULL, 0x49f6c14aca82b6e4ULL, 0, 0},
    {"cbrtl", 0xc4334b6c9cd20c41ULL, 0xe38e0f8d99c3b265ULL, 0, 0},
    {"cbrtl", 0x43485eacc6e79b8dULL, 0x4512b6f49f4aa91fULL, 0, 0},
    {"hypotl", 0x37cee72cdd62096eULL, 0xda946605bfb4b2cbULL, 0x37b7898d79ce6a20ULL, 0x471e12d247bd0fffULL},
    {"hypotl", 0x2e5044ca39cc58f5ULL, 0xa9a56c92b30eefaaULL, 0xd4a226b125518c8eULL, 0x0a0818db00045afbULL},
    {"hypotl", 0xdf2930f1e3c0d4deULL, 0xb974b827e5356ec3ULL, 0xc47c620410dbb1e6ULL, 0x505ab2f9ee67ba12ULL},
    {"expl", 0xc00c62da0dee2724ULL, 0x880fa404f5c3c3f1ULL, 0, 0},
    {"expl", 0xc00c62d918dcb685ULL, 0x77f6abc9d096164dULL, 0, 0},
    {"expl", 0xc00c62d918ce294eULL, 0xa556d8b56c6d17caULL, 0, 0},
    {"expm1l", 0x3ffb3d2fa5c6c65aULL, 0xd84783b4732fca4eULL, 0, 0},
    {"expm1l", 0xc00143a59fe03e4dULL, 0xaa829214ba7f7d77ULL, 0, 0},
    {"expm1l", 0x400802e65cab42efULL, 0x71938ec54428ef71ULL, 0, 0},
    {"logl", 0x041d34725c2dad71ULL, 0x4dcf0137587162b4ULL, 0, 0},
    {"logl", 0x695b67afd0849684ULL, 0xf0279c5acb327dbfULL, 0, 0},
    {"logl", 0x13645d4562fd72f7ULL, 0x69d035b55f533194ULL, 0, 0},
    {"log2l", 0x70c7792a8c27655eULL, 0x9cc88f619038dda5ULL, 0, 0},
    {"log2l", 0x3de6b8dd76345888ULL, 0x36c755d4c6d8f26cULL, 0, 0},
    {"log2l", 0x14f6e53895a842d1ULL, 0x0be9741338c9e65dULL, 0, 0},
    {"log10l", 0x75f3c73088419d67ULL, 0xaf421daa88e2be9aULL, 0, 0},
    {"log10l", 0x514fe154d95f2e51ULL, 0x52ce3a4ef955a192ULL, 0, 0},
    {"log10l", 0x475b0276d17ddaf3ULL, 0x09ddeaa982e87b45ULL, 0, 0},
    {"log1pl", 0x3fba5b22552a36f0ULL, 0xfe5beaee60ad7fcfULL, 0, 0},
    {"log1pl", 0x3fe0f144a10f0a74ULL, 0x250c729ab2cc0a60ULL, 0, 0},
    {"log1pl", 0x4042697ff820b954ULL, 0xdde9b6c544bb5372ULL, 0, 0},
    {"log1pl", 0x3f8e3549a810f920ULL, 0x143c21546f2ab850ULL, 0, 0},
    {"log1pl", 0x3f8e45ec659f2eddULL, 0x1bbbbfc8787e79aeULL, 0, 0},
    {"sinhl", 0x3fff98ec9d2612dfULL, 0xed71d2e302d64ec2ULL, 0, 0},
    {"sinhl", 0xbffed8fd0a834649ULL, 0x23f3a2f1698b7cb0ULL, 0, 0},
    {"sinhl", 0xbfd5aa67fbbc271bULL, 0x2171b1ef417ba4d2ULL, 0, 0},
    {"coshl", 0xbfe1a5bca9533f51ULL, 0xd9aec16e69419031ULL, 0, 0},
    {"coshl", 0xbfd8582205a76a5bULL, 0x4438d9c901d1b571ULL, 0, 0},
    {"coshl", 0x3fc6505fa3f1ded1ULL, 0xd19f97c1a3f61b27ULL, 0, 0},
    {"tanhl", 0xbfd43c8517c495f2ULL, 0xb02b4e87e9249f8dULL, 0, 0},
    {"tanhl", 0xbffd83534e89520fULL, 0x058e0dc1be42393dULL, 0, 0},
    {"tanhl", 0xbff15e7824d03f0fULL, 0xe233f87345b4a6c2ULL, 0, 0},
    {"asinhl", 0x4209bdfa32dfbe78ULL, 0x123a5e7ca26c70d9ULL, 0, 0},
    {"asinhl", 0xc39811371583e937ULL, 0xef5b3c38d4ca8175ULL, 0, 0},
    {"asinhl", 0x40c6577da0f4a9e5ULL, 0x5175ac37dcc3852fULL, 0, 0},
    {"acoshl", 0x4be72b7a120641d8ULL, 0xa6956599083536f5ULL, 0, 0},
    {"acoshl", 0x4d12533fea336eedULL, 0x5a9ff68ab92690ccULL, 0, 0},
    {"acoshl", 0x6e9bb4edf187cfcfULL, 0x233f1bd7c67cc6c2ULL, 0, 0},
    {"acoshl", 0x3fff000000000000ULL, 0x0000000000000006ULL, 0, 0},
    {"atanhl", 0xbff7d9b6a48cd8baULL, 0xba3d14a5ad059616ULL, 0, 0},
    {"atanhl", 0xbfe75d7282647be8ULL, 0xb41ae8faacd0c068ULL, 0, 0},
    {"atanhl", 0xbff4e346a55f6369ULL, 0xacf665cef7260625ULL, 0, 0},
    {"atanhl", 0xbfc5791ab172c9c8ULL, 0xd2b4be8a4dd86dd3ULL, 0, 0},
    {"atanhl", 0x3fc53dba00f7248bULL, 0xf90f991b74609a7fULL, 0, 0},
    {"erfl", 0xbff5427408d5b261ULL, 0xe54b4f7ce40389f2ULL, 0, 0},
    {"erfl", 0x3fca14f37ef9402eULL, 0x9a20b51adbff799dULL, 0, 0},
    {"erfl", 0xbfdb8697f82e95ccULL, 0xbba380fecdb47424ULL, 0, 0},
    {"erfl", 0x3fd6c0b2ae9158b7ULL, 0x875550812933c371ULL, 0, 0},
    {"erfl", 0x3fd6b4005762421aULL, 0x26513eb111274c02ULL, 0, 0},
    {"erfcl", 0x4001441083720b76ULL, 0xb2692c95a448447eULL, 0, 0},
    {"erfcl", 0x4000af788cadb406ULL, 0xcffb88783aeca897ULL, 0, 0},
    {"erfcl", 0x4003ec4736a66964ULL, 0x7624baf35e5648b5ULL, 0, 0},
    {"erfcl", 0x3fdce5ebdff31b9fULL, 0xddd77c5799c57b29ULL, 0, 0},
    {"erfcl", 0x3fdcdb7bde599422ULL, 0x497b38f6227d3b54ULL, 0, 0},
    {"lgammal", 0xc0006013cc9a4418ULL, 0x5de085ded1332797ULL, 0, 0},
    {"lgammal", 0xc0005d8cb9a4bc27ULL, 0x6f213d37666a9f59ULL, 0, 0},
    {"lgammal", 0xc00041bb37a5310cULL, 0xa09be563054e2b9bULL, 0, 0},
    /* Adjacent binary128 inputs bracketing negative roots and the
     * boundaries of the reciprocal-gamma recurrence. */
    {"lgammal", 0xc0003a7fc9600f86ULL, 0xc155f64f98af8d03ULL, 0, 0},
    {"lgammal", 0xc0003a7fc9600f86ULL, 0xc155f64f98af8d04ULL, 0, 0},
    {"lgammal", 0xc0005fb410a1bd90ULL, 0x0cbccad25a320f57ULL, 0, 0},
    {"lgammal", 0xc0005fb410a1bd90ULL, 0x0cbccad25a320f58ULL, 0, 0},
    {"lgammal", 0xc0009260dbc9e59aULL, 0xf7dc5f34cd69ecddULL, 0, 0},
    {"lgammal", 0xc0009260dbc9e59aULL, 0xf7dc5f34cd69ecdeULL, 0, 0},
    {"lgammal", 0xc003e00000000000ULL, 0x0000000000000001ULL, 0, 0},
    {"lgammal", 0xc003e00000000000ULL, 0x0000000000000002ULL, 0, 0},
    {"lgammal", 0xbfff7fffffffffffULL, 0xffffffffffffffffULL, 0, 0},
    {"lgammal", 0xbfff800000000000ULL, 0ULL, 0, 0},
    {"lgammal", 0xbfff800000000000ULL, 0x0000000000000001ULL, 0, 0},
    {"lgammal", 0xc004ffffffffffffULL, 0xffffffffffffffffULL, 0, 0},
    {"lgammal", 0xc005000000000000ULL, 0x0000000000000001ULL, 0, 0},
    {"tgammal", 0xc00822fffffff6bbULL, 0x1a72552ab6ac260fULL, 0, 0},
    {"tgammal", 0xc008947fffffffffULL, 0xffffb246bbdcbee1ULL, 0, 0},
    {"tgammal", 0xc009ab8000000000ULL, 0xa072b34f3b37959bULL, 0, 0},
    {"powl", 0x3fe1d03b74d7a3efULL, 0x7d09132beef1b24bULL, 0xbffd997e062720b0ULL, 0xc2809ae9b2053b46ULL},
    {"powl", 0x3fce846dca79d14bULL, 0x74cdb939cc561521ULL, 0x4004e6e92003f9f5ULL, 0x658a728c22dafe49ULL},
    {"powl", 0x40084f41a704b006ULL, 0x773c0005c12a3974ULL, 0xc0099991ab4e57fcULL, 0x1a2ba063f903d597ULL},
};

/* C17 F.10.4.4's cases of pow. */
static const long double POW_SPECIAL[][2] = {
    {0.0L, -3.0L}, {-0.0L, -3.0L}, {0.0L, -2.5L}, {-0.0L, -2.0L}, {0.0L, -INF}, {-0.0L, -INF},
    {0.0L, 3.0L}, {-0.0L, 3.0L}, {-0.0L, 2.5L}, {-0.0L, 4.0L}, {-1.0L, INF}, {-1.0L, -INF},
    {1.0L, NAN_}, {1.0L, -INF}, {NAN_, 0.0L}, {INF, -0.0L},
    {-2.0L, 0.5L}, {-3.0L, 1.5L}, {0.5L, -INF}, {-0.5L, -INF}, {2.0L, -INF},
    {0.5L, INF}, {-2.0L, INF}, {-INF, -3.0L}, {-INF, -2.0L},
    {-INF, 3.0L}, {-INF, 2.0L}, {-INF, 0.5L}, {INF, -1.0L},
    {INF, 1.0L}, {-8.0L, 1.0L / 3}, {-1.0L, 0x1p113L}, {-1.0L, 0x1.0000000000000000000000000001p+112L},
    {-2.0L, 16383.0L}, {-2.0L, 16384.0L}, {-2.0L, -16494.0L}, {-2.0L, -16495.0L}, {2.0L, -16495.0L},
};

/* Arguments every function meets, and each function's own. */
static const long double SPECIAL[] = {
    0.0L, -0.0L, INF, -INF, NAN_, 1.0L, -1.0L, 2.0L, -2.0L, 0.5L, -0.5L,
    0x1p-16382L, 0x1p-16494L, 0x1.ffffffffffffffffffffffffffffp+16383L,
};
static const struct { const char *fn; long double x; } OWN[] = {
    {"lgammal", 3.0L}, {"lgammal", -3.0L}, {"lgammal", -2.5L}, {"lgammal", 0x1p-16000L},
    {"tgammal", -3.0L}, {"tgammal", -1755.0L}, {"tgammal", 1755.0L}, {"tgammal", 1756.0L},
    {"tgammal", -1755.5L}, {"tgammal", 0x1p-16000L}, {"tgammal", -0x1p-16000L},
    {"erfcl", 106.0L}, {"erfcl", 107.0L}, {"erfcl", -10.0L},
    {"acoshl", 0x1p8000L}, {"asinhl", 0x1p8000L}, {"atanhl", 0x1p-16000L},
};
static const long double PAIRS[] = {0.0L, -0.0L, INF, -INF, NAN_, 1.0L, -1.0L};

static const struct fn {
    const char *name;
    int (*f1)(mpfr_ptr, mpfr_srcptr, mpfr_rnd_t);
    int (*f2)(mpfr_ptr, mpfr_srcptr, mpfr_srcptr, mpfr_rnd_t);
} FNS[] = {
    {"sinl", mpfr_sin}, {"cosl", mpfr_cos}, {"tanl", mpfr_tan}, {"asinl", mpfr_asin},
    {"acosl", mpfr_acos}, {"atanl", mpfr_atan}, {"atan2l", 0, mpfr_atan2}, {"exp2l", mpfr_exp2},
    {"cbrtl", mpfr_cbrt}, {"hypotl", 0, mpfr_hypot}, {"expl", mpfr_exp}, {"expm1l", mpfr_expm1},
    {"logl", mpfr_log}, {"log2l", mpfr_log2}, {"log10l", mpfr_log10}, {"log1pl", mpfr_log1p},
    {"powl", 0, mpfr_pow}, {"sinhl", mpfr_sinh}, {"coshl", mpfr_cosh}, {"tanhl", mpfr_tanh},
    {"asinhl", mpfr_asinh}, {"acoshl", mpfr_acosh}, {"atanhl", mpfr_atanh}, {"erfl", mpfr_erf},
    {"erfcl", mpfr_erfc}, {"lgammal", 0}, {"tgammal", mpfr_gamma},
};
#define COUNT(a) (int)(sizeof a / sizeof a[0])

static const struct fn *find(const char *name) {
    for (int i = 0; i < COUNT(FNS); i++)
        if (!strcmp(FNS[i].name, name)) return &FNS[i];
    return 0;
}

static long double value(const struct fn *f, long double x, long double y) {
    mpfr_t a, b, r, q;
    int sign;
    mpfr_inits2(260, a, b, r, (mpfr_ptr)0);
    mpfr_set_ld(a, x, MPFR_RNDN);
    mpfr_set_ld(b, y, MPFR_RNDN);
    if (f->f1) f->f1(r, a, MPFR_RNDN);
    else if (f->f2) f->f2(r, a, b, MPFR_RNDN);
    else mpfr_lgamma(r, &sign, a, MPFR_RNDN);
    mpfr_exp_t emin = mpfr_get_emin(), emax = mpfr_get_emax();
    mpfr_init2(q, 113);
    mpfr_set_emin(-16493);
    mpfr_set_emax(16384);
    int t = mpfr_set(q, r, MPFR_RNDN);
    t = mpfr_check_range(q, t, MPFR_RNDN);
    mpfr_subnormalize(q, t, MPFR_RNDN);
    long double v = mpfr_get_ld(q, MPFR_RNDN);
    mpfr_set_emin(emin);
    mpfr_set_emax(emax);
    mpfr_clears(a, b, r, q, (mpfr_ptr)0);
    return v;
}

static void word(uint64_t w, const char *end) {
    if (w) printf("0x%016llx%s", (unsigned long long)w, end);
    else printf("0%s", end);
}

static int rows;
static void row(const char *name, long double x, long double y) {
    const struct fn *f = find(name);
    bits bx = {x}, by = {f->f2 ? y : 0.0L}, br = {value(f, x, y)};
    printf("T(%s, ", name);
    word(bx.i.hi, ", "), word(bx.i.lo, ", "), word(by.i.hi, ", "), word(by.i.lo, ", ");
    word(br.i.hi, ", "), word(br.i.lo, ")\n");
    rows++;
}

static void region(int k) {
    const struct region *r = &REGIONS[k];
    st = 0x9e3779b97f4a7c15ULL ^ (uint64_t)(k + 1) * 0x100000001b3ULL;
    for (int i = 0; i < PER_REGION; i++) {
        long double x = 0, y = 0;
        switch (r->kind) {
        case RAND:
            x = gen(r->lo, r->hi, r->neg);
            if (r->lo2 || r->hi2) y = gen(r->lo2, r->hi2, r->neg2);
            break;
        case NEAR_ONE: x = 1 + gen(-r->hi, -r->lo, 2); break;
        case NEAR_MINUS_ONE: x = -1 + gen(-r->hi, -r->lo, 0); break;
        case PIO2: {
            int b = r->lo + (int)(rnd() % (uint64_t)(r->hi - r->lo + 1));
            x = step(((long double)(rnd() >> (63 - b)) + 1) * PIO2L, (int)(rnd() % 7) - 3);
            if (rnd() & 1) x = -x;
            break;
        }
        case NEAR_V: x = r->v + gen(r->lo, r->hi, r->neg); break;
        case POW_EDGE: {
            /* x = 2^a (1 + small), y near the exponent that reaches 2^16384 or 2^-16494. */
            int a = r->lo + (int)(rnd() % (uint64_t)(r->hi - r->lo + 1));
            x = (long double)(1ULL << a) * (1 + gen(-112, -20, 2));
            y = ((rnd() & 1) ? 16384.0L : -16494.0L) / a + gen(-30, -1, 2);
            break;
        }
        case NEAR_NEGINT: {
            long double n = (long double)(r->lo + (int)(rnd() % (uint64_t)(r->hi - r->lo + 1)));
            x = (rnd() % 8 == 0) ? -n : -n + gen(-112, -2, 2);
            break;
        }
        }
        row(r->fn, x, y);
    }
}

int main(void) {
    printf("/* Generated by gen.c; T(function, x, y, value), each as its high and low\n"
           " * 64 bits. */\n");
    for (int k = 0; k < COUNT(REGIONS); k++) region(k);
    st = 0x2545f4914f6cdd1dULL;
    for (int k = 0; k < COUNT(BOUNDS); k++) {
        long double at = BOUNDS[k].at;
        for (int s = 1; s >= -1; s -= 2) {
            for (int n = -3; n <= 3; n++) row(BOUNDS[k].fn, s * step(at, n), 0);
            for (int i = 0; i < 4; i++) row(BOUNDS[k].fn, s * at * (1 + (long double)(rnd() >> 11) * 0x1p-53L), 0);
            for (int i = 0; i < 4; i++) row(BOUNDS[k].fn, s * at * (0.5L + (long double)(rnd() >> 11) * 0x1p-54L), 0);
        }
    }
    for (int i = 0; i < COUNT(HARD); i++) {
        bits x = {.i = {HARD[i].xl, HARD[i].xh}}, y = {.i = {HARD[i].yl, HARD[i].yh}};
        row(HARD[i].fn, x.f, y.f);
    }
    for (int i = 0; i < COUNT(POW_SPECIAL); i++) row("powl", POW_SPECIAL[i][0], POW_SPECIAL[i][1]);
    for (int f = 0; f < COUNT(FNS); f++) {
        if (FNS[f].f2) {
            for (int i = 0; i < COUNT(PAIRS); i++)
                for (int j = 0; j < COUNT(PAIRS); j++) row(FNS[f].name, PAIRS[i], PAIRS[j]);
        } else {
            for (int i = 0; i < COUNT(SPECIAL); i++) row(FNS[f].name, SPECIAL[i], 0);
        }
    }
    for (int i = 0; i < COUNT(OWN); i++) row(OWN[i].fn, OWN[i].x, 0);
    fprintf(stderr, "%d rows\n", rows);
    return 0;
}
