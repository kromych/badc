@symbol("sqrt") fn sqrt(x: f64) f64;

def N: int = 2000;
let u: [N]f64 = [0.0...];
let v: [N]f64 = [0.0...];
let tmp: [N]f64 = [0.0...];

fn elem(i: int, j: int) f64 =
	1.0 / ((i + j) * (i + j + 1) / 2 + i + 1): f64;

fn mul_ata(x: *[N]f64, y: *[N]f64, n: int) void = {
	for (let i = 0; i < n; i += 1) {
		let sum = 0.0;
		for (let j = 0; j < n; j += 1) sum += elem(i, j) * x[j];
		tmp[i] = sum;
	};
	for (let i = 0; i < n; i += 1) {
		let sum = 0.0;
		for (let j = 0; j < n; j += 1) sum += elem(j, i) * tmp[j];
		y[i] = sum;
	};
};

export fn bench(n: int) f64 = {
	for (let i = 0; i < n; i += 1) u[i] = 1.0;
	for (let k = 0; k < 10; k += 1) {
		mul_ata(&u, &v, n);
		mul_ata(&v, &u, n);
	};
	let uv = 0.0, vv = 0.0;
	for (let i = 0; i < n; i += 1) {
		uv += u[i] * v[i];
		vv += v[i] * v[i];
	};
	return sqrt(uv / vv);
};
