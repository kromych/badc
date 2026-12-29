/* Vector inputs that an asm statement takes in a register it names, beside
 * others in any register. The SSE4.1 blends read their mask from xmm0: the
 * read-write operand and the second source are elsewhere, wherever their
 * values were, and the values that live on keep theirs. Exits 42. */

typedef unsigned char v16u __attribute__((vector_size(16)));
typedef unsigned long long v2u __attribute__((vector_size(16)));

#define NOINLINE __attribute__((noinline))

static inline v16u blend(v16u a, v16u b, v16u mask) {
    __asm__("pblendvb %2, %1, %0" : "+x"(a) : "x"(b), "Yz"(mask));
    return a;
}

static inline v16u add_in_xmm3(v16u a, v16u b) {
    register v16u addend __asm__("xmm3") = b;
    __asm__("paddb %%xmm3, %0" : "+x"(a) : "x"(addend));
    return a;
}

static inline v16u copy_of_xmm0(v16u a) {
    v16u copy;
    __asm__("movaps %1, %0" : "=x"(copy) : "Yz"(a));
    return copy;
}

/* The first argument arrives in xmm0, the mask in xmm2 or in memory. */
NOINLINE static v16u from_arguments(v16u a, v16u b, v16u mask) { return blend(a, b, mask); }

/* Each result is the next source, and the mask is read again at the end. */
NOINLINE static v16u in_turns(v16u a, v16u b, v16u mask, int n) {
    for (int i = 0; i < n; i++) {
        a = blend(a, b, mask);
        b = blend(b, a, ~mask);
        mask = add_in_xmm3(mask, b);
    }
    return a + b + mask;
}

/* One value is the mask and a source, or both sources. */
NOINLINE static v16u of_one_value(v16u a, v16u b) { return blend(a, b, b) + blend(a, a, b); }

/* More values than registers live across the statement. */
NOINLINE static v16u crowded(const v16u *p) {
    v16u v[18], sum = {0};
    for (int i = 0; i < 18; i++) v[i] = p[i] + p[i + 1];
    v16u r = blend(v[3], v[17], v[9]);
    v16u s = copy_of_xmm0(v[16]);
    for (int i = 0; i < 18; i++) sum = (sum << 1) ^ v[i];
    return sum + r + s;
}

static unsigned char lane(v16u v, int i) { return v[i]; }

/* The same in C. */
static v16u blend_lanes(v16u a, v16u b, v16u mask) {
    for (int i = 0; i < 16; i++)
        if (lane(mask, i) & 0x80) a[i] = lane(b, i);
    return a;
}

static int differs(v16u a, v16u b) {
    v2u d = (v2u)(a ^ b);
    return (d[0] | d[1]) != 0;
}

int main(void) {
    v16u p[19], a, b, mask;
    unsigned seed = 1;
    for (int i = 0; i < 19; i++)
        for (int j = 0; j < 16; j++) p[i][j] = (unsigned char)((seed = seed * 1103515245 + 12345) >> 16);
    a = p[0], b = p[1], mask = p[2];

    if (differs(from_arguments(a, b, mask), blend_lanes(a, b, mask))) return 1;
    if (differs(of_one_value(a, b), blend_lanes(a, b, b) + a)) return 2;

    v16u x = a, y = b, m = mask;
    for (int i = 0; i < 5; i++) {
        x = blend_lanes(x, y, m);
        y = blend_lanes(y, x, ~m);
        m += y;
    }
    if (differs(in_turns(a, b, mask, 5), x + y + m)) return 3;

    v16u v[18], sum = {0};
    for (int i = 0; i < 18; i++) {
        v[i] = p[i] + p[i + 1];
        sum = (sum << 1) ^ v[i];
    }
    if (differs(crowded(p), sum + blend_lanes(v[3], v[17], v[9]) + v[16])) return 4;
    return 42;
}
