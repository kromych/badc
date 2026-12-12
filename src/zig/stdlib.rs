//! Bundled Zig `@import("builtin")` generator and pure-Zig `std` library.

use alloc::format;
use alloc::string::String;

use crate::c5::codegen::Target;

/// Generate the `@import("builtin")` module source for the options' target
/// and CPU.
pub fn builtin_source(opts: &super::CompileOptions) -> String {
    let (target, test_mode, mode) = (opts.target, opts.test_mode, opts.build_mode);
    let os_tag = match target {
        Target::MacOSAarch64 => "macos",
        Target::LinuxX64 | Target::LinuxAarch64 => "linux",
        Target::WindowsX64 | Target::WindowsAarch64 => "windows",
    };
    let arch_tag = match target {
        Target::MacOSAarch64 | Target::LinuxAarch64 | Target::WindowsAarch64 => "aarch64",
        Target::LinuxX64 | Target::WindowsX64 => "x86_64",
    };
    let abi_tag = match target {
        Target::MacOSAarch64 => "none",
        Target::LinuxX64 | Target::LinuxAarch64 => "gnu",
        Target::WindowsX64 | Target::WindowsAarch64 => "msvc",
    };
    let mode_name = mode.as_enum_name();
    let words = super::cpu::bundled_cpu_words(target, &opts.cpu);
    let (n_words, index_bits) = (
        words.len(),
        (words.len() * 64).next_power_of_two().trailing_zeros(),
    );
    let words = words
        .iter()
        .map(|w| format!("0x{w:x}"))
        .collect::<alloc::vec::Vec<_>>()
        .join(", ");
    let feature_enums = super::cpu::bundled_feature_enums();
    let is_test = if test_mode { "true" } else { "false" };
    let test_fns = if test_mode {
        "pub var test_functions: []const @import(\"std\").builtin.TestFn = &.{};\n"
    } else {
        ""
    };

    format!(
        r#"
pub const Endian = enum {{ big, little }};
pub const OptimizeMode = enum {{ Debug, ReleaseSafe, ReleaseFast, ReleaseSmall }};
pub const OsTag = enum {{
    freestanding, other, contiki, fuchsia, hermit, managarm, haiku, hurd, illumos, linux, plan9, rtems,
    serenity, dragonfly, freebsd, netbsd, openbsd, driverkit, ios, maccatalyst, macos, tvos, visionos, watchos,
    windows, uefi, @"3ds", wiiu, @"switch", gba, psx, ps3, ps4, ps5, psp, vita,
    emscripten, wasi, amdhsa, amdpal, cuda, mesa3d, nvcl, opencl, opengl, vulkan, tios, ashetos,
    pub inline fn isDarwin(tag: OsTag) bool {{
        return switch (tag) {{ .driverkit, .ios, .maccatalyst, .macos, .tvos, .visionos, .watchos => true, else => false }};
    }}
    pub inline fn isBSD(tag: OsTag) bool {{
        return tag.isDarwin() or switch (tag) {{ .freebsd, .openbsd, .netbsd, .dragonfly => true, else => false }};
    }}
}};
pub const CpuArch = enum {{
    aarch64, aarch64_be, alpha, amdgcn, arc, arceb, arm, armeb, avr, bpfeb,
    bpfel, csky, ez80, hexagon, hppa, hppa64, kalimba, kvx, lanai, loongarch32,
    loongarch64, m68k, m88k, microblaze, microblazeel, mips, mipsel, mips64, mips64el, msp430,
    nvptx, nvptx64, or1k, powerpc, powerpcle, powerpc64, powerpc64le, propeller, riscv32, riscv32be,
    riscv64, riscv64be, s390x, sh, sheb, sparc, sparc64, spork8, spirv32, spirv64,
    thumb, thumbeb, ve, wasm32, wasm64, x86_16, x86, x86_64, xcore, xtensa,
    xtensaeb,
    pub inline fn isX86(arch: CpuArch) bool {{ return switch (arch) {{ .x86_16, .x86, .x86_64 => true, else => false }}; }}
    pub inline fn isThumb(arch: CpuArch) bool {{ return switch (arch) {{ .thumb, .thumbeb => true, else => false }}; }}
    pub inline fn isAarch64(arch: CpuArch) bool {{ return switch (arch) {{ .aarch64, .aarch64_be => true, else => false }}; }}
    pub inline fn isArc(arch: CpuArch) bool {{ return switch (arch) {{ .arc, .arceb => true, else => false }}; }}
    pub inline fn isHppa(arch: CpuArch) bool {{ return switch (arch) {{ .hppa, .hppa64 => true, else => false }}; }}
    pub inline fn isWasm(arch: CpuArch) bool {{ return switch (arch) {{ .wasm32, .wasm64 => true, else => false }}; }}
    pub inline fn isLoongarch(arch: CpuArch) bool {{ return switch (arch) {{ .loongarch32, .loongarch64 => true, else => false }}; }}
    pub inline fn isRiscv32(arch: CpuArch) bool {{ return switch (arch) {{ .riscv32, .riscv32be => true, else => false }}; }}
    pub inline fn isRiscv64(arch: CpuArch) bool {{ return switch (arch) {{ .riscv64, .riscv64be => true, else => false }}; }}
    pub inline fn isMicroblaze(arch: CpuArch) bool {{ return switch (arch) {{ .microblaze, .microblazeel => true, else => false }}; }}
    pub inline fn isMips32(arch: CpuArch) bool {{ return switch (arch) {{ .mips, .mipsel => true, else => false }}; }}
    pub inline fn isMips64(arch: CpuArch) bool {{ return switch (arch) {{ .mips64, .mips64el => true, else => false }}; }}
    pub inline fn isPowerpc32(arch: CpuArch) bool {{ return switch (arch) {{ .powerpc, .powerpcle => true, else => false }}; }}
    pub inline fn isPowerpc64(arch: CpuArch) bool {{ return switch (arch) {{ .powerpc64, .powerpc64le => true, else => false }}; }}
    pub inline fn isSparc(arch: CpuArch) bool {{ return switch (arch) {{ .sparc, .sparc64 => true, else => false }}; }}
    pub inline fn isSpirv(arch: CpuArch) bool {{ return switch (arch) {{ .spirv32, .spirv64 => true, else => false }}; }}
    pub inline fn isSh(arch: CpuArch) bool {{ return switch (arch) {{ .sh, .sheb => true, else => false }}; }}
    pub inline fn isBpf(arch: CpuArch) bool {{ return switch (arch) {{ .bpfel, .bpfeb => true, else => false }}; }}
    pub inline fn isNvptx(arch: CpuArch) bool {{ return switch (arch) {{ .nvptx, .nvptx64 => true, else => false }}; }}
    pub inline fn isXtensa(arch: CpuArch) bool {{ return switch (arch) {{ .xtensa, .xtensaeb => true, else => false }}; }}
    pub inline fn isArm(arch: CpuArch) bool {{ return arch == .arm or arch == .armeb or arch.isThumb(); }}
    pub inline fn isRiscv(arch: CpuArch) bool {{ return arch.isRiscv32() or arch.isRiscv64(); }}
    pub inline fn isMips(arch: CpuArch) bool {{ return arch.isMips32() or arch.isMips64(); }}
    pub inline fn isPowerpc(arch: CpuArch) bool {{ return arch.isPowerpc32() or arch.isPowerpc64(); }}
    pub const isAARCH64 = isAarch64;
    pub const isLoongArch = isLoongarch;
    pub const isRISCV = isRiscv;
    pub const isMIPS = isMips;
    pub const isMIPS32 = isMips32;
    pub const isMIPS64 = isMips64;
    pub const isPowerPC = isPowerpc;
    pub const isPowerPC32 = isPowerpc32;
    pub const isPowerPC64 = isPowerpc64;
    pub const isSPARC = isSparc;
    pub const isSpirV = isSpirv;
    pub fn endian(arch: CpuArch) Endian {{
        return switch (arch) {{
            .aarch64_be, .arceb, .armeb, .bpfeb, .hppa, .hppa64, .lanai, .m68k, .m88k, .microblaze, .mips, .mips64,
            .or1k, .powerpc, .powerpc64, .riscv32be, .riscv64be, .s390x, .sheb, .thumbeb, .sparc, .sparc64, .xtensaeb,
            .spork8 => .big,
            else => .little,
        }};
    }}
}};
pub const Abi = enum {{ none, gnu, musl, msvc, other }};
pub const CompilerBackend = enum(u64) {{
    other = 0,
    stage1 = 1,
    stage2_llvm = 2,
    stage2_c = 3,
    stage2_wasm = 4,
    stage2_arm = 5,
    stage2_x86_64 = 6,
    stage2_aarch64 = 7,
    stage2_x86 = 8,
    stage2_riscv64 = 9,
    stage2_sparc64 = 10,
    stage2_spirv = 11,
    stage2_powerpc = 12,
    stage2_loongarch = 13,
    zsf_spork8 = 14,
    _,
}};

pub const Os = struct {{
    tag: OsTag,
}};

pub const Cpu = struct {{
    arch: CpuArch,
    features: CpuFeatureSet,
}};

/// `std.Target.Cpu.Feature.Set`.
pub const CpuFeatureSet = struct {{
    ints: [{n_words}]usize,

    pub const Index = u{index_bits};
    pub const empty: CpuFeatureSet = .{{ .ints = @splat(0) }};

    pub fn isEmpty(set: CpuFeatureSet) bool {{
        for (set.ints) |x| if (x != 0) return false;
        return true;
    }}
    pub fn isEnabled(set: CpuFeatureSet, arch_feature_index: Index) bool {{
        return set.ints[arch_feature_index / 64] & (@as(usize, 1) << @intCast(arch_feature_index % 64)) != 0;
    }}
    pub fn addFeature(set: *CpuFeatureSet, arch_feature_index: Index) void {{
        set.ints[arch_feature_index / 64] |= @as(usize, 1) << @intCast(arch_feature_index % 64);
    }}
    pub fn removeFeature(set: *CpuFeatureSet, arch_feature_index: Index) void {{
        set.ints[arch_feature_index / 64] &= ~(@as(usize, 1) << @intCast(arch_feature_index % 64));
    }}
}};

{feature_enums}
pub const Target = struct {{
    os: Os,
    cpu: Cpu,
    abi: Abi,
}};

pub const SemanticVersion = struct {{
    major: usize,
    minor: usize,
    patch: usize,
}};

pub const os: Os = .{{ .tag = .{os_tag} }};
pub const cpu: Cpu = .{{ .arch = .{arch_tag}, .features = .{{ .ints = .{{ {words} }} }} }};
pub const abi: Abi = .{abi_tag};
pub const target: Target = .{{ .os = os, .cpu = cpu, .abi = abi }};
pub const mode: OptimizeMode = .{mode_name};
pub const is_test: bool = {is_test};
{test_fns}pub const single_threaded: bool = true;
pub const link_libc: bool = true;
pub const zig_version: SemanticVersion = .{{ .major = 0, .minor = 17, .patch = 0 }};
pub const zig_backend: CompilerBackend = .other;
"#
    )
}

/// The `builtin` module in the form Zig's compiler generates, over Zig's
/// own `std`: the target's baseline CPU, default OS version range, and
/// standard dynamic linker come from `std.Target`.
pub fn upstream_builtin_source(opts: &super::CompileOptions) -> String {
    let (target, test_mode) = (opts.target, opts.test_mode);
    let (output_mode, link_mode) = opts.output_mode.tags();
    let (arch, os, abi, ofmt) = match target {
        Target::MacOSAarch64 => ("aarch64", "macos", "none", "macho"),
        Target::LinuxX64 => ("x86_64", "linux", "gnu", "elf"),
        Target::LinuxAarch64 => ("aarch64", "linux", "gnu", "elf"),
        Target::WindowsX64 => ("x86_64", "windows", "msvc", "coff"),
        Target::WindowsAarch64 => ("aarch64", "windows", "msvc", "coff"),
    };
    let mode_name = opts.build_mode.as_enum_name();
    let cpu_decl = super::cpu::upstream_cpu_decl(arch, &opts.cpu);
    let test_fns = if test_mode {
        "pub var test_functions: []const std.lang.TestFn = &.{};\n"
    } else {
        ""
    };
    format!(
        r#"const std = @import("std");
pub const zig_version = std.SemanticVersion.parse(zig_version_string) catch unreachable;
pub const zig_version_string = "0.17.1";
pub const zig_backend = std.lang.CompilerBackend.other;
pub const output_mode: std.lang.OutputMode = .{output_mode};
pub const link_mode: std.lang.LinkMode = .{link_mode};
pub const unwind_tables: std.lang.UnwindTables = .async;
pub const is_test = {test_mode};
pub const single_threaded = false;
pub const abi: std.Target.Abi = .{abi};
{cpu_decl}pub const os: std.Target.Os = std.Target.Os.Tag.defaultVersionRange(.{os}, .{arch}, .{abi});
pub const target: std.Target = .{{
    .cpu = cpu,
    .os = os,
    .abi = abi,
    .ofmt = object_format,
    .dynamic_linker = .standard(cpu, os.tag, abi),
}};
pub const object_format: std.Target.ObjectFormat = .{ofmt};
pub const mode = optimize;
pub const optimize: std.lang.Optimize = .{mode_name};
pub const link_libc = true;
pub const link_libcpp = false;
pub const have_error_return_tracing = false;
pub const valgrind_support = false;
pub const sanitize_thread = false;
pub const fuzz = false;
pub const position_independent_code = true;
pub const position_independent_executable = true;
pub const strip_debug_info = false;
pub const code_model: std.lang.CodeModel = .default;
pub const omit_frame_pointer = false;
{test_fns}"#
    )
}

/// Bundled pure-Zig `std` library loaded on demand for `@import("std")`.
pub const BUNDLED_STD_SOURCE: &str = r#"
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
    pub const OptimizeMode = _builtin.OptimizeMode;
    pub const CompilerBackend = _builtin.CompilerBackend;
    pub const Signedness = enum(u1) { signed, unsigned };
    pub const AtomicOrder = enum { unordered, monotonic, acquire, release, acq_rel, seq_cst };
    pub const AtomicRmwOp = enum { Xchg, Add, Sub, And, Nand, Or, Xor, Max, Min };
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

        pub const c: CallingConvention = switch (_builtin.cpu.arch) {
            .x86_64 => if (_builtin.os.tag == .windows) .{ .x86_64_win = .{} } else .{ .x86_64_sysv = .{} },
            else => switch (_builtin.os.tag) {
                .windows => .{ .aarch64_aapcs_win = .{} },
                .macos => .{ .aarch64_aapcs_darwin = .{} },
                else => .{ .aarch64_aapcs = .{} },
            },
        };
        pub const CommonOptions = struct { incoming_stack_alignment: ?u64 = null };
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

/// Writes `bytes` to the file descriptor `fd` as they are. The C runtime of
/// Windows writes descriptors 0 to 2 in text mode, turning each `\n` into
/// `\r\n`; Zig writes through the file's handle with `WriteFile`, as this does.
fn writeFd(fd: c_int, bytes: []const u8) void {
    if (_builtin.os.tag == .windows) {
        var written: u32 = 0;
        const h = c._get_osfhandle(fd);
        _ = os.windows.kernel32.WriteFile(h, bytes.ptr, @intCast(bytes.len), &written, null);
    } else {
        _ = c.write(fd, @ptrCast(bytes.ptr), bytes.len);
    }
}

pub const c = struct {
    pub extern "c" fn malloc(size: usize) ?*anyopaque;
    pub extern "c" fn calloc(nmemb: usize, size: usize) ?*anyopaque;
    pub extern "c" fn realloc(ptr: ?*anyopaque, size: usize) ?*anyopaque;
    pub extern "c" fn free(ptr: ?*anyopaque) void;
    pub extern "c" fn memcpy(dst: *anyopaque, src: *const anyopaque, n: usize) *anyopaque;
    pub extern "c" fn memmove(dst: *anyopaque, src: *const anyopaque, n: usize) *anyopaque;
    pub extern "c" fn memset(dst: *anyopaque, c_val: c_int, n: usize) *anyopaque;
    pub extern "c" fn memcmp(a: *const anyopaque, b: *const anyopaque, n: usize) c_int;
    pub extern "c" fn strlen(s: [*:0]const u8) usize;
    pub extern "c" fn exit(status: c_int) noreturn;
    pub extern "c" fn abort() noreturn;
    pub extern "c" fn putchar(ch: c_int) c_int;
    pub extern "c" fn puts(s: [*:0]const u8) c_int;
    pub extern "c" fn printf(fmt: [*:0]const u8, ...) c_int;
    pub extern "c" fn snprintf(buf: [*]u8, size: usize, fmt: [*:0]const u8, ...) c_int;
    pub extern "c" fn time(t: ?*i64) i64;
    pub extern "c" fn write(fd: c_int, buf: *const anyopaque, count: usize) isize;
    pub extern "c" fn _get_osfhandle(fd: c_int) isize;
    pub extern "c" fn read(fd: c_int, buf: *anyopaque, count: usize) isize;
    pub extern "c" fn fopen(path: [*:0]const u8, mode: [*:0]const u8) ?*anyopaque;
    pub extern "c" fn fclose(stream: *anyopaque) c_int;
    pub extern "c" fn fread(ptr: *anyopaque, size: usize, nmemb: usize, stream: *anyopaque) usize;
    pub extern "c" fn fwrite(ptr: *const anyopaque, size: usize, nmemb: usize, stream: *anyopaque) usize;
    pub extern "c" fn fseek(stream: *anyopaque, offset: c_long, whence: c_int) c_int;
    pub extern "c" fn ftell(stream: *anyopaque) c_long;
    pub extern "c" fn sin(x: f64) f64;
    pub extern "c" fn cos(x: f64) f64;
    pub extern "c" fn tan(x: f64) f64;
    pub extern "c" fn asin(x: f64) f64;
    pub extern "c" fn acos(x: f64) f64;
    pub extern "c" fn atan(x: f64) f64;
    pub extern "c" fn atan2(y: f64, x: f64) f64;
    pub extern "c" fn sinh(x: f64) f64;
    pub extern "c" fn cosh(x: f64) f64;
    pub extern "c" fn tanh(x: f64) f64;
    pub extern "c" fn exp(x: f64) f64;
    pub extern "c" fn exp2(x: f64) f64;
    pub extern "c" fn log(x: f64) f64;
    pub extern "c" fn log2(x: f64) f64;
    pub extern "c" fn log10(x: f64) f64;
    pub extern "c" fn pow(x: f64, y: f64) f64;
    pub extern "c" fn sqrt(x: f64) f64;
    pub extern "c" fn cbrt(x: f64) f64;
    pub extern "c" fn fabs(x: f64) f64;
    pub extern "c" fn floor(x: f64) f64;
    pub extern "c" fn ceil(x: f64) f64;
    pub extern "c" fn round(x: f64) f64;
    pub extern "c" fn trunc(x: f64) f64;
    pub extern "c" fn fmod(x: f64, y: f64) f64;
    pub extern "c" fn hypot(x: f64, y: f64) f64;
    pub extern "c" fn copysign(x: f64, y: f64) f64;
    pub extern "c" fn sinf(x: f32) f32;
    pub extern "c" fn cosf(x: f32) f32;
    pub extern "c" fn tanf(x: f32) f32;
    pub extern "c" fn asinf(x: f32) f32;
    pub extern "c" fn acosf(x: f32) f32;
    pub extern "c" fn atanf(x: f32) f32;
    pub extern "c" fn atan2f(y: f32, x: f32) f32;
    pub extern "c" fn expf(x: f32) f32;
    pub extern "c" fn exp2f(x: f32) f32;
    pub extern "c" fn logf(x: f32) f32;
    pub extern "c" fn log2f(x: f32) f32;
    pub extern "c" fn log10f(x: f32) f32;
    pub extern "c" fn powf(x: f32, y: f32) f32;
    pub extern "c" fn sqrtf(x: f32) f32;
    pub extern "c" fn fabsf(x: f32) f32;
    pub extern "c" fn floorf(x: f32) f32;
    pub extern "c" fn ceilf(x: f32) f32;
    pub extern "c" fn roundf(x: f32) f32;
    pub extern "c" fn truncf(x: f32) f32;
    pub extern "c" fn fmodf(x: f32, y: f32) f32;
    pub extern "c" fn copysignf(x: f32, y: f32) f32;
    pub extern "c" fn strtod(nptr: [*:0]const u8, endptr: ?*[*]const u8) f64;
};

pub const debug = struct {
    pub fn assert(ok: bool) void {
        if (!ok) @panic("assertion failure");
    }

    pub fn panic(comptime format_str: []const u8, args: anytype) noreturn {
        panicExtra(@returnAddress(), format_str, args);
    }

    pub fn panicExtra(ret_addr: ?usize, comptime format_str: []const u8, args: anytype) noreturn {
        const size = 0x1000;
        const trunc_msg = "(msg truncated)";
        var buf: [size + trunc_msg.len]u8 = undefined;
        const msg = fmt.bufPrint(buf[0..size], format_str, args) catch blk: {
            @memcpy(buf[size..], trunc_msg);
            break :blk &buf;
        };
        builtin.panic.call(msg, ret_addr);
    }

    pub fn defaultPanic(msg: []const u8, first_trace_addr: ?usize) noreturn {
        _ = first_trace_addr;
        writeFd(2, "panic: ");
        writeFd(2, msg);
        writeFd(2, "\n");
        c.abort();
    }

    pub fn FullPanic(comptime panicFn: fn ([]const u8, ?usize) noreturn) type {
        return struct {
            pub const call = panicFn;
            pub fn sentinelMismatch(expected: anytype, found: @TypeOf(expected)) noreturn {
                panicExtra(@returnAddress(), "sentinel mismatch: expected {any}, found {any}", .{ expected, found });
            }
            pub fn unwrapError(err: anyerror) noreturn {
                panicExtra(@returnAddress(), "attempt to unwrap error: {s}", .{@errorName(err)});
            }
            pub fn outOfBounds(index: usize, len: usize) noreturn {
                panicExtra(@returnAddress(), "index out of bounds: index {d}, len {d}", .{ index, len });
            }
            pub fn startGreaterThanEnd(start: usize, end: usize) noreturn {
                panicExtra(@returnAddress(), "start index {d} is larger than end index {d}", .{ start, end });
            }
            pub fn inactiveUnionField(active: anytype, accessed: @TypeOf(active)) noreturn {
                panicExtra(@returnAddress(), "access of union field '{s}' while field '{s}' is active", .{ @tagName(accessed), @tagName(active) });
            }
            pub fn sliceCastLenRemainder(src_len: usize) noreturn {
                panicExtra(@returnAddress(), "slice length '{d}' does not divide exactly into destination elements", .{src_len});
            }
            pub fn reachedUnreachable() noreturn {
                call("reached unreachable code", @returnAddress());
            }
            pub fn unwrapNull() noreturn {
                call("attempt to use null value", @returnAddress());
            }
            pub fn castToNull() noreturn {
                call("cast causes pointer to be null", @returnAddress());
            }
            pub fn incorrectAlignment() noreturn {
                call("incorrect alignment", @returnAddress());
            }
            pub fn invalidErrorCode() noreturn {
                call("invalid error code", @returnAddress());
            }
            pub fn integerOutOfBounds() noreturn {
                call("integer does not fit in destination type", @returnAddress());
            }
            pub fn integerOverflow() noreturn {
                call("integer overflow", @returnAddress());
            }
            pub fn shlOverflow() noreturn {
                call("left shift overflowed bits", @returnAddress());
            }
            pub fn shrOverflow() noreturn {
                call("right shift overflowed bits", @returnAddress());
            }
            pub fn divideByZero() noreturn {
                call("division by zero", @returnAddress());
            }
            pub fn exactDivisionRemainder() noreturn {
                call("exact division produced remainder", @returnAddress());
            }
            pub fn integerPartOutOfBounds() noreturn {
                call("integer part of floating point value out of bounds", @returnAddress());
            }
            pub fn corruptSwitch() noreturn {
                call("switch on corrupt value", @returnAddress());
            }
            pub fn shiftRhsTooBig() noreturn {
                call("shift amount is greater than the type size", @returnAddress());
            }
            pub fn invalidEnumValue() noreturn {
                call("invalid enum value", @returnAddress());
            }
            pub fn forLenMismatch() noreturn {
                call("for loop over objects with non-equal lengths", @returnAddress());
            }
            pub fn copyLenMismatch() noreturn {
                call("source and destination arguments have non-equal lengths", @returnAddress());
            }
            pub fn memcpyAlias() noreturn {
                call("@memcpy arguments alias", @returnAddress());
            }
            pub fn noreturnReturned() noreturn {
                call("'noreturn' function returned", @returnAddress());
            }
        };
    }

    pub const simple_panic = struct {
        pub fn call(msg: []const u8, ra: ?usize) noreturn {
            _ = ra;
            writeFd(2, msg);
            @trap();
        }
        pub fn sentinelMismatch(expected: anytype, found: @TypeOf(expected)) noreturn {
            _ = found;
            call("sentinel mismatch", null);
        }
        pub fn unwrapError(err: anyerror) noreturn {
            _ = &err;
            call("attempt to unwrap error", null);
        }
        pub fn outOfBounds(index: usize, len: usize) noreturn {
            _ = index;
            _ = len;
            call("index out of bounds", null);
        }
        pub fn startGreaterThanEnd(start: usize, end: usize) noreturn {
            _ = start;
            _ = end;
            call("start index is larger than end index", null);
        }
        pub fn inactiveUnionField(active: anytype, accessed: @TypeOf(active)) noreturn {
            _ = accessed;
            call("access of inactive union field", null);
        }
        pub fn sliceCastLenRemainder(src_len: usize) noreturn {
            _ = src_len;
            call("slice length does not divide exactly into destination elements", null);
        }
        pub fn reachedUnreachable() noreturn {
            call("reached unreachable code", null);
        }
        pub fn unwrapNull() noreturn {
            call("attempt to use null value", null);
        }
        pub fn castToNull() noreturn {
            call("cast causes pointer to be null", null);
        }
        pub fn incorrectAlignment() noreturn {
            call("incorrect alignment", null);
        }
        pub fn invalidErrorCode() noreturn {
            call("invalid error code", null);
        }
        pub fn integerOutOfBounds() noreturn {
            call("integer does not fit in destination type", null);
        }
        pub fn integerOverflow() noreturn {
            call("integer overflow", null);
        }
        pub fn shlOverflow() noreturn {
            call("left shift overflowed bits", null);
        }
        pub fn shrOverflow() noreturn {
            call("right shift overflowed bits", null);
        }
        pub fn divideByZero() noreturn {
            call("division by zero", null);
        }
        pub fn exactDivisionRemainder() noreturn {
            call("exact division produced remainder", null);
        }
        pub fn integerPartOutOfBounds() noreturn {
            call("integer part of floating point value out of bounds", null);
        }
        pub fn corruptSwitch() noreturn {
            call("switch on corrupt value", null);
        }
        pub fn shiftRhsTooBig() noreturn {
            call("shift amount is greater than the type size", null);
        }
        pub fn invalidEnumValue() noreturn {
            call("invalid enum value", null);
        }
        pub fn forLenMismatch() noreturn {
            call("for loop over objects with non-equal lengths", null);
        }
        pub fn copyLenMismatch() noreturn {
            call("source and destination have non-equal lengths", null);
        }
        pub fn memcpyAlias() noreturn {
            call("@memcpy arguments alias", null);
        }
        pub fn noreturnReturned() noreturn {
            call("'noreturn' function returned", null);
        }
    };

    pub const no_panic = struct {
        pub fn call(_: []const u8, _: ?usize) noreturn {
            @trap();
        }
        pub fn sentinelMismatch(_: anytype, _: anytype) noreturn {
            @trap();
        }
        pub fn unwrapError(_: anyerror) noreturn {
            @trap();
        }
        pub fn outOfBounds(_: usize, _: usize) noreturn {
            @trap();
        }
        pub fn startGreaterThanEnd(_: usize, _: usize) noreturn {
            @trap();
        }
        pub fn inactiveUnionField(_: anytype, _: anytype) noreturn {
            @trap();
        }
        pub fn sliceCastLenRemainder(_: usize) noreturn {
            @trap();
        }
        pub fn reachedUnreachable() noreturn {
            @trap();
        }
        pub fn unwrapNull() noreturn {
            @trap();
        }
        pub fn castToNull() noreturn {
            @trap();
        }
        pub fn incorrectAlignment() noreturn {
            @trap();
        }
        pub fn invalidErrorCode() noreturn {
            @trap();
        }
        pub fn integerOutOfBounds() noreturn {
            @trap();
        }
        pub fn integerOverflow() noreturn {
            @trap();
        }
        pub fn shlOverflow() noreturn {
            @trap();
        }
        pub fn shrOverflow() noreturn {
            @trap();
        }
        pub fn divideByZero() noreturn {
            @trap();
        }
        pub fn exactDivisionRemainder() noreturn {
            @trap();
        }
        pub fn integerPartOutOfBounds() noreturn {
            @trap();
        }
        pub fn corruptSwitch() noreturn {
            @trap();
        }
        pub fn shiftRhsTooBig() noreturn {
            @trap();
        }
        pub fn invalidEnumValue() noreturn {
            @trap();
        }
        pub fn forLenMismatch() noreturn {
            @trap();
        }
        pub fn copyLenMismatch() noreturn {
            @trap();
        }
        pub fn memcpyAlias() noreturn {
            @trap();
        }
        pub fn noreturnReturned() noreturn {
            @trap();
        }
    };

    pub fn print(comptime format_str: []const u8, args: anytype) void {
        var buf: [4096]u8 = undefined;
        const s = fmt.bufPrint(&buf, format_str, args) catch format_str;
        writeFd(2, s);
    }

    pub const Terminal = struct {
        writer: *Io.Writer,
    };

    pub const LockedStderr = struct {
        file_writer: Io.Writer,

        pub fn terminal(self: *LockedStderr) Terminal {
            return .{ .writer = &self.file_writer };
        }
    };

    var global_stderr_writer: Io.Writer = .{
        .buffer = &.{},
        .end = 0,
        .vtable = &.{ .drain = stderrDrain },
        .allocator = null,
    };

    fn stderrDrain(w: *Io.Writer, data: []const []const u8, splat: usize) Io.Writer.Error!usize {
        _ = w;
        _ = splat;
        if (data.len > 0 and data[0].len > 0) {
            writeFd(2, data[0]);
            return data[0].len;
        }
        return 0;
    }

    pub fn lockStderr(buf: []u8) *LockedStderr {
        global_stderr_writer.buffer = buf;
        global_stderr_writer.end = 0;
        global_locked_stderr.file_writer = global_stderr_writer;
        return &global_locked_stderr;
    }

    var global_locked_stderr: LockedStderr = .{
        .file_writer = .{
            .buffer = &.{},
            .end = 0,
            .vtable = &.{ .drain = stderrDrain },
            .allocator = null,
        },
    };

    pub fn unlockStderr() void {}
};

pub const log = struct {
    pub fn err(comptime format_str: []const u8, args: anytype) void {
        _ = format_str;
        _ = args;
    }
    pub fn warn(comptime format_str: []const u8, args: anytype) void {
        _ = format_str;
        _ = args;
    }
    pub fn info(comptime format_str: []const u8, args: anytype) void {
        _ = format_str;
        _ = args;
    }
    pub fn debug(comptime format_str: []const u8, args: anytype) void {
        _ = format_str;
        _ = args;
    }
    pub fn scoped(comptime scope: anytype) type {
        _ = scope;
        return log;
    }
};

pub const process = struct {
    pub fn exit(status: u8) noreturn {
        c.exit(status);
    }

    pub fn abort() noreturn {
        c.abort();
    }
};

pub const os = struct {
    pub const windows = struct {
        pub const kernel32 = struct {
            pub extern "kernel32" fn WriteFile(file: isize, buf: [*]const u8, len: u32, written: ?*u32, overlapped: ?*anyopaque) c_int;
            pub fn SetConsoleOutputCP(cp: u32) c_int {
                _ = cp;
                return 1;
            }
        };
    };
};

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

    pub const Alignment = enum(u6) {
        @"1" = 0,
        @"2" = 1,
        @"4" = 2,
        @"8" = 3,
        @"16" = 4,
        @"32" = 5,
        @"64" = 6,

        pub fn fromByteUnits(n: usize) Alignment {
            return switch (n) {
                0, 1 => .@"1",
                2 => .@"2",
                4 => .@"4",
                8 => .@"8",
                16 => .@"16",
                32 => .@"32",
                else => .@"64",
            };
        }

        pub fn toByteUnits(self: Alignment) usize {
            return @as(usize, 1) << @intFromEnum(self);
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
            const byte_len = n * @sizeOf(T);
            if (byte_len == 0) {
                var empty_arr: [0]T = undefined;
                return empty_arr[0..0];
            }
            const raw = self.vtable.alloc(self.ptr, byte_len, Alignment.fromByteUnits(@alignOf(T)), 0) orelse return Error.OutOfMemory;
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
            const fresh = try self.alloc(T, new_n);
            const copy_n = @min(old_mem.len, new_n);
            if (copy_n > 0) {
                @memcpy(fresh[0..copy_n], old_mem[0..copy_n]);
            }
            self.free(old_mem);
            return fresh;
        }

        pub fn free(self: Allocator, memory: anytype) void {
            const T = meta.Elem(@TypeOf(memory));
            const byte_len = memory.len * @sizeOf(T);
            if (byte_len == 0) return;
            const raw: [*]u8 = @ptrCast(@constCast(memory.ptr));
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
        return struct {
            buffer: []const T,
            delimiter: []const T,
            index: usize,

            const Self = @This();

            pub fn next(self: *Self) ?[]const T {
                while (self.index < self.buffer.len and indexOfScalar(T, self.delimiter, self.buffer[self.index]) != null) {
                    self.index += 1;
                }
                if (self.index >= self.buffer.len) return null;
                const start = self.index;
                while (self.index < self.buffer.len and indexOfScalar(T, self.delimiter, self.buffer[self.index]) == null) {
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

    pub fn tokenizeScalar(comptime T: type, buffer: []const T, delimiter: T) TokenIterator(T) {
        return .{ .buffer = buffer, .delimiter = &[_]T{delimiter}, .index = 0 };
    }

    pub fn span(ptr: [*:0]const u8) [:0]const u8 {
        const n = c.strlen(ptr);
        return ptr[0..n :0];
    }

    pub fn indexOfSentinel(comptime T: type, comptime sentinel: T, p: [*:sentinel]const T) usize {
        var i: usize = 0;
        while (p[i] != sentinel) : (i += 1) {}
        return i;
    }

    pub fn zeroes(comptime T: type) T {
        var val: T = undefined;
        const ptr: [*]u8 = @ptrCast(&val);
        @memset(ptr[0..@sizeOf(T)], 0);
        return val;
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
        return @truncate(acc);
    }

    pub inline fn writeInt(comptime T: type, buf: *[@divExact(@typeInfo(T).int.bits, 8)]u8, value: T, endian: builtin.Endian) void {
        const n = @divExact(@typeInfo(T).int.bits, 8);
        const uval: u128 = @intCast(value);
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
    fn cAlloc(_: *anyopaque, len: usize, _: mem.Alignment, _: usize) ?[*]u8 {
        const p = c.malloc(len) orelse return null;
        return @ptrCast(p);
    }

    fn cResize(_: *anyopaque, _: []u8, _: mem.Alignment, _: usize, _: usize) bool {
        return false;
    }

    fn cRemap(ctx: *anyopaque, memory: []u8, alignment: mem.Alignment, new_len: usize, ret_addr: usize) ?[*]u8 {
        if (memory.len == 0) return cAlloc(ctx, new_len, alignment, ret_addr);
        const p = c.realloc(@ptrCast(memory.ptr), new_len) orelse return null;
        return @ptrCast(p);
    }

    fn cFree(_: *anyopaque, memory: []u8, _: mem.Alignment, _: usize) void {
        if (memory.len == 0) return;
        c.free(@ptrCast(memory.ptr));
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
            const al: usize = @as(usize, 1) << @intCast(@intFromEnum(alignment));
            const mask = if (al > 0) al - 1 else 0;
            const aligned = (self.end_index + mask) & ~mask;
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


pub fn ArrayList(comptime T: type) type {
    return struct {
        items: []T = &.{},
        capacity: usize = 0,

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

pub const math = struct {
    pub const pi = 3.14159265358979323846264338327950288;
    pub const e = 2.71828182845904523536028747135266250;
    pub const tau = 6.28318530717958647692528676655900577;
    pub const phi = 1.61803398874989484820458683436563811;
    pub const sqrt2 = 1.41421356237309504880168872420969808;
    pub const sqrt1_2 = 0.707106781186547524400844362104849039;
    pub const ln2 = 0.693147180559945309417232121458176568;
    pub const ln10 = 2.30258509299404568401799145468436421;
    pub const log2e = 1.44269504088896340735992468100189214;
    pub const log10e = 0.434294481903251827651128918916605082;

    pub const Order = enum {
        lt,
        eq,
        gt,

        pub fn invert(self: Order) Order {
            return switch (self) {
                .lt => .gt,
                .eq => .eq,
                .gt => .lt,
            };
        }
    };

    pub fn order(a: anytype, b: anytype) Order {
        if (a < b) return .lt;
        if (a > b) return .gt;
        return .eq;
    }

    pub inline fn inf(comptime T: type) T {
        if (T == f16) return @bitCast(@as(u16, 0x7c00));
        if (T == f32) return @bitCast(@as(u32, 0x7f800000));
        const v: f64 = @bitCast(@as(u64, 0x7ff0000000000000));
        return v;
    }

    pub inline fn nan(comptime T: type) T {
        if (T == f16) return @bitCast(@as(u16, 0x7e00));
        if (T == f32) return @bitCast(@as(u32, 0x7fc00000));
        const v: f64 = @bitCast(@as(u64, 0x7ff8000000000000));
        return v;
    }

    pub inline fn snan(comptime T: type) T {
        if (T == f16) return @bitCast(@as(u16, 0x7d00));
        if (T == f32) return @bitCast(@as(u32, 0x7fa00000));
        const v: f64 = @bitCast(@as(u64, 0x7ff4000000000000));
        return v;
    }

    pub fn isNan(x: anytype) bool {
        return x != x;
    }

    pub inline fn isInf(x: anytype) bool {
        const T = @TypeOf(x);
        return x == inf(T) or x == -inf(T);
    }

    pub inline fn isPositiveInf(x: anytype) bool {
        return x == inf(@TypeOf(x));
    }

    pub inline fn isNegativeInf(x: anytype) bool {
        return x == -inf(@TypeOf(x));
    }

    pub fn isFinite(x: anytype) bool {
        return !isNan(x) and !isInf(x);
    }

    pub inline fn floatEps(comptime T: type) T {
        if (T == f16) return 9.765625e-4;
        if (T == f32) return 1.1920928955078125e-7;
        return 2.220446049250313080847263336181640625e-16;
    }

    pub inline fn floatMin(comptime T: type) T {
        if (T == f16) return 6.103515625e-5;
        if (T == f32) return 1.1754943508222875e-38;
        return 2.2250738585072014e-308;
    }

    pub inline fn floatTrueMin(comptime T: type) T {
        if (T == f16) return 5.9604644775390625e-8;
        if (T == f32) return 1.401298464324817e-45;
        return 4.9406564584124654e-324;
    }

    pub inline fn floatMax(comptime T: type) T {
        if (T == f16) return 65504.0;
        if (T == f32) return 3.4028234663852886e+38;
        return 1.7976931348623157e+308;
    }

    /// `x` as a `T`, or null when `T` cannot hold it.
    pub fn cast(comptime T: type, x: anytype) ?T {
        const is_comptime = @TypeOf(x) == comptime_int;
        if ((is_comptime or maxInt(@TypeOf(x)) > maxInt(T)) and x > maxInt(T)) return null;
        if ((is_comptime or minInt(@TypeOf(x)) < minInt(T)) and x < minInt(T)) return null;
        return @as(T, @intCast(x));
    }

    pub fn maxInt(comptime T: type) comptime_int {
        const info = @typeInfo(T).int;
        if (info.bits == 0) return 0;
        if (info.signedness == .signed) {
            return (1 << (info.bits - 1)) - 1;
        }
        return (1 << info.bits) - 1;
    }

    pub fn minInt(comptime T: type) comptime_int {
        const info = @typeInfo(T).int;
        if (info.bits == 0 or info.signedness == .unsigned) return 0;
        return -(1 << (info.bits - 1));
    }

    pub fn sqrt(x: anytype) @TypeOf(x) {
        return @sqrt(x);
    }

    pub inline fn sin(x: anytype) @TypeOf(x) {
        return @sin(x);
    }

    pub inline fn cos(x: anytype) @TypeOf(x) {
        return @cos(x);
    }

    pub inline fn tan(x: anytype) @TypeOf(x) {
        return @tan(x);
    }

    pub fn asin(x: anytype) @TypeOf(x) {
        const T = @TypeOf(x);
        if (T == f32) return c.asinf(x);
        return c.asin(x);
    }

    pub fn acos(x: anytype) @TypeOf(x) {
        const T = @TypeOf(x);
        if (T == f32) return c.acosf(x);
        return c.acos(x);
    }

    pub fn atan(x: anytype) @TypeOf(x) {
        const T = @TypeOf(x);
        if (T == f32) return c.atanf(x);
        return c.atan(x);
    }

    pub fn atan2(y: anytype, x: anytype) @TypeOf(y) {
        const T = @TypeOf(y);
        if (T == f32) return c.atan2f(y, x);
        return c.atan2(y, x);
    }

    pub fn pow(comptime T: type, x: T, y: T) T {
        if (T == f32) return c.powf(x, y);
        if (T == f64) return c.pow(x, y);
        return @intFromFloat(c.pow(@floatFromInt(x), @floatFromInt(y)));
    }

    pub fn add(comptime T: type, a: T, b: T) error{Overflow}!T {
        const res = @addWithOverflow(a, b);
        if (res[1] != 0) return error.Overflow;
        return res[0];
    }

    pub fn sub(comptime T: type, a: T, b: T) error{Overflow}!T {
        const res = @subWithOverflow(a, b);
        if (res[1] != 0) return error.Overflow;
        return res[0];
    }

    pub fn mul(comptime T: type, a: T, b: T) error{Overflow}!T {
        const res = @mulWithOverflow(a, b);
        if (res[1] != 0) return error.Overflow;
        return res[0];
    }

    pub fn powi(comptime T: type, x: T, y: T) error{ Overflow, Underflow }!T {
        if (y < 0) return error.Underflow;
        var base = x;
        var exp_v = y;
        var acc: T = 1;
        while (exp_v > 0) {
            if (@rem(exp_v, 2) != 0) {
                acc = try mul(T, acc, base);
            }
            exp_v = @divTrunc(exp_v, 2);
            if (exp_v > 0) {
                base = try mul(T, base, base);
            }
        }
        return acc;
    }

    pub fn divExact(comptime T: type, num: T, den: T) error{ DivisionByZero, Overflow, Remainder }!T {
        if (den == 0) return error.DivisionByZero;
        if (@rem(num, den) != 0) return error.Remainder;
        return @divExact(num, den);
    }

    pub fn divFloor(comptime T: type, num: T, den: T) error{ DivisionByZero, Overflow }!T {
        if (den == 0) return error.DivisionByZero;
        return @divFloor(num, den);
    }

    pub fn divTrunc(comptime T: type, num: T, den: T) error{ DivisionByZero, Overflow }!T {
        if (den == 0) return error.DivisionByZero;
        return @divTrunc(num, den);
    }

    pub fn divCeil(comptime T: type, num: T, den: T) error{ DivisionByZero, Overflow }!T {
        if (den == 0) return error.DivisionByZero;
        const q = @divTrunc(num, den);
        const r = @rem(num, den);
        if (r != 0 and ((num > 0) == (den > 0))) return q + 1;
        return q;
    }

    pub inline fn exp(x: anytype) @TypeOf(x) {
        return @exp(x);
    }

    pub inline fn exp2(x: anytype) @TypeOf(x) {
        return @exp2(x);
    }

    pub fn log(comptime T: type, base: T, x: T) T {
        return @log(x) / @log(base);
    }

    pub fn log2(x: anytype) @TypeOf(x) {
        return @log2(x);
    }

    pub fn log10(x: anytype) @TypeOf(x) {
        return @log10(x);
    }

    pub inline fn floor(x: anytype) @TypeOf(x) {
        return @floor(x);
    }

    pub inline fn ceil(x: anytype) @TypeOf(x) {
        return @ceil(x);
    }

    pub inline fn trunc(x: anytype) @TypeOf(x) {
        return @trunc(x);
    }

    pub inline fn round(x: anytype) @TypeOf(x) {
        return @round(x);
    }

    pub fn copysign(magnitude: anytype, sign: anytype) @TypeOf(magnitude) {
        const T = @TypeOf(magnitude);
        if (T == f32) return c.copysignf(magnitude, sign);
        return c.copysign(magnitude, sign);
    }

    pub fn degreesToRadians(deg: anytype) @TypeOf(deg) {
        return deg * (pi / 180.0);
    }

    pub fn radiansToDegrees(rad: anytype) @TypeOf(rad) {
        return rad * (180.0 / pi);
    }

    pub fn clamp(val: anytype, lower: anytype, upper: anytype) @TypeOf(val) {
        return @max(lower, @min(val, upper));
    }

    pub fn isPowerOfTwo(int: anytype) bool {
        return int > 0 and (int & (int - 1)) == 0;
    }

    pub fn Log2Int(comptime T: type) type {
        comptime var n: u16 = 0;
        while ((1 << n) < @typeInfo(T).int.bits) n += 1;
        return @Int(.unsigned, n);
    }

    pub fn log2_int(comptime T: type, x: T) Log2Int(T) {
        const info = @typeInfo(T).int;
        return @intCast(@as(usize, info.bits - 1) - @as(usize, @clz(x)));
    }

    pub inline fn sign(i: anytype) @TypeOf(i) {
        if (i > 0) return 1;
        if (i < 0) return -1;
        return 0;
    }

    pub fn Modf(comptime T: type) type {
        return struct {
            fpart: T,
            ipart: T,
        };
    }

    pub fn modf(x: anytype) Modf(@TypeOf(x)) {
        const ip = @trunc(x);
        return .{ .ipart = ip, .fpart = x - ip };
    }

    pub fn lerp(a: anytype, b: anytype, t: anytype) @TypeOf(a) {
        return a + (b - a) * t;
    }

    pub fn approxEqAbs(comptime T: type, x: T, y: T, tolerance: T) bool {
        if (x == y) return true;
        return @abs(x - y) <= tolerance;
    }

    pub fn approxEqRel(comptime T: type, x: T, y: T, tolerance: T) bool {
        if (x == y) return true;
        return @abs(x - y) <= @max(@abs(x), @abs(y)) * tolerance;
    }

    pub fn eql(a: anytype, b: anytype) bool {
        if (isNan(a) and isNan(b)) return true;
        return a == b;
    }

    pub fn lossyCast(comptime T: type, value: anytype) T {
        const src_info = @typeInfo(@TypeOf(value));
        const dst_info = @typeInfo(T);
        if (dst_info == .float) {
            if (src_info == .int or src_info == .comptime_int) return @floatFromInt(value);
            return @floatCast(value);
        }
        if (src_info == .float or src_info == .comptime_float) return @intFromFloat(value);
        return @intCast(value);
    }

    pub fn mod(comptime T: type, numerator: T, denominator: T) !T {
        if (denominator == 0) return error.DivisionByZero;
        return @mod(numerator, denominator);
    }

    pub fn rotl(comptime T: type, x: T, r: anytype) T {
        const bits = @typeInfo(T).int.bits;
        const shift: Log2Int(T) = @intCast(@mod(r, bits));
        if (shift == 0) return x;
        const inv: Log2Int(T) = @intCast(bits - @as(usize, shift));
        return (x << shift) | (x >> inv);
    }

    pub fn rotr(comptime T: type, x: T, r: anytype) T {
        const bits = @typeInfo(T).int.bits;
        const shift: Log2Int(T) = @intCast(@mod(r, bits));
        if (shift == 0) return x;
        const inv: Log2Int(T) = @intCast(bits - @as(usize, shift));
        return (x >> shift) | (x << inv);
    }
};

pub const ascii = struct {
    pub const whitespace = [_]u8{ ' ', '\t', '\n', '\r', 0x0b, 0x0c };

    pub fn isAscii(ch: u8) bool {
        return ch < 128;
    }

    pub fn isDigit(ch: u8) bool {
        return ch >= '0' and ch <= '9';
    }

    pub fn isHex(ch: u8) bool {
        return isDigit(ch) or (ch >= 'a' and ch <= 'f') or (ch >= 'A' and ch <= 'F');
    }

    pub fn isLower(ch: u8) bool {
        return ch >= 'a' and ch <= 'z';
    }

    pub fn isUpper(ch: u8) bool {
        return ch >= 'A' and ch <= 'Z';
    }

    pub fn isAlphabetic(ch: u8) bool {
        return isLower(ch) or isUpper(ch);
    }

    pub fn isAlphanumeric(ch: u8) bool {
        return isAlphabetic(ch) or isDigit(ch);
    }

    pub fn isWhitespace(ch: u8) bool {
        return ch == ' ' or ch == '\t' or ch == '\n' or ch == '\r' or ch == 0x0b or ch == 0x0c;
    }

    pub fn isControl(ch: u8) bool {
        return ch < 0x20 or ch == 0x7f;
    }

    pub fn isPrint(ch: u8) bool {
        return ch >= 0x20 and ch <= 0x7e;
    }

    pub fn toLower(ch: u8) u8 {
        if (isUpper(ch)) return ch + 32;
        return ch;
    }

    pub fn toUpper(ch: u8) u8 {
        if (isLower(ch)) return ch - 32;
        return ch;
    }

    pub fn eqlIgnoreCase(a: []const u8, b: []const u8) bool {
        if (a.len != b.len) return false;
        var i: usize = 0;
        while (i < a.len) : (i += 1) {
            if (toLower(a[i]) != toLower(b[i])) return false;
        }
        return true;
    }

    pub fn startsWithIgnoreCase(haystack: []const u8, needle: []const u8) bool {
        if (needle.len > haystack.len) return false;
        return eqlIgnoreCase(haystack[0..needle.len], needle);
    }

    pub fn endsWithIgnoreCase(haystack: []const u8, needle: []const u8) bool {
        if (needle.len > haystack.len) return false;
        return eqlIgnoreCase(haystack[haystack.len - needle.len ..], needle);
    }
};

pub const unicode = struct {
    pub fn utf8ByteSequenceLength(first_byte: u8) !u3 {
        if (first_byte < 0x80) return 1;
        if ((first_byte & 0xe0) == 0xc0) return 2;
        if ((first_byte & 0xf0) == 0xe0) return 3;
        if ((first_byte & 0xf8) == 0xf0) return 4;
        return error.Utf8InvalidStartByte;
    }

    pub fn utf8CodepointSequenceLength(cp: u21) !u3 {
        if (cp < 0x80) return 1;
        if (cp < 0x800) return 2;
        if (cp < 0x10000) return 3;
        if (cp < 0x110000) return 4;
        return error.CodepointTooLarge;
    }

    pub fn utf8Decode(bytes: []const u8) !u21 {
        if (bytes.len == 0) return error.InvalidUtf8;
        if (bytes.len == 1) return @intCast(bytes[0]);
        if (bytes.len == 2) {
            return (@as(u21, bytes[0] & 0x1f) << 6) | @as(u21, bytes[1] & 0x3f);
        }
        if (bytes.len == 3) {
            return (@as(u21, bytes[0] & 0x0f) << 12) | (@as(u21, bytes[1] & 0x3f) << 6) | @as(u21, bytes[2] & 0x3f);
        }
        if (bytes.len == 4) {
            return (@as(u21, bytes[0] & 0x07) << 18) | (@as(u21, bytes[1] & 0x3f) << 12) | (@as(u21, bytes[2] & 0x3f) << 6) | @as(u21, bytes[3] & 0x3f);
        }
        return error.InvalidUtf8;
    }

    pub fn utf8Encode(cp: u21, out: []u8) !u3 {
        const len = try utf8CodepointSequenceLength(cp);
        if (out.len < len) return error.NoSpaceLeft;
        if (len == 1) {
            out[0] = @intCast(cp);
        } else if (len == 2) {
            out[0] = @intCast(0xc0 | (cp >> 6));
            out[1] = @intCast(0x80 | (cp & 0x3f));
        } else if (len == 3) {
            out[0] = @intCast(0xe0 | (cp >> 12));
            out[1] = @intCast(0x80 | ((cp >> 6) & 0x3f));
            out[2] = @intCast(0x80 | (cp & 0x3f));
        } else {
            out[0] = @intCast(0xf0 | (cp >> 18));
            out[1] = @intCast(0x80 | ((cp >> 12) & 0x3f));
            out[2] = @intCast(0x80 | ((cp >> 6) & 0x3f));
            out[3] = @intCast(0x80 | (cp & 0x3f));
        }
        return len;
    }

    pub fn utf8ValidateSlice(input: []const u8) bool {
        var i: usize = 0;
        while (i < input.len) {
            const len = utf8ByteSequenceLength(input[i]) catch return false;
            if (i + len > input.len) return false;
            var j: usize = 1;
            while (j < len) : (j += 1) {
                if ((input[i + j] & 0xc0) != 0x80) return false;
            }
            i += len;
        }
        return true;
    }

    pub fn utf8CountCodepoints(s: []const u8) !usize {
        var n: usize = 0;
        var i: usize = 0;
        while (i < s.len) {
            const len = try utf8ByteSequenceLength(s[i]);
            if (i + len > s.len) return error.TruncatedInput;
            i += len;
            n += 1;
        }
        return n;
    }

    pub const Utf8Iterator = struct {
        bytes: []const u8,
        i: usize,

        pub fn nextCodepointSlice(it: *Utf8Iterator) ?[]const u8 {
            if (it.i >= it.bytes.len) return null;
            const len = utf8ByteSequenceLength(it.bytes[it.i]) catch 1;
            const end = @min(it.i + len, it.bytes.len);
            const s = it.bytes[it.i..end];
            it.i = end;
            return s;
        }

        pub fn nextCodepoint(it: *Utf8Iterator) ?u21 {
            const slice = it.nextCodepointSlice() orelse return null;
            return utf8Decode(slice) catch null;
        }
    };

    pub const Utf8View = struct {
        bytes: []const u8,

        pub fn init(s: []const u8) !Utf8View {
            if (!utf8ValidateSlice(s)) return error.InvalidUtf8;
            return .{ .bytes = s };
        }

        pub fn initUnchecked(s: []const u8) Utf8View {
            return .{ .bytes = s };
        }

        pub fn iterator(s: Utf8View) Utf8Iterator {
            return .{ .bytes = s.bytes, .i = 0 };
        }
    };
};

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
        comptime var values: [names.len]comptime_int = undefined;
        for (0..names.len) |i| values[i] = i;
        const final = values;
        return @Enum(@Int(.unsigned, bits), .exhaustive, names, &final);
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

    pub inline fn hasMethod(comptime T: type, comptime name: []const u8) bool {
        return @hasDecl(T, name);
    }

    pub inline fn hasFn(comptime T: type, comptime name: []const u8) bool {
        return @hasDecl(T, name);
    }
};

pub const fmt = struct {
    pub const ParseIntError = error{ Overflow, InvalidCharacter };
    pub const ParseFloatError = error{InvalidCharacter};
    pub const BufPrintError = error{NoSpaceLeft};
    pub const Case = enum { lower, upper };

    pub fn charToDigit(ch: u8, base: u8) ParseIntError!u8 {
        const v: u8 = if (ch >= '0' and ch <= '9')
            ch - '0'
        else if (ch >= 'a' and ch <= 'z')
            ch - 'a' + 10
        else if (ch >= 'A' and ch <= 'Z')
            ch - 'A' + 10
        else
            return error.InvalidCharacter;
        if (v >= base) return error.InvalidCharacter;
        return v;
    }

    pub fn parseInt(comptime T: type, buf: []const u8, base: u8) ParseIntError!T {
        if (buf.len == 0) return error.InvalidCharacter;
        if (buf[0] == '+') return parseIntWithSign(T, buf[1..], base, .pos);
        if (buf[0] == '-') return parseIntWithSign(T, buf[1..], base, .neg);
        return parseIntWithSign(T, buf, base, .pos);
    }

    fn parseIntWithSign(comptime Result: type, buf: []const u8, base: u8, comptime sign: enum { pos, neg }) ParseIntError!Result {
        if (buf.len == 0) return error.InvalidCharacter;
        var buf_base = base;
        var buf_start = buf;
        if (base == 0) {
            buf_base = 10;
            if (buf.len > 2 and buf[0] == '0') {
                switch (ascii.toLower(buf[1])) {
                    'b' => {
                        buf_base = 2;
                        buf_start = buf[2..];
                    },
                    'o' => {
                        buf_base = 8;
                        buf_start = buf[2..];
                    },
                    'x' => {
                        buf_base = 16;
                        buf_start = buf[2..];
                    },
                    else => {},
                }
            }
        }
        const add = switch (sign) {
            .pos => math.add,
            .neg => math.sub,
        };
        const info = @typeInfo(Result);
        const Accumulate = @Int(info.int.signedness, @max(8, info.int.bits));
        var accumulate: Accumulate = 0;
        if (buf_start[0] == '_' or buf_start[buf_start.len - 1] == '_') return error.InvalidCharacter;
        for (buf_start) |ch| {
            if (ch == '_') continue;
            const digit = try charToDigit(ch, buf_base);
            if (accumulate != 0) {
                accumulate = try math.mul(Accumulate, accumulate, math.cast(Accumulate, buf_base) orelse return error.Overflow);
            } else if (sign == .neg) {
                accumulate = math.cast(Accumulate, -@as(i8, @intCast(digit))) orelse return error.Overflow;
                continue;
            }
            accumulate = try add(Accumulate, accumulate, math.cast(Accumulate, digit) orelse return error.Overflow);
        }
        return if (Result == Accumulate)
            accumulate
        else
            math.cast(Result, accumulate) orelse return error.Overflow;
    }

    pub fn parseUnsigned(comptime T: type, buf: []const u8, base: u8) ParseIntError!T {
        return parseIntWithSign(T, buf, base, .pos);
    }

    pub fn parseFloat(comptime T: type, s: []const u8) ParseFloatError!T {
        if (s.len == 0) return error.InvalidCharacter;
        var tmp: [256]u8 = undefined;
        var out_i: usize = 0;
        for (s) |ch| {
            if (ch == '_') continue;
            if (out_i >= 255) break;
            tmp[out_i] = ch;
            out_i += 1;
        }
        tmp[out_i] = 0;
        var endp: [*]const u8 = undefined;
        const v = c.strtod(@ptrCast(&tmp), &endp);
        if (@intFromPtr(endp) == @intFromPtr(&tmp) or endp[0] != 0) return error.InvalidCharacter;
        if (T == f32) return @floatCast(v);
        return v;
    }

    pub fn formatIntBuf(out_buf: []u8, value: anytype, base: u8, case: Case, _: anytype) usize {
        const digits = if (case == .upper) "0123456789ABCDEF" else "0123456789abcdef";
        const T = @TypeOf(value);
        const neg = value < 0;
        var u: u128 = undefined;
        if (T == comptime_int) {
            u = @abs(value);
        } else if (@typeInfo(T).int.signedness == .signed) {
            u = @abs(@as(i128, value));
        } else {
            u = value;
        }
        var tmp: [128]u8 = undefined;
        var n: usize = 0;
        if (u == 0) {
            tmp[0] = '0';
            n = 1;
        } else {
            while (u > 0) {
                const rem: usize = @intCast(u % @as(u128, base));
                tmp[n] = digits[rem];
                n += 1;
                u /= @as(u128, base);
            }
        }
        var out_i: usize = 0;
        if (neg and out_i < out_buf.len) {
            out_buf[out_i] = '-';
            out_i += 1;
        }
        var k: usize = n;
        while (k > 0 and out_i < out_buf.len) {
            k -= 1;
            out_buf[out_i] = tmp[k];
            out_i += 1;
        }
        return out_i;
    }

    pub fn bufPrint(buf: []u8, comptime fmt_str: []const u8, args: anytype) BufPrintError![]u8 {
        var pos: usize = 0;
        var fi: usize = 0;
        var arg_i: usize = 0;
        const arg_names = @typeInfo(@TypeOf(args)).@"struct".field_names;
        while (fi < fmt_str.len) {
            if (fmt_str[fi] == '{' and fi + 1 < fmt_str.len and fmt_str[fi + 1] == '{') {
                if (pos >= buf.len) return error.NoSpaceLeft;
                buf[pos] = '{';
                pos += 1;
                fi += 2;
                continue;
            }
            if (fmt_str[fi] == '}' and fi + 1 < fmt_str.len and fmt_str[fi + 1] == '}') {
                if (pos >= buf.len) return error.NoSpaceLeft;
                buf[pos] = '}';
                pos += 1;
                fi += 2;
                continue;
            }
            if (fmt_str[fi] == '{') {
                const start = fi + 1;
                var end = start;
                while (end < fmt_str.len and fmt_str[end] != '}') : (end += 1) {}
                const spec = fmt_str[start..end];
                fi = if (end < fmt_str.len) end + 1 else end;
                inline for (arg_names, 0..) |name, idx| {
                    if (idx == arg_i) {
                        const val = @field(args, name);
                        pos += try formatOne(buf[pos..], spec, val);
                    }
                }
                arg_i += 1;
                continue;
            }
            if (pos >= buf.len) return error.NoSpaceLeft;
            buf[pos] = fmt_str[fi];
            pos += 1;
            fi += 1;
        }
        return buf[0..pos];
    }

    pub fn bufPrintZ(buf: []u8, comptime fmt_str: []const u8, args: anytype) BufPrintError![:0]u8 {
        if (buf.len == 0) return error.NoSpaceLeft;
        const s = try bufPrint(buf[0 .. buf.len - 1], fmt_str, args);
        buf[s.len] = 0;
        return buf[0..s.len :0];
    }

    pub fn count(comptime fmt_str: []const u8, args: anytype) usize {
        var buf: [4096]u8 = undefined;
        const s = bufPrint(&buf, fmt_str, args) catch @panic("fmt.count overflow");
        return s.len;
    }

    pub inline fn comptimePrint(comptime fmt_str: []const u8, args: anytype) *const [count(fmt_str, args):0]u8 {
        comptime {
            var buf: [count(fmt_str, args):0]u8 = undefined;
            _ = bufPrint(&buf, fmt_str, args) catch unreachable;
            buf[buf.len] = 0;
            const final = buf;
            return &final;
        }
    }

    pub fn allocPrint(allocator: mem.Allocator, comptime fmt_str: []const u8, args: anytype) ![]u8 {
        var tmp: [4096]u8 = undefined;
        const s = try bufPrint(&tmp, fmt_str, args);
        return allocator.dupe(u8, s);
    }

    pub fn format(writer: anytype, comptime fmt_str: []const u8, args: anytype) !void {
        var tmp: [4096]u8 = undefined;
        const s = try bufPrint(&tmp, fmt_str, args);
        try writer.writeAll(s);
    }

    fn formatOne(out: []u8, spec: []const u8, val: anytype) BufPrintError!usize {
        const colon = mem.indexOfScalar(u8, spec, ':');
        const conv = if (colon) |k| spec[0..k] else spec;
        const opts = if (colon) |k| spec[k + 1 ..] else spec[spec.len..];
        return formatValue(out, conv, opts, val, 3);
    }

    fn stripPrefix(conv: []const u8, ch: u8) []const u8 {
        return if (conv.len > 0 and conv[0] == ch) conv[1..] else conv;
    }

    /// `val` as `std.Io.Writer.printValue` writes it: `conv` is the
    /// placeholder's conversion and `opts` its fill, alignment, width and
    /// precision, which apply to each scalar of an aggregate.
    fn formatValue(out: []u8, conv: []const u8, opts: []const u8, val: anytype, depth: usize) BufPrintError!usize {
        const T = @TypeOf(val);
        const one: u8 = if (conv.len == 1) conv[0] else 0;
        const any = mem.eql(u8, conv, "any");
        switch (@typeInfo(T)) {
            .@"struct", .@"union", .@"enum", .@"opaque" => if (@hasDecl(T, "format")) {
                if (one == 'f') {
                    var w = Io.Writer.fixed(out);
                    val.format(&w) catch return error.NoSpaceLeft;
                    return w.end;
                }
            },
            .pointer, .optional => if (one == '*') return formatAddress(out, val),
            else => {},
        }
        switch (@typeInfo(T)) {
            .int, .float, .bool => return formatPadded(out, conv, opts, val),
            // The conversion is known only at run time: every branch takes a run-time type.
            .comptime_int => return formatPadded(out, conv, opts, @as(if (val < 0) i128 else u128, val)),
            .comptime_float => return formatPadded(out, conv, opts, @as(f64, val)),
            .void => return formatPadded(out, "s", opts, @as([]const u8, "void")),
            .null => return formatPadded(out, "s", opts, @as([]const u8, "null")),
            .type => return formatPadded(out, "s", opts, @as([]const u8, @typeName(val))),
            .enum_literal => return joinOut(out, ".", @tagName(val)),
            .error_set => return joinOut(out, "error.", @errorName(val)),
            .@"enum" => |e| {
                if (one == 'd' or one == 'x' or one == 'X' or one == 'b' or one == 'o' or one == 'c') {
                    return formatPadded(out, conv, opts, @intFromEnum(val));
                }
                inline for (e.field_names) |name| {
                    if (val == @field(T, name)) {
                        if (one == 't') return formatPadded(out, "s", opts, @as([]const u8, name));
                        return joinOut(out, ".", name);
                    }
                }
                const n = try copyOut(out, "@fromBackingInt(");
                const m = n + try formatPadded(out[n..], "d", "", @intFromEnum(val));
                return m + try copyOut(out[m..], ")");
            },
            .optional => {
                if (val) |p| return formatValue(out, stripPrefix(conv, '?'), opts, p, depth);
                return formatPadded(out, "s", opts, @as([]const u8, "null"));
            },
            .error_union => {
                if (val) |p| {
                    return formatValue(out, stripPrefix(conv, '!'), opts, p, depth);
                } else |err| {
                    return formatValue(out, "", opts, err, depth);
                }
            },
            .pointer => |p| switch (p.size) {
                .one => switch (@typeInfo(p.child)) {
                    .array => |a| return formatValue(out, conv, opts, @as([]const a.child, val), depth),
                    .@"enum", .@"union", .@"struct" => return formatValue(out, conv, opts, val.*, depth),
                    else => return formatAddress(out, val),
                },
                .many, .c => {
                    if (p.child == u8 and (p.size == .c or p.sentinel_ptr != null)) {
                        if (one == 's' or one == 'x' or one == 'X') {
                            return formatBytes(out, conv, opts, mem.span(@as([*:0]const u8, @ptrCast(val))));
                        }
                    }
                    return formatAddress(out, val);
                },
                .slice => {
                    if (p.child == u8 and !any) return formatBytes(out, conv, opts, val);
                    return formatList(out, conv, opts, val, depth);
                },
            },
            .array => |a| {
                if (a.child == u8 and !any) return formatBytes(out, conv, opts, &val);
                return formatList(out, conv, opts, &val, depth);
            },
            .vector => |v| {
                const arr: [v.len]v.child = val;
                return formatList(out, conv, opts, &arr, depth);
            },
            .@"struct" => |s| {
                if (depth == 0) return copyOut(out, ".{ ... }");
                var n = try copyOut(out, ".{");
                inline for (s.field_names, 0..) |name, i| {
                    n += try copyOut(out[n..], if (i == 0) " " else ", ");
                    if (!s.is_tuple) n += try joinOut(out[n..], ".", name ++ " = ");
                    n += try formatValue(out[n..], "any", opts, @field(val, name), depth - 1);
                }
                return n + try copyOut(out[n..], " }");
            },
            .@"union" => |u| {
                if (depth == 0) return copyOut(out, ".{ ... }");
                if (u.tag_type != null) {
                    const Tag = u.tag_type.?;
                    const tag: Tag = val;
                    var n = try joinOut(out, ".{ .", @tagName(tag));
                    n += try copyOut(out[n..], " = ");
                    inline for (u.field_names) |name| {
                        if (tag == @field(Tag, name)) {
                            n += try formatValue(out[n..], "any", opts, @field(val, name), depth - 1);
                        }
                    }
                    return n + try copyOut(out[n..], " }");
                }
                if (u.layout == .auto) return copyOut(out, ".{ ... }");
                if (u.field_names.len == 0) return copyOut(out, ".{}");
                var n = try copyOut(out, ".{ ");
                inline for (u.field_names, 1..) |name, i| {
                    n += try joinOut(out[n..], ".", name ++ " = ");
                    n += try formatValue(out[n..], "any", opts, @field(val, name), depth - 1);
                    n += try copyOut(out[n..], if (i < u.field_names.len) ", " else " }");
                }
                return n;
            },
            else => return 0,
        }
    }

    fn formatList(out: []u8, conv: []const u8, opts: []const u8, items: anytype, depth: usize) BufPrintError!usize {
        if (depth == 0) return copyOut(out, "{ ... }");
        var n = try copyOut(out, "{ ");
        for (items, 0..) |item, i| {
            if (i > 0) n += try copyOut(out[n..], ", ");
            n += try formatValue(out[n..], conv, opts, item, depth - 1);
        }
        return n + try copyOut(out[n..], " }");
    }

    /// Bytes as text, or as hexadecimal digit pairs for `x` and `X`.
    fn formatBytes(out: []u8, conv: []const u8, opts: []const u8, s: []const u8) BufPrintError!usize {
        if (conv.len == 1 and (conv[0] == 'x' or conv[0] == 'X')) {
            const digits = if (conv[0] == 'x') "0123456789abcdef" else "0123456789ABCDEF";
            if (2 * s.len > out.len) return error.NoSpaceLeft;
            for (s, 0..) |b, i| {
                out[2 * i] = digits[b >> 4];
                out[2 * i + 1] = digits[b & 15];
            }
            return 2 * s.len;
        }
        return formatPadded(out, "s", opts, s);
    }

    /// `T@address` for a pointer to `T`; an optional pointer names its pointer type.
    fn formatAddress(out: []u8, val: anytype) BufPrintError!usize {
        switch (@typeInfo(@TypeOf(val))) {
            .pointer => |p| {
                const addr = if (p.size == .slice) @intFromPtr(val.ptr) else @intFromPtr(val);
                const n = try joinOut(out, @typeName(p.child), "@");
                return n + try formatPadded(out[n..], "x", "", addr);
            },
            .optional => |o| if (@typeInfo(o.child) == .pointer) {
                const addr: usize = if (val) |p| @intFromPtr(p) else 0;
                const n = try joinOut(out, @typeName(o.child), "@");
                return n + try formatPadded(out[n..], "x", "", addr);
            } else return 0,
            else => return 0,
        }
    }

    fn joinOut(out: []u8, a: []const u8, b: []const u8) BufPrintError!usize {
        const n = try copyOut(out, a);
        return n + try copyOut(out[n..], b);
    }

    /// A scalar or text written by `formatRaw`, padded to the width of `opts`.
    fn formatPadded(out: []u8, conv: []const u8, opts: []const u8, val: anytype) BufPrintError!usize {
        var fill: u8 = ' ';
        var align_dir: u8 = '>';
        var width: usize = 0;
        var si: usize = 0;
        if (si + 1 < opts.len and (opts[si + 1] == '<' or opts[si + 1] == '>' or opts[si + 1] == '^')) {
            fill = opts[si];
            align_dir = opts[si + 1];
            si += 2;
        } else if (si < opts.len and (opts[si] == '<' or opts[si] == '>' or opts[si] == '^')) {
            align_dir = opts[si];
            si += 1;
        } else if (si < opts.len and opts[si] == '0') {
            fill = '0';
        }
        while (si < opts.len and opts[si] >= '0' and opts[si] <= '9') : (si += 1) {
            width = width * 10 + (opts[si] - '0');
        }
        const len = try formatRaw(out, conv, opts, val);
        if (width <= len) return len;
        if (width > out.len) return error.NoSpaceLeft;
        const pad = width - len;
        const left: usize = switch (align_dir) {
            '<' => 0,
            '^' => pad / 2,
            else => pad,
        };
        if (left > 0) {
            mem.copyBackwards(u8, out[left .. left + len], out[0..len]);
            @memset(out[0..left], fill);
        }
        if (pad > left) @memset(out[left + len .. width], fill);
        return width;
    }

    fn formatRaw(out: []u8, conv: []const u8, opts: []const u8, val: anytype) BufPrintError!usize {
        const T = @TypeOf(val);
        const info = @typeInfo(T);
        if (info == .pointer) return copyOut(out, val);
        if (info == .int or info == .comptime_int) {
            var base: u8 = 10;
            var case: Case = .lower;
            if (conv.len > 0) {
                if (conv[0] == 'x') base = 16;
                if (conv[0] == 'X') {
                    base = 16;
                    case = .upper;
                }
                if (conv[0] == 'b') base = 2;
                if (conv[0] == 'o') base = 8;
                if (conv[0] == 'c') {
                    if (out.len < 1) return error.NoSpaceLeft;
                    out[0] = @intCast(val);
                    return 1;
                }
            }
            return formatIntBuf(out, val, base, case, .{});
        }
        if (info == .bool) return copyOut(out, if (val) "true" else "false");
        if (info == .float or info == .comptime_float) return formatFloat(out, conv, opts, val);
        return 0;
    }

    fn copyOut(out: []u8, s: []const u8) BufPrintError!usize {
        if (s.len > out.len) return error.NoSpaceLeft;
        @memcpy(out[0..s.len], s);
        return s.len;
    }

    /// `val` in decimal (`d`) or scientific notation, with the digits of a
    /// precision `.N` or else the fewest that read back as `val`.
    fn formatFloat(out: []u8, conv: []const u8, opts: []const u8, val: anytype) BufPrintError!usize {
        const T = @TypeOf(val);
        const v: f64 = val;
        if (v != v) return copyOut(out, "nan");
        if (v == math.inf(f64)) return copyOut(out, "inf");
        if (v == -math.inf(f64)) return copyOut(out, "-inf");
        const decimal = !(conv.len > 0 and conv[0] == 'e');
        var prec: ?usize = null;
        if (mem.indexOfScalar(u8, opts, '.')) |dot| {
            var p: usize = 0;
            var i = dot + 1;
            while (i < opts.len and opts[i] >= '0' and opts[i] <= '9') : (i += 1) p = p * 10 + (opts[i] - '0');
            prec = p;
        }
        var tmp: [400]u8 = undefined;
        if (prec != null and decimal) {
            const n = c.snprintf(&tmp, tmp.len, "%.*f", @as(c_int, @intCast(prec.?)), v);
            if (n < 0 or n >= tmp.len) return error.NoSpaceLeft;
            return copyOut(out, tmp[0..@intCast(n)]);
        }
        // `tmp` holds `[-]d[.ddd]e(+|-)dd`.
        var len: usize = 0;
        var p: c_int = if (prec) |pr| @as(c_int, @intCast(pr)) + 1 else 1;
        while (p <= 17) : (p += 1) {
            const n = c.snprintf(&tmp, tmp.len, "%.*e", p - 1, v);
            if (n < 0 or n >= tmp.len) return error.NoSpaceLeft;
            len = @intCast(n);
            if (prec != null) break;
            const back = c.strtod(@ptrCast(&tmp), null);
            const same = if (T == f16 or T == f32) @as(T, @floatCast(back)) == val else back == v;
            if (same) break;
        }
        const s = tmp[0..len];
        var digits: [24]u8 = undefined;
        var nd: usize = 0;
        var i: usize = 0;
        const neg = s[0] == '-';
        if (neg) i = 1;
        while (s[i] != 'e') : (i += 1) {
            if (s[i] == '.') continue;
            digits[nd] = s[i];
            nd += 1;
        }
        const exp_neg = s[i + 1] == '-';
        var e: i32 = 0;
        i += 2;
        while (i < len) : (i += 1) e = e * 10 + @as(i32, s[i] - '0');
        if (exp_neg) e = -e;
        var buf: [400]u8 = undefined;
        var o: usize = 0;
        if (neg) {
            buf[o] = '-';
            o += 1;
        }
        if (!decimal) {
            buf[o] = digits[0];
            o += 1;
            if (nd > 1) {
                buf[o] = '.';
                o += 1;
                @memcpy(buf[o .. o + nd - 1], digits[1..nd]);
                o += nd - 1;
            }
            buf[o] = 'e';
            o += 1;
            const en = c.snprintf(buf[o..].ptr, buf.len - o, "%d", @as(c_int, e));
            o += @intCast(en);
            return copyOut(out, buf[0..o]);
        }
        if (e < 0) {
            const zeros: usize = @intCast(-e - 1);
            if (o + 2 + zeros + nd > buf.len) return error.NoSpaceLeft;
            buf[o] = '0';
            buf[o + 1] = '.';
            o += 2;
            @memset(buf[o .. o + zeros], '0');
            o += zeros;
            @memcpy(buf[o .. o + nd], digits[0..nd]);
            o += nd;
            return copyOut(out, buf[0..o]);
        }
        const int_len: usize = @intCast(e + 1);
        if (o + int_len + 1 + nd > buf.len) return error.NoSpaceLeft;
        var k: usize = 0;
        while (k < int_len) : (k += 1) {
            buf[o] = if (k < nd) digits[k] else '0';
            o += 1;
        }
        if (nd > int_len) {
            buf[o] = '.';
            o += 1;
            @memcpy(buf[o .. o + nd - int_len], digits[int_len..nd]);
            o += nd - int_len;
        }
        return copyOut(out, buf[0..o]);
    }

    pub fn bytesToHex(input: []const u8, case: Case) [16]u8 {
        _ = input;
        _ = case;
        return @splat('0');
    }

    fn hexNibble(ch: u8) error{InvalidCharacter}!u8 {
        if (ch >= '0' and ch <= '9') return ch - '0';
        if (ch >= 'a' and ch <= 'f') return ch - 'a' + 10;
        if (ch >= 'A' and ch <= 'F') return ch - 'A' + 10;
        return error.InvalidCharacter;
    }

    pub fn hexToBytes(out: []u8, input: []const u8) error{ InvalidLength, InvalidCharacter, NoSpaceLeft }![]u8 {
        if (input.len % 2 != 0) return error.InvalidLength;
        const n = input.len / 2;
        if (out.len < n) return error.NoSpaceLeft;
        var i: usize = 0;
        while (i < n) : (i += 1) {
            const hi = try hexNibble(input[i * 2]);
            const lo = try hexNibble(input[i * 2 + 1]);
            out[i] = (hi << 4) | lo;
        }
        return out[0..n];
    }
};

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
        var buf: [4096]u8 = undefined;
        const actual = try fmt.bufPrint(&buf, template, args);
        try expectEqualStrings(expected, actual);
    }
};

pub const time = struct {
    pub const ns_per_us: u64 = 1000;
    pub const ns_per_ms: u64 = 1000 * ns_per_us;
    pub const ns_per_s: u64 = 1000 * ns_per_ms;
    pub const us_per_ms: u64 = 1000;
    pub const us_per_s: u64 = 1000 * us_per_ms;
    pub const ms_per_s: u64 = 1000;
    pub const s_per_min: u64 = 60;
    pub const s_per_hour: u64 = 60 * s_per_min;
    pub const s_per_day: u64 = 24 * s_per_hour;
    pub const s_per_week: u64 = 7 * s_per_day;
    pub const ms_per_min: u64 = s_per_min * ms_per_s;
    pub const ms_per_hour: u64 = s_per_hour * ms_per_s;
    pub const ms_per_day: u64 = s_per_day * ms_per_s;
    pub const ms_per_week: u64 = s_per_week * ms_per_s;
    pub const us_per_min: u64 = s_per_min * us_per_s;
    pub const us_per_hour: u64 = s_per_hour * us_per_s;
    pub const us_per_day: u64 = s_per_day * us_per_s;
    pub const ns_per_min: u64 = s_per_min * ns_per_s;
    pub const ns_per_hour: u64 = s_per_hour * ns_per_s;
    pub const ns_per_day: u64 = s_per_day * ns_per_s;

    pub const epoch = struct {
        pub const epoch_year: u16 = 1970;
        pub const secs_per_min: u32 = 60;
        pub const secs_per_hour: u32 = 3600;
        pub const secs_per_day: u32 = 86400;

        pub const Month = enum(u4) {
            jan = 1,
            feb = 2,
            mar = 3,
            apr = 4,
            may = 5,
            jun = 6,
            jul = 7,
            aug = 8,
            sep = 9,
            oct = 10,
            nov = 11,
            dec = 12,

            pub fn numeric(self: Month) u4 {
                return @intFromEnum(self);
            }
        };

        pub fn isLeapYear(year: u16) bool {
            return (year % 4 == 0 and year % 100 != 0) or (year % 400 == 0);
        }

        pub fn getDaysInYear(year: u16) u9 {
            return if (isLeapYear(year)) 366 else 365;
        }

        pub fn getDaysInMonth(year: u16, month: Month) u5 {
            return switch (month) {
                .jan, .mar, .may, .jul, .aug, .oct, .dec => 31,
                .apr, .jun, .sep, .nov => 30,
                .feb => if (isLeapYear(year)) 29 else 28,
            };
        }
    };

    pub fn timestamp() i64 {
        return c.time(null);
    }

    pub fn milliTimestamp() i64 {
        return c.time(null) * 1000;
    }

    pub fn microTimestamp() i64 {
        return c.time(null) * 1000000;
    }

    pub fn nanoTimestamp() i128 {
        return @as(i128, c.time(null)) * 1000000000;
    }
};

pub const Random = struct {
    state: u64,

    pub const DefaultPrng = struct {
        s: u64,

        pub fn init(seed: u64) DefaultPrng {
            return .{ .s = if (seed == 0) 0x9e3779b97f4a7c15 else seed };
        }

        pub fn random(self: *DefaultPrng) Random {
            return .{ .state = self.s };
        }
    };

    pub const IoSource = struct {
        io: Io,

        pub fn interface(self: *const IoSource) Random {
            return .{ .state = self.io.seed ^ 0x517cc1b727220a95 };
        }
    };

    pub fn nextU64(self: *Random) u64 {
        var x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        return x;
    }

    pub fn int(self: *Random, comptime T: type) T {
        if (@typeInfo(T).int.bits == 128) {
            const lo: u128 = self.nextU64();
            const hi: u128 = self.nextU64();
            return @truncate((hi << 64) | lo);
        }
        return @truncate(self.nextU64());
    }

    pub fn bytes(self: *Random, buf: []u8) void {
        var i: usize = 0;
        while (i < buf.len) : (i += 1) {
            buf[i] = @truncate(self.nextU64());
        }
    }

    pub fn float(self: *Random, comptime T: type) T {
        const u = self.nextU64() >> 11;
        const d: f64 = @as(f64, @floatFromInt(u)) * (1.0 / 9007199254740992.0);
        if (T == f32) return @floatCast(d);
        return d;
    }
};

pub const crypto = struct {
    pub const hash = struct {
        pub const Sha1 = struct {
            pub const digest_length = 20;
            pub const block_length = 64;

            h: [5]u32,
            buf: [64]u8,
            buf_len: usize,
            total_len: u64,

            pub fn init(_: anytype) Sha1 {
                return .{
                    .h = .{ 0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0 },
                    .buf = @splat(0),
                    .buf_len = 0,
                    .total_len = 0,
                };
            }

            pub fn hash(b: []const u8, out: *[digest_length]u8, options: anytype) void {
                var st = Sha1.init(options);
                st.update(b);
                st.final(out);
            }

            pub fn update(self: *Sha1, b: []const u8) void {
                var i: usize = 0;
                self.total_len += b.len;
                while (i < b.len) : (i += 1) {
                    self.buf[self.buf_len] = b[i];
                    self.buf_len += 1;
                    if (self.buf_len == 64) {
                        self.processBlock();
                        self.buf_len = 0;
                    }
                }
            }

            pub fn final(self: *Sha1, out: *[digest_length]u8) void {
                const bit_len = self.total_len * 8;
                self.buf[self.buf_len] = 0x80;
                self.buf_len += 1;
                if (self.buf_len > 56) {
                    while (self.buf_len < 64) : (self.buf_len += 1) self.buf[self.buf_len] = 0;
                    self.processBlock();
                    self.buf_len = 0;
                }
                while (self.buf_len < 56) : (self.buf_len += 1) self.buf[self.buf_len] = 0;
                var bi: usize = 0;
                while (bi < 8) : (bi += 1) {
                    const sh: u6 = @intCast((7 - bi) * 8);
                    self.buf[56 + bi] = @truncate(bit_len >> sh);
                }
                self.processBlock();
                var wi: usize = 0;
                while (wi < 5) : (wi += 1) {
                    out[wi * 4 + 0] = @truncate(self.h[wi] >> 24);
                    out[wi * 4 + 1] = @truncate(self.h[wi] >> 16);
                    out[wi * 4 + 2] = @truncate(self.h[wi] >> 8);
                    out[wi * 4 + 3] = @truncate(self.h[wi]);
                }
            }

            pub fn finalResult(self: *Sha1) [digest_length]u8 {
                var out: [digest_length]u8 = undefined;
                self.final(&out);
                return out;
            }

            fn processBlock(self: *Sha1) void {
                var w: [80]u32 = undefined;
                var i: usize = 0;
                while (i < 16) : (i += 1) {
                    w[i] = (@as(u32, self.buf[i * 4]) << 24) |
                        (@as(u32, self.buf[i * 4 + 1]) << 16) |
                        (@as(u32, self.buf[i * 4 + 2]) << 8) |
                        @as(u32, self.buf[i * 4 + 3]);
                }
                while (i < 80) : (i += 1) {
                    w[i] = math.rotl(u32, w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16], 1);
                }
                var a = self.h[0];
                var b = self.h[1];
                var cc = self.h[2];
                var d = self.h[3];
                var e = self.h[4];
                i = 0;
                while (i < 80) : (i += 1) {
                    var f: u32 = 0;
                    var k: u32 = 0;
                    if (i < 20) {
                        f = (b & cc) | ((~b) & d);
                        k = 0x5A827999;
                    } else if (i < 40) {
                        f = b ^ cc ^ d;
                        k = 0x6ED9EBA1;
                    } else if (i < 60) {
                        f = (b & cc) | (b & d) | (cc & d);
                        k = 0x8F1BBCDC;
                    } else {
                        f = b ^ cc ^ d;
                        k = 0xCA62C1D6;
                    }
                    const tmp = math.rotl(u32, a, 5) +% f +% e +% k +% w[i];
                    e = d;
                    d = cc;
                    cc = math.rotl(u32, b, 30);
                    b = a;
                    a = tmp;
                }
                self.h[0] +%= a;
                self.h[1] +%= b;
                self.h[2] +%= cc;
                self.h[3] +%= d;
                self.h[4] +%= e;
            }
        };
    };
};

pub const Io = struct {
    seed: u64 = 0x9e3779b97f4a7c15,

    pub const StdWriter = struct {
        fd: c_int,

        pub fn print(self: StdWriter, comptime format_str: []const u8, args: anytype) !void {
            var buf: [4096]u8 = undefined;
            const s = fmt.bufPrint(&buf, format_str, args) catch format_str;
            writeFd(self.fd, s);
        }

        pub fn writeAll(self: StdWriter, bytes: []const u8) !void {
            if (bytes.len > 0) {
                writeFd(self.fd, bytes);
            }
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
        buffer: []u8,
        end: usize = 0,
        vtable: ?*const VTable = null,
        allocator: ?mem.Allocator = null,

        pub const Error = error{WriteFailed};

        pub const VTable = struct {
            drain: *const fn (w: *Writer, data: []const []const u8, splat: usize) Error!usize,
        };

        pub fn fixed(buffer: []u8) Writer {
            return .{ .buffer = buffer, .end = 0, .vtable = null, .allocator = null };
        }

        pub fn buffered(self: Writer) []u8 {
            return self.buffer[0..self.end];
        }

        pub fn consume(self: *Writer, n: usize) usize {
            if (n >= self.end) {
                self.end = 0;
            } else {
                const rem = self.end - n;
                @memmove(self.buffer[0..rem], self.buffer[n..self.end]);
                self.end = rem;
            }
            return n;
        }

        fn ensureCapacity(self: *Writer, need: usize) Error!void {
            if (self.end + need <= self.buffer.len) return;
            const alloc = self.allocator orelse return error.WriteFailed;
            var new_cap: usize = if (self.buffer.len == 0) 64 else self.buffer.len * 2;
            while (new_cap < self.end + need) new_cap *= 2;
            const fresh = alloc.alloc(u8, new_cap) catch return error.WriteFailed;
            if (self.end > 0) @memcpy(fresh[0..self.end], self.buffer[0..self.end]);
            if (self.buffer.len > 0) alloc.free(self.buffer);
            self.buffer = fresh;
        }

        pub fn writeAll(self: *Writer, bytes: []const u8) Error!void {
            if (self.vtable) |vt| {
                var rem = bytes;
                while (rem.len > 0) {
                    const data = [1][]const u8{rem};
                    const n = try vt.drain(self, &data, 1);
                    if (n == 0) return error.WriteFailed;
                    rem = rem[if (n <= rem.len) n else rem.len ..];
                }
                return;
            }
            try self.ensureCapacity(bytes.len);
            if (bytes.len > 0) @memcpy(self.buffer[self.end .. self.end + bytes.len], bytes);
            self.end += bytes.len;
        }

        /// Copies from `file_reader` until `limit` bytes or the end of the file.
        pub fn sendFileAll(self: *Writer, file_reader: *File.Reader, limit: Limit) (Error || File.Reader.Error)!usize {
            var chunk: [4096]u8 = undefined;
            var remaining: usize = @intFromEnum(limit);
            var total: usize = 0;
            while (remaining > 0) {
                const n = try file_reader.readSome(chunk[0..@min(chunk.len, remaining)]);
                if (n == 0) break;
                try self.writeAll(chunk[0..n]);
                total += n;
                remaining -= n;
            }
            return total;
        }

        pub fn write(self: *Writer, bytes: []const u8) Error!usize {
            if (self.vtable) |vt| {
                if (bytes.len == 0) return 0;
                const data = [1][]const u8{bytes};
                return try vt.drain(self, &data, 1);
            }
            try self.writeAll(bytes);
            return bytes.len;
        }

        pub fn writeByte(self: *Writer, byte: u8) Error!void {
            if (self.vtable != null) {
                const b = [1]u8{byte};
                try self.writeAll(&b);
                return;
            }
            try self.ensureCapacity(1);
            self.buffer[self.end] = byte;
            self.end += 1;
        }

        pub fn splatByteAll(self: *Writer, byte: u8, n: usize) Error!void {
            if (self.vtable != null) {
                var i: usize = 0;
                while (i < n) : (i += 1) try self.writeByte(byte);
                return;
            }
            try self.ensureCapacity(n);
            if (n > 0) @memset(self.buffer[self.end .. self.end + n], byte);
            self.end += n;
        }

        pub fn print(self: *Writer, comptime format_str: []const u8, args: anytype) Error!void {
            var tmp: [4096]u8 = undefined;
            const s = fmt.bufPrint(&tmp, format_str, args) catch return error.WriteFailed;
            try self.writeAll(s);
        }

        pub fn flush(self: *Writer) Error!void {
            if (self.vtable) |vt| {
                while (self.end > 0) {
                    const empty_slice = [1][]const u8{""};
                    _ = try vt.drain(self, &empty_slice, 1);
                }
            }
        }

        pub const Discarding = struct {
            writer: Writer,
            count: u64 = 0,

            fn drain(w: *Writer, data: []const []const u8, splat: usize) Error!usize {
                const self: *Discarding = @alignCast(@fieldParentPtr("writer", w));
                var total: usize = 0;
                for (data) |chunk| total += chunk.len;
                if (data.len > 0 and splat > 1) total += data[data.len - 1].len * (splat - 1);
                self.count += total;
                return total;
            }

            pub fn init(buffer: []u8) Discarding {
                return .{
                    .writer = .{
                        .buffer = buffer,
                        .end = 0,
                        .vtable = &.{ .drain = drain },
                    },
                    .count = 0,
                };
            }
        };

        pub const Allocating = struct {
            writer: Writer,

            pub fn init(allocator: mem.Allocator) Allocating {
                return .{
                    .writer = .{
                        .buffer = &.{},
                        .end = 0,
                        .allocator = allocator,
                    },
                };
            }

            pub fn deinit(self: *Allocating) void {
                if (self.writer.allocator) |alloc| {
                    if (self.writer.buffer.len > 0) alloc.free(self.writer.buffer);
                }
                self.writer.buffer = &.{};
                self.writer.end = 0;
            }

            pub fn written(self: Allocating) []u8 {
                return self.writer.buffer[0..self.writer.end];
            }

            pub fn toOwnedSlice(self: *Allocating) mem.Allocator.Error![]u8 {
                const alloc = self.writer.allocator orelse return error.OutOfMemory;
                const out = try alloc.dupe(u8, self.written());
                self.deinit();
                return out;
            }

            pub fn clearRetainingCapacity(self: *Allocating) void {
                self.writer.end = 0;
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
                var tmp: [4096]u8 = undefined;
                const s = fmt.bufPrint(&tmp, format_str, args) catch return error.NoSpaceLeft;
                try self.writeAll(s);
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

    pub const File = struct {
        handle: *anyopaque,

        pub const OpenFlags = fs.File.OpenFlags;
        pub const Stat = fs.File.Stat;

        pub fn stat(self: File, _: Io) !Stat {
            return (fs.File{ .handle = self.handle }).stat();
        }

        pub fn close(self: File, _: Io) void {
            _ = c.fclose(self.handle);
        }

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
                return c.fread(@ptrCast(dest.ptr), 1, dest.len, self.file.handle);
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

pub const zig = struct {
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
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zig::sema::BuildMode;
    use crate::zig::{
        CompileOptions, OutputMode, added_module, analyze_graph, collect_ast_imports, parse,
        root_graph,
    };

    /// The bundled `std` and each target's and mode's `builtin` parse.
    #[test]
    fn the_bundled_modules_parse() {
        let std = parse(BUNDLED_STD_SOURCE).expect("bundled std");
        assert!(!std.root_members.is_empty());
        for target in Target::ALL {
            for mode in [BuildMode::Debug, BuildMode::ReleaseFast] {
                for test_mode in [false, true] {
                    let base = CompileOptions::default()
                        .with_target(target)
                        .with_test_mode(test_mode)
                        .with_build_mode(mode);
                    parse(&builtin_source(&base)).expect("builtin");
                    for output in [OutputMode::Exe, OutputMode::Obj, OutputMode::DynamicLib] {
                        let opts = CompileOptions::default()
                            .with_target(target)
                            .with_test_mode(test_mode)
                            .with_build_mode(mode)
                            .with_output_mode(output);
                        parse(&upstream_builtin_source(&opts)).expect("upstream builtin");
                    }
                }
            }
        }
    }

    /// `builtin.zig_backend` names no upstream backend, and `std.lang` and
    /// its alias `std.builtin` carry the backend enum.
    #[test]
    fn the_backend_is_other_and_std_lang_names_std_builtin() {
        let src = "const std = @import(\"std\");\nconst builtin = @import(\"builtin\");\ncomptime {\n\
            if (builtin.zig_backend != .other) @compileError(\"backend\");\n\
            if (builtin.zig_backend == .stage2_llvm) @compileError(\"llvm\");\n\
            if (@intFromEnum(std.lang.CompilerBackend.stage2_c) != 3) @compileError(\"stage2_c\");\n\
            if (@intFromEnum(std.builtin.CompilerBackend.zsf_spork8) != 14) @compileError(\"spork8\");\n}";
        analyze_graph(root_graph(src).expect("parse"), &CompileOptions::default())
            .expect("zig_backend");
    }

    /// A root module reaches the bundled `std` and the `builtin` the
    /// analysis adds, and a graph that leaves `std` out does not.
    #[test]
    fn a_program_imports_the_bundled_std_and_builtin() {
        let src = "const std = @import(\"std\");\nconst builtin = @import(\"builtin\");\n\
                   export fn g() usize { return std.math.maxInt(u8) + @as(usize, @intFromBool(builtin.is_test)); }";
        let opts = CompileOptions::default();
        analyze_graph(root_graph(src).expect("parse"), &opts).expect("analyze");
        let errs = analyze_graph(
            root_graph(src).expect("parse"),
            &opts.clone().with_stdlib(false),
        );
        let errs = errs.expect_err("no std");
        assert_eq!(errs[0].message, "cannot find `@import(\"std\")`");
        let (path, source) = added_module("std", &opts).expect("std");
        assert_eq!((path, &*source), ("<std>", BUNDLED_STD_SOURCE));
        assert!(added_module("std", &opts.clone().with_stdlib(false)).is_none());
        let quotients = "const std = @import(\"std\");\ncomptime {\n\
            if ((std.math.divCeil(i32, 7, -2) catch unreachable) != -3) @compileError(\"7 / -2\");\n\
            if ((std.math.divCeil(i32, -7, 2) catch unreachable) != -3) @compileError(\"-7 / 2\");\n\
            if ((std.math.divCeil(u32, 7, 2) catch unreachable) != 4) @compileError(\"7 / 2\");\n}";
        analyze_graph(root_graph(quotients).expect("parse"), &opts).expect("divCeil rounds up");
        let (imports, embeds) = collect_ast_imports(&parse(src).expect("parse"));
        assert_eq!(
            (imports, embeds),
            (alloc::vec!["std".into(), "builtin".into()], alloc::vec![])
        );
    }
}
