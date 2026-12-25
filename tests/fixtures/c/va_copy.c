// C99 7.15.1.2 -- va_copy initializes an independent list at the
// source's current position, whether va_list is a pointer, a record,
// or a one-element array. Read all four arguments through the copy.

#include <stdarg.h>

static int sum_via_copy(int count, ...) {
    va_list a;
    va_list b;
    va_start(a, count);
    va_copy(b, a);
    int s = 0;
    int i = 0;
    while (i < count) {
        s = s + va_arg(b, int);
        i = i + 1;
    }
    va_end(b);
    va_end(a);
    return s;
}

int main(void) {
    if (sum_via_copy(4, 10, 20, 30, 40) != 100) return 11;
    return 0;
}
