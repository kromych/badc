// A vector lane loaded from or stored to a static object. The lane forms of
// the AArch64 loads and stores take an address without an offset, so the base
// register has to hold the whole address of the object. Two objects of each
// type are tested, as one may be at the start of a page.

typedef __attribute__((vector_size(16))) int i32x4;
typedef __attribute__((vector_size(16))) double f64x2;
typedef __attribute__((vector_size(16))) unsigned char u8x16;

int a = 40, b = 50, c, d;
double x = 1.5, y = 2.5, z, w;
unsigned char m = 7, n = 9;

__attribute__((noinline)) static void insert(i32x4 *v) {
    i32x4 t = *v;
    t[1] = a;
    t[2] = b;
    *v = t;
}

__attribute__((noinline)) static void insert_double(f64x2 *v) {
    f64x2 t = *v;
    t[1] = y;
    *v = t;
}

__attribute__((noinline)) static void insert_bytes(u8x16 *v) {
    u8x16 t = *v;
    t[3] = m;
    t[9] = n;
    *v = t;
}

__attribute__((noinline)) static void extract(i32x4 v, i32x4 u, f64x2 t) {
    u += v;
    t += t;
    c = u[2];
    d = u[3];
    z = t[1];
    w = t[1];
}

__attribute__((noinline)) static void add_one_object(int *restrict to, const int *restrict from) {
    to[0] = from[0] + b;
    to[1] = from[1] + b;
    to[2] = from[2] + b;
    to[3] = from[3] + b;
}

int main(void) {
    i32x4 v = {1, 2, 3, 4};
    f64x2 t = {8, 9};
    u8x16 u = {0};
    int from[4] = {1, 2, 3, 4}, to[4];
    insert(&v);
    if (v[0] != 1 || v[1] != 40 || v[2] != 50 || v[3] != 4) return 1;
    insert_double(&t);
    if (t[0] != 8 || t[1] != 2.5) return 2;
    insert_bytes(&u);
    if (u[2] != 0 || u[3] != 7 || u[9] != 9) return 3;
    extract(v, v, t);
    if (c != 100 || d != 8 || z != 5 || w != 5) return 4;
    add_one_object(to, from);
    if (to[0] != 51 || to[1] != 52 || to[2] != 53 || to[3] != 54) return 5;
    return 0;
}
