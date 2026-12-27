@symbol("malloc") fn malloc(n: size) nullable *[*]int;
@symbol("free") fn release(p: *[*]int) void;

fn sort(a: *[*]int, lo: int, hi: int) void = {
	if (lo >= hi) return;
	const pivot = a[(lo + hi) / 2];
	let i = lo, j = hi;
	for (i <= j) {
		for (a[i] < pivot) i += 1;
		for (a[j] > pivot) j -= 1;
		if (i <= j) {
			const temp = a[i];
			a[i] = a[j];
			a[j] = temp;
			i += 1;
			j -= 1;
		};
	};
	sort(a, lo, j);
	sort(a, i, hi);
};

export fn bench(n: int) f64 = {
	const a = match (malloc(n: size * size(int))) {
	case null => return -1.0;
	case let p: *[*]int => yield p;
	};
	defer release(a);
	let seed = 12345u32;
	for (let i = 0; i < n; i += 1) {
		seed = seed * 1103515245 + 12345;
		a[i] = (seed & 0x7fffffff): int;
	};
	sort(a, 0, n - 1);
	for (let i = 1; i < n; i += 1) {
		if (a[i] < a[i - 1]) return -1.0;
	};
	return a[0]: f64 + a[n - 1]: f64;
};
