const puzzles = [_]*const [81]u8{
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
};

const Solver = struct {
    cell: [81]u8 = @splat(0),
    row: [9]u32 = @splat(0),
    col: [9]u32 = @splat(0),
    box: [9]u32 = @splat(0),
    found: usize = 0,
    nodes: usize = 0,
    solution: [81]u8 = undefined,
};

var box_of: [81]u8 = undefined;
var bit_count: [512]u8 = undefined;
var lowest_digit: [512]u8 = undefined;

fn initTables() void {
    for (0..81) |i| box_of[i] = @intCast(i / 27 * 3 + i % 9 / 3);
    bit_count[0] = 0;
    for (1..512) |m| {
        bit_count[m] = bit_count[m >> 1] + @as(u8, @intCast(m & 1));
        var d: u8 = 1;
        while ((m >> @intCast(d - 1)) & 1 == 0) d += 1;
        lowest_digit[m] = d;
    }
}

fn search(s: *Solver, filled: usize) void {
    s.nodes += 1;
    if (filled == 81) {
        if (s.found == 0) s.solution = s.cell;
        s.found += 1;
        return;
    }
    var best: usize = 0;
    var best_count: u8 = 10;
    var mask: u32 = 0;
    for (0..81) |i| {
        if (s.cell[i] != 0) continue;
        const m = ~(s.row[i / 9] | s.col[i % 9] | s.box[box_of[i]]) & 0x1ff;
        if (bit_count[m] < best_count) {
            best = i;
            best_count = bit_count[m];
            mask = m;
            if (best_count <= 1) break;
        }
    }
    const r = best / 9;
    const c = best % 9;
    const b = box_of[best];
    while (mask != 0 and s.found < 2) : (mask &= mask - 1) {
        const bit = mask & (0 -% mask);
        s.cell[best] = lowest_digit[bit];
        s.row[r] |= bit;
        s.col[c] |= bit;
        s.box[b] |= bit;
        search(s, filled + 1);
        s.row[r] &= ~bit;
        s.col[c] &= ~bit;
        s.box[b] &= ~bit;
    }
    s.cell[best] = 0;
}

fn solve(s: *Solver, puzzle: *const [81]u8) bool {
    var filled: usize = 0;
    for (0..81) |i| {
        const d = puzzle[i] - '0';
        if (d == 0) continue;
        const bit = @as(u32, 1) << @intCast(d - 1);
        if ((s.row[i / 9] | s.col[i % 9] | s.box[box_of[i]]) & bit != 0) return false;
        s.cell[i] = d;
        s.row[i / 9] |= bit;
        s.col[i % 9] |= bit;
        s.box[box_of[i]] |= bit;
        filled += 1;
    }
    search(s, filled);
    return s.found == 1;
}

export fn bench(reps: c_int) f64 {
    initTables();
    var checksum: u32 = 0;
    var first_nodes: [puzzles.len]usize = undefined;
    var r: i32 = 0;
    while (r < reps) : (r += 1) {
        for (puzzles, 0..) |puzzle, i| {
            var s: Solver = .{};
            if (!solve(&s, puzzle)) return -1;
            if (r == 0) first_nodes[i] = s.nodes;
            if (s.nodes != first_nodes[i]) return -1;
            for (s.solution) |d| checksum = checksum *% 31 +% d;
        }
    }
    return @floatFromInt(checksum);
}
