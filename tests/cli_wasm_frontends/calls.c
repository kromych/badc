typedef struct { int v; } Single;
typedef struct { int a, b; } Pair;
typedef struct { float x; long y; unsigned char z[3]; } Mixed;

extern Pair rust_make_pair(Single s, Pair p);
extern __int128 rust_add128(__int128 a, __int128 b);
extern Mixed rust_mixed(Mixed m, _Bool flag, unsigned char by);

Pair c_roundtrip(Single s, Pair p, long k) {
    Pair r = rust_make_pair(s, p);
    r.a += (int)k;
    r.b += (int)sizeof(long);
    return r;
}

long long c_add128(long long a, long long b) {
    return (long long)rust_add128((__int128)a, (__int128)b);
}

int c_visit(Single (*f)(Pair, long *), long *state) {
    int sum = 0;
    for (int i = 0; i < 4; i++) {
        Pair p = {i, i + 2};
        sum += f(p, state).v;
    }
    return sum;
}

Mixed c_mixed(Mixed m, double by) {
    m.x += (float)by;
    return rust_mixed(m, 1, 250);
}
