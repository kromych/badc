// Links Zig with cross-platform assembly (fast.S) into one native binary.
// Switch Platform (Linux / macOS / Windows, x86-64 / AArch64) and build.
const std = @import("std");

extern "c" fn add_scaled(base: i64, index: i64) i64;

pub fn main() void {
    var i: i64 = 0;
    while (i < 5) : (i += 1) {
        _ = std.c.printf("add_scaled(100, %lld) = %lld\n", i, add_scaled(100, i));
    }
}
