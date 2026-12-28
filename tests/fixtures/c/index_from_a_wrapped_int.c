// An `int` whose register holds other bits above its low word than its sign
// -- a wrapped or truncated value, a quotient, a remainder, a word loaded as
// unsigned -- added to a loop counter or to a constant and then widened (C17
// 6.3.1.3p3, 6.5.5p6, 6.5.6). The sum is of the converted value: every index
// here is inside its array, below the pointer that the function gets.
#define N __attribute__((noinline))

static int to[256], from[256];

#define COPY(a, b) for (int i = 0; i < 64; i++) p[a + i] = q[b + i] + 1

N void quotient(int *p, const int *q, int x, int y) { int n = x / y; COPY(n, n); }
N void remainder_(int *p, const int *q, int x, int y) { int n = x % y; COPY(n, n); }
N void loaded(int *p, const int *q, const unsigned *x) { int n = (int)*x; COPY(n, n); }
N void product(int *p, const int *q, unsigned a, unsigned b) { int n = (int)(a * b); COPY(n, n); }
N void truncated(int *p, const int *q, long long x) { int n = (int)x; COPY(n, n); }
N void next(int *p, const int *q, unsigned a, unsigned b) { int k = (int)(a * b), n = k + 1; COPY(n, n - 1); }
N void scaled(int *p, const int *q, unsigned a, unsigned b) { int n = -2 * (int)(a * b); COPY(n, n); }
N void masked(int *p, const int *q, unsigned a, unsigned b) { int n = (int)(a * b) & 0xff; COPY(n - 256, n - 256); }
N void started(int *p, const int *q, unsigned a, unsigned b) {
    for (int i = (int)(a * b); i < 61; i++) p[i] = q[i] + 1;
}
N void bounded(int *p, const int *q, unsigned a, unsigned b) {
    for (int i = -67; i < (int)(a * b); i++) p[i] = q[i] + 1;
}
N void narrow(short *p, unsigned a) {
    short n = (short)(a * a);
    for (int i = 0; i < 64; i++) p[n + i] = (short)i;
}

// `(long long)(n - 10) + 1` beside a loop that is partly unrolled.
N unsigned long long widened(unsigned a, unsigned b, const unsigned char *s, int k) {
    int n = (int)(a * b);
    unsigned long long h = 1;
    h += (unsigned long long)(long long)(n - 10);
    for (int i = 0; i < 64; i++) h = (h ^ s[i]) * 0x100000001B3ULL;
    return h;
}

static int filled(int first) {
    int sum = 0, want = 0;
    for (int i = 0; i < 256; i++) {
        want += i >= first && i < first + 64 ? from[i] + 1 : 0;
        sum += to[i];
        if ((to[i] != 0) != (i >= first && i < first + 64)) return 0;
        to[i] = 0;
    }
    return sum == want;
}

int main(void) {
    int *p = to + 100;
    const int *q = from + 100;
    unsigned minus_3 = 0xfffffffdu;
    for (int i = 0; i < 256; i++) from[i] = 1000 + i;
    quotient(p, q, -6, 2);
    if (!filled(97)) return 1;
    remainder_(p, q, -7, 4);
    if (!filled(97)) return 2;
    loaded(p, q, &minus_3);
    if (!filled(97)) return 3;
    product(p, q, 3, 0xffffffffu);
    if (!filled(97)) return 4;
    truncated(p, q, 0x2fffffffdLL);
    if (!filled(97)) return 5;
    next(p, q + 1, 3, 0xffffffffu);
    if (!filled(98)) return 6;
    scaled(p, q, 3, 0xffffffffu);
    if (!filled(106)) return 7;
    masked(p, q, 3, 0xffffffffu);
    if (!filled(97)) return 8;
    started(p, q, 3, 0xffffffffu);
    if (!filled(97)) return 9;
    bounded(p, q, 3, 0xffffffffu);
    if (!filled(33)) return 10;
    static short w[256];
    narrow(w + 100, 0xffff);
    for (int i = 0; i < 256; i++)
        if (w[i] != (i >= 101 && i < 165 ? i - 101 : 0)) return 11;
    static unsigned char s[64];
    unsigned long long h = 1 + (unsigned long long)-13;
    for (int i = 0; i < 64; i++) h = (h ^ s[i]) * 0x100000001B3ULL;
    if (widened(3, 0xffffffffu, s, 0) != h) return 12;
    return 0;
}
