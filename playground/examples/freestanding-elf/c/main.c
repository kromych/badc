/* Linux x86-64 Freestanding ELF (_start, raw Linux syscalls, no libc) */
#include <stddef.h>

static void sys_write(int fd, const char *buf, size_t len) {
    long ret;
    __asm__ volatile("syscall"
        : "=a"(ret)
        : "0"(1L), "D"((long)fd), "S"(buf), "d"(len)
        : "rcx", "r11", "memory");
    (void)ret;
}

static void sys_exit(int code) {
    __asm__ volatile("syscall" : : "a"(60L), "D"((long)code) : "rcx", "r11");
    for (;;) {}
}

void _start(void) {
    static const char msg[] = "Hello from freestanding x86-64 ELF!\n";
    sys_write(1, msg, sizeof(msg) - 1);
    sys_exit(0);
}
