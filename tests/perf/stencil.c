// Five-point diffusion with fixed boundaries, as in fortran/stencil.f90.

#include <math.h>
#include <stdio.h>
#include "bench_clock.h"

#define N 640
#define STEPS 400

static double u[N][N], v[N][N];

int main(void) {
    for (int y = 0; y < N; ++y) {
        for (int x = 0; x < N; ++x) {
            u[y][x] = ((17 * x + 23 * y + x * y) % 251) / 256.0;
        }
    }

    double t0 = bench_ms();
    // Match the Fortran DO loops in both passes. The index advances by
    // one while a separate count of remaining iterations controls the loop.
    for (int step = 0; step < STEPS; ++step) {
        for (int y = 1; y < N - 1; ++y) {
            for (int x = 1, left = N - 2; left; ++x, --left) {
                v[y][x] = 0.5 * u[y][x] + 0.125 * (u[y][x - 1] + u[y][x + 1]
                                                   + u[y - 1][x] + u[y + 1][x]);
            }
        }
        for (int y = 1; y < N - 1; ++y) {
            for (int x = 1, left = N - 2; left; ++x, --left) {
                u[y][x] = v[y][x];
            }
        }
    }
    double t1 = bench_ms();

    double checksum = 0.0;
    for (int y = 0; y < N; ++y) {
        for (int x = 0; x < N; ++x) {
            checksum += u[y][x] * (1 + (x + 3 * y) % 13);
        }
    }
    printf("stencil %d x %d x %d checksum=%.8f in %.2f ms\n", N, N, STEPS, checksum, t1 - t0);
    if (!(fabs(checksum - 1399402.687868) < 1e-6)) {
        printf("WRONG: expected checksum near 1399402.687868\n");
        return 1;
    }
    return 0;
}
