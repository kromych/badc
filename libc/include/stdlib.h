// stdlib.h -- general-purpose libc surface: allocator, conversions,
// process control.
//
// `exit` on Windows binds to `msvcrt!exit`, which runs the CRT's
// atexit chain + flushes stdout / stderr before terminating per
// C99 7.20.4.3p2. The earlier binding (`kernel32!ExitProcess`)
// terminates without draining buffered stdio streams, so a
// program writing through fully-buffered stdout to a pipe loses
// every row that sat unflushed at exit. msvcrt's `exit` is
// already loaded for everything else we link, so the CRT-init
// concern from the original comment doesn't apply to programs
// that touch stdio at all.

#pragma once

// C99 7.20: `<stdlib.h>` exposes `size_t` (and the canonical
// `NULL`). Pull `<stddef.h>` so any code that reaches for
// `size_t` after `#include <stdlib.h>` sees it without having
// to know `<stddef.h>` is the underlying source. Re-include is
// guarded by `<stddef.h>`'s own `#pragma once`.
#include <stddef.h>
#ifdef _WIN32
// The UCRT and mingw-w64 <stdlib.h> include <limits.h>.
#include <limits.h>
#include <corecrt.h>
#endif

#ifndef NULL
#define NULL 0
#endif

#define EXIT_SUCCESS 0
#define EXIT_FAILURE 1
// The largest value the target's `rand` returns: msvcrt's and the UCRT's
// draw 15 bits.
#ifdef __BADC_WINDOWS__
#define RAND_MAX 0x7FFF
#else
#define RAND_MAX 0x7FFFFFFF
#endif

#ifdef __APPLE__
#pragma dylib(libc, "/usr/lib/libSystem.B.dylib")
#pragma binding(libc::malloc,  "_malloc")
#pragma binding(libc::calloc,  "_calloc")
#pragma binding(libc::realloc, "_realloc")
#pragma binding(libc::free,    "_free")
#pragma binding(libc::posix_memalign, "_posix_memalign")
#pragma binding(libc::aligned_alloc,  "_aligned_alloc")
#pragma binding(libc::valloc,         "_valloc")
#pragma binding(libc::atoi,    "_atoi")
#pragma binding(libc::atol,    "_atol")
#pragma binding(libc::atoll,   "_atoll")
#pragma binding(libc::atof,    "_atof")
#pragma binding(libc::strtol,  "_strtol")
#pragma binding(libc::strtoll, "_strtoll")
#pragma binding(libc::strtod,  "_strtod")
#pragma binding(libc::strtof,  "_strtof")
#pragma binding(libc::strtold, "_strtold")
#pragma binding(libc::abs,     "_abs")
#pragma binding(libc::abort,   "_abort")
#pragma binding(libc::exit,    "_exit")
#pragma binding(libc::_Exit,   "__Exit")
#pragma binding(libc::quick_exit,    "_quick_exit")
#pragma binding(libc::at_quick_exit, "_at_quick_exit")
#pragma binding(libc::system,  "_system")
#pragma binding(libc::getenv,  "_getenv")
#pragma binding(libc::setenv,  "_setenv")
#pragma binding(libc::putenv,  "_putenv")
#pragma binding(libc::mblen,    "_mblen")
#pragma binding(libc::mbtowc,   "_mbtowc")
#pragma binding(libc::wctomb,   "_wctomb")
#pragma binding(libc::mbstowcs, "_mbstowcs")
#pragma binding(libc::wcstombs, "_wcstombs")
#pragma binding(libc::qsort,   "_qsort")
#pragma binding(libc::bsearch, "_bsearch")
#pragma binding(libc::rand,    "_rand")
#pragma binding(libc::srand,   "_srand")
#pragma binding(libc::rand_r,  "_rand_r")
#pragma binding(libc::atexit,  "_atexit")
#pragma binding(libc::strtoul, "_strtoul")
#pragma binding(libc::strtoull, "_strtoull")
#pragma binding(libc::mkstemp, "_mkstemp")
#pragma binding(libc::mkostemp, "_mkostemp")
#pragma binding(libc::mkstemps, "_mkstemps")
#pragma binding(libc::mkdtemp, "_mkdtemp")
#pragma binding(libc::mktemp,  "_mktemp")
#pragma binding(libc::random,  "_random")
#pragma binding(libc::srandom, "_srandom")
#pragma binding(libc::drand48, "_drand48")
#pragma binding(libc::srand48, "_srand48")
#pragma binding(libc::lrand48, "_lrand48")
#pragma binding(libc::mrand48, "_mrand48")
#pragma binding(libc::grantpt,   "_grantpt")
#pragma binding(libc::unlockpt,  "_unlockpt")
#pragma binding(libc::posix_openpt,"_posix_openpt")
#pragma binding(libc::ptsname,   "_ptsname")
#pragma binding(libc::ptsname_r, "_ptsname_r")
#pragma binding(libc::getloadavg,"_getloadavg")
// mergesort: BSD stable sort, present in the macOS / BSD libc. glibc has no
// such symbol, so portable code that reaches for it ships its own fallback
// (which is what a Linux configure selects).
int mergesort(void *base, size_t nel, size_t width,
              int (*compar)(const void *, const void *));
#pragma binding(libc::mergesort, "_mergesort")
#endif

#ifdef __linux__
#pragma dylib(libc, "libc.so.6")
// glibc's checking entry points, which an object built against glibc's headers
// with _FORTIFY_SOURCE calls in place of the functions.
#pragma binding(libc::__realpath_chk,  "__realpath_chk")
#pragma binding(libc::__ptsname_r_chk, "__ptsname_r_chk")
#pragma binding(libc::__wctomb_chk,    "__wctomb_chk")
#pragma binding(libc::__mbstowcs_chk,  "__mbstowcs_chk")
#pragma binding(libc::__wcstombs_chk,  "__wcstombs_chk")
char *__realpath_chk(const char *, char *, size_t);
int __ptsname_r_chk(int, char *, size_t, size_t);
int __wctomb_chk(char *, wchar_t, size_t);
size_t __mbstowcs_chk(wchar_t *, const char *, size_t, size_t);
size_t __wcstombs_chk(char *, const wchar_t *, size_t, size_t);
// glibc 2.38's C23 entry points, which an object built against its headers in
// C23 mode calls: there strtol and the scanners' %i take a 0b prefix.
#pragma binding(libc::__isoc23_strtol,     "__isoc23_strtol")
#pragma binding(libc::__isoc23_strtoll,    "__isoc23_strtoll")
#pragma binding(libc::__isoc23_strtoul,    "__isoc23_strtoul")
#pragma binding(libc::__isoc23_strtoull,   "__isoc23_strtoull")
#pragma binding(libc::__isoc23_strtol_l,   "__isoc23_strtol_l")
#pragma binding(libc::__isoc23_strtoll_l,  "__isoc23_strtoll_l")
#pragma binding(libc::__isoc23_strtoul_l,  "__isoc23_strtoul_l")
#pragma binding(libc::__isoc23_strtoull_l, "__isoc23_strtoull_l")
long __isoc23_strtol(const char *, char **, int);
long long __isoc23_strtoll(const char *, char **, int);
unsigned long __isoc23_strtoul(const char *, char **, int);
unsigned long long __isoc23_strtoull(const char *, char **, int);
long __isoc23_strtol_l(const char *, char **, int, struct __locale_struct *);
long long __isoc23_strtoll_l(const char *, char **, int, struct __locale_struct *);
unsigned long __isoc23_strtoul_l(const char *, char **, int, struct __locale_struct *);
unsigned long long __isoc23_strtoull_l(const char *, char **, int, struct __locale_struct *);
#pragma binding(libc::malloc,  "malloc")
#pragma binding(libc::calloc,  "calloc")
#pragma binding(libc::realloc, "realloc")
#pragma binding(libc::free,    "free")
#pragma binding(libc::posix_memalign, "posix_memalign")
#pragma binding(libc::aligned_alloc,  "aligned_alloc")
#pragma binding(libc::valloc,         "valloc")
#pragma binding(libc::memalign,       "memalign")
#pragma binding(libc::atoi,    "atoi")
#pragma binding(libc::atol,    "atol")
#pragma binding(libc::atoll,   "atoll")
#pragma binding(libc::atof,    "atof")
#pragma binding(libc::strtol,  "strtol")
#pragma binding(libc::strtoll, "strtoll")
#pragma binding(libc::strtod,  "strtod")
#pragma binding(libc::strtof,  "strtof")
#pragma binding(libc::strtold, "strtold")
#pragma binding(libc::abs,     "abs")
#pragma binding(libc::abort,   "abort")
#pragma binding(libc::exit,    "exit")
#pragma binding(libc::_Exit,   "_Exit")
#pragma binding(libc::quick_exit,          "quick_exit")
#pragma binding(libc::__cxa_at_quick_exit, "__cxa_at_quick_exit")
#pragma binding(libc::system,  "system")
#pragma binding(libc::getenv,  "getenv")
#pragma binding(libc::setenv,  "setenv")
#pragma binding(libc::putenv,  "putenv")
#pragma binding(libc::clearenv, "clearenv")
#pragma binding(libc::mblen,    "mblen")
#pragma binding(libc::mbtowc,   "mbtowc")
#pragma binding(libc::wctomb,   "wctomb")
#pragma binding(libc::mbstowcs, "mbstowcs")
#pragma binding(libc::wcstombs, "wcstombs")
#pragma binding(libc::qsort,   "qsort")
#pragma binding(libc::bsearch, "bsearch")
#pragma binding(libc::rand,    "rand")
#pragma binding(libc::srand,   "srand")
#pragma binding(libc::rand_r,  "rand_r")
// The Linux C library doesn't export `atexit` as a regular dynamic symbol --
// it's an inline that calls per-DSO `__cxa_atexit(handler, NULL,
// dso_handle)`, so `dlsym(libc.so.6, "atexit")` returns NULL and
// any c5 binary that calls atexit fails at exec with
// "undefined symbol: atexit". Bind the underlying entrypoint
// directly and route atexit() through a header-side macro
// (declared further down), filling in NULL for both the closure
// arg and the dso handle. NULL as dso_handle is the Linux C library's spelling
// for "register on the main program's exit chain."
#pragma binding(libc::__cxa_atexit, "__cxa_atexit")
#pragma binding(libc::strtoul, "strtoul")
#pragma binding(libc::strtoull, "strtoull")
#pragma binding(libc::mkstemp, "mkstemp")
#pragma binding(libc::mkostemp, "mkostemp")
#pragma binding(libc::mkstemps, "mkstemps")
#pragma binding(libc::mkdtemp, "mkdtemp")
#pragma binding(libc::mktemp,  "mktemp")
#pragma binding(libc::random,  "random")
#pragma binding(libc::srandom, "srandom")
#pragma binding(libc::drand48, "drand48")
#pragma binding(libc::srand48, "srand48")
#pragma binding(libc::lrand48, "lrand48")
#pragma binding(libc::mrand48, "mrand48")
#pragma binding(libc::grantpt,   "grantpt")
#pragma binding(libc::unlockpt,  "unlockpt")
#pragma binding(libc::posix_openpt,"posix_openpt")
#pragma binding(libc::ptsname,   "ptsname")
#pragma binding(libc::ptsname_r, "ptsname_r")
#pragma binding(libc::getloadavg,"getloadavg")
#endif

#ifdef _WIN32
#pragma dylib(msvcrt,   "msvcrt.dll")
#pragma dylib(kernel32, "kernel32.dll")
#pragma binding(msvcrt::malloc,  "malloc")
#pragma binding(msvcrt::calloc,  "calloc")
#pragma binding(msvcrt::realloc, "realloc")
#pragma binding(msvcrt::free,    "free")
#pragma binding(msvcrt::atoi,    "atoi")
#pragma binding(msvcrt::atol,    "atol")
// MSVC spells the long-long parse `_atoi64`.
#pragma binding(msvcrt::atoll,   "_atoi64")
#pragma binding(msvcrt::strtol,  "strtol")
#pragma binding(msvcrt::strtoul, "strtoul")
// MSVC has _strtoi64; strtoll itself only landed in UCRT.
#pragma binding(msvcrt::strtoll, "_strtoi64")
// Underscored aliases for source compiled directly against the
// msvcrt spelling (typically through a per-platform `#define`).
#pragma binding(msvcrt::_strtoi64, "_strtoi64")
// Matching unsigned form -- `_strtoui64` is msvcrt's spelling for
// what every other libc calls `strtoull`.
#pragma binding(msvcrt::strtoull, "_strtoui64")
#pragma binding(msvcrt::_strtoui64, "_strtoui64")
#pragma binding(msvcrt::abs,     "abs")
#pragma binding(msvcrt::abort,   "abort")
#pragma binding(msvcrt::system,  "system")
#pragma binding(msvcrt::getenv,  "getenv")
// POSIX putenv is msvcrt's underscored `_putenv` (a `(string) -> int`
// shape). There is no setenv: mingw-w64 declares none, and programs
// supply their own over `_putenv_s(name, value)`.
#pragma binding(msvcrt::putenv,    "_putenv")
#pragma binding(msvcrt::_putenv,   "_putenv")
#pragma binding(msvcrt::_putenv_s, "_putenv_s")
#pragma binding(msvcrt::qsort,     "qsort")
#pragma binding(msvcrt::bsearch,   "bsearch")
#pragma binding(msvcrt::rand,      "rand")
#pragma binding(msvcrt::srand,     "srand")
#pragma binding(msvcrt::exit,      "exit")
// msvcrt's atexit() takes a `void (*)(void)` and registers it on
// the CRT's exit chain. On Linux the C library doesn't export atexit as
// a regular dynamic symbol so the `#ifdef __linux__` branch
// below routes through `__cxa_atexit(handler, NULL, NULL)`;
// msvcrt exports the bare `atexit` directly so we bind it as
// itself.
#pragma binding(msvcrt::atexit,    "atexit")
#pragma binding(msvcrt::_exit,     "_exit")
// msvcrt.dll exports no `_Exit` (a UCRT addition); its `_exit` ends the
// process the same way, running no atexit handler (C99 7.20.4.4).
#pragma binding(msvcrt::_Exit,     "_exit")
#pragma binding(msvcrt::mblen,     "mblen")
#pragma binding(msvcrt::mbtowc,    "mbtowc")
#pragma binding(msvcrt::wctomb,    "wctomb")
#pragma binding(msvcrt::mbstowcs,  "mbstowcs")
#pragma binding(msvcrt::wcstombs,  "wcstombs")
#pragma binding(msvcrt::_itoa,     "_itoa")
#pragma binding(msvcrt::_ltoa,     "_ltoa")
#pragma binding(msvcrt::_ultoa,    "_ultoa")
#pragma binding(msvcrt::_i64toa,   "_i64toa")
#pragma binding(msvcrt::_ui64toa,  "_ui64toa")
#pragma binding(msvcrt::itoa,      "_itoa")
#pragma binding(msvcrt::ltoa,      "_ltoa")
#pragma binding(msvcrt::ultoa,     "_ultoa")
#pragma binding(msvcrt::_ecvt,     "_ecvt")
#pragma binding(msvcrt::_fcvt,     "_fcvt")
#pragma binding(msvcrt::_gcvt,     "_gcvt")
char *_itoa(int value, char *dst, int radix);
char *_ltoa(long value, char *dst, int radix);
char *_ultoa(unsigned long value, char *dst, int radix);
char *_i64toa(long long value, char *dst, int radix);
char *_ui64toa(unsigned long long value, char *dst, int radix);
#if _CRT_INTERNAL_NONSTDC_NAMES
char *itoa(int value, char *dst, int radix);
char *ltoa(long value, char *dst, int radix);
char *ultoa(unsigned long value, char *dst, int radix);
#endif
char *_ecvt(double value, int ndigits, int *decpt, int *sign);
char *_fcvt(double value, int ndigits, int *decpt, int *sign);
char *_gcvt(double value, int ndigits, char *dst);
#include <corecrt.h>
#include <__badc_wstdlib.h>
// The bounds-checked forms <tchar.h>'s _s mappings reach, with mingw-w64's
// prototypes (sec_api/*_s.h); msvcrt.dll exports each on both targets.
#pragma binding(msvcrt::_itoa_s, "_itoa_s")
errno_t _itoa_s(int _Value, char *_DstBuf, size_t _Size, int _Radix);
#pragma binding(msvcrt::_ltoa_s, "_ltoa_s")
errno_t _ltoa_s(long _Val, char *_DstBuf, size_t _Size, int _Radix);
#pragma binding(msvcrt::_ultoa_s, "_ultoa_s")
errno_t _ultoa_s(unsigned long _Val, char *_DstBuf, size_t _Size, int _Radix);
#pragma binding(msvcrt::_i64toa_s, "_i64toa_s")
errno_t _i64toa_s(long long _Val, char *_DstBuf, size_t _Size, int _Radix);
// The number conversions under a locale object, with the UCRT's prototypes.
// msvcrt.dll exports the double, long, unsigned long and 64-bit forms; the
// long long ones bind to the 64-bit ones as strtoll does, and `long double`
// is `double`. libc/lib/locale_ext.c defines _strtof_l.
#pragma binding(msvcrt::_strtod_l, "_strtod_l")
double _strtod_l(const char *_String, char **_EndPtr, _locale_t _Locale);
#pragma binding(msvcrt::_strtold_l, "_strtod_l")
long double _strtold_l(const char *_String, char **_EndPtr, _locale_t _Locale);
float _strtof_l(const char *_String, char **_EndPtr, _locale_t _Locale);
#pragma binding(msvcrt::_strtol_l, "_strtol_l")
long _strtol_l(const char *_String, char **_EndPtr, int _Radix, _locale_t _Locale);
#pragma binding(msvcrt::_strtoul_l, "_strtoul_l")
unsigned long _strtoul_l(const char *_String, char **_EndPtr, int _Radix, _locale_t _Locale);
#pragma binding(msvcrt::_strtoi64_l, "_strtoi64_l")
long long _strtoi64_l(const char *_String, char **_EndPtr, int _Radix, _locale_t _Locale);
#pragma binding(msvcrt::_strtoll_l, "_strtoi64_l")
long long _strtoll_l(const char *_String, char **_EndPtr, int _Radix, _locale_t _Locale);
#pragma binding(msvcrt::_strtoui64_l, "_strtoui64_l")
unsigned long long _strtoui64_l(const char *_String, char **_EndPtr, int _Radix,
                                _locale_t _Locale);
#pragma binding(msvcrt::_strtoull_l, "_strtoui64_l")
unsigned long long _strtoull_l(const char *_String, char **_EndPtr, int _Radix,
                               _locale_t _Locale);
#pragma binding(msvcrt::_atof_l, "_atof_l")
double _atof_l(const char *_String, _locale_t _Locale);
#pragma binding(msvcrt::_atoi_l, "_atoi_l")
int _atoi_l(const char *_String, _locale_t _Locale);
#pragma binding(msvcrt::_atol_l, "_atol_l")
long _atol_l(const char *_String, _locale_t _Locale);
#pragma binding(msvcrt::_atoi64_l, "_atoi64_l")
long long _atoi64_l(const char *_String, _locale_t _Locale);
#pragma binding(msvcrt::_atoll_l, "_atoi64_l")
long long _atoll_l(const char *_String, _locale_t _Locale);
// The results _atodbl, _atoflt and _atoldbl write, with the UCRT's layout:
// _LDOUBLE holds an x87 80-bit value.
typedef struct {
    unsigned char ld[10];
} _LDOUBLE;
#define _PTR_LD(x) ((unsigned char *)(&(x)->ld))
typedef struct {
    double x;
} _CRT_DOUBLE;
typedef struct {
    float f;
} _CRT_FLOAT;
typedef struct {
    long double x;
} _LONGDOUBLE;
typedef struct {
    unsigned char ld12[12];
} _LDBL12;
#pragma binding(msvcrt::_atodbl, "_atodbl")
int _atodbl(_CRT_DOUBLE *_Result, char *_String);
#pragma binding(msvcrt::_atoldbl, "_atoldbl")
int _atoldbl(_LDOUBLE *_Result, char *_String);
#pragma binding(msvcrt::_atodbl_l, "_atodbl_l")
int _atodbl_l(_CRT_DOUBLE *_Result, char *_String, _locale_t _Locale);
#pragma binding(msvcrt::_atoflt_l, "_atoflt_l")
int _atoflt_l(_CRT_FLOAT *_Result, const char *_String, _locale_t _Locale);
#pragma binding(msvcrt::_atoldbl_l, "_atoldbl_l")
int _atoldbl_l(_LDOUBLE *_Result, char *_String, _locale_t _Locale);
// msvcrt.dll has no _atoflt: _atoflt_l in the current locale. ucrtbase.dll's
// reads its own locale, not the one msvcrt.dll's setlocale sets.
// libc/lib/atoflt.c defines __BADC_ATOFLT_FN empty to take this body as the
// external definition.
#ifndef __BADC_ATOFLT_FN
#define __BADC_ATOFLT_FN static inline
#endif
__BADC_ATOFLT_FN int _atoflt(_CRT_FLOAT *_Result, const char *_String) {
    return _atoflt_l(_Result, _String, 0);
}
#pragma binding(msvcrt::_ui64toa_s, "_ui64toa_s")
errno_t _ui64toa_s(unsigned long long _Val, char *_DstBuf, size_t _Size, int _Radix);
#pragma binding(msvcrt::getenv_s, "getenv_s")
errno_t getenv_s(size_t *_ReturnSize, char *_DstBuf, rsize_t _DstSize, const char *_VarName);
#pragma binding(msvcrt::_makepath_s, "_makepath_s")
errno_t _makepath_s(char *_PathResult, size_t _Size, const char *_Drive, const char *_Dir, const char *_Filename, const char *_Ext);
#pragma binding(msvcrt::_searchenv_s, "_searchenv_s")
errno_t _searchenv_s(const char *_Filename, const char *_EnvVar, char *_ResultPath, size_t _SizeInBytes);
#pragma binding(msvcrt::_splitpath_s, "_splitpath_s")
errno_t _splitpath_s(const char *_FullPath, char *_Drive, size_t _DriveSize, char *_Dir, size_t _DirSize, char *_Filename, size_t _FilenameSize, char *_Ext, size_t _ExtSize);
#define _CVTBUFSIZE (309 + 40)
#define __max(a, b) (((a) > (b)) ? (a) : (b))
#define __min(a, b) (((a) < (b)) ? (a) : (b))
// The UCRT defines these for C with its other non-standard names; NOMINMAX
// gates only the <windows.h> copies.
#if _CRT_INTERNAL_NONSTDC_NAMES
#ifndef max
#define max(a, b) (((a) > (b)) ? (a) : (b))
#endif
#ifndef min
#define min(a, b) (((a) < (b)) ? (a) : (b))
#endif
#endif
#ifndef _countof
#define _countof(_Array) (sizeof(_Array) / sizeof(_Array[0]))
#endif
#pragma binding(msvcrt::mbstowcs_s, "mbstowcs_s")
#pragma binding(msvcrt::wcstombs_s, "wcstombs_s")
int mbstowcs_s(size_t *pconverted, wchar_t *dst, size_t dstsz, const char *src,
               size_t count);
int wcstombs_s(size_t *pconverted, char *dst, size_t dstsz, const wchar_t *src,
               size_t count);
// CRT data exports: the system error table and the wide / narrow
// process environment blocks.
#pragma binding(data msvcrt::_sys_nerr,    "_sys_nerr")
#pragma binding(data msvcrt::_sys_errlist, "_sys_errlist")
#if defined(__aarch64__)
// arm64 msvcrt.dll exports no environment data symbols, and ucrtbase's
// `__p__environ` / `__p__wenviron` accessors read UCRT's separate copy
// that msvcrt's getenv / _putenv / _wgetenv never update. Reach the
// vectors through msvcrt's own accessor functions; the wide vector
// stays NULL until the first wide-environment use, matching the CRT's
// initialize-on-demand behavior.
#pragma binding(msvcrt::_get_environ,  "_get_environ")
#pragma binding(msvcrt::_get_wenviron, "_get_wenviron")
void _get_environ(char ***out);
void _get_wenviron(unsigned short ***out);
static inline char **__badc_environ(void) {
    char **v = 0;
    _get_environ(&v);
    return v;
}
static inline unsigned short **__badc_wenviron(void) {
    unsigned short **v = 0;
    _get_wenviron(&v);
    return v;
}
#if _CRT_INTERNAL_NONSTDC_NAMES
#define environ (__badc_environ())
#endif
#define _environ (__badc_environ())
#define _wenviron (__badc_wenviron())
#else
// x64 msvcrt.dll exports the vectors as data: bind each as a
// loader-filled import so reads see the CRT's live view (getenv /
// putenv mutations included). POSIX `environ` aliases the `_environ`
// export. No unit may define these locally -- a local definition
// shadows the import with a slot nothing populates.
#pragma binding(data msvcrt::_wenviron, "_wenviron")
#pragma binding(data msvcrt::_environ,  "_environ")
#pragma binding(data msvcrt::environ,   "_environ")
extern unsigned short **_wenviron;
extern char **_environ;
#if _CRT_INTERNAL_NONSTDC_NAMES
extern char **environ;
#endif
#endif
// The UCRT's <stdlib.h> defines `errno` itself, as <errno.h> does.
#pragma binding(msvcrt::errno_location, "_errno")
int *errno_location(void);
#define errno (*errno_location())
// The UCRT's comparison types and the context-taking sort and search.
typedef int (*_CoreCrtSecureSearchSortCompareFunction)(void *, const void *, const void *);
typedef int (*_CoreCrtNonSecureSearchSortCompareFunction)(const void *, const void *);
#pragma binding(msvcrt::qsort_s,   "qsort_s")
#pragma binding(msvcrt::bsearch_s, "bsearch_s")
void qsort_s(void *base, rsize_t num, rsize_t size,
             _CoreCrtSecureSearchSortCompareFunction compare, void *context);
void *bsearch_s(const void *key, const void *base, rsize_t num, rsize_t size,
                _CoreCrtSecureSearchSortCompareFunction compare, void *context);
// `_doserrno` is an SDK macro over the exported accessor `__doserrno`,
// which returns a pointer to the thread's OS error code.
#pragma binding(msvcrt::__doserrno, "__doserrno")
unsigned long *__doserrno(void);
#define _doserrno (*__doserrno())
extern int _sys_nerr;
extern char *_sys_errlist[];
// Deprecated non-underscore aliases the msvcrt headers still expose.
#if _CRT_INTERNAL_NONSTDC_NAMES
#define sys_nerr _sys_nerr
#define sys_errlist _sys_errlist
#endif
// MSVC CRT size limits (_makepath / _splitpath / environment).
#define _MAX_PATH   260
#define _MAX_DRIVE  3
#define _MAX_DIR    256
#define _MAX_FNAME  256
#define _MAX_EXT    256
#define _MAX_ENV    32767
#endif

void *malloc(size_t size);
void *calloc(size_t n, size_t size);
void *realloc(void *ptr, size_t size);
void free(void *ptr);
// C17 7.22.3.1. On Windows libc/lib/stdlib_ext.c defines it over malloc,
// for the alignments up to 16 that msvcrt's blocks have.
void *aligned_alloc(size_t alignment, size_t size);
#ifndef _WIN32
// Aligned allocation. posix_memalign stores the block through memptr and
// returns 0 or an errno value; memalign is a glibc extension.
int posix_memalign(void **memptr, size_t alignment, size_t size);
void *valloc(size_t size);
#endif
#ifdef __linux__
void *memalign(size_t alignment, size_t size);
#endif
int atoi(const char *s);
// C99 7.20.1.2: atol returns long. A libc return wider than the
// declared type is truncated to that type, so declaring it `int`
// would drop the high half on LP64.
long atol(const char *s);
long long atoll(const char *s);
double atof(const char *s);
// C99 7.20.1.4: strtol/strtoll return long / long long; the declared
// width must match so the 64-bit return register is not narrowed.
long strtol(const char *s, char **endp, int base);
long long strtoll(const char *s, char **endp, int base);
#ifdef _WIN32
long long _strtoi64(const char *s, char **endp, int base);
#endif
double strtod(const char *s, char **endp);
// C99 7.20.1.3. On Windows libc/lib/strtod_ext.c defines these, strtod and
// atof: msvcrt.dll's strtod reads no C99 infinity, NaN or hexadecimal form,
// and it has no float or long double one. Elsewhere `long double` falls
// back to f64 in c5 (16-byte storage, 8-byte precision) -- the return value
// flows through the long-double load/store pipeline; the libc-side
// conversion happens at full 80-bit precision and gets narrowed on the way
// back.
float strtof(const char *restrict s, char **restrict endp);
long double strtold(const char *restrict s, char **restrict endp);
int abs(int x);
// C99 7.20.6.1: absolute value of a long / long long. Provided inline
// rather than through a libc binding because the result reduces to a
// sign test. Undefined when the value is not representable (LONG_MIN /
// LLONG_MIN), as the standard specifies. libc/lib/stdlib_defs.c defines
// __BADC_STDLIB_FN empty to take these bodies, and div's, as the external
// definitions a reference that never saw this header resolves to (C17
// 7.1.4p2).
#ifndef __BADC_STDLIB_FN
#define __BADC_STDLIB_FN static inline
#endif
__BADC_STDLIB_FN long labs(long x) {
    return x < 0 ? -x : x;
}
__BADC_STDLIB_FN long long llabs(long long x) {
    return x < 0 ? -x : x;
}
// C99 7.20.6.2: integer division yielding quotient and remainder
// together. The quotient is truncated toward zero (C99 6.5.5p6) and
// quot * denom + rem == numer, so these reduce to the / and %
// operators. Provided inline rather than through a libc binding
// because the result is a small aggregate returned by value, which c5
// marshals through its own struct-return path.
typedef struct {
    int quot;
    int rem;
} div_t;
typedef struct {
    long quot;
    long rem;
} ldiv_t;
typedef struct {
    long long quot;
    long long rem;
} lldiv_t;
__BADC_STDLIB_FN div_t div(int n, int d) {
    div_t r;
    r.quot = n / d;
    r.rem = n % d;
    return r;
}
__BADC_STDLIB_FN ldiv_t ldiv(long n, long d) {
    ldiv_t r;
    r.quot = n / d;
    r.rem = n % d;
    return r;
}
__BADC_STDLIB_FN lldiv_t lldiv(long long n, long long d) {
    lldiv_t r;
    r.quot = n / d;
    r.rem = n % d;
    return r;
}
// C99 7.20.4: abort / exit / _Exit do not return to the caller.
// `_Noreturn` lets the reachability analysis treat a call as not
// reaching its continuation.
_Noreturn void abort(void);
_Noreturn void exit(int status);
_Noreturn void _Exit(int status);
// C17 7.22.4.7 and 7.22.4.3; msvcrt.dll exports neither, and
// libc/lib/stdlib_ext.c defines both on Windows. The Linux C library's
// `at_quick_exit` is a static wrapper over `__cxa_at_quick_exit`, reached as
// `atexit` is.
_Noreturn void quick_exit(int status);
#ifdef __linux__
int __cxa_at_quick_exit(void (*handler)(void), void *dso);
#define at_quick_exit(handler) __cxa_at_quick_exit((handler), 0)
#else
int at_quick_exit(void (*handler)(void));
#endif
int system(const char *cmd);
char *getenv(const char *name);
#ifdef _WIN32
// msvcrt spells POSIX putenv `_putenv`; code written against the CRT
// calls that name directly.
int _putenv(const char *string);
int _putenv_s(const char *name, const char *value);
_Noreturn void _exit(int status);
#else
int setenv(const char *name, const char *value, int overwrite);
#endif
#ifdef __linux__
// glibc's, as its <stdlib.h> declares it: empties the environment.
int clearenv(void);
#endif
#ifdef _WIN32
#if _CRT_INTERNAL_NONSTDC_NAMES
int putenv(const char *string);
#endif
#else
int putenv(char *string);
#endif
// Multibyte / wide-character string conversion (C99 7.20.8). `wchar_t`
// and `size_t` come from <stddef.h>.
// Per-character conversion (C99 7.20.7): mblen reports the length of
// the next multibyte character, mbtowc and wctomb convert one.
int mblen(const char *s, size_t n);
int mbtowc(wchar_t *pwc, const char *s, size_t n);
int wctomb(char *s, wchar_t wc);
size_t mbstowcs(wchar_t *dest, const char *src, size_t n);
size_t wcstombs(char *dest, const wchar_t *src, size_t n);
void qsort(void *base, size_t n, size_t size, int (*cmp)(const void *, const void *));
void *bsearch(const void *key, const void *base, size_t n, size_t size,
              int (*cmp)(const void *, const void *));
int rand(void);
void srand(unsigned int seed);
#ifndef _WIN32
// POSIX: rand's sequence over a caller-held state.
int rand_r(unsigned int *seed);
#endif
#ifdef __linux__
// See the binding-block comment above. `__cxa_atexit` takes a
// 1-arg handler signature `void (*)(void *)`; c5 callees with
// 0 declared params silently ignore the host's first arg
// register.
int __cxa_atexit(int *handler, char *arg, char *dso);
#define atexit(handler) __cxa_atexit((handler), 0, 0)
#else
int atexit(void (*handler)(void));
#endif
// C99 7.20.1.4: strtoul returns unsigned long, strtoull returns
// unsigned long long. The declared width must match the libc return
// type; an `int` declaration truncates the result to its low 32 bits.
unsigned long strtoul(const char *s, char **endp, int base);
unsigned long long strtoull(const char *s, char **endp, int base);
#ifdef _WIN32
unsigned long long _strtoui64(const char *s, char **endp, int base);
#endif
#ifdef _WIN32
// The msvcrt `_spawn*` / `_cwait` family and its mode constants live in
// <process.h> (matching MSVC), not here: defining `P_WAIT` etc. in <stdlib.h>
// shadows same-named identifiers in code that includes <stdlib.h> but not
// <process.h> -- e.g. an assembler's `P_WAIT` instruction-prefix enumerator.
// msvcrt path-resolution -- analogous to POSIX `realpath`.
// Resolves a relative path against the current directory and
// writes the canonical absolute form into `absPath`.
#pragma binding(msvcrt::_fullpath, "_fullpath")
char *_fullpath(char *absPath, const char *relPath, size_t maxLength);
#endif
int mkstemp(char *templ);
char *mkdtemp(char *templ);
#ifndef _WIN32
// mingw-w64 declares mktemp in <io.h>.
char *mktemp(char *templ);
int mkstemps(char *templ, int suffixlen);
int mkostemp(char *templ, int flags);
long random(void);
void srandom(unsigned int seed);
// SVID 48-bit linear-congruential PRNG family. drand48 returns a double
// in [0.0, 1.0); lrand48 a non-negative long; mrand48 a signed long.
double drand48(void);
long lrand48(void);
long mrand48(void);
void srand48(long seed);
// Pseudo-terminal master/slave setup (POSIX). ptsname returns the slave
// device path for the given master descriptor.
int posix_openpt(int flags);
int grantpt(int fd);
int unlockpt(int fd);
char *ptsname(int fd);
int ptsname_r(int fd, char *buf, unsigned long buflen);
// System load averages over 1/5/15 minutes (BSD).
int getloadavg(double *loadavg, int nelem);
#endif

/* GCC / clang `__clear_cache(begin, end)` is the runtime hint
** that makes instructions newly written into [begin, end)
** observable to the fetch path. AArch64 requires the explicit
** flush; x86_64 hardware keeps the instruction cache coherent
** so the call is effectively a no-op. Each platform exposes
** the flush through a different libc surface, so the wrappers
** below bridge the (begin, end) signature to the native
** (start, len) shape. The Linux C library exports __clear_cache
** directly. */
#ifdef __APPLE__
#pragma binding(libc::sys_icache_invalidate, "_sys_icache_invalidate")
void sys_icache_invalidate(void *start, long long len);
static inline void __clear_cache(void *__begin, void *__end) {
    sys_icache_invalidate(__begin, (long long)((char *)__end - (char *)__begin));
}
#endif

#ifdef __linux__
/* The Linux C library does not export `__clear_cache`; the GCC / clang
** documented surface places the helper in libgcc_s.so.1. ARM
** ARM B2.4.4 requires explicit instruction-cache maintenance
** after a writer publishes new code -- AArch64 callers reach
** for `__clear_cache` to drive that sequence. x86_64 hardware
** keeps the instruction cache coherent with the data side, so
** the symbol stays unreferenced there. Pin the dylib explicitly
** so callers that do reach for it get a DT_NEEDED entry for
** libgcc_s.so.1 next to libc. */
#pragma dylib(libgcc_s, "libgcc_s.so.1")
#pragma binding(libgcc_s::__clear_cache, "__clear_cache")
void __clear_cache(void *__begin, void *__end);
#endif

// glibc's `canonicalize_file_name(path)`, `realpath(path, NULL)` (the
// allocating form). It is glibc-only, so it is gated to Linux.
#ifdef __linux__
#pragma dylib(libc, "libc.so.6")
#pragma binding(libc::canonicalize_file_name, "canonicalize_file_name")
char *canonicalize_file_name(const char *path);
#endif

#ifdef _WIN32
// kernel32's FlushInstructionCache under a reserved name, so the Win32
// declarations of <windows.h> or the SDK's headers are the only ones of
// that name; (HANDLE)-1 is GetCurrentProcess()'s pseudo handle.
#pragma binding(kernel32::__badc_FlushInstructionCache, "FlushInstructionCache")
int __badc_FlushInstructionCache(void *hProcess, const void *lpBaseAddress,
                                 unsigned long long dwSize);
static inline void __clear_cache(void *__begin, void *__end) {
    __badc_FlushInstructionCache((void *)(long long)-1, __begin,
                                 (unsigned long long)((char *)__end - (char *)__begin));
}
#endif

#if defined(__APPLE__) || defined(__linux__)
#ifdef __APPLE__
#pragma dylib(libc, "/usr/lib/libSystem.B.dylib")
#pragma binding(libc::a64l, "_a64l")
#pragma binding(libc::l64a, "_l64a")
#pragma binding(libc::erand48, "_erand48")
#pragma binding(libc::jrand48, "_jrand48")
#pragma binding(libc::lcong48, "_lcong48")
#pragma binding(libc::nrand48, "_nrand48")
#pragma binding(libc::seed48, "_seed48")
#pragma binding(libc::initstate, "_initstate")
#pragma binding(libc::setstate, "_setstate")
// The SDK declares `realpath` with `__DARWIN_EXTSN`: the symbol that takes
// a null buffer and allocates the result.
#pragma binding(libc::realpath, "_realpath$DARWIN_EXTSN")
#pragma binding(libc::setkey, "_setkey")
#if !defined(_POSIX_C_SOURCE) || defined(_DARWIN_C_SOURCE)
#pragma binding(libc::arc4random, "_arc4random")
#pragma binding(libc::arc4random_buf, "_arc4random_buf")
#pragma binding(libc::arc4random_uniform, "_arc4random_uniform")
#endif
#endif
#ifdef __linux__
#pragma dylib(libc, "libc.so.6")
#pragma binding(libc::a64l, "a64l")
#pragma binding(libc::l64a, "l64a")
#pragma binding(libc::erand48, "erand48")
#pragma binding(libc::jrand48, "jrand48")
#pragma binding(libc::lcong48, "lcong48")
#pragma binding(libc::nrand48, "nrand48")
#pragma binding(libc::seed48, "seed48")
#pragma binding(libc::initstate, "initstate")
#pragma binding(libc::setstate, "setstate")
#pragma binding(libc::realpath, "realpath")
#endif
// The rest of the XSI 48-bit generator family, the radix-64 conversions and
// the random(3) state calls; setkey is libSystem's only, glibc having
// dropped it with encrypt.
long a64l(const char *s);
char *l64a(long value);
double erand48(unsigned short xsubi[3]);
long jrand48(unsigned short xsubi[3]);
void lcong48(unsigned short param[7]);
long nrand48(unsigned short xsubi[3]);
unsigned short *seed48(unsigned short seed16v[3]);
char *initstate(unsigned int seed, char *state, size_t size);
#ifdef __APPLE__
char *setstate(const char *state);
void setkey(const char *key);
#if !defined(_POSIX_C_SOURCE) || defined(_DARWIN_C_SOURCE)
// libSystem's kernel-seeded generator: a 32-bit value, `nbytes` random
// bytes, or a value uniform below `upper_bound`.
unsigned int arc4random(void);
void arc4random_buf(void *buf, size_t nbytes);
unsigned int arc4random_uniform(unsigned int upper_bound);
#endif
#else
char *setstate(char *state);
#endif
char *realpath(const char *restrict path, char *restrict resolved);
#endif
