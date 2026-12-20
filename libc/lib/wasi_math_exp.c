// The WASI targets' <math.h> exponential, power and hyperbolic functions.
// exp, exp2, pow, expf, exp2f and powf port the libm crate 0.2.16, as
// src/math does, so a module computes the interpreter's results; the rest
// port musl's src/math. wasi_math.LICENSE gives the licenses and lists the
// files ported; their notices follow.
/*
 * ====================================================
 * Copyright (C) 2004 by Sun Microsystems, Inc. All rights reserved.
 *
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
/*-
 * Copyright (c) 2005 David Schultz <das@FreeBSD.ORG>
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

/* origin: FreeBSD /usr/src/lib/msun/src/e_exp.c, as the libm crate 0.2.16 ports it */
static const double
exp_half[2] = {0.5, -0.5},
exp_ln2hi = 6.93147180369123816490e-01,
exp_ln2lo = 1.90821492927058770002e-10,
exp_invln2 = 1.44269504088896338700e+00,
exp_P1 = 1.66666666666666019037e-01,
exp_P2 = -2.77777777770155933842e-03,
exp_P3 = 6.61375632143793436117e-05,
exp_P4 = -1.65339022054652515390e-06,
exp_P5 = 4.13813679705723846039e-08;

double exp(double x)
{
	double hi, lo, c, xx, y;
	int k, sign;
	uint32_t hx;

	GET_HIGH_WORD(hx, x);
	sign = hx >> 31;
	hx &= 0x7fffffff;

	if (hx >= 0x4086232b) {
		if (isnan(x))
			return x;
		if (x > 709.782712893383973096) {
			x *= 0x1p1023;
			return x;
		}
		if (x < -745.13321910194110842)
			return 0;
	}

	if (hx > 0x3fd62e42) {
		if (hx >= 0x3ff0a2b2)
			k = (int)(exp_invln2 * x + exp_half[sign]);
		else
			k = 1 - sign - sign;
		hi = x - k * exp_ln2hi;
		lo = k * exp_ln2lo;
		x = hi - lo;
	} else if (hx > 0x3e300000) {
		k = 0;
		hi = x;
		lo = 0;
	} else {
		return 1 + x;
	}

	xx = x * x;
	c = x - xx * (exp_P1 + xx * (exp_P2 + xx * (exp_P3 + xx * (exp_P4 + xx * exp_P5))));
	y = 1 + (x * c / (2 - c) - lo + hi);
	if (k == 0)
		return y;
	return scalbn(y, k);
}

/* origin: FreeBSD /usr/src/lib/msun/src/s_exp2.c, as the libm crate 0.2.16 ports it */
#define EXP2_TBLSIZE 256

static const uint64_t exp2_tbl[EXP2_TBLSIZE * 2] = {
	0x3fe6a09e667f3d5dULL, 0x3d39880000000000ULL,
	0x3fe6b052fa751744ULL, 0x3cd8000000000000ULL,
	0x3fe6c012750bd9feULL, 0xbd28780000000000ULL,
	0x3fe6cfdcddd476bfULL, 0x3d1ec00000000000ULL,
	0x3fe6dfb23c651a29ULL, 0xbcd8000000000000ULL,
	0x3fe6ef9298593ae3ULL, 0xbcbc000000000000ULL,
	0x3fe6ff7df9519386ULL, 0xbd2fd80000000000ULL,
	0x3fe70f7466f42da3ULL, 0xbd2c880000000000ULL,
	0x3fe71f75e8ec5fc3ULL, 0x3d13c00000000000ULL,
	0x3fe72f8286eacf05ULL, 0xbd38300000000000ULL,
	0x3fe73f9a48a58152ULL, 0xbd00c00000000000ULL,
	0x3fe74fbd35d7ccfcULL, 0x3d2f880000000000ULL,
	0x3fe75feb564267f1ULL, 0x3d03e00000000000ULL,
	0x3fe77024b1ab6d48ULL, 0xbd27d00000000000ULL,
	0x3fe780694fde5d38ULL, 0xbcdd000000000000ULL,
	0x3fe790b938ac1d00ULL, 0x3ce3000000000000ULL,
	0x3fe7a11473eb0178ULL, 0xbced000000000000ULL,
	0x3fe7b17b0976d060ULL, 0x3d20400000000000ULL,
	0x3fe7c1ed0130c133ULL, 0x3ca0000000000000ULL,
	0x3fe7d26a62ff8636ULL, 0xbd26900000000000ULL,
	0x3fe7e2f336cf4e3bULL, 0xbd02e00000000000ULL,
	0x3fe7f3878491c3e8ULL, 0xbd24580000000000ULL,
	0x3fe80427543e1b4eULL, 0x3d33000000000000ULL,
	0x3fe814d2add1071aULL, 0x3d0f000000000000ULL,
	0x3fe82589994ccd7eULL, 0xbd21c00000000000ULL,
	0x3fe8364c1eb942d0ULL, 0x3d29d00000000000ULL,
	0x3fe8471a4623cab5ULL, 0x3d47100000000000ULL,
	0x3fe857f4179f5bbcULL, 0x3d22600000000000ULL,
	0x3fe868d99b4491afULL, 0xbd32c40000000000ULL,
	0x3fe879cad931a395ULL, 0xbd23000000000000ULL,
	0x3fe88ac7d98a65b8ULL, 0xbd2a800000000000ULL,
	0x3fe89bd0a4785800ULL, 0xbced000000000000ULL,
	0x3fe8ace5422aa223ULL, 0x3d33280000000000ULL,
	0x3fe8be05bad619faULL, 0x3d42b40000000000ULL,
	0x3fe8cf3216b54383ULL, 0xbd2ed00000000000ULL,
	0x3fe8e06a5e08664cULL, 0xbd20500000000000ULL,
	0x3fe8f1ae99157807ULL, 0x3d28280000000000ULL,
	0x3fe902fed0282c0eULL, 0xbd1cb00000000000ULL,
	0x3fe9145b0b91ff96ULL, 0xbd05e00000000000ULL,
	0x3fe925c353aa2ff9ULL, 0x3cf5400000000000ULL,
	0x3fe93737b0cdc64aULL, 0x3d17200000000000ULL,
	0x3fe948b82b5f98aeULL, 0xbd09000000000000ULL,
	0x3fe95a44cbc852cbULL, 0x3d25680000000000ULL,
	0x3fe96bdd9a766f21ULL, 0xbd36d00000000000ULL,
	0x3fe97d829fde4e2aULL, 0xbd01000000000000ULL,
	0x3fe98f33e47a23a3ULL, 0x3d2d000000000000ULL,
	0x3fe9a0f170ca0604ULL, 0xbd38a40000000000ULL,
	0x3fe9b2bb4d53ff89ULL, 0x3d355c0000000000ULL,
	0x3fe9c49182a3f15bULL, 0x3d26b80000000000ULL,
	0x3fe9d674194bb8c5ULL, 0xbcec000000000000ULL,
	0x3fe9e86319e3238eULL, 0x3d17d00000000000ULL,
	0x3fe9fa5e8d07f302ULL, 0x3d16400000000000ULL,
	0x3fea0c667b5de54dULL, 0xbcf5000000000000ULL,
	0x3fea1e7aed8eb8f6ULL, 0x3d09e00000000000ULL,
	0x3fea309bec4a2e27ULL, 0x3d2ad80000000000ULL,
	0x3fea42c980460a5dULL, 0xbd1af00000000000ULL,
	0x3fea5503b23e259bULL, 0x3d0b600000000000ULL,
	0x3fea674a8af46213ULL, 0x3d38880000000000ULL,
	0x3fea799e1330b3a7ULL, 0x3d11200000000000ULL,
	0x3fea8bfe53c12e8dULL, 0x3d06c00000000000ULL,
	0x3fea9e6b5579fcd2ULL, 0xbd29b80000000000ULL,
	0x3feab0e521356fb8ULL, 0x3d2b700000000000ULL,
	0x3feac36bbfd3f381ULL, 0x3cd9000000000000ULL,
	0x3fead5ff3a3c2780ULL, 0x3ce4000000000000ULL,
	0x3feae89f995ad2a3ULL, 0xbd2c900000000000ULL,
	0x3feafb4ce622f367ULL, 0x3d16500000000000ULL,
	0x3feb0e07298db790ULL, 0x3d2fd40000000000ULL,
	0x3feb20ce6c9a89a9ULL, 0x3d12700000000000ULL,
	0x3feb33a2b84f1a4bULL, 0x3d4d470000000000ULL,
	0x3feb468415b747e7ULL, 0xbd38380000000000ULL,
	0x3feb59728de5593aULL, 0x3c98000000000000ULL,
	0x3feb6c6e29f1c56aULL, 0x3d0ad00000000000ULL,
	0x3feb7f76f2fb5e50ULL, 0x3cde800000000000ULL,
	0x3feb928cf22749b2ULL, 0xbd04c00000000000ULL,
	0x3feba5b030a10603ULL, 0xbd0d700000000000ULL,
	0x3febb8e0b79a6f66ULL, 0x3d0d900000000000ULL,
	0x3febcc1e904bc1ffULL, 0x3d02a00000000000ULL,
	0x3febdf69c3f3a16fULL, 0xbd1f780000000000ULL,
	0x3febf2c25bd71db8ULL, 0xbd10a00000000000ULL,
	0x3fec06286141b2e9ULL, 0xbd11400000000000ULL,
	0x3fec199bdd8552e0ULL, 0x3d0be00000000000ULL,
	0x3fec2d1cd9fa64eeULL, 0xbd09400000000000ULL,
	0x3fec40ab5fffd02fULL, 0xbd0ed00000000000ULL,
	0x3fec544778fafd15ULL, 0x3d39660000000000ULL,
	0x3fec67f12e57d0cbULL, 0xbd1a100000000000ULL,
	0x3fec7ba88988c1b6ULL, 0xbd58458000000000ULL,
	0x3fec8f6d9406e733ULL, 0xbd1a480000000000ULL,
	0x3feca3405751c4dfULL, 0x3ccb000000000000ULL,
	0x3fecb720dcef9094ULL, 0x3d01400000000000ULL,
	0x3feccb0f2e6d1689ULL, 0x3cf0200000000000ULL,
	0x3fecdf0b555dc412ULL, 0x3cf3600000000000ULL,
	0x3fecf3155b5bab3bULL, 0xbd06900000000000ULL,
	0x3fed072d4a0789bcULL, 0x3d09a00000000000ULL,
	0x3fed1b532b08c8faULL, 0xbd15e00000000000ULL,
	0x3fed2f87080d8a85ULL, 0x3d1d280000000000ULL,
	0x3fed43c8eacaa203ULL, 0x3d01a00000000000ULL,
	0x3fed5818dcfba491ULL, 0x3cdf000000000000ULL,
	0x3fed6c76e862e6a1ULL, 0xbd03a00000000000ULL,
	0x3fed80e316c9834eULL, 0xbd0cd80000000000ULL,
	0x3fed955d71ff6090ULL, 0x3cf4c00000000000ULL,
	0x3feda9e603db32aeULL, 0x3cff900000000000ULL,
	0x3fedbe7cd63a8325ULL, 0x3ce9800000000000ULL,
	0x3fedd321f301b445ULL, 0xbcf5200000000000ULL,
	0x3fede7d5641c05bfULL, 0xbd1d700000000000ULL,
	0x3fedfc97337b9aecULL, 0xbd16140000000000ULL,
	0x3fee11676b197d5eULL, 0x3d0b480000000000ULL,
	0x3fee264614f5a3e7ULL, 0x3d40ce0000000000ULL,
	0x3fee3b333b16ee5cULL, 0x3d0c680000000000ULL,
	0x3fee502ee78b3fb4ULL, 0xbd09300000000000ULL,
	0x3fee653924676d68ULL, 0xbce5000000000000ULL,
	0x3fee7a51fbc74c44ULL, 0xbd07f80000000000ULL,
	0x3fee8f7977cdb726ULL, 0xbcf3700000000000ULL,
	0x3feea4afa2a490e8ULL, 0x3ce5d00000000000ULL,
	0x3feeb9f4867ccae4ULL, 0x3d161a0000000000ULL,
	0x3feecf482d8e680dULL, 0x3cf5500000000000ULL,
	0x3feee4aaa2188514ULL, 0x3cc6400000000000ULL,
	0x3feefa1bee615a13ULL, 0xbcee800000000000ULL,
	0x3fef0f9c1cb64106ULL, 0xbcfa880000000000ULL,
	0x3fef252b376bb963ULL, 0xbd2c900000000000ULL,
	0x3fef3ac948dd7275ULL, 0x3caa000000000000ULL,
	0x3fef50765b6e4524ULL, 0xbcf4f00000000000ULL,
	0x3fef6632798844fdULL, 0x3cca800000000000ULL,
	0x3fef7bfdad9cbe38ULL, 0x3cfabc0000000000ULL,
	0x3fef91d802243c82ULL, 0xbcd4600000000000ULL,
	0x3fefa7c1819e908eULL, 0xbd0b0c0000000000ULL,
	0x3fefbdba3692d511ULL, 0xbcc0e00000000000ULL,
	0x3fefd3c22b8f7194ULL, 0xbd10de8000000000ULL,
	0x3fefe9d96b2a23eeULL, 0x3cee430000000000ULL,
	0x3ff0000000000000ULL, 0x0000000000000000ULL,
	0x3ff00b1afa5abcbeULL, 0xbcb3400000000000ULL,
	0x3ff0163da9fb3303ULL, 0xbd12170000000000ULL,
	0x3ff02168143b0282ULL, 0x3cba400000000000ULL,
	0x3ff02c9a3e77806cULL, 0x3cef980000000000ULL,
	0x3ff037d42e11bbcaULL, 0xbcc7400000000000ULL,
	0x3ff04315e86e7f89ULL, 0x3cd8300000000000ULL,
	0x3ff04e5f72f65467ULL, 0xbd1a3f0000000000ULL,
	0x3ff059b0d315855aULL, 0xbd02840000000000ULL,
	0x3ff0650a0e3c1f95ULL, 0x3cf1600000000000ULL,
	0x3ff0706b29ddf71aULL, 0x3d15240000000000ULL,
	0x3ff07bd42b72a82dULL, 0xbce9a00000000000ULL,
	0x3ff0874518759bd0ULL, 0x3ce6400000000000ULL,
	0x3ff092bdf66607c8ULL, 0xbd00780000000000ULL,
	0x3ff09e3ecac6f383ULL, 0xbc98000000000000ULL,
	0x3ff0a9c79b1f3930ULL, 0x3cffa00000000000ULL,
	0x3ff0b5586cf988fcULL, 0xbcfac80000000000ULL,
	0x3ff0c0f145e46c8aULL, 0x3cd9c00000000000ULL,
	0x3ff0cc922b724816ULL, 0x3d05200000000000ULL,
	0x3ff0d83b23395dd8ULL, 0xbcfad00000000000ULL,
	0x3ff0e3ec32d3d1f3ULL, 0x3d1bac0000000000ULL,
	0x3ff0efa55fdfa9a6ULL, 0xbd04e80000000000ULL,
	0x3ff0fb66affed2f0ULL, 0xbd0d300000000000ULL,
	0x3ff1073028d7234bULL, 0x3cf1500000000000ULL,
	0x3ff11301d0125b5bULL, 0x3cec000000000000ULL,
	0x3ff11edbab5e2af9ULL, 0x3d16bc0000000000ULL,
	0x3ff12abdc06c31d5ULL, 0x3ce8400000000000ULL,
	0x3ff136a814f2047dULL, 0xbd0ed00000000000ULL,
	0x3ff1429aaea92de9ULL, 0x3ce8e00000000000ULL,
	0x3ff14e95934f3138ULL, 0x3ceb400000000000ULL,
	0x3ff15a98c8a58e71ULL, 0x3d05300000000000ULL,
	0x3ff166a45471c3dfULL, 0x3d03380000000000ULL,
	0x3ff172b83c7d5211ULL, 0x3d28d40000000000ULL,
	0x3ff17ed48695bb9fULL, 0xbd05d00000000000ULL,
	0x3ff18af9388c8d93ULL, 0xbd1c880000000000ULL,
	0x3ff1972658375d66ULL, 0x3d11f00000000000ULL,
	0x3ff1a35beb6fcba7ULL, 0x3d10480000000000ULL,
	0x3ff1af99f81387e3ULL, 0xbd47390000000000ULL,
	0x3ff1bbe084045d54ULL, 0x3d24e40000000000ULL,
	0x3ff1c82f95281c43ULL, 0xbd0a200000000000ULL,
	0x3ff1d4873168b9b2ULL, 0x3ce3800000000000ULL,
	0x3ff1e0e75eb44031ULL, 0x3ceac00000000000ULL,
	0x3ff1ed5022fcd938ULL, 0x3d01900000000000ULL,
	0x3ff1f9c18438cdf7ULL, 0xbd1b780000000000ULL,
	0x3ff2063b88628d8fULL, 0x3d2d940000000000ULL,
	0x3ff212be3578a81eULL, 0x3cd8000000000000ULL,
	0x3ff21f49917ddd41ULL, 0x3d2b340000000000ULL,
	0x3ff22bdda2791323ULL, 0x3d19f80000000000ULL,
	0x3ff2387a6e7561e7ULL, 0xbd19c80000000000ULL,
	0x3ff2451ffb821427ULL, 0x3d02300000000000ULL,
	0x3ff251ce4fb2a602ULL, 0xbd13480000000000ULL,
	0x3ff25e85711eceb0ULL, 0x3d12700000000000ULL,
	0x3ff26b4565e27d16ULL, 0x3d11d00000000000ULL,
	0x3ff2780e341de00fULL, 0x3d31ee0000000000ULL,
	0x3ff284dfe1f5633eULL, 0xbd14c00000000000ULL,
	0x3ff291ba7591bb30ULL, 0xbd13d80000000000ULL,
	0x3ff29e9df51fdf09ULL, 0x3d08b00000000000ULL,
	0x3ff2ab8a66d10e9bULL, 0xbd227c0000000000ULL,
	0x3ff2b87fd0dada3aULL, 0x3d2a340000000000ULL,
	0x3ff2c57e39771af9ULL, 0xbd10800000000000ULL,
	0x3ff2d285a6e402d9ULL, 0xbd0ed00000000000ULL,
	0x3ff2df961f641579ULL, 0xbcf4200000000000ULL,
	0x3ff2ecafa93e2ecfULL, 0xbd24980000000000ULL,
	0x3ff2f9d24abd8822ULL, 0xbd16300000000000ULL,
	0x3ff306fe0a31b625ULL, 0xbd32360000000000ULL,
	0x3ff31432edeea50bULL, 0xbd70df8000000000ULL,
	0x3ff32170fc4cd7b8ULL, 0xbd22480000000000ULL,
	0x3ff32eb83ba8e9a2ULL, 0xbd25980000000000ULL,
	0x3ff33c08b2641766ULL, 0x3d1ed00000000000ULL,
	0x3ff3496266e3fa27ULL, 0xbcdc000000000000ULL,
	0x3ff356c55f929f0fULL, 0xbd30d80000000000ULL,
	0x3ff36431a2de88b9ULL, 0x3d22c80000000000ULL,
	0x3ff371a7373aaa39ULL, 0x3d20600000000000ULL,
	0x3ff37f26231e74feULL, 0xbd16600000000000ULL,
	0x3ff38cae6d05d838ULL, 0xbd0ae00000000000ULL,
	0x3ff39a401b713ec3ULL, 0xbd44720000000000ULL,
	0x3ff3a7db34e5a020ULL, 0x3d08200000000000ULL,
	0x3ff3b57fbfec6e95ULL, 0x3d3e800000000000ULL,
	0x3ff3c32dc313a8f2ULL, 0x3cef800000000000ULL,
	0x3ff3d0e544ede122ULL, 0xbd17a00000000000ULL,
	0x3ff3dea64c1234bbULL, 0x3d26300000000000ULL,
	0x3ff3ec70df1c4eccULL, 0xbd48a60000000000ULL,
	0x3ff3fa4504ac7e8cULL, 0xbd3cdc0000000000ULL,
	0x3ff40822c367a0bbULL, 0x3d25b80000000000ULL,
	0x3ff4160a21f72e95ULL, 0x3d1ec00000000000ULL,
	0x3ff423fb27094646ULL, 0xbd13600000000000ULL,
	0x3ff431f5d950a920ULL, 0x3d23980000000000ULL,
	0x3ff43ffa3f84b9ebULL, 0x3cfa000000000000ULL,
	0x3ff44e0860618919ULL, 0xbcf6c00000000000ULL,
	0x3ff45c2042a7d201ULL, 0xbd0bc00000000000ULL,
	0x3ff46a41ed1d0016ULL, 0xbd12800000000000ULL,
	0x3ff4786d668b3326ULL, 0x3d30e00000000000ULL,
	0x3ff486a2b5c13c00ULL, 0xbd2d400000000000ULL,
	0x3ff494e1e192af04ULL, 0x3d0c200000000000ULL,
	0x3ff4a32af0d7d372ULL, 0xbd1e500000000000ULL,
	0x3ff4b17dea6db801ULL, 0x3d07800000000000ULL,
	0x3ff4bfdad53629e1ULL, 0xbd13800000000000ULL,
	0x3ff4ce41b817c132ULL, 0x3d00800000000000ULL,
	0x3ff4dcb299fddddbULL, 0x3d2c700000000000ULL,
	0x3ff4eb2d81d8ab96ULL, 0xbd1ce00000000000ULL,
	0x3ff4f9b2769d2d02ULL, 0x3d19200000000000ULL,
	0x3ff508417f4531c1ULL, 0xbd08c00000000000ULL,
	0x3ff516daa2cf662aULL, 0xbcfa000000000000ULL,
	0x3ff5257de83f51eaULL, 0x3d4a080000000000ULL,
	0x3ff5342b569d4edaULL, 0xbd26d80000000000ULL,
	0x3ff542e2f4f6ac1aULL, 0xbd32440000000000ULL,
	0x3ff551a4ca5d94dbULL, 0x3d483c0000000000ULL,
	0x3ff56070dde9116bULL, 0x3d24b00000000000ULL,
	0x3ff56f4736b529deULL, 0x3d415a0000000000ULL,
	0x3ff57e27dbe2c40eULL, 0xbd29e00000000000ULL,
	0x3ff58d12d497c76fULL, 0xbd23080000000000ULL,
	0x3ff59c0827ff0b4cULL, 0x3d4dec0000000000ULL,
	0x3ff5ab07dd485427ULL, 0xbcc4000000000000ULL,
	0x3ff5ba11fba87af4ULL, 0x3d30080000000000ULL,
	0x3ff5c9268a59460bULL, 0xbd26c80000000000ULL,
	0x3ff5d84590998e3fULL, 0x3d469a0000000000ULL,
	0x3ff5e76f15ad20e1ULL, 0xbd1b400000000000ULL,
	0x3ff5f6a320dcebcaULL, 0x3d17700000000000ULL,
	0x3ff605e1b976dcb8ULL, 0x3d26f80000000000ULL,
	0x3ff6152ae6cdf715ULL, 0x3d01000000000000ULL,
	0x3ff6247eb03a5531ULL, 0xbd15d00000000000ULL,
	0x3ff633dd1d1929b5ULL, 0xbd12d00000000000ULL,
	0x3ff6434634ccc313ULL, 0xbcea800000000000ULL,
	0x3ff652b9febc8efaULL, 0xbd28600000000000ULL,
	0x3ff6623882553397ULL, 0x3d71fe0000000000ULL,
	0x3ff671c1c708328eULL, 0xbd37200000000000ULL,
	0x3ff68155d44ca97eULL, 0x3ce6800000000000ULL,
	0x3ff690f4b19e9471ULL, 0xbd29780000000000ULL,
};

double exp2(double x)
{
	double redux = 0x1.8p52 / EXP2_TBLSIZE;
	double p1 = 0x1.62e42fefa39efp-1, p2 = 0x1.ebfbdff82c575p-3, p3 = 0x1.c6b08d704a0a6p-5;
	double p4 = 0x1.3b2ab88f70400p-7, p5 = 0x1.5d88003875c74p-10;
	double t, r, z, uf;
	uint64_t ui = asuint64(x);
	uint32_t ix = (ui >> 32) & 0x7fffffff;
	uint32_t i0, ku;
	int32_t ki;

	if (ix >= 0x408ff000) {
		if (ix >= 0x40900000 && ui >> 63 == 0) {
			x *= 0x1p1023;
			return x;
		}
		if (ix >= 0x7ff00000)
			return -1.0 / x;
		if (ui >> 63 != 0 && x <= -1075.0)
			return 0.0;
	} else if (ix < 0x3c900000) {
		return 1.0 + x;
	}

	ui = asuint64(x + redux);
	i0 = (uint32_t)ui;
	i0 += EXP2_TBLSIZE / 2;
	ku = i0 / EXP2_TBLSIZE * EXP2_TBLSIZE;
	ki = (int32_t)ku / EXP2_TBLSIZE;
	i0 %= EXP2_TBLSIZE;
	uf = asdouble(ui) - redux;
	z = x - uf;

	t = asdouble(exp2_tbl[2 * i0]);
	z -= asdouble(exp2_tbl[2 * i0 + 1]);
	r = t + t * z * (p1 + z * (p2 + z * (p3 + z * (p4 + z * p5))));
	return scalbn(r, ki);
}

/* origin: FreeBSD /usr/src/lib/msun/src/s_expm1.c */
static const double
o_threshold = 7.09782712893383973096e+02,
ln2_hi      = 6.93147180369123816490e-01,
ln2_lo      = 1.90821492927058770002e-10,
invln2      = 1.44269504088896338700e+00,

Q1 = -3.33333333333331316428e-02,
Q2 =  1.58730158725481460165e-03,
Q3 = -7.93650757867487942473e-05,
Q4 =  4.00821782732936239552e-06,
Q5 = -2.01099218183624371326e-07;

double expm1(double x)
{
	double_t y,hi,lo,c,t,e,hxs,hfx,r1,twopk;
	union {double f; uint64_t i;} u = {x};
	uint32_t hx = u.i>>32 & 0x7fffffff;
	int k, sign = u.i>>63;

	if (hx >= 0x4043687A) {
		if (isnan(x))
			return x;
		if (sign)
			return -1;
		if (x > o_threshold) {
			x *= 0x1p1023;
			return x;
		}
	}

	if (hx > 0x3fd62e42) {
		if (hx < 0x3FF0A2B2) {
			if (!sign) {
				hi = x - ln2_hi;
				lo = ln2_lo;
				k =  1;
			} else {
				hi = x + ln2_hi;
				lo = -ln2_lo;
				k = -1;
			}
		} else {
			k  = invln2*x + (sign ? -0.5 : 0.5);
			t  = k;
			hi = x - t*ln2_hi;
			lo = t*ln2_lo;
		}
		x = hi-lo;
		c = (hi-x)-lo;
	} else if (hx < 0x3c900000) {
		if (hx < 0x00100000)
			FORCE_EVAL((float)x);
		return x;
	} else
		k = 0;

	hfx = 0.5*x;
	hxs = x*hfx;
	r1 = 1.0+hxs*(Q1+hxs*(Q2+hxs*(Q3+hxs*(Q4+hxs*Q5))));
	t  = 3.0-r1*hfx;
	e  = hxs*((r1-t)/(6.0 - x*t));
	if (k == 0)
		return x - (x*e-hxs);
	e  = x*(e-c) - c;
	e -= hxs;

	if (k == -1)
		return 0.5*(x-e) - 0.5;
	if (k == 1) {
		if (x < -0.25)
			return -2.0*(e-(x+0.5));
		return 1.0+2.0*(x-e);
	}
	u.i = (uint64_t)(0x3ff + k)<<52;
	twopk = u.f;
	if (k < 0 || k > 56) {
		y = x - e + 1.0;
		if (k == 1024)
			y = y*2.0*0x1p1023;
		else
			y = y*twopk;
		return y - 1.0;
	}
	u.i = (uint64_t)(0x3ff - k)<<52;
	if (k < 20)
		y = (x-e+(1-u.f))*twopk;
	else
		y = (x-(e+u.f)+1)*twopk;
	return y;
}

/* origin: FreeBSD /usr/src/lib/msun/src/e_pow.c, as the libm crate 0.2.16 ports it */
static const double
pow_bp[2] = {1.0, 1.5},
pow_dp_h[2] = {0.0, 5.84962487220764160156e-01},
pow_dp_l[2] = {0.0, 1.35003920212974897128e-08},
pow_two53 = 9007199254740992.0,
pow_huge = 1.0e300,
pow_tiny = 1.0e-300,
pow_L1 = 5.99999999999994648725e-01,
pow_L2 = 4.28571428578550184252e-01,
pow_L3 = 3.33333329818377432918e-01,
pow_L4 = 2.72728123808534006489e-01,
pow_L5 = 2.30660745775561754067e-01,
pow_L6 = 2.06975017800338417784e-01,
pow_P1 = 1.66666666666666019037e-01,
pow_P2 = -2.77777777770155933842e-03,
pow_P3 = 6.61375632143793436117e-05,
pow_P4 = -1.65339022054652515390e-06,
pow_P5 = 4.13813679705723846039e-08,
pow_lg2 = 6.93147180559945286227e-01,
pow_lg2_h = 6.93147182464599609375e-01,
pow_lg2_l = -1.90465429995776804525e-09,
pow_ovt = 8.0085662595372944372e-17,
pow_cp = 9.61796693925975554329e-01,
pow_cp_h = 9.61796700954437255859e-01,
pow_cp_l = -7.02846165095275826516e-09,
pow_ivln2 = 1.44269504088896338700e+00,
pow_ivln2_h = 1.44269502162933349609e+00,
pow_ivln2_l = 1.92596299112661746887e-08;

/* The NaN among a and b, a first, made quiet: src/math's choice, which no
 * engine's NaN propagation decides. */
static double first_nan(double a, double b)
{
	return asdouble((isnan(a) ? asuint64(a) : asuint64(b)) | 1ULL << 51);
}

double pow(double x, double y)
{
	double z, ax, z_h, z_l, p_h, p_l, y1, t1, t2, r, s, t, u, v, w;
	int32_t i, j, k, yisint, n, hx, hy, ix, iy;
	uint32_t lx, ly;

	hx = (int32_t)(asuint64(x) >> 32);
	lx = (uint32_t)asuint64(x);
	hy = (int32_t)(asuint64(y) >> 32);
	ly = (uint32_t)asuint64(y);
	ix = hx & 0x7fffffff;
	iy = hy & 0x7fffffff;

	if (((uint32_t)iy | ly) == 0)
		return 1.0;
	if (hx == 0x3ff00000 && lx == 0)
		return 1.0;
	if (ix > 0x7ff00000 || (ix == 0x7ff00000 && lx != 0) ||
	    iy > 0x7ff00000 || (iy == 0x7ff00000 && ly != 0))
		return first_nan(x, y);

	yisint = 0;
	if (hx < 0) {
		if (iy >= 0x43400000) {
			yisint = 2;
		} else if (iy >= 0x3ff00000) {
			k = (iy >> 20) - 0x3ff;
			if (k > 20) {
				uint32_t jj = ly >> (52 - k);
				if ((jj << (52 - k)) == ly)
					yisint = 2 - (int32_t)(jj & 1);
			} else if (ly == 0) {
				j = iy >> (20 - k);
				if ((j << (20 - k)) == iy)
					yisint = 2 - (j & 1);
			}
		}
	}

	if (ly == 0) {
		if (iy == 0x7ff00000) {
			if (((ix - 0x3ff00000) | (int32_t)lx) == 0)
				return 1.0;
			if (ix >= 0x3ff00000)
				return hy >= 0 ? y : 0.0;
			return hy >= 0 ? 0.0 : -y;
		}
		if (iy == 0x3ff00000)
			return hy >= 0 ? x : 1.0 / x;
		if (hy == 0x40000000)
			return x * x;
		if (hy == 0x3fe00000 && hx >= 0)
			return sqrt(x);
	}

	ax = fabs(x);
	if (lx == 0 && (ix == 0x7ff00000 || ix == 0 || ix == 0x3ff00000)) {
		z = ax;
		if (hy < 0)
			z = 1.0 / z;
		if (hx < 0) {
			if (((ix - 0x3ff00000) | yisint) == 0)
				z = (z - z) / (z - z);
			else if (yisint == 1)
				z = -z;
		}
		return z;
	}

	s = 1.0;
	if (hx < 0) {
		if (yisint == 0)
			return (x - x) / (x - x);
		if (yisint == 1)
			s = -1.0;
	}

	if (iy > 0x41e00000) {
		if (iy > 0x43f00000) {
			if (ix <= 0x3fefffff)
				return hy < 0 ? pow_huge * pow_huge : pow_tiny * pow_tiny;
			if (ix >= 0x3ff00000)
				return hy > 0 ? pow_huge * pow_huge : pow_tiny * pow_tiny;
		}
		if (ix < 0x3fefffff)
			return hy < 0 ? s * pow_huge * pow_huge : s * pow_tiny * pow_tiny;
		if (ix > 0x3ff00000)
			return hy > 0 ? s * pow_huge * pow_huge : s * pow_tiny * pow_tiny;
		t = ax - 1.0;
		w = (t * t) * (0.5 - t * (0.3333333333333333333333 - t * 0.25));
		u = pow_ivln2_h * t;
		v = t * pow_ivln2_l - w * pow_ivln2;
		t1 = u + v;
		SET_LOW_WORD(t1, 0);
		t2 = v - (t1 - u);
	} else {
		double ss, s2, s_h, s_l, t_h, t_l;

		n = 0;
		if (ix < 0x00100000) {
			ax *= pow_two53;
			n -= 53;
			ix = (int32_t)(asuint64(ax) >> 32);
		}
		n += (ix >> 20) - 0x3ff;
		j = ix & 0x000fffff;
		ix = j | 0x3ff00000;
		if (j <= 0x3988E) {
			k = 0;
		} else if (j < 0xBB67A) {
			k = 1;
		} else {
			k = 0;
			n += 1;
			ix -= 0x00100000;
		}
		SET_HIGH_WORD(ax, (uint32_t)ix);

		u = ax - pow_bp[k];
		v = 1.0 / (ax + pow_bp[k]);
		ss = u * v;
		s_h = ss;
		SET_LOW_WORD(s_h, 0);
		INSERT_WORDS(t_h, (((uint32_t)ix >> 1) | 0x20000000) + 0x00080000 + ((uint32_t)k << 18), 0);
		t_l = ax - (t_h - pow_bp[k]);
		s_l = v * ((u - s_h * t_h) - s_h * t_l);

		s2 = ss * ss;
		r = s2 * s2 * (pow_L1 + s2 * (pow_L2 + s2 * (pow_L3 + s2 * (pow_L4 + s2 * (pow_L5 + s2 * pow_L6)))));
		r += s_l * (s_h + ss);
		s2 = s_h * s_h;
		t_h = 3.0 + s2 + r;
		SET_LOW_WORD(t_h, 0);
		t_l = r - ((t_h - 3.0) - s2);

		u = s_h * t_h;
		v = s_l * t_h + t_l * ss;
		p_h = u + v;
		SET_LOW_WORD(p_h, 0);
		p_l = v - (p_h - u);
		z_h = pow_cp_h * p_h;
		z_l = pow_cp_l * p_h + p_l * pow_cp + pow_dp_l[k];

		t = (double)n;
		t1 = ((z_h + z_l) + pow_dp_h[k]) + t;
		SET_LOW_WORD(t1, 0);
		t2 = z_l - (((t1 - t) - pow_dp_h[k]) - z_h);
	}

	y1 = y;
	SET_LOW_WORD(y1, 0);
	p_l = (y - y1) * t1 + y * t2;
	p_h = y1 * t1;
	z = p_l + p_h;
	j = (int32_t)(asuint64(z) >> 32);
	i = (int32_t)asuint64(z);

	if (j >= 0x40900000) {
		if (((j - 0x40900000) | i) != 0)
			return s * pow_huge * pow_huge;
		if (p_l + pow_ovt > z - p_h)
			return s * pow_huge * pow_huge;
	} else if ((j & 0x7fffffff) >= 0x4090cc00) {
		if ((((uint32_t)j - 0xc090cc00) | (uint32_t)i) != 0)
			return s * pow_tiny * pow_tiny;
		if (p_l <= z - p_h)
			return s * pow_tiny * pow_tiny;
	}

	i = j & 0x7fffffff;
	k = (i >> 20) - 0x3ff;
	n = 0;
	if (i > 0x3fe00000) {
		n = j + (0x00100000 >> (k + 1));
		k = ((n & 0x7fffffff) >> 20) - 0x3ff;
		INSERT_WORDS(t, (uint32_t)(n & ~(0x000fffff >> k)), 0);
		n = ((n & 0x000fffff) | 0x00100000) >> (20 - k);
		if (j < 0)
			n = -n;
		p_h -= t;
	}

	t = p_l + p_h;
	SET_LOW_WORD(t, 0);
	u = t * pow_lg2_h;
	v = (p_l - (t - p_h)) * pow_lg2 + t * pow_lg2_l;
	z = u + v;
	w = v - (z - u);
	t = z * z;
	t1 = z - t * (pow_P1 + t * (pow_P2 + t * (pow_P3 + t * (pow_P4 + t * pow_P5))));
	r = (z * t1) / (t1 - 2.0) - (w + z * w);
	z = 1.0 - (r - z);
	j = (int32_t)(asuint64(z) >> 32);
	j += (int32_t)((uint32_t)n << 20);
	if ((j >> 20) <= 0)
		z = scalbn(z, n);
	else
		SET_HIGH_WORD(z, (uint32_t)j);
	return s * z;
}

/* src/math/__expo2.c */
static const int k = 2043;
static const double kln2 = 0x1.62066151add8bp+10;

static double __expo2(double x, double sign)
{
	double scale;

	INSERT_WORDS(scale, (uint32_t)(0x3ff + k/2) << 20, 0);

	return exp(x - kln2) * (sign * scale) * scale;
}

/* src/math/sinh.c */
double sinh(double x)
{
	union {double f; uint64_t i;} u = {.f = x};
	uint32_t w;
	double t, h, absx;

	h = 0.5;
	if (u.i >> 63)
		h = -h;

	u.i &= (uint64_t)-1/2;
	absx = u.f;
	w = u.i >> 32;

	if (w < 0x40862e42) {
		t = expm1(absx);
		if (w < 0x3ff00000) {
			if (w < 0x3ff00000 - (26<<20))

				return x;
			return h*(2*t - t*t/(t+1));
		}

		return h*(t + t/(t+1));
	}

	t = __expo2(absx, 2*h);
	return t;
}

/* src/math/cosh.c */
double cosh(double x)
{
	union {double f; uint64_t i;} u = {.f = x};
	uint32_t w;
	double t;

	u.i &= (uint64_t)-1/2;
	x = u.f;
	w = u.i >> 32;

	if (w < 0x3fe62e42) {
		if (w < 0x3ff00000 - (26<<20)) {

			FORCE_EVAL(x + 0x1p120f);
			return 1;
		}
		t = expm1(x);
		return 1 + t*t/(2*(1+t));
	}

	if (w < 0x40862e42) {
		t = exp(x);

		return 0.5*(t + 1/t);
	}

	t = __expo2(x, 1.0);
	return t;
}

/* src/math/tanh.c */
double tanh(double x)
{
	union {double f; uint64_t i;} u = {.f = x};
	uint32_t w;
	int sign;
	double_t t;

	sign = u.i >> 63;
	u.i &= (uint64_t)-1/2;
	x = u.f;
	w = u.i >> 32;

	if (w > 0x3fe193ea) {

		if (w > 0x40340000) {

			t = 1 - 0/x;
		} else {
			t = expm1(2*x);
			t = 1 - 2/(t+2);
		}
	} else if (w > 0x3fd058ae) {

		t = expm1(2*x);
		t = t/(t+2);
	} else if (w >= 0x00100000) {

		t = expm1(-2*x);
		t = -t/(t+2);
	} else {

		FORCE_EVAL((float)x);
		t = x;
	}
	return sign ? -t : t;
}

/* origin: FreeBSD /usr/src/lib/msun/src/e_expf.c, as the libm crate 0.2.16 ports it */
static const float
expf_half[2] = {0.5f, -0.5f},
expf_ln2hi = 6.9314575195e-01f,
expf_ln2lo = 1.4286067653e-06f,
expf_invln2 = 1.4426950216e+00f,
expf_P1 = 1.6666625440e-1f,
expf_P2 = -2.7667332906e-3f;

float expf(float x)
{
	float hi, lo, c, xx, y;
	int k, sign;
	uint32_t hx;

	GET_FLOAT_WORD(hx, x);
	sign = hx >> 31;
	hx &= 0x7fffffff;

	if (hx >= 0x42aeac50) {
		if (hx > 0x7f800000)
			return x;
		if (hx >= 0x42b17218 && !sign) {
			x *= 0x1p127f;
			return x;
		}
		if (sign && hx >= 0x42cff1b5)
			return 0;
	}

	if (hx > 0x3eb17218) {
		if (hx > 0x3f851592)
			k = (int)(expf_invln2 * x + expf_half[sign]);
		else
			k = 1 - sign - sign;
		hi = x - (float)k * expf_ln2hi;
		lo = (float)k * expf_ln2lo;
		x = hi - lo;
	} else if (hx > 0x39000000) {
		k = 0;
		hi = x;
		lo = 0;
	} else {
		return 1 + x;
	}

	xx = x * x;
	c = x - xx * (expf_P1 + xx * expf_P2);
	y = 1 + (x * c / (2 - c) - lo + hi);
	if (k == 0)
		return y;
	return scalbnf(y, k);
}

/* origin: FreeBSD /usr/src/lib/msun/src/s_exp2f.c, as the libm crate 0.2.16 ports it */
#define EXP2F_TBLSIZE 16

static const uint64_t exp2f_tbl[EXP2F_TBLSIZE] = {
	0x3fe6a09e667f3bcdULL, 0x3fe7a11473eb0187ULL,
	0x3fe8ace5422aa0dbULL, 0x3fe9c49182a3f090ULL,
	0x3feae89f995ad3adULL, 0x3fec199bdd85529cULL,
	0x3fed5818dcfba487ULL, 0x3feea4afa2a490daULL,
	0x3ff0000000000000ULL, 0x3ff0b5586cf9890fULL,
	0x3ff172b83c7d517bULL, 0x3ff2387a6e756238ULL,
	0x3ff306fe0a31b715ULL, 0x3ff3dea64c123422ULL,
	0x3ff4bfdad5362a27ULL, 0x3ff5ab07dd485429ULL,
};

float exp2f(float x)
{
	float redux = 0x1.8p23f / EXP2F_TBLSIZE;
	float p1 = 0x1.62e430p-1f, p2 = 0x1.ebfbe0p-3f, p3 = 0x1.c6b348p-5f, p4 = 0x1.3b2c9cp-7f;
	double r, t, z, ukf;
	float uf;
	uint32_t ui = asuint(x), ix = ui & 0x7fffffff, i0, k;

	if (ix > 0x42fc0000) {
		if (ix > 0x7f800000)
			return x;
		if (ui >= 0x43000000 && ui < 0x80000000) {
			x *= 0x1p127f;
			return x;
		}
		if (ui >= 0xc3160000)
			return 0;
	} else if (ix <= 0x33000000) {
		return 1.0f + x;
	}

	ui = asuint(x + redux);
	i0 = ui;
	i0 += EXP2F_TBLSIZE / 2;
	k = i0 / EXP2F_TBLSIZE;
	ukf = asdouble((uint64_t)(0x3ff + k) << 52);
	i0 &= EXP2F_TBLSIZE - 1;
	uf = asfloat(ui);
	uf -= redux;
	z = (double)(x - uf);

	r = asdouble(exp2f_tbl[i0]);
	t = r * z;
	r = r + t * ((double)p1 + z * (double)p2) + t * (z * z) * ((double)p3 + z * (double)p4);
	return (float)(r * ukf);
}

/* origin: FreeBSD /usr/src/lib/msun/src/s_expm1f.c */
static const float
ln2_hif      = 6.9313812256e-01,
ln2_lof      = 9.0580006145e-06,
invln2f      = 1.4426950216e+00,

Q1f = -3.3333212137e-2,
Q2f =  1.5807170421e-3;

float expm1f(float x)
{
	float_t y,hi,lo,c,t,e,hxs,hfx,r1,twopk;
	union {float f; uint32_t i;} u = {x};
	uint32_t hx = u.i & 0x7fffffff;
	int k, sign = u.i >> 31;

	if (hx >= 0x4195b844) {
		if (hx > 0x7f800000)
			return x;
		if (sign)
			return -1;
		if (hx > 0x42b17217) {
			x *= 0x1p127f;
			return x;
		}
	}

	if (hx > 0x3eb17218) {
		if (hx < 0x3F851592) {
			if (!sign) {
				hi = x - ln2_hif;
				lo = ln2_lof;
				k =  1;
			} else {
				hi = x + ln2_hif;
				lo = -ln2_lof;
				k = -1;
			}
		} else {
			k  = invln2f*x + (sign ? -0.5f : 0.5f);
			t  = k;
			hi = x - t*ln2_hif;
			lo = t*ln2_lof;
		}
		x = hi-lo;
		c = (hi-x)-lo;
	} else if (hx < 0x33000000) {
		if (hx < 0x00800000)
			FORCE_EVAL(x*x);
		return x;
	} else
		k = 0;

	hfx = 0.5f*x;
	hxs = x*hfx;
	r1 = 1.0f+hxs*(Q1f+hxs*Q2f);
	t  = 3.0f - r1*hfx;
	e  = hxs*((r1-t)/(6.0f - x*t));
	if (k == 0)
		return x - (x*e-hxs);
	e  = x*(e-c) - c;
	e -= hxs;

	if (k == -1)
		return 0.5f*(x-e) - 0.5f;
	if (k == 1) {
		if (x < -0.25f)
			return -2.0f*(e-(x+0.5f));
		return 1.0f + 2.0f*(x-e);
	}
	u.i = (0x7f+k)<<23;
	twopk = u.f;
	if (k < 0 || k > 56) {
		y = x - e + 1.0f;
		if (k == 128)
			y = y*2.0f*0x1p127f;
		else
			y = y*twopk;
		return y - 1.0f;
	}
	u.i = (0x7f-k)<<23;
	if (k < 23)
		y = (x-e+(1-u.f))*twopk;
	else
		y = (x-(e+u.f)+1)*twopk;
	return y;
}

/* origin: FreeBSD /usr/src/lib/msun/src/e_powf.c, as the libm crate 0.2.16 ports it */
static const float
powf_bp[2] = {1.0f, 1.5f},
powf_dp_h[2] = {0.0f, 5.84960938e-01f},
powf_dp_l[2] = {0.0f, 1.56322085e-06f},
powf_two24 = 16777216.0f,
powf_huge = 1.0e30f,
powf_tiny = 1.0e-30f,
powf_L1 = 6.0000002384e-01f,
powf_L2 = 4.2857143283e-01f,
powf_L3 = 3.3333334327e-01f,
powf_L4 = 2.7272811532e-01f,
powf_L5 = 2.3066075146e-01f,
powf_L6 = 2.0697501302e-01f,
powf_P1 = 1.6666667163e-01f,
powf_P2 = -2.7777778450e-03f,
powf_P3 = 6.6137559770e-05f,
powf_P4 = -1.6533901999e-06f,
powf_P5 = 4.1381369442e-08f,
powf_lg2 = 6.9314718246e-01f,
powf_lg2_h = 6.93145752e-01f,
powf_lg2_l = 1.42860654e-06f,
powf_ovt = 4.2995665694e-08f,
powf_cp = 9.6179670095e-01f,
powf_cp_h = 9.6191406250e-01f,
powf_cp_l = -1.1736857402e-04f,
powf_ivln2 = 1.4426950216e+00f,
powf_ivln2_h = 1.4426879883e+00f,
powf_ivln2_l = 7.0526075433e-06f;

static float first_nanf(float a, float b)
{
	return asfloat((isnan(a) ? asuint(a) : asuint(b)) | 1U << 22);
}

float powf(float x, float y)
{
	float z, ax, z_h, z_l, p_h, p_l, y1, t1, t2, r, sn, t, u, v, w;
	int32_t i, j, k, yisint, n, hx, hy, ix, iy;

	hx = (int32_t)asuint(x);
	hy = (int32_t)asuint(y);
	ix = hx & 0x7fffffff;
	iy = hy & 0x7fffffff;

	if (iy == 0)
		return 1.0f;
	if (hx == 0x3f800000)
		return 1.0f;
	if (ix > 0x7f800000 || iy > 0x7f800000)
		return first_nanf(x, y);

	yisint = 0;
	if (hx < 0) {
		if (iy >= 0x4b800000) {
			yisint = 2;
		} else if (iy >= 0x3f800000) {
			k = (iy >> 23) - 0x7f;
			j = iy >> (23 - k);
			if ((j << (23 - k)) == iy)
				yisint = 2 - (j & 1);
		}
	}

	if (iy == 0x7f800000) {
		if (ix == 0x3f800000)
			return 1.0f;
		if (ix > 0x3f800000)
			return hy >= 0 ? y : 0.0f;
		return hy >= 0 ? 0.0f : -y;
	}
	if (iy == 0x3f800000)
		return hy >= 0 ? x : 1.0f / x;
	if (hy == 0x40000000)
		return x * x;
	if (hy == 0x3f000000 && hx >= 0)
		return sqrtf(x);

	ax = fabsf(x);
	if (ix == 0x7f800000 || ix == 0 || ix == 0x3f800000) {
		z = ax;
		if (hy < 0)
			z = 1.0f / z;
		if (hx < 0) {
			if (((ix - 0x3f800000) | yisint) == 0)
				z = (z - z) / (z - z);
			else if (yisint == 1)
				z = -z;
		}
		return z;
	}

	sn = 1.0f;
	if (hx < 0) {
		if (yisint == 0)
			return (x - x) / (x - x);
		if (yisint == 1)
			sn = -1.0f;
	}

	if (iy > 0x4d000000) {
		if (ix < 0x3f7ffff8)
			return hy < 0 ? sn * powf_huge * powf_huge : sn * powf_tiny * powf_tiny;
		if (ix > 0x3f800007)
			return hy > 0 ? sn * powf_huge * powf_huge : sn * powf_tiny * powf_tiny;
		t = ax - 1.0f;
		w = (t * t) * (0.5f - t * (0.333333333333f - t * 0.25f));
		u = powf_ivln2_h * t;
		v = t * powf_ivln2_l - w * powf_ivln2;
		t1 = asfloat(asuint(u + v) & 0xfffff000);
		t2 = v - (t1 - u);
	} else {
		float s, s2, s_h, s_l, t_h, t_l;

		n = 0;
		if (ix < 0x00800000) {
			ax *= powf_two24;
			n -= 24;
			ix = (int32_t)asuint(ax);
		}
		n += (ix >> 23) - 0x7f;
		j = ix & 0x007fffff;
		ix = j | 0x3f800000;
		if (j <= 0x1cc471) {
			k = 0;
		} else if (j < 0x5db3d7) {
			k = 1;
		} else {
			k = 0;
			n += 1;
			ix -= 0x00800000;
		}
		ax = asfloat((uint32_t)ix);

		u = ax - powf_bp[k];
		v = 1.0f / (ax + powf_bp[k]);
		s = u * v;
		s_h = asfloat(asuint(s) & 0xfffff000);
		t_h = asfloat(((((uint32_t)ix >> 1) & 0xfffff000) | 0x20000000) + 0x00400000 + ((uint32_t)k << 21));
		t_l = ax - (t_h - powf_bp[k]);
		s_l = v * ((u - s_h * t_h) - s_h * t_l);

		s2 = s * s;
		r = s2 * s2 * (powf_L1 + s2 * (powf_L2 + s2 * (powf_L3 + s2 * (powf_L4 + s2 * (powf_L5 + s2 * powf_L6)))));
		r += s_l * (s_h + s);
		s2 = s_h * s_h;
		t_h = asfloat(asuint(3.0f + s2 + r) & 0xfffff000);
		t_l = r - ((t_h - 3.0f) - s2);

		u = s_h * t_h;
		v = s_l * t_h + t_l * s;
		p_h = asfloat(asuint(u + v) & 0xfffff000);
		p_l = v - (p_h - u);
		z_h = powf_cp_h * p_h;
		z_l = powf_cp_l * p_h + p_l * powf_cp + powf_dp_l[k];

		t = (float)n;
		t1 = asfloat(asuint(((z_h + z_l) + powf_dp_h[k]) + t) & 0xfffff000);
		t2 = z_l - (((t1 - t) - powf_dp_h[k]) - z_h);
	}

	y1 = asfloat(asuint(y) & 0xfffff000);
	p_l = (y - y1) * t1 + y * t2;
	p_h = y1 * t1;
	z = p_l + p_h;
	j = (int32_t)asuint(z);
	if (j > 0x43000000) {
		return sn * powf_huge * powf_huge;
	} else if (j == 0x43000000) {
		if (p_l + powf_ovt > z - p_h)
			return sn * powf_huge * powf_huge;
	} else if ((j & 0x7fffffff) > 0x43160000) {
		return sn * powf_tiny * powf_tiny;
	} else if ((uint32_t)j == 0xc3160000 && p_l <= z - p_h) {
		return sn * powf_tiny * powf_tiny;
	}

	i = j & 0x7fffffff;
	k = (i >> 23) - 0x7f;
	n = 0;
	if (i > 0x3f000000) {
		n = j + (0x00800000 >> (k + 1));
		k = ((n & 0x7fffffff) >> 23) - 0x7f;
		t = asfloat((uint32_t)n & ~(0x007fffffU >> k));
		n = ((n & 0x007fffff) | 0x00800000) >> (23 - k);
		if (j < 0)
			n = -n;
		p_h -= t;
	}

	t = asfloat(asuint(p_l + p_h) & 0xffff8000);
	u = t * powf_lg2_h;
	v = (p_l - (t - p_h)) * powf_lg2 + t * powf_lg2_l;
	z = u + v;
	w = v - (z - u);
	t = z * z;
	t1 = z - t * (powf_P1 + t * (powf_P2 + t * (powf_P3 + t * (powf_P4 + t * powf_P5))));
	r = (z * t1) / (t1 - 2.0f) - (w + z * w);
	z = 1.0f - (r - z);
	j = (int32_t)asuint(z);
	j += (int32_t)((uint32_t)n << 23);
	if ((j >> 23) <= 0)
		z = scalbnf(z, n);
	else
		z = asfloat((uint32_t)j);
	return sn * z;
}

/* src/math/__expo2f.c */
static const int kf = 235;
static const float kln2f = 0x1.45c778p+7f;

static float __expo2f(float x, float sign)
{
	float scale;

	SET_FLOAT_WORD(scale, (uint32_t)(0x7f + kf/2) << 23);

	return expf(x - kln2f) * (sign * scale) * scale;
}

/* src/math/sinhf.c */
float sinhf(float x)
{
	union {float f; uint32_t i;} u = {.f = x};
	uint32_t w;
	float t, h, absx;

	h = 0.5;
	if (u.i >> 31)
		h = -h;

	u.i &= 0x7fffffff;
	absx = u.f;
	w = u.i;

	if (w < 0x42b17217) {
		t = expm1f(absx);
		if (w < 0x3f800000) {
			if (w < 0x3f800000 - (12<<23))
				return x;
			return h*(2*t - t*t/(t+1));
		}
		return h*(t + t/(t+1));
	}

	t = __expo2f(absx, 2*h);
	return t;
}

/* src/math/coshf.c */
float coshf(float x)
{
	union {float f; uint32_t i;} u = {.f = x};
	uint32_t w;
	float t;

	u.i &= 0x7fffffff;
	x = u.f;
	w = u.i;

	if (w < 0x3f317217) {
		if (w < 0x3f800000 - (12<<23)) {
			FORCE_EVAL(x + 0x1p120f);
			return 1;
		}
		t = expm1f(x);
		return 1 + t*t/(2*(1+t));
	}

	if (w < 0x42b17217) {
		t = expf(x);
		return 0.5f*(t + 1/t);
	}

	t = __expo2f(x, 1.0f);
	return t;
}

/* src/math/tanhf.c */
float tanhf(float x)
{
	union {float f; uint32_t i;} u = {.f = x};
	uint32_t w;
	int sign;
	float t;

	sign = u.i >> 31;
	u.i &= 0x7fffffff;
	x = u.f;
	w = u.i;

	if (w > 0x3f0c9f54) {

		if (w > 0x41200000) {

			t = 1 + 0/x;
		} else {
			t = expm1f(2*x);
			t = 1 - 2/(t+2);
		}
	} else if (w > 0x3e82c578) {

		t = expm1f(2*x);
		t = t/(t+2);
	} else if (w >= 0x00800000) {

		t = expm1f(-2*x);
		t = -t/(t+2);
	} else {

		FORCE_EVAL(x*x);
		t = x;
	}
	return sign ? -t : t;
}

extern double __wasi_ldbl_to_f64(long double ld);
extern long double __wasi_f64_to_ldbl(double d);

long double expl(long double x) { return __wasi_f64_to_ldbl(exp(__wasi_ldbl_to_f64(x))); }
long double exp2l(long double x) { return __wasi_f64_to_ldbl(exp2(__wasi_ldbl_to_f64(x))); }
long double expm1l(long double x) { return __wasi_f64_to_ldbl(expm1(__wasi_ldbl_to_f64(x))); }
long double powl(long double x, long double y) {
    return __wasi_f64_to_ldbl(pow(__wasi_ldbl_to_f64(x), __wasi_ldbl_to_f64(y)));
}
long double sinhl(long double x) { return __wasi_f64_to_ldbl(sinh(__wasi_ldbl_to_f64(x))); }
long double coshl(long double x) { return __wasi_f64_to_ldbl(cosh(__wasi_ldbl_to_f64(x))); }
long double tanhl(long double x) { return __wasi_f64_to_ldbl(tanh(__wasi_ldbl_to_f64(x))); }

#endif /* __wasi__ */
