// A freestanding x86-64 ELF executable: _start and the raw Linux system
// calls in asm blocks, no C library.

fn sysWrite(fd: usize, buf: [*]const u8, len: usize) void {
    _ = asm volatile ("syscall"
        : [ret] "={rax}" (-> usize),
        : [num] "{rax}" (@as(usize, 1)),
          [fd] "{rdi}" (fd),
          [buf] "{rsi}" (buf),
          [len] "{rdx}" (len),
        : .{ .rcx = true, .r11 = true, .memory = true }
    );
}

fn sysExit(code: usize) noreturn {
    _ = asm volatile ("syscall"
        : [ret] "={rax}" (-> usize),
        : [num] "{rax}" (@as(usize, 60)),
          [code] "{rdi}" (code),
        : .{ .rcx = true, .r11 = true }
    );
    while (true) {}
}

export fn _start() callconv(.c) noreturn {
    const msg: []const u8 = "Hello from freestanding x86-64 ELF!\n";
    sysWrite(1, msg.ptr, msg.len);
    sysExit(0);
}
