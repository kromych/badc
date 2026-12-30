pub const meta = struct {
    pub fn Elem(comptime T: type) type {
        return switch (@typeInfo(T)) {
            .array => |a| a.child,
            .vector => |v| v.child,
            .pointer => |p| switch (p.size) {
                .one => switch (@typeInfo(p.child)) {
                    .array => |a| a.child,
                    .vector => |v| v.child,
                    else => p.child,
                },
                else => p.child,
            },
            else => @compileError("expected array, vector, or pointer"),
        };
    }

    pub fn Child(comptime T: type) type {
        return switch (@typeInfo(T)) {
            .array => |a| a.child,
            .vector => |v| v.child,
            .pointer => |p| p.child,
            .optional => |o| o.child,
            else => @compileError("type has no child"),
        };
    }

    pub inline fn sentinel(comptime T: type) ?Child(T) {
        return switch (@typeInfo(T)) {
            .array => |a| a.sentinel(),
            .pointer => |p| p.sentinel(),
            else => null,
        };
    }

    pub fn Tag(comptime T: type) type {
        return switch (@typeInfo(T)) {
            .@"enum" => |e| e.tag_type,
            .@"union" => |u| u.tag_type.?,
            else => @compileError("expected enum or tagged union"),
        };
    }

    pub fn activeTag(u: anytype) Tag(@TypeOf(u)) {
        return @as(Tag(@TypeOf(u)), u);
    }

    pub const declarationInfo = @compileError("deprecated in favor of @hasDecl");
    pub const fields = @compileError("deprecated in favor of @typeInfo");

    pub fn fieldInfo(comptime T: type, comptime field: FieldEnum(T)) switch (@typeInfo(T)) {
        .@"struct" => struct { name: [:0]const u8, type: type, attrs: builtin.Type.Struct.FieldAttributes },
        .@"union" => struct { name: [:0]const u8, type: type, attrs: builtin.Type.Union.FieldAttributes },
        .@"enum" => struct { name: [:0]const u8, value: comptime_int },
        .error_set => struct { name: [:0]const u8 },
        else => @compileError("expected struct, union, error set or enum type"),
    } {
        const idx = @intFromEnum(field);
        return switch (@typeInfo(T)) {
            .@"struct" => |info| .{ .name = info.field_names[idx], .type = info.field_types[idx], .attrs = info.field_attrs[idx] },
            .@"union" => |info| .{ .name = info.field_names[idx], .type = info.field_types[idx], .attrs = info.field_attrs[idx] },
            .@"enum" => |info| .{ .name = info.field_names[idx], .value = info.field_values[idx] },
            .error_set => |info| .{ .name = info.error_names.?[idx] },
            else => unreachable,
        };
    }

    pub fn tags(comptime T: type) *const [fieldNames(T).len]T {
        return comptime blk: {
            const names = fieldNames(T);
            var res: [names.len]T = undefined;
            for (names, 0..) |name, i| {
                res[i] = @field(T, name);
            }
            const final = res;
            break :blk &final;
        };
    }

    /// An exhaustive enum with one tag per field of `T`, valued by position.
    pub fn FieldEnum(comptime T: type) type {
        return IndexEnum(fieldNames(T));
    }

    /// An exhaustive enum with one tag per public declaration of `T`.
    pub fn DeclEnum(comptime T: type) type {
        return IndexEnum(declarations(T));
    }

    fn IndexEnum(comptime names: []const [:0]const u8) type {
        comptime var bits: u16 = 0;
        while ((@as(usize, 1) << bits) < names.len) bits += 1;
        const IntTag = @Int(.unsigned, bits);
        comptime var values: [names.len]IntTag = undefined;
        for (0..names.len) |i| values[i] = @intCast(i);
        const final = values;
        return @Enum(IntTag, .exhaustive, names, &final);
    }

    pub fn ArgsTuple(comptime Function: type) type {
        const info = @typeInfo(Function).@"fn";
        var types: [info.param_types.len]type = undefined;
        for (info.param_types, 0..) |t, i| {
            types[i] = t orelse @compileError("ArgsTuple of a function with a generic parameter");
        }
        return @Tuple(&types);
    }

    pub fn fieldTypes(comptime T: type) []const type {
        return switch (@typeInfo(T)) {
            .@"struct" => |s| s.field_types,
            .@"union" => |u| u.field_types,
            else => @compileError("expected struct or union"),
        };
    }

    pub fn fieldNames(comptime T: type) []const [:0]const u8 {
        return switch (@typeInfo(T)) {
            .@"struct" => |s| s.field_names,
            .@"union" => |u| u.field_names,
            .@"enum" => |e| e.field_names,
            .error_set => |es| es.error_names.?,
            else => @compileError("expected container or error set type"),
        };
    }

    pub fn declarations(comptime T: type) []const [:0]const u8 {
        return switch (@typeInfo(T)) {
            .@"struct" => |s| s.decl_names,
            .@"union" => |u| u.decl_names,
            .@"enum" => |e| e.decl_names,
            .@"opaque" => |o| o.decl_names,
            else => @compileError("expected container type"),
        };
    }

    pub fn eql(a: anytype, b: @TypeOf(a)) bool {
        const T = @TypeOf(a);
        switch (@typeInfo(T)) {
            .@"struct" => |info| {
                if (info.layout == .@"packed") return a == b;
                inline for (info.field_names) |name| {
                    if (!eql(@field(a, name), @field(b, name))) return false;
                }
                return true;
            },
            .error_union => {
                if (a) |a_p| {
                    if (b) |b_p| return eql(a_p, b_p) else |_| return false;
                } else |a_e| {
                    if (b) |_| return false else |b_e| return a_e == b_e;
                }
            },
            .@"union" => |info| {
                if (info.layout == .@"packed") return a == b;
                const UnionTag = info.tag_type orelse
                    @compileError("cannot compare untagged union type " ++ @typeName(T));
                const tag_a: UnionTag = a;
                const tag_b: UnionTag = b;
                if (tag_a != tag_b) return false;
                return switch (a) {
                    inline else => |val, tag| return eql(val, @field(b, @tagName(tag))),
                };
            },
            .array => {
                for (a, b) |x, y| {
                    if (!eql(x, y)) return false;
                }
                return true;
            },
            .vector => return @reduce(.And, a == b),
            .pointer => |info| {
                return switch (info.size) {
                    .one, .many, .c => a == b,
                    .slice => a.ptr == b.ptr and a.len == b.len,
                };
            },
            .optional => {
                const some_a = a orelse return b == null;
                const some_b = b orelse return false;
                return eql(some_a, some_b);
            },
            else => return a == b,
        }
    }

    pub fn stringToEnum(comptime T: type, str: []const u8) ?T {
        inline for (@typeInfo(T).@"enum".field_names) |name| {
            if (mem.eql(u8, str, name)) return @field(T, name);
        }
        return null;
    }

    /// Whether `x.name()` calls a function for an `x` of type `T`.
    pub inline fn hasMethod(comptime T: type, comptime name: []const u8) bool {
        return switch (@typeInfo(T)) {
            .pointer => |p| p.size == .one and hasFn(p.child, name),
            else => hasFn(T, name),
        };
    }

    pub inline fn hasFn(comptime T: type, comptime name: []const u8) bool {
        return switch (@typeInfo(T)) {
            .@"struct", .@"union", .@"enum", .@"opaque" => @hasDecl(T, name) and @typeInfo(@TypeOf(@field(T, name))) == .@"fn",
            else => false,
        };
    }
};
