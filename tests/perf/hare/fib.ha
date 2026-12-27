fn fib(n: int) i64 = {
	if (n < 2) return n: i64;
	return fib(n - 1) + fib(n - 2);
};

export fn bench(n: int) f64 = fib(n): f64;
