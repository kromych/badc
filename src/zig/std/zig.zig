pub const zig = struct {
    pub const c_translation = struct {
        pub const builtins = struct {
            pub inline fn abs(val: c_int) c_int {
                return if (val == math.minInt(c_int)) val else @intCast(@abs(val));
            }

            pub fn add_overflow(a: anytype, b: anytype, result: *@TypeOf(a, b)) bool {
                const res = @addWithOverflow(a, b);
                result.* = res[0];
                return res[1] == 1;
            }

            pub inline fn assume(cond: bool) void {
                if (!cond) unreachable;
            }

            pub inline fn bswap16(val: u16) u16 {
                return @byteSwap(val);
            }

            pub inline fn bswap32(val: u32) u32 {
                return @byteSwap(val);
            }

            pub inline fn bswap64(val: u64) u64 {
                return @byteSwap(val);
            }

            pub inline fn ceilf(val: f32) f32 {
                return @ceil(val);
            }

            pub inline fn ceil(val: f64) f64 {
                return @ceil(val);
            }

            pub inline fn clz(val: c_uint) c_int {
                @setRuntimeSafety(false);
                return @as(c_int, @bitCast(@as(c_uint, @clz(val))));
            }

            pub inline fn constant_p(expr: anytype) c_int {
                _ = expr;
                return @intFromBool(false);
            }

            pub inline fn cosf(val: f32) f32 {
                return @cos(val);
            }

            pub inline fn cos(val: f64) f64 {
                return @cos(val);
            }

            pub inline fn ctz(val: c_uint) c_int {
                @setRuntimeSafety(false);
                return @as(c_int, @bitCast(@as(c_uint, @ctz(val))));
            }

            pub inline fn exp2f(val: f32) f32 {
                return @exp2(val);
            }

            pub inline fn exp2(val: f64) f64 {
                return @exp2(val);
            }

            pub inline fn expf(val: f32) f32 {
                return @exp(val);
            }

            pub inline fn exp(val: f64) f64 {
                return @exp(val);
            }

            pub inline fn expect(expr: c_long, expected: c_long) c_long {
                _ = expected;
                return expr;
            }

            pub inline fn fabsf(val: f32) f32 {
                return @abs(val);
            }

            pub inline fn fabs(val: f64) f64 {
                return @abs(val);
            }

            pub inline fn floorf(val: f32) f32 {
                return @floor(val);
            }

            pub inline fn floor(val: f64) f64 {
                return @floor(val);
            }

            pub inline fn elementwise_clzg(x: anytype, y: anytype) @TypeOf(x, y) {
                switch (@typeInfo(@TypeOf(x, y))) {
                    .int => |int| {
                        const U = @Int(.unsigned, int.bits);
                        const value: U = @bitCast(x);
                        if (value == 0) return y;

                        const result: U = @clz(value);
                        return @bitCast(result);
                    },
                    .vector => |vector| {
                        const Elem = @Int(.unsigned, @bitSizeOf(vector.child));
                        const U = @Vector(vector.len, Elem);
                        const value: U = @bitCast(x);
                        const fallback: U = @bitCast(y);
                        const zero: U = @splat(0);
                        const count: U = @clz(value);
                        const result: U = @select(Elem, value == zero, fallback, count);
                        return @bitCast(result);
                    },
                    else => unreachable,
                }
            }

            pub inline fn elementwise_ctzg(x: anytype, y: anytype) @TypeOf(x, y) {
                switch (@typeInfo(@TypeOf(x, y))) {
                    .int => |int| {
                        const U = @Int(.unsigned, int.bits);
                        const value: U = @bitCast(x);
                        if (value == 0) return y;

                        const result: U = @ctz(value);
                        return @bitCast(result);
                    },
                    .vector => |vector| {
                        const Elem = @Int(.unsigned, @bitSizeOf(vector.child));
                        const U = @Vector(vector.len, Elem);
                        const value: U = @bitCast(x);
                        const fallback: U = @bitCast(y);
                        const zero: U = @splat(0);
                        const count: U = @ctz(value);
                        const result: U = @select(Elem, value == zero, fallback, count);
                        return @bitCast(result);
                    },
                    else => unreachable,
                }
            }

            pub inline fn elementwise_fshl(a: anytype, b: anytype, amount: anytype) @TypeOf(a, b, amount) {
                switch (@typeInfo(@TypeOf(a, b, amount))) {
                    .int => |int| {
                        const U = @Int(.unsigned, int.bits);
                        const lhs: U = @bitCast(a);
                        const rhs: U = @bitCast(b);
                        const bits = @bitSizeOf(U);
                        const shift = @as(U, @bitCast(amount)) % bits;
                        if (shift == 0) return a;

                        const inverse_shift: U = @as(U, bits) - shift;
                        const result: U = (lhs << @intCast(shift)) | (rhs >> @intCast(inverse_shift));
                        return @bitCast(result);
                    },
                    .vector => |vector| {
                        const Elem = @Int(.unsigned, @bitSizeOf(vector.child));
                        const U = @Vector(vector.len, Elem);
                        const lhs: U = @bitCast(a);
                        const rhs: U = @bitCast(b);
                        const bits: U = @splat(@bitSizeOf(vector.child));
                        const zero: U = @splat(0);
                        const shift = @as(U, @bitCast(amount)) % bits;
                        const inverse_shift = @select(Elem, shift == zero, zero, bits - shift);

                        const rhs_term = @select(Elem, shift == zero, zero, rhs >> @intCast(inverse_shift));
                        const result: U = (lhs << @intCast(shift)) | rhs_term;
                        return @bitCast(result);
                    },
                    else => unreachable,
                }
            }

            pub inline fn elementwise_fshr(a: anytype, b: anytype, amount: anytype) @TypeOf(a, b, amount) {
                switch (@typeInfo(@TypeOf(a, b, amount))) {
                    .int => |int| {
                        const U = @Int(.unsigned, int.bits);
                        const lhs: U = @bitCast(a);
                        const rhs: U = @bitCast(b);
                        const bits = @bitSizeOf(U);
                        const shift = @as(U, @bitCast(amount)) % bits;
                        if (shift == 0) return b;

                        const inverse_shift: U = @as(U, bits) - shift;
                        const result: U = (lhs << @intCast(inverse_shift)) | (rhs >> @intCast(shift));
                        return @bitCast(result);
                    },
                    .vector => |vector| {
                        const Elem = @Int(.unsigned, @bitSizeOf(vector.child));
                        const U = @Vector(vector.len, Elem);
                        const lhs: U = @bitCast(a);
                        const rhs: U = @bitCast(b);
                        const bits: U = @splat(@bitSizeOf(vector.child));
                        const zero: U = @splat(0);
                        const shift = @as(U, @bitCast(amount)) % bits;
                        const inverse_shift = @select(Elem, shift == zero, zero, bits - shift);

                        const lhs_term = @select(Elem, shift == zero, zero, lhs << @intCast(inverse_shift));
                        const result: U = lhs_term | (rhs >> @intCast(shift));
                        return @bitCast(result);
                    },
                    else => unreachable,
                }
            }

            pub inline fn has_builtin(func: anytype) c_int {
                _ = func;
                return @intFromBool(true);
            }

            pub inline fn huge_valf() f32 {
                return math.inf(f32);
            }

            pub inline fn inff() f32 {
                return math.inf(f32);
            }

            pub inline fn isinf_sign(x: anytype) c_int {
                if (!math.isInf(x)) return 0;
                return if (math.isPositiveInf(x)) 1 else -1;
            }

            pub inline fn isinf(x: anytype) c_int {
                return @intFromBool(math.isInf(x));
            }

            pub inline fn isnan(x: anytype) c_int {
                return @intFromBool(math.isNan(x));
            }

            pub inline fn labs(val: c_long) c_long {
                return if (val == math.minInt(c_long)) val else @intCast(@abs(val));
            }

            pub inline fn llabs(val: c_longlong) c_longlong {
                return if (val == math.minInt(c_longlong)) val else @intCast(@abs(val));
            }

            pub inline fn log10f(val: f32) f32 {
                return @log10(val);
            }

            pub inline fn log10(val: f64) f64 {
                return @log10(val);
            }

            pub inline fn log2f(val: f32) f32 {
                return @log2(val);
            }

            pub inline fn log2(val: f64) f64 {
                return @log2(val);
            }

            pub inline fn logf(val: f32) f32 {
                return @log(val);
            }

            pub inline fn log(val: f64) f64 {
                return @log(val);
            }

            pub inline fn memcpy_chk(
                noalias dst: ?*anyopaque,
                noalias src: ?*const anyopaque,
                len: usize,
                remaining: usize,
            ) ?*anyopaque {
                if (len > remaining) @panic("__builtin___memcpy_chk called with len > remaining");
                if (len > 0) @memcpy(
                    @as([*]u8, @ptrCast(dst.?))[0..len],
                    @as([*]const u8, @ptrCast(src.?)),
                );
                return dst;
            }

            pub inline fn memcpy(
                noalias dst: ?*anyopaque,
                noalias src: ?*const anyopaque,
                len: usize,
            ) ?*anyopaque {
                if (len > 0) @memcpy(
                    @as([*]u8, @ptrCast(dst.?))[0..len],
                    @as([*]const u8, @ptrCast(src.?)),
                );
                return dst;
            }

            pub inline fn memset_chk(
                dst: ?*anyopaque,
                val: c_int,
                len: usize,
                remaining: usize,
            ) ?*anyopaque {
                if (len > remaining) @panic("__builtin___memset_chk called with len > remaining");
                const dst_cast = @as([*c]u8, @ptrCast(dst));
                @memset(dst_cast[0..len], @as(u8, @bitCast(@as(i8, @truncate(val)))));
                return dst;
            }

            pub inline fn memset(dst: ?*anyopaque, val: c_int, len: usize) ?*anyopaque {
                const dst_cast = @as([*c]u8, @ptrCast(dst));
                @memset(dst_cast[0..len], @as(u8, @bitCast(@as(i8, @truncate(val)))));
                return dst;
            }

            pub fn mul_overflow(a: anytype, b: anytype, result: *@TypeOf(a, b)) bool {
                const res = @mulWithOverflow(a, b);
                result.* = res[0];
                return res[1] == 1;
            }

            pub inline fn nanf(tagp: []const u8) f32 {
                const parsed = fmt.parseUnsigned(c_ulong, tagp, 0) catch 0;
                const bits: u23 = @truncate(parsed);
                return @bitCast(@as(u32, bits) | @as(u32, @bitCast(math.nan(f32))));
            }

            pub inline fn object_size(ptr: ?*const anyopaque, ty: c_int) usize {
                _ = ptr;
                if (ty == 0 or ty == 1) return @as(usize, @bitCast(-@as(isize, 1)));
                if (ty == 2 or ty == 3) return 0;
                unreachable;
            }

            pub inline fn popcount(val: c_uint) c_int {
                @setRuntimeSafety(false);
                return @as(c_int, @bitCast(@as(c_uint, @popCount(val))));
            }

            pub inline fn roundf(val: f32) f32 {
                return @round(val);
            }

            pub inline fn round(val: f64) f64 {
                return @round(val);
            }

            pub inline fn signbitf(val: f32) c_int {
                return @intFromBool(math.signbit(val));
            }

            pub inline fn signbit(val: f64) c_int {
                return @intFromBool(math.signbit(val));
            }

            pub inline fn sinf(val: f32) f32 {
                return @sin(val);
            }

            pub inline fn sin(val: f64) f64 {
                return @sin(val);
            }

            pub inline fn sqrtf(val: f32) f32 {
                return @sqrt(val);
            }

            pub inline fn sqrt(val: f64) f64 {
                return @sqrt(val);
            }

            pub inline fn strcmp(s1: [*c]const u8, s2: [*c]const u8) c_int {
                return switch (mem.orderZ(u8, s1, s2)) {
                    .lt => -1,
                    .eq => 0,
                    .gt => 1,
                };
            }

            pub inline fn strlen(s: [*c]const u8) usize {
                return mem.indexOfSentinel(u8, 0, @ptrCast(s));
            }

            pub fn sub_overflow(a: anytype, b: anytype, result: *@TypeOf(a, b)) bool {
                const res = @subWithOverflow(a, b);
                result.* = res[0];
                return res[1] == 1;
            }

            pub inline fn truncf(val: f32) f32 {
                return @trunc(val);
            }

            pub inline fn trunc(val: f64) f64 {
                return @trunc(val);
            }

            pub inline fn @"unreachable"() noreturn {
                unreachable;
            }
        };

        pub const helpers = struct {
            pub fn ArithmeticConversion(comptime A: type, comptime B: type) type {
                if (A == c_longdouble or B == c_longdouble) return c_longdouble;
                if (A == f80 or B == f80) return f80;
                if (A == f64 or B == f64) return f64;
                if (A == f32 or B == f32) return f32;

                const A_Promoted = PromotedIntType(A);
                const B_Promoted = PromotedIntType(B);
                comptime {
                    debug.assert(integerRank(A_Promoted) >= integerRank(c_int));
                    debug.assert(integerRank(B_Promoted) >= integerRank(c_int));
                }

                if (A_Promoted == B_Promoted) return A_Promoted;

                const a_signed = @typeInfo(A_Promoted).int.signedness == .signed;
                const b_signed = @typeInfo(B_Promoted).int.signedness == .signed;

                if (a_signed == b_signed) {
                    return if (integerRank(A_Promoted) > integerRank(B_Promoted)) A_Promoted else B_Promoted;
                }

                const SignedType = if (a_signed) A_Promoted else B_Promoted;
                const UnsignedType = if (!a_signed) A_Promoted else B_Promoted;

                if (integerRank(UnsignedType) >= integerRank(SignedType)) return UnsignedType;

                if (math.maxInt(SignedType) >= math.maxInt(UnsignedType)) return SignedType;

                return ToUnsigned(SignedType);
            }

            fn PromotedIntType(comptime T: type) type {
                return switch (T) {
                    bool, c_short => c_int,
                    c_ushort => if (@sizeOf(c_ushort) == @sizeOf(c_int)) c_uint else c_int,
                    c_int, c_uint, c_long, c_ulong, c_longlong, c_ulonglong => T,
                    else => switch (@typeInfo(T)) {
                        .comptime_int => @compileError("Cannot promote `" ++ @typeName(T) ++ "`; a fixed-size number type is required"),
                        .int => |int_info| if (int_info.bits < @bitSizeOf(c_int))
                            c_int
                        else if (int_info.bits == @bitSizeOf(c_int))
                            if (int_info.signedness == .unsigned) c_uint else c_int
                        else if (int_info.bits <= @bitSizeOf(c_long))
                            if (int_info.signedness == .unsigned) c_ulong else c_long
                        else if (int_info.bits <= @bitSizeOf(c_longlong))
                            if (int_info.signedness == .unsigned) c_ulonglong else c_longlong
                        else
                            @compileError("Cannot promote `" ++ @typeName(T) ++ "`; a C ABI type is required"),
                        else => @compileError("Attempted to promote invalid type `" ++ @typeName(T) ++ "`"),
                    },
                };
            }

            fn integerRank(comptime T: type) u8 {
                return switch (T) {
                    bool => 0,
                    u8, i8 => 1,
                    c_short, c_ushort => 2,
                    c_int, c_uint => 3,
                    c_long, c_ulong => 4,
                    c_longlong, c_ulonglong => 5,
                    else => @compileError("integer rank not supported for `" ++ @typeName(T) ++ "`"),
                };
            }

            fn ToUnsigned(comptime T: type) type {
                return switch (T) {
                    c_int => c_uint,
                    c_long => c_ulong,
                    c_longlong => c_ulonglong,
                    else => @compileError("Cannot convert `" ++ @typeName(T) ++ "` to unsigned"),
                };
            }

            pub fn FlexibleArrayType(comptime SelfType: type, comptime ElementType: type) type {
                switch (@typeInfo(SelfType)) {
                    .pointer => |ptr| {
                        return @Pointer(.c, .{
                            .@"const" = ptr.attrs.@"const",
                            .@"volatile" = ptr.attrs.@"volatile",
                            .@"allowzero" = true,
                            .@"addrspace" = .generic,
                            .@"align" = null,
                        }, ElementType, null);
                    },
                    else => |info| @compileError("Invalid self type \"" ++ @tagName(info) ++ "\" for flexible array getter: " ++ @typeName(SelfType)),
                }
            }

            pub inline fn promoteIntLiteral(
                comptime SuffixType: type,
                comptime number: comptime_int,
                comptime base: CIntLiteralBase,
            ) PromoteIntLiteralReturnType(SuffixType, number, base) {
                return number;
            }

            const CIntLiteralBase = enum { decimal, octal, hex };

            fn PromoteIntLiteralReturnType(comptime SuffixType: type, comptime number: comptime_int, comptime base: CIntLiteralBase) type {
                const signed_decimal = [_]type{ c_int, c_long, c_longlong, c_ulonglong };
                const signed_oct_hex = [_]type{ c_int, c_uint, c_long, c_ulong, c_longlong, c_ulonglong };
                const unsigned = [_]type{ c_uint, c_ulong, c_ulonglong };

                const list: []const type = if (@typeInfo(SuffixType).int.signedness == .unsigned)
                    &unsigned
                else if (base == .decimal)
                    &signed_decimal
                else
                    &signed_oct_hex;

                var pos = mem.findScalar(type, list, SuffixType).?;
                while (pos < list.len) : (pos += 1) {
                    if (number >= math.minInt(list[pos]) and number <= math.maxInt(list[pos])) {
                        return list[pos];
                    }
                }

                @compileError("Integer literal is too large");
            }

            pub fn shuffleVectorIndex(comptime this_index: c_int, comptime source_vector_len: usize) i32 {
                const positive_index = math.cast(usize, this_index) orelse return undefined;
                if (positive_index < source_vector_len) return @as(i32, @intCast(this_index));
                const b_index = positive_index - source_vector_len;
                return ~@as(i32, @intCast(b_index));
            }

            pub fn signedRemainder(numerator: anytype, denominator: anytype) @TypeOf(numerator, denominator) {
                debug.assert(@typeInfo(@TypeOf(numerator, denominator)).int.signedness == .signed);
                if (denominator > 0) return @rem(numerator, denominator);
                return numerator - @divTrunc(numerator, denominator) * denominator;
            }

            pub fn cast(comptime DestType: type, target: anytype) DestType {
                const SourceType = @TypeOf(target);
                switch (@typeInfo(DestType)) {
                    .@"fn" => return castToPtr(*const DestType, SourceType, target),
                    .pointer => return castToPtr(DestType, SourceType, target),
                    .optional => |dest_opt| {
                        if (@typeInfo(dest_opt.child) == .pointer) {
                            return castToPtr(DestType, SourceType, target);
                        } else if (@typeInfo(dest_opt.child) == .@"fn") {
                            return castToPtr(?*const dest_opt.child, SourceType, target);
                        }
                    },
                    .int => {
                        switch (@typeInfo(SourceType)) {
                            .pointer => {
                                return castInt(DestType, @intFromPtr(target));
                            },
                            .optional => |opt| {
                                if (@typeInfo(opt.child) == .pointer) {
                                    return castInt(DestType, @intFromPtr(target));
                                }
                            },
                            .int => {
                                return castInt(DestType, target);
                            },
                            .@"fn" => {
                                return castInt(DestType, @intFromPtr(&target));
                            },
                            .bool => {
                                return @intFromBool(target);
                            },
                            else => {},
                        }
                    },
                    .float => {
                        switch (@typeInfo(SourceType)) {
                            .int => return @as(DestType, @floatFromInt(target)),
                            .float => return @as(DestType, @floatCast(target)),
                            .bool => return @as(DestType, @floatFromInt(@intFromBool(target))),
                            else => {},
                        }
                    },
                    .@"union" => |info| {
                        inline for (info.field_names, info.field_types) |field_name, field_type| {
                            if (field_type == SourceType) return @unionInit(DestType, field_name, target);
                        }

                        @compileError("cast to union type '" ++ @typeName(DestType) ++ "' from type '" ++ @typeName(SourceType) ++ "' which is not present in union");
                    },
                    .bool => return cast(usize, target) != 0,
                    else => {},
                }

                return @as(DestType, target);
            }

            fn castInt(comptime DestType: type, target: anytype) DestType {
                const dest = @typeInfo(DestType).int;
                const source = @typeInfo(@TypeOf(target)).int;

                const Int = @Int(source.signedness, dest.bits);

                if (dest.bits < source.bits)
                    return @as(DestType, @bitCast(@as(Int, @truncate(target))))
                else
                    return @as(DestType, @bitCast(@as(Int, target)));
            }

            fn castPtr(comptime DestType: type, target: anytype) DestType {
                return @ptrCast(@alignCast(@constCast(@volatileCast(target))));
            }

            fn castToPtr(comptime DestType: type, comptime SourceType: type, target: anytype) DestType {
                switch (@typeInfo(SourceType)) {
                    .int => {
                        return @as(DestType, @ptrFromInt(castInt(usize, target)));
                    },
                    .comptime_int => {
                        if (target < 0)
                            return @as(DestType, @ptrFromInt(@as(usize, @bitCast(@as(isize, @intCast(target))))))
                        else
                            return @as(DestType, @ptrFromInt(@as(usize, @intCast(target))));
                    },
                    .pointer => {
                        return castPtr(DestType, target);
                    },
                    .@"fn" => {
                        return castPtr(DestType, &target);
                    },
                    .optional => |target_opt| {
                        if (@typeInfo(target_opt.child) == .pointer) {
                            return castPtr(DestType, target);
                        }
                    },
                    else => {},
                }

                return @as(DestType, target);
            }

            pub fn sizeof(target: anytype) usize {
                const T: type = if (@TypeOf(target) == type) target else @TypeOf(target);
                switch (@typeInfo(T)) {
                    .float, .int, .@"struct", .@"union", .array, .bool, .vector => return @sizeOf(T),
                    .@"fn" => {
                        return 1;
                    },
                    .null => return @sizeOf(*anyopaque),
                    .void => {
                        return 1;
                    },
                    .@"opaque" => {
                        if (T == anyopaque) {
                            return 1;
                        } else {
                            @compileError("Cannot use C sizeof on opaque type " ++ @typeName(T));
                        }
                    },
                    .optional => |opt| {
                        if (@typeInfo(opt.child) == .pointer) {
                            return sizeof(opt.child);
                        } else {
                            @compileError("Cannot use C sizeof on non-pointer optional " ++ @typeName(T));
                        }
                    },
                    .pointer => |ptr| {
                        if (ptr.size == .slice) {
                            @compileError("Cannot use C sizeof on slice type " ++ @typeName(T));
                        }

                        if (ptr.size == .one and ptr.attrs.@"const" and @typeInfo(ptr.child) == .array) {
                            const array_info = @typeInfo(ptr.child).array;
                            if ((array_info.child == u8 or array_info.child == u16) and array_info.sentinel() == 0) {
                                return (array_info.len + 1) * @sizeOf(array_info.child);
                            }
                        }

                        if (@sizeOf(T) == 0) {
                            return @sizeOf(*anyopaque);
                        }

                        return @sizeOf(T);
                    },
                    .comptime_float => return @sizeOf(f64),
                    .comptime_int => {

                        return @sizeOf(c_int);
                    },
                    else => @compileError("__helpers.sizeof does not support type " ++ @typeName(T)),
                }
            }

            pub fn div(a: anytype, b: anytype) ArithmeticConversion(@TypeOf(a), @TypeOf(b)) {
                const ResType = ArithmeticConversion(@TypeOf(a), @TypeOf(b));
                const a_casted = cast(ResType, a);
                const b_casted = cast(ResType, b);
                switch (@typeInfo(ResType)) {
                    .float => return a_casted / b_casted,
                    .int => return @divTrunc(a_casted, b_casted),
                    else => unreachable,
                }
            }

            pub fn rem(a: anytype, b: anytype) ArithmeticConversion(@TypeOf(a), @TypeOf(b)) {
                const ResType = ArithmeticConversion(@TypeOf(a), @TypeOf(b));
                const a_casted = cast(ResType, a);
                const b_casted = cast(ResType, b);
                switch (@typeInfo(ResType)) {
                    .int => {
                        if (@typeInfo(ResType).int.signedness == .signed) {
                            return signedRemainder(a_casted, b_casted);
                        } else {
                            return a_casted % b_casted;
                        }
                    },
                    else => unreachable,
                }
            }

            pub fn CAST_OR_CALL(a: anytype, b: anytype) switch (@typeInfo(@TypeOf(a))) {
                .type => a,
                .@"fn" => |fn_info| fn_info.return_type orelse void,
                else => |info| @compileError("Unexpected argument type: " ++ @tagName(info)),
            } {
                switch (@typeInfo(@TypeOf(a))) {
                    .type => return cast(a, b),
                    .@"fn" => return a(b),
                    else => unreachable,
                }
            }

            pub inline fn DISCARD(x: anytype) void {
                _ = x;
            }

            pub fn F_SUFFIX(comptime f: comptime_float) f32 {
                return @as(f32, f);
            }

            fn L_SUFFIX_ReturnType(comptime number: anytype) type {
                switch (@typeInfo(@TypeOf(number))) {
                    .int, .comptime_int => return @TypeOf(promoteIntLiteral(c_long, number, .decimal)),
                    .float, .comptime_float => return c_longdouble,
                    else => @compileError("Invalid value for L suffix"),
                }
            }

            pub inline fn L_SUFFIX(comptime number: anytype) L_SUFFIX_ReturnType(number) {
                switch (@typeInfo(@TypeOf(number))) {
                    .int, .comptime_int => return promoteIntLiteral(c_long, number, .decimal),
                    .float, .comptime_float => @compileError("TODO: c_longdouble initialization from comptime_float not supported"),
                    else => @compileError("Invalid value for L suffix"),
                }
            }

            pub inline fn LL_SUFFIX(comptime n: comptime_int) @TypeOf(promoteIntLiteral(c_longlong, n, .decimal)) {
                return promoteIntLiteral(c_longlong, n, .decimal);
            }

            pub inline fn U_SUFFIX(comptime n: comptime_int) @TypeOf(promoteIntLiteral(c_uint, n, .decimal)) {
                return promoteIntLiteral(c_uint, n, .decimal);
            }

            pub inline fn UL_SUFFIX(comptime n: comptime_int) @TypeOf(promoteIntLiteral(c_ulong, n, .decimal)) {
                return promoteIntLiteral(c_ulong, n, .decimal);
            }

            pub inline fn ULL_SUFFIX(comptime n: comptime_int) @TypeOf(promoteIntLiteral(c_ulonglong, n, .decimal)) {
                return promoteIntLiteral(c_ulonglong, n, .decimal);
            }

            pub fn WL_CONTAINER_OF(ptr: anytype, sample: anytype, comptime member: []const u8) @TypeOf(sample) {
                return @fieldParentPtr(member, ptr);
            }
        };
    };

    /// Writes `bytes` as the inside of a string literal: control characters,
    /// quotes, line ends of Unicode, and what is not UTF-8 are escaped.
    pub fn stringEscape(bytes: []const u8, w: *Io.Writer) Io.Writer.Error!void {
        var i: usize = 0;
        while (i < bytes.len) {
            const full: usize = unicode.utf8ByteSequenceLength(bytes[i]) catch 1;
            const sequence = bytes[i..][0..if (i + full <= bytes.len) full else 1];
            const cp: ?u21 = unicode.utf8Decode(sequence) catch null;
            const len = if (cp == null and !isTooLarge(sequence)) 1 else sequence.len;
            const is_escaped = if (cp) |x| switch (x) {
                0...0x1f, '"', '\\', 0x7f, 0x85, 0x2028, 0x2029, 0xfeff => true,
                0x80...0x84, 0x86...0xff => sequence.len == 1,
                else => false,
            } else true;
            if (!is_escaped) try w.writeAll(sequence) else for (bytes[i..][0..len]) |b| switch (b) {
                '\t' => try w.writeAll("\\t"),
                '\n' => try w.writeAll("\\n"),
                '\r' => try w.writeAll("\\r"),
                '\\', '"' => try w.writeAll(&.{ '\\', b }),
                else => {
                    try w.writeAll("\\x");
                    try w.printInt(b, 16, .lower, .{ .width = 2, .fill = '0' });
                },
            };
            i += len;
        }
    }

    fn isTooLarge(sequence: []const u8) bool {
        _ = unicode.utf8Decode(sequence) catch |err| return err == error.Utf8CodepointTooLarge;
        return false;
    }

    pub const Loc = struct {
        line: usize,
        column: usize,
        source_line: []const u8,
    };

    pub fn findLineColumn(source: []const u8, byte_offset: usize) Loc {
        const clamped = if (byte_offset <= source.len) byte_offset else source.len;
        var line: usize = 0;
        var line_start: usize = 0;
        var i: usize = 0;
        while (i < clamped) : (i += 1) {
            if (source[i] == '\n') {
                line += 1;
                line_start = i + 1;
            }
        }
        var line_end = line_start;
        while (line_end < source.len and source[line_end] != '\n') : (line_end += 1) {}
        return .{
            .line = line,
            .column = clamped - line_start,
            .source_line = source[line_start..line_end],
        };
    }
};
