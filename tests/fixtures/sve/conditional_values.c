/* Select objects, calls and assignments in whole Z and P registers. */
#include <arm_sve.h>

static int seen;
static svint32_t mark(int x) {
    seen += x;
    return svdup_n_s32(x);
}

static svint32_t pick(int k, const svint32_t *p) {
    return k == 0 ? (seen++, *p) : k == 1 ? mark(2) : mark(3);
}

static int32_t out[64];

int main(void) {
    svbool_t all = svptrue_b32();
    svbool_t one = svwhilelt_b32(0, 1);
    svint32_t v = svdup_n_s32(1);
    int n = (int)svcntw();
    for (int k = 0; k < 3; k++) {
        seen = 0;
        svbool_t pg = k ? all : (seen += 10, one);
        svint32_t x = (seen += 20, pick(k, &v));
        svint32_t y;
        svst1(all, out, svdup_n_s32(0));
        svst1(pg, out, k ? (y = x) : (1 ? v : mark(42)));
        if (seen != 20 + (k == 0 ? 10 : 0) + k + 1)
            return 90 + k;
        for (int i = 0; i < n; i++)
            if (out[i] != (k || i == 0 ? k + 1 : 0))
                return 100 + k;
    }
    return n / 4;
}
