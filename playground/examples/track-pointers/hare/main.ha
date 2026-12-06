// A slice alloc places on the heap, read after free releases it. Hare's
// standard library is not bundled: putchar comes from the C library.
@symbol("putchar") fn putchar(c: int) int;

fn print(s: str) void = {
	const b = *(&s: *[]u8);
	for (let i = 0z; i < len(b); i += 1) {
		putchar(b[i]: int);
	};
};

fn printu(n: uint) void = {
	if (n >= 10) printu(n / 10);
	putchar('0': int + (n % 10): int);
};

export fn main() void = {
	let buf: []uint = alloc([0...], 4)!;
	buf[0] = 42;
	print("before free: buf[0] = ");
	printu(buf[0]);
	print("\n");
	free(buf);

	// With --track-pointers, the SSA interpreter stops here:
	const x = buf[0];
	print("after free:  buf[0] = ");
	printu(x);
	print("\n");
};
