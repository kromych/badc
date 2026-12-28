// Variable arguments in a function with the other calling convention of
// x86-64 than the target's: `ms_abi` on System V targets, `sysv_abi` on
// Windows. Each convention has a `va_list` of its own, which says how `va_arg`
// finds an argument, whatever the convention of the function that reads it:
// Microsoft x64 passes a type that is not 1, 2, 4, or 8 bytes by reference,
// System V AMD64 in registers of its classes or in memory.

#include <stdarg.h>
#include <stdio.h>
#include <string.h>

#if defined __x86_64__ && defined _WIN32
#define OTHER __attribute__((sysv_abi))
#define SAME __attribute__((ms_abi))
#define list __builtin_sysv_va_list
#define list_start __builtin_sysv_va_start
#define list_copy __builtin_sysv_va_copy
#define list_end __builtin_sysv_va_end
_Static_assert(sizeof(list) == 24 && sizeof(va_list) == 8, "size");
#elif defined __x86_64__
#define OTHER __attribute__((ms_abi))
#define SAME __attribute__((sysv_abi))
#define list __builtin_ms_va_list
#define list_start __builtin_ms_va_start
#define list_copy __builtin_ms_va_copy
#define list_end __builtin_ms_va_end
_Static_assert(sizeof(list) == 8 && sizeof(va_list) == 24, "size");
#else
#define OTHER
#define SAME
#define list va_list
#define list_start va_start
#define list_copy va_copy
#define list_end va_end
#endif
#define NOINLINE __attribute__((noinline))

typedef struct { signed char v[1]; } s1;
typedef struct { signed char v[2]; } s2;
typedef struct { signed char v[3]; } s3;
typedef struct { short v[2]; } s4;
typedef struct { int v[2]; } s8;
typedef struct { int v[3]; } s12;
typedef struct { long long v[2]; } s16;
typedef struct { long long v[5]; } s40;
typedef struct { double v[2]; } d16;
typedef struct { double x; long long n; } mix16;

#define N(T) (int)(sizeof(((T *)0)->v) / sizeof(((T *)0)->v[0]))
#define ELEMENTS(X) X(s1) X(s2) X(s3) X(s4) X(s8) X(s12) X(s16) X(s40) X(d16)
#define HELPERS(T) \
    static T make_##T(int k) { T t; for (int i = 0; i < N(T); i++) t.v[i] = k + i; return t; } \
    static int is_##T(T t, int k) { for (int i = 0; i < N(T); i++) if (t.v[i] != k + i) return 0; return 1; }
ELEMENTS(HELPERS)

// Several of one type, with an integer and a double between them: past the
// registers of either convention.
#define READER(T) \
    OTHER NOINLINE int read_##T(int n, ...) { \
        list ap; \
        list_start(ap, n); \
        int ok = 1; \
        for (int i = 0; i < n; i++) { \
            T t = va_arg(ap, T); \
            ok &= is_##T(t, 10 * i + 1); \
            ok &= va_arg(ap, int) == i + 100; \
            ok &= va_arg(ap, double) == i + 0.5; \
        } \
        list_end(ap); \
        return ok; \
    }
ELEMENTS(READER)

OTHER NOINLINE int read_long_double(int n, ...) {
    list ap;
    list_start(ap, n);
    int ok = 1;
    for (int i = 0; i < n; i++) {
        ok &= va_arg(ap, long double) == i + 0.25L;
        ok &= va_arg(ap, int) == i + 100;
        ok &= va_arg(ap, double) == i + 0.5;
    }
    list_end(ap);
    return ok;
}

// Every type once, after named arguments of both register files. The list is
// read in a function of the target's convention.
static NOINLINE int all(list *ap) {
    int ok = is_s3(va_arg(*ap, s3), 1);
    ok &= va_arg(*ap, double) == 2.5;
    ok &= is_s40(va_arg(*ap, s40), 3);
    ok &= va_arg(*ap, long long) == 1LL << 40;
    ok &= is_s1(va_arg(*ap, s1), 5);
    mix16 m = va_arg(*ap, mix16);
    ok &= m.x == 6.5 && m.n == 7;
    ok &= is_s12(va_arg(*ap, s12), 8);
    ok &= va_arg(*ap, long double) == 9.75L;
    ok &= is_s8(va_arg(*ap, s8), 10);
    ok &= is_d16(va_arg(*ap, d16), 11);
    ok &= is_s16(va_arg(*ap, s16), 12);
    ok &= *va_arg(*ap, const char *) == 'y';
    ok &= is_s2(va_arg(*ap, s2), 13);
    ok &= is_s4(va_arg(*ap, s4), 14);
    return ok;
}
OTHER NOINLINE int read_all(double first, int n, const char *format, ...) {
    list ap;
    list_start(ap, format);
    int ok = first == 7.5 && n == 9 && format[0] == 'x' && all(&ap);
    list_end(ap);
    return ok;
}

// No list writes past its own end.
typedef struct { long long before; list ap; long long after; } theirs;
typedef struct { long long before; va_list ap; long long after; } ours;
#define GUARDED(x) ((x).before == 1 && (x).after == 2)

// The copy of a list, in a function of either convention.
static NOINLINE long long rest(int n, list ap) {
    theirs t = { .before = 1, .after = 2 };
    long long sum = 0;
    list_copy(t.ap, ap);
    for (int i = 0; i < n; i++) sum = sum * 10 + va_arg(t.ap, s12).v[2];
    list_end(t.ap);
    return GUARDED(t) ? sum : -1;
}
OTHER NOINLINE long long copied(int n, ...) {
    theirs t = { .before = 1, .after = 2 };
    list_start(t.ap, n);
    long long sum = rest(n, t.ap);
    list again;
    list_copy(again, t.ap);
    for (int i = 0; i < n; i++) sum = sum * 10 + va_arg(again, s12).v[1];
    list_end(again);
    list_end(t.ap);
    return GUARDED(t) ? sum : -1;
}

// The target's own list in a function of the other convention.
OTHER NOINLINE long long given(int n, va_list ap) {
    ours o = { .before = 1, .after = 2 };
    long long sum = 0;
    va_copy(o.ap, ap);
    for (int i = 0; i < n; i++) sum = sum * 10 + va_arg(o.ap, s12).v[1];
    for (int i = 0; i < n; i++) sum = sum * 10 + (long long)va_arg(o.ap, mix16).x;
    va_end(o.ap);
    return GUARDED(o) ? sum : -1;
}
static NOINLINE long long give(int n, ...) {
    va_list ap;
    va_start(ap, n);
    long long sum = given(n, ap);
    va_end(ap);
    return sum;
}

// The attribute that names the target's own convention changes nothing:
// `va_list` is the list there, and the library reads it.
SAME NOINLINE int same(char *to, int n, const char *format, ...) {
    va_list ap, again;
    va_start(ap, format);
    va_copy(again, ap);
    int length = vsnprintf(to, n, format, ap);
    int ok = va_arg(again, int) == 7 && va_arg(again, double) == 2.5;
    ok &= is_s12(va_arg(again, s12), 3) && is_s40(va_arg(again, s40), 4);
    va_end(again);
    va_end(ap);
    return ok ? length : -1;
}

int main(void) {
    int bad = 0;
#define TRY(T) \
    bad++; \
    if (!read_##T(4, make_##T(1), 100, 0.5, make_##T(11), 101, 1.5, make_##T(21), 102, 2.5, \
                  make_##T(31), 103, 3.5)) return bad;
    ELEMENTS(TRY)
    if (!read_long_double(4, 0.25L, 100, 0.5, 1.25L, 101, 1.5, 2.25L, 102, 2.5, 3.25L, 103, 3.5))
        return 20;
    mix16 m = { 6.5, 7 }, k = { 8, 9 };
    if (!read_all(7.5, 9, "x", make_s3(1), 2.5, make_s40(3), 1LL << 40, make_s1(5), m, make_s12(8),
                  9.75L, make_s8(10), make_d16(11), make_s16(12), "y", make_s2(13), make_s4(14)))
        return 21;
    if (copied(3, make_s12(1), make_s12(3), make_s12(5)) != 357246) return 22;
    if (give(2, make_s12(1), make_s12(3), m, k) != 2468) return 23;
    char text[16];
    if (same(text, sizeof text, "%d %.1f", 7, 2.5, make_s12(3), make_s40(4)) != 5) return 25;
    if (strcmp(text, "7 2.5")) return 26;
    OTHER int (*volatile pointer)(double, int, const char *, ...) = read_all;
    if (!pointer(7.5, 9, "x", make_s3(1), 2.5, make_s40(3), 1LL << 40, make_s1(5), m, make_s12(8),
                 9.75L, make_s8(10), make_d16(11), make_s16(12), "y", make_s2(13), make_s4(14)))
        return 24;
    return 0;
}
