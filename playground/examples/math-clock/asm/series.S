// double series(int n): the sum of sin(x) cos(x) + exp(-x) + sqrt(x) over
// x = i * 0.01, i = 1 .. n, by hand. sin, cos and exp are the C library's,
// sqrt is the instruction; the operations and their order are the C
// version's, so the sum agrees with it to the decimals printed.
// One source for x86-64 (System V and Win64) and AArch64.

#if defined(__APPLE__)
#define FN(name) _##name
#else
#define FN(name) name
#endif

    .text
    .globl FN(series)
    .p2align 4
FN(series):

#if defined(__x86_64__)
// ebx = i, ebp = n; the sum, x and the partial term live in the frame, as
// every xmm register a call may change. Win64 keeps 32 bytes of home space
// below them.
#if defined(_WIN32)
#define ARG %ecx
#define SUM 32(%rsp)
#define X 40(%rsp)
#define TERM 48(%rsp)
#define FRAME 56
#else
#define ARG %edi
#define SUM (%rsp)
#define X 8(%rsp)
#define TERM 16(%rsp)
#define FRAME 24
#endif
    push    %rbx
    push    %rbp
    sub     $FRAME, %rsp            // rsp is 16-aligned at the calls
    mov     ARG, %ebp
    mov     $1, %ebx
    pxor    %xmm0, %xmm0
    movsd   %xmm0, SUM
1:  cmp     %ebp, %ebx
    jg      2f
    cvtsi2sd %ebx, %xmm0
    mulsd   .Lhundredth(%rip), %xmm0
    movsd   %xmm0, X                // x = i * 0.01
    call    FN(sin)
    movsd   %xmm0, TERM
    movsd   X, %xmm0
    call    FN(cos)
    mulsd   TERM, %xmm0
    movsd   %xmm0, TERM             // sin(x) * cos(x)
    pxor    %xmm0, %xmm0
    subsd   X, %xmm0                // -x
    call    FN(exp)
    addsd   TERM, %xmm0             // + exp(-x)
    sqrtsd  X, %xmm1
    addsd   %xmm1, %xmm0            // + sqrt(x)
    addsd   SUM, %xmm0
    movsd   %xmm0, SUM
    inc     %ebx
    jmp     1b
2:  movsd   SUM, %xmm0
    add     $FRAME, %rsp
    pop     %rbp
    pop     %rbx
    ret

    .p2align 3
.Lhundredth:
    .quad   0x3f847ae147ae147b      // 0.01

#elif defined(__aarch64__)
// w19 = i, w20 = n, x21 = 0.01's bits; d8 = the sum, d9 = x, d10 = the
// partial term, kept across the calls in callee-saved registers.
    stp     x29, x30, [sp, #-64]!
    mov     x29, sp
    stp     x19, x20, [sp, #16]
    str     x21, [sp, #32]
    stp     d8, d9, [sp, #40]
    str     d10, [sp, #56]
    mov     w20, w0
    mov     w19, #1
    movz    x21, #0x147b
    movk    x21, #0x47ae, lsl #16
    movk    x21, #0x7ae1, lsl #32
    movk    x21, #0x3f84, lsl #48
    fmov    d8, xzr
1:  cmp     w19, w20
    b.gt    2f
    scvtf   d0, w19
    fmov    d1, x21
    fmul    d9, d0, d1              // x = i * 0.01
    fmov    d0, d9
    bl      FN(sin)
    fmov    d10, d0
    fmov    d0, d9
    bl      FN(cos)
    fmul    d10, d10, d0            // sin(x) * cos(x)
    fneg    d0, d9
    bl      FN(exp)
    fadd    d0, d10, d0             // + exp(-x)
    fsqrt   d1, d9
    fadd    d0, d0, d1              // + sqrt(x)
    fadd    d8, d8, d0
    add     w19, w19, #1
    b       1b
2:  fmov    d0, d8
    ldr     d10, [sp, #56]
    ldp     d8, d9, [sp, #40]
    ldr     x21, [sp, #32]
    ldp     x19, x20, [sp, #16]
    ldp     x29, x30, [sp], #64
    ret

#else
#error "series.S has x86-64 and AArch64 versions"
#endif
