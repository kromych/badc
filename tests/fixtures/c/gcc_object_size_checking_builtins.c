// GCC's object-size checking builtins copy and format as their plain
// functions do when the write fits the object size passed last, and stop
// the program when it does not: glibc raises SIGABRT, libSystem SIGTRAP.
// `__builtin_dynamic_object_size` answers as `__builtin_object_size` does
// for a declared object. libSystem has no mempcpy and no printf checking
// functions, and glibc no __memccpy_chk; badc's runtime supplies them, so
// only another compiler skips those calls.

#include <signal.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define OS(p) __builtin_dynamic_object_size(p, 1)

static void caught(int sig) {
    (void)sig;
    _Exit(0);
}

static int vsp(char *buf, size_t os, const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int r = __builtin___vsprintf_chk(buf, 1, os, fmt, ap);
    va_end(ap);
    return r;
}

static int vsnp(char *buf, size_t n, size_t os, const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int r = __builtin___vsnprintf_chk(buf, n, 1, os, fmt, ap);
    va_end(ap);
    return r;
}

#if !defined(__APPLE__) || defined(__BADC_VERSION__)
static int vp(const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int r = __builtin___vprintf_chk(1, fmt, ap);
    va_end(ap);
    return r;
}

static int vfp(const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int r = __builtin___vfprintf_chk(stdout, 1, fmt, ap);
    va_end(ap);
    return r;
}
#endif

int main(void) {
    char buf[16], other[16];
    volatile size_t five = 5, seventeen = 17;
    if (OS(buf) != 16)
        return 1;
    if (__builtin___memcpy_chk(buf, "hello", five, OS(buf)) != buf || memcmp(buf, "hello", 5))
        return 2;
    if (__builtin___memmove_chk(buf + 1, buf, five, OS(buf + 1)) != buf + 1 || memcmp(buf, "hhello", 6))
        return 3;
    if (__builtin___memset_chk(buf, 'x', five, OS(buf)) != buf || memcmp(buf, "xxxxxo", 6))
        return 4;
    if (__builtin___strcpy_chk(buf, "abc", OS(buf)) != buf || strcmp(buf, "abc"))
        return 5;
    if (__builtin___strcat_chk(buf, "de", OS(buf)) != buf || strcmp(buf, "abcde"))
        return 6;
    if (__builtin___stpcpy_chk(buf, "xy", OS(buf)) != buf + 2 || strcmp(buf, "xy"))
        return 7;
    if (__builtin___strncpy_chk(buf, "pq", five, OS(buf)) != buf || memcmp(buf, "pq\0\0\0", 5))
        return 8;
    if (__builtin___stpncpy_chk(buf, "rs", five, OS(buf)) != buf + 2 || memcmp(buf, "rs\0\0\0", 5))
        return 9;
    if (__builtin___strncat_chk(buf, "tuvw", 2, OS(buf)) != buf || strcmp(buf, "rstu"))
        return 10;
    if (__builtin___sprintf_chk(buf, 1, OS(buf), "%d-%s", 42, "ok") != 5 || strcmp(buf, "42-ok"))
        return 11;
    if (__builtin___snprintf_chk(buf, 4, 1, OS(buf), "%d", 12345) != 5 || strcmp(buf, "123"))
        return 12;
    if (vsp(buf, OS(buf), "%x", 255) != 2 || strcmp(buf, "ff"))
        return 13;
    if (vsnp(buf, 3, OS(buf), "%s", "wxyz") != 4 || strcmp(buf, "wx"))
        return 14;
#if !defined(__APPLE__) || defined(__BADC_VERSION__)
    if (__builtin___printf_chk(1, "%s", "") != 0 || __builtin___fprintf_chk(stdout, 1, "%s", "") != 0)
        return 15;
    if (vp("%s", "") != 0 || vfp("%s", "") != 0)
        return 16;
    if (__builtin___mempcpy_chk(other, "12345", five, OS(other)) != other + 5)
        return 17;
#endif
#if !defined(__linux__) || defined(__BADC_VERSION__)
    if (__builtin___memccpy_chk(other, "ab:cd", ':', five, OS(other)) != other + 3)
        return 18;
#endif
    signal(SIGABRT, caught);
#ifdef SIGTRAP
    signal(SIGTRAP, caught);
#endif
    __builtin___memcpy_chk(buf, other, seventeen, OS(buf));
    return buf[0] == 0 ? 30 : 31;
}
