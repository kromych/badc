// The WASI targets' <math.h> manipulation, rounding, remainder, fma, hypot
// and cbrt functions. cbrt ports the libm crate 0.2.16, as src/math does, so
// a module computes the interpreter's results; truncl, floorl, ceill,
// roundl, sqrtl, fmodl and fmal call float128.c; the rest port musl's
// src/math. wasi_math.LICENSE gives the licenses and lists the files
// ported; their notices follow.
/*-
 * Copyright (c) 2005-2011 David Schultz <das@FreeBSD.ORG>
 * All rights reserved.
 *
 * Redistribution and use in source and binary forms, with or without
 * modification, are permitted provided that the following conditions
 * are met:
 * 1. Redistributions of source code must retain the above copyright
 *    notice, this list of conditions and the following disclaimer.
 * 2. Redistributions in binary form must reproduce the above copyright
 *    notice, this list of conditions and the following disclaimer in the
 *    documentation and/or other materials provided with the distribution.
 *
 * THIS SOFTWARE IS PROVIDED BY THE AUTHOR AND CONTRIBUTORS ``AS IS'' AND
 * ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
 * IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
 * ARE DISCLAIMED.  IN NO EVENT SHALL THE AUTHOR OR CONTRIBUTORS BE LIABLE
 * FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
 * DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS
 * OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION)
 * HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
 * LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY
 * OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF
 * SUCH DAMAGE.
 */
/*
 * Copyright (c) 2021-2022 Alexei Sibidanov.
 * SPDX-License-Identifier: MIT
 */
/*
 * Conversion to float by Ian Lance Taylor, Cygnus Support, ian@cygnus.com.
 * Debugged and optimized by Bruce D. Evans.
 */
/*
 * ====================================================
 * Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
 *
 * Developed at SunPro, a Sun Microsystems, Inc. business.
 * Permission to use, copy, modify, and distribute this
 * software is freely granted, provided that this notice
 * is preserved.
 * ====================================================
 */

/*
 * ====================================================
 * Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
 * Copyright (c) 2009-2011, Bruce D. Evans, Steven G. Kargl, David Schultz.
 *
 * Developed at SunPro, a Sun Microsystems, Inc. business.
 * Permission to use, copy, modify, and distribute this
 * software is freely granted, provided that this notice
 * is preserved.
 * ====================================================
 *
 * The argument reduction and testing for exceptional cases was
 * written by Steven G. Kargl with input from Bruce D. Evans
 * and David A. Schultz.
 */

#ifdef __wasi__

#include <float.h>
#include <math.h>
#include <stdint.h>

// musl's internal libm.h, as far as these sources use it.
#define WANT_ROUNDING 1
#define TOINT_INTRINSICS 0
#define issignaling_inline(x) 0
#define issignalingf_inline(x) 0
#define predict_true(x) __builtin_expect(!!(x), 1)
#define predict_false(x) __builtin_expect(x, 0)

static inline float eval_as_float(float x) { return x; }
static inline double eval_as_double(double x) { return x; }
static inline float fp_barrierf(float x) { volatile float y = x; return y; }
static inline double fp_barrier(double x) { volatile double y = x; return y; }
static inline void fp_force_evalf(float x) { volatile float y; y = x; }
static inline void fp_force_eval(double x) { volatile double y; y = x; }
#define FORCE_EVAL(x) do { \
	if (sizeof(x) == sizeof(float)) fp_force_evalf(x); \
	else fp_force_eval(x); \
} while (0)

static inline uint32_t asuint(float f) { union {float f; uint32_t i;} u = {f}; return u.i; }
static inline float asfloat(uint32_t i) { union {uint32_t i; float f;} u = {i}; return u.f; }
static inline uint64_t asuint64(double f) { union {double f; uint64_t i;} u = {f}; return u.i; }
static inline double asdouble(uint64_t i) { union {uint64_t i; double f;} u = {i}; return u.f; }

/* The NaN among a and b, a first, made quiet: src/math's choice, which no
 * engine's NaN propagation decides. */
static double first_nan(double a, double b)
{
	return asdouble((isnan(a) ? asuint64(a) : asuint64(b)) | 1ULL << 51);
}

static float first_nanf(float a, float b)
{
	return asfloat((isnan(a) ? asuint(a) : asuint(b)) | 1U << 22);
}

#define EXTRACT_WORDS(hi,lo,d) do { \
	uint64_t __u = asuint64(d); \
	(hi) = __u >> 32; \
	(lo) = (uint32_t)__u; \
} while (0)
#define GET_HIGH_WORD(hi,d) do { (hi) = asuint64(d) >> 32; } while (0)
#define GET_LOW_WORD(lo,d) do { (lo) = (uint32_t)asuint64(d); } while (0)
#define INSERT_WORDS(d,hi,lo) do { \
	(d) = asdouble(((uint64_t)(hi)<<32) | (uint32_t)(lo)); \
} while (0)
#define SET_HIGH_WORD(d,hi) INSERT_WORDS(d, hi, (uint32_t)asuint64(d))
#define SET_LOW_WORD(d,lo) INSERT_WORDS(d, asuint64(d)>>32, lo)
#define GET_FLOAT_WORD(w,d) do { (w) = asuint(d); } while (0)
#define SET_FLOAT_WORD(d,w) do { (d) = asfloat(w); } while (0)

double __math_xflow(uint32_t, double);
double __math_oflow(uint32_t);
double __math_uflow(uint32_t);
double __math_divzero(uint32_t);
double __math_invalid(double);
float __math_xflowf(uint32_t, float);
float __math_oflowf(uint32_t);
float __math_uflowf(uint32_t);
float __math_divzerof(uint32_t);
float __math_invalidf(float);
#include <fenv.h>
#include <limits.h>
#include <stdlib.h>

#define a_clz_64(x) __builtin_clzll(x)

extern double __wasi_ldbl_to_f64(long double ld);
extern long double __wasi_f64_to_ldbl(double d);

// A binary128 `long double` read through its encoding (musl's ldshape), so
// a comparison with it needs no binary128 arithmetic.
union ldshape {
	long double f;
	struct { uint64_t lo; uint32_t mid; uint16_t top; uint16_t se; } i;
	struct { uint64_t lo, hi; } i2;
};

static int ld_isnan(long double y)
{
	union ldshape u = {y};
	uint64_t hi = u.i2.hi & 0x7fffffffffffffffULL;
	return hi > 0x7fff000000000000ULL || (hi == 0x7fff000000000000ULL && u.i2.lo);
}

static int ld_signbit(long double y)
{
	union ldshape u = {y};
	return u.i2.hi >> 63;
}

// The order of x and y, which is not a NaN: -1, 0 or 1.
static int ld_cmp(double x, long double y)
{
	union ldshape a = {__wasi_f64_to_ldbl(x)}, b = {y};
	uint64_t ah = a.i2.hi & 0x7fffffffffffffffULL, bh = b.i2.hi & 0x7fffffffffffffffULL;
	int as = a.i2.hi >> 63, bs = b.i2.hi >> 63, m;

	if ((ah | a.i2.lo | bh | b.i2.lo) == 0)
		return 0;
	if (as != bs)
		return as ? -1 : 1;
	m = ah != bh ? (ah < bh ? -1 : 1) : a.i2.lo != b.i2.lo ? (a.i2.lo < b.i2.lo ? -1 : 1) : 0;
	return as ? -m : m;
}

// The functions <math.h> binds to Wasm instructions, defined so their
// addresses can be taken.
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

// <fenv.h>: Wasm arithmetic rounds to nearest and records no exception, so
// the rounding mode and the flags are software state that rint, nearbyint
// and fmaf read.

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

double nan(const char *tagp) {
    unsigned long long payload = 0;
    if (tagp && *tagp) {
        char *end = 0;
        payload = strtoull(tagp, &end, 0);
        if (!end || *end != '\0') payload = 0;
    }
    return asdouble(0x7FF8000000000000ULL | (payload & 0x0007FFFFFFFFFFFFULL));
}

float nanf(const char *tagp) {
    unsigned int payload = 0;
    if (tagp && *tagp) {
        char *end = 0;
        payload = (unsigned int)strtoul(tagp, &end, 0);
        if (!end || *end != '\0') payload = 0;
    }
    return asfloat(0x7FC00000U | (payload & 0x003FFFFFU));
}


/* src/badc_codegen/math/__math_xflow.c */
double __math_xflow(uint32_t sign, double y)
{
	return eval_as_double(fp_barrier(sign ? -y : y) * y);
}

/* src/badc_codegen/math/__math_oflow.c */
double __math_oflow(uint32_t sign)
{
	return __math_xflow(sign, 0x1p769);
}

/* src/badc_codegen/math/__math_uflow.c */
double __math_uflow(uint32_t sign)
{
	return __math_xflow(sign, 0x1p-767);
}

/* src/badc_codegen/math/__math_divzero.c */
double __math_divzero(uint32_t sign)
{
	return fp_barrier(sign ? -1.0 : 1.0) / 0.0;
}

/* src/badc_codegen/math/__math_invalid.c */
double __math_invalid(double x)
{
	return (x - x) / (x - x);
}

/* src/badc_codegen/math/__math_xflowf.c */
float __math_xflowf(uint32_t sign, float y)
{
	return eval_as_float(fp_barrierf(sign ? -y : y) * y);
}

/* src/badc_codegen/math/__math_oflowf.c */
float __math_oflowf(uint32_t sign)
{
	return __math_xflowf(sign, 0x1p97f);
}

/* src/badc_codegen/math/__math_uflowf.c */
float __math_uflowf(uint32_t sign)
{
	return __math_xflowf(sign, 0x1p-95f);
}

/* src/badc_codegen/math/__math_divzerof.c */
float __math_divzerof(uint32_t sign)
{
	return fp_barrierf(sign ? -1.0f : 1.0f) / 0.0f;
}

/* src/badc_codegen/math/__math_invalidf.c */
float __math_invalidf(float x)
{
	return (x - x) / (x - x);
}

/* src/badc_codegen/math/frexp.c */
double frexp(double x, int *e)
{
	union { double d; uint64_t i; } y = { x };
	int ee = y.i>>52 & 0x7ff;

	if (!ee) {
		if (x) {
			x = frexp(x*0x1p64, e);
			*e -= 64;
		} else *e = 0;
		return x;
	} else if (ee == 0x7ff) {
		return x;
	}

	*e = ee - 0x3fe;
	y.i &= 0x800fffffffffffffull;
	y.i |= 0x3fe0000000000000ull;
	return y.d;
}

/* src/badc_codegen/math/frexpf.c */
float frexpf(float x, int *e)
{
	union { float f; uint32_t i; } y = { x };
	int ee = y.i>>23 & 0xff;

	if (!ee) {
		if (x) {
			x = frexpf(x*0x1p64, e);
			*e -= 64;
		} else *e = 0;
		return x;
	} else if (ee == 0xff) {
		return x;
	}

	*e = ee - 0x7e;
	y.i &= 0x807ffffful;
	y.i |= 0x3f000000ul;
	return y.f;
}

/* src/badc_codegen/math/scalbn.c, as ldexp */
double ldexp(double x, int n)
{
	union {double f; uint64_t i;} u;
	double_t y = x;

	if (n > 1023) {
		y *= 0x1p1023;
		n -= 1023;
		if (n > 1023) {
			y *= 0x1p1023;
			n -= 1023;
			if (n > 1023)
				n = 1023;
		}
	} else if (n < -1022) {

		y *= 0x1p-1022 * 0x1p53;
		n += 1022 - 53;
		if (n < -1022) {
			y *= 0x1p-1022 * 0x1p53;
			n += 1022 - 53;
			if (n < -1022)
				n = -1022;
		}
	}
	u.i = (uint64_t)(0x3ff+n)<<52;
	x = y * u.f;
	return x;
}

/* src/badc_codegen/math/scalbnf.c, as ldexpf */
float ldexpf(float x, int n)
{
	union {float f; uint32_t i;} u;
	float_t y = x;

	if (n > 127) {
		y *= 0x1p127f;
		n -= 127;
		if (n > 127) {
			y *= 0x1p127f;
			n -= 127;
			if (n > 127)
				n = 127;
		}
	} else if (n < -126) {
		y *= 0x1p-126f * 0x1p24f;
		n += 126 - 24;
		if (n < -126) {
			y *= 0x1p-126f * 0x1p24f;
			n += 126 - 24;
			if (n < -126)
				n = -126;
		}
	}
	u.i = (uint32_t)(0x7f+n)<<23;
	x = y * u.f;
	return x;
}

/* src/badc_codegen/math/modf.c */
double modf(double x, double *iptr)
{
	union {double f; uint64_t i;} u = {x};
	uint64_t mask;
	int e = (int)(u.i>>52 & 0x7ff) - 0x3ff;

	if (e >= 52) {
		*iptr = x;
		if (e == 0x400 && u.i<<12 != 0)
			return x;
		u.i &= 1ULL<<63;
		return u.f;
	}

	if (e < 0) {
		u.i &= 1ULL<<63;
		*iptr = u.f;
		return x;
	}

	mask = -1ULL>>12>>e;
	if ((u.i & mask) == 0) {
		*iptr = x;
		u.i &= 1ULL<<63;
		return u.f;
	}
	u.i &= ~mask;
	*iptr = u.f;
	return x - u.f;
}

/* src/badc_codegen/math/modff.c */
float modff(float x, float *iptr)
{
	union {float f; uint32_t i;} u = {x};
	uint32_t mask;
	int e = (int)(u.i>>23 & 0xff) - 0x7f;

	if (e >= 23) {
		*iptr = x;
		if (e == 0x80 && u.i<<9 != 0) {
			return x;
		}
		u.i &= 0x80000000;
		return u.f;
	}

	if (e < 0) {
		u.i &= 0x80000000;
		*iptr = u.f;
		return x;
	}

	mask = 0x007fffff>>e;
	if ((u.i & mask) == 0) {
		*iptr = x;
		u.i &= 0x80000000;
		return u.f;
	}
	u.i &= ~mask;
	*iptr = u.f;
	return x - u.f;
}

/* src/badc_codegen/math/round.c */
#if FLT_EVAL_METHOD==0 || FLT_EVAL_METHOD==1
#define EPS DBL_EPSILON
#elif FLT_EVAL_METHOD==2
#define EPS LDBL_EPSILON
#endif
static const double_t toint = 1/EPS;

double round(double x)
{
	union {double f; uint64_t i;} u = {x};
	int e = u.i >> 52 & 0x7ff;
	double_t y;

	if (e >= 0x3ff+52)
		return x;
	if (u.i >> 63)
		x = -x;
	if (e < 0x3ff-1) {

		FORCE_EVAL(x + toint);
		return 0*u.f;
	}
	y = x + toint - toint - x;
	if (y > 0.5)
		y = y + x - 1;
	else if (y <= -0.5)
		y = y + x + 1;
	else
		y = y + x;
	if (u.i >> 63)
		y = -y;
	return y;
}
#undef EPS

/* src/badc_codegen/math/roundf.c */
#if FLT_EVAL_METHOD==0
#define EPS FLT_EPSILON
#elif FLT_EVAL_METHOD==1
#define EPS DBL_EPSILON
#elif FLT_EVAL_METHOD==2
#define EPS LDBL_EPSILON
#endif
static const float_t tointf = 1/EPS;

float roundf(float x)
{
	union {float f; uint32_t i;} u = {x};
	int e = u.i >> 23 & 0xff;
	float_t y;

	if (e >= 0x7f+23)
		return x;
	if (u.i >> 31)
		x = -x;
	if (e < 0x7f-1) {
		FORCE_EVAL(x + tointf);
		return 0*u.f;
	}
	y = x + tointf - tointf - x;
	if (y > 0.5f)
		y = y + x - 1;
	else if (y <= -0.5f)
		y = y + x + 1;
	else
		y = y + x;
	if (u.i >> 31)
		y = -y;
	return y;
}
#undef EPS

/* origin: musl src/badc_codegen/math/rint.c; other rounding directions come from fegetround */
#if FLT_EVAL_METHOD==0 || FLT_EVAL_METHOD==1
#define EPS DBL_EPSILON
#elif FLT_EVAL_METHOD==2
#define EPS LDBL_EPSILON
#endif
static const double_t rint_toint = 1/EPS;

static double rint_to_nearest(double x)
{
	union {double f; uint64_t i;} u = {x};
	int e = u.i>>52 & 0x7ff;
	int s = u.i>>63;
	double_t y;

	if (e >= 0x3ff+52)
		return x;
	if (s)
		y = x - rint_toint + rint_toint;
	else
		y = x + rint_toint - rint_toint;
	if (y == 0)
		return s ? -0.0 : 0;
	return y;
}

double rint(double x)
{
	switch (g_fe_round) {
	case FE_DOWNWARD: return floor(x);
	case FE_UPWARD: return ceil(x);
	case FE_TOWARDZERO: return trunc(x);
	}
	return rint_to_nearest(x);
}
#undef EPS

/* origin: musl src/badc_codegen/math/rintf.c; other rounding directions come from fegetround */
#if FLT_EVAL_METHOD==0
#define EPS FLT_EPSILON
#elif FLT_EVAL_METHOD==1
#define EPS DBL_EPSILON
#elif FLT_EVAL_METHOD==2
#define EPS LDBL_EPSILON
#endif
static const float_t rintf_toint = 1/EPS;

static float rintf_to_nearest(float x)
{
	union {float f; uint32_t i;} u = {x};
	int e = u.i>>23 & 0xff;
	int s = u.i>>31;
	float_t y;

	if (e >= 0x7f+23)
		return x;
	if (s)
		y = x - rintf_toint + rintf_toint;
	else
		y = x + rintf_toint - rintf_toint;
	if (y == 0)
		return s ? -0.0f : 0.0f;
	return y;
}

float rintf(float x)
{
	switch (g_fe_round) {
	case FE_DOWNWARD: return floorf(x);
	case FE_UPWARD: return ceilf(x);
	case FE_TOWARDZERO: return truncf(x);
	}
	return rintf_to_nearest(x);
}
#undef EPS

/* src/badc_codegen/math/nearbyint.c */
double nearbyint(double x)
{
#ifdef FE_INEXACT
	#pragma STDC FENV_ACCESS ON
	int e;

	e = fetestexcept(FE_INEXACT);
#endif
	x = rint(x);
#ifdef FE_INEXACT
	if (!e)
		feclearexcept(FE_INEXACT);
#endif
	return x;
}

/* src/badc_codegen/math/nearbyintf.c */
float nearbyintf(float x)
{
#ifdef FE_INEXACT
	#pragma STDC FENV_ACCESS ON
	int e;

	e = fetestexcept(FE_INEXACT);
#endif
	x = rintf(x);
#ifdef FE_INEXACT
	if (!e)
		feclearexcept(FE_INEXACT);
#endif
	return x;
}

/* origin: musl src/badc_codegen/math/lrint.c, its generic form, so rint takes the rounding mode */
long lrint(double x)
{
	return rint(x);
}

/* src/badc_codegen/math/lrintf.c */
long lrintf(float x)
{
	return rintf(x);
}

/* src/badc_codegen/math/llrint.c */
long long llrint(double x)
{
	return rint(x);
}

/* src/badc_codegen/math/llrintf.c */
long long llrintf(float x)
{
	return rintf(x);
}

/* src/badc_codegen/math/lround.c */
long lround(double x)
{
	return round(x);
}

/* src/badc_codegen/math/lroundf.c */
long lroundf(float x)
{
	return roundf(x);
}

/* src/badc_codegen/math/llround.c */
long long llround(double x)
{
	return round(x);
}

/* src/badc_codegen/math/llroundf.c */
long long llroundf(float x)
{
	return roundf(x);
}

/* src/badc_codegen/math/fmin.c */
double fmin(double x, double y)
{
	if (isnan(x) && isnan(y))
		return first_nan(x, y);
	return isnan(y) || x < y ? x : y;
}

/* src/badc_codegen/math/fminf.c */
float fminf(float x, float y)
{
	if (isnan(x) && isnan(y))
		return first_nanf(x, y);
	return isnan(y) || x < y ? x : y;
}

/* src/badc_codegen/math/fmax.c */
double fmax(double x, double y)
{
	if (isnan(x) && isnan(y))
		return first_nan(x, y);
	return isnan(x) || x < y ? y : x;
}

/* src/badc_codegen/math/fmaxf.c */
float fmaxf(float x, float y)
{
	if (isnan(x) && isnan(y))
		return first_nanf(x, y);
	return isnan(x) || x < y ? y : x;
}

/* src/badc_codegen/math/ilogb.c */
int ilogb(double x)
{
	#pragma STDC FENV_ACCESS ON
	union {double f; uint64_t i;} u = {x};
	uint64_t i = u.i;
	int e = i>>52 & 0x7ff;

	if (!e) {
		i <<= 12;
		if (i == 0) {
			FORCE_EVAL(0/0.0f);
			return FP_ILOGB0;
		}

		for (e = -0x3ff; i>>63 == 0; e--, i<<=1);
		return e;
	}
	if (e == 0x7ff) {
		FORCE_EVAL(0/0.0f);
		return i<<12 ? FP_ILOGBNAN : INT_MAX;
	}
	return e - 0x3ff;
}

/* src/badc_codegen/math/ilogbf.c */
int ilogbf(float x)
{
	#pragma STDC FENV_ACCESS ON
	union {float f; uint32_t i;} u = {x};
	uint32_t i = u.i;
	int e = i>>23 & 0xff;

	if (!e) {
		i <<= 9;
		if (i == 0) {
			FORCE_EVAL(0/0.0f);
			return FP_ILOGB0;
		}

		for (e = -0x7f; i>>31 == 0; e--, i<<=1);
		return e;
	}
	if (e == 0xff) {
		FORCE_EVAL(0/0.0f);
		return i<<9 ? FP_ILOGBNAN : INT_MAX;
	}
	return e - 0x7f;
}

/* src/badc_codegen/math/logb.c */
double logb(double x)
{
	if (!isfinite(x))
		return x * x;
	if (x == 0)
		return -1/(x*x);
	return ilogb(x);
}

/* src/badc_codegen/math/logbf.c */
float logbf(float x)
{
	if (!isfinite(x))
		return x * x;
	if (x == 0)
		return -1/(x*x);
	return ilogbf(x);
}

/* src/badc_codegen/math/nextafter.c */
double nextafter(double x, double y)
{
	union {double f; uint64_t i;} ux={x}, uy={y};
	uint64_t ax, ay;
	int e;

	if (isnan(x) || isnan(y))
		return first_nan(x, y);
	if (ux.i == uy.i)
		return y;
	ax = ux.i & -1ULL/2;
	ay = uy.i & -1ULL/2;
	if (ax == 0) {
		if (ay == 0)
			return y;
		ux.i = (uy.i & 1ULL<<63) | 1;
	} else if (ax > ay || ((ux.i ^ uy.i) & 1ULL<<63))
		ux.i--;
	else
		ux.i++;
	e = ux.i >> 52 & 0x7ff;

	if (e == 0x7ff)
		FORCE_EVAL(x+x);

	if (e == 0)
		FORCE_EVAL(x*x + ux.f*ux.f);
	return ux.f;
}

/* src/badc_codegen/math/nextafterf.c */
float nextafterf(float x, float y)
{
	union {float f; uint32_t i;} ux={x}, uy={y};
	uint32_t ax, ay, e;

	if (isnan(x) || isnan(y))
		return first_nanf(x, y);
	if (ux.i == uy.i)
		return y;
	ax = ux.i & 0x7fffffff;
	ay = uy.i & 0x7fffffff;
	if (ax == 0) {
		if (ay == 0)
			return y;
		ux.i = (uy.i & 0x80000000) | 1;
	} else if (ax > ay || ((ux.i ^ uy.i) & 0x80000000))
		ux.i--;
	else
		ux.i++;
	e = ux.i & 0x7f800000;

	if (e == 0x7f800000)
		FORCE_EVAL(x+x);

	if (e == 0)
		FORCE_EVAL(x*x + ux.f*ux.f);
	return ux.f;
}

/* origin: musl src/badc_codegen/math/nexttoward.c; y is compared through its binary128 bits */
double nexttoward(double x, long double y)
{
	union {double f; uint64_t i;} ux = {x};
	double e;
	int c;

	if (isnan(x) || ld_isnan(y))
		return x + __wasi_ldbl_to_f64(y);
	c = ld_cmp(x, y);
	if (c == 0)
		return __wasi_ldbl_to_f64(y);
	if (x == 0) {
		ux.i = 1;
		if (ld_signbit(y))
			ux.i |= 1ULL<<63;
	} else if (c < 0) {
		if (signbit(x))
			ux.i--;
		else
			ux.i++;
	} else {
		if (signbit(x))
			ux.i++;
		else
			ux.i--;
	}
	e = ux.i>>52 & 0x7ff;

	if (e == 0x7ff)
		FORCE_EVAL(x+x);

	if (e == 0)
		FORCE_EVAL(x*x + ux.f*ux.f);
	return ux.f;
}

/* origin: musl src/badc_codegen/math/nexttowardf.c; y is compared through its binary128 bits */
float nexttowardf(float x, long double y)
{
	union {float f; uint32_t i;} ux = {x};
	uint32_t e;
	int c;

	if (isnan(x) || ld_isnan(y))
		return x + (float)__wasi_ldbl_to_f64(y);
	c = ld_cmp(x, y);
	if (c == 0)
		return (float)__wasi_ldbl_to_f64(y);
	if (x == 0) {
		ux.i = 1;
		if (ld_signbit(y))
			ux.i |= 0x80000000;
	} else if (c < 0) {
		if (signbit(x))
			ux.i--;
		else
			ux.i++;
	} else {
		if (signbit(x))
			ux.i++;
		else
			ux.i--;
	}
	e = ux.i & 0x7f800000;

	if (e == 0x7f800000)
		FORCE_EVAL(x+x);

	if (e == 0)
		FORCE_EVAL(x*x + ux.f*ux.f);
	return ux.f;
}

/* src/badc_codegen/math/fmod.c */
double fmod(double x, double y)
{
	union {double f; uint64_t i;} ux = {x}, uy = {y};
	int ex = ux.i>>52 & 0x7ff;
	int ey = uy.i>>52 & 0x7ff;
	int sx = ux.i>>63;
	uint64_t i;

	uint64_t uxi = ux.i;

	if (isnan(x) || isnan(y))
		return first_nan(x, y);
	if (uy.i<<1 == 0 || ex == 0x7ff)
		return (x*y)/(x*y);
	if (uxi<<1 <= uy.i<<1) {
		if (uxi<<1 == uy.i<<1)
			return 0*x;
		return x;
	}

	if (!ex) {
		for (i = uxi<<12; i>>63 == 0; ex--, i <<= 1);
		uxi <<= -ex + 1;
	} else {
		uxi &= -1ULL >> 12;
		uxi |= 1ULL << 52;
	}
	if (!ey) {
		for (i = uy.i<<12; i>>63 == 0; ey--, i <<= 1);
		uy.i <<= -ey + 1;
	} else {
		uy.i &= -1ULL >> 12;
		uy.i |= 1ULL << 52;
	}

	for (; ex > ey; ex--) {
		i = uxi - uy.i;
		if (i >> 63 == 0) {
			if (i == 0)
				return 0*x;
			uxi = i;
		}
		uxi <<= 1;
	}
	i = uxi - uy.i;
	if (i >> 63 == 0) {
		if (i == 0)
			return 0*x;
		uxi = i;
	}
	for (; uxi>>52 == 0; uxi <<= 1, ex--);

	if (ex > 0) {
		uxi -= 1ULL << 52;
		uxi |= (uint64_t)ex << 52;
	} else {
		uxi >>= -ex + 1;
	}
	uxi |= (uint64_t)sx << 63;
	ux.i = uxi;
	return ux.f;
}

/* src/badc_codegen/math/fmodf.c */
float fmodf(float x, float y)
{
	union {float f; uint32_t i;} ux = {x}, uy = {y};
	int ex = ux.i>>23 & 0xff;
	int ey = uy.i>>23 & 0xff;
	uint32_t sx = ux.i & 0x80000000;
	uint32_t i;
	uint32_t uxi = ux.i;

	if (isnan(x) || isnan(y))
		return first_nanf(x, y);
	if (uy.i<<1 == 0 || ex == 0xff)
		return (x*y)/(x*y);
	if (uxi<<1 <= uy.i<<1) {
		if (uxi<<1 == uy.i<<1)
			return 0*x;
		return x;
	}

	if (!ex) {
		for (i = uxi<<9; i>>31 == 0; ex--, i <<= 1);
		uxi <<= -ex + 1;
	} else {
		uxi &= -1U >> 9;
		uxi |= 1U << 23;
	}
	if (!ey) {
		for (i = uy.i<<9; i>>31 == 0; ey--, i <<= 1);
		uy.i <<= -ey + 1;
	} else {
		uy.i &= -1U >> 9;
		uy.i |= 1U << 23;
	}

	for (; ex > ey; ex--) {
		i = uxi - uy.i;
		if (i >> 31 == 0) {
			if (i == 0)
				return 0*x;
			uxi = i;
		}
		uxi <<= 1;
	}
	i = uxi - uy.i;
	if (i >> 31 == 0) {
		if (i == 0)
			return 0*x;
		uxi = i;
	}
	for (; uxi>>23 == 0; uxi <<= 1, ex--);

	if (ex > 0) {
		uxi -= 1U << 23;
		uxi |= (uint32_t)ex << 23;
	} else {
		uxi >>= -ex + 1;
	}
	uxi |= sx;
	ux.i = uxi;
	return ux.f;
}

/* src/badc_codegen/math/remquo.c */
double remquo(double x, double y, int *quo)
{
	union {double f; uint64_t i;} ux = {x}, uy = {y};
	int ex = ux.i>>52 & 0x7ff;
	int ey = uy.i>>52 & 0x7ff;
	int sx = ux.i>>63;
	int sy = uy.i>>63;
	uint32_t q;
	uint64_t i;
	uint64_t uxi = ux.i;

	*quo = 0;
	if (isnan(x) || isnan(y))
		return first_nan(x, y);
	if (uy.i<<1 == 0 || ex == 0x7ff)
		return (x*y)/(x*y);
	if (ux.i<<1 == 0)
		return x;

	if (!ex) {
		for (i = uxi<<12; i>>63 == 0; ex--, i <<= 1);
		uxi <<= -ex + 1;
	} else {
		uxi &= -1ULL >> 12;
		uxi |= 1ULL << 52;
	}
	if (!ey) {
		for (i = uy.i<<12; i>>63 == 0; ey--, i <<= 1);
		uy.i <<= -ey + 1;
	} else {
		uy.i &= -1ULL >> 12;
		uy.i |= 1ULL << 52;
	}

	q = 0;
	if (ex < ey) {
		if (ex+1 == ey)
			goto end;
		return x;
	}

	for (; ex > ey; ex--) {
		i = uxi - uy.i;
		if (i >> 63 == 0) {
			uxi = i;
			q++;
		}
		uxi <<= 1;
		q <<= 1;
	}
	i = uxi - uy.i;
	if (i >> 63 == 0) {
		uxi = i;
		q++;
	}
	if (uxi == 0)
		ex = -60;
	else
		for (; uxi>>52 == 0; uxi <<= 1, ex--);
end:

	if (ex > 0) {
		uxi -= 1ULL << 52;
		uxi |= (uint64_t)ex << 52;
	} else {
		uxi >>= -ex + 1;
	}
	ux.i = uxi;
	x = ux.f;
	if (sy)
		y = -y;
	if (ex == ey || (ex+1 == ey && (2*x > y || (2*x == y && q%2)))) {
		x -= y;
		q++;
	}
	q &= 0x7fffffff;
	*quo = sx^sy ? -(int)q : (int)q;
	return sx ? -x : x;
}

/* src/badc_codegen/math/remquof.c */
float remquof(float x, float y, int *quo)
{
	union {float f; uint32_t i;} ux = {x}, uy = {y};
	int ex = ux.i>>23 & 0xff;
	int ey = uy.i>>23 & 0xff;
	int sx = ux.i>>31;
	int sy = uy.i>>31;
	uint32_t q;
	uint32_t i;
	uint32_t uxi = ux.i;

	*quo = 0;
	if (isnan(x) || isnan(y))
		return first_nanf(x, y);
	if (uy.i<<1 == 0 || ex == 0xff)
		return (x*y)/(x*y);
	if (ux.i<<1 == 0)
		return x;

	if (!ex) {
		for (i = uxi<<9; i>>31 == 0; ex--, i <<= 1);
		uxi <<= -ex + 1;
	} else {
		uxi &= -1U >> 9;
		uxi |= 1U << 23;
	}
	if (!ey) {
		for (i = uy.i<<9; i>>31 == 0; ey--, i <<= 1);
		uy.i <<= -ey + 1;
	} else {
		uy.i &= -1U >> 9;
		uy.i |= 1U << 23;
	}

	q = 0;
	if (ex < ey) {
		if (ex+1 == ey)
			goto end;
		return x;
	}

	for (; ex > ey; ex--) {
		i = uxi - uy.i;
		if (i >> 31 == 0) {
			uxi = i;
			q++;
		}
		uxi <<= 1;
		q <<= 1;
	}
	i = uxi - uy.i;
	if (i >> 31 == 0) {
		uxi = i;
		q++;
	}
	if (uxi == 0)
		ex = -30;
	else
		for (; uxi>>23 == 0; uxi <<= 1, ex--);
end:

	if (ex > 0) {
		uxi -= 1U << 23;
		uxi |= (uint32_t)ex << 23;
	} else {
		uxi >>= -ex + 1;
	}
	ux.i = uxi;
	x = ux.f;
	if (sy)
		y = -y;
	if (ex == ey || (ex+1 == ey && (2*x > y || (2*x == y && q%2)))) {
		x -= y;
		q++;
	}
	q &= 0x7fffffff;
	*quo = sx^sy ? -(int)q : (int)q;
	return sx ? -x : x;
}

/* src/badc_codegen/math/remainder.c */
double remainder(double x, double y)
{
	int q;
	return remquo(x, y, &q);
}

/* src/badc_codegen/math/remainderf.c */
float remainderf(float x, float y)
{
	int q;
	return remquof(x, y, &q);
}

/* src/badc_codegen/math/fma.c */
#define ASUINT64(x) ((union {double f; uint64_t i;}){x}).i
#define ZEROINFNAN (0x7ff-0x3ff-52-1)

struct num { uint64_t m; int e; int sign; };

static struct num normalize(double x)
{
	uint64_t ix = ASUINT64(x);
	int e = ix>>52;
	int sign = e & 0x800;
	e &= 0x7ff;
	if (!e) {
		ix = ASUINT64(x*0x1p63);
		e = ix>>52 & 0x7ff;
		e = e ? e-63 : 0x800;
	}
	ix &= (1ull<<52)-1;
	ix |= 1ull<<52;
	ix <<= 1;
	e -= 0x3ff + 52 + 1;
	return (struct num){ix,e,sign};
}

static void mul(uint64_t *hi, uint64_t *lo, uint64_t x, uint64_t y)
{
	uint64_t t1,t2,t3;
	uint64_t xlo = (uint32_t)x, xhi = x>>32;
	uint64_t ylo = (uint32_t)y, yhi = y>>32;

	t1 = xlo*ylo;
	t2 = xlo*yhi + xhi*ylo;
	t3 = xhi*yhi;
	*lo = t1 + (t2<<32);
	*hi = t3 + (t2>>32) + (t1 > *lo);
}

double fma(double x, double y, double z)
{
	#pragma STDC FENV_ACCESS ON

	struct num nx, ny, nz;
	nx = normalize(x);
	ny = normalize(y);
	nz = normalize(z);

	if (nx.e >= ZEROINFNAN || ny.e >= ZEROINFNAN)
		return x*y + z;
	if (nz.e >= ZEROINFNAN) {
		if (nz.e > ZEROINFNAN)
			return x*y + z;
		return z;
	}

	uint64_t rhi, rlo, zhi, zlo;
	mul(&rhi, &rlo, nx.m, ny.m);

	int e = nx.e + ny.e;
	int d = nz.e - e;

	if (d > 0) {
		if (d < 64) {
			zlo = nz.m<<d;
			zhi = nz.m>>64-d;
		} else {
			zlo = 0;
			zhi = nz.m;
			e = nz.e - 64;
			d -= 64;
			if (d == 0) {
			} else if (d < 64) {
				rlo = rhi<<64-d | rlo>>d | !!(rlo<<64-d);
				rhi = rhi>>d;
			} else {
				rlo = 1;
				rhi = 0;
			}
		}
	} else {
		zhi = 0;
		d = -d;
		if (d == 0) {
			zlo = nz.m;
		} else if (d < 64) {
			zlo = nz.m>>d | !!(nz.m<<64-d);
		} else {
			zlo = 1;
		}
	}

	int sign = nx.sign^ny.sign;
	int samesign = !(sign^nz.sign);
	int nonzero = 1;
	if (samesign) {

		rlo += zlo;
		rhi += zhi + (rlo < zlo);
	} else {

		uint64_t t = rlo;
		rlo -= zlo;
		rhi = rhi - zhi - (t < rlo);
		if (rhi>>63) {
			rlo = -rlo;
			rhi = -rhi-!!rlo;
			sign = !sign;
		}
		nonzero = !!rhi;
	}

	if (nonzero) {
		e += 64;
		d = a_clz_64(rhi)-1;

		rhi = rhi<<d | rlo>>64-d | !!(rlo<<d);
	} else if (rlo) {
		d = a_clz_64(rlo)-1;
		if (d < 0)
			rhi = rlo>>1 | (rlo&1);
		else
			rhi = rlo<<d;
	} else {

		return x*y + z;
	}
	e -= d;

	int64_t i = rhi;
	if (sign)
		i = -i;
	double r = i;

	if (e < -1022-62) {

		if (e == -1022-63) {
			double c = 0x1p63;
			if (sign)
				c = -c;
			if (r == c) {

				float fltmin = 0x0.ffffff8p-63*FLT_MIN * r;
				return DBL_MIN/FLT_MIN * fltmin;
			}

			if (rhi << 53) {
				i = rhi>>1 | (rhi&1) | 1ull<<62;
				if (sign)
					i = -i;
				r = i;
				r = 2*r - c;

				{
					double_t tiny = DBL_MIN/FLT_MIN * r;
					r += (double)(tiny*tiny) * (r-r);
				}
			}
		} else {

			d = 10;
			i = ( rhi>>d | !!(rhi<<64-d) ) << d;
			if (sign)
				i = -i;
			r = i;
		}
	}
	return scalbn(r, e);
}
#undef ASUINT64
#undef ZEROINFNAN

/* origin: FreeBSD /usr/src/lib/msun/src/s_fmaf.c */
float fmaf(float x, float y, float z)
{
	#pragma STDC FENV_ACCESS ON
	double xy, result;
	union {double f; uint64_t i;} u;
	int e;

	xy = (double)x * y;
	result = xy + z;
	u.f = result;
	e = u.i>>52 & 0x7ff;

	if ((u.i & 0x1fffffff) != 0x10000000 ||
		e == 0x7ff ||
		(result - xy == z && result - z == xy) ||
		fegetround() != FE_TONEAREST)
	{

#if defined(FE_INEXACT) && defined(FE_UNDERFLOW)
		if (e < 0x3ff-126 && e >= 0x3ff-149 && fetestexcept(FE_INEXACT)) {
			feclearexcept(FE_INEXACT);

			volatile float vz = z;
			result = xy + vz;
			if (fetestexcept(FE_INEXACT))
				feraiseexcept(FE_UNDERFLOW);
			else
				feraiseexcept(FE_INEXACT);
		}
#endif
		z = result;
		return z;
	}

	double err;
	int neg = u.i >> 63;
	if (neg == (z > xy))
		err = xy - result + z;
	else
		err = z - result + xy;
	if (neg == (err < 0))
		u.i++;
	else
		u.i--;
	z = u.f;
	return z;
}

/* src/badc_codegen/math/hypot.c */
#if FLT_EVAL_METHOD > 1U && LDBL_MANT_DIG == 64
#define SPLIT (0x1p32 + 1)
#else
#define SPLIT (0x1p27 + 1)
#endif

static void sq(double_t *hi, double_t *lo, double x)
{
	double_t xh, xl, xc;

	xc = (double_t)x*SPLIT;
	xh = x - xc + xc;
	xl = x - xh;
	*hi = (double_t)x*x;
	*lo = xh*xh - *hi + 2*xh*xl + xl*xl;
}

double hypot(double x, double y)
{
	union {double f; uint64_t i;} ux = {x}, uy = {y}, ut;
	int ex, ey;
	double_t hx, lx, hy, ly, z;

	if (isnan(x) && isnan(y))
		return first_nan(fabs(x), y);
	ux.i &= -1ULL>>1;
	uy.i &= -1ULL>>1;
	if (ux.i < uy.i) {
		ut = ux;
		ux = uy;
		uy = ut;
	}

	ex = ux.i>>52;
	ey = uy.i>>52;
	x = ux.f;
	y = uy.f;

	if (ey == 0x7ff)
		return y;
	if (ex == 0x7ff || uy.i == 0)
		return x;

	if (ex - ey > 64)
		return x + y;

	z = 1;
	if (ex > 0x3ff+510) {
		z = 0x1p700;
		x *= 0x1p-700;
		y *= 0x1p-700;
	} else if (ey < 0x3ff-450) {
		z = 0x1p-700;
		x *= 0x1p700;
		y *= 0x1p700;
	}
	sq(&hx, &lx, x);
	sq(&hy, &ly, y);
	return z*sqrt(ly+lx+hy+hx);
}
#undef SPLIT

/* src/badc_codegen/math/hypotf.c */
float hypotf(float x, float y)
{
	union {float f; uint32_t i;} ux = {x}, uy = {y}, ut;
	float_t z;

	if (isnan(x) && isnan(y))
		return first_nanf(fabsf(x), y);
	ux.i &= -1U>>1;
	uy.i &= -1U>>1;
	if (ux.i < uy.i) {
		ut = ux;
		ux = uy;
		uy = ut;
	}

	x = ux.f;
	y = uy.f;
	if (uy.i == 0xff<<23)
		return y;
	if (ux.i >= 0xff<<23 || uy.i == 0 || ux.i - uy.i >= 25<<23)
		return x + y;

	z = 1;
	if (ux.i >= (0x7f+60)<<23) {
		z = 0x1p90f;
		x *= 0x1p-90f;
		y *= 0x1p-90f;
	} else if (uy.i < (0x7f-60)<<23) {
		z = 0x1p-90f;
		x *= 0x1p90f;
		y *= 0x1p90f;
	}
	return z*sqrtf((double)x*x + (double)y*y);
}

/* origin: core-math/src/binary64/cbrt/cbrt.c, as the libm crate 0.2.16 ports it */
static const uint64_t cbrt_escale[3] = {0x3ff0000000000000ULL, 0x3ff428a2f98d728bULL, 0x3ff965fea53d6e3dULL};
static const uint64_t cbrt_c[4] = {0x3fe1b0babccfef9cULL, 0x3fe2c9a3e94d1da5ULL, 0xbfc4dc30b1a1ddbaULL, 0x3f97a8d3e4ec9b07ULL};
static const double cbrt_rsc[6] = {1.0, -1.0, 0.5, -0.5, 0.25, -0.25};

double cbrt(double x)
{
	double u0 = 0x1.5555555555555p-2, u1 = 0x1.c71c71c71c71cp-3, off = 0x1p-53;
	uint64_t hx = asuint64(x), mant = hx & 0x000fffffffffffffULL, sign = hx >> 63;
	uint64_t cvt1, cvt3, cvt5, m0, m1;
	uint32_t e = (uint32_t)(hx >> 52) & 0x7ff, et, it;
	double zz, z, r, rr, z2, c0, c2, y, y1, y2, y2l, y3, y3l, h, dy, ady, ady0, ady1;

	if (((e + 1) & 0x7ff) < 2) {
		uint64_t ix = hx & 0x7fffffffffffffffULL;
		uint32_t nz;
		if (e == 0x7ff || ix == 0)
			return x + x;
		nz = (uint32_t)__builtin_clzll(ix) - 11;
		mant <<= nz;
		mant &= 0x000fffffffffffffULL;
		e -= nz - 1;
	}
	e += 3072;
	cvt1 = mant | 0x3ffULL << 52;
	cvt5 = cvt1;
	et = e / 3;
	it = e % 3;
	cvt5 += (uint64_t)it << 52;
	cvt5 |= sign << 63;
	zz = asdouble(cvt5);
	z = asdouble(cvt1);
	r = 1.0 / z;
	rr = r * cbrt_rsc[(it << 1) | (uint32_t)sign];
	z2 = z * z;
	c0 = asdouble(cbrt_c[0]) + z * asdouble(cbrt_c[1]);
	c2 = asdouble(cbrt_c[2]) + z * asdouble(cbrt_c[3]);
	y = c0 + z2 * c2;
	y2 = y * y;
	h = y2 * (y * r) - 1.0;
	y -= (h * y) * (u0 - u1 * h);
	y *= asdouble(cbrt_escale[it] | sign << 63);
	y2 = y * y;
	y2l = fma(y, y, -y2);
	y3 = y2 * y;
	y3l = fma(y, y2, -y3) + y * y2l;
	h = ((y3 - zz) + y3l) * rr;
	dy = h * (y * u0);
	y1 = y - dy;
	dy = (y - y1) - dy;
	ady = fabs(dy);
	ady0 = fabs(ady - off);
	ady1 = fabs(ady - (DBL_EPSILON + off));
	if (ady0 < 0x1p-75 || ady1 < 0x1p-75) {
		y2 = y1 * y1;
		y2l = fma(y1, y1, -y2);
		y3 = y2 * y1;
		y3l = fma(y1, y2, -y3) + y1 * y2l;
		h = ((y3 - zz) + y3l) * rr;
		dy = h * (y1 * u0);
		y = y1 - dy;
		dy = (y1 - y) - dy;
		y1 = y;
		ady = fabs(dy);
		ady0 = fabs(ady - off);
		ady1 = fabs(ady - (DBL_EPSILON + off));
		if (ady0 < 0x1p-98 || ady1 < 0x1p-98) {
			double azz = fabs(zz);
			if (azz == 0x1.9b78223aa307cp+1)
				y1 = copysign(0x1.79d15d0e8d59cp+0, zz);
			if (azz == 0x1.a202bfc89ddffp+2)
				y1 = copysign(0x1.de87aa837820fp+0, zz);
		}
	}
	cvt3 = asuint64(y1);
	cvt3 += (uint64_t)(et - 342 - 1023) << 52;
	m0 = cvt3 << 30;
	m1 = m0 >> 63;
	if ((m0 ^ m1) <= 1ULL << 30) {
		uint64_t cvt4 = (asuint64(y1) + (164 << 15)) & 0xffffffffffff0000ULL;
		if (fabs((asdouble(cvt4) - y1) - dy) < 0x1p-60 || fabs(zz) == 1.0)
			cvt3 = (cvt3 + (1ULL << 15)) & 0xffffffffffff0000ULL;
	}
	return asdouble(cvt3);
}

/* origin: FreeBSD /usr/src/lib/msun/src/s_cbrtf.c */
static const unsigned
B1f = 709958130,
B2f = 642849266;

float cbrtf(float x)
{
	double_t r,T;
	union {float f; uint32_t i;} u = {x};
	uint32_t hx = u.i & 0x7fffffff;

	if (hx >= 0x7f800000)
		return x + x;

	if (hx < 0x00800000) {
		if (hx == 0)
			return x;
		u.f = x*0x1p24f;
		hx = u.i & 0x7fffffff;
		hx = hx/3 + B2f;
	} else
		hx = hx/3 + B1f;
	u.i &= 0x80000000;
	u.i |= hx;

	T = u.f;
	r = T*T*T;
	T = T*((double_t)x+x+r)/(x+r+r);

	r = T*T*T;
	T = T*((double_t)x+x+r)/(x+r+r);

	return T;
}

/* src/badc_codegen/math/cbrtl.c */
long double cbrtl(long double x)
{
	union ldshape u = {x}, v;
	union {float f; uint32_t i;} uft;
	long double r, s, t, w;
	double_t dr, dt, dx;
	float_t ft;
	int e = u.i.se & 0x7fff;
	int sign = u.i.se & 0x8000;

	if (e == 0x7fff)
		return x + x;
	if (e == 0) {
		u.f *= 0x1p120;
		e = u.i.se & 0x7fff;
		if (e == 0)
			return x;
		e -= 120;
	}
	e -= 0x3fff;
	u.i.se = 0x3fff;
	x = u.f;
	switch (e % 3) {
	case 1:
	case -2:
		x *= 2;
		e--;
		break;
	case 2:
	case -1:
		x *= 4;
		e -= 2;
		break;
	}
	v.f = 1.0;
	v.i.se = sign | (0x3fff + e/3);

	uft.f = x;
	uft.i = (uft.i & 0x7fffffff)/3 + B1f;
	ft = uft.f;

	dx = x;
	dt = ft;
	dr = dt * dt * dt;
	dt = dt * (dx + dx + dr) / (dx + dr + dr);

	dr = dt * dt * dt;
	dt = dt * (dx + dx + dr) / (dx + dr + dr);

	t = dt + 0x2.0p-46 + 0x1.0p60L - 0x1.0p60;

	s = t*t;
	r = x/s;
	w = t+t;
	r = (r-t)/(w+r);
	t = t+t*r;

	t *= v.f;
	return t;
}

/* src/badc_codegen/math/hypotl.c */
#define SPLITL (0x1p57L+1)

static void sq_l(long double *hi, long double *lo, long double x)
{
	long double xh, xl, xc;
	xc = x*SPLITL;
	xh = x - xc + xc;
	xl = x - xh;
	*hi = x*x;
	*lo = xh*xh - *hi + 2*xh*xl + xl*xl;
}

long double hypotl(long double x, long double y)
{
	union ldshape ux = {x}, uy = {y};
	int ex, ey;
	long double hx, lx, hy, ly, z;

	ux.i.se &= 0x7fff;
	uy.i.se &= 0x7fff;
	if (ux.i.se < uy.i.se) {
		ex = uy.i.se;
		ey = ux.i.se;
		x = uy.f;
		y = ux.f;
	} else {
		ex = ux.i.se;
		ey = uy.i.se;
		x = ux.f;
		y = uy.f;
	}

	if (ex == 0x7fff && isinf(y))
		return y;
	if (ex == 0x7fff || y == 0)
		return x;
	if (ex - ey > LDBL_MANT_DIG)
		return x + y;

	z = 1;
	if (ex > 0x3fff+8000) {
		z = 0x1p10000L;
		x *= 0x1p-10000L;
		y *= 0x1p-10000L;
	} else if (ey < 0x3fff-8000) {
		z = 0x1p-10000L;
		x *= 0x1p10000L;
		y *= 0x1p10000L;
	}
	sq_l(&hx, &lx, x);
	sq_l(&hy, &ly, y);
	return z*sqrtl(ly+lx+hy+hx);
}
long double nanl(const char *tagp) { return __wasi_f64_to_ldbl(nan(tagp)); }

// The binary128 functions exact by definition, and sqrtl and fmal, which
// round once.
long double truncq(long double x);
long double floorq(long double x);
long double ceilq(long double x);
long double roundq(long double x);
long double sqrtq(long double x);
long double fmodq(long double x, long double y);
long double fmaq(long double x, long double y, long double z);

long double truncl(long double x) { return truncq(x); }
long double floorl(long double x) { return floorq(x); }
long double ceill(long double x) { return ceilq(x); }
long double roundl(long double x) { return roundq(x); }
long double sqrtl(long double x) { return sqrtq(x); }
long double fmodl(long double x, long double y) { return fmodq(x, y); }
long double fmal(long double x, long double y, long double z) { return fmaq(x, y, z); }

/* origin: musl src/badc_codegen/math/copysignl.c, with the sign cleared */
long double fabsl(long double x)
{
	union ldshape u = {x};

	u.i.se &= 0x7fff;
	return u.f;
}

/* src/badc_codegen/math/copysignl.c */
long double copysignl(long double x, long double y)
{
	union ldshape ux = {x}, uy = {y};
	ux.i.se &= 0x7fff;
	ux.i.se |= uy.i.se & 0x8000;
	return ux.f;
}

// 1/LDBL_EPSILON, which -O0 would divide at run time.
#define TOINTL 0x1p112L

/* origin: musl src/badc_codegen/math/rintl.c; other rounding directions come from fegetround */
static long double rintl_to_nearest(long double x)
{
	union ldshape u = {x};
	int e = u.i.se & 0x7fff;
	int s = u.i.se >> 15;
	long double y;

	if (e >= 0x3fff+LDBL_MANT_DIG-1)
		return x;
	if (s)
		y = x - TOINTL + TOINTL;
	else
		y = x + TOINTL - TOINTL;
	if (y == 0)
		return 0*x;
	return y;
}

long double rintl(long double x)
{
	switch (g_fe_round) {
	case FE_DOWNWARD: return floorl(x);
	case FE_UPWARD: return ceill(x);
	case FE_TOWARDZERO: return truncl(x);
	}
	return rintl_to_nearest(x);
}

/* src/badc_codegen/math/nearbyintl.c */
long double nearbyintl(long double x)
{
#ifdef FE_INEXACT
	#pragma STDC FENV_ACCESS ON
	int e;
	e = fetestexcept(FE_INEXACT);
#endif
	x = rintl(x);
#ifdef FE_INEXACT
	if (!e)
		feclearexcept(FE_INEXACT);
#endif
	return x;
}

/* origin: musl src/badc_codegen/math/lrintl.c, its generic form, so rintl takes the rounding mode */
long lrintl(long double x)
{
	return rintl(x);
}

/* origin: musl src/badc_codegen/math/llrintl.c, its generic form */
long long llrintl(long double x)
{
	return rintl(x);
}

/* src/badc_codegen/math/lroundl.c */
long lroundl(long double x)
{
	return roundl(x);
}

/* src/badc_codegen/math/llroundl.c */
long long llroundl(long double x)
{
	return roundl(x);
}

/* src/badc_codegen/math/modfl.c */
long double modfl(long double x, long double *iptr)
{
	union ldshape u = {x};
	int e = (u.i.se & 0x7fff) - 0x3fff;
	int s = u.i.se >> 15;
	long double absx;
	long double y;

	/* no fractional part */
	if (e >= LDBL_MANT_DIG-1) {
		*iptr = x;
		if (isnan(x))
			return x;
		return s ? -0.0 : 0.0;
	}

	/* no integral part*/
	if (e < 0) {
		*iptr = s ? -0.0 : 0.0;
		return x;
	}

	/* raises spurious inexact */
	absx = s ? -x : x;
	y = absx + TOINTL - TOINTL - absx;
	if (y == 0) {
		*iptr = x;
		return s ? -0.0 : 0.0;
	}
	if (y > 0)
		y -= 1;
	if (s)
		y = -y;
	*iptr = x + y;
	return -y;
}

/* src/badc_codegen/math/frexpl.c */
long double frexpl(long double x, int *e)
{
	union ldshape u = {x};
	int ee = u.i.se & 0x7fff;

	if (!ee) {
		if (x) {
			x = frexpl(x*0x1p120, e);
			*e -= 120;
		} else *e = 0;
		return x;
	} else if (ee == 0x7fff) {
		return x;
	}

	*e = ee - 0x3ffe;
	u.i.se &= 0x8000;
	u.i.se |= 0x3ffe;
	return u.f;
}

/* src/badc_codegen/math/scalbnl.c */
long double scalbnl(long double x, int n)
{
	union ldshape u;

	if (n > 16383) {
		x *= 0x1p16383L;
		n -= 16383;
		if (n > 16383) {
			x *= 0x1p16383L;
			n -= 16383;
			if (n > 16383)
				n = 16383;
		}
	} else if (n < -16382) {
		x *= 0x1p-16382L * 0x1p113L;
		n += 16382 - 113;
		if (n < -16382) {
			x *= 0x1p-16382L * 0x1p113L;
			n += 16382 - 113;
			if (n < -16382)
				n = -16382;
		}
	}
	u.f = 1.0;
	u.i.se = 0x3fff + n;
	return x * u.f;
}

/* src/badc_codegen/math/scalblnl.c */
long double scalblnl(long double x, long n)
{
	if (n > INT_MAX)
		n = INT_MAX;
	else if (n < INT_MIN)
		n = INT_MIN;
	return scalbnl(x, n);
}

/* src/badc_codegen/math/ldexpl.c */
long double ldexpl(long double x, int n)
{
	return scalbnl(x, n);
}

/* src/badc_codegen/math/ilogbl.c */
int ilogbl(long double x)
{
	#pragma STDC FENV_ACCESS ON
	union ldshape u = {x};
	int e = u.i.se & 0x7fff;

	if (!e) {
		if (x == 0) {
			FORCE_EVAL(0/0.0f);
			return FP_ILOGB0;
		}
		/* subnormal x */
		x *= 0x1p120;
		return ilogbl(x) - 120;
	}
	if (e == 0x7fff) {
		FORCE_EVAL(0/0.0f);
		u.i.se = 0;
		return u.f ? FP_ILOGBNAN : INT_MAX;
	}
	return e - 0x3fff;
}

/* src/badc_codegen/math/logbl.c */
long double logbl(long double x)
{
	if (!isfinite(x))
		return x * x;
	if (x == 0)
		return -1/(x*x);
	return ilogbl(x);
}

/* src/badc_codegen/math/nextafterl.c */
long double nextafterl(long double x, long double y)
{
	union ldshape ux, uy;

	if (isnan(x) || isnan(y))
		return x + y;
	if (x == y)
		return y;
	ux.f = x;
	if (x == 0) {
		uy.f = y;
		ux.i.lo = 1;
		ux.i.se = uy.i.se & 0x8000;
	} else if ((x < y) == !(ux.i.se & 0x8000)) {
		ux.i2.lo++;
		if (ux.i2.lo == 0)
			ux.i2.hi++;
	} else {
		if (ux.i2.lo == 0)
			ux.i2.hi--;
		ux.i2.lo--;
	}
	/* raise overflow if ux is infinite and x is finite */
	if ((ux.i.se & 0x7fff) == 0x7fff)
		return x + x;
	/* raise underflow if ux is subnormal or zero */
	if ((ux.i.se & 0x7fff) == 0)
		FORCE_EVAL(x*x + ux.f*ux.f);
	return ux.f;
}

/* src/badc_codegen/math/nexttowardl.c */
long double nexttowardl(long double x, long double y)
{
	return nextafterl(x, y);
}

/* src/badc_codegen/math/fmaxl.c */
long double fmaxl(long double x, long double y)
{
	if (isnan(x))
		return y;
	if (isnan(y))
		return x;
	/* handle signed zeros, see C99 Annex F.9.9.2 */
	if (signbit(x) != signbit(y))
		return signbit(x) ? y : x;
	return x < y ? y : x;
}

/* src/badc_codegen/math/fminl.c */
long double fminl(long double x, long double y)
{
	if (isnan(x))
		return y;
	if (isnan(y))
		return x;
	/* handle signed zeros, see C99 Annex F.9.9.2 */
	if (signbit(x) != signbit(y))
		return signbit(x) ? x : y;
	return x < y ? x : y;
}

/* src/badc_codegen/math/fdiml.c */
long double fdiml(long double x, long double y)
{
	if (isnan(x))
		return x;
	if (isnan(y))
		return y;
	return x > y ? x - y : 0;
}

/* origin: musl src/badc_codegen/math/remquol.c, with y's low significand word read from y */
long double remquol(long double x, long double y, int *quo)
{
	union ldshape ux = {x}, uy = {y};
	int ex = ux.i.se & 0x7fff;
	int ey = uy.i.se & 0x7fff;
	int sx = ux.i.se >> 15;
	int sy = uy.i.se >> 15;
	uint32_t q;

	*quo = 0;
	if (y == 0 || isnan(y) || ex == 0x7fff)
		return (x*y)/(x*y);
	if (x == 0)
		return x;

	/* normalize x and y */
	if (!ex) {
		ux.i.se = ex;
		ux.f *= 0x1p120f;
		ex = ux.i.se - 120;
	}
	if (!ey) {
		uy.i.se = ey;
		uy.f *= 0x1p120f;
		ey = uy.i.se - 120;
	}

	q = 0;
	if (ex >= ey) {
		/* x mod y */
		uint64_t hi, lo, xhi, xlo, yhi, ylo;
		xhi = (ux.i2.hi & -1ULL>>16) | 1ULL<<48;
		yhi = (uy.i2.hi & -1ULL>>16) | 1ULL<<48;
		xlo = ux.i2.lo;
		ylo = uy.i2.lo;
		for (; ex > ey; ex--) {
			hi = xhi - yhi;
			lo = xlo - ylo;
			if (xlo < ylo)
				hi -= 1;
			if (hi >> 63 == 0) {
				xhi = 2*hi + (lo>>63);
				xlo = 2*lo;
				q++;
			} else {
				xhi = 2*xhi + (xlo>>63);
				xlo = 2*xlo;
			}
			q <<= 1;
		}
		hi = xhi - yhi;
		lo = xlo - ylo;
		if (xlo < ylo)
			hi -= 1;
		if (hi >> 63 == 0) {
			xhi = hi;
			xlo = lo;
			q++;
		}
		if ((xhi|xlo) == 0)
			ex = -120;
		else
			for (; xhi >> 48 == 0; xhi = 2*xhi + (xlo>>63), xlo = 2*xlo, ex--);
		ux.i2.hi = xhi;
		ux.i2.lo = xlo;
	}

	/* scale result and decide between |x| and |x|-|y| */
	if (ex <= 0) {
		ux.i.se = ex + 120;
		ux.f *= 0x1p-120f;
	} else
		ux.i.se = ex;
	x = ux.f;
	if (sy)
		y = -y;
	if (ex == ey || (ex+1 == ey && (2*x > y || (2*x == y && q%2)))) {
		x -= y;
		q++;
	}
	q &= 0x7fffffff;
	*quo = sx^sy ? -(int)q : (int)q;
	return sx ? -x : x;
}

/* src/badc_codegen/math/remainderl.c */
long double remainderl(long double x, long double y)
{
	int q;
	return remquol(x, y, &q);
}

#endif /* __wasi__ */
