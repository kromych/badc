def COUNT: int = 4096;
let c: [16]f64 = [0.0...];
let xs: [COUNT]f64 = [0.0...];

fn horner(x: f64) f64 = {
	return c[0] + x * (c[1] + x * (c[2] + x * (c[3] + x * (c[4] + x * (c[5] + x * (c[6]
		+ x * (c[7] + x * (c[8] + x * (c[9] + x * (c[10] + x * (c[11] + x * (c[12]
		+ x * (c[13] + x * (c[14] + x * c[15]))))))))))))));
};

fn estrin(x: f64) f64 = {
	const x2 = x * x;
	const x4 = x2 * x2;
	const x8 = x4 * x4;
	const p0 = c[0] + c[1] * x, p1 = c[2] + c[3] * x;
	const p2 = c[4] + c[5] * x, p3 = c[6] + c[7] * x;
	const p4 = c[8] + c[9] * x, p5 = c[10] + c[11] * x;
	const p6 = c[12] + c[13] * x, p7 = c[14] + c[15] * x;
	const q0 = p0 + p1 * x2, q1 = p2 + p3 * x2;
	const q2 = p4 + p5 * x2, q3 = p6 + p7 * x2;
	const r0 = q0 + q1 * x4, r1 = q2 + q3 * x4;
	return r0 + r1 * x8;
};

export fn bench(n: int) f64 = {
	c[0] = 1.0;
	for (let k = 1; k <= 15; k += 1) c[k] = c[k - 1] / k: f64;
	for (let i = 0; i < COUNT; i += 1) {
		xs[i] = (i: f64 + 0.5) / COUNT: f64 - 0.5;
	};
	let h_sum = 0.0, e_sum = 0.0;
	for (let r = 0; r < n; r += 1) {
		for (let i = 0; i < COUNT; i += 1) h_sum += horner(xs[i]);
	};
	for (let r = 0; r < n; r += 1) {
		for (let i = 0; i < COUNT; i += 1) e_sum += estrin(xs[i]);
	};
	return h_sum + e_sum;
};
