def N: size = 65536;
let buf: [N]u8 = [0...];
let table: [256]u32 = [0...];

fn make_table() void = {
	for (let i = 0u32; i < 256; i += 1) {
		let c = i;
		for (let k = 0; k < 8; k += 1) {
			c = if ((c & 1) != 0) 0xedb88320u32 ^ (c >> 1) else c >> 1;
		};
		table[i] = c;
	};
};

fn crc32(crc: u32) u32 = {
	let c = ~crc;
	for (let i = 0z; i < N; i += 1) {
		c = table[(c ^ buf[i]: u32) & 0xff] ^ (c >> 8);
	};
	return ~c;
};

export fn bench(n: int) f64 = {
	make_table();
	for (let i = 0z; i < N; i += 1) buf[i] = (i * 131 + (i >> 9)): u8;
	let crc = 0u32;
	for (let r = 0; r < n; r += 1) {
		crc = crc32(crc);
		buf[r: size & (N - 1)] ^= crc: u8;
	};
	return crc: f64;
};
