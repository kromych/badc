module dgemm;

const int N = 360;
double[N * N] a;
double[N * N] b;
double[N * N] c;

fn void multiply(int n, double* x, double* y, double* z)
{
    for (int j = 0; j < n; j++)
    {
        for (int i = 0; i < n; i++) z[i + j * n] = 0;
        for (int k = 0; k < n; k++)
        {
            double scale = y[k + j * n];
            for (int i = 0; i < n; i++) z[i + j * n] += scale * x[i + k * n];
        }
    }
}

fn double bench(int reps) @export("bench")
{
    for (int j = 0; j < N; j++)
    {
        for (int i = 0; i < N; i++)
        {
            a[i + j * N] = (double)((17 * i + 37 * j + 3 * i * j) % 251 - 125) / 128.0;
            b[i + j * N] = (double)((47 * i + 13 * j + 5 * i * j) % 257 - 128) / 128.0;
        }
    }

    double total = 0;
    for (int r = 0; r < reps; r++)
    {
        for (int i = 0; i < N; i++) b[i + i * N] += 1.0 / 128.0;
        multiply(N, &a[0], &b[0], &c[0]);
        double sum = 0;
        for (int j = 0; j < N; j++)
        {
            for (int i = 0; i < N; i++)
            {
                sum += c[i + j * N] * (double)((i % 7 + 1) * (j % 11 + 1));
            }
        }
        if (sum * 16384.0 != -233852579.0 - 281295.0 * (double)(r + 1)) return -1.0;
        total += sum;
    }
    return total;
}
