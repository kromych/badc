export let calls: int = 0;

export fn gcd(a: i64, b: i64) i64 = {
	calls += 1;
	if (a < 0) a = -a;
	if (b < 0) b = -b;
	for (b != 0) {
		const t = a % b;
		a = b;
		b = t;
	};
	return a;
};

export fn ipow(base: i64, exp: int) i64 = {
	calls += 1;
	let res = 1i64;
	for (exp > 0) {
		if ((exp & 1) != 0) res *= base;
		base *= base;
		exp >>= 1;
	};
	return res;
};
