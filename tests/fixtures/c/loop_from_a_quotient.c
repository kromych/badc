// Loops whose counter starts or ends at a quotient or a remainder, negative
// ones included (C17 6.5.5p6). In a 32-bit register the counter is an index
// only once it is extended to the width of a pointer.
#define N __attribute__((noinline))

static int to[256], from[256];

N void from_quotient(int *p, const int *q, int x, int y) {
    for (int i = x / y; i < 40; i++) p[i] = q[i] + 1;
}
N void from_remainder(int *p, const int *q, int x, int y) {
    for (int i = x % y; i < 40; i++) p[i] = q[i] + 1;
}
N void to_quotient(int *p, const int *q, int x, int y) {
    for (int i = -40; i < x / y; i++) p[i] = q[i] + 1;
}
N void down_from_quotient(int *p, const int *q, int x, int y) {
    for (int i = x / y; i >= -40; i--) p[i] = q[i] + 1;
}
N long sum_from_quotient(const signed char *q, int x, int y) {
    long s = 0;
    for (int i = x / y; i <= 20; i += 2) s += q[i];
    return s;
}

// The elements `first` to `last` of `to` are written, and no others.
static int written(int first, int last) {
    int good = 1;
    for (int i = 0; i < 256; i++) {
        good &= to[i] == (i >= first && i <= last ? from[i] + 1 : 0);
        to[i] = 0;
    }
    return good;
}

int main(void) {
    int *p = to + 100;
    const int *q = from + 100;
    static signed char c[64];
    for (int i = 0; i < 256; i++) from[i] = 1000 + i;
    for (int i = 0; i < 64; i++) c[i] = (signed char)(i - 32);
    from_quotient(p, q, -162, 5);
    if (!written(68, 139)) return 1;
    from_quotient(p, q, 162, 5);
    if (!written(132, 139)) return 2;
    from_remainder(p, q, -162, 50);
    if (!written(88, 139)) return 3;
    to_quotient(p, q, -162, 5);
    if (!written(60, 67)) return 4;
    down_from_quotient(p, q, -162, 5);
    if (!written(60, 68)) return 5;
    if (sum_from_quotient(c + 32, -100, 10) != 80) return 6;
    return 0;
}
