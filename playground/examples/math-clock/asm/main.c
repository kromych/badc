// Sums sin(x) cos(x) + exp(-x) + sqrt(x) over x = 0.01 .. 2.00 and times
// the loop. The loop itself is hand-written assembly (series.S): build it
// (Output: Download Binary) and run it.
#include <math.h>
#include <stdio.h>
#include <time.h>

// series.S: the sum over i = 1 .. n.
double series(int n);

static double now_ms(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (double)ts.tv_sec * 1000.0 + (double)ts.tv_nsec / 1e6;
}

int main(void) {
    double t0 = now_ms();
    double sum = series(200);
    double t1 = now_ms();
    printf("sum = %.9f (erf(1.0) = %.9f)\n", sum, erf(1.0));
    printf("elapsed: %.2f ms\n", t1 - t0);
    return 0;
}
