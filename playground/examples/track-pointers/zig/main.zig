// A slice allocated with the bundled std.heap.c_allocator, read after it is
// freed.
const std = @import("std");

pub fn main() !void {
    const io = std.Io.Threaded.global_single_threaded.io();
    var stdout = std.Io.File.stdout().writerStreaming(io, &.{});
    const out = &stdout.interface;
    const buf = try std.heap.c_allocator.alloc(i32, 4);
    buf[0] = 42;
    try out.print("before free: buf[0] = {d}\n", .{buf[0]});
    std.heap.c_allocator.free(buf);

    // With --track-pointers, the SSA interpreter stops here:
    try out.print("after free:  buf[0] = {d}\n", .{buf[0]});
}
