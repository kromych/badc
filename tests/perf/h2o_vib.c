// 3D vibrational energy-level kernel for the perf table: computes the
// lowest vibrational levels of H2O (zero-point energy, bend nu_2, overtone
// 2*nu_2, symmetric stretch nu_1, and antisymmetric stretch nu_3) by
// solving the 3D nuclear Schrodinger equation in a Gauss-Hermite Discrete
// Variable Representation (DVR) with reorthogonalized Lanczos iteration.
//
// Uses a C2v-symmetric anharmonic potential in dimensionless normal
// coordinates (q1 = symmetric stretch, q2 = bend, q3 = antisymmetric
// stretch) with harmonic frequencies and Hoy-Mills-Strey cubic/quartic
// anharmonicity parameters for H2O. The 3D Hamiltonian acts matrix-free
// via three 1D tensor-product contractions plus a diagonal potential
// evaluation on an N1 x N2 x N3 = 10 x 10 x 10 grid (N = 1000 states).
//
// Exercises 3D strided tensor contractions, full-reorthogonalization
// Gram-Schmidt dot products, and symmetric tridiagonal eigensolving.

#include <math.h>
#include <stdio.h>
#include <string.h>
#include "bench_clock.h"

#define N1 10
#define N2 10
#define N3 10
#define NDVR (N1 * N2 * N3)
#define NLANCZOS 90
#define N_REPS 6

// H2O harmonic frequencies (cm^-1).
#define W1 3832.17
#define W2 1648.47
#define W3 3942.53

// Cubic and quartic anharmonic force constants (cm^-1, C2v symmetry:
// only even powers of q3 appear; values from Hoy-Mills-Strey / H2O force field).
#define PHI_111 (-309.5)
#define PHI_112 (  36.0)
#define PHI_122 ( 155.0)
#define PHI_222 ( -62.0)
#define PHI_133 (-922.0)
#define PHI_233 ( 142.0)

#define PHI_1111 ( 35.0)
#define PHI_2222 ( 12.0)
#define PHI_3333 ( 38.0)
#define PHI_1122 (-22.0)
#define PHI_1133 ( 95.0)
#define PHI_2233 (-24.0)

// Cyclic Jacobi symmetric eigensolver (ascending eigenvalues).
static void jacobi_sym(int n, double *A, double *evals, double *evecs)
{
    for (int i = 0; i < n; i++) {
        for (int j = 0; j < n; j++) {
            evecs[i * n + j] = (i == j) ? 1.0 : 0.0;
        }
    }
    for (int sweep = 0; sweep < 60; sweep++) {
        double off = 0.0;
        for (int p = 0; p < n; p++) {
            for (int q = p + 1; q < n; q++) {
                double apq = A[p * n + q];
                off += apq * apq;
            }
        }
        if (off < 1e-24) break;
        for (int p = 0; p < n; p++) {
            for (int q = p + 1; q < n; q++) {
                double apq = A[p * n + q];
                if (fabs(apq) < 1e-15) continue;
                double app = A[p * n + p];
                double aqq = A[q * n + q];
                double tau = (aqq - app) / (2.0 * apq);
                double t = (tau >= 0.0)
                    ? 1.0 / (tau + sqrt(1.0 + tau * tau))
                    : -1.0 / (-tau + sqrt(1.0 + tau * tau));
                double c = 1.0 / sqrt(1.0 + t * t);
                double s = t * c;
                A[p * n + p] = app - t * apq;
                A[q * n + q] = aqq + t * apq;
                A[p * n + q] = 0.0;
                A[q * n + p] = 0.0;
                for (int r = 0; r < n; r++) {
                    if (r != p && r != q) {
                        double arp = A[r * n + p];
                        double arq = A[r * n + q];
                        A[r * n + p] = c * arp - s * arq;
                        A[p * n + r] = A[r * n + p];
                        A[r * n + q] = s * arp + c * arq;
                        A[q * n + r] = A[r * n + q];
                    }
                    double vrp = evecs[r * n + p];
                    double vrq = evecs[r * n + q];
                    evecs[r * n + p] = c * vrp - s * vrq;
                    evecs[r * n + q] = s * vrp + c * vrq;
                }
            }
        }
    }
    for (int i = 0; i < n; i++) evals[i] = A[i * n + i];
    for (int i = 0; i < n; i++) {
        int best = i;
        for (int j = i + 1; j < n; j++) {
            if (evals[j] < evals[best]) best = j;
        }
        if (best != i) {
            double tmp = evals[i]; evals[i] = evals[best]; evals[best] = tmp;
            for (int r = 0; r < n; r++) {
                double tv = evecs[r * n + i];
                evecs[r * n + i] = evecs[r * n + best];
                evecs[r * n + best] = tv;
            }
        }
    }
}

// Build 1D Gauss-Hermite DVR grid points `q[0..n]` and kinetic matrix `T[n*n]`
// for H_0 = (omega/2) * (-d^2/dq^2 + q^2), where T = U^T * T_ho * U.
static void build_ho_dvr(int n, double omega, double *q_pts, double *T_dvr)
{
    double Q[N1 * N1], U[N1 * N1];
    memset(Q, 0, (size_t)(n * n) * sizeof(double));
    // Position operator in the 1D harmonic-oscillator FBR: <m|q|m+1> = sqrt((m+1)/2).
    for (int m = 0; m < n - 1; m++) {
        double v = sqrt(0.5 * (double)(m + 1));
        Q[m * n + (m + 1)] = v;
        Q[(m + 1) * n + m] = v;
    }
    jacobi_sym(n, Q, q_pts, U);

    // T_fbr[m, k] = (omega/2) * (<m|-d^2/dq^2|k>)
    //             = (omega/2) * ((m + 0.5) d_{m,k} - 0.5 sqrt((m+1)(m+2)) d_{m+2,k} - ...)
    double T_fbr[N1 * N1], tmp[N1 * N1];
    memset(T_fbr, 0, (size_t)(n * n) * sizeof(double));
    for (int m = 0; m < n; m++) {
        T_fbr[m * n + m] = 0.5 * omega * ((double)m + 0.5);
        if (m + 2 < n) {
            double off = -0.25 * omega * sqrt((double)((m + 1) * (m + 2)));
            T_fbr[m * n + (m + 2)] = off;
            T_fbr[(m + 2) * n + m] = off;
        }
    }
    // T_dvr = U^T * T_fbr * U
    for (int i = 0; i < n; i++) {
        for (int j = 0; j < n; j++) {
            double s = 0.0;
            for (int k = 0; k < n; k++) s += T_fbr[i * n + k] * U[k * n + j];
            tmp[i * n + j] = s;
        }
    }
    for (int i = 0; i < n; i++) {
        for (int j = 0; j < n; j++) {
            double s = 0.0;
            for (int k = 0; k < n; k++) s += U[k * n + i] * tmp[k * n + j];
            T_dvr[i * n + j] = s;
        }
    }
}

static double T1[N1 * N1], T2[N2 * N2], T3[N3 * N3];
static double q1_pts[N1], q2_pts[N2], q3_pts[N3];
static double V_grid[NDVR];
static double lanczos_Q[NLANCZOS][NDVR];
static double tridiag[NLANCZOS * NLANCZOS];
static double tri_vec[NLANCZOS * NLANCZOS];
static double tri_eval[NLANCZOS];

static void build_potential(double w1_shift)
{
    for (int i = 0; i < N1; i++) {
        double q1 = q1_pts[i];
        double q1_2 = q1 * q1, q1_3 = q1_2 * q1, q1_4 = q1_2 * q1_2;
        for (int j = 0; j < N2; j++) {
            double q2 = q2_pts[j];
            double q2_2 = q2 * q2, q2_3 = q2_2 * q2, q2_4 = q2_2 * q2_2;
            for (int k = 0; k < N3; k++) {
                double q3 = q3_pts[k];
                double q3_2 = q3 * q3, q3_4 = q3_2 * q3_2;

                double v_harm = 0.5 * ((W1 + w1_shift) * q1_2 + W2 * q2_2 + W3 * q3_2);
                double v_cub = (PHI_111 / 6.0) * q1_3
                             + 0.5 * PHI_112 * q1_2 * q2
                             + 0.5 * PHI_122 * q1 * q2_2
                             + (PHI_222 / 6.0) * q2_3
                             + 0.5 * PHI_133 * q1 * q3_2
                             + 0.5 * PHI_233 * q2 * q3_2;
                double v_quar = (PHI_1111 / 24.0) * q1_4
                              + (PHI_2222 / 24.0) * q2_4
                              + (PHI_3333 / 24.0) * q3_4
                              + 0.25 * PHI_1122 * q1_2 * q2_2
                              + 0.25 * PHI_1133 * q1_2 * q3_2
                              + 0.25 * PHI_2233 * q2_2 * q3_2;
                // Gentle wall outside the physical region to keep the
                // truncated quartic expansion strictly bounded below.
                double r2 = q1_2 + q2_2 + q3_2;
                double v_wall = 0.08 * r2 * r2;
                V_grid[(i * N2 + j) * N3 + k] = v_harm + v_cub + v_quar + v_wall;
            }
        }
    }
}

// Matrix-free 3D DVR Hamiltonian application: out = H * in.
static void apply_H(const double *in, double *out)
{
    // Diagonal potential contribution.
    for (int idx = 0; idx < NDVR; idx++) {
        out[idx] = V_grid[idx] * in[idx];
    }
    // Mode 1 kinetic contraction: sum_ip T1[i, ip] * in[ip, j, k]
    for (int i = 0; i < N1; i++) {
        for (int ip = 0; ip < N1; ip++) {
            double t = T1[i * N1 + ip];
            const double *src = &in[ip * (N2 * N3)];
            double *dst = &out[i * (N2 * N3)];
            for (int jk = 0; jk < N2 * N3; jk++) {
                dst[jk] += t * src[jk];
            }
        }
    }
    // Mode 2 kinetic contraction: sum_jp T2[j, jp] * in[i, jp, k]
    for (int i = 0; i < N1; i++) {
        for (int j = 0; j < N2; j++) {
            double *dst = &out[(i * N2 + j) * N3];
            for (int jp = 0; jp < N2; jp++) {
                double t = T2[j * N2 + jp];
                const double *src = &in[(i * N2 + jp) * N3];
                for (int k = 0; k < N3; k++) {
                    dst[k] += t * src[k];
                }
            }
        }
    }
    // Mode 3 kinetic contraction: sum_kp T3[k, kp] * in[i, j, kp]
    for (int ij = 0; ij < N1 * N2; ij++) {
        const double *src = &in[ij * N3];
        double *dst = &out[ij * N3];
        for (int k = 0; k < N3; k++) {
            double s = 0.0;
            const double *row = &T3[k * N3];
            for (int kp = 0; kp < N3; kp++) {
                s += row[kp] * src[kp];
            }
            dst[k] += s;
        }
    }
}

static void solve_lanczos(double levels[6])
{
    // Deterministic non-symmetric seed vector spanning all C2v irreps.
    double norm2 = 0.0;
    for (int i = 0; i < NDVR; i++) {
        double v = sin(0.37 * (double)(i + 1)) + 0.5 * cos(0.71 * (double)(i + 1));
        lanczos_Q[0][i] = v;
        norm2 += v * v;
    }
    double inv_n = 1.0 / sqrt(norm2);
    for (int i = 0; i < NDVR; i++) lanczos_Q[0][i] *= inv_n;

    double alpha[NLANCZOS], beta[NLANCZOS];
    double w[NDVR];

    for (int m = 0; m < NLANCZOS; m++) {
        apply_H(lanczos_Q[m], w);
        double a = 0.0;
        for (int i = 0; i < NDVR; i++) a += lanczos_Q[m][i] * w[i];
        alpha[m] = a;

        // Full two-pass Gram-Schmidt reorthogonalization for machine-precision Ritz values.
        for (int pass = 0; pass < 2; pass++) {
            for (int j = 0; j <= m; j++) {
                double dot = 0.0;
                const double *qj = lanczos_Q[j];
                for (int i = 0; i < NDVR; i++) dot += qj[i] * w[i];
                for (int i = 0; i < NDVR; i++) w[i] -= dot * qj[i];
            }
        }

        double b2 = 0.0;
        for (int i = 0; i < NDVR; i++) b2 += w[i] * w[i];
        double b = sqrt(b2);
        beta[m] = b;
        if (m + 1 < NLANCZOS) {
            double inv_b = (b > 1e-14) ? (1.0 / b) : 0.0;
            for (int i = 0; i < NDVR; i++) lanczos_Q[m + 1][i] = w[i] * inv_b;
        }
    }

    memset(tridiag, 0, sizeof(tridiag));
    for (int m = 0; m < NLANCZOS; m++) {
        tridiag[m * NLANCZOS + m] = alpha[m];
        if (m + 1 < NLANCZOS) {
            tridiag[m * NLANCZOS + (m + 1)] = beta[m];
            tridiag[(m + 1) * NLANCZOS + m] = beta[m];
        }
    }
    jacobi_sym(NLANCZOS, tridiag, tri_eval, tri_vec);
    for (int k = 0; k < 6; k++) levels[k] = tri_eval[k];
}

int main(void)
{
    volatile double w1_shift = 0.0;
    build_ho_dvr(N1, W1 + w1_shift, q1_pts, T1);
    build_ho_dvr(N2, W2, q2_pts, T2);
    build_ho_dvr(N3, W3, q3_pts, T3);
    build_potential(w1_shift);

    double t0 = bench_ms();
    double levels[6] = { 0 };
    double checksum = 0.0;
    for (int r = 0; r < N_REPS; r++) {
        solve_lanczos(levels);
        checksum += levels[0] + levels[1] + levels[3] + levels[4];
    }
    double t1 = bench_ms();

    double zpe = levels[0];
    double nu2 = levels[1] - zpe;   // (0,1,0) bend
    double nu2_2 = levels[2] - zpe; // (0,2,0) bend overtone
    double nu1 = levels[3] - zpe;   // (1,0,0) symmetric stretch
    double nu3 = levels[4] - zpe;   // (0,0,1) antisymmetric stretch

    printf("h2o_vib %dx%dx%d DVR x %d reps ZPE=%.2f nu2=%.2f 2nu2=%.2f nu1=%.2f nu3=%.2f cm^-1 in %.2f ms\n",
           N1, N2, N3, N_REPS, zpe, nu2, nu2_2, nu1, nu3, t1 - t0);

    // Physical H2O fundamentals: ZPE ~ 4600-4750, nu2 ~ 1550-1680,
    // 2*nu2 ~ 3100-3350, nu1 ~ 3550-3750, nu3 ~ 3650-3850 cm^-1.
    if (zpe < 4400.0 || zpe > 4900.0
        || nu2 < 1450.0 || nu2 > 1750.0
        || nu2_2 <= nu2 || nu1 <= nu2_2 || nu3 <= nu1
        || nu1 < 3400.0 || nu1 > 3950.0
        || nu3 < 3500.0 || nu3 > 4050.0
        || checksum <= 0.0) {
        printf("WRONG: ZPE=%.3f nu2=%.3f 2nu2=%.3f nu1=%.3f nu3=%.3f\n",
               zpe, nu2, nu2_2, nu1, nu3);
        return 1;
    }
    return 0;
}
