// A freestanding x86-64 ELF executable: _start and the raw Linux system
// calls in asm blocks, no C library.
module freestanding;

fn void sys_write(long fd, char* buf, usz len)
{
    asm
    {
        movq $rax, 1;
        movq $rdi, fd;
        movq $rsi, buf;
        movq $rdx, len;
        syscall;
    }
}

fn void sys_exit(long code) @noreturn
{
    asm
    {
        movq $rax, 60;
        movq $rdi, code;
        syscall;
    }
    while (true) {}
}

fn void start() @cname("_start")
{
    String msg = "Hello from freestanding x86-64 ELF!\n";
    sys_write(1, msg.ptr, msg.len);
    sys_exit(0);
}
