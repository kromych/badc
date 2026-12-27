// Share the destination across columns, a neighbor across iterations,
// and an indexed address with the multiply that consumes the load.
#pragma STDC FP_CONTRACT OFF
#define NOINLINE __attribute__((noinline))

NOINLINE void columns(double *dst, const double *src, const double *scale, int m, int k) {
    for (int j = 0, left = k; left > 0; ++j, --left) {
        double x = scale[j];
        for (int i = 0, n = m; n > 0; ++i, --n)
            dst[i] += x * src[32*j+i];
    }
}

NOINLINE void neighbors(double *dst, const double *src, int n) {
    for (int i = 0; i < n; ++i)
        dst[i] = src[i] + src[i+2] + src[i+1] + src[i+3];
}

NOINLINE void pair(double *dst, const double *a, const double *b, double x, double y, int n) {
    for (int i = 0; i < n; ++i) {
        double r = b[i];
        double t = x * a[i];
        dst[i] = (dst[i] + t) + y * r;
    }
}

int main(void) {
    double src[96], dst[32] = {0}, scale[3] = {1, -2, 3};
    for (int i = 0; i < 96; ++i) src[i] = i + 1;
    columns(dst, src, scale, 32, 3);
    if (dst[0] != 130 || dst[31] != 192) return 1;

    // The first update changes the next coefficient from zero to two.
    dst[0] = 1;
    dst[1] = 0;
    columns(dst, src, dst, 32, 2);
    if (dst[0] != 68 || dst[1] != 70) return 2;

    neighbors(dst, src, 32);
    if (dst[0] != 10 || dst[31] != 134) return 3;
    pair(dst, src, src + 32, 1, -1, 32);
    if (dst[0] != -22 || dst[31] != 102) return 4;
    return 0;
}
