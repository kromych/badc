@symbol("perf_sha") fn sha(buf: *[128]u8) int;
@symbol("perf_deflate") fn deflate(src: *[16384]u8, dec: *[16384]u8) int;
@symbol("perf_noise") fn noise(x: f32, y: f32, z: f32) f32;
@symbol("perf_open") fn open() int;
@symbol("perf_insert") fn insert_row(key: int, value: int) int;
@symbol("perf_total") fn total() int;
@symbol("perf_batch") fn batch() int;
@symbol("perf_count") fn count(table: int) int;
@symbol("perf_close") fn close() void;
@symbol("perf_eval") fn eval() int;

fn crypto() f64 = {
	let buf: [128]u8 = [0...];
	for (let i = 0; i < 128; i += 1) buf[i] = (i * 31 + 7): u8;
	let sum = 0u64;
	for (let i = 0; i < 200000; i += 1) {
		const first = sha(&buf);
		if (first < 0) return -1.0;
		buf[i & 127] ^= first: u8;
		sum += first: u64;
	};
	return sum: f64;
};

fn compress() f64 = {
	let src: [16384]u8 = [0...], dec: [16384]u8 = [0...];
	for (let i = 0; i < 16384; i += 1) src[i] = ((i * 73) ^ (i >> 3)): u8;
	let sum = 0u64;
	for (let i = 0; i < 3000; i += 1) {
		const clen = deflate(&src, &dec);
		if (clen < 0) return -1.0;
		sum += clen: u64 + dec[i]: u64;
		src[i] ^= clen: u8;
	};
	return sum: f64;
};

fn stb() f64 = {
	let sum = 0i64;
	for (let frame = 0; frame < 300; frame += 1) {
		const z = frame: f32 * 0.05f32;
		for (let y = 0; y < 96; y += 1) {
			for (let x = 0; x < 96; x += 1) {
				const v = noise(x: f32 * 0.1f32, y: f32 * 0.1f32, z);
				sum += (v * 256.0f32): i64;
			};
		};
	};
	return sum: f64;
};

fn sqlite() f64 = {
	if (open() != 0) return -1.0;
	for (let i = 0; i < 30000; i += 1) {
		const v = (i: u32 * 2654435761) >> 16;
		if (insert_row(i, v: int) != 0) {
			close();
			return -1.0;
		};
	};
	return total(): f64;
};

fn sqlite_bench() f64 = {
	if (batch() != 0) return -1.0;
	defer close();
	const a = count(1), b = count(2), c = count(3);
	if (a != 85715 || b != 10000 || c != 50000) return -1.0;
	return (a + b + c): f64;
};

fn quickjs_bench() f64 = eval(): f64;

export fn bench(kind: int) f64 = {
	switch (kind) {
	case 1 => return crypto();
	case 2 => return compress();
	case 3 => return stb();
	case 4 => return sqlite();
	case 5 => return sqlite_bench();
	case 6 => return quickjs_bench();
	case => return -1.0;
	};
};
