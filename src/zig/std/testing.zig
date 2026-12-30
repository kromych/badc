pub const testing = struct {
    pub const allocator = heap.c_allocator;
    pub const io = Io{ .seed = 0x243f6a8885a308d3 };

    pub fn refAllDecls(comptime T: type) void {
        if (!_builtin.is_test) return;
        inline for (comptime meta.declarations(T)) |name| {
            _ = &@field(T, name);
        }
    }

    pub fn refAllDeclsRecursive(comptime T: type) void {
        if (!_builtin.is_test) return;
        inline for (comptime meta.declarations(T)) |name| {
            if (@TypeOf(@field(T, name)) == type) {
                switch (@typeInfo(@field(T, name))) {
                    .@"struct", .@"enum", .@"union", .@"opaque" => refAllDeclsRecursive(@field(T, name)),
                    else => {},
                }
            }
            _ = &@field(T, name);
        }
    }

    pub fn expect(ok: bool) !void {
        if (!ok) return error.TestUnexpectedResult;
    }

    pub inline fn expectEqual(expected: anytype, actual: anytype) !void {
        const T = @TypeOf(expected, actual);
        const exp: T = expected;
        const act: T = actual;
        if (!meta.eql(exp, act)) return error.TestExpectedEqual;
    }

    pub inline fn expectEqualDeep(expected: anytype, actual: anytype) error{TestExpectedEqual}!void {
        const T = @TypeOf(expected, actual);
        return expectEqualDeepInner(T, expected, actual);
    }

    fn expectEqualDeepInner(comptime T: type, expected: T, actual: T) error{TestExpectedEqual}!void {
        switch (@typeInfo(T)) {
            .noreturn, .@"opaque", .frame, .@"anyframe" => @compileError("value of type " ++ @typeName(T) ++ " encountered"),
            .undefined, .null, .void => return,
            .pointer => |pointer| switch (pointer.size) {
                .c, .many => if (actual != expected) return error.TestExpectedEqual,
                .one => switch (@typeInfo(pointer.child)) {
                    .@"fn", .@"opaque" => if (actual != expected) return error.TestExpectedEqual,
                    else => try expectEqualDeep(expected.*, actual.*),
                },
                .slice => {
                    if (expected.len != actual.len) return error.TestExpectedEqual;
                    for (expected, actual) |e, a| try expectEqualDeep(e, a);
                },
            },
            .array => for (expected, actual) |e, a| try expectEqualDeep(e, a),
            .vector => |info| inline for (0..info.len) |i| try expectEqualDeep(expected[i], actual[i]),
            .@"struct" => |info| inline for (info.field_names) |name| {
                try expectEqualDeep(@field(expected, name), @field(actual, name));
            },
            .@"union" => |info| {
                if (info.tag_type == null) {
                    @compileError("Unable to compare untagged union values for type " ++ @typeName(T));
                }
                const Tag = meta.Tag(T);
                try expectEqual(@as(Tag, expected), @as(Tag, actual));
                switch (expected) {
                    inline else => |val, tag| try expectEqualDeep(val, @field(actual, @tagName(tag))),
                }
            },
            .optional => {
                if (expected) |e| {
                    if (actual) |a| try expectEqualDeep(e, a) else return error.TestExpectedEqual;
                } else if (actual != null) return error.TestExpectedEqual;
            },
            .error_union => {
                if (expected) |e| {
                    if (actual) |a| try expectEqualDeep(e, a) else |_| return error.TestExpectedEqual;
                } else |e| {
                    if (actual) |_| return error.TestExpectedEqual else |a| try expectEqualDeep(e, a);
                }
            },
            else => if (actual != expected) return error.TestExpectedEqual,
        }
    }

    pub fn expectEqualSlices(comptime T: type, expected: []const T, actual: []const T) !void {
        if (expected.len != actual.len) return error.TestExpectedEqual;
        var i: usize = 0;
        while (i < expected.len) : (i += 1) {
            if (!meta.eql(expected[i], actual[i])) return error.TestExpectedEqual;
        }
    }

    pub fn expectEqualStrings(expected: []const u8, actual: []const u8) !void {
        if (!mem.eql(u8, expected, actual)) return error.TestExpectedEqual;
    }

    pub fn expectEqualSentinel(comptime T: type, comptime sentinel: T, expected: [:sentinel]const T, actual: [:sentinel]const T) !void {
        try expectEqualSlices(T, expected, actual);
        if (actual[actual.len] != sentinel) return error.TestExpectedEqual;
    }

    pub inline fn expectApproxEqAbs(expected: anytype, actual: anytype, tolerance: anytype) !void {
        const T = @TypeOf(expected, actual, tolerance);
        if (!math.approxEqAbs(T, expected, actual, tolerance)) return error.TestExpectedApproxEqAbs;
    }

    pub inline fn expectApproxEqRel(expected: anytype, actual: anytype, tolerance: anytype) !void {
        const T = @TypeOf(expected, actual, tolerance);
        if (!math.approxEqRel(T, expected, actual, tolerance)) return error.TestExpectedApproxEqRel;
    }

    pub fn expectError(expected_error: anyerror, actual_error_union: anytype) !void {
        if (actual_error_union) |_| {
            return error.TestUnexpectedError;
        } else |actual_err| {
            if (actual_err != expected_error) return error.TestUnexpectedError;
        }
    }

    pub fn expectFmt(expected: []const u8, comptime template: []const u8, args: anytype) !void {
        if (@inComptime()) {
            var buf: [fmt.count(template, args)]u8 = undefined;
            return expectEqualStrings(expected, try fmt.bufPrint(&buf, template, args));
        }
        const actual = try fmt.allocPrint(allocator, template, args);
        defer allocator.free(actual);
        try expectEqualStrings(expected, actual);
    }
};
