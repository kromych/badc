// limits.h -- compile-time limits for integer types.
//
// `<stdint.h>` exposes fixed-width values (`INT32_MAX`,
// `INT64_MAX`, ...). This header gives the platform-named limits
// (`INT_MAX`, `LONG_MAX`, ...) which depend on the data model:
//
//   * `int` is 4 bytes on every supported target.
//   * `long` is 8 bytes on LP64 (Linux / macOS), 4 bytes on
//     LLP64 (Windows). The LONG_* values branch on
//     `__BADC_WINDOWS__` accordingly.
//   * `long long` is 8 bytes everywhere.
//
// Programs that want a target-independent 64-bit limit should
// reach for `INT64_MAX` (in stdint.h) or `LLONG_MAX`.
#pragma once

#define CHAR_BIT      8
// C17 5.2.4.2.1: the most bytes of a multibyte character in any locale the
// C library supports, its own <limits.h> value.
#if defined(__linux__)
#define MB_LEN_MAX    16
#elif defined(__APPLE__)
#define MB_LEN_MAX    6
#else
#define MB_LEN_MAX    5
#endif

#define SCHAR_MIN   (-128)
#define SCHAR_MAX     127
#define UCHAR_MAX     255
// Plain char takes the range of its signedness (C99 5.2.4.2.1). The compiler
// predefines __CHAR_UNSIGNED__ exactly when plain char is unsigned.
#ifdef __CHAR_UNSIGNED__
#define CHAR_MIN      0
#define CHAR_MAX  UCHAR_MAX
#else
#define CHAR_MIN  SCHAR_MIN
#define CHAR_MAX  SCHAR_MAX
#endif

#define SHRT_MIN   (-32768)
#define SHRT_MAX     32767
#define USHRT_MAX    65535

#define INT_MIN    (-2147483647-1)
#define INT_MAX     2147483647
#define UINT_MAX    4294967295

#if defined(__BADC_WINDOWS__) || __SIZEOF_LONG__ == 4
// LLP64 / ILP32: long is 32 bits, same range as int.
#define LONG_MIN  INT_MIN
#define LONG_MAX  INT_MAX
#define ULONG_MAX UINT_MAX
#else
// LP64: long is 64 bits.
#define LONG_MIN   (-9223372036854775807-1)
#define LONG_MAX     9223372036854775807
#define ULONG_MAX   18446744073709551615
#endif

// long long is 8 bytes on every target.
#define LLONG_MIN  (-9223372036854775807-1)
#define LLONG_MAX    9223372036854775807
#define ULLONG_MAX  18446744073709551615

#if defined(__APPLE__)
#define PATH_MAX    1024
#elif defined(_WIN32)
#define PATH_MAX    260
#else
#define PATH_MAX    4096
#endif
#define NAME_MAX    255
#define IOV_MAX     1024
#ifdef __linux__
#define HOST_NAME_MAX 64
#else
#define HOST_NAME_MAX 255
#endif
#define LOGIN_NAME_MAX 256

// Legacy BSD open-files bound; macOS <sys/syslimits.h> still defines it
// and portable code probes for it with #ifdef, so Linux stays without.
#ifdef __APPLE__
#define OPEN_MAX    10240
#endif

// `ssize_t` matches the target pointer / `size_t` width.
#if __SIZEOF_POINTER__ == 4
#define SSIZE_MAX   2147483647
#else
#define SSIZE_MAX   9223372036854775807
#endif
