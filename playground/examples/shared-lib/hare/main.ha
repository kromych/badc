// Linux x86-64 Shared Library (.so): export fn keeps a function's name,
// which the library exports.
export fn add_i64(a: i64, b: i64) i64 = a + b;

export fn fnv1a_32(data: *[*]u8, length: size) u32 = {
	let h = 2166136261u32;
	for (let i = 0z; i < length; i += 1) {
		h ^= data[i];
		h *= 16777619;
	};
	return h;
};
