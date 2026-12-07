/* SVE vectors and predicates passed by value (AAPCS64 6.8.2): the callee
 * keeps each in storage of the vector length that a frame slot points to,
 * beside scalars, an array and block-scope locals of its own. The status
 * is a sum over the lanes, so it depends on the vector length. Another
 * architecture has no SVE types and returns 0. */
#if defined(__aarch64__)
#include <arm_sve.h>

static int pick(int k) {
    volatile int v = k;
    return v;
}

static svint32_t scale(svint32_t v, svbool_t keep, int k) {
    int a = pick(k);
    {
        int b = pick(a + 1);
        a += b;
    }
    char buf[16];
    for (int i = 0; i < 16; i++)
        buf[i] = (char)(i + a);
    svint32_t local = svmul_n_s32_x(keep, v, buf[3]);
    {
        int c = pick(a);
        local = svadd_n_s32_x(keep, local, c);
    }
    return local;
}

int main(void) {
    svbool_t all = svptrue_b32();
    svint32_t v = svindex_s32(1, 1);
    svint32_t r = scale(v, all, 3);
    return (int)svaddv_s32(all, r) & 0x7f;
}
#else
int main(void) {
    return 0;
}
#endif
