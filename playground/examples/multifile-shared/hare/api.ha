// A shared library built from two files of one module: api.ha and hash.ha
// each export a function under its own name.
export fn checksum_tagged(tag: u32, data: *[*]u8, length: size) u32 =
	(tag * 2654435761) ^ fnv1a_32(data, length);
