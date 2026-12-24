#include <stdarg.h>
#include <stdio.h>

/* Each reads `fill` ints and `fill` doubles, all 1, then the pointer it uses. */
#define SKIP(ap, fill, bad)                                     \
    for (int i = 0; i < (fill); i++) (bad) |= va_arg(ap, int) != 1; \
    for (int i = 0; i < (fill); i++) (bad) |= va_arg(ap, double) != 1.0

void vstr(int fill, ...) {
    va_list ap;
    int bad = 0;
    va_start(ap, fill);
    SKIP(ap, fill, bad);
    const char *s = va_arg(ap, const char *);
    va_end(ap);
    printf("%s%s\n", bad ? "fillers wrong " : "", s);
}

void vints(int fill, ...) {
    va_list ap;
    int bad = 0;
    va_start(ap, fill);
    SKIP(ap, fill, bad);
    const int *p = va_arg(ap, const int *);
    va_end(ap);
    printf("%s%d %d %d\n", bad ? "fillers wrong " : "", p[0], p[1], p[2]);
}

void vpoke(int fill, ...) {
    va_list ap;
    int bad = 0;
    va_start(ap, fill);
    SKIP(ap, fill, bad);
    char *p = va_arg(ap, char *);
    va_end(ap);
    p[0] = bad ? '?' : 'W';
}
