type node = struct {
	left: nullable *node,
	right: nullable *node,
};

@symbol("malloc") fn malloc(n: size) nullable *node;
@symbol("free") fn release(p: *node) void;
@symbol("abort") fn fail() never;

fn build(depth: int) *node = {
	const t = match (malloc(size(node))) {
	case null => fail();
	case let p: *node => yield p;
	};
	if (depth > 0) {
		t.left = build(depth - 1);
		t.right = build(depth - 1);
	} else {
		t.left = null;
		t.right = null;
	};
	return t;
};

fn count(t: *node) i64 = {
	if (t.left == null) return 1;
	return 1 + count(t.left: *node) + count(t.right: *node);
};

fn destroy(t: *node) void = {
	if (t.left != null) {
		destroy(t.left: *node);
		destroy(t.right: *node);
	};
	release(t);
};

export fn bench(n: int) f64 = {
	const stretch = build(n + 1);
	let total = count(stretch);
	destroy(stretch);

	const long_lived = build(n);
	for (let depth = 4; depth <= n; depth += 2) {
		const iterations = 1i64 << (n - depth + 4): i64;
		let sum = 0i64;
		for (let i = 0i64; i < iterations; i += 1) {
			const t = build(depth);
			sum += count(t);
			destroy(t);
		};
		if (sum != iterations * ((2i64 << depth: i64) - 1)) return -1.0;
		total += sum;
	};
	total += count(long_lived);
	destroy(long_lived);
	return total: f64;
};
