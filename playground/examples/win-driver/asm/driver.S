// A Windows kernel driver (.sys), by hand: the kernel calls DriverEntry with
// the driver's object and its registry path; the driver stores its unload
// routine in the object's DriverUnload, at offset 104, and returns
// STATUS_SUCCESS. Microsoft x64 on x86-64, AAPCS64 on AArch64.

    .text
    .globl DriverEntry
    .p2align 4
DriverEntry:
#if defined(__x86_64__)
    test    %rcx, %rcx              // the driver object
    jz      1f
    lea     driver_unload(%rip), %rax
    mov     %rax, 104(%rcx)
1:  xor     %eax, %eax              // STATUS_SUCCESS
    ret

driver_unload:
    incq    unloads(%rip)
    ret
#elif defined(__aarch64__)
    cbz     x0, 1f                  // the driver object
    adr     x9, driver_unload
    str     x9, [x0, #104]
1:  mov     w0, #0                  // STATUS_SUCCESS
    ret

driver_unload:
    adrp    x9, unloads
    add     x9, x9, :lo12:unloads
    ldr     x10, [x9]
    add     x10, x10, #1
    str     x10, [x9]
    ret
#else
#error "driver.S has x86-64 and AArch64 versions"
#endif

    .data
    .p2align 3
unloads:
    .quad 0
