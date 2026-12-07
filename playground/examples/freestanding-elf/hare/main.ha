// A freestanding ELF executable: _start in Hare, the raw Linux system calls
// in syscall.S, no C library.
@symbol("sys_write") fn sys_write(fd: int, buf: *const opaque, n: size) i64;
@symbol("sys_exit") fn sys_exit(code: int) never;

export @symbol("_start") fn start() void = {
	const msg = "Hello from a freestanding ELF in Hare!\n";
	const b = *(&msg: *[]u8);
	sys_write(1, b: *[*]u8, len(b));
	sys_exit(0);
};
