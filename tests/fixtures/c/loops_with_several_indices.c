/* Loops that step pointers or a second index beside the counter, up or down,
   from any start. The arrays have a guard at both ends, and each result is
   compared with the plain loop over `volatile` indices. */
#include <stdio.h>
#include <string.h>

#define NOINLINE __attribute__((noinline))
enum { N = 67, GUARD = 8, ALL = N + 2 * GUARD };

NOINLINE static void both_step(unsigned char *d, const unsigned char *s, int n) {
    for (int i = 0; i < n; i++) *d++ = *s++;
}
NOINLINE static void down(double *restrict d, const double *restrict s, int n) {
    while (n-- > 0) *d++ += *s++;
}
NOINLINE static void beside_index(double *restrict d, const double *restrict s, int from, int n) {
    for (int i = from; i < n; i++) d[i] += *s++;
}
NOINLINE static void second_index(float *restrict d, const float *restrict s, int at, int n) {
    int j = at;
    for (int i = 0; i < n; i++) d[j++] += s[i];
}
/* The second index wraps to 0 on its way. */
NOINLINE static void wrapping_index(int *restrict d, const int *restrict s, unsigned at, unsigned n) {
    unsigned j = at;
    for (unsigned i = 0; i < n; i++) d[(int)j++] += s[i];
}
NOINLINE static double sum(const double *s, long n) {
    double t = 0;
    for (long i = 0; i < n; i++) t += *s++;
    return t;
}
NOINLINE static int dot(const int *a, const int *b, unsigned n) {
    int t = 0;
    while (n--) t += *a++ * *b++;
    return t;
}
/* Every other element, and what the pointer is past the loop. */
NOINLINE static int *every_other(int *restrict d, const int *restrict s, int n) {
    for (int i = 0; i < n; i++, d += 2) *d += s[i];
    return d;
}
NOINLINE static short *end_of(short *restrict d, const short *restrict s, int n) {
    for (int i = 0; i < n; i++) *d++ = *s++;
    return d;
}
/* The arrays overlap: an element is read after it was written. */
NOINLINE static void shifted(int *a, int n) {
    int *d = a + 1;
    const int *s = a;
    for (int i = 0; i < n; i++) *d++ = *s++ + 1;
}

static int failures;
static void differ(const char *what, int n, const void *got, const void *expected, unsigned long size) {
    if (memcmp(got, expected, size)) {
        printf("%s, n = %d\n", what, n);
        failures++;
    }
}

#define ARRAYS(type)                                                          \
    type d[2 * ALL], e[2 * ALL], s[ALL];                                      \
    for (int i = 0; i < 2 * ALL; i++) d[i] = e[i] = (type)(3 * i + 1);        \
    for (int i = 0; i < ALL; i++) s[i] = (type)(i * i % 100 + 2);

int main(void) {
    for (volatile int n = -1; n <= N; n++) {
        volatile int i;
        {
            ARRAYS(unsigned char)
            both_step(d + GUARD, s + GUARD, n);
            for (i = 0; i < n; i++) e[GUARD + i] = s[GUARD + i];
            differ("both_step", n, d, e, sizeof d);
        }
        {
            ARRAYS(double)
            down(d + GUARD, s + GUARD, n);
            for (i = 0; i < n; i++) e[GUARD + i] += s[GUARD + i];
            differ("down", n, d, e, sizeof d);
            beside_index(d + GUARD, s + GUARD, 3, n);
            for (i = 3; i < n; i++) e[GUARD + i] += s[GUARD + i - 3];
            differ("beside_index", n, d, e, sizeof d);
            beside_index(d + GUARD, s + GUARD, -5, n);
            for (i = -5; i < n; i++) e[GUARD + i] += s[GUARD + i + 5];
            differ("beside_index from -5", n, d, e, sizeof d);
            volatile double t = 0;
            for (i = 0; i < n; i++) t += s[i];
            if (sum(s, n) != t) failures++, printf("sum, n = %d\n", n);
        }
        {
            ARRAYS(float)
            second_index(d + GUARD, s, -4, n);
            for (i = 0; i < n; i++) e[GUARD - 4 + i] += s[i];
            differ("second_index", n, d, e, sizeof d);
        }
        {
            ARRAYS(short)
            if (end_of(d, s, n) != d + (n > 0 ? n : 0)) failures++, puts("end_of");
            for (i = 0; i < n; i++) e[i] = s[i];
            differ("end_of", n, d, e, sizeof d);
        }
        {
            ARRAYS(int)
            if (n >= 0) {
                wrapping_index(d + GUARD, s, -4u, (unsigned)n);
                for (i = 0; i < n; i++) e[GUARD - 4 + i] += s[i];
                differ("wrapping_index", n, d, e, sizeof d);
                volatile int t = 0;
                for (i = 0; i < n; i++) t += d[i] * s[i];
                if (dot(d, s, (unsigned)n) != t) failures++, printf("dot, n = %d\n", n);
            }
            if (every_other(d, s, n) != d + (n > 0 ? 2 * n : 0)) failures++, puts("every_other");
            for (i = 0; i < n; i++) e[2 * i] += s[i];
            differ("every_other", n, d, e, sizeof d);
            shifted(d, n);
            for (i = 0; i < n; i++) e[i + 1] = e[i] + 1;
            differ("shifted", n, d, e, sizeof d);
        }
    }
    return failures != 0;
}
