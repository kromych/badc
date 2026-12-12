// A Zig file importing another: math_utils.zig defines the functions and the
// call counter.
const std = @import("std");
const math_utils = @import("math_utils.zig");

pub fn main() void {
    _ = std.c.printf("gcd(84, 30)   = %lld\n", math_utils.gcd(84, 30));
    _ = std.c.printf("pow(2, 16)    = %lld\n", math_utils.ipow(2, 16));
    _ = std.c.printf("calls so far  = %d\n", math_utils.calls);
}
