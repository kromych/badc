// stdckdint.h -- C23 (7.20) checked integer arithmetic.
//
// Each macro stores `a op b`, wrapped to the type `*r` has, in `*r`, and
// yields whether the mathematical result does not fit (C23 7.20.1). gcc
// and clang define the header in every language mode.

#pragma once

#define __STDC_VERSION_STDCKDINT_H__ 202311L

#define ckd_add(r, a, b) __builtin_add_overflow((a), (b), (r))
#define ckd_sub(r, a, b) __builtin_sub_overflow((a), (b), (r))
#define ckd_mul(r, a, b) __builtin_mul_overflow((a), (b), (r))
