// int64_t ipow_i64(int64_t base, int exp): base to the power exp, by
// squaring. It counts its call in g_math_calls, which gcd.S defines.
// One source for x86-64 (System V and Win64) and AArch64.

#if defined(__APPLE__)
#define FN(name) _##name
#define PAGE(s) s@PAGE
#define PAGEOFF(s) s@PAGEOFF
#else
#define FN(name) name
#define PAGE(s) s
#define PAGEOFF(s) :lo12:s
#endif

    .text
    .globl FN(ipow_i64)
    .p2align 4
FN(ipow_i64):
#if defined(__x86_64__)
#if defined(_WIN32)
    mov     %rcx, %r8               // r8 = base, edx = exp
#else
    mov     %rdi, %r8
    mov     %esi, %edx
#endif
    incl    FN(g_math_calls)(%rip)
    mov     $1, %eax
1:  test    %edx, %edx              // while exp > 0
    jle     3f
    test    $1, %dl
    jz      2f
    imul    %r8, %rax
2:  imul    %r8, %r8
    sar     $1, %edx
    jmp     1b
3:  ret
#elif defined(__aarch64__)
    adrp    x9, PAGE(FN(g_math_calls))
    ldr     w10, [x9, PAGEOFF(FN(g_math_calls))]
    add     w10, w10, #1
    str     w10, [x9, PAGEOFF(FN(g_math_calls))]
    mov     x2, x0                  // x2 = base, w1 = exp
    mov     x0, #1
1:  cmp     w1, #0                  // while exp > 0
    b.le    3f
    tbz     w1, #0, 2f
    mul     x0, x0, x2
2:  mul     x2, x2, x2
    asr     w1, w1, #1
    b       1b
3:  ret
#else
#error "pow.S has x86-64 and AArch64 versions"
#endif
