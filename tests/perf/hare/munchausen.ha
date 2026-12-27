@symbol("pow") fn pow(x: f64, y: f64) f64;

let cache: [10]int = [0...];

fn is_munchausen(number: int) bool = {
	let total = 0;
	for (let n = number; n > 0; n /= 10) {
		total += cache[n % 10];
		if (total > number) return false;
	};
	return total == number;
};

export fn bench(n: int) f64 = {
	for (let i = 1; i <= 9; i += 1) {
		cache[i] = pow(i: f64, i: f64): int;
	};
	let sum = 0i64, count = 0;
	for (let i = 0; i < n; i += 1) {
		if (is_munchausen(i)) {
			sum += i: i64;
			count += 1;
		};
	};
	if (count != 3) return -1.0;
	return sum: f64;
};
