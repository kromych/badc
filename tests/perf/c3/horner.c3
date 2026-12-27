module horner;

const int COUNT = 4096;
double[16] coef;
double[COUNT] xs;

fn double horner(double* c, double x)
{
    return c[0] + x * (c[1] + x * (c[2] + x * (c[3] + x * (c[4] + x * (c[5] + x * (c[6]
         + x * (c[7] + x * (c[8] + x * (c[9] + x * (c[10] + x * (c[11] + x * (c[12]
         + x * (c[13] + x * (c[14] + x * c[15]))))))))))))));
}

fn double estrin(double* c, double x)
{
    double x2 = x * x;
    double x4 = x2 * x2;
    double x8 = x4 * x4;
    double p0 = c[0] + c[1] * x;
    double p1 = c[2] + c[3] * x;
    double p2 = c[4] + c[5] * x;
    double p3 = c[6] + c[7] * x;
    double p4 = c[8] + c[9] * x;
    double p5 = c[10] + c[11] * x;
    double p6 = c[12] + c[13] * x;
    double p7 = c[14] + c[15] * x;
    double q0 = p0 + p1 * x2;
    double q1 = p2 + p3 * x2;
    double q2 = p4 + p5 * x2;
    double q3 = p6 + p7 * x2;
    double r0 = q0 + q1 * x4;
    double r1 = q2 + q3 * x4;
    return r0 + r1 * x8;
}

fn double bench(int reps) @export("bench")
{
    coef[0] = 1.0;
    for (int k = 1; k <= 15; k++) coef[k] = coef[k - 1] / (double)k;
    for (int i = 0; i < COUNT; i++) xs[i] = ((double)i + 0.5) / COUNT - 0.5;
    double h_sum = 0;
    for (int r = 0; r < reps; r++)
    {
        for (int i = 0; i < COUNT; i++) h_sum += horner(&coef[0], xs[i]);
    }
    double e_sum = 0;
    for (int r = 0; r < reps; r++)
    {
        for (int i = 0; i < COUNT; i++) e_sum += estrin(&coef[0], xs[i]);
    }
    return h_sum + e_sum;
}
