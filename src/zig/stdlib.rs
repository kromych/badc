//! Bundled Zig `@import("builtin")` generator and pure-Zig `std` library.

use alloc::format;
use alloc::string::String;

use crate::badc_codegen::target::Target;

/// The runtime and standard library each have one Zig namespace and line map.
/// Preserve the blank line between declarations when joining their sources.
pub const COMPILER_RT_SOURCE: &str = concat!(
    include_str!("compiler_rt/math.zig"),
    "\n",
    include_str!("compiler_rt/wide_transcendentals.zig"),
    "\n",
    include_str!("compiler_rt/transcendentals.zig"),
    "\n",
    include_str!("compiler_rt/wide_arithmetic.zig"),
    "\n",
    include_str!("compiler_rt/rounding.zig"),
);

/// Generate the `@import("builtin")` module source for the options' target
/// and CPU.
pub fn builtin_source(opts: &super::CompileOptions) -> String {
    let (target, test_mode, mode) = (opts.target, opts.test_mode, opts.build_mode);
    let (arch_tag, os_tag, abi_tag, _) = target_tags(target);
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

/// The tags of `target`'s `std.Target.Cpu.Arch`, `Os.Tag`, `Abi`, and
/// `ObjectFormat`.
pub(crate) fn target_tags(
    target: Target,
) -> (&'static str, &'static str, &'static str, &'static str) {
    match target {
        Target::MacOSAarch64 => ("aarch64", "macos", "none", "macho"),
        Target::LinuxX64 => ("x86_64", "linux", "gnu", "elf"),
        Target::LinuxAarch64 => ("aarch64", "linux", "gnu", "elf"),
        Target::WindowsX64 => ("x86_64", "windows", "msvc", "coff"),
        Target::WindowsAarch64 => ("aarch64", "windows", "msvc", "coff"),
        Target::CorgosX64 => ("x86_64", "other", "none", "elf"),
        Target::CorgosAarch64 => ("aarch64", "other", "none", "elf"),
        Target::UefiX64 => ("x86_64", "uefi", "msvc", "coff"),
        Target::UefiAarch64 => ("aarch64", "uefi", "msvc", "coff"),
        Target::Wasm32 => ("wasm32", "freestanding", "none", "wasm"),
        Target::Wasm32Wasi => ("wasm32", "wasi", "musl", "wasm"),
        Target::Wasm64 => ("wasm64", "freestanding", "none", "wasm"),
        Target::Wasm64Wasi => ("wasm64", "wasi", "musl", "wasm"),
    }
}

/// The `builtin` module in the form Zig's compiler generates, over Zig's
/// own `std`: the target's baseline CPU, default OS version range, and
/// standard dynamic linker come from `std.Target`.
pub fn upstream_builtin_source(opts: &super::CompileOptions) -> String {
    let (target, test_mode) = (opts.target, opts.test_mode);
    let (output_mode, link_mode) = opts.output_mode.tags();
    let (arch, os, abi, ofmt) = target_tags(target);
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

/// The name of the bundled `std` in messages. Its other files have paths below it.
pub const BUNDLED_STD_PATH: &str = "<std>";

/// The root of the bundled `std`, which `@import("std")` loads.
pub const BUNDLED_STD_SOURCE: &str = include_str!("std/std.zig");

macro_rules! std_files {
    ($($path:literal),* $(,)?) => {
        &[$(($path, concat!("<std>/", $path), include_str!(concat!("std/", $path)))),*]
    };
}

/// The files that the root of the bundled `std` imports, directly or not: the
/// path from it, the name in messages, and the text. The analysis of a program
/// parses those that it reaches.
pub const BUNDLED_STD_FILES: &[(&str, &str, &str)] = std_files![
    "array_list.zig",
    "ascii.zig",
    "c.zig",
    "crypto.zig",
    "debug.zig",
    "fmt.zig",
    "fmt/float.zig",
    "fmt/parse_float.zig",
    "fs.zig",
    "hash_map.zig",
    "heap.zig",
    "heap/ArenaAllocator.zig",
    "heap/SafeAllocator.zig",
    "Io.zig",
    "Io/Dir.zig",
    "Io/File.zig",
    "Io/Writer.zig",
    "lang.zig",
    "log.zig",
    "math.zig",
    "mem.zig",
    "meta.zig",
    "os.zig",
    "process.zig",
    "process/Args.zig",
    "process/Environ.zig",
    "process/Preopens.zig",
    "Random.zig",
    "sort.zig",
    "start.zig",
    "Target.zig",
    "testing.zig",
    "time.zig",
    "unicode.zig",
    "unicode/utf16.zig",
    "zig.zig",
];

/// Whether `path` names a file of the bundled `std` in messages.
pub fn is_bundled_std(path: &str) -> bool {
    path.strip_prefix(BUNDLED_STD_PATH)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zig::graph::module_sub_path;
    use crate::zig::sema::BuildMode;
    use crate::zig::{
        CompileOptions, OutputMode, added_module, analyze_graph, collect_ast_imports, parse,
        root_graph,
    };

    /// The bundled `std` and each target's and mode's `builtin` parse and pass
    /// the checks of locals and labels, which a program that imports them
    /// leaves out.
    #[test]
    fn the_bundled_modules_parse_and_pass_the_checks() {
        let check = |name: &str, source: &str| {
            let ast = parse(source).expect(name);
            assert!(!ast.root_members.is_empty(), "{name}");
            let errors: Vec<_> = (ast.astgen_errors.iter())
                .map(|e| (source[..e.span.start as usize].lines().count(), &e.message))
                .collect();
            assert!(errors.is_empty(), "{name}: {errors:?}");
        };
        let root = ("std.zig", BUNDLED_STD_PATH, BUNDLED_STD_SOURCE);
        for (sub_path, name, source) in [&root].into_iter().chain(BUNDLED_STD_FILES) {
            check(name, source);
            let (imports, _) = collect_ast_imports(&parse(source).expect(name));
            for import in imports.iter().filter(|i| i.ends_with(".zig")) {
                let path = module_sub_path(sub_path, import);
                assert!(
                    BUNDLED_STD_FILES.iter().any(|f| f.0 == path),
                    "{name}: {import}"
                );
            }
        }
        check("compiler_rt", COMPILER_RT_SOURCE);
        for target in Target::ALL {
            for mode in [BuildMode::Debug, BuildMode::ReleaseFast] {
                for test_mode in [false, true] {
                    let base = CompileOptions::default()
                        .with_target(target)
                        .with_test_mode(test_mode)
                        .with_build_mode(mode);
                    check("builtin", &builtin_source(&base));
                    for output in [OutputMode::Exe, OutputMode::Obj, OutputMode::DynamicLib] {
                        let opts = base.clone().with_output_mode(output);
                        check("upstream builtin", &upstream_builtin_source(&opts));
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
        assert_eq!((path, &*source), (BUNDLED_STD_PATH, BUNDLED_STD_SOURCE));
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
