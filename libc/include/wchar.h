// <wchar.h> -- wide-character / wide-string surface (C99 7.24).

#pragma once

#include <__badc_crt.h>

// `wchar_t` lives in <stddef.h> (C99 7.17p2); <wchar.h>
// transitively includes it so a source that pulls in only
// `<wchar.h>` still sees the typedef. badc encodes `wchar_t` as
// `int` on the Unix targets, as a 16-bit unit on Windows (UTF-16),
// and as a 16-bit unit anywhere under `-fshort-wchar`.
#include <stddef.h>

// `wint_t` holds any `wchar_t` value plus `WEOF` (C99 7.24.1): glibc's
// `unsigned int`, Apple's `int`, and on Windows the C runtime's
// `unsigned short`, whose WEOF is 0xFFFF.
typedef __WINT_TYPE__ wint_t;
#ifdef _WIN32
#define WEOF ((wint_t)0xFFFF)
#else
#define WEOF ((wint_t)-1)
#endif

// Conversion state for the restartable multibyte functions (C17 7.29.1), in
// the C library's layout, since the library reads and writes it.
#if defined(__APPLE__)
typedef union { char __mbstate8[128]; long long _mbstateL; } mbstate_t;
#elif defined(__linux__)
typedef struct {
    int __count;
    union { unsigned int __wch; char __wchb[4]; } __value;
} mbstate_t;
#else
// msvcrt keeps an int at the start; the rest holds the <uchar.h> conversion
// state libc/lib/uchar_ext.c carries between calls, which msvcrt lacks.
typedef struct { int __state; unsigned char __opaque[124]; } mbstate_t;
#endif

// C17 7.29.1p2, as <stdint.h> defines them.
#ifndef WCHAR_MIN
#define WCHAR_MIN __WCHAR_MIN__
#define WCHAR_MAX __WCHAR_MAX__
#endif

#ifdef __APPLE__
#pragma dylib(libc, "/usr/lib/libSystem.B.dylib")
#pragma binding(libc::wcslen,   "_wcslen")
#pragma binding(libc::wcscmp,   "_wcscmp")
#pragma binding(libc::wcsncmp,  "_wcsncmp")
#pragma binding(libc::wcschr,   "_wcschr")
#pragma binding(libc::wcsrchr,  "_wcsrchr")
#pragma binding(libc::wcscpy,   "_wcscpy")
#pragma binding(libc::wcsncpy,  "_wcsncpy")
#pragma binding(libc::wcscat,   "_wcscat")
#pragma binding(libc::wcstol,   "_wcstol")
#pragma binding(libc::wcstoul,  "_wcstoul")
#pragma binding(libc::wcstod,   "_wcstod")
#pragma binding(libc::wcstok,   "_wcstok")
#pragma binding(libc::wmemchr,  "_wmemchr")
#pragma binding(libc::wmemcmp,  "_wmemcmp")
#pragma binding(libc::wmemcpy,  "_wmemcpy")
#pragma binding(libc::wmemmove, "_wmemmove")
#pragma binding(libc::wmemset,  "_wmemset")
#pragma binding(libc::mbrtowc,  "_mbrtowc")
#pragma binding(libc::wcrtomb,  "_wcrtomb")
#pragma binding(libc::wcsrtombs, "_wcsrtombs")
#pragma binding(libc::wcwidth,  "_wcwidth")
#pragma binding(libc::wcswidth, "_wcswidth")
#pragma binding(libc::mbsrtowcs, "_mbsrtowcs")
#pragma binding(libc::btowc,    "_btowc")
#pragma binding(libc::wctob,    "_wctob")
#pragma binding(libc::wcscoll,  "_wcscoll")
#pragma binding(libc::wcsxfrm,  "_wcsxfrm")
#pragma binding(libc::wcsftime, "_wcsftime")
#pragma binding(libc::fwprintf,  "_fwprintf")
#pragma binding(libc::swprintf,  "_swprintf")
#pragma binding(libc::vfwprintf, "_vfwprintf")
#pragma binding(libc::vswprintf, "_vswprintf")
#pragma binding(libc::vwprintf,  "_vwprintf")
#pragma binding(libc::wprintf,   "_wprintf")
#pragma binding(libc::fgetwc,    "_fgetwc")
#pragma binding(libc::fgetws,    "_fgetws")
#pragma binding(libc::fputwc,    "_fputwc")
#pragma binding(libc::fputws,    "_fputws")
#pragma binding(libc::fwide,     "_fwide")
#pragma binding(libc::getwc,     "_getwc")
#pragma binding(libc::getwchar,  "_getwchar")
#pragma binding(libc::putwc,     "_putwc")
#pragma binding(libc::putwchar,  "_putwchar")
#pragma binding(libc::ungetwc,   "_ungetwc")
#pragma binding(libc::wcstof,    "_wcstof")
#pragma binding(libc::wcstold,   "_wcstold")
#pragma binding(libc::wcstoll,   "_wcstoll")
#pragma binding(libc::wcstoull,  "_wcstoull")
#pragma binding(libc::wcsncat,   "_wcsncat")
#pragma binding(libc::wcscspn,   "_wcscspn")
#pragma binding(libc::wcspbrk,   "_wcspbrk")
#pragma binding(libc::wcsspn,    "_wcsspn")
#pragma binding(libc::wcsstr,    "_wcsstr")
#pragma binding(libc::mbrlen,    "_mbrlen")
#pragma binding(libc::mbsinit,   "_mbsinit")
#pragma binding(libc::fwscanf,   "_fwscanf")
#pragma binding(libc::swscanf,   "_swscanf")
#pragma binding(libc::wscanf,    "_wscanf")
#pragma binding(libc::vfwscanf,  "_vfwscanf")
#pragma binding(libc::vswscanf,  "_vswscanf")
#pragma binding(libc::vwscanf,   "_vwscanf")
#endif

#ifdef __linux__
#pragma dylib(libc, "libc.so.6")
// glibc's checking entry points, which an object built against glibc's headers
// with _FORTIFY_SOURCE calls in place of the functions.
#pragma binding(libc::__wcpcpy_chk,          "__wcpcpy_chk")
#pragma binding(libc::__wcpncpy_chk,         "__wcpncpy_chk")
#pragma binding(libc::__wcrtomb_chk,         "__wcrtomb_chk")
#pragma binding(libc::__wcscat_chk,          "__wcscat_chk")
#pragma binding(libc::__wcscpy_chk,          "__wcscpy_chk")
#pragma binding(libc::__wcslcat_chk,         "__wcslcat_chk")
#pragma binding(libc::__wcslcpy_chk,         "__wcslcpy_chk")
#pragma binding(libc::__wcsncat_chk,         "__wcsncat_chk")
#pragma binding(libc::__wcsncpy_chk,         "__wcsncpy_chk")
#pragma binding(libc::__wcsnrtombs_chk,      "__wcsnrtombs_chk")
#pragma binding(libc::__wcsrtombs_chk,       "__wcsrtombs_chk")
#pragma binding(libc::__wmemcpy_chk,         "__wmemcpy_chk")
#pragma binding(libc::__wmemmove_chk,        "__wmemmove_chk")
#pragma binding(libc::__wmempcpy_chk,        "__wmempcpy_chk")
#pragma binding(libc::__wmemset_chk,         "__wmemset_chk")
#pragma binding(libc::__mbsnrtowcs_chk,      "__mbsnrtowcs_chk")
#pragma binding(libc::__mbsrtowcs_chk,       "__mbsrtowcs_chk")
#pragma binding(libc::__fgetws_chk,          "__fgetws_chk")
#pragma binding(libc::__fgetws_unlocked_chk, "__fgetws_unlocked_chk")
#pragma binding(libc::__swprintf_chk,        "__swprintf_chk")
#pragma binding(libc::__vswprintf_chk,       "__vswprintf_chk")
#pragma binding(libc::__fwprintf_chk,        "__fwprintf_chk")
#pragma binding(libc::__wprintf_chk,         "__wprintf_chk")
#pragma binding(libc::__vfwprintf_chk,       "__vfwprintf_chk")
#pragma binding(libc::__vwprintf_chk,        "__vwprintf_chk")
wchar_t *__wcpcpy_chk(wchar_t *, const wchar_t *, size_t);
wchar_t *__wcpncpy_chk(wchar_t *, const wchar_t *, size_t, size_t);
size_t __wcrtomb_chk(char *, wchar_t, mbstate_t *, size_t);
wchar_t *__wcscat_chk(wchar_t *, const wchar_t *, size_t);
wchar_t *__wcscpy_chk(wchar_t *, const wchar_t *, size_t);
size_t __wcslcat_chk(wchar_t *, const wchar_t *, size_t, size_t);
size_t __wcslcpy_chk(wchar_t *, const wchar_t *, size_t, size_t);
wchar_t *__wcsncat_chk(wchar_t *, const wchar_t *, size_t, size_t);
wchar_t *__wcsncpy_chk(wchar_t *, const wchar_t *, size_t, size_t);
size_t __wcsnrtombs_chk(char *, const wchar_t **, size_t, size_t, mbstate_t *, size_t);
size_t __wcsrtombs_chk(char *, const wchar_t **, size_t, mbstate_t *, size_t);
wchar_t *__wmemcpy_chk(wchar_t *, const wchar_t *, size_t, size_t);
wchar_t *__wmemmove_chk(wchar_t *, const wchar_t *, size_t, size_t);
wchar_t *__wmempcpy_chk(wchar_t *, const wchar_t *, size_t, size_t);
wchar_t *__wmemset_chk(wchar_t *, wchar_t, size_t, size_t);
size_t __mbsnrtowcs_chk(wchar_t *, const char **, size_t, size_t, mbstate_t *, size_t);
size_t __mbsrtowcs_chk(wchar_t *, const char **, size_t, mbstate_t *, size_t);
wchar_t *__fgetws_chk(wchar_t *, size_t, int, struct __c5_FILE *);
wchar_t *__fgetws_unlocked_chk(wchar_t *, size_t, int, struct __c5_FILE *);
int __swprintf_chk(wchar_t *, size_t, int, size_t, const wchar_t *, ...);
int __vswprintf_chk(wchar_t *, size_t, int, size_t, const wchar_t *, __builtin_va_list);
int __fwprintf_chk(struct __c5_FILE *, int, const wchar_t *, ...);
int __wprintf_chk(int, const wchar_t *, ...);
int __vfwprintf_chk(struct __c5_FILE *, int, const wchar_t *, __builtin_va_list);
int __vwprintf_chk(int, const wchar_t *, __builtin_va_list);
// glibc 2.38's C23 entry points, which an object built against its headers in
// C23 mode calls: there strtol and the scanners' %i take a 0b prefix.
#pragma binding(libc::__isoc23_wcstol,     "__isoc23_wcstol")
#pragma binding(libc::__isoc23_wcstoll,    "__isoc23_wcstoll")
#pragma binding(libc::__isoc23_wcstoul,    "__isoc23_wcstoul")
#pragma binding(libc::__isoc23_wcstoull,   "__isoc23_wcstoull")
#pragma binding(libc::__isoc23_wcstol_l,   "__isoc23_wcstol_l")
#pragma binding(libc::__isoc23_wcstoll_l,  "__isoc23_wcstoll_l")
#pragma binding(libc::__isoc23_wcstoul_l,  "__isoc23_wcstoul_l")
#pragma binding(libc::__isoc23_wcstoull_l, "__isoc23_wcstoull_l")
#pragma binding(libc::__isoc23_wscanf,     "__isoc23_wscanf")
#pragma binding(libc::__isoc23_fwscanf,    "__isoc23_fwscanf")
#pragma binding(libc::__isoc23_swscanf,    "__isoc23_swscanf")
#pragma binding(libc::__isoc23_vwscanf,    "__isoc23_vwscanf")
#pragma binding(libc::__isoc23_vfwscanf,   "__isoc23_vfwscanf")
#pragma binding(libc::__isoc23_vswscanf,   "__isoc23_vswscanf")
long __isoc23_wcstol(const wchar_t *, wchar_t **, int);
long long __isoc23_wcstoll(const wchar_t *, wchar_t **, int);
unsigned long __isoc23_wcstoul(const wchar_t *, wchar_t **, int);
unsigned long long __isoc23_wcstoull(const wchar_t *, wchar_t **, int);
long __isoc23_wcstol_l(const wchar_t *, wchar_t **, int, struct __locale_struct *);
long long __isoc23_wcstoll_l(const wchar_t *, wchar_t **, int, struct __locale_struct *);
unsigned long __isoc23_wcstoul_l(const wchar_t *, wchar_t **, int, struct __locale_struct *);
unsigned long long __isoc23_wcstoull_l(const wchar_t *, wchar_t **, int, struct __locale_struct *);
int __isoc23_wscanf(const wchar_t *, ...);
int __isoc23_fwscanf(struct __c5_FILE *, const wchar_t *, ...);
int __isoc23_swscanf(const wchar_t *, const wchar_t *, ...);
int __isoc23_vwscanf(const wchar_t *, __builtin_va_list);
int __isoc23_vfwscanf(struct __c5_FILE *, const wchar_t *, __builtin_va_list);
int __isoc23_vswscanf(const wchar_t *, const wchar_t *, __builtin_va_list);
#pragma binding(libc::wcslen,   "wcslen")
#pragma binding(libc::wcscmp,   "wcscmp")
#pragma binding(libc::wcsncmp,  "wcsncmp")
#pragma binding(libc::wcschr,   "wcschr")
#pragma binding(libc::wcsrchr,  "wcsrchr")
#pragma binding(libc::wcscpy,   "wcscpy")
#pragma binding(libc::wcsncpy,  "wcsncpy")
#pragma binding(libc::wcscat,   "wcscat")
#pragma binding(libc::wcstol,   "wcstol")
#pragma binding(libc::wcstoul,  "wcstoul")
#pragma binding(libc::wcstod,   "wcstod")
#pragma binding(libc::wcstok,   "wcstok")
#pragma binding(libc::wmemchr,  "wmemchr")
#pragma binding(libc::wmemcmp,  "wmemcmp")
#pragma binding(libc::wmemcpy,  "wmemcpy")
#pragma binding(libc::wmemmove, "wmemmove")
#pragma binding(libc::wmemset,  "wmemset")
#pragma binding(libc::mbrtowc,  "mbrtowc")
#pragma binding(libc::wcrtomb,  "wcrtomb")
#pragma binding(libc::wcsrtombs, "wcsrtombs")
#pragma binding(libc::wcwidth,  "wcwidth")
#pragma binding(libc::wcswidth, "wcswidth")
#pragma binding(libc::mbsrtowcs, "mbsrtowcs")
#pragma binding(libc::btowc,    "btowc")
#pragma binding(libc::wctob,    "wctob")
#pragma binding(libc::wcscoll,  "wcscoll")
#pragma binding(libc::wcsxfrm,  "wcsxfrm")
#pragma binding(libc::wcsftime, "wcsftime")
#pragma binding(libc::fwprintf,  "fwprintf")
#pragma binding(libc::swprintf,  "swprintf")
#pragma binding(libc::vfwprintf, "vfwprintf")
#pragma binding(libc::vswprintf, "vswprintf")
#pragma binding(libc::vwprintf,  "vwprintf")
#pragma binding(libc::wprintf,   "wprintf")
#pragma binding(libc::fgetwc,    "fgetwc")
#pragma binding(libc::fgetws,    "fgetws")
#pragma binding(libc::fputwc,    "fputwc")
#pragma binding(libc::fputws,    "fputws")
#pragma binding(libc::fwide,     "fwide")
#pragma binding(libc::getwc,     "getwc")
#pragma binding(libc::getwchar,  "getwchar")
#pragma binding(libc::putwc,     "putwc")
#pragma binding(libc::putwchar,  "putwchar")
#pragma binding(libc::ungetwc,   "ungetwc")
#pragma binding(libc::wcstof,    "wcstof")
#pragma binding(libc::wcstold,   "wcstold")
#pragma binding(libc::wcstoll,   "wcstoll")
#pragma binding(libc::wcstoull,  "wcstoull")
#pragma binding(libc::wcsncat,   "wcsncat")
#pragma binding(libc::wcscspn,   "wcscspn")
#pragma binding(libc::wcspbrk,   "wcspbrk")
#pragma binding(libc::wcsspn,    "wcsspn")
#pragma binding(libc::wcsstr,    "wcsstr")
#pragma binding(libc::mbrlen,    "mbrlen")
#pragma binding(libc::mbsinit,   "mbsinit")
// The C99 scanners glibc's <wchar.h> selects through C17; its C23 and
// _GNU_SOURCE ones, __isoc23_*, also read the 0b prefix and %b.
#pragma binding(libc::fwscanf,   "__isoc99_fwscanf")
#pragma binding(libc::swscanf,   "__isoc99_swscanf")
#pragma binding(libc::wscanf,    "__isoc99_wscanf")
#pragma binding(libc::vfwscanf,  "__isoc99_vfwscanf")
#pragma binding(libc::vswscanf,  "__isoc99_vswscanf")
#pragma binding(libc::vwscanf,   "__isoc99_vwscanf")
#endif

// <stdio.h>'s FILE, which glibc's <wchar.h> also defines.
struct __c5_FILE;
typedef struct __c5_FILE FILE;

#ifdef _WIN32
// The UCRT's corecrt_w*.h sets, which its <wchar.h> includes, and the
// <errno.h> its corecrt_memcpy_s.h includes.
#include <errno.h>
#include <__badc_wstring.h>
#include <__badc_wstdlib.h>
#include <__badc_wstdio.h>
#include <__badc_wio.h>
#include <__badc_wdirect.h>
#include <__badc_wprocess.h>
#include <__badc_wtime.h>
#include <__badc_wconio.h>
#include <__badc_wctype.h>
#pragma dylib(msvcrt, "msvcrt.dll")
#pragma binding(msvcrt::mbrlen,   "mbrlen")
#pragma binding(msvcrt::_wsetlocale, "_wsetlocale")
wchar_t *_wsetlocale(int _Category, const wchar_t *_Locale);
#pragma binding(msvcrt::wcsrtombs, "wcsrtombs")
#pragma binding(msvcrt::mbsrtowcs, "mbsrtowcs")
#pragma binding(msvcrt::mbrtowc,   "mbrtowc")
#pragma binding(msvcrt::wcrtomb,   "wcrtomb")
#pragma binding(msvcrt::btowc,     "btowc")
#pragma binding(msvcrt::wctob,     "wctob")

// Neither msvcrt.dll nor ucrtbase.dll exports the C99 wide-array
// functions (7.24.4.4 / 7.24.4.5); the Microsoft SDK defines them inline
// over the exported primitives. mingw-w64 defines fwide as a request granted, msvcrt streams having no
// orientation, and mbsinit over msvcrt's int-sized conversion state.
// libc/lib/wchar_defs.c defines __BADC_WCHAR_FN empty to take these bodies,
// and <__badc_wstring.h>'s wcsnlen_s, as external definitions (C17 7.1.4p2).
#include <stdarg.h>
#ifndef __BADC_WCHAR_FN
#define __BADC_WCHAR_FN static inline
#endif
__BADC_WCHAR_FN int fwide(struct __c5_FILE *stream, int mode) {
    (void)stream;
    return mode;
}
__BADC_WCHAR_FN int mbsinit(const mbstate_t *ps) {
    return !ps || !(ps->__opaque[0] | ps->__opaque[1] | ps->__opaque[2] | ps->__opaque[3]);
}
__BADC_WCHAR_FN wchar_t *wmemchr(const wchar_t *s, wchar_t c, size_t n) {
    for (; n; --n, ++s)
        if (*s == c)
            return (wchar_t *)s;
    return (wchar_t *)0;
}
__BADC_WCHAR_FN int wmemcmp(const wchar_t *a, const wchar_t *b, size_t n) {
    for (; n; --n, ++a, ++b)
        if (*a != *b)
            return *a < *b ? -1 : 1;
    return 0;
}
__BADC_WCHAR_FN wchar_t *wmemcpy(wchar_t *d, const wchar_t *s, size_t n) {
    for (size_t i = 0; i < n; ++i)
        d[i] = s[i];
    return d;
}
__BADC_WCHAR_FN wchar_t *wmemmove(wchar_t *d, const wchar_t *s, size_t n) {
    if (d < s)
        for (size_t i = 0; i < n; ++i)
            d[i] = s[i];
    else
        for (size_t i = n; i; --i)
            d[i - 1] = s[i - 1];
    return d;
}
__BADC_WCHAR_FN wchar_t *wmemset(wchar_t *d, wchar_t c, size_t n) {
    for (size_t i = 0; i < n; ++i)
        d[i] = c;
    return d;
}
#endif

// Formatted wide-character input/output (C99 7.24.2). On Windows
// libc/lib/wprintf_ext.c defines the six formatters and libc/lib/scanf_ext.c
// the six scanners.
int fwprintf(struct __c5_FILE *restrict stream, const wchar_t *restrict format,
             ...) __BADC_CRT(fwprintf);
int fwscanf(struct __c5_FILE *restrict stream, const wchar_t *restrict format,
            ...) __BADC_CRT(fwscanf);
int swscanf(const wchar_t *restrict s, const wchar_t *restrict format, ...) __BADC_CRT(swscanf);
int vfwprintf(struct __c5_FILE *restrict stream, const wchar_t *restrict format,
              __builtin_va_list arg) __BADC_CRT(vfwprintf);
int vfwscanf(struct __c5_FILE *restrict stream, const wchar_t *restrict format,
             __builtin_va_list arg);
int vswscanf(const wchar_t *restrict s, const wchar_t *restrict format, __builtin_va_list arg);
int vwprintf(const wchar_t *restrict format, __builtin_va_list arg) __BADC_CRT(vwprintf);
int vwscanf(const wchar_t *restrict format, __builtin_va_list arg);
int wprintf(const wchar_t *restrict format, ...) __BADC_CRT(wprintf);
int wscanf(const wchar_t *restrict format, ...) __BADC_CRT(wscanf);
int swprintf(wchar_t *restrict s, size_t n, const wchar_t *restrict format,
             ...) __BADC_CRT(swprintf);
int vswprintf(wchar_t *restrict s, size_t n, const wchar_t *restrict format,
              __builtin_va_list arg) __BADC_CRT(vswprintf);

// Wide-character input/output (C99 7.24.3). On Windows fwide is the
// definition above.
wint_t fgetwc(struct __c5_FILE *stream);
wchar_t *fgetws(wchar_t *restrict s, int n, struct __c5_FILE *restrict stream);
wint_t fputwc(wchar_t c, struct __c5_FILE *stream);
int fputws(const wchar_t *restrict s, struct __c5_FILE *restrict stream);
#ifndef _WIN32
int fwide(struct __c5_FILE *stream, int mode);
#endif
wint_t getwc(struct __c5_FILE *stream);
wint_t getwchar(void);
wint_t putwc(wchar_t c, struct __c5_FILE *stream);
wint_t putwchar(wchar_t c);
wint_t ungetwc(wint_t c, struct __c5_FILE *stream);

// Wide-string handling (C99 7.24.4). `size_t` comes from <stddef.h>.
size_t wcslen(const wchar_t *s);
int wcscmp(const wchar_t *s1, const wchar_t *s2);
int wcsncmp(const wchar_t *s1, const wchar_t *s2, size_t n);
wchar_t *wcschr(const wchar_t *s, wchar_t c);
wchar_t *wcsrchr(const wchar_t *s, wchar_t c);
wchar_t *wcscpy(wchar_t *dest, const wchar_t *src);
wchar_t *wcsncpy(wchar_t *dest, const wchar_t *src, size_t n);
wchar_t *wcscat(wchar_t *dest, const wchar_t *src);
wchar_t *wcsncat(wchar_t *restrict s1, const wchar_t *restrict s2, size_t n);
size_t wcscspn(const wchar_t *s1, const wchar_t *s2);
wchar_t *wcspbrk(const wchar_t *s1, const wchar_t *s2);
size_t wcsspn(const wchar_t *s1, const wchar_t *s2);
wchar_t *wcsstr(const wchar_t *s1, const wchar_t *s2);

// Wide-character array handling (C99 7.24.4.4). On Windows these have
// inline definitions in the target block above, since no system CRT
// exports them.
#ifndef _WIN32
wchar_t *wmemchr(const wchar_t *s, wchar_t c, size_t n);
int wmemcmp(const wchar_t *s1, const wchar_t *s2, size_t n);
wchar_t *wmemcpy(wchar_t *s1, const wchar_t *s2, size_t n);
wchar_t *wmemmove(wchar_t *s1, const wchar_t *s2, size_t n);
wchar_t *wmemset(wchar_t *s, wchar_t c, size_t n);
#endif

// Wide-string numeric conversion (C99 7.24.4.1). On Windows
// libc/lib/strtod_ext.c defines wcstod, wcstof and wcstold.
long wcstol(const wchar_t *nptr, wchar_t **endptr, int base);
unsigned long wcstoul(const wchar_t *nptr, wchar_t **endptr, int base);
long long wcstoll(const wchar_t *restrict nptr, wchar_t **restrict endptr, int base);
unsigned long long wcstoull(const wchar_t *restrict nptr, wchar_t **restrict endptr, int base);
double wcstod(const wchar_t *nptr, wchar_t **endptr) __BADC_CRT(wcstod);
float wcstof(const wchar_t *restrict nptr, wchar_t **restrict endptr) __BADC_CRT(wcstof);
long double wcstold(const wchar_t *restrict nptr, wchar_t **restrict endptr) __BADC_CRT(wcstold);
#ifndef wcstok
wchar_t *wcstok(wchar_t *s, const wchar_t *delim, wchar_t **ptr) __BADC_CRT(wcstok);
#endif

// Conversion state (C99 7.24.6.2; on Windows the definition above) and
// restartable multibyte / wide conversion (C99 7.24.6.3).
#ifndef _WIN32
int mbsinit(const mbstate_t *ps);
#endif
size_t mbrlen(const char *restrict s, size_t n, mbstate_t *restrict ps);
size_t mbrtowc(wchar_t *pwc, const char *s, size_t n, mbstate_t *ps);
size_t wcrtomb(char *s, wchar_t wc, mbstate_t *ps);
size_t wcsrtombs(char *dst, const wchar_t **src, size_t len, mbstate_t *ps);
// C95 7.24.6.4.1: the multibyte->wide reverse of wcsrtombs.
size_t mbsrtowcs(wchar_t *dst, const char **src, size_t len, mbstate_t *ps);

// Single-byte / wide-character conversion (C99 7.24.6.1).
wint_t btowc(int c);
int wctob(wint_t c);

#ifndef _WIN32
// POSIX column width of a wide character, and of the first n characters
// of a wide string: -1 for a non-printing character. Not in C99; the
// Windows C runtime has no equivalent.
int wcwidth(wchar_t wc);
int wcswidth(const wchar_t *s, size_t n);
#endif

// Locale-dependent wide-string collation (C99 7.24.4.4.2, 7.24.4.5.1).
int wcscoll(const wchar_t *s1, const wchar_t *s2);
size_t wcsxfrm(wchar_t *s1, const wchar_t *s2, size_t n);

// Wide-character time formatting (C99 7.24.5.1). `struct tm` comes from
// <time.h>; a pointer to it needs only the tag here.
struct tm;
size_t wcsftime(wchar_t *s, size_t maxsize, const wchar_t *format,
                const struct tm *timeptr);

#if defined(__APPLE__) || defined(__linux__)
#ifndef __BADC_LOCALE_T
#define __BADC_LOCALE_T
#ifdef __APPLE__
typedef struct _xlocale *locale_t;
#else
typedef struct __locale_struct *locale_t;
#endif
#endif
#ifdef __APPLE__
#pragma dylib(libc, "/usr/lib/libSystem.B.dylib")
#pragma binding(libc::wcscasecmp_l, "_wcscasecmp_l")
#pragma binding(libc::wcsncasecmp_l, "_wcsncasecmp_l")
#pragma binding(libc::wcscoll_l, "_wcscoll_l")
#pragma binding(libc::wcsxfrm_l, "_wcsxfrm_l")
#endif
#ifdef __linux__
#pragma dylib(libc, "libc.so.6")
#pragma binding(libc::wcscasecmp_l, "wcscasecmp_l")
#pragma binding(libc::wcsncasecmp_l, "wcsncasecmp_l")
#pragma binding(libc::wcscoll_l, "wcscoll_l")
#pragma binding(libc::wcsxfrm_l, "wcsxfrm_l")
#endif
int wcscasecmp_l(const wchar_t *ws1, const wchar_t *ws2, locale_t locale);
int wcsncasecmp_l(const wchar_t *ws1, const wchar_t *ws2, size_t n, locale_t locale);
int wcscoll_l(const wchar_t *ws1, const wchar_t *ws2, locale_t locale);
size_t wcsxfrm_l(wchar_t *restrict ws1, const wchar_t *restrict ws2, size_t n,
                 locale_t locale);
#endif
