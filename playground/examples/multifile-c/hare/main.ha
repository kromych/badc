// A module of two files: math_utils.ha defines the functions and the call
// counter main.ha uses. Hare's standard library is not bundled: putchar
// comes from the C library.
@symbol("putchar") fn putchar(c: int) int;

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

fn printi(n: i64) void = {
	if (n < 0) {
		print("-");
		printu(-n: u64);
	} else {
		printu(n: u64);
	};
};

export fn main() void = {
	print("gcd(84, 30)   = ");
	printi(gcd(84, 30));
	print("\npow(2, 16)    = ");
	printi(ipow(2, 16));
	print("\ncalls so far  = ");
	printi(calls);
	print("\n");
};
