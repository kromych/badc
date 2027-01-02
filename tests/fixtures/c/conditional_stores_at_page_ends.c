// An element whose condition is false is not stored: it may be in a page that
// is not writable, next to elements that are stored. Nothing is read behind
// the arrays, which end at a page without access.

#include <stdio.h>
#include <sys/mman.h>
#include <unistd.h>

#define NOINLINE __attribute__((noinline))
#define BEHIND 20

static long page;

// Two pages that may be written, with a third that may not be accessed.
static char *pages(void) {
    char *p = mmap(0, 3 * page, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (p == MAP_FAILED || mprotect(p + 2 * page, page, PROT_NONE)) return 0;
    return p;
}

// The array `x` has `ahead` elements in the first page and ends with the
// second, which is not writable: no element there has the condition.
#define TYPE(name, T)                                                          \
    NOINLINE void raise_##name(long n, T *x, const T *y) {                     \
        for (long i = 0; i < n; i++)                                           \
            if (y[i] > x[i]) x[i] = y[i];                                      \
    }                                                                          \
    static int check_##name(void) {                                            \
        char *at_x = pages(), *at_y = pages();                                 \
        if (!at_x || !at_y) return 1;                                          \
        long in_page = page / (long)sizeof(T);                                 \
        for (long ahead = 0; ahead <= BEHIND; ahead++) {                       \
            long n = ahead + in_page;                                          \
            T *x = (T *)(at_x + 2 * page) - n, *y = (T *)(at_y + 2 * page) - n; \
            if (mprotect(at_x + page, page, PROT_READ | PROT_WRITE)) return 2; \
            for (long i = 0; i < n; i++) {                                     \
                x[i] = (T)(i % 50);                                            \
                y[i] = (T)(i < ahead && i % 3 ? 90 : 0);                       \
            }                                                                  \
            if (mprotect(at_x + page, page, PROT_READ)) return 3;              \
            raise_##name(n, x, y);                                             \
            for (long i = 0; i < n; i++)                                       \
                if (x[i] != (T)(i < ahead && i % 3 ? 90 : i % 50)) return 4;   \
        }                                                                      \
        return 0;                                                              \
    }

TYPE(f64, double)
TYPE(f32, float)
TYPE(i64, long long)
TYPE(u32, unsigned)
TYPE(i16, short)

int main(void) {
    page = sysconf(_SC_PAGESIZE);
    if (check_f64()) return 1;
    if (check_f32()) return 2;
    if (check_i64()) return 3;
    if (check_u32()) return 4;
    if (check_i16()) return 5;
    return 0;
}
