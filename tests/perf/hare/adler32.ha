def N: size = 65536;
let buf: [N]u8 = [0...];

fn adler32(sum: u32) u32 = {
	let a = sum & 0xffff, b = sum >> 16;
	let i = 0z;
	for (i < N) {
		const end = if (N - i < 5536) N else i + 5536;
		for (i < end) {
			a += buf[i]: u32;
			b += a;
			i += 1;
		};
		a %= 65521;
		b %= 65521;
	};
	return a | (b << 16);
};

export fn bench(n: int) f64 = {
	for (let i = 0z; i < N; i += 1) buf[i] = (i * 131 + (i >> 9)): u8;
	let sum = 1u32;
	for (let r = 0; r < n; r += 1) {
		sum = adler32(sum);
		buf[r: size & (N - 1)] ^= sum: u8;
	};
	return sum: f64;
};
