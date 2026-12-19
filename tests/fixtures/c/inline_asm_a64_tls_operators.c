/* AArch64 ELF thread-local relocation operators in function-body inline asm:
 * the local-exec `add` pair, with the `lsl #12` gcc writes and without, and
 * load offset (`:tprel_hi12:`, `:tprel_lo12_nc:`), the `movz` / `movk`
 * groups (`:tprel_g1:`, `:tprel_g0_nc:`), the initial-exec GOT load
 * (`:gottprel:`, `:gottprel_lo12:`) and the TLS descriptor call
 * (`:tlsdesc:`, `:tlsdesc_lo12:`, `.tlsdesccall`). Each address is compared
 * with the one C takes. Mach-O and COFF have none of these operators. */

__thread int tv;
__thread long tw[2];

#if defined(__aarch64__) && defined(__ELF__)
static long tp(void) {
    long r;
    __asm__("mrs %0, tpidr_el0" : "=r"(r));
    return r;
}

static int *le_add(void) {
    int *r;
    __asm__("mrs %0, tpidr_el0\n\t"
            "add %0, %0, #:tprel_hi12:tv, lsl #12\n\t"
            "add %0, %0, #:tprel_lo12_nc:tv"
            : "=r"(r));
    return r;
}

static long le_load(void) {
    long r, base;
    __asm__("mrs %1, tpidr_el0\n\t"
            "add %1, %1, :tprel_hi12:tw+8\n\t"
            "ldr %0, [%1, :tprel_lo12_nc:tw+8]"
            : "=r"(r), "=&r"(base));
    return r;
}

static long le_movw(void) {
    long off;
    __asm__("movz %0, #:tprel_g1:tw\n\t"
            "movk %0, #:tprel_g0_nc:tw"
            : "=r"(off));
    return off;
}

static long ie_offset(void) {
    long off;
    __asm__("adrp %0, :gottprel:tv\n\t"
            "ldr %0, [%0, :gottprel_lo12:tv]"
            : "=r"(off));
    return off;
}

static long desc_offset(void) {
    register long x0 __asm__("x0");
    __asm__("adrp x0, :tlsdesc:tw\n\t"
            "ldr x1, [x0, :tlsdesc_lo12:tw]\n\t"
            "add x0, x0, :tlsdesc_lo12:tw\n\t"
            ".tlsdesccall tw\n\t"
            "blr x1"
            : "=r"(x0)
            :
            : "x1", "x30", "cc", "memory");
    return x0;
}

int main(void) {
    tv = 40;
    tw[1] = 2;
    if (le_add() != &tv)
        return 1;
    if (le_load() != 2)
        return 2;
    if (tp() + le_movw() != (long)&tw[0])
        return 3;
    if (tp() + ie_offset() != (long)&tv)
        return 4;
    if (tp() + desc_offset() != (long)&tw[0])
        return 5;
    return tv + (int)tw[1];
}
#else
int main(void) {
    tv = 40;
    tw[1] = 2;
    return tv + (int)tw[1];
}
#endif
