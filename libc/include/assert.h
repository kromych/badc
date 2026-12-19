// assert.h -- runtime assertions (C17 7.2).
//
// `assert` is defined anew by each inclusion, after the state of `NDEBUG`
// at that point (C17 7.2p1), so the macro sits outside the include guard.
// A failed assertion writes the expression, the enclosing function, the
// file and the line to stderr and calls `abort` (C17 7.2.1.1p2).

#undef assert
#ifdef NDEBUG
#define assert(expr) ((void)0)
#else
#define assert(expr) ((expr) ? ((void)0) : __c5_assert_fail(#expr, __func__, __FILE__, __LINE__))
#endif

#ifndef __C5_ASSERT_H
#define __C5_ASSERT_H

#include <stdio.h>

// One static copy in each unit that includes the header; `abort` is
// declared at block scope so that the header declares no other name.
static _Noreturn void __c5_assert_fail(const char *expr, const char *func, const char *file,
                                       int line) {
    _Noreturn void abort(void);
    fprintf(stderr, "Assertion failed: (%s), function %s, file %s, line %d.\n", expr, func, file,
            line);
    abort();
}

#if defined(__linux__) && defined(_GNU_SOURCE)
#pragma dylib(libc, "libc.so.6")
#pragma binding(libc::__assert_fail, "__assert_fail")
_Noreturn void __assert_fail(const char *expr, const char *file, unsigned int line,
                             const char *func);
#endif

#ifdef _WIN32
#pragma dylib(msvcrt, "msvcrt.dll")
#pragma binding(msvcrt::_wassert, "_wassert")
_Noreturn void _wassert(const unsigned short *expr, const unsigned short *file, unsigned int line);
#endif

#endif
