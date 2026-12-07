// A shared library from two assembly files: checksum_tagged, here, calls
// fnv1a_32 in hash.S, and the library exports both.
//   uint32_t checksum_tagged(uint32_t tag, const uint8_t *data, size_t len):
//   (tag * 2654435761) ^ fnv1a_32(data, len)
// One source for x86-64 (System V and Win64) and AArch64.

#if defined(__APPLE__)
#define FN(name) _##name
#else
#define FN(name) name
#endif

    .text
    .globl FN(checksum_tagged)
    .p2align 4
FN(checksum_tagged):
#if defined(__x86_64__) && defined(_WIN32)
    push    %rbx                    // rsp is 16-aligned at the call
    sub     $32, %rsp               // home space for the callee
    imul    $0x9e3779b1, %ecx, %ebx
    mov     %rdx, %rcx
    mov     %r8, %rdx
    call    FN(fnv1a_32)
    xor     %ebx, %eax
    add     $32, %rsp
    pop     %rbx
    ret
#elif defined(__x86_64__)
    push    %rbx                    // rsp is 16-aligned at the call
    imul    $0x9e3779b1, %edi, %ebx
    mov     %rsi, %rdi
    mov     %rdx, %rsi
    call    FN(fnv1a_32)
    xor     %ebx, %eax
    pop     %rbx
    ret
#elif defined(__aarch64__)
    stp     x29, x30, [sp, #-32]!
    mov     x29, sp
    str     x19, [sp, #16]
    mov     w9, #0x79b1             // 2654435761, 0x9e3779b1
    movk    w9, #0x9e37, lsl #16
    mul     w19, w0, w9
    mov     x0, x1
    mov     x1, x2
    bl      FN(fnv1a_32)
    eor     w0, w0, w19
    ldr     x19, [sp, #16]
    ldp     x29, x30, [sp], #32
    ret
#else
#error "api.S has x86-64 and AArch64 versions"
#endif
