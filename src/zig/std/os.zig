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
