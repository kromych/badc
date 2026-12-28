// Arguments that go on the stack and need more than 16 bytes of alignment.
// System V AMD64 (3.2.3) places each at a multiple of its own alignment,
// which the stack pointer then has at the call. AAPCS64 gives a stack
// argument 16 bytes at most (6.8.2, stage B.6), and Microsoft x64 passes
// these types by reference. On every target a parameter is an object
// aligned as its type is.
// snapshot-budget: exempt

#include <stdarg.h>

typedef float v8f __attribute__((vector_size(32)));
typedef struct { _Alignas(32) long long v[4]; } a32;
typedef struct { _Alignas(64) int v[16]; } a64;
typedef struct { char c; _Alignas(32) short s[20]; } part;

#define OUT_OF_LINE __attribute__((noinline))
#define OFF(x) ((int)((__UINTPTR_TYPE__)&(x) % _Alignof(__typeof__(x))))

static v8f vec(float a) { return (v8f){ a, a + 1, a + 2, a + 3, a + 4, a + 5, a + 6, a + 7 }; }
static float sum(v8f v) { float s = 0; for (int i = 0; i < 8; i++) s = s * 2 + v[i]; return s; }
static a32 four(long long a) { return (a32){ { a, a + 1, a + 2, a + 3 } }; }
static long long digits(a32 a) { return ((a.v[0] * 10 + a.v[1]) * 10 + a.v[2]) * 10 + a.v[3]; }
static a64 sixteen(int a) { a64 r; for (int i = 0; i < 16; i++) r.v[i] = a + i; return r; }
static part some(int a) { part r = { (char)a }; for (int i = 0; i < 20; i++) r.s[i] = (short)(a * i); return r; }

// The eight vector registers are taken.
OUT_OF_LINE float ninth(v8f a, v8f b, v8f c, v8f d, v8f e, v8f f, v8f g, v8f h, v8f i, double x) {
    return sum(i) + a[0] + h[7] + (float)x + 1000 * OFF(i);
}
// In memory on System V, whatever registers are left.
OUT_OF_LINE long long first(a32 a, long b) { return digits(a) * 10 + b + 100000 * OFF(a); }
// Between arguments of 8 bytes on the stack.
OUT_OF_LINE long long between(long a, long b, long c, long d, long e, long f, char g, a32 h, int i, a64 j, part k, short l) {
    long long r = OFF(h) + OFF(j) + OFF(k) + (a != 1) + (b != 2) + (c != 3) + (d != 4) + (e != 5) + (f != 6);
    if (r) return -r;
    if (j.v[15] != j.v[0] + 15 || k.s[19] != 19 * k.c) return -100;
    return digits(h) + g + i * 10 + j.v[0] * 100 + k.c * 1000 + l * 10000;
}
OUT_OF_LINE long long unnamed(int n, ...) {
    va_list ap;
    long long r = 0;
    va_start(ap, n);
    for (int i = 0; i < n; i++) {
        a32 a = va_arg(ap, a32);
        int x = va_arg(ap, int);
        v8f v = va_arg(ap, v8f);
        a64 b = va_arg(ap, a64);
        double d = va_arg(ap, double);
        part p = va_arg(ap, part);
        r = r * 7 + digits(a) + x + (long long)sum(v) + b.v[0] + b.v[15] + (long long)d + p.c + p.s[19];
    }
    r = r * 10 + va_arg(ap, int);
    va_end(ap);
    return r;
}

// Each level moves the stack pointer by another amount.
OUT_OF_LINE long long deeper(int n, a32 a) {
    volatile char pad[24];
    pad[n] = (char)n;
    if (n) return deeper(n - 1, a) + pad[n];
    return first(a, 7);
}
OUT_OF_LINE long long after_alloca(int n, a32 a) {
    char *p = __builtin_alloca(n);
    for (int i = 0; i < n; i++) p[i] = (char)i;
    long long r = first(a, p[n - 1]);
    char *q = __builtin_alloca(n + 9);
    q[0] = 3;
    return r * 10 + first(four(q[0]), p[0]);
}

#ifdef __clang__
#define TAIL __attribute__((musttail))
#elif __has_attribute(musttail)
#define TAIL __attribute__((musttail))
#else
#define TAIL
#endif
OUT_OF_LINE long long last(int n, a32 a, long b, long c, long d, long e, long f, long g, a32 h) {
    return digits(a) * 10000 + digits(h) + n + b + c + d + e + f + g + 100000000 * (OFF(a) + OFF(h));
}
OUT_OF_LINE long long tail(int n, a32 a, long b, long c, long d, long e, long f, long g, a32 h) {
    a.v[0]++;
    if (n) TAIL return tail(n - 1, h, b, c, d, e, f, g, a);
    TAIL return last(n, a, b, c, d, e, f, g, h);
}

int main(void) {
    v8f v = vec(1), w = vec(3);
    float want = sum(w) + 1 + 8 + 2;
    if (ninth(v, w, w, w, w, w, w, v, w, 2.0) != want) return 1;
    float (*volatile np)(v8f, v8f, v8f, v8f, v8f, v8f, v8f, v8f, v8f, double) = ninth;
    if (np(v, w, w, w, w, w, w, v, w, 2.0) != want) return 2;
    if (first(four(1), 5) != 12345) return 3;
    if (first(four(first(four(1), 5) - 12344), 5) != 12345) return 4;
    if (between(1, 2, 3, 4, 5, 6, 7, four(1), 9, sixteen(8), some(3), 2) != 1234 + 7 + 90 + 800 + 3000 + 20000) return 5;
    long long (*volatile bp)(long, long, long, long, long, long, char, a32, int, a64, part, short) = between;
    if (bp(1, 2, 3, 4, 5, 6, 7, four(1), 9, sixteen(8), some(3), 2) != 25131) return 6;
    long long once = 1234 + 5 + (long long)sum(v) + 2 + 17 + 6 + 4 + 76;
    if (unnamed(1, four(1), 5, v, sixteen(2), 6.0, some(4), 9) != once * 10 + 9) return 7;
    long long (*volatile up)(int, ...) = unnamed;
    if (up(2, four(1), 5, v, sixteen(2), 6.0, some(4), four(1), 5, v, sixteen(2), 6.0, some(4), 8) != once * 80 + 8) return 8;
    for (int n = 0; n < 6; n++)
        if (deeper(n, four(1)) != 12347 + n * (n + 1) / 2) return 9;
    for (int n = 1; n < 40; n++)
        if (after_alloca(n, four(1)) != (12340 + n - 1) * 10LL + 34560) return 10;
    for (int n = 0; n < 4; n++)
        if (tail(n, four(1), 1, 2, 3, 4, 5, 6, four(3)) != last(0, (n & 1 ? four(3) : four(1)), 1, 2, 3, 4, 5, 6, (n & 1 ? four(1) : four(3))) + 10000000LL * ((n + 2) / 2) * 1 + 1000 * ((n + 1) / 2)) return 20 + n;
    return 0;
}
