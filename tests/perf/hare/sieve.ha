@symbol("calloc") fn calloc(n: size, width: size) nullable *[*]u8;
@symbol("free") fn release(p: *[*]u8) void;

export fn bench(n: int) f64 = {
	const composite = match (calloc(n: size, size(u8))) {
	case null => return -1.0;
	case let p: *[*]u8 => yield p;
	};
	defer release(composite);
	for (let i = 2; i * i < n; i += 1) {
		if (composite[i] != 0) continue;
		for (let j = i * i; j < n; j += i) composite[j] = 1;
	};
	let count = 0;
	for (let i = 2; i < n; i += 1) {
		if (composite[i] == 0) count += 1;
	};
	return count: f64;
};
