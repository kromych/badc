// floor, ceil, and trunc of a signaling NaN return it quieted, its sign and
// payload kept (IEC 60559 5.9, 6.2), as x86-64 ROUNDSD and ROUNDSS and
// AArch64 FRINTM, FRINTP, and FRINTZ do. The exit code has a bit per failing
// function.

#include <math.h>
#include <stdint.h>
#include <string.h>

static double u2d(uint64_t u) {
    double d;
    memcpy(&d, &u, 8);
    return d;
}
static uint64_t d2u(double d) {
    uint64_t u;
    memcpy(&u, &d, 8);
    return u;
}
static float u2f(uint32_t u) {
    float f;
    memcpy(&f, &u, 4);
    return f;
}
static uint32_t f2u(float f) {
    uint32_t u;
    memcpy(&u, &f, 4);
    return u;
}

int main(void) {
    volatile double s = u2d(0xfff0000000000567ull);
    volatile float sf = u2f(0x7f800567u);
    const uint64_t q = 0xfff8000000000567ull;
    const uint32_t qf = 0x7fc00567u;
    int fails = 0;
    if (d2u(floor(s)) != q || f2u(floorf(sf)) != qf)
        fails |= 1;
    if (d2u(ceil(s)) != q || f2u(ceilf(sf)) != qf)
        fails |= 2;
    if (d2u(trunc(s)) != q || f2u(truncf(sf)) != qf)
        fails |= 4;
    return fails;
}
