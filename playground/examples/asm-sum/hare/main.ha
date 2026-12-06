// The two loops of the C version, which badc vectorizes at -O from Hare
// too: compare the Asm output with C's, or with -fno-vectorize.
export fn sum_i32(a: []i32) i32 = {
	let s = 0i32;
	for (let i = 0z; i < len(a); i += 1) {
		s += a[i];
	};
	return s;
};

export fn add_f32(out: []f32, a: []f32, b: []f32) void = {
	for (let i = 0z; i < len(out); i += 1) {
		out[i] = a[i] + b[i];
	};
};
