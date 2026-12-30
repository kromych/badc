//! The environment variables of the process, as `std.process.Init.Minimal.environ` gives them.
const Environ = @This();

const std = @import("std");
const native_os = @import("builtin").os.tag;
const Allocator = mem.Allocator;
const assert = std.debug.assert;
const mem = std.mem;
const unicode = std.unicode;
const windows = std.os.windows;

/// What the operating system provides, as it is.
block: Block,

pub const empty: Environ = .{ .block = .empty };

/// Windows moves the variables when one of them changes, so there it is only known whether the
/// process has some.
pub const Block = switch (native_os) {
    .windows, .freestanding, .other => GlobalBlock,
    else => PosixBlock,
};

pub const GlobalBlock = struct {
    use_global: bool,

    pub const empty: GlobalBlock = .{ .use_global = false };
    pub const global: GlobalBlock = .{ .use_global = true };

    pub fn deinit(_: GlobalBlock, _: Allocator) void {}

    pub fn isEmpty(block: GlobalBlock) bool {
        return !block.use_global;
    }
};

pub const PosixBlock = struct {
    slice: [:null]const ?[*:0]const u8,

    pub const empty: PosixBlock = .{ .slice = &.{} };

    pub fn deinit(block: PosixBlock, gpa: Allocator) void {
        for (block.slice) |entry| gpa.free(mem.span(entry.?));
        gpa.free(block.slice);
    }

    pub fn isEmpty(block: PosixBlock) bool {
        return block.slice.len == 0;
    }

    pub const View = struct {
        slice: []const [*:0]const u8,

        pub fn isEmpty(v: View) bool {
            return v.slice.len == 0;
        }
    };
    pub fn view(block: PosixBlock) View {
        return .{ .slice = @ptrCast(block.slice) };
    }
};

/// The variables by name, in the order in which they were added. The map owns a copy of each name
/// and each value. On Windows both are WTF-8, and the case of a name does not matter.
pub const Map = struct {
    /// The room for names and for values, `len` of which are in use.
    key_room: [][]const u8,
    value_room: [][]const u8,
    len: usize,
    allocator: Allocator,

    pub const Size = usize;

    fn eqlKeys(a: []const u8, b: []const u8) bool {
        return if (native_os == .windows) windows.eqlIgnoreCaseWtf8(a, b) else mem.eql(u8, a, b);
    }

    pub fn validateKeyForPut(key: []const u8) bool {
        if (native_os != .windows) return key.len > 0 and mem.findAny(u8, key, &.{ 0, '=' }) == null;
        // The names of some variables of the system begin with `=`.
        return unicode.wtf8ValidateSlice(key) and key.len > 0 and key[0] != 0 and
            mem.findAny(u8, key[1..], &.{ 0, '=' }) == null;
    }

    pub fn validateKeyForFetch(key: []const u8) bool {
        return native_os != .windows or unicode.wtf8ValidateSlice(key);
    }

    /// `allocator` is for the map and for its copies of the names and values.
    pub fn init(allocator: Allocator) Map {
        return .{ .key_room = &.{}, .value_room = &.{}, .len = 0, .allocator = allocator };
    }

    pub fn deinit(self: *Map) void {
        self.clearRetainingCapacity();
        self.allocator.free(self.key_room);
        self.allocator.free(self.value_room);
        self.* = undefined;
    }

    pub fn keys(map: *const Map) [][]const u8 {
        return map.key_room[0..map.len];
    }

    pub fn values(map: *const Map) [][]const u8 {
        return map.value_room[0..map.len];
    }

    fn indexOf(self: *const Map, key: []const u8) ?usize {
        for (self.keys(), 0..) |known, i| if (eqlKeys(known, key)) return i;
        return null;
    }

    fn ensureUnusedCapacity(self: *Map, additional: usize) Allocator.Error!void {
        if (self.len + additional <= self.key_room.len) return;
        const room = @max(self.len + additional, 2 * self.key_room.len, 16);
        const new_keys = try self.allocator.alloc([]const u8, room);
        errdefer self.allocator.free(new_keys);
        const new_values = try self.allocator.alloc([]const u8, room);
        @memcpy(new_keys[0..self.len], self.keys());
        @memcpy(new_values[0..self.len], self.values());
        self.allocator.free(self.key_room);
        self.allocator.free(self.value_room);
        self.key_room = new_keys;
        self.value_room = new_values;
    }

    pub fn putPosixBlock(map: *Map, view: PosixBlock.View) Allocator.Error!void {
        for (view.slice) |entry| {
            const text = mem.sliceTo(entry, 0);
            const key_len = mem.findScalar(u8, text, '=') orelse text.len;
            if (key_len != 0) try map.put(text[0..key_len], text[@min(key_len + 1, text.len)..]);
        }
    }

    /// Adds the variables in `strings`, `NAME=value` with a zero at the end of each and another one
    /// after the last.
    fn putWindowsStrings(map: *Map, strings: [*:0]const u16) Allocator.Error!void {
        var rest = strings;
        while (rest[0] != 0) {
            const text = mem.sliceTo(rest, 0);
            const key_len = mem.findScalarPos(u16, text, 1, '=') orelse text.len;
            const key = try unicode.wtf16LeToWtf8Alloc(map.allocator, text[0..key_len]);
            errdefer map.allocator.free(key);
            const value = try unicode.wtf16LeToWtf8Alloc(map.allocator, text[@min(key_len + 1, text.len)..]);
            errdefer map.allocator.free(value);
            try map.putMove(key, value);
            rest += text.len + 1;
        }
    }

    /// Like `put`, but the map owns `key` and `value` afterwards, unless this fails.
    pub fn putMove(self: *Map, key: []u8, value: []u8) Allocator.Error!void {
        assert(validateKeyForPut(key));
        if (self.indexOf(key)) |i| {
            self.allocator.free(self.key_room[i]);
            self.allocator.free(self.value_room[i]);
            self.key_room[i] = key;
            self.value_room[i] = value;
            return;
        }
        try self.ensureUnusedCapacity(1);
        self.key_room[self.len] = key;
        self.value_room[self.len] = value;
        self.len += 1;
    }

    /// Copies `key` and `value`. A key is not empty, and has no zero and no `=`, except on Windows
    /// as its first character, where it is WTF-8 also.
    pub fn put(self: *Map, key: []const u8, value: []const u8) Allocator.Error!void {
        assert(validateKeyForPut(key));
        const value_copy = try self.allocator.dupe(u8, value);
        errdefer self.allocator.free(value_copy);
        if (self.indexOf(key)) |i| {
            self.allocator.free(self.value_room[i]);
            self.value_room[i] = value_copy;
            return;
        }
        try self.ensureUnusedCapacity(1);
        self.key_room[self.len] = try self.allocator.dupe(u8, key);
        self.value_room[self.len] = value_copy;
        self.len += 1;
    }

    /// The place of the value, until the map grows.
    pub fn getPtr(self: Map, key: []const u8) ?*[]const u8 {
        assert(validateKeyForFetch(key));
        return &self.value_room[self.indexOf(key) orelse return null];
    }

    /// The map's copy of the value.
    pub fn get(self: Map, key: []const u8) ?[]const u8 {
        return (self.getPtr(key) orelse return null).*;
    }

    pub fn contains(m: *const Map, key: []const u8) bool {
        return m.getPtr(key) != null;
    }

    /// Removes `key`, and puts the last entry in its place. Returns whether there was one.
    pub fn swapRemove(self: *Map, key: []const u8) bool {
        const i = self.freeEntry(key) orelse return false;
        self.len -= 1;
        self.key_room[i] = self.key_room[self.len];
        self.value_room[i] = self.value_room[self.len];
        return true;
    }

    /// Removes `key`, and leaves the others in their order. Returns whether there was one.
    pub fn orderedRemove(self: *Map, key: []const u8) bool {
        const i = self.freeEntry(key) orelse return false;
        @memmove(self.key_room[i .. self.len - 1], self.key_room[i + 1 .. self.len]);
        @memmove(self.value_room[i .. self.len - 1], self.value_room[i + 1 .. self.len]);
        self.len -= 1;
        return true;
    }

    fn freeEntry(self: *Map, key: []const u8) ?usize {
        assert(validateKeyForFetch(key));
        const i = self.indexOf(key) orelse return null;
        self.allocator.free(self.key_room[i]);
        self.allocator.free(self.value_room[i]);
        return i;
    }

    pub fn count(self: Map) Size {
        return self.len;
    }

    pub const Entry = struct {
        key_ptr: *[]const u8,
        value_ptr: *[]const u8,
    };

    pub const Iterator = struct {
        keys: [*][]const u8,
        values: [*][]const u8,
        len: usize,
        index: usize = 0,

        pub fn next(it: *Iterator) ?Entry {
            if (it.index >= it.len) return null;
            defer it.index += 1;
            return .{ .key_ptr = &it.keys[it.index], .value_ptr = &it.values[it.index] };
        }

        pub fn reset(it: *Iterator) void {
            it.index = 0;
        }
    };

    pub fn iterator(self: *const Map) Iterator {
        return .{ .keys = self.key_room.ptr, .values = self.value_room.ptr, .len = self.len };
    }

    pub fn clone(m: *const Map, gpa: Allocator) Allocator.Error!Map {
        var new: Map = .init(gpa);
        errdefer new.deinit();
        try new.putAll(m);
        return new;
    }

    pub fn putAll(m: *Map, other: *const Map) Allocator.Error!void {
        try m.ensureUnusedCapacity(other.len);
        for (other.keys(), other.values()) |key, value| try m.put(key, value);
    }

    /// Frees all names and values, and keeps the room for them.
    pub fn clearRetainingCapacity(m: *Map) void {
        for (m.keys(), m.values()) |key, value| {
            m.allocator.free(key);
            m.allocator.free(value);
        }
        m.len = 0;
    }

    pub const createPosixBlock = @compileError("the bundled library does not start processes");
    pub const createWindowsBlock = createPosixBlock;
};

pub const CreateMapError = error{ OutOfMemory, Unexpected };

/// Copies the environment. `deinit` of the map frees it.
pub fn createMap(env: Environ, allocator: Allocator) CreateMapError!Map {
    var map: Map = .init(allocator);
    errdefer map.deinit();
    if (Block == PosixBlock) {
        try map.putPosixBlock(env.block.view());
    } else if (native_os == .windows and env.block.use_global) {
        const strings = windows.kernel32.GetEnvironmentStringsW() orelse return error.OutOfMemory;
        defer _ = windows.kernel32.FreeEnvironmentStringsW(strings);
        try map.putWindowsStrings(strings);
    }
    return map;
}

pub const ContainsError = error{
    OutOfMemory,
    /// The name is not WTF-8. Only on Windows.
    InvalidWtf8,
    Unexpected,
};

pub fn contains(environ: Environ, gpa: Allocator, key: []const u8) ContainsError!bool {
    if (!Map.validateKeyForFetch(key)) return error.InvalidWtf8;
    var map = try createMap(environ, gpa);
    defer map.deinit();
    return map.contains(key);
}

pub fn containsUnempty(environ: Environ, gpa: Allocator, key: []const u8) ContainsError!bool {
    if (!Map.validateKeyForFetch(key)) return error.InvalidWtf8;
    var map = try createMap(environ, gpa);
    defer map.deinit();
    const value = map.get(key) orelse return false;
    return value.len != 0;
}

pub inline fn containsConstant(environ: Environ, comptime key: []const u8) bool {
    if (native_os != .windows) return getPosix(environ, key) != null;
    return environ.lenWindows(comptime unicode.wtf8ToWtf16LeStringLiteral(key)) != null;
}

pub inline fn containsUnemptyConstant(environ: Environ, comptime key: []const u8) bool {
    if (native_os != .windows) return (getPosix(environ, key) orelse return false).len != 0;
    return (environ.lenWindows(comptime unicode.wtf8ToWtf16LeStringLiteral(key)) orelse return false) != 0;
}

/// The length of the value of `key`.
fn lenWindows(environ: Environ, key: [:0]const u16) ?usize {
    if (!environ.block.use_global or key.len == 0 or mem.findScalar(u16, key[1..], '=') != null) return null;
    // Without room for the value this is the size that it needs, with the zero at its end.
    const size = windows.kernel32.GetEnvironmentVariableW(key, null, 0);
    return if (size == 0) null else size - 1;
}

/// The value in the memory of the process. Not for Windows, where `getAlloc` gives a copy.
pub fn getPosix(environ: Environ, key: []const u8) ?[:0]const u8 {
    if (mem.findScalar(u8, key, '=') != null) return null;
    for (environ.block.view().slice) |entry| {
        const text = mem.sliceTo(entry, 0);
        if (mem.startsWith(u8, text, key) and text.len > key.len and text[key.len] == '=') return text[key.len + 1 ..];
    }
    return null;
}

pub const GetAllocError = error{
    OutOfMemory,
    EnvironmentVariableMissing,
    /// The name is not WTF-8. Only on Windows.
    InvalidWtf8,
};

/// A copy of the value, which the caller frees. It is WTF-8 on Windows.
pub fn getAlloc(environ: Environ, gpa: Allocator, key: []const u8) GetAllocError![]u8 {
    if (!Map.validateKeyForFetch(key)) return error.InvalidWtf8;
    var map = createMap(environ, gpa) catch return error.OutOfMemory;
    defer map.deinit();
    return gpa.dupe(u8, map.get(key) orelse return error.EnvironmentVariableMissing);
}
