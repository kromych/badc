#include <stdint.h>
#include <stdio.h>

static uint64_t add_via_asm(uint64_t a, uint64_t b) {
    uint64_t out;
#if defined(__x86_64__)
    __asm__("addq %2, %0" : "=r"(out) : "0"(a), "r"(b));
#elif defined(__aarch64__)
    __asm__("add %0, %1, %2" : "=r"(out) : "r"(a), "r"(b));
#else
    out = a + b;
#endif
    return out;
}

int main(void) {
    printf("20 + 22 = %llu\n", (unsigned long long)add_via_asm(20, 22));
    return 0;
}
