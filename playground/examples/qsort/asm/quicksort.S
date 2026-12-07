// void quicksort(int *a, size_t n): sorts the n ints at a in place, by hand.
// Hoare's partition around the middle element splits a into a[0 .. j] and
// a[j + 1 .. n - 1]; the first part is sorted by a recursive call, the
// second by the next pass of the loop. a, n and the first part's length
// live in callee-saved registers across the call.
// One source for x86-64 (System V and Win64) and AArch64.

#if defined(__APPLE__)
#define FN(name) _##name
#else
#define FN(name) name
#endif

    .text
    .globl FN(quicksort)
    .p2align 4
FN(quicksort):

#if defined(__x86_64__)
// rbx = a, rbp = n, r12 = the first part's length, r8d = the pivot,
// r10 = i, r11 = j. Win64 passes a and n in rcx and rdx and has a call leave
// 32 bytes of home space; System V passes them in rdi and rsi.
#if defined(_WIN32)
#define ARG0 %rcx
#define ARG1 %rdx
#else
#define ARG0 %rdi
#define ARG1 %rsi
#endif
    push    %rbx
    push    %rbp
    push    %r12                    // rsp is 16-aligned at the call
#if defined(_WIN32)
    sub     $32, %rsp
#endif
    mov     ARG0, %rbx
    mov     ARG1, %rbp
1:  cmp     $2, %rbp                // n < 2 is sorted
    jb      5f
    lea     -1(%rbp), %r11
    mov     %r11, %rax
    shr     $1, %rax
    mov     (%rbx,%rax,4), %r8d     // pivot = a[(n - 1) / 2]
    xor     %r10d, %r10d
2:  mov     (%rbx,%r10,4), %eax     // i past the elements below the pivot
    cmp     %r8d, %eax
    jge     3f
    inc     %r10
    jmp     2b
3:  mov     (%rbx,%r11,4), %r9d     // j before the elements above it
    cmp     %r8d, %r9d
    jle     4f
    dec     %r11
    jmp     3b
4:  cmp     %r11, %r10
    jae     6f
    mov     %r9d, (%rbx,%r10,4)     // swap a[i] and a[j]
    mov     %eax, (%rbx,%r11,4)
    inc     %r10
    dec     %r11
    jmp     2b
6:  lea     1(%r11), %r12
    mov     %rbx, ARG0
    mov     %r12, ARG1
    call    FN(quicksort)           // a[0 .. j]
    lea     (%rbx,%r12,4), %rbx     // then a[j + 1 .. n - 1]
    sub     %r12, %rbp
    jmp     1b
5:
#if defined(_WIN32)
    add     $32, %rsp
#endif
    pop     %r12
    pop     %rbp
    pop     %rbx
    ret

#elif defined(__aarch64__)
// x19 = a, x20 = n, x21 = the first part's length, w8 = the pivot, x9 = i,
// x10 = j, w11 = a[i], w12 = a[j].
    stp     x29, x30, [sp, #-48]!
    mov     x29, sp
    stp     x19, x20, [sp, #16]
    str     x21, [sp, #32]
    mov     x19, x0
    mov     x20, x1
1:  cmp     x20, #2                 // n < 2 is sorted
    b.lo    5f
    sub     x10, x20, #1
    lsr     x9, x10, #1
    ldr     w8, [x19, x9, lsl #2]   // pivot = a[(n - 1) / 2]
    mov     x9, #0
2:  ldr     w11, [x19, x9, lsl #2]  // i past the elements below the pivot
    cmp     w11, w8
    b.ge    3f
    add     x9, x9, #1
    b       2b
3:  ldr     w12, [x19, x10, lsl #2] // j before the elements above it
    cmp     w12, w8
    b.le    4f
    sub     x10, x10, #1
    b       3b
4:  cmp     x9, x10
    b.hs    6f
    str     w12, [x19, x9, lsl #2]  // swap a[i] and a[j]
    str     w11, [x19, x10, lsl #2]
    add     x9, x9, #1
    sub     x10, x10, #1
    b       2b
6:  add     x21, x10, #1
    mov     x0, x19
    mov     x1, x21
    bl      FN(quicksort)           // a[0 .. j]
    add     x19, x19, x21, lsl #2   // then a[j + 1 .. n - 1]
    sub     x20, x20, x21
    b       1b
5:  ldr     x21, [sp, #32]
    ldp     x19, x20, [sp, #16]
    ldp     x29, x30, [sp], #48
    ret

#else
#error "quicksort.S has x86-64 and AArch64 versions"
#endif
