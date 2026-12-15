// A conversion between floating formats quiets a signaling NaN and keeps
// its payload's leading bits (IEC 60559 6.2.3), in a constant initializer
// as at run time.

#include <string.h>

static const float narrowed = __builtin_nans("");
static const float narrowed_payload = __builtin_nans("0x4000000000000");
static const double widened = __builtin_nansf("0x5");
static const long double extended = __builtin_nans("0x3");
static const double reduced = __builtin_nansl("");

static int same(const void *a, const void *b, size_t n) {
    return memcmp(a, b, n) == 0;
}

int main(void) {
    volatile double d = __builtin_nans("");
    volatile double dp = __builtin_nans("0x4000000000000");
    volatile float f = __builtin_nansf("0x5");
    volatile double d3 = __builtin_nans("0x3");
    volatile long double l = __builtin_nansl("");
    float n = d, np = dp;
    double w = f, r = l;
    long double e = d3;
    unsigned char a[sizeof e] = {0}, b[sizeof e] = {0};
    memcpy(a, &e, sizeof e);
    memcpy(b, &extended, sizeof e);
    // The x87 format leaves its last six bytes unused.
    size_t used = __LDBL_MANT_DIG__ == 64 ? 10 : sizeof e;
    if (!same(&n, &narrowed, sizeof n) || !same(&np, &narrowed_payload, sizeof n))
        return 1;
    if (!same(&w, &widened, sizeof w))
        return 2;
    if (!same(a, b, used))
        return 3;
    if (!same(&r, &reduced, sizeof r))
        return 4;
    return 0;
}
