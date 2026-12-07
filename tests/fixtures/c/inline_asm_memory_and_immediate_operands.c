// Inline asm operands the template names by number: an `m` (or AArch64
// `Q`) operand is the object in memory, which an input reads, an `=m`
// output writes and a `+m` operand reads and writes; an `i` operand is its
// constant wherever the template names it, `#%N` and the register views
// `%wN` / `%xN` included, as gcc and clang print it. Returns 0 when every
// result is the native build's; a failing check returns its line.

static long long g = 5, h = 1, k = 5, q = 0;
static int w = -3;
static unsigned char b = 200;
static long long arr[4] = {10, 20, 30, 40};

#define CHECK(c)                                                               \
    do {                                                                       \
        if (!(c))                                                              \
            return __LINE__;                                                   \
    } while (0)

int main(void) {
    long long r, t;
    int s;
#if defined(__aarch64__)
    __asm__("ldr %0, %1" : "=r"(r) : "m"(g));
    CHECK(r == 5);
    __asm__("str %1, %0" : "=m"(h) : "r"(7LL));
    CHECK(h == 7);
    __asm__("ldr x9, %0\n\tadd x9, x9, #3\n\tstr x9, %0" : "+m"(k) : : "x9");
    CHECK(k == 8);
    __asm__("ldr %w0, %1" : "=r"(s) : "m"(w));
    CHECK(s == -3);
    __asm__("ldrsw %0, %1" : "=r"(r) : "m"(w));
    CHECK(r == -3);
    __asm__("ldrb %w0, %1" : "=r"(s) : "m"(b));
    CHECK(s == 200);
    __asm__("ldrsb %w0, %1" : "=r"(s) : "m"(b));
    CHECK(s == -56);
    __asm__("ldar %0, %1" : "=r"(r) : "Q"(g));
    CHECK(r == 5);
    __asm__("stlr %1, %0" : "=Q"(q) : "r"(9LL));
    CHECK(q == 9);
    long long *p = arr;
    __asm__("ldr %0, [%1, #8]!" : "=r"(r), "+r"(p));
    CHECK(r == 20 && p == arr + 1);
    __asm__("ldr %0, [%1], #16" : "=r"(r), "+r"(p));
    CHECK(r == 20 && p == arr + 3);
    __asm__("ldr %0, [%1, %2, lsl #3]" : "=r"(r) : "r"(arr), "r"(2LL));
    CHECK(r == 30);
    __asm__("mov %0, %1" : "=r"(r) : "i"(5));
    CHECK(r == 5);
    __asm__("mov %w0, %1" : "=r"(s) : "i"(7));
    CHECK(s == 7);
    __asm__("mov %0, %x1" : "=r"(r) : "i"(11));
    CHECK(r == 11);
    __asm__("add %0, %1, #%2" : "=r"(r) : "r"(100LL), "i"(3));
    CHECK(r == 103);
    __asm__("add %0, %1, %2, lsl #12" : "=r"(r) : "r"(100LL), "i"(5));
    CHECK(r == 20580);
    __asm__("movz %0, %1, lsl #16" : "=r"(r) : "i"(2));
    CHECK(r == 0x20000);
    __asm__("lsl %0, %1, %2" : "=r"(r) : "r"(3LL), "i"(4));
    CHECK(r == 48);
    t = 0;
#else
    __asm__("movq %1, %0" : "=r"(r) : "m"(g));
    CHECK(r == 5);
    __asm__("movq %1, %0" : "=m"(h) : "r"(7LL));
    CHECK(h == 7);
    __asm__("addq $3, %0" : "+m"(k));
    CHECK(k == 8);
    __asm__("movl %1, %0" : "=r"(s) : "m"(w));
    CHECK(s == -3);
    s = 10;
    __asm__("addl %1, %0" : "+r"(s) : "m"(w));
    CHECK(s == 7);
    t = 100;
    __asm__("subq %1, %0" : "+r"(t) : "m"(arr[2]));
    CHECK(t == 70);
    __asm__("movq %1, %0\n\taddq %2, %0" : "=&r"(r) : "m"(arr[0]), "m"(arr[3]));
    CHECK(r == 50);
    __asm__("movq %1, %0" : "=r"(r) : "i"(5));
    CHECK(r == 5);
    t = 0;
#endif
    return (int)t;
}
