@symbol("sqrt") fn sqrt(x: f64) f64;
@symbol("fabs") fn fabs(x: f64) f64;
@symbol("hypot") fn hypot(x: f64, y: f64) f64;

def TWO_PI: f64 = 6.283185307179586476925286766559;

const GL4_B: [4]f64 = [
	1.73927422568726925e-01,
	3.26072577431273047e-01,
	3.26072577431273047e-01,
	1.73927422568726925e-01,
];

const GL4_A: [4][4]f64 = [
	[8.69637112843634624e-02, -2.66041800849987943e-02, 1.26274626894047250e-02, -3.55514968579568333e-03],
	[1.88118117499868065e-01,  1.63036288715636524e-01, -2.78804286024708949e-02,  6.73550059453815585e-03],
	[1.67191921974188779e-01,  3.53953006033743967e-01,  1.63036288715636524e-01, -1.41906949311411436e-02],
	[1.77482572254522603e-01,  3.13445114741868369e-01,  3.52676757516271866e-01,  8.69637112843634624e-02],
];

fn rhs(s: *[4]f64, ds: *[4]f64) void = {
	const x = s[0], y = s[1];
	const r2 = x * x + y * y;
	const inv_r3 = 1.0 / (r2 * sqrt(r2));
	ds[0] = s[2];
	ds[1] = s[3];
	ds[2] = -x * inv_r3;
	ds[3] = -y * inv_r3;
};

fn rk4(s: *[4]f64, h: f64) void = {
	let k1: [4]f64 = [0.0...], k2: [4]f64 = [0.0...];
	let k3: [4]f64 = [0.0...], k4: [4]f64 = [0.0...];
	let tmp: [4]f64 = [0.0...];
	const h2 = 0.5 * h, h6 = h / 6.0;
	rhs(s, &k1);
	for (let d = 0; d < 4; d += 1) tmp[d] = s[d] + h2 * k1[d];
	rhs(&tmp, &k2);
	for (let d = 0; d < 4; d += 1) tmp[d] = s[d] + h2 * k2[d];
	rhs(&tmp, &k3);
	for (let d = 0; d < 4; d += 1) tmp[d] = s[d] + h * k3[d];
	rhs(&tmp, &k4);
	for (let d = 0; d < 4; d += 1) {
		s[d] += h6 * (k1[d] + 2.0 * k2[d] + 2.0 * k3[d] + k4[d]);
	};
};

fn rk8(s: *[4]f64, h: f64) void = {
	let k: [4][4]f64 = [[0.0...]...], f0: [4]f64 = [0.0...];
	rhs(s, &f0);
	for (let i = 0; i < 4; i += 1) {
		for (let d = 0; d < 4; d += 1) k[i][d] = f0[d];
	};

	let stage: [4]f64 = [0.0...], next_k: [4]f64 = [0.0...];
	for (let it = 0; it < 32; it += 1) {
		let max_diff = 0.0;
		for (let i = 0; i < 4; i += 1) {
			const a0 = GL4_A[i][0], a1 = GL4_A[i][1];
			const a2 = GL4_A[i][2], a3 = GL4_A[i][3];
			for (let d = 0; d < 4; d += 1) {
				stage[d] = s[d] + h * (a0 * k[0][d] + a1 * k[1][d]
					+ a2 * k[2][d] + a3 * k[3][d]);
			};
			rhs(&stage, &next_k);
			for (let d = 0; d < 4; d += 1) {
				const diff = fabs(next_k[d] - k[i][d]);
				if (diff > max_diff) max_diff = diff;
				k[i][d] = next_k[d];
			};
		};
		if (max_diff < 1e-14) break;
	};
	for (let d = 0; d < 4; d += 1) {
		s[d] += h * (GL4_B[0] * k[0][d] + GL4_B[1] * k[1][d]
			+ GL4_B[2] * k[2][d] + GL4_B[3] * k[3][d]);
	};
};

fn energy(s: *[4]f64) f64 = {
	const r = sqrt(s[0] * s[0] + s[1] * s[1]);
	return 0.5 * (s[2] * s[2] + s[3] * s[3]) - 1.0 / r;
};

export fn bench(n: int) f64 = {
	let s4 = [0.4, 0.0, 0.0, 2.0], s8 = [0.4, 0.0, 0.0, 2.0];
	for (let i = 0; i < n * 2000; i += 1) rk4(&s4, TWO_PI / 2000.0);
	for (let i = 0; i < n * 200; i += 1) rk8(&s8, TWO_PI / 200.0);
	const err4 = hypot(s4[0] - 0.4, s4[1]);
	const err8 = hypot(s8[0] - 0.4, s8[1]);
	const l8 = s8[0] * s8[3] - s8[1] * s8[2];
	if (err4 > 1e-3 || fabs(energy(&s4) + 0.5) > 1e-6 ||
		err8 > 1e-8 || fabs(energy(&s8) + 0.5) > 1e-12 ||
		fabs(l8 - 0.8) > 1e-12) return -1.0;
	return err4 + err8;
};
