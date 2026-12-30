const builtin = @import("builtin");
const std = @import("std");
const math = std.math;
const unicode = std.unicode;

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
