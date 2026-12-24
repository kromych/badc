/* Inline asm operands holding a link-time address print as their symbol,
 * with any offset, where a template takes one: a call through `X` (GCC's
 * "any operand"), `i` and AArch64's `S` constraint, plain and with `%c`,
 * and an object's address formed from its symbol. An `X` operand that is
 * a run-time value takes a register. Exits 42. */

static int hit;
int gobj[4] = {1, 2, 3, 4};
static int sobj[4] = {5, 6, 7, 8};

__attribute__((noinline)) void target(void) { hit += 20; }
__attribute__((noinline)) static void starget(void) { hit += 1; }

#if defined(__x86_64__)
#define CLOB "rax", "rcx", "rdx", "rsi", "rdi", "r8", "r9", "r10", "r11", "memory"
static void calls(void) {
    __asm__ volatile("call %P0" : : "X"(target) : CLOB);
    __asm__ volatile("call %c0" : : "i"(starget) : CLOB);
    __asm__ volatile("call %P0" : : "i"(starget) : CLOB);
}
static int *addr_g(void) {
    int *p;
    __asm__("leaq %c1(%%rip), %0" : "=r"(p) : "i"(gobj + 2));
    return p;
}
static int *addr_s(void) {
    int *p;
    __asm__("leaq %c1(%%rip), %0" : "=r"(p) : "i"(sobj));
    return p;
}
#elif defined(__aarch64__)
#define CLOB "x0", "x1", "x2", "x3", "x4", "x5", "x6", "x7", "x8", "x9", "x10", \
             "x11", "x12", "x13", "x14", "x15", "x16", "x17", "x30", "memory"
static void calls(void) {
    __asm__ volatile("bl %0" : : "X"(target) : CLOB);
    __asm__ volatile("bl %c0" : : "i"(starget) : CLOB);
    __asm__ volatile("bl %0" : : "S"(starget) : CLOB);
}
#if defined(__APPLE__)
#define ADDR "adrp %0, %c1@PAGE\n\tadd %0, %0, %c1@PAGEOFF"
#else
#define ADDR "adrp %0, %c1\n\tadd %0, %0, :lo12:%c1"
#endif
static int *addr_g(void) {
    int *p;
    __asm__(ADDR : "=r"(p) : "S"(gobj + 2));
    return p;
}
static int *addr_s(void) {
    int *p;
    __asm__(ADDR : "=r"(p) : "i"(sobj));
    return p;
}
#endif

#if defined(__x86_64__) || defined(__aarch64__)
static int run(int v) {
    int r;
    calls();
#if defined(__x86_64__)
    __asm__("movl %1, %0" : "=r"(r) : "X"(v));
#else
    __asm__("mov %w0, %w1" : "=r"(r) : "X"(v));
#endif
    return hit + *addr_g() + *addr_s() + r - 9; /* 22 + 3 + 5 + 21 - 9 */
}
#else
static int run(int v) { return v * 2; }
#endif

int main(void) {
    volatile int v = 21;
    return run(v);
}
