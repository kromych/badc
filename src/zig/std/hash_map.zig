const std = @import("std");
const mem = std.mem;
const ArrayList = std.ArrayList;

pub fn StringHashMap(comptime V: type) type {
    return struct {
        pub const Entry = struct {
            key_ptr: *[]const u8,
            value_ptr: *V,
        };
        pub const KV = struct {
            key: []const u8,
            value: V,
        };
        pub const GetOrPutResult = struct {
            key_ptr: *[]const u8,
            value_ptr: *V,
            found_existing: bool,
        };
        pub const Iterator = struct {
            entries: []KV,
            idx: usize = 0,
            pub fn next(self: *Iterator) ?Entry {
                if (self.idx >= self.entries.len) return null;
                const p = &self.entries[self.idx];
                self.idx += 1;
                return .{ .key_ptr = &p.key, .value_ptr = &p.value };
            }
        };

        allocator: mem.Allocator,
        entries: ArrayList(KV) = .empty,

        const Self = @This();

        pub fn init(allocator: mem.Allocator) Self {
            return .{ .allocator = allocator };
        }

        pub fn deinit(self: *Self) void {
            self.entries.deinit(self.allocator);
        }

        pub fn count(self: Self) usize {
            return self.entries.items.len;
        }

        pub fn put(self: *Self, key: []const u8, value: V) mem.Allocator.Error!void {
            for (self.entries.items) |*e| {
                if (mem.eql(u8, e.key, key)) {
                    e.value = value;
                    return;
                }
            }
            try self.entries.append(self.allocator, .{ .key = key, .value = value });
        }

        pub fn getOrPut(self: *Self, key: []const u8) mem.Allocator.Error!GetOrPutResult {
            for (self.entries.items) |*e| {
                if (mem.eql(u8, e.key, key)) {
                    return .{ .key_ptr = &e.key, .value_ptr = &e.value, .found_existing = true };
                }
            }
            try self.entries.append(self.allocator, .{ .key = key, .value = undefined });
            const e = &self.entries.items[self.entries.items.len - 1];
            return .{ .key_ptr = &e.key, .value_ptr = &e.value, .found_existing = false };
        }

        pub fn fetchPut(self: *Self, key: []const u8, value: V) mem.Allocator.Error!?KV {
            for (self.entries.items) |*e| {
                if (mem.eql(u8, e.key, key)) {
                    const old = e.*;
                    e.value = value;
                    return old;
                }
            }
            try self.entries.append(self.allocator, .{ .key = key, .value = value });
            return null;
        }

        pub fn get(self: Self, key: []const u8) ?V {
            for (self.entries.items) |e| {
                if (mem.eql(u8, e.key, key)) return e.value;
            }
            return null;
        }

        pub fn getPtr(self: Self, key: []const u8) ?*V {
            for (self.entries.items) |*e| {
                if (mem.eql(u8, e.key, key)) return &e.value;
            }
            return null;
        }

        pub fn contains(self: Self, key: []const u8) bool {
            return self.get(key) != null;
        }

        pub fn remove(self: *Self, key: []const u8) bool {
            return self.fetchRemove(key) != null;
        }

        /// Removes the entry for `key`, returning it.
        pub fn fetchRemove(self: *Self, key: []const u8) ?KV {
            for (self.entries.items, 0..) |e, i| {
                if (mem.eql(u8, e.key, key)) {
                    const last = self.entries.items.len - 1;
                    self.entries.items[i] = self.entries.items[last];
                    self.entries.items = self.entries.items[0..last];
                    return e;
                }
            }
            return null;
        }

        pub fn iterator(self: *const Self) Iterator {
            return .{ .entries = self.entries.items };
        }

        pub const KeyIterator = struct {
            entries: []KV,
            idx: usize = 0,
            pub fn next(self: *KeyIterator) ?*[]const u8 {
                if (self.idx >= self.entries.len) return null;
                self.idx += 1;
                return &self.entries[self.idx - 1].key;
            }
        };

        pub const ValueIterator = struct {
            entries: []KV,
            idx: usize = 0,
            pub fn next(self: *ValueIterator) ?*V {
                if (self.idx >= self.entries.len) return null;
                self.idx += 1;
                return &self.entries[self.idx - 1].value;
            }
        };

        pub fn keyIterator(self: *const Self) KeyIterator {
            return .{ .entries = self.entries.items };
        }

        pub fn valueIterator(self: *const Self) ValueIterator {
            return .{ .entries = self.entries.items };
        }
    };
}
