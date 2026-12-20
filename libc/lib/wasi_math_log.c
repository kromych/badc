// The WASI targets' <math.h> logarithmic and inverse hyperbolic functions.
// log, log2, logf and log2f port the libm crate 0.2.16, as src/math does,
// so a module computes the interpreter's results; the rest port musl's
// src/math. wasi_math.LICENSE gives the licenses and lists the files
// ported; their notices follow.
/*
 * ====================================================
 * Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
 *
 * Developed at SunSoft, a Sun Microsystems, Inc. business.
 * Permission to use, copy, modify, and distribute this
 * software is freely granted, provided that this notice
 * is preserved.
 * ====================================================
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
 * Conversion to float by Ian Lance Taylor, Cygnus Support, ian@cygnus.com.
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


/* origin: FreeBSD /usr/src/lib/msun/src/e_log10.c */
static const double
ivln10hi  = 4.34294481878168880939e-01,
ivln10lo  = 2.50829467116452752298e-11,
log10_2hi = 3.01029995663611771306e-01,
log10_2lo = 3.69423907715893078616e-13,
Lg1 = 6.666666666666735130e-01,
Lg2 = 3.999999999940941908e-01,
Lg3 = 2.857142874366239149e-01,
Lg4 = 2.222219843214978396e-01,
Lg5 = 1.818357216161805012e-01,
Lg6 = 1.531383769920937332e-01,
Lg7 = 1.479819860511658591e-01;

double log10(double x)
{
	union {double f; uint64_t i;} u = {x};
	double_t hfsq,f,s,z,R,w,t1,t2,dk,y,hi,lo,val_hi,val_lo;
	uint32_t hx;
	int k;

	hx = u.i>>32;
	k = 0;
	if (hx < 0x00100000 || hx>>31) {
		if (u.i<<1 == 0)
			return -1/(x*x);
		if (hx>>31)
			return (x-x)/0.0;

		k -= 54;
		x *= 0x1p54;
		u.f = x;
		hx = u.i>>32;
	} else if (hx >= 0x7ff00000) {
		return x;
	} else if (hx == 0x3ff00000 && u.i<<32 == 0)
		return 0;

	hx += 0x3ff00000 - 0x3fe6a09e;
	k += (int)(hx>>20) - 0x3ff;
	hx = (hx&0x000fffff) + 0x3fe6a09e;
	u.i = (uint64_t)hx<<32 | (u.i&0xffffffff);
	x = u.f;

	f = x - 1.0;
	hfsq = 0.5*f*f;
	s = f/(2.0+f);
	z = s*s;
	w = z*z;
	t1 = w*(Lg2+w*(Lg4+w*Lg6));
	t2 = z*(Lg1+w*(Lg3+w*(Lg5+w*Lg7)));
	R = t2 + t1;

	hi = f - hfsq;
	u.f = hi;
	u.i &= (uint64_t)-1<<32;
	hi = u.f;
	lo = f - hi - hfsq + s*(hfsq+R);

	val_hi = hi*ivln10hi;
	dk = k;
	y = dk*log10_2hi;
	val_lo = dk*log10_2lo + (lo+hi)*ivln10lo + lo*ivln10hi;

	w = y + val_hi;
	val_lo += (y - w) + val_hi;
	val_hi = w;

	return val_lo + val_hi;
}

/* origin: FreeBSD /usr/src/lib/msun/src/e_log.c, as the libm crate 0.2.16 ports it */
static const double
log_ln2_hi = 6.93147180369123816490e-01,
log_ln2_lo = 1.90821492927058770002e-10;

double log(double x)
{
	double hfsq, f, s, z, r, w, t1, t2, dk;
	uint64_t ui = asuint64(x);
	uint32_t hx = ui >> 32;
	int k = 0;

	if (hx < 0x00100000 || hx >> 31) {
		if (ui << 1 == 0)
			return -1 / (x * x);
		if (hx >> 31)
			return (x - x) / 0.0;
		k -= 54;
		x *= 0x1p54;
		ui = asuint64(x);
		hx = ui >> 32;
	} else if (hx >= 0x7ff00000) {
		return x;
	} else if (hx == 0x3ff00000 && ui << 32 == 0) {
		return 0;
	}

	hx += 0x3ff00000 - 0x3fe6a09e;
	k += (int)(hx >> 20) - 0x3ff;
	hx = (hx & 0x000fffff) + 0x3fe6a09e;
	ui = (uint64_t)hx << 32 | (ui & 0xffffffff);
	x = asdouble(ui);

	f = x - 1.0;
	hfsq = 0.5 * f * f;
	s = f / (2.0 + f);
	z = s * s;
	w = z * z;
	t1 = w * (Lg2 + w * (Lg4 + w * Lg6));
	t2 = z * (Lg1 + w * (Lg3 + w * (Lg5 + w * Lg7)));
	r = t2 + t1;
	dk = k;
	return s * (hfsq + r) + dk * log_ln2_lo - hfsq + f + dk * log_ln2_hi;
}

/* origin: FreeBSD /usr/src/lib/msun/src/e_log2.c, as the libm crate 0.2.16 ports it */
static const double
log2_ivln2hi = 1.44269504072144627571e+00,
log2_ivln2lo = 1.67517131648865118353e-10;

double log2(double x)
{
	double hfsq, f, s, z, r, w, t1, t2, y, hi, lo, val_hi, val_lo;
	uint64_t ui = asuint64(x);
	uint32_t hx = ui >> 32;
	int k = 0;

	if (hx < 0x00100000 || hx >> 31) {
		if (ui << 1 == 0)
			return -1 / (x * x);
		if (hx >> 31)
			return (x - x) / 0.0;
		k -= 54;
		x *= 0x1p54;
		ui = asuint64(x);
		hx = ui >> 32;
	} else if (hx >= 0x7ff00000) {
		return x;
	} else if (hx == 0x3ff00000 && ui << 32 == 0) {
		return 0;
	}

	hx += 0x3ff00000 - 0x3fe6a09e;
	k += (int)(hx >> 20) - 0x3ff;
	hx = (hx & 0x000fffff) + 0x3fe6a09e;
	ui = (uint64_t)hx << 32 | (ui & 0xffffffff);
	x = asdouble(ui);

	f = x - 1.0;
	hfsq = 0.5 * f * f;
	s = f / (2.0 + f);
	z = s * s;
	w = z * z;
	t1 = w * (Lg2 + w * (Lg4 + w * Lg6));
	t2 = z * (Lg1 + w * (Lg3 + w * (Lg5 + w * Lg7)));
	r = t2 + t1;

	hi = asdouble(asuint64(f - hfsq) & 0xffffffff00000000ULL);
	lo = f - hi - hfsq + s * (hfsq + r);

	val_hi = hi * log2_ivln2hi;
	val_lo = (lo + hi) * log2_ivln2lo + lo * log2_ivln2hi;

	y = k;
	w = y + val_hi;
	val_lo += (y - w) + val_hi;
	val_hi = w;
	return val_lo + val_hi;
}

/* origin: FreeBSD /usr/src/lib/msun/src/s_log1p.c */
static const double
ln2_hi = 6.93147180369123816490e-01,
ln2_lo = 1.90821492927058770002e-10,
log1p_Lg1 = 6.666666666666735130e-01,
log1p_Lg2 = 3.999999999940941908e-01,
log1p_Lg3 = 2.857142874366239149e-01,
log1p_Lg4 = 2.222219843214978396e-01,
log1p_Lg5 = 1.818357216161805012e-01,
log1p_Lg6 = 1.531383769920937332e-01,
log1p_Lg7 = 1.479819860511658591e-01;

double log1p(double x)
{
	union {double f; uint64_t i;} u = {x};
	double_t hfsq,f,c,s,z,R,w,t1,t2,dk;
	uint32_t hx,hu;
	int k;

	hx = u.i>>32;
	k = 1;
	if (hx < 0x3fda827a || hx>>31) {
		if (hx >= 0xbff00000) {
			if (x == -1)
				return x/0.0;
			return (x-x)/0.0;
		}
		if (hx<<1 < 0x3ca00000<<1) {

			if ((hx&0x7ff00000) == 0)
				FORCE_EVAL((float)x);
			return x;
		}
		if (hx <= 0xbfd2bec4) {
			k = 0;
			c = 0;
			f = x;
		}
	} else if (hx >= 0x7ff00000)
		return x;
	if (k) {
		u.f = 1 + x;
		hu = u.i>>32;
		hu += 0x3ff00000 - 0x3fe6a09e;
		k = (int)(hu>>20) - 0x3ff;

		if (k < 54) {
			c = k >= 2 ? 1-(u.f-x) : x-(u.f-1);
			c /= u.f;
		} else
			c = 0;

		hu = (hu&0x000fffff) + 0x3fe6a09e;
		u.i = (uint64_t)hu<<32 | (u.i&0xffffffff);
		f = u.f - 1;
	}
	hfsq = 0.5*f*f;
	s = f/(2.0+f);
	z = s*s;
	w = z*z;
	t1 = w*(log1p_Lg2+w*(log1p_Lg4+w*log1p_Lg6));
	t2 = z*(log1p_Lg1+w*(log1p_Lg3+w*(log1p_Lg5+w*log1p_Lg7)));
	R = t2 + t1;
	dk = k;
	return s*(hfsq+R) + (dk*ln2_lo+c) - hfsq + f + dk*ln2_hi;
}

/* src/math/asinh.c */
double asinh(double x)
{
	union {double f; uint64_t i;} u = {.f = x};
	unsigned e = u.i >> 52 & 0x7ff;
	unsigned s = u.i >> 63;

	u.i &= (uint64_t)-1/2;
	x = u.f;

	if (e >= 0x3ff + 26) {

		x = log(x) + 0.693147180559945309417232121458176568;
	} else if (e >= 0x3ff + 1) {

		x = log(2*x + 1/(sqrt(x*x+1)+x));
	} else if (e >= 0x3ff - 26) {

		x = log1p(x + x*x/(sqrt(x*x+1)+1));
	} else {

		FORCE_EVAL(x + 0x1p120f);
	}
	return s ? -x : x;
}

/* src/math/acosh.c */
#if FLT_EVAL_METHOD==2
#undef sqrt
#define sqrt sqrtl
#endif

double acosh(double x)
{
	union {double f; uint64_t i;} u = {.f = x};
	unsigned e = u.i >> 52 & 0x7ff;

	if (e < 0x3ff + 1)

		return log1p(x-1 + sqrt((x-1)*(x-1)+2*(x-1)));
	/* The sign bit sends x <= -2 to the last branch, whose log gives NaN. */
	if (u.i >> 52 < 0x3ff + 26)

		return log(2*x - 1/(x+sqrt(x*x-1)));

	return log(x) + 0.693147180559945309417232121458176568;
}
#undef sqrt

/* src/math/atanh.c */
double atanh(double x)
{
	union {double f; uint64_t i;} u = {.f = x};
	unsigned e = u.i >> 52 & 0x7ff;
	unsigned s = u.i >> 63;
	double_t y;

	u.i &= (uint64_t)-1/2;
	y = u.f;

	if (e < 0x3ff - 1) {
		if (e < 0x3ff - 32) {

			if (e == 0)
				FORCE_EVAL((float)y);
		} else {

			y = 0.5*log1p(2*y + 2*y*y/(1-y));
		}
	} else {

		y = 0.5*log1p(2*(y/(1-y)));
	}
	return s ? -y : y;
}

/* origin: FreeBSD /usr/src/lib/msun/src/e_logf.c, as the libm crate 0.2.16 ports it */
static const float
logf_ln2_hi = 6.9313812256e-01f,
logf_ln2_lo = 9.0580006145e-06f,
logf_Lg1 = 0.66666662693f,
logf_Lg2 = 0.40000972152f,
logf_Lg3 = 0.28498786688f,
logf_Lg4 = 0.24279078841f;

float logf(float x)
{
	float hfsq, f, s, z, r, w, t1, t2, dk;
	uint32_t ix = asuint(x);
	int k = 0;

	if (ix < 0x00800000 || ix >> 31) {
		if (ix << 1 == 0)
			return -1 / (x * x);
		if (ix >> 31)
			return (x - x) / 0.0f;
		k -= 25;
		x *= 0x1p25f;
		ix = asuint(x);
	} else if (ix >= 0x7f800000) {
		return x;
	} else if (ix == 0x3f800000) {
		return 0;
	}

	ix += 0x3f800000 - 0x3f3504f3;
	k += (int)(ix >> 23) - 0x7f;
	ix = (ix & 0x007fffff) + 0x3f3504f3;
	x = asfloat(ix);

	f = x - 1.0f;
	s = f / (2.0f + f);
	z = s * s;
	w = z * z;
	t1 = w * (logf_Lg2 + w * logf_Lg4);
	t2 = z * (logf_Lg1 + w * logf_Lg3);
	r = t2 + t1;
	hfsq = 0.5f * f * f;
	dk = (float)k;
	return s * (hfsq + r) + dk * logf_ln2_lo - hfsq + f + dk * logf_ln2_hi;
}

/* origin: FreeBSD /usr/src/lib/msun/src/e_log2f.c, as the libm crate 0.2.16 ports it */
static const float
log2f_ivln2hi = 1.4428710938e+00f,
log2f_ivln2lo = -1.7605285393e-04f;

float log2f(float x)
{
	float hfsq, f, s, z, r, w, t1, t2, hi, lo;
	uint32_t ix = asuint(x);
	int k = 0;

	if (ix < 0x00800000 || ix >> 31) {
		if (ix << 1 == 0)
			return -1 / (x * x);
		if (ix >> 31)
			return (x - x) / 0.0f;
		k -= 25;
		x *= 0x1p25f;
		ix = asuint(x);
	} else if (ix >= 0x7f800000) {
		return x;
	} else if (ix == 0x3f800000) {
		return 0;
	}

	ix += 0x3f800000 - 0x3f3504f3;
	k += (int)(ix >> 23) - 0x7f;
	ix = (ix & 0x007fffff) + 0x3f3504f3;
	x = asfloat(ix);

	f = x - 1.0f;
	s = f / (2.0f + f);
	z = s * s;
	w = z * z;
	t1 = w * (logf_Lg2 + w * logf_Lg4);
	t2 = z * (logf_Lg1 + w * logf_Lg3);
	r = t2 + t1;
	hfsq = 0.5f * f * f;

	hi = asfloat(asuint(f - hfsq) & 0xfffff000);
	lo = f - hi - hfsq + s * (hfsq + r);
	return (lo + hi) * log2f_ivln2lo + lo * log2f_ivln2hi + hi * log2f_ivln2hi + (float)k;
}

/* origin: FreeBSD /usr/src/lib/msun/src/e_log10f.c */
static const float
ivln10hif  =  4.3432617188e-01,
ivln10lof  = -3.1689971365e-05,
log10_2hif =  3.0102920532e-01,
log10_2lof =  7.9034151668e-07,

Lg1f = 0xaaaaaa.0p-24,
Lg2f = 0xccce13.0p-25,
Lg3f = 0x91e9ee.0p-25,
Lg4f = 0xf89e26.0p-26;

float log10f(float x)
{
	union {float f; uint32_t i;} u = {x};
	float_t hfsq,f,s,z,R,w,t1,t2,dk,hi,lo;
	uint32_t ix;
	int k;

	ix = u.i;
	k = 0;
	if (ix < 0x00800000 || ix>>31) {
		if (ix<<1 == 0)
			return -1/(x*x);
		if (ix>>31)
			return (x-x)/0.0f;

		k -= 25;
		x *= 0x1p25f;
		u.f = x;
		ix = u.i;
	} else if (ix >= 0x7f800000) {
		return x;
	} else if (ix == 0x3f800000)
		return 0;

	ix += 0x3f800000 - 0x3f3504f3;
	k += (int)(ix>>23) - 0x7f;
	ix = (ix&0x007fffff) + 0x3f3504f3;
	u.i = ix;
	x = u.f;

	f = x - 1.0f;
	s = f/(2.0f + f);
	z = s*s;
	w = z*z;
	t1= w*(Lg2f+w*Lg4f);
	t2= z*(Lg1f+w*Lg3f);
	R = t2 + t1;
	hfsq = 0.5f*f*f;

	hi = f - hfsq;
	u.f = hi;
	u.i &= 0xfffff000;
	hi = u.f;
	lo = f - hi - hfsq + s*(hfsq+R);
	dk = k;
	return dk*log10_2lof + (lo+hi)*ivln10lof + lo*ivln10hif + hi*ivln10hif + dk*log10_2hif;
}

/* origin: FreeBSD /usr/src/lib/msun/src/s_log1pf.c */
static const float
ln2_hif = 6.9313812256e-01,
ln2_lof = 9.0580006145e-06,

log1pf_Lg1 = 0xaaaaaa.0p-24,
log1pf_Lg2 = 0xccce13.0p-25,
log1pf_Lg3 = 0x91e9ee.0p-25,
log1pf_Lg4 = 0xf89e26.0p-26;

float log1pf(float x)
{
	union {float f; uint32_t i;} u = {x};
	float_t hfsq,f,c,s,z,R,w,t1,t2,dk;
	uint32_t ix,iu;
	int k;

	ix = u.i;
	k = 1;
	if (ix < 0x3ed413d0 || ix>>31) {
		if (ix >= 0xbf800000) {
			if (x == -1)
				return x/0.0f;
			return (x-x)/0.0f;
		}
		if (ix<<1 < 0x33800000<<1) {

			if ((ix&0x7f800000) == 0)
				FORCE_EVAL(x*x);
			return x;
		}
		if (ix <= 0xbe95f619) {
			k = 0;
			c = 0;
			f = x;
		}
	} else if (ix >= 0x7f800000)
		return x;
	if (k) {
		u.f = 1 + x;
		iu = u.i;
		iu += 0x3f800000 - 0x3f3504f3;
		k = (int)(iu>>23) - 0x7f;

		if (k < 25) {
			c = k >= 2 ? 1-(u.f-x) : x-(u.f-1);
			c /= u.f;
		} else
			c = 0;

		iu = (iu&0x007fffff) + 0x3f3504f3;
		u.i = iu;
		f = u.f - 1;
	}
	s = f/(2.0f + f);
	z = s*s;
	w = z*z;
	t1= w*(log1pf_Lg2+w*log1pf_Lg4);
	t2= z*(log1pf_Lg1+w*log1pf_Lg3);
	R = t2 + t1;
	hfsq = 0.5f*f*f;
	dk = k;
	return s*(hfsq+R) + (dk*ln2_lof+c) - hfsq + f + dk*ln2_hif;
}

/* src/math/asinhf.c */
float asinhf(float x)
{
	union {float f; uint32_t i;} u = {.f = x};
	uint32_t i = u.i & 0x7fffffff;
	unsigned s = u.i >> 31;

	u.i = i;
	x = u.f;

	if (i >= 0x3f800000 + (12<<23)) {

		x = logf(x) + 0.693147180559945309417232121458176568f;
	} else if (i >= 0x3f800000 + (1<<23)) {

		x = logf(2*x + 1/(sqrtf(x*x+1)+x));
	} else if (i >= 0x3f800000 - (12<<23)) {

		x = log1pf(x + x*x/(sqrtf(x*x+1)+1));
	} else {

		FORCE_EVAL(x + 0x1p120f);
	}
	return s ? -x : x;
}

/* src/math/acoshf.c */
#if FLT_EVAL_METHOD==2
#undef sqrtf
#define sqrtf sqrtl
#elif FLT_EVAL_METHOD==1
#undef sqrtf
#define sqrtf sqrt
#endif

float acoshf(float x)
{
	union {float f; uint32_t i;} u = {x};
	uint32_t a = u.i & 0x7fffffff;

	if (a < 0x3f800000+(1<<23))

		return log1pf(x-1 + sqrtf((x-1)*(x-1)+2*(x-1)));
	if (u.i < 0x3f800000+(12<<23))

		return logf(2*x - 1/(x+sqrtf(x*x-1)));

	return logf(x) + 0.693147180559945309417232121458176568f;
}
#undef sqrtf

/* src/math/atanhf.c */
float atanhf(float x)
{
	union {float f; uint32_t i;} u = {.f = x};
	unsigned s = u.i >> 31;
	float_t y;

	u.i &= 0x7fffffff;
	y = u.f;

	if (u.i < 0x3f800000 - (1<<23)) {
		if (u.i < 0x3f800000 - (32<<23)) {

			if (u.i < (1<<23))
				FORCE_EVAL((float)(y*y));
		} else {

			y = 0.5f*log1pf(2*y + 2*y*y/(1-y));
		}
	} else {

		y = 0.5f*log1pf(2*(y/(1-y)));
	}
	return s ? -y : y;
}

extern double __wasi_ldbl_to_f64(long double ld);
extern long double __wasi_f64_to_ldbl(double d);

long double logl(long double x) { return __wasi_f64_to_ldbl(log(__wasi_ldbl_to_f64(x))); }
long double log10l(long double x) { return __wasi_f64_to_ldbl(log10(__wasi_ldbl_to_f64(x))); }
long double log2l(long double x) { return __wasi_f64_to_ldbl(log2(__wasi_ldbl_to_f64(x))); }
long double log1pl(long double x) { return __wasi_f64_to_ldbl(log1p(__wasi_ldbl_to_f64(x))); }
long double asinhl(long double x) { return __wasi_f64_to_ldbl(asinh(__wasi_ldbl_to_f64(x))); }
long double acoshl(long double x) { return __wasi_f64_to_ldbl(acosh(__wasi_ldbl_to_f64(x))); }
long double atanhl(long double x) { return __wasi_f64_to_ldbl(atanh(__wasi_ldbl_to_f64(x))); }

#endif /* __wasi__ */
