module rk_implicit;

extern fn double sqrt(double x);
extern fn double fabs(double x);
extern fn double hypot(double x, double y);

const double TWO_PI = 6.283185307179586476925286766559;
// 4-stage Gauss-Legendre (order 8) Butcher tableau.
const double[4] GL4_B = {
    1.73927422568726925e-01,
    3.26072577431273047e-01,
    3.26072577431273047e-01,
    1.73927422568726925e-01,
};

const double[4][4] GL4_A = {
    { 8.69637112843634624e-02, -2.66041800849987943e-02, 1.26274626894047250e-02, -3.55514968579568333e-03 },
    { 1.88118117499868065e-01,  1.63036288715636524e-01, -2.78804286024708949e-02,  6.73550059453815585e-03 },
    { 1.67191921974188779e-01,  3.53953006033743967e-01,  1.63036288715636524e-01, -1.41906949311411436e-02 },
    { 1.77482572254522603e-01,  3.13445114741868369e-01,  3.52676757516271866e-01,  8.69637112843634624e-02 },
};

fn void kepler_rhs(double* s, double* ds)
{
    double r2 = s[0] * s[0] + s[1] * s[1];
    double inv_r3 = 1.0 / (r2 * sqrt(r2));
    ds[0] = s[2];
    ds[1] = s[3];
    ds[2] = -s[0] * inv_r3;
    ds[3] = -s[1] * inv_r3;
}

fn void rk4_step(double* s, double h)
{
    double[4] k1, k2, k3, k4, tmp;
    double h2 = 0.5 * h;
    double h6 = h / 6.0;

    kepler_rhs(s, &k1[0]);
    for (int d = 0; d < 4; d++) tmp[d] = s[d] + h2 * k1[d];
    kepler_rhs(&tmp[0], &k2[0]);
    for (int d = 0; d < 4; d++) tmp[d] = s[d] + h2 * k2[d];
    kepler_rhs(&tmp[0], &k3[0]);
    for (int d = 0; d < 4; d++) tmp[d] = s[d] + h * k3[d];
    kepler_rhs(&tmp[0], &k4[0]);

    for (int d = 0; d < 4; d++)
    {
        s[d] += h6 * (k1[d] + 2.0 * k2[d] + 2.0 * k3[d] + k4[d]);
    }
}

fn void rk8_step(double* s, double h)
{
    double[4][4] k;
    double[4] f0;
    kepler_rhs(s, &f0[0]);
    for (int i = 0; i < 4; i++) k[i] = f0;
    for (int it = 0; it < 32; it++)
    {
        double max_diff = 0;
        for (int i = 0; i < 4; i++)
        {
            double[4] stage, next_k;
            for (int d = 0; d < 4; d++)
            {
                stage[d] = s[d] + h * (GL4_A[i][0] * k[0][d] + GL4_A[i][1] * k[1][d]
                                     + GL4_A[i][2] * k[2][d] + GL4_A[i][3] * k[3][d]);
            }
            kepler_rhs(&stage[0], &next_k[0]);
            for (int d = 0; d < 4; d++)
            {
                double diff = fabs(next_k[d] - k[i][d]);
                if (diff > max_diff) max_diff = diff;
                k[i][d] = next_k[d];
            }
        }
        if (max_diff < 1e-14) break;
    }
    for (int d = 0; d < 4; d++)
    {
        s[d] += h * (GL4_B[0] * k[0][d] + GL4_B[1] * k[1][d]
                   + GL4_B[2] * k[2][d] + GL4_B[3] * k[3][d]);
    }
}

fn double energy(double* s)
{
    double r = sqrt(s[0] * s[0] + s[1] * s[1]);
    return 0.5 * (s[2] * s[2] + s[3] * s[3]) - 1.0 / r;
}

fn double bench(int orbits) @export("bench")
{
    double[4] s4 = { 0.4, 0.0, 0.0, 2.0 };
    double[4] s8 = s4;
    for (int i = 0; i < orbits * 2000; i++) rk4_step(&s4[0], TWO_PI / 2000);
    for (int i = 0; i < orbits * 200; i++) rk8_step(&s8[0], TWO_PI / 200);
    double l8 = s8[0] * s8[3] - s8[1] * s8[2];
    double err4 = hypot(s4[0] - 0.4, s4[1]);
    double err8 = hypot(s8[0] - 0.4, s8[1]);
    if (err4 > 1e-3 || fabs(energy(&s4[0]) + 0.5) > 1e-6 ||
        err8 > 1e-8 || fabs(energy(&s8[0]) + 0.5) > 1e-12 || fabs(l8 - 0.8) > 1e-12) return -1;
    return err4 + err8;
}
