// clang's AArch64 `__builtin_sponentry()` is the stack pointer a function
// is entered with: 16-byte aligned (AAPCS64, at a public interface), above
// the function's own frame, and where the arguments the caller passes on
// the stack start. An inlined read gives the function it is inlined into.
#include <stdarg.h>

// Past eight named integer arguments, the variadic ones are on the stack
// from the entry stack pointer (AAPCS64, Apple and Windows arm64 alike).
// After `va_start`, a va_list's first word is the next one's address: the
// pointer itself on Apple and Windows, `__stack` on AAPCS64.
// TODO(#2958): `ap.__stack` once the AAPCS64 va_list is a structure.
__attribute__((noinline)) int first_on_stack(long a1, long a2, long a3, long a4, long a5,
                                             long a6, long a7, long a8, ...) {
    va_list ap;
    va_start(ap, a8);
    char *next = *(char **)&ap;
    long x = va_arg(ap, long);
    va_end(ap);
    return next == (char *)__builtin_sponentry() ? (int)(a1 + a8 + x) : -1;
}

__attribute__((noinline)) int below_entry(int n) {
    volatile char buf[4096];
    buf[n] = 1;
    char *sp = __builtin_sponentry();
    return (char *)&buf[4095] < sp && ((unsigned long)sp & 15) == 0 && buf[n] == 1;
}

static inline __attribute__((always_inline)) void *inlined_entry(void) {
    return __builtin_sponentry();
}

__attribute__((noinline)) int same_when_inlined(void) {
    return inlined_entry() == __builtin_sponentry();
}

// The callee is entered with the caller's stack pointer at the call, which
// lies below the caller's own entry.
__attribute__((noinline)) void *entry_of_callee(void) { return __builtin_sponentry(); }

__attribute__((noinline)) int callee_below(void) {
    char *mine = __builtin_sponentry();
    char *its = entry_of_callee();
    return its < mine && ((unsigned long)its & 15) == 0;
}

int main(void) {
    if (first_on_stack(1, 2, 3, 4, 5, 6, 7, 8, 100L) != 109)
        return 1;
    if (!below_entry(7))
        return 2;
    if (!same_when_inlined())
        return 3;
    if (!callee_below())
        return 4;
    return 0;
}
