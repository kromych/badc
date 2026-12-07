// int64_t gcd_i64(int64_t a, int64_t b): Euclid's algorithm on |a| and |b|.
// It counts its call in g_math_calls, the int this file defines for pow.S
// too. One source for x86-64 (System V and Win64) and AArch64.

#if defined(__APPLE__)
#define FN(name) _##name
#define PAGE(s) s@PAGE
#define PAGEOFF(s) s@PAGEOFF
#else
#define FN(name) name
#define PAGE(s) s
#define PAGEOFF(s) :lo12:s
#endif

    .data
    .globl FN(g_math_calls)
    .p2align 2
FN(g_math_calls):
    .long   0

    .text
    .globl FN(gcd_i64)
    .p2align 4
FN(gcd_i64):
#if defined(__x86_64__)
#if defined(_WIN32)
    mov     %rcx, %rax
    mov     %rdx, %rcx
#else
    mov     %rdi, %rax
    mov     %rsi, %rcx
#endif
    incl    FN(g_math_calls)(%rip)
    mov     %rax, %rdx              // rax = |a|
    neg     %rdx
    cmovns  %rdx, %rax
    mov     %rcx, %rdx              // rcx = |b|
    neg     %rdx
    cmovns  %rdx, %rcx
1:  test    %rcx, %rcx              // while b != 0: a, b = b, a % b
    jz      2f
    cqo
    idiv    %rcx
    mov     %rcx, %rax
    mov     %rdx, %rcx
    jmp     1b
2:  ret
#elif defined(__aarch64__)
    adrp    x9, PAGE(FN(g_math_calls))
    ldr     w10, [x9, PAGEOFF(FN(g_math_calls))]
    add     w10, w10, #1
    str     w10, [x9, PAGEOFF(FN(g_math_calls))]
    cmp     x0, #0                  // x0 = |a|, x1 = |b|
    cneg    x0, x0, lt
    cmp     x1, #0
    cneg    x1, x1, lt
1:  cbz     x1, 2f                  // while b != 0: a, b = b, a % b
    sdiv    x2, x0, x1
    msub    x2, x2, x1, x0
    mov     x0, x1
    mov     x1, x2
    b       1b
2:  ret
#else
#error "gcd.S has x86-64 and AArch64 versions"
#endif
