// Reference DGEMM loop order, no transposes, alpha = 1, beta = 0.
// Inputs are multiples of 1/128. In units of 1/16384 the weighted
// sum (u' A)(B v) starts at -233852579 and adding 1/128 to the
// diagonal of B changes it by -281295. All sums are exact.

#include <stdio.h>
#include "bench_clock.h"

#define N 360
#ifndef DGEMM_REPS
#define DGEMM_REPS 3
#endif

static double a[N * N], b[N * N], c[N * N];

static void dgemm_nn(int n, const double *x, int ldx, const double *y, int ldy,
                     double *z, int ldz) {
    for (int j = 0; j < n; j++) {
        for (int i = 0; i < n; i++) {
            z[i + j * ldz] = 0.0;
        }
        for (int k = 0; k < n; k++) {
            double scale = y[k + j * ldy];
            // Model a Fortran DO loop with a separate trip count.
            for (int i = 0, left = n; left > 0; ++i, --left) {
                z[i + j * ldz] += scale * x[i + k * ldx];
            }
        }
    }
}

int main(void) {
    for (int j = 0; j < N; j++) {
        for (int i = 0; i < N; i++) {
            a[i + j * N] = ((17 * i + 37 * j + 3 * i * j) % 251 - 125) / 128.0;
            b[i + j * N] = ((47 * i + 13 * j + 5 * i * j) % 257 - 128) / 128.0;
        }
    }

    double total = 0.0;
    double start = bench_ms();
    for (int r = 1; r <= DGEMM_REPS; r++) {
        for (int i = 0; i < N; i++) {
            b[i + i * N] += 1.0 / 128.0;
        }
        dgemm_nn(N, a, N, b, N, c, N);
        double sum = 0.0;
        for (int j = 0; j < N; j++) {
            for (int i = 0; i < N; i++) {
                sum += c[i + j * N] * ((i % 7 + 1) * (j % 11 + 1));
            }
        }
        if (sum * 16384.0 != -233852579.0 - 281295.0 * r) {
            printf("WRONG: product %d checksum %.11f\n", r, sum);
            return 1;
        }
        total += sum;
    }
    double end = bench_ms();
    printf("dgemm %d x %d x %d reps checksum=%.11f in %.2f ms\n",
           N, N, DGEMM_REPS, total, end - start);
    return 0;
}
