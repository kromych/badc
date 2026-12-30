pub const Io = struct {
    seed: u64 = 0x9e3779b97f4a7c15,

    pub const StdWriter = struct {
        fd: c_int,

        pub fn print(self: StdWriter, comptime format_str: []const u8, args: anytype) !void {
            var buf: [4096]u8 = undefined;
            var out = (File{ .fd = self.fd }).writer(.{}, &buf);
            try out.interface.print(format_str, args);
            try out.interface.flush();
        }

        pub fn writeAll(self: StdWriter, bytes: []const u8) !void {
            try writeFd(self.fd, bytes);
        }
    };

    pub const StdFile = struct {
        fd: c_int,

        pub fn writer(self: StdFile) StdWriter {
            return .{ .fd = self.fd };
        }
    };

    pub fn getStdOut() StdFile {
        return .{ .fd = 1 };
    }

    pub fn getStdErr() StdFile {
        return .{ .fd = 2 };
    }

    pub const Clock = enum {
        real,
        awake,
        boot,
        cpu_process,
        cpu_thread,
    };

    pub const Timestamp = struct {
        nanoseconds: i96,

        pub fn now(_: Io, _: Clock) Timestamp {
            return .{ .nanoseconds = @as(i96, time.milliTimestamp()) * 1_000_000 };
        }

        pub fn toMilliseconds(self: Timestamp) i64 {
            return @intCast(@divTrunc(self.nanoseconds, 1_000_000));
        }

        pub fn toSeconds(self: Timestamp) i64 {
            return @intCast(@divTrunc(self.nanoseconds, 1_000_000_000));
        }
    };

    pub const Threaded = struct {
        pub const init_single_threaded: Threaded = .{};
        var global_instance: Threaded = .init_single_threaded;
        pub const global_single_threaded: *Threaded = &global_instance;

        pub fn io(self: *Threaded) Io {
            _ = self;
            return .{ .seed = @as(u64, @bitCast(time.milliTimestamp())) ^ 0x9e3779b97f4a7c15 };
        }

        pub fn deinit(self: *Threaded) void {
            _ = self;
        }
    };

    var global_rng_state: u64 = 0x243f6a8885a308d3;

    pub fn random(self: Io, buf: []u8) void {
        var x = global_rng_state ^ self.seed;
        if (x == 0) x = 0x9e3779b97f4a7c15;
        var i: usize = 0;
        while (i < buf.len) : (i += 1) {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            buf[i] = @truncate(x);
        }
        global_rng_state = x;
    }

    pub const Writer = struct {
        vtable: *const VTable,
        /// With no length, the writer is not buffered.
        buffer: []u8,
        /// `buffer[0..end]` has the bytes that are not drained yet.
        end: usize = 0,

        pub const Error = error{WriteFailed};

        pub const VTable = struct {
            /// Takes `buffer[0..end]`, then the slices of `data`, the last of
            /// them `splat` times. Returns how many bytes of `data` it took.
            drain: *const fn (w: *Writer, data: []const []const u8, splat: usize) Error!usize,
            flush: *const fn (w: *Writer) Error!void = defaultFlush,
            /// Makes room for `capacity` bytes and keeps the last `preserve`
            /// bytes in the buffer.
            rebase: *const fn (w: *Writer, preserve: usize, capacity: usize) Error!void = defaultRebase,
        };

        /// Writes to `buffer`, and fails when that is full.
        pub fn fixed(buffer: []u8) Writer {
            return .{
                .vtable = &.{ .drain = fixedDrain, .flush = noopFlush, .rebase = failingRebase },
                .buffer = buffer,
            };
        }

        pub const failing: Writer = .{
            .vtable = &.{ .drain = failingDrain, .rebase = failingRebase },
            .buffer = &.{},
        };

        pub fn buffered(w: *const Writer) []u8 {
            return w.buffer[0..w.end];
        }

        pub fn countSplat(data: []const []const u8, splat: usize) usize {
            var total: usize = data[data.len - 1].len * splat;
            for (data[0 .. data.len - 1]) |bytes| total += bytes.len;
            return total;
        }

        pub fn writeVec(w: *Writer, data: []const []const u8) Error!usize {
            return w.writeSplat(data, 1);
        }

        pub fn writeSplat(w: *Writer, data: []const []const u8, splat: usize) Error!usize {
            const n = countSplat(data, splat);
            if (w.end + n > w.buffer.len) return w.vtable.drain(w, data, splat);
            for (data[0 .. data.len - 1]) |bytes| w.append(bytes);
            const pattern = data[data.len - 1];
            if (pattern.len == 1) {
                @memset(w.buffer[w.end..][0..splat], pattern[0]);
                w.end += splat;
            } else for (0..splat) |_| w.append(pattern);
            return n;
        }

        /// Copies `bytes` to the buffer, which has room for them.
        fn append(w: *Writer, bytes: []const u8) void {
            @memcpy(w.buffer[w.end..][0..bytes.len], bytes);
            w.end += bytes.len;
        }

        pub fn flush(w: *Writer) Error!void {
            return w.vtable.flush(w);
        }

        pub fn defaultFlush(w: *Writer) Error!void {
            while (w.end != 0) _ = try w.vtable.drain(w, &.{""}, 1);
        }

        pub fn noopFlush(w: *Writer) Error!void {
            _ = w;
        }

        pub fn rebase(w: *Writer, preserve: usize, unused_capacity_len: usize) Error!void {
            if (w.buffer.len - w.end >= unused_capacity_len) return;
            return w.vtable.rebase(w, preserve, unused_capacity_len);
        }

        pub fn defaultRebase(w: *Writer, preserve: usize, minimum_len: usize) Error!void {
            while (w.buffer.len - w.end < minimum_len) {
                const head = w.end -| preserve;
                const kept = w.end - head;
                w.end = head;
                _ = try w.vtable.drain(w, &.{""}, 1);
                @memmove(w.buffer[w.end..][0..kept], w.buffer[head..][0..kept]);
                w.end += kept;
                debug.assert(w.buffer.len - preserve >= minimum_len);
            }
        }

        pub fn unusedCapacitySlice(w: *const Writer) []u8 {
            return w.buffer[w.end..];
        }

        pub fn unusedCapacityLen(w: *const Writer) usize {
            return w.buffer.len - w.end;
        }

        pub fn writableArray(w: *Writer, comptime len: usize) Error!*[len]u8 {
            const slice = try w.writableSliceGreedy(len);
            w.advance(len);
            return slice[0..len];
        }

        pub fn writableSlice(w: *Writer, len: usize) Error![]u8 {
            const slice = try w.writableSliceGreedy(len);
            w.advance(len);
            return slice[0..len];
        }

        pub fn writableSliceGreedy(w: *Writer, minimum_len: usize) Error![]u8 {
            try w.rebase(0, minimum_len);
            debug.assert(w.buffer.len - w.end >= minimum_len);
            return w.buffer[w.end..];
        }

        pub fn ensureUnusedCapacity(w: *Writer, n: usize) Error!void {
            _ = try w.writableSliceGreedy(n);
        }

        pub fn undo(w: *Writer, n: usize) void {
            w.end -= n;
        }

        pub fn advance(w: *Writer, n: usize) void {
            debug.assert(w.end + n <= w.buffer.len);
            w.end += n;
        }

        pub fn writeVecAll(w: *Writer, data: [][]const u8) Error!void {
            for (data) |bytes| try w.writeAll(bytes);
        }

        pub fn write(w: *Writer, bytes: []const u8) Error!usize {
            if (w.end + bytes.len > w.buffer.len) return w.vtable.drain(w, &.{bytes}, 1);
            w.append(bytes);
            return bytes.len;
        }

        pub fn writeAll(w: *Writer, bytes: []const u8) Error!void {
            var index: usize = 0;
            while (index < bytes.len) index += try w.write(bytes[index..]);
        }

        pub fn writeByte(w: *Writer, byte: u8) Error!void {
            if (w.end == w.buffer.len) return w.writeAll(&.{byte});
            w.buffer[w.end] = byte;
            w.end += 1;
        }

        pub fn splatByteAll(w: *Writer, byte: u8, n: usize) Error!void {
            var remaining = n;
            while (remaining > 0) remaining -= try w.splatByte(byte, remaining);
        }

        pub fn splatByte(w: *Writer, byte: u8, n: usize) Error!usize {
            return w.writeSplat(&.{&.{byte}}, n);
        }

        pub fn splatBytesAll(w: *Writer, bytes: []const u8, splat: usize) Error!void {
            for (0..splat) |_| try w.writeAll(bytes);
        }

        pub inline fn writeInt(w: *Writer, comptime T: type, value: T, endian: builtin.Endian) Error!void {
            var bytes: [@divExact(@typeInfo(T).int.bits, 8)]u8 = undefined;
            mem.writeInt(T, &bytes, value, endian);
            return w.writeAll(&bytes);
        }

        /// Copies from `file_reader` until `limit` bytes or the end of the file.
        pub fn sendFileAll(w: *Writer, file_reader: *File.Reader, limit: Limit) (Error || File.Reader.Error)!usize {
            var chunk: [4096]u8 = undefined;
            var remaining: usize = @backingInt(limit);
            var total: usize = 0;
            while (remaining > 0) {
                const n = try file_reader.readSome(chunk[0..@min(chunk.len, remaining)]);
                if (n == 0) break;
                try w.writeAll(chunk[0..n]);
                total += n;
                remaining -= n;
            }
            return total;
        }

        /// Writes `args` where the placeholders of `format` say. A format or
        /// an argument that does not fit is a compile error.
        pub fn print(w: *Writer, comptime format: []const u8, args: anytype) Error!void {
            const Args = @TypeOf(args);
            if (@typeInfo(Args) != .@"struct") {
                @compileError("expected tuple or struct argument, found " ++ @typeName(Args));
            }
            const names = @typeInfo(Args).@"struct".field_names;
            inline for (comptime fmt.pieces(format, names)) |piece| {
                if (piece.text.len != 0) try w.writeAll(piece.text);
                if (piece.placeholder) |p| {
                    const options: fmt.Options = .{
                        .fill = p.fill,
                        .alignment = p.alignment,
                        .width = optionValue(args, p.width),
                        .precision = optionValue(args, p.precision),
                    };
                    try w.printValue(p.specifier_arg, options, @field(args, names[piece.arg]), fmt.default_max_depth);
                }
            }
        }

        inline fn optionValue(args: anytype, comptime option: fmt.Specifier) ?usize {
            return switch (option) {
                .none => null,
                .number => |n| n,
                .named => |name| @field(args, name),
            };
        }

        pub fn alignBuffer(w: *Writer, buffer: []const u8, width: usize, alignment: fmt.Alignment, fill: u8) Error!void {
            const padding = width -| buffer.len;
            const left = switch (alignment) {
                .left => 0,
                .center => padding / 2,
                .right => padding,
            };
            try w.splatByteAll(fill, left);
            try w.writeAll(buffer);
            try w.splatByteAll(fill, padding - left);
        }

        pub fn alignBufferOptions(w: *Writer, buffer: []const u8, options: fmt.Options) Error!void {
            return w.alignBuffer(buffer, options.width orelse 0, options.alignment, options.fill);
        }

        pub fn printAddress(w: *Writer, value: anytype) Error!void {
            const T = @TypeOf(value);
            const Child = switch (@typeInfo(T)) {
                .pointer => |info| info.child,
                .optional => |info| if (@typeInfo(info.child) == .pointer) info.child else notAnAddress(T),
                else => notAnAddress(T),
            };
            const is_slice = @typeInfo(T) == .pointer and @typeInfo(T).pointer.size == .slice;
            try w.writeAll(@typeName(Child) ++ "@");
            return w.printInt(@intFromPtr(if (is_slice) value.ptr else value), 16, .lower, .{});
        }

        fn notAnAddress(comptime T: type) noreturn {
            @compileError("cannot format non-pointer type " ++ @typeName(T) ++ " with * specifier");
        }

        /// Writes `value` as the conversion `spec` says, which is what stands
        /// before the `:` of a placeholder.
        pub fn printValue(w: *Writer, comptime spec: []const u8, options: fmt.Options, value: anytype, max_depth: usize) Error!void {
            const T = @TypeOf(value);
            const info = @typeInfo(T);
            const is_any = comptime mem.eql(u8, spec, "any");
            if (comptime isConversion(spec)) return w.printConverted(spec, options, value, max_depth);
            if (info == .optional or info == .error_union) {
                const prefix = if (info == .optional) '?' else '!';
                const inner = comptime if (is_any)
                    spec
                else if (spec.len > 0 and spec[0] == prefix)
                    spec[1..]
                else if (info == .optional)
                    @compileError("cannot print optional without a specifier (i.e. {?} or {any})")
                else
                    @compileError("cannot print error union without a specifier (i.e. {!} or {any})");
                if (info == .optional) {
                    if (value) |payload| return w.printValue(inner, options, payload, max_depth);
                    return w.alignBufferOptions("null", options);
                }
                if (value) |payload| {
                    return w.printValue(inner, options, payload, max_depth);
                } else |err| {
                    return w.printValue("", options, err, max_depth);
                }
            }
            if (!is_any) switch (info) {
                .pointer => |p| switch (p.size) {
                    .one => {},
                    .many, .c => @compileError("cannot format pointer without a specifier (i.e. {s} or {*})"),
                    .slice => @compileError("cannot format slice without a specifier (i.e. {s}, {x}, {b64}, or {any})"),
                },
                .array => @compileError("cannot format array without a specifier (i.e. {s} or {any})"),
                else => if (spec.len != 0) invalidFmtError(spec, value),
            };
            switch (info) {
                .float, .comptime_float => return w.printFloat(value, options.toNumber(.decimal, .lower)),
                .int, .comptime_int => return w.printInt(value, 10, .lower, options),
                .bool => return w.alignBufferOptions(if (value) "true" else "false", options),
                .void => return w.alignBufferOptions("void", options),
                .null => return w.alignBufferOptions("null", options),
                .type => return w.alignBufferOptions(@typeName(value), options),
                .error_set => {
                    optionsForbidden(options);
                    try w.writeAll("error.");
                    return w.writeAll(@errorName(value));
                },
                .enum_literal => {
                    optionsForbidden(options);
                    return w.writeAll("." ++ @tagName(value));
                },
                .@"enum" => |e| {
                    optionsForbidden(options);
                    inline for (e.field_names) |name| {
                        if (value == @field(T, name)) return w.writeAll("." ++ name);
                    }
                    try w.writeAll("@fromBackingInt(");
                    try w.printInt(@backingInt(value), 10, .lower, .{});
                    return w.writeByte(')');
                },
                .@"union" => |u| {
                    if (max_depth == 0) return w.writeAll(".{ ... }");
                    if (u.tag_type) |Tag| {
                        inline for (u.field_names) |name| {
                            if (value == @field(Tag, name)) {
                                try w.writeAll(".{ ." ++ name ++ " = ");
                                try w.printValue("any", options, @field(value, name), max_depth - 1);
                                return w.writeAll(" }");
                            }
                        }
                        return;
                    }
                    if (u.layout == .auto) return w.writeAll(".{ ... }");
                    if (u.field_names.len == 0) return w.writeAll(".{}");
                    return w.printFields(options, value, u.field_names, true, max_depth);
                },
                .@"struct" => |s| {
                    if (max_depth == 0) return w.writeAll(".{ ... }");
                    return w.printFields(options, value, s.field_names, !s.is_tuple, max_depth);
                },
                .pointer => |p| switch (p.size) {
                    .one => switch (@typeInfo(p.child)) {
                        .array => |a| return w.printValue(spec, options, @as([]const a.child, value), max_depth),
                        .@"enum", .@"union", .@"struct" => return w.printValue(spec, options, value.*, max_depth),
                        else => {
                            try w.writeAll(@typeName(p.child) ++ "@");
                            return w.printInt(@intFromPtr(value), 16, .lower, options);
                        },
                    },
                    .many, .c => {
                        optionsForbidden(options);
                        return w.printAddress(value);
                    },
                    .slice => return w.printArray(spec, options, value, max_depth),
                },
                .array => return w.printArray(spec, options, &value, max_depth),
                .vector => return w.printVector(spec, options, value, max_depth),
                .@"fn" => @compileError("unable to format function body type, use '*const " ++ @typeName(T) ++ "' for a function pointer type"),
                else => @compileError("unable to format type '" ++ @typeName(T) ++ "'"),
            }
        }

        /// Whether `spec` is a conversion that says how a value is written.
        fn isConversion(comptime spec: []const u8) bool {
            for ([_][]const u8{
                "*", "f", "d", "c", "u", "b", "o", "x", "X", "s", "q", "B", "e", "E", "t", "Bi", "qf", "b64",
            }) |known| if (mem.eql(u8, spec, known)) return true;
            return false;
        }

        /// The number that the conversion `spec` gives, if it gives one.
        fn numberOf(comptime spec: []const u8) ?fmt.Number {
            if (spec.len != 1) return null;
            return switch (spec[0]) {
                'd' => .{ .mode = .decimal },
                'b' => .{ .mode = .binary },
                'o' => .{ .mode = .octal },
                'x' => .{ .mode = .hex },
                'X' => .{ .mode = .hex, .case = .upper },
                'e' => .{ .mode = .scientific },
                'E' => .{ .mode = .scientific, .case = .upper },
                else => null,
            };
        }

        /// Writes `value` with the conversion `spec`, one of [`isConversion`].
        fn printConverted(w: *Writer, comptime spec: []const u8, options: fmt.Options, value: anytype, max_depth: usize) Error!void {
            const T = @TypeOf(value);
            const info = @typeInfo(T);
            if (comptime numberOf(spec)) |number| {
                const as_number = options.toNumber(number.mode, number.case);
                const is_hex = number.mode == .hex;
                switch (info) {
                    .float, .comptime_float => {
                        if (is_hex) return w.printFloatHexOptions(value, as_number);
                        if (number.mode != .decimal and number.mode != .scientific) invalidFmtError(spec, value);
                        return w.printFloat(value, as_number);
                    },
                    .@"struct" => return value.formatNumber(w, as_number),
                    .int, .comptime_int, .@"enum" => {
                        const base = comptime number.mode.base() orelse invalidFmtError(spec, value);
                        return w.printInt(if (info == .@"enum") @backingInt(value) else value, base, number.case, options);
                    },
                    .vector => {
                        if (number.mode == .scientific) invalidFmtError(spec, value);
                        return w.printVector(spec, options, value, max_depth);
                    },
                    .pointer, .array => {
                        if (!is_hex) invalidFmtError(spec, value);
                        optionsForbidden(options);
                        return w.printHex(textOf(spec, &value), number.case);
                    },
                    else => invalidFmtError(spec, value),
                }
            }
            switch (spec[0]) {
                '*' => return w.printAddress(value),
                'f' => return value.format(w),
                'c' => return w.printAsciiChar(value, options),
                'u' => return w.printUnicodeCodepoint(value),
                's' => return w.alignBufferOptions(textOf(spec, &value), options),
                'q' => {
                    if (spec.len == 1) return w.printStringEscaped(textOf(spec, &value));
                    @compileError("the bundled library does not have the conversion 'qf'");
                },
                'b' => {
                    optionsForbidden(options);
                    return w.printBase64(textOf(spec, &value));
                },
                't' => switch (info) {
                    .error_set => return w.alignBufferOptions(@errorName(value), options),
                    .@"enum", .enum_literal, .@"union" => return w.alignBufferOptions(@tagName(value), options),
                    else => invalidFmtError(spec, value),
                },
                'B' => {
                    const units: ByteSizeUnits = if (spec.len == 1) .decimal else .binary;
                    switch (info) {
                        .int, .comptime_int => return w.printByteSize(value, units, options),
                        .@"struct" => return value.formatByteSize(w, units),
                        else => invalidFmtError(spec, value),
                    }
                },
                else => comptime unreachable,
            }
        }

        /// The bytes of the text that `ptr` points to.
        inline fn textOf(comptime spec: []const u8, ptr: anytype) []const u8 {
            switch (@typeInfo(@TypeOf(ptr.*))) {
                .pointer => |info| switch (info.size) {
                    .one, .slice => return ptr.*,
                    .many, .c => {
                        const is_text = comptime info.child == u8 and (info.size == .c or (info.sentinel() orelse 1) == 0);
                        if (!is_text) invalidFmtError(spec, ptr.*);
                        return mem.span(@as([*:0]const u8, @ptrCast(ptr.*)));
                    },
                },
                .array => return ptr,
                else => invalidFmtError(spec, ptr.*),
            }
        }

        /// The fields of a struct or a union, with their names or without.
        fn printFields(
            w: *Writer,
            options: fmt.Options,
            value: anytype,
            comptime names: []const [:0]const u8,
            comptime named: bool,
            max_depth: usize,
        ) Error!void {
            try w.writeAll(".{");
            inline for (names, 0..) |name, i| {
                const start = if (i == 0) " " else ", ";
                try w.writeAll(if (named) start ++ "." ++ name ++ " = " else start);
                try w.printValue("any", options, @field(value, name), max_depth - 1);
            }
            try w.writeAll(" }");
        }

        fn optionsForbidden(options: fmt.Options) void {
            debug.assert(options.precision == null);
            debug.assert(options.width == null);
        }

        pub fn printStringEscaped(w: *Writer, bytes: []const u8) Error!void {
            try w.writeByte('"');
            try zig.stringEscape(bytes, w);
            try w.writeByte('"');
        }

        pub fn printVector(w: *Writer, comptime spec: []const u8, options: fmt.Options, value: anytype, max_depth: usize) Error!void {
            const info = @typeInfo(@TypeOf(value)).vector;
            const array: [info.len]info.child = value;
            return w.printArray(spec, options, &array, max_depth);
        }

        pub fn printArray(w: *Writer, comptime spec: []const u8, options: fmt.Options, items: anytype, max_depth: usize) Error!void {
            if (max_depth == 0) return w.writeAll("{ ... }");
            try w.writeAll("{ ");
            for (items, 0..) |item, i| {
                if (i != 0) try w.writeAll(", ");
                try w.printValue(spec, options, item, max_depth - 1);
            }
            try w.writeAll(" }");
        }

        /// Prints an integer that fits as `usize` or `isize`, so that few
        /// types have a function of their own.
        pub inline fn printInt(w: *Writer, value: anytype, base: u8, case: fmt.Case, options: fmt.Options) Error!void {
            const T = @TypeOf(value);
            if (T == comptime_int) {
                if (comptime math.cast(usize, value)) |x| return w.printIntAny(x, base, case, options);
                if (comptime math.cast(isize, value)) |x| return w.printIntAny(x, base, case, options);
                return w.printIntAny(@as(math.IntFittingRange(value, value), value), base, case, options);
            }
            if (T != isize and T != usize) {
                const Word = if (@typeInfo(T).int.signedness == .signed) isize else usize;
                if (math.cast(Word, value)) |x| return w.printIntAny(x, base, case, options);
            }
            return w.printIntAny(value, base, case, options);
        }

        pub fn printIntAny(w: *Writer, value: anytype, base: u8, case: fmt.Case, options: fmt.Options) Error!void {
            debug.assert(base >= 2);
            const info = @typeInfo(@TypeOf(value)).int;
            // The digits in base 2 need the most room, and a sign.
            var buf: [1 + @max(@as(comptime_int, info.bits), 1)]u8 = undefined;
            var a: @Int(.unsigned, @max(info.bits, 8)) = @abs(value);
            var index: usize = buf.len;
            if (base == 10) {
                while (a >= 100) : (a = @divTrunc(a, 100)) {
                    index -= 2;
                    buf[index..][0..2].* = fmt.digits2(@intCast(a % 100));
                }
                if (a >= 10) {
                    index -= 2;
                    buf[index..][0..2].* = fmt.digits2(@intCast(a));
                } else {
                    index -= 1;
                    buf[index] = '0' + @as(u8, @intCast(a));
                }
            } else while (true) {
                index -= 1;
                buf[index] = fmt.digitToChar(@intCast(a % base), case);
                a /= base;
                if (a == 0) break;
            }
            // A signed integer has a plus sign when it has a width.
            if (info.signedness == .signed and (value < 0 or (options.width orelse 0) != 0)) {
                index -= 1;
                buf[index] = if (value < 0) '-' else '+';
            }
            return w.alignBufferOptions(buf[index..], options);
        }

        pub fn printAsciiChar(w: *Writer, ch: u8, options: fmt.Options) Error!void {
            return w.alignBufferOptions(&.{ch}, options);
        }

        pub fn printAscii(w: *Writer, bytes: []const u8, options: fmt.Options) Error!void {
            return w.alignBufferOptions(bytes, options);
        }

        /// The UTF-8 sequence of `cp`, or that of U+FFFD when it has none.
        pub fn printUnicodeCodepoint(w: *Writer, cp: u21) Error!void {
            var buf: [4]u8 = undefined;
            const n = unicode.utf8Encode(cp, &buf) catch return w.writeAll("\u{fffd}");
            return w.writeAll(buf[0..n]);
        }

        pub fn printFloat(w: *Writer, value: anytype, options: fmt.Number) Error!void {
            const mode: fmt.float.Mode = switch (options.mode) {
                .decimal => .decimal,
                .scientific => .scientific,
                .binary, .octal, .hex => unreachable,
            };
            var buf: [fmt.float.bufferSize(.decimal, f64)]u8 = undefined;
            const s = fmt.float.render(&buf, value, .{ .mode = mode, .precision = options.precision }) catch "(float)";
            return w.alignBuffer(s, options.width orelse 0, options.alignment, options.fill);
        }

        pub fn printFloatHexOptions(w: *Writer, value: anytype, options: fmt.Number) Error!void {
            debug.assert(options.mode == .hex);
            var buf: [50]u8 = undefined;
            var text: Writer = .fixed(&buf);
            text.printFloatHex(value, options.case, options.precision) catch unreachable;
            return w.alignBuffer(text.buffered(), options.width orelse 0, options.alignment, options.fill);
        }

        pub fn printFloatHex(w: *Writer, value: anytype, case: fmt.Case, opt_precision: ?usize) Error!void {
            const T = if (@TypeOf(value) == comptime_float) f128 else @TypeOf(value);
            const v: T = value;
            if (math.signbit(v)) try w.writeByte('-');
            if (math.isNan(v)) return w.writeAll(if (case == .lower) "nan" else "NAN");
            if (math.isInf(v)) return w.writeAll(if (case == .lower) "inf" else "INF");

            const Bits = @Int(.unsigned, @bitSizeOf(T));
            const mantissa_bits = math.floatMantissaBits(T);
            const fractional_bits = math.floatFractionalBits(T);
            const exponent_bits = math.floatExponentBits(T);
            const exponent_bias = (1 << (exponent_bits - 1)) - 1;
            const bits: Bits = @bitCast(v);
            var mantissa = bits & ((1 << mantissa_bits) - 1);
            var exponent: i32 = @as(u16, @truncate((bits >> mantissa_bits) & ((1 << exponent_bits) - 1)));

            if (exponent == 0 and mantissa == 0) {
                const zeros = opt_precision orelse 1;
                try w.writeAll(if (zeros > 0) "0x0." else "0x0");
                try w.splatByteAll('0', zeros);
                return w.writeAll("p0");
            }
            if (exponent == 0) {
                exponent += 1;
            } else if (fractional_bits == mantissa_bits) {
                mantissa |= 1 << fractional_bits;
            }

            const mantissa_digits = (fractional_bits + 3) / 4;
            mantissa <<= mantissa_digits * 4 - fractional_bits;
            if (opt_precision) |precision| {
                if (precision < mantissa_digits) {
                    // Two bits after the last digit and one for all below
                    // them decide the rounding: to nearest, ties to even.
                    var extra_bits = (mantissa_digits - precision) * 4;
                    while (extra_bits > 2) : (extra_bits -= 1) mantissa = (mantissa >> 1) | (mantissa & 1);
                    mantissa |= @intFromBool(mantissa & 0b100 != 0);
                    mantissa += 1;
                    mantissa >>= 2;
                    mantissa <<= @as(math.Log2Int(Bits), @intCast((mantissa_digits - precision) * 4));
                    if (mantissa & (1 << 1 + mantissa_digits * 4) != 0) {
                        mantissa >>= 1;
                        exponent += 1;
                    }
                }
            }

            var buf: [1 + mantissa_digits]u8 = undefined;
            debug.assert(fmt.printInt(&buf, mantissa, 16, case, .{ .fill = '0', .width = 1 + mantissa_digits }) == buf.len);
            const digits = mem.trimEnd(u8, buf[1..], "0");
            const precision = opt_precision orelse digits.len;
            try w.writeAll("0x");
            try w.writeByte(buf[0]);
            if (precision > 0) try w.writeByte('.');
            try w.writeAll(digits);
            try w.splatByteAll('0', precision -| digits.len);
            try w.writeByte('p');
            return w.printInt(exponent - exponent_bias, 10, case, .{});
        }

        pub const ByteSizeUnits = enum { decimal, binary };

        pub fn printByteSize(w: *Writer, value: u64, comptime units: ByteSizeUnits, options: fmt.Options) Error!void {
            if (value == 0) return w.alignBufferOptions("0B", options);
            var buf: [fmt.float.min_buffer_size + 3]u8 = undefined;
            const log2: usize = 63 - @as(usize, @clz(value));
            const magnitude = if (units == .decimal) log2 / 9 else log2 / 10;
            if (magnitude == 0) {
                const len = fmt.printInt(&buf, value, 10, .lower, .{});
                buf[len] = 'B';
                return w.alignBufferOptions(buf[0 .. len + 1], options);
            }
            var unit: f64 = 1;
            for (0..magnitude) |_| unit *= if (units == .decimal) 1000 else 1024;
            const scaled = @as(f64, @floatFromInt(value)) / unit;
            const len = (fmt.float.render(&buf, scaled, .{ .mode = .decimal, .precision = options.precision }) catch unreachable).len;
            const suffix = if (units == .decimal) "B" else "iB";
            buf[len] = if (units == .decimal) " kMGTPEZY"[magnitude] else " KMGTPEZY"[magnitude];
            @memcpy(buf[len + 1 ..][0..suffix.len], suffix);
            return w.alignBufferOptions(buf[0 .. len + 1 + suffix.len], options);
        }

        pub fn invalidFmtError(comptime spec: []const u8, value: anytype) noreturn {
            @compileError("invalid format string '" ++ spec ++ "' for type '" ++ @typeName(@TypeOf(value)) ++ "'");
        }

        pub fn printHex(w: *Writer, bytes: []const u8, case: fmt.Case) Error!void {
            for (bytes) |b| {
                try w.writeByte(fmt.digitToChar(b >> 4, case));
                try w.writeByte(fmt.digitToChar(b & 15, case));
            }
        }

        pub fn printBase64(w: *Writer, bytes: []const u8) Error!void {
            const digits = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
            var i: usize = 0;
            while (i < bytes.len) : (i += 3) {
                const n: usize = @min(3, bytes.len - i);
                var group: u24 = 0;
                for (0..3) |k| group = (group << 8) | (if (k < n) bytes[i + k] else 0);
                var out: [4]u8 = @splat('=');
                for (out[0 .. n + 1], 0..) |*ch, k| ch.* = digits[(group >> @intCast(18 - 6 * k)) & 63];
                try w.writeAll(&out);
            }
        }

        pub fn failingDrain(w: *Writer, data: []const []const u8, splat: usize) Error!usize {
            _ = .{ w, data, splat };
            return error.WriteFailed;
        }

        pub fn failingRebase(w: *Writer, preserve: usize, capacity: usize) Error!void {
            _ = .{ w, preserve, capacity };
            return error.WriteFailed;
        }

        /// Fills the buffer as far as it goes, and fails.
        pub fn fixedDrain(w: *Writer, data: []const []const u8, splat: usize) Error!usize {
            for (data, 1..) |bytes, i| {
                const times = if (i < data.len) 1 else splat;
                for (0..times) |_| {
                    const n = @min(bytes.len, w.buffer.len - w.end);
                    w.append(bytes[0..n]);
                    if (n < bytes.len) return error.WriteFailed;
                    if (n == 0) break;
                }
            }
            return countSplat(data, splat);
        }

        /// Removes `n` bytes from the front of the buffer. Returns how many
        /// of them it did not have.
        pub fn consume(w: *Writer, n: usize) usize {
            if (n < w.end) {
                const rest = w.buffer[n..w.end];
                @memmove(w.buffer[0..rest.len], rest);
                w.end = rest.len;
                return 0;
            }
            defer w.end = 0;
            return n - w.end;
        }

        pub fn consumeAll(w: *Writer) usize {
            w.end = 0;
            return 0;
        }

        /// Counts what is written to it.
        pub const Discarding = struct {
            count: u64,
            writer: Writer,

            pub fn init(buffer: []u8) Discarding {
                return .{
                    .count = 0,
                    .writer = .{ .vtable = &.{ .drain = Discarding.drain }, .buffer = buffer },
                };
            }

            pub fn fullCount(d: *const Discarding) u64 {
                return d.count + d.writer.end;
            }

            pub fn drain(w: *Writer, data: []const []const u8, splat: usize) Error!usize {
                const d: *Discarding = @alignCast(@fieldParentPtr("writer", w));
                const written = countSplat(data, splat);
                d.count += w.end + written;
                w.end = 0;
                return written;
            }
        };

        /// Writes to memory that grows as needed.
        pub const Allocating = struct {
            allocator: mem.Allocator,
            writer: Writer,

            const vtable: VTable = .{
                .drain = Allocating.drain,
                .flush = noopFlush,
                .rebase = Allocating.growingRebase,
            };

            pub fn init(allocator: mem.Allocator) Allocating {
                return .initOwnedSlice(allocator, &.{});
            }

            pub fn initCapacity(allocator: mem.Allocator, capacity: usize) error{OutOfMemory}!Allocating {
                return .initOwnedSlice(allocator, try allocator.alloc(u8, capacity));
            }

            pub fn initOwnedSlice(allocator: mem.Allocator, slice: []u8) Allocating {
                return .{ .allocator = allocator, .writer = .{ .buffer = slice, .vtable = &vtable } };
            }

            pub fn deinit(a: *Allocating) void {
                a.allocator.free(a.writer.buffer);
                a.* = undefined;
            }

            pub fn ensureUnusedCapacity(a: *Allocating, additional_count: usize) mem.Allocator.Error!void {
                const needed = math.add(usize, a.writer.end, additional_count) catch return error.OutOfMemory;
                return a.ensureTotalCapacity(needed);
            }

            pub fn ensureTotalCapacity(a: *Allocating, new_capacity: usize) mem.Allocator.Error!void {
                if (a.writer.buffer.len >= new_capacity) return;
                return a.ensureTotalCapacityPrecise(new_capacity +| (new_capacity / 2 + 64));
            }

            pub fn ensureTotalCapacityPrecise(a: *Allocating, new_capacity: usize) mem.Allocator.Error!void {
                if (a.writer.buffer.len >= new_capacity) return;
                a.writer.buffer = try a.allocator.realloc(a.writer.buffer, new_capacity);
            }

            pub fn toOwnedSlice(a: *Allocating) mem.Allocator.Error![]u8 {
                const slice = try a.allocator.realloc(a.writer.buffer, a.writer.end);
                a.writer.buffer = &.{};
                a.writer.end = 0;
                return slice;
            }

            pub fn toOwnedSliceSentinel(a: *Allocating, comptime sentinel: u8) mem.Allocator.Error![:sentinel]u8 {
                try a.ensureTotalCapacityPrecise(a.writer.end + 1);
                a.writer.buffer[a.writer.end] = sentinel;
                a.writer.end += 1;
                errdefer a.writer.end -= 1;
                const slice = try a.toOwnedSlice();
                return slice[0 .. slice.len - 1 :sentinel];
            }

            pub fn written(a: *Allocating) []u8 {
                return a.writer.buffered();
            }

            pub fn shrinkRetainingCapacity(a: *Allocating, new_len: usize) void {
                a.writer.end = new_len;
            }

            pub fn clearRetainingCapacity(a: *Allocating) void {
                a.shrinkRetainingCapacity(0);
            }

            fn drain(w: *Writer, data: []const []const u8, splat: usize) Error!usize {
                const a: *Allocating = @alignCast(@fieldParentPtr("writer", w));
                a.ensureUnusedCapacity(countSplat(data, splat) + 1) catch return error.WriteFailed;
                return w.writeSplat(data, splat);
            }

            fn growingRebase(w: *Writer, preserve: usize, minimum_len: usize) Error!void {
                _ = preserve;
                const a: *Allocating = @alignCast(@fieldParentPtr("writer", w));
                a.ensureUnusedCapacity(minimum_len) catch return error.WriteFailed;
            }
        };
    };

    pub const FixedBufferStream = struct {
        buffer: []u8,
        pos: usize = 0,

        pub const WriteError = error{NoSpaceLeft};

        pub const StreamWriter = struct {
            ctx: *FixedBufferStream,

            pub const Error = WriteError;

            pub fn writeAll(self: StreamWriter, bytes: []const u8) WriteError!void {
                if (self.ctx.pos + bytes.len > self.ctx.buffer.len) return error.NoSpaceLeft;
                if (bytes.len > 0) @memcpy(self.ctx.buffer[self.ctx.pos .. self.ctx.pos + bytes.len], bytes);
                self.ctx.pos += bytes.len;
            }

            pub fn write(self: StreamWriter, bytes: []const u8) WriteError!usize {
                try self.writeAll(bytes);
                return bytes.len;
            }

            pub fn writeByte(self: StreamWriter, byte: u8) WriteError!void {
                if (self.ctx.pos >= self.ctx.buffer.len) return error.NoSpaceLeft;
                self.ctx.buffer[self.ctx.pos] = byte;
                self.ctx.pos += 1;
            }

            pub fn writeByteNTimes(self: StreamWriter, byte: u8, n: usize) WriteError!void {
                if (self.ctx.pos + n > self.ctx.buffer.len) return error.NoSpaceLeft;
                if (n > 0) @memset(self.ctx.buffer[self.ctx.pos .. self.ctx.pos + n], byte);
                self.ctx.pos += n;
            }

            pub fn print(self: StreamWriter, comptime format_str: []const u8, args: anytype) WriteError!void {
                const s = try fmt.bufPrint(self.ctx.buffer[self.ctx.pos..], format_str, args);
                self.ctx.pos += s.len;
            }
        };

        pub fn writer(self: *FixedBufferStream) StreamWriter {
            return .{ .ctx = self };
        }

        pub fn getWritten(self: FixedBufferStream) []u8 {
            return self.buffer[0..self.pos];
        }

        pub fn reset(self: *FixedBufferStream) void {
            self.pos = 0;
        }
    };

    pub fn fixedBufferStream(buffer: []u8) FixedBufferStream {
        return .{ .buffer = buffer, .pos = 0 };
    }

    pub const Limit = enum(usize) {
        nothing = 0,
        unlimited = math.maxInt(usize),
        _,

        pub fn limited(n: usize) Limit {
            return @enumFromInt(n);
        }
    };

    /// A stream of the C library, or without one a file descriptor.
    pub const File = struct {
        handle: ?*anyopaque = null,
        fd: c_int = -1,

        pub const OpenFlags = fs.File.OpenFlags;
        pub const Stat = fs.File.Stat;

        pub fn stdout() File {
            return .{ .fd = 1 };
        }

        pub fn stderr() File {
            return .{ .fd = 2 };
        }

        pub fn stat(self: File, _: Io) !Stat {
            return (fs.File{ .handle = self.handle.? }).stat();
        }

        pub fn close(self: File, _: Io) void {
            _ = c.fclose(self.handle.?);
        }

        fn writeBytes(self: File, bytes: []const u8) Io.Writer.Error!void {
            const stream = self.handle orelse return writeFd(self.fd, bytes);
            if (c.fwrite(@ptrCast(bytes.ptr), 1, bytes.len, stream) != bytes.len) return error.WriteFailed;
        }

        pub fn writeStreamingAll(self: File, _: Io, bytes: []const u8) Io.Writer.Error!void {
            return self.writeBytes(bytes);
        }

        pub fn writer(self: File, _: Io, buffer: []u8) File.Writer {
            return .{
                .file = self,
                .interface = .{ .vtable = &.{ .drain = File.Writer.drain }, .buffer = buffer },
            };
        }

        pub const writerStreaming = File.writer;

        pub const Writer = struct {
            file: File,
            interface: Io.Writer,

            pub const init = File.writer;
            pub const initStreaming = File.writer;

            fn drain(w: *Io.Writer, data: []const []const u8, splat: usize) Io.Writer.Error!usize {
                const self: *File.Writer = @alignCast(@fieldParentPtr("interface", w));
                try self.file.writeBytes(w.buffered());
                w.end = 0;
                for (data[0 .. data.len - 1]) |bytes| try self.file.writeBytes(bytes);
                const pattern = data[data.len - 1];
                if (pattern.len == 1 and splat > 1 and w.buffer.len > 0) {
                    const n = @min(splat, w.buffer.len);
                    @memset(w.buffer[0..n], pattern[0]);
                    w.end = n;
                    return Io.Writer.countSplat(data, n);
                }
                for (0..splat) |_| try self.file.writeBytes(pattern);
                return Io.Writer.countSplat(data, splat);
            }
        };

        pub fn reader(self: File, _: Io, buffer: []u8) Reader {
            return .{ .file = self, .buffer = buffer };
        }

        pub const Reader = struct {
            file: File,
            buffer: []u8,

            pub const Error = error{ReadFailed};

            /// Reads up to `dest.len` bytes; 0 at the end of the file.
            pub fn readSome(self: *Reader, dest: []u8) Error!usize {
                if (dest.len == 0) return 0;
                return c.fread(@ptrCast(dest.ptr), 1, dest.len, self.file.handle.?);
            }
        };
    };

    pub const Dir = struct {
        pub fn cwd() Dir {
            return .{};
        }

        pub fn openFile(_: Dir, _: Io, sub_path: []const u8, flags: File.OpenFlags) !File {
            const f = try fs.cwd().openFile(sub_path, flags);
            return .{ .handle = f.handle };
        }
    };
};

pub const io = Io;

pub const fs = struct {
    pub const File = struct {
        handle: *anyopaque,

        pub const OpenFlags = struct {
            mode: enum { read_only, write_only, read_write } = .read_only,
        };

        pub const Stat = struct {
            size: u64,
            mtime: i128,
            atime: i128,
            ctime: i128,
        };

        pub fn stat(self: File) !Stat {
            const cur = c.ftell(self.handle);
            _ = c.fseek(self.handle, 0, 2);
            const end = c.ftell(self.handle);
            _ = c.fseek(self.handle, cur, 0);
            const now = time.nanoTimestamp();
            return .{
                .size = if (end > 0) @intCast(end) else 0,
                .mtime = now,
                .atime = now,
                .ctime = now,
            };
        }

        pub fn close(self: File) void {
            _ = c.fclose(self.handle);
        }

        pub fn readToEndAlloc(self: File, allocator: mem.Allocator, max_bytes: usize) ![]u8 {
            _ = c.fseek(self.handle, 0, 2);
            const len_l = c.ftell(self.handle);
            _ = c.fseek(self.handle, 0, 0);
            const len: usize = if (len_l > 0) @intCast(len_l) else 0;
            if (len > max_bytes) return error.FileTooBig;
            const buf = try allocator.alloc(u8, len);
            if (len > 0) {
                const got = c.fread(@ptrCast(buf.ptr), 1, len, self.handle);
                return buf[0..got];
            }
            return buf;
        }
    };

    pub const Dir = struct {
        pub fn openFile(_: Dir, sub_path: []const u8, flags: File.OpenFlags) !File {
            var path_buf: [1024]u8 = undefined;
            if (sub_path.len >= path_buf.len) return error.NameTooLong;
            if (sub_path.len > 0) @memcpy(path_buf[0..sub_path.len], sub_path);
            path_buf[sub_path.len] = 0;
            const mode: [*:0]const u8 = switch (flags.mode) {
                .read_only => "rb",
                .write_only => "wb",
                .read_write => "r+b",
            };
            const fp = c.fopen(@ptrCast(&path_buf[0]), mode) orelse return error.FileNotFound;
            return .{ .handle = fp };
        }
    };

    pub fn cwd() Dir {
        return .{};
    }
};
