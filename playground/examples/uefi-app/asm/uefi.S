// A UEFI application, by hand: the firmware calls efi_main with the image's
// handle and the system table, and the program prints through the console's
// OutputString, which takes UTF-16. The system table's ConOut is at offset
// 64 (the 24-byte header, the vendor string, the revision, the console-in
// handle and protocol, the console-out handle); OutputString is the
// protocol's second member. UEFI calls with the platform's convention:
// Microsoft x64 on x86-64, AAPCS64 on AArch64.

    .text
    .globl efi_main
    .p2align 4
efi_main:
#if defined(__x86_64__)
    sub     $40, %rsp               // home space for the callee, and alignment
    mov     64(%rdx), %rcx          // ConOut, the call's first argument
    lea     hello(%rip), %rdx
    call    *8(%rcx)                // ConOut->OutputString(ConOut, hello)
    xor     %eax, %eax              // EFI_SUCCESS
    add     $40, %rsp
    ret
#elif defined(__aarch64__)
    stp     x29, x30, [sp, #-16]!
    mov     x29, sp
    ldr     x0, [x1, #64]           // ConOut
    adrp    x1, hello
    add     x1, x1, :lo12:hello
    ldr     x9, [x0, #8]
    blr     x9                      // ConOut->OutputString(ConOut, hello)
    mov     x0, #0                  // EFI_SUCCESS
    ldp     x29, x30, [sp], #16
    ret
#else
#error "uefi.S has x86-64 and AArch64 versions"
#endif

    .section .rdata
    .p2align 1
hello:                              // "Hello from assembly!\r\n" in UTF-16
    .short 'H', 'e', 'l', 'l', 'o', ' ', 'f', 'r', 'o', 'm', ' '
    .short 'a', 's', 's', 'e', 'm', 'b', 'l', 'y', '!', 13, 10, 0
