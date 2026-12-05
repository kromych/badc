// long place(unsigned cols, unsigned left, unsigned right, unsigned full):
// the N-queens count below one row, by hand. The four masks live in
// callee-saved registers across the recursive call; a row's free squares
// are full & ~(cols | left | right), and x & -x isolates the lowest.
// One source for x86-64 (System V and Win64) and AArch64; the C driver
// prints the counts.

#if defined(__APPLE__)
#define FN(name) _##name
#else
#define FN(name) name
#endif

    .text
    .globl FN(place)
    .p2align 4
FN(place):

#if defined(__x86_64__) && defined(_WIN32)
// Win64: cols, left, right, full in ecx, edx, r8d, r9d; rbx, rsi, rdi and
// r12-r14 are callee-saved, and a call leaves 32 bytes of home space.
    cmp     %r9d, %ecx
    je      .Lone
    push    %rbx
    push    %rsi
    push    %rdi
    push    %r12
    push    %r13
    push    %r14
    sub     $40, %rsp
    mov     %ecx, %r12d             // cols
    mov     %edx, %r13d             // left
    mov     %r8d, %r14d             // right
    mov     %r9d, %edi              // full
    mov     %ecx, %ebx
    or      %edx, %ebx
    or      %r8d, %ebx
    not     %ebx
    and     %r9d, %ebx              // free squares
    xor     %esi, %esi              // count
.Lnext:
    test    %ebx, %ebx
    jz      .Ldone
    mov     %ebx, %eax
    neg     %eax
    and     %ebx, %eax              // lowest free square
    xor     %eax, %ebx
    mov     %r12d, %ecx
    or      %eax, %ecx
    mov     %r13d, %edx
    or      %eax, %edx
    shl     $1, %edx
    mov     %r14d, %r8d
    or      %eax, %r8d
    shr     $1, %r8d
    mov     %edi, %r9d
    call    FN(place)
    add     %rax, %rsi
    jmp     .Lnext
.Ldone:
    mov     %rsi, %rax
    add     $40, %rsp
    pop     %r14
    pop     %r13
    pop     %r12
    pop     %rdi
    pop     %rsi
    pop     %rbx
    ret
.Lone:
    mov     $1, %eax
    ret

#elif defined(__x86_64__)
// System V: cols, left, right, full in edi, esi, edx, ecx; rbx, rbp and
// r12-r15 are callee-saved.
    cmp     %ecx, %edi
    je      .Lone
    push    %rbx
    push    %rbp
    push    %r12
    push    %r13
    push    %r14
    push    %r15
    sub     $8, %rsp                // rsp is 16-aligned at the call
    mov     %edi, %r12d             // cols
    mov     %esi, %r13d             // left
    mov     %edx, %r14d             // right
    mov     %ecx, %r15d             // full
    mov     %edi, %ebx
    or      %esi, %ebx
    or      %edx, %ebx
    not     %ebx
    and     %ecx, %ebx              // free squares
    xor     %ebp, %ebp              // count
.Lnext:
    test    %ebx, %ebx
    jz      .Ldone
    mov     %ebx, %eax
    neg     %eax
    and     %ebx, %eax              // lowest free square
    xor     %eax, %ebx
    mov     %r12d, %edi
    or      %eax, %edi
    mov     %r13d, %esi
    or      %eax, %esi
    shl     $1, %esi
    mov     %r14d, %edx
    or      %eax, %edx
    shr     $1, %edx
    mov     %r15d, %ecx
    call    FN(place)
    add     %rax, %rbp
    jmp     .Lnext
.Ldone:
    mov     %rbp, %rax
    add     $8, %rsp
    pop     %r15
    pop     %r14
    pop     %r13
    pop     %r12
    pop     %rbp
    pop     %rbx
    ret
.Lone:
    mov     $1, %eax
    ret

#elif defined(__aarch64__)
// AAPCS64: cols, left, right, full in w0-w3; x19-x24 are callee-saved.
    cmp     w0, w3
    b.eq    .Lone
    stp     x29, x30, [sp, #-64]!
    mov     x29, sp
    stp     x19, x20, [sp, #16]
    stp     x21, x22, [sp, #32]
    stp     x23, x24, [sp, #48]
    mov     w19, w0                 // cols
    mov     w20, w1                 // left
    mov     w21, w2                 // right
    mov     w22, w3                 // full
    orr     w23, w0, w1
    orr     w23, w23, w2
    bic     w23, w3, w23            // free squares
    mov     x24, #0                 // count
.Lnext:
    cbz     w23, .Ldone
    neg     w9, w23
    and     w9, w23, w9             // lowest free square
    eor     w23, w23, w9
    orr     w0, w19, w9
    orr     w1, w20, w9
    lsl     w1, w1, #1
    orr     w2, w21, w9
    lsr     w2, w2, #1
    mov     w3, w22
    bl      FN(place)
    add     x24, x24, x0
    b       .Lnext
.Ldone:
    mov     x0, x24
    ldp     x23, x24, [sp, #48]
    ldp     x21, x22, [sp, #32]
    ldp     x19, x20, [sp, #16]
    ldp     x29, x30, [sp], #64
    ret
.Lone:
    mov     x0, #1
    ret

#else
#error "place.S has x86-64 and AArch64 versions"
#endif
