// Sums sin(x) cos(x) + exp(-x) + sqrt(x) over x = 0.01 .. 2.00 using Zig
// math builtins and times the loop with the C library's clock_gettime.
const std = @import("std");

const Timespec = extern struct {
    sec: i64,
    nsec: i64,
};

extern "c" fn erf(x: f64) f64;
extern "c" fn clock_gettime(id: c_int, ts: *Timespec) c_int;

// Linux's and the Windows C library's number for the clock.
const CLOCK_MONOTONIC: c_int = 1;

fn nowMs() f64 {
    var ts: Timespec = .{ .sec = 0, .nsec = 0 };
    if (clock_gettime(CLOCK_MONOTONIC, &ts) != 0) return 0.0;
    return @as(f64, @floatFromInt(ts.sec)) * 1000.0 + @as(f64, @floatFromInt(ts.nsec)) / 1e6;
}

pub fn main() void {
    const t0 = nowMs();
    var sum: f64 = 0.0;
    var i: i32 = 1;
    while (i <= 200) : (i += 1) {
        const x = @as(f64, @floatFromInt(i)) * 0.01;
        sum += @sin(x) * @cos(x) + @exp(-x) + @sqrt(x);
    }
    const t1 = nowMs();
    _ = std.c.printf("sum = %.9f (erf(1.0) = %.9f)\n", sum, erf(1.0));
    _ = std.c.printf("elapsed: %.2f ms\n", t1 - t0);
}
