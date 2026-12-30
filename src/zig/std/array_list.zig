const std = @import("std");
const debug = std.debug;
const mem = std.mem;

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
