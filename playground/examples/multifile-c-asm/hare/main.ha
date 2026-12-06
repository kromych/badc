// Links Hare with cross-platform assembly (fast.S) into one native binary.
// Switch Platform (Linux / macOS / Windows, x86-64 / AArch64) and build.
// Hare's standard library is not bundled: putchar comes from the C library.
@symbol("putchar") fn putchar(c: int) int;
@symbol("add_scaled") fn add_scaled(base: i64, index: i64) i64;

fn print(s: str) void = {
	const b = *(&s: *[]u8);
	for (let i = 0z; i < len(b); i += 1) {
		putchar(b[i]: int);
	};
};

fn printu(n: u64) void = {
	if (n >= 10) printu(n / 10);
	putchar('0': int + (n % 10): int);
};

export fn main() void = {
	for (let i = 0i64; i < 5; i += 1) {
		print("add_scaled(100, ");
		printu(i: u64);
		print(") = ");
		printu(add_scaled(100, i): u64);
		print("\n");
	};
};
