// Constant vectors (GNU C vector extensions): of equal lanes, of a zero half,
// and of any 16 or 32 bytes, as either operand and as a value, against the
// same operation on a vector whose bytes are read at run time.
typedef unsigned char v16u __attribute__((vector_size(16)));
typedef unsigned v4u __attribute__((vector_size(16)));
typedef unsigned v8u __attribute__((vector_size(32)));
typedef unsigned long long v2u __attribute__((vector_size(16)));
typedef unsigned short v4h __attribute__((vector_size(8)));
typedef double v2d __attribute__((vector_size(16)));

static int differs(const void *a, const void *b, int n) {
    const unsigned char *p = a, *q = b;
    for (int i = 0; i < n; i++)
        if (p[i] != q[i]) return 1;
    return 0;
}

// `c` is known at each use; the compiler reads `hidden` when the program runs.
#define CHECK(T, x, ...)                                                      \
    do {                                                                      \
        static volatile T hidden = __VA_ARGS__;                               \
        const T c = __VA_ARGS__;                                              \
        T h = hidden, r, s;                                                   \
        failed++;                                                             \
        if (differs(&c, &h, sizeof(T))) return failed;                        \
        r = x + c, s = x + h;                                                 \
        if (differs(&r, &s, sizeof(T))) return failed;                        \
        r = c - x, s = h - x;                                                 \
        if (differs(&r, &s, sizeof(T))) return failed;                        \
        r = x - c, s = x - h;                                                 \
        if (differs(&r, &s, sizeof(T))) return failed;                        \
        r = c * x, s = h * x;                                                 \
        if (differs(&r, &s, sizeof(T))) return failed;                        \
    } while (0)

__attribute__((noinline)) int integers(v16u b, v4u w, v2u q, v4h n) {
    int failed = 0;
    CHECK(v16u, b, {15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0});
    CHECK(v16u, b, {7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7});
    CHECK(v4u, w, {1, 2, 3, 0x89ABCDEF});
    CHECK(v4u, w, {0x12345, 0x12345, 0x12345, 0x12345});
    CHECK(v4u, w, {0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF});
    CHECK(v4u, w, {0, 0, 0, 0});
    CHECK(v2u, q, {0x123456789ABCDEF, 0});
    CHECK(v2u, q, {0, 0x123456789ABCDEF});
    CHECK(v2u, q, {~0ull, 0});
    CHECK(v2u, q, {0x00FF00FF00FF00FF, 0});
    CHECK(v4h, n, {1, 2, 3, 4});
    CHECK(v4h, n, {0x1234, 0x1234, 0x1234, 0x1234});
    return 0;
}

__attribute__((noinline)) int wide(v8u w) {
    int failed = 20;
    CHECK(v8u, w, {1, 2, 3, 4, 1, 2, 3, 4});
    CHECK(v8u, w, {1, 2, 3, 4, 5, 6, 7, 8});
    CHECK(v8u, w, {9, 9, 9, 9, 9, 9, 9, 9});
    return 0;
}

__attribute__((noinline)) int floats(v2d d) {
    int failed = 30;
    CHECK(v2d, d, {2.5, -0.75});
    CHECK(v2d, d, {1.5, 1.5});
    CHECK(v2d, d, {-0.0, -0.0});
    return 0;
}

// More constants than there are registers, each read in a loop.
__attribute__((noinline)) v4u many(v4u x, int n) {
#define ROUND(k) x = (x ^ (v4u){k, k + 1, k * 3, k * 7}) + (x << 3)
    for (int i = 0; i < n; i++) {
        ROUND(1); ROUND(2); ROUND(3); ROUND(4); ROUND(5); ROUND(6);
        ROUND(7); ROUND(8); ROUND(9); ROUND(10); ROUND(11); ROUND(12);
        ROUND(13); ROUND(14); ROUND(15); ROUND(16); ROUND(17); ROUND(18);
    }
    return x;
}

__attribute__((noinline)) v4u many_lanes(v4u x, int n) {
    for (int i = 0; i < n; i++)
        for (unsigned k = 1; k <= 18; k++) {
            unsigned c[4] = {k, k + 1, k * 3, k * 7};
            for (int j = 0; j < 4; j++) x[j] = (x[j] ^ c[j]) + (x[j] << 3);
        }
    return x;
}

int main(void) {
    int r = integers((v16u){200, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 255},
                     (v4u){0xDEADBEEF, 1, 2, 3}, (v2u){~5ull, 77}, (v4h){9, 8, 7, 65535});
    if (r) return r;
    if ((r = wide((v8u){1, 2, 3, 4, 5, 6, 7, 0xFFFFFFF0}))) return r;
    if ((r = floats((v2d){1.25, -3.5}))) return r;
    v4u x = {1, 20, 300, 4000}, a = many(x, 5), b = many_lanes(x, 5);
    if (differs(&a, &b, 16)) return 41;
    return 42;
}
