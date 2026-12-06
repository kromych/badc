export fn fnv1a_32(data: *[*]u8, length: size) u32 = {
	let h = 2166136261u32;
	for (let i = 0z; i < length; i += 1) {
		h ^= data[i];
		h *= 16777619;
	};
	return h;
};
