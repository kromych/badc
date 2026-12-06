// The two loops of the C version, vectorized by hand: AVX2 on x86-64
// (System V and Win64), NEON on AArch64. sum_i32 keeps two accumulators so
// consecutive additions do not wait on each other, then reduces them across
// lanes; both loops finish the remainder one element at a time.

#if defined(__APPLE__)
#define FN(name) _##name
#else
#define FN(name) name
#endif

    .text
    .globl FN(sum_i32)
    .globl FN(add_f32)

#if defined(__x86_64__)
// The arguments move to r8-r11, volatile in both conventions; only
// ymm0-ymm5 are used, which Win64 does not preserve either.

// int32_t sum_i32(const int32_t *a, int n)
    .p2align 4
FN(sum_i32):
#if defined(_WIN32)
    mov     %rcx, %r8
    movslq  %edx, %r9
#else
    mov     %rdi, %r8
    movslq  %esi, %r9
#endif
    vpxor   %xmm0, %xmm0, %xmm0
    vpxor   %xmm1, %xmm1, %xmm1
    xor     %eax, %eax              // i
    mov     %r9, %rcx
    and     $-16, %rcx              // 16 elements per iteration
1:  cmp     %rcx, %rax
    jge     2f
    vpaddd  (%r8,%rax,4), %ymm0, %ymm0
    vpaddd  32(%r8,%rax,4), %ymm1, %ymm1
    add     $16, %rax
    jmp     1b
2:  vpaddd  %ymm1, %ymm0, %ymm0
    vextracti128 $1, %ymm0, %xmm1
    vpaddd  %xmm1, %xmm0, %xmm0
    vpshufd $0x4e, %xmm0, %xmm1
    vpaddd  %xmm1, %xmm0, %xmm0
    vpshufd $0xb1, %xmm0, %xmm1
    vpaddd  %xmm1, %xmm0, %xmm0
    vmovd   %xmm0, %edx
3:  cmp     %r9, %rax
    jge     4f
    add     (%r8,%rax,4), %edx
    inc     %rax
    jmp     3b
4:  mov     %edx, %eax
    vzeroupper
    ret

// void add_f32(float *out, const float *a, const float *b, int n)
    .p2align 4
FN(add_f32):
#if defined(_WIN32)
    mov     %rcx, %r10              // out
    mov     %rdx, %r11              // a; b is already in r8
    movslq  %r9d, %r9
#else
    mov     %rdi, %r10
    mov     %rsi, %r11
    mov     %rdx, %r8
    movslq  %ecx, %r9
#endif
    xor     %eax, %eax
    mov     %r9, %rcx
    and     $-8, %rcx               // 8 floats per iteration
1:  cmp     %rcx, %rax
    jge     2f
    vmovups (%r11,%rax,4), %ymm0
    vaddps  (%r8,%rax,4), %ymm0, %ymm0
    vmovups %ymm0, (%r10,%rax,4)
    add     $8, %rax
    jmp     1b
2:  cmp     %r9, %rax
    jge     3f
    vmovss  (%r11,%rax,4), %xmm0
    vaddss  (%r8,%rax,4), %xmm0, %xmm0
    vmovss  %xmm0, (%r10,%rax,4)
    inc     %rax
    jmp     2b
3:  vzeroupper
    ret

#elif defined(__aarch64__)
// int32_t sum_i32(const int32_t *a, int n): a in x0, n in w1.
    .p2align 4
FN(sum_i32):
    movi    v0.4s, #0
    movi    v1.4s, #0
    sxtw    x1, w1
    mov     x2, #0                  // i
    and     x3, x1, #-8             // 8 elements per iteration
1:  cmp     x2, x3
    b.ge    2f
    add     x4, x0, x2, lsl #2
    ldp     q2, q3, [x4]
    add     v0.4s, v0.4s, v2.4s
    add     v1.4s, v1.4s, v3.4s
    add     x2, x2, #8
    b       1b
2:  add     v0.4s, v0.4s, v1.4s
    addv    s0, v0.4s
    fmov    w5, s0
3:  cmp     x2, x1
    b.ge    4f
    ldr     w6, [x0, x2, lsl #2]
    add     w5, w5, w6
    add     x2, x2, #1
    b       3b
4:  mov     w0, w5
    ret

// void add_f32(float *out, const float *a, const float *b, int n):
// out, a, b in x0-x2, n in w3.
    .p2align 4
FN(add_f32):
    sxtw    x3, w3
    mov     x4, #0                  // i
    and     x5, x3, #-4             // 4 floats per iteration
1:  cmp     x4, x5
    b.ge    2f
    lsl     x6, x4, #2
    ldr     q0, [x1, x6]
    ldr     q1, [x2, x6]
    fadd    v0.4s, v0.4s, v1.4s
    str     q0, [x0, x6]
    add     x4, x4, #4
    b       1b
2:  cmp     x4, x3
    b.ge    3f
    ldr     s0, [x1, x4, lsl #2]
    ldr     s1, [x2, x4, lsl #2]
    fadd    s0, s0, s1
    str     s0, [x0, x4, lsl #2]
    add     x4, x4, #1
    b       2b
3:  ret

#else
#error "sum.S has x86-64 and AArch64 versions"
#endif
