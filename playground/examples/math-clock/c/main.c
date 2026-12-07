#include <math.h>
#include <stdio.h>
#include <time.h>

static double now_ms(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (double)ts.tv_sec * 1000.0 + (double)ts.tv_nsec / 1e6;
}

int main(void) {
    double t0 = now_ms();
    double sum = 0.0;
    for (int i = 1; i <= 200; i++) {
        double x = (double)i * 0.01;
        sum += sin(x) * cos(x) + exp(-x) + sqrt(x);
    }
    double t1 = now_ms();
    printf("sum = %.9f (erf(1.0) = %.9f)\n", sum, erf(1.0));
    printf("elapsed: %.2f ms\n", t1 - t0);
    return 0;
}
