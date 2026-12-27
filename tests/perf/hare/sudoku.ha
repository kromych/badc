const puzzles: [_]str = [
	"800000000003600000070090200050007000000045700000100030001000068008500010090000400",
	"100007090030020008009600500005300900010080002600004000300000010040000007007000300",
	"100000002090400050006000700050903000000070000000850040700000600030009080002000001",
	"000000039000001005003050800008090006070002000100400000009080050020000600400700000",
	"000000012000000003002300400001800005060070800000009000008500000900040500470006000",
	"000000000000003085001020000000507000004000100090000000500000073002010000000040009",
	"000000010400000000020000000000050407008000300001090000300400200050100000000806000",
	"000000010400000000020000000000050604008000300001090000300400200050100000000807000",
	"000000012000035000000600070700000300000400800100000000000120000080000040050000600",
	"000000012003600000000007000410020000000500300700000600280000040000300500000000000",
	"000000012008030000000000040120500000000004700060000000507000300000620000000100000",
];

type solver = struct {
	cell: [81]u8,
	row: [9]u32,
	col: [9]u32,
	box: [9]u32,
	found: int,
	nodes: i64,
	solution: [81]u8,
};

let box_of: [81]u8 = [0...];
let bit_count: [512]u8 = [0...];
let lowest_digit: [512]u8 = [0...];

fn init_tables() void = {
	for (let i = 0; i < 81; i += 1) {
		box_of[i] = (i / 27 * 3 + i % 9 / 3): u8;
	};
	for (let m = 1u32; m < 512; m += 1) {
		bit_count[m] = bit_count[m >> 1] + (m & 1): u8;
		let d = 1u32;
		for (((m >> (d - 1)) & 1) == 0) d += 1;
		lowest_digit[m] = d: u8;
	};
};

fn search(s: *solver, filled: int) void = {
	s.nodes += 1;
	if (filled == 81) {
		if (s.found == 0) s.solution = s.cell;
		s.found += 1;
		return;
	};
	let best = -1, fewest = 10u8, mask = 0u32;
	for (let i = 0; i < 81; i += 1) {
		if (s.cell[i] != 0) continue;
		const m = ~(s.row[i / 9] | s.col[i % 9] | s.box[box_of[i]]) & 0x1ff;
		if (bit_count[m] < fewest) {
			best = i;
			fewest = bit_count[m];
			mask = m;
			if (fewest <= 1) break;
		};
	};
	const r = best / 9, c = best % 9, b = box_of[best];
	for (let m = mask; m != 0 && s.found < 2; m &= m - 1) {
		const bit = m & (~m + 1);
		s.cell[best] = lowest_digit[bit];
		s.row[r] |= bit;
		s.col[c] |= bit;
		s.box[b] |= bit;
		search(s, filled + 1);
		s.row[r] &= ~bit;
		s.col[c] &= ~bit;
		s.box[b] &= ~bit;
	};
	s.cell[best] = 0;
};

fn solve(s: *solver, puzzle: str) int = {
	*s = solver { ... };
	const digits = *(&puzzle: *const []u8);
	let filled = 0;
	for (let i = 0; i < 81; i += 1) {
		const d = digits[i] - '0': u8;
		if (d == 0) continue;
		const bit = 1u32 << (d: u32 - 1);
		if (((s.row[i / 9] | s.col[i % 9] | s.box[box_of[i]]) & bit) != 0) {
			return -1;
		};
		s.cell[i] = d;
		s.row[i / 9] |= bit;
		s.col[i % 9] |= bit;
		s.box[box_of[i]] |= bit;
		filled += 1;
	};
	search(s, filled);
	return s.found;
};

export fn bench(n: int) f64 = {
	init_tables();
	let checksum = 0u32;
	let s = solver { ... };
	let first_nodes: [len(puzzles)]i64 = [0...];
	for (let rep = 0; rep < n; rep += 1) {
		for (let p = 0z; p < len(puzzles); p += 1) {
			if (solve(&s, puzzles[p]) != 1) return -1.0;
			if (rep == 0) first_nodes[p] = s.nodes;
			if (first_nodes[p] != s.nodes) return -1.0;
			for (let i = 0; i < 81; i += 1) {
				checksum = checksum * 31 + s.solution[i]: u32;
			};
		};
	};
	return checksum: f64;
};
