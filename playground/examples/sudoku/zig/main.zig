// Sudoku by backtracking. Each row, column and box keeps the digits it
// holds as a 9-bit mask; the search fills the empty cell with the fewest
// candidates, tries them in increasing order, and stops at a second
// solution, so a puzzle whose solution is unique is searched exhaustively.
const std = @import("std");

const PUZZLES = [3][]const u8{
    "800000000003600000070090200050007000000045700000100030001000068008500010090000400",
    "100007090030020008009600500005300900010080002600004000300000010040000007007000300",
    "000000010400000000020000000000050407008000300001090000300400200050100000000806000",
};

var cell: [81]u8 = undefined;
var solution: [81]u8 = undefined;
var row: [9]u32 = undefined;
var col: [9]u32 = undefined;
var box: [9]u32 = undefined;
var found: i32 = 0;
var nodes: i64 = 0;

fn boxOf(i: usize) usize {
    return (i / 27) * 3 + (i % 9) / 3;
}

fn bits(mask: u32) i32 {
    var m = mask;
    var n: i32 = 0;
    while (m != 0) : (m &= m - 1) n += 1;
    return n;
}

fn digitOf(bit_in: u32) u8 {
    var bit = bit_in >> 1;
    var d: u8 = 1;
    while (bit != 0) : (bit >>= 1) d += 1;
    return d;
}

fn search(filled: usize) void {
    nodes += 1;
    if (filled == 81) {
        if (found == 0) solution = cell;
        found += 1;
        return;
    }
    var best: usize = 0;
    var best_count: i32 = 10;
    var best_mask: u32 = 0;
    var i: usize = 0;
    while (i < 81 and best_count > 1) : (i += 1) {
        if (cell[i] != 0) continue;
        const m = ~(row[i / 9] | col[i % 9] | box[boxOf(i)]) & 0x1ff;
        const n = bits(m);
        if (n < best_count) {
            best = i;
            best_count = n;
            best_mask = m;
        }
    }
    const r = best / 9;
    const c = best % 9;
    const b = boxOf(best);
    var m = best_mask;
    while (m != 0 and found < 2) : (m &= m - 1) {
        const bit = m & (0 -% m);
        cell[best] = digitOf(bit);
        row[r] |= bit;
        col[c] |= bit;
        box[b] |= bit;
        search(filled + 1);
        row[r] &= ~bit;
        col[c] &= ~bit;
        box[b] &= ~bit;
    }
    cell[best] = 0;
}

pub fn main() !void {
    const io = std.Io.Threaded.global_single_threaded.io();
    var stdout = std.Io.File.stdout().writerStreaming(io, &.{});
    const out = &stdout.interface;
    for (PUZZLES, 0..) |puzzle, p| {
        var filled: usize = 0;
        found = 0;
        nodes = 0;
        for (0..9) |k| {
            row[k] = 0;
            col[k] = 0;
            box[k] = 0;
        }
        for (0..81) |i| {
            const d: u8 = puzzle[i] - '0';
            cell[i] = d;
            if (d == 0) continue;
            const shift: u5 = @intCast(d - 1);
            const bit: u32 = @as(u32, 1) << shift;
            row[i / 9] |= bit;
            col[i % 9] |= bit;
            box[boxOf(i)] |= bit;
            filled += 1;
        }
        search(filled);
        const status: []const u8 = if (found == 1) "one solution" else "not unique";
        try out.print("puzzle {d}: {s}, {d} nodes\n", .{ p + 1, status, nodes });
        for (0..9) |r| {
            for (0..9) |c| {
                const sep: []const u8 = if (c == 8) "\n" else if (c % 3 == 2) " | " else " ";
                try out.print("{d}{s}", .{ solution[r * 9 + c], sep });
            }
            if (r == 2 or r == 5) try out.print("------+-------+------\n", .{});
        }
    }
}
