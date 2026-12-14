// The printf family of <stdio.h> on Windows (C99 7.19.6.1): msvcrt.dll's
// prints 1.#INF / -1.#IND, ignores %hh, rounds %a to six digits and a halfway
// %.0f away from zero. Each formats through ucrtbase.dll's
// __stdio_common_vsprintf under its standard options, and a stream takes the
// result in one write; libc/lib/wprintf_ext.c does the same for <wchar.h>.
// Elsewhere the file is empty; the link offers it like an archive member.

#ifdef _WIN32

#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>

const void *__c5_finite_sharp(const void *format, int wide, va_list ap);
void *__c5_printf_locale(void);

// _CRT_INTERNAL_PRINTF_STANDARD_SNPRINTF_BEHAVIOR | _STANDARD_ROUNDING.
#define STANDARD ((1ULL << 1) | (1ULL << 5))

int vsnprintf(char *restrict s, size_t n, const char *restrict format, va_list ap) {
    const char *f = __c5_finite_sharp(format, 0, ap);
    int r = f ? __stdio_common_vsprintf(STANDARD, s, n, f, __c5_printf_locale(), ap) : -1;
    if (f != format)
        free((void *)f);
    return r;
}

int vsprintf(char *restrict s, const char *restrict format, va_list ap) {
    return vsnprintf(s, (size_t)-1, format, ap);
}

typedef int (*formatter)(unsigned long long, char *, size_t, const char *, _locale_t, va_list);

// `format` formatted by `fmt` under `options`, written to `stream` at once.
int __c5_to_stream(formatter fmt, unsigned long long options, FILE *stream, const char *format,
                   _locale_t loc, va_list ap) {
    char local[512], *buf = local;
    va_list again;
    va_copy(again, ap);
    int n = fmt(options, local, sizeof local, format, loc, ap);
    if (n >= (int)sizeof local && (buf = malloc((size_t)n + 1)))
        n = fmt(options, buf, (size_t)n + 1, format, loc, again);
    va_end(again);
    if (!buf)
        return -1;
    if (n > 0 && fwrite(buf, 1, (size_t)n, stream) != (size_t)n)
        n = -1;
    if (buf != local)
        free(buf);
    return n;
}

int vfprintf(FILE *restrict stream, const char *restrict format, va_list ap) {
    const char *f = __c5_finite_sharp(format, 0, ap);
    int n = f ? __c5_to_stream(__stdio_common_vsprintf, STANDARD, stream, f,
                               __c5_printf_locale(), ap)
              : -1;
    if (f != format)
        free((void *)f);
    return n;
}

int vprintf(const char *restrict format, va_list ap) {
    return vfprintf(stdout, format, ap);
}

int printf(const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int r = vfprintf(stdout, fmt, ap);
    va_end(ap);
    return r;
}

int fprintf(FILE *stream, const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int r = vfprintf(stream, fmt, ap);
    va_end(ap);
    return r;
}

int sprintf(char *buf, const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int r = vsprintf(buf, fmt, ap);
    va_end(ap);
    return r;
}

int snprintf(char *buf, size_t size, const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int r = vsnprintf(buf, size, fmt, ap);
    va_end(ap);
    return r;
}

#endif
