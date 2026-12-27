let bitmap: [2000 * 250]u8 = [0...];

fn bounded(cr: f64, ci: f64) u32 = {
	let zr = 0.0, zi = 0.0, zr2 = 0.0, zi2 = 0.0;
	for (let k = 0; k < 50; k += 1) {
		const zri = zr * zi;
		zi = zri + zri + ci;
		zr = zr2 - zi2 + cr;
		zr2 = zr * zr;
		zi2 = zi * zi;
		if (zr2 + zi2 > 4.0) return 0;
	};
	return 1;
};

export fn bench(n: int) f64 = {
	const stride = (n + 7) / 8;
	for (let y = 0; y < n; y += 1) {
		const ci = 2.0 * y: f64 / n: f64 - 1.0;
		let bits = 0u32;
		for (let x = 0; x < n; x += 1) {
			const cr = 2.0 * x: f64 / n: f64 - 1.5;
			bits = (bits << 1) | bounded(cr, ci);
			if ((x & 7) == 7) {
				bitmap[y * stride + (x >> 3)] = bits: u8;
				bits = 0;
			};
		};
		if ((n & 7) != 0) {
			bitmap[y * stride + (n >> 3)] = (bits << (8 - (n & 7)): u32): u8;
		};
	};
	let hash = 2166136261u32, pixels = 0;
	for (let i = 0; i < stride * n; i += 1) {
		hash = (hash ^ bitmap[i]: u32) * 16777619;
		for (let b = bitmap[i]; b != 0; b &= b - 1) pixels += 1;
	};
	if (pixels != 1588053) return -1.0;
	return hash: f64;
};
