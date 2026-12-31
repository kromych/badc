/* Functions that take and return vectors, for vectors.rs. */

typedef float F4 __attribute__((vector_size(16)));
typedef double D2 __attribute__((vector_size(16)));
typedef long long L2 __attribute__((vector_size(16)));
typedef struct { F4 v; } S1;
typedef struct { F4 a, b; } S2;
typedef struct { F4 v; int n; } S3;
typedef union { F4 v; float f[4]; } U4;

/* The other arguments show whether each side takes the same registers. */
F4 v1(int k, F4 v, double d) { return v * (float)(k + d); }
D2 v2(D2 a, float x, D2 b) { return a * x + b; }
L2 v3(L2 a, long long x, L2 b) { L2 r = { a[0] - b[1] + x, a[1] - b[0] }; return r; }
S1 v4(S1 s, float x) { s.v = s.v + x; return s; }
S2 v5(S2 s, F4 v) { S2 r = { s.b + v, s.a }; return r; }
S3 v6(S3 s, F4 v) { s.v = s.v + v; s.n++; return s; }
U4 v7(float x, U4 u) { u.f[1] += x; return u; }
float v8(F4 a, F4 b, F4 c, F4 d, F4 e, F4 f, F4 g, F4 h, F4 i, float x) {
    return a[0] + 2 * b[1] + 3 * c[2] + 4 * d[3] + 5 * e[0] + 6 * f[1] + 7 * g[2] + 8 * h[3] + 9 * i[0] + x;
}

typedef F4 (*Callback)(int, F4, double);
F4 apply(Callback f, F4 v) { return f(3, v, 0.5) + 1; }

#ifdef __x86_64__
typedef double D4 __attribute__((vector_size(32)));
__attribute__((target("avx"))) D4 w1(int k, D4 v, double d) { return v * (k + d); }
#else
typedef float F2 __attribute__((vector_size(8)));
F2 w1(int k, F2 v, double d) { return v * (float)(k + d); }
#endif
