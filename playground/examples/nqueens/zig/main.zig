// N-queens: the placements of n queens on an n x n board with no two in a
// column or on a diagonal, counted by backtracking one row at a time. The
// taken columns and both diagonal directions are bit masks; the diagonals
// move one bit per row, a row's free squares are the complement of their
// union, and x & (0 -% x) takes the lowest of them.
const std = @import("std");

const MAX_N: u5 = 10;

fn place(cols: u32, left: u32, right: u32, full: u32) i64 {
    if (cols == full) return 1;
    var count: i64 = 0;
    var free: u32 = full & ~(cols | left | right);
    while (free != 0) {
        const bit = free & (0 -% free);
        free ^= bit;
        count += place(cols | bit, (left | bit) << 1, (right | bit) >> 1, full);
    }
    return count;
}

pub fn main() void {
    var total: i64 = 0;
    var n: u5 = 1;
    while (n <= MAX_N) : (n += 1) {
        const full: u32 = (@as(u32, 1) << n) - 1;
        const count = place(0, 0, 0, full);
        _ = std.c.printf("%2d queens: %lld\n", @as(c_int, n), count);
        total += count;
    }
    _ = std.c.printf("total: %lld\n", total);
}
