// long sys_write(int fd, const void *buf, size_t n) and
// void sys_exit(int code): the Linux system calls, for x86-64 and AArch64.

    .text
    .globl sys_write
    .globl sys_exit

#if defined(__x86_64__)
// The arguments are where the system call takes them; it changes rcx and
// r11, which a call may change.
sys_write:
    mov     $1, %eax
    syscall
    ret

sys_exit:
    mov     $60, %eax
    syscall
    ud2

#elif defined(__aarch64__)
sys_write:
    mov     x8, #64
    svc     #0
    ret

sys_exit:
    mov     x8, #93
    svc     #0
    brk     #0

#else
#error "syscall.S has x86-64 and AArch64 versions"
#endif
