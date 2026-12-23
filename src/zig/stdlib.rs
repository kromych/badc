//! Bundled Zig `@import("builtin")` generator and pure-Zig `std` library.

use alloc::format;
use alloc::string::String;

use crate::c5::target::Target;

/// Zig's compiler-rt routines the transcendental builtins call on `f80`
/// and `f128` operands.
pub const COMPILER_RT_SOURCE: &str = include_str!("compiler_rt.zig");

/// Generate the `@import("builtin")` module source for the options' target
/// and CPU.
pub fn builtin_source(opts: &super::CompileOptions) -> String {
    let (target, test_mode, mode) = (opts.target, opts.test_mode, opts.build_mode);
    let os_tag = match target {
        Target::MacOSAarch64 => "macos",
        Target::LinuxX64 | Target::LinuxAarch64 => "linux",
        Target::WindowsX64 | Target::WindowsAarch64 => "windows",
        Target::Wasm32 | Target::Wasm64 => "freestanding",
        Target::Wasm32Wasi | Target::Wasm64Wasi => "wasi",
    };
    let arch_tag = match target {
        Target::MacOSAarch64 | Target::LinuxAarch64 | Target::WindowsAarch64 => "aarch64",
        Target::LinuxX64 | Target::WindowsX64 => "x86_64",
        Target::Wasm32 | Target::Wasm32Wasi => "wasm32",
        Target::Wasm64 | Target::Wasm64Wasi => "wasm64",
    };
    let abi_tag = match target {
        Target::MacOSAarch64 | Target::Wasm32 | Target::Wasm64 => "none",
        Target::LinuxX64 | Target::LinuxAarch64 => "gnu",
        Target::WindowsX64 | Target::WindowsAarch64 => "msvc",
        Target::Wasm32Wasi | Target::Wasm64Wasi => "musl",
    };
    let mode_name = mode.tag_name();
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
    let link_libc = if !target.is_wasm() || target.is_wasi() {
        "true"
    } else {
        "false"
    };
    let test_fns = if test_mode {
        "pub var test_functions: []const @import(\"std\").builtin.TestFn = &.{};\n"
    } else {
        ""
    };

    format!(
        r#"
pub const Endian = enum {{ big, little }};
pub const Optimize = enum {{
    debug, safe, fast, small,
    pub const Debug: @This() = .debug;
    pub const ReleaseSafe: @This() = .safe;
    pub const ReleaseFast: @This() = .fast;
    pub const ReleaseSmall: @This() = .small;
}};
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
    ints: [{n_words}]u64,

    pub const Index = u{index_bits};
    pub const empty: CpuFeatureSet = .{{ .ints = @splat(0) }};

    pub fn isEmpty(set: CpuFeatureSet) bool {{
        for (set.ints) |x| if (x != 0) return false;
        return true;
    }}
    pub fn isEnabled(set: CpuFeatureSet, arch_feature_index: Index) bool {{
        return set.ints[arch_feature_index / 64] & (@as(u64, 1) << @intCast(arch_feature_index % 64)) != 0;
    }}
    pub fn addFeature(set: *CpuFeatureSet, arch_feature_index: Index) void {{
        set.ints[arch_feature_index / 64] |= @as(u64, 1) << @intCast(arch_feature_index % 64);
    }}
    pub fn removeFeature(set: *CpuFeatureSet, arch_feature_index: Index) void {{
        set.ints[arch_feature_index / 64] &= ~(@as(u64, 1) << @intCast(arch_feature_index % 64));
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
pub const mode: Optimize = .{mode_name};
pub const is_test: bool = {is_test};
{test_fns}pub const single_threaded: bool = true;
pub const link_libc: bool = {link_libc};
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
        Target::Wasm32 => ("wasm32", "freestanding", "none", "wasm"),
        Target::Wasm32Wasi => ("wasm32", "wasi", "musl", "wasm"),
        Target::Wasm64 => ("wasm64", "freestanding", "none", "wasm"),
        Target::Wasm64Wasi => ("wasm64", "wasi", "musl", "wasm"),
    };
    let mode_name = opts.build_mode.tag_name();
    let link_libc = if !target.is_wasm() || target.is_wasi() {
        "true"
    } else {
        "false"
    };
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
pub const link_libc = {link_libc};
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
            .x86_64 => if (_builtin.os.tag == .windows) .{ .x86_64_win = .{} } else .{ .x86_64_sysv = .{} },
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

/// Writes `bytes` to the file descriptor `fd` as they are. The C runtime of
/// Windows writes descriptors 0 to 2 in text mode, turning each `\n` into
/// `\r\n`; Zig writes through the file's handle with `WriteFile`, as this does.
fn writeFd(fd: c_int, bytes: []const u8) void {
    if (_builtin.os.tag == .freestanding) {
        return;
    } else if (_builtin.os.tag == .windows) {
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

    // Zig's `SafetyLock` as it is without runtime safety: it checks nothing.
    pub const SafetyLock = struct {
        state: State = .unknown,

        pub const State = enum { unknown };

        pub fn lock(l: *SafetyLock) void { _ = l; }
        pub fn unlock(l: *SafetyLock) void { _ = l; }
        pub fn lockShared(l: *SafetyLock) void { _ = l; }
        pub fn unlockShared(l: *SafetyLock) void { _ = l; }
        pub fn assertUnlocked(l: SafetyLock) void { _ = l; }
        pub fn assertLocked(l: SafetyLock) void { _ = l; }
        pub fn assertLockedShared(l: SafetyLock) void { _ = l; }
    };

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
        if (_builtin.os.tag == .freestanding) {
            @trap();
        }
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
            return @as(usize, 1) << @intCast(@intFromEnum(self));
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

    pub inline fn floatExponentBits(comptime T: type) comptime_int {
        return switch (@typeInfo(T).float.bits) {
            16 => 5,
            32 => 8,
            64 => 11,
            80 => 15,
            128 => 15,
            else => @compileError("unknown floating point type " ++ @typeName(T)),
        };
    }

    pub inline fn floatMantissaBits(comptime T: type) comptime_int {
        return switch (@typeInfo(T).float.bits) {
            16 => 10,
            32 => 23,
            64 => 52,
            80 => 64,
            128 => 112,
            else => @compileError("unknown floating point type " ++ @typeName(T)),
        };
    }

    /// `MANT_DIG - 1`: `f80` stores its integer bit.
    pub inline fn floatFractionalBits(comptime T: type) comptime_int {
        return switch (@typeInfo(T).float.bits) {
            16 => 10,
            32 => 23,
            64 => 52,
            80 => 63,
            128 => 112,
            else => @compileError("unknown floating point type " ++ @typeName(T)),
        };
    }

    pub inline fn floatExponentMin(comptime T: type) comptime_int {
        return -floatExponentMax(T) + 1;
    }

    pub inline fn floatExponentMax(comptime T: type) comptime_int {
        return (1 << (floatExponentBits(T) - 1)) - 1;
    }

    /// `a` shifted left by `shift_amt`, or right by its magnitude when it
    /// is negative; a shift by the width or more leaves 0 or the sign.
    pub fn shl(comptime T: type, a: T, shift_amt: anytype) T {
        const abs_shift_amt = @abs(shift_amt);
        if (abs_shift_amt >= @typeInfo(T).int.bits) {
            if (@typeInfo(T).int.signedness == .unsigned or shift_amt >= 0) return 0;
            return a >> (@typeInfo(T).int.bits - 1);
        }
        const casted: Log2Int(T) = @intCast(abs_shift_amt);
        return if (shift_amt >= 0) a << casted else a >> casted;
    }

    /// `a` shifted right by `shift_amt`, or left by its magnitude when it
    /// is negative, as `shl`.
    pub fn shr(comptime T: type, a: T, shift_amt: anytype) T {
        const abs_shift_amt = @abs(shift_amt);
        if (abs_shift_amt >= @typeInfo(T).int.bits) {
            if (@typeInfo(T).int.signedness == .unsigned or shift_amt < 0) return 0;
            return a >> (@typeInfo(T).int.bits - 1);
        }
        const casted: Log2Int(T) = @intCast(abs_shift_amt);
        return if (shift_amt < 0) a << casted else a >> casted;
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

    pub fn copysign(magnitude: anytype, sgn: anytype) @TypeOf(magnitude) {
        const T = @TypeOf(magnitude);
        if (T == f32) return c.copysignf(magnitude, sgn);
        return c.copysign(magnitude, sgn);
    }

    pub fn signbit(x: anytype) bool {
        return switch (@typeInfo(@TypeOf(x))) {
            .int, .comptime_int => x,
            .float => |float| @as(@Int(.signed, float.bits), @bitCast(x)),
            .comptime_float => @as(i128, @bitCast(@as(f128, x))),
            else => @compileError("std.math.signbit does not support " ++ @typeName(@TypeOf(x))),
        } < 0;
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
        if (@typeInfo(T) != .float) {
            @compileError("Cannot parse a float into a non-floating point type.");
        }
        if (s.len == 0) return error.InvalidCharacter;
        const pf = parse_float;
        var i: usize = 0;
        const negative = s[i] == '-';
        if (s[i] == '-' or s[i] == '+') i += 1;
        if (s.len == i) return error.InvalidCharacter;
        const n = pf.parse.parseNumber(T, s[i..], negative) orelse {
            return pf.parse.parseInfOrNan(T, s[i..], negative) orelse error.InvalidCharacter;
        };
        if (n.hex) return pf.convert_hex.convertHex(T, n);
        if (pf.convert_fast.convertFast(T, n)) |f| return f;
        if (T == f16 or T == f32 or T == f64) {
            // With truncated digits, `mantissa + 1` must round the same.
            if (pf.convert_eisel_lemire.convertEiselLemire(T, n.exponent, n.mantissa)) |bf| {
                if (!n.many_digits) return bf.toFloat(T, n.negative);
                if (pf.convert_eisel_lemire.convertEiselLemire(T, n.exponent, n.mantissa + 1)) |bf2| {
                    if (bf.eql(bf2)) return bf.toFloat(T, n.negative);
                }
            }
        }
        return pf.convert_slow.convertSlow(T, s[i..]).toFloat(T, negative);
    }

    /// Zig's `std/fmt/parse_float`: a namespace per file, the decimal fast
    /// path, Eisel-Lemire, the big-decimal fallback, and hex floats.
    const parse_float = struct {
        const common = struct {
            /// `f * 2^e`, `e` biased.
            pub fn BiasedFp(comptime T: type) type {
                const MantissaT = mantissaType(T);
                return struct {
                    const Self = @This();

                    f: MantissaT,
                    e: i32,

                    pub fn zero() Self {
                        return .{ .f = 0, .e = 0 };
                    }

                    pub fn zeroPow2(e: i32) Self {
                        return .{ .f = 0, .e = e };
                    }

                    pub fn inf(comptime FloatT: type) Self {
                        const e = (1 << math.floatExponentBits(FloatT)) - 1;
                        return switch (FloatT) {
                            f80 => .{ .f = 0x8000000000000000, .e = e },
                            else => .{ .f = 0, .e = e },
                        };
                    }

                    pub fn eql(self: Self, other: Self) bool {
                        return self.f == other.f and self.e == other.e;
                    }

                    pub fn toFloat(self: Self, comptime FloatT: type, negative: bool) FloatT {
                        var word = self.f;
                        word |= @as(MantissaT, @intCast(self.e)) << math.floatMantissaBits(FloatT);
                        var f = floatFromUnsigned(FloatT, MantissaT, word);
                        if (negative) f = -f;
                        return f;
                    }
                };
            }

            pub fn floatFromUnsigned(comptime T: type, comptime MantissaT: type, v: MantissaT) T {
                return switch (T) {
                    f16 => @as(f16, @bitCast(@as(u16, @truncate(v)))),
                    f32 => @as(f32, @bitCast(@as(u32, @truncate(v)))),
                    f64 => @as(f64, @bitCast(@as(u64, @truncate(v)))),
                    f80 => @as(f80, @bitCast(@as(u80, @truncate(v)))),
                    f128 => @as(f128, @bitCast(v)),
                    else => unreachable,
                };
            }

            pub fn Number(comptime T: type) type {
                return struct {
                    exponent: i64,
                    mantissa: mantissaType(T),
                    negative: bool,
                    /// More than `max_mantissa_digits` digits.
                    many_digits: bool,
                    hex: bool,
                };
            }

            /// Whether 8 bytes are all decimal digits, in any byte order.
            pub fn isEightDigits(v: u64) bool {
                const a = v +% 0x4646_4646_4646_4646;
                const b = v -% 0x3030_3030_3030_3030;
                return ((a | b) & 0x8080_8080_8080_8080) == 0;
            }

            pub fn isDigit(ch: u8, comptime base: u8) bool {
                debug.assert(base == 10 or base == 16);
                return if (base == 10)
                    '0' <= ch and ch <= '9'
                else
                    '0' <= ch and ch <= '9' or 'a' <= ch and ch <= 'f' or 'A' <= ch and ch <= 'F';
            }

            pub fn mantissaType(comptime T: type) type {
                return switch (T) {
                    f16, f32, f64 => u64,
                    f80, f128 => u128,
                    else => unreachable,
                };
            }
        };

        const FloatInfo = struct {
            const Self = @This();

            min_exponent_fast_path: comptime_int,
            max_exponent_fast_path: comptime_int,
            max_exponent_fast_path_disguised: comptime_int,
            max_mantissa_fast_path: comptime_int,
            smallest_power_of_ten: comptime_int,
            largest_power_of_ten: comptime_int,
            mantissa_explicit_bits: comptime_int,
            minimum_exponent: comptime_int,
            min_exponent_round_to_even: comptime_int,
            max_exponent_round_to_even: comptime_int,
            infinite_power: comptime_int,

            pub fn from(comptime T: type) Self {
                return switch (T) {
                    f16 => .{
                        .min_exponent_fast_path = -4,
                        .max_exponent_fast_path = 4,
                        .max_exponent_fast_path_disguised = 7,
                        .max_mantissa_fast_path = 2 << math.floatMantissaBits(T),
                        .mantissa_explicit_bits = math.floatFractionalBits(T),
                        .infinite_power = 0x1f,
                        .smallest_power_of_ten = -26,
                        .largest_power_of_ten = 4,
                        .minimum_exponent = -15,
                        .min_exponent_round_to_even = -22,
                        .max_exponent_round_to_even = 5,
                    },
                    f32 => .{
                        .min_exponent_fast_path = -10,
                        .max_exponent_fast_path = 10,
                        .max_exponent_fast_path_disguised = 17,
                        .max_mantissa_fast_path = 2 << math.floatMantissaBits(T),
                        .mantissa_explicit_bits = math.floatFractionalBits(T),
                        .infinite_power = 0xff,
                        .smallest_power_of_ten = -65,
                        .largest_power_of_ten = 38,
                        .minimum_exponent = -127,
                        .min_exponent_round_to_even = -17,
                        .max_exponent_round_to_even = 10,
                    },
                    f64 => .{
                        .min_exponent_fast_path = -22,
                        .max_exponent_fast_path = 22,
                        .max_exponent_fast_path_disguised = 37,
                        .max_mantissa_fast_path = 2 << math.floatMantissaBits(T),
                        .mantissa_explicit_bits = math.floatMantissaBits(T),
                        .infinite_power = 0x7ff,
                        .smallest_power_of_ten = -342,
                        .largest_power_of_ten = 308,
                        .minimum_exponent = -1023,
                        .min_exponent_round_to_even = -4,
                        .max_exponent_round_to_even = 23,
                    },
                    f80 => .{
                        .min_exponent_fast_path = -27,
                        .max_exponent_fast_path = 27,
                        .max_exponent_fast_path_disguised = 46,
                        .max_mantissa_fast_path = 2 << math.floatMantissaBits(T),
                        .mantissa_explicit_bits = math.floatFractionalBits(T),
                        .infinite_power = 0x7fff,
                        .smallest_power_of_ten = -4966,
                        .largest_power_of_ten = 4932,
                        .minimum_exponent = -16382,
                        .min_exponent_round_to_even = -6,
                        .max_exponent_round_to_even = 28,
                    },
                    f128 => .{
                        .min_exponent_fast_path = -48,
                        .max_exponent_fast_path = 48,
                        .max_exponent_fast_path_disguised = 82,
                        .max_mantissa_fast_path = 2 << math.floatMantissaBits(T),
                        .mantissa_explicit_bits = math.floatFractionalBits(T),
                        .infinite_power = 0x7fff,
                        .smallest_power_of_ten = -4966,
                        .largest_power_of_ten = 4932,
                        .minimum_exponent = -16382,
                        .min_exponent_round_to_even = -6,
                        .max_exponent_round_to_even = 49,
                    },
                    else => unreachable,
                };
            }
        };

        /// A byte slice read with `_` digit separators skipped.
        const FloatStream = struct {
            slice: []const u8,
            offset: usize,
            underscore_count: usize,

            pub fn init(s: []const u8) FloatStream {
                return .{ .slice = s, .offset = 0, .underscore_count = 0 };
            }

            /// The offset, not counting underscores.
            pub fn offsetTrue(self: FloatStream) usize {
                return self.offset - self.underscore_count;
            }

            pub fn reset(self: *FloatStream) void {
                self.offset = 0;
                self.underscore_count = 0;
            }

            pub fn len(self: FloatStream) usize {
                if (self.offset > self.slice.len) return 0;
                return self.slice.len - self.offset;
            }

            pub fn hasLen(self: FloatStream, n: usize) bool {
                return self.offset + n <= self.slice.len;
            }

            pub fn firstUnchecked(self: FloatStream) u8 {
                return self.slice[self.offset];
            }

            pub fn first(self: FloatStream) ?u8 {
                return if (self.hasLen(1)) self.firstUnchecked() else null;
            }

            pub fn isEmpty(self: FloatStream) bool {
                return !self.hasLen(1);
            }

            pub fn firstIs(self: FloatStream, comptime cs: []const u8) bool {
                if (self.first()) |ok| {
                    inline for (cs) |ch| if (ok == ch) return true;
                }
                return false;
            }

            pub fn firstIsLower(self: FloatStream, comptime cs: []const u8) bool {
                if (self.first()) |ok| {
                    inline for (cs) |ch| if (ok | 0x20 == ch) return true;
                }
                return false;
            }

            pub fn firstIsDigit(self: FloatStream, comptime base: u8) bool {
                comptime debug.assert(base == 10 or base == 16);
                if (self.first()) |ok| return common.isDigit(ok, base);
                return false;
            }

            pub fn advance(self: *FloatStream, n: usize) void {
                self.offset += n;
            }

            pub fn skipChars(self: *FloatStream, comptime cs: []const u8) void {
                while (self.firstIs(cs)) : (self.advance(1)) {}
            }

            pub fn readU64Unchecked(self: FloatStream) u64 {
                return mem.readInt(u64, self.slice[self.offset..][0..8], .little);
            }

            pub fn readU64(self: FloatStream) ?u64 {
                if (self.hasLen(8)) return self.readU64Unchecked();
                return null;
            }

            pub fn atUnchecked(self: *FloatStream, i: usize) u8 {
                return self.slice[self.offset + i];
            }

            pub fn scanDigit(self: *FloatStream, comptime base: u8) ?u8 {
                comptime debug.assert(base == 10 or base == 16);
                retry: while (true) {
                    if (self.first()) |ok| {
                        if ('0' <= ok and ok <= '9') {
                            self.advance(1);
                            return ok - '0';
                        } else if (base == 16 and 'a' <= ok and ok <= 'f') {
                            self.advance(1);
                            return ok - 'a' + 10;
                        } else if (base == 16 and 'A' <= ok and ok <= 'F') {
                            self.advance(1);
                            return ok - 'A' + 10;
                        } else if (ok == '_') {
                            self.advance(1);
                            self.underscore_count += 1;
                            continue :retry;
                        }
                    }
                    return null;
                }
            }
        };

        const parse = struct {
            const Number = common.Number;

            /// 8 digits loaded little-endian, in three multiplications.
            fn parse8Digits(v_: u64) u64 {
                var v = v_;
                const mask = 0x0000_00ff_0000_00ff;
                const mul1 = 0x000f_4240_0000_0064;
                const mul2 = 0x0000_2710_0000_0001;
                v -= 0x3030_3030_3030_3030;
                v = (v * 10) + (v >> 8);
                const v1 = (v & mask) *% mul1;
                const v2 = ((v >> 16) & mask) *% mul2;
                return @as(u64, @as(u32, @truncate((v1 +% v2) >> 32)));
            }

            fn tryParseDigits(comptime T: type, stream: *FloatStream, x: *T, comptime base: u8) void {
                if (base == 10) {
                    while (stream.hasLen(8)) {
                        const v = stream.readU64Unchecked();
                        if (!common.isEightDigits(v)) break;
                        x.* = x.* *% 1_0000_0000 +% parse8Digits(v);
                        stream.advance(8);
                    }
                }
                while (stream.scanDigit(base)) |digit| {
                    x.* *%= base;
                    x.* +%= digit;
                }
            }

            fn min_n_digit_int(comptime T: type, digit_count: usize) T {
                var n: T = 1;
                var i: usize = 1;
                while (i < digit_count) : (i += 1) n *= 10;
                return n;
            }

            fn tryParseNDigits(comptime T: type, stream: *FloatStream, x: *T, comptime base: u8, comptime n: usize) void {
                while (x.* < min_n_digit_int(T, n)) {
                    if (stream.scanDigit(base)) |digit| {
                        x.* *%= base;
                        x.* +%= digit;
                    } else {
                        break;
                    }
                }
            }

            fn parseScientific(stream: *FloatStream) ?i64 {
                var exponent: i64 = 0;
                var negative = false;
                if (stream.first()) |ch| {
                    negative = ch == '-';
                    if (ch == '-' or ch == '+') stream.advance(1);
                }
                if (stream.firstIsDigit(10)) {
                    while (stream.scanDigit(10)) |digit| {
                        // Saturates well before overflow.
                        if (exponent < 0x1000_0000) exponent = 10 * exponent + digit;
                    }
                    return if (negative) -exponent else exponent;
                }
                return null;
            }

            const ParseInfo = struct {
                base: u8,
                max_mantissa_digits: usize,
                exp_char_lower: u8,
            };

            fn parsePartialNumberBase(comptime T: type, stream: *FloatStream, negative: bool, n: *usize, comptime info: ParseInfo) ?Number(T) {
                debug.assert(info.base == 10 or info.base == 16);
                const MantissaT = common.mantissaType(T);

                var mantissa: MantissaT = 0;
                tryParseDigits(MantissaT, stream, &mantissa, info.base);
                const int_end = stream.offsetTrue();
                var n_digits = @as(isize, @intCast(stream.offsetTrue()));

                var exponent: i64 = 0;
                if (stream.firstIs(".")) {
                    stream.advance(1);
                    const marker = stream.offsetTrue();
                    tryParseDigits(MantissaT, stream, &mantissa, info.base);
                    const n_after_dot = stream.offsetTrue() - marker;
                    exponent = -@as(i64, @intCast(n_after_dot));
                    n_digits += @as(isize, @intCast(n_after_dot));
                }
                if (info.base == 16) exponent *= 4;
                if (n_digits == 0) return null;

                var exp_number: i64 = 0;
                if (stream.firstIsLower(&.{info.exp_char_lower})) {
                    stream.advance(1);
                    exp_number = parseScientific(stream) orelse return null;
                    exponent += exp_number;
                }

                const len = stream.offset;
                n.* += len;
                if (stream.underscore_count > 0 and !validUnderscores(stream.slice, info.base)) return null;

                if (n_digits <= info.max_mantissa_digits) {
                    return Number(T){
                        .exponent = exponent,
                        .mantissa = mantissa,
                        .negative = negative,
                        .many_digits = false,
                        .hex = info.base == 16,
                    };
                }

                n_digits -= info.max_mantissa_digits;
                var many_digits = false;
                stream.reset();
                while (stream.firstIs("0._")) {
                    // '0' is '.' + 2.
                    const next = stream.firstUnchecked();
                    if (next != '_') {
                        n_digits -= @as(isize, @intCast(next -| ('0' - 1)));
                    } else {
                        stream.underscore_count += 1;
                    }
                    stream.advance(1);
                }
                if (n_digits > 0) {
                    // More significant digits than the mantissa holds: keep the leading ones.
                    many_digits = true;
                    mantissa = 0;
                    stream.reset();
                    tryParseNDigits(MantissaT, stream, &mantissa, info.base, info.max_mantissa_digits);
                    exponent = blk: {
                        if (mantissa >= min_n_digit_int(MantissaT, info.max_mantissa_digits)) {
                            break :blk @as(i64, @intCast(int_end)) - @as(i64, @intCast(stream.offsetTrue()));
                        } else {
                            // The integral digits are fewer, so a '.' and a fractional digit follow.
                            stream.advance(1);
                            const marker = stream.offsetTrue();
                            tryParseNDigits(MantissaT, stream, &mantissa, info.base, info.max_mantissa_digits);
                            break :blk @as(i64, @intCast(marker)) - @as(i64, @intCast(stream.offsetTrue()));
                        }
                    };
                    if (info.base == 16) exponent *= 4;
                    exponent += exp_number;
                }

                return Number(T){
                    .exponent = exponent,
                    .mantissa = mantissa,
                    .negative = negative,
                    .many_digits = many_digits,
                    .hex = info.base == 16,
                };
            }

            fn parsePartialNumber(comptime T: type, s: []const u8, negative: bool, n: *usize) ?Number(T) {
                debug.assert(s.len != 0);
                const MantissaT = common.mantissaType(T);
                n.* = 0;
                if (s.len >= 2 and s[0] == '0' and ascii.toLower(s[1]) == 'x') {
                    var stream = FloatStream.init(s[2..]);
                    n.* += 2;
                    return parsePartialNumberBase(T, &stream, negative, n, .{
                        .base = 16,
                        .max_mantissa_digits = if (MantissaT == u64) 16 else 32,
                        .exp_char_lower = 'p',
                    });
                } else {
                    var stream = FloatStream.init(s);
                    return parsePartialNumberBase(T, &stream, negative, n, .{
                        .base = 10,
                        .max_mantissa_digits = if (MantissaT == u64) 19 else 38,
                        .exp_char_lower = 'e',
                    });
                }
            }

            pub fn parseNumber(comptime T: type, s: []const u8, negative: bool) ?Number(T) {
                var consumed: usize = 0;
                if (parsePartialNumber(T, s, negative, &consumed)) |number| {
                    if (s.len == consumed) return number;
                }
                return null;
            }

            fn parsePartialInfOrNan(comptime T: type, s: []const u8, negative: bool, n: *usize) ?T {
                if (ascii.startsWithIgnoreCase(s, "inf")) {
                    n.* = 3;
                    if (ascii.startsWithIgnoreCase(s[3..], "inity")) n.* = 8;
                    return if (!negative) math.inf(T) else -math.inf(T);
                }
                if (ascii.startsWithIgnoreCase(s, "nan")) {
                    n.* = 3;
                    return math.nan(T);
                }
                return null;
            }

            pub fn parseInfOrNan(comptime T: type, s: []const u8, negative: bool) ?T {
                var consumed: usize = 0;
                if (parsePartialInfOrNan(T, s, negative, &consumed)) |special| {
                    if (s.len == consumed) return special;
                }
                return null;
            }

            /// Each `_` stands between two digits.
            pub fn validUnderscores(s: []const u8, comptime base: u8) bool {
                var i: usize = 0;
                while (i < s.len) : (i += 1) {
                    if (s[i] == '_') {
                        if (i == 0 or i + 1 == s.len) return false;
                        if (!common.isDigit(s[i - 1], base) or !common.isDigit(s[i + 1], base)) return false;
                        i += 1;
                    }
                }
                return true;
            }
        };

        /// Exact when the mantissa and the power of ten are exact in `T`,
        /// or a power of ten moves into the mantissa ("disguised").
        const convert_fast = struct {
            const Number = common.Number;

            fn isFastPath(comptime T: type, n: Number(T)) bool {
                const info = FloatInfo.from(T);
                return info.min_exponent_fast_path <= n.exponent and
                    n.exponent <= info.max_exponent_fast_path_disguised and
                    n.mantissa <= info.max_mantissa_fast_path and
                    !n.many_digits;
            }

            fn fastPow10(comptime T: type, i: usize) T {
                return switch (T) {
                    f16 => ([8]f16{
                        1e0, 1e1, 1e2, 1e3, 1e4, 0, 0, 0,
                    })[i & 7],
                    f32 => ([16]f32{
                        1e0, 1e1, 1e2,  1e3, 1e4, 1e5, 1e6, 1e7,
                        1e8, 1e9, 1e10, 0,   0,   0,   0,   0,
                    })[i & 15],
                    f64 => ([32]f64{
                        1e0,  1e1,  1e2,  1e3,  1e4,  1e5,  1e6,  1e7,
                        1e8,  1e9,  1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
                        1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22, 0,
                        0,    0,    0,    0,    0,    0,    0,    0,
                    })[i & 31],
                    f80 => ([32]f80{
                        1e0,  1e1,  1e2,  1e3,  1e4,  1e5,  1e6,  1e7,
                        1e8,  1e9,  1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
                        1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22, 1e23,
                        1e24, 1e25, 1e26, 1e27, 0,    0,    0,    0,
                    })[i & 31],
                    f128 => ([64]f128{
                        1e0,  1e1,  1e2,  1e3,  1e4,  1e5,  1e6,  1e7,
                        1e8,  1e9,  1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
                        1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22, 1e23,
                        1e24, 1e25, 1e26, 1e27, 1e28, 1e29, 1e30, 1e31,
                        1e32, 1e33, 1e34, 1e35, 1e36, 1e37, 1e38, 1e39,
                        1e40, 1e41, 1e42, 1e43, 1e44, 1e45, 1e46, 1e47,
                        1e48, 0,    0,    0,    0,    0,    0,    0,
                        0,    0,    0,    0,    0,    0,    0,    0,
                    })[i & 63],
                    else => unreachable,
                };
            }

            fn fastIntPow10(comptime T: type, i: usize) T {
                return switch (T) {
                    u64 => ([16]u64{
                        1,             10,             100,             1000,
                        10000,         100000,         1000000,         10000000,
                        100000000,     1000000000,     10000000000,     100000000000,
                        1000000000000, 10000000000000, 100000000000000, 1000000000000000,
                    })[i],
                    u128 => ([35]u128{
                        1,                                   10,
                        100,                                 1000,
                        10000,                               100000,
                        1000000,                             10000000,
                        100000000,                           1000000000,
                        10000000000,                         100000000000,
                        1000000000000,                       10000000000000,
                        100000000000000,                     1000000000000000,
                        10000000000000000,                   100000000000000000,
                        1000000000000000000,                 10000000000000000000,
                        100000000000000000000,               1000000000000000000000,
                        10000000000000000000000,             100000000000000000000000,
                        1000000000000000000000000,           10000000000000000000000000,
                        100000000000000000000000000,         1000000000000000000000000000,
                        10000000000000000000000000000,       100000000000000000000000000000,
                        1000000000000000000000000000000,     10000000000000000000000000000000,
                        100000000000000000000000000000000,   1000000000000000000000000000000000,
                        10000000000000000000000000000000000,
                    })[i],
                    else => unreachable,
                };
            }

            pub fn convertFast(comptime T: type, n: Number(T)) ?T {
                const MantissaT = common.mantissaType(T);
                if (!isFastPath(T, n)) return null;
                const info = FloatInfo.from(T);
                var value: T = 0;
                if (n.exponent <= info.max_exponent_fast_path) {
                    value = @as(T, @floatFromInt(n.mantissa));
                    value = if (n.exponent < 0)
                        value / fastPow10(T, @as(usize, @intCast(-n.exponent)))
                    else
                        value * fastPow10(T, @as(usize, @intCast(n.exponent)));
                } else {
                    const shift = n.exponent - info.max_exponent_fast_path;
                    const mantissa = math.mul(MantissaT, n.mantissa, fastIntPow10(MantissaT, @as(usize, @intCast(shift)))) catch return null;
                    if (mantissa > info.max_mantissa_fast_path) return null;
                    value = @as(T, @floatFromInt(mantissa)) * fastPow10(T, info.max_exponent_fast_path);
                }
                if (n.negative) value = -value;
                return value;
            }
        };

        /// Lemire, "Number Parsing at a Gigabyte per Second", sections 5 and
        /// 6: `w * 10^q` from a 128-bit product with `5^q`, or null on a
        /// near-halfway product.
        const convert_eisel_lemire = struct {
            const BiasedFp = common.BiasedFp;

            pub fn convertEiselLemire(comptime T: type, q: i64, w_: u64) ?BiasedFp(f64) {
                debug.assert(T == f16 or T == f32 or T == f64);
                var w = w_;
                const float_info = FloatInfo.from(T);

                if (w == 0 or q < float_info.smallest_power_of_ten) {
                    return BiasedFp(f64).zero();
                } else if (q > float_info.largest_power_of_ten) {
                    return BiasedFp(f64).inf(T);
                }

                const lz = @clz(@as(u64, @bitCast(w)));
                w = math.shl(u64, w, lz);

                const r = computeProductApprox(q, w, float_info.mantissa_explicit_bits + 3);
                if (r.lo == 0xffff_ffff_ffff_ffff) {
                    // Adding 1 may carry past the halfway point; only exact for these `q`.
                    const inside_safe_exponent = q >= -27 and q <= 55;
                    if (!inside_safe_exponent) return null;
                }

                const upper_bit = @as(i32, @intCast(r.hi >> 63));
                var mantissa = math.shr(u64, r.hi, upper_bit + 64 - @as(i32, @intCast(float_info.mantissa_explicit_bits)) - 3);
                var power2 = power(@as(i32, @intCast(q))) + upper_bit - @as(i32, @intCast(lz)) - float_info.minimum_exponent;
                if (power2 <= 0) {
                    if (-power2 + 1 >= 64) return BiasedFp(f64).zero();
                    // Subnormal.
                    mantissa = math.shr(u64, mantissa, -power2 + 1);
                    mantissa += mantissa & 1;
                    mantissa >>= 1;
                    power2 = @intFromBool(mantissa >= (1 << float_info.mantissa_explicit_bits));
                    return BiasedFp(f64){ .f = mantissa, .e = power2 };
                }

                // Exactly halfway with an even result: do not round up.
                if (r.lo <= 1 and
                    q >= float_info.min_exponent_round_to_even and
                    q <= float_info.max_exponent_round_to_even and
                    mantissa & 3 == 1 and
                    math.shl(u64, mantissa, (upper_bit + 64 - @as(i32, @intCast(float_info.mantissa_explicit_bits)) - 3)) == r.hi)
                {
                    mantissa &= ~@as(u64, 1);
                }

                mantissa += mantissa & 1;
                mantissa >>= 1;
                if (mantissa >= 2 << float_info.mantissa_explicit_bits) {
                    // The rounding carried into the next binade.
                    mantissa = 1 << float_info.mantissa_explicit_bits;
                    power2 += 1;
                }

                mantissa &= ~(@as(u64, 1) << float_info.mantissa_explicit_bits);
                if (power2 >= float_info.infinite_power) return BiasedFp(f64).inf(T);
                return BiasedFp(f64){ .f = mantissa, .e = power2 };
            }

            /// `floor(q * log2(10)) + 63` from 217706 / 2^16.
            fn power(q: i32) i32 {
                return ((q *% (152170 + 65536)) >> 16) + 63;
            }

            const U128 = struct {
                lo: u64,
                hi: u64,

                pub fn new(lo: u64, hi: u64) U128 {
                    return .{ .lo = lo, .hi = hi };
                }

                pub fn mul(a: u64, b: u64) U128 {
                    const x = @as(u128, a) * b;
                    return .{
                        .hi = @as(u64, @truncate(x >> 64)),
                        .lo = @as(u64, @truncate(x)),
                    };
                }
            };

            /// `w * 5^q` to `precision` bits; a second product refines the
            /// low word when the first leaves it ambiguous.
            fn computeProductApprox(q: i64, w: u64, comptime precision: usize) U128 {
                debug.assert(q >= eisel_lemire_smallest_power_of_five);
                debug.assert(q <= eisel_lemire_largest_power_of_five);
                debug.assert(precision <= 64);

                const mask = if (precision < 64)
                    0xffff_ffff_ffff_ffff >> precision
                else
                    0xffff_ffff_ffff_ffff;

                const index = @as(usize, @intCast(q - @as(i64, @intCast(eisel_lemire_smallest_power_of_five))));
                const pow5 = eisel_lemire_table_powers_of_five_128[index];

                var first = U128.mul(w, pow5.lo);
                if (first.hi & mask == mask) {
                    const second = U128.mul(w, pow5.hi);
                    first.lo +%= second.hi;
                    if (second.hi > first.lo) first.hi += 1;
                }
                return .{ .lo = first.lo, .hi = first.hi };
            }

            const eisel_lemire_smallest_power_of_five = -342;
            const eisel_lemire_largest_power_of_five = 308;
            /// `5^q` for each `q` in the range above, normalized to 128 bits:
            /// `lo` holds the high word.
            const eisel_lemire_table_powers_of_five_128 = [_]U128{
                U128.new(0xeef453d6923bd65a, 0x113faa2906a13b3f), U128.new(0x9558b4661b6565f8, 0x4ac7ca59a424c507),
                U128.new(0xbaaee17fa23ebf76, 0x5d79bcf00d2df649), U128.new(0xe95a99df8ace6f53, 0xf4d82c2c107973dc),
                U128.new(0x91d8a02bb6c10594, 0x79071b9b8a4be869), U128.new(0xb64ec836a47146f9, 0x9748e2826cdee284),
                U128.new(0xe3e27a444d8d98b7, 0xfd1b1b2308169b25), U128.new(0x8e6d8c6ab0787f72, 0xfe30f0f5e50e20f7),
                U128.new(0xb208ef855c969f4f, 0xbdbd2d335e51a935), U128.new(0xde8b2b66b3bc4723, 0xad2c788035e61382),
                U128.new(0x8b16fb203055ac76, 0x4c3bcb5021afcc31), U128.new(0xaddcb9e83c6b1793, 0xdf4abe242a1bbf3d),
                U128.new(0xd953e8624b85dd78, 0xd71d6dad34a2af0d), U128.new(0x87d4713d6f33aa6b, 0x8672648c40e5ad68),
                U128.new(0xa9c98d8ccb009506, 0x680efdaf511f18c2), U128.new(0xd43bf0effdc0ba48, 0x212bd1b2566def2),
                U128.new(0x84a57695fe98746d, 0x14bb630f7604b57), U128.new(0xa5ced43b7e3e9188, 0x419ea3bd35385e2d),
                U128.new(0xcf42894a5dce35ea, 0x52064cac828675b9), U128.new(0x818995ce7aa0e1b2, 0x7343efebd1940993),
                U128.new(0xa1ebfb4219491a1f, 0x1014ebe6c5f90bf8), U128.new(0xca66fa129f9b60a6, 0xd41a26e077774ef6),
                U128.new(0xfd00b897478238d0, 0x8920b098955522b4), U128.new(0x9e20735e8cb16382, 0x55b46e5f5d5535b0),
                U128.new(0xc5a890362fddbc62, 0xeb2189f734aa831d), U128.new(0xf712b443bbd52b7b, 0xa5e9ec7501d523e4),
                U128.new(0x9a6bb0aa55653b2d, 0x47b233c92125366e), U128.new(0xc1069cd4eabe89f8, 0x999ec0bb696e840a),
                U128.new(0xf148440a256e2c76, 0xc00670ea43ca250d), U128.new(0x96cd2a865764dbca, 0x380406926a5e5728),
                U128.new(0xbc807527ed3e12bc, 0xc605083704f5ecf2), U128.new(0xeba09271e88d976b, 0xf7864a44c633682e),
                U128.new(0x93445b8731587ea3, 0x7ab3ee6afbe0211d), U128.new(0xb8157268fdae9e4c, 0x5960ea05bad82964),
                U128.new(0xe61acf033d1a45df, 0x6fb92487298e33bd), U128.new(0x8fd0c16206306bab, 0xa5d3b6d479f8e056),
                U128.new(0xb3c4f1ba87bc8696, 0x8f48a4899877186c), U128.new(0xe0b62e2929aba83c, 0x331acdabfe94de87),
                U128.new(0x8c71dcd9ba0b4925, 0x9ff0c08b7f1d0b14), U128.new(0xaf8e5410288e1b6f, 0x7ecf0ae5ee44dd9),
                U128.new(0xdb71e91432b1a24a, 0xc9e82cd9f69d6150), U128.new(0x892731ac9faf056e, 0xbe311c083a225cd2),
                U128.new(0xab70fe17c79ac6ca, 0x6dbd630a48aaf406), U128.new(0xd64d3d9db981787d, 0x92cbbccdad5b108),
                U128.new(0x85f0468293f0eb4e, 0x25bbf56008c58ea5), U128.new(0xa76c582338ed2621, 0xaf2af2b80af6f24e),
                U128.new(0xd1476e2c07286faa, 0x1af5af660db4aee1), U128.new(0x82cca4db847945ca, 0x50d98d9fc890ed4d),
                U128.new(0xa37fce126597973c, 0xe50ff107bab528a0), U128.new(0xcc5fc196fefd7d0c, 0x1e53ed49a96272c8),
                U128.new(0xff77b1fcbebcdc4f, 0x25e8e89c13bb0f7a), U128.new(0x9faacf3df73609b1, 0x77b191618c54e9ac),
                U128.new(0xc795830d75038c1d, 0xd59df5b9ef6a2417), U128.new(0xf97ae3d0d2446f25, 0x4b0573286b44ad1d),
                U128.new(0x9becce62836ac577, 0x4ee367f9430aec32), U128.new(0xc2e801fb244576d5, 0x229c41f793cda73f),
                U128.new(0xf3a20279ed56d48a, 0x6b43527578c1110f), U128.new(0x9845418c345644d6, 0x830a13896b78aaa9),
                U128.new(0xbe5691ef416bd60c, 0x23cc986bc656d553), U128.new(0xedec366b11c6cb8f, 0x2cbfbe86b7ec8aa8),
                U128.new(0x94b3a202eb1c3f39, 0x7bf7d71432f3d6a9), U128.new(0xb9e08a83a5e34f07, 0xdaf5ccd93fb0cc53),
                U128.new(0xe858ad248f5c22c9, 0xd1b3400f8f9cff68), U128.new(0x91376c36d99995be, 0x23100809b9c21fa1),
                U128.new(0xb58547448ffffb2d, 0xabd40a0c2832a78a), U128.new(0xe2e69915b3fff9f9, 0x16c90c8f323f516c),
                U128.new(0x8dd01fad907ffc3b, 0xae3da7d97f6792e3), U128.new(0xb1442798f49ffb4a, 0x99cd11cfdf41779c),
                U128.new(0xdd95317f31c7fa1d, 0x40405643d711d583), U128.new(0x8a7d3eef7f1cfc52, 0x482835ea666b2572),
                U128.new(0xad1c8eab5ee43b66, 0xda3243650005eecf), U128.new(0xd863b256369d4a40, 0x90bed43e40076a82),
                U128.new(0x873e4f75e2224e68, 0x5a7744a6e804a291), U128.new(0xa90de3535aaae202, 0x711515d0a205cb36),
                U128.new(0xd3515c2831559a83, 0xd5a5b44ca873e03), U128.new(0x8412d9991ed58091, 0xe858790afe9486c2),
                U128.new(0xa5178fff668ae0b6, 0x626e974dbe39a872), U128.new(0xce5d73ff402d98e3, 0xfb0a3d212dc8128f),
                U128.new(0x80fa687f881c7f8e, 0x7ce66634bc9d0b99), U128.new(0xa139029f6a239f72, 0x1c1fffc1ebc44e80),
                U128.new(0xc987434744ac874e, 0xa327ffb266b56220), U128.new(0xfbe9141915d7a922, 0x4bf1ff9f0062baa8),
                U128.new(0x9d71ac8fada6c9b5, 0x6f773fc3603db4a9), U128.new(0xc4ce17b399107c22, 0xcb550fb4384d21d3),
                U128.new(0xf6019da07f549b2b, 0x7e2a53a146606a48), U128.new(0x99c102844f94e0fb, 0x2eda7444cbfc426d),
                U128.new(0xc0314325637a1939, 0xfa911155fefb5308), U128.new(0xf03d93eebc589f88, 0x793555ab7eba27ca),
                U128.new(0x96267c7535b763b5, 0x4bc1558b2f3458de), U128.new(0xbbb01b9283253ca2, 0x9eb1aaedfb016f16),
                U128.new(0xea9c227723ee8bcb, 0x465e15a979c1cadc), U128.new(0x92a1958a7675175f, 0xbfacd89ec191ec9),
                U128.new(0xb749faed14125d36, 0xcef980ec671f667b), U128.new(0xe51c79a85916f484, 0x82b7e12780e7401a),
                U128.new(0x8f31cc0937ae58d2, 0xd1b2ecb8b0908810), U128.new(0xb2fe3f0b8599ef07, 0x861fa7e6dcb4aa15),
                U128.new(0xdfbdcece67006ac9, 0x67a791e093e1d49a), U128.new(0x8bd6a141006042bd, 0xe0c8bb2c5c6d24e0),
                U128.new(0xaecc49914078536d, 0x58fae9f773886e18), U128.new(0xda7f5bf590966848, 0xaf39a475506a899e),
                U128.new(0x888f99797a5e012d, 0x6d8406c952429603), U128.new(0xaab37fd7d8f58178, 0xc8e5087ba6d33b83),
                U128.new(0xd5605fcdcf32e1d6, 0xfb1e4a9a90880a64), U128.new(0x855c3be0a17fcd26, 0x5cf2eea09a55067f),
                U128.new(0xa6b34ad8c9dfc06f, 0xf42faa48c0ea481e), U128.new(0xd0601d8efc57b08b, 0xf13b94daf124da26),
                U128.new(0x823c12795db6ce57, 0x76c53d08d6b70858), U128.new(0xa2cb1717b52481ed, 0x54768c4b0c64ca6e),
                U128.new(0xcb7ddcdda26da268, 0xa9942f5dcf7dfd09), U128.new(0xfe5d54150b090b02, 0xd3f93b35435d7c4c),
                U128.new(0x9efa548d26e5a6e1, 0xc47bc5014a1a6daf), U128.new(0xc6b8e9b0709f109a, 0x359ab6419ca1091b),
                U128.new(0xf867241c8cc6d4c0, 0xc30163d203c94b62), U128.new(0x9b407691d7fc44f8, 0x79e0de63425dcf1d),
                U128.new(0xc21094364dfb5636, 0x985915fc12f542e4), U128.new(0xf294b943e17a2bc4, 0x3e6f5b7b17b2939d),
                U128.new(0x979cf3ca6cec5b5a, 0xa705992ceecf9c42), U128.new(0xbd8430bd08277231, 0x50c6ff782a838353),
                U128.new(0xece53cec4a314ebd, 0xa4f8bf5635246428), U128.new(0x940f4613ae5ed136, 0x871b7795e136be99),
                U128.new(0xb913179899f68584, 0x28e2557b59846e3f), U128.new(0xe757dd7ec07426e5, 0x331aeada2fe589cf),
                U128.new(0x9096ea6f3848984f, 0x3ff0d2c85def7621), U128.new(0xb4bca50b065abe63, 0xfed077a756b53a9),
                U128.new(0xe1ebce4dc7f16dfb, 0xd3e8495912c62894), U128.new(0x8d3360f09cf6e4bd, 0x64712dd7abbbd95c),
                U128.new(0xb080392cc4349dec, 0xbd8d794d96aacfb3), U128.new(0xdca04777f541c567, 0xecf0d7a0fc5583a0),
                U128.new(0x89e42caaf9491b60, 0xf41686c49db57244), U128.new(0xac5d37d5b79b6239, 0x311c2875c522ced5),
                U128.new(0xd77485cb25823ac7, 0x7d633293366b828b), U128.new(0x86a8d39ef77164bc, 0xae5dff9c02033197),
                U128.new(0xa8530886b54dbdeb, 0xd9f57f830283fdfc), U128.new(0xd267caa862a12d66, 0xd072df63c324fd7b),
                U128.new(0x8380dea93da4bc60, 0x4247cb9e59f71e6d), U128.new(0xa46116538d0deb78, 0x52d9be85f074e608),
                U128.new(0xcd795be870516656, 0x67902e276c921f8b), U128.new(0x806bd9714632dff6, 0xba1cd8a3db53b6),
                U128.new(0xa086cfcd97bf97f3, 0x80e8a40eccd228a4), U128.new(0xc8a883c0fdaf7df0, 0x6122cd128006b2cd),
                U128.new(0xfad2a4b13d1b5d6c, 0x796b805720085f81), U128.new(0x9cc3a6eec6311a63, 0xcbe3303674053bb0),
                U128.new(0xc3f490aa77bd60fc, 0xbedbfc4411068a9c), U128.new(0xf4f1b4d515acb93b, 0xee92fb5515482d44),
                U128.new(0x991711052d8bf3c5, 0x751bdd152d4d1c4a), U128.new(0xbf5cd54678eef0b6, 0xd262d45a78a0635d),
                U128.new(0xef340a98172aace4, 0x86fb897116c87c34), U128.new(0x9580869f0e7aac0e, 0xd45d35e6ae3d4da0),
                U128.new(0xbae0a846d2195712, 0x8974836059cca109), U128.new(0xe998d258869facd7, 0x2bd1a438703fc94b),
                U128.new(0x91ff83775423cc06, 0x7b6306a34627ddcf), U128.new(0xb67f6455292cbf08, 0x1a3bc84c17b1d542),
                U128.new(0xe41f3d6a7377eeca, 0x20caba5f1d9e4a93), U128.new(0x8e938662882af53e, 0x547eb47b7282ee9c),
                U128.new(0xb23867fb2a35b28d, 0xe99e619a4f23aa43), U128.new(0xdec681f9f4c31f31, 0x6405fa00e2ec94d4),
                U128.new(0x8b3c113c38f9f37e, 0xde83bc408dd3dd04), U128.new(0xae0b158b4738705e, 0x9624ab50b148d445),
                U128.new(0xd98ddaee19068c76, 0x3badd624dd9b0957), U128.new(0x87f8a8d4cfa417c9, 0xe54ca5d70a80e5d6),
                U128.new(0xa9f6d30a038d1dbc, 0x5e9fcf4ccd211f4c), U128.new(0xd47487cc8470652b, 0x7647c3200069671f),
                U128.new(0x84c8d4dfd2c63f3b, 0x29ecd9f40041e073), U128.new(0xa5fb0a17c777cf09, 0xf468107100525890),
                U128.new(0xcf79cc9db955c2cc, 0x7182148d4066eeb4), U128.new(0x81ac1fe293d599bf, 0xc6f14cd848405530),
                U128.new(0xa21727db38cb002f, 0xb8ada00e5a506a7c), U128.new(0xca9cf1d206fdc03b, 0xa6d90811f0e4851c),
                U128.new(0xfd442e4688bd304a, 0x908f4a166d1da663), U128.new(0x9e4a9cec15763e2e, 0x9a598e4e043287fe),
                U128.new(0xc5dd44271ad3cdba, 0x40eff1e1853f29fd), U128.new(0xf7549530e188c128, 0xd12bee59e68ef47c),
                U128.new(0x9a94dd3e8cf578b9, 0x82bb74f8301958ce), U128.new(0xc13a148e3032d6e7, 0xe36a52363c1faf01),
                U128.new(0xf18899b1bc3f8ca1, 0xdc44e6c3cb279ac1), U128.new(0x96f5600f15a7b7e5, 0x29ab103a5ef8c0b9),
                U128.new(0xbcb2b812db11a5de, 0x7415d448f6b6f0e7), U128.new(0xebdf661791d60f56, 0x111b495b3464ad21),
                U128.new(0x936b9fcebb25c995, 0xcab10dd900beec34), U128.new(0xb84687c269ef3bfb, 0x3d5d514f40eea742),
                U128.new(0xe65829b3046b0afa, 0xcb4a5a3112a5112), U128.new(0x8ff71a0fe2c2e6dc, 0x47f0e785eaba72ab),
                U128.new(0xb3f4e093db73a093, 0x59ed216765690f56), U128.new(0xe0f218b8d25088b8, 0x306869c13ec3532c),
                U128.new(0x8c974f7383725573, 0x1e414218c73a13fb), U128.new(0xafbd2350644eeacf, 0xe5d1929ef90898fa),
                U128.new(0xdbac6c247d62a583, 0xdf45f746b74abf39), U128.new(0x894bc396ce5da772, 0x6b8bba8c328eb783),
                U128.new(0xab9eb47c81f5114f, 0x66ea92f3f326564), U128.new(0xd686619ba27255a2, 0xc80a537b0efefebd),
                U128.new(0x8613fd0145877585, 0xbd06742ce95f5f36), U128.new(0xa798fc4196e952e7, 0x2c48113823b73704),
                U128.new(0xd17f3b51fca3a7a0, 0xf75a15862ca504c5), U128.new(0x82ef85133de648c4, 0x9a984d73dbe722fb),
                U128.new(0xa3ab66580d5fdaf5, 0xc13e60d0d2e0ebba), U128.new(0xcc963fee10b7d1b3, 0x318df905079926a8),
                U128.new(0xffbbcfe994e5c61f, 0xfdf17746497f7052), U128.new(0x9fd561f1fd0f9bd3, 0xfeb6ea8bedefa633),
                U128.new(0xc7caba6e7c5382c8, 0xfe64a52ee96b8fc0), U128.new(0xf9bd690a1b68637b, 0x3dfdce7aa3c673b0),
                U128.new(0x9c1661a651213e2d, 0x6bea10ca65c084e), U128.new(0xc31bfa0fe5698db8, 0x486e494fcff30a62),
                U128.new(0xf3e2f893dec3f126, 0x5a89dba3c3efccfa), U128.new(0x986ddb5c6b3a76b7, 0xf89629465a75e01c),
                U128.new(0xbe89523386091465, 0xf6bbb397f1135823), U128.new(0xee2ba6c0678b597f, 0x746aa07ded582e2c),
                U128.new(0x94db483840b717ef, 0xa8c2a44eb4571cdc), U128.new(0xba121a4650e4ddeb, 0x92f34d62616ce413),
                U128.new(0xe896a0d7e51e1566, 0x77b020baf9c81d17), U128.new(0x915e2486ef32cd60, 0xace1474dc1d122e),
                U128.new(0xb5b5ada8aaff80b8, 0xd819992132456ba), U128.new(0xe3231912d5bf60e6, 0x10e1fff697ed6c69),
                U128.new(0x8df5efabc5979c8f, 0xca8d3ffa1ef463c1), U128.new(0xb1736b96b6fd83b3, 0xbd308ff8a6b17cb2),
                U128.new(0xddd0467c64bce4a0, 0xac7cb3f6d05ddbde), U128.new(0x8aa22c0dbef60ee4, 0x6bcdf07a423aa96b),
                U128.new(0xad4ab7112eb3929d, 0x86c16c98d2c953c6), U128.new(0xd89d64d57a607744, 0xe871c7bf077ba8b7),
                U128.new(0x87625f056c7c4a8b, 0x11471cd764ad4972), U128.new(0xa93af6c6c79b5d2d, 0xd598e40d3dd89bcf),
                U128.new(0xd389b47879823479, 0x4aff1d108d4ec2c3), U128.new(0x843610cb4bf160cb, 0xcedf722a585139ba),
                U128.new(0xa54394fe1eedb8fe, 0xc2974eb4ee658828), U128.new(0xce947a3da6a9273e, 0x733d226229feea32),
                U128.new(0x811ccc668829b887, 0x806357d5a3f525f), U128.new(0xa163ff802a3426a8, 0xca07c2dcb0cf26f7),
                U128.new(0xc9bcff6034c13052, 0xfc89b393dd02f0b5), U128.new(0xfc2c3f3841f17c67, 0xbbac2078d443ace2),
                U128.new(0x9d9ba7832936edc0, 0xd54b944b84aa4c0d), U128.new(0xc5029163f384a931, 0xa9e795e65d4df11),
                U128.new(0xf64335bcf065d37d, 0x4d4617b5ff4a16d5), U128.new(0x99ea0196163fa42e, 0x504bced1bf8e4e45),
                U128.new(0xc06481fb9bcf8d39, 0xe45ec2862f71e1d6), U128.new(0xf07da27a82c37088, 0x5d767327bb4e5a4c),
                U128.new(0x964e858c91ba2655, 0x3a6a07f8d510f86f), U128.new(0xbbe226efb628afea, 0x890489f70a55368b),
                U128.new(0xeadab0aba3b2dbe5, 0x2b45ac74ccea842e), U128.new(0x92c8ae6b464fc96f, 0x3b0b8bc90012929d),
                U128.new(0xb77ada0617e3bbcb, 0x9ce6ebb40173744), U128.new(0xe55990879ddcaabd, 0xcc420a6a101d0515),
                U128.new(0x8f57fa54c2a9eab6, 0x9fa946824a12232d), U128.new(0xb32df8e9f3546564, 0x47939822dc96abf9),
                U128.new(0xdff9772470297ebd, 0x59787e2b93bc56f7), U128.new(0x8bfbea76c619ef36, 0x57eb4edb3c55b65a),
                U128.new(0xaefae51477a06b03, 0xede622920b6b23f1), U128.new(0xdab99e59958885c4, 0xe95fab368e45eced),
                U128.new(0x88b402f7fd75539b, 0x11dbcb0218ebb414), U128.new(0xaae103b5fcd2a881, 0xd652bdc29f26a119),
                U128.new(0xd59944a37c0752a2, 0x4be76d3346f0495f), U128.new(0x857fcae62d8493a5, 0x6f70a4400c562ddb),
                U128.new(0xa6dfbd9fb8e5b88e, 0xcb4ccd500f6bb952), U128.new(0xd097ad07a71f26b2, 0x7e2000a41346a7a7),
                U128.new(0x825ecc24c873782f, 0x8ed400668c0c28c8), U128.new(0xa2f67f2dfa90563b, 0x728900802f0f32fa),
                U128.new(0xcbb41ef979346bca, 0x4f2b40a03ad2ffb9), U128.new(0xfea126b7d78186bc, 0xe2f610c84987bfa8),
                U128.new(0x9f24b832e6b0f436, 0xdd9ca7d2df4d7c9), U128.new(0xc6ede63fa05d3143, 0x91503d1c79720dbb),
                U128.new(0xf8a95fcf88747d94, 0x75a44c6397ce912a), U128.new(0x9b69dbe1b548ce7c, 0xc986afbe3ee11aba),
                U128.new(0xc24452da229b021b, 0xfbe85badce996168), U128.new(0xf2d56790ab41c2a2, 0xfae27299423fb9c3),
                U128.new(0x97c560ba6b0919a5, 0xdccd879fc967d41a), U128.new(0xbdb6b8e905cb600f, 0x5400e987bbc1c920),
                U128.new(0xed246723473e3813, 0x290123e9aab23b68), U128.new(0x9436c0760c86e30b, 0xf9a0b6720aaf6521),
                U128.new(0xb94470938fa89bce, 0xf808e40e8d5b3e69), U128.new(0xe7958cb87392c2c2, 0xb60b1d1230b20e04),
                U128.new(0x90bd77f3483bb9b9, 0xb1c6f22b5e6f48c2), U128.new(0xb4ecd5f01a4aa828, 0x1e38aeb6360b1af3),
                U128.new(0xe2280b6c20dd5232, 0x25c6da63c38de1b0), U128.new(0x8d590723948a535f, 0x579c487e5a38ad0e),
                U128.new(0xb0af48ec79ace837, 0x2d835a9df0c6d851), U128.new(0xdcdb1b2798182244, 0xf8e431456cf88e65),
                U128.new(0x8a08f0f8bf0f156b, 0x1b8e9ecb641b58ff), U128.new(0xac8b2d36eed2dac5, 0xe272467e3d222f3f),
                U128.new(0xd7adf884aa879177, 0x5b0ed81dcc6abb0f), U128.new(0x86ccbb52ea94baea, 0x98e947129fc2b4e9),
                U128.new(0xa87fea27a539e9a5, 0x3f2398d747b36224), U128.new(0xd29fe4b18e88640e, 0x8eec7f0d19a03aad),
                U128.new(0x83a3eeeef9153e89, 0x1953cf68300424ac), U128.new(0xa48ceaaab75a8e2b, 0x5fa8c3423c052dd7),
                U128.new(0xcdb02555653131b6, 0x3792f412cb06794d), U128.new(0x808e17555f3ebf11, 0xe2bbd88bbee40bd0),
                U128.new(0xa0b19d2ab70e6ed6, 0x5b6aceaeae9d0ec4), U128.new(0xc8de047564d20a8b, 0xf245825a5a445275),
                U128.new(0xfb158592be068d2e, 0xeed6e2f0f0d56712), U128.new(0x9ced737bb6c4183d, 0x55464dd69685606b),
                U128.new(0xc428d05aa4751e4c, 0xaa97e14c3c26b886), U128.new(0xf53304714d9265df, 0xd53dd99f4b3066a8),
                U128.new(0x993fe2c6d07b7fab, 0xe546a8038efe4029), U128.new(0xbf8fdb78849a5f96, 0xde98520472bdd033),
                U128.new(0xef73d256a5c0f77c, 0x963e66858f6d4440), U128.new(0x95a8637627989aad, 0xdde7001379a44aa8),
                U128.new(0xbb127c53b17ec159, 0x5560c018580d5d52), U128.new(0xe9d71b689dde71af, 0xaab8f01e6e10b4a6),
                U128.new(0x9226712162ab070d, 0xcab3961304ca70e8), U128.new(0xb6b00d69bb55c8d1, 0x3d607b97c5fd0d22),
                U128.new(0xe45c10c42a2b3b05, 0x8cb89a7db77c506a), U128.new(0x8eb98a7a9a5b04e3, 0x77f3608e92adb242),
                U128.new(0xb267ed1940f1c61c, 0x55f038b237591ed3), U128.new(0xdf01e85f912e37a3, 0x6b6c46dec52f6688),
                U128.new(0x8b61313bbabce2c6, 0x2323ac4b3b3da015), U128.new(0xae397d8aa96c1b77, 0xabec975e0a0d081a),
                U128.new(0xd9c7dced53c72255, 0x96e7bd358c904a21), U128.new(0x881cea14545c7575, 0x7e50d64177da2e54),
                U128.new(0xaa242499697392d2, 0xdde50bd1d5d0b9e9), U128.new(0xd4ad2dbfc3d07787, 0x955e4ec64b44e864),
                U128.new(0x84ec3c97da624ab4, 0xbd5af13bef0b113e), U128.new(0xa6274bbdd0fadd61, 0xecb1ad8aeacdd58e),
                U128.new(0xcfb11ead453994ba, 0x67de18eda5814af2), U128.new(0x81ceb32c4b43fcf4, 0x80eacf948770ced7),
                U128.new(0xa2425ff75e14fc31, 0xa1258379a94d028d), U128.new(0xcad2f7f5359a3b3e, 0x96ee45813a04330),
                U128.new(0xfd87b5f28300ca0d, 0x8bca9d6e188853fc), U128.new(0x9e74d1b791e07e48, 0x775ea264cf55347e),
                U128.new(0xc612062576589dda, 0x95364afe032a819e), U128.new(0xf79687aed3eec551, 0x3a83ddbd83f52205),
                U128.new(0x9abe14cd44753b52, 0xc4926a9672793543), U128.new(0xc16d9a0095928a27, 0x75b7053c0f178294),
                U128.new(0xf1c90080baf72cb1, 0x5324c68b12dd6339), U128.new(0x971da05074da7bee, 0xd3f6fc16ebca5e04),
                U128.new(0xbce5086492111aea, 0x88f4bb1ca6bcf585), U128.new(0xec1e4a7db69561a5, 0x2b31e9e3d06c32e6),
                U128.new(0x9392ee8e921d5d07, 0x3aff322e62439fd0), U128.new(0xb877aa3236a4b449, 0x9befeb9fad487c3),
                U128.new(0xe69594bec44de15b, 0x4c2ebe687989a9b4), U128.new(0x901d7cf73ab0acd9, 0xf9d37014bf60a11),
                U128.new(0xb424dc35095cd80f, 0x538484c19ef38c95), U128.new(0xe12e13424bb40e13, 0x2865a5f206b06fba),
                U128.new(0x8cbccc096f5088cb, 0xf93f87b7442e45d4), U128.new(0xafebff0bcb24aafe, 0xf78f69a51539d749),
                U128.new(0xdbe6fecebdedd5be, 0xb573440e5a884d1c), U128.new(0x89705f4136b4a597, 0x31680a88f8953031),
                U128.new(0xabcc77118461cefc, 0xfdc20d2b36ba7c3e), U128.new(0xd6bf94d5e57a42bc, 0x3d32907604691b4d),
                U128.new(0x8637bd05af6c69b5, 0xa63f9a49c2c1b110), U128.new(0xa7c5ac471b478423, 0xfcf80dc33721d54),
                U128.new(0xd1b71758e219652b, 0xd3c36113404ea4a9), U128.new(0x83126e978d4fdf3b, 0x645a1cac083126ea),
                U128.new(0xa3d70a3d70a3d70a, 0x3d70a3d70a3d70a4), U128.new(0xcccccccccccccccc, 0xcccccccccccccccd),
                U128.new(0x8000000000000000, 0x0), U128.new(0xa000000000000000, 0x0),
                U128.new(0xc800000000000000, 0x0), U128.new(0xfa00000000000000, 0x0),
                U128.new(0x9c40000000000000, 0x0), U128.new(0xc350000000000000, 0x0),
                U128.new(0xf424000000000000, 0x0), U128.new(0x9896800000000000, 0x0),
                U128.new(0xbebc200000000000, 0x0), U128.new(0xee6b280000000000, 0x0),
                U128.new(0x9502f90000000000, 0x0), U128.new(0xba43b74000000000, 0x0),
                U128.new(0xe8d4a51000000000, 0x0), U128.new(0x9184e72a00000000, 0x0),
                U128.new(0xb5e620f480000000, 0x0), U128.new(0xe35fa931a0000000, 0x0),
                U128.new(0x8e1bc9bf04000000, 0x0), U128.new(0xb1a2bc2ec5000000, 0x0),
                U128.new(0xde0b6b3a76400000, 0x0), U128.new(0x8ac7230489e80000, 0x0),
                U128.new(0xad78ebc5ac620000, 0x0), U128.new(0xd8d726b7177a8000, 0x0),
                U128.new(0x878678326eac9000, 0x0), U128.new(0xa968163f0a57b400, 0x0),
                U128.new(0xd3c21bcecceda100, 0x0), U128.new(0x84595161401484a0, 0x0),
                U128.new(0xa56fa5b99019a5c8, 0x0), U128.new(0xcecb8f27f4200f3a, 0x0),
                U128.new(0x813f3978f8940984, 0x4000000000000000), U128.new(0xa18f07d736b90be5, 0x5000000000000000),
                U128.new(0xc9f2c9cd04674ede, 0xa400000000000000), U128.new(0xfc6f7c4045812296, 0x4d00000000000000),
                U128.new(0x9dc5ada82b70b59d, 0xf020000000000000), U128.new(0xc5371912364ce305, 0x6c28000000000000),
                U128.new(0xf684df56c3e01bc6, 0xc732000000000000), U128.new(0x9a130b963a6c115c, 0x3c7f400000000000),
                U128.new(0xc097ce7bc90715b3, 0x4b9f100000000000), U128.new(0xf0bdc21abb48db20, 0x1e86d40000000000),
                U128.new(0x96769950b50d88f4, 0x1314448000000000), U128.new(0xbc143fa4e250eb31, 0x17d955a000000000),
                U128.new(0xeb194f8e1ae525fd, 0x5dcfab0800000000), U128.new(0x92efd1b8d0cf37be, 0x5aa1cae500000000),
                U128.new(0xb7abc627050305ad, 0xf14a3d9e40000000), U128.new(0xe596b7b0c643c719, 0x6d9ccd05d0000000),
                U128.new(0x8f7e32ce7bea5c6f, 0xe4820023a2000000), U128.new(0xb35dbf821ae4f38b, 0xdda2802c8a800000),
                U128.new(0xe0352f62a19e306e, 0xd50b2037ad200000), U128.new(0x8c213d9da502de45, 0x4526f422cc340000),
                U128.new(0xaf298d050e4395d6, 0x9670b12b7f410000), U128.new(0xdaf3f04651d47b4c, 0x3c0cdd765f114000),
                U128.new(0x88d8762bf324cd0f, 0xa5880a69fb6ac800), U128.new(0xab0e93b6efee0053, 0x8eea0d047a457a00),
                U128.new(0xd5d238a4abe98068, 0x72a4904598d6d880), U128.new(0x85a36366eb71f041, 0x47a6da2b7f864750),
                U128.new(0xa70c3c40a64e6c51, 0x999090b65f67d924), U128.new(0xd0cf4b50cfe20765, 0xfff4b4e3f741cf6d),
                U128.new(0x82818f1281ed449f, 0xbff8f10e7a8921a4), U128.new(0xa321f2d7226895c7, 0xaff72d52192b6a0d),
                U128.new(0xcbea6f8ceb02bb39, 0x9bf4f8a69f764490), U128.new(0xfee50b7025c36a08, 0x2f236d04753d5b4),
                U128.new(0x9f4f2726179a2245, 0x1d762422c946590), U128.new(0xc722f0ef9d80aad6, 0x424d3ad2b7b97ef5),
                U128.new(0xf8ebad2b84e0d58b, 0xd2e0898765a7deb2), U128.new(0x9b934c3b330c8577, 0x63cc55f49f88eb2f),
                U128.new(0xc2781f49ffcfa6d5, 0x3cbf6b71c76b25fb), U128.new(0xf316271c7fc3908a, 0x8bef464e3945ef7a),
                U128.new(0x97edd871cfda3a56, 0x97758bf0e3cbb5ac), U128.new(0xbde94e8e43d0c8ec, 0x3d52eeed1cbea317),
                U128.new(0xed63a231d4c4fb27, 0x4ca7aaa863ee4bdd), U128.new(0x945e455f24fb1cf8, 0x8fe8caa93e74ef6a),
                U128.new(0xb975d6b6ee39e436, 0xb3e2fd538e122b44), U128.new(0xe7d34c64a9c85d44, 0x60dbbca87196b616),
                U128.new(0x90e40fbeea1d3a4a, 0xbc8955e946fe31cd), U128.new(0xb51d13aea4a488dd, 0x6babab6398bdbe41),
                U128.new(0xe264589a4dcdab14, 0xc696963c7eed2dd1), U128.new(0x8d7eb76070a08aec, 0xfc1e1de5cf543ca2),
                U128.new(0xb0de65388cc8ada8, 0x3b25a55f43294bcb), U128.new(0xdd15fe86affad912, 0x49ef0eb713f39ebe),
                U128.new(0x8a2dbf142dfcc7ab, 0x6e3569326c784337), U128.new(0xacb92ed9397bf996, 0x49c2c37f07965404),
                U128.new(0xd7e77a8f87daf7fb, 0xdc33745ec97be906), U128.new(0x86f0ac99b4e8dafd, 0x69a028bb3ded71a3),
                U128.new(0xa8acd7c0222311bc, 0xc40832ea0d68ce0c), U128.new(0xd2d80db02aabd62b, 0xf50a3fa490c30190),
                U128.new(0x83c7088e1aab65db, 0x792667c6da79e0fa), U128.new(0xa4b8cab1a1563f52, 0x577001b891185938),
                U128.new(0xcde6fd5e09abcf26, 0xed4c0226b55e6f86), U128.new(0x80b05e5ac60b6178, 0x544f8158315b05b4),
                U128.new(0xa0dc75f1778e39d6, 0x696361ae3db1c721), U128.new(0xc913936dd571c84c, 0x3bc3a19cd1e38e9),
                U128.new(0xfb5878494ace3a5f, 0x4ab48a04065c723), U128.new(0x9d174b2dcec0e47b, 0x62eb0d64283f9c76),
                U128.new(0xc45d1df942711d9a, 0x3ba5d0bd324f8394), U128.new(0xf5746577930d6500, 0xca8f44ec7ee36479),
                U128.new(0x9968bf6abbe85f20, 0x7e998b13cf4e1ecb), U128.new(0xbfc2ef456ae276e8, 0x9e3fedd8c321a67e),
                U128.new(0xefb3ab16c59b14a2, 0xc5cfe94ef3ea101e), U128.new(0x95d04aee3b80ece5, 0xbba1f1d158724a12),
                U128.new(0xbb445da9ca61281f, 0x2a8a6e45ae8edc97), U128.new(0xea1575143cf97226, 0xf52d09d71a3293bd),
                U128.new(0x924d692ca61be758, 0x593c2626705f9c56), U128.new(0xb6e0c377cfa2e12e, 0x6f8b2fb00c77836c),
                U128.new(0xe498f455c38b997a, 0xb6dfb9c0f956447), U128.new(0x8edf98b59a373fec, 0x4724bd4189bd5eac),
                U128.new(0xb2977ee300c50fe7, 0x58edec91ec2cb657), U128.new(0xdf3d5e9bc0f653e1, 0x2f2967b66737e3ed),
                U128.new(0x8b865b215899f46c, 0xbd79e0d20082ee74), U128.new(0xae67f1e9aec07187, 0xecd8590680a3aa11),
                U128.new(0xda01ee641a708de9, 0xe80e6f4820cc9495), U128.new(0x884134fe908658b2, 0x3109058d147fdcdd),
                U128.new(0xaa51823e34a7eede, 0xbd4b46f0599fd415), U128.new(0xd4e5e2cdc1d1ea96, 0x6c9e18ac7007c91a),
                U128.new(0x850fadc09923329e, 0x3e2cf6bc604ddb0), U128.new(0xa6539930bf6bff45, 0x84db8346b786151c),
                U128.new(0xcfe87f7cef46ff16, 0xe612641865679a63), U128.new(0x81f14fae158c5f6e, 0x4fcb7e8f3f60c07e),
                U128.new(0xa26da3999aef7749, 0xe3be5e330f38f09d), U128.new(0xcb090c8001ab551c, 0x5cadf5bfd3072cc5),
                U128.new(0xfdcb4fa002162a63, 0x73d9732fc7c8f7f6), U128.new(0x9e9f11c4014dda7e, 0x2867e7fddcdd9afa),
                U128.new(0xc646d63501a1511d, 0xb281e1fd541501b8), U128.new(0xf7d88bc24209a565, 0x1f225a7ca91a4226),
                U128.new(0x9ae757596946075f, 0x3375788de9b06958), U128.new(0xc1a12d2fc3978937, 0x52d6b1641c83ae),
                U128.new(0xf209787bb47d6b84, 0xc0678c5dbd23a49a), U128.new(0x9745eb4d50ce6332, 0xf840b7ba963646e0),
                U128.new(0xbd176620a501fbff, 0xb650e5a93bc3d898), U128.new(0xec5d3fa8ce427aff, 0xa3e51f138ab4cebe),
                U128.new(0x93ba47c980e98cdf, 0xc66f336c36b10137), U128.new(0xb8a8d9bbe123f017, 0xb80b0047445d4184),
                U128.new(0xe6d3102ad96cec1d, 0xa60dc059157491e5), U128.new(0x9043ea1ac7e41392, 0x87c89837ad68db2f),
                U128.new(0xb454e4a179dd1877, 0x29babe4598c311fb), U128.new(0xe16a1dc9d8545e94, 0xf4296dd6fef3d67a),
                U128.new(0x8ce2529e2734bb1d, 0x1899e4a65f58660c), U128.new(0xb01ae745b101e9e4, 0x5ec05dcff72e7f8f),
                U128.new(0xdc21a1171d42645d, 0x76707543f4fa1f73), U128.new(0x899504ae72497eba, 0x6a06494a791c53a8),
                U128.new(0xabfa45da0edbde69, 0x487db9d17636892), U128.new(0xd6f8d7509292d603, 0x45a9d2845d3c42b6),
                U128.new(0x865b86925b9bc5c2, 0xb8a2392ba45a9b2), U128.new(0xa7f26836f282b732, 0x8e6cac7768d7141e),
                U128.new(0xd1ef0244af2364ff, 0x3207d795430cd926), U128.new(0x8335616aed761f1f, 0x7f44e6bd49e807b8),
                U128.new(0xa402b9c5a8d3a6e7, 0x5f16206c9c6209a6), U128.new(0xcd036837130890a1, 0x36dba887c37a8c0f),
                U128.new(0x802221226be55a64, 0xc2494954da2c9789), U128.new(0xa02aa96b06deb0fd, 0xf2db9baa10b7bd6c),
                U128.new(0xc83553c5c8965d3d, 0x6f92829494e5acc7), U128.new(0xfa42a8b73abbf48c, 0xcb772339ba1f17f9),
                U128.new(0x9c69a97284b578d7, 0xff2a760414536efb), U128.new(0xc38413cf25e2d70d, 0xfef5138519684aba),
                U128.new(0xf46518c2ef5b8cd1, 0x7eb258665fc25d69), U128.new(0x98bf2f79d5993802, 0xef2f773ffbd97a61),
                U128.new(0xbeeefb584aff8603, 0xaafb550ffacfd8fa), U128.new(0xeeaaba2e5dbf6784, 0x95ba2a53f983cf38),
                U128.new(0x952ab45cfa97a0b2, 0xdd945a747bf26183), U128.new(0xba756174393d88df, 0x94f971119aeef9e4),
                U128.new(0xe912b9d1478ceb17, 0x7a37cd5601aab85d), U128.new(0x91abb422ccb812ee, 0xac62e055c10ab33a),
                U128.new(0xb616a12b7fe617aa, 0x577b986b314d6009), U128.new(0xe39c49765fdf9d94, 0xed5a7e85fda0b80b),
                U128.new(0x8e41ade9fbebc27d, 0x14588f13be847307), U128.new(0xb1d219647ae6b31c, 0x596eb2d8ae258fc8),
                U128.new(0xde469fbd99a05fe3, 0x6fca5f8ed9aef3bb), U128.new(0x8aec23d680043bee, 0x25de7bb9480d5854),
                U128.new(0xada72ccc20054ae9, 0xaf561aa79a10ae6a), U128.new(0xd910f7ff28069da4, 0x1b2ba1518094da04),
                U128.new(0x87aa9aff79042286, 0x90fb44d2f05d0842), U128.new(0xa99541bf57452b28, 0x353a1607ac744a53),
                U128.new(0xd3fa922f2d1675f2, 0x42889b8997915ce8), U128.new(0x847c9b5d7c2e09b7, 0x69956135febada11),
                U128.new(0xa59bc234db398c25, 0x43fab9837e699095), U128.new(0xcf02b2c21207ef2e, 0x94f967e45e03f4bb),
                U128.new(0x8161afb94b44f57d, 0x1d1be0eebac278f5), U128.new(0xa1ba1ba79e1632dc, 0x6462d92a69731732),
                U128.new(0xca28a291859bbf93, 0x7d7b8f7503cfdcfe), U128.new(0xfcb2cb35e702af78, 0x5cda735244c3d43e),
                U128.new(0x9defbf01b061adab, 0x3a0888136afa64a7), U128.new(0xc56baec21c7a1916, 0x88aaa1845b8fdd0),
                U128.new(0xf6c69a72a3989f5b, 0x8aad549e57273d45), U128.new(0x9a3c2087a63f6399, 0x36ac54e2f678864b),
                U128.new(0xc0cb28a98fcf3c7f, 0x84576a1bb416a7dd), U128.new(0xf0fdf2d3f3c30b9f, 0x656d44a2a11c51d5),
                U128.new(0x969eb7c47859e743, 0x9f644ae5a4b1b325), U128.new(0xbc4665b596706114, 0x873d5d9f0dde1fee),
                U128.new(0xeb57ff22fc0c7959, 0xa90cb506d155a7ea), U128.new(0x9316ff75dd87cbd8, 0x9a7f12442d588f2),
                U128.new(0xb7dcbf5354e9bece, 0xc11ed6d538aeb2f), U128.new(0xe5d3ef282a242e81, 0x8f1668c8a86da5fa),
                U128.new(0x8fa475791a569d10, 0xf96e017d694487bc), U128.new(0xb38d92d760ec4455, 0x37c981dcc395a9ac),
                U128.new(0xe070f78d3927556a, 0x85bbe253f47b1417), U128.new(0x8c469ab843b89562, 0x93956d7478ccec8e),
                U128.new(0xaf58416654a6babb, 0x387ac8d1970027b2), U128.new(0xdb2e51bfe9d0696a, 0x6997b05fcc0319e),
                U128.new(0x88fcf317f22241e2, 0x441fece3bdf81f03), U128.new(0xab3c2fddeeaad25a, 0xd527e81cad7626c3),
                U128.new(0xd60b3bd56a5586f1, 0x8a71e223d8d3b074), U128.new(0x85c7056562757456, 0xf6872d5667844e49),
                U128.new(0xa738c6bebb12d16c, 0xb428f8ac016561db), U128.new(0xd106f86e69d785c7, 0xe13336d701beba52),
                U128.new(0x82a45b450226b39c, 0xecc0024661173473), U128.new(0xa34d721642b06084, 0x27f002d7f95d0190),
                U128.new(0xcc20ce9bd35c78a5, 0x31ec038df7b441f4), U128.new(0xff290242c83396ce, 0x7e67047175a15271),
                U128.new(0x9f79a169bd203e41, 0xf0062c6e984d386), U128.new(0xc75809c42c684dd1, 0x52c07b78a3e60868),
                U128.new(0xf92e0c3537826145, 0xa7709a56ccdf8a82), U128.new(0x9bbcc7a142b17ccb, 0x88a66076400bb691),
                U128.new(0xc2abf989935ddbfe, 0x6acff893d00ea435), U128.new(0xf356f7ebf83552fe, 0x583f6b8c4124d43),
                U128.new(0x98165af37b2153de, 0xc3727a337a8b704a), U128.new(0xbe1bf1b059e9a8d6, 0x744f18c0592e4c5c),
                U128.new(0xeda2ee1c7064130c, 0x1162def06f79df73), U128.new(0x9485d4d1c63e8be7, 0x8addcb5645ac2ba8),
                U128.new(0xb9a74a0637ce2ee1, 0x6d953e2bd7173692), U128.new(0xe8111c87c5c1ba99, 0xc8fa8db6ccdd0437),
                U128.new(0x910ab1d4db9914a0, 0x1d9c9892400a22a2), U128.new(0xb54d5e4a127f59c8, 0x2503beb6d00cab4b),
                U128.new(0xe2a0b5dc971f303a, 0x2e44ae64840fd61d), U128.new(0x8da471a9de737e24, 0x5ceaecfed289e5d2),
                U128.new(0xb10d8e1456105dad, 0x7425a83e872c5f47), U128.new(0xdd50f1996b947518, 0xd12f124e28f77719),
                U128.new(0x8a5296ffe33cc92f, 0x82bd6b70d99aaa6f), U128.new(0xace73cbfdc0bfb7b, 0x636cc64d1001550b),
                U128.new(0xd8210befd30efa5a, 0x3c47f7e05401aa4e), U128.new(0x8714a775e3e95c78, 0x65acfaec34810a71),
                U128.new(0xa8d9d1535ce3b396, 0x7f1839a741a14d0d), U128.new(0xd31045a8341ca07c, 0x1ede48111209a050),
                U128.new(0x83ea2b892091e44d, 0x934aed0aab460432), U128.new(0xa4e4b66b68b65d60, 0xf81da84d5617853f),
                U128.new(0xce1de40642e3f4b9, 0x36251260ab9d668e), U128.new(0x80d2ae83e9ce78f3, 0xc1d72b7c6b426019),
                U128.new(0xa1075a24e4421730, 0xb24cf65b8612f81f), U128.new(0xc94930ae1d529cfc, 0xdee033f26797b627),
                U128.new(0xfb9b7cd9a4a7443c, 0x169840ef017da3b1), U128.new(0x9d412e0806e88aa5, 0x8e1f289560ee864e),
                U128.new(0xc491798a08a2ad4e, 0xf1a6f2bab92a27e2), U128.new(0xf5b5d7ec8acb58a2, 0xae10af696774b1db),
                U128.new(0x9991a6f3d6bf1765, 0xacca6da1e0a8ef29), U128.new(0xbff610b0cc6edd3f, 0x17fd090a58d32af3),
                U128.new(0xeff394dcff8a948e, 0xddfc4b4cef07f5b0), U128.new(0x95f83d0a1fb69cd9, 0x4abdaf101564f98e),
                U128.new(0xbb764c4ca7a4440f, 0x9d6d1ad41abe37f1), U128.new(0xea53df5fd18d5513, 0x84c86189216dc5ed),
                U128.new(0x92746b9be2f8552c, 0x32fd3cf5b4e49bb4), U128.new(0xb7118682dbb66a77, 0x3fbc8c33221dc2a1),
                U128.new(0xe4d5e82392a40515, 0xfabaf3feaa5334a), U128.new(0x8f05b1163ba6832d, 0x29cb4d87f2a7400e),
                U128.new(0xb2c71d5bca9023f8, 0x743e20e9ef511012), U128.new(0xdf78e4b2bd342cf6, 0x914da9246b255416),
                U128.new(0x8bab8eefb6409c1a, 0x1ad089b6c2f7548e), U128.new(0xae9672aba3d0c320, 0xa184ac2473b529b1),
                U128.new(0xda3c0f568cc4f3e8, 0xc9e5d72d90a2741e), U128.new(0x8865899617fb1871, 0x7e2fa67c7a658892),
                U128.new(0xaa7eebfb9df9de8d, 0xddbb901b98feeab7), U128.new(0xd51ea6fa85785631, 0x552a74227f3ea565),
                U128.new(0x8533285c936b35de, 0xd53a88958f87275f), U128.new(0xa67ff273b8460356, 0x8a892abaf368f137),
                U128.new(0xd01fef10a657842c, 0x2d2b7569b0432d85), U128.new(0x8213f56a67f6b29b, 0x9c3b29620e29fc73),
                U128.new(0xa298f2c501f45f42, 0x8349f3ba91b47b8f), U128.new(0xcb3f2f7642717713, 0x241c70a936219a73),
                U128.new(0xfe0efb53d30dd4d7, 0xed238cd383aa0110), U128.new(0x9ec95d1463e8a506, 0xf4363804324a40aa),
                U128.new(0xc67bb4597ce2ce48, 0xb143c6053edcd0d5), U128.new(0xf81aa16fdc1b81da, 0xdd94b7868e94050a),
                U128.new(0x9b10a4e5e9913128, 0xca7cf2b4191c8326), U128.new(0xc1d4ce1f63f57d72, 0xfd1c2f611f63a3f0),
                U128.new(0xf24a01a73cf2dccf, 0xbc633b39673c8cec), U128.new(0x976e41088617ca01, 0xd5be0503e085d813),
                U128.new(0xbd49d14aa79dbc82, 0x4b2d8644d8a74e18), U128.new(0xec9c459d51852ba2, 0xddf8e7d60ed1219e),
                U128.new(0x93e1ab8252f33b45, 0xcabb90e5c942b503), U128.new(0xb8da1662e7b00a17, 0x3d6a751f3b936243),
                U128.new(0xe7109bfba19c0c9d, 0xcc512670a783ad4), U128.new(0x906a617d450187e2, 0x27fb2b80668b24c5),
                U128.new(0xb484f9dc9641e9da, 0xb1f9f660802dedf6), U128.new(0xe1a63853bbd26451, 0x5e7873f8a0396973),
                U128.new(0x8d07e33455637eb2, 0xdb0b487b6423e1e8), U128.new(0xb049dc016abc5e5f, 0x91ce1a9a3d2cda62),
                U128.new(0xdc5c5301c56b75f7, 0x7641a140cc7810fb), U128.new(0x89b9b3e11b6329ba, 0xa9e904c87fcb0a9d),
                U128.new(0xac2820d9623bf429, 0x546345fa9fbdcd44), U128.new(0xd732290fbacaf133, 0xa97c177947ad4095),
                U128.new(0x867f59a9d4bed6c0, 0x49ed8eabcccc485d), U128.new(0xa81f301449ee8c70, 0x5c68f256bfff5a74),
                U128.new(0xd226fc195c6a2f8c, 0x73832eec6fff3111), U128.new(0x83585d8fd9c25db7, 0xc831fd53c5ff7eab),
                U128.new(0xa42e74f3d032f525, 0xba3e7ca8b77f5e55), U128.new(0xcd3a1230c43fb26f, 0x28ce1bd2e55f35eb),
                U128.new(0x80444b5e7aa7cf85, 0x7980d163cf5b81b3), U128.new(0xa0555e361951c366, 0xd7e105bcc332621f),
                U128.new(0xc86ab5c39fa63440, 0x8dd9472bf3fefaa7), U128.new(0xfa856334878fc150, 0xb14f98f6f0feb951),
                U128.new(0x9c935e00d4b9d8d2, 0x6ed1bf9a569f33d3), U128.new(0xc3b8358109e84f07, 0xa862f80ec4700c8),
                U128.new(0xf4a642e14c6262c8, 0xcd27bb612758c0fa), U128.new(0x98e7e9cccfbd7dbd, 0x8038d51cb897789c),
                U128.new(0xbf21e44003acdd2c, 0xe0470a63e6bd56c3), U128.new(0xeeea5d5004981478, 0x1858ccfce06cac74),
                U128.new(0x95527a5202df0ccb, 0xf37801e0c43ebc8), U128.new(0xbaa718e68396cffd, 0xd30560258f54e6ba),
                U128.new(0xe950df20247c83fd, 0x47c6b82ef32a2069), U128.new(0x91d28b7416cdd27e, 0x4cdc331d57fa5441),
                U128.new(0xb6472e511c81471d, 0xe0133fe4adf8e952), U128.new(0xe3d8f9e563a198e5, 0x58180fddd97723a6),
                U128.new(0x8e679c2f5e44ff8f, 0x570f09eaa7ea7648),
            };
        };

        /// Nigel Tao's simple decimal conversion: exact, used when the other
        /// paths cannot round.
        const convert_slow = struct {
            const BiasedFp = common.BiasedFp;
            const Decimal = decimal.Decimal;

            const max_shift = 60;
            const num_powers = 19;
            const powers = [_]u8{ 0, 3, 6, 9, 13, 16, 19, 23, 26, 29, 33, 36, 39, 43, 46, 49, 53, 56, 59 };

            pub fn getShift(n: usize) usize {
                return if (n < num_powers) powers[n] else max_shift;
            }

            pub fn convertSlow(comptime T: type, s: []const u8) BiasedFp(T) {
                @branchHint(.cold);
                const MantissaT = common.mantissaType(T);
                const min_exponent = -(1 << (math.floatExponentBits(T) - 1)) + 1;
                const infinite_power = (1 << math.floatExponentBits(T)) - 1;
                const fractional_bits = math.floatFractionalBits(T);

                var d = Decimal(T).parse(s);
                if (d.num_digits == 0 or d.decimal_point < Decimal(T).min_exponent) {
                    return BiasedFp(T).zero();
                } else if (d.decimal_point >= Decimal(T).max_exponent) {
                    return BiasedFp(T).inf(T);
                }

                var exp2: i32 = 0;
                // Scale into [1/2, 1].
                while (d.decimal_point > 0) {
                    const n = @as(usize, @intCast(d.decimal_point));
                    const shift = getShift(n);
                    d.rightShift(shift);
                    if (d.decimal_point < -Decimal(T).decimal_point_range) return BiasedFp(T).zero();
                    exp2 += @as(i32, @intCast(shift));
                }
                while (d.decimal_point <= 0) {
                    const shift = blk: {
                        if (d.decimal_point == 0) {
                            break :blk switch (d.digits[0]) {
                                5...9 => break,
                                0, 1 => @as(usize, 2),
                                else => 1,
                            };
                        } else {
                            const n = @as(usize, @intCast(-d.decimal_point));
                            break :blk getShift(n);
                        }
                    };
                    d.leftShift(shift);
                    if (d.decimal_point > Decimal(T).decimal_point_range) return BiasedFp(T).inf(T);
                    exp2 -= @as(i32, @intCast(shift));
                }
                // The binary format's significand is in [1, 2].
                exp2 -= 1;
                while (min_exponent + 1 > exp2) {
                    var n = @as(usize, @intCast((min_exponent + 1) - exp2));
                    if (n > max_shift) n = max_shift;
                    d.rightShift(n);
                    exp2 += @as(i32, @intCast(n));
                }
                if (exp2 - min_exponent >= infinite_power) return BiasedFp(T).inf(T);

                d.leftShift(fractional_bits + 1);
                var mantissa = d.round();
                if (mantissa >= (@as(MantissaT, 1) << (fractional_bits + 1))) {
                    // The rounding carried past the hidden bit.
                    d.rightShift(1);
                    exp2 += 1;
                    mantissa = d.round();
                    if ((exp2 - min_exponent) >= infinite_power) return BiasedFp(T).inf(T);
                }
                var power2 = exp2 - min_exponent;
                if (mantissa < (@as(MantissaT, 1) << fractional_bits)) power2 -= 1;
                mantissa &= (@as(MantissaT, 1) << math.floatMantissaBits(T)) - 1;
                return .{ .f = mantissa, .e = power2 };
            }
        };

        /// `0xMMM.NNNpEEE`, rounded to nearest, ties to even.
        const convert_hex = struct {
            const Number = common.Number;

            pub fn convertHex(comptime T: type, n_: Number(T)) T {
                const MantissaT = common.mantissaType(T);
                var n = n_;
                if (n.mantissa == 0) return if (n.negative) -0.0 else 0.0;

                const max_exp = math.floatExponentMax(T);
                const min_exp = math.floatExponentMin(T);
                const mantissa_bits = math.floatMantissaBits(T);
                const fractional_bits = math.floatFractionalBits(T);
                const exp_bits = math.floatExponentBits(T);
                const exp_bias = min_exp - 1;

                n.exponent += fractional_bits;

                // A leading 1, the fraction, and two rounding bits, the
                // lowest sticky.
                while (n.mantissa != 0 and n.mantissa >> (mantissa_bits + 2) == 0) {
                    n.mantissa <<= 1;
                    n.exponent -= 1;
                }
                if (n.many_digits) n.mantissa |= 1;
                while (n.mantissa >> (1 + fractional_bits + 2) != 0) {
                    n.mantissa = (n.mantissa >> 1) | (n.mantissa & 1);
                    n.exponent += 1;
                }

                // Denormalize below the minimum exponent.
                while (n.mantissa > 1 and n.exponent < min_exp - 2) {
                    n.mantissa = (n.mantissa >> 1) | (n.mantissa & 1);
                    n.exponent += 1;
                }

                var round = n.mantissa & 3;
                n.mantissa >>= 2;
                round |= n.mantissa & 1;
                n.exponent += 2;
                if (round == 3) {
                    n.mantissa += 1;
                    if (n.mantissa == 1 << (1 + fractional_bits)) {
                        n.mantissa >>= 1;
                        n.exponent += 1;
                    }
                }

                if (n.mantissa >> fractional_bits == 0) n.exponent = exp_bias;
                if (n.exponent > max_exp) return if (n.negative) -math.inf(T) else math.inf(T);

                var bits = n.mantissa & ((1 << mantissa_bits) - 1);
                bits |= @as(MantissaT, @intCast((n.exponent - exp_bias) & ((1 << exp_bits) - 1))) << mantissa_bits;
                if (n.negative) bits |= 1 << (mantissa_bits + exp_bits);
                return common.floatFromUnsigned(T, MantissaT, bits);
            }
        };

        const decimal = struct {
            /// A big decimal holding enough digits to round any `T`.
            pub fn Decimal(comptime T: type) type {
                const MantissaT = common.mantissaType(T);
                debug.assert(MantissaT == u64 or MantissaT == u128);

                return struct {
                    const Self = @This();

                    /// The digits that round any `T` unambiguously, plus one.
                    pub const max_digits = if (MantissaT == u64) 768 else 11564;
                    pub const max_digits_without_overflow = if (MantissaT == u64) 19 else 38;
                    pub const decimal_point_range = if (MantissaT == u64) 2047 else 32767;
                    pub const min_exponent = if (MantissaT == u64) -324 else -4966;
                    pub const max_exponent = if (MantissaT == u64) 310 else 4934;
                    pub const max_decimal_digits = if (MantissaT == u64) 18 else 37;

                    num_digits: usize,
                    decimal_point: i32,
                    truncated: bool,
                    /// Each in [0, 9].
                    digits: [max_digits]u8,

                    pub fn new() Self {
                        return .{
                            .num_digits = 0,
                            .decimal_point = 0,
                            .truncated = false,
                            .digits = @splat(0),
                        };
                    }

                    pub fn tryAddDigit(self: *Self, digit: u8) void {
                        if (self.num_digits < max_digits) self.digits[self.num_digits] = digit;
                        self.num_digits += 1;
                    }

                    pub fn trim(self: *Self) void {
                        debug.assert(self.num_digits <= max_digits);
                        while (self.num_digits != 0 and self.digits[self.num_digits - 1] == 0) {
                            self.num_digits -= 1;
                        }
                    }

                    pub fn round(self: *Self) MantissaT {
                        if (self.num_digits == 0 or self.decimal_point < 0) {
                            return 0;
                        } else if (self.decimal_point > max_decimal_digits) {
                            return math.maxInt(MantissaT);
                        }
                        const dp = @as(usize, @intCast(self.decimal_point));
                        var n: MantissaT = 0;
                        var i: usize = 0;
                        while (i < dp) : (i += 1) {
                            n *= 10;
                            if (i < self.num_digits) n += @as(MantissaT, self.digits[i]);
                        }
                        var round_up = false;
                        if (dp < self.num_digits) {
                            round_up = self.digits[dp] >= 5;
                            if (self.digits[dp] == 5 and dp + 1 == self.num_digits) {
                                round_up = self.truncated or ((dp != 0) and (1 & self.digits[dp - 1] != 0));
                            }
                        }
                        if (round_up) n += 1;
                        return n;
                    }

                    /// `self * 2^shift`.
                    pub fn leftShift(self: *Self, shift: usize) void {
                        if (self.num_digits == 0) return;
                        const num_new_digits = self.numberOfDigitsLeftShift(shift);
                        var read_index = self.num_digits;
                        var write_index = self.num_digits + num_new_digits;
                        var n: MantissaT = 0;
                        while (read_index != 0) {
                            read_index -= 1;
                            write_index -= 1;
                            n += math.shl(MantissaT, self.digits[read_index], shift);
                            const quotient = n / 10;
                            const remainder = n - (10 * quotient);
                            if (write_index < max_digits) {
                                self.digits[write_index] = @as(u8, @intCast(remainder));
                            } else if (remainder > 0) {
                                self.truncated = true;
                            }
                            n = quotient;
                        }
                        while (n > 0) {
                            write_index -= 1;
                            const quotient = n / 10;
                            const remainder = n - (10 * quotient);
                            if (write_index < max_digits) {
                                self.digits[write_index] = @as(u8, @intCast(remainder));
                            } else if (remainder > 0) {
                                self.truncated = true;
                            }
                            n = quotient;
                        }
                        self.num_digits += num_new_digits;
                        if (self.num_digits > max_digits) self.num_digits = max_digits;
                        self.decimal_point += @as(i32, @intCast(num_new_digits));
                        self.trim();
                    }

                    /// `self * 2^-shift`.
                    pub fn rightShift(self: *Self, shift: usize) void {
                        var read_index: usize = 0;
                        var write_index: usize = 0;
                        var n: MantissaT = 0;
                        while (math.shr(MantissaT, n, shift) == 0) {
                            if (read_index < self.num_digits) {
                                n = (10 * n) + self.digits[read_index];
                                read_index += 1;
                            } else if (n == 0) {
                                return;
                            } else {
                                while (math.shr(MantissaT, n, shift) == 0) {
                                    n *= 10;
                                    read_index += 1;
                                }
                                break;
                            }
                        }
                        self.decimal_point -= @as(i32, @intCast(read_index)) - 1;
                        if (self.decimal_point < -decimal_point_range) {
                            self.num_digits = 0;
                            self.decimal_point = 0;
                            self.truncated = false;
                            return;
                        }
                        const mask = math.shl(MantissaT, 1, shift) - 1;
                        while (read_index < self.num_digits) {
                            const new_digit = @as(u8, @intCast(math.shr(MantissaT, n, shift)));
                            n = (10 * (n & mask)) + self.digits[read_index];
                            read_index += 1;
                            self.digits[write_index] = new_digit;
                            write_index += 1;
                        }
                        while (n > 0) {
                            const new_digit = @as(u8, @intCast(math.shr(MantissaT, n, shift)));
                            n = 10 * (n & mask);
                            if (write_index < max_digits) {
                                self.digits[write_index] = new_digit;
                                write_index += 1;
                            } else if (new_digit > 0) {
                                self.truncated = true;
                            }
                        }
                        self.num_digits = write_index;
                        self.trim();
                    }

                    /// The digits and decimal point of a well-formed decimal `s`;
                    /// `parse.parseNumber` has checked its underscores.
                    pub fn parse(s: []const u8) Self {
                        var d = Self.new();
                        var stream = FloatStream.init(s);

                        stream.skipChars("0_");
                        while (stream.scanDigit(10)) |digit| d.tryAddDigit(digit);

                        if (stream.firstIs(".")) {
                            stream.advance(1);
                            const marker = stream.offsetTrue();
                            if (d.num_digits == 0) {
                                // Skip leading zeros, counting underscores as `scanDigit` does.
                                while (stream.firstIs("0_")) {
                                    if (stream.firstUnchecked() == '_') stream.underscore_count += 1;
                                    stream.advance(1);
                                }
                            }
                            while (stream.hasLen(8) and d.num_digits + 8 < max_digits) {
                                const v = stream.readU64Unchecked();
                                if (!common.isEightDigits(v)) break;
                                mem.writeInt(u64, d.digits[d.num_digits..][0..8], v - 0x3030_3030_3030_3030, .little);
                                d.num_digits += 8;
                                stream.advance(8);
                            }
                            while (stream.scanDigit(10)) |digit| d.tryAddDigit(digit);
                            d.decimal_point = @as(i32, @intCast(marker)) - @as(i32, @intCast(stream.offsetTrue()));
                        }
                        if (d.num_digits != 0) {
                            // Drop trailing zeros; `stream.offset` indexes `s`, underscores included.
                            var n_trailing_zeros: usize = 0;
                            var i = stream.offset - 1;
                            while (true) {
                                if (s[i] == '0') {
                                    n_trailing_zeros += 1;
                                } else if (s[i] != '.' and s[i] != '_') {
                                    break;
                                }
                                i -= 1;
                                if (i == 0) break;
                            }
                            d.decimal_point += @as(i32, @intCast(n_trailing_zeros));
                            d.num_digits -= n_trailing_zeros;
                            d.decimal_point += @as(i32, @intCast(d.num_digits));
                            if (d.num_digits > max_digits) {
                                d.truncated = true;
                                d.num_digits = max_digits;
                            }
                        }
                        if (stream.firstIsLower("e")) {
                            stream.advance(1);
                            var neg_exp = false;
                            if (stream.firstIs("-")) {
                                neg_exp = true;
                                stream.advance(1);
                            } else if (stream.firstIs("+")) {
                                stream.advance(1);
                            }
                            var exp_num: i32 = 0;
                            while (stream.scanDigit(10)) |digit| {
                                if (exp_num < 0x10000) exp_num = 10 * exp_num + digit;
                            }
                            d.decimal_point += if (neg_exp) -exp_num else exp_num;
                        }

                        var i = d.num_digits;
                        while (i < max_digits_without_overflow) : (i += 1) d.digits[i] = 0;
                        return d;
                    }

                    /// The decimal digits a left shift by `shift` adds: the
                    /// leading digits of 5^shift decide between two counts.
                    pub fn numberOfDigitsLeftShift(self: *Self, shift: usize) usize {
                        const ShiftCutoff = struct {
                            delta: u8,
                            cutoff: []const u8,
                        };
                        const pow2_to_pow5_table = [_]ShiftCutoff{
                            .{ .delta = 0, .cutoff = "" },
                            .{ .delta = 1, .cutoff = "5" },
                            .{ .delta = 1, .cutoff = "25" },
                            .{ .delta = 1, .cutoff = "125" },
                            .{ .delta = 2, .cutoff = "625" },
                            .{ .delta = 2, .cutoff = "3125" },
                            .{ .delta = 2, .cutoff = "15625" },
                            .{ .delta = 3, .cutoff = "78125" },
                            .{ .delta = 3, .cutoff = "390625" },
                            .{ .delta = 3, .cutoff = "1953125" },
                            .{ .delta = 4, .cutoff = "9765625" },
                            .{ .delta = 4, .cutoff = "48828125" },
                            .{ .delta = 4, .cutoff = "244140625" },
                            .{ .delta = 4, .cutoff = "1220703125" },
                            .{ .delta = 5, .cutoff = "6103515625" },
                            .{ .delta = 5, .cutoff = "30517578125" },
                            .{ .delta = 5, .cutoff = "152587890625" },
                            .{ .delta = 6, .cutoff = "762939453125" },
                            .{ .delta = 6, .cutoff = "3814697265625" },
                            .{ .delta = 6, .cutoff = "19073486328125" },
                            .{ .delta = 7, .cutoff = "95367431640625" },
                            .{ .delta = 7, .cutoff = "476837158203125" },
                            .{ .delta = 7, .cutoff = "2384185791015625" },
                            .{ .delta = 7, .cutoff = "11920928955078125" },
                            .{ .delta = 8, .cutoff = "59604644775390625" },
                            .{ .delta = 8, .cutoff = "298023223876953125" },
                            .{ .delta = 8, .cutoff = "1490116119384765625" },
                            .{ .delta = 9, .cutoff = "7450580596923828125" },
                            .{ .delta = 9, .cutoff = "37252902984619140625" },
                            .{ .delta = 9, .cutoff = "186264514923095703125" },
                            .{ .delta = 10, .cutoff = "931322574615478515625" },
                            .{ .delta = 10, .cutoff = "4656612873077392578125" },
                            .{ .delta = 10, .cutoff = "23283064365386962890625" },
                            .{ .delta = 10, .cutoff = "116415321826934814453125" },
                            .{ .delta = 11, .cutoff = "582076609134674072265625" },
                            .{ .delta = 11, .cutoff = "2910383045673370361328125" },
                            .{ .delta = 11, .cutoff = "14551915228366851806640625" },
                            .{ .delta = 12, .cutoff = "72759576141834259033203125" },
                            .{ .delta = 12, .cutoff = "363797880709171295166015625" },
                            .{ .delta = 12, .cutoff = "1818989403545856475830078125" },
                            .{ .delta = 13, .cutoff = "9094947017729282379150390625" },
                            .{ .delta = 13, .cutoff = "45474735088646411895751953125" },
                            .{ .delta = 13, .cutoff = "227373675443232059478759765625" },
                            .{ .delta = 13, .cutoff = "1136868377216160297393798828125" },
                            .{ .delta = 14, .cutoff = "5684341886080801486968994140625" },
                            .{ .delta = 14, .cutoff = "28421709430404007434844970703125" },
                            .{ .delta = 14, .cutoff = "142108547152020037174224853515625" },
                            .{ .delta = 15, .cutoff = "710542735760100185871124267578125" },
                            .{ .delta = 15, .cutoff = "3552713678800500929355621337890625" },
                            .{ .delta = 15, .cutoff = "17763568394002504646778106689453125" },
                            .{ .delta = 16, .cutoff = "88817841970012523233890533447265625" },
                            .{ .delta = 16, .cutoff = "444089209850062616169452667236328125" },
                            .{ .delta = 16, .cutoff = "2220446049250313080847263336181640625" },
                            .{ .delta = 16, .cutoff = "11102230246251565404236316680908203125" },
                            .{ .delta = 17, .cutoff = "55511151231257827021181583404541015625" },
                            .{ .delta = 17, .cutoff = "277555756156289135105907917022705078125" },
                            .{ .delta = 17, .cutoff = "1387778780781445675529539585113525390625" },
                            .{ .delta = 18, .cutoff = "6938893903907228377647697925567626953125" },
                            .{ .delta = 18, .cutoff = "34694469519536141888238489627838134765625" },
                            .{ .delta = 18, .cutoff = "173472347597680709441192448139190673828125" },
                            .{ .delta = 19, .cutoff = "867361737988403547205962240695953369140625" },
                            .{ .delta = 19, .cutoff = "4336808689942017736029811203479766845703125" },
                            .{ .delta = 19, .cutoff = "21684043449710088680149056017398834228515625" },
                            .{ .delta = 19, .cutoff = "108420217248550443400745280086994171142578125" },
                            .{ .delta = 20, .cutoff = "542101086242752217003726400434970855712890625" },
                            .{ .delta = 20, .cutoff = "2710505431213761085018632002174854278564453125" },
                            .{ .delta = 20, .cutoff = "13552527156068805425093160010874271392822265625" },
                            .{ .delta = 21, .cutoff = "67762635780344027125465800054371356964111328125" },
                            .{ .delta = 21, .cutoff = "338813178901720135627329000271856784820556640625" },
                            .{ .delta = 21, .cutoff = "1694065894508600678136645001359283924102783203125" },
                            .{ .delta = 22, .cutoff = "8470329472543003390683225006796419620513916015625" },
                            .{ .delta = 22, .cutoff = "42351647362715016953416125033982098102569580078125" },
                            .{ .delta = 22, .cutoff = "211758236813575084767080625169910490512847900390625" },
                            .{ .delta = 22, .cutoff = "1058791184067875423835403125849552452564239501953125" },
                            .{ .delta = 23, .cutoff = "5293955920339377119177015629247762262821197509765625" },
                            .{ .delta = 23, .cutoff = "26469779601696885595885078146238811314105987548828125" },
                            .{ .delta = 23, .cutoff = "132348898008484427979425390731194056570529937744140625" },
                            .{ .delta = 24, .cutoff = "661744490042422139897126953655970282852649688720703125" },
                            .{ .delta = 24, .cutoff = "3308722450212110699485634768279851414263248443603515625" },
                            .{ .delta = 24, .cutoff = "16543612251060553497428173841399257071316242218017578125" },
                            .{ .delta = 25, .cutoff = "82718061255302767487140869206996285356581211090087890625" },
                            .{ .delta = 25, .cutoff = "413590306276513837435704346034981426782906055450439453125" },
                            .{ .delta = 25, .cutoff = "2067951531382569187178521730174907133914530277252197265625" },
                            .{ .delta = 25, .cutoff = "10339757656912845935892608650874535669572651386260986328125" },
                            .{ .delta = 26, .cutoff = "51698788284564229679463043254372678347863256931304931640625" },
                            .{ .delta = 26, .cutoff = "258493941422821148397315216271863391739316284656524658203125" },
                            .{ .delta = 26, .cutoff = "1292469707114105741986576081359316958696581423282623291015625" },
                            .{ .delta = 27, .cutoff = "6462348535570528709932880406796584793482907116413116455078125" },
                            .{ .delta = 27, .cutoff = "32311742677852643549664402033982923967414535582065582275390625" },
                            .{ .delta = 27, .cutoff = "161558713389263217748322010169914619837072677910327911376953125" },
                            .{ .delta = 28, .cutoff = "807793566946316088741610050849573099185363389551639556884765625" },
                            .{ .delta = 28, .cutoff = "4038967834731580443708050254247865495926816947758197784423828125" },
                            .{ .delta = 28, .cutoff = "20194839173657902218540251271239327479634084738790988922119140625" },
                            .{ .delta = 28, .cutoff = "100974195868289511092701256356196637398170423693954944610595703125" },
                            .{ .delta = 29, .cutoff = "504870979341447555463506281780983186990852118469774723052978515625" },
                            .{ .delta = 29, .cutoff = "2524354896707237777317531408904915934954260592348873615264892578125" },
                            .{ .delta = 29, .cutoff = "12621774483536188886587657044524579674771302961744368076324462890625" },
                            .{ .delta = 30, .cutoff = "63108872417680944432938285222622898373856514808721840381622314453125" },
                            .{ .delta = 30, .cutoff = "315544362088404722164691426113114491869282574043609201908111572265625" },
                            .{ .delta = 30, .cutoff = "1577721810442023610823457130565572459346412870218046009540557861328125" },
                            .{ .delta = 31, .cutoff = "7888609052210118054117285652827862296732064351090230047702789306640625" },
                            .{ .delta = 31, .cutoff = "39443045261050590270586428264139311483660321755451150238513946533203125" },
                            .{ .delta = 31, .cutoff = "197215226305252951352932141320696557418301608777255751192569732666015625" },
                            .{ .delta = 32, .cutoff = "986076131526264756764660706603482787091508043886278755962848663330078125" },
                            .{ .delta = 32, .cutoff = "4930380657631323783823303533017413935457540219431393779814243316650390625" },
                            .{ .delta = 32, .cutoff = "24651903288156618919116517665087069677287701097156968899071216583251953125" },
                            .{ .delta = 32, .cutoff = "123259516440783094595582588325435348386438505485784844495356082916259765625" },
                            .{ .delta = 33, .cutoff = "616297582203915472977912941627176741932192527428924222476780414581298828125" },
                            .{ .delta = 33, .cutoff = "3081487911019577364889564708135883709660962637144621112383902072906494140625" },
                            .{ .delta = 33, .cutoff = "15407439555097886824447823540679418548304813185723105561919510364532470703125" },
                            .{ .delta = 34, .cutoff = "77037197775489434122239117703397092741524065928615527809597551822662353515625" },
                            .{ .delta = 34, .cutoff = "385185988877447170611195588516985463707620329643077639047987759113311767578125" },
                            .{ .delta = 34, .cutoff = "1925929944387235853055977942584927318538101648215388195239938795566558837890625" },
                            .{ .delta = 35, .cutoff = "9629649721936179265279889712924636592690508241076940976199693977832794189453125" },
                            .{ .delta = 35, .cutoff = "48148248609680896326399448564623182963452541205384704880998469889163970947265625" },
                            .{ .delta = 35, .cutoff = "240741243048404481631997242823115914817262706026923524404992349445819854736328125" },
                            .{ .delta = 35, .cutoff = "1203706215242022408159986214115579574086313530134617622024961747229099273681640625" },
                            .{ .delta = 36, .cutoff = "6018531076210112040799931070577897870431567650673088110124808736145496368408203125" },
                            .{ .delta = 36, .cutoff = "30092655381050560203999655352889489352157838253365440550624043680727481842041015625" },
                            .{ .delta = 36, .cutoff = "150463276905252801019998276764447446760789191266827202753120218403637409210205078125" },
                            .{ .delta = 37, .cutoff = "752316384526264005099991383822237233803945956334136013765601092018187046051025390625" },
                            .{ .delta = 37, .cutoff = "3761581922631320025499956919111186169019729781670680068828005460090935230255126953125" },
                            .{ .delta = 37, .cutoff = "18807909613156600127499784595555930845098648908353400344140027300454676151275634765625" },
                            .{ .delta = 38, .cutoff = "94039548065783000637498922977779654225493244541767001720700136502273380756378173828125" },
                            .{ .delta = 38, .cutoff = "470197740328915003187494614888898271127466222708835008603500682511366903781890869140625" },
                            .{ .delta = 38, .cutoff = "2350988701644575015937473074444491355637331113544175043017503412556834518909454345703125" },
                            .{ .delta = 38, .cutoff = "11754943508222875079687365372222456778186655567720875215087517062784172594547271728515625" },
                            .{ .delta = 39, .cutoff = "58774717541114375398436826861112283890933277838604376075437585313920862972736358642578125" },
                        };

                        debug.assert(shift < pow2_to_pow5_table.len);
                        const x = pow2_to_pow5_table[shift];
                        for (x.cutoff, 0..) |p5, i| {
                            if (i >= self.num_digits) {
                                return x.delta - 1;
                            } else if (self.digits[i] == p5 - '0') {
                                continue;
                            } else if (self.digits[i] < p5 - '0') {
                                return x.delta - 1;
                            } else {
                                return x.delta;
                            }
                        }
                        return x.delta;
                    }
                };
            }
        };
    };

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
            const R = if (T == f16 or T == f32) T else f64;
            const want: R = if (R == f64) v else val;
            if (parseFloat(R, tmp[0..len])) |back| {
                if (back == want) break;
            } else |_| {}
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

    /// `std.zig.c_translation` carries the `builtins` and `helpers` a
    /// translated C header imports, evaluated as upstream's are.
    #[test]
    fn the_c_translation_namespaces_follow_upstream() {
        let src = "const std = @import(\"std\");\n\
            const h = std.zig.c_translation.helpers;\nconst b = std.zig.c_translation.builtins;\n\
            comptime {\n\
            if (h.cast(u8, @as(c_int, 300)) != 44) @compileError(\"cast\");\n\
            if (h.cast(bool, @as(c_int, 2)) != true) @compileError(\"cast bool\");\n\
            if (@bitSizeOf(@TypeOf(h.promoteIntLiteral(c_int, 4294967296, .decimal))) != 64) @compileError(\"promote\");\n\
            if (@TypeOf(h.promoteIntLiteral(c_int, 0x80000000, .hex)) != c_uint) @compileError(\"promote hex\");\n\
            if (h.sizeof(c_int) != 4) @compileError(\"sizeof\");\n\
            if (h.div(@as(c_int, -7), @as(c_uint, 2)) != 2147483644) @compileError(\"div\");\n\
            if (h.rem(@as(c_int, -7), @as(c_int, 2)) != -1) @compileError(\"rem\");\n\
            if (h.signedRemainder(@as(c_int, -7), @as(c_int, 2)) != -1) @compileError(\"signedRemainder\");\n\
            if (@TypeOf(h.U_SUFFIX(1)) != c_uint) @compileError(\"U_SUFFIX\");\n\
            if (h.ArithmeticConversion(c_short, c_uint) != c_uint) @compileError(\"conversion\");\n\
            if (b.bswap32(0x11223344) != 0x44332211) @compileError(\"bswap32\");\n\
            if (b.clz(1) != 31 or b.popcount(7) != 3) @compileError(\"bits\");\n\
            if (b.expect(5, 1) != 5 or b.abs(-3) != 3) @compileError(\"expect\");\n\
            if (b.signbit(-0.0) != 1 or b.isnan(b.nanf(\"\")) != 1) @compileError(\"float\");\n\
            if (b.strlen(\"abc\") != 3) @compileError(\"strlen\");\n}";
        analyze_graph(root_graph(src).expect("parse"), &CompileOptions::default())
            .expect("c_translation");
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
        let want = "no module named 'std' available within module 'root'";
        assert_eq!(errs[0].message, want);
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
