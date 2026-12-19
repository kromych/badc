/* Inline asm operands bound to one SIMD register beside another SIMD operand
 * that would otherwise take it first. On x86-64 the SSE4.1 blends read their
 * mask from xmm0 implicitly: `Yz` binds it, and so does a block-scope
 * register variable in xmm0. On AArch64 a register variable in v3 is an
 * operand the template names as v3. Exits 42; elsewhere 42 as well. */

typedef float v4f __attribute__((vector_size(16)));
typedef unsigned char v16u __attribute__((vector_size(16)));
typedef unsigned v4u __attribute__((vector_size(16)));

#if defined(__x86_64__)
__attribute__((noinline)) static v4f blend_yz(v4f a, v4f b, v4f mask) {
    __asm__("blendvps %2, %1, %0" : "+x"(a) : "x"(b), "Yz"(mask));
    return a;
}

__attribute__((noinline)) static v16u blend_var(v16u a, v16u b, v16u m) {
    register v16u mask __asm__("xmm0") = m;
    __asm__("pblendvb %2, %1, %0" : "+x"(a) : "x"(b), "x"(mask));
    return a;
}

static int run(void) {
    v4f a = {1, 2, 3, 4}, b = {10, 20, 30, 40}, m = {-0.0f, 0, -1, 0};
    v4f r = blend_yz(a, b, m);
    v16u x = {0}, y, k;
    for (int i = 0; i < 16; i++) {
        y[i] = (unsigned char)(i + 1);
        k[i] = (i & 1) ? 0x80 : 0;
    }
    v16u s = blend_var(x, y, k);
    if (r[0] != 10 || r[1] != 2 || r[2] != 30 || r[3] != 4)
        return 1;
    return s[0] + s[1] + s[14] + s[15] + 24; /* 0 + 2 + 0 + 16 + 24 */
}
#elif defined(__aarch64__)
__attribute__((noinline)) static v4u pick(v4u a, v4u w) {
    register v4u bound __asm__("v3") = w;
    v4u out;
    __asm__("mov %0.16b, v3.16b\n\tadd %0.4s, %0.4s, %1.4s" : "=&w"(out) : "w"(a), "w"(bound));
    return out;
}

static int run(void) {
    v4u a = {1, 2, 3, 4}, w = {10, 20, 30, 40};
    v4u r = pick(a, w);
    return (int)(r[0] + r[3] - 13); /* 11 + 44 - 13 */
}
#else
static int run(void) { return 42; }
#endif

int main(void) { return run(); }
