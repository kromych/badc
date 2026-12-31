def FAST: u32 = 0x01;
def STRICT_ALIGN: u32 = 0x02;
def TRACE: u32 = 0x04;
def SLOW_CRC: u32 = 0x08;
def TAG_A: u32 = 0x10;
def TAG_B: u32 = 0x20;

type config = struct {
	poly: u32,
	mix_rounds: u32,
	tag_mask: u32,
	lane_shift: u32,
	threshold: u32,
};

const cfg = config {
	poly = 0xedb88320,
	mix_rounds = 16,
	tag_mask = 0x00ff00ff,
	lane_shift = 5,
	threshold = 0x10000000,
};

let stream: [32768]u32 = [0...];

fn mix_key(c: const *config) u32 = {
	let acc = 0x811c9dc5u32 ^ c.tag_mask;
	for (let r = 0u32; r < c.mix_rounds; r += 1) {
		acc ^= (r + 1) * 0x9e3779b1;
		for (let b = 0; b < 8; b += 1) {
			const mask = 0u32 - (acc & 1);
			acc = (acc >> 1) ^ (c.poly & mask);
		};
	};
	return acc;
};

fn class_mask(c: const *config) u32 = {
	let m = c.tag_mask;
	const shift = c.lane_shift;
	for (let i = 0; i < 4; i += 1) {
		m ^= (m << shift) | (m >> (32 - shift));
		m += 0x10203040;
	};
	return m;
};

fn slow_crc(x: u32, poly: u32) u32 = {
	for (let b = 0; b < 32; b += 1) {
		x = (x >> 1) ^ (poly & (0u32 - (x & 1)));
	};
	return x;
};

fn process(words: *[32768]u32, c: const *config, flags: u32, stride: size,
	hash: u64, hits_out: *u64) u64 = {
	if (stride == 0 || (stride & 3) != 0) return 0;
	const key = mix_key(c);
	const mask = class_mask(c);
	const shift = c.lane_shift;
	const threshold = c.threshold;
	let hits = 0u64;
	for (let i = 0z; i + 4 <= len(words); i += stride) {
		let w0 = words[i];
		const w1 = words[i + 1], w2 = words[i + 2], w3 = words[i + 3];
		if ((flags & TRACE) != 0) hash ^= i: u64 * 0x9e3779b97f4a7c15;
		if ((stride & 3) != 0) w0 ^= w3;

		let lane = 0u32;
		if ((flags & SLOW_CRC) != 0 || (flags & FAST) == 0) {
			lane = slow_crc(w0 ^ w1, c.poly) ^ slow_crc(w2 ^ w3, c.poly);
		} else {
			const a = (w0 ^ key) + (w1 >> shift);
			const b = (w2 + key) ^ (w3 << shift);
			lane = (a ^ b) * 0x27d4eb2d;
		};
		if ((flags & TAG_A) != 0) lane ^= mask else lane += mask;
		if ((lane & mask) > threshold) hits += 1;
		hash = (hash ^ lane: u64) * 0x100000001b3;
	};
	*hits_out = hits;
	return hash;
};

export fn bench(n: int) f64 = {
	let seed = 0x13579bdfu32;
	for (let i = 0z; i < len(stream); i += 1) {
		seed ^= seed << 13;
		seed ^= seed >> 17;
		seed ^= seed << 5;
		stream[i] = seed;
	};
	let hash = 0xcbf29ce484222325u64, hits = 0u64;
	for (let r = 0; r < n; r += 1) {
		let ha = 0u64, hb = 0u64;
		hash = process(&stream, &cfg, FAST | STRICT_ALIGN | TAG_A, 4, hash, &ha);
		hash = process(&stream, &cfg, FAST | STRICT_ALIGN | TAG_B, 8, hash, &hb);
		hits += ha + hb;
	};
	if (hash != 0xeb87c314c51d8025u64 || hits != 24252000) return -1.0;
	return hash: u32: f64 + hits: f64;
};
