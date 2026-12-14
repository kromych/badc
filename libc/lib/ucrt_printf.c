// The UCRT's stream formatters on Windows, which an object compiled against
// its headers calls: each formats through ucrtbase.dll's memory formatter of
// its kind under the caller's options and writes to the msvcrt.dll stream as
// libc/lib/printf_ext.c and wprintf_ext.c do. Elsewhere the file is empty;
// the link offers it like an archive member.

#ifdef _WIN32

#include <stdarg.h>
#include <stdio.h>
#include <wchar.h>

typedef int (*formatter)(unsigned long long, char *, size_t, const char *, _locale_t, va_list);
typedef int (*wide_formatter)(unsigned long long, wchar_t *, size_t, const wchar_t *, _locale_t,
                              va_list);
int __c5_to_stream(formatter fmt, unsigned long long options, FILE *stream, const char *format,
                   _locale_t loc, va_list ap);
int __c5_wide_to_stream(wide_formatter fmt, unsigned long long options, FILE *stream,
                        const wchar_t *format, _locale_t loc, va_list ap);

// _CRT_INTERNAL_PRINTF_STANDARD_SNPRINTF_BEHAVIOR: the length a short buffer needs.
#define SNPRINTF (1ULL << 1)

#define UCRT(name, fmt, to, unit) \
    int name(unsigned long long options, FILE *stream, const unit *format, _locale_t loc, \
             va_list ap) { \
        return to(fmt, options | SNPRINTF, stream, format, loc, ap); \
    }
UCRT(__stdio_common_vfprintf, __stdio_common_vsprintf, __c5_to_stream, char)
UCRT(__stdio_common_vfprintf_s, __stdio_common_vsprintf_s, __c5_to_stream, char)
UCRT(__stdio_common_vfprintf_p, __stdio_common_vsprintf_p, __c5_to_stream, char)
UCRT(__stdio_common_vfwprintf, __stdio_common_vswprintf, __c5_wide_to_stream, wchar_t)
UCRT(__stdio_common_vfwprintf_s, __stdio_common_vswprintf_s, __c5_wide_to_stream, wchar_t)
UCRT(__stdio_common_vfwprintf_p, __stdio_common_vswprintf_p, __c5_wide_to_stream, wchar_t)

#endif
