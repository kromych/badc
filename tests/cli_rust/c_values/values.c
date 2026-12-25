/* Functions that take and return structs and unions by value, for values.rs. */

typedef union { double d; } U1;
typedef union { double d; double e[2]; } U2;
typedef union { double d; long long l; } U3;
typedef union { float f; double d; } U4;
typedef struct { union { float f; } a; float b; } S5;
typedef union { float f[4]; struct { float x, y, z, w; } v; } U6;
typedef union { struct { long long a; double b; } s; double d; } U7;
typedef struct { double x; union { double d; long long l; } y; } S8;
typedef struct { int tag; union { double d; long long l; struct { float x, y; } p; } u; } S9;
typedef union { float f; } U10;
typedef struct { int tag; union { double d; double e; } u; } S11;
typedef struct __attribute__((packed)) { float a, b; } S12;
typedef struct __attribute__((packed)) { char c; double d; } S13;
typedef struct { float x; int y; } S14;
typedef struct { char c[3]; union { short s; char d; } u; } S15;
typedef struct { union { float f[2]; double d; } u[2]; } S16;

/* tN reads a value, rN returns one. */
double t1(U1 u) { return u.d; }
U1 r1(double d) { U1 u = { d }; return u; }
double t2(U2 u) { return u.e[0] + 10 * u.e[1]; }
U2 r2(double d) { U2 u; u.e[0] = d; u.e[1] = d + 1; return u; }
double t3(U3 u) { return u.d; }
U3 r3(double d) { U3 u; u.d = d; return u; }
double t4(U4 u) { return u.d; }
U4 r4(double d) { U4 u; u.d = d; return u; }
double t5(S5 u) { return u.a.f + 10 * u.b; }
S5 r5(float d) { S5 s; s.a.f = d; s.b = d + 1; return s; }
double t6(U6 u) { return u.f[0] + 10 * u.v.y + 100 * u.v.z + 1000 * u.f[3]; }
U6 r6(float d) { U6 u; for (int i = 0; i < 4; i++) u.f[i] = d + i; return u; }
double t7(U7 u) { return u.s.a + 10 * u.s.b; }
U7 r7(double d) { U7 u; u.s.a = (long long)d; u.s.b = d + 1; return u; }
double t8(S8 u) { return u.x + 10 * u.y.d; }
S8 r8(double d) { S8 s; s.x = d; s.y.d = d + 1; return s; }
double t9(int k, S9 u, double z) {
    double v = u.tag == 1   ? u.u.d
               : u.tag == 2 ? (double)u.u.l
                            : u.u.p.x + 10 * u.u.p.y;
    return k + u.tag * 10 + v + z;
}
double t10(U10 u, double k) { return u.f + k; }
U10 r10(float d) { U10 u = { d }; return u; }
double t11(int k, S11 s, double z) { return k + 10 * s.tag + 100 * s.u.d + z; }
S11 r11(int t, double d) { S11 s; s.tag = t; s.u.d = d; return s; }
double t12(S12 s, float z) { return s.a + 10 * s.b + z; }
S12 r12(float d) { S12 s = { d, d + 1 }; return s; }
double t13(int k, S13 s, double z) { return k + 10 * s.c + 100 * s.d + z; }
S13 r13(char c, double d) { S13 s = { c, d }; return s; }
double t14(S14 s, double z) { return s.x + 10 * s.y + z; }
S14 r14(float x, int y) { S14 s = { x, y }; return s; }
int t15(int k, S15 s) { return k + s.c[0] + 10 * s.c[1] + 100 * s.c[2] + 1000 * s.u.s; }
double t16(S16 s, double z) { return s.u[0].d + 10 * s.u[1].d + z; }
