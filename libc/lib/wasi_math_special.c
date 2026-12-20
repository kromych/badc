// The WASI targets' <math.h> error and gamma functions,
// ported from musl's src/math. wasi_math.LICENSE gives the license and
// lists the files ported; their notices follow.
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
/*
 * ====================================================
 * Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
 *
 * Developed at SunSoft, a Sun Microsystems, Inc. business.
 * Permission to use, copy, modify, and distribute this
 * software is freely granted, provided that this notice
 * is preserved.
 * ====================================================
 *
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

double __sin(double, double, int);
double __cos(double, double);
float __sindf(double);
float __cosdf(double);
int signgam;

/* origin: FreeBSD /usr/src/lib/msun/src/s_erf.c */
static const double
erx  = 8.45062911510467529297e-01,

efx8 =  1.02703333676410069053e+00,
pp0  =  1.28379167095512558561e-01,
pp1  = -3.25042107247001499370e-01,
pp2  = -2.84817495755985104766e-02,
pp3  = -5.77027029648944159157e-03,
pp4  = -2.37630166566501626084e-05,
qq1  =  3.97917223959155352819e-01,
qq2  =  6.50222499887672944485e-02,
qq3  =  5.08130628187576562776e-03,
qq4  =  1.32494738004321644526e-04,
qq5  = -3.96022827877536812320e-06,

pa0  = -2.36211856075265944077e-03,
pa1  =  4.14856118683748331666e-01,
pa2  = -3.72207876035701323847e-01,
pa3  =  3.18346619901161753674e-01,
pa4  = -1.10894694282396677476e-01,
pa5  =  3.54783043256182359371e-02,
pa6  = -2.16637559486879084300e-03,
qa1  =  1.06420880400844228286e-01,
qa2  =  5.40397917702171048937e-01,
qa3  =  7.18286544141962662868e-02,
qa4  =  1.26171219808761642112e-01,
qa5  =  1.36370839120290507362e-02,
qa6  =  1.19844998467991074170e-02,

ra0  = -9.86494403484714822705e-03,
ra1  = -6.93858572707181764372e-01,
ra2  = -1.05586262253232909814e+01,
ra3  = -6.23753324503260060396e+01,
ra4  = -1.62396669462573470355e+02,
ra5  = -1.84605092906711035994e+02,
ra6  = -8.12874355063065934246e+01,
ra7  = -9.81432934416914548592e+00,
sa1  =  1.96512716674392571292e+01,
sa2  =  1.37657754143519042600e+02,
sa3  =  4.34565877475229228821e+02,
sa4  =  6.45387271733267880336e+02,
sa5  =  4.29008140027567833386e+02,
sa6  =  1.08635005541779435134e+02,
sa7  =  6.57024977031928170135e+00,
sa8  = -6.04244152148580987438e-02,

rb0  = -9.86494292470009928597e-03,
rb1  = -7.99283237680523006574e-01,
rb2  = -1.77579549177547519889e+01,
rb3  = -1.60636384855821916062e+02,
rb4  = -6.37566443368389627722e+02,
rb5  = -1.02509513161107724954e+03,
rb6  = -4.83519191608651397019e+02,
sb1  =  3.03380607434824582924e+01,
sb2  =  3.25792512996573918826e+02,
sb3  =  1.53672958608443695994e+03,
sb4  =  3.19985821950859553908e+03,
sb5  =  2.55305040643316442583e+03,
sb6  =  4.74528541206955367215e+02,
sb7  = -2.24409524465858183362e+01;

static double erfc1(double x)
{
	double_t s,P,Q;

	s = fabs(x) - 1;
	P = pa0+s*(pa1+s*(pa2+s*(pa3+s*(pa4+s*(pa5+s*pa6)))));
	Q = 1+s*(qa1+s*(qa2+s*(qa3+s*(qa4+s*(qa5+s*qa6)))));
	return 1 - erx - P/Q;
}

static double erfc2(uint32_t ix, double x)
{
	double_t s,R,S;
	double z;

	if (ix < 0x3ff40000)
		return erfc1(x);

	x = fabs(x);
	s = 1/(x*x);
	if (ix < 0x4006db6d) {
		R = ra0+s*(ra1+s*(ra2+s*(ra3+s*(ra4+s*(
		     ra5+s*(ra6+s*ra7))))));
		S = 1.0+s*(sa1+s*(sa2+s*(sa3+s*(sa4+s*(
		     sa5+s*(sa6+s*(sa7+s*sa8)))))));
	} else {
		R = rb0+s*(rb1+s*(rb2+s*(rb3+s*(rb4+s*(
		     rb5+s*rb6)))));
		S = 1.0+s*(sb1+s*(sb2+s*(sb3+s*(sb4+s*(
		     sb5+s*(sb6+s*sb7))))));
	}
	z = x;
	SET_LOW_WORD(z,0);
	return exp(-z*z-0.5625)*exp((z-x)*(z+x)+R/S)/x;
}

double erf(double x)
{
	double r,s,z,y;
	uint32_t ix;
	int sign;

	GET_HIGH_WORD(ix, x);
	sign = ix>>31;
	ix &= 0x7fffffff;
	if (ix >= 0x7ff00000) {

		return 1-2*sign + 1/x;
	}
	if (ix < 0x3feb0000) {
		if (ix < 0x3e300000) {

			return 0.125*(8*x + efx8*x);
		}
		z = x*x;
		r = pp0+z*(pp1+z*(pp2+z*(pp3+z*pp4)));
		s = 1.0+z*(qq1+z*(qq2+z*(qq3+z*(qq4+z*qq5))));
		y = r/s;
		return x + x*y;
	}
	if (ix < 0x40180000)
		y = 1 - erfc2(ix,x);
	else
		y = 1 - 0x1p-1022;
	return sign ? -y : y;
}

double erfc(double x)
{
	double r,s,z,y;
	uint32_t ix;
	int sign;

	GET_HIGH_WORD(ix, x);
	sign = ix>>31;
	ix &= 0x7fffffff;
	if (ix >= 0x7ff00000) {

		return 2*sign + 1/x;
	}
	if (ix < 0x3feb0000) {
		if (ix < 0x3c700000)
			return 1.0 - x;
		z = x*x;
		r = pp0+z*(pp1+z*(pp2+z*(pp3+z*pp4)));
		s = 1.0+z*(qq1+z*(qq2+z*(qq3+z*(qq4+z*qq5))));
		y = r/s;
		if (sign || ix < 0x3fd00000) {
			return 1.0 - (x+x*y);
		}
		return 0.5 - (x - 0.5 + x*y);
	}
	if (ix < 0x403c0000) {
		return sign ? 2 - erfc2(ix,x) : erfc2(ix,x);
	}
	return sign ? 2 - 0x1p-1022 : 0x1p-1022*0x1p-1022;
}

/* origin: FreeBSD /usr/src/lib/msun/src/s_erff.c */
static const float
erxf  =  8.4506291151e-01,

efx8f =  1.0270333290e+00,
pp0f  =  1.2837916613e-01,
pp1f  = -3.2504209876e-01,
pp2f  = -2.8481749818e-02,
pp3f  = -5.7702702470e-03,
pp4f  = -2.3763017452e-05,
qq1f  =  3.9791721106e-01,
qq2f  =  6.5022252500e-02,
qq3f  =  5.0813062117e-03,
qq4f  =  1.3249473704e-04,
qq5f  = -3.9602282413e-06,

pa0f  = -2.3621185683e-03,
pa1f  =  4.1485610604e-01,
pa2f  = -3.7220788002e-01,
pa3f  =  3.1834661961e-01,
pa4f  = -1.1089469492e-01,
pa5f  =  3.5478305072e-02,
pa6f  = -2.1663755178e-03,
qa1f  =  1.0642088205e-01,
qa2f  =  5.4039794207e-01,
qa3f  =  7.1828655899e-02,
qa4f  =  1.2617121637e-01,
qa5f  =  1.3637083583e-02,
qa6f  =  1.1984500103e-02,

ra0f  = -9.8649440333e-03,
ra1f  = -6.9385856390e-01,
ra2f  = -1.0558626175e+01,
ra3f  = -6.2375331879e+01,
ra4f  = -1.6239666748e+02,
ra5f  = -1.8460508728e+02,
ra6f  = -8.1287437439e+01,
ra7f  = -9.8143291473e+00,
sa1f  =  1.9651271820e+01,
sa2f  =  1.3765776062e+02,
sa3f  =  4.3456588745e+02,
sa4f  =  6.4538726807e+02,
sa5f  =  4.2900814819e+02,
sa6f  =  1.0863500214e+02,
sa7f  =  6.5702495575e+00,
sa8f  = -6.0424413532e-02,

rb0f  = -9.8649431020e-03,
rb1f  = -7.9928326607e-01,
rb2f  = -1.7757955551e+01,
rb3f  = -1.6063638306e+02,
rb4f  = -6.3756646729e+02,
rb5f  = -1.0250950928e+03,
rb6f  = -4.8351919556e+02,
sb1f  =  3.0338060379e+01,
sb2f  =  3.2579251099e+02,
sb3f  =  1.5367296143e+03,
sb4f  =  3.1998581543e+03,
sb5f  =  2.5530502930e+03,
sb6f  =  4.7452853394e+02,
sb7f  = -2.2440952301e+01;

static float erfc1f(float x)
{
	float_t s,P,Q;

	s = fabsf(x) - 1;
	P = pa0f+s*(pa1f+s*(pa2f+s*(pa3f+s*(pa4f+s*(pa5f+s*pa6f)))));
	Q = 1+s*(qa1f+s*(qa2f+s*(qa3f+s*(qa4f+s*(qa5f+s*qa6f)))));
	return 1 - erxf - P/Q;
}

static float erfc2f(uint32_t ix, float x)
{
	float_t s,R,S;
	float z;

	if (ix < 0x3fa00000)
		return erfc1f(x);

	x = fabsf(x);
	s = 1/(x*x);
	if (ix < 0x4036db6d) {
		R = ra0f+s*(ra1f+s*(ra2f+s*(ra3f+s*(ra4f+s*(
		     ra5f+s*(ra6f+s*ra7f))))));
		S = 1.0f+s*(sa1f+s*(sa2f+s*(sa3f+s*(sa4f+s*(
		     sa5f+s*(sa6f+s*(sa7f+s*sa8f)))))));
	} else {
		R = rb0f+s*(rb1f+s*(rb2f+s*(rb3f+s*(rb4f+s*(
		     rb5f+s*rb6f)))));
		S = 1.0f+s*(sb1f+s*(sb2f+s*(sb3f+s*(sb4f+s*(
		     sb5f+s*(sb6f+s*sb7f))))));
	}
	GET_FLOAT_WORD(ix, x);
	SET_FLOAT_WORD(z, ix&0xffffe000);
	return expf(-z*z - 0.5625f) * expf((z-x)*(z+x) + R/S)/x;
}

float erff(float x)
{
	float r,s,z,y;
	uint32_t ix;
	int sign;

	GET_FLOAT_WORD(ix, x);
	sign = ix>>31;
	ix &= 0x7fffffff;
	if (ix >= 0x7f800000) {

		return 1-2*sign + 1/x;
	}
	if (ix < 0x3f580000) {
		if (ix < 0x31800000) {

			return 0.125f*(8*x + efx8f*x);
		}
		z = x*x;
		r = pp0f+z*(pp1f+z*(pp2f+z*(pp3f+z*pp4f)));
		s = 1+z*(qq1f+z*(qq2f+z*(qq3f+z*(qq4f+z*qq5f))));
		y = r/s;
		return x + x*y;
	}
	if (ix < 0x40c00000)
		y = 1 - erfc2f(ix,x);
	else
		y = 1 - 0x1p-120f;
	return sign ? -y : y;
}

float erfcf(float x)
{
	float r,s,z,y;
	uint32_t ix;
	int sign;

	GET_FLOAT_WORD(ix, x);
	sign = ix>>31;
	ix &= 0x7fffffff;
	if (ix >= 0x7f800000) {

		return 2*sign + 1/x;
	}

	if (ix < 0x3f580000) {
		if (ix < 0x23800000)
			return 1.0f - x;
		z = x*x;
		r = pp0f+z*(pp1f+z*(pp2f+z*(pp3f+z*pp4f)));
		s = 1.0f+z*(qq1f+z*(qq2f+z*(qq3f+z*(qq4f+z*qq5f))));
		y = r/s;
		if (sign || ix < 0x3e800000)
			return 1.0f - (x+x*y);
		return 0.5f - (x - 0.5f + x*y);
	}
	if (ix < 0x41e00000) {
		return sign ? 2 - erfc2f(ix,x) : erfc2f(ix,x);
	}
	return sign ? 2 - 0x1p-120f : 0x1p-120f*0x1p-120f;
}

/* origin: FreeBSD /usr/src/lib/msun/src/e_lgamma_r.c */
static const double
pi  =  3.14159265358979311600e+00,
a0  =  7.72156649015328655494e-02,
a1  =  3.22467033424113591611e-01,
a2  =  6.73523010531292681824e-02,
a3  =  2.05808084325167332806e-02,
a4  =  7.38555086081402883957e-03,
a5  =  2.89051383673415629091e-03,
a6  =  1.19270763183362067845e-03,
a7  =  5.10069792153511336608e-04,
a8  =  2.20862790713908385557e-04,
a9  =  1.08011567247583939954e-04,
a10 =  2.52144565451257326939e-05,
a11 =  4.48640949618915160150e-05,
tc  =  1.46163214496836224576e+00,
tf  = -1.21486290535849611461e-01,

tt  = -3.63867699703950536541e-18,
t0  =  4.83836122723810047042e-01,
t1  = -1.47587722994593911752e-01,
t2  =  6.46249402391333854778e-02,
t3  = -3.27885410759859649565e-02,
t4  =  1.79706750811820387126e-02,
t5  = -1.03142241298341437450e-02,
t6  =  6.10053870246291332635e-03,
t7  = -3.68452016781138256760e-03,
t8  =  2.25964780900612472250e-03,
t9  = -1.40346469989232843813e-03,
t10 =  8.81081882437654011382e-04,
t11 = -5.38595305356740546715e-04,
t12 =  3.15632070903625950361e-04,
t13 = -3.12754168375120860518e-04,
t14 =  3.35529192635519073543e-04,
u0  = -7.72156649015328655494e-02,
u1  =  6.32827064025093366517e-01,
u2  =  1.45492250137234768737e+00,
u3  =  9.77717527963372745603e-01,
u4  =  2.28963728064692451092e-01,
u5  =  1.33810918536787660377e-02,
v1  =  2.45597793713041134822e+00,
v2  =  2.12848976379893395361e+00,
v3  =  7.69285150456672783825e-01,
v4  =  1.04222645593369134254e-01,
v5  =  3.21709242282423911810e-03,
s0  = -7.72156649015328655494e-02,
s1  =  2.14982415960608852501e-01,
s2  =  3.25778796408930981787e-01,
s3  =  1.46350472652464452805e-01,
s4  =  2.66422703033638609560e-02,
s5  =  1.84028451407337715652e-03,
s6  =  3.19475326584100867617e-05,
r1  =  1.39200533467621045958e+00,
r2  =  7.21935547567138069525e-01,
r3  =  1.71933865632803078993e-01,
r4  =  1.86459191715652901344e-02,
r5  =  7.77942496381893596434e-04,
r6  =  7.32668430744625636189e-06,
w0  =  4.18938533204672725052e-01,
w1  =  8.33333333333329678849e-02,
w2  = -2.77777777728775536470e-03,
w3  =  7.93650558643019558500e-04,
w4  = -5.95187557450339963135e-04,
w5  =  8.36339918996282139126e-04,
w6  = -1.63092934096575273989e-03;

static double sin_pi(double x)
{
	int n;

	x = 2.0*(x*0.5 - floor(x*0.5));

	n = (int)(x*4.0);
	n = (n+1)/2;
	x -= n*0.5f;
	x *= pi;

	switch (n) {
	default:
	case 0: return __sin(x, 0.0, 0);
	case 1: return __cos(x, 0.0);
	case 2: return __sin(-x, 0.0, 0);
	case 3: return -__cos(x, 0.0);
	}
}

static double __lgamma_r(double x, int *signgamp)
{
	union {double f; uint64_t i;} u = {x};
	double_t t,y,z,nadj,p,p1,p2,p3,q,r,w;
	uint32_t ix;
	int sign,i;

	*signgamp = 1;
	sign = u.i>>63;
	ix = u.i>>32 & 0x7fffffff;
	if (ix >= 0x7ff00000)
		return x*x;
	if (ix < (0x3ff-70)<<20) {
		if(sign) {
			x = -x;
			*signgamp = -1;
		}
		return -log(x);
	}
	if (sign) {
		x = -x;
		t = sin_pi(x);
		if (t == 0.0)
			return 1.0/(x-x);
		if (t > 0.0)
			*signgamp = -1;
		else
			t = -t;
		nadj = log(pi/(t*x));
	}

	if ((ix == 0x3ff00000 || ix == 0x40000000) && (uint32_t)u.i == 0)
		r = 0;

	else if (ix < 0x40000000) {
		if (ix <= 0x3feccccc) {
			r = -log(x);
			if (ix >= 0x3FE76944) {
				y = 1.0 - x;
				i = 0;
			} else if (ix >= 0x3FCDA661) {
				y = x - (tc-1.0);
				i = 1;
			} else {
				y = x;
				i = 2;
			}
		} else {
			r = 0.0;
			if (ix >= 0x3FFBB4C3) {
				y = 2.0 - x;
				i = 0;
			} else if(ix >= 0x3FF3B4C4) {
				y = x - tc;
				i = 1;
			} else {
				y = x - 1.0;
				i = 2;
			}
		}
		switch (i) {
		case 0:
			z = y*y;
			p1 = a0+z*(a2+z*(a4+z*(a6+z*(a8+z*a10))));
			p2 = z*(a1+z*(a3+z*(a5+z*(a7+z*(a9+z*a11)))));
			p = y*p1+p2;
			r += (p-0.5*y);
			break;
		case 1:
			z = y*y;
			w = z*y;
			p1 = t0+w*(t3+w*(t6+w*(t9 +w*t12)));
			p2 = t1+w*(t4+w*(t7+w*(t10+w*t13)));
			p3 = t2+w*(t5+w*(t8+w*(t11+w*t14)));
			p = z*p1-(tt-w*(p2+y*p3));
			r += tf + p;
			break;
		case 2:
			p1 = y*(u0+y*(u1+y*(u2+y*(u3+y*(u4+y*u5)))));
			p2 = 1.0+y*(v1+y*(v2+y*(v3+y*(v4+y*v5))));
			r += -0.5*y + p1/p2;
		}
	} else if (ix < 0x40200000) {
		i = (int)x;
		y = x - (double)i;
		p = y*(s0+y*(s1+y*(s2+y*(s3+y*(s4+y*(s5+y*s6))))));
		q = 1.0+y*(r1+y*(r2+y*(r3+y*(r4+y*(r5+y*r6)))));
		r = 0.5*y+p/q;
		z = 1.0;
		switch (i) {
		case 7: z *= y + 6.0;
		case 6: z *= y + 5.0;
		case 5: z *= y + 4.0;
		case 4: z *= y + 3.0;
		case 3: z *= y + 2.0;
			r += log(z);
			break;
		}
	} else if (ix < 0x43900000) {
		t = log(x);
		z = 1.0/x;
		y = z*z;
		w = w0+z*(w1+y*(w2+y*(w3+y*(w4+y*(w5+y*w6)))));
		r = (x-0.5)*(t-1.0)+w;
	} else
		r =  x*(log(x)-1.0);
	if (sign)
		r = nadj - r;
	return r;
}

/* origin: FreeBSD /usr/src/lib/msun/src/e_lgammaf_r.c */
static const float
pif  =  3.1415927410e+00,
a0f  =  7.7215664089e-02,
a1f  =  3.2246702909e-01,
a2f  =  6.7352302372e-02,
a3f  =  2.0580807701e-02,
a4f  =  7.3855509982e-03,
a5f  =  2.8905137442e-03,
a6f  =  1.1927076848e-03,
a7f  =  5.1006977446e-04,
a8f  =  2.2086278477e-04,
a9f  =  1.0801156895e-04,
a10f =  2.5214456400e-05,
a11f =  4.4864096708e-05,
tcf  =  1.4616321325e+00,
tff  = -1.2148628384e-01,

ttf  =  6.6971006518e-09,
t0f  =  4.8383611441e-01,
t1f  = -1.4758771658e-01,
t2f  =  6.4624942839e-02,
t3f  = -3.2788541168e-02,
t4f  =  1.7970675603e-02,
t5f  = -1.0314224288e-02,
t6f  =  6.1005386524e-03,
t7f  = -3.6845202558e-03,
t8f  =  2.2596477065e-03,
t9f  = -1.4034647029e-03,
t10f =  8.8108185446e-04,
t11f = -5.3859531181e-04,
t12f =  3.1563205994e-04,
t13f = -3.1275415677e-04,
t14f =  3.3552918467e-04,
u0f  = -7.7215664089e-02,
u1f  =  6.3282704353e-01,
u2f  =  1.4549225569e+00,
u3f  =  9.7771751881e-01,
u4f  =  2.2896373272e-01,
u5f  =  1.3381091878e-02,
v1f  =  2.4559779167e+00,
v2f  =  2.1284897327e+00,
v3f  =  7.6928514242e-01,
v4f  =  1.0422264785e-01,
v5f  =  3.2170924824e-03,
s0f  = -7.7215664089e-02,
s1f  =  2.1498242021e-01,
s2f  =  3.2577878237e-01,
s3f  =  1.4635047317e-01,
s4f  =  2.6642270386e-02,
s5f  =  1.8402845599e-03,
s6f  =  3.1947532989e-05,
r1f  =  1.3920053244e+00,
r2f  =  7.2193557024e-01,
r3f  =  1.7193385959e-01,
r4f  =  1.8645919859e-02,
r5f  =  7.7794247773e-04,
r6f  =  7.3266842264e-06,
w0f  =  4.1893854737e-01,
w1f  =  8.3333335817e-02,
w2f  = -2.7777778450e-03,
w3f  =  7.9365057172e-04,
w4f  = -5.9518753551e-04,
w5f  =  8.3633989561e-04,
w6f  = -1.6309292987e-03;

static float sin_pif(float x)
{
	double_t y;
	int n;

	x = 2*(x*0.5f - floorf(x*0.5f));

	n = (int)(x*4);
	n = (n+1)/2;
	y = x - n*0.5f;
	y *= 3.14159265358979323846;
	switch (n) {
	default:
	case 0: return __sindf(y);
	case 1: return __cosdf(y);
	case 2: return __sindf(-y);
	case 3: return -__cosdf(y);
	}
}

static float __lgammaf_r(float x, int *signgamp)
{
	union {float f; uint32_t i;} u = {x};
	float t,y,z,nadj,p,p1,p2,p3,q,r,w;
	uint32_t ix;
	int i,sign;

	*signgamp = 1;
	sign = u.i>>31;
	ix = u.i & 0x7fffffff;
	if (ix >= 0x7f800000)
		return x*x;
	if (ix < 0x35000000) {
		if (sign) {
			*signgamp = -1;
			x = -x;
		}
		return -logf(x);
	}
	if (sign) {
		x = -x;
		t = sin_pif(x);
		if (t == 0.0f)
			return 1.0f/(x-x);
		if (t > 0.0f)
			*signgamp = -1;
		else
			t = -t;
		nadj = logf(pif/(t*x));
	}

	if (ix == 0x3f800000 || ix == 0x40000000)
		r = 0;

	else if (ix < 0x40000000) {
		if (ix <= 0x3f666666) {
			r = -logf(x);
			if (ix >= 0x3f3b4a20) {
				y = 1.0f - x;
				i = 0;
			} else if (ix >= 0x3e6d3308) {
				y = x - (tcf-1.0f);
				i = 1;
			} else {
				y = x;
				i = 2;
			}
		} else {
			r = 0.0f;
			if (ix >= 0x3fdda618) {
				y = 2.0f - x;
				i = 0;
			} else if (ix >= 0x3F9da620) {
				y = x - tcf;
				i = 1;
			} else {
				y = x - 1.0f;
				i = 2;
			}
		}
		switch(i) {
		case 0:
			z = y*y;
			p1 = a0f+z*(a2f+z*(a4f+z*(a6f+z*(a8f+z*a10f))));
			p2 = z*(a1f+z*(a3f+z*(a5f+z*(a7f+z*(a9f+z*a11f)))));
			p = y*p1+p2;
			r += p - 0.5f*y;
			break;
		case 1:
			z = y*y;
			w = z*y;
			p1 = t0f+w*(t3f+w*(t6f+w*(t9f +w*t12f)));
			p2 = t1f+w*(t4f+w*(t7f+w*(t10f+w*t13f)));
			p3 = t2f+w*(t5f+w*(t8f+w*(t11f+w*t14f)));
			p = z*p1-(ttf-w*(p2+y*p3));
			r += (tff + p);
			break;
		case 2:
			p1 = y*(u0f+y*(u1f+y*(u2f+y*(u3f+y*(u4f+y*u5f)))));
			p2 = 1.0f+y*(v1f+y*(v2f+y*(v3f+y*(v4f+y*v5f))));
			r += -0.5f*y + p1/p2;
		}
	} else if (ix < 0x41000000) {
		i = (int)x;
		y = x - (float)i;
		p = y*(s0f+y*(s1f+y*(s2f+y*(s3f+y*(s4f+y*(s5f+y*s6f))))));
		q = 1.0f+y*(r1f+y*(r2f+y*(r3f+y*(r4f+y*(r5f+y*r6f)))));
		r = 0.5f*y+p/q;
		z = 1.0f;
		switch (i) {
		case 7: z *= y + 6.0f;
		case 6: z *= y + 5.0f;
		case 5: z *= y + 4.0f;
		case 4: z *= y + 3.0f;
		case 3: z *= y + 2.0f;
			r += logf(z);
			break;
		}
	} else if (ix < 0x5c800000) {
		t = logf(x);
		z = 1.0f/x;
		y = z*z;
		w = w0f+z*(w1f+y*(w2f+y*(w3f+y*(w4f+y*(w5f+y*w6f)))));
		r = (x-0.5f)*(t-1.0f)+w;
	} else
		r =  x*(logf(x)-1.0f);
	if (sign)
		r = nadj - r;
	return r;
}

/* src/math/lgamma.c */
double lgamma(double x)
{
	return __lgamma_r(x, &signgam);
}

/* src/math/lgammaf.c */
float lgammaf(float x)
{
	return __lgammaf_r(x, &signgam);
}

/* src/math/tgamma.c */
static const double tgamma_pi = 3.141592653589793238462643383279502884;

static double sinpi(double x)
{
	int n;

	x = x * 0.5;
	x = 2 * (x - floor(x));

	n = 4 * x;
	n = (n+1)/2;
	x -= n * 0.5;

	x *= tgamma_pi;
	switch (n) {
	default:
	case 0:
		return __sin(x, 0, 0);
	case 1:
		return __cos(x, 0);
	case 2:
		return __sin(-x, 0, 0);
	case 3:
		return -__cos(x, 0);
	}
}

#define N 12

static const double gmhalf = 5.524680040776729583740234375;
static const double Snum[N+1] = {
	23531376880.410759688572007674451636754734846804940,
	42919803642.649098768957899047001988850926355848959,
	35711959237.355668049440185451547166705960488635843,
	17921034426.037209699919755754458931112671403265390,
	6039542586.3520280050642916443072979210699388420708,
	1439720407.3117216736632230727949123939715485786772,
	248874557.86205415651146038641322942321632125127801,
	31426415.585400194380614231628318205362874684987640,
	2876370.6289353724412254090516208496135991145378768,
	186056.26539522349504029498971604569928220784236328,
	8071.6720023658162106380029022722506138218516325024,
	210.82427775157934587250973392071336271166969580291,
	2.5066282746310002701649081771338373386264310793408,
};
static const double Sden[N+1] = {
	0, 39916800, 120543840, 150917976, 105258076, 45995730, 13339535,
	2637558, 357423, 32670, 1925, 66, 1,
};

static const double fact[] = {
	1, 1, 2, 6, 24, 120, 720, 5040.0, 40320.0, 362880.0, 3628800.0, 39916800.0,
	479001600.0, 6227020800.0, 87178291200.0, 1307674368000.0, 20922789888000.0,
	355687428096000.0, 6402373705728000.0, 121645100408832000.0,
	2432902008176640000.0, 51090942171709440000.0, 1124000727777607680000.0,
};

static double S(double x)
{
	double_t num = 0, den = 0;
	int i;

	if (x < 8)
		for (i = N; i >= 0; i--) {
			num = num * x + Snum[i];
			den = den * x + Sden[i];
		}
	else
		for (i = 0; i <= N; i++) {
			num = num / x + Snum[i];
			den = den / x + Sden[i];
		}
	return num/den;
}

double tgamma(double x)
{
	union {double f; uint64_t i;} u = {x};
	double absx, y;
	double_t dy, z, r;
	uint32_t ix = u.i>>32 & 0x7fffffff;
	int sign = u.i>>63;

	if (ix >= 0x7ff00000)

		return x + INFINITY;
	if (ix < (0x3ff-54)<<20)

		return 1/x;

	if (x == floor(x)) {
		if (sign)
			return 0/0.0;
		if (x <= sizeof fact/sizeof *fact)
			return fact[(int)x - 1];
	}

	if (ix >= 0x40670000) {
		if (sign) {
			FORCE_EVAL((float)(0x1p-126/x));
			if (floor(x) * 0.5 == floor(x * 0.5))
				return 0;
			return -0.0;
		}
		x *= 0x1p1023;
		return x;
	}

	absx = sign ? -x : x;

	y = absx + gmhalf;
	if (absx > gmhalf) {
		dy = y - absx;
		dy -= gmhalf;
	} else {
		dy = y - gmhalf;
		dy -= absx;
	}

	z = absx - 0.5;
	r = S(absx) * exp(-y);
	if (x < 0) {

		r = -tgamma_pi / (sinpi(absx) * absx * r);
		dy = -dy;
		z = -z;
	}
	r += dy * (gmhalf+0.5) * r / y;
	z = pow(y, 0.5*z);
	y = r * z * z;
	return y;
}

#if 0
static double __lgamma_r(double x, int *sign)
{
	double r, absx;

	*sign = 1;

	if (!isfinite(x))

		return x*x;

	if (x == floor(x) && x <= 2) {

		if (x <= 0)
			return 1/0.0;
		return 0;
	}

	absx = fabs(x);

	if (absx < 0x1p-54) {
		*sign = 1 - 2*!!signbit(x);
		return -log(absx);
	}

	if (absx < 128) {
		x = tgamma(x);
		*sign = 1 - 2*!!signbit(x);
		return log(fabs(x));
	}

	r = (absx-0.5)*(log(absx+gmhalf)-1) + (log(S(absx)) - (gmhalf+0.5));
	if (x < 0) {

		x = sinpi(absx);
		*sign = 2*!!signbit(x) - 1;
		r = log(tgamma_pi/(fabs(x)*absx)) - r;
	}
	return r;
}

#endif
#undef N

/* src/math/tgammaf.c */
float tgammaf(float x)
{
	return tgamma(x);
}

extern double __wasi_ldbl_to_f64(long double ld);
extern long double __wasi_f64_to_ldbl(double d);

long double erfl(long double x) { return __wasi_f64_to_ldbl(erf(__wasi_ldbl_to_f64(x))); }
long double erfcl(long double x) { return __wasi_f64_to_ldbl(erfc(__wasi_ldbl_to_f64(x))); }
long double lgammal(long double x) { return __wasi_f64_to_ldbl(lgamma(__wasi_ldbl_to_f64(x))); }
long double tgammal(long double x) { return __wasi_f64_to_ldbl(tgamma(__wasi_ldbl_to_f64(x))); }

#endif /* __wasi__ */
