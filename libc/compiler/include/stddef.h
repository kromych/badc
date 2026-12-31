// stddef.h -- the standard "common definitions" header.
// `size_t` is the type of the result of `sizeof`, and `ptrdiff_t` that of
// a difference of pointers (C17 7.19p2). The compiler names both, as the
// ABI of the target has them.
//
// NULL is the canonical zero pointer literal. `offsetof` is
// `__builtin_offsetof`, as gcc's and clang's headers define it:
// an integer constant expression (C17 7.19p3) that accesses no
// object, where the `&((T*)0)->m` shape forms addresses.
#pragma once

typedef __SIZE_TYPE__ size_t;
typedef __PTRDIFF_TYPE__ ptrdiff_t;

// Width and signedness both come from the target ABI: 2 bytes and
// unsigned on Windows, whose wide-string APIs take UTF-16 code units,
// and under `-fshort-wchar`; 4 bytes elsewhere, unsigned under AAPCS64
// and signed under the Linux/x86-64 and Apple arm64 ABIs. Taking the
// predefine verbatim keeps the typedef, `__SIZEOF_WCHAR_T__` and the
// type of `L"..."` in agreement by construction.
typedef __WCHAR_TYPE__ wchar_t;

// C11 6.2.8: a type whose alignment is the greatest fundamental
// alignment, as the platform's headers define it: `long double` on Apple
// targets, a structure of `long long` and `long double` elsewhere.
#ifndef __max_align_t_defined
#ifdef __APPLE__
typedef long double max_align_t;
#else
typedef struct {
    long long __max_align_ll;
    long double __max_align_ld;
} max_align_t;
#endif
#define __max_align_t_defined 1
#endif

#ifndef NULL
#define NULL ((void*)0)
#endif

#ifndef offsetof
#define offsetof(t, m) __builtin_offsetof(t, m)
#endif
