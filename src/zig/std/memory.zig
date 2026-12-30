pub const mem = struct {
    pub fn sort(comptime T: type, items: []T, context: anytype, comptime lessThan: fn (@TypeOf(context), lhs: T, rhs: T) bool) void {
        var i: usize = 1;
        while (i < items.len) : (i += 1) {
            const key = items[i];
            var j: usize = i;
            while (j > 0 and lessThan(context, key, items[j - 1])) : (j -= 1) {
                items[j] = items[j - 1];
            }
            items[j] = key;
        }
    }

    pub fn sortUnstable(comptime T: type, items: []T, context: anytype, comptime lessThan: fn (@TypeOf(context), lhs: T, rhs: T) bool) void {
        sort(T, items, context, lessThan);
    }

    pub const Alignment = enum(math.Log2Int(usize)) {
        @"1" = 0,
        @"2" = 1,
        @"4" = 2,
        @"8" = 3,
        @"16" = 4,
        @"32" = 5,
        @"64" = 6,
        _,

        pub fn fromByteUnits(n: usize) Alignment {
            debug.assert(math.isPowerOfTwo(n));
            return @fromBackingInt(@intCast(@ctz(n)));
        }

        pub fn toByteUnits(self: Alignment) usize {
            return @as(usize, 1) << @backingInt(self);
        }

        pub inline fn of(comptime T: type) Alignment {
            return comptime fromByteUnits(@alignOf(T));
        }

        /// The first address from `address` on with this alignment.
        pub fn forward(self: Alignment, address: usize) usize {
            const mask = self.toByteUnits() - 1;
            return (address + mask) & ~mask;
        }

        pub fn check(self: Alignment, address: usize) bool {
            return @ctz(address) >= @backingInt(self);
        }
    };

    pub const Allocator = struct {
        ptr: *anyopaque,
        vtable: *const VTable,

        pub const Error = error{OutOfMemory};

        pub const VTable = struct {
            alloc: *const fn (ctx: *anyopaque, len: usize, alignment: Alignment, ret_addr: usize) ?[*]u8,
            resize: *const fn (ctx: *anyopaque, memory: []u8, alignment: Alignment, new_len: usize, ret_addr: usize) bool,
            remap: *const fn (ctx: *anyopaque, memory: []u8, alignment: Alignment, new_len: usize, ret_addr: usize) ?[*]u8,
            free: *const fn (ctx: *anyopaque, memory: []u8, alignment: Alignment, ret_addr: usize) void,
        };

        pub fn alloc(self: Allocator, comptime T: type, n: usize) Error![]T {
            const byte_len = math.mul(usize, n, @sizeOf(T)) catch return error.OutOfMemory;
            if (byte_len == 0) {
                var empty_arr: [0]T = undefined;
                return empty_arr[0..0];
            }
            const raw = self.vtable.alloc(self.ptr, byte_len, Alignment.fromByteUnits(@alignOf(T)), 0) orelse return Error.OutOfMemory;
            @memset(raw[0..byte_len], undefined);
            const typed: [*]T = @ptrCast(@alignCast(raw));
            return typed[0..n];
        }

        pub fn allocSentinel(self: Allocator, comptime T: type, n: usize, comptime sentinel: T) Error![:sentinel]T {
            const raw = try self.alloc(T, n + 1);
            raw[n] = sentinel;
            return raw[0..n :sentinel];
        }

        pub fn realloc(self: Allocator, old_mem: anytype, new_n: usize) Error![]meta.Elem(@TypeOf(old_mem)) {
            const T = meta.Elem(@TypeOf(old_mem));
            const old_bytes_len = old_mem.len * @sizeOf(T);
            const new_bytes_len = new_n * @sizeOf(T);
            if (new_bytes_len == 0) {
                self.free(old_mem);
                var empty_arr: [0]T = undefined;
                return empty_arr[0..0];
            }
            if (old_bytes_len == 0) {
                return self.alloc(T, new_n);
            }
            const old_u8: [*]u8 = @ptrCast(@constCast(old_mem.ptr));
            if (self.vtable.remap(self.ptr, old_u8[0..old_bytes_len], Alignment.fromByteUnits(@alignOf(T)), new_bytes_len, 0)) |p| {
                const typed: [*]T = @ptrCast(@alignCast(p));
                return typed[0..new_n];
            }
            const raw = self.vtable.alloc(self.ptr, new_bytes_len, Alignment.fromByteUnits(@alignOf(T)), 0) orelse return Error.OutOfMemory;
            const fresh: [*]T = @ptrCast(@alignCast(raw));
            const copy_n = @min(old_mem.len, new_n);
            if (copy_n > 0) {
                @memcpy(fresh[0..copy_n], old_mem[0..copy_n]);
            }
            self.free(old_mem);
            return fresh[0..new_n];
        }

        pub fn free(self: Allocator, memory: anytype) void {
            const T = meta.Elem(@TypeOf(memory));
            const byte_len = memory.len * @sizeOf(T);
            if (byte_len == 0) return;
            const raw: [*]u8 = @ptrCast(@constCast(memory.ptr));
            @memset(raw[0..byte_len], undefined);
            self.vtable.free(self.ptr, raw[0..byte_len], Alignment.fromByteUnits(@alignOf(T)), 0);
        }

        pub fn create(self: Allocator, comptime T: type) Error!*T {
            const s = try self.alloc(T, 1);
            return &s[0];
        }

        pub fn destroy(self: Allocator, ptr: anytype) void {
            const T = @typeInfo(@TypeOf(ptr)).pointer.child;
            const raw: [*]u8 = @ptrCast(@constCast(ptr));
            self.vtable.free(self.ptr, raw[0..@sizeOf(T)], Alignment.fromByteUnits(@alignOf(T)), 0);
        }

        pub fn dupe(self: Allocator, comptime T: type, m: []const T) Error![]T {
            const out = try self.alloc(T, m.len);
            if (m.len > 0) @memcpy(out, m);
            return out;
        }

        pub fn dupeZ(self: Allocator, comptime T: type, m: []const T) Error![:0]T {
            const out = try self.allocSentinel(T, m.len, 0);
            if (m.len > 0) @memcpy(out[0..m.len], m);
            return out;
        }

        pub fn dupeSentinel(self: Allocator, comptime T: type, m: []const T, comptime sentinel: T) Error![:sentinel]T {
            const out = try self.allocSentinel(T, m.len, sentinel);
            if (m.len > 0) @memcpy(out[0..m.len], m);
            return out;
        }

        pub fn resize(self: Allocator, old_mem: anytype, new_n: usize) bool {
            const T = meta.Elem(@TypeOf(old_mem));
            const old_u8: [*]u8 = @ptrCast(@constCast(old_mem.ptr));
            return self.vtable.resize(
                self.ptr,
                old_u8[0 .. old_mem.len * @sizeOf(T)],
                Alignment.fromByteUnits(@alignOf(T)),
                new_n * @sizeOf(T),
                0,
            );
        }
    };

    pub fn eql(comptime T: type, a: []const T, b: []const T) bool {
        if (a.len != b.len) return false;
        var i: usize = 0;
        while (i < a.len) : (i += 1) {
            if (a[i] != b[i]) return false;
        }
        return true;
    }

    pub fn order(comptime T: type, lhs: []const T, rhs: []const T) math.Order {
        const n = @min(lhs.len, rhs.len);
        var i: usize = 0;
        while (i < n) : (i += 1) {
            if (lhs[i] < rhs[i]) return .lt;
            if (lhs[i] > rhs[i]) return .gt;
        }
        if (lhs.len < rhs.len) return .lt;
        if (lhs.len > rhs.len) return .gt;
        return .eq;
    }

    pub fn orderZ(comptime T: type, lhs: [*:0]const T, rhs: [*:0]const T) math.Order {
        var i: usize = 0;
        while (lhs[i] == rhs[i] and lhs[i] != 0) : (i += 1) {}
        return math.order(lhs[i], rhs[i]);
    }

    pub fn startsWith(comptime T: type, haystack: []const T, needle: []const T) bool {
        if (needle.len > haystack.len) return false;
        return eql(T, haystack[0..needle.len], needle);
    }

    pub fn endsWith(comptime T: type, haystack: []const T, needle: []const T) bool {
        if (needle.len > haystack.len) return false;
        return eql(T, haystack[haystack.len - needle.len .. haystack.len], needle);
    }

    pub fn indexOfScalar(comptime T: type, slice: []const T, value: T) ?usize {
        return indexOfScalarPos(T, slice, 0, value);
    }

    pub fn indexOfScalarPos(comptime T: type, slice: []const T, start_index: usize, value: T) ?usize {
        var i: usize = start_index;
        while (i < slice.len) : (i += 1) {
            if (slice[i] == value) return i;
        }
        return null;
    }

    pub fn lastIndexOfScalar(comptime T: type, slice: []const T, value: T) ?usize {
        var i: usize = slice.len;
        while (i > 0) {
            i -= 1;
            if (slice[i] == value) return i;
        }
        return null;
    }

    pub fn indexOfPos(comptime T: type, haystack: []const T, start_index: usize, needle: []const T) ?usize {
        if (needle.len == 0) return start_index;
        if (needle.len > haystack.len) return null;
        var i: usize = start_index;
        const limit = haystack.len - needle.len;
        while (i <= limit) : (i += 1) {
            if (eql(T, haystack[i .. i + needle.len], needle)) return i;
        }
        return null;
    }

    pub fn indexOf(comptime T: type, haystack: []const T, needle: []const T) ?usize {
        return indexOfPos(T, haystack, 0, needle);
    }

    pub fn lastIndexOf(comptime T: type, haystack: []const T, needle: []const T) ?usize {
        if (needle.len == 0) return haystack.len;
        if (needle.len > haystack.len) return null;
        var i: usize = haystack.len - needle.len + 1;
        while (i > 0) {
            i -= 1;
            if (eql(T, haystack[i .. i + needle.len], needle)) return i;
        }
        return null;
    }

    pub fn indexOfAny(comptime T: type, slice: []const T, values: []const T) ?usize {
        return indexOfAnyPos(T, slice, 0, values);
    }

    pub fn indexOfAnyPos(comptime T: type, slice: []const T, start_index: usize, values: []const T) ?usize {
        var i: usize = start_index;
        while (i < slice.len) : (i += 1) {
            if (indexOfScalar(T, values, slice[i]) != null) return i;
        }
        return null;
    }

    pub fn indexOfNone(comptime T: type, slice: []const T, values: []const T) ?usize {
        return indexOfNonePos(T, slice, 0, values);
    }

    pub fn indexOfNonePos(comptime T: type, slice: []const T, start_index: usize, values: []const T) ?usize {
        var i: usize = start_index;
        while (i < slice.len) : (i += 1) {
            if (indexOfScalar(T, values, slice[i]) == null) return i;
        }
        return null;
    }

    pub fn count(comptime T: type, haystack: []const T, needle: []const T) usize {
        if (needle.len == 0) return 0;
        var n: usize = 0;
        var i: usize = 0;
        while (indexOfPos(T, haystack, i, needle)) |pos| {
            n += 1;
            i = pos + needle.len;
        }
        return n;
    }

    pub fn trimLeft(comptime T: type, slice: []const T, values_to_strip: []const T) []const T {
        var begin: usize = 0;
        while (begin < slice.len and indexOfScalar(T, values_to_strip, slice[begin]) != null) : (begin += 1) {}
        return slice[begin..];
    }

    pub fn trimStart(comptime T: type, slice: []const T, values_to_strip: []const T) []const T {
        return trimLeft(T, slice, values_to_strip);
    }

    pub fn trimRight(comptime T: type, slice: []const T, values_to_strip: []const T) []const T {
        var end: usize = slice.len;
        while (end > 0 and indexOfScalar(T, values_to_strip, slice[end - 1]) != null) : (end -= 1) {}
        return slice[0..end];
    }

    pub fn trimEnd(comptime T: type, slice: []const T, values_to_strip: []const T) []const T {
        return trimRight(T, slice, values_to_strip);
    }

    pub fn trim(comptime T: type, slice: []const T, values_to_strip: []const T) []const T {
        return trimRight(T, trimLeft(T, slice, values_to_strip), values_to_strip);
    }

    pub fn SplitScalarIterator(comptime T: type) type {
        return struct {
            buffer: []const T,
            index: ?usize,
            delimiter: T,

            const Self = @This();

            pub fn next(self: *Self) ?[]const T {
                const start = self.index orelse return null;
                if (indexOfScalarPos(T, self.buffer, start, self.delimiter)) |end| {
                    self.index = end + 1;
                    return self.buffer[start..end];
                }
                self.index = null;
                return self.buffer[start..];
            }

            pub fn rest(self: Self) []const T {
                const start = self.index orelse return self.buffer[self.buffer.len..];
                return self.buffer[start..];
            }
        };
    }

    pub fn splitScalar(comptime T: type, buffer: []const T, delimiter: T) SplitScalarIterator(T) {
        return .{ .buffer = buffer, .index = 0, .delimiter = delimiter };
    }

    pub fn SplitSequenceIterator(comptime T: type) type {
        return struct {
            buffer: []const T,
            index: ?usize,
            delimiter: []const T,

            const Self = @This();

            pub fn next(self: *Self) ?[]const T {
                const start = self.index orelse return null;
                if (indexOfPos(T, self.buffer, start, self.delimiter)) |end| {
                    self.index = end + self.delimiter.len;
                    return self.buffer[start..end];
                }
                self.index = null;
                return self.buffer[start..];
            }

            pub fn rest(self: Self) []const T {
                const start = self.index orelse return self.buffer[self.buffer.len..];
                return self.buffer[start..];
            }
        };
    }

    pub fn splitSequence(comptime T: type, buffer: []const T, delimiter: []const T) SplitSequenceIterator(T) {
        return .{ .buffer = buffer, .index = 0, .delimiter = delimiter };
    }

    pub fn TokenIterator(comptime T: type) type {
        return TokenIteratorFor(T, []const T);
    }

    // A scalar delimiter belongs to the iterator. A slice into the
    // constructor's temporary array would dangle as soon as it returns.
    fn TokenIteratorFor(comptime T: type, comptime Delimiter: type) type {
        return struct {
            buffer: []const T,
            delimiter: Delimiter,
            index: usize,

            const Self = @This();

            fn isDelimiter(self: *const Self, value: T) bool {
                if (Delimiter == T) return self.delimiter == value;
                return indexOfScalar(T, self.delimiter, value) != null;
            }

            pub fn next(self: *Self) ?[]const T {
                while (self.index < self.buffer.len and self.isDelimiter(self.buffer[self.index])) {
                    self.index += 1;
                }
                if (self.index >= self.buffer.len) return null;
                const start = self.index;
                while (self.index < self.buffer.len and !self.isDelimiter(self.buffer[self.index])) {
                    self.index += 1;
                }
                return self.buffer[start..self.index];
            }

            pub fn rest(self: Self) []const T {
                return self.buffer[self.index..];
            }
        };
    }

    pub fn tokenizeAny(comptime T: type, buffer: []const T, delimiters: []const T) TokenIterator(T) {
        return .{ .buffer = buffer, .delimiter = delimiters, .index = 0 };
    }

    pub fn tokenizeScalar(comptime T: type, buffer: []const T, delimiter: T) TokenIteratorFor(T, T) {
        return .{ .buffer = buffer, .delimiter = delimiter, .index = 0 };
    }

    pub fn span(ptr: [*:0]const u8) [:0]const u8 {
        const n = if (@inComptime()) indexOfSentinel(u8, 0, ptr) else c.strlen(ptr);
        return ptr[0..n :0];
    }

    pub fn indexOfSentinel(comptime T: type, comptime sentinel: T, p: [*:sentinel]const T) usize {
        var i: usize = 0;
        while (p[i] != sentinel) : (i += 1) {}
        return i;
    }

    /// The value of type `T` whose parts are zero, `null`, or empty.
    pub fn zeroes(comptime T: type) T {
        switch (@typeInfo(T)) {
            .comptime_int, .int, .comptime_float, .float => return 0,
            .@"enum" => return @fromBackingInt(@intCast(0)),
            .void => return {},
            .bool => return false,
            .optional, .null => return null,
            .array => |info| return @splat(zeroes(info.child)),
            .vector => |info| return @splat(zeroes(info.child)),
            .@"struct" => |info| {
                if (@sizeOf(T) == 0) return undefined;
                var item: T = undefined;
                if (info.layout == .@"extern") {
                    @memset(asBytes(&item), 0);
                } else inline for (info.field_names, info.field_types, info.field_attrs) |name, Field, attrs| {
                    if (!attrs.@"comptime") @field(item, name) = zeroes(Field);
                }
                return item;
            },
            .@"union" => |info| if (info.layout == .@"extern") {
                var item: T = undefined;
                @memset(asBytes(&item), 0);
                return item;
            },
            .pointer => |info| switch (info.size) {
                .c => return null,
                .slice => {
                    if (comptime info.sentinel() == null) return &[0]info.child{};
                    if (comptime info.child == u8 and info.sentinel().? == 0) return "";
                    @compileError("Can't set a sentinel slice to zero. This would require allocating memory.");
                },
                .one, .many => {
                    if (info.attrs.@"allowzero") return @ptrFromInt(0);
                    @compileError("Only nullable and allowzero pointers can be set to zero.");
                },
            },
            else => {},
        }
        @compileError("Can't set a " ++ @typeName(T) ++ " to zero.");
    }

    fn AsBytesReturnType(comptime P: type) type {
        const ptr = @typeInfo(P).pointer;
        var attrs = ptr.attrs;
        if (attrs.@"align" == null and @alignOf(ptr.child) != 1) attrs.@"align" = @alignOf(ptr.child);
        return @Pointer(.one, attrs, [@sizeOf(ptr.child)]u8, null);
    }

    pub fn asBytes(ptr: anytype) AsBytesReturnType(@TypeOf(ptr)) {
        return @ptrCast(@alignCast(ptr));
    }

    pub fn copyForwards(comptime T: type, dest: []T, source: []const T) void {
        var i: usize = 0;
        while (i < source.len) : (i += 1) {
            dest[i] = source[i];
        }
    }

    pub fn copyBackwards(comptime T: type, dest: []T, source: []const T) void {
        var i: usize = source.len;
        while (i > 0) {
            i -= 1;
            dest[i] = source[i];
        }
    }

    pub fn swap(comptime T: type, a: *T, b: *T) void {
        const tmp = a.*;
        a.* = b.*;
        b.* = tmp;
    }

    pub fn reverse(comptime T: type, items: []T) void {
        if (items.len < 2) return;
        var lo: usize = 0;
        var hi: usize = items.len - 1;
        while (lo < hi) {
            const tmp = items[lo];
            items[lo] = items[hi];
            items[hi] = tmp;
            lo += 1;
            hi -= 1;
        }
    }

    pub inline fn readInt(comptime T: type, bytes: *const [@divExact(@typeInfo(T).int.bits, 8)]u8, endian: builtin.Endian) T {
        const n = @divExact(@typeInfo(T).int.bits, 8);
        var acc: u128 = 0;
        if (endian == .big) {
            var i: usize = 0;
            while (i < n) : (i += 1) {
                acc = (acc << 8) | @as(u128, bytes[i]);
            }
        } else {
            var i: usize = n;
            while (i > 0) {
                i -= 1;
                acc = (acc << 8) | @as(u128, bytes[i]);
            }
        }
        const U = @Int(.unsigned, @bitSizeOf(T));
        return @bitCast(@as(U, @truncate(acc)));
    }

    pub inline fn writeInt(comptime T: type, buf: *[@divExact(@typeInfo(T).int.bits, 8)]u8, value: T, endian: builtin.Endian) void {
        const n = @divExact(@typeInfo(T).int.bits, 8);
        const U = @Int(.unsigned, @bitSizeOf(T));
        const uval: u128 = @as(U, @bitCast(value));
        if (endian == .big) {
            var i: usize = 0;
            while (i < n) : (i += 1) {
                const shift: u7 = @intCast((n - 1 - i) * 8);
                buf[i] = @truncate(uval >> shift);
            }
        } else {
            var i: usize = 0;
            while (i < n) : (i += 1) {
                const shift: u7 = @intCast(i * 8);
                buf[i] = @truncate(uval >> shift);
            }
        }
    }

    pub fn concat(allocator: Allocator, comptime T: type, slices: []const []const T) Allocator.Error![]T {
        var total: usize = 0;
        for (slices) |s| total += s.len;
        const out = try allocator.alloc(T, total);
        var pos: usize = 0;
        for (slices) |s| {
            if (s.len > 0) @memcpy(out[pos .. pos + s.len], s);
            pos += s.len;
        }
        return out;
    }

    pub fn bytesToValue(comptime T: type, bytes: anytype) T {
        var out: T = undefined;
        const dst = asBytes(&out);
        if (dst.len > 0) @memcpy(dst, bytes[0..dst.len]);
        return out;
    }

    pub fn findScalar(comptime T: type, slice: []const T, value: T) ?usize {
        return indexOfScalar(T, slice, value);
    }

    pub fn findLastScalar(comptime T: type, slice: []const T, value: T) ?usize {
        return lastIndexOfScalar(T, slice, value);
    }

    pub fn find(comptime T: type, haystack: []const T, needle: []const T) ?usize {
        return indexOf(T, haystack, needle);
    }

    pub fn findAny(comptime T: type, slice: []const T, values: []const T) ?usize {
        return indexOfAny(T, slice, values);
    }

    pub fn findNone(comptime T: type, slice: []const T, values: []const T) ?usize {
        return indexOfNone(T, slice, values);
    }

    pub fn replacementSize(comptime T: type, input: []const T, needle: []const T, replacement: []const T) usize {
        if (needle.len == 0) return input.len;
        const n = count(T, input, needle);
        return input.len - n * needle.len + n * replacement.len;
    }

    pub fn replace(comptime T: type, input: []const T, needle: []const T, replacement: []const T, output: []T) usize {
        if (needle.len == 0) {
            if (input.len > 0) @memcpy(output[0..input.len], input);
            return 0;
        }
        var replacements: usize = 0;
        var i: usize = 0;
        var o: usize = 0;
        while (i < input.len) {
            if (i + needle.len <= input.len and eql(T, input[i .. i + needle.len], needle)) {
                if (replacement.len > 0) @memcpy(output[o .. o + replacement.len], replacement);
                o += replacement.len;
                i += needle.len;
                replacements += 1;
            } else {
                output[o] = input[i];
                o += 1;
                i += 1;
            }
        }
        return replacements;
    }

    pub fn join(allocator: Allocator, separator: []const u8, slices: []const []const u8) Allocator.Error![]u8 {
        if (slices.len == 0) return allocator.alloc(u8, 0);
        var total: usize = separator.len * (slices.len - 1);
        for (slices) |s| total += s.len;
        const out = try allocator.alloc(u8, total);
        var pos: usize = 0;
        for (slices, 0..) |s, idx| {
            if (idx > 0 and separator.len > 0) {
                @memcpy(out[pos .. pos + separator.len], separator);
                pos += separator.len;
            }
            if (s.len > 0) {
                @memcpy(out[pos .. pos + s.len], s);
                pos += s.len;
            }
        }
        return out;
    }
};

pub const heap = struct {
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
};
