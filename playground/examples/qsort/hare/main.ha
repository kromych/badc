// Sixteen pseudo-random numbers below 100 in a slice alloc places on the
// heap, sorted by quicksort: Hoare's partition around the middle element.
// Hare's standard library is not bundled: putchar comes from the C library.
@symbol("putchar") fn putchar(c: int) int;

def N: size = 16;

fn sort(a: []int) void = {
	if (len(a) < 2) return;
	const pivot = a[(len(a) - 1) / 2];
	let i = 0z, j = len(a) - 1;
	for (true) {
		for (a[i] < pivot) i += 1;
		for (a[j] > pivot) j -= 1;
		if (i >= j) break;
		const t = a[i];
		a[i] = a[j];
		a[j] = t;
		i += 1;
		j -= 1;
	};
	sort(a[..j + 1]);
	sort(a[j + 1..]);
};

fn printu(n: uint) void = {
	if (n >= 10) printu(n / 10);
	putchar('0': int + (n % 10): int);
};

export fn main() void = {
	let a: []int = alloc([0...], N)!;
	defer free(a);
	let seed = 2026u32;
	for (let i = 0z; i < N; i += 1) {
		seed = seed * 1103515245 + 12345;
		a[i] = ((seed >> 16) % 100): int;
	};
	sort(a);
	for (let i = 0z; i < N; i += 1) {
		if (i > 0) putchar(' ');
		printu(a[i]: uint);
	};
	putchar('\n');
};
