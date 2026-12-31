// A loop that counts down compares the count before or after its step, with
// 0 or for its sign, in 32 and 64 bits. The step wraps at the least number.
#include <limits.h>

#define FORMS(name, type, utype)                                            \
    static type step_##name(type n) { return (type)((utype)n - 1); }        \
    __attribute__((noinline)) unsigned name##_before(type n, unsigned *p)   \
    {                                                                       \
        unsigned c = 0;                                                     \
        for (type x; x = n, n = step_##name(n), x > 0;) c = c * 3 + *p++;   \
        return c + (unsigned)n;                                             \
    }                                                                       \
    __attribute__((noinline)) unsigned name##_until(type n, unsigned *p)    \
    {                                                                       \
        unsigned c = 0;                                                     \
        type x;                                                             \
        do { c = c * 3 + *p++; x = n; n = step_##name(n); } while (x >= 1); \
        return c + (unsigned)n;                                             \
    }                                                                       \
    __attribute__((noinline)) unsigned name##_sign(type n, unsigned *p)     \
    {                                                                       \
        unsigned c = 0;                                                     \
        while ((n = step_##name(n)) >= 0) c = c * 3 + *p++;                 \
        return c + (unsigned)n;                                             \
    }                                                                       \
    __attribute__((noinline)) unsigned name##_kept(type n, unsigned *p)     \
    {                                                                       \
        unsigned c = 0;                                                     \
        type x;                                                             \
        while (x = n, n = step_##name(n), x > 0) c = c * 3 + *p++ + x;      \
        return c + (unsigned)x;                                             \
    }                                                                       \
    __attribute__((noinline)) int name##_once(type n)                       \
    {                                                                       \
        type x = n;                                                         \
        n = step_##name(n);                                                 \
        if (x <= 0) return n < 0 ? 1 : 2;                                   \
        return n < 0 ? 3 : 4;                                               \
    }                                                                       \
    static int name##_is_right(type n, unsigned *p)                         \
    {                                                                       \
        unsigned trips = n > 0 ? (unsigned)n : 0, c = 0, kept = 0;          \
        for (unsigned i = 0; i < trips; i++) {                              \
            c = c * 3 + p[i];                                               \
            kept = kept * 3 + p[i] + (trips - i);                           \
        }                                                                   \
        type end = n > 0 ? -1 : step_##name(n);                             \
        if (name##_before(n, p) != c + (unsigned)end) return 0;             \
        if (name##_kept(n, p) != kept + (n > 0 ? 0 : (unsigned)n)) return 0; \
        if (name##_until(n, p) != c * 3 + p[trips] + (unsigned)end) return 0; \
        return name##_once(n) == (n > 0 ? 4 : step_##name(n) < 0 ? 1 : 2);  \
    }

FORMS(narrow, int, unsigned)
FORMS(wide, long long, unsigned long long)

int main(void)
{
    static unsigned p[80];
    for (int i = 0; i < 80; i++) p[i] = i * 40503u + 7;
    for (int n = -3; n < 70; n++) {
        if (!narrow_is_right(n, p) || !wide_is_right(n, p)) return 1;
        if (n > INT_MIN && n < 70) {
            unsigned c = 0;
            for (int i = 0; i < n; i++) c = c * 3 + p[i];
            unsigned end = n > 0 ? -1u : (unsigned)n - 1;
            if (narrow_sign(n, p) != c + end || wide_sign(n, p) != c + end) return 2;
        }
    }
    if (!narrow_is_right(INT_MIN, p) || !narrow_is_right(INT_MIN + 1, p)) return 3;
    if (!wide_is_right(LLONG_MIN, p) || !wide_is_right(LLONG_MIN + 1, p)) return 4;
    // The low word of a count is not its sign.
    if (!wide_is_right(-0x7fffffffLL, p) || !wide_is_right(-0x80000000LL, p)) return 5;
    return 0;
}
