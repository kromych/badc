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

export fn bench(n: int) f64 = {
	let total = 0u64;
	for (let i = 1; i <= n; i += 1) {
		total += place(0, 0, 0, (1u32 << i: u32) - 1);
	};
	return total: f64;
};
