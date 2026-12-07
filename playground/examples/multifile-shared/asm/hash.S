// uint32_t fnv1a_32(const uint8_t *data, size_t len): FNV-1a, 32 bits.
// One source for x86-64 (System V and Win64) and AArch64.

#if defined(__APPLE__)
#define FN(name) _##name
#else
#define FN(name) name
#endif

    .text
    .globl FN(fnv1a_32)
    .p2align 4
FN(fnv1a_32):
#if defined(__x86_64__)
#if defined(_WIN32)
#define DATA %rcx
#define END %rdx
#else
#define DATA %rdi
#define END %rsi
#endif
    mov     $0x811c9dc5, %eax       // the offset basis
    add     DATA, END
1:  cmp     END, DATA
    je      2f
    movzbl  (DATA), %r8d
    xor     %r8d, %eax
    imul    $0x01000193, %eax, %eax // the FNV prime
    inc     DATA
    jmp     1b
2:  ret
#elif defined(__aarch64__)
    mov     w2, #0x9dc5             // the offset basis, 0x811c9dc5
    movk    w2, #0x811c, lsl #16
    mov     w3, #0x0193             // the FNV prime, 0x01000193
    movk    w3, #0x0100, lsl #16
    add     x1, x0, x1              // the end of the data
1:  cmp     x0, x1
    b.eq    2f
    ldrb    w4, [x0], #1
    eor     w2, w2, w4
    mul     w2, w2, w3
    b       1b
2:  mov     w0, w2
    ret
#else
#error "hash.S has x86-64 and AArch64 versions"
#endif
