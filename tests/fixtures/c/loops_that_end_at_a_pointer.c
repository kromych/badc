/* Loops that step a pointer until it reaches an end, or passes it. The end can
   lie behind the start or be no whole number of steps away. The arrays have a
   guard at both ends, and each result is compared with the plain loop over
   `volatile` indices. */
#include <stdio.h>
#include <string.h>

#define NOINLINE __attribute__((noinline))
typedef unsigned long long word;
enum { N = 67, GUARD = 8, ALL = N + 2 * GUARD };

NOINLINE static void until(double *p, double *end, double k) {
    while (p != end) *p++ *= k;
}
NOINLINE static void below(double *p, double *end, double k) {
    while (p < end) *p++ *= k;
}
NOINLINE static void up_to(float *p, float *last, float k) {
    while (p <= last) *p++ += k;
}
NOINLINE static void above(short *p, short *end, short k) {
    for (; end > p; p++) *p -= k;
}
/* The loop computes its end. */
NOINLINE static void tail(double *a, long n, double k) {
    for (double *p = a + 2; p < a + n; p++) *p *= k;
}
NOINLINE static void flip(unsigned char *p, unsigned char *end, unsigned char k) {
    while (p < end) *p++ ^= k;
}
/* The last step can pass the end. */
NOINLINE static void eights(char *p, char *end, double k) {
    for (; p < end; p += sizeof(double)) {
        double x;
        memcpy(&x, p, sizeof x);
        x *= k;
        memcpy(p, &x, sizeof x);
    }
}
NOINLINE static long zeros(const char *p, const char *end) {
    long n = 0;
    while (p != end) n += *p++ == 0;
    return n;
}
NOINLINE static int others(const unsigned char *p, const unsigned char *end, unsigned char c) {
    int n = 0;
    for (; p < end; p++)
        if (*p != c) n++;
    return n;
}
NOINLINE static double sum(const double *p, const double *end) {
    double t = 0;
    while (p < end) t += *p++;
    return t;
}
NOINLINE static void differences(int *restrict d, const int *restrict s, word n) {
    for (word i = 0; i + 1 < n; i++) d[i] = s[i + 1] - s[i];
}
NOINLINE static void pairs(int *restrict d, const int *restrict s, long long n) {
    for (long long i = 0; i <= n - 2; i++) d[i] = s[i] + s[i + 1];
}
/* The end comes to meet the pointer. */
NOINLINE static void meet(int *p, int *end) {
    while (p < end) {
        *p++ += 1;
        end--;
    }
}
NOINLINE static double *found(double *p, double *end) {
    for (; p < end; p++) *p += 1;
    return p;
}

static int failures;
static void differ(const char *what, int n, const void *got, const void *expected, size_t size) {
    if (memcmp(got, expected, size)) {
        printf("%s, n = %d\n", what, n);
        failures++;
    }
}
static void check(const char *what, int n, double got, double expected) {
    if (got != expected) {
        printf("%s, n = %d: %g, not %g\n", what, n, got, expected);
        failures++;
    }
}

#define ARRAYS(type)                                                          \
    type d[ALL], e[ALL], *p = d + GUARD, *q = e + GUARD;                      \
    for (int i = 0; i < ALL; i++) d[i] = e[i] = (type)(i * i % 7);

int main(void) {
    for (volatile int n = 0; n <= N; n++) {
        volatile int i;
        {
            ARRAYS(double)
            until(p, p + n, 3);
            for (i = 0; i < n; i++) q[i] *= 3;
            differ("until", n, d, e, sizeof d);
            below(p, p + n - 1, 0.5);
            for (i = 0; i < n - 1; i++) q[i] *= 0.5;
            differ("below", n, d, e, sizeof d);
            tail(p, n, 2);
            for (i = 2; i < n; i++) q[i] *= 2;
            differ("tail", n, d, e, sizeof d);
            volatile double t = 0;
            for (i = 0; i < n; i++) t += q[i];
            check("sum", n, sum(p, p + n), t);
            check("sum of none", n, sum(p + n, p), 0);
            check("found", n, found(p, p + n) - p, n);
            for (i = 0; i < n; i++) q[i] += 1;
            differ("found", n, d, e, sizeof d);
            for (volatile int over = 0; over < 8 && n > 0; over += 3) {
                eights((char *)p, (char *)(p + n - 1) + over, 1.5);
                for (i = 0; i < n - 1 + (over > 0); i++) q[i] *= 1.5;
                differ("eights", n, d, e, sizeof d);
            }
        }
        {
            ARRAYS(float)
            up_to(p, p + n, 0.25f);
            for (i = 0; i <= n; i++) q[i] += 0.25f;
            differ("up_to", n, d, e, sizeof d);
        }
        {
            ARRAYS(short)
            above(p, p + n, 5);
            for (i = 0; i < n; i++) q[i] -= 5;
            differ("above", n, d, e, sizeof d);
        }
        {
            ARRAYS(char)
            volatile int none = 0, other = 0;
            for (i = 0; i < n; i++) none += q[i] == 0, other += q[i] != 2;
            check("zeros", n, zeros(p, p + n), none);
            check("others", n, others((unsigned char *)p, (unsigned char *)p + n, 2), other);
            flip((unsigned char *)p, (unsigned char *)p + n, 0x81);
            for (i = 0; i < n; i++) q[i] ^= (char)0x81;
            differ("flip", n, d, e, sizeof d);
        }
        {
            ARRAYS(int)
            int s[ALL];
            for (i = 0; i < ALL; i++) s[i] = i * i % 50;
            differences(p, s, (word)n);
            for (i = 0; i + 1 < n; i++) q[i] = s[i + 1] - s[i];
            differ("differences", n, d, e, sizeof d);
            pairs(p, s, n);
            for (i = 0; i + 1 < n; i++) q[i] = s[i] + s[i + 1];
            differ("pairs", n, d, e, sizeof d);
            meet(p, p + n);
            for (i = 0; i < (n + 1) / 2; i++) q[i] += 1;
            differ("meet", n, d, e, sizeof d);
        }
    }
    return failures != 0;
}
