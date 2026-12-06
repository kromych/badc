// void advance(struct body *b, int n, double dt): one symplectic Euler step
// of the N-body system, by hand. A body is seven doubles, 56 bytes: x, y, z
// at 0, 8, 16, vx, vy, vz at 24, 32, 40, mass at 48. Each pair's velocity
// update and each position update keep the C version's operations and
// their order, so the energies agree with it to the decimals printed.
// One source for x86-64 (System V and Win64) and AArch64.

#if defined(__APPLE__)
#define FN(name) _##name
#else
#define FN(name) name
#endif

    .text
    .globl FN(advance)
    .p2align 4
FN(advance):

#if defined(__x86_64__)
// r8 = bodies, rax = their end, r10 = bi, r11 = bj, xmm0 = dt. Win64 keeps
// xmm6-xmm15, so the five used here are saved there.
#if defined(_WIN32)
    sub     $88, %rsp
    movaps  %xmm6, (%rsp)
    movaps  %xmm7, 16(%rsp)
    movaps  %xmm8, 32(%rsp)
    movaps  %xmm9, 48(%rsp)
    movaps  %xmm10, 64(%rsp)
    mov     %rcx, %r8
    movslq  %edx, %r9
    movapd  %xmm2, %xmm0            // dt is the third argument
#else
    mov     %rdi, %r8
    movslq  %esi, %r9
#endif
    imul    $56, %r9, %rax
    add     %r8, %rax
    mov     %r8, %r10
1:  cmp     %rax, %r10              // each bi
    jae     3f
    lea     56(%r10), %r11
2:  cmp     %rax, %r11              // each bj after it
    jae     5f
    movsd   (%r10), %xmm1
    subsd   (%r11), %xmm1           // dx
    movsd   8(%r10), %xmm2
    subsd   8(%r11), %xmm2          // dy
    movsd   16(%r10), %xmm3
    subsd   16(%r11), %xmm3         // dz
    movapd  %xmm1, %xmm4
    mulsd   %xmm1, %xmm4
    movapd  %xmm2, %xmm5
    mulsd   %xmm2, %xmm5
    addsd   %xmm5, %xmm4
    movapd  %xmm3, %xmm5
    mulsd   %xmm3, %xmm5
    addsd   %xmm5, %xmm4            // d2
    sqrtsd  %xmm4, %xmm5
    mulsd   %xmm4, %xmm5            // d2 * sqrt(d2)
    movapd  %xmm0, %xmm6
    divsd   %xmm5, %xmm6            // mag
    movsd   48(%r10), %xmm7
    mulsd   %xmm6, %xmm7            // mi
    movsd   48(%r11), %xmm8
    mulsd   %xmm6, %xmm8            // mj
    movapd  %xmm1, %xmm9            // bi.v -= d * mj
    mulsd   %xmm8, %xmm9
    movsd   24(%r10), %xmm10
    subsd   %xmm9, %xmm10
    movsd   %xmm10, 24(%r10)
    movapd  %xmm2, %xmm9
    mulsd   %xmm8, %xmm9
    movsd   32(%r10), %xmm10
    subsd   %xmm9, %xmm10
    movsd   %xmm10, 32(%r10)
    movapd  %xmm3, %xmm9
    mulsd   %xmm8, %xmm9
    movsd   40(%r10), %xmm10
    subsd   %xmm9, %xmm10
    movsd   %xmm10, 40(%r10)
    mulsd   %xmm7, %xmm1            // bj.v += d * mi
    addsd   24(%r11), %xmm1
    movsd   %xmm1, 24(%r11)
    mulsd   %xmm7, %xmm2
    addsd   32(%r11), %xmm2
    movsd   %xmm2, 32(%r11)
    mulsd   %xmm7, %xmm3
    addsd   40(%r11), %xmm3
    movsd   %xmm3, 40(%r11)
    add     $56, %r11
    jmp     2b
5:  add     $56, %r10
    jmp     1b
3:  mov     %r8, %r10               // positions: p += dt * v
4:  cmp     %rax, %r10
    jae     6f
    movapd  %xmm0, %xmm1
    mulsd   24(%r10), %xmm1
    addsd   (%r10), %xmm1
    movsd   %xmm1, (%r10)
    movapd  %xmm0, %xmm1
    mulsd   32(%r10), %xmm1
    addsd   8(%r10), %xmm1
    movsd   %xmm1, 8(%r10)
    movapd  %xmm0, %xmm1
    mulsd   40(%r10), %xmm1
    addsd   16(%r10), %xmm1
    movsd   %xmm1, 16(%r10)
    add     $56, %r10
    jmp     4b
6:
#if defined(_WIN32)
    movaps  (%rsp), %xmm6
    movaps  16(%rsp), %xmm7
    movaps  32(%rsp), %xmm8
    movaps  48(%rsp), %xmm9
    movaps  64(%rsp), %xmm10
    add     $88, %rsp
#endif
    ret

#elif defined(__aarch64__)
// x0 = bodies, x3 = their end, x4 = bi, x5 = bj, d0 = dt; d16-d31 need no
// saving under AAPCS64.
    sxtw    x1, w1
    mov     x2, #56
    madd    x3, x1, x2, x0
    mov     x4, x0
1:  cmp     x4, x3                  // each bi
    b.hs    3f
    add     x5, x4, #56
2:  cmp     x5, x3                  // each bj after it
    b.hs    5f
    ldp     d16, d17, [x4]
    ldr     d18, [x4, #16]
    ldp     d19, d20, [x5]
    ldr     d21, [x5, #16]
    fsub    d16, d16, d19           // dx
    fsub    d17, d17, d20           // dy
    fsub    d18, d18, d21           // dz
    fmul    d22, d16, d16
    fmul    d23, d17, d17
    fadd    d22, d22, d23
    fmul    d23, d18, d18
    fadd    d22, d22, d23           // d2
    fsqrt   d23, d22
    fmul    d23, d22, d23           // d2 * sqrt(d2)
    fdiv    d24, d0, d23            // mag
    ldr     d25, [x4, #48]
    fmul    d25, d25, d24           // mi
    ldr     d26, [x5, #48]
    fmul    d26, d26, d24           // mj
    ldp     d27, d28, [x4, #24]     // bi.v -= d * mj
    ldr     d29, [x4, #40]
    fmul    d30, d16, d26
    fsub    d27, d27, d30
    fmul    d30, d17, d26
    fsub    d28, d28, d30
    fmul    d30, d18, d26
    fsub    d29, d29, d30
    stp     d27, d28, [x4, #24]
    str     d29, [x4, #40]
    ldp     d27, d28, [x5, #24]     // bj.v += d * mi
    ldr     d29, [x5, #40]
    fmul    d30, d16, d25
    fadd    d27, d30, d27
    fmul    d30, d17, d25
    fadd    d28, d30, d28
    fmul    d30, d18, d25
    fadd    d29, d30, d29
    stp     d27, d28, [x5, #24]
    str     d29, [x5, #40]
    add     x5, x5, #56
    b       2b
5:  add     x4, x4, #56
    b       1b
3:  mov     x4, x0                  // positions: p += dt * v
4:  cmp     x4, x3
    b.hs    6f
    ldp     d16, d17, [x4]
    ldr     d18, [x4, #16]
    ldp     d19, d20, [x4, #24]
    ldr     d21, [x4, #40]
    fmul    d19, d0, d19
    fadd    d16, d19, d16
    fmul    d20, d0, d20
    fadd    d17, d20, d17
    fmul    d21, d0, d21
    fadd    d18, d21, d18
    stp     d16, d17, [x4]
    str     d18, [x4, #16]
    add     x4, x4, #56
    b       4b
6:  ret

#else
#error "advance.S has x86-64 and AArch64 versions"
#endif
