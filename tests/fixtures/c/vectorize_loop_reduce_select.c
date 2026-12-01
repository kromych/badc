// Counted-loop vectorization of associative integer reductions, ordered
// IEEE-754 floating-point reductions with int-to-double index chains,
// signed/unsigned Select blends, and vector induction-variable step phis.

__attribute__((noinline)) int sum_i32(const int *a, int n, int init) {
    int s = init;
    for (int i = 0; i < n; i++) {
        s += a[i];
    }
    return s;
}

__attribute__((noinline)) unsigned int xor_u32(
    const unsigned int *a,
    int n,
    unsigned int init
) {
    unsigned int s = init;
    for (int i = 0; i < n; i++) {
        s ^= a[i];
    }
    return s;
}

__attribute__((noinline)) double ordered_row_f64(const double *u, int i, int n) {
    double sum = 0.0;
    for (int j = 0; j < n; j++) {
        sum += u[j] / (double)(((i + j) * (i + j + 1)) / 2 + i + 1);
    }
    return sum;
}

__attribute__((noinline)) void blend_gt_s32(
    int *restrict out,
    const int *restrict a,
    const int *restrict b,
    const int *restrict x,
    const int *restrict y,
    int n
) {
    for (int i = 0; i < n; i++) {
        int xv = x[i];
        int yv = y[i];
        out[i] = a[i] > b[i] ? xv : yv;
    }
}

__attribute__((noinline)) void blend_hi_u32(
    unsigned int *restrict out,
    const unsigned int *restrict a,
    const unsigned int *restrict b,
    const unsigned int *restrict x,
    const unsigned int *restrict y,
    int n
) {
    for (int i = 0; i < n; i++) {
        unsigned int xv = x[i];
        unsigned int yv = y[i];
        out[i] = a[i] > b[i] ? xv : yv;
    }
}

__attribute__((noinline)) void iv_affine_i32(int *restrict out, int lo, int hi) {
    for (int i = lo; i < hi; i++) {
        out[i - lo] = i * 5 + 11;
    }
}

int main(void) {
    int ia[68];
    unsigned int ua[68];
    for (int k = 0; k < 68; k++) {
        ia[k] = (k * 19) - 400;
        ua[k] = 0x9E3779B9u * (unsigned int)(k + 1);
    }
    int lens[8] = { -3, 0, 1, 4, 7, 8, 33, 65 };
    for (int t = 0; t < 8; t++) {
        int n = lens[t];
        int exp_s = 17;
        unsigned int exp_x = 0xCAFEBABEu;
        for (volatile int i = 0; i < n; i++) {
            exp_s += ia[i];
            exp_x ^= ua[i];
        }
        if (sum_i32(ia, n, 17) != exp_s) return 10;
        if (xor_u32(ua, n, 0xCAFEBABEu) != exp_x) return 11;
    }

    double u[37];
    for (int j = 0; j < 37; j++) {
        u[j] = 1.0 + (double)(j % 5) * 0.25;
    }
    for (int row = 0; row < 4; row++) {
        double exp = 0.0;
        for (volatile int j = 0; j < 37; j++) {
            int jj = j;
            exp += u[jj] / (double)(((row + jj) * (row + jj + 1)) / 2 + row + 1);
        }
        // Ordered IEEE-754 fold must match the scalar loop bit-for-bit.
        if (ordered_row_f64(u, row, 37) != exp) return 20;
    }

    int s_out[37], s_x[37], s_y[37];
    unsigned int u_out[37], u_a[37], u_b[37], u_x[37], u_y[37];
    for (int k = 0; k < 37; k++) {
        s_x[k] = 1000 + k;
        s_y[k] = -1000 - k;
        u_a[k] = (k & 1) ? (0x80000000u + (unsigned int)k) : (unsigned int)k;
        u_b[k] = 50u;
        u_x[k] = 0x11110000u + (unsigned int)k;
        u_y[k] = 0x22220000u + (unsigned int)k;
    }
    blend_gt_s32(s_out, ia, ia + 3, s_x, s_y, 37);
    blend_hi_u32(u_out, u_a, u_b, u_x, u_y, 37);
    for (volatile int k = 0; k < 37; k++) {
        if (s_out[k] != (ia[k] > ia[k + 3] ? s_x[k] : s_y[k])) return 30;
        if (u_out[k] != (u_a[k] > u_b[k] ? u_x[k] : u_y[k])) return 31;
    }

    int iv0[35], ivn[35];
    iv_affine_i32(iv0, 0, 35);
    iv_affine_i32(ivn, -9, 26);
    for (volatile int k = 0; k < 35; k++) {
        if (iv0[k] != k * 5 + 11) return 40;
        if (ivn[k] != (k - 9) * 5 + 11) return 41;
    }

    return 0;
}
