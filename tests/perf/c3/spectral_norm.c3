module spectral_norm;

extern fn double sqrt(double x);
double[2000] u;
double[2000] v;
double[2000] tmp;

fn double element(int i, int j)
{
    return 1.0 / (double)((i + j) * (i + j + 1) / 2 + i + 1);
}

fn void mul_ata(double* x, double* y, int n)
{
    for (int i = 0; i < n; i++)
    {
        double sum = 0;
        for (int j = 0; j < n; j++) sum += element(i, j) * x[j];
        tmp[i] = sum;
    }
    for (int i = 0; i < n; i++)
    {
        double sum = 0;
        for (int j = 0; j < n; j++) sum += element(j, i) * tmp[j];
        y[i] = sum;
    }
}

fn double bench(int n) @export("bench")
{
    for (int i = 0; i < n; i++) u[i] = 1;
    for (int k = 0; k < 10; k++)
    {
        mul_ata(&u[0], &v[0], n);
        mul_ata(&v[0], &u[0], n);
    }
    double uv = 0;
    double vv = 0;
    for (int i = 0; i < n; i++)
    {
        uv += u[i] * v[i];
        vv += v[i] * v[i];
    }
    return sqrt(uv / vv);
}
