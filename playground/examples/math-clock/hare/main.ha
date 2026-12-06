// Sums sin(x) cos(x) + exp(-x) + sqrt(x) over x = 0.01 .. 2.00 and times
// the loop. Hare's standard library is not bundled: the math functions, the
// clock and putchar come from the C library.
@symbol("putchar") fn putchar(c: int) int;
@symbol("sin") fn sin(x: f64) f64;
@symbol("cos") fn cos(x: f64) f64;
@symbol("exp") fn exp(x: f64) f64;
@symbol("sqrt") fn sqrt(x: f64) f64;
@symbol("erf") fn erf(x: f64) f64;
@symbol("clock_gettime") fn clock_gettime(id: int, ts: *timespec) int;

type timespec = struct {
	sec: i64,
	nsec: i64,
};

// Linux's and the Windows C library's number for the clock.
def CLOCK_MONOTONIC: int = 1;

fn now_ms() f64 = {
	let ts = timespec { ... };
	if (clock_gettime(CLOCK_MONOTONIC, &ts) != 0) return 0.0;
	return ts.sec: f64 * 1000.0 + ts.nsec: f64 / 1.0e6;
};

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

// x with the given number of decimals, rounded to the nearest last digit.
fn print_fixed(x: f64, decimals: uint) void = {
	if (x < 0.0) {
		print("-");
		x = -x;
	};
	let scale = 1u64;
	for (let i = 0u; i < decimals; i += 1) scale *= 10;
	const v = (x * scale: f64 + 0.5): u64;
	printu(v / scale);
	print(".");
	let frac = v % scale;
	for (scale > 1) {
		scale /= 10;
		putchar('0': int + (frac / scale): int);
		frac %= scale;
	};
};

export fn main() void = {
	const t0 = now_ms();
	let sum = 0.0;
	for (let i = 1; i <= 200; i += 1) {
		const x = i: f64 * 0.01;
		sum += sin(x) * cos(x) + exp(-x) + sqrt(x);
	};
	const t1 = now_ms();
	print("sum = ");
	print_fixed(sum, 9);
	print(" (erf(1.0) = ");
	print_fixed(erf(1.0), 9);
	print(")\nelapsed: ");
	print_fixed(t1 - t0, 2);
	print(" ms\n");
};
