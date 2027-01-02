//! For each clock: its name, its value, the least step of a few that it takes, and its resolution.
const std = @import("std");
const Clock = std.Io.Clock;
const Timestamp = std.Io.Timestamp;

/// Reads the clock until it goes on, and returns how far it went.
fn step(io: std.Io, clock: Clock) !i96 {
    const start = Timestamp.now(io, .awake);
    const first = clock.now(io);
    while (start.untilNow(io, .awake).toSeconds() < 20) {
        const nanoseconds = first.untilNow(io, clock).toNanoseconds();
        if (nanoseconds > 0) return nanoseconds;
        if (nanoseconds < 0 and clock != .real) return error.ClockWentBack;
    }
    return error.ClockStopped;
}

pub fn main(init: std.process.Init) !void {
    const io = init.io;
    var buf: [256]u8 = undefined;
    var stdout = std.Io.File.stdout().writerStreaming(io, &buf);
    const out = &stdout.interface;

    if (Clock.boot.now(io).nanoseconds < 0) return error.BeforeTheStart;
    const awake = Timestamp.now(io, .awake);
    if (awake.durationTo(.now(io, .boot)).nanoseconds < 0) return error.BootIsBehind;

    for ([_]Clock{ .real, .awake, .boot, .cpu_process, .cpu_thread }) |clock| {
        const now = clock.now(io).toNanoseconds();
        var least = try step(io, clock);
        for (0..4) |_| least = @min(least, try step(io, clock));
        try out.print("{t} {d} {d} ", .{ clock, now, least });
        if (clock.resolution(io)) |resolution| {
            try out.print("{d}\n", .{resolution.toNanoseconds()});
        } else |err| {
            try out.print("{t}\n", .{err});
        }
    }
    try out.flush();
}
