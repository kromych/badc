def N: int = 640;
let u: [N][N]f64 = [[0.0...]...];
let v: [N][N]f64 = [[0.0...]...];

export fn bench(n: int) f64 = {
	for (let y = 0; y < N; y += 1) {
		for (let x = 0; x < N; x += 1) {
			u[y][x] = ((17 * x + 23 * y + x * y) % 251): f64 / 256.0;
		};
	};

	for (let step = 0; step < n; step += 1) {
		for (let y = 1; y < N - 1; y += 1) {
			for (let x = 1; x < N - 1; x += 1) {
				v[y][x] = 0.5 * u[y][x] + 0.125 *
					(u[y][x - 1] + u[y][x + 1] + u[y - 1][x] + u[y + 1][x]);
			};
		};
		for (let y = 1; y < N - 1; y += 1) {
			for (let x = 1; x < N - 1; x += 1) u[y][x] = v[y][x];
		};
	};

	let sum = 0.0;
	for (let y = 0; y < N; y += 1) {
		for (let x = 0; x < N; x += 1) {
			sum += u[y][x] * (1 + (x + 3 * y) % 13): f64;
		};
	};
	return sum;
};
