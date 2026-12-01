// Counted-loop vectorization across unit-stride arrays, runtime overlap checks,
// signed power-of-two division, IV width casts, and restrict provenance rules.

#include <stdint.h>

__attribute__((noinline)) void add_f32_restrict(
    float *restrict a,
    const float *restrict b,
    const float *restrict c,
    int n
) {
    for (int i = 0; i < n; i++) {
        a[i] = b[i] + c[i];
    }
}

__attribute__((noinline)) void scale_bias_f64_may_alias(
    double *dst,
    const double *src,
    double scale,
    double bias,
    int n
) {
    for (int i = 0; i < n; i++) {
        dst[i] = src[i] * scale + bias;
    }
}

__attribute__((noinline)) void sdiv_pow2_i32(
    int *restrict q4,
    int *restrict r8,
    const int *restrict in,
    int n
) {
    for (int i = 0; i < n; i++) {
        q4[i] = in[i] / 4;
        r8[i] = in[i] % 8;
    }
}

__attribute__((noinline)) void header_iv_extend(
    int *restrict out,
    const int *restrict a,
    int bound
) {
    for (long iv = 0; (int)iv < bound; iv++) {
        out[iv] = a[iv] + (int)iv;
    }
}

__attribute__((noinline)) void zext_iv_high_bits(
    int *restrict out,
    const int *restrict in
) {
    for (uint64_t i = 0x100000000ULL; i < 0x100000010ULL; i++) {
        uint32_t idx = (uint32_t)i;
        out[idx] = in[idx] + 3;
    }
}

__attribute__((noinline)) void i32_cast_cond_wrap(int *restrict a, int bound) {
    for (uint64_t iv = 0x7ffffff0ULL; (int32_t)iv != bound; iv++) {
        a[iv - 0x7ffffff0ULL] = 7;
    }
}

__attribute__((noinline)) void cmp32_long_bound(int *restrict a, long b) {
    for (int i = 0; i < (int)b; i++) {
        a[i] = 99;
    }
}

__attribute__((noinline)) int non_restrict_fn_proto_dim(
    int a[sizeof(void (*)(int *restrict p))],
    int *b
) {
    a[0] = 1;
    b[0] = 2;
    return a[0];
}

__attribute__((noinline)) int restrict_canceled_term(
    int *restrict p,
    int *g,
    uintptr_t zero
) {
    uintptr_t g_val = (uintptr_t)g | zero;
    uintptr_t p_val = (uintptr_t)p | zero;
    int *alias_g = (int *)((uintptr_t)p + (g_val - p_val));
    g[0] = 1;
    *alias_g = 2;
    return g[0];
}

__attribute__((noinline)) int restrict_phi_based_on(
    int *restrict p,
    int *q,
    int *side
) {
    int d = 0;
    if (q + 2 == p) {
        *side = 1;
        d = 2;
    }
    q[d] = 1;
    *p = 2;
    return q[d];
}

int g_overlap_buf[48];

__attribute__((noinline)) void global_overlap_i32(void) {
    for (int i = 0; i < 32; i++) {
        g_overlap_buf[i + 2] = g_overlap_buf[i] + 1;
    }
}

__attribute__((noinline)) void global_step4_i32(void) {
    for (int i = 0; i < 32; i++) {
        g_overlap_buf[i + 4] = g_overlap_buf[i] + 3;
    }
}

__attribute__((noinline)) int scratch_flip_i32(int n) {
    int perm[16], perm1[16];
    for (int i = 0; i < n; i++) perm1[i] = n - 1 - i;
    for (int i = 0; i < n; i++) perm[i] = perm1[i];
    int s = perm[0];
    perm1[0] = perm[n - 1];
    return s + perm1[0];
}

int main(void) {
    float fa[40], fb[40], fc[40];
    for (int i = 0; i < 40; i++) {
        fb[i] = (float)i * 1.5f;
        fc[i] = -2.25f + (float)(i & 3);
    }
    int lens[7] = { -2, 0, 1, 7, 8, 16, 37 };
    for (int t = 0; t < 7; t++) {
        int n = lens[t];
        for (int i = 0; i < 40; i++) fa[i] = -99.0f;
        add_f32_restrict(fa, fb, fc, n);
        for (volatile int i = 0; i < 40; i++) {
            float exp = (i < n) ? (fb[i] + fc[i]) : -99.0f;
            if (fa[i] != exp) return 10;
        }
    }

    // Forward-overlapping slice must fall back to scalar loop-carried order.
    double dbuf[40], dref[40];
    for (int i = 0; i < 40; i++) {
        dbuf[i] = (double)(i + 1);
        dref[i] = (double)(i + 1);
    }
    scale_bias_f64_may_alias(dbuf + 1, dbuf, 0.5, 1.0, 35);
    for (volatile int i = 0; i < 35; i++) {
        dref[i + 1] = dref[i] * 0.5 + 1.0;
    }
    for (int i = 0; i < 40; i++) {
        if (dbuf[i] != dref[i]) return 20;
    }

    // Signed division and modulo by powers of two across extreme i32 values.
    int din[36], dq4[36], dr8[36];
    din[0] = 2147483647;
    din[1] = -2147483647 - 1;
    din[2] = 1073741827;
    din[3] = -1073741827;
    din[4] = -1;
    din[5] = 0;
    din[6] = 1;
    din[7] = -7;
    for (int i = 8; i < 36; i++) {
        din[i] = (i - 20) * 100000003;
    }
    sdiv_pow2_i32(dq4, dr8, din, 36);
    for (volatile int i = 0; i < 36; i++) {
        int v = din[i];
        if (dq4[i] != v / 4 || dr8[i] != v % 8) return 30;
    }

    int hout[25], ha[25];
    for (int i = 0; i < 25; i++) {
        ha[i] = i * 10;
        hout[i] = 0;
    }
    header_iv_extend(hout, ha, 21);
    for (volatile int i = 0; i < 21; i++) {
        if (hout[i] != ha[i] + i) return 40;
    }

    int zout[16], zin[16];
    for (int i = 0; i < 16; i++) {
        zin[i] = i * 2;
        zout[i] = 0;
    }
    zext_iv_high_bits(zout, zin);
    for (int i = 0; i < 16; i++) {
        if (zout[i] != zin[i] + 3) return 50;
    }

    int wrap_buf[40];
    for (int i = 0; i < 40; i++) wrap_buf[i] = 0;
    i32_cast_cond_wrap(wrap_buf, -2147483632);
    for (int i = 0; i < 40; i++) {
        int exp = (i < 32) ? 7 : 0;
        if (wrap_buf[i] != exp) return 60;
    }

    int c32_buf[8] = { 1, 2, 3, 4, 5, 6, 7, 8 };
    cmp32_long_bound(c32_buf, 1LL << 32);
    if (c32_buf[0] != 1 || c32_buf[7] != 8) return 70;

    int shared_cell = 0;
    if (non_restrict_fn_proto_dim(&shared_cell, &shared_cell) != 2) return 80;

    int dummy = 0, gcell = 0;
    if (restrict_canceled_term(&dummy, &gcell, 0) != 2) return 81;

    int rbuf[4] = { 0, 0, 0, 0 };
    int side = 0;
    if (restrict_phi_based_on(&rbuf[2], &rbuf[0], &side) != 2 || side != 1) return 82;

    int gref[48];
    for (int i = 0; i < 48; i++) {
        g_overlap_buf[i] = i * 5;
        gref[i] = i * 5;
    }
    global_overlap_i32();
    for (volatile int i = 0; i < 32; i++) {
        gref[i + 2] = gref[i] + 1;
    }
    for (int i = 0; i < 48; i++) {
        if (g_overlap_buf[i] != gref[i]) return 90;
    }
    global_step4_i32();
    for (volatile int i = 0; i < 32; i++) {
        gref[i + 4] = gref[i] + 3;
    }
    for (int i = 0; i < 48; i++) {
        if (g_overlap_buf[i] != gref[i]) return 91;
    }

    if (scratch_flip_i32(10) != 9) return 92;

    return 0;
}
