//! The command line of the process, as `std.process.Init.Minimal.args` gives it.
const Args = @This();

const std = @import("std");
const native_os = @import("builtin").os.tag;
const Allocator = std.mem.Allocator;
const assert = std.debug.assert;
const unicode = std.unicode;

vector: Vector,

/// On Windows the command line, encoded as WTF-16. Elsewhere the arguments, with the program's name
/// as the first.
pub const Vector = switch (native_os) {
    .windows => []const u16,
    .freestanding, .other => void,
    else => []const [*:0]const u8,
};

/// Gives one argument after another.
pub const Iterator = struct {
    const Inner = switch (native_os) {
        .windows => Windows,
        else => Posix,
    };

    inner: Inner,

    pub fn init(a: Args) Iterator {
        if (native_os == .wasi) @compileError("In WASI, use initAllocator instead.");
        if (native_os == .windows) @compileError("In Windows, use initAllocator instead.");
        return .{ .inner = .init(a) };
    }

    pub const InitError = Inner.InitError;

    /// `deinit` frees what this allocates.
    pub fn initAllocator(a: Args, gpa: Allocator) InitError!Iterator {
        if (native_os == .windows) return .{ .inner = try .init(gpa, a.vector) };
        return .{ .inner = .init(a) };
    }

    /// The next argument, or `null` after the last one. The slice belongs to the iterator. It is
    /// WTF-8 on Windows, and elsewhere bytes without a particular encoding.
    pub fn next(it: *Iterator) ?[:0]const u8 {
        return it.inner.next();
    }

    /// Leaves out one argument. Returns whether there was one.
    pub fn skip(it: *Iterator) bool {
        return it.inner.skip();
    }

    pub fn deinit(it: *Iterator) void {
        if (native_os == .windows) it.inner.deinit();
    }

    /// Takes a command line apart as the C runtime does since 2008, except that an empty one has no
    /// arguments, where the C runtime gives the name of the program.
    pub const Windows = struct {
        allocator: Allocator,
        cmd_line: []const u16,
        index: usize = 0,
        /// The arguments so far as WTF-8, each with a zero at its end.
        buffer: []u8,
        start: usize = 0,
        end: usize = 0,

        pub const InitError = error{OutOfMemory};

        /// `cmd_line_w` has to live as long as the iterator.
        pub fn init(gpa: Allocator, cmd_line_w: []const u16) Windows.InitError!Windows {
            // An argument is never longer than its text in the command line, and the space between
            // two arguments has room for the zero, for which the last one needs one byte more.
            const buffer = try gpa.alloc(u8, unicode.calcWtf8Len(cmd_line_w) + 1);
            return .{ .allocator = gpa, .cmd_line = cmd_line_w, .buffer = buffer };
        }

        pub fn next(self: *Windows) ?[:0]const u8 {
            return self.nextWithStrategy(next_strategy);
        }

        pub fn skip(self: *Windows) bool {
            return self.nextWithStrategy(skip_strategy);
        }

        const next_strategy = struct {
            const T = ?[:0]const u8;

            const eof = null;

            /// Returns the code unit that is the last one after this.
            fn emitBackslashes(self: *Windows, count: usize, last_emitted_code_unit: ?u16) ?u16 {
                for (0..count) |_| {
                    self.buffer[self.end] = '\\';
                    self.end += 1;
                }
                return if (count != 0) '\\' else last_emitted_code_unit;
            }

            /// A quote can stand between the two halves of a surrogate pair. They are one code
            /// point also then, since WTF-8 never has the halves of a pair next to each other.
            fn emitCharacter(self: *Windows, code_unit: u16, last_emitted_code_unit: ?u16) ?u16 {
                if (last_emitted_code_unit != null and
                    unicode.utf16IsLowSurrogate(code_unit) and
                    unicode.utf16IsHighSurrogate(last_emitted_code_unit.?))
                {
                    const pair = [2]u16{ last_emitted_code_unit.?, code_unit };
                    const codepoint = unicode.utf16DecodeSurrogatePair(&pair) catch unreachable;
                    // The first half has 3 bytes already.
                    const len = unicode.utf8Encode(codepoint, self.buffer[self.end - 3 ..]) catch unreachable;
                    assert(len == 4);
                    self.end += 1;
                    return null;
                }
                self.end += unicode.wtf8Encode(code_unit, self.buffer[self.end..]) catch unreachable;
                return code_unit;
            }

            fn yieldArg(self: *Windows) [:0]const u8 {
                self.buffer[self.end] = 0;
                const arg = self.buffer[self.start..self.end :0];
                self.end += 1;
                self.start = self.end;
                return arg;
            }
        };

        const skip_strategy = struct {
            const T = bool;

            const eof = false;

            fn emitBackslashes(_: *Windows, _: usize, last_emitted_code_unit: ?u16) ?u16 {
                return last_emitted_code_unit;
            }

            fn emitCharacter(_: *Windows, _: u16, last_emitted_code_unit: ?u16) ?u16 {
                return last_emitted_code_unit;
            }

            fn yieldArg(_: *Windows) bool {
                return true;
            }
        };

        /// The code unit at the place `ahead` of the current one, or 0 at the end.
        fn unitAt(self: *const Windows, ahead: usize) u16 {
            const at = self.index + ahead;
            return if (at < self.cmd_line.len) std.mem.littleToNative(u16, self.cmd_line[at]) else 0;
        }

        fn nextWithStrategy(self: *Windows, comptime strategy: type) strategy.T {
            var last: ?u16 = null;
            var inside_quotes = false;
            // In the name of the program a backslash is a character like others.
            if (self.index == 0) {
                if (self.unitAt(0) == 0) return strategy.eof;
                while (true) : (self.index += 1) switch (self.unitAt(0)) {
                    0 => return strategy.yieldArg(self),
                    '"' => inside_quotes = !inside_quotes,
                    ' ', '\t' => |char| {
                        if (!inside_quotes) {
                            self.index += 1;
                            return strategy.yieldArg(self);
                        }
                        last = strategy.emitCharacter(self, char, last);
                    },
                    else => |char| last = strategy.emitCharacter(self, char, last),
                };
            }

            while (true) : (self.index += 1) switch (self.unitAt(0)) {
                0 => return strategy.eof,
                ' ', '\t' => {},
                else => break,
            };

            // Each pair of backslashes before a quote is one backslash, and an odd one makes the
            // quote a character. In a quoted part two quotes are one character. Other backslashes
            // stand for themselves.
            var backslash_count: usize = 0;
            while (true) : (self.index += 1) switch (self.unitAt(0)) {
                0 => {
                    last = strategy.emitBackslashes(self, backslash_count, last);
                    return strategy.yieldArg(self);
                },
                ' ', '\t' => |char| {
                    last = strategy.emitBackslashes(self, backslash_count, last);
                    backslash_count = 0;
                    if (!inside_quotes) return strategy.yieldArg(self);
                    last = strategy.emitCharacter(self, char, last);
                },
                '"' => {
                    last = strategy.emitBackslashes(self, backslash_count / 2, last);
                    const is_escaped = backslash_count % 2 != 0;
                    backslash_count = 0;
                    if (is_escaped) {
                        last = strategy.emitCharacter(self, '"', last);
                    } else if (inside_quotes and self.unitAt(1) == '"') {
                        last = strategy.emitCharacter(self, '"', last);
                        self.index += 1;
                    } else {
                        inside_quotes = !inside_quotes;
                    }
                },
                '\\' => backslash_count += 1,
                else => |char| {
                    last = strategy.emitBackslashes(self, backslash_count, last);
                    backslash_count = 0;
                    last = strategy.emitCharacter(self, char, last);
                },
            };
        }

        pub fn deinit(self: *Windows) void {
            self.allocator.free(self.buffer);
        }
    };

    pub const Posix = struct {
        remaining: Vector,

        pub const InitError = error{};

        pub fn init(a: Args) Posix {
            return .{ .remaining = a.vector };
        }

        pub fn next(it: *Posix) ?[:0]const u8 {
            if (it.remaining.len == 0) return null;
            const arg = it.remaining[0];
            it.remaining = it.remaining[1..];
            return std.mem.sliceTo(arg, 0);
        }

        pub fn skip(it: *Posix) bool {
            if (it.remaining.len == 0) return false;
            it.remaining = it.remaining[1..];
            return true;
        }
    };
};

/// Use `iterateAllocator` for all platforms.
pub fn iterate(a: Args) Iterator {
    return .init(a);
}

/// The iterator's `deinit` frees what it allocates.
pub fn iterateAllocator(a: Args, gpa: Allocator) Iterator.InitError!Iterator {
    return .initAllocator(a, gpa);
}

pub const ToSliceError = error{ OutOfMemory, Unexpected };

/// All arguments. The result can have several allocations and point into `a`, so `arena` has to be
/// an allocator that frees everything at once.
pub fn toSlice(a: Args, arena: Allocator) ToSliceError![]const [:0]const u8 {
    if (native_os == .windows) {
        var it = try a.iterateAllocator(arena);
        var args: std.ArrayList([:0]const u8) = .empty;
        while (it.next()) |arg| try args.append(arena, arg);
        return args.items;
    }
    const args = try arena.alloc([:0]const u8, a.vector.len);
    for (args, a.vector) |*dst, src| dst.* = std.mem.sliceTo(src, 0);
    return args;
}
