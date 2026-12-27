def N: int = 360;
let a: [N * N]f64 = [0.0...];
let b: [N * N]f64 = [0.0...];
let c: [N * N]f64 = [0.0...];

fn dgemm_nn(n: int) void = {
	for (let j = 0; j < n; j += 1) {
		for (let i = 0; i < n; i += 1) c[i + j * n] = 0.0;
		for (let k = 0; k < n; k += 1) {
			const scale = b[k + j * n];
			for (let i = 0; i < n; i += 1) {
				c[i + j * n] += scale * a[i + k * n];
			};
		};
	};
};

export fn bench(n: int) f64 = {
	for (let j = 0; j < N; j += 1) {
		for (let i = 0; i < N; i += 1) {
			a[i + j * N] = ((17 * i + 37 * j + 3 * i * j) % 251 - 125): f64 / 128.0;
			b[i + j * N] = ((47 * i + 13 * j + 5 * i * j) % 257 - 128): f64 / 128.0;
		};
	};
	let total = 0.0;
	for (let r = 1; r <= n; r += 1) {
		for (let i = 0; i < N; i += 1) b[i + i * N] += 1.0 / 128.0;
		dgemm_nn(N);
		let sum = 0.0;
		for (let j = 0; j < N; j += 1) {
			for (let i = 0; i < N; i += 1) {
				sum += c[i + j * N] * ((i % 7 + 1) * (j % 11 + 1)): f64;
			};
		};
		if (sum * 16384.0 != -233852579.0 - 281295.0 * r: f64) return -1.0;
		total += sum;
	};
	return total;
};
