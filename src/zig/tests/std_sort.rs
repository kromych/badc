//! `std.sort`, and the functions of `std.mem` over it.

use super::run_zig_both;

/// The sorts for values of two sizes, in seven orders, with many and with few different keys. The
/// stable one merges in blocks where the values are large.
#[test]
fn std_sorts_take_n_log_n_comparisons_and_block_is_stable() {
    run_zig_both(
        r#"
const std = @import("std");
const Count = struct { n: usize = 0 };
fn Item(comptime padding: usize) type {
    return struct {
        key: u32,
        place: u32,
        padding: [padding]u8 = @splat(1),
        const Self = @This();
        fn lessThan(c: *Count, a: Self, b: Self) bool {
            c.n += 1;
            return a.key < b.key;
        }
    };
}
var random: u32 = 1;
fn key(order: usize, i: u32, len: u32, keys: u32) u32 {
    return switch (order) {
        0 => i,
        1 => len - i,
        2, 6 => blk: {
            random = random *% 1664525 +% 1013904223;
            break :blk if (order == 6 and random >> 30 != 0) keys / 2 else (random >> 8) % keys;
        },
        3 => 7,
        4 => @min(i, len - i),
        else => if (i % 50 == 0) keys - i % keys else i,
    };
}
fn fill(comptime T: type, items: []T, order: usize, keys: u32) u64 {
    for (items, 0..) |*item, i| item.* = .{ .key = key(order, @intCast(i), @intCast(items.len), keys), .place = @intCast(i) };
    return sum(T, items);
}
fn sum(comptime T: type, items: []const T) u64 {
    var all: u64 = 0;
    for (items) |item| all +%= (@as(u64, item.key) << 32 | item.place) *% 0x9e3779b97f4a7c15 >> 3;
    return all;
}
fn check(comptime T: type, items: []T, order: usize, keys: u32) bool {
    const most = 3 * items.len * (1 + std.math.log2_int(usize, items.len));
    inline for (.{ std.mem.sort, std.sort.block, std.mem.sortUnstable, std.sort.pdq, std.sort.heap }, 0..) |sort, i| {
        const before = fill(T, items, order, keys);
        var count: Count = .{};
        sort(T, items, &count, T.lessThan);
        if (count.n > most or sum(T, items) != before) return false;
        for (items[0 .. items.len - 1], items[1..]) |a, b| {
            if (a.key > b.key or (i < 2 and a.key == b.key and a.place > b.place)) return false;
        }
    }
    return true;
}
var small: [700]Item(0) = undefined;
var large: [400]Item(1000) = undefined;
pub fn main() u8 {
    for (0..7) |order| {
        for ([_]u32{ 1 << 20, 30, 2 }) |keys| {
            if (!check(Item(0), &small, order, keys)) return @src().line;
            if (!check(Item(1000), &large, order, keys)) return @src().line;
        }
    }
    return 42;
}
"#,
        42,
    );
}

/// A `lessThan` that contradicts itself leaves the elements in some order, and the sort ends.
#[test]
fn std_sorts_end_with_a_less_than_that_is_no_order() {
    run_zig_both(
        r#"
const std = @import("std");
var state: u32 = 1;
fn random(_: void, _: u32, _: u32) bool {
    state = state *% 1664525 +% 1013904223;
    return state >> 30 == 0;
}
fn always(_: void, _: u32, _: u32) bool {
    return true;
}
fn never(_: void, _: u32, _: u32) bool {
    return false;
}
var items: [5000]u32 = undefined;
pub fn main() u8 {
    inline for (.{ std.sort.block, std.sort.pdq, std.sort.heap }) |sort| {
        inline for (.{ random, always, never }) |lessThan| {
            for ([_]usize{ 0, 1, 2, 17, 100, 5000 }) |len| {
                var sum: u32 = 0;
                for (items[0..len], 0..) |*item, i| item.* = @intCast(i);
                sort(u32, items[0..len], {}, lessThan);
                for (items[0..len]) |item| sum += item;
                if (sum != len * (len -| 1) / 2) return 1;
            }
        }
    }
    return 42;
}
"#,
        42,
    );
}

/// McIlroy's adversary for quicksort decides the values during the comparisons, so that each pivot
/// is one of the least. The number of comparisons does not grow with the square of the length.
#[test]
fn std_pdq_sort_has_no_quadratic_case() {
    run_zig_both(
        r#"
const std = @import("std");
const open = std.math.maxInt(u32);
var values: [2000]u32 = @splat(open);
var decided: u32 = 0;
var candidate: u32 = 0;
var comparisons: usize = 0;
fn lessThan(_: void, a: u32, b: u32) bool {
    comparisons += 1;
    if (values[a] == open and values[b] == open) {
        values[if (a == candidate) a else b] = decided;
        decided += 1;
    }
    if (values[a] == open) candidate = a else if (values[b] == open) candidate = b;
    return values[a] < values[b];
}
pub fn main() u8 {
    var items: [2000]u32 = undefined;
    for (&items, 0..) |*item, i| item.* = @intCast(i);
    std.mem.sortUnstable(u32, &items, {}, lessThan);
    return if (comparisons < 5 * 11 * items.len) 42 else 1;
}
"#,
        42,
    );
}

#[test]
fn std_sorts_run_at_comptime() {
    run_zig_both(
        r#"
const std = @import("std");
fn shorter(_: void, a: []const u8, b: []const u8) bool {
    return a.len < b.len;
}
fn earlier(_: void, a: []const u8, b: []const u8) bool {
    return std.mem.lessThan(u8, a, b);
}
fn sorted(comptime T: type, comptime items: anytype, comptime sort: anytype, comptime lessThan: anytype) [items.len]T {
    @setEvalBranchQuota(100_000);
    var copy: [items.len]T = items;
    sort(T, &copy, {}, lessThan);
    return copy;
}
const many = blk: {
    @setEvalBranchQuota(10_000);
    var items: [1500]u16 = undefined;
    for (&items, 0..) |*item, i| item.* = @truncate(i *% 40503 >> 3);
    break :blk items;
};
const words = sorted([]const u8, [_][]const u8{ "three", "a", "four", "b", "no" }, std.mem.sort, shorter);
const names = sorted([]const u8, [_][]const u8{ "pear", "fig", "figs", "", "apple" }, std.mem.sort, earlier);
const numbers = sorted(comptime_int, [_]comptime_int{ 3, 1 << 90, -5, 2 }, std.mem.sort, std.sort.asc(comptime_int));
const stable = sorted(u16, many, std.mem.sort, std.sort.desc(u16));
const unstable = sorted(u16, many, std.mem.sortUnstable, std.sort.desc(u16));
pub fn main() u8 {
    for (words, [_][]const u8{ "a", "b", "no", "four", "three" }) |a, b| if (!std.mem.eql(u8, a, b)) return 1;
    for (names, [_][]const u8{ "", "apple", "fig", "figs", "pear" }) |a, b| if (!std.mem.eql(u8, a, b)) return 5;
    if (numbers[0] != -5 or numbers[1] != 2 or numbers[3] != 1 << 90) return 2;
    if (!std.sort.isSorted(u16, &stable, {}, std.sort.desc(u16))) return 3;
    if (!std.mem.eql(u16, &stable, &unstable)) return 4;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn std_sort_sorts_positions_and_searches() {
    run_zig_both(
        r#"
const std = @import("std");
const sort = std.sort;
const Columns = struct {
    keys: []u8,
    values: []u16,
    pub fn lessThan(c: Columns, a: usize, b: usize) bool {
        return c.keys[a] < c.keys[b];
    }
    pub fn swap(c: Columns, a: usize, b: usize) void {
        std.mem.swap(u8, &c.keys[a], &c.keys[b]);
        std.mem.swap(u16, &c.values[a], &c.values[b]);
    }
};
fn order(key: u8, item: u8) std.math.Order {
    return std.math.order(key, item);
}
fn below(limit: u8, item: u8) bool {
    return item < limit;
}
pub fn main() u8 {
    inline for (.{ std.mem.sortUnstableContext, sort.pdqContext, sort.heapContext, sort.insertionContext }) |sortContext| {
        var keys: [90]u8 = undefined;
        var values: [90]u16 = undefined;
        for (&keys, &values, 0..) |*key, *value, i| {
            key.* = @intCast(i * 37 % 101);
            value.* = @as(u16, key.*) * 3;
        }
        sortContext(10, 80, Columns{ .keys = &keys, .values = &values });
        if (!sort.isSorted(u8, keys[10..80], {}, sort.asc(u8)) or sort.isSorted(u8, &keys, {}, sort.asc(u8))) return 1;
        for (keys, values, 0..) |key, value, i| {
            if (value != @as(u16, key) * 3) return 2;
            if ((i < 10 or i >= 80) and key != i * 37 % 101) return 3;
        }
    }

    const items = [_]u8{ 1, 3, 3, 3, 8, 9 };
    const less = comptime sort.asc(u8);
    if (sort.binarySearch(u8, &items, @as(u8, 8), order).? != 4) return 4;
    if (sort.binarySearch(u8, &items, @as(u8, 4), order) != null) return 5;
    for ([_]u8{ 0, 1, 3, 5, 9, 10 }, [_]usize{ 0, 0, 1, 4, 5, 6 }, [_]usize{ 0, 1, 4, 4, 6, 6 }) |key, low, high| {
        if (sort.lowerBound(u8, &items, key, order) != low) return 6;
        if (sort.upperBound(u8, &items, key, order) != high) return 7;
        if (sort.partitionPoint(u8, &items, key, below) != low) return 8;
        const range = sort.equalRange(u8, &items, key, order);
        if (range[0] != low or range[1] != high) return 9;
    }
    const mixed = [_]u8{ 4, 2, 7, 2, 7 };
    if (sort.argMin(u8, &mixed, {}, less).? != 1 or sort.argMax(u8, &mixed, {}, less).? != 2) return 10;
    if (sort.min(u8, &mixed, {}, less).? != 2 or sort.max(u8, &mixed, {}, less).? != 7) return 11;
    if (sort.min(u8, items[0..0], {}, less) != null or sort.argMax(u8, items[0..0], {}, less) != null) return 12;
    var turned = mixed;
    std.mem.rotate(u8, &turned, 2);
    if (!std.mem.eql(u8, &turned, &.{ 7, 2, 7, 4, 2 })) return 13;
    return 42;
}
"#,
        42,
    );
}
