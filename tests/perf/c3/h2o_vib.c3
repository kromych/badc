module h2o_vib;

extern fn double sqrt(double x);
extern fn double fabs(double x);
extern fn double sin(double x);
extern fn double cos(double x);

const int N1 = 10;
const int N2 = 10;
const int N3 = 10;
const int NDVR = N1 * N2 * N3;
const int NLANCZOS = 90;

// H2O harmonic frequencies (cm^-1).
const double W1 = 3832.17;
const double W2 = 1648.47;
const double W3 = 3942.53;

// Cubic and quartic anharmonic force constants (cm^-1, C2v symmetry:
// only even powers of q3 appear; values from Hoy-Mills-Strey / H2O force field).
const double PHI_111 = -309.5;
const double PHI_112 = 36.0;
const double PHI_122 = 155.0;
const double PHI_222 = -62.0;
const double PHI_133 = -922.0;
const double PHI_233 = 142.0;

const double PHI_1111 = 35.0;
const double PHI_2222 = 12.0;
const double PHI_3333 = 38.0;
const double PHI_1122 = -22.0;
const double PHI_1133 = 95.0;
const double PHI_2233 = -24.0;

// Cyclic Jacobi symmetric eigensolver (ascending eigenvalues).
fn void jacobi_sym(int n, double* matrix, double* evals, double* evecs)
{
    for (int i = 0; i < n; i++)
    {
        for (int j = 0; j < n; j++)
        {
            evecs[i * n + j] = (i == j) ? 1.0 : 0.0;
        }
    }
    for (int sweep = 0; sweep < 60; sweep++)
    {
        double off = 0.0;
        for (int p = 0; p < n; p++)
        {
            for (int q = p + 1; q < n; q++)
            {
                double apq = matrix[p * n + q];
                off += apq * apq;
            }
        }
        if (off < 1e-24) break;
        for (int p = 0; p < n; p++)
        {
            for (int q = p + 1; q < n; q++)
            {
                double apq = matrix[p * n + q];
                if (fabs(apq) < 1e-15) continue;
                double app = matrix[p * n + p];
                double aqq = matrix[q * n + q];
                double tau = (aqq - app) / (2.0 * apq);
                double t = (tau >= 0.0)
                    ? 1.0 / (tau + sqrt(1.0 + tau * tau))
                    : -1.0 / (-tau + sqrt(1.0 + tau * tau));
                double c = 1.0 / sqrt(1.0 + t * t);
                double s = t * c;
                matrix[p * n + p] = app - t * apq;
                matrix[q * n + q] = aqq + t * apq;
                matrix[p * n + q] = 0.0;
                matrix[q * n + p] = 0.0;
                for (int r = 0; r < n; r++)
                {
                    if (r != p && r != q)
                    {
                        double arp = matrix[r * n + p];
                        double arq = matrix[r * n + q];
                        matrix[r * n + p] = c * arp - s * arq;
                        matrix[p * n + r] = matrix[r * n + p];
                        matrix[r * n + q] = s * arp + c * arq;
                        matrix[q * n + r] = matrix[r * n + q];
                    }
                    double vrp = evecs[r * n + p];
                    double vrq = evecs[r * n + q];
                    evecs[r * n + p] = c * vrp - s * vrq;
                    evecs[r * n + q] = s * vrp + c * vrq;
                }
            }
        }
    }
    for (int i = 0; i < n; i++) evals[i] = matrix[i * n + i];
    for (int i = 0; i < n; i++)
    {
        int best = i;
        for (int j = i + 1; j < n; j++)
        {
            if (evals[j] < evals[best]) best = j;
        }
        if (best != i)
        {
            double tmp = evals[i];
            evals[i] = evals[best];
            evals[best] = tmp;
            for (int r = 0; r < n; r++)
            {
                double tv = evecs[r * n + i];
                evecs[r * n + i] = evecs[r * n + best];
                evecs[r * n + best] = tv;
            }
        }
    }
}

// Build 1D Gauss-Hermite DVR grid points `q[0..n]` and kinetic matrix `t_dvr[n*n]`
// for H_0 = (omega/2) * (-d^2/dq^2 + q^2), where t_dvr = eig^T * T_ho * eig.
fn void build_ho_dvr(int n, double omega, double* q_pts, double* t_dvr)
{
    double[N1 * N1] pos;
    double[N1 * N1] eig;

    // Position operator in the 1D harmonic-oscillator FBR: <m|q|m+1> = sqrt((m+1)/2).
    for (int m = 0; m < n - 1; m++)
    {
        double v = sqrt(0.5 * (double)(m + 1));
        pos[m * n + (m + 1)] = v;
        pos[(m + 1) * n + m] = v;
    }
    jacobi_sym(n, &pos[0], q_pts, &eig[0]);

    // kinetic[m, k] = (omega/2) * (<m|-d^2/dq^2|k>)
    //             = (omega/2) * ((m + 0.5) d_{m,k} - 0.5 sqrt((m+1)(m+2)) d_{m+2,k} - ...)
    double[N1 * N1] kinetic;
    double[N1 * N1] tmp;

    for (int m = 0; m < n; m++)
    {
        kinetic[m * n + m] = 0.5 * omega * ((double)m + 0.5);
        if (m + 2 < n)
        {
            double off = -0.25 * omega * sqrt((double)((m + 1) * (m + 2)));
            kinetic[m * n + (m + 2)] = off;
            kinetic[(m + 2) * n + m] = off;
        }
    }
    // t_dvr = eig^T * kinetic * eig
    for (int i = 0; i < n; i++)
    {
        for (int j = 0; j < n; j++)
        {
            double s = 0.0;
            for (int k = 0; k < n; k++) s += kinetic[i * n + k] * eig[k * n + j];
            tmp[i * n + j] = s;
        }
    }
    for (int i = 0; i < n; i++)
    {
        for (int j = 0; j < n; j++)
        {
            double s = 0.0;
            for (int k = 0; k < n; k++) s += eig[k * n + i] * tmp[k * n + j];
            t_dvr[i * n + j] = s;
        }
    }
}

double[N1 * N1] t1;
double[N2 * N2] t2;
double[N3 * N3] t3;
double[N1] q1_pts;
double[N2] q2_pts;
double[N3] q3_pts;
double[NDVR] potential;
double[NDVR][NLANCZOS] lanczos;
double[NLANCZOS * NLANCZOS] tridiag;
double[NLANCZOS * NLANCZOS] tri_vec;
double[NLANCZOS] tri_eval;

fn void build_potential(double w1_shift)
{
    for (int i = 0; i < N1; i++)
    {
        double q1 = q1_pts[i];
        double q1_2 = q1 * q1;
        double q1_3 = q1_2 * q1;
        double q1_4 = q1_2 * q1_2;
        for (int j = 0; j < N2; j++)
        {
            double q2 = q2_pts[j];
            double q2_2 = q2 * q2;
            double q2_3 = q2_2 * q2;
            double q2_4 = q2_2 * q2_2;
            for (int k = 0; k < N3; k++)
            {
                double q3 = q3_pts[k];
                double q3_2 = q3 * q3;
                double q3_4 = q3_2 * q3_2;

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
                potential[(i * N2 + j) * N3 + k] = v_harm + v_cub + v_quar + v_wall;
            }
        }
    }
}

// Matrix-free 3D DVR Hamiltonian application: output = H * source.
fn void apply_h(double* source, double* output)
{
    // Diagonal potential contribution.
    for (int idx = 0; idx < NDVR; idx++)
    {
        output[idx] = potential[idx] * source[idx];
    }
    // Mode 1 kinetic contraction: sum_ip t1[i, ip] * source[ip, j, k]
    for (int i = 0; i < N1; i++)
    {
        for (int ip = 0; ip < N1; ip++)
        {
            double t = t1[i * N1 + ip];
            double* src = &source[ip * (N2 * N3)];
            double* dst = &output[i * (N2 * N3)];
            for (int jk = 0; jk < N2 * N3; jk++)
            {
                dst[jk] += t * src[jk];
            }
        }
    }
    // Mode 2 kinetic contraction: sum_jp t2[j, jp] * source[i, jp, k]
    for (int i = 0; i < N1; i++)
    {
        for (int j = 0; j < N2; j++)
        {
            double* dst = &output[(i * N2 + j) * N3];
            for (int jp = 0; jp < N2; jp++)
            {
                double t = t2[j * N2 + jp];
                double* src = &source[(i * N2 + jp) * N3];
                for (int k = 0; k < N3; k++)
                {
                    dst[k] += t * src[k];
                }
            }
        }
    }
    // Mode 3 kinetic contraction: sum_kp t3[k, kp] * source[i, j, kp]
    for (int ij = 0; ij < N1 * N2; ij++)
    {
        double* src = &source[ij * N3];
        double* dst = &output[ij * N3];
        for (int k = 0; k < N3; k++)
        {
            double s = 0.0;
            double* row = &t3[k * N3];
            for (int kp = 0; kp < N3; kp++)
            {
                s += row[kp] * src[kp];
            }
            dst[k] += s;
        }
    }
}

fn void solve_lanczos(double* levels)
{
    // Deterministic non-symmetric seed vector spanning all C2v irreps.
    double norm2 = 0.0;
    for (int i = 0; i < NDVR; i++)
    {
        double v = sin(0.37 * (double)(i + 1)) + 0.5 * cos(0.71 * (double)(i + 1));
        lanczos[0][i] = v;
        norm2 += v * v;
    }
    double inv_n = 1.0 / sqrt(norm2);
    for (int i = 0; i < NDVR; i++) lanczos[0][i] *= inv_n;

    double[NLANCZOS] alpha;
    double[NLANCZOS] beta;
    double[NDVR] w;

    for (int m = 0; m < NLANCZOS; m++)
    {
        apply_h(&lanczos[m][0], &w[0]);
        double a = 0.0;
        for (int i = 0; i < NDVR; i++) a += lanczos[m][i] * w[i];
        alpha[m] = a;

        // Full two-pass Gram-Schmidt reorthogonalization for machine-precision Ritz values.
        for (int pass = 0; pass < 2; pass++)
        {
            for (int j = 0; j <= m; j++)
            {
                double dot = 0.0;
                double* qj = &lanczos[j][0];
                for (int i = 0; i < NDVR; i++) dot += qj[i] * w[i];
                for (int i = 0; i < NDVR; i++) w[i] -= dot * qj[i];
            }
        }

        double b2 = 0.0;
        for (int i = 0; i < NDVR; i++) b2 += w[i] * w[i];
        double b = sqrt(b2);
        beta[m] = b;
        if (m + 1 < NLANCZOS)
        {
            double inv_b = (b > 1e-14) ? (1.0 / b) : 0.0;
            for (int i = 0; i < NDVR; i++) lanczos[m + 1][i] = w[i] * inv_b;
        }
    }

    tridiag = {};
    for (int m = 0; m < NLANCZOS; m++)
    {
        tridiag[m * NLANCZOS + m] = alpha[m];
        if (m + 1 < NLANCZOS)
        {
            tridiag[m * NLANCZOS + (m + 1)] = beta[m];
            tridiag[(m + 1) * NLANCZOS + m] = beta[m];
        }
    }
    jacobi_sym(NLANCZOS, &tridiag[0], &tri_eval[0], &tri_vec[0]);
    for (int k = 0; k < 6; k++) levels[k] = tri_eval[k];
}

fn double bench(int reps) @export("bench")
{
    build_ho_dvr(N1, W1, &q1_pts[0], &t1[0]);
    build_ho_dvr(N2, W2, &q2_pts[0], &t2[0]);
    build_ho_dvr(N3, W3, &q3_pts[0], &t3[0]);
    build_potential(0);
    double[6] levels;
    double checksum = 0;
    for (int r = 0; r < reps; r++)
    {
        solve_lanczos(&levels[0]);
        checksum += levels[0] + levels[1] + levels[3] + levels[4];
    }
    double zpe = levels[0];
    double nu2 = levels[1] - zpe;
    double nu2_2 = levels[2] - zpe;
    double nu1 = levels[3] - zpe;
    double nu3 = levels[4] - zpe;
    if (zpe < 4400 || zpe > 4900 || nu2 < 1450 || nu2 > 1750 ||
        nu2_2 <= nu2 || nu1 <= nu2_2 || nu3 <= nu1 || nu1 < 3400 || nu1 > 3950 ||
        nu3 < 3500 || nu3 > 4050 || checksum <= 0) return -1;
    return zpe + nu2 + nu2_2 + nu1 + nu3;
}
