// Straight-line (SLP) vectorization across paired and quad struct lanes,
// narrow integer promotions, base-pointer liveness, and cross-seed aliasing.

struct pair_d {
    double x, y, z;
};

struct quad_d {
    double a, b, c, d;
};

struct quad_i {
    int a, b, c, d;
};

__attribute__((noinline)) void pair_fma_f64(
    struct pair_d *p,
    struct pair_d *q,
    double mp,
    double mq
) {
    double dx = p->x - q->x;
    double dy = p->y - q->y;
    double dz = p->z - q->z;
    p->x -= dx * mq;
    p->y -= dy * mq;
    p->z -= dz * mq;
    q->x += dx * mp;
    q->y += dy * mp;
    q->z += dz * mp;
}

__attribute__((noinline)) void quad_add_f64(
    struct quad_d *restrict out,
    const struct quad_d *restrict x,
    const struct quad_d *restrict y
) {
    out->a = x->a + y->a;
    out->b = x->b + y->b;
    out->c = x->c + y->c;
    out->d = x->d + y->d;
}

__attribute__((noinline)) void quad_shift_i32(
    struct quad_i *restrict out,
    const struct quad_i *restrict x,
    const struct quad_i *restrict y
) {
    out->a = (x->a - y->a) << 2;
    out->b = (x->b - y->b) << 2;
    out->c = (x->c - y->c) << 2;
    out->d = (x->d - y->d) << 2;
}

__attribute__((noinline)) void oct_shl_promo_i16(
    short *restrict out,
    const short *restrict x,
    const short *restrict y
) {
    out[0] = (short)((x[0] + y[0]) << 3);
    out[1] = (short)((x[1] + y[1]) << 3);
    out[2] = (short)((x[2] + y[2]) << 3);
    out[3] = (short)((x[3] + y[3]) << 3);
    out[4] = (short)((x[4] + y[4]) << 3);
    out[5] = (short)((x[5] + y[5]) << 3);
    out[6] = (short)((x[6] + y[6]) << 3);
    out[7] = (short)((x[7] + y[7]) << 3);
}

// Narrow right-shift observes promoted bits above bit 15 and must stay scalar.
__attribute__((noinline)) void oct_shr_promo_i16(
    short *restrict out,
    const short *restrict x,
    const short *restrict y
) {
    out[0] = (short)((x[0] + y[0]) >> 3);
    out[1] = (short)((x[1] + y[1]) >> 3);
    out[2] = (short)((x[2] + y[2]) >> 3);
    out[3] = (short)((x[3] + y[3]) >> 3);
    out[4] = (short)((x[4] + y[4]) >> 3);
    out[5] = (short)((x[5] + y[5]) >> 3);
    out[6] = (short)((x[6] + y[6]) >> 3);
    out[7] = (short)((x[7] + y[7]) >> 3);
}

// Base pointer of the second store pair comes from the first vectorizable load.
__attribute__((noinline)) void copy_ptrs_and_store(
    long **restrict ptrs,
    long **restrict out_ptrs,
    const long *restrict src
) {
    long *p0 = ptrs[0];
    long *p1 = ptrs[1];
    out_ptrs[0] = p0;
    out_ptrs[1] = p1;
    p0[0] = src[0] + 5;
    p0[1] = src[1] + 7;
}

// Interleaved stores and loads that overlap when z == 0 must preserve order.
__attribute__((noinline)) void cross_seed_interleave(
    long *restrict buf,
    long *restrict out,
    unsigned int z,
    long a0,
    long a1,
    long c0,
    long c1
) {
    buf[z + 1] = a0 + 1;
    long v0 = buf[0];
    buf[z + 2] = a1 + 1;
    long v1 = buf[1];
    out[0] = v0 + c0;
    out[1] = v1 + c1;
}

int main(void) {
    struct pair_d p = { 10.0, 20.0, 30.0 };
    struct pair_d q = { 2.0, 4.0, 6.0 };
    pair_fma_f64(&p, &q, 0.25, 0.5);
    if (p.x != 6.0 || p.y != 12.0 || p.z != 18.0) return 1;
    if (q.x != 4.0 || q.y != 8.0 || q.z != 12.0) return 2;

    struct quad_d xd = { 1.5, -2.5, 3.25, 4.75 };
    struct quad_d yd = { 0.5, 5.5, -1.25, 2.25 };
    struct quad_d od;
    quad_add_f64(&od, &xd, &yd);
    if (od.a != 2.0 || od.b != 3.0 || od.c != 2.0 || od.d != 7.0) return 3;

    struct quad_i xi = { 15, -4, 100, 0 };
    struct quad_i yi = { 3, 6, 25, -7 };
    struct quad_i oi;
    quad_shift_i32(&oi, &xi, &yi);
    if (oi.a != 48 || oi.b != -40 || oi.c != 300 || oi.d != 28) return 4;

    short xs[8] = { 20000, -20000, 100, 7, 30000, -30000, 0, 15 };
    short ys[8] = { 20000, -20000, 28, 9, 30000, -30000, 8, 1 };
    short os[8], oshl[8];
    oct_shr_promo_i16(os, xs, ys);
    if (os[0] != 5000 || os[1] != -5000 || os[2] != 16 || os[3] != 2) return 5;
    if (os[4] != 7500 || os[5] != -7500 || os[6] != 1 || os[7] != 2) return 6;
    oct_shl_promo_i16(oshl, xs, ys);
    if (oshl[2] != 1024 || oshl[3] != 128 || oshl[6] != 64 || oshl[7] != 128) return 10;

    long cell0[2] = { 0, 0 };
    long cell1[2] = { 0, 0 };
    long *ptrs[2] = { cell0, cell1 };
    long *out_ptrs[2] = { 0, 0 };
    long src[2] = { 10, 20 };
    copy_ptrs_and_store(ptrs, out_ptrs, src);
    if (out_ptrs[0] != cell0 || out_ptrs[1] != cell1) return 7;
    if (cell0[0] != 15 || cell0[1] != 27) return 8;

    long buf[4] = { 100, 200, 300, 400 };
    long out[2] = { 0, 0 };
    cross_seed_interleave(buf, out, 0, 41, 59, 1000, 2000);
    if (out[0] != 1100 || out[1] != 2042) return 9;

    return 0;
}
