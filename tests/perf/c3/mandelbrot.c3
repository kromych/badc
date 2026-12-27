module mandelbrot;

char[2000 * 250] bitmap;

fn uint bounded(double cr, double ci)
{
    double zr, zi, zr2, zi2;
    for (int k = 0; k < 50; k++)
    {
        double zri = zr * zi;
        zi = zri + zri + ci;
        zr = zr2 - zi2 + cr;
        zr2 = zr * zr;
        zi2 = zi * zi;
        if (zr2 + zi2 > 4.0) return 0;
    }
    return 1;
}

fn double bench(int n) @export("bench")
{
    int stride = (n + 7) / 8;
    for (int y = 0; y < n; y++)
    {
        double ci = 2.0 * (double)y / (double)n - 1.0;
        char* row = &bitmap[y * stride];
        uint bits = 0;
        for (int x = 0; x < n; x++)
        {
            double cr = 2.0 * (double)x / (double)n - 1.5;
            bits = (bits << 1) | bounded(cr, ci);
            if ((x & 7) == 7)
            {
                row[x >> 3] = (char)bits;
                bits = 0;
            }
        }
        if ((n & 7) != 0) row[n >> 3] = (char)(bits << (8 - (n & 7)));
    }

    uint hash = 2166136261u;
    long pixels = 0;
    for (int i = 0; i < stride * n; i++)
    {
        hash = (hash ^ bitmap[i]) * 16777619u;
        for (uint b = bitmap[i]; b != 0; b &= b - 1) pixels++;
    }
    if (pixels != 1588053) return -1;
    return (double)hash;
}
