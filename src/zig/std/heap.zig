const std = @import("std");
const c = std.c;
const mem = std.mem;
const math = std.math;

/// The alignment that memory of `malloc` has on every target.
const malloc_alignment = 2 * @sizeOf(usize);

/// Memory with a larger alignment is a part of what `malloc` gives, whose
/// address stands before it.
fn cAlloc(_: *anyopaque, len: usize, alignment: mem.Alignment, _: usize) ?[*]u8 {
    const units = alignment.toByteUnits();
    if (units <= malloc_alignment) return @ptrCast(c.malloc(len) orelse return null);
    const whole = math.add(usize, len, units + @sizeOf(usize)) catch return null;
    const start = @intFromPtr(c.malloc(whole) orelse return null);
    const p: [*]u8 = @ptrFromInt(alignment.forward(start + @sizeOf(usize)));
    mallocStart(p).* = start;
    return p;
}

fn mallocStart(p: [*]u8) *usize {
    return @ptrFromInt(@intFromPtr(p) - @sizeOf(usize));
}

fn cResize(_: *anyopaque, _: []u8, _: mem.Alignment, _: usize, _: usize) bool {
    return false;
}

fn cRemap(ctx: *anyopaque, memory: []u8, alignment: mem.Alignment, new_len: usize, ret_addr: usize) ?[*]u8 {
    if (memory.len == 0) return cAlloc(ctx, new_len, alignment, ret_addr);
    if (alignment.toByteUnits() > malloc_alignment) return null;
    const p = c.realloc(@ptrCast(memory.ptr), new_len) orelse return null;
    return @ptrCast(p);
}

fn cFree(_: *anyopaque, memory: []u8, alignment: mem.Alignment, _: usize) void {
    if (memory.len == 0) return;
    if (alignment.toByteUnits() <= malloc_alignment) return c.free(@ptrCast(memory.ptr));
    c.free(@ptrFromInt(mallocStart(memory.ptr).*));
}

const c_vtable = mem.Allocator.VTable{
    .alloc = cAlloc,
    .resize = cResize,
    .remap = cRemap,
    .free = cFree,
};

var dummy_state: u8 = 0;

pub const c_allocator = mem.Allocator{
    .ptr = @ptrCast(&dummy_state),
    .vtable = &c_vtable,
};

pub const page_allocator = c_allocator;

pub fn GeneralPurposeAllocator(comptime _: anytype) type {
    return struct {
        const Self = @This();
        pub fn allocator(self: *Self) mem.Allocator {
            _ = self;
            return c_allocator;
        }
        pub fn deinit(self: *Self) enum { ok, leak } {
            _ = self;
            return .ok;
        }
    };
}

pub const ArenaAllocator = struct {
    child_allocator: mem.Allocator,

    pub fn init(child_allocator: mem.Allocator) ArenaAllocator {
        return .{ .child_allocator = child_allocator };
    }

    pub fn deinit(self: ArenaAllocator) void {
        _ = self;
    }

    pub fn allocator(self: *ArenaAllocator) mem.Allocator {
        return self.child_allocator;
    }
};

pub const FixedBufferAllocator = struct {
    end_index: usize,
    buffer: []u8,

    pub fn init(buffer: anytype) FixedBufferAllocator {
        const b: []u8 = if (@TypeOf(buffer) == []u8)
            buffer
        else
            @constCast(@as([]const u8, buffer));
        return .{
            .buffer = b,
            .end_index = 0,
        };
    }

    pub fn reset(self: *FixedBufferAllocator) void {
        self.end_index = 0;
    }

    fn fbaAlloc(ctx: *anyopaque, len: usize, alignment: mem.Alignment, _: usize) ?[*]u8 {
        const self: *FixedBufferAllocator = @ptrCast(@alignCast(ctx));
        const base = @intFromPtr(self.buffer.ptr);
        const aligned = alignment.forward(base + self.end_index) - base;
        if (aligned + len > self.buffer.len) return null;
        self.end_index = aligned + len;
        return self.buffer.ptr + aligned;
    }

    fn fbaResize(_: *anyopaque, _: []u8, _: mem.Alignment, _: usize, _: usize) bool {
        return false;
    }

    fn fbaRemap(_: *anyopaque, _: []u8, _: mem.Alignment, _: usize, _: usize) ?[*]u8 {
        return null;
    }

    fn fbaFree(_: *anyopaque, _: []u8, _: mem.Alignment, _: usize) void {}

    const vtable = mem.Allocator.VTable{
        .alloc = fbaAlloc,
        .resize = fbaResize,
        .remap = fbaRemap,
        .free = fbaFree,
    };

    pub fn allocator(self: *FixedBufferAllocator) mem.Allocator {
        return .{
            .ptr = @ptrCast(self),
            .vtable = &vtable,
        };
    }
};
