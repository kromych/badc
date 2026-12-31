/* Functions of this unit that only read a scalar through a pointer. The value
   is that of the object at the call, whatever its type, and stays that where
   the object changes during the call. A pointer that is not read, since it is
   null or ends an array, does no harm. */
#include <float.h>
#include <limits.h>
#include <stdio.h>

#define NOINLINE static __attribute__((noinline))

struct __attribute__((packed)) wire {
    char tag;
    int length;
    double value;
};

struct point {
    float x, y;
    unsigned char kind;
    short weight;
};

NOINLINE int of_schar(const signed char *p) { return *p + 1; }
NOINLINE int of_uchar(const unsigned char *p) { return *p + 1; }
NOINLINE int of_short(const short *p) { return *p + 1; }
NOINLINE int of_ushort(const unsigned short *p) { return *p + 1; }
NOINLINE long long of_int(const int *p) { return *p + 1LL; }
NOINLINE long long of_uint(const unsigned *p) { return *p + 1LL; }
NOINLINE long long of_llong(const long long *p) { return *p - 1; }
NOINLINE double of_float(const float *p) { return *p * 2.0; }
NOINLINE double of_double(const double *p) { return *p / 2; }
NOINLINE int of_bool(const _Bool *p) { return *p ? 3 : 4; }
NOINLINE const char *of_pointer(const char *const *p) { return *p + 1; }

NOINLINE int length_of(const struct wire *w) { return w->length; }
NOINLINE double value_of(const struct wire *w) { return w->value; }
NOINLINE float y_of(const struct point *p) { return p->y; }
NOINLINE int kind_of(const struct point *p) { return p->kind; }
NOINLINE int weight_of(const struct point *p) { return p->weight; }

/* More floating-point values than one bank of registers holds. */
NOINLINE double sum(const double *a, const double *b, const double *c, const double *d,
                    const double *e, const double *f, const double *g, const double *h,
                    const double *i, const int *n, const float *o) {
    return (*a + *b * 2 + *c * 3 + *d * 4 + *e * 5 + *f * 6 + *g * 7 + *h * 8 + *i * 9) * *n + *o;
}

NOINLINE int fib(const int *n) {
    int a = *n - 1, b = *n - 2;
    return *n < 2 ? *n : fib(&a) + fib(&b);
}

NOINLINE int odd(const unsigned *n);
NOINLINE int even(const unsigned *n) {
    unsigned m = *n - 1;
    return *n == 0 ? 1 : odd(&m);
}
NOINLINE int odd(const unsigned *n) {
    unsigned m = *n - 1;
    return *n == 0 ? 0 : even(&m);
}

NOINLINE int if_there(const int *p, int there) { return there ? *p : -1; }
NOINLINE int either(const int *p, const short *q, int first) { return first ? *p : *q; }
NOINLINE int next_if(const int *p, int more) { return more ? p[1] : -2; }

static int counter;
NOINLINE int bump(int by) { return counter += by; }
NOINLINE int before_a_call(const int *p) {
    int was = *p;
    return bump(10) * 100 + was;
}
NOINLINE int behind_a_call(const int *p) {
    bump(10);
    return *p;
}
NOINLINE int behind_a_store(const int *p, int *q) {
    *q = 77;
    return *p;
}
NOINLINE int in_a_loop(const int *p, int *q) {
    int s = 0;
    for (int i = 0; i < 4; i++) {
        s = s * 10 + *p;
        *q += 1;
    }
    return s;
}
NOINLINE int restricted(const int *restrict p, int *restrict q) {
    *q = 5;
    return *p + *q;
}
NOINLINE int down(const int *p, int depth) { return depth ? down(p, depth - 1) + 1 : *p; }
NOINLINE int unread(const int *p, int depth) { return depth ? unread(p + 1, depth - 1) + 1 : 0; }

static const int table[4] = { 10, 20, 30, 40 };
static int cells[4] = { 1, 2, 3, 4 };
static short half = -9;

int main(int argc, char **argv) {
    (void)argv;
    signed char sc = (signed char)(-100 - argc);
    unsigned char uc = (unsigned char)(200 + argc);
    short s = (short)(-30000 - argc);
    unsigned short us = (unsigned short)(60000 + argc);
    int i = INT_MIN + argc;
    unsigned u = UINT_MAX - (unsigned)argc;
    long long ll = LLONG_MIN + argc;
    float f = FLT_EPSILON * (float)argc;
    double d = DBL_EPSILON * argc;
    _Bool yes = argc > 0;
    const char *text = "xyz";
    printf("%d %d %d %d\n", of_schar(&sc), of_uchar(&uc), of_short(&s), of_ushort(&us));
    printf("%lld %lld %lld\n", of_int(&i), of_uint(&u), of_llong(&ll));
    printf("%.17g %.17g %d %s\n", of_float(&f), of_double(&d), of_bool(&yes), of_pointer(&text));

    struct wire w[2] = { { 'a', 1 + argc, 0.5 }, { 'b', -7 - argc, 1.5 + argc } };
    struct point p = { 1, 2.5f * (float)argc, (unsigned char)(250 + argc), (short)(-5 * argc) };
    printf("%d %d %g %g\n", length_of(&w[0]), length_of(&w[argc]), value_of(&w[0]), value_of(&w[argc]));
    printf("%g %d %d\n", (double)y_of(&p), kind_of(&p), weight_of(&p));

    double v[9];
    for (int k = 0; k < 9; k++) v[k] = k + argc;
    float o = 0.25f;
    printf("%g\n", sum(&v[0], &v[1], &v[2], &v[3], &v[4], &v[5], &v[6], &v[7], &v[8], &argc, &o));

    int n = 14 + argc;
    unsigned m = 100 + (unsigned)argc;
    printf("%d %d %d\n", fib(&n), even(&m), odd(&m));

    int pair[2] = { argc, argc + 1 };
    short w16 = (short)argc;
    printf("%d %d %d %d\n", if_there(0, argc > 1), if_there(&pair[1], argc), next_if(pair, argc),
           next_if(&pair[1], argc > 1));

    printf("%d %d\n", either(&pair[1], &w16, argc), either(cells, &half, argc > 1));

    counter = 3;
    printf("%d ", before_a_call(&counter));
    printf("%d ", behind_a_call(&counter));
    printf("%d ", behind_a_store(&counter, &counter));
    printf("%d ", in_a_loop(&counter, &counter));
    printf("%d\n", restricted(&counter, &pair[0]));
    printf("%d %d %d %d\n", down(&table[argc], 3), down(&cells[argc], 2), unread(cells, 3),
           if_there(&table[3], argc));
    return 0;
}
