//! The preprocessor Zig 0.17.1's `translate-c` runs: the macros Aro
//! predefines (`lib/compiler/aro/aro/Compilation.zig`,
//! `generateBuiltinMacros`), those `translate-c` adds on its command line,
//! and the answers of Aro's feature-check operators. Aro emulates the
//! target's system compiler: clang on Darwin, gcc elsewhere.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write;

use super::cond::Operand;
use crate::c5::codegen::{CodeModel, Target};

/// What one unit's Aro configuration depends on.
#[derive(Debug, Clone)]
pub struct Unit {
    pub target: Target,
    /// `-m32`: the unit is i386.
    pub ilp32: bool,
    /// `__STDC_VERSION__`, `None` for C89.
    pub std_version: Option<u32>,
    /// The GNU dialect: no `-std=c..` names an ISO one.
    pub gnu: bool,
    pub hosted: bool,
    /// `-O` other than `-O0`, and `-Os` / `-Oz`.
    pub optimize: bool,
    pub optimize_size: bool,
    /// The macOS deployment target, `major << 16 | minor << 8 | patch`.
    pub macos_min: Option<u32>,
    pub short_wchar: bool,
    pub char_signed: bool,
    pub code_model: CodeModel,
    /// Zig's names of the CPU features the unit's CPU has.
    pub cpu: Vec<&'static str>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CInt {
    SChar,
    UChar,
    Short,
    UShort,
    Int,
    UInt,
    Long,
    ULong,
    LongLong,
    ULongLong,
}

/// Aro's `Target.FPSemantics`, in its `chooseValue` order.
#[derive(Clone, Copy)]
enum Fp {
    Half,
    Single,
    Double,
    X87,
    Quad,
}

impl Unit {
    fn clang(&self) -> bool {
        self.target == Target::MacOSAarch64
    }

    fn has(&self, feature: &str) -> bool {
        self.cpu.contains(&feature)
    }

    fn lp64(&self) -> bool {
        !self.ilp32 && !self.target.is_windows()
    }

    fn bits(&self, t: CInt) -> u32 {
        match t {
            CInt::SChar | CInt::UChar => 8,
            CInt::Short | CInt::UShort => 16,
            CInt::Int | CInt::UInt => 32,
            CInt::Long | CInt::ULong if self.lp64() => 64,
            CInt::Long | CInt::ULong => 32,
            CInt::LongLong | CInt::ULongLong => 64,
        }
    }

    fn wchar(&self) -> CInt {
        match self.target {
            _ if self.short_wchar || self.target.is_windows() => CInt::UShort,
            Target::LinuxAarch64 => CInt::UInt,
            _ => CInt::Int,
        }
    }

    fn wint(&self) -> CInt {
        match self.target {
            Target::MacOSAarch64 => CInt::Int,
            _ if self.target.is_windows() => CInt::UShort,
            _ => CInt::UInt,
        }
    }

    /// `intmax_t`, `ptrdiff_t` and `intptr_t`.
    fn word(&self, unsigned: bool) -> CInt {
        match (self.ilp32, self.lp64()) {
            (true, _) => [CInt::Int, CInt::UInt][unsigned as usize],
            (_, true) => [CInt::Long, CInt::ULong][unsigned as usize],
            _ => [CInt::LongLong, CInt::ULongLong][unsigned as usize],
        }
    }

    /// `intmax_t`: `long long` where `long` is narrower.
    fn intmax(&self, unsigned: bool) -> CInt {
        match self.lp64() {
            true => [CInt::Long, CInt::ULong][unsigned as usize],
            false => [CInt::LongLong, CInt::ULongLong][unsigned as usize],
        }
    }

    /// The 64-bit type: Darwin's is `long long`.
    fn int64(&self, unsigned: bool) -> CInt {
        match self.lp64() && !self.clang() {
            true => [CInt::Long, CInt::ULong][unsigned as usize],
            false => [CInt::LongLong, CInt::ULongLong][unsigned as usize],
        }
    }

    fn least(&self, bits: u32, unsigned: bool) -> CInt {
        match bits {
            8 => [CInt::SChar, CInt::UChar][unsigned as usize],
            16 => [CInt::Short, CInt::UShort][unsigned as usize],
            32 => [CInt::Int, CInt::UInt][unsigned as usize],
            _ => self.int64(unsigned),
        }
    }

    fn long_double(&self) -> Fp {
        match self.target {
            Target::LinuxX64 | Target::WindowsX64 => Fp::X87,
            Target::LinuxAarch64 => Fp::Quad,
            _ => Fp::Double,
        }
    }

    fn float128(&self) -> bool {
        matches!(self.target, Target::LinuxX64 | Target::LinuxAarch64)
    }

    /// Aro's `isPICdefault`: Darwin and Windows on 64-bit targets.
    fn pic(&self) -> bool {
        !self.ilp32 && !matches!(self.target, Target::LinuxX64 | Target::LinuxAarch64)
    }

    fn spell(&self, t: CInt) -> &'static str {
        match t {
            CInt::SChar => "signed char",
            CInt::UChar => "unsigned char",
            CInt::Short => "short",
            CInt::UShort => "unsigned short",
            CInt::Int => "int",
            CInt::UInt => "unsigned int",
            CInt::Long => "long",
            CInt::ULong => "unsigned long",
            CInt::LongLong => "long long",
            CInt::ULongLong => "unsigned long long",
        }
    }

    fn unsigned(t: CInt) -> bool {
        matches!(
            t,
            CInt::UChar | CInt::UShort | CInt::UInt | CInt::ULong | CInt::ULongLong
        )
    }

    fn suffix(&self, t: CInt) -> &'static str {
        match t {
            CInt::UInt => "U",
            CInt::Long => "L",
            CInt::ULong => "UL",
            CInt::LongLong => "LL",
            CInt::ULongLong => "ULL",
            _ => "",
        }
    }

    fn modifier(&self, t: CInt) -> &'static str {
        match t {
            CInt::SChar | CInt::UChar => "hh",
            CInt::Short | CInt::UShort => "h",
            CInt::Int | CInt::UInt => "",
            CInt::Long | CInt::ULong => "l",
            CInt::LongLong | CInt::ULongLong => "ll",
        }
    }

    fn max(&self, t: CInt) -> u64 {
        let bits = self.bits(t);
        match Self::unsigned(t) {
            true => u64::MAX >> (64 - bits),
            false => u64::MAX >> (65 - bits),
        }
    }

    /// The text of Aro's `<builtin>` source.
    pub fn builtin_source(&self) -> String {
        let mut w = String::new();
        w.push_str("#define __VERSION__ \"Aro aro-zig\"\n#define __Aro__\n");
        w.push_str("#define __STDC__ 1\n");
        let _ = writeln!(w, "#define __STDC_HOSTED__ {}", self.hosted as u8);
        w.push_str(
            "#define __STDC_UTF_16__ 1\n#define __STDC_UTF_32__ 1\n\
             #define __STDC_EMBED_NOT_FOUND__ 0\n#define __STDC_EMBED_FOUND__ 1\n\
             #define __STDC_EMBED_EMPTY__ 2\n",
        );
        if self.clang() && self.std_version.is_some_and(|v| v >= 201112) {
            w.push_str("#define __STDC_NO_THREADS__ 1\n");
        }
        let version = match self.std_version {
            None => None,
            Some(202500) => Some("202400L".into()),
            Some(v) => Some(format!("{v}L")),
        };
        if let Some(v) = version {
            let _ = writeln!(w, "#define __STDC_VERSION__ {v}");
        }
        self.system_defines(&mut w);
        w
    }

    fn system_defines(&self, w: &mut String) {
        let define = |w: &mut String, name: &str| {
            let _ = writeln!(w, "#define {name} 1");
        };
        let define_std = |w: &mut String, name: &str| {
            if self.gnu {
                let _ = writeln!(w, "#define {name} 1");
            }
            let _ = writeln!(w, "#define __{name} 1\n#define __{name}__ 1");
        };
        let (major, minor, patch) = if self.clang() { (4, 2, 1) } else { (7, 1, 0) };
        let _ = writeln!(
            w,
            "#define __GNUC__ {major}\n#define __GNUC_MINOR__ {minor}\n\
             #define __GNUC_PATCHLEVEL__ {patch}"
        );
        w.push_str(
            "#define __ARO_EMULATE_NO__ 0\n#define __ARO_EMULATE_CLANG__ 1\n\
             #define __ARO_EMULATE_GCC__ 2\n#define __ARO_EMULATE_MSVC__ 3\n",
        );
        let emulate = if self.clang() { "CLANG" } else { "GCC" };
        let _ = writeln!(w, "#define __ARO_EMULATE__ __ARO_EMULATE_{emulate}__");
        w.push_str("#define __building_module(x) 0\n");
        if self.optimize {
            define(w, "__OPTIMIZE__");
        }
        if self.optimize_size {
            define(w, "__OPTIMIZE_SIZE__");
        }
        if self.clang() {
            for (name, on) in [
                ("TARGET_OS_WIN32", false),
                ("TARGET_OS_WINDOWS", false),
                ("TARGET_OS_LINUX", false),
                ("TARGET_OS_UNIX", false),
                ("TARGET_OS_MAC", true),
                ("TARGET_OS_OSX", true),
                ("TARGET_OS_IPHONE", false),
                ("TARGET_OS_IOS", false),
                ("TARGET_OS_TV", false),
                ("TARGET_OS_WATCH", false),
                ("TARGET_OS_VISION", false),
                ("TARGET_OS_DRIVERKIT", false),
                ("TARGET_OS_MACCATALYST", false),
                ("TARGET_OS_SIMULATOR", false),
                ("TARGET_OS_EMBEDDED", false),
                ("TARGET_OS_NANO", false),
                ("TARGET_IPHONE_SIMULATOR", false),
                ("TARGET_OS_UIKITFORMAC", false),
                ("TARGET_OS_UEFI", false),
            ] {
                let _ = writeln!(w, "#define {name} {}", on as u8);
            }
        }
        match self.target {
            Target::LinuxX64 | Target::LinuxAarch64 => define_std(w, "linux"),
            Target::WindowsX64 | Target::WindowsAarch64 => {
                define(w, "_WIN32");
                define(w, "_WIN64");
                define_std(w, "WIN32");
                define_std(w, "WINNT");
                define_std(w, "WIN64");
                for name in ["__MINGW64__", "__MSVCRT__", "__MINGW32__"] {
                    define(w, name);
                }
                w.push_str("#define __declspec(a) __attribute__((a))\n");
                for cc in ["cdecl", "stdcall", "fastcall", "thiscall"] {
                    let _ = writeln!(
                        w,
                        "#define _{cc} __attribute__((__{cc}__))\n\
                         #define __{cc} __attribute__((__{cc}__))"
                    );
                }
            }
            Target::MacOSAarch64 => {
                define(w, "__APPLE__");
                w.push_str("#define __APPLE_CC__ 6000\n");
                let v = self.macos_min.unwrap_or(15 << 16);
                let (major, minor, patch) = (v >> 16, (v >> 8) & 0xff, v & 0xff);
                let version = if major < 10 || (major == 10 && minor < 10) {
                    format!("{major}{}{}", minor.min(9), patch.min(9))
                } else {
                    format!("{major:02}{:02}{:02}", minor.min(99), patch.min(99))
                };
                let _ = writeln!(
                    w,
                    "#define __ENVIRONMENT_MAC_OS_X_VERSION_MIN_REQUIRED__ {version}\n\
                     #define __ENVIRONMENT_OS_VERSION_MIN_REQUIRED__ {version}"
                );
            }
        }
        if matches!(self.target, Target::LinuxX64 | Target::LinuxAarch64) {
            define_std(w, "unix");
        }
        match self.target.is_aarch64() {
            true => self.aarch64_defines(w),
            false => self.x86_defines(w, define_std),
        }
        if self.lp64() {
            define(w, "_LP64");
            define(w, "__LP64__");
        } else if self.ilp32 {
            define(w, "_ILP32");
            define(w, "__ILP32__");
        }
        if self.float128() {
            define(w, "__FLOAT128__");
        }
        w.push_str(
            "#define __ORDER_LITTLE_ENDIAN__ 1234\n#define __ORDER_BIG_ENDIAN__ 4321\n\
             #define __ORDER_PDP_ENDIAN__ 3412\n\
             #define __BYTE_ORDER__ __ORDER_LITTLE_ENDIAN__\n#define __LITTLE_ENDIAN__ 1\n",
        );
        match self.target {
            Target::LinuxX64 | Target::LinuxAarch64 => define(w, "__ELF__"),
            Target::MacOSAarch64 => {
                define(w, "__MACH__");
                w.push_str(
                    "#define __nonnull _Nonnull\n#define __null_unspecified _Null_unspecified\n\
                     #define __nullable _Nullable\n",
                );
            }
            _ => {}
        }
        for (i, order) in [
            "RELAXED", "CONSUME", "ACQUIRE", "RELEASE", "ACQ_REL", "SEQ_CST",
        ]
        .iter()
        .enumerate()
        {
            let _ = writeln!(w, "#define __ATOMIC_{order} {i}");
        }
        for ty in [
            "BOOL", "CHAR", "CHAR16_T", "CHAR32_T", "WCHAR_T", "WINT_T", "SHORT", "INT", "LONG",
            "LLONG", "POINTER",
        ] {
            let _ = writeln!(w, "#define __ATOMIC_{ty}_LOCK_FREE 1");
        }
        if self.std_version.is_some_and(|v| v >= 202311) {
            w.push_str("#define __ATOMIC_CHAR8_T_LOCK_FREE 1\n");
        }
        self.type_defines(w);
        if self.pic() {
            w.push_str("#define __pic__ 2\n#define __PIC__ 2\n");
        }
        if self.clang() {
            define(w, "__BLOCKS__");
        }
    }

    fn x86_defines(&self, w: &mut String, define_std: impl Fn(&mut String, &str)) {
        let model = match self.code_model {
            CodeModel::Small => "small",
            CodeModel::Kernel => "kernel",
        };
        let _ = writeln!(w, "#define __code_model_{model}__ 1");
        match self.ilp32 {
            false => {
                for name in ["__amd64__", "__amd64", "__x86_64__", "__x86_64"] {
                    let _ = writeln!(w, "#define {name} 1");
                }
            }
            true => define_std(w, "i386"),
        }
        w.push_str(
            "#define __SEG_GS 1\n#define __SEG_FS 1\n\
             #define __seg_gs __attribute__((address_space(256)))\n\
             #define __seg_fs __attribute__((address_space(257)))\n",
        );
        if self.has("sahf") {
            w.push_str("#define __LAHF_SAHF__ 1\n");
        }
        for (feature, name) in feature_macros(X86_FEATURE_MACROS) {
            if self.has(feature) {
                match name {
                    Some(name) => writeln!(w, "#define {name} 1"),
                    None => writeln!(w, "#define __{}__ 1", feature.to_ascii_uppercase()),
                }
                .ok();
            }
        }
        let apx = ["egpr", "push2pop2", "ppx", "ndd", "ccmp", "nf", "cf", "zu"];
        if apx.iter().all(|f| self.has(f)) {
            w.push_str("#define __APX_F__ 1\n");
        }
        if self.has("egpr") && self.has("inline_asm_use_gpr32") {
            w.push_str("#define __APX_INLINE_ASM_USE_GPR32__ 1\n");
        }
        if self.has("cx8") {
            w.push_str("#define __GCC_HAVE_SYNC_COMPARE_AND_SWAP_8 1\n");
        }
        // Aro names `_8` for `cx16` as well.
        if self.has("cx16") && !self.ilp32 {
            w.push_str("#define __GCC_HAVE_SYNC_COMPARE_AND_SWAP_8 1\n");
        }
        if self.float128() {
            w.push_str("#define __SIZEOF_FLOAT128__ 16\n");
        }
    }

    fn aarch64_defines(&self, w: &mut String) {
        for name in [
            "__aarch64__",
            "__ARM_64BIT_STATE",
            "__ARM_ARCH_ISA_A64",
            "__ARM_FEATURE_CLZ",
            "__ARM_FEATURE_FMA",
        ] {
            let _ = writeln!(w, "#define {name} 1");
        }
        w.push_str(
            "#define __ARM_FEATURE_LDREX 0xf\n#define __ARM_FEATURE_IDIV 1\n\
             #define __ARM_FEATURE_DIV 1\n#define __ARM_STATE_ZA 1\n#define __ARM_STATE_ZT0 1\n\
             #define __ARM_ALIGN_MAX_STACK_PWR 4\n#define __ARM_FEATURE_NUMERIC_MAXMIN 1\n\
             #define __ARM_FEATURE_DIRECTED_ROUNDING 1\n\
             #define __ARM_ACLE_VERSION(year,quarter,patch) \
             (100 * (year) + 10 * (quarter) + (patch))\n#define __ARM_ACLE 202420\n",
        );
        let arch = if self.has("v9a") { 9 } else { 8 };
        let profile = if self.has("v8r") { 'R' } else { 'A' };
        let _ = writeln!(
            w,
            "#define __ARM_ARCH {arch}\n#define __ARM_ARCH_PROFILE '{profile}'"
        );
        if self.has("v8_3a") {
            w.push_str("#define __ARM_FEATURE_COMPLEX 1\n#define __ARM_FEATURE_JCVT 1\n");
        }
        w.push_str("#define __AARCH64EL__ 1\n");
        if self.clang() {
            w.push_str(
                "#define __AARCH64_SIMD__ 1\n#define __ARM64_ARCH_8__ 1\n\
                 #define __ARM_NEON__ 1\n#define __arm64 1\n#define __arm64__ 1\n",
            );
        }
        let model = match self.code_model {
            CodeModel::Small => "SMALL",
            CodeModel::Kernel => "KERNEL",
        };
        let _ = writeln!(w, "#define __AARCH64_CMODEL_{model}__ 1");
        if self.has("fp_armv8") {
            w.push_str("#define __ARM_FP 0xE\n");
        }
        if self.has("neon") {
            w.push_str("#define __ARM_NEON 1\n#define __ARM_NEON_FP 0xE\n");
        }
        if self.has("bf16") {
            w.push_str(
                "#define __ARM_FEATURE_BF16 1\n#define __ARM_FEATURE_BF16_VECTOR_ARITHMETIC 1\n\
                 #define __ARM_BF16_FORMAT_ALTERNATIVE 1\n\
                 #define __ARM_FEATURE_BF16_SCALAR_ARITHMETIC 1\n",
            );
            if self.has("sve") {
                w.push_str("#define __ARM_FEATURE_SVE_BF16 1\n");
            }
        }
        let gated: [(&[&str], &str); 9] = [
            (&["sve2", "sve_aes"], "__ARM_FEATURE_SVE2_AES"),
            (&["sve2", "sve_bitperm"], "__ARM_FEATURE_SVE2_BITPERM"),
            (&["sme"], "__ARM_FEATURE_SME"),
            (&["sme"], "__ARM_FEATURE_LOCALLY_STREAMING"),
            (&["fmv"], "__HAVE_FUNCTION_MULTI_VERSIONING"),
            (&["sha3"], "__ARM_FEATURE_SHA3"),
            (&["sha3"], "__ARM_FEATURE_SHA512"),
            (&["sm4"], "__ARM_FEATURE_SM3"),
            (&["sm4"], "__ARM_FEATURE_SM4"),
        ];
        for (features, name) in gated {
            if features.iter().all(|f| self.has(f)) {
                let _ = writeln!(w, "#define {name} 1");
            }
        }
        if !self.has("strict_align") {
            w.push_str("#define __ARM_FEATURE_UNALIGNED 1\n");
        }
        if self.has("neon") && self.has("fullfp16") {
            w.push_str("#define __ARM_FEATURE_FP16_VECTOR_ARITHMETIC 1\n");
        }
        if self.has("rcpc3") {
            w.push_str("#define __ARM_FEATURE_RCPC 3\n");
        } else if self.has("rcpc") {
            w.push_str("#define __ARM_FEATURE_RCPC 1\n");
        }
        for (feature, name) in feature_macros(AARCH64_FEATURE_MACROS) {
            if self.has(feature) {
                let upper = feature.to_ascii_uppercase();
                writeln!(w, "#define __ARM_FEATURE_{} 1", name.unwrap_or(&upper)).ok();
            }
        }
        let _ = writeln!(
            w,
            "#define __ARM_SIZEOF_MINIMAL_ENUM 4\n#define __ARM_SIZEOF_WCHAR_T {}",
            self.bits(self.wchar()) / 8
        );
    }

    fn type_defines(&self, w: &mut String) {
        if !self.char_signed {
            w.push_str("#define __CHAR_UNSIGNED__ 1\n");
        }
        if Self::unsigned(self.wchar()) {
            w.push_str("#define __WCHAR_UNSIGNED__ 1\n");
        }
        if Self::unsigned(self.wint()) {
            w.push_str("#define __WINT_UNSIGNED__ 1\n");
        }
        w.push_str("#define __CHAR_BIT__ 8\n#define __BOOL_WIDTH__ 8\n");
        let (size, intptr) = (self.word(true), self.word(false));
        for (name, t) in [
            ("SCHAR", CInt::SChar),
            ("SHRT", CInt::Short),
            ("INT", CInt::Int),
            ("LONG", CInt::Long),
            ("LONG_LONG", CInt::LongLong),
            ("WCHAR", self.wchar()),
            ("WINT", self.wint()),
            ("INTMAX", self.intmax(false)),
            ("SIZE", size),
            ("UINTMAX", self.intmax(true)),
            ("PTRDIFF", intptr),
            ("INTPTR", intptr),
            ("UINTPTR", size),
            ("SIG_ATOMIC", CInt::Int),
        ] {
            self.int_max(w, name, t);
            let _ = writeln!(w, "#define __{name}_WIDTH__ {}", self.bits(t));
        }
        w.push_str("#define __BITINT_MAXWIDTH__ 65535\n");
        let pointer = if self.ilp32 { 4 } else { 8 };
        let long_double = match self.long_double() {
            Fp::X87 => 10,
            Fp::Quad => 16,
            _ => 8,
        };
        for (name, size) in [
            ("FLOAT", 4),
            ("DOUBLE", 8),
            ("LONG_DOUBLE", long_double),
            ("SHORT", 2),
            ("INT", 4),
            ("LONG", self.bits(CInt::Long) / 8),
            ("LONG_LONG", 8),
            ("POINTER", pointer),
            ("PTRDIFF_T", pointer),
            ("SIZE_T", pointer),
            ("WCHAR_T", self.bits(self.wchar()) / 8),
            ("WINT_T", self.bits(self.wint()) / 8),
        ] {
            let _ = writeln!(w, "#define __SIZEOF_{name}__ {size}");
        }
        if !self.ilp32 {
            w.push_str("#define __SIZEOF_INT128__ 16\n");
        }
        // Aro spells the `INTMAX` literal macros by `intptr_t`.
        let (intmax, uintmax) = (self.intmax(false), self.intmax(true));
        for (name, t) in [
            ("__INTPTR_TYPE__", intptr),
            ("__UINTPTR_TYPE__", size),
            ("__INTMAX_TYPE__", intmax),
        ] {
            let _ = writeln!(w, "#define {name} {}", self.spell(t));
        }
        self.literal_macros(w, "__INTMAX", intptr);
        let _ = writeln!(w, "#define __UINTMAX_TYPE__ {}", self.spell(uintmax));
        self.literal_macros(w, "__UINTMAX", size);
        for (name, t) in [
            ("__PTRDIFF_TYPE__", intptr),
            ("__SIZE_TYPE__", size),
            ("__WCHAR_TYPE__", self.wchar()),
            ("__WINT_TYPE__", self.wint()),
            ("__CHAR16_TYPE__", CInt::UShort),
            ("__CHAR32_TYPE__", CInt::UInt),
        ] {
            let _ = writeln!(w, "#define {name} {}", self.spell(t));
        }
        self.exact_width_types(w);
        for bits in [8, 16, 32, 64] {
            for (kind, unsigned) in [
                ("LEAST", false),
                ("LEAST", true),
                ("FAST", false),
                ("FAST", true),
            ] {
                let t = self.least(bits, unsigned);
                let u = if unsigned { "U" } else { "" };
                let prefix = format!("{u}INT_{kind}{bits}");
                let _ = writeln!(w, "#define __{prefix}_TYPE__ {}", self.spell(t));
                self.int_max(w, &prefix, t);
                if !unsigned {
                    let _ = writeln!(w, "#define __{prefix}_WIDTH__ {bits}");
                }
                // Aro names these without the leading `__`.
                self.formats(w, &prefix, t);
            }
        }
        float_defines(w, "FLT16", Fp::Half, "F16");
        float_defines(w, "FLT", Fp::Single, "F");
        float_defines(w, "DBL", Fp::Double, "");
        float_defines(w, "LDBL", self.long_double(), "L");
        w.push_str(
            "#define __FLT_EVAL_METHOD__ 0\n#define __FLT_RADIX__ 2\n\
             #define __DECIMAL_DIG__ __LDBL_DECIMAL_DIG__\n",
        );
    }

    fn exact_width_types(&self, w: &mut String) {
        let mut signed = alloc::vec![CInt::SChar, CInt::Short, CInt::Int];
        let mut pairs = alloc::vec![(CInt::UShort, CInt::Short), (CInt::UInt, CInt::Int)];
        if self.lp64() {
            signed.push(CInt::Long);
            pairs.push((CInt::ULong, CInt::Long));
        } else {
            signed.push(CInt::LongLong);
            pairs.push((CInt::ULongLong, CInt::LongLong));
        }
        for t in signed {
            self.exact_width_type(w, t);
        }
        self.exact_width_type(w, CInt::UChar);
        self.exact_max(w, CInt::UChar);
        self.exact_max(w, CInt::SChar);
        for (u, s) in pairs {
            self.exact_width_type(w, u);
            self.exact_max(w, u);
            self.exact_max(w, s);
        }
    }

    fn exact_width_type(&self, w: &mut String, t: CInt) {
        let bits = self.bits(t);
        let t = if bits == 64 {
            self.int64(Self::unsigned(t))
        } else {
            t
        };
        let prefix = format!("__{}INT{bits}", if Self::unsigned(t) { "U" } else { "" });
        let _ = writeln!(w, "#define {prefix}_TYPE__ {}", self.spell(t));
        self.formats(w, &prefix, t);
        self.literal_macros(w, &prefix, t);
    }

    fn exact_max(&self, w: &mut String, t: CInt) {
        let bits = self.bits(t);
        let t = if bits == 64 {
            self.int64(Self::unsigned(t))
        } else {
            t
        };
        let name = format!("{}INT{bits}", if Self::unsigned(t) { "U" } else { "" });
        self.int_max(w, &name, t);
    }

    fn int_max(&self, w: &mut String, name: &str, t: CInt) {
        let _ = writeln!(
            w,
            "#define __{name}_MAX__ {}{}",
            self.max(t),
            self.suffix(t)
        );
    }

    fn formats(&self, w: &mut String, prefix: &str, t: CInt) {
        let conversions = if Self::unsigned(t) { "ouxX" } else { "di" };
        for c in conversions.chars() {
            let _ = writeln!(w, "#define {prefix}_FMT{c}__ \"{}{c}\"", self.modifier(t));
        }
    }

    fn literal_macros(&self, w: &mut String, prefix: &str, t: CInt) {
        let suffix = self.suffix(t);
        let _ = writeln!(w, "#define {prefix}_C_SUFFIX__ {suffix}");
        match suffix {
            "" => {
                let _ = writeln!(w, "#define {prefix}_C(c) c");
            }
            _ => {
                let _ = writeln!(w, "#define {prefix}_C(c) c##{suffix}");
            }
        }
    }
}

impl Unit {
    /// The operand of Aro's feature-check operator `name`, `None` when
    /// `name` is not one.
    pub fn operator(&self, name: &str) -> Option<Operand> {
        let form = match name {
            "__has_attribute" | "__has_declspec_attribute" | "__has_feature" => Operand::Name,
            "__has_extension" | "__has_builtin" => Operand::Name,
            "__has_c_attribute" => Operand::Attribute,
            "__has_warning" => Operand::Warning,
            "__is_identifier" => Operand::Token,
            _ if self.clang() && IS_TARGET.contains(&name) => Operand::Name,
            _ => return None,
        };
        Some(form)
    }

    /// The value of the operator `op` for `operand`.
    pub fn evaluate(&self, op: &str, operand: &str) -> u32 {
        let known = match op {
            "__has_attribute" => {
                self.gnu_attribute(operand) || listed(CLANG_ATTRIBUTES, normalize(operand))
            }
            "__has_c_attribute" => return self.c_attribute(operand),
            "__has_declspec_attribute" => false,
            "__has_feature" => self.feature(normalize(operand)),
            "__has_extension" => self.extension(normalize(operand)),
            "__has_builtin" => self.builtin(operand),
            "__has_warning" => operand.strip_prefix("-W").is_some_and(warning_exists),
            "__is_identifier" => self.is_identifier(operand),
            "__is_target_arch" => matches!(
                lower(operand).as_deref(),
                Some("aarch64" | "arm64" | "arm64e" | "arm64ec")
            ),
            "__is_target_vendor" => lower(operand).as_deref() == Some("apple"),
            "__is_target_os" => lower(operand).is_some_and(|os| darwin_os(&os)),
            "__is_target_environment" => lower(operand).as_deref() == Some("none"),
            _ => false,
        };
        known as u32
    }

    /// Membership in Aro's GNU attribute set, `__name__` as `name`.
    fn gnu_attribute(&self, name: &str) -> bool {
        let name = normalize(name);
        listed(GNU_ATTRIBUTES, name)
            || (crate::c5::attr::gnu_attribute(name).is_some() && !listed(NOT_GNU_ATTRIBUTES, name))
    }

    /// `__has_c_attribute`: a standard attribute's version, else whether
    /// the `vendor::` names the attribute.
    fn c_attribute(&self, operand: &str) -> u32 {
        let Some((vendor, name)) = operand.split_once("::") else {
            return match normalize(operand) {
                "deprecated" | "fallthrough" | "maybe_unused" => 201904,
                "nodiscard" => 202003,
                "noreturn" | "_Noreturn" => 202202,
                "unsequenced" | "reproducible" => 202207,
                _ => 0,
            };
        };
        let name = normalize(name);
        let known = match normalize(vendor) {
            "gnu" => self.gnu_attribute(name),
            "clang" => listed(CLANG_ATTRIBUTES, name),
            "msvc" => matches!(name, "forceinline_calls" | "forceinline" | "noinline"),
            "riscv" => matches!(name, "vector_cc" | "vls_cc"),
            _ => false,
        };
        known as u32
    }

    /// Aro's `features.hasFeature`.
    fn feature(&self, name: &str) -> bool {
        let c11 = self.std_version.is_some_and(|v| v >= 201112);
        let c23 = self.std_version.is_some_and(|v| v >= 202311);
        match name {
            "c_alignas" | "c_alignof" | "c_atomic" | "c_generic_selections" | "c_static_assert" => {
                c11
            }
            "c_thread_local" => c11 && self.thread_local(),
            "c_attributes" | "c_fixed_enum" => c23,
            "assume_nonnull" | "c_thread_safety_attributes" | "enumerator_attributes" => true,
            "nullability" | "nullability_on_arrays" | "nullability_nullable_result" => true,
            _ => name
                .strip_prefix("attribute_")
                .is_some_and(|a| listed(ATTRIBUTE_FEATURES, a)),
        }
    }

    /// Aro's `features.hasExtension`.
    fn extension(&self, name: &str) -> bool {
        self.feature(name)
            || match name {
                "c_alignas" | "c_alignof" | "c_atomic" | "c_generic_selections" => true,
                "c_static_assert" | "c_attributes" | "c_fixed_enum" => true,
                "statement_attributes_with_gnu_syntax" => true,
                "gnu_asm" | "gnu_asm_goto_with_outputs" => true,
                "c_thread_local" => self.thread_local(),
                "define_target_os_macros" => self.clang(),
                _ => false,
            }
    }

    /// Aro's `isTlsSupported`, which on macOS 10.7 and later answers no.
    fn thread_local(&self) -> bool {
        !self.clang() && !self.ilp32
    }

    /// Aro's `__has_builtin`: the builtins badc and Aro both have, and
    /// under clang emulation the `__is_target_*` operators.
    fn builtin(&self, name: &str) -> bool {
        if self.clang() && IS_TARGET.contains(&name) {
            return true;
        }
        super::builtins::has_builtin(name, self.target)
            && !aro_lacks(name, self.target.is_aarch64())
    }

    /// Whether `token` lexes as an identifier rather than a keyword.
    fn is_identifier(&self, token: &str) -> bool {
        let bytes = token.as_bytes();
        let shaped = !bytes.is_empty()
            && !bytes[0].is_ascii_digit()
            && bytes
                .iter()
                .all(|&b| b.is_ascii_alphanumeric() || b == b'_' || b == b'$' || b >= 0x80);
        let c99 = self.std_version.is_some_and(|v| v >= 199901);
        let c23 = self.std_version.is_some_and(|v| v >= 202311);
        let keyword = listed(KEYWORDS, token)
            || (c23 && listed(C23_KEYWORDS, token))
            || (!self.clang() && listed(FLOAT_KEYWORDS, token))
            || match token {
                "inline" => self.gnu || c99,
                "restrict" => c99,
                "typeof" => self.gnu || c23,
                "asm" => self.gnu,
                _ => false,
            };
        shaped && !keyword
    }
}

/// The `__is_target_*` operators, clang's.
const IS_TARGET: [&str; 6] = [
    "__is_target_arch",
    "__is_target_vendor",
    "__is_target_os",
    "__is_target_environment",
    "__is_target_variant_os",
    "__is_target_variant_environment",
];

/// Aro's `Attribute.normalize`: `__name__` as `name`.
fn normalize(name: &str) -> &str {
    match name.strip_prefix("__").and_then(|n| n.strip_suffix("__")) {
        Some(inner) if name.len() >= 4 => inner,
        _ => name,
    }
}

fn listed(list: &str, name: &str) -> bool {
    list.split(' ').any(|n| n == name)
}

/// `name` in lower case; Aro declines a name past 64 bytes.
fn lower(name: &str) -> Option<String> {
    (name.len() <= 64).then(|| name.to_ascii_lowercase())
}

/// A Darwin OS name, possibly with a version: clang treats them alike.
fn darwin_os(name: &str) -> bool {
    let end = name
        .find(|c: char| c == '.' || c.is_ascii_digit())
        .unwrap_or(name.len());
    let (os, version) = name.split_at(end);
    let version = version.strip_prefix('.').unwrap_or(version);
    let darwin = matches!(
        os,
        "driverkit" | "ios" | "maccatalyst" | "macos" | "tvos" | "visionos" | "watchos"
    ) || matches!(os, "darwin" | "macosx" | "xros");
    darwin && version.bytes().all(|b| b.is_ascii_digit() || b == b'.')
}

/// Aro's `Diagnostics.warningExists` for the `-W` option `name`.
fn warning_exists(name: &str) -> bool {
    crate::c5::diag::foreign_warning_slot(name)
        .is_some_and(|i| KNOWN_WARNINGS.binary_search(&i).is_ok())
        || listed(OTHER_WARNINGS, name)
}

/// The builtins badc has that Aro lacks: the MS `_Interlocked` maximum,
/// minimum and NAND families and the `_np` forms, and the listed names.
fn aro_lacks(name: &str, aarch64: bool) -> bool {
    if let Some(rest) = name.strip_prefix("_Interlocked") {
        return ["Max", "Min", "Nand", "UMax", "UMin"]
            .iter()
            .any(|b| rest.starts_with(b))
            || rest.ends_with("_np");
    }
    if let Some(rest) = name.strip_prefix("__builtin_") {
        return match rest.strip_prefix("ia32_") {
            Some(op) if !aarch64 => listed(LACKS_IA32, op),
            _ => listed(LACKS_LIBRARY, rest),
        };
    }
    listed(LACKS, name) || listed(if aarch64 { LACKS_AARCH64 } else { LACKS_X86 }, name)
}

/// The slots of [`KNOWN_WARNING_NAMES`] in the foreign warning table.
const KNOWN_WARNINGS: [u16; word_count(KNOWN_WARNING_NAMES)] = {
    let mut out = [0; word_count(KNOWN_WARNING_NAMES)];
    let (mut rest, mut i) = (KNOWN_WARNING_NAMES.as_bytes(), 0);
    while i < out.len() {
        let mut end = 0;
        while end < rest.len() && rest[end] != b' ' {
            end += 1;
        }
        let (word, tail) = rest.split_at(end);
        out[i] = crate::c5::diag::foreign_warning_slot_of(word);
        rest = if tail.is_empty() {
            tail
        } else {
            tail.split_at(1).1
        };
        i += 1;
    }
    out
};

const fn word_count(list: &str) -> usize {
    let (bytes, mut i, mut n) = (list.as_bytes(), 0, 1);
    while i < bytes.len() {
        n += (bytes[i] == b' ') as usize;
        i += 1;
    }
    n
}

/// Aro's warning options and groups that gcc or clang name too, in
/// the order of the foreign warning table.
const KNOWN_WARNING_NAMES: &str = "\
    #pragma-messages #warnings address-of-packed-member all array-bounds atomic-access \
    attribute-warning backslash-newline-escape bit-int-extension builtin-macro-redefined \
    c++-compat c23-extensions c99-compat c99-extensions compare-distinct-pointer-types \
    complex-component-init constant-conversion date-time deprecated-attributes \
    deprecated-declarations deprecated-non-prototype designated-init division-by-zero \
    dollar-in-identifier-extension duplicate-decl-specifier empty-body empty-translation-unit \
    enum-too-large excess-initializers expansion-to-defined extern-initializer extra extra-semi \
    extra-tokens float-conversion float-overflow-conversion float-zero-conversion \
    four-char-constants fuse-ld-path gnu gnu-alignof-expression gnu-auto-type gnu-binary-literal \
    gnu-case-range gnu-complex-integer gnu-designator gnu-empty-struct gnu-folding-constant \
    gnu-imaginary-constant gnu-include-next gnu-label-as-value gnu-pointer-arith \
    gnu-statement-expression gnu-union-cast gnu-zero-variadic-macro-arguments ignored-attributes \
    ignored-pragmas ignored-qualifiers implicit implicit-function-declaration implicit-int \
    implicitly-unsigned-literal include-next-absolute-path include-next-outside-header \
    incompatible-pointer-types incompatible-pointer-types-discards-qualifiers \
    initializer-overrides int-conversion integer-overflow invalid-noreturn invalid-pp-token \
    invalid-source-encoding keyword-macro language-extension-token literal-conversion \
    macro-redefined main-return-type malformed-warning-check many-braces-around-scalar-init \
    microsoft microsoft-anon-tag microsoft-end-of-file microsoft-flexible-array microsoft-include \
    most multichar newline-eof nonnull normalized nullability nullability-extension \
    out-of-scope-function pedantic pointer-arith pointer-bool-conversion pointer-integer-compare \
    pointer-sign pointer-to-int-cast pointer-type-mismatch pragma-once-outside-header \
    pre-c23-compat predefined-identifier-outside-function return-type section shift-count-negative \
    shift-count-overflow sign-conversion sizeof-array-argument string-conversion undef \
    underlying-atomic-qualifier-ignored underlying-cv-qualifier-ignored unicode unicode-homoglyph \
    unicode-zero-width uninitialized unknown-attributes unknown-escape-sequence unknown-pragmas \
    unknown-warning-option unreachable-code unsupported-visibility unused unused-comparison \
    unused-label unused-local-typedef unused-parameter unused-result unused-value unused-variable \
    varargs variadic-macro-arguments-omitted variadic-macros vla zero-length-array";

/// The library builtins badc has and Aro lacks, without the `__builtin_` prefix.
const LACKS_LIBRARY: &str = "\
    aligned_alloc dcgettext dgettext execl execle execlp execv execve execvp exit feclearexcept \
    fegetround feraiseexcept fesetround fetestexcept fork fputc fputs fwrite gettext has_attribute \
    imaxabs isalnum isalpha isascii iscntrl isdigit isgraph islower isprint ispunct isspace \
    isupper iswalnum iswalpha iswblank iswcntrl iswdigit iswgraph iswlower iswprint iswpunct \
    iswspace iswupper iswxdigit isxdigit posix_memalign putc putc_unlocked putchar puts strftime \
    strnlen toascii tolower toupper towlower towupper";

/// The other builtins badc has on every target and Aro lacks.
const LACKS: &str = "__nop _interlockedadd _interlockedadd64";

/// The `__builtin_ia32_` builtins badc has and Aro lacks, without the prefix.
const LACKS_IA32: &str = "\
    addpd addps addsd addss andnotsi256 andnotsi512 andnps andps blendmb_128 blendmb_256 \
    blendmb_512 blendmd_128 blendmd_256 blendmd_512 blendmq_128 blendmq_256 blendmq_512 \
    blendmw_128 blendmw_256 blendmw_512 cvtdq2pd cvtdq2ps cvtps2pd cvtps2udq128 cvttps2udq128 \
    cvtudq2ps128 divpd divps divsd divss loaddqu loaddqu256 loaddqu512 mulpd mulps mulsd mulss \
    orps pabsb128 pabsb256 pabsb512 pabsd128 pabsd256 pabsd512 pabsw128 pabsw256 pabsw512 paddb128 \
    paddd128 paddq128 paddsb paddsb128 paddsb256 paddsb512 paddsw paddsw128 paddsw256 paddsw512 \
    paddusb paddusb128 paddusb256 paddusb512 paddusw paddusw128 paddusw256 paddusw512 paddw128 \
    pand128 pandn128 pavgb pavgw pcmpeqb pcmpeqb128 pcmpeqb256 pcmpeqd pcmpeqd128 pcmpeqd256 \
    pcmpeqq pcmpeqq256 pcmpeqw pcmpeqw128 pcmpeqw256 pcmpgtb pcmpgtb128 pcmpgtb256 pcmpgtd \
    pcmpgtd128 pcmpgtd256 pcmpgtq pcmpgtq256 pcmpgtw pcmpgtw128 pcmpgtw256 pmaddwd pmaxsb128 \
    pmaxsb256 pmaxsb512 pmaxsd128 pmaxsd256 pmaxsd512 pmaxsw pmaxsw128 pmaxsw256 pmaxsw512 pmaxub \
    pmaxub128 pmaxub256 pmaxub512 pmaxud128 pmaxud256 pmaxud512 pmaxuw128 pmaxuw256 pmaxuw512 \
    pminsb128 pminsb256 pminsb512 pminsd128 pminsd256 pminsd512 pminsw pminsw128 pminsw256 \
    pminsw512 pminub pminub128 pminub256 pminub512 pminud128 pminud256 pminud512 pminuw128 \
    pminuw256 pminuw512 pmovmskb512 pmovsxbd128 pmovsxbq128 pmovsxbw128 pmovsxdq128 pmovsxwd128 \
    pmovsxwq128 pmovzxbd128 pmovzxbq128 pmovzxbw128 pmovzxdq128 pmovzxwd128 pmovzxwq128 pmulhuw \
    pmulhw pmulld128 pmulld256 pmulld512 pmullw pmullw128 pmullw256 pmullw512 pmuludq por128 \
    psadbw pslldqi128 pslldqi256 pslldqi512 psrldqi128 psrldqi256 psrldqi512 psubb128 psubd128 \
    psubq128 psubsb psubsb128 psubsb256 psubsb512 psubsw psubsw128 psubsw256 psubsw512 psubusb \
    psubusb128 psubusb256 psubusb512 psubusw psubusw128 psubusw256 psubusw512 psubw128 \
    pternlogq512 punpckhbw128 punpckhbw256 punpckhbw512 punpckhdq128 punpckhdq256 punpckhdq512 \
    punpckhqdq128 punpckhqdq256 punpckhqdq512 punpckhwd128 punpckhwd256 punpckhwd512 punpcklbw128 \
    punpcklbw256 punpcklbw512 punpckldq128 punpckldq256 punpckldq512 punpcklqdq128 punpcklqdq256 \
    punpcklqdq512 punpcklwd128 punpcklwd256 punpcklwd512 pxor128 si256_si sqrtpd sqrtps sqrtsd \
    sqrtss storedqu storedqu256 storedqu512 subpd subps subsd subss vfmadd231pd vfmadd231pd256 \
    vfmadd231ps vfmadd231ps256 vfmaddsub231pd vfmaddsub231pd256 vfmaddsub231ps vfmaddsub231ps256 \
    vfmsub231pd vfmsub231pd256 vfmsub231ps vfmsub231ps256 vfmsubadd231pd vfmsubadd231pd256 \
    vfmsubadd231ps vfmsubadd231ps256 vfnmadd231pd vfnmadd231pd256 vfnmadd231ps vfnmadd231ps256 \
    vfnmsub231pd vfnmsub231pd256 vfnmsub231ps vfnmsub231ps256 xorps";

/// The x86 intrinsics badc has and Aro lacks.
const LACKS_X86: &str = "\
    __halt __inbyte __inbytestring __indword __indwordstring __invlpg __inword __inwordstring \
    __lidt __movsb __movsd __movsq __movsw __outbyte __outbytestring __outdword __outdwordstring \
    __outword __outwordstring __rdtscp __readcr0 __readcr2 __readcr3 __readcr4 __readcr8 __readdr \
    __readeflags __readmsr __readpmc __segmentlimit __sidt __stosd __stosq __stosw __svm_clgi \
    __svm_stgi __svm_vmload __svm_vmrun __svm_vmsave __vmx_off __vmx_on __vmx_vmclear \
    __vmx_vmlaunch __vmx_vmptrld __vmx_vmptrst __vmx_vmread __vmx_vmresume __vmx_vmwrite __wbinvd \
    __writecr0 __writecr3 __writecr4 __writecr8 __writedr __writeeflags __writegsbyte \
    __writegsdword __writegsqword __writegsword __writemsr _disable _enable _invpcid _lgdt _sgdt";

/// The AArch64 intrinsics badc has and Aro lacks.
const LACKS_AARCH64: &str = "\
    _CountTrailingZeros _CountTrailingZeros64 _ReadBarrier _WriteBarrier __crc32b __crc32cb \
    __crc32cd __crc32ch __crc32cw __crc32d __crc32h __crc32w __ldar16 __ldar32 __ldar64 __ldar8 \
    __stlr16 __stlr32 __stlr64 __stlr8";

/// Aro's GNU attributes badc does not know.
const GNU_ATTRIBUTES: &str = "\
    __const access artificial cdecl common copy externally_visible fastcall ifunc interrupt \
    interrupt_handler leaf no_address_safety_analysis no_icf no_profile_instrument_function \
    no_reorder no_sanitize no_sanitize_address no_sanitize_coverage no_sanitize_thread \
    no_sanitize_undefined no_split_stack no_stack_limit nocommon noinit noipa nonstring noplt \
    optimize pcs persistent regcall regparm retain riscv_rvv_vector_bits scalar_storage_order simd \
    stack_protect stdcall symver target_clones thiscall tls_model warn_if_not_aligned warn_unused \
    weakref zero_call_used_regs";

/// The GNU attributes badc knows and Aro's GNU set lacks.
const NOT_GNU_ATTRIBUTES: &str = "\
    aarch64_sve_pcs address_space naked unavailable uninitialized weak_import";

/// Aro's clang attributes.
const CLANG_ATTRIBUTES: &str = "\
    aarch64_sve_pcs aarch64_vector_pcs address_space always_inline arm_sve_vector_bits \
    availability ext_vector_type internal_linkage matrix_type neon_polyvector_type \
    neon_vector_type no_sanitize no_sanitize_address no_sanitize_memory no_stack_protector noderef \
    noinline optnone riscv_vector_cc riscv_vls_cc single unavailable unsafe_indexable vectorcall \
    warn_unused_result";

/// Aro's warning options absent from the gcc and clang names.
const OTHER_WARNINGS: &str = "\
    base-file-extension blocks-extension bounds-attributes-redundant cast-qualifiers clang \
    duplicate-embed-param file-name-extension fixed-enum-extension generic-qual-type \
    include-level-extension label-attribute missing-declaration old-style-flexible-struct \
    unsupported-pragma";

/// Aro's keywords in every dialect it emulates here.
const KEYWORDS: &str = "\
    auto break case char const continue default do double else enum extern float for goto if int \
    long register return short signed __signed __signed__ sizeof static struct switch typedef \
    union unsigned void volatile while __typeof__ __typeof _Bool _Complex _Imaginary _Alignas \
    _Alignof _Atomic _Generic _Noreturn _Static_assert _Thread_local _BitInt _Float16 include \
    include_next embed define defined undef ifdef ifndef elif elifdef elifndef endif error warning \
    pragma line __VA_ARGS__ __VA_OPT__ __func__ __FUNCTION__ __PRETTY_FUNCTION__ __auto_type \
    __const __const__ __inline __inline__ __volatile __volatile__ __restrict __restrict__ \
    __alignof __alignof__ __attribute __attribute__ __extension__ __asm __asm__ __float128 \
    __int128 __imag __imag__ __real __real__ __thread __fp16 __bf16 __stdcall __thiscall \
    __vectorcall __fastcall _regcall __cdecl _Nonnull _Nullable _Nullable_result _Null_unspecified";

/// Aro's C23 keywords.
const C23_KEYWORDS: &str = "\
    alignas alignof bool static_assert thread_local constexpr true false nullptr typeof_unqual";

/// The interchange and decimal floating types, keywords except under clang emulation.
const FLOAT_KEYWORDS: &str = "\
    _Float32 _Float64 _Float128 _Float32x _Float64x _Float128x _Decimal32 _Decimal64 _Decimal128 \
    _Decimal64x";

/// The `attribute_` features Aro has, without the prefix.
const ATTRIBUTE_FEATURES: &str = "\
    analyzer_noreturn availability availability_with_message availability_app_extension \
    availability_with_version_underscores availability_tvos availability_watchos \
    availability_with_strict availability_with_replacement availability_in_templates \
    availability_swift cf_returns_not_retained cf_returns_retained cf_returns_on_parameters \
    deprecated_with_message deprecated_with_replacement ext_vector_type ns_returns_not_retained \
    ns_returns_retained ns_consumes_self ns_consumed cf_consumed overloadable \
    unavailable_with_message unused_on_fields diagnose_if_objc";

/// What `zig translate-c` passes Aro beyond the C options.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Args {
    pub mode: Mode,
    /// `-lc`.
    pub link_libc: bool,
    /// An ISO `-std=c..` named the edition, so the dialect is not GNU's.
    pub iso: bool,
}

impl super::Preprocessor {
    /// Take the predefines and feature-check operators of `unit` in
    /// place of badc's, each definition logged at its line of Aro's
    /// `<builtin>` source. The translation time stays.
    pub fn adopt_aro(&mut self, unit: Unit) {
        let time = ["__DATE__", "__TIME__"].map(|n| (n, self.macros.get(n).cloned()));
        self.macros.clear();
        self.fn_macros.clear();
        for (name, body) in time {
            if let Some(body) = body {
                self.macros.insert(name.into(), body);
            }
        }
        self.macro_log = Some(Default::default());
        for (line, text) in unit.builtin_source().lines().enumerate() {
            let operand = text.strip_prefix("#define ").unwrap_or(text);
            let (name, body) = operand.split_once(' ').unwrap_or((operand, ""));
            self.define_logged(name, body, ("<builtin>", line as u32 + 1, 9));
        }
        self.aro = Some(alloc::boxed::Box::new(unit));
    }
}

/// `zig translate-c`'s optimize modes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Debug,
    ReleaseSafe,
    ReleaseFast,
    ReleaseSmall,
}

/// The `-D` options `translate-c` passes Aro after the user's: the
/// mode's, then, when the unit links the C library, glibc's minor
/// version or MinGW's UCRT, Windows 10 and no header inline functions.
pub fn command_line_defines(
    target: Target,
    ilp32: bool,
    mode: Mode,
    link_libc: bool,
) -> Vec<(&'static str, &'static str)> {
    let mut out = Vec::new();
    match mode {
        Mode::Debug => {}
        Mode::ReleaseSafe => out.push(("_FORTIFY_SOURCE", "2")),
        Mode::ReleaseFast | Mode::ReleaseSmall => out.push(("NDEBUG", "1")),
    }
    if link_libc {
        match target {
            Target::LinuxX64 | Target::LinuxAarch64 => {
                out.push(("__GLIBC_MINOR__", if ilp32 { "34" } else { "31" }))
            }
            Target::WindowsX64 | Target::WindowsAarch64 => out.extend([
                ("__MSVCRT_VERSION__", "0xE00"),
                ("_WIN32_WINNT", "0x0a00"),
                ("__CRT__NO_INLINE", "1"),
            ]),
            Target::MacOSAarch64 => {}
        }
    }
    out
}

fn float_defines(w: &mut String, prefix: &str, fp: Fp, ext: &str) {
    let i = fp as usize;
    let pick = |v: [&'static str; 5]| v[i];
    let denorm_min = pick([
        "5.9604644775390625e-8",
        "1.40129846e-45",
        "4.9406564584124654e-324",
        "3.64519953188247460253e-4951",
        "6.47517511943802511092443895822764655e-4966",
    ]);
    let dig = pick(["3", "6", "15", "18", "33"]);
    let decimal_dig = pick(["5", "9", "17", "21", "36"]);
    let epsilon = pick([
        "9.765625e-4",
        "1.19209290e-7",
        "2.2204460492503131e-16",
        "1.08420217248550443401e-19",
        "1.92592994438723585305597794258492732e-34",
    ]);
    let mant_dig = pick(["11", "24", "53", "64", "113"]);
    let min_10_exp = pick(["-4", "-37", "-307", "-4931", "-4931"]);
    let max_10_exp = pick(["4", "38", "308", "4932", "4932"]);
    let min_exp = pick(["-13", "-125", "-1021", "-16381", "-16381"]);
    let max_exp = pick(["16", "128", "1024", "16384", "16384"]);
    let min = pick([
        "6.103515625e-5",
        "1.17549435e-38",
        "2.2250738585072014e-308",
        "3.36210314311209350626e-4932",
        "3.36210314311209350626267781732175260e-4932",
    ]);
    let max = pick([
        "6.5504e+4",
        "3.40282347e+38",
        "1.7976931348623157e+308",
        "1.18973149535723176502e+4932",
        "1.18973149535723176508575932662800702e+4932",
    ]);
    let _ = writeln!(
        w,
        "#define __{prefix}_DENORM_MIN__ {denorm_min}{ext}\n#define __{prefix}_HAS_DENORM__\n\
         #define __{prefix}_DIG__ {dig}\n#define __{prefix}_DECIMAL_DIG__ {decimal_dig}\n\
         #define __{prefix}_EPSILON__ {epsilon}{ext}\n#define __{prefix}_HAS_INFINITY__\n\
         #define __{prefix}_HAS_QUIET_NAN__\n#define __{prefix}_MANT_DIG__ {mant_dig}\n\
         #define __{prefix}_MAX_10_EXP__ {max_10_exp}\n#define __{prefix}_MAX_EXP__ {max_exp}\n\
         #define __{prefix}_MAX__ {max}{ext}\n#define __{prefix}_MIN_10_EXP__ ({min_10_exp})\n\
         #define __{prefix}_MIN_EXP__ ({min_exp})\n#define __{prefix}_MIN__ {min}{ext}"
    );
}

/// The features of a feature macro table and the names it gives.
fn feature_macros(table: &str) -> impl Iterator<Item = (&str, Option<&str>)> {
    table.split(' ').map(|w| match w.split_once('=') {
        Some((feature, name)) => (feature, Some(name)),
        None => (w, None),
    })
}

/// Aro's x86 feature macros, in its order: feature `f` defines `__F__`, in
/// upper case, and `f=NAME` defines `NAME`.
const X86_FEATURE_MACROS: &str = "\
    aes vaes pclmul vpclmulqdq lzcnt rdrnd fsgsbase bmi bmi2 popcnt rtm prfchw rdseed adx tbm lwp \
    mwaitx movbe xop fma4 sse4a fma f16c gfni avx10_1 avx10_1=__AVX10_1_512__ avx10_2 \
    avx10_2=__AVX10_2_512__ avx512cd avx512vpopcntdq avx512vnni avx512bf16 avx512fp16 avx512dq \
    avx512bitalg avx512bw avx512vl avx512vl=__EVEX256__ avx512vbmi avx512vbmi2 avx512ifma \
    avx512vp2intersect sha sha512 fxsr xsave xsaveopt xsavec xsaves pku clflushopt clwb wbnoinvd \
    shstk sgx sm3 sm4 prefetchi clzero kl widekl rdpid rdpru cldemote waitpkg movdiri movdir64b \
    movrs pconfig ptwrite invpcid enqcmd hreset amx_tile amx_int8 amx_bf16 amx_fp16 amx_complex \
    amx_fp8 amx_movrs amx_avx512 amx_tf32 cmpccxadd raoint avxifma avxneconvert avxvnni \
    avxvnniint16 avxvnniint8 serialize tsxldtrk uintr usermsr crc32 egpr push2pop2 ppx ndd ccmp nf \
    cf zu avx512f avx2 avx sse4_2 sse4_1 ssse3 sse3 sse2 sse sse=__SSE_MATH__ mmx";

/// Aro's `__ARM_FEATURE_*` names by Zig feature, in its order: feature `f`
/// names `F`, in upper case, and `f=NAME` names `NAME`.
const AARCH64_FEATURE_MACROS: &str = "\
    sve sve2 sve2p1=SVE2p1 sve2_sha3 sve2_sm4 sve_b16b16 sme2 sme2p1=SME2p1 sme_f16f16 sme_b16b16 \
    crc=CRC32 aes sha2 pauth pauth_lr bti fullfp16=FP16_SCALAR_ARITHMETIC dotprod \
    mte=MEMORY_TAGGING i8mm=MATMUL_INT8 lse=ATOMICS f64mm=SVE_MATMUL_FP64 f32mm=SVE_MATMUL_FP32 \
    i8mm=SVE_MATMUL_INT8 fp16fml=FP16_FML ls64 rand=RNG mops d128=SYSREG128 gcs";

#[cfg(test)]
mod tests {
    use super::*;

    /// Each exclusion names a builtin badc has on some target of its list,
    /// so that the list holds only what changes an answer.
    #[test]
    fn exclusions_name_builtins_badc_has() {
        use Target::*;
        let x86 = [LinuxX64, WindowsX64];
        let a64 = [LinuxAarch64, MacOSAarch64, WindowsAarch64];
        let all = [
            LinuxX64,
            WindowsX64,
            LinuxAarch64,
            MacOSAarch64,
            WindowsAarch64,
        ];
        let lists: [(&str, &str, &[_]); 5] = [
            (LACKS_LIBRARY, "__builtin_", &all),
            (LACKS_IA32, "__builtin_ia32_", &x86),
            (LACKS, "", &all),
            (LACKS_X86, "", &x86),
            (LACKS_AARCH64, "", &a64),
        ];
        for (list, prefix, targets) in lists {
            for word in list.split(' ').filter(|w| !w.is_empty()) {
                let name = format!("{prefix}{word}");
                let has = targets
                    .iter()
                    .any(|&t| super::super::builtins::has_builtin(&name, t));
                assert!(has, "{name} is no badc builtin");
            }
        }
    }
}
