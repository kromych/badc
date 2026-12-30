const std = @import("std");

fn show(w: *std.Io.Writer, name: []const u8, text: []const u8) !void {
    try w.print("{s} [{s}]\n", .{ name, text });
}

fn sum(gpa: std.mem.Allocator, n: usize) !usize {
    const items = try gpa.alloc(usize, n);
    defer gpa.free(items);
    var total: usize = 0;
    for (items, 0..) |*item, i| item.* = i;
    for (items) |item| total += item;
    return total;
}

pub fn main(init: std.process.Init) !u8 {
    try std.Io.File.stdout().writeStreamingAll(init.io, "Hello, World!\n");
    var buffer: [256]u8 = undefined;
    var stdout = std.Io.File.stdout().writerStreaming(init.io, &buffer);
    const out = &stdout.interface;

    const arena = init.arena.allocator();
    const args = try init.minimal.args.toSlice(arena);
    for (args[1..], 1..) |arg, i| try out.print("{d}: '{s}' {d}\n", .{ i, arg, arg.len });
    var it = try init.minimal.args.iterateAllocator(init.gpa);
    defer it.deinit();
    try out.print("{}", .{it.skip()});
    var count: usize = 0;
    while (it.next()) |arg| count += arg.len;
    try out.print(" {d} {}\n", .{ count, it.skip() });

    const env = init.environ_map;
    for ([_][]const u8{ "GREETING", "EMPTY", "UNICODE", "ABSENT" }) |name| {
        try show(out, name, env.get(name) orelse "(none)");
    }
    const environ = init.minimal.environ;
    try out.print("{} {} {}\n", .{
        try environ.contains(init.gpa, "EMPTY"), try environ.containsUnempty(init.gpa, "EMPTY"),
        try environ.contains(init.gpa, "ABSENT"),
    });
    const greeting = try environ.getAlloc(init.gpa, "GREETING");
    defer init.gpa.free(greeting);
    try show(out, "getAlloc", greeting);
    if (environ.getAlloc(arena, "ABSENT")) |_| unreachable else |err| try out.print("{t}\n", .{err});
    try env.put("ADDED", "1");
    try env.put("GREETING", "changed");
    try out.print("{s} {s}", .{ env.get("ADDED").?, env.get("GREETING").? });
    try out.print(" {} {}\n", .{ env.swapRemove("ADDED"), env.contains("ADDED") });
    var map: std.process.Environ.Map = .init(init.gpa);
    defer map.deinit();
    for ([_][]const u8{ "a", "b", "c", "d" }) |name| try map.put(name, name);
    _ = map.orderedRemove("b");
    var entries = map.iterator();
    while (entries.next()) |entry| try out.print("{s}={s} ", .{ entry.key_ptr.*, entry.value_ptr.* });
    try out.print("{d}\n", .{map.count()});

    try out.print("{d} {d}\n", .{ try sum(init.gpa, 100), try sum(arena, 1000) });
    try out.flush();
    return @intCast(args.len);
}
