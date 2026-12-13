// corecrt.h -- the C runtime's shared types, as mingw-w64's corecrt.h
// declares them: errno_t, rsize_t, intptr_t and uintptr_t, the 32- and
// 64-bit time types the _*32 / _*64 functions take, and the _locale_t
// handle the *_l functions take.

#pragma once

#ifdef _WIN32

#include <stddef.h>

// The CRT's names without the leading underscore (strdup, fileno, max,
// P_WAIT, O_RDONLY, ...) are declared unless the program defines
// _CRT_DECLARE_NONSTDC_NAMES to 0, as under MSVC, which leaves __STDC__
// undefined, or defines mingw-w64's NO_OLDNAMES. Every header that
// declares one tests this switch.
#if (defined(_CRT_DECLARE_NONSTDC_NAMES) && !_CRT_DECLARE_NONSTDC_NAMES) || \
    defined(NO_OLDNAMES)
#define _CRT_INTERNAL_NONSTDC_NAMES 0
#else
#define _CRT_INTERNAL_NONSTDC_NAMES 1
#endif

#ifndef _ERRCODE_DEFINED
#define _ERRCODE_DEFINED
typedef int errno_t;
#endif

#ifndef _RSIZE_T_DEFINED
#define _RSIZE_T_DEFINED
typedef size_t rsize_t;
#endif

// The pointer-sized integers, which the UCRT's corecrt.h takes from
// vcruntime.h, so <stdlib.h> and the other CRT headers declare them.
typedef __INTPTR_TYPE__ intptr_t;
typedef __UINTPTR_TYPE__ uintptr_t;

typedef long __time32_t;
typedef long long __time64_t;

// The count that asks a bounds-checked copy to truncate to the buffer.
#ifndef _TRUNCATE
#define _TRUNCATE ((size_t)-1)
#endif

struct threadlocaleinfostruct;
struct threadmbcinfostruct;
typedef struct threadlocaleinfostruct *pthreadlocinfo;
typedef struct threadmbcinfostruct *pthreadmbcinfo;
struct __lc_time_data;

typedef struct localeinfo_struct {
    pthreadlocinfo locinfo;
    pthreadmbcinfo mbcinfo;
} _locale_tstruct, *_locale_t;

#endif
