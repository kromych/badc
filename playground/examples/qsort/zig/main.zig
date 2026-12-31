// Sixteen pseudo-random numbers below 100 in a slice allocated with the
// bundled std.heap.c_allocator, sorted by quicksort: Hoare's partition
// around the middle element.
const std = @import("std");

const N: usize = 16;

fn sort(a: []i32) void {
    if (a.len < 2) return;
    const pivot = a[(a.len - 1) / 2];
    var i: usize = 0;
    var j: usize = a.len - 1;
    while (true) {
        while (a[i] < pivot) i += 1;
        while (a[j] > pivot) j -= 1;
        if (i >= j) break;
        std.mem.swap(i32, &a[i], &a[j]);
        i += 1;
        j -= 1;
    }
    sort(a[0 .. j + 1]);
    sort(a[j + 1 ..]);
}

pub fn main() !void {
    const a = try std.heap.c_allocator.alloc(i32, N);
    defer std.heap.c_allocator.free(a);

    var seed: u32 = 2026;
    for (a) |*x| {
        seed = seed *% 1103515245 +% 12345;
        x.* = @intCast((seed >> 16) % 100);
    }
    sort(a);

    const io = std.Io.Threaded.global_single_threaded.io();
    var stdout = std.Io.File.stdout().writerStreaming(io, &.{});
    const out = &stdout.interface;
    for (a, 0..) |x, i| {
        if (i > 0) try out.print(" ", .{});
        try out.print("{d}", .{x});
    }
    try out.print("\n", .{});
}
