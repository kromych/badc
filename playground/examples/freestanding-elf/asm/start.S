// A freestanding ELF executable, by hand: the image's entry is _start, and
// it writes and exits through the Linux system calls, with no C library.
// x86-64 passes the call number in rax and the arguments in rdi, rsi, rdx;
// AArch64 the number in x8 and the arguments in x0, x1, x2.

    .text
    .globl _start
_start:
#if defined(__x86_64__)
    mov     $1, %eax                // write(1, msg, len)
    mov     $1, %edi
    lea     msg(%rip), %rsi
    mov     $len, %edx
    syscall
    mov     $60, %eax               // exit(0)
    xor     %edi, %edi
    syscall
    ud2
#elif defined(__aarch64__)
    mov     x8, #64                 // write(1, msg, len)
    mov     x0, #1
    adrp    x1, msg
    add     x1, x1, :lo12:msg
    mov     x2, #len
    svc     #0
    mov     x8, #93                 // exit(0)
    mov     x0, #0
    svc     #0
    brk     #0
#else
#error "start.S has x86-64 and AArch64 versions"
#endif

    .section .rodata
msg:
    .ascii  "Hello from a freestanding ELF in assembly!\n"
    .set    len, . - msg
