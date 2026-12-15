// The memory checking functions GCC's __builtin___*_chk builtins call,
// where the platform library lacks them: glibc has no __memccpy_chk,
// libSystem no __mempcpy_chk, and the Windows C runtimes none. Each fails
// as glibc's __chk_fail does when the call would write past the object
// size it is passed. The link offers the file as an archive member, and
// elsewhere it is empty.

#if defined(__linux__) || defined(__APPLE__) || defined(_WIN32)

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

#if defined(__linux__) || defined(_WIN32)
void *__memccpy_chk(void *dst, const void *src, int c, size_t n, size_t size) {
    check(size, n);
    unsigned char *d = dst;
    const unsigned char *s = src;
    for (size_t i = 0; i < n; i++) {
        d[i] = s[i];
        if (s[i] == (unsigned char)c)
            return d + i + 1;
    }
    return NULL;
}
#endif

#if defined(__APPLE__) || defined(_WIN32)
void *__mempcpy_chk(void *dst, const void *src, size_t n, size_t size) {
    check(size, n);
    return (char *)memcpy(dst, src, n) + n;
}
#endif

#ifdef _WIN32
void *__memcpy_chk(void *dst, const void *src, size_t n, size_t size) {
    check(size, n);
    return memcpy(dst, src, n);
}

void *__memmove_chk(void *dst, const void *src, size_t n, size_t size) {
    check(size, n);
    return memmove(dst, src, n);
}

void *__memset_chk(void *dst, int c, size_t n, size_t size) {
    check(size, n);
    return memset(dst, c, n);
}
#endif

#endif
