// Ab initio electronic structure kernel for the perf table: Restricted
// Hartree-Fock (RHF), MP2 correlation, and CIS singlet excitation energies
// of the water molecule (H2O) in the 6-31G basis set (13 contracted
// Gaussian AOs, 10 electrons, 5 occupied + 8 virtual MOs).
//
// Evaluates exact analytic 1-electron (overlap S, kinetic T, nuclear
// attraction V) and 2-electron repulsion integrals (ERIs) over s and p
// Gaussian shells via McMurchie-Davidson Hermite recursion and the Boys
// function F_m(T), solves the Roothaan-Hall SCF equations with a cyclic
// Jacobi eigensolver, transforms the 4-index ERI tensor to the MO basis
// (O(N^5)), computes the MP2 correlation energy, and diagonalizes the
// 40x40 CIS singlet excitation matrix across a small O-H bond scan.
//
// Equilibrium H2O (r_OH = 0.9572 A, theta = 104.52 deg) is checked against
// the standard 6-31G RHF, MP2, and lowest CIS vertical excitation values.

#include <math.h>
#include <stdio.h>
#include <string.h>
#include "bench_clock.h"

#define PI 3.1415926535897932384626433832795
#define ANG_TO_BOHR 1.8897261254578281
#define HA_TO_EV 27.211386245988

#define NAO 13
#define NOCC 5
#define NVIRT (NAO - NOCC)
#define NCIS (NOCC * NVIRT)
#define MAX_PRIM 6
#define N_SCAN 8

typedef struct {
    double cx, cy, cz;
    int lx, ly, lz;
    int nprim;
    double alpha[MAX_PRIM];
    double coef[MAX_PRIM]; // includes Cartesian Gaussian normalization
} Cgto;

static double double_fact(int n)
{
    double r = 1.0;
    for (int k = n; k > 1; k -= 2) r *= (double)k;
    return r;
}

static double prim_norm(double a, int lx, int ly, int lz)
{
    double p = pow(2.0 * a / PI, 0.75);
    double num = pow(4.0 * a, 0.5 * (double)(lx + ly + lz));
    double den = sqrt(double_fact(2 * lx - 1) * double_fact(2 * ly - 1) * double_fact(2 * lz - 1));
    return p * num / den;
}

static void init_cgto(Cgto *g, double cx, double cy, double cz,
                      int lx, int ly, int lz, int nprim,
                      const double *alpha, const double *coef)
{
    g->cx = cx;
    g->cy = cy;
    g->cz = cz;
    g->lx = lx;
    g->ly = ly;
    g->lz = lz;
    g->nprim = nprim;
    for (int i = 0; i < nprim; i++) {
        g->alpha[i] = alpha[i];
        g->coef[i] = coef[i] * prim_norm(alpha[i], lx, ly, lz);
    }
}

// Standard Hehre-Ditchfield-Pople 6-31G basis for O and H.
static void build_h2o_631g(double r_bohr, double theta_rad,
                           double nuc_pos[3][3], double nuc_q[3],
                           Cgto basis[NAO])
{
    static const double o1s_a[6] = {
        5484.671660, 825.2349460, 188.0469580,
        52.96450000, 16.89757040, 5.799635340
    };
    static const double o1s_c[6] = {
        0.001831074430, 0.01395017220, 0.06844507810,
        0.2327143360,   0.4701928980,  0.3585208530
    };
    static const double o2sp_a[3] = { 15.53961625, 3.599933586, 1.013761750 };
    static const double o2s_c[3]  = { -0.1107775495, -0.1480262627, 1.130767015 };
    static const double o2p_c[3]  = {  0.07087426823, 0.3397528391, 0.7271585773 };
    static const double o3sp_a[1] = { 0.2700058226 };
    static const double unit_c[1] = { 1.0 };

    static const double h1s_a[3]  = { 18.73113696, 2.825394365, 0.6401216923 };
    static const double h1s_c[3]  = { 0.03349460434, 0.2347269535, 0.8137573261 };
    static const double h2s_a[1]  = { 0.1612777588 };

    double hy = r_bohr * sin(0.5 * theta_rad);
    double hz = r_bohr * cos(0.5 * theta_rad);

    nuc_pos[0][0] = 0.0; nuc_pos[0][1] = 0.0; nuc_pos[0][2] = 0.0; nuc_q[0] = 8.0;
    nuc_pos[1][0] = 0.0; nuc_pos[1][1] =  hy; nuc_pos[1][2] =  hz; nuc_q[1] = 1.0;
    nuc_pos[2][0] = 0.0; nuc_pos[2][1] = -hy; nuc_pos[2][2] =  hz; nuc_q[2] = 1.0;

    int k = 0;
    // Oxygen: 1s, 2s, 2px, 2py, 2pz, 2s', 2px', 2py', 2pz'
    init_cgto(&basis[k++], 0.0, 0.0, 0.0, 0, 0, 0, 6, o1s_a, o1s_c);
    init_cgto(&basis[k++], 0.0, 0.0, 0.0, 0, 0, 0, 3, o2sp_a, o2s_c);
    init_cgto(&basis[k++], 0.0, 0.0, 0.0, 1, 0, 0, 3, o2sp_a, o2p_c);
    init_cgto(&basis[k++], 0.0, 0.0, 0.0, 0, 1, 0, 3, o2sp_a, o2p_c);
    init_cgto(&basis[k++], 0.0, 0.0, 0.0, 0, 0, 1, 3, o2sp_a, o2p_c);
    init_cgto(&basis[k++], 0.0, 0.0, 0.0, 0, 0, 0, 1, o3sp_a, unit_c);
    init_cgto(&basis[k++], 0.0, 0.0, 0.0, 1, 0, 0, 1, o3sp_a, unit_c);
    init_cgto(&basis[k++], 0.0, 0.0, 0.0, 0, 1, 0, 1, o3sp_a, unit_c);
    init_cgto(&basis[k++], 0.0, 0.0, 0.0, 0, 0, 1, 1, o3sp_a, unit_c);
    // H1 and H2: 1s, 1s'
    init_cgto(&basis[k++], 0.0,  hy, hz, 0, 0, 0, 3, h1s_a, h1s_c);
    init_cgto(&basis[k++], 0.0,  hy, hz, 0, 0, 0, 1, h2s_a, unit_c);
    init_cgto(&basis[k++], 0.0, -hy, hz, 0, 0, 0, 3, h1s_a, h1s_c);
    init_cgto(&basis[k++], 0.0, -hy, hz, 0, 0, 0, 1, h2s_a, unit_c);
}

// Boys function F_0(T)..F_mmax(T) for mmax <= 4.
static void boys_eval(int mmax, double T, double F[5])
{
    if (T < 1e-7) {
        for (int m = 0; m <= mmax; m++) {
            F[m] = 1.0 / (2 * m + 1) - T / (2 * m + 3) + 0.5 * T * T / (2 * m + 5);
        }
        return;
    }
    double exp_mT = exp(-T);
    if (T > 25.0) {
        double inv2T = 0.5 / T;
        F[0] = 0.5 * sqrt(PI / T) * erf(sqrt(T));
        for (int m = 0; m < mmax; m++) {
            F[m + 1] = ((2 * m + 1) * F[m] - exp_mT) * inv2T;
        }
        return;
    }
    // Downward recursion from converged series at m = mmax + 12.
    int mtop = mmax + 12;
    double term = 1.0 / (2 * mtop + 1);
    double sum = term;
    for (int k = 1; k < 40; k++) {
        term *= (2.0 * T) / (double)(2 * mtop + 2 * k + 1);
        sum += term;
        if (term < 1e-16 * sum) break;
    }
    double fm = exp_mT * sum;
    for (int m = mtop; m > 0; m--) {
        if (m <= mmax) F[m] = fm;
        fm = (2.0 * T * fm + exp_mT) / (double)(2 * m - 1);
    }
    F[0] = fm;
}

// 1D McMurchie-Davidson Hermite expansion E[t] for i, j in {0, 1, 2, 3}.
static double hermite_e(int i, int j, int t, double Qx, double a, double b)
{
    if (t < 0 || t > i + j) return 0.0;
    double p = a + b;
    double q = a * b / p;
    if (i == 0 && j == 0) {
        return exp(-q * Qx * Qx);
    }
    if (j == 0) {
        return (1.0 / (2.0 * p)) * hermite_e(i - 1, 0, t - 1, Qx, a, b)
             - (q * Qx / a) * hermite_e(i - 1, 0, t, Qx, a, b)
             + (double)(t + 1) * hermite_e(i - 1, 0, t + 1, Qx, a, b);
    }
    return (1.0 / (2.0 * p)) * hermite_e(i, j - 1, t - 1, Qx, a, b)
         + (q * Qx / b) * hermite_e(i, j - 1, t, Qx, a, b)
         + (double)(t + 1) * hermite_e(i, j - 1, t + 1, Qx, a, b);
}

// Hermite Coulomb integral R_{t,u,v}^n(p, PCx, PCy, PCz) for t+u+v+n <= 4.
static double hermite_r(int t, int u, int v, int n, double p,
                        double PCx, double PCy, double PCz, const double F[5])
{
    if (t == 0 && u == 0 && v == 0) {
        double scale = 1.0;
        for (int k = 0; k < n; k++) scale *= -2.0 * p;
        return scale * F[n];
    }
    if (t > 0) {
        double r = PCx * hermite_r(t - 1, u, v, n + 1, p, PCx, PCy, PCz, F);
        if (t > 1) r += (double)(t - 1) * hermite_r(t - 2, u, v, n + 1, p, PCx, PCy, PCz, F);
        return r;
    }
    if (u > 0) {
        double r = PCy * hermite_r(0, u - 1, v, n + 1, p, PCx, PCy, PCz, F);
        if (u > 1) r += (double)(u - 1) * hermite_r(0, u - 2, v, n + 1, p, PCx, PCy, PCz, F);
        return r;
    }
    double r = PCz * hermite_r(0, 0, v - 1, n + 1, p, PCx, PCy, PCz, F);
    if (v > 1) r += (double)(v - 1) * hermite_r(0, 0, v - 2, n + 1, p, PCx, PCy, PCz, F);
    return r;
}

static double prim_overlap(double a, double ax, double ay, double az, int la, int ma, int na,
                           double b, double bx, double by, double bz, int lb, int mb, int nb)
{
    double p = a + b;
    double sx = hermite_e(la, lb, 0, ax - bx, a, b);
    double sy = hermite_e(ma, mb, 0, ay - by, a, b);
    double sz = hermite_e(na, nb, 0, az - bz, a, b);
    return pow(PI / p, 1.5) * sx * sy * sz;
}

static double prim_kinetic(double a, double ax, double ay, double az, int la, int ma, int na,
                           double b, double bx, double by, double bz, int lb, int mb, int nb)
{
    double t0 = b * (double)(2 * (lb + mb + nb) + 3)
        * prim_overlap(a, ax, ay, az, la, ma, na, b, bx, by, bz, lb, mb, nb);
    double t1 = -2.0 * b * b * (
        prim_overlap(a, ax, ay, az, la, ma, na, b, bx, by, bz, lb + 2, mb, nb) +
        prim_overlap(a, ax, ay, az, la, ma, na, b, bx, by, bz, lb, mb + 2, nb) +
        prim_overlap(a, ax, ay, az, la, ma, na, b, bx, by, bz, lb, mb, nb + 2));
    double t2 = 0.0;
    if (lb >= 2) t2 += (double)(lb * (lb - 1)) * prim_overlap(a, ax, ay, az, la, ma, na, b, bx, by, bz, lb - 2, mb, nb);
    if (mb >= 2) t2 += (double)(mb * (mb - 1)) * prim_overlap(a, ax, ay, az, la, ma, na, b, bx, by, bz, lb, mb - 2, nb);
    if (nb >= 2) t2 += (double)(nb * (nb - 1)) * prim_overlap(a, ax, ay, az, la, ma, na, b, bx, by, bz, lb, mb, nb - 2);
    return t0 + t1 - 0.5 * t2;
}

static double prim_nuc(double a, double ax, double ay, double az, int la, int ma, int na,
                       double b, double bx, double by, double bz, int lb, int mb, int nb,
                       double cx, double cy, double cz)
{
    double p = a + b;
    double px = (a * ax + b * bx) / p;
    double py = (a * ay + b * by) / p;
    double pz = (a * az + b * bz) / p;
    double PCx = px - cx, PCy = py - cy, PCz = pz - cz;
    double T = p * (PCx * PCx + PCy * PCy + PCz * PCz);
    int mmax = la + lb + ma + mb + na + nb;
    double F[5];
    boys_eval(mmax, T, F);

    double ex[3], ey[3], ez[3];
    for (int t = 0; t <= la + lb; t++) ex[t] = hermite_e(la, lb, t, ax - bx, a, b);
    for (int u = 0; u <= ma + mb; u++) ey[u] = hermite_e(ma, mb, u, ay - by, a, b);
    for (int v = 0; v <= na + nb; v++) ez[v] = hermite_e(na, nb, v, az - bz, a, b);

    double val = 0.0;
    for (int t = 0; t <= la + lb; t++) {
        for (int u = 0; u <= ma + mb; u++) {
            for (int v = 0; v <= na + nb; v++) {
                val += ex[t] * ey[u] * ez[v]
                     * hermite_r(t, u, v, 0, p, PCx, PCy, PCz, F);
            }
        }
    }
    return (2.0 * PI / p) * val;
}

static double prim_eri(const Cgto *ga, int ia, const Cgto *gb, int ib,
                       const Cgto *gc, int ic, const Cgto *gd, int id)
{
    double a = ga->alpha[ia], b = gb->alpha[ib];
    double c = gc->alpha[ic], d = gd->alpha[id];
    double p = a + b, q = c + d;
    double alpha = p * q / (p + q);

    double px = (a * ga->cx + b * gb->cx) / p;
    double py = (a * ga->cy + b * gb->cy) / p;
    double pz = (a * ga->cz + b * gb->cz) / p;
    double qx = (c * gc->cx + d * gd->cx) / q;
    double qy = (c * gc->cy + d * gd->cy) / q;
    double qz = (c * gc->cz + d * gd->cz) / q;
    double PQx = px - qx, PQy = py - qy, PQz = pz - qz;
    double T = alpha * (PQx * PQx + PQy * PQy + PQz * PQz);

    int la = ga->lx, ma = ga->ly, na = ga->lz;
    int lb = gb->lx, mb = gb->ly, nb = gb->lz;
    int lc = gc->lx, mc = gc->ly, nc = gc->lz;
    int ld = gd->lx, md = gd->ly, nd = gd->lz;
    int tmax = la + lb, umax = ma + mb, vmax = na + nb;
    int tau_max = lc + ld, nu_max = mc + md, phi_max = nc + nd;
    int mmax = tmax + umax + vmax + tau_max + nu_max + phi_max;

    double F[5];
    boys_eval(mmax, T, F);

    double ex1[3], ey1[3], ez1[3], ex2[3], ey2[3], ez2[3];
    for (int t = 0; t <= tmax; t++) ex1[t] = hermite_e(la, lb, t, ga->cx - gb->cx, a, b);
    for (int u = 0; u <= umax; u++) ey1[u] = hermite_e(ma, mb, u, ga->cy - gb->cy, a, b);
    for (int v = 0; v <= vmax; v++) ez1[v] = hermite_e(na, nb, v, ga->cz - gb->cz, a, b);
    for (int t = 0; t <= tau_max; t++) ex2[t] = hermite_e(lc, ld, t, gc->cx - gd->cx, c, d);
    for (int u = 0; u <= nu_max; u++)  ey2[u] = hermite_e(mc, md, u, gc->cy - gd->cy, c, d);
    for (int v = 0; v <= phi_max; v++) ez2[v] = hermite_e(nc, nd, v, gc->cz - gd->cz, c, d);

    double val = 0.0;
    for (int t = 0; t <= tmax; t++) {
        for (int u = 0; u <= umax; u++) {
            for (int v = 0; v <= vmax; v++) {
                double e1 = ex1[t] * ey1[u] * ez1[v];
                if (e1 == 0.0) continue;
                for (int tau = 0; tau <= tau_max; tau++) {
                    for (int nu = 0; nu <= nu_max; nu++) {
                        for (int phi = 0; phi <= phi_max; phi++) {
                            double e2 = ex2[tau] * ey2[nu] * ez2[phi];
                            if (e2 == 0.0) continue;
                            double sign = ((tau + nu + phi) & 1) ? -1.0 : 1.0;
                            val += sign * e1 * e2
                                 * hermite_r(t + tau, u + nu, v + phi, 0,
                                             alpha, PQx, PQy, PQz, F);
                        }
                    }
                }
            }
        }
    }
    return (2.0 * pow(PI, 2.5) / (p * q * sqrt(p + q))) * val;
}

static double contracted_eri(const Cgto *a, const Cgto *b,
                             const Cgto *c, const Cgto *d)
{
    double sum = 0.0;
    for (int ia = 0; ia < a->nprim; ia++) {
        double ca = a->coef[ia];
        for (int ib = 0; ib < b->nprim; ib++) {
            double cab = ca * b->coef[ib];
            for (int ic = 0; ic < c->nprim; ic++) {
                double cabc = cab * c->coef[ic];
                for (int id = 0; id < d->nprim; id++) {
                    sum += cabc * d->coef[id] * prim_eri(a, ia, b, ib, c, ic, d, id);
                }
            }
        }
    }
    return sum;
}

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
        if (off < 1e-28) break;
        for (int p = 0; p < n; p++) {
            for (int q = p + 1; q < n; q++) {
                double apq = A[p * n + q];
                if (fabs(apq) < 1e-16) continue;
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
    // Insertion-sort eigenpairs ascending.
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

static double eri_ao[NAO][NAO][NAO][NAO];
static double eri_mo[NAO][NAO][NAO][NAO];
static double tmp1[NAO][NAO][NAO][NAO];
static double tmp2[NAO][NAO][NAO][NAO];
static double cis_mat[NCIS * NCIS];
static double cis_vec[NCIS * NCIS];
static double cis_eval[NCIS];

typedef struct {
    double e_rhf;
    double e_mp2;
    double cis_e1_ev;
    double cis_e2_ev;
    double homo_ha;
} MolResult;

static MolResult solve_h2o(double r_bohr, double theta_rad)
{
    double nuc_pos[3][3], nuc_q[3];
    Cgto basis[NAO];
    build_h2o_631g(r_bohr, theta_rad, nuc_pos, nuc_q, basis);

    double e_nuc = 0.0;
    for (int a = 0; a < 3; a++) {
        for (int b = a + 1; b < 3; b++) {
            double dx = nuc_pos[a][0] - nuc_pos[b][0];
            double dy = nuc_pos[a][1] - nuc_pos[b][1];
            double dz = nuc_pos[a][2] - nuc_pos[b][2];
            e_nuc += nuc_q[a] * nuc_q[b] / sqrt(dx * dx + dy * dy + dz * dz);
        }
    }

    double S[NAO * NAO], Hcore[NAO * NAO];
    for (int i = 0; i < NAO; i++) {
        for (int j = i; j < NAO; j++) {
            double sij = 0.0, tij = 0.0, vij = 0.0;
            for (int ia = 0; ia < basis[i].nprim; ia++) {
                for (int ib = 0; ib < basis[j].nprim; ib++) {
                    double cc = basis[i].coef[ia] * basis[j].coef[ib];
                    sij += cc * prim_overlap(
                        basis[i].alpha[ia], basis[i].cx, basis[i].cy, basis[i].cz,
                        basis[i].lx, basis[i].ly, basis[i].lz,
                        basis[j].alpha[ib], basis[j].cx, basis[j].cy, basis[j].cz,
                        basis[j].lx, basis[j].ly, basis[j].lz);
                    tij += cc * prim_kinetic(
                        basis[i].alpha[ia], basis[i].cx, basis[i].cy, basis[i].cz,
                        basis[i].lx, basis[i].ly, basis[i].lz,
                        basis[j].alpha[ib], basis[j].cx, basis[j].cy, basis[j].cz,
                        basis[j].lx, basis[j].ly, basis[j].lz);
                    for (int a = 0; a < 3; a++) {
                        vij -= nuc_q[a] * cc * prim_nuc(
                            basis[i].alpha[ia], basis[i].cx, basis[i].cy, basis[i].cz,
                            basis[i].lx, basis[i].ly, basis[i].lz,
                            basis[j].alpha[ib], basis[j].cx, basis[j].cy, basis[j].cz,
                            basis[j].lx, basis[j].ly, basis[j].lz,
                            nuc_pos[a][0], nuc_pos[a][1], nuc_pos[a][2]);
                    }
                }
            }
            S[i * NAO + j] = S[j * NAO + i] = sij;
            Hcore[i * NAO + j] = Hcore[j * NAO + i] = tij + vij;
        }
    }

    // 8-fold symmetric ERI evaluation.
    for (int i = 0; i < NAO; i++) {
        for (int j = 0; j <= i; j++) {
            int ij = i * (i + 1) / 2 + j;
            for (int k = 0; k < NAO; k++) {
                for (int l = 0; l <= k; l++) {
                    int kl = k * (k + 1) / 2 + l;
                    if (ij < kl) continue;
                    double v = contracted_eri(&basis[i], &basis[j], &basis[k], &basis[l]);
                    eri_ao[i][j][k][l] = v; eri_ao[j][i][k][l] = v;
                    eri_ao[i][j][l][k] = v; eri_ao[j][i][l][k] = v;
                    eri_ao[k][l][i][j] = v; eri_ao[l][k][i][j] = v;
                    eri_ao[k][l][j][i] = v; eri_ao[l][k][j][i] = v;
                }
            }
        }
    }

    // Symmetric orthogonalizer X = S^{-1/2}.
    double Swork[NAO * NAO], Seval[NAO], Svec[NAO * NAO], X[NAO * NAO];
    memcpy(Swork, S, sizeof(S));
    jacobi_sym(NAO, Swork, Seval, Svec);
    for (int i = 0; i < NAO; i++) {
        for (int j = 0; j < NAO; j++) {
            double s = 0.0;
            for (int k = 0; k < NAO; k++) {
                s += Svec[i * NAO + k] * (1.0 / sqrt(Seval[k])) * Svec[j * NAO + k];
            }
            X[i * NAO + j] = s;
        }
    }

    // RHF SCF loop.
    double D[NAO * NAO], F[NAO * NAO], Fp[NAO * NAO], Tmat[NAO * NAO];
    double C[NAO * NAO], Cp[NAO * NAO], eps[NAO];
    memset(D, 0, sizeof(D));
    double e_elec = 0.0, e_prev = 0.0;

    for (int iter = 0; iter < 80; iter++) {
        for (int i = 0; i < NAO; i++) {
            for (int j = 0; j < NAO; j++) {
                double g = 0.0;
                for (int k = 0; k < NAO; k++) {
                    for (int l = 0; l < NAO; l++) {
                        g += D[k * NAO + l] * (2.0 * eri_ao[i][j][k][l] - eri_ao[i][k][j][l]);
                    }
                }
                F[i * NAO + j] = Hcore[i * NAO + j] + g;
            }
        }
        e_elec = 0.0;
        for (int i = 0; i < NAO; i++) {
            for (int j = 0; j < NAO; j++) {
                e_elec += D[i * NAO + j] * (Hcore[i * NAO + j] + F[i * NAO + j]);
            }
        }
        // Fp = X^T * F * X
        for (int i = 0; i < NAO; i++) {
            for (int j = 0; j < NAO; j++) {
                double s = 0.0;
                for (int k = 0; k < NAO; k++) s += F[i * NAO + k] * X[k * NAO + j];
                Tmat[i * NAO + j] = s;
            }
        }
        for (int i = 0; i < NAO; i++) {
            for (int j = 0; j < NAO; j++) {
                double s = 0.0;
                for (int k = 0; k < NAO; k++) s += X[k * NAO + i] * Tmat[k * NAO + j];
                Fp[i * NAO + j] = s;
            }
        }
        jacobi_sym(NAO, Fp, eps, Cp);
        // C = X * Cp
        for (int i = 0; i < NAO; i++) {
            for (int j = 0; j < NAO; j++) {
                double s = 0.0;
                for (int k = 0; k < NAO; k++) s += X[i * NAO + k] * Cp[k * NAO + j];
                C[i * NAO + j] = s;
            }
        }
        double max_dd = 0.0;
        for (int i = 0; i < NAO; i++) {
            for (int j = 0; j < NAO; j++) {
                double dnew = 0.0;
                for (int m = 0; m < NOCC; m++) dnew += C[i * NAO + m] * C[j * NAO + m];
                double diff = fabs(dnew - D[i * NAO + j]);
                if (diff > max_dd) max_dd = diff;
                D[i * NAO + j] = dnew;
            }
        }
        if (iter > 0 && fabs(e_elec - e_prev) < 1e-12 && max_dd < 1e-10) break;
        e_prev = e_elec;
    }

    // Four-quarter O(N^5) AO -> MO ERI transformation.
    for (int p = 0; p < NAO; p++)
        for (int j = 0; j < NAO; j++)
            for (int k = 0; k < NAO; k++)
                for (int l = 0; l < NAO; l++) {
                    double s = 0.0;
                    for (int i = 0; i < NAO; i++) s += C[i * NAO + p] * eri_ao[i][j][k][l];
                    tmp1[p][j][k][l] = s;
                }
    for (int p = 0; p < NAO; p++)
        for (int q = 0; q < NAO; q++)
            for (int k = 0; k < NAO; k++)
                for (int l = 0; l < NAO; l++) {
                    double s = 0.0;
                    for (int j = 0; j < NAO; j++) s += C[j * NAO + q] * tmp1[p][j][k][l];
                    tmp2[p][q][k][l] = s;
                }
    for (int p = 0; p < NAO; p++)
        for (int q = 0; q < NAO; q++)
            for (int r = 0; r < NAO; r++)
                for (int l = 0; l < NAO; l++) {
                    double s = 0.0;
                    for (int k = 0; k < NAO; k++) s += C[k * NAO + r] * tmp2[p][q][k][l];
                    tmp1[p][q][r][l] = s;
                }
    for (int p = 0; p < NAO; p++)
        for (int q = 0; q < NAO; q++)
            for (int r = 0; r < NAO; r++)
                for (int s = 0; s < NAO; s++) {
                    double sum = 0.0;
                    for (int l = 0; l < NAO; l++) sum += C[l * NAO + s] * tmp1[p][q][r][l];
                    eri_mo[p][q][r][s] = sum;
                }

    // Closed-shell MP2 correlation energy.
    double e_mp2 = 0.0;
    for (int i = 0; i < NOCC; i++) {
        for (int j = 0; j < NOCC; j++) {
            for (int a = NOCC; a < NAO; a++) {
                for (int b = NOCC; b < NAO; b++) {
                    double iajb = eri_mo[i][a][j][b];
                    double ibja = eri_mo[i][b][j][a];
                    e_mp2 += iajb * (2.0 * iajb - ibja) / (eps[i] + eps[j] - eps[a] - eps[b]);
                }
            }
        }
    }

    // Singlet CIS Hamiltonian (40x40): A_{ia,jb} = (eps_a - eps_i) d_ij d_ab + 2(ia|jb) - (ij|ab).
    for (int i = 0; i < NOCC; i++) {
        for (int a = 0; a < NVIRT; a++) {
            int row = i * NVIRT + a;
            for (int j = 0; j < NOCC; j++) {
                for (int b = 0; b < NVIRT; b++) {
                    int col = j * NVIRT + b;
                    double val = 2.0 * eri_mo[i][a + NOCC][j][b + NOCC]
                               - eri_mo[i][j][a + NOCC][b + NOCC];
                    if (i == j && a == b) val += eps[a + NOCC] - eps[i];
                    cis_mat[row * NCIS + col] = val;
                }
            }
        }
    }
    jacobi_sym(NCIS, cis_mat, cis_eval, cis_vec);

    MolResult res;
    res.e_rhf = e_elec + e_nuc;
    res.e_mp2 = e_mp2;
    res.cis_e1_ev = cis_eval[0] * HA_TO_EV;
    res.cis_e2_ev = cis_eval[1] * HA_TO_EV;
    res.homo_ha = eps[NOCC - 1];
    return res;
}

int main(void)
{
    volatile double dr0 = 0.0;
    double r_eq = (0.9572 + dr0) * ANG_TO_BOHR;
    double theta_eq = 104.52 * (PI / 180.0);

    double t0 = bench_ms();
    MolResult eq = { 0 };
    double scan_sum = 0.0;
    for (int s = 0; s < N_SCAN; s++) {
        double r = r_eq + 0.02 * (double)s;
        MolResult m = solve_h2o(r, theta_eq);
        if (s == 0) eq = m;
        scan_sum += m.e_rhf + m.e_mp2;
    }
    double t1 = bench_ms();

    printf("h2o_rhf 6-31G x %d pts E_rhf=%.6f E_mp2=%.6f CIS1=%.3feV CIS2=%.3feV in %.2f ms\n",
           N_SCAN, eq.e_rhf, eq.e_mp2, eq.cis_e1_ev, eq.cis_e2_ev, t1 - t0);

    // Reference 6-31G H2O values at r_OH=0.9572 A, theta=104.52 deg:
    // E_RHF ~ -75.9839 Ha, E_MP2 ~ -0.134 Ha, HOMO ~ -0.495 Ha,
    // lowest singlet CIS vertical excitation ~ 8.5-9.5 eV.
    if (fabs(eq.e_rhf - (-75.9839)) > 0.005
        || fabs(eq.e_mp2 - (-0.134)) > 0.015
        || eq.cis_e1_ev < 7.0 || eq.cis_e1_ev > 11.5
        || eq.cis_e2_ev <= eq.cis_e1_ev
        || scan_sum >= 0.0) {
        printf("WRONG: E_rhf=%.9f E_mp2=%.9f HOMO=%.6f CIS1=%.4f CIS2=%.4f\n",
               eq.e_rhf, eq.e_mp2, eq.homo_ha, eq.cis_e1_ev, eq.cis_e2_ev);
        return 1;
    }
    return 0;
}
