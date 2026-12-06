// Sudoku by backtracking. Each row, column and box keeps the digits it
// holds as a 9-bit mask; the search fills the empty cell with the fewest
// candidates, tries them in increasing order, and stops at a second
// solution, so a puzzle whose solution is unique is searched exhaustively.
// Hare's standard library is not bundled: output goes through the C
// library's putchar.
@symbol("putchar") fn putchar(c: int) int;

const puzzles: [_]str = [
	"800000000003600000070090200050007000000045700000100030001000068008500010090000400",
	"100007090030020008009600500005300900010080002600004000300000010040000007007000300",
	"000000010400000000020000000000050407008000300001090000300400200050100000000806000",
];

let cell: [81]u8 = [0...];
let solution: [81]u8 = [0...];
let row: [9]u32 = [0...];
let col: [9]u32 = [0...];
let box: [9]u32 = [0...];
let found: int = 0;
let nodes: u64 = 0;

fn print(s: str) void = {
	const b = *(&s: *[]u8);
	for (let i = 0z; i < len(b); i += 1) {
		putchar(b[i]: int);
	};
};

fn printu(n: u64) void = {
	if (n >= 10) printu(n / 10);
	putchar('0': int + (n % 10): int);
};

fn box_of(i: size) size = i / 27 * 3 + i % 9 / 3;

fn bits(m: u32) int = {
	let n = 0;
	for (m != 0; m &= m - 1) n += 1;
	return n;
};

fn digit_of(bit: u32) u8 = {
	let d = 1u8;
	for (bit > 1; bit >>= 1) d += 1;
	return d;
};

fn search(filled: int) void = {
	nodes += 1;
	if (filled == 81) {
		if (found == 0) solution = cell;
		found += 1;
		return;
	};
	let best = 0z, best_count = 10, best_mask = 0u32;
	for (let i = 0z; i < 81 && best_count > 1; i += 1) {
		if (cell[i] != 0) continue;
		const m = ~(row[i / 9] | col[i % 9] | box[box_of(i)]) & 0x1ff;
		const n = bits(m);
		if (n < best_count) {
			best = i;
			best_count = n;
			best_mask = m;
		};
	};
	const r = best / 9, c = best % 9, b = box_of(best);
	for (let m = best_mask; m != 0 && found < 2; m &= m - 1) {
		const bit = m & (~m + 1);
		cell[best] = digit_of(bit);
		row[r] |= bit;
		col[c] |= bit;
		box[b] |= bit;
		search(filled + 1);
		row[r] &= ~bit;
		col[c] &= ~bit;
		box[b] &= ~bit;
	};
	cell[best] = 0;
};

export fn main() void = {
	for (let p = 0z; p < len(puzzles); p += 1) {
		const given = *(&puzzles[p]: *[]u8);
		let filled = 0;
		found = 0;
		nodes = 0;
		for (let i = 0z; i < 9; i += 1) {
			row[i] = 0;
			col[i] = 0;
			box[i] = 0;
		};
		for (let i = 0z; i < 81; i += 1) {
			const d = given[i] - '0': u8;
			cell[i] = d;
			if (d != 0) {
				const bit = 1u32 << (d - 1): u32;
				row[i / 9] |= bit;
				col[i % 9] |= bit;
				box[box_of(i)] |= bit;
				filled += 1;
			};
		};
		search(filled);
		print("puzzle ");
		printu(p: u64 + 1);
		print(if (found == 1) ": one solution, " else ": not unique, ");
		printu(nodes);
		print(" nodes\n");
		for (let r = 0z; r < 9; r += 1) {
			for (let c = 0z; c < 9; c += 1) {
				putchar('0': int + solution[r * 9 + c]: int);
				print(if (c == 8) "\n" else if (c % 3 == 2) " | " else " ");
			};
			if (r == 2 || r == 5) print("------+-------+------\n");
		};
	};
};
