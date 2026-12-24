/* _recalloc, _aligned_recalloc and _aligned_offset_recalloc keep a block's
   bytes and zero those past the size _msize or _aligned_msize reports, as
   the UCRT defines them; msvcrt.dll exports none of them. That size is the
   one a block was last given, except that a shrunk aligned block may keep
   its size, as msvcrt.dll's and the UCRT's do on Windows arm64. A count
   whose product with the size overflows fails with ENOMEM. The exit code is
   the line of the first mismatch. Elsewhere the program exits 0. */

#ifdef _WIN32
#include <errno.h>
#include <malloc.h>
#include <stdint.h>
#include <string.h>

#define CHECK(c)             \
    do {                     \
        if (!(c))            \
            return __LINE__; \
    } while (0)

static int all(const unsigned char *p, size_t from, size_t to, unsigned char v)
{
    for (size_t i = from; i < to; i++)
        if (p[i] != v)
            return 0;
    return 1;
}

int main(void)
{
    unsigned char *p = _recalloc(NULL, 10, 3);
    CHECK(p && all(p, 0, 30, 0));
    memset(p, 0xab, 30);
    p = _recalloc(p, 50, 3);
    CHECK(p && all(p, 0, 30, 0xab) && all(p, 30, 150, 0));
    free(p);

    unsigned char *a = _aligned_recalloc(NULL, 7, 9, 64);
    CHECK(a && (uintptr_t)a % 64 == 0 && all(a, 0, 63, 0));
    CHECK(_aligned_msize(a, 64, 0) == 63);
    memset(a, 0xcd, 63);
    a = _aligned_recalloc(a, 100, 9, 64);
    CHECK(a && (uintptr_t)a % 64 == 0 && all(a, 0, 63, 0xcd) && all(a, 63, 900, 0));
    CHECK(_aligned_msize(a, 64, 0) == 900);
    a = _aligned_realloc(a, 20, 64);
    size_t kept = a ? _aligned_msize(a, 64, 0) : 0;
    CHECK(a && kept >= 20);
    a = _aligned_recalloc(a, 1, kept + 100, 64);
    CHECK(a && all(a, 0, 20, 0xcd) && all(a, kept, kept + 100, 0));
    _aligned_free(a);

    unsigned char *o = _aligned_offset_recalloc(NULL, 3, 11, 32, 5);
    CHECK(o && (uintptr_t)(o + 5) % 32 == 0 && all(o, 0, 33, 0));
    CHECK(_aligned_msize(o, 32, 5) == 33);
    memset(o, 0xef, 33);
    o = _aligned_offset_recalloc(o, 30, 11, 32, 5);
    CHECK(o && (uintptr_t)(o + 5) % 32 == 0 && all(o, 0, 33, 0xef) && all(o, 33, 330, 0));
    _aligned_free(o);

    errno = 0;
    CHECK(_recalloc(NULL, SIZE_MAX / 2, 4) == NULL && errno == ENOMEM);
    errno = 0;
    CHECK(_aligned_recalloc(NULL, SIZE_MAX / 2, 4, 16) == NULL && errno == ENOMEM);
    return 0;
}
#else
int main(void) { return 0; }
#endif
