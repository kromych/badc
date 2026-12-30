const std = @import("std");

pub fn main(init: std.process.Init) !void {
    const io = init.io;
    var buf: [256]u8 = undefined;
    var stdout = std.Io.File.stdout().writer(io, &buf);
    const out = &stdout.interface;

    var short: [16]u8 = undefined;
    for (0..2) |_| {
        io.random(&short);
        try out.print("{x}\n", .{&short});
    }
    io.random(short[0..0]);

    // More than some systems give at a time.
    var long: [70_000]u8 = @splat(0);
    try io.randomSecure(&long);
    try out.print("{x}\n", .{long[long.len - 16 ..]});
    var counts: [256]u32 = @splat(0);
    for (long) |byte| counts[byte] += 1;
    // The mean is 273 with a standard deviation of 17.
    for (counts) |count| if (count < 100 or count > 500) return error.NotRandom;
    try out.flush();
}
