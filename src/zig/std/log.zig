const builtin = @import("builtin");
const std = @import("std");

pub const Level = enum {
    err,
    warn,
    info,
    debug,

    pub fn asText(comptime self: Level) []const u8 {
        return switch (self) {
            .err => "error",
            .warn => "warning",
            .info => "info",
            .debug => "debug",
        };
    }
};

pub const default_level: Level = if (builtin.mode == .debug) .debug else .info;
pub const default_log_scope = .default;
pub const default = scoped(default_log_scope);
pub const err = default.err;
pub const warn = default.warn;
pub const info = default.info;
pub const debug = default.debug;

pub fn logEnabled(comptime level: Level, comptime scope: @EnumLiteral()) bool {
    _ = scope;
    return @backingInt(level) <= @backingInt(default_level);
}

pub fn defaultLog(comptime level: Level, comptime scope: @EnumLiteral(), comptime format_str: []const u8, args: anytype) void {
    const scope_text = if (scope == .default) "" else "(" ++ @tagName(scope) ++ ")";
    std.debug.printAfter(comptime level.asText() ++ scope_text ++ ": ", format_str ++ "\n", args);
}

/// The functions whose messages name `scope`.
pub fn scoped(comptime scope: @EnumLiteral()) type {
    return struct {
        pub fn err(comptime format_str: []const u8, args: anytype) void {
            message(.err, format_str, args);
        }

        pub fn warn(comptime format_str: []const u8, args: anytype) void {
            message(.warn, format_str, args);
        }

        pub fn info(comptime format_str: []const u8, args: anytype) void {
            message(.info, format_str, args);
        }

        pub fn debug(comptime format_str: []const u8, args: anytype) void {
            message(.debug, format_str, args);
        }

        fn message(comptime level: Level, comptime format_str: []const u8, args: anytype) void {
            if (comptime logEnabled(level, scope)) defaultLog(level, scope, format_str, args);
        }
    };
}
