// N-queens: the placements of n queens on an n x n board with no two in a
// column or on a diagonal, counted by backtracking one row at a time. The
// taken columns and both diagonal directions are bit masks; the diagonals
// move one bit per row, a row's free squares are the complement of their
// union, and x & (~x + 1) takes the lowest of them. Hare's standard library is
// not bundled: output goes through the C library's putchar.
@symbol("putchar") fn putchar(c: int) int;

def MAX_N: u32 = 10;

fn print(s: str) void = {
	const b = *(&s: *[]u8);
	for (let i = 0z; i < len(b); i += 1) {
		putchar(b[i]: int);
	};
};

fn printu(n: u64, width: uint) void = {
	let digits: [20]u8 = [0...];
	let k = 0z;
	for (true) {
		digits[k] = '0': u8 + (n % 10): u8;
		k += 1;
		n /= 10;
		if (n == 0) break;
	};
	for (let pad = k; pad < width; pad += 1) putchar(' ': int);
	for (k > 0) {
		k -= 1;
		putchar(digits[k]: int);
	};
};

fn place(cols: u32, left: u32, right: u32, full: u32) u64 = {
	if (cols == full) return 1;
	let count = 0u64;
	let avail = full & ~(cols | left | right);
	for (avail != 0) {
		const bit = avail & (~avail + 1);
		avail ^= bit;
		count += place(cols | bit, (left | bit) << 1, (right | bit) >> 1, full);
	};
	return count;
};

export fn main() void = {
	let total = 0u64;
	for (let n = 1u32; n <= MAX_N; n += 1) {
		const count = place(0, 0, 0, (1u32 << n) - 1);
		printu(n: u64, 2);
		print(" queens: ");
		printu(count, 1);
		print("\n");
		total += count;
	};
	print("total: ");
	printu(total, 1);
	print("\n");
};
