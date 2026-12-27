export fn bench(n: int) f64 = {
	let perm: [16]int = [0...], order: [16]int = [0...], count: [16]int = [0...];
	for (let i = 0; i < n; i += 1) order[i] = i;
	let checksum = 0, most = 0, r = n, index = 0i64;
	for (true) {
		for (r != 1) {
			count[r - 1] = r;
			r -= 1;
		};
		for (let i = 0; i < n; i += 1) perm[i] = order[i];
		let flips = 0;
		for (perm[0] != 0) {
			let lo = 0, hi = perm[0];
			for (lo < hi) {
				const temp = perm[lo];
				perm[lo] = perm[hi];
				perm[hi] = temp;
				lo += 1;
				hi -= 1;
			};
			flips += 1;
		};
		if (flips > most) most = flips;
		checksum += if (index % 2 == 0) flips else -flips;

		for (true) {
			if (r == n) {
				if (most != 38) return -1.0;
				return checksum: f64;
			};
			const first = order[0];
			for (let i = 0; i < r; i += 1) order[i] = order[i + 1];
			order[r] = first;
			count[r] -= 1;
			if (count[r] > 0) break;
			r += 1;
		};
		index += 1;
	};
};
