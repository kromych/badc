// ODE integration kernel for the perf table: explicit classical RK4 and
// implicit 4-stage Gauss-Legendre RK8 (order 8, symplectic) on a 2D
// Kepler orbit with eccentricity e = 0.6 and exact period T = 2*pi.
//
// Exercises floating-point register pressure across a 4-component state
// vector, Butcher-tableau constant materialization and hoisting, an
// inner fixed-point convergence loop solving the coupled 4-stage
// implicit equations, and inverse-cube force evaluation (`sqrt` + divide).
//
// Initial state (x, y, vx, vy) = (0.4, 0, 0, 2.0) has exact energy
// E = -0.5 and angular momentum L = 0.8 and returns to the same point
// after every full period 2*pi. Both integrators are checked against the
// exact periodic state and invariants.

#include <math.h>
#include <stdio.h>
#include "bench_clock.h"

#define TWO_PI 6.283185307179586476925286766559

#define ORBITS 600
#define RK4_STEPS_PER_ORBIT 2000
#define RK8_STEPS_PER_ORBIT 200
#define RK8_MAX_ITER 32
#define RK8_TOL 1e-14

// 4-stage Gauss-Legendre (order 8) Butcher tableau.
static const double GL4_B[4] = {
    1.73927422568726925e-01,
    3.26072577431273047e-01,
    3.26072577431273047e-01,
    1.73927422568726925e-01,
};

static const double GL4_A[4][4] = {
    { 8.69637112843634624e-02, -2.66041800849987943e-02, 1.26274626894047250e-02, -3.55514968579568333e-03 },
    { 1.88118117499868065e-01,  1.63036288715636524e-01, -2.78804286024708949e-02,  6.73550059453815585e-03 },
    { 1.67191921974188779e-01,  3.53953006033743967e-01,  1.63036288715636524e-01, -1.41906949311411436e-02 },
    { 1.77482572254522603e-01,  3.13445114741868369e-01,  3.52676757516271866e-01,  8.69637112843634624e-02 },
};

static void kepler_rhs(const double s[4], double ds[4])
{
    double x = s[0], y = s[1];
    double r2 = x * x + y * y;
    double inv_r3 = 1.0 / (r2 * sqrt(r2));
    ds[0] = s[2];
    ds[1] = s[3];
    ds[2] = -x * inv_r3;
    ds[3] = -y * inv_r3;
}

static void rk4_step(double s[4], double h)
{
    double k1[4], k2[4], k3[4], k4[4], tmp[4];
    double h2 = 0.5 * h;
    double h6 = h / 6.0;

    kepler_rhs(s, k1);
    for (int d = 0; d < 4; d++) tmp[d] = s[d] + h2 * k1[d];
    kepler_rhs(tmp, k2);
    for (int d = 0; d < 4; d++) tmp[d] = s[d] + h2 * k2[d];
    kepler_rhs(tmp, k3);
    for (int d = 0; d < 4; d++) tmp[d] = s[d] + h * k3[d];
    kepler_rhs(tmp, k4);

    for (int d = 0; d < 4; d++) {
        s[d] += h6 * (k1[d] + 2.0 * k2[d] + 2.0 * k3[d] + k4[d]);
    }
}

static int rk8_implicit_step(double s[4], double h)
{
    double k[4][4];
    double f0[4];
    kepler_rhs(s, f0);
    for (int i = 0; i < 4; i++) {
        for (int d = 0; d < 4; d++) {
            k[i][d] = f0[d];
        }
    }

    int iters = 0;
    for (int it = 0; it < RK8_MAX_ITER; it++) {
        double max_diff = 0.0;
        for (int i = 0; i < 4; i++) {
            double stage[4];
            double a0 = GL4_A[i][0], a1 = GL4_A[i][1];
            double a2 = GL4_A[i][2], a3 = GL4_A[i][3];
            for (int d = 0; d < 4; d++) {
                stage[d] = s[d] + h * (a0 * k[0][d] + a1 * k[1][d]
                                     + a2 * k[2][d] + a3 * k[3][d]);
            }
            double next_k[4];
            kepler_rhs(stage, next_k);
            for (int d = 0; d < 4; d++) {
                double diff = fabs(next_k[d] - k[i][d]);
                if (diff > max_diff) {
                    max_diff = diff;
                }
                k[i][d] = next_k[d];
            }
        }
        iters = it + 1;
        if (max_diff < RK8_TOL) {
            break;
        }
    }

    for (int d = 0; d < 4; d++) {
        s[d] += h * (GL4_B[0] * k[0][d] + GL4_B[1] * k[1][d]
                   + GL4_B[2] * k[2][d] + GL4_B[3] * k[3][d]);
    }
    return iters;
}

static double kepler_energy(const double s[4])
{
    double r = sqrt(s[0] * s[0] + s[1] * s[1]);
    return 0.5 * (s[2] * s[2] + s[3] * s[3]) - 1.0 / r;
}

int main(void)
{
    volatile double eps = 0.0;
    double s4[4] = { 0.4 + eps, 0.0, 0.0, 2.0 };
    double s8[4] = { 0.4 + eps, 0.0, 0.0, 2.0 };

    double h4 = TWO_PI / RK4_STEPS_PER_ORBIT;
    double h8 = TWO_PI / RK8_STEPS_PER_ORBIT;
    int total_rk4 = ORBITS * RK4_STEPS_PER_ORBIT;
    int total_rk8 = ORBITS * RK8_STEPS_PER_ORBIT;

    double t0 = bench_ms();
    for (int step = 0; step < total_rk4; step++) {
        rk4_step(s4, h4);
    }
    long long rk8_iters = 0;
    for (int step = 0; step < total_rk8; step++) {
        rk8_iters += rk8_implicit_step(s8, h8);
    }
    double t1 = bench_ms();

    double e4 = kepler_energy(s4);
    double e8 = kepler_energy(s8);
    double l8 = s8[0] * s8[3] - s8[1] * s8[2];
    double pos_err4 = hypot(s4[0] - 0.4, s4[1]);
    double pos_err8 = hypot(s8[0] - 0.4, s8[1]);

    printf("rk_implicit %d orbits rk4_err=%.2e rk8_err=%.2e iters=%lld in %.2f ms\n",
           ORBITS, pos_err4, pos_err8, rk8_iters, t1 - t0);

    if (pos_err4 > 1e-3 || fabs(e4 + 0.5) > 1e-6
        || pos_err8 > 1e-8 || fabs(e8 + 0.5) > 1e-12 || fabs(l8 - 0.8) > 1e-12) {
        printf("WRONG: rk4=(%.9f,%.9f E=%.12f) rk8=(%.9f,%.9f E=%.12f L=%.12f)\n",
               s4[0], s4[1], e4, s8[0], s8[1], e8, l8);
        return 1;
    }
    return 0;
}
