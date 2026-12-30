//! Checks how a program uses its memory. `deinit` reports the allocations that are not freed. A call
//! ends the program if its memory is no allocation, is freed already, or has another length or
//! alignment. Threads can share the allocator if the backing one allows it.
const SafeAllocator = @This();

const std = @import("std");
const mem = std.mem;
const Alignment = mem.Alignment;
const assert = std.debug.assert;
const panic = std.debug.panic;
const scoped_log = std.log.scoped(.SafeAllocator);

/// The bundled library has none of the options that Zig's has.
pub const Options = struct {};

backing: mem.Allocator,
is_locked: bool,
/// The allocations in use and some freed ones, by the hash of their address. At most half of the
/// table is in use, and its length is a power of two.
table: []Allocation,
/// How many entries of the table are not empty, and how many of them are in use.
filled: usize,
live: usize,
/// The most recent allocation in use, or 0.
last: usize,

const Allocation = struct {
    /// 0 for an empty entry.
    address: usize = 0,
    len: usize = 0,
    /// The allocations in use before and after this one, or 0.
    previous: usize = 0,
    next: usize = 0,
    alignment: Alignment = .@"1",
    is_freed: bool = false,

    fn memory(a: Allocation) FormatMemory {
        const ptr: [*]const u8 = @ptrFromInt(a.address);
        return .{ .memory = ptr[0..a.len], .alignment = a.alignment };
    }
};

const FormatMemory = struct {
    memory: []const u8,
    alignment: Alignment,

    pub fn format(m: FormatMemory, w: *std.Io.Writer) std.Io.Writer.Error!void {
        const len = m.memory.len;
        const args = .{ @intFromPtr(m.memory.ptr), len, len, m.alignment.toByteUnits() };
        return w.print("[addr: {x}, len: {} (0x{x}) align: {}]", args);
    }
};

pub fn init(backing: mem.Allocator, options: Options) SafeAllocator {
    _ = options;
    return .{ .backing = backing, .is_locked = false, .table = &.{}, .filled = 0, .live = 0, .last = 0 };
}

/// Frees what the program has not freed, and reports it. Returns the number of these allocations.
pub fn deinit(s: *SafeAllocator) usize {
    return s.deinitLog(true);
}

/// `deinit` that reports only if `log` is set.
pub fn deinitLog(s: *SafeAllocator, log: bool) usize {
    assert(!s.is_locked);
    const leaks = s.live;
    while (s.last != 0) {
        const leaked = s.table[s.find(s.last).?];
        if (log) scoped_log.err("leaked {f}", .{leaked.memory()});
        s.last = leaked.previous;
        const ptr: [*]u8 = @ptrFromInt(leaked.address);
        s.backing.rawFree(ptr[0..leaked.len], leaked.alignment, @returnAddress());
    }
    s.backing.free(s.table);
    s.* = undefined;
    return leaks;
}

pub fn allocator(s: *SafeAllocator) mem.Allocator {
    return .{ .ptr = s, .vtable = &.{ .alloc = alloc, .resize = resize, .remap = remap, .free = free } };
}

fn lock(ctx: *anyopaque) *SafeAllocator {
    const s: *SafeAllocator = @ptrCast(@alignCast(ctx));
    while (@cmpxchgWeak(bool, &s.is_locked, false, true, .acquire, .monotonic) != null) {}
    return s;
}

fn unlock(s: *SafeAllocator) void {
    @atomicStore(bool, &s.is_locked, false, .release);
}

/// The first entry to look at for `address`.
fn home(s: *const SafeAllocator, address: usize) usize {
    const hash = @as(u64, address) *% 0x9e3779b97f4a7c15;
    return @intCast(hash >> 32 & s.table.len - 1);
}

/// The entry of `address`, or the empty one that it can have.
fn place(s: *const SafeAllocator, address: usize) usize {
    var i = s.home(address);
    while (s.table[i].address != 0 and s.table[i].address != address) i = (i + 1) & (s.table.len - 1);
    return i;
}

fn find(s: *const SafeAllocator, address: usize) ?usize {
    if (s.table.len == 0) return null;
    const i = s.place(address);
    return if (s.table[i].address != 0) i else null;
}

/// Makes room for one entry more. The entries of freed allocations are left out of a new table.
fn grow(s: *SafeAllocator) mem.Allocator.Error!void {
    if (2 * (s.filled + 1) <= s.table.len) return;
    const old = s.table;
    var len: usize = 64;
    while (len < 4 * (s.live + 1)) len *= 2;
    s.table = try s.backing.alloc(Allocation, len);
    @memset(s.table, .{});
    for (old) |entry| if (entry.address != 0 and !entry.is_freed) {
        s.table[s.place(entry.address)] = entry;
    };
    s.filled = s.live;
    s.backing.free(old);
}

/// The entry of the allocation in use that `memory` is.
fn check(s: *SafeAllocator, memory: []u8, alignment: Alignment, what: []const u8) *Allocation {
    const given: FormatMemory = .{ .memory = memory, .alignment = alignment };
    const entry = &s.table[s.find(@intFromPtr(memory.ptr)) orelse panic("{s} of invalid memory {f}", .{ what, given })];
    if (entry.is_freed) {
        if (mem.eql(u8, what, "free")) panic("double free of {f}", .{given});
        panic("{s} after free of {f}", .{ what, given });
    }
    if (entry.len != memory.len or entry.alignment != alignment) {
        panic("{s} of {f} mismatches allocation of {f}", .{ what, given, entry.memory() });
    }
    return entry;
}

fn alloc(ctx: *anyopaque, len: usize, alignment: Alignment, ret_addr: usize) ?[*]u8 {
    const s = lock(ctx);
    defer s.unlock();
    s.grow() catch return null;
    const ptr = s.backing.rawAlloc(len, alignment, ret_addr) orelse return null;
    const address = @intFromPtr(ptr);
    const entry = &s.table[s.place(address)];
    if (entry.address == 0) s.filled += 1;
    entry.* = .{ .address = address, .len = len, .previous = s.last, .alignment = alignment };
    if (s.last != 0) s.table[s.find(s.last).?].next = address;
    s.last = address;
    s.live += 1;
    return ptr;
}

fn resize(ctx: *anyopaque, memory: []u8, alignment: Alignment, new_len: usize, ret_addr: usize) bool {
    const s = lock(ctx);
    defer s.unlock();
    const entry = s.check(memory, alignment, "resize");
    if (!s.backing.rawResize(memory, alignment, new_len, ret_addr)) return false;
    entry.len = new_len;
    return true;
}

/// Memory does not move, so that the program does not use the old place without an error.
fn remap(ctx: *anyopaque, memory: []u8, alignment: Alignment, new_len: usize, ret_addr: usize) ?[*]u8 {
    return if (resize(ctx, memory, alignment, new_len, ret_addr)) memory.ptr else null;
}

fn free(ctx: *anyopaque, memory: []u8, alignment: Alignment, ret_addr: usize) void {
    const s = lock(ctx);
    defer s.unlock();
    const entry = s.check(memory, alignment, "free");
    entry.is_freed = true;
    if (entry.previous != 0) s.table[s.find(entry.previous).?].next = entry.next;
    if (entry.next != 0) s.table[s.find(entry.next).?].previous = entry.previous else s.last = entry.previous;
    s.live -= 1;
    s.backing.rawFree(memory, alignment, ret_addr);
}
