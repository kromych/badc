// External definitions of <math.h>'s copysign, fdim and, where long double
// is double, fmal, each with its float and long double forms, from the bodies
// the header inlines, and of fma, fmaf and, on Windows, fabsf, for a reference
// that never saw the header (C17 7.1.4p2). The native-link driver offers the
// file like an archive member.

#define __BADC_MATH_FN
#include <math.h>

// The header's intrinsics: each call lowers to one instruction. Wasm has
// none, and the WASI library computes fma and fmaf in software.
#ifndef __wasm__
double fma(double x, double y, double z) {
    return fma(x, y, z);
}
float fmaf(float x, float y, float z) {
    return fmaf(x, y, z);
}
#endif
#ifdef _WIN32
float fabsf(float x) {
    return fabsf(x);
}
#endif
