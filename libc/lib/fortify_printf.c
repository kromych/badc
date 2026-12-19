// The formatted output checking functions GCC's __builtin___*_chk builtins
// call, where the platform library lacks them: libSystem has no
// __printf_chk, __fprintf_chk, __vprintf_chk or __vfprintf_chk, and the
// Windows C runtimes none. The buffer forms fail as glibc's __chk_fail does
// when the output would pass the object size they are passed; the flag,
// glibc's request for its further format checks, is not acted on. The link
// offers the file as an archive member, and elsewhere it is empty.

#if defined(__APPLE__) || defined(_WIN32)

#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>

int __vfprintf_chk(FILE *f, int flag, const char *format, va_list ap) {
    (void)flag;
    return vfprintf(f, format, ap);
}

int __vprintf_chk(int flag, const char *format, va_list ap) {
    return __vfprintf_chk(stdout, flag, format, ap);
}

int __fprintf_chk(FILE *f, int flag, const char *format, ...) {
    va_list ap;
    va_start(ap, format);
    int r = __vfprintf_chk(f, flag, format, ap);
    va_end(ap);
    return r;
}

int __printf_chk(int flag, const char *format, ...) {
    va_list ap;
    va_start(ap, format);
    int r = __vfprintf_chk(stdout, flag, format, ap);
    va_end(ap);
    return r;
}

#ifdef _WIN32
static _Noreturn void fortify_fail(void) {
    fputs("*** buffer overflow detected ***: terminated\n", stderr);
    abort();
}

static void check(size_t size, size_t n) {
    if (size < n)
        fortify_fail();
}

int __vsnprintf_chk(char *s, size_t n, int flag, size_t size, const char *format, va_list ap) {
    (void)flag;
    check(size, n);
    return vsnprintf(s, n, format, ap);
}

int __snprintf_chk(char *s, size_t n, int flag, size_t size, const char *format, ...) {
    va_list ap;
    va_start(ap, format);
    int r = __vsnprintf_chk(s, n, flag, size, format, ap);
    va_end(ap);
    return r;
}

int __vsprintf_chk(char *s, int flag, size_t size, const char *format, va_list ap) {
    (void)flag;
    if (size == 0)
        fortify_fail();
    int r = vsnprintf(s, size, format, ap);
    if (r >= 0 && (size_t)r >= size)
        fortify_fail();
    return r;
}

int __sprintf_chk(char *s, int flag, size_t size, const char *format, ...) {
    va_list ap;
    va_start(ap, format);
    int r = __vsprintf_chk(s, flag, size, format, ap);
    va_end(ap);
    return r;
}
#endif

#endif
