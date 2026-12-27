module stencil;

const int N = 640;
double[N][N] u;
double[N][N] v;

fn double bench(int steps) @export("bench")
{
    for (int y = 0; y < N; y++)
    {
        for (int x = 0; x < N; x++)
        {
            u[y][x] = (double)((17 * x + 23 * y + x * y) % 251) / 256.0;
        }
    }

    for (int step = 0; step < steps; step++)
    {
        for (int y = 1; y < N - 1; y++)
        {
            for (int x = 1; x < N - 1; x++)
            {
                v[y][x] = 0.5 * u[y][x] + 0.125 * (u[y][x - 1] + u[y][x + 1]
                                                   + u[y - 1][x] + u[y + 1][x]);
            }
        }
        for (int y = 1; y < N - 1; y++)
        {
            for (int x = 1; x < N - 1; x++) u[y][x] = v[y][x];
        }
    }

    double sum = 0;
    for (int y = 0; y < N; y++)
    {
        for (int x = 0; x < N; x++) sum += u[y][x] * (double)(1 + (x + 3 * y) % 13);
    }
    return sum;
}
