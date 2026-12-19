// The string checking functions GCC's __builtin___*_chk builtins call,
// which the Windows C runtimes lack. Each fails as glibc's __chk_fail does
// when the call would write past the object size it is passed. The link
// offers the file as an archive member, and elsewhere it is empty.

#if defined(_WIN32)

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static _Noreturn void fortify_fail(void) {
    fputs("*** buffer overflow detected ***: terminated\n", stderr);
    abort();
}

static void check(size_t size, size_t n) {
    if (size < n)
        fortify_fail();
}

char *__stpcpy_chk(char *dst, const char *src, size_t size) {
    size_t n = strlen(src);
    check(size, n + 1);
    memcpy(dst, src, n + 1);
    return dst + n;
}

char *__strcpy_chk(char *dst, const char *src, size_t size) {
    __stpcpy_chk(dst, src, size);
    return dst;
}

char *__stpncpy_chk(char *dst, const char *src, size_t n, size_t size) {
    check(size, n);
    size_t len = strnlen(src, n);
    memcpy(dst, src, len);
    memset(dst + len, 0, n - len);
    return dst + len;
}

char *__strncpy_chk(char *dst, const char *src, size_t n, size_t size) {
    __stpncpy_chk(dst, src, n, size);
    return dst;
}

char *__strcat_chk(char *dst, const char *src, size_t size) {
    size_t at = strlen(dst);
    __stpcpy_chk(dst + at, src, size > at ? size - at : 0);
    return dst;
}

char *__strncat_chk(char *dst, const char *src, size_t n, size_t size) {
    size_t at = strlen(dst), len = strnlen(src, n);
    check(size, at + len + 1);
    memcpy(dst + at, src, len);
    dst[at + len] = '\0';
    return dst;
}

size_t __strlcpy_chk(char *dst, const char *src, size_t n, size_t size) {
    check(size, n);
    size_t len = strlen(src);
    if (n) {
        size_t k = len < n ? len : n - 1;
        memcpy(dst, src, k);
        dst[k] = '\0';
    }
    return len;
}

size_t __strlcat_chk(char *dst, const char *src, size_t n, size_t size) {
    check(size, n);
    size_t at = strnlen(dst, n);
    if (at == n)
        return n + strlen(src);
    return at + __strlcpy_chk(dst + at, src, n - at, n - at);
}

#endif
