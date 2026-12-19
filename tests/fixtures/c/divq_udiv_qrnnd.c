/* x86 `div` and `idiv`: rdx:rax (ax for a byte) over the operand, the
   quotient to rax (al) and the remainder to rdx (ah). The 128/64 form is
   the `udiv_qrnnd` shape. */

#if defined(__x86_64__)
static unsigned long long udiv_qrnnd(unsigned long long *r, unsigned long long n1,
                                     unsigned long long n0, unsigned long long d) {
    unsigned long long q;
    __asm__("divq %4" : "=a"(q), "=d"(*r) : "0"(n0), "1"(n1), "rm"(d));
    return q;
}

static long long sdiv(long long *r, long long n1, long long n0, long long d) {
    long long q;
    __asm__("idivq %4" : "=a"(q), "=d"(*r) : "0"(n0), "1"(n1), "r"(d));
    return q;
}

static unsigned udiv32(unsigned *r, unsigned n1, unsigned n0, unsigned d) {
    unsigned q;
    __asm__("divl %4" : "=a"(q), "=d"(*r) : "0"(n0), "1"(n1), "r"(d));
    return q;
}

static unsigned short divb(unsigned short ax, unsigned char d) {
    __asm__("divb %1" : "+a"(ax) : "q"(d));
    return ax;
}

int main(void) {
    unsigned long long r;
    if (udiv_qrnnd(&r, 0, 100, 7) != 14 || r != 2) return 1;            /* 100/7 */
    if (udiv_qrnnd(&r, 0, 1000000, 1000) != 1000 || r != 0) return 2;
    if (udiv_qrnnd(&r, 1, 0, 2) != (1ULL << 63) || r != 0) return 3;    /* 2^64/2 */
    if (udiv_qrnnd(&r, 1, 0, 3) != 0x5555555555555555ULL || r != 1) return 4; /* 2^64/3 */
    long long sr;
    if (sdiv(&sr, -1, -7, 2) != -3 || sr != -1) return 5;               /* -7/2 */
    if (sdiv(&sr, 0, 7, -2) != -3 || sr != 1) return 6;                 /* 7/-2 */
    unsigned ur;
    if (udiv32(&ur, 1, 0, 16) != 0x10000000u || ur != 0) return 7;      /* 2^32/16 */
    if (divb(300, 7) != (300 % 7 << 8 | 300 / 7)) return 8;             /* ah:al */
    return 0;
}
#else
int main(void) { return 0; }
#endif
