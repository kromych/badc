// The printf family of <wchar.h> on Windows (C99 7.24.2), which formats
// through ucrtbase.dll's __stdio_common_vswprintf as libc/lib/printf_ext.c
// does through __stdio_common_vsprintf. Elsewhere the file is empty; the
// link offers it like an archive member.

#ifdef _WIN32

#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <wchar.h>

const void *__c5_finite_sharp(const void *format, int wide, va_list ap);
void *__c5_printf_locale(void);

// _CRT_INTERNAL_PRINTF_STANDARD_SNPRINTF_BEHAVIOR | _STANDARD_ROUNDING.
#define STANDARD ((1ULL << 1) | (1ULL << 5))

typedef int (*wide_formatter)(unsigned long long, wchar_t *, size_t, const wchar_t *, _locale_t,
                              va_list);

// C99 7.24.2.7: negative when n or more wide characters were asked for.
int __c5_vswprintf(wchar_t *restrict s, size_t n, const wchar_t *restrict format, va_list ap) {
    const wchar_t *f = __c5_finite_sharp(format, 1, ap);
    int r = f ? __stdio_common_vswprintf(STANDARD, s, n, f, __c5_printf_locale(), ap) : -1;
    if (f != format)
        free((void *)f);
    return r >= 0 && (size_t)r >= n ? -1 : r;
}

int __c5_wide_to_stream(wide_formatter fmt, unsigned long long options, FILE *stream,
                        const wchar_t *format, _locale_t loc, va_list ap) {
    wchar_t local[256], *buf = local;
    va_list again;
    va_copy(again, ap);
    int n = fmt(options, local, 256, format, loc, ap);
    if (n >= 256 && (buf = malloc(((size_t)n + 1) * sizeof *buf)))
        n = fmt(options, buf, (size_t)n + 1, format, loc, again);
    va_end(again);
    if (!buf)
        return -1;
    // fputws stops at a null character, which fputwc writes.
    _lock_file(stream);
    for (int i = 0; i < n;) {
        size_t len = wcslen(buf + i);
        if ((len && fputws(buf + i, stream) < 0) ||
            ((i += (int)len) < n && fputwc(buf[i++], stream) == WEOF)) {
            n = -1;
            break;
        }
    }
    _unlock_file(stream);
    if (buf != local)
        free(buf);
    return n;
}

int __c5_vfwprintf(FILE *restrict stream, const wchar_t *restrict format, va_list ap) {
    const wchar_t *f = __c5_finite_sharp(format, 1, ap);
    int n = f ? __c5_wide_to_stream(__stdio_common_vswprintf, STANDARD, stream, f,
                                    __c5_printf_locale(), ap)
              : -1;
    if (f != format)
        free((void *)f);
    return n;
}

int __c5_vwprintf(const wchar_t *restrict format, va_list ap) {
    return vfwprintf(stdout, format, ap);
}

int __c5_wprintf(const wchar_t *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int r = vfwprintf(stdout, fmt, ap);
    va_end(ap);
    return r;
}

int __c5_fwprintf(FILE *restrict stream, const wchar_t *restrict format, ...) {
    va_list ap;
    va_start(ap, format);
    int r = vfwprintf(stream, format, ap);
    va_end(ap);
    return r;
}

int __c5_swprintf(wchar_t *restrict s, size_t n, const wchar_t *restrict format, ...) {
    va_list ap;
    va_start(ap, format);
    int r = vswprintf(s, n, format, ap);
    va_end(ap);
    return r;
}

// The plain names, which answer a program that declares one itself when no
// library on the line exports it (__badc_crt.h).
__typeof__(__c5_fwprintf) __c5_weak_fwprintf __asm__("fwprintf")
    __attribute__((weak, alias("__c5_fwprintf")));
__typeof__(__c5_swprintf) __c5_weak_swprintf __asm__("swprintf")
    __attribute__((weak, alias("__c5_swprintf")));
__typeof__(__c5_vfwprintf) __c5_weak_vfwprintf __asm__("vfwprintf")
    __attribute__((weak, alias("__c5_vfwprintf")));
__typeof__(__c5_vswprintf) __c5_weak_vswprintf __asm__("vswprintf")
    __attribute__((weak, alias("__c5_vswprintf")));
__typeof__(__c5_vwprintf) __c5_weak_vwprintf __asm__("vwprintf")
    __attribute__((weak, alias("__c5_vwprintf")));
__typeof__(__c5_wprintf) __c5_weak_wprintf __asm__("wprintf")
    __attribute__((weak, alias("__c5_wprintf")));

#endif
