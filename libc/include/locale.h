// locale.h -- locale category selection and numeric formatting
// conventions (C99 7.11).
//
// Category constants are NOT portable across hosts. C99 7.11p1
// specifies the LC_* macro names but the numeric values are
// implementation-defined; each libc picks its own enumeration.
// User code that calls `setlocale(LC_NUMERIC, ...)` must reach
// the host libc with the host's numeric value of `LC_NUMERIC`,
// or the wrong category gets switched (and `localeconv()` then
// returns the wrong decimal separator, etc).
//
//   * macOS Darwin / Windows msvcrt:
//       LC_ALL=0, LC_COLLATE=1, LC_CTYPE=2, LC_MONETARY=3,
//       LC_NUMERIC=4, LC_TIME=5.
//   * Linux (bits/locale.h):
//       LC_CTYPE=0, LC_NUMERIC=1, LC_TIME=2, LC_COLLATE=3,
//       LC_MONETARY=4, LC_MESSAGES=5, LC_ALL=6.
//
// Provide the right enumeration per host.

#pragma once

#if defined(__linux__)
#define LC_CTYPE    0
#define LC_NUMERIC  1
#define LC_TIME     2
#define LC_COLLATE  3
#define LC_MONETARY 4
#define LC_MESSAGES 5
#define LC_ALL      6
#else
#define LC_ALL      0
#define LC_COLLATE  1
#define LC_CTYPE    2
#define LC_MONETARY 3
#define LC_NUMERIC  4
#define LC_TIME     5
#ifdef __APPLE__
// POSIX category absent from the Windows CRT; BSD/macOS numbers it after LC_TIME.
#define LC_MESSAGES 6
#endif
#define LC_MIN      LC_ALL
#define LC_MAX      LC_TIME
#endif

// `struct lconv` members are C17 7.11.2.1's; their order is the C library's,
// since localeconv() returns the library's own object.
#ifdef _WIN32
// MSVC layout: the wide (_W_*) currency strings sit between the narrow
// pointers and the trailing int_* sign/precedence chars. localeconv()
// returns the CRT's struct, so the field order must match exactly.
struct lconv {
    char *decimal_point;
    char *thousands_sep;
    char *grouping;
    char *int_curr_symbol;
    char *currency_symbol;
    char *mon_decimal_point;
    char *mon_thousands_sep;
    char *mon_grouping;
    char *positive_sign;
    char *negative_sign;
    char int_frac_digits;
    char frac_digits;
    char p_cs_precedes;
    char p_sep_by_space;
    char n_cs_precedes;
    char n_sep_by_space;
    char p_sign_posn;
    char n_sign_posn;
    unsigned short *_W_decimal_point;
    unsigned short *_W_thousands_sep;
    unsigned short *_W_int_curr_symbol;
    unsigned short *_W_currency_symbol;
    unsigned short *_W_mon_decimal_point;
    unsigned short *_W_mon_thousands_sep;
    unsigned short *_W_positive_sign;
    unsigned short *_W_negative_sign;
};
#else
struct lconv {
    char *decimal_point;
    char *thousands_sep;
    char *grouping;
    char *int_curr_symbol;
    char *currency_symbol;
    char *mon_decimal_point;
    char *mon_thousands_sep;
    char *mon_grouping;
    char *positive_sign;
    char *negative_sign;
    char int_frac_digits;
    char frac_digits;
    char p_cs_precedes;
    char p_sep_by_space;
    char n_cs_precedes;
    char n_sep_by_space;
    char p_sign_posn;
    char n_sign_posn;
#ifdef __APPLE__
    char int_p_cs_precedes;
    char int_n_cs_precedes;
    char int_p_sep_by_space;
    char int_n_sep_by_space;
#else
    char int_p_cs_precedes;
    char int_p_sep_by_space;
    char int_n_cs_precedes;
    char int_n_sep_by_space;
#endif
    char int_p_sign_posn;
    char int_n_sign_posn;
};
#endif

#ifdef __APPLE__
#pragma dylib(libc, "/usr/lib/libSystem.B.dylib")
#pragma binding(libc::setlocale,  "_setlocale")
#pragma binding(libc::localeconv, "_localeconv")
#endif

#ifdef __linux__
#pragma dylib(libc, "libc.so.6")
#pragma binding(libc::setlocale,  "setlocale")
#pragma binding(libc::localeconv, "localeconv")
#endif

#ifdef _WIN32
#pragma dylib(msvcrt, "msvcrt.dll")
#pragma binding(msvcrt::setlocale,  "setlocale")
#pragma binding(msvcrt::localeconv, "localeconv")
#pragma binding(msvcrt::_create_locale,      "_create_locale")
#pragma binding(msvcrt::_free_locale,        "_free_locale")
#pragma binding(msvcrt::_get_current_locale, "_get_current_locale")
#pragma binding(msvcrt::_wsetlocale,         "_wsetlocale")
#include <corecrt.h>
_locale_t _create_locale(int category, const char *locale);
void _free_locale(_locale_t locale);
_locale_t _get_current_locale(void);
// The UCRT's and mingw-w64's <wchar.h> declare it too.
wchar_t *_wsetlocale(int _Category, const wchar_t *_Locale);
// ucrtbase.dll exports it and msvcrt.dll does not; libc/lib/locale_ext.c
// defines it over _create_locale and joins the link on demand.
_locale_t _wcreate_locale(int _Category, const wchar_t *_Locale);
#endif

char *setlocale(int category, const char *locale);
struct lconv *localeconv(void);

#if defined(__APPLE__) || defined(__linux__)
// POSIX.1-2008 locale objects: locale_t and the calls that make, copy, free
// and install one for the calling thread.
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
#pragma binding(libc::newlocale, "_newlocale")
#pragma binding(libc::duplocale, "_duplocale")
#pragma binding(libc::freelocale, "_freelocale")
#pragma binding(libc::uselocale, "_uselocale")
#endif
#ifdef __linux__
#pragma dylib(libc, "libc.so.6")
#pragma binding(libc::newlocale, "newlocale")
#pragma binding(libc::duplocale, "duplocale")
#pragma binding(libc::freelocale, "freelocale")
#pragma binding(libc::uselocale, "uselocale")
#endif
#ifdef __APPLE__
#define LC_COLLATE_MASK  (1 << 0)
#define LC_CTYPE_MASK    (1 << 1)
#define LC_MESSAGES_MASK (1 << 2)
#define LC_MONETARY_MASK (1 << 3)
#define LC_NUMERIC_MASK  (1 << 4)
#define LC_TIME_MASK     (1 << 5)
#define LC_ALL_MASK                                                                    \
    (LC_COLLATE_MASK | LC_CTYPE_MASK | LC_MESSAGES_MASK | LC_MONETARY_MASK |             \
     LC_NUMERIC_MASK | LC_TIME_MASK)
#else
#define LC_CTYPE_MASK    (1 << LC_CTYPE)
#define LC_NUMERIC_MASK  (1 << LC_NUMERIC)
#define LC_TIME_MASK     (1 << LC_TIME)
#define LC_COLLATE_MASK  (1 << LC_COLLATE)
#define LC_MONETARY_MASK (1 << LC_MONETARY)
#define LC_MESSAGES_MASK (1 << LC_MESSAGES)
// glibc's mask takes its six GNU categories, numbered 7 to 12, too.
#define LC_ALL_MASK                                                                    \
    (LC_CTYPE_MASK | LC_NUMERIC_MASK | LC_TIME_MASK | LC_COLLATE_MASK |                  \
     LC_MONETARY_MASK | LC_MESSAGES_MASK | (0x3f << 7))
#endif
#define LC_GLOBAL_LOCALE ((locale_t)-1L)
locale_t newlocale(int category_mask, const char *locale, locale_t base);
locale_t duplocale(locale_t locobj);
// The SDK's returns an int, 0 on success.
#ifdef __APPLE__
int freelocale(locale_t locobj);
#else
void freelocale(locale_t locobj);
#endif
locale_t uselocale(locale_t newloc);
#if defined(__linux__) && defined(_GNU_SOURCE)
#pragma binding(libc::__ctype_b_loc, "__ctype_b_loc")
const unsigned short **__ctype_b_loc(void);
#pragma binding(libc::__xpg_strerror_r, "__xpg_strerror_r")
int __xpg_strerror_r(int errnum, char *buf, unsigned long buflen);
#endif
#endif
