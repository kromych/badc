const builtin = @import("builtin");
const std = @import("std");
const math = std.math;
const unicode = std.unicode;
const Clock = std.Io.Clock;

pub const windows = struct {
    /// Whether names that Windows compares without regard to case are the same.
    pub fn eqlIgnoreCaseWtf8(a: []const u8, b: []const u8) bool {
        const CSTR_EQUAL = 2;
        var a_it = unicode.Wtf8View.initUnchecked(a).iterator();
        var b_it = unicode.Wtf8View.initUnchecked(b).iterator();
        while (a_it.nextCodepoint()) |x| {
            const y = b_it.nextCodepoint() orelse return false;
            if (x == y) continue;
            const x_unit = [1]u16{math.cast(u16, x) orelse return false};
            const y_unit = [1]u16{math.cast(u16, y) orelse return false};
            if (kernel32.CompareStringOrdinal(&x_unit, 1, &y_unit, 1, 1) != CSTR_EQUAL) return false;
        }
        return b_it.nextCodepoint() == null;
    }

    pub const kernel32 = struct {
        pub extern "kernel32" fn WriteFile(file: isize, buf: [*]const u8, len: u32, written: ?*u32, overlapped: ?*anyopaque) c_int;
        pub extern "kernel32" fn GetCommandLineW() [*:0]const u16;
        pub extern "kernel32" fn GetEnvironmentStringsW() ?[*:0]const u16;
        pub extern "kernel32" fn FreeEnvironmentStringsW(strings: [*:0]const u16) c_int;
        pub extern "kernel32" fn GetEnvironmentVariableW(name: [*:0]const u16, value: ?[*]u16, size: u32) u32;
        pub extern "kernel32" fn CompareStringOrdinal(a: [*]const u16, a_len: c_int, b: [*]const u16, b_len: c_int, ignore_case: c_int) c_int;
        pub extern "kernel32" fn GetSystemTimePreciseAsFileTime(time: *i64) void;
        pub extern "kernel32" fn QueryPerformanceCounter(count: *i64) c_int;
        pub extern "kernel32" fn QueryPerformanceFrequency(frequency: *i64) c_int;
        pub extern "kernel32" fn GetCurrentProcess() ?*anyopaque;
        pub extern "kernel32" fn GetCurrentThread() ?*anyopaque;
        pub extern "kernel32" fn GetProcessTimes(process: ?*anyopaque, creation: *i64, exit: *i64, kernel: *i64, user: *i64) c_int;
        pub extern "kernel32" fn GetThreadTimes(thread: ?*anyopaque, creation: *i64, exit: *i64, kernel: *i64, user: *i64) c_int;
        pub fn SetConsoleOutputCP(cp: u32) c_int {
            _ = cp;
            return 1;
        }
    };
};

const random_calls = switch (builtin.os.tag) {
    .macos => struct {
        extern "c" fn CCRandomGenerateBytes(bytes: [*]u8, count: usize) c_int;

        fn fill(part: []u8) ?usize {
            return if (CCRandomGenerateBytes(part.ptr, part.len) == 0) part.len else null;
        }
    },
    .linux => struct {
        extern "c" fn syscall(number: c_long, ...) c_long;

        const GETRANDOM: c_long = if (builtin.cpu.arch == .x86_64) 318 else 278;

        fn fill(part: []u8) ?usize {
            // A signal can end the call before it has any bytes.
            for (0..64) |_| {
                const count = syscall(GETRANDOM, part.ptr, part.len, @as(c_uint, 0));
                if (count > 0) return @intCast(count);
            }
            return null;
        }
    },
    .windows => struct {
        extern "bcrypt" fn BCryptGenRandom(algorithm: ?*anyopaque, bytes: [*]u8, count: u32, flags: u32) c_int;

        const USE_SYSTEM_PREFERRED_RNG = 2;

        fn fill(part: []u8) ?usize {
            const status = BCryptGenRandom(null, part.ptr, @intCast(part.len), USE_SYSTEM_PREFERRED_RNG);
            return if (status == 0) part.len else null;
        }
    },
    .wasi => struct {
        /// The addresses of WASI have 32 bits, also on `wasm64`.
        extern "wasi_snapshot_preview1" fn random_get(bytes: u32, count: u32) u16;

        fn fill(part: []u8) ?usize {
            return if (random_get(@intCast(@intFromPtr(part.ptr)), @intCast(part.len)) == 0) part.len else null;
        }
    },
    else => @compileError("this target has no system that gives random bytes"),
};

/// Fills `buffer` with random bytes of the system.
pub fn getRandomBytes(buffer: []u8) error{EntropyUnavailable}!void {
    // Browsers refuse more at a time.
    const max = 65536;
    var done: usize = 0;
    while (done < buffer.len) {
        const part = buffer[done..][0..@min(buffer.len - done, max)];
        done += random_calls.fill(part) orelse return error.EntropyUnavailable;
    }
}

const clock_calls = switch (builtin.os.tag) {
    .macos, .linux => struct {
        const Timespec = extern struct { sec: i64, nsec: c_long };

        extern "c" fn clock_gettime(clock: c_int, time: *Timespec) c_int;
        extern "c" fn clock_getres(clock: c_int, resolution: *Timespec) c_int;

        const is_mac = builtin.os.tag == .macos;

        fn number(clock: Clock) c_int {
            return switch (clock) {
                .real => 0,
                .awake => if (is_mac) 8 else 1, // CLOCK_UPTIME_RAW, CLOCK_MONOTONIC
                .boot => if (is_mac) 4 else 7, // CLOCK_MONOTONIC_RAW, CLOCK_BOOTTIME
                .cpu_process => if (is_mac) 12 else 2,
                .cpu_thread => if (is_mac) 16 else 3,
            };
        }

        fn nanoseconds(time: Timespec) i96 {
            return @as(i96, time.sec) * std.time.ns_per_s + time.nsec;
        }

        fn now(clock: Clock) ?i96 {
            var time: Timespec = undefined;
            return if (clock_gettime(number(clock), &time) == 0) nanoseconds(time) else null;
        }

        fn resolution(clock: Clock) ?i96 {
            var time: Timespec = undefined;
            return if (clock_getres(number(clock), &time) == 0) nanoseconds(time) else null;
        }
    },
    .windows => struct {
        const kernel32 = windows.kernel32;

        /// The times of the system are in units of 100 ns, and its calendar begins in 1601.
        const ns_per_unit = 100;
        const units_until_1970 = 11_644_473_600 * (std.time.ns_per_s / ns_per_unit);

        fn now(clock: Clock) ?i96 {
            switch (clock) {
                .real => {
                    var time: i64 = undefined;
                    kernel32.GetSystemTimePreciseAsFileTime(&time);
                    return (@as(i96, time) - units_until_1970) * ns_per_unit;
                },
                .awake, .boot => {
                    const per_second = frequency() orelse return null;
                    var count: i64 = undefined;
                    if (kernel32.QueryPerformanceCounter(&count) == 0) return null;
                    const ticks: u64 = @intCast(count);
                    return @as(i96, ticks / per_second) * std.time.ns_per_s + ticks % per_second * std.time.ns_per_s / per_second;
                },
                .cpu_process, .cpu_thread => {
                    var created: i64 = undefined;
                    var exited: i64 = undefined;
                    var kernel: i64 = undefined;
                    var user: i64 = undefined;
                    const is_read = if (clock == .cpu_process)
                        kernel32.GetProcessTimes(kernel32.GetCurrentProcess(), &created, &exited, &kernel, &user)
                    else
                        kernel32.GetThreadTimes(kernel32.GetCurrentThread(), &created, &exited, &kernel, &user);
                    return if (is_read == 0) null else (@as(i96, kernel) + user) * ns_per_unit;
                },
            }
        }

        /// The system does not tell how often it counts the time of a processor.
        fn resolution(clock: Clock) ?i96 {
            return switch (clock) {
                .real, .awake, .boot => std.time.ns_per_s / (frequency() orelse return null),
                .cpu_process, .cpu_thread => null,
            };
        }

        fn frequency() ?u64 {
            var per_second: i64 = undefined;
            return if (kernel32.QueryPerformanceFrequency(&per_second) == 0) null else @intCast(per_second);
        }
    },
    .wasi => struct {
        extern "wasi_snapshot_preview1" fn clock_time_get(clock: u32, precision: u64, time: u32) u16;
        extern "wasi_snapshot_preview1" fn clock_res_get(clock: u32, resolution: u32) u16;

        fn number(clock: Clock) u32 {
            return switch (clock) {
                .real => 0,
                .awake, .boot => 1,
                .cpu_process => 2,
                .cpu_thread => 3,
            };
        }

        fn now(clock: Clock) ?i96 {
            var time: u64 = undefined;
            return if (clock_time_get(number(clock), 1, @intCast(@intFromPtr(&time))) == 0) time else null;
        }

        fn resolution(clock: Clock) ?i96 {
            var time: u64 = undefined;
            return if (clock_res_get(number(clock), @intCast(@intFromPtr(&time))) == 0) time else null;
        }
    },
    else => @compileError("this target has no system that gives the time"),
};

/// The nanoseconds on a clock of the system, or null if it lacks the clock.
pub fn clockNow(clock: Clock) ?i96 {
    return clock_calls.now(clock);
}

/// The nanoseconds from one value of the clock to the next, or null if the system does not tell.
pub fn clockResolution(clock: Clock) ?i96 {
    return clock_calls.resolution(clock);
}
