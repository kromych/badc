//! Targets: binary formats, data models, calling conventions and
//! code models.

use alloc::format;
use alloc::string::{String, ToString};

/// Which native binary to produce. Adding a target is a structural
/// change (new variant, new match arm in `badc::emit_native`) rather than
/// a silent string parse, and gives `--target=...` somewhere to grow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Target {
    /// macOS on Apple Silicon. Mach-O / arm64e-not-required, links
    /// against `libSystem.B.dylib` for libc, signed ad hoc by the
    /// writer so the kernel and dyld accept it.
    MacOSAarch64,
    /// AArch64 in ELF, with the calls of AAPCS64. See
    /// [`Target::LinuxAarch64`] and [`Target::CorgosAarch64`].
    ElfAarch64(ElfSystem),
    /// x86-64 in ELF, with the calls of the System V psABI. See
    /// [`Target::LinuxX64`] and [`Target::CorgosX64`].
    ElfX64(ElfSystem),
    /// x86-64 in PE32+, with the calls of the Microsoft x64 convention. See
    /// [`Target::WindowsX64`] and [`Target::UefiX64`].
    PeX64(PeSystem),
    /// AArch64 in PE32+, with the calls of AAPCS64. See
    /// [`Target::WindowsAarch64`] and [`Target::UefiAarch64`].
    PeAarch64(PeSystem),
    /// Freestanding WebAssembly (32-bit linear memory, ILP32 data model).
    Wasm32,
    /// Hosted WebAssembly targeting WASI Preview 1 (32-bit linear memory,
    /// ILP32 data model, `wasi_snapshot_preview1` imports).
    Wasm32Wasi,
    /// Freestanding WebAssembly (`memory64`, 64-bit linear memory, LP64 data model).
    Wasm64,
    /// Hosted WebAssembly targeting WASI Preview 1 (`memory64`, 64-bit linear
    /// memory, LP64 data model, `wasi_snapshot_preview1` imports).
    Wasm64Wasi,
}

/// The system that runs an ELF image. The code generator does not ask for it:
/// what a system decides is the C library and its headers, the names a
/// program tests for, and the start and the layout of an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ElfSystem {
    Linux,
    /// A microkernel without a C library. An image is a static PIE that
    /// starts at `_start`, and its loader applies the relocations.
    Corgos,
}

/// The system that runs a PE image. The code generator does not ask for it,
/// as for that of an ELF image ([`ElfSystem`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PeSystem {
    Windows,
    /// The firmware of a machine (UEFI). An image is an application or a
    /// driver that starts at `efi_main` and imports nothing; there is no C
    /// library.
    Uefi,
}

/// The ELF and PE targets by their system.
#[allow(non_upper_case_globals)]
impl Target {
    /// Linux on AArch64. Links against `libc.so.6` via
    /// `/lib/ld-linux-aarch64.so.1`.
    pub const LinuxAarch64: Target = Target::ElfAarch64(ElfSystem::Linux);
    /// Linux on x86-64, by `/lib64/ld-linux-x86-64.so.2`.
    pub const LinuxX64: Target = Target::ElfX64(ElfSystem::Linux);
    pub const CorgosAarch64: Target = Target::ElfAarch64(ElfSystem::Corgos);
    pub const CorgosX64: Target = Target::ElfX64(ElfSystem::Corgos);
    /// Windows on x86-64: `msvcrt.dll` is the C library, and `kernel32.dll`
    /// has the functions of the system.
    pub const WindowsX64: Target = Target::PeX64(PeSystem::Windows);
    /// Windows on AArch64, with the same libraries.
    pub const WindowsAarch64: Target = Target::PeAarch64(PeSystem::Windows);
    pub const UefiX64: Target = Target::PeX64(PeSystem::Uefi);
    pub const UefiAarch64: Target = Target::PeAarch64(PeSystem::Uefi);
}

/// Object / image container format. A toolchain uses one throughout --
/// relocatable objects, shared libraries and the final image share the
/// container -- so one value answers both what `-l` searches for and
/// what an input is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BinaryFormat {
    #[default]
    Elf,
    MachO,
    Pe,
    Wasm,
}

impl BinaryFormat {
    /// Name as the format's own specification spells it.
    pub fn name(self) -> &'static str {
        match self {
            BinaryFormat::Elf => "ELF",
            BinaryFormat::MachO => "Mach-O",
            BinaryFormat::Pe => "PE/COFF",
            BinaryFormat::Wasm => "WebAssembly",
        }
    }

    /// Filename extension for a shared library in this format.
    pub fn shared_lib_ext(self) -> &'static str {
        match self {
            BinaryFormat::Elf => "so",
            BinaryFormat::MachO => "dylib",
            BinaryFormat::Pe => "dll",
            BinaryFormat::Wasm => "wasm",
        }
    }

    /// Whether a shared library's version precedes the extension
    /// (`libfoo.3.dylib`) rather than following it (`libfoo.so.3`).
    pub fn version_before_ext(self) -> bool {
        matches!(self, BinaryFormat::MachO | BinaryFormat::Pe)
    }

    /// Strictest alignment a static object keeps once the image is loaded:
    /// the kernel slides a Mach-O image by whole pages.
    pub fn max_object_align(self) -> usize {
        match self {
            BinaryFormat::MachO => crate::badc_codegen::layout::MACHO_PAGE_SIZE,
            BinaryFormat::Elf | BinaryFormat::Pe | BinaryFormat::Wasm => MAX_STATIC_ALIGN,
        }
    }
}

/// In-memory format of `long double`, fixed per target by the platform
/// ABI. The compute path holds every `long double` value as binary64
/// (see doc/std-conformance.md); this kind names the storage format a
/// declared object uses and the format the call ABI moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LongDoubleKind {
    /// IEEE binary64 -- identical to `double` (macOS/arm64, Windows).
    F64,
    /// x87 80-bit extended, stored in a 16-byte object (System V
    /// x86-64). Bytes 10..16 are padding.
    X87,
    /// IEEE binary128 (AAPCS64 ELF).
    Binary128,
}

/// Where the C library keeps a standard stream's `FILE *`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StdStream {
    /// In the data symbol of this name.
    Data(&'static str),
    /// `offset` bytes into the array the function `func` returns.
    Array { func: &'static str, offset: i64 },
}

impl LongDoubleKind {
    /// Whether a `long double` computes in its own format through runtime
    /// routines rather than as binary64.
    pub fn computes_wide(self) -> bool {
        self != LongDoubleKind::F64
    }

    /// Object size in bytes.
    pub fn size(self) -> usize {
        match self {
            LongDoubleKind::F64 => 8,
            LongDoubleKind::X87 | LongDoubleKind::Binary128 => 16,
        }
    }

    /// Object alignment in bytes.
    pub fn align(self) -> usize {
        self.size()
    }

    /// The format's precision and exponent range.
    pub fn format(self) -> crate::badc_codegen::softfloat::Format {
        match self {
            LongDoubleKind::F64 => crate::badc_codegen::softfloat::Format::F64,
            LongDoubleKind::X87 => crate::badc_codegen::softfloat::Format::F80,
            LongDoubleKind::Binary128 => crate::badc_codegen::softfloat::Format::F128,
        }
    }
}

/// The integer type `wchar_t` denotes. C99 7.17 leaves both the width
/// and the signedness to the implementation and each platform ABI fixes
/// them independently, so the width does not imply the sign: AAPCS64
/// and the Linux/x86-64 psABI both give the type 4 bytes and disagree
/// on whether it is signed. Carrying the pair keeps the `<stddef.h>`
/// typedef, the `__WCHAR_*__` predefines and the type of `L'...'` from
/// deriving it separately.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WcharType {
    pub bytes: usize,
    pub signed: bool,
}

impl WcharType {
    /// Spelling of the underlying type, as `__WCHAR_TYPE__` reports it
    /// and the bundled `<stddef.h>` typedefs it. `ilp32` selects gcc's
    /// i386 `long int` over `int` at the 4-byte width.
    pub fn spelling(self, ilp32: bool) -> &'static str {
        match (self.bytes, self.signed, ilp32) {
            (2, true, _) => "short",
            (2, false, _) => "unsigned short",
            (_, true, true) => "long int",
            (_, true, false) => "int",
            (_, false, _) => "unsigned int",
        }
    }

    /// Greatest value the type holds.
    pub fn max(self) -> i64 {
        let bits = self.bytes * 8;
        if self.signed {
            (1i64 << (bits - 1)) - 1
        } else {
            (1i64 << bits) - 1
        }
    }

    /// Least value the type holds.
    pub fn min(self) -> i64 {
        if self.signed { -(self.max() + 1) } else { 0 }
    }

    /// `__WCHAR_MAX__` / `__WCHAR_MIN__` replacement lists. Each bound
    /// carries the type the value has after the integer promotions
    /// (C99 6.3.1.1p2), so a `U` suffix appears only where the promoted
    /// type is unsigned -- a 2-byte `wchar_t` promotes to `int` and its
    /// bounds are plain. The signed lower bound is spelled against
    /// `__WCHAR_MAX__` because `-2147483648` is not a constant of the
    /// type.
    pub fn bound_macros(self) -> (String, String) {
        let suffix = if self.max() > i32::MAX as i64 {
            "U"
        } else {
            ""
        };
        let max = format!("{}{suffix}", self.max());
        let min = if self.signed {
            "(-__WCHAR_MAX__ - 1)".to_string()
        } else {
            format!("{}{suffix}", self.min())
        };
        (max, min)
    }
}

/// A standard signed integer type (C17 6.2.5p4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CInt {
    SignedChar,
    Short,
    Int,
    Long,
    LongLong,
}

impl CInt {
    pub fn spelling(self) -> &'static str {
        match self {
            CInt::SignedChar => "signed char",
            CInt::Short => "short",
            CInt::Int => "int",
            CInt::Long => "long",
            CInt::LongLong => "long long",
        }
    }
}

/// The types each platform's own headers give the `<stdint.h>` and
/// `<stddef.h>` typedefs. glibc makes `int64_t`, `intmax_t` and the fastest
/// 16- and 32-bit types `long` on LP64; Apple's headers make them `long long`,
/// `long`, `short` and `int`; Windows `long long`, `long long` and `int`;
/// glibc on ILP32 `long long`, `long long` and `int`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StdintModel {
    pub int64: CInt,
    pub intmax: CInt,
    /// `intptr_t` and `ptrdiff_t`, and `size_t` unsigned.
    pub intptr: CInt,
    pub fast16: CInt,
    pub fast32: CInt,
}

impl Target {
    /// Canonical short name for this target. Round-trips through
    /// [`Target::parse`]; used as the value of the preprocessor's
    /// `__BADC_TARGET__` macro and as the file-stem suffix for the
    /// per-target header (`headers/badc-{id}.h`).
    pub fn id_str(self) -> &'static str {
        match self {
            Target::MacOSAarch64 => "macos-aarch64",
            Target::LinuxAarch64 => "linux-aarch64",
            Target::LinuxX64 => "linux-x64",
            Target::CorgosAarch64 => "corgos-aarch64",
            Target::CorgosX64 => "corgos-x64",
            Target::WindowsX64 => "windows-x64",
            Target::WindowsAarch64 => "windows-arm64",
            Target::UefiAarch64 => "uefi-aarch64",
            Target::UefiX64 => "uefi-x64",
            Target::Wasm32 => "wasm32",
            Target::Wasm32Wasi => "wasm32-wasi",
            Target::Wasm64 => "wasm64",
            Target::Wasm64Wasi => "wasm64-wasi",
        }
    }

    /// Whether objects and images are in PE/COFF, whose targets have the
    /// Microsoft C ABI. They follow LLP64: `long` is 32 bits, `long long`
    /// is 64 bits, pointer is 64 bits. The ELF targets and macOS follow LP64
    /// (long is 64 bits). The data-model choice matters at every
    /// `long`-typed memory access -- size, alignment, load / store
    /// op, and the C99 usual-arithmetic-conversions rank.
    pub fn is_pe(self) -> bool {
        self.pe_system().is_some()
    }

    /// The system that runs an image of the target, of those in PE.
    pub fn pe_system(self) -> Option<PeSystem> {
        match self {
            Target::PeX64(system) | Target::PeAarch64(system) => Some(system),
            _ => None,
        }
    }

    /// Whether the system is Windows, with its C library and its DLLs.
    pub fn is_windows(self) -> bool {
        self.pe_system() == Some(PeSystem::Windows)
    }

    pub fn is_uefi(self) -> bool {
        self.pe_system() == Some(PeSystem::Uefi)
    }

    /// Whether an object without an inline atomic width can use the
    /// size-taking libatomic ABI.
    pub fn has_atomic_libcalls(self) -> bool {
        matches!(
            self,
            Target::ElfX64(_) | Target::ElfAarch64(_) | Target::MacOSAarch64
        )
    }

    /// The system that runs an image of the target, of those in ELF.
    pub fn elf_system(self) -> Option<ElfSystem> {
        match self {
            Target::ElfAarch64(system) | Target::ElfX64(system) => Some(system),
            _ => None,
        }
    }

    pub fn is_linux(self) -> bool {
        self.elf_system() == Some(ElfSystem::Linux)
    }

    pub fn is_corgos(self) -> bool {
        self.elf_system() == Some(ElfSystem::Corgos)
    }

    /// Whether the target has no C library and no runtime that starts a
    /// program, as with `--freestanding`.
    pub fn is_freestanding(self) -> bool {
        self.is_corgos() || self.is_uefi() || matches!(self, Target::Wasm32 | Target::Wasm64)
    }

    /// Whether the target is WebAssembly (32-bit or 64-bit, freestanding or WASI).
    pub fn is_wasm(self) -> bool {
        matches!(
            self,
            Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi
        )
    }

    /// Whether the target is 64-bit WebAssembly (`memory64`, LP64).
    pub fn is_wasm64(self) -> bool {
        matches!(self, Target::Wasm64 | Target::Wasm64Wasi)
    }

    /// Whether the target is WASI Preview 1.
    pub fn is_wasi(self) -> bool {
        matches!(self, Target::Wasm32Wasi | Target::Wasm64Wasi)
    }

    /// Whether the target follows the ILP32 data model (`int`, `long`, and
    /// pointers are 32 bits).
    pub fn is_ilp32(self) -> bool {
        matches!(self, Target::Wasm32 | Target::Wasm32Wasi)
    }

    /// Width of a native pointer for this target, in bytes.
    pub fn ptr_width_bytes(self) -> usize {
        match self {
            Target::Wasm32 | Target::Wasm32Wasi => 4,
            Target::MacOSAarch64
            | Target::ElfAarch64(_)
            | Target::ElfX64(_)
            | Target::PeX64(_)
            | Target::PeAarch64(_)
            | Target::Wasm64
            | Target::Wasm64Wasi => 8,
        }
    }

    /// Whether the target is AArch64 (any OS). Selects the AArch64 inline-asm
    /// register-name parsing for clobbers.
    pub fn is_aarch64(self) -> bool {
        matches!(
            self,
            Target::MacOSAarch64 | Target::ElfAarch64(_) | Target::PeAarch64(_)
        )
    }

    /// Byte order of the target's data accesses. Both instruction sets
    /// badc emits can run either way; every target it emits for selects
    /// the little-endian one, and the linker rejects `-EB` input.
    pub fn is_little_endian(self) -> bool {
        match self {
            Target::MacOSAarch64
            | Target::ElfAarch64(_)
            | Target::ElfX64(_)
            | Target::PeX64(_)
            | Target::PeAarch64(_)
            | Target::Wasm32
            | Target::Wasm32Wasi
            | Target::Wasm64
            | Target::Wasm64Wasi => true,
        }
    }

    /// Whether the target is x86_64 (any OS). Gates the x86 named
    /// address spaces (`__seg_gs` / `__seg_fs`), whose accesses ride a
    /// segment-override prefix that only the x86 encoder emits.
    pub fn is_x86_64(self) -> bool {
        matches!(self, Target::ElfX64(_) | Target::PeX64(_))
    }

    /// The bytes of the widest register that optimized code holds a vector
    /// in without an option or a feature: AVX2 is assumed on x86-64.
    pub fn vector_register_bytes(self) -> u32 {
        if self.is_x86_64() { 32 } else { 16 }
    }

    /// The ceiling on a vector type's alignment, `None` where the ABI gives
    /// a vector its width. AAPCS64 5.1 defines the 8- and 16-byte short
    /// vectors and a wider vector keeps the 16-byte boundary gcc- and
    /// clang-compiled code reads; the x86-64 psABI aligns `__m256` at 32
    /// and `__m512` at 64.
    pub fn vector_align_cap(self) -> Option<usize> {
        self.is_aarch64().then_some(16)
    }

    /// Whether an unnamed bit-field's declared type raises the
    /// alignment of the aggregate containing it. C99 6.7.2.1 leaves
    /// this to the implementation: AAPCS64 counts a bit-field's container
    /// "without exception for zero-sized or anonymous bit-fields", while
    /// the x86_64 psABI and Apple's arm64 ABI leave an unnamed one out. A
    /// named bit-field always counts.
    pub fn align_anon_bitfield(self) -> bool {
        matches!(self, Target::ElfAarch64(_))
    }

    /// Whether bit-fields follow GCC where it and clang part: a request above
    /// `#pragma pack(N)` is capped at N, not dropped, and a type aligned beyond
    /// its size moves the field to that boundary. Linux follows GCC, macOS clang.
    pub fn gcc_bitfields(self) -> bool {
        matches!(self, Target::ElfX64(_) | Target::ElfAarch64(_))
    }

    /// Whether aggregates take the MS record layout, the PE targets' C ABI
    /// (MSVC).
    pub fn ms_layout(self) -> bool {
        self.is_pe()
    }

    /// Whether the Microsoft C extensions (`-fms-extensions`) apply: on the
    /// PE targets.
    pub fn ms_extensions(self) -> bool {
        self.is_pe()
    }

    /// Whether the OS ABI reserves x18, AAPCS64's platform register, so no
    /// code may allocate it: Windows keeps the TEB pointer there and Darwin
    /// reserves it, and the firmware may use it. Linux leaves it a temporary.
    pub fn reserves_platform_register(self) -> bool {
        matches!(self, Target::PeAarch64(_) | Target::MacOSAarch64)
    }

    /// Container format the target's toolchain uses for objects,
    /// shared libraries and images. Drives the `-l` search spellings
    /// and the format reported when an input object does not match.
    pub fn binary_format(self) -> BinaryFormat {
        match self {
            Target::MacOSAarch64 => BinaryFormat::MachO,
            Target::ElfAarch64(_) | Target::ElfX64(_) => BinaryFormat::Elf,
            Target::PeX64(_) | Target::PeAarch64(_) => BinaryFormat::Pe,
            Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => {
                BinaryFormat::Wasm
            }
        }
    }

    /// Whether plain `char` is signed. C99 6.2.5p15 leaves the
    /// signedness of unqualified `char` implementation-defined; to
    /// interoperate with the host toolchain and match the platform
    /// ABI, c5 follows the host C compiler: signed on x86_64 (all
    /// OSes), on Apple AArch64, and on Windows AArch64 (MSVC);
    /// unsigned only on AArch64 ELF (the AAPCS64 default). The choice
    /// drives the extension of an 8-bit `char` lvalue widened to a
    /// larger integer.
    pub fn plain_char_signed(self) -> bool {
        !matches!(self, Target::ElfAarch64(_))
    }

    /// The `wchar_t` the target's platform ABI defines. 2 bytes and
    /// unsigned on the PE targets, whose systems take strings of UTF-16
    /// code units, and likewise on any target under `-fshort-wchar`
    /// (`short_wchar`). At 4 bytes AAPCS64 makes the type unsigned
    /// while the Linux/x86-64 psABI and Apple's arm64 ABI make it
    /// signed. Sole source of the type for the lexer's wide literals,
    /// the `__SIZEOF_WCHAR_T__` / `__WCHAR_TYPE__` / `__WCHAR_MAX__` /
    /// `__WCHAR_MIN__` predefines, and the `<stddef.h>` typedef that
    /// keys on them.
    pub fn wchar_type(self, short_wchar: bool) -> WcharType {
        if short_wchar || self.is_pe() {
            WcharType {
                bytes: 2,
                signed: false,
            }
        } else {
            WcharType {
                bytes: 4,
                signed: !matches!(self, Target::ElfAarch64(_)),
            }
        }
    }

    /// In-memory format a declared `long double` object takes: x87 80-bit
    /// in 16 bytes on System V x86-64, IEEE binary128 on AArch64 Linux,
    /// binary64 on macOS/arm64 and the PE targets.
    pub fn long_double(self) -> LongDoubleKind {
        match self {
            Target::ElfX64(_) => LongDoubleKind::X87,
            Target::ElfAarch64(_)
            | Target::Wasm32
            | Target::Wasm32Wasi
            | Target::Wasm64
            | Target::Wasm64Wasi => LongDoubleKind::Binary128,
            Target::MacOSAarch64 | Target::PeX64(_) | Target::PeAarch64(_) => LongDoubleKind::F64,
        }
    }

    /// The `<stdint.h>` and `<stddef.h>` types of the target, or of its
    /// i386 data model under `i386`. WASI uses musl's 32-bit fast types.
    /// Freestanding WebAssembly follows clang's predefined types.
    pub fn stdint_model(self, i386: bool) -> StdintModel {
        if self.is_wasm() {
            return StdintModel {
                int64: CInt::LongLong,
                intmax: CInt::LongLong,
                intptr: CInt::Long,
                fast16: if self.is_wasi() {
                    CInt::Int
                } else {
                    CInt::Short
                },
                fast32: CInt::Int,
            };
        }
        let lp64 = !i386 && !self.is_ilp32() && !self.is_pe();
        let apple = self == Target::MacOSAarch64;
        let (fast16, fast32) = match (lp64, apple) {
            (true, false) => (CInt::Long, CInt::Long),
            (true, true) => (CInt::Short, CInt::Int),
            (false, _) => (CInt::Int, CInt::Int),
        };
        StdintModel {
            int64: if lp64 && !apple {
                CInt::Long
            } else {
                CInt::LongLong
            },
            intmax: if lp64 { CInt::Long } else { CInt::LongLong },
            intptr: match (i386, self.is_pe()) {
                (true, _) => CInt::Int,
                (false, true) => CInt::LongLong,
                (false, false) => CInt::Long,
            },
            fast16,
            fast32,
        }
    }

    /// `sizeof(ty)` on the target, or on its i386 data model under `i386`.
    pub fn c_int_bytes(self, ty: CInt, i386: bool) -> usize {
        match ty {
            CInt::SignedChar => 1,
            CInt::Short => 2,
            CInt::Int => 4,
            CInt::Long if i386 => 4,
            CInt::Long => self.long_width_bytes(),
            CInt::LongLong => 8,
        }
    }

    /// The C library's standard stream `n` (0 `stdin`, 1 `stdout`, 2
    /// `stderr`): libSystem's `__stdoutp`, glibc's `stdout`, msvcrt's
    /// `__iob_func()[n]`.
    pub fn std_stream(self, n: usize) -> StdStream {
        /// The size of msvcrt's 64-bit `_iobuf`.
        const MSVCRT_FILE_BYTES: i64 = 48;
        let n = n.min(2);
        match self {
            Target::MacOSAarch64 => StdStream::Data(["__stdinp", "__stdoutp", "__stderrp"][n]),
            Target::ElfX64(_)
            | Target::ElfAarch64(_)
            | Target::UefiX64
            | Target::UefiAarch64
            | Target::Wasm32
            | Target::Wasm32Wasi
            | Target::Wasm64
            | Target::Wasm64Wasi => StdStream::Data(["stdin", "stdout", "stderr"][n]),
            Target::WindowsX64 | Target::WindowsAarch64 => StdStream::Array {
                func: "__iob_func",
                offset: MSVCRT_FILE_BYTES * n as i64,
            },
        }
    }

    /// Whether the C library reaches a standard stream through `name`, its
    /// data symbol or the function returning the stream array.
    pub fn names_std_stream(self, name: &str) -> bool {
        (0..3).any(|n| match self.std_stream(n) {
            StdStream::Data(s) | StdStream::Array { func: s, .. } => s == name,
        })
    }

    /// Default target -- used when callers (mostly tests) construct a
    /// `badc::Compiler` without an explicit `--target` choice. Picks the
    /// target matching the host badc is running on; someone running
    /// `badc foo.c` without naming a target gets a binary that runs
    /// on this machine. Cross-compilation always goes through
    /// `--target=...` (or `Compiler::with_target`).
    ///
    /// On a host that isn't one of badc's supported targets, falls
    /// back to `MacOSAarch64`. That fallback is mostly there to keep
    /// `cargo build` happy on, say, FreeBSD; the resulting binary
    /// will fail at exec time, but the compiler still builds.
    pub fn default_target() -> Self {
        Target::host()
    }

    /// Whether the image's loader binds any data slot to an imported
    /// symbol, not only a GOT's (dyld's bind stream, ELF dynamic relocations).
    pub fn binds_data_imports(self) -> bool {
        self.binary_format() != BinaryFormat::Pe
    }

    /// Target matching the host this build of badc is running on, or
    /// `macos-aarch64` on a host no target matches. The match is resolved
    /// at compile time via `cfg!`, so each build only ever returns one
    /// value.
    pub fn host() -> Self {
        Self::native_host().unwrap_or(Target::MacOSAarch64)
    }

    /// The target whose code this host runs: its architecture, and its OS,
    /// which fixes the calling convention, the data model and the C
    /// library. `None` on a host badc has no target for, such as an x86-64
    /// Mac.
    pub fn native_host() -> Option<Self> {
        if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            Some(Target::MacOSAarch64)
        } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
            Some(Target::LinuxAarch64)
        } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            Some(Target::LinuxX64)
        } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
            Some(Target::WindowsX64)
        } else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
            Some(Target::WindowsAarch64)
        } else {
            None
        }
    }

    /// The five native OS targets (ELF / Mach-O / PE).
    pub const NATIVE: [Target; 5] = [
        Target::MacOSAarch64,
        Target::LinuxAarch64,
        Target::LinuxX64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ];

    /// Every target, in the order the driver lists them.
    pub const ALL: [Target; 13] = [
        Target::MacOSAarch64,
        Target::LinuxAarch64,
        Target::LinuxX64,
        Target::WindowsX64,
        Target::WindowsAarch64,
        Target::CorgosAarch64,
        Target::CorgosX64,
        Target::UefiAarch64,
        Target::UefiX64,
        Target::Wasm32,
        Target::Wasm32Wasi,
        Target::Wasm64,
        Target::Wasm64Wasi,
    ];

    /// The target `--target=...` names, or the host when the flag is
    /// absent; `None` for a spelling no target takes.
    pub fn parse(spec: Option<&str>) -> Option<Self> {
        let Some(spec) = spec else {
            return Some(Target::host());
        };
        match spec {
            "macos-aarch64" | "aarch64-apple-darwin" | "arm64-apple-darwin" => {
                Some(Target::MacOSAarch64)
            }
            "linux-aarch64" | "aarch64-unknown-linux-gnu" => Some(Target::LinuxAarch64),
            "linux-x64" | "linux-x86-64" | "x86_64-unknown-linux-gnu" => Some(Target::LinuxX64),
            "windows-x64"
            | "windows-x86-64"
            | "x86_64-pc-windows-gnu"
            | "x86_64-pc-windows-msvc" => Some(Target::WindowsX64),
            "windows-arm64"
            | "windows-aarch64"
            | "aarch64-pc-windows-gnullvm"
            | "aarch64-pc-windows-msvc" => Some(Target::WindowsAarch64),
            "corgos-aarch64" | "aarch64-unknown-corgos" => Some(Target::CorgosAarch64),
            "corgos-x64" | "x86_64-unknown-corgos" => Some(Target::CorgosX64),
            "uefi-aarch64" | "aarch64-unknown-uefi" => Some(Target::UefiAarch64),
            "uefi-x64" | "x86_64-unknown-uefi" => Some(Target::UefiX64),
            "wasm32" | "wasm32-unknown-unknown" => Some(Target::Wasm32),
            "wasm32-wasi" | "wasm32-wasip1" => Some(Target::Wasm32Wasi),
            "wasm64" | "wasm64-unknown-unknown" => Some(Target::Wasm64),
            "wasm64-wasi" | "wasm64-wasip1" => Some(Target::Wasm64Wasi),
            _ if is_versioned_macos_aarch64_triple(spec) => Some(Target::MacOSAarch64),
            _ => None,
        }
    }
}

/// Clang's versioned Darwin triples (`aarch64-apple-macosx12.0.0`,
/// `arm64-apple-macos14`, `aarch64-apple-darwin24.1`, etc.).
fn is_versioned_macos_aarch64_triple(spec: &str) -> bool {
    const PREFIXES: [&str; 6] = [
        "aarch64-apple-macosx",
        "aarch64-apple-macos",
        "aarch64-apple-darwin",
        "arm64-apple-macosx",
        "arm64-apple-macos",
        "arm64-apple-darwin",
    ];
    PREFIXES.iter().any(|p| {
        spec.strip_prefix(p).is_some_and(|v| {
            v.is_empty()
                || (v.as_bytes()[0].is_ascii_digit()
                    && v.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
        })
    })
}

/// ELF machine type discriminator -- which instruction set the
/// emitted code is for. The ELF writer reads this to pick the right
/// `e_machine`, dynamic-linker path, relocation type, and `_start`
/// stub generator. Mach-O has its own dispatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Machine {
    Aarch64,
    X86_64,
}

/// x86-64 psABI code model (`-mcmodel=`). Chooses how a relocatable
/// object addresses a symbol that binds outside the unit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CodeModel {
    /// Small model (the default): external addresses materialize as a
    /// relaxable GOT load (`R_X86_64_REX_GOTPCRELX`) so a symbol a
    /// shared library supplies keeps the indirection while an in-image
    /// resolution relaxes back to a direct `lea`.
    #[default]
    Small,
    /// Kernel model: every symbol sits in the sign-extended 32-bit
    /// range (psABI 3.5.1), so external addresses materialize as
    /// `mov reg, $sym` with `R_X86_64_32S` and no GOT entry exists.
    /// x86-64 ELF relocatable output only.
    Kernel,
}

/// The instruction set the lowering emits for a target. The object
/// writers name the same choice [`Machine`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    Aarch64,
    X86_64,
    Wasm32,
    Wasm64,
}

/// Calling convention a function definition or a call site follows,
/// when it is not the target's own. GNU C spells the two x86_64
/// conventions `__attribute__((ms_abi))` and
/// `__attribute__((sysv_abi))`; both are x86-only and inert on other
/// architectures.
///
/// A convention names an existing ABI row rather than a new one:
/// `Ms` is what [`Target::WindowsX64`] already describes (arguments in
/// rcx/rdx/r8/r9 by position, 32 bytes of shadow space, rsi/rdi and
/// xmm6..xmm15 callee-saved) and `SysV` is [`Target::LinuxX64`]'s. See
/// [`Target::abi_row`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Hash)]
pub enum CallConv {
    /// The target's own convention.
    #[default]
    Target,
    /// Microsoft x64 (`__attribute__((ms_abi))`).
    Ms,
    /// System V AMD64 (`__attribute__((sysv_abi))`).
    SysV,
    /// AArch64's SVE procedure call standard
    /// (`__attribute__((aarch64_sve_pcs))`): the base standard's argument
    /// placement, with z8-z23 and p4-p15 preserved whole (AAPCS64 6.1.3,
    /// 6.1.4).
    Sve,
}

/// The two forms of `va_list` on x86-64.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaListX64 {
    /// The record of System V AMD64 3.5.7.
    SysV,
    /// The pointer to the next argument of Microsoft x64.
    Ms,
}

impl VaListX64 {
    /// What `va_start` initializes in a function with the convention `conv`,
    /// `None` where the target has a single form.
    pub fn of(target: Target, conv: CallConv) -> Option<Self> {
        match target.abi_row(conv) {
            Target::ElfX64(_) => Some(Self::SysV),
            Target::PeX64(_) => Some(Self::Ms),
            _ => None,
        }
    }

    pub fn conv(self) -> CallConv {
        match self {
            Self::SysV => CallConv::SysV,
            Self::Ms => CallConv::Ms,
        }
    }
}

/// Largest alignment (in bytes) honored on a static object via C11
/// `_Alignas` / the GNU C `aligned` attribute, whether the request comes
/// from the declarator or the object's type. Static objects (file-scope,
/// block-scope static, and initialized or zero-init alike) are placed at
/// this alignment in `.data` / `.bss`; automatic objects stay capped at
/// `MAX_FRAME_ALIGN`. 64 KiB is the largest page size in common use and the
/// granularity a PE image loads at; a Mach-O image keeps less
/// (`BinaryFormat::max_object_align`).
pub const MAX_STATIC_ALIGN: usize = 65536;

/// Windows PE subsystem selector, mirroring `<winnt.h>`'s
/// `IMAGE_SUBSYSTEM_*`. The PE writer reads it for the optional
/// header's `Subsystem` field and for the entry stub:
///
/// * `Console` / `Windows` take a CRT stub importing
///   `msvcrt!__getmainargs` / `msvcrt!exit`, which calls the entry with
///   `(argc, argv)` or the WinMain argument set.
/// * `Native`, `Driver` and the `Efi*` kinds take no stub: the
///   loader invokes the entry directly with the platform signature
///   (`NtProcessStartup(PPEB)`, `DriverEntry(PDRIVER_OBJECT,
///   PUNICODE_STRING)`, `(EFI_HANDLE, EFI_SYSTEM_TABLE *)`), so
///   `AddressOfEntryPoint` points at the user's function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subsystem {
    /// `IMAGE_SUBSYSTEM_WINDOWS_CUI` (3) -- console subsystem.
    Console,
    /// `IMAGE_SUBSYSTEM_WINDOWS_GUI` (2) -- windowed subsystem.
    Windows,
    /// `IMAGE_SUBSYSTEM_NATIVE` (1) for an NT-native user-mode program,
    /// which takes the C runtime from ntdll.dll.
    Native,
    /// `IMAGE_SUBSYSTEM_NATIVE` (1) for a kernel-mode driver, as
    /// `link.exe /DRIVER` builds one: its resident sections are not
    /// paged, and it takes the C runtime from ntoskrnl.exe.
    Driver,
    /// `IMAGE_SUBSYSTEM_EFI_APPLICATION` (10).
    EfiApplication,
    /// `IMAGE_SUBSYSTEM_EFI_BOOT_SERVICE_DRIVER` (11).
    EfiBootServiceDriver,
    /// `IMAGE_SUBSYSTEM_EFI_RUNTIME_DRIVER` (12).
    EfiRuntimeDriver,
    /// `IMAGE_SUBSYSTEM_EFI_ROM` (13).
    EfiRom,
}

impl Subsystem {
    /// The accepted spellings, for a diagnostic.
    pub const KINDS: &'static str = "console (or cui), windows (or gui), native (or nt), \
                                     driver, efi_application, efi_boot_service_driver, \
                                     efi_runtime_driver, efi_rom, in any case and with `-` \
                                     for `_`";

    /// The kind `name` spells; case-insensitive, `-` and `_` alike.
    pub fn parse(name: &str) -> Option<Self> {
        let key: alloc::string::String = name
            .trim()
            .chars()
            .map(|c| {
                if c == '-' {
                    '_'
                } else {
                    c.to_ascii_lowercase()
                }
            })
            .collect();
        Some(match key.as_str() {
            "console" | "cui" => Self::Console,
            "windows" | "gui" => Self::Windows,
            "native" | "nt" => Self::Native,
            "driver" => Self::Driver,
            "efi_application" => Self::EfiApplication,
            "efi_boot_service_driver" => Self::EfiBootServiceDriver,
            "efi_runtime_driver" => Self::EfiRuntimeDriver,
            "efi_rom" => Self::EfiRom,
            _ => return None,
        })
    }
}

/// ELF class of an object or image. Fixes the width of every on-disk
/// record the readers decode and the writers emit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ElfClass {
    Elf32,
    #[default]
    Elf64,
}

impl ElfClass {
    /// `e_ident[EI_CLASS]`.
    pub fn ei_class(self) -> u8 {
        match self {
            ElfClass::Elf32 => 1,
            ElfClass::Elf64 => 2,
        }
    }
    pub fn from_ei_class(b: u8) -> Option<ElfClass> {
        match b {
            1 => Some(ElfClass::Elf32),
            2 => Some(ElfClass::Elf64),
            _ => None,
        }
    }
    pub fn is32(self) -> bool {
        self == ElfClass::Elf32
    }
    /// Width of an address / offset field.
    pub fn addr_size(self) -> u64 {
        if self.is32() { 4 } else { 8 }
    }
    pub fn ehdr_size(self) -> u64 {
        if self.is32() { 52 } else { 64 }
    }
    pub fn phdr_size(self) -> u64 {
        if self.is32() { 32 } else { 56 }
    }
    pub fn shdr_size(self) -> u64 {
        if self.is32() { 40 } else { 64 }
    }
    pub fn sym_size(self) -> u64 {
        if self.is32() { 16 } else { 24 }
    }
    pub fn rel_size(self) -> u64 {
        if self.is32() { 8 } else { 16 }
    }
    pub fn rela_size(self) -> u64 {
        if self.is32() { 12 } else { 24 }
    }
    pub fn dyn_size(self) -> u64 {
        if self.is32() { 8 } else { 16 }
    }
    /// `r_info` split: ELF32 keeps the type in the low byte.
    pub fn reloc_info(self, sym: u32, rtype: u32) -> u64 {
        if self.is32() {
            ((sym as u64) << 8) | (rtype as u64 & 0xff)
        } else {
            ((sym as u64) << 32) | rtype as u64
        }
    }
    pub fn reloc_sym(self, info: u64) -> u32 {
        if self.is32() {
            (info >> 8) as u32
        } else {
            (info >> 32) as u32
        }
    }
    pub fn reloc_type(self, info: u64) -> u32 {
        if self.is32() {
            (info & 0xff) as u32
        } else {
            info as u32
        }
    }
    /// Little-endian encoding of an address-width value.
    pub fn addr_bytes(self, v: u64) -> [u8; 8] {
        if self.is32() {
            let b = (v as u32).to_le_bytes();
            [b[0], b[1], b[2], b[3], 0, 0, 0, 0]
        } else {
            v.to_le_bytes()
        }
    }
}
