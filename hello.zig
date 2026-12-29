const std = @import("std");

pub fn main() void {
    const i: u32 = 123;
    std.debug.print("Hello, {d}\n", .{i});
}
