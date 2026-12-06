// void search(struct board *b, int filled): the backtracking search of the
// C version, by hand. It fills the empty cell with the fewest candidates,
// tries them in increasing order, and stops at a second solution; the
// first is copied to the solution. The board, as main.c declares it:
//   used[27]   the digits in each row, column and box, as 9-bit masks
//   found      the solutions so far
//   nodes      the calls so far
//   unit[81]   each cell's row, column and box, as indices into used
//   cell[81]   the digits, 0 for an empty cell
//   solution[81] the first solution's digits
// One source for x86-64 (System V and Win64) and AArch64.

#if defined(__APPLE__)
#define FN(name) _##name
#else
#define FN(name) name
#endif

#define FOUND 108
#define NODES 112
#define UNIT 120
#define CELL 363
#define SOLUTION 444

    .text
    .globl FN(search)
    .p2align 4
FN(search):

#if defined(__x86_64__)
// rbx = b, ebp = filled, r12 = the best cell, r13d = its candidates left,
// r14d = the one tried, r15 = its unit entry: callee-saved in both
// conventions. Win64 passes b and filled in rcx and edx and has a call
// leave 32 bytes of home space; System V passes them in rdi and esi.
#if defined(_WIN32)
#define ARG0 %rcx
#define ARG1 %edx
#define FRAME 40
#else
#define ARG0 %rdi
#define ARG1 %esi
#define FRAME 8
#endif
    push    %rbx
    push    %rbp
    push    %r12
    push    %r13
    push    %r14
    push    %r15
    sub     $FRAME, %rsp            // rsp is 16-aligned at the call
    mov     ARG0, %rbx
    mov     ARG1, %ebp
    incq    NODES(%rbx)
    cmp     $81, %ebp
    jne     .Lscan
    mov     FOUND(%rbx), %eax       // a solution: keep the first
    incl    FOUND(%rbx)
    test    %eax, %eax
    jnz     .Lreturn
    xor     %ecx, %ecx
.Lcopy:
    movzbl  CELL(%rbx,%rcx), %eax
    mov     %al, SOLUTION(%rbx,%rcx)
    inc     %ecx
    cmp     $81, %ecx
    jne     .Lcopy
    jmp     .Lreturn

// ecx = the cell, r8d = the fewest candidates so far.
.Lscan:
    xor     %r12d, %r12d
    mov     $10, %r8d
    xor     %r13d, %r13d
    xor     %ecx, %ecx
.Lcell:
    cmp     $81, %ecx
    jae     .Ltry
    cmp     $1, %r8d                // one candidate cannot be beaten
    jbe     .Ltry
    cmpb    $0, CELL(%rbx,%rcx)
    jne     .Lnextcell
    lea     (%rcx,%rcx,2), %rax
    movzbl  UNIT(%rbx,%rax), %edx
    mov     (%rbx,%rdx,4), %r9d
    movzbl  UNIT+1(%rbx,%rax), %edx
    or      (%rbx,%rdx,4), %r9d
    movzbl  UNIT+2(%rbx,%rax), %edx
    or      (%rbx,%rdx,4), %r9d
    not     %r9d
    and     $0x1ff, %r9d            // the cell's candidates
    xor     %r10d, %r10d
    mov     %r9d, %r11d
.Lcount:
    test    %r11d, %r11d
    jz      .Lcounted
    lea     -1(%r11), %eax
    and     %eax, %r11d
    inc     %r10d
    jmp     .Lcount
.Lcounted:
    cmp     %r8d, %r10d
    jae     .Lnextcell
    mov     %rcx, %r12
    mov     %r10d, %r8d
    mov     %r9d, %r13d
.Lnextcell:
    inc     %ecx
    jmp     .Lcell

.Ltry:
    lea     (%r12,%r12,2), %r15
    lea     UNIT(%rbx,%r15), %r15
.Lnext:
    test    %r13d, %r13d
    jz      .Lclear
    cmpl    $2, FOUND(%rbx)
    jge     .Lclear
    mov     %r13d, %r14d
    neg     %r14d
    and     %r13d, %r14d            // the lowest candidate
    bsf     %r14d, %eax
    inc     %eax
    mov     %al, CELL(%rbx,%r12)
    movzbl  (%r15), %eax
    or      %r14d, (%rbx,%rax,4)
    movzbl  1(%r15), %eax
    or      %r14d, (%rbx,%rax,4)
    movzbl  2(%r15), %eax
    or      %r14d, (%rbx,%rax,4)
    mov     %rbx, ARG0
    lea     1(%rbp), ARG1
    call    FN(search)
    mov     %r14d, %ecx
    not     %ecx
    movzbl  (%r15), %eax
    and     %ecx, (%rbx,%rax,4)
    movzbl  1(%r15), %eax
    and     %ecx, (%rbx,%rax,4)
    movzbl  2(%r15), %eax
    and     %ecx, (%rbx,%rax,4)
    lea     -1(%r13), %eax
    and     %eax, %r13d
    jmp     .Lnext
.Lclear:
    movb    $0, CELL(%rbx,%r12)
.Lreturn:
    add     $FRAME, %rsp
    pop     %r15
    pop     %r14
    pop     %r13
    pop     %r12
    pop     %rbp
    pop     %rbx
    ret

#elif defined(__aarch64__)
// x19 = b, w20 = filled, x21 = the best cell, w22 = its candidates left,
// w23 = the one tried, x24 = its unit entry.
    stp     x29, x30, [sp, #-64]!
    mov     x29, sp
    stp     x19, x20, [sp, #16]
    stp     x21, x22, [sp, #32]
    stp     x23, x24, [sp, #48]
    mov     x19, x0
    mov     w20, w1
    ldr     x9, [x19, #NODES]
    add     x9, x9, #1
    str     x9, [x19, #NODES]
    cmp     w20, #81
    b.ne    .Lscan
    ldr     w9, [x19, #FOUND]       // a solution: keep the first
    add     w10, w9, #1
    str     w10, [x19, #FOUND]
    cbnz    w9, .Lreturn
    mov     x9, #0
.Lcopy:
    add     x10, x19, x9
    ldrb    w11, [x10, #CELL]
    strb    w11, [x10, #SOLUTION]
    add     x9, x9, #1
    cmp     x9, #81
    b.ne    .Lcopy
    b       .Lreturn

// x9 = the cell, w10 = the fewest candidates so far.
.Lscan:
    mov     x21, #0
    mov     w10, #10
    mov     w22, #0
    mov     x9, #0
.Lcell:
    cmp     x9, #81
    b.hs    .Ltry
    cmp     w10, #1                 // one candidate cannot be beaten
    b.ls    .Ltry
    add     x11, x19, x9
    ldrb    w12, [x11, #CELL]
    cbnz    w12, .Lnextcell
    add     x11, x9, x9, lsl #1
    add     x11, x19, x11
    ldrb    w12, [x11, #UNIT]
    ldr     w13, [x19, x12, lsl #2]
    ldrb    w12, [x11, #UNIT + 1]
    ldr     w14, [x19, x12, lsl #2]
    orr     w13, w13, w14
    ldrb    w12, [x11, #UNIT + 2]
    ldr     w14, [x19, x12, lsl #2]
    orr     w13, w13, w14
    mov     w14, #0x1ff
    bic     w13, w14, w13           // the cell's candidates
    mov     w14, #0
    mov     w15, w13
.Lcount:
    cbz     w15, .Lcounted
    sub     w12, w15, #1
    and     w15, w15, w12
    add     w14, w14, #1
    b       .Lcount
.Lcounted:
    cmp     w14, w10
    b.hs    .Lnextcell
    mov     x21, x9
    mov     w10, w14
    mov     w22, w13
.Lnextcell:
    add     x9, x9, #1
    b       .Lcell

.Ltry:
    add     x24, x21, x21, lsl #1
    add     x24, x19, x24
    add     x24, x24, #UNIT
.Lnext:
    cbz     w22, .Lclear
    ldr     w9, [x19, #FOUND]
    cmp     w9, #2
    b.ge    .Lclear
    neg     w23, w22
    and     w23, w22, w23           // the lowest candidate
    rbit    w9, w23
    clz     w9, w9
    add     w9, w9, #1
    add     x10, x19, x21
    strb    w9, [x10, #CELL]
    ldrb    w9, [x24]
    ldr     w10, [x19, x9, lsl #2]
    orr     w10, w10, w23
    str     w10, [x19, x9, lsl #2]
    ldrb    w9, [x24, #1]
    ldr     w10, [x19, x9, lsl #2]
    orr     w10, w10, w23
    str     w10, [x19, x9, lsl #2]
    ldrb    w9, [x24, #2]
    ldr     w10, [x19, x9, lsl #2]
    orr     w10, w10, w23
    str     w10, [x19, x9, lsl #2]
    mov     x0, x19
    add     w1, w20, #1
    bl      FN(search)
    ldrb    w9, [x24]
    ldr     w10, [x19, x9, lsl #2]
    bic     w10, w10, w23
    str     w10, [x19, x9, lsl #2]
    ldrb    w9, [x24, #1]
    ldr     w10, [x19, x9, lsl #2]
    bic     w10, w10, w23
    str     w10, [x19, x9, lsl #2]
    ldrb    w9, [x24, #2]
    ldr     w10, [x19, x9, lsl #2]
    bic     w10, w10, w23
    str     w10, [x19, x9, lsl #2]
    sub     w9, w22, #1
    and     w22, w22, w9
    b       .Lnext
.Lclear:
    add     x10, x19, x21
    strb    wzr, [x10, #CELL]
.Lreturn:
    ldp     x23, x24, [sp, #48]
    ldp     x21, x22, [sp, #32]
    ldp     x19, x20, [sp, #16]
    ldp     x29, x30, [sp], #64
    ret

#else
#error "search.S has x86-64 and AArch64 versions"
#endif
