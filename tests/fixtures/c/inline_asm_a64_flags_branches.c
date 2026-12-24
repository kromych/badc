/* AArch64 templates that set and test the condition flags, branch to numeric
   and named labels inside the template, and loop over exclusive accesses: a
   128-bit compare-exchange behind a leading `nop`, a `subs` / `b.ne`
   countdown, `cset` over unsigned compares, and a byte increment through
   `ldxrb` / `stxrb`. Each function holds its template once; a named label
   takes the object format's assembler-local spelling. */

#ifdef __APPLE__
#define LOCAL(name) "L" #name
#else
#define LOCAL(name) ".L" #name
#endif

typedef unsigned long long u64;

__attribute__((noinline)) static int cx(u64 *p, u64 ol, u64 oh, u64 nl, u64 nh) {
    u64 rl, rh;
    unsigned t;
    __asm__ volatile("nop\n"
                     "1:\tldaxp %[rl], %[rh], [%[p]]\n\t"
                     "cmp %[rl], %[ol]\n\t"
                     "ccmp %[rh], %[oh], #0, eq\n\t"
                     "b.ne " LOCAL(cx_done) "\n\t"
                     "stlxp %w[t], %[nl], %[nh], [%[p]]\n\t"
                     "cbnz %w[t], 1b\n"
                     LOCAL(cx_done) ":"
                     : [rl] "=&r"(rl), [rh] "=&r"(rh), [t] "=&r"(t)
                     : [p] "r"(p), [ol] "r"(ol), [oh] "r"(oh), [nl] "r"(nl), [nh] "r"(nh)
                     : "cc", "memory");
    return rl == ol && rh == oh;
}

__attribute__((noinline)) static u64 sum_to(u64 n) {
    u64 acc;
    __asm__("mov %[a], #0\n"
            "2:\tadd %[a], %[a], %[n]\n\t"
            "subs %[n], %[n], #1\n\t"
            "b.ne 2b"
            : [a] "=&r"(acc), [n] "+r"(n)
            :
            : "cc");
    return acc;
}

__attribute__((noinline)) static int below(u64 a, u64 b) {
    int r;
    __asm__("cmp %1, %2\n\tcset %w0, lo" : "=r"(r) : "r"(a), "r"(b) : "cc");
    return r;
}

__attribute__((noinline)) static int skip_zero(int x) {
    int r;
    __asm__("mov %w0, %w1\n\tcbz %w0, " LOCAL(fwd_skip) "\n\tadd %w0, %w0, #1\n" LOCAL(fwd_skip) ":"
            : "=&r"(r)
            : "r"(x));
    return r;
}

__attribute__((noinline)) static unsigned inc8(unsigned char *p) {
    unsigned v, t;
    __asm__ volatile("3:\tldxrb %w[v], [%[p]]\n\t"
                     "add %w[v], %w[v], #1\n\t"
                     "stxrb %w[t], %w[v], [%[p]]\n\t"
                     "cbnz %w[t], 3b"
                     : [v] "=&r"(v), [t] "=&r"(t)
                     : [p] "r"(p)
                     : "memory");
    return v;
}

int main(void) {
    _Alignas(16) u64 m[2] = {1, 2};
    if (!cx(m, 1, 2, 3, 4) || m[0] != 3 || m[1] != 4) return 1;
    if (cx(m, 3, 5, 7, 8) || m[0] != 3 || m[1] != 4) return 2;
    if (cx(m, 9, 4, 7, 8) || m[0] != 3 || m[1] != 4) return 3;
    if (sum_to(10) != 55 || sum_to(1) != 1) return 4;
    if (!below(1, 2) || below(2, 2) || below(~0ull, 0)) return 5;
    if (skip_zero(0) != 0 || skip_zero(41) != 42) return 6;
    unsigned char c = 254;
    if (inc8(&c) != 255 || inc8(&c) != 256 || c != 0) return 7;
    return 0;
}
