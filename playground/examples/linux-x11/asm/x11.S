// A Linux X11 window. Expose redraws the greeting, KeyPress closes it.
// The playground has no X11 library to link against. Resolve the functions
// from libX11.so.6 on the desktop where the executable runs.

    .section .rodata
library:
    .asciz  "libX11.so.6"
title:
    .asciz  "badc X11 hello"
hello:
    .ascii  "Hello from badc!"
    .set    hello_len, . - hello
no_display:
    .ascii  "XOpenDisplay: cannot connect to $DISPLAY\n"
    .set    display_len, . - no_display
no_library:
    .ascii  "Cannot load libX11.so.6 or its entry points\n"
    .set    library_len, . - no_library

// Each name goes with the byte offset of its pointer in a table on the
// stack. An empty name ends the list passed to dlsym.
    .macro entry name, offset
    .set    \name, \offset
    .asciz  "\name"
    .endm
names:
    entry   XOpenDisplay,          0
    entry   XDefaultScreen,        8
    entry   XRootWindow,          16
    entry   XBlackPixel,          24
    entry   XWhitePixel,          32
    entry   XCreateSimpleWindow,  40
    entry   XSelectInput,         48
    entry   XStoreName,           56
    entry   XMapWindow,           64
    entry   XFlush,               72
    entry   XNextEvent,           80
    entry   XDefaultGC,           88
    entry   XDrawString,          96
    entry   XCloseDisplay,       104
    .byte   0

    .text
    .globl main
    .p2align 4
#if defined(__x86_64__)
    .macro xcall name
    call    *\name(%r15)
    .endm

// SysV AMD64. Keep the library, display, screen, window and function table
// in callee-saved registers. The stack holds 32 bytes for outgoing arguments,
// a 256-byte XEvent buffer, and 14 pointers (112 bytes).
main:
    push    %rbx
    push    %r12
    push    %r13
    push    %r14
    push    %r15
    sub     $400, %rsp
    lea     288(%rsp), %r15
    lea     library(%rip), %rdi
    mov     $2, %esi                // RTLD_NOW
    call    dlopen
    mov     %rax, %rbx
    test    %rax, %rax
    je      .Lmissing
    lea     names(%rip), %r12
    mov     %r15, %r13
.Lresolve:
    mov     %rbx, %rdi
    mov     %r12, %rsi
    call    dlsym
    test    %rax, %rax
    je      .Lmissing
    mov     %rax, (%r13)
    add     $8, %r13
.Lscan:
    cmpb    $0, (%r12)
    lea     1(%r12), %r12
    jne     .Lscan
    cmpb    $0, (%r12)
    jne     .Lresolve

    xor     %edi, %edi              // NULL selects $DISPLAY
    xcall   XOpenDisplay
    test    %rax, %rax
    je      .Lno_display
    mov     %rax, %r12
    mov     %r12, %rdi
    xcall   XDefaultScreen
    mov     %eax, %r13d
    mov     %r12, %rdi
    mov     %r13d, %esi
    xcall   XRootWindow
    mov     %rax, %r14

    // XCreateSimpleWindow takes nine arguments. The last three go on
    // the stack, above the return address pushed by the call.
    mov     %r12, %rdi
    mov     %r13d, %esi
    xcall   XBlackPixel
    mov     %rax, 8(%rsp)           // border pixel
    mov     %r12, %rdi
    mov     %r13d, %esi
    xcall   XWhitePixel
    mov     %rax, 16(%rsp)          // background pixel
    movq    $1, (%rsp)              // border width
    mov     %r12, %rdi
    mov     %r14, %rsi              // parent
    mov     $100, %edx
    mov     $100, %ecx
    mov     $480, %r8d
    mov     $240, %r9d
    xcall   XCreateSimpleWindow
    mov     %rax, %r14
    mov     %r12, %rdi
    mov     %r14, %rsi
    mov     $0x28001, %edx          // StructureNotify | Exposure | KeyPress
    xcall   XSelectInput
    mov     %r12, %rdi
    mov     %r14, %rsi
    lea     title(%rip), %rdx
    xcall   XStoreName
    mov     %r12, %rdi
    mov     %r14, %rsi
    xcall   XMapWindow
    mov     %r12, %rdi
    xcall   XFlush

.Levent:
    mov     %r12, %rdi
    lea     32(%rsp), %rsi
    xcall   XNextEvent
    cmpl    $2, 32(%rsp)            // XEvent.type == KeyPress
    je      .Lclose
    cmpl    $12, 32(%rsp)           // Expose
    jne     .Levent
    mov     %r12, %rdi
    mov     %r13d, %esi
    xcall   XDefaultGC
    mov     %r12, %rdi
    mov     %r14, %rsi
    mov     %rax, %rdx
    mov     $24, %ecx
    mov     $32, %r8d
    lea     hello(%rip), %r9
    movl    $hello_len, (%rsp)
    xcall   XDrawString
    jmp     .Levent
.Lclose:
    mov     %r12, %rdi
    xcall   XCloseDisplay
    xor     %r12d, %r12d
    jmp     .Lunload
.Lmissing:
    lea     no_library(%rip), %rsi
    mov     $library_len, %edx
    jmp     .Lerror
.Lno_display:
    lea     no_display(%rip), %rsi
    mov     $display_len, %edx
.Lerror:
    mov     $2, %edi                // stderr
    call    write
    mov     $1, %r12d
    test    %rbx, %rbx
    je      .Lreturn
.Lunload:
    mov     %rbx, %rdi
    call    dlclose
.Lreturn:
    mov     %r12d, %eax
    add     $400, %rsp
    pop     %r15
    pop     %r14
    pop     %r13
    pop     %r12
    pop     %rbx
    ret

#elif defined(__aarch64__)
    .macro xcall name
    ldr     x16, [x23, #\name]
    blr     x16
    .endm

// AAPCS64. x19..x23 hold the library, display, screen, window and table.
// Reserve 16 bytes for outgoing arguments, 256 for XEvent, 112 for Xlib.
main:
    stp     x29, x30, [sp, #-64]!
    mov     x29, sp
    stp     x19, x20, [sp, #16]
    stp     x21, x22, [sp, #32]
    str     x23, [sp, #48]
    sub     sp, sp, #384
    add     x23, sp, #272
    adrp    x0, library
    add     x0, x0, :lo12:library
    mov     w1, #2                  // RTLD_NOW
    bl      dlopen
    mov     x19, x0
    cbz     x0, .Lmissing
    adrp    x20, names
    add     x20, x20, :lo12:names
    mov     x21, x23
.Lresolve:
    mov     x0, x19
    mov     x1, x20
    bl      dlsym
    cbz     x0, .Lmissing
    str     x0, [x21], #8
.Lscan:
    ldrb    w9, [x20], #1
    cbnz    w9, .Lscan
    ldrb    w9, [x20]
    cbnz    w9, .Lresolve

    mov     x0, #0                  // NULL selects $DISPLAY
    xcall   XOpenDisplay
    cbz     x0, .Lno_display
    mov     x20, x0
    xcall   XDefaultScreen
    mov     w21, w0
    mov     x0, x20
    mov     w1, w21
    xcall   XRootWindow
    mov     x22, x0

    // The first eight arguments fit in registers. The background pixel
    // is argument nine, at [sp]. Save the border pixel beside it.
    mov     x0, x20
    mov     w1, w21
    xcall   XBlackPixel
    str     x0, [sp, #8]
    mov     x0, x20
    mov     w1, w21
    xcall   XWhitePixel
    str     x0, [sp]
    mov     x0, x20
    mov     x1, x22
    mov     w2, #100
    mov     w3, #100
    mov     w4, #480
    mov     w5, #240
    mov     w6, #1
    ldr     x7, [sp, #8]
    xcall   XCreateSimpleWindow
    mov     x22, x0
    mov     x0, x20
    mov     x1, x22
    mov     w2, #0x8001             // Exposure | KeyPress
    movk    w2, #2, lsl #16         // StructureNotify
    xcall   XSelectInput
    mov     x0, x20
    mov     x1, x22
    adrp    x2, title
    add     x2, x2, :lo12:title
    xcall   XStoreName
    mov     x0, x20
    mov     x1, x22
    xcall   XMapWindow
    mov     x0, x20
    xcall   XFlush

.Levent:
    mov     x0, x20
    add     x1, sp, #16
    xcall   XNextEvent
    ldr     w9, [sp, #16]           // XEvent.type
    cmp     w9, #2                  // KeyPress
    b.eq    .Lclose
    cmp     w9, #12                 // Expose
    b.ne    .Levent
    mov     x0, x20
    mov     w1, w21
    xcall   XDefaultGC
    mov     x2, x0
    mov     x0, x20
    mov     x1, x22
    mov     w3, #24
    mov     w4, #32
    adrp    x5, hello
    add     x5, x5, :lo12:hello
    mov     w6, #hello_len
    xcall   XDrawString
    b       .Levent
.Lclose:
    mov     x0, x20
    xcall   XCloseDisplay
    mov     w20, #0
    b       .Lunload
.Lmissing:
    adrp    x1, no_library
    add     x1, x1, :lo12:no_library
    mov     w2, #library_len
    b       .Lerror
.Lno_display:
    adrp    x1, no_display
    add     x1, x1, :lo12:no_display
    mov     w2, #display_len
.Lerror:
    mov     w0, #2                  // stderr
    bl      write
    mov     w20, #1
    cbz     x19, .Lreturn
.Lunload:
    mov     x0, x19
    bl      dlclose
.Lreturn:
    mov     w0, w20
    add     sp, sp, #384
    ldr     x23, [sp, #48]
    ldp     x21, x22, [sp, #32]
    ldp     x19, x20, [sp, #16]
    ldp     x29, x30, [sp], #64
    ret
#else
#error "x11.S has x86-64 and AArch64 versions"
#endif
