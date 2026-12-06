// A Windows GUI application, by hand: WinMain calls user32.dll's MessageBoxA
// through its import slot, `__imp_MessageBoxA`, which the loader fills.
// Microsoft x64 on x86-64, AAPCS64 on AArch64.

    .text
    .globl WinMain
    .p2align 4
WinMain:
#if defined(__x86_64__)
    sub     $40, %rsp               // home space for the callee, and alignment
    xor     %ecx, %ecx              // no owner window
    lea     text(%rip), %rdx
    lea     caption(%rip), %r8
    mov     $0x40, %r9d             // MB_ICONINFORMATION
    call    *__imp_MessageBoxA(%rip)
    xor     %eax, %eax
    add     $40, %rsp
    ret
#elif defined(__aarch64__)
    stp     x29, x30, [sp, #-16]!
    mov     x29, sp
    mov     x0, #0                  // no owner window
    adrp    x1, text
    add     x1, x1, :lo12:text
    adrp    x2, caption
    add     x2, x2, :lo12:caption
    mov     w3, #0x40               // MB_ICONINFORMATION
    adrp    x9, __imp_MessageBoxA
    ldr     x9, [x9, :lo12:__imp_MessageBoxA]
    blr     x9
    mov     w0, #0
    ldp     x29, x30, [sp], #16
    ret
#else
#error "gui.S has x86-64 and AArch64 versions"
#endif

    .section .rdata
text:
    .asciz  "Hello from assembly!"
caption:
    .asciz  "badc GUI"
