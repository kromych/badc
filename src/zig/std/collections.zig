pub fn ArrayList(comptime T: type) type {
    return struct {
        items: []T = &.{},
        capacity: usize = 0,
        pointer_stability: debug.SafetyLock = .{},

        const Self = @This();
        pub const empty = Self{};

        pub fn init(allocator: mem.Allocator) Self {
            _ = allocator;
            return .{};
        }

        pub fn initCapacity(allocator: mem.Allocator, num: usize) mem.Allocator.Error!Self {
            var self = Self{};
            try self.ensureTotalCapacity(allocator, num);
            return self;
        }

        pub fn deinit(self: *Self, allocator: mem.Allocator) void {
            if (self.capacity > 0) {
                allocator.free(self.items.ptr[0..self.capacity]);
            }
            self.items = &.{};
            self.capacity = 0;
        }

        pub fn ensureTotalCapacity(self: *Self, allocator: mem.Allocator, new_cap: usize) mem.Allocator.Error!void {
            if (self.capacity >= new_cap) return;
            var better = if (self.capacity == 0) 8 else self.capacity * 2;
            while (better < new_cap) better *= 2;
            const new_mem = try allocator.alloc(T, better);
            if (self.items.len > 0) {
                @memcpy(new_mem[0..self.items.len], self.items);
            }
            if (self.capacity > 0) {
                allocator.free(self.items.ptr[0..self.capacity]);
            }
            self.items = new_mem[0..self.items.len];
            self.capacity = better;
        }

        pub fn append(self: *Self, allocator: mem.Allocator, item: T) mem.Allocator.Error!void {
            try self.ensureTotalCapacity(allocator, self.items.len + 1);
            const ptr = self.items.ptr;
            ptr[self.items.len] = item;
            self.items = ptr[0 .. self.items.len + 1];
        }

        pub fn appendSlice(self: *Self, allocator: mem.Allocator, slice: []const T) mem.Allocator.Error!void {
            if (slice.len == 0) return;
            try self.ensureTotalCapacity(allocator, self.items.len + slice.len);
            const ptr = self.items.ptr;
            @memcpy(ptr[self.items.len .. self.items.len + slice.len], slice);
            self.items = ptr[0 .. self.items.len + slice.len];
        }

        pub fn pop(self: *Self) ?T {
            if (self.items.len == 0) return null;
            const val = self.items[self.items.len - 1];
            self.items = self.items[0 .. self.items.len - 1];
            return val;
        }

        pub fn clearRetainingCapacity(self: *Self) void {
            self.items = self.items[0..0];
        }

        pub fn toOwnedSlice(self: *Self, allocator: mem.Allocator) mem.Allocator.Error![]T {
            const out = try allocator.dupe(T, self.items);
            self.deinit(allocator);
            return out;
        }
    };
}

pub const ArrayListUnmanaged = ArrayList;

pub const array_list = struct {
    pub fn Aligned(comptime T: type, comptime _: anytype) type {
        return ArrayList(T);
    }
    pub const Unmanaged = ArrayList;

    pub fn Managed(comptime T: type) type {
        return struct {
            items: []T = &.{},
            capacity: usize = 0,
            allocator: mem.Allocator,
            pointer_stability: debug.SafetyLock = .{},

            const Self = @This();

            pub fn init(allocator: mem.Allocator) Self {
                return .{ .allocator = allocator };
            }

            pub fn initCapacity(allocator: mem.Allocator, num: usize) mem.Allocator.Error!Self {
                var self = Self.init(allocator);
                try self.ensureTotalCapacity(num);
                return self;
            }

            pub fn deinit(self: Self) void {
                if (self.capacity > 0) {
                    self.allocator.free(self.items.ptr[0..self.capacity]);
                }
            }

            pub fn ensureTotalCapacity(self: *Self, new_cap: usize) mem.Allocator.Error!void {
                if (self.capacity >= new_cap) return;
                var better = if (self.capacity == 0) 8 else self.capacity * 2;
                while (better < new_cap) better *= 2;
                const new_mem = try self.allocator.alloc(T, better);
                if (self.items.len > 0) {
                    @memcpy(new_mem[0..self.items.len], self.items);
                }
                if (self.capacity > 0) {
                    self.allocator.free(self.items.ptr[0..self.capacity]);
                }
                self.items = new_mem[0..self.items.len];
                self.capacity = better;
            }

            pub fn append(self: *Self, item: T) mem.Allocator.Error!void {
                try self.ensureTotalCapacity(self.items.len + 1);
                const ptr = self.items.ptr;
                ptr[self.items.len] = item;
                self.items = ptr[0 .. self.items.len + 1];
            }

            pub fn appendSlice(self: *Self, slice: []const T) mem.Allocator.Error!void {
                if (slice.len == 0) return;
                try self.ensureTotalCapacity(self.items.len + slice.len);
                const ptr = self.items.ptr;
                @memcpy(ptr[self.items.len .. self.items.len + slice.len], slice);
                self.items = ptr[0 .. self.items.len + slice.len];
            }

            pub fn pop(self: *Self) ?T {
                if (self.items.len == 0) return null;
                const val = self.items[self.items.len - 1];
                self.items = self.items[0 .. self.items.len - 1];
                return val;
            }

            pub fn clearRetainingCapacity(self: *Self) void {
                self.items = self.items[0..0];
            }

            pub fn toOwnedSlice(self: *Self) mem.Allocator.Error![]T {
                const out = try self.allocator.dupe(T, self.items);
                self.deinit();
                self.items = &.{};
                self.capacity = 0;
                return out;
            }
        };
    }
};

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

        pub fn getPtr(self: *Self, key: []const u8) ?*V {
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
