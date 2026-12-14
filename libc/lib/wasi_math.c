// C99/C17 <math.h> and <fenv.h> implementation for `--target=wasm32-wasi`.
// `long double` is IEEE-754 binary128 (16 bytes) on wasm32; the `l` entry
// points wrap the double-precision implementations.

#ifdef __wasi__

// Out-of-line definitions for functions `<math.h>` binds as Wasm instructions
// so taking `&sqrt`, `&fabs`, etc. resolves cleanly.
double sqrt(double x) { return __builtin_sqrt(x); }
float sqrtf(float x) { return __builtin_sqrtf(x); }
double fabs(double x) { return __builtin_fabs(x); }
float fabsf(float x) { return __builtin_fabsf(x); }
double floor(double x) { return __builtin_floor(x); }
float floorf(float x) { return __builtin_floorf(x); }
double ceil(double x) { return __builtin_ceil(x); }
float ceilf(float x) { return __builtin_ceilf(x); }
double trunc(double x) { return __builtin_trunc(x); }
float truncf(float x) { return __builtin_truncf(x); }

#include <errno.h>
#include <fenv.h>
#include <float.h>
#include <limits.h>
#include <math.h>
#include <stdint.h>
#include <stdlib.h>

static unsigned long long to_u64(double x) {
    unsigned long long u;
    __builtin_memcpy(&u, &x, 8);
    return u;
}

static double from_u64(unsigned long long u) {
    double x;
    __builtin_memcpy(&x, &u, 8);
    return x;
}

static unsigned int to_u32(float x) {
    unsigned int u;
    __builtin_memcpy(&u, &x, 4);
    return u;
}

static float from_u32(unsigned int u) {
    float x;
    __builtin_memcpy(&x, &u, 4);
    return x;
}

// ---- <fenv.h> software state ----

static unsigned int g_fe_round = FE_TONEAREST;
static unsigned int g_fe_excepts;

int fegetround(void) { return (int)g_fe_round; }

int fesetround(int round) {
    if (round != FE_TONEAREST && round != FE_DOWNWARD && round != FE_UPWARD &&
        round != FE_TOWARDZERO) {
        return -1;
    }
    g_fe_round = (unsigned int)round;
    return 0;
}

int feclearexcept(int excepts) {
    g_fe_excepts &= ~(unsigned int)(excepts & FE_ALL_EXCEPT);
    return 0;
}

int fetestexcept(int excepts) {
    return (int)(g_fe_excepts & (unsigned int)(excepts & FE_ALL_EXCEPT));
}

int feraiseexcept(int excepts) {
    g_fe_excepts |= (unsigned int)(excepts & FE_ALL_EXCEPT);
    return 0;
}

int fegetexceptflag(fexcept_t *flagp, int excepts) {
    *flagp = g_fe_excepts & (unsigned int)(excepts & FE_ALL_EXCEPT);
    return 0;
}

int fesetexceptflag(const fexcept_t *flagp, int excepts) {
    unsigned int mask = (unsigned int)(excepts & FE_ALL_EXCEPT);
    g_fe_excepts = (g_fe_excepts & ~mask) | (*flagp & mask);
    return 0;
}

int fegetenv(fenv_t *envp) {
    envp->__round = g_fe_round;
    envp->__excepts = g_fe_excepts;
    return 0;
}

int feholdexcept(fenv_t *envp) {
    fegetenv(envp);
    g_fe_excepts = 0;
    return 0;
}

int fesetenv(const fenv_t *envp) {
    if (envp == FE_DFL_ENV) {
        g_fe_round = FE_TONEAREST;
        g_fe_excepts = 0;
    } else {
        g_fe_round = envp->__round;
        g_fe_excepts = envp->__excepts;
    }
    return 0;
}

int feupdateenv(const fenv_t *envp) {
    unsigned int cur = g_fe_excepts;
    fesetenv(envp);
    g_fe_excepts |= cur;
    return 0;
}

// ---- Manipulation, rounding, and remainder ----

double frexp(double x, int *exp) {
    unsigned long long u = to_u64(x);
    int e = (int)((u >> 52) & 0x7FFU);
    if (e == 0) {
        if ((u << 1) == 0) {
            *exp = 0;
            return x;
        }
        x *= 0x1p64;
        u = to_u64(x);
        e = (int)((u >> 52) & 0x7FFU) - 64;
    } else if (e == 0x7FF) {
        *exp = 0;
        return x;
    }
    *exp = e - 1022;
    u = (u & 0x800FFFFFFFFFFFFFULL) | (1022ULL << 52);
    return from_u64(u);
}

double ldexp(double x, int n) {
    if (x == 0.0 || isnan(x) || isinf(x) || n == 0) return x;
    while (n > 1023) {
        x *= 0x1p1023;
        n -= 1023;
        if (isinf(x)) return x;
    }
    while (n < -1022) {
        x *= 0x1p-1022;
        n += 1022;
        if (x == 0.0) return x;
    }
    unsigned long long factor = (unsigned long long)(n + 1023) << 52;
    return x * from_u64(factor);
}

double modf(double x, double *iptr) {
    if (isnan(x)) { *iptr = x; return x; }
    if (isinf(x)) { *iptr = x; return copysign(0.0, x); }
    double t = trunc(x);
    *iptr = t;
    return copysign(x - t, x);
}

double round(double x) {
    if (isnan(x) || isinf(x) || x == 0.0) return x;
    double ax = fabs(x);
    if (ax >= 0x1p52) return x;
    double t = floor(ax + 0.5);
    return copysign(t, x);
}

double nearbyint(double x) {
    if (isnan(x) || isinf(x) || fabs(x) >= 0x1p52) return x;
    switch (g_fe_round) {
        case FE_DOWNWARD: return floor(x);
        case FE_UPWARD: return ceil(x);
        case FE_TOWARDZERO: return trunc(x);
        default: {
            double r = floor(fabs(x) + 0.5);
            if (r - fabs(x) == 0.5) {
                double half = r * 0.5;
                if (half != floor(half)) r -= 1.0;
            }
            return copysign(r, x);
        }
    }
}

double rint(double x) { return nearbyint(x); }
long lround(double x) { return (long)round(x); }
long long llround(double x) { return (long long)round(x); }
long lrint(double x) { return (long)rint(x); }
long long llrint(double x) { return (long long)rint(x); }

double fmin(double x, double y) {
    if (isnan(x)) return y;
    if (isnan(y)) return x;
    if (x == 0.0 && y == 0.0) return signbit(x) ? x : y;
    return x < y ? x : y;
}

double fmax(double x, double y) {
    if (isnan(x)) return y;
    if (isnan(y)) return x;
    if (x == 0.0 && y == 0.0) return signbit(x) ? y : x;
    return x > y ? x : y;
}

#ifndef FP_ILOGB0
#define FP_ILOGB0 INT_MIN
#endif
#ifndef FP_ILOGBNAN
#define FP_ILOGBNAN INT_MIN
#endif

int ilogb(double x) {
    if (x == 0.0) return FP_ILOGB0;
    if (isnan(x)) return FP_ILOGBNAN;
    if (isinf(x)) return INT_MAX;
    int e = 0;
    frexp(x, &e);
    return e - 1;
}

double logb(double x) {
    if (x == 0.0) return -INFINITY;
    if (isnan(x)) return x;
    if (isinf(x)) return INFINITY;
    return (double)ilogb(x);
}

double nextafter(double x, double y) {
    if (isnan(x) || isnan(y)) return x + y;
    if (x == y) return y;
    unsigned long long ux = to_u64(x);
    if (x == 0.0) {
        return from_u64((y < 0.0 ? (1ULL << 63) : 0ULL) | 1ULL);
    }
    if ((x < y) == (x > 0.0)) ux++;
    else ux--;
    return from_u64(ux);
}

float nextafterf(float x, float y) {
    if (isnan(x) || isnan(y)) return x + y;
    if (x == y) return y;
    unsigned int ux = to_u32(x);
    if (x == 0.0f) {
        return from_u32((y < 0.0f ? (1U << 31) : 0U) | 1U);
    }
    if ((x < y) == (x > 0.0f)) ux++;
    else ux--;
    return from_u32(ux);
}

extern double __wasi_ldbl_to_f64(long double ld);
extern long double __wasi_f64_to_ldbl(double d);

double nexttoward(double x, long double y) { return nextafter(x, __wasi_ldbl_to_f64(y)); }
float nexttowardf(float x, long double y) {
    double dy = __wasi_ldbl_to_f64(y);
    if (isnan(x) || isnan(dy)) return x + (float)dy;
    if ((double)x == dy) return (float)dy;
    return nextafterf(x, dy > (double)x ? INFINITY : -INFINITY);
}

double nan(const char *tagp) {
    unsigned long long payload = 0;
    if (tagp && *tagp) {
        char *end = 0;
        payload = strtoull(tagp, &end, 0);
        if (!end || *end != '\0') payload = 0;
    }
    return from_u64(0x7FF8000000000000ULL | (payload & 0x0007FFFFFFFFFFFFULL));
}

float nanf(const char *tagp) {
    unsigned int payload = 0;
    if (tagp && *tagp) {
        char *end = 0;
        payload = (unsigned int)strtoul(tagp, &end, 0);
        if (!end || *end != '\0') payload = 0;
    }
    return from_u32(0x7FC00000U | (payload & 0x003FFFFFU));
}

double fmod(double x, double y) {
    if (isnan(x) || isnan(y) || isinf(x) || y == 0.0) return NAN;
    if (isinf(y)) return x;
    unsigned long long ux = to_u64(x);
    unsigned long long uy = to_u64(y);
    unsigned long long sign = ux & (1ULL << 63);
    ux &= ~(1ULL << 63);
    uy &= ~(1ULL << 63);
    if (ux < uy) return x;
    if (ux == uy) return from_u64(sign);

    int ex = (int)(ux >> 52);
    int ey = (int)(uy >> 52);
    unsigned long long mx, my;
    if (ex == 0) {
        mx = ux;
        ex = 1;
        while ((mx & (1ULL << 52)) == 0) { mx <<= 1; ex--; }
    } else {
        mx = (ux & ((1ULL << 52) - 1ULL)) | (1ULL << 52);
    }
    if (ey == 0) {
        my = uy;
        ey = 1;
        while ((my & (1ULL << 52)) == 0) { my <<= 1; ey--; }
    } else {
        my = (uy & ((1ULL << 52) - 1ULL)) | (1ULL << 52);
    }

    int diff = ex - ey;
    while (diff > 0) {
        if (mx >= my) mx -= my;
        mx <<= 1;
        diff--;
    }
    if (mx >= my) mx -= my;
    if (mx == 0) return from_u64(sign);
    while ((mx & (1ULL << 52)) == 0) {
        mx <<= 1;
        ey--;
    }
    if (ey > 0) {
        return from_u64(sign | ((unsigned long long)ey << 52) | (mx & ((1ULL << 52) - 1ULL)));
    }
    return from_u64(sign | (mx >> (1 - ey)));
}

double remquo(double x, double y, int *quo) {
    if (quo) *quo = 0;
    if (isnan(x) || isnan(y) || isinf(x) || y == 0.0) return NAN;
    if (isinf(y)) return x;
    int sgn_x = signbit(x);
    int sgn_y = signbit(y);
    double ax = fabs(x);
    double ay = fabs(y);
    double q = floor(ax / ay);
    double r = fmod(ax, ay);
    unsigned int qi = (unsigned int)fmod(q, 128.0);
    if (r + r > ay || (r + r == ay && (qi & 1U))) {
        r -= ay;
        qi++;
    }
    if (quo) {
        int res_q = (int)(qi & 0x7FU);
        *quo = (sgn_x ^ sgn_y) ? -res_q : res_q;
    }
    return sgn_x ? -r : r;
}

double remainder(double x, double y) {
    int q = 0;
    return remquo(x, y, &q);
}

// Exact Dekker/Veltkamp FMA for IEEE-754 binary64 (finite normal range).
static void split_dekker(double a, double *hi, double *lo) {
    double c = 134217729.0 * a; // (2^27 + 1) * a
    double abig = c - a;
    *hi = c - abig;
    *lo = a - *hi;
}

double fma(double x, double y, double z) {
    if (isnan(x) || isnan(y) || isnan(z)) return x * y + z;
    if (isinf(x) || isinf(y) || isinf(z)) return x * y + z;
    if (x == 0.0 || y == 0.0) return x * y + z;
    int ex = 0, ey = 0, ez = 0;
    double mx = frexp(x, &ex);
    double my = frexp(y, &ey);
    double mz = (z == 0.0) ? 0.0 : frexp(z, &ez);
    int shift = 0;
    if (ex + ey > 900 || ez > 900) shift = -500;
    else if (ex + ey < -900 || (z != 0.0 && ez < -900)) shift = 500;
    double sx = ldexp(mx, ex + (shift / 2));
    double sy = ldexp(my, ey + (shift - shift / 2));
    double sz = (z == 0.0) ? z : ldexp(mz, ez + shift);

    double xh, xl, yh, yl;
    split_dekker(sx, &xh, &xl);
    split_dekker(sy, &yh, &yl);
    double p = sx * sy;
    double err = ((xh * yh - p) + xh * yl + xl * yh) + xl * yl;

    // Two-sum p + sz
    double s = p + sz;
    double v = s - p;
    double t = (p - (s - v)) + (sz - v);
    double res = s + (t + err);
    return shift != 0 ? ldexp(res, -shift) : res;
}

float fmaf(float x, float y, float z) {
    return (float)((double)x * (double)y + (double)z);
}

double hypot(double x, double y) {
    if (isinf(x) || isinf(y)) return INFINITY;
    if (isnan(x) || isnan(y)) return NAN;
    x = fabs(x);
    y = fabs(y);
    if (x < y) { double t = x; x = y; y = t; }
    if (x == 0.0) return 0.0;
    double r = y / x;
    return x * sqrt(1.0 + r * r);
}

double cbrt(double x) {
    if (x == 0.0 || isnan(x) || isinf(x)) return x;
    int neg = x < 0.0;
    double ax = fabs(x);
    int e = 0;
    double m = frexp(ax, &e);
    int q = e / 3;
    int r = e - q * 3;
    if (r < 0) { r += 3; q--; }
    m = ldexp(m, r);
    double y = 0.5 + 0.5 * m;
    for (int i = 0; i < 8; i++) {
        y = (2.0 * y + m / (y * y)) / 3.0;
    }
    double res = ldexp(y, q);
    return neg ? -res : res;
}

// ---- Exponential and logarithmic functions ----

static const double M_LN2_HI = 6.93147180369123816490e-01;
static const double M_LN2_LO = 1.90821492927058770002e-10;
static const double M_INV_LN2 = 1.44269504088896338700e+00;

double exp(double x) {
    if (isnan(x)) return x;
    if (x > 709.782712893384) { errno = ERANGE; return INFINITY; }
    if (x < -745.1332191019412) { errno = ERANGE; return 0.0; }
    int k = (int)floor(x * M_INV_LN2 + 0.5);
    double r = (x - (double)k * M_LN2_HI) - (double)k * M_LN2_LO;
    double t = 1.0;
    double sum = 1.0;
    for (int i = 1; i <= 18; i++) {
        t *= r / (double)i;
        sum += t;
    }
    return ldexp(sum, k);
}

double exp2(double x) {
    if (isnan(x)) return x;
    if (x >= 1024.0) { errno = ERANGE; return INFINITY; }
    if (x <= -1075.0) { errno = ERANGE; return 0.0; }
    double k = floor(x + 0.5);
    if (x == k) return ldexp(1.0, (int)k);
    double r = (x - k) * (M_LN2_HI + M_LN2_LO);
    return ldexp(exp(r), (int)k);
}

double expm1(double x) {
    if (isnan(x) || x == 0.0) return x;
    if (fabs(x) < 1e-4) {
        return x * (1.0 + x * (0.5 + x * (1.0 / 6.0 + x * (1.0 / 24.0 + x / 120.0))));
    }
    if (x < -56.0) return -1.0;
    return exp(x) - 1.0;
}

double log(double x) {
    if (isnan(x)) return x;
    if (x < 0.0) { errno = EDOM; return NAN; }
    if (x == 0.0) { errno = ERANGE; return -INFINITY; }
    if (isinf(x)) return INFINITY;
    int e = 0;
    double m = frexp(x, &e);
    if (m < 0.7071067811865475) {
        m *= 2.0;
        e--;
    }
    double f = (m - 1.0) / (m + 1.0);
    double f2 = f * f;
    double term = f;
    double sum = 0.0;
    for (int i = 1; i <= 21; i += 2) {
        sum += term / (double)i;
        term *= f2;
    }
    return 2.0 * sum + (double)e * M_LN2_HI + (double)e * M_LN2_LO;
}

double log1p(double x) {
    if (isnan(x) || x == 0.0) return x;
    if (x < -1.0) { errno = EDOM; return NAN; }
    if (x == -1.0) { errno = ERANGE; return -INFINITY; }
    if (isinf(x)) return INFINITY;
    if (fabs(x) < 1e-4) {
        return x * (1.0 - x * (0.5 - x * (1.0 / 3.0 - x * (0.25 - x * 0.2))));
    }
    double u = 1.0 + x;
    if (u == 1.0) return x;
    return log(u) * (x / (u - 1.0));
}

double log2(double x) {
    if (isnan(x)) return x;
    if (x < 0.0) { errno = EDOM; return NAN; }
    if (x == 0.0) { errno = ERANGE; return -INFINITY; }
    if (isinf(x)) return INFINITY;
    int e = 0;
    double m = frexp(x, &e);
    if (m == 0.5) return (double)(e - 1);
    return (double)e + log(m) * M_INV_LN2;
}

double log10(double x) {
    if (isnan(x)) return x;
    if (x < 0.0) { errno = EDOM; return NAN; }
    if (x == 0.0) { errno = ERANGE; return -INFINITY; }
    if (isinf(x)) return INFINITY;
    if (x == 1.0) return 0.0;
    if (x >= 1.0 && x <= 1e15 && x == trunc(x)) {
        double p = 1.0;
        for (int k = 0; k <= 15; k++) {
            if (x == p) return (double)k;
            p *= 10.0;
        }
    }
    return log(x) * 0.43429448190325182765;
}

double pow(double x, double y) {
    if (y == 0.0) return 1.0;
    if (x == 1.0) return 1.0;
    if (isnan(x) || isnan(y)) return NAN;
    int y_int = (y == trunc(y) && fabs(y) < 0x1p52);
    int y_odd = y_int && (fmod(fabs(y), 2.0) == 1.0);
    if (isinf(y)) {
        double ax = fabs(x);
        if (ax == 1.0) return 1.0;
        if ((ax > 1.0) == (y > 0.0)) return INFINITY;
        return 0.0;
    }
    if (x == 0.0) {
        if (y < 0.0) {
            errno = ERANGE;
            return y_odd ? copysign(INFINITY, x) : INFINITY;
        }
        return y_odd ? x : 0.0;
    }
    if (isinf(x)) {
        if (x < 0.0) {
            if (y < 0.0) return y_odd ? -0.0 : 0.0;
            return y_odd ? -INFINITY : INFINITY;
        }
        return y < 0.0 ? 0.0 : INFINITY;
    }
    if (x < 0.0) {
        if (!y_int) { errno = EDOM; return NAN; }
        double r = exp(y * log(-x));
        return y_odd ? -r : r;
    }
    if (y_int && fabs(y) <= 64.0) {
        long long n = (long long)y;
        double base = n < 0 ? 1.0 / x : x;
        unsigned long long un = n < 0 ? (unsigned long long)(-n) : (unsigned long long)n;
        double acc = 1.0;
        while (un > 0) {
            if (un & 1ULL) acc *= base;
            base *= base;
            un >>= 1;
        }
        return acc;
    }
    return exp(y * log(x));
}

// ---- Trigonometric and hyperbolic functions ----

static const double PI_OVER_2_HI = 1.57079632679489655800e+00;
static const double PI_OVER_2_LO = 6.12323399573676603587e-17;
static const double INV_PI_OVER_2 = 6.36619772367581382433e-01;

static void reduce_trig(double x, int *quad, double *r) {
    double k = floor(x * INV_PI_OVER_2 + 0.5);
    *quad = ((int)(long long)fmod(k, 4.0) + 4) & 3;
    *r = (x - k * PI_OVER_2_HI) - k * PI_OVER_2_LO;
}

static double kernel_sin(double x) {
    double x2 = x * x;
    double term = x;
    double sum = x;
    for (int i = 1; i <= 9; i++) {
        term *= -x2 / (double)((2 * i) * (2 * i + 1));
        sum += term;
    }
    return sum;
}

static double kernel_cos(double x) {
    double x2 = x * x;
    double term = 1.0;
    double sum = 1.0;
    for (int i = 1; i <= 9; i++) {
        term *= -x2 / (double)((2 * i - 1) * (2 * i));
        sum += term;
    }
    return sum;
}

double sin(double x) {
    if (isnan(x) || isinf(x)) return NAN;
    if (x == 0.0) return x;
    int q = 0;
    double r = 0.0;
    reduce_trig(x, &q, &r);
    switch (q) {
        case 0: return kernel_sin(r);
        case 1: return kernel_cos(r);
        case 2: return -kernel_sin(r);
        default: return -kernel_cos(r);
    }
}

double cos(double x) {
    if (isnan(x) || isinf(x)) return NAN;
    int q = 0;
    double r = 0.0;
    reduce_trig(x, &q, &r);
    switch (q) {
        case 0: return kernel_cos(r);
        case 1: return -kernel_sin(r);
        case 2: return -kernel_cos(r);
        default: return kernel_sin(r);
    }
}

double tan(double x) {
    if (isnan(x) || isinf(x)) return NAN;
    if (x == 0.0) return x;
    int q = 0;
    double r = 0.0;
    reduce_trig(x, &q, &r);
    double s = kernel_sin(r);
    double c = kernel_cos(r);
    return (q & 1) ? (-c / s) : (s / c);
}

double atan(double x) {
    if (isnan(x) || x == 0.0) return x;
    int neg = x < 0.0;
    double ax = fabs(x);
    if (isinf(ax)) return neg ? -PI_OVER_2_HI : PI_OVER_2_HI;
    double res;
    if (ax > 2.414213562373095) {
        res = PI_OVER_2_HI - atan(1.0 / ax);
    } else if (ax > 0.41421356237309505) {
        res = 0.78539816339744830962 + atan((ax - 1.0) / (ax + 1.0));
    } else {
        double x2 = ax * ax;
        double term = ax;
        res = ax;
        for (int i = 1; i <= 18; i++) {
            term *= -x2;
            res += term / (double)(2 * i + 1);
        }
    }
    return neg ? -res : res;
}

double atan2(double y, double x) {
    if (isnan(x) || isnan(y)) return NAN;
    double pi = 3.14159265358979323846;
    if (x == 0.0) {
        if (y > 0.0) return PI_OVER_2_HI;
        if (y < 0.0) return -PI_OVER_2_HI;
        if (signbit(x)) return signbit(y) ? -pi : pi;
        return y;
    }
    if (isinf(y) && isinf(x)) {
        double a = (x > 0.0) ? (pi * 0.25) : (pi * 0.75);
        return y < 0.0 ? -a : a;
    }
    if (x > 0.0) return atan(y / x);
    if (y >= 0.0) return atan(y / x) + pi;
    return atan(y / x) - pi;
}

double asin(double x) {
    if (isnan(x) || x == 0.0) return x;
    if (fabs(x) > 1.0) { errno = EDOM; return NAN; }
    if (x == 1.0) return PI_OVER_2_HI;
    if (x == -1.0) return -PI_OVER_2_HI;
    return atan2(x, sqrt(1.0 - x * x));
}

double acos(double x) {
    if (isnan(x)) return x;
    if (fabs(x) > 1.0) { errno = EDOM; return NAN; }
    return atan2(sqrt(1.0 - x * x), x);
}

double sinh(double x) {
    if (isnan(x) || x == 0.0 || isinf(x)) return x;
    if (fabs(x) < 1e-4) return x * (1.0 + x * x / 6.0);
    if (fabs(x) > 709.78) {
        double e = exp(fabs(x) * 0.5);
        double r = (0.5 * e) * e;
        return x < 0.0 ? -r : r;
    }
    double e = exp(fabs(x));
    double r = 0.5 * (e - 1.0 / e);
    return x < 0.0 ? -r : r;
}

double cosh(double x) {
    if (isnan(x)) return x;
    double ax = fabs(x);
    if (isinf(ax)) return INFINITY;
    if (ax > 709.78) {
        double e = exp(ax * 0.5);
        return (0.5 * e) * e;
    }
    double e = exp(ax);
    return 0.5 * (e + 1.0 / e);
}

double tanh(double x) {
    if (isnan(x) || x == 0.0) return x;
    if (x > 20.0) return 1.0;
    if (x < -20.0) return -1.0;
    double e2 = expm1(2.0 * x);
    return e2 / (e2 + 2.0);
}

double asinh(double x) {
    if (isnan(x) || x == 0.0 || isinf(x)) return x;
    int neg = x < 0.0;
    double ax = fabs(x);
    double r = ax > 1e8 ? (log(ax) + M_LN2_HI) : log1p(ax + ax * ax / (1.0 + sqrt(1.0 + ax * ax)));
    return neg ? -r : r;
}

double acosh(double x) {
    if (isnan(x)) return x;
    if (x < 1.0) { errno = EDOM; return NAN; }
    if (isinf(x)) return INFINITY;
    if (x > 1e8) return log(x) + M_LN2_HI;
    return log1p((x - 1.0) + sqrt((x - 1.0) * (x + 1.0)));
}

double atanh(double x) {
    if (isnan(x) || x == 0.0) return x;
    if (fabs(x) > 1.0) { errno = EDOM; return NAN; }
    if (x == 1.0) { errno = ERANGE; return INFINITY; }
    if (x == -1.0) { errno = ERANGE; return -INFINITY; }
    return 0.5 * log1p(2.0 * x / (1.0 - x));
}

// ---- Special functions: erf, erfc, lgamma, tgamma ----

double erf(double x) {
    if (isnan(x) || x == 0.0) return x;
    if (isinf(x)) return x > 0.0 ? 1.0 : -1.0;
    int neg = x < 0.0;
    double ax = fabs(x);
    double r;
    if (ax < 3.5) {
        double term = ax;
        double sum = ax;
        double x2 = ax * ax;
        for (int n = 1; n <= 45; n++) {
            term *= -x2 / (double)n;
            sum += term / (double)(2 * n + 1);
        }
        r = sum * 1.12837916709551257390; // 2 / sqrt(pi)
    } else {
        r = 1.0 - erfc(ax);
    }
    return neg ? -r : r;
}

double erfc(double x) {
    if (isnan(x)) return x;
    if (x < 0.0) return 2.0 - erfc(-x);
    if (x < 3.5) return 1.0 - erf(x);
    if (x > 28.0) return 0.0;
    // Continued fraction for erfc(x) = exp(-x^2)/(sqrt(pi)) * 1/(x + 1/2 / (x + 2/2 / ...))
    double b = x;
    double cf = 0.0;
    for (int n = 40; n >= 1; n--) {
        cf = (0.5 * (double)n) / (b + cf);
    }
    return exp(-x * x) * 0.56418958354775628695 / (b + cf);
}

static double lanczos_lgamma(double z) {
    static const double p[] = {
        676.5203681218851, -1259.1392167224028, 771.32342877765313,
        -176.61502916214059, 12.507343278686905, -0.13857109526572012,
        9.9843695780195716e-6, 1.5056327351493116e-7
    };
    z -= 1.0;
    double x = 0.99999999999980993;
    for (int i = 0; i < 8; i++) {
        x += p[i] / (z + (double)(i + 1));
    }
    double t = z + 7.5;
    return 0.91893853320467274178 + (z + 0.5) * log(t) - t + log(x);
}

double lgamma(double x) {
    if (isnan(x)) return x;
    if (isinf(x)) return INFINITY;
    if (x <= 0.0 && x == floor(x)) { errno = ERANGE; return INFINITY; }
    if (x < 0.5) {
        double pi = 3.14159265358979323846;
        return log(pi / fabs(sin(pi * x))) - lanczos_lgamma(1.0 - x);
    }
    return lanczos_lgamma(x);
}

double tgamma(double x) {
    if (isnan(x)) return x;
    if (x == 0.0) { errno = ERANGE; return copysign(INFINITY, x); }
    if (x < 0.0 && (isinf(x) || x == floor(x))) { errno = EDOM; return NAN; }
    if (isinf(x)) return INFINITY;
    if (x < 0.5) {
        double pi = 3.14159265358979323846;
        return pi / (sin(pi * x) * exp(lanczos_lgamma(1.0 - x)));
    }
    return exp(lanczos_lgamma(x));
}

// ---- Single-precision (`float`) wrappers ----

float logf(float x) { return (float)log((double)x); }
float log10f(float x) { return (float)log10((double)x); }
float log2f(float x) { return (float)log2((double)x); }
float log1pf(float x) { return (float)log1p((double)x); }
float expf(float x) { return (float)exp((double)x); }
float exp2f(float x) { return (float)exp2((double)x); }
float expm1f(float x) { return (float)expm1((double)x); }
float powf(float x, float y) { return (float)pow((double)x, (double)y); }
float roundf(float x) { return (float)round((double)x); }
float nearbyintf(float x) { return (float)nearbyint((double)x); }
float rintf(float x) { return (float)rint((double)x); }
long lrintf(float x) { return lrint((double)x); }
long long llrintf(float x) { return llrint((double)x); }
long lroundf(float x) { return lround((double)x); }
long long llroundf(float x) { return llround((double)x); }
float fmodf(float x, float y) { return (float)fmod((double)x, (double)y); }
float remainderf(float x, float y) { return (float)remainder((double)x, (double)y); }
float remquof(float x, float y, int *quo) { return (float)remquo((double)x, (double)y, quo); }
int ilogbf(float x) { return ilogb((double)x); }
float logbf(float x) { return (float)logb((double)x); }
float sinf(float x) { return (float)sin((double)x); }
float cosf(float x) { return (float)cos((double)x); }
float tanf(float x) { return (float)tan((double)x); }
float atanf(float x) { return (float)atan((double)x); }
float atan2f(float y, float x) { return (float)atan2((double)y, (double)x); }
float asinf(float x) { return (float)asin((double)x); }
float acosf(float x) { return (float)acos((double)x); }
float asinhf(float x) { return (float)asinh((double)x); }
float acoshf(float x) { return (float)acosh((double)x); }
float atanhf(float x) { return (float)atanh((double)x); }
float sinhf(float x) { return (float)sinh((double)x); }
float coshf(float x) { return (float)cosh((double)x); }
float tanhf(float x) { return (float)tanh((double)x); }
float frexpf(float x, int *exp) { return (float)frexp((double)x, exp); }
float ldexpf(float x, int exp) { return (float)ldexp((double)x, exp); }
float modff(float x, float *iptr) {
    double ip = 0.0;
    double r = modf((double)x, &ip);
    *iptr = (float)ip;
    return (float)r;
}
float tgammaf(float x) { return (float)tgamma((double)x); }
float lgammaf(float x) { return (float)lgamma((double)x); }
float erff(float x) { return (float)erf((double)x); }
float erfcf(float x) { return (float)erfc((double)x); }
float hypotf(float x, float y) { return (float)hypot((double)x, (double)y); }
float fminf(float x, float y) { return (float)fmin((double)x, (double)y); }
float fmaxf(float x, float y) { return (float)fmax((double)x, (double)y); }
float cbrtf(float x) { return (float)cbrt((double)x); }

// ---- `long double` variants (narrowed via binary64 without pulling `float128.c`) ----

long double logl(long double x) { return __wasi_f64_to_ldbl(log(__wasi_ldbl_to_f64(x))); }
long double log10l(long double x) { return __wasi_f64_to_ldbl(log10(__wasi_ldbl_to_f64(x))); }
long double log2l(long double x) { return __wasi_f64_to_ldbl(log2(__wasi_ldbl_to_f64(x))); }
long double log1pl(long double x) { return __wasi_f64_to_ldbl(log1p(__wasi_ldbl_to_f64(x))); }
long double exp2l(long double x) { return __wasi_f64_to_ldbl(exp2(__wasi_ldbl_to_f64(x))); }
long double expl(long double x) { return __wasi_f64_to_ldbl(exp(__wasi_ldbl_to_f64(x))); }
long double expm1l(long double x) { return __wasi_f64_to_ldbl(expm1(__wasi_ldbl_to_f64(x))); }
long double roundl(long double x) { return __wasi_f64_to_ldbl(round(__wasi_ldbl_to_f64(x))); }
long double sinl(long double x) { return __wasi_f64_to_ldbl(sin(__wasi_ldbl_to_f64(x))); }
long double cosl(long double x) { return __wasi_f64_to_ldbl(cos(__wasi_ldbl_to_f64(x))); }
long double tanl(long double x) { return __wasi_f64_to_ldbl(tan(__wasi_ldbl_to_f64(x))); }
long double atanl(long double x) { return __wasi_f64_to_ldbl(atan(__wasi_ldbl_to_f64(x))); }
long double asinl(long double x) { return __wasi_f64_to_ldbl(asin(__wasi_ldbl_to_f64(x))); }
long double acosl(long double x) { return __wasi_f64_to_ldbl(acos(__wasi_ldbl_to_f64(x))); }
long double sinhl(long double x) { return __wasi_f64_to_ldbl(sinh(__wasi_ldbl_to_f64(x))); }
long double coshl(long double x) { return __wasi_f64_to_ldbl(cosh(__wasi_ldbl_to_f64(x))); }
long double tanhl(long double x) { return __wasi_f64_to_ldbl(tanh(__wasi_ldbl_to_f64(x))); }
long double asinhl(long double x) { return __wasi_f64_to_ldbl(asinh(__wasi_ldbl_to_f64(x))); }
long double acoshl(long double x) { return __wasi_f64_to_ldbl(acosh(__wasi_ldbl_to_f64(x))); }
long double atanhl(long double x) { return __wasi_f64_to_ldbl(atanh(__wasi_ldbl_to_f64(x))); }
long double tgammal(long double x) { return __wasi_f64_to_ldbl(tgamma(__wasi_ldbl_to_f64(x))); }
long double lgammal(long double x) { return __wasi_f64_to_ldbl(lgamma(__wasi_ldbl_to_f64(x))); }
long double erfl(long double x) { return __wasi_f64_to_ldbl(erf(__wasi_ldbl_to_f64(x))); }
long double erfcl(long double x) { return __wasi_f64_to_ldbl(erfc(__wasi_ldbl_to_f64(x))); }
long double nearbyintl(long double x) { return __wasi_f64_to_ldbl(nearbyint(__wasi_ldbl_to_f64(x))); }
long double rintl(long double x) { return __wasi_f64_to_ldbl(rint(__wasi_ldbl_to_f64(x))); }
long double cbrtl(long double x) { return __wasi_f64_to_ldbl(cbrt(__wasi_ldbl_to_f64(x))); }
long double sqrtl(long double x) { return __wasi_f64_to_ldbl(__builtin_sqrt(__wasi_ldbl_to_f64(x))); }
long double fabsl(long double x) { return __wasi_f64_to_ldbl(__builtin_fabs(__wasi_ldbl_to_f64(x))); }
long double floorl(long double x) { return __wasi_f64_to_ldbl(__builtin_floor(__wasi_ldbl_to_f64(x))); }
long double ceill(long double x) { return __wasi_f64_to_ldbl(__builtin_ceil(__wasi_ldbl_to_f64(x))); }
long double truncl(long double x) { return __wasi_f64_to_ldbl(__builtin_trunc(__wasi_ldbl_to_f64(x))); }
long double powl(long double x, long double y) {
    return __wasi_f64_to_ldbl(pow(__wasi_ldbl_to_f64(x), __wasi_ldbl_to_f64(y)));
}
long double fmodl(long double x, long double y) {
    return __wasi_f64_to_ldbl(fmod(__wasi_ldbl_to_f64(x), __wasi_ldbl_to_f64(y)));
}
long double atan2l(long double x, long double y) {
    return __wasi_f64_to_ldbl(atan2(__wasi_ldbl_to_f64(x), __wasi_ldbl_to_f64(y)));
}
long double hypotl(long double x, long double y) {
    return __wasi_f64_to_ldbl(hypot(__wasi_ldbl_to_f64(x), __wasi_ldbl_to_f64(y)));
}
long double fminl(long double x, long double y) {
    return __wasi_f64_to_ldbl(fmin(__wasi_ldbl_to_f64(x), __wasi_ldbl_to_f64(y)));
}
long double fmaxl(long double x, long double y) {
    return __wasi_f64_to_ldbl(fmax(__wasi_ldbl_to_f64(x), __wasi_ldbl_to_f64(y)));
}
long double nanl(const char *tagp) { return __wasi_f64_to_ldbl(nan(tagp)); }
long double nextafterl(long double x, long double y) {
    return __wasi_f64_to_ldbl(nextafter(__wasi_ldbl_to_f64(x), __wasi_ldbl_to_f64(y)));
}
long double nexttowardl(long double x, long double y) {
    return __wasi_f64_to_ldbl(nextafter(__wasi_ldbl_to_f64(x), __wasi_ldbl_to_f64(y)));
}
long double remainderl(long double x, long double y) {
    return __wasi_f64_to_ldbl(remainder(__wasi_ldbl_to_f64(x), __wasi_ldbl_to_f64(y)));
}
long double remquol(long double x, long double y, int *quo) {
    return __wasi_f64_to_ldbl(remquo(__wasi_ldbl_to_f64(x), __wasi_ldbl_to_f64(y), quo));
}
long double ldexpl(long double x, int exp) { return __wasi_f64_to_ldbl(ldexp(__wasi_ldbl_to_f64(x), exp)); }
long double frexpl(long double x, int *exp) { return __wasi_f64_to_ldbl(frexp(__wasi_ldbl_to_f64(x), exp)); }
long double modfl(long double x, long double *iptr) {
    double ip = 0.0;
    double r = modf(__wasi_ldbl_to_f64(x), &ip);
    *iptr = __wasi_f64_to_ldbl(ip);
    return __wasi_f64_to_ldbl(r);
}
int ilogbl(long double x) { return ilogb(__wasi_ldbl_to_f64(x)); }
long double logbl(long double x) { return __wasi_f64_to_ldbl(logb(__wasi_ldbl_to_f64(x))); }
long lroundl(long double x) { return lround(__wasi_ldbl_to_f64(x)); }
long long llroundl(long double x) { return llround(__wasi_ldbl_to_f64(x)); }
long lrintl(long double x) { return lrint(__wasi_ldbl_to_f64(x)); }
long long llrintl(long double x) { return llrint(__wasi_ldbl_to_f64(x)); }

#endif /* __wasi__ */
