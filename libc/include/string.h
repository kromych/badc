// string.h -- POSIX string + memory routines.
//
// Per-target gating picks the right dylib + symbol name:
//   * macOS: libSystem, with the leading underscore Mach-O wants.
//   * Linux: libc.so.6.
//   * Windows: msvcrt.dll.
//
// `local_name` (the LHS of each `#pragma binding`) is always the
// portable C name; `real_symbol` (the RHS) is whatever the target
// dylib actually exports. Source code keeps using the portable
// spelling regardless of platform.

#pragma once

#ifdef _WIN32
#include <corecrt.h>
#endif

// C99 7.21: `<string.h>` exposes `size_t`. Pull `<stddef.h>`
// so `size_t` reaches every TU that includes `<string.h>`,
// matching the Linux C library / clang / MSVC.
#include <stddef.h>

/* The C library makes the obsolescent <strings.h> routines (bcmp,
** bcopy, bzero, strcasecmp) visible through <string.h> as well; source
** that calls them includes only <string.h>. Windows has no <strings.h>
** surface. */
#ifndef _WIN32
#include <strings.h>
#endif

#ifndef NULL
#define NULL 0
#endif

#ifdef __APPLE__
#pragma dylib(libc, "/usr/lib/libSystem.B.dylib")
#pragma binding(libc::memset,   "_memset")
#pragma binding(libc::memcmp,   "_memcmp")
#pragma binding(libc::memcpy,   "_memcpy")
#pragma binding(libc::memmove,  "_memmove")
#pragma binding(libc::memchr,   "_memchr")
#pragma binding(libc::strlen,   "_strlen")
#pragma binding(libc::strcpy,   "_strcpy")
#pragma binding(libc::strncpy,  "_strncpy")
#pragma binding(libc::strcmp,   "_strcmp")
#pragma binding(libc::strncmp,  "_strncmp")
#pragma binding(libc::strcoll,  "_strcoll")
#pragma binding(libc::strxfrm,  "_strxfrm")
#pragma binding(libc::strchr,   "_strchr")
#pragma binding(libc::strrchr,  "_strrchr")
#pragma binding(libc::strstr,   "_strstr")
#pragma binding(libc::strcat,   "_strcat")
#pragma binding(libc::strncat,  "_strncat")
#pragma binding(libc::strerror, "_strerror")
#pragma binding(libc::strsignal, "_strsignal")
#pragma binding(libc::strdup,   "_strdup")
#pragma binding(libc::strndup,  "_strndup")
#pragma binding(libc::strspn,   "_strspn")
#pragma binding(libc::strcspn,  "_strcspn")
#pragma binding(libc::strpbrk,  "_strpbrk")
#pragma binding(libc::strtok,   "_strtok")
#pragma binding(libc::strtok_r, "_strtok_r")
// libSystem exports only the XSI `strerror_r`; there is no GNU form.
#pragma binding(libc::strerror_r, "_strerror_r")
#pragma binding(libc::strcasestr, "_strcasestr")
#pragma binding(libc::memmem,   "_memmem")
// libSystem's checking entry points, which an object built with
// _FORTIFY_SOURCE calls in place of the functions.
#pragma binding(libc::__memccpy_chk, "___memccpy_chk")
#pragma binding(libc::__memcpy_chk,  "___memcpy_chk")
#pragma binding(libc::__memmove_chk, "___memmove_chk")
#pragma binding(libc::__memset_chk,  "___memset_chk")
#pragma binding(libc::__stpcpy_chk,  "___stpcpy_chk")
#pragma binding(libc::__stpncpy_chk, "___stpncpy_chk")
#pragma binding(libc::__strcat_chk,  "___strcat_chk")
#pragma binding(libc::__strcpy_chk,  "___strcpy_chk")
#pragma binding(libc::__strlcat_chk, "___strlcat_chk")
#pragma binding(libc::__strlcpy_chk, "___strlcpy_chk")
#pragma binding(libc::__strncat_chk, "___strncat_chk")
#pragma binding(libc::__strncpy_chk, "___strncpy_chk")
void *__memccpy_chk(void *, const void *, int, size_t, size_t);
void *__memcpy_chk(void *, const void *, size_t, size_t);
void *__memmove_chk(void *, const void *, size_t, size_t);
void *__memset_chk(void *, int, size_t, size_t);
char *__stpcpy_chk(char *, const char *, size_t);
char *__stpncpy_chk(char *, const char *, size_t, size_t);
char *__strcat_chk(char *, const char *, size_t);
char *__strcpy_chk(char *, const char *, size_t);
size_t __strlcat_chk(char *, const char *, size_t, size_t);
size_t __strlcpy_chk(char *, const char *, size_t, size_t);
char *__strncat_chk(char *, const char *, size_t, size_t);
char *__strncpy_chk(char *, const char *, size_t, size_t);
#endif

#ifdef __linux__
#pragma dylib(libc, "libc.so.6")
// glibc's checking entry points, which an object built against glibc's headers
// with _FORTIFY_SOURCE calls in place of the functions.
#pragma binding(libc::__chk_fail,            "__chk_fail")
#pragma binding(libc::__memcpy_chk,          "__memcpy_chk")
#pragma binding(libc::__memmove_chk,         "__memmove_chk")
#pragma binding(libc::__mempcpy_chk,         "__mempcpy_chk")
#pragma binding(libc::__memset_chk,          "__memset_chk")
#pragma binding(libc::__memset_explicit_chk, "__memset_explicit_chk")
#pragma binding(libc::__explicit_bzero_chk,  "__explicit_bzero_chk")
#pragma binding(libc::__stpcpy_chk,          "__stpcpy_chk")
#pragma binding(libc::__stpncpy_chk,         "__stpncpy_chk")
#pragma binding(libc::__strcat_chk,          "__strcat_chk")
#pragma binding(libc::__strcpy_chk,          "__strcpy_chk")
#pragma binding(libc::__strncat_chk,         "__strncat_chk")
#pragma binding(libc::__strncpy_chk,         "__strncpy_chk")
#pragma binding(libc::__strlcat_chk,         "__strlcat_chk")
#pragma binding(libc::__strlcpy_chk,         "__strlcpy_chk")
_Noreturn void __chk_fail(void);
void *__memcpy_chk(void *, const void *, size_t, size_t);
void *__memmove_chk(void *, const void *, size_t, size_t);
void *__mempcpy_chk(void *, const void *, size_t, size_t);
void *__memset_chk(void *, int, size_t, size_t);
void *__memset_explicit_chk(void *, int, size_t, size_t);
void __explicit_bzero_chk(void *, size_t, size_t);
char *__stpcpy_chk(char *, const char *, size_t);
char *__stpncpy_chk(char *, const char *, size_t, size_t);
char *__strcat_chk(char *, const char *, size_t);
char *__strcpy_chk(char *, const char *, size_t);
char *__strncat_chk(char *, const char *, size_t, size_t);
char *__strncpy_chk(char *, const char *, size_t, size_t);
size_t __strlcat_chk(char *, const char *, size_t, size_t);
size_t __strlcpy_chk(char *, const char *, size_t, size_t);
#pragma binding(libc::memset,   "memset")
#pragma binding(libc::memcmp,   "memcmp")
#pragma binding(libc::memcpy,   "memcpy")
#pragma binding(libc::memmove,  "memmove")
#pragma binding(libc::memchr,   "memchr")
#pragma binding(libc::strlen,   "strlen")
#pragma binding(libc::strcpy,   "strcpy")
#pragma binding(libc::strncpy,  "strncpy")
#pragma binding(libc::strcmp,   "strcmp")
#pragma binding(libc::strncmp,  "strncmp")
#pragma binding(libc::strcoll,  "strcoll")
#pragma binding(libc::strxfrm,  "strxfrm")
#pragma binding(libc::strchr,   "strchr")
#pragma binding(libc::strrchr,  "strrchr")
#pragma binding(libc::strstr,   "strstr")
#pragma binding(libc::strcat,   "strcat")
#pragma binding(libc::strncat,  "strncat")
#pragma binding(libc::strerror, "strerror")
#pragma binding(libc::strsignal, "strsignal")
#pragma binding(libc::strdup,   "strdup")
#pragma binding(libc::strndup,  "strndup")
#pragma binding(libc::strspn,   "strspn")
#pragma binding(libc::strcspn,  "strcspn")
#pragma binding(libc::strpbrk,  "strpbrk")
#pragma binding(libc::strtok,   "strtok")
#pragma binding(libc::strtok_r, "strtok_r")
// GNU extension: returns a pointer to the first occurrence of `c`,
// or the terminating NUL if `c` is not found. No macOS / msvcrt export.
#pragma binding(libc::strchrnul, "strchrnul")
// GNU extension: like memchr but scans backward from the end of the
// `n`-byte region. No macOS / msvcrt export.
#pragma binding(libc::memrchr, "memrchr")
// BSD/glibc: zero a buffer; the write is not elided by the optimizer.
#pragma binding(libc::explicit_bzero, "explicit_bzero")
// GNU extension: `strstr` ignoring case under the current locale.
#pragma binding(libc::strcasestr, "strcasestr")
// GNU extension: `strstr` over two counted regions. libSystem exports
// it too; msvcrt has no equivalent.
#pragma binding(libc::memmem, "memmem")
// Two incompatible `strerror_r` return types share the name. The C
// library exports the XSI form (POSIX.1-2001, `int`) as
// `__xpg_strerror_r` and the GNU form (`char *`) as `strerror_r`; the
// declaration below selects between them the same way, so the call
// reaches the entry point matching the prototype in scope.
#ifdef _GNU_SOURCE
#pragma binding(libc::strerror_r, "strerror_r")
#else
#pragma binding(libc::strerror_r, "__xpg_strerror_r")
#endif
#endif

#ifdef _WIN32
#pragma dylib(msvcrt, "msvcrt.dll")
#pragma binding(msvcrt::memset,   "memset")
#pragma binding(msvcrt::memcmp,   "memcmp")
#pragma binding(msvcrt::memcpy,   "memcpy")
#pragma binding(msvcrt::memmove,  "memmove")
#pragma binding(msvcrt::memchr,   "memchr")
#pragma binding(msvcrt::strlen,   "strlen")
#pragma binding(msvcrt::strcpy,   "strcpy")
#pragma binding(msvcrt::strncpy,  "strncpy")
#pragma binding(msvcrt::strcmp,   "strcmp")
#pragma binding(msvcrt::strncmp,  "strncmp")
#pragma binding(msvcrt::strcoll,  "strcoll")
#pragma binding(msvcrt::strxfrm,  "strxfrm")
#pragma binding(msvcrt::strchr,   "strchr")
#pragma binding(msvcrt::strrchr,  "strrchr")
#pragma binding(msvcrt::strstr,   "strstr")
#pragma binding(msvcrt::strcat,   "strcat")
#pragma binding(msvcrt::strncat,  "strncat")
#pragma binding(msvcrt::strerror, "strerror")
// MSVC marks `strdup` as deprecated and exports the underscored form;
// it's the universally available spelling on every modern msvcrt.
#pragma binding(msvcrt::strdup,   "_strdup")
// msvcrt has no `strndup`; `libc/lib/string_ext.c` supplies it.
#pragma binding(msvcrt::strspn,   "strspn")
#pragma binding(msvcrt::strcspn,  "strcspn")
#pragma binding(msvcrt::strpbrk,  "strpbrk")
#pragma binding(msvcrt::strtok,   "strtok")
// POSIX strtok_r is msvcrt's strtok_s -- identical (str, delim, context)
// signature and semantics.
#pragma binding(msvcrt::strtok_r, "strtok_s")
// Case-insensitive compares: msvcrt's POSIX-style names live
// behind a leading underscore. Expose both spellings so source
// reaching for the underscored direct form resolves the same
// way as source using the POSIX alias.
#pragma binding(msvcrt::stricmp,   "_stricmp")
#pragma binding(msvcrt::_stricmp,  "_stricmp")
#pragma binding(msvcrt::strnicmp,  "_strnicmp")
#pragma binding(msvcrt::_strnicmp, "_strnicmp")
// In-place case conversions; msvcrt exposes both as
// underscored entries.
#pragma binding(msvcrt::strlwr,    "_strlwr")
#pragma binding(msvcrt::_strlwr,   "_strlwr")
#pragma binding(msvcrt::strupr,    "_strupr")
#pragma binding(msvcrt::_strupr,   "_strupr")
#endif

void *memset(void *dst, int byte, size_t n);
int memcmp(const void *a, const void *b, size_t n);
void *memcpy(void *dst, const void *src, size_t n);
void *memmove(void *dst, const void *src, size_t n);
void *memchr(const void *s, int c, size_t n);
size_t strlen(const char *s);
char *strcpy(char *dst, const char *src);
char *strncpy(char *dst, const char *src, size_t n);
int strcmp(const char *a, const char *b);
int strncmp(const char *a, const char *b, size_t n);
// C99 7.21.4.3: locale-aware string compare. Returns a value
// whose sign matches the LC_COLLATE ordering of `a` vs `b`.
int strcoll(const char *a, const char *b);
// C99 7.21.4.5: transform `src` into a buffer suitable for
// `memcmp`-style comparison under the current LC_COLLATE.
size_t strxfrm(char *dst, const char *src, size_t n);
char *strchr(const char *s, int c);
char *strrchr(const char *s, int c);
char *strstr(const char *haystack, const char *needle);
char *strcat(char *dst, const char *src);
char *strncat(char *dst, const char *src, size_t n);
char *strerror(int errnum);
#if !defined(_WIN32) || _CRT_INTERNAL_NONSTDC_NAMES
char *strdup(const char *s);
#endif
// POSIX.1-2008 7.24.1.4 `strndup` -- C2x but not in C99
// `<string.h>`. Bound on macOS / Linux; on Windows
// `libc/lib/string_ext.c` defines it and joins the link on demand.
char *strndup(const char *s, size_t n);
#ifndef _WIN32
// POSIX descriptive name for a signal number. macOS / Linux only.
char *strsignal(int sig);
#endif
size_t strspn(const char *s, const char *accept);
size_t strcspn(const char *s, const char *reject);
char *strpbrk(const char *s, const char *accept);
char *strtok(char *s, const char *delim);
// POSIX.1-2001 reentrant strtok; `saveptr` holds the scan state.
char *strtok_r(char *s, const char *delim, char **saveptr);
#ifndef _WIN32
// POSIX.1-2001 `strerror_r`, in the two return types that share the
// name: the GNU form returns the message (which need not be `buf`),
// the XSI form returns 0 or an errno value. Both are bound above.
#if defined(__linux__) && defined(_GNU_SOURCE)
char *strerror_r(int errnum, char *buf, size_t buflen);
#else
int strerror_r(int errnum, char *buf, size_t buflen);
#endif
// BSD/GNU case-insensitive `strstr`. msvcrt has no equivalent.
char *strcasestr(const char *haystack, const char *needle);
#endif
// GNU/BSD extensions. Bound to the C library on Linux; elsewhere
// `libc/lib/string_ext.c` defines them and joins the link on demand,
// so the declarations are portable.
char *strchrnul(const char *s, int c);
void *memrchr(const void *s, int c, size_t n);
void explicit_bzero(void *s, size_t n);
// GNU `memmem` -- the first occurrence of the `needlelen`-byte needle
// in the `haystacklen`-byte haystack, or null. Both operands are
// counted rather than NUL-terminated, which is what separates it from
// `strstr`. Bound on macOS / Linux; on Windows `libc/lib/string_ext.c`
// defines it and joins the link on demand. No standard covers it and
// the two platform libraries disagree on one case: for an empty needle
// the Linux C library returns the haystack and libSystem returns null.
void *memmem(const void *haystack, size_t haystacklen,
             const void *needle, size_t needlelen);
// C11 K.3.7.4.1, visible on the Annex-K opt-in like the platform
// header; libSystem exports it, glibc does not.
#if defined(__APPLE__) && defined(__STDC_WANT_LIB_EXT1__) && __STDC_WANT_LIB_EXT1__ >= 1
#pragma binding(libc::memset_s, "_memset_s")
typedef int errno_t;
typedef size_t rsize_t;
errno_t memset_s(void *s, rsize_t smax, int c, rsize_t n);
#endif
#ifdef _WIN32
// Case-insensitive compares -- msvcrt-only, no POSIX equivalent
// in the c5 surface. Names match the underscored entries
// programs reach for directly; the POSIX aliases (stricmp /
// strnicmp / strlwr / strupr) bind to the same symbols.
#include <corecrt.h>
// The UCRT's <string.h> and <wchar.h> include <errno.h> (corecrt_memcpy_s.h).
#include <errno.h>
#pragma binding(msvcrt::memcpy_s,  "memcpy_s")
#pragma binding(msvcrt::memmove_s, "memmove_s")
#pragma binding(msvcrt::_strupr_l, "_strupr_l")
#pragma binding(msvcrt::_strlwr_l, "_strlwr_l")
errno_t memcpy_s(void *dst, size_t dstsz, const void *src, size_t count);
errno_t memmove_s(void *dst, size_t dstsz, const void *src, size_t count);
char *_strupr_l(char *s, _locale_t locale);
char *_strlwr_l(char *s, _locale_t locale);
int _stricmp(const char *a, const char *b);
int _strnicmp(const char *a, const char *b, size_t n);
char *_strlwr(char *s);
char *_strupr(char *s);
#if _CRT_INTERNAL_NONSTDC_NAMES
int stricmp(const char *a, const char *b);
int strnicmp(const char *a, const char *b, size_t n);
char *strlwr(char *s);
char *strupr(char *s);
#endif
// The bounds-checked forms <tchar.h>'s _s mappings reach, with mingw-w64's
// prototypes (sec_api/*_s.h); msvcrt.dll exports each on both targets.
#pragma binding(msvcrt::strcpy_s, "strcpy_s")
errno_t strcpy_s(char *_Dst, rsize_t _SizeInBytes, const char *_Src);
#pragma binding(msvcrt::strcat_s, "strcat_s")
errno_t strcat_s(char *_Dst, rsize_t _SizeInBytes, const char *_Src);
#pragma binding(msvcrt::strncpy_s, "strncpy_s")
errno_t strncpy_s(char *_Dst, size_t _DstSizeInChars, const char *_Src, size_t _MaxCount);
#pragma binding(msvcrt::strncat_s, "strncat_s")
errno_t strncat_s(char *_Dst, size_t _DstSizeInChars, const char *_Src, size_t _MaxCount);
#pragma binding(msvcrt::strtok_s, "strtok_s")
char *strtok_s(char *_Str, const char *_Delim, char **_Context);
#pragma binding(msvcrt::_strerror_s, "_strerror_s")
errno_t _strerror_s(char *_Buf, size_t _SizeInBytes, const char *_ErrMsg);
#pragma binding(msvcrt::_strlwr_s, "_strlwr_s")
errno_t _strlwr_s(char *_Str, size_t _Size);
#pragma binding(msvcrt::_strlwr_s_l, "_strlwr_s_l")
errno_t _strlwr_s_l(char *_Str, size_t _Size, _locale_t _Locale);
#pragma binding(msvcrt::_strupr_s, "_strupr_s")
errno_t _strupr_s(char *_Str, size_t _Size);
#pragma binding(msvcrt::_strupr_s_l, "_strupr_s_l")
errno_t _strupr_s_l(char *_Str, size_t _Size, _locale_t _Locale);
#pragma binding(msvcrt::_strnset_s, "_strnset_s")
errno_t _strnset_s(char *_Str, size_t _Size, int _Val, size_t _MaxCount);
#pragma binding(msvcrt::_strset_s, "_strset_s")
errno_t _strset_s(char *_Dst, size_t _DstSize, int _Value);
#include <__badc_wstring.h>
#endif

// POSIX `strnlen` and BSD `strsep`, `strlcpy` and `strlcat`. Each is bound
// where the C library exports it. `string_ext.c` supplies the rest: all
// four but `strnlen` on Windows, and `strlcpy` and `strlcat` on Linux,
// whose C library has them only from glibc 2.38, above the version floor.
#ifdef __APPLE__
#pragma dylib(libc, "/usr/lib/libSystem.B.dylib")
#pragma binding(libc::strnlen, "_strnlen")
#pragma binding(libc::strsep,  "_strsep")
#pragma binding(libc::strlcpy, "_strlcpy")
#pragma binding(libc::strlcat, "_strlcat")
#endif
#ifdef __linux__
#pragma dylib(libc, "libc.so.6")
#pragma binding(libc::strnlen, "strnlen")
#pragma binding(libc::strsep,  "strsep")
#endif
#ifdef _WIN32
#pragma dylib(msvcrt, "msvcrt.dll")
#pragma binding(msvcrt::strnlen, "strnlen")
#endif
size_t strnlen(const char *s, size_t maxlen);
char *strsep(char **stringp, const char *delim);
size_t strlcpy(char *restrict dst, const char *restrict src, size_t size);
size_t strlcat(char *restrict dst, const char *restrict src, size_t size);
// glibc's `memcpy` returning the end of the copy, declared under
// `_GNU_SOURCE`. libSystem and msvcrt have none.
#if defined(__linux__) && defined(_GNU_SOURCE)
#pragma dylib(libc, "libc.so.6")
#pragma binding(libc::mempcpy, "mempcpy")
void *mempcpy(void *restrict dst, const void *restrict src, size_t n);
#endif

#if defined(__APPLE__) || defined(__linux__)
#ifdef __APPLE__
#pragma dylib(libc, "/usr/lib/libSystem.B.dylib")
#pragma binding(libc::memccpy, "_memccpy")
#endif
#ifdef __linux__
#pragma dylib(libc, "libc.so.6")
#pragma binding(libc::memccpy, "memccpy")
#endif
void *memccpy(void *restrict s1, const void *restrict s2, int c, size_t n);
#endif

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
#pragma binding(libc::strcoll_l, "_strcoll_l")
#pragma binding(libc::strxfrm_l, "_strxfrm_l")
#endif
#ifdef __linux__
#pragma dylib(libc, "libc.so.6")
#pragma binding(libc::strcoll_l, "strcoll_l")
#pragma binding(libc::strxfrm_l, "strxfrm_l")
#pragma binding(libc::strerror_l, "strerror_l")
#endif
int strcoll_l(const char *s1, const char *s2, locale_t locale);
size_t strxfrm_l(char *restrict s1, const char *restrict s2, size_t n, locale_t locale);
#ifdef __linux__
// libSystem has no strerror_l.
char *strerror_l(int errnum, locale_t locale);
#endif
#endif
