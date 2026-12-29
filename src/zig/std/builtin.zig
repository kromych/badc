const _builtin = @import("builtin");

pub const builtin = struct {
    /// The panic handler: the root file's `panic`, a function of the
    /// deprecated form wrapped, or `debug.FullPanic(debug.defaultPanic)`.
    pub const panic: type = p: {
        const root = @import("root");
        if (@hasDecl(root, "panic")) {
            if (@TypeOf(root.panic) != type) {
                break :p debug.FullPanic(struct {
                    fn panic(msg: []const u8, ra: ?usize) noreturn {
                        root.panic(msg, @errorReturnTrace(), ra);
                    }
                }.panic);
            }
            break :p root.panic;
        }
        break :p debug.FullPanic(debug.defaultPanic);
    };

    pub const Type = union(enum) {
        type,
        void,
        bool,
        noreturn,
        int: Int,
        float: Float,
        pointer: Pointer,
        array: Array,
        @"struct": Struct,
        comptime_float,
        comptime_int,
        undefined,
        null,
        optional: Optional,
        error_union: ErrorUnion,
        error_set: ErrorSet,
        @"enum": Enum,
        @"union": Union,
        @"fn": Fn,
        @"opaque": Opaque,
        frame: Frame,
        @"anyframe": AnyFrame,
        vector: Vector,
        enum_literal,

        pub const Int = struct { signedness: Signedness, bits: u16 };
        pub const Float = struct { bits: u16 };
        pub const Pointer = struct {
            size: Size,
            attrs: Attributes,
            child: type,
            sentinel_ptr: ?*const anyopaque,

            pub inline fn sentinel(comptime ptr: Pointer) ?ptr.child {
                const sp: *const ptr.child = @ptrCast(@alignCast(ptr.sentinel_ptr orelse return null));
                return sp.*;
            }

            pub const Size = enum(u2) { one, many, slice, c };
            pub const Attributes = struct {
                @"const": bool = false,
                @"volatile": bool = false,
                @"allowzero": bool = false,
                @"addrspace": ?AddressSpace = null,
                @"align": ?usize = null,
            };
        };
        pub const Array = struct {
            len: comptime_int,
            child: type,
            sentinel_ptr: ?*const anyopaque,

            pub inline fn sentinel(comptime arr: Array) ?arr.child {
                const sp: *const arr.child = @ptrCast(@alignCast(arr.sentinel_ptr orelse return null));
                return sp.*;
            }
        };
        pub const ContainerLayout = enum(u2) { auto, @"extern", @"packed" };
        pub const Struct = struct {
            is_tuple: bool,
            layout: ContainerLayout,
            backing_integer: ?type,
            field_names: []const [:0]const u8,
            field_types: []const type,
            field_attrs: []const FieldAttributes,
            decl_names: []const [:0]const u8,

            pub const FieldAttributes = struct {
                @"comptime": bool = false,
                @"align": ?usize = null,
                default_value_ptr: ?*const anyopaque = null,

                pub inline fn defaultValue(comptime attrs: FieldAttributes, comptime FieldType: type) ?FieldType {
                    const dp: *const FieldType = @ptrCast(@alignCast(attrs.default_value_ptr orelse return null));
                    return dp.*;
                }
            };
        };
        pub const Optional = struct { child: type };
        pub const ErrorUnion = struct { error_set: type, payload: type };
        pub const ErrorSet = struct { error_names: ?[]const [:0]const u8 };
        pub const Enum = struct {
            tag_type: type,
            mode: Mode,
            field_names: []const [:0]const u8,
            field_values: []const comptime_int,
            decl_names: []const [:0]const u8,

            pub const Mode = enum { exhaustive, nonexhaustive };
        };
        pub const Union = struct {
            layout: ContainerLayout,
            tag_type: ?type,
            backing_integer: ?type,
            field_names: []const [:0]const u8,
            field_types: []const type,
            field_attrs: []const FieldAttributes,
            decl_names: []const [:0]const u8,

            pub const FieldAttributes = struct { @"align": ?usize = null };
        };
        pub const Fn = struct {
            attrs: Attributes,
            is_generic: bool,
            return_type: ?type,
            param_types: []const ?type,
            param_attrs: []const ParamAttributes,

            pub const ParamAttributes = struct { @"noalias": bool = false };
            pub const Attributes = struct {
                @"callconv": CallingConvention = .auto,
                varargs: bool = false,
            };
        };
        pub const Opaque = struct { decl_names: []const [:0]const u8 };
        pub const Frame = struct { function: *const anyopaque };
        pub const AnyFrame = struct { child: ?type };
        pub const Vector = struct { len: comptime_int, child: type };
    };
    pub const TypeId = @typeInfo(Type).@"union".tag_type.?;
    pub const AddressSpace = enum(u5) { generic, gs, fs, ss, _ };
    pub const Endian = _builtin.Endian;
    pub const OptimizeMode = Optimize;
    pub const Optimize = _builtin.Optimize;
    pub const GlobalLinkage = enum(u1) { strong, weak };
    pub const SymbolVisibility = enum(u2) { default, hidden, protected };
    pub const CodeModel = enum(u4) {
        default, extreme, kernel, large, medany, medium, medlow, medmid, normal, small, tiny,
    };
    pub const FloatMode = enum { strict, optimized };
    pub const OutputMode = enum(u2) { Exe, Lib, Obj };
    pub const LinkMode = enum(u1) { static, dynamic };
    pub const UnwindTables = enum { none, sync, async };
    pub const WasiExecModel = enum { command, reactor };
    pub const BranchHint = enum(u3) { none, likely, unlikely, cold, unpredictable };
    pub const PrefetchOptions = struct {
        rw: Rw = .read,
        locality: u2 = 3,
        cache: Cache = .data,
        pub const Rw = enum(u1) { read, write };
        pub const Cache = enum(u1) { instruction, data };
    };
    pub const ExportOptions = struct {
        name: []const u8,
        linkage: GlobalLinkage = .strong,
        section: ?[]const u8 = null,
        visibility: SymbolVisibility = .default,
    };
    pub const ExternOptions = struct {
        name: []const u8,
        library_name: ?[]const u8 = null,
        linkage: GlobalLinkage = .strong,
        visibility: SymbolVisibility = .default,
        is_thread_local: bool = false,
        is_dll_import: bool = false,
        relocation: Relocation = .any,
        decoration: ?Decoration = null,
        pub const Decoration = union(enum) {
            location: u32,
            flat: u32,
            descriptor: Descriptor,
            pub const Descriptor = struct { set: u32, binding: u32 };
        };
        pub const Relocation = enum(u1) { any, pcrel };
    };
    pub const assembly = struct {
        pub const Clobbers = @Struct(.@"packed", null, clobbers, &@splat(bool), &@splat(.{
            .default_value_ptr = &false,
        }));
        const clobbers: []const []const u8 = switch (_builtin.cpu.arch) {
            .x86_16, .x86, .x86_64 => &.{
                "memory", "cc", "dirflag", "eflags", "flags", "fpcr", "fpsr", "mxcsr", "rflags",
                "rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi", "r8", "r9", "r10", "r11",
                "r12", "r13", "r14", "r15", "eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi",
                "r8d", "r9d", "r10d", "r11d", "r12d", "r13d", "r14d", "r15d", "ax", "cx", "dx",
                "bx", "sp", "bp", "si", "di", "r8w", "r9w", "r10w", "r11w", "r12w", "r13w", "r14w",
                "r15w", "al", "cl", "dl", "bl", "spl", "bpl", "sil", "dil", "r8b", "r9b", "r10b",
                "r11b", "r12b", "r13b", "r14b", "r15b", "ah", "ch", "dh", "bh", "zmm0", "zmm1",
                "zmm2", "zmm3", "zmm4", "zmm5", "zmm6", "zmm7", "zmm8", "zmm9", "zmm10", "zmm11",
                "zmm12", "zmm13", "zmm14", "zmm15", "zmm16", "zmm17", "zmm18", "zmm19", "zmm20",
                "zmm21", "zmm22", "zmm23", "zmm24", "zmm25", "zmm26", "zmm27", "zmm28", "zmm29",
                "zmm30", "zmm31", "ymm0", "ymm1", "ymm2", "ymm3", "ymm4", "ymm5", "ymm6", "ymm7",
                "ymm8", "ymm9", "ymm10", "ymm11", "ymm12", "ymm13", "ymm14", "ymm15", "ymm16",
                "ymm17", "ymm18", "ymm19", "ymm20", "ymm21", "ymm22", "ymm23", "ymm24", "ymm25",
                "ymm26", "ymm27", "ymm28", "ymm29", "ymm30", "ymm31", "xmm0", "xmm1", "xmm2",
                "xmm3", "xmm4", "xmm5", "xmm6", "xmm7", "xmm8", "xmm9", "xmm10", "xmm11", "xmm12",
                "xmm13", "xmm14", "xmm15", "xmm16", "xmm17", "xmm18", "xmm19", "xmm20", "xmm21",
                "xmm22", "xmm23", "xmm24", "xmm25", "xmm26", "xmm27", "xmm28", "xmm29", "xmm30",
                "xmm31", "mm0", "mm1", "mm2", "mm3", "mm4", "mm5", "mm6", "mm7", "st0", "st1",
                "st2", "st3", "st4", "st5", "st6", "st7", "es", "cs", "ss", "ds", "fs", "gs",
            },
            .aarch64, .aarch64_be => &.{
                "memory", "nzcv", "x0", "x1", "x2", "x3", "x4", "x5", "x6", "x7", "x8", "x9",
                "x10", "x11", "x12", "x13", "x14", "x15", "x16", "x17", "x18", "x19", "x20", "x21",
                "x22", "x23", "x24", "x25", "x26", "x27", "x28", "x29", "x30", "w0", "w1", "w2",
                "w3", "w4", "w5", "w6", "w7", "w8", "w9", "w10", "w11", "w12", "w13", "w14", "w15",
                "w16", "w17", "w18", "w19", "w20", "w21", "w22", "w23", "w24", "w25", "w26", "w27",
                "w28", "w29", "lr", "sp", "wsp", "fpcr", "fpmr", "fpsr", "ffr", "p0", "p1", "p2",
                "p3", "p4", "p5", "p6", "p7", "p8", "p9", "p10", "p11", "p12", "p13", "p14", "p15",
                "z0", "z1", "z2", "z3", "z4", "z5", "z6", "z7", "z8", "z9", "z10", "z11", "z12",
                "z13", "z14", "z15", "z16", "z17", "z18", "z19", "z20", "z21", "z22", "z23", "z24",
                "z25", "z26", "z27", "z28", "z29", "z30", "z31", "v0", "v1", "v2", "v3", "v4",
                "v5", "v6", "v7", "v8", "v9", "v10", "v11", "v12", "v13", "v14", "v15", "v16",
                "v17", "v18", "v19", "v20", "v21", "v22", "v23", "v24", "v25", "v26", "v27", "v28",
                "v29", "v30", "v31", "d0", "d1", "d2", "d3", "d4", "d5", "d6", "d7", "d8", "d9",
                "d10", "d11", "d12", "d13", "d14", "d15", "d16", "d17", "d18", "d19", "d20", "d21",
                "d22", "d23", "d24", "d25", "d26", "d27", "d28", "d29", "d30", "d31", "s0", "s1",
                "s2", "s3", "s4", "s5", "s6", "s7", "s8", "s9", "s10", "s11", "s12", "s13", "s14",
                "s15", "s16", "s17", "s18", "s19", "s20", "s21", "s22", "s23", "s24", "s25", "s26",
                "s27", "s28", "s29", "s30", "s31", "h0", "h1", "h2", "h3", "h4", "h5", "h6", "h7",
                "h8", "h9", "h10", "h11", "h12", "h13", "h14", "h15", "h16", "h17", "h18", "h19",
                "h20", "h21", "h22", "h23", "h24", "h25", "h26", "h27", "h28", "h29", "h30", "h31",
                "b0", "b1", "b2", "b3", "b4", "b5", "b6", "b7", "b8", "b9", "b10", "b11", "b12",
                "b13", "b14", "b15", "b16", "b17", "b18", "b19", "b20", "b21", "b22", "b23", "b24",
                "b25", "b26", "b27", "b28", "b29", "b30", "b31", "za0q", "za1q", "za2q", "za3q",
                "za4q", "za5q", "za6q", "za7q", "za8q", "za9q", "za10q", "za11q", "za12q", "za13q",
                "za14q", "za15q", "za0d", "za1d", "za2d", "za3d", "za4d", "za5d", "za6d", "za7d",
                "za0s", "za1s", "za2s", "za3s", "za0h", "za1h", "za0b", "zt0",
            },
            else => &.{"memory"},
        };
    };
    pub const VaListAarch64 = extern struct {
        __stack: *anyopaque,
        __gr_top: *anyopaque,
        __vr_top: *anyopaque,
        __gr_offs: c_int,
        __vr_offs: c_int,
    };
    pub const VaListAlpha = extern struct { __base: *anyopaque, __offset: c_int };
    pub const VaListArm = extern struct { __ap: *anyopaque };
    pub const VaListHexagon = extern struct {
        __current_saved_reg_area_pointer: *anyopaque,
        __saved_reg_area_end_pointer: *anyopaque,
        __overflow_area_pointer: *anyopaque,
    };
    pub const VaListPowerPc = extern struct {
        gpr: u8,
        fpr: u8,
        reserved: c_ushort,
        overflow_arg_area: *anyopaque,
        reg_save_area: *anyopaque,
    };
    pub const VaListS390x = extern struct {
        __gpr: c_long,
        __fpr: c_long,
        __overflow_arg_area: *anyopaque,
        __reg_save_area: *anyopaque,
    };
    pub const VaListSh = extern struct {
        __va_next_o: *anyopaque,
        __va_next_o_limit: *anyopaque,
        __va_next_fp: *anyopaque,
        __va_next_fp_limit: *anyopaque,
        __va_next_stack: *anyopaque,
    };
    pub const VaListX86_64 = extern struct {
        gp_offset: c_uint,
        fp_offset: c_uint,
        overflow_arg_area: *anyopaque,
        reg_save_area: *anyopaque,
    };
    pub const VaListXtensa = extern struct { __va_stk: *c_int, __va_reg: *c_int, __va_ndx: c_int };
    pub const VaList = switch (_builtin.cpu.arch) {
        .amdgcn, .msp430, .nvptx, .nvptx64, .powerpc64, .powerpc64le, .x86 => *u8,
        .arc, .arceb, .avr, .bpfel, .bpfeb, .csky, .hppa, .hppa64, .kvx, .lanai, .loongarch32,
        .loongarch64, .m68k, .microblaze, .microblazeel, .mips, .mipsel, .mips64, .mips64el,
        .riscv32, .riscv32be, .riscv64, .riscv64be, .sparc, .sparc64, .spirv32, .spirv64, .ve,
        .wasm32, .wasm64, .xcore => *anyopaque,
        .aarch64, .aarch64_be => switch (_builtin.os.tag) {
            .driverkit, .ios, .maccatalyst, .macos, .tvos, .visionos, .watchos, .windows => *u8,
            else => VaListAarch64,
        },
        .alpha => VaListAlpha,
        .arm, .armeb, .thumb, .thumbeb => VaListArm,
        .hexagon => if (_builtin.abi == .musl) VaListHexagon else *u8,
        .powerpc, .powerpcle => VaListPowerPc,
        .s390x => VaListS390x,
        .sh, .sheb => VaListSh,
        .x86_64 => switch (_builtin.os.tag) {
            .uefi, .windows => *u8,
            else => VaListX86_64,
        },
        .xtensa, .xtensaeb => VaListXtensa,
        else => @compileError("VaList not supported for this target yet"),
    };
    pub const CompilerBackend = _builtin.CompilerBackend;
    pub const Signedness = enum(u1) { signed, unsigned };
    pub const AtomicOrder = enum { unordered, monotonic, acquire, release, acq_rel, seq_cst };
    pub const AtomicRmwOp = enum { Xchg, Add, Sub, And, Nand, Or, Xor, Max, Min };
    pub const ReduceOp = enum { And, Or, Xor, Min, Max, Add, Mul };
    pub const CallModifier = enum {
        auto,
        never_tail,
        never_inline,
        no_suspend,
        always_tail,
        always_inline,
        compile_time,
    };
    pub const CallingConvention = union(enum(u8)) {
        auto,
        @"async",
        naked,
        @"inline",
        x86_64_sysv: CommonOptions,
        x86_64_win: CommonOptions,
        aarch64_aapcs: CommonOptions,
        aarch64_aapcs_darwin: CommonOptions,
        aarch64_aapcs_win: CommonOptions,
        wasm_mvp: CommonOptions,

        pub const c: CallingConvention = switch (_builtin.cpu.arch) {
            .x86_64 => switch (_builtin.os.tag) {
                .windows, .uefi => .{ .x86_64_win = .{} },
                else => .{ .x86_64_sysv = .{} },
            },
            .wasm32, .wasm64 => .{ .wasm_mvp = .{} },
            else => switch (_builtin.os.tag) {
                .windows => .{ .aarch64_aapcs_win = .{} },
                .macos => .{ .aarch64_aapcs_darwin = .{} },
                else => .{ .aarch64_aapcs = .{} },
            },
        };
        pub const winapi: CallingConvention = switch (_builtin.cpu.arch) {
            .x86_64 => .{ .x86_64_win = .{} },
            else => .{ .aarch64_aapcs_win = .{} },
        };
        pub const CommonOptions = struct { incoming_stack_alignment: ?u64 = null };
        pub const Tag = @typeInfo(CallingConvention).@"union".tag_type.?;

        pub fn eql(a: CallingConvention, b: CallingConvention) bool {
            return meta.eql(a, b);
        }
        pub fn withStackAlign(cc: CallingConvention, incoming_stack_alignment: u64) CallingConvention {
            const tag: CallingConvention.Tag = cc;
            var result = cc;
            @field(result, @tagName(tag)).incoming_stack_alignment = incoming_stack_alignment;
            return result;
        }
    };
    pub const StackTrace = struct {
        index: usize,
        instruction_addresses: []usize,
    };
    pub const TestFn = struct {
        name: []const u8,
        func: *const fn () anyerror!void,
    };
    pub const SourceLocation = struct {
        module: [:0]const u8 = "root",
        file: [:0]const u8 = "",
        fn_name: [:0]const u8 = "",
        line: u32 = 0,
        column: u32 = 0,
    };
};
pub const lang = builtin;

pub const Target = struct {
    pub const Os = struct {
        pub const Tag = _builtin.OsTag;
    };
    pub const Cpu = struct {
        pub const Arch = _builtin.CpuArch;
        pub const Feature = struct {
            pub const Set = _builtin.CpuFeatureSet;
        };
    };
    pub const x86 = FeatureSetFns(_builtin.X86Feature);
    pub const aarch64 = FeatureSetFns(_builtin.Aarch64Feature);

    /// `std.Target.<arch>`'s `Feature` and its set functions.
    fn FeatureSetFns(comptime F: type) type {
        return struct {
            pub const Feature = F;

            pub fn featureSet(features: []const F) Cpu.Feature.Set {
                var x: Cpu.Feature.Set = .empty;
                for (features) |feature| x.addFeature(@intFromEnum(feature));
                return x;
            }
            pub fn featureSetHas(set: Cpu.Feature.Set, feature: F) bool {
                return set.isEnabled(@intFromEnum(feature));
            }
            pub fn featureSetHasAny(set: Cpu.Feature.Set, features: anytype) bool {
                inline for (features) |feature| {
                    if (set.isEnabled(@intFromEnum(@as(F, feature)))) return true;
                }
                return false;
            }
            pub fn featureSetHasAll(set: Cpu.Feature.Set, features: anytype) bool {
                inline for (features) |feature| {
                    if (!set.isEnabled(@intFromEnum(@as(F, feature)))) return false;
                }
                return true;
            }
        };
    }
};
