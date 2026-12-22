//! Native code generation. Takes a compiled (and optionally optimized)
//! [`Program`] and writes a platform-native executable that runs
//! without involving the VM. The default for the badc CLI; see also
//! [`jit::jit_run`] for the in-process variant.
//!
//! ## Pipeline
//!
//! [`Program`] -> [`ssa::shadow::produce_ssa_funcs`] (per-function
//! SSA + CFG, sourced from the walker / cached `user_ssa_funcs`) ->
//! [`ssa::reg_alloc::allocate_in`] (graph-coloring register allocation) ->
//! per-arch SSA emit (`ssa_emit_aarch64` / `ssa_emit_x86_64`) ->
//! raw machine code -> per-OS image writer -> bytes on disk.
//!
//! ## What we trade away
//!
//! Native binaries skip the VM's safety net. There's no
//! `--track-pointers` equivalent, no `mprotect` enforcement, no
//! code-vs-data separation check on every load and store. The
//! `--interp` mode runs the same program under the SSA-walking
//! VM if you want the watchful version.
//!
//! ## Supported targets
//!
//! macOS aarch64, Linux aarch64 + x86_64, Windows aarch64 + x86_64.
//! Cross-compile from any host to any of those by passing
//! `--target=<spec>`. See [`Target`] for the per-target details.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::diag::Code;
use super::error::C5Error;
use super::program::Program;
// Re-bind the c5-level modules the arch submodules reach through `super::super`;
// moving the large emit/encode files one level deeper changed that path's base.
use crate::c5::{error, ir, op, program};

pub(crate) mod aarch64;
// Host-ABI aggregate classifier. Consumed by `plan_call_args` and
// the walker once struct arguments / returns route through the host
// ABI; the rules + unit tests land first as a standalone unit.
#[allow(dead_code)]
pub(crate) mod abi_classify;
pub(crate) mod asm_fold;
#[cfg(feature = "c3")]
mod asm_writes;
mod c_library;
#[cfg(feature = "c3")]
pub(crate) use asm_writes::asm_template_writes;
pub use c_library::CExport;
mod jit;
pub(crate) mod listing;
pub(crate) mod magic;
pub(crate) mod map_syms;
pub(crate) mod passes;
pub(crate) mod ssa;
pub use ssa::reg_alloc::{AllocationStats, allocation_stats};
#[cfg(feature = "target-wasm")]
#[cfg_attr(not(feature = "native-emit"), allow(dead_code))]
pub(crate) mod wasm;
pub(crate) mod x86_64;

/// The link tests check the emitter's recorded unwind steps against it.
#[cfg(all(test, feature = "linker"))]
pub(crate) use x86_64::decode_x86_64_prologue_unwind;

/// Which fields of a page-relative reference a fixup record covers;
/// carried by [`DataFixup`], [`FuncFixup`] and [`GotFixup`].
pub(crate) use aarch64::patch::AddrPart;

/// Reject any record but a `lea`'s on x86_64, for a reference whose
/// instruction the writer rewrites or reads.
/// The offset of the displacement an x86_64 address record at `site`
/// covers: 3 bytes into a `lea` for [`AddrPart::Whole`], the site itself
/// for [`AddrPart::Disp32`]. RIP is 4 bytes past it.
pub(crate) fn x86_disp32_field(
    site: u64,
    part: AddrPart,
    label: &str,
) -> Result<u64, error::C5Error> {
    match part {
        AddrPart::Whole => Ok(site + 3),
        AddrPart::Disp32 => Ok(site),
        AddrPart::Page | AddrPart::InPage => Err(error::C5Error::internal(alloc::format!(
            "{label}: x86_64 reference recorded as {part:?}"
        ))),
    }
}

pub(crate) fn require_whole_addr(part: AddrPart, label: &str) -> Result<(), error::C5Error> {
    if part == AddrPart::Whole {
        return Ok(());
    }
    Err(error::C5Error::internal(alloc::format!(
        "{label}: x86_64 reference recorded as {part:?}"
    )))
}

#[cfg(all(test, windows))]
pub(crate) use jit::RELEASE_WAITS;
#[cfg(test)]
pub(crate) use jit::{DATA_AT, FAIL_ONCE_PLACED};
pub use jit::{JitModule, JitProcess, host_environment, jit_load, jit_run, jit_run_with_options};
#[cfg(feature = "linker")]
pub use jit::{jit_load_process, jit_run_with_sources};

pub use crate::c5::object::elf_class::ElfClass;

/// Which native binary to produce. Adding a target is a structural
/// change (new variant, new match arm in [`crate::emit_native`]) rather than
/// a silent string parse, and gives `--target=...` somewhere to grow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// macOS on Apple Silicon. Mach-O / arm64e-not-required, links
    /// against `libSystem.B.dylib` for libc, signed ad hoc by the
    /// writer so the kernel and dyld accept it.
    MacOSAarch64,
    /// Linux on AArch64. ELF / EM_AARCH64, links against `libc.so.6`
    /// via `/lib/ld-linux-aarch64.so.1`. No code-signing step.
    LinuxAarch64,
    /// Linux on x86_64. ELF / EM_X86_64, same scheme as
    /// `LinuxAarch64` but with a different encoder and a different
    /// dynamic-linker path (`/lib64/ld-linux-x86-64.so.2`).
    LinuxX64,
    /// Windows on x86_64. PE32+ with a console subsystem; binds
    /// against `msvcrt.dll` for the libc shapes and `kernel32.dll`
    /// for `VirtualProtect` / `LoadLibraryA` / friends. Tested via
    /// WINE on macOS hosts since native Windows runners aren't in
    /// the CI matrix.
    WindowsX64,
    /// Windows on AArch64. Same PE32+ container as `WindowsX64`,
    /// just with the COFF `Machine` field set to `IMAGE_FILE_MACHINE_ARM64`
    /// and the entry stub / mprotect thunk emitted as aarch64
    /// instructions. AAPCS64 calling convention; the existing
    /// aarch64 lowering reuses verbatim (no Windows-specific arm64
    /// ABI knobs).
    WindowsAarch64,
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
            BinaryFormat::MachO => crate::c5::layout::MACHO_PAGE_SIZE,
            BinaryFormat::Elf | BinaryFormat::Pe | BinaryFormat::Wasm => {
                crate::c5::compiler::MAX_STATIC_ALIGN
            }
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
    pub fn format(self) -> crate::c5::softfloat::Format {
        match self {
            LongDoubleKind::F64 => crate::c5::softfloat::Format::F64,
            LongDoubleKind::X87 => crate::c5::softfloat::Format::F80,
            LongDoubleKind::Binary128 => crate::c5::softfloat::Format::F128,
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
            Target::WindowsX64 => "windows-x64",
            Target::WindowsAarch64 => "windows-arm64",
            Target::Wasm32 => "wasm32",
            Target::Wasm32Wasi => "wasm32-wasi",
            Target::Wasm64 => "wasm64",
            Target::Wasm64Wasi => "wasm64-wasi",
        }
    }

    /// Windows targets follow LLP64: `long` is 32 bits, `long long`
    /// is 64 bits, pointer is 64 bits. Linux and macOS follow LP64
    /// (long is 64 bits). The data-model choice matters at every
    /// `long`-typed memory access -- size, alignment, load / store
    /// op, and the C99 usual-arithmetic-conversions rank.
    pub fn is_windows(self) -> bool {
        matches!(self, Target::WindowsX64 | Target::WindowsAarch64)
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
            | Target::LinuxAarch64
            | Target::LinuxX64
            | Target::WindowsX64
            | Target::WindowsAarch64
            | Target::Wasm64
            | Target::Wasm64Wasi => 8,
        }
    }

    /// Whether the target is AArch64 (any OS). Selects the AArch64 inline-asm
    /// register-name parsing for clobbers.
    pub fn is_aarch64(self) -> bool {
        matches!(
            self,
            Target::MacOSAarch64 | Target::LinuxAarch64 | Target::WindowsAarch64
        )
    }

    /// Byte order of the target's data accesses. Both instruction sets
    /// badc emits can run either way; every target it emits for selects
    /// the little-endian one, and the linker rejects `-EB` input.
    pub fn is_little_endian(self) -> bool {
        match self {
            Target::MacOSAarch64
            | Target::LinuxAarch64
            | Target::LinuxX64
            | Target::WindowsX64
            | Target::WindowsAarch64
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
        matches!(self, Target::LinuxX64 | Target::WindowsX64)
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
        matches!(self, Target::LinuxAarch64)
    }

    /// Whether bit-fields follow GCC where it and clang part: a request above
    /// `#pragma pack(N)` is capped at N, not dropped, and a type aligned beyond
    /// its size moves the field to that boundary. Linux follows GCC, macOS clang.
    pub fn gcc_bitfields(self) -> bool {
        matches!(self, Target::LinuxX64 | Target::LinuxAarch64)
    }

    /// Whether aggregates take the MS record layout, the PE targets' C ABI
    /// (MSVC).
    pub fn ms_layout(self) -> bool {
        self.is_windows()
    }

    /// Whether the Microsoft C extensions (`-fms-extensions`) apply: on the
    /// PE targets.
    pub fn ms_extensions(self) -> bool {
        self.is_windows()
    }

    /// Whether the OS ABI reserves x18, AAPCS64's platform register, so no
    /// code may allocate it: Windows keeps the TEB pointer there and Darwin
    /// reserves it. Linux leaves it a temporary.
    pub fn reserves_platform_register(self) -> bool {
        matches!(self, Target::WindowsAarch64 | Target::MacOSAarch64)
    }

    /// Container format the target's toolchain uses for objects,
    /// shared libraries and images. Drives the `-l` search spellings
    /// and the format reported when an input object does not match.
    pub fn binary_format(self) -> BinaryFormat {
        match self {
            Target::MacOSAarch64 => BinaryFormat::MachO,
            Target::LinuxAarch64 | Target::LinuxX64 => BinaryFormat::Elf,
            Target::WindowsX64 | Target::WindowsAarch64 => BinaryFormat::Pe,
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
        !matches!(self, Target::LinuxAarch64)
    }

    /// The `wchar_t` the target's platform ABI defines. 2 bytes and
    /// unsigned on Windows, whose wide-string APIs take UTF-16 code
    /// units, and likewise on any target under `-fshort-wchar`
    /// (`short_wchar`). At 4 bytes AAPCS64 makes the type unsigned
    /// while the Linux/x86-64 psABI and Apple's arm64 ABI make it
    /// signed. Sole source of the type for the lexer's wide literals,
    /// the `__SIZEOF_WCHAR_T__` / `__WCHAR_TYPE__` / `__WCHAR_MAX__` /
    /// `__WCHAR_MIN__` predefines, and the `<stddef.h>` typedef that
    /// keys on them.
    pub fn wchar_type(self, short_wchar: bool) -> WcharType {
        if short_wchar || self.is_windows() {
            WcharType {
                bytes: 2,
                signed: false,
            }
        } else {
            WcharType {
                bytes: 4,
                signed: !matches!(self, Target::LinuxAarch64),
            }
        }
    }

    /// In-memory format a declared `long double` object takes: x87 80-bit
    /// in 16 bytes on System V x86-64, IEEE binary128 on AArch64 Linux,
    /// binary64 on macOS/arm64 and both Windows targets.
    pub fn long_double(self) -> LongDoubleKind {
        match self {
            Target::LinuxX64 => LongDoubleKind::X87,
            Target::LinuxAarch64
            | Target::Wasm32
            | Target::Wasm32Wasi
            | Target::Wasm64
            | Target::Wasm64Wasi => LongDoubleKind::Binary128,
            Target::MacOSAarch64 | Target::WindowsX64 | Target::WindowsAarch64 => {
                LongDoubleKind::F64
            }
        }
    }

    /// The `<stdint.h>` and `<stddef.h>` types of the target, or of its
    /// i386 data model under `i386`. clang's wasm32 keeps `intptr_t` `long`.
    pub fn stdint_model(self, i386: bool) -> StdintModel {
        let lp64 = !i386 && !self.is_ilp32() && !self.is_windows();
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
            intptr: match (i386, self.is_windows()) {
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
            Target::LinuxX64
            | Target::LinuxAarch64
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
    /// [`crate::Compiler`] without an explicit `--target` choice. Picks the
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
    pub const ALL: [Target; 9] = [
        Target::MacOSAarch64,
        Target::LinuxAarch64,
        Target::LinuxX64,
        Target::WindowsX64,
        Target::WindowsAarch64,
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
pub(crate) enum Machine {
    Aarch64,
    X86_64,
}

/// Post-call extension recipe for a libc return value. The host
/// ABI puts sub-word integer returns in the low bits of the
/// platform's return register and leaves the upper bits undefined
/// (Win64 spec) or merely unspecified (SysV); c5's accumulator is
/// 64-bit so the codegen must extend before downstream ops read
/// it. Built from a [`ResolvedImport::return_type_tag`] via
/// [`return_extension`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReturnExt {
    /// Already 64-bit (pointer, `long long`, LP64 `long`, FP), or no
    /// value at all (`void`) -- the caller takes the host return
    /// register as it is.
    None,
    /// Sign-extend the low 8 / 16 / 32 bits.
    Sign8,
    Sign16,
    Sign32,
    /// Zero-extend the low 8 / 16 / 32 bits.
    Zero8,
    Zero16,
    Zero32,
}

impl ReturnExt {
    /// True for the widenings that write only bits 32..63, leaving the
    /// low word as the callee set it.
    pub(crate) fn high_word_only(self) -> bool {
        matches!(self, ReturnExt::Sign32 | ReturnExt::Zero32)
    }
}

/// The extension a call site applies to `v`, the result of an import
/// returning `return_type_tag`: none for a result nothing reads, none for
/// a 32-bit widening whose high word nothing reads, and none without a
/// prototype on record.
pub(crate) fn call_result_extension(
    return_type_tag: Option<i64>,
    target: Target,
    alloc: &ssa::reg_alloc::Allocation,
    v: crate::c5::ir::ValueId,
) -> ReturnExt {
    let ext = return_type_tag.map_or(ReturnExt::None, |tag| return_extension(tag, target));
    if alloc.is_unread(v) || (ext.high_word_only() && alloc.high_dead(v)) {
        return ReturnExt::None;
    }
    ext
}

/// Upper bound on ent_pcs the lowering needs to look up. The
/// per-arch `lower` sizes `pc_to_native` by this value so
/// every `ent_pc` / `end_pc` / `block_start_pc` / sentinel write
/// the SSA emit produces lands in range.
pub(super) fn pc_extent_for_lowering(
    program: &Program,
    ssa_funcs: &[crate::c5::ir::FunctionSsa],
) -> usize {
    let from_ssa = ssa_funcs.iter().map(|f| f.end_pc).max().unwrap_or(0);
    // Cross-TU function-import placeholders sit past the
    // highest `end_pc`; the codegen's per-`Inst::Call` fixup
    // pass uses the same dense `pc_to_native` table to
    // recognize them as out-of-range, so the table has to
    // cover the placeholder range too.
    let from_imports = program
        .extern_function_imports
        .iter()
        .map(|(pc, _)| *pc)
        .max()
        .unwrap_or(0);
    from_ssa.max(from_imports)
}

/// Where a single call argument lands on the host ABI. Produced
/// by [`plan_call_args`], consumed by the per-arch lowering at
/// `Inst::CallExt` and (in non-variadic shape) at `Inst::Call`
/// / `Inst::CallIndirect`. The placement is target-agnostic; the
/// per-arch emitter turns each variant into the right load /
/// store instruction pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ArgPlacement {
    /// Goes into this integer arg register (one of `Abi::int_arg_regs`).
    IntReg(u8),
    /// Goes into a floating-point arg register. Index is the
    /// register number (d0..d7 on aarch64, xmm0..xmm7 on
    /// x86_64), or z0..z7 for an SVE vector.
    FpReg(u8),
    /// An SVE predicate in p0..p3.
    PredReg(u8),
    /// Goes onto the host outgoing-args stack at `[sp + offset]`
    /// (post-`shadow_space`, post-scratch-allocation). 8-byte
    /// stride.
    Stack(u32),
    /// An aggregate passed by value in up to four register slots
    /// (`regs[0..n]`), one per eightbyte / HFA member. Each
    /// [`ClassReg`] names the concrete register and whether it is an
    /// integer or FP register; the emitter loads the k-th slot from the
    /// offset `abi_classify::register_slots` gives it (System V) or from
    /// the HFA member's own. C99 aggregates pass at most two GPRs
    /// (System V eightbytes) or four FP registers (AAPCS64 HFA), so
    /// four slots suffice and the placement stays `Copy`. `align` is
    /// the aggregate's own alignment, the bound on the width of an
    /// access against it under [`NativeOptions::strict_align`].
    StructRegs {
        regs: [ClassReg; 4],
        n: u8,
        align: u32,
    },
    /// An aggregate passed wholly on the outgoing-args stack: the
    /// caller copies `size` bytes to `[sp + off]` (System V MEMORY
    /// class, or a register-bank-exhausted small aggregate). `align`
    /// bounds the copy's transfer width as in [`Self::StructRegs`];
    /// the destination stack slot is 8-aligned.
    StructStack { off: u32, size: u32, align: u32 },
    /// A composite whose first eightbyte goes into integer argument register
    /// `reg` and whose other `size - 8` bytes go to `[sp + off]`: the Windows
    /// arm64 variadic rule that loads the first 64 bytes of the argument stack
    /// into x0-x7.
    StructSplit {
        reg: u8,
        off: u32,
        size: u32,
        align: u32,
    },
}

impl ArgPlacement {
    /// The register word of a [`Self::StructSplit`] as the one-register
    /// aggregate it is loaded like; any other placement unchanged.
    pub(crate) fn register_part(self) -> Self {
        match self {
            Self::StructSplit { reg, align, .. } => {
                let mut regs = [ClassReg {
                    reg: 0,
                    is_fp: false,
                }; 4];
                regs[0].reg = reg;
                Self::StructRegs { regs, n: 1, align }
            }
            p => p,
        }
    }
}

/// One register slot of an [`ArgPlacement::StructRegs`]: the
/// concrete register number plus whether it is an FP register, so
/// the emitter picks the integer vs FP load without re-deriving the
/// class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ClassReg {
    pub reg: u8,
    pub is_fp: bool,
}

/// Per-call argument plan + the host outgoing-args reservation
/// the call site has to pre-allocate before staging the args.
#[derive(Debug, Clone)]
pub(crate) struct CallPlan {
    /// One entry per c5-stack arg, in source order. Length
    /// matches `arg_count`.
    pub placements: alloc::vec::Vec<ArgPlacement>,
    /// Total bytes the caller must subtract from SP before
    /// writing stack args, rounded up to a 16-byte multiple to
    /// keep SP 16-aligned at the call. Includes `shadow_space`
    /// (Win64 reserves 32 bytes for the callee to spill its
    /// register args; AAPCS64 / SysV reserve 0).
    pub scratch_bytes: u32,
    /// AAPCS64 NGRN and NSRN after the arguments, and their unrounded stack bytes.
    pub next_gpr: usize,
    pub next_fpr: usize,
    pub stack_bytes: u32,
    /// The bytes each `Stack` placement takes: 8, or under
    /// `Abi::packed_stack_args` a named argument's own width.
    pub stack_widths: crate::c5::ir::ArgWidths,
    /// `(fp, int)`: an `FpReg(fp)` argument the call also copies into
    /// integer register `int` (see [`plan_mirrored_call`]).
    pub fp_mirrors: alloc::vec::Vec<(u8, u8)>,
}

impl CallPlan {
    /// The integer registers the placements fill.
    pub(crate) fn int_regs(&self) -> impl Iterator<Item = u8> + '_ {
        self.placements
            .iter()
            .flat_map(|p| {
                let (one, parts): (Option<u8>, &[ClassReg]) = match p {
                    ArgPlacement::IntReg(r) => (Some(*r), &[]),
                    ArgPlacement::StructSplit { reg, .. } => (Some(*reg), &[]),
                    ArgPlacement::StructRegs { regs, n, .. } => (None, &regs[..*n as usize]),
                    _ => (None, &[]),
                };
                one.into_iter()
                    .chain(parts.iter().filter(|c| !c.is_fp).map(|c| c.reg))
            })
            .chain(self.fp_mirrors.iter().map(|&(_, r)| r))
    }

    /// [`Self::int_regs`] less those an argument that is `value` itself fills.
    pub(crate) fn int_regs_besides<'a>(
        &'a self,
        args: &'a [u32],
        value: u32,
    ) -> impl Iterator<Item = u8> + 'a {
        self.int_regs().filter(move |&r| {
            !self
                .placements
                .iter()
                .zip(args)
                .any(|(p, &a)| a == value && matches!(*p, ArgPlacement::IntReg(x) if x == r))
        })
    }
}

/// The Microsoft x64 placement of a call to a variadic or unprototyped
/// callee: each argument by its position, a floating-point one in the xmm
/// register of its position and copied into the integer register of the
/// same position, where a callee reading its arguments as integers finds
/// it. Past the four register positions every argument takes its stack
/// slot.
pub(crate) fn plan_mirrored_call(
    arg_count: usize,
    fp_arg_mask: &crate::c5::ir::FpMask,
    abi: Abi,
    aggs: &[Option<ArgAgg>],
) -> CallPlan {
    debug_assert!(abi.position_indexed_args);
    let mut plan = plan_call_args_aggs(
        arg_count,
        arg_count,
        fp_arg_mask,
        abi,
        aggs,
        false,
        crate::c5::ir::ArgWidths::default(),
    );
    plan.fp_mirrors = plan
        .placements
        .iter()
        .enumerate()
        .filter_map(|(i, p)| match *p {
            ArgPlacement::FpReg(x) => abi.int_arg_regs.get(i).map(|&r| (x, r)),
            _ => None,
        })
        .collect();
    plan
}

/// The leading arguments a call places as named: none of a Windows arm64 variadic callee's.
pub(crate) fn named_args(abi: Abi, callee_variadic: bool, fixed_args: usize, args: usize) -> usize {
    if !callee_variadic {
        args
    } else if abi.win_arm64_variadic() {
        0
    } else {
        fixed_args
    }
}

/// Decide where each of `arg_count` call arguments lands per
/// `abi`'s ABI dialect, given the per-arg FP-ness bitmap and how
/// many of the args are fixed (the rest are variadic). The
/// returned [`CallPlan`] is consumed by the per-arch emitter.
///
/// Argument-placement rules across the four supported dialects:
///
/// * **Standard AAPCS64 / SysV** (Linux aarch64, Linux x86_64):
///   ints to `int_arg_regs`, FP scalars to the FP-reg bank,
///   overflow to the host stack. Variadic args are placed
///   identically to fixed ones.
/// * **macOS arm64** (`variadic_on_stack`): fixed args follow
///   AAPCS64; variadic args spill to the host stack at 8-byte
///   stride, no FP regs used.
/// * **Win64** (`position_indexed_args`): each argument by its
///   position in either bank, then the stack; a call to a variadic
///   or unprototyped callee is [`plan_mirrored_call`]'s.
/// * **Windows aarch64** (`variadic_int_only`): fixed args follow
///   the standard placement; variadic args use the integer reg bank
///   only (FP variadic args ride int regs as their raw bit pattern),
///   then overflow to the stack.
pub(super) fn plan_call_args(
    arg_count: usize,
    fixed_args: usize,
    fp_arg_mask: &crate::c5::ir::FpMask,
    abi: Abi,
) -> CallPlan {
    let widths = crate::c5::ir::ArgWidths::default();
    plan_call_args_aggs(arg_count, fixed_args, fp_arg_mask, abi, &[], false, widths)
}

/// One call argument's aggregate classification, for the
/// struct-aware planner. `class` comes from
/// [`abi_classify::classify_aggregate`]; `size` is the aggregate's
/// byte size (needed for the stack reservation when it is passed by
/// memory or by an implicit-reference copy); `align` is its own
/// alignment, which the placement carries to the marshalling site.
#[derive(Clone)]
#[allow(dead_code)] // constructed by the per-arch emit's struct path
pub(crate) struct ArgAgg {
    pub class: abi_classify::AggClass,
    pub size: u32,
    pub align: u32,
    /// `abi_classify::arg_align`; `align` still bounds the transfer width.
    pub arg_align: u32,
    /// A narrow vector on AArch64, passed as a 32-bit integer
    /// ([`abi_classify::is_narrow_vector`]).
    pub int32: bool,
}

impl ArgAgg {
    /// An SVE vector, or predicate when `pred`, which the planner places
    /// by [`abi_classify::AggClass::Scalable`]'s rule.
    pub(crate) fn scalable(pred: bool) -> Self {
        Self {
            class: abi_classify::AggClass::Scalable { pred },
            size: 8,
            align: 8,
            arg_align: 8,
            int32: false,
        }
    }

    /// The classification every call site and callee entry takes for `desc`.
    pub(crate) fn new(desc: &crate::c5::ir::AggDesc, abi: Abi) -> Self {
        Self {
            class: abi_classify::classify_aggregate(desc, abi, false),
            size: desc.size,
            align: desc.align,
            arg_align: abi_classify::arg_align(desc.align, desc.member_align, abi),
            int32: abi.arch == Arch::Aarch64 && abi_classify::is_narrow_vector(desc),
        }
    }
}

/// Byte offset of an aggregate's outgoing-stack slot. Both ABIs place a
/// memory argument at an address respecting the argument's own
/// alignment (System V AMD64 psABI 3.2.3, AAPCS64 6.4.2 C.6 / C.12),
/// which for a 16-byte vector or a `long double` member is wider than
/// the 8-byte stride. The stack pointer is 16-aligned at the call, so
/// 16 is the widest alignment the slot can be given.
fn agg_stack_off(stack_used: u32, align: u32) -> u32 {
    stack_used.next_multiple_of(align.clamp(8, 16).next_power_of_two())
}

/// C.10: the next general register, rounded up to even for a 16-aligned `agg`.
fn pair_align16(int_idx: usize, int_max: usize, agg: &ArgAgg, abi: Abi) -> usize {
    if abi.pair_align16_gprs && agg.arg_align >= 16 {
        int_idx.next_multiple_of(2).min(int_max)
    } else {
        int_idx
    }
}

/// Struct-aware [`plan_call_args`]. `aggs[i]` is `Some` when
/// `args[i]` is an aggregate passed by value; the scalar arms are
/// identical to the no-aggregate planner. `ret_via_first_int`
/// reserves the first integer argument register for a hidden
/// return-value pointer (System V MEMORY / Win64 oversize return);
/// AAPCS64 uses x8 instead and passes `false`.
pub(super) fn plan_call_args_aggs(
    arg_count: usize,
    fixed_args: usize,
    fp_arg_mask: &crate::c5::ir::FpMask,
    abi: Abi,
    aggs: &[Option<ArgAgg>],
    ret_via_first_int: bool,
    widths: crate::c5::ir::ArgWidths,
) -> CallPlan {
    use abi_classify::{AggClass, RegClass};
    let mut placements = alloc::vec::Vec::with_capacity(arg_count);
    let int_max = abi.int_arg_regs.len();
    let mut int_idx = if ret_via_first_int { 1 } else { 0 };
    let mut fp_idx = 0usize;
    let mut stack_used: u32 = 0;
    let mut stack_widths = crate::c5::ir::ArgWidths::default();
    // A scalar's stack slot: 8 bytes, or a named argument's own width at
    // its own alignment where the convention packs them.
    let mut scalar_slot = |stack_used: &mut u32, i: usize| {
        let bytes = if abi.packed_stack_args && i < fixed_args {
            widths.bytes(i)
        } else {
            8
        };
        stack_widths.set(i, bytes);
        let off = stack_used.next_multiple_of(bytes);
        *stack_used = off + bytes;
        off
    };
    let mut pred_idx = 0u8;
    for i in 0..arg_count {
        // An SVE argument the registers do not take passes as the address
        // of the caller's copy, an integer argument.
        if let Some(Some(ArgAgg {
            class: AggClass::Scalable { pred },
            ..
        })) = aggs.get(i)
        {
            let named = i < fixed_args;
            let placement = if named && *pred && pred_idx < 4 {
                pred_idx += 1;
                ArgPlacement::PredReg(pred_idx - 1)
            } else if named && !*pred && fp_idx < 8 {
                fp_idx += 1;
                ArgPlacement::FpReg(fp_idx as u8 - 1)
            } else if int_idx < int_max {
                int_idx += 1;
                ArgPlacement::IntReg(abi.int_arg_regs[int_idx - 1])
            } else {
                ArgPlacement::Stack(scalar_slot(&mut stack_used, i))
            };
            placements.push(placement);
            continue;
        }
        // Aggregate argument: classify into registers / by-reference
        // / by-stack per the host ABI. A variadic aggregate on the
        // macOS AAPCS64 variadic ABI rides the overflow stack like
        // every other variadic argument (the callee's va_arg reads it
        // from there); on the register-save variadic ABIs it stays in
        // the argument registers and the callee spills them to its
        // save area.
        if let Some(Some(agg)) = aggs.get(i) {
            // An aggregate classed in no register, an empty record, takes no
            // stack slot either, variadic or not.
            if matches!(&agg.class, AggClass::Regs(c) if c.is_empty()) {
                placements.push(ArgPlacement::StructRegs {
                    regs: [ClassReg {
                        reg: 0,
                        is_fp: false,
                    }; 4],
                    n: 0,
                    align: agg.align,
                });
                continue;
            }
            let aligned = (agg.size + 7) & !7;
            if i >= fixed_args && abi.variadic_on_stack {
                let off = agg_stack_off(stack_used, agg.arg_align);
                stack_used = off + aligned;
                placements.push(ArgPlacement::StructStack {
                    off,
                    size: agg.size,
                    align: agg.align,
                });
                continue;
            }
            // Win64 (Microsoft x64) places arguments positionally: each
            // argument, including an aggregate, occupies the single
            // register slot for its position rather than a separate
            // integer / SSE bank. The host-ABI path tags only
            // {1,2,4,8}-byte aggregates here, each one GPR; place it at
            // `int_arg_regs[i]` so it lines up with the scalar
            // positional placement above, then overflow to the stack.
            if abi.position_indexed_args {
                let placement = if i < int_max {
                    let mut regs = [ClassReg {
                        reg: 0,
                        is_fp: false,
                    }; 4];
                    regs[0] = ClassReg {
                        reg: abi.int_arg_regs[i],
                        is_fp: false,
                    };
                    ArgPlacement::StructRegs {
                        regs,
                        n: 1,
                        align: agg.align,
                    }
                } else {
                    let off = agg_stack_off(stack_used, agg.arg_align);
                    stack_used = off + aligned;
                    ArgPlacement::StructStack {
                        off,
                        size: agg.size,
                        align: agg.align,
                    }
                };
                placements.push(placement);
                continue;
            }
            // Windows aarch64 variadic convention: an anonymous composite
            // is passed as if all SIMD/FP registers were unavailable -- a
            // <= 16-byte composite (HFA or not) rides the integer bank
            // x0-x7 then the stack, a larger one goes by reference, its
            // copy's address an integer argument. The callee's va_arg walks
            // one 8-byte-stride region, so an FP bank placement would read
            // garbage on both sides.
            if i >= fixed_args && abi.win_arm64_variadic() {
                let placement = if agg.size > 16 {
                    if int_idx < int_max {
                        let r = abi.int_arg_regs[int_idx];
                        int_idx += 1;
                        ArgPlacement::IntReg(r)
                    } else {
                        let off = stack_used.next_multiple_of(8);
                        stack_used = off + 8;
                        ArgPlacement::Stack(off)
                    }
                } else {
                    let need = (aligned as usize / 8).max(1);
                    int_idx = pair_align16(int_idx, int_max, agg, abi);
                    if int_idx + need <= int_max {
                        let mut regs = [ClassReg {
                            reg: 0,
                            is_fp: false,
                        }; 4];
                        for (n, slot) in regs.iter_mut().enumerate().take(need) {
                            *slot = ClassReg {
                                reg: abi.int_arg_regs[int_idx],
                                is_fp: false,
                            };
                            let _ = n;
                            int_idx += 1;
                        }
                        ArgPlacement::StructRegs {
                            regs,
                            n: need as u8,
                            align: agg.align,
                        }
                    } else if int_idx < int_max {
                        let reg = abi.int_arg_regs[int_idx];
                        int_idx = int_max;
                        let off = stack_used;
                        stack_used = off + aligned - 8;
                        ArgPlacement::StructSplit {
                            reg,
                            off,
                            size: agg.size,
                            align: agg.align,
                        }
                    } else {
                        let off = agg_stack_off(stack_used, agg.arg_align);
                        stack_used = off + aligned;
                        ArgPlacement::StructStack {
                            off,
                            size: agg.size,
                            align: agg.align,
                        }
                    }
                };
                placements.push(placement);
                continue;
            }
            // An unnamed 32-byte vector goes in memory, where a gcc-compiled
            // `va_arg` reads it.
            let memory = AggClass::ByStack;
            let class = match &agg.class {
                AggClass::Regs(c) if i >= fixed_args && c[..] == [RegClass::Vector256] => &memory,
                c => c,
            };
            let placement = match class {
                AggClass::Regs(classes) => {
                    let need_int = classes.iter().filter(|c| **c == RegClass::Integer).count();
                    let need_fp = classes
                        .iter()
                        .filter(|c| {
                            matches!(c, RegClass::Sse | RegClass::Vector | RegClass::Vector256)
                        })
                        .count();
                    if need_int > 0 && need_fp == 0 {
                        int_idx = pair_align16(int_idx, int_max, agg, abi);
                    }
                    if int_idx + need_int <= int_max && fp_idx + need_fp <= 8 {
                        let mut regs = [ClassReg {
                            reg: 0,
                            is_fp: false,
                        }; 4];
                        let mut n = 0u8;
                        for (c, _) in abi_classify::register_slots(classes) {
                            regs[n as usize] = match c {
                                RegClass::Integer => {
                                    let r = abi.int_arg_regs[int_idx];
                                    int_idx += 1;
                                    ClassReg {
                                        reg: r,
                                        is_fp: false,
                                    }
                                }
                                RegClass::X87 | RegClass::NoClass => {
                                    unreachable!("an argument register is never {c:?}")
                                }
                                RegClass::Sse | RegClass::Vector | RegClass::Vector256 => {
                                    let r = fp_idx as u8;
                                    fp_idx += 1;
                                    ClassReg {
                                        reg: r,
                                        is_fp: true,
                                    }
                                }
                            };
                            n += 1;
                        }
                        ArgPlacement::StructRegs {
                            regs,
                            n,
                            align: agg.align,
                        }
                    } else {
                        // The aggregate spills to the stack. AAPCS64
                        // 6.8.2 then exhausts the matching register file
                        // for the rest of the call: a general (GP)
                        // composite sets NGRN = 8 (C.13), an HFA/HVA sets
                        // NSRN = 8 (C.5). System V AMD64 3.2.3 exhausts
                        // nothing -- only this argument goes to memory and
                        // later arguments keep filling free registers.
                        if matches!(abi.arch, Arch::Aarch64) {
                            if need_fp > 0 && need_int == 0 {
                                fp_idx = 8;
                            } else {
                                int_idx = int_max;
                            }
                        }
                        // Apple packs a named argument at its own size and
                        // alignment, a narrow vector as the 32-bit integer
                        // it crosses as.
                        let packed = match (need_int, agg.int32) {
                            (_, true) => Some((4, 4)),
                            (0, false) => Some((agg.arg_align.max(1), agg.size)),
                            _ => None,
                        };
                        let off = if let Some((align, bytes)) = packed
                            && abi.packed_stack_args
                            && i < fixed_args
                        {
                            let off = stack_used.next_multiple_of(align);
                            stack_used = off + bytes;
                            off
                        } else {
                            let off = agg_stack_off(stack_used, agg.arg_align);
                            stack_used = off + aligned;
                            off
                        };
                        ArgPlacement::StructStack {
                            off,
                            size: agg.size,
                            align: agg.align,
                        }
                    }
                }
                // The argument is the address of the caller's copy.
                AggClass::ByRef => {
                    if int_idx < int_max {
                        let r = abi.int_arg_regs[int_idx];
                        int_idx += 1;
                        ArgPlacement::IntReg(r)
                    } else {
                        let off = stack_used.next_multiple_of(8);
                        stack_used = off + 8;
                        ArgPlacement::Stack(off)
                    }
                }
                AggClass::ByStack => {
                    let off = agg_stack_off(stack_used, agg.arg_align);
                    stack_used = off + aligned;
                    ArgPlacement::StructStack {
                        off,
                        size: agg.size,
                        align: agg.align,
                    }
                }
                AggClass::Scalable { .. } => unreachable!("placed above"),
                AggClass::ReturnIndirect => {
                    // Not an argument classification; treat as
                    // by-stack defensively.
                    let off = agg_stack_off(stack_used, agg.arg_align);
                    stack_used = off + aligned;
                    ArgPlacement::StructStack {
                        off,
                        size: agg.size,
                        align: agg.align,
                    }
                }
            };
            placements.push(placement);
            continue;
        }
        let is_fp = fp_arg_mask.has(i);
        let is_variadic = i >= fixed_args;
        let force_stack = is_variadic && abi.variadic_on_stack;
        let allow_fp_reg = !is_variadic || !abi.variadic_int_only;

        let placement = if force_stack {
            ArgPlacement::Stack(scalar_slot(&mut stack_used, i))
        } else if abi.position_indexed_args {
            // Win64: arg position i picks reg i for both int and
            // FP, a variadic argument's as a named one's. No separate
            // counters; arg 0 burns slot 0 even if a prior FP arg
            // already used xmm0.
            if i < int_max {
                if is_fp {
                    ArgPlacement::FpReg(i as u8)
                } else {
                    ArgPlacement::IntReg(abi.int_arg_regs[i])
                }
            } else {
                ArgPlacement::Stack(scalar_slot(&mut stack_used, i))
            }
        } else if is_fp && allow_fp_reg && fp_idx < 8 {
            let r = fp_idx as u8;
            fp_idx += 1;
            ArgPlacement::FpReg(r)
        } else if is_fp && allow_fp_reg {
            // A fixed floating-point argument that exhausted the eight
            // FP argument registers overflows to the host stack, not the
            // integer bank (System V AMD64 3.2.3 / AAPCS64 6.4.1). The
            // integer-bank fall-through below is reserved for variadic
            // FP arguments under `variadic_int_only` (Windows arm64),
            // where `allow_fp_reg` is already false.
            ArgPlacement::Stack(scalar_slot(&mut stack_used, i))
        } else if int_idx < int_max {
            // Routes both real int args and variadic FP args
            // (under `variadic_int_only`) through the integer
            // bank. The c5 stack stores every value as its raw
            // 8-byte bit pattern, so the int-reg transfer
            // matches what va_arg(double) on Microsoft reads
            // back from the saved-int area.
            let r = abi.int_arg_regs[int_idx];
            int_idx += 1;
            ArgPlacement::IntReg(r)
        } else {
            ArgPlacement::Stack(scalar_slot(&mut stack_used, i))
        };
        placements.push(placement);
    }

    // Shadow space rides ABOVE the outgoing-args region on Win64
    // (caller-reserved area the callee may spill register args
    // into). Add it to the reservation so the
    // `[sp + offset]` writes from `Stack(offset)` land past it.
    let raw = stack_used + abi.shadow_space;
    let scratch_bytes = (raw + 15) & !15;
    // Per `Stack(offset)` semantics, the caller writes each arg
    // at `[sp + shadow_space + offset]`. Rebase the offsets so
    // the emitter can use them directly without re-adding
    // shadow_space on each store.
    if abi.shadow_space > 0 {
        for p in placements.iter_mut() {
            match p {
                ArgPlacement::Stack(off)
                | ArgPlacement::StructStack { off, .. }
                | ArgPlacement::StructSplit { off, .. } => *off += abi.shadow_space,
                _ => {}
            }
        }
    }
    CallPlan {
        fp_mirrors: alloc::vec::Vec::new(),
        placements,
        scratch_bytes,
        next_gpr: int_idx,
        next_fpr: fp_idx,
        stack_bytes: stack_used,
        stack_widths,
    }
}

/// Per-parameter placement for a callee: resolves each parameter's
/// incoming placement, with `aggs[k]` describing an aggregate
/// parameter passed by value. Mirrors the caller's
/// [`plan_call_args_aggs`] so both ends agree on register
/// assignment.
pub(crate) fn plan_param_regs_aggs(
    n_params: usize,
    fp_mask: &crate::c5::ir::FpMask,
    abi: Abi,
    aggs: &[Option<ArgAgg>],
    widths: crate::c5::ir::ArgWidths,
) -> CallPlan {
    plan_call_args_aggs(n_params, n_params, fp_mask, abi, aggs, false, widths)
}

/// Decide how to extend a return value of type `return_type_tag` into the
/// c5 accumulator. `target` is needed to decide the `long` width:
/// LP64 (Linux / macOS) -- 8 bytes, no extension; LLP64 (Windows)
/// -- 4 bytes, extend per the unsigned bit.
pub(crate) fn return_extension(return_type_tag: i64, target: Target) -> ReturnExt {
    use crate::c5::compiler::types as ty_helpers;
    use crate::c5::token::Ty;
    // `void` shares `unsigned char`'s band; the call leaves no value.
    if ty_helpers::is_void_ty(return_type_tag) {
        return ReturnExt::None;
    }
    let unsigned = ty_helpers::is_unsigned_ty(return_type_tag);
    let bare = ty_helpers::strip_unsigned(return_type_tag);
    if ty_helpers::is_pointer_ty(bare) {
        return if target.ptr_width_bytes() == 4 {
            ReturnExt::Zero32
        } else {
            ReturnExt::None
        };
    }
    if ty_helpers::is_float_ty(bare) || ty_helpers::is_double_ty(bare) {
        // FP returns ride XMM / V0; the int-return-register copy
        // is dead code for those signatures.
        return ReturnExt::None;
    }
    if ty_helpers::is_long_long_ty(bare) {
        return ReturnExt::None;
    }
    if ty_helpers::is_long_ty(bare) {
        // LP64: long is 8 bytes -- no extension. LLP64: long is
        // 4 bytes -- extend per signedness.
        if target.long_width_bytes() == 8 {
            return ReturnExt::None;
        }
        return if unsigned {
            ReturnExt::Zero32
        } else {
            ReturnExt::Sign32
        };
    }
    if bare == Ty::Int as i64 {
        return if unsigned {
            ReturnExt::Zero32
        } else {
            ReturnExt::Sign32
        };
    }
    if bare == Ty::Bool as i64 {
        // `_Bool` holds 0 / 1 in the low byte; zero-extend.
        return ReturnExt::Zero8;
    }
    if bare == Ty::Short as i64 {
        return if unsigned {
            ReturnExt::Zero16
        } else {
            ReturnExt::Sign16
        };
    }
    if bare == Ty::Char as i64 {
        return if unsigned {
            ReturnExt::Zero8
        } else {
            ReturnExt::Sign8
        };
    }
    ReturnExt::None
}

/// Which x86-64 jump groups keep off 32-byte boundaries, which a core with
/// the update for Intel erratum SKX102 otherwise decodes on every pass
/// through: none, those of blocks inside a loop or of a function that calls
/// itself, or all. Calls and returns pad in those blocks unless it is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BranchPadding {
    Off,
    Loops,
    All,
}

/// True when `return_type_tag` is an integer type narrower than the return
/// register at `target`, so the result occupies the low word and bits 32..63
/// carry none of it (SysV AMD64 3.2.3, AAPCS64 6.9, Win64: a sub-register
/// return leaves the rest of the register unspecified): `long` on LLP64,
/// and the types narrower than `int` on every target. A caller reading such
/// a result above the type's width extends it itself.
pub(crate) fn return_rides_low_word(return_type_tag: i64, target: Target) -> bool {
    use crate::c5::compiler::types as ty_helpers;
    use crate::c5::token::Ty;
    if ty_helpers::is_void_ty(return_type_tag) {
        return false;
    }
    let bare = ty_helpers::strip_unsigned(return_type_tag);
    if ty_helpers::is_pointer_ty(bare) {
        return target.ptr_width_bytes() == 4;
    }
    [Ty::Bool, Ty::Char, Ty::Short, Ty::Int]
        .iter()
        .any(|&t| bare == t as i64)
        || (bare == Ty::Long as i64 && target.long_width_bytes() == 4)
}

/// One resolved external import: a binding the program reaches
/// for via `Inst::CallExt`, plus everything the codegen and
/// writer need to wire it up. Built once per compilation by
/// [`ResolvedImports::resolve`] from the `#pragma binding(...)`
/// table the preprocessor parsed out of the included headers.
#[derive(Debug, Clone)]
pub(crate) struct ResolvedImport {
    /// Flat index into the program's `#pragma binding(...)` table
    /// -- the value the parser stored in the symbol's `val` field
    /// and emitted as `Inst::CallExt`'s `binding_idx`. The
    /// lowering uses [`ResolvedImports::index_of_binding`] to
    /// translate this back into a GOT / IAT slot index when
    /// patching call sites.
    pub binding_idx: i64,
    /// The portable c5-side name (`"printf"`). Used by the VM to
    /// dispatch to the right Rust shim, and in compile-error
    /// messages.
    pub local_name: String,
    /// The dylib's exported symbol (`"_printf"` on macOS,
    /// `"printf"` on Linux, `"printf"` on msvcrt). Goes verbatim
    /// into the symbol table / IAT name table.
    pub real_symbol: String,
    /// Index into [`ResolvedImports::dylibs`] -- which dylib this
    /// binding resolves through. Determines the LC_LOAD_DYLIB /
    /// DT_NEEDED / IMAGE_IMPORT_DESCRIPTOR the writer emits.
    pub dylib_index: usize,
    /// `true` when this import resolves through the runtime's flat
    /// namespace rather than [`Self::dylib_index`]'s dylib: a host
    /// symbol a shared library references and the loader supplies at
    /// `dlopen`. The Mach-O writer emits a flat-lookup bind; the ELF
    /// writer an undefined `.dynsym` entry with no `DT_NEEDED`.
    pub flat_lookup: bool,
    /// `true` when every reference to the import is weak: the Mach-O
    /// writer binds it weak, so dyld sets it to 0 when no image defines it.
    pub weak: bool,
    /// The ordinal a PE import names in place of [`Self::real_symbol`].
    pub ordinal: Option<u16>,
    /// What the symbol is; the ELF writer republishes it on the
    /// undefined `.dynsym` entry.
    pub kind: ImportKind,
    /// `true` if the binding's prototype ended with `, ...)`. The
    /// lowering reads this to decide whether the call site needs
    /// the platform's variadic ABI (macOS arm64 stack-packing,
    /// SysV `xor eax, eax`). Default `false` for bindings whose
    /// prototype the parser hasn't seen.
    pub is_variadic: bool,
    /// [`crate::c5::preprocessor::Binding::prototyped`].
    pub prototyped: bool,
    /// Number of fixed (non-variadic) parameters from the
    /// prototype -- the count *before* the trailing `...`.
    /// macOS arm64's variadic ABI passes these in `int_arg_regs`
    /// per AAPCS64; only the variadic tail spills to the stack.
    /// Meaningful only when `is_variadic == true`.
    pub fixed_args: usize,
    /// Return type tag (`Symbol::type_` encoding -- bare `Ty::Char`
    /// / `Ty::Int` / `Ty::Long` / ... possibly OR'd with the
    /// unsigned bit), `None` without a prototype on record. The codegen
    /// reads it after the call to decide whether the host's return
    /// register holds a sub-word value that needs sign- or zero-extension
    /// before becoming the c5 accumulator. Without the extension, msvcrt's
    /// `int` returns (atoi, fclose, ...) leave the upper 32 bits of RAX
    /// undefined, and a downstream 64-bit comparison against a negative
    /// literal sees garbage.
    pub return_type_tag: Option<i64>,
}

impl ResolvedImport {
    /// True when the prototype on record returns `float` or `double`, which
    /// arrive in the FP return register.
    pub(crate) fn returns_fp(&self) -> bool {
        use crate::c5::compiler::types as ty_helpers;
        self.return_type_tag.is_some_and(|tag| {
            let bare = ty_helpers::strip_unsigned(tag);
            ty_helpers::is_float_ty(bare) || ty_helpers::is_double_ty(bare)
        })
    }
}

/// What an import names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImportKind {
    /// A function, or a reference with no type information (`STT_FUNC`).
    Function,
    /// A data object an input symbol table typed `STT_OBJECT`.
    Object,
    /// A shared library's thread-local (`STT_TLS`): its slot holds the
    /// variable's offset from the thread pointer, which the loader writes
    /// (`R_X86_64_TPOFF64`, `R_AARCH64_TLS_TPREL64`).
    ThreadLocal,
}

/// Pre-baked DWARF byte streams from the multi-TU link.
/// `synth_build` populates this from `MergedNative`; the
/// final-image writer drops it into the output's `.debug_*`
/// sections instead of regenerating via `dwarf::emit`.
/// Address slots inside still need rebasing -- the producer
/// emitted them as placeholders paired with reloc records.
#[allow(dead_code)]
#[derive(Debug, Clone, Default)]
pub(crate) struct MergedDwarf {
    pub debug_info: Vec<u8>,
    pub debug_abbrev: Vec<u8>,
    pub debug_line: Vec<u8>,
    pub debug_str: Vec<u8>,
    /// Text-targeting DWARF relocs the linker couldn't apply
    /// without the writer's committed `.text` runtime address.
    /// Each entry stores the placeholder offset inside its
    /// parent merged section, the merged-text offset of the
    /// target, and the write width (4 or 8). The writer adds
    /// `text_vaddr` to `merged_text_offset` and writes
    /// little-endian bytes over the placeholder.
    pub debug_info_text_relocs: Vec<DwarfTextReloc>,
    pub debug_line_text_relocs: Vec<DwarfTextReloc>,
    /// Data-targeting DWARF relocs, the same shape against the merged
    /// data image: a `DW_OP_addr` in an object's `DW_AT_location`. The
    /// offset follows the linker's data convention, with the zero-fill
    /// tail continuing past the image length.
    pub debug_info_data_relocs: Vec<DwarfDataReloc>,
    /// The inputs' `.debug_frame` records; the writer appends its own
    /// table, for the functions the lowering emitted, behind them.
    pub debug_frame: MergedDwarfSection,
    /// Every other `.debug_*` section the link merged.
    pub other: Vec<MergedDwarfSection>,
}

/// A merged `.debug_*` section outside the four [`MergedDwarf`] names,
/// with its placeholders.
#[derive(Debug, Clone, Default)]
pub(crate) struct MergedDwarfSection {
    pub name: String,
    pub bytes: Vec<u8>,
    pub text_relocs: Vec<DwarfTextReloc>,
    pub data_relocs: Vec<DwarfDataReloc>,
}

/// One text-targeting DWARF reloc surfaced through
/// [`MergedDwarf`]. Mirrors [`crate::c5::linker::link::DebugTextReloc`]
/// so the writer doesn't need to reach across the linker module
/// boundary.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct DwarfTextReloc {
    pub byte_offset: u64,
    pub merged_text_offset: u64,
    pub width: u8,
}

/// One data-targeting DWARF reloc surfaced through [`MergedDwarf`].
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct DwarfDataReloc {
    pub byte_offset: u64,
    pub merged_data_offset: u64,
    pub width: u8,
}

/// One resolved dylib the program needs at load time. Distinct from
/// [`super::preprocessor::DylibSpec`] in that this only contains the
/// dylibs whose bindings the program *uses* -- declaring `<windows.h>`
/// without calling any of its symbols won't pull in `kernel32.dll`.
#[derive(Debug, Clone)]
pub(crate) struct ResolvedDylib {
    /// Header-side handle (`"libc"`, `"kernel32"`). Currently used
    /// only for error messages.
    #[allow(dead_code)]
    pub name: String,
    /// Loader-search-name or filesystem path. Goes verbatim into the
    /// LC_LOAD_DYLIB / DT_NEEDED / IMAGE_IMPORT_DESCRIPTOR Name field.
    pub path: String,
    /// The executable a Mach-O bundle loads into: its imports bind to the
    /// main executable, and no load command names it.
    pub main_executable: bool,
}

impl ResolvedDylib {
    /// The target's C runtime library, for code paths that need one
    /// when no `#pragma dylib` is in scope: the legacy-object link
    /// fallback and the Mach-O TLV libSystem anchor.
    pub fn runtime_default(target: Target) -> ResolvedDylib {
        let (name, path) = match target {
            Target::MacOSAarch64 => ("libSystem", "/usr/lib/libSystem.B.dylib"),
            Target::LinuxAarch64 => ("libc", "/lib/ld-linux-aarch64.so.1"),
            Target::LinuxX64 => ("libc", "/lib64/ld-linux-x86-64.so.2"),
            Target::WindowsX64 | Target::WindowsAarch64 => ("msvcrt", "msvcrt.dll"),
            Target::Wasm32 | Target::Wasm64 => ("env", "env"),
            Target::Wasm32Wasi | Target::Wasm64Wasi => {
                ("wasi_snapshot_preview1", "wasi_snapshot_preview1")
            }
        };
        ResolvedDylib {
            name: name.to_string(),
            path: path.to_string(),
            main_executable: false,
        }
    }
}

/// The full set of imports a single compilation needs, derived from
/// the SSA walk + the `#pragma binding` table. Each
/// [`ResolvedImport`]'s position in `imports` is also its GOT / IAT
/// slot index, so the lowering pass and the wire-format writer share
/// a single enumeration without coordinating through a static table.
#[derive(Debug, Default, Clone)]
pub(crate) struct ResolvedImports {
    pub imports: Vec<ResolvedImport>,
    pub dylibs: Vec<ResolvedDylib>,
    /// Data symbols bound to a host data object via `#pragma
    /// binding(data <lib>::<local>, "<host>")`. Each entry is
    /// `(local_name, host_symbol, dylib_index)`: the image-side symbol
    /// the source references, the dynamic symbol it resolves to, and
    /// the owning entry in `dylibs`. The ELF writer turns each into a
    /// COPY relocation; PE / Mach-O route the reference through a
    /// loader-filled import slot. Unlike `imports`, these are not call
    /// sites and carry no GOT/PLT slot of their own.
    pub data_bindings: Vec<(String, String, usize)>,
    /// The symbol version an import binds, keyed by
    /// [`ResolvedImport::local_name`], for the libraries the link read.
    /// `Some(None)` is a library that was read and versions nothing; an
    /// absent entry is one no input supplied, and the ELF writer takes
    /// the target's manifest for it.
    pub import_versions: alloc::collections::BTreeMap<String, Option<String>>,
}

impl ResolvedImports {
    /// The language handler a `__try` scope table names, from the target's
    /// C runtime; no binding names it, so its binding index is none.
    pub fn import_language_handler(&mut self, target: Target) {
        const NAME: &str = "__C_specific_handler";
        if self.imports.iter().any(|i| i.local_name == NAME) {
            return;
        }
        let dll = ResolvedDylib::runtime_default(target);
        let dylib_index = match self.dylibs.iter().position(|d| d.path == dll.path) {
            Some(i) => i,
            None => {
                self.dylibs.push(dll);
                self.dylibs.len() - 1
            }
        };
        self.imports.push(ResolvedImport {
            binding_idx: -1,
            local_name: NAME.into(),
            real_symbol: NAME.into(),
            dylib_index,
            flat_lookup: false,
            weak: false,
            ordinal: None,
            kind: ImportKind::Function,
            is_variadic: false,
            prototyped: false,
            fixed_args: 4,
            return_type_tag: None,
        });
    }

    /// Look up the slot index for a given binding-flat index.
    /// `None` if the program doesn't reach for that binding --
    /// callers should treat that as a codegen bug (lowering
    /// shouldn't emit a fixup for an `Inst::CallExt` whose
    /// `binding_idx` isn't in the resolved set).
    pub fn index_of_binding(&self, binding_idx: i64) -> Option<usize> {
        self.imports
            .iter()
            .position(|i| i.binding_idx == binding_idx)
    }

    /// Add a binding the writer needs even if the SSA walk didn't
    /// find a call site for it. Currently used by the ELF
    /// writers' `_start` stub, which always tail-calls libc `exit`
    /// regardless of whether the user's code did.
    ///
    /// Resolves by name through `program.dylibs` the same way the
    /// SSA walk would, so a source that forgot `<stdlib.h>` still
    /// gets the friendly "no `#pragma binding(... ::exit, ...)`"
    /// diagnostic instead of a writer-side panic.
    pub fn force_include_by_name(
        &mut self,
        local_name: &str,
        program: &Program,
    ) -> Result<(), C5Error> {
        if self.imports.iter().any(|i| i.local_name == local_name) {
            return Ok(());
        }
        let mut found: Option<(
            i64,
            &super::preprocessor::DylibSpec,
            &super::preprocessor::Binding,
        )> = None;
        let mut binding_idx: i64 = 0;
        'outer: for spec in &program.dylibs {
            for b in &spec.bindings {
                if b.local_name == local_name {
                    found = Some((binding_idx, spec, b));
                    break 'outer;
                }
                binding_idx += 1;
            }
        }
        let Some((idx, spec, b)) = found else {
            return Err(C5Error::hard(
                Code::UNDEFINED_SYMBOL,
                format!(
                    "no `#pragma binding(<dylib>::{local_name}, ...)` is in scope -- the target's \
                 `_start` stub needs `{local_name}` and the codegen has nowhere to import it from. \
                 Did you forget to `#include <stdlib.h>`?"
                ),
            ));
        };
        let dylib_index = match self.dylibs.iter().position(|d| d.name == spec.name) {
            Some(i) => i,
            None => {
                self.dylibs.push(ResolvedDylib {
                    name: spec.name.clone(),
                    path: spec.path.clone(),
                    main_executable: false,
                });
                self.dylibs.len() - 1
            }
        };
        self.imports.push(ResolvedImport {
            binding_idx: idx,
            local_name: local_name.to_string(),
            real_symbol: b.real_symbol.clone(),
            dylib_index,
            flat_lookup: false,
            weak: false,
            ordinal: None,
            kind: crate::c5::codegen::ImportKind::Function,
            is_variadic: b.is_variadic,
            prototyped: b.prototyped,
            fixed_args: b.fixed_args,
            return_type_tag: b.return_type_tag,
        });
        Ok(())
    }

    /// Import `exit` from the C library when the image binds that library
    /// and no binding for the name is in scope. The import takes a binding
    /// index past the binding table, which no call site carries.
    pub fn include_libc_exit(&mut self, program: &Program) {
        let Some(dylib_index) = self.dylibs.iter().position(|d| d.name == "libc") else {
            return;
        };
        if self.imports.iter().any(|i| i.local_name == "exit") {
            return;
        }
        let bindings: usize = program.dylibs.iter().map(|d| d.bindings.len()).sum();
        self.imports.push(ResolvedImport {
            binding_idx: bindings as i64,
            local_name: "exit".to_string(),
            real_symbol: "exit".to_string(),
            dylib_index,
            flat_lookup: false,
            weak: false,
            ordinal: None,
            kind: crate::c5::codegen::ImportKind::Function,
            is_variadic: false,
            prototyped: true,
            fixed_args: 1,
            return_type_tag: Some(crate::c5::compiler::types::void_ty()),
        });
    }

    /// Add a dylib no import references, for images that depend on a
    /// loader-resolved symbol outside the binding table. Prefers an
    /// in-scope `#pragma dylib` spec whose path contains `fragment`;
    /// falls back to the target's runtime dylib. No-op when a matching
    /// dylib is already listed.
    pub fn ensure_dylib(&mut self, fragment: &str, program: &Program, target: Target) {
        if self.dylibs.iter().any(|d| d.path.contains(fragment)) {
            return;
        }
        let dylib = program
            .dylibs
            .iter()
            .find(|s| s.path.contains(fragment))
            .map(|s| ResolvedDylib {
                name: s.name.clone(),
                path: s.path.clone(),
                main_executable: false,
            })
            .unwrap_or_else(|| ResolvedDylib::runtime_default(target));
        self.dylibs.push(dylib);
    }

    /// Collect every libc binding the program reaches for and
    /// look each one up in `program.dylibs`. The dylib list is
    /// built by deduplicating against `program.dylibs` ordering,
    /// so a program that calls `printf` (in `libc`) and
    /// `LoadLibraryA` (in `kernel32`) gets two dylibs in that
    /// declaration order.
    ///
    /// Sources: every walker AST `Expr::Call` with a `Sys` callee
    /// plus every `Inst::CallExt` / `Terminator::TailExt`
    /// reachable from `synthetic_ssa_funcs` and `user_ssa_funcs`.
    /// The two SSA vectors cover both fresh compiles (AST +
    /// synth) and archive reloads (round-tripped user SSA + synth).
    pub fn resolve(program: &Program) -> Result<Self, C5Error> {
        Self::resolve_with(program, &[])
    }

    /// [`resolve`](Self::resolve) plus `bodies`, the SSA a caller is about
    /// to lower in place of the AST walk. Those bodies are the authority
    /// on which imports the object references: an inlined callee's
    /// `Inst::CallExt` / `Inst::ImmExtCode` survives in its caller after
    /// the callee itself is gone, so scanning only the ASTs would leave
    /// the binding unresolved and the emit with nothing to point at.
    pub fn resolve_with(
        program: &Program,
        bodies: &[crate::c5::ir::FunctionSsa],
    ) -> Result<Self, C5Error> {
        let mut seen: alloc::collections::BTreeSet<i64> = alloc::collections::BTreeSet::new();
        let mut used: Vec<i64> = Vec::new();
        for func in &program.finished_functions {
            // Any `Sys`-class Ident denotes a reference to an
            // imported function, whether it is the callee of a
            // `Call` (`strcmp(a, b)`) or has its address taken
            // (`fp = strcmp`, `&strcmp`, a dispatch-table entry).
            // The address-of forms lower to `Inst::ImmExtCode` /
            // a `.data` trampoline and still need a resolved import.
            // `val` carries the binding's flat index for every form.
            for expr in &func.ast.exprs {
                let super::ast::Expr::Ident { class, val, .. } = expr else {
                    continue;
                };
                if *class != super::token::Token::Sys as i64 {
                    continue;
                }
                if seen.insert(*val) {
                    used.push(*val);
                }
            }
        }
        for func in program
            .synthetic_ssa_funcs
            .iter()
            .chain(program.user_ssa_funcs.iter())
            .chain(bodies.iter())
        {
            for inst in &func.insts {
                if let crate::c5::ir::Inst::CallExt { binding_idx, .. } = inst
                    && seen.insert(*binding_idx)
                {
                    used.push(*binding_idx);
                }
                // An import whose address is taken (`&strcmp`,
                // `Inst::ImmExtCode`) but never directly called still
                // needs a resolved import + PLT stub.
                if let crate::c5::ir::Inst::ImmExtCode(binding_idx) = inst
                    && seen.insert(*binding_idx)
                {
                    used.push(*binding_idx);
                }
            }
            for blk in &func.blocks {
                if let crate::c5::ir::Terminator::TailExt(idx) = blk.terminator
                    && seen.insert(idx)
                {
                    used.push(idx);
                }
            }
        }

        // Resolve each used binding-idx through `program.dylibs`.
        // Build the dylib list lazily: each new dylib gets
        // appended once and its index is reused for any further
        // bindings.
        let mut dylibs: Vec<ResolvedDylib> = Vec::new();
        let mut imports: Vec<ResolvedImport> = Vec::new();
        let weak = program.weak_link_names();
        for binding_idx in used {
            let Some((spec, b)) = lookup_binding(program, binding_idx) else {
                return Err(C5Error::internal(format!(
                    "Inst::CallExt binding_idx {binding_idx} is out of range for the \
                     program's `#pragma binding(...)` table"
                )));
            };
            let dylib_index = match dylibs.iter().position(|d| d.name == spec.name) {
                Some(i) => i,
                None => {
                    dylibs.push(ResolvedDylib {
                        name: spec.name.clone(),
                        path: spec.path.clone(),
                        main_executable: false,
                    });
                    dylibs.len() - 1
                }
            };
            imports.push(ResolvedImport {
                binding_idx,
                local_name: b.local_name.clone(),
                real_symbol: b.real_symbol.clone(),
                dylib_index,
                flat_lookup: false,
                weak: weak.contains(b.local_name.as_str()),
                ordinal: None,
                kind: crate::c5::codegen::ImportKind::Function,
                is_variadic: b.is_variadic,
                prototyped: b.prototyped,
                fixed_args: b.fixed_args,
                return_type_tag: b.return_type_tag,
            });
        }

        // Data symbols bound via `#pragma binding(data ...)`. A data
        // import is referenced as an object, never called, so it never
        // appears as an `Inst::CallExt`; it is collected here instead.
        // Every such binding in scope is carried through, and its
        // library with it; synth_build emits a COPY relocation only
        // when the final ELF image defines the local symbol zero-filled
        // (the runtime supplies `environ` for every hosted image, so the
        // binding binds it to the host's data object).
        // A binding naming a dllimport object is one too: a PE import
        // table does not tell data from functions.
        let dllimport_objects: alloc::collections::BTreeSet<&str> = (program.symbols.iter())
            .filter(|s| s.dllimport && s.class == crate::c5::token::Token::Glo as i64)
            .map(|s| s.name.as_str())
            .collect();
        let mut data_bindings: Vec<(String, String, usize)> = Vec::new();
        for spec in &program.dylibs {
            for b in &spec.bindings {
                if !b.is_data && !dllimport_objects.contains(b.local_name.as_str()) {
                    continue;
                }
                let dylib_index = match dylibs.iter().position(|d| d.name == spec.name) {
                    Some(i) => i,
                    None => {
                        dylibs.push(ResolvedDylib {
                            name: spec.name.clone(),
                            path: spec.path.clone(),
                            main_executable: false,
                        });
                        dylibs.len() - 1
                    }
                };
                let entry = (b.local_name.clone(), b.real_symbol.clone(), dylib_index);
                if !data_bindings.contains(&entry) {
                    data_bindings.push(entry);
                }
            }
        }

        // A `#pragma dylib(name, "path")` the unit's own source
        // declared but bound no symbol from still flows through as a
        // LOAD_DYLIB / DT_NEEDED entry: it is how a program names a
        // library it reaches only by runtime lookup, such as AppKit,
        // whose Objective-C classes must be registered before
        // `objc_getClass("NSApplication")` resolves. The passes above
        // collect only the dylibs an import routes to. A bundled
        // header's declaration is not a dependency -- `<math.h>` names
        // libm whether or not the unit calls into it -- so it stops
        // here, and the image records the library only when an import
        // routes to it. Append the rest in source-declared order so the
        // load-command sequence matches the user's intent.
        for spec in &program.dylibs {
            if !spec.own_header && !dylibs.iter().any(|d| d.name == spec.name) {
                dylibs.push(ResolvedDylib {
                    name: spec.name.clone(),
                    path: spec.path.clone(),
                    main_executable: false,
                });
            }
        }

        Ok(ResolvedImports {
            imports,
            dylibs,
            data_bindings,
            import_versions: alloc::collections::BTreeMap::new(),
        })
    }
}

/// Find the binding at flat-index `binding_idx` across all dylibs
/// in declaration order: the `binding_slot` the lexer seeded each
/// binding's local_name with, a `Token::Sys` symbol's `val`.
fn lookup_binding(
    program: &Program,
    binding_idx: i64,
) -> Option<(
    &super::preprocessor::DylibSpec,
    &super::preprocessor::Binding,
)> {
    if binding_idx < 0 {
        return None;
    }
    let target = binding_idx as usize;
    let mut running = 0usize;
    for spec in &program.dylibs {
        if running + spec.bindings.len() > target {
            return Some((spec, &spec.bindings[target - running]));
        }
        running += spec.bindings.len();
    }
    None
}

/// One resolved data-import copy relocation. `host_symbol` is the
/// dynamic data symbol to bind (e.g. `__environ`); the local data
/// object the image already defines sits at `local_offset` within its
/// `.data` (or `.bss` when `is_bss`) section, `size` bytes wide. The
/// ELF writer exports `host_symbol` at that runtime address and emits
/// an `R_*_COPY` so the loader binds the host's object into the image.
#[derive(Debug, Clone)]
pub(crate) struct CopyRelocReq {
    pub host_symbol: String,
    pub local_offset: u64,
    pub is_bss: bool,
    pub size: u64,
    /// The library whose object the copy takes, an index into
    /// [`ResolvedImports::dylibs`], and the version the object binds there,
    /// as [`ResolvedImports::import_versions`] states one.
    pub library: Option<(usize, Option<Option<String>>)>,
}

/// Where each piece of the program-being-built ends up in the final
/// image. The codegen and image-writer halves both populate this --
/// the codegen knows the code bytes, the pinned data bytes, and which
/// libc symbols the code wants to call; the writer arranges them into
/// segments and patches the codegen's GOT / data / function-pointer
/// placeholders with the actual vmaddrs.
/// A defined global symbol exported from an executable image so a
/// dynamically loaded module can bind against it. Carries the
/// attributes the defining unit's `.symtab` gave the symbol, so the
/// writers republish them rather than re-deriving them.
#[derive(Debug, Clone)]
pub(crate) struct DynamicExport {
    pub name: String,
    pub section: DynamicExportSection,
    /// Byte offset within the section's offset space (see
    /// [`DynamicExportSection`]).
    pub offset: u64,
    /// Byte length of the object or function body; zero when the
    /// definition carried no size. A consumer resolving a copy
    /// relocation against a data export needs it.
    pub size: u64,
    /// Data object rather than code -- `STT_OBJECT` / `STT_FUNC`.
    pub is_object: bool,
    /// `STB_WEAK` definition: a strong definition elsewhere in the
    /// process overrides it.
    pub weak: bool,
}

/// One row of a linked image's static symbol table: a symbol a unit
/// defines, with the type, binding, size and visibility its `.symtab`
/// gave it.
#[derive(Debug, Clone)]
pub(crate) struct ImageSymbol {
    pub name: String,
    pub place: SymbolPlace,
    pub size: u64,
    /// `st_info`: the binding in the high nibble, the type in the low.
    pub info: u8,
    /// `st_other`: the visibility.
    pub other: u8,
}

/// Where an [`ImageSymbol`] lies: a byte offset in [`Build::text`], in
/// [`Build::data`], in the zero-fill past it, or in the thread-local block
/// (`.tdata` then `.tbss`), or a link-time constant (`SHN_ABS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SymbolPlace {
    Text(u64),
    Data(u64),
    Bss(u64),
    Tls(u64),
    Abs(u64),
}

/// The offset space a [`DynamicExport`] addresses. The writer maps
/// the offset to a runtime address and to the output section that
/// holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DynamicExportSection {
    /// Byte offset within [`Build::text`].
    Text,
    /// Byte offset within the merged data-byte space
    /// `[read-only prefix][relro][writable data][zero-fill tail]`: the same
    /// space [`DataFixup`] addresses, so an offset at or past
    /// `Build::data.len()` names a `.bss` byte.
    Data,
    /// Byte offset within the TLS template, `.tdata` then `.tbss`: an ELF
    /// `STT_TLS` symbol's value.
    Tls,
}

/// `.init_array` / `.fini_array` placement in the merged data segment.
/// Each is `(byte offset within `data`, byte length)`, or `None` when the
/// program declares no constructors / destructors. The dynamic-ELF writer
/// converts the offset to a vaddr and emits the matching DT_INIT_ARRAY /
/// DT_FINI_ARRAY (plus the size tags) so the dynamic loader runs the
/// pointer arrays; the slots themselves carry R_*_RELATIVE from the link.
#[derive(Debug, Clone, Copy, Default)]
pub struct InitFiniArrays {
    pub init: Option<(u64, u64)>,
    pub fini: Option<(u64, u64)>,
    /// The PE TLS directory's null-terminated callback array.
    pub tls_callbacks: Option<u64>,
    /// The PE TLS directory's own place, when a unit names `_tls_used`.
    pub tls_directory: Option<u64>,
    /// The PE load-config directory, `_load_config_used`, where an input
    /// defines it.
    pub load_config: Option<u64>,
}

/// Stream a resolved relocation's site or target lives in. `Data`
/// offsets index the unified data stream (read-only prefix, then
/// writable data, then the zero-fill region); the ELF writer maps
/// them onto `.rodata` / `.data` / `.bss`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EmitStream {
    Text,
    Data,
}

/// What a resolved relocation's target names: an offset in a stream,
/// an offset from the GOT base, or a link-time constant address, which
/// the ELF writer emits against no symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EmitTarget {
    Stream(EmitStream),
    GotBase,
    Absolute,
}

/// One resolved relocation carried into a final ELF image under
/// `--emit-relocs`: the KASLR-style consumers read the surviving
/// `.rela.*` sections to locate every fixed-up slot.
#[derive(Debug, Clone, Copy)]
pub(crate) struct EmittedFinalReloc {
    pub site: EmitStream,
    /// Site offset within its stream.
    pub site_offset: u64,
    /// ELF relocation type as applied.
    pub rtype: u32,
    pub target: EmitTarget,
    /// Resolved `S + A`: an offset into the target stream or from the
    /// GOT base, or the address itself.
    pub addend: i64,
}

/// A data slot the loader binds to `import + addend`; `import` indexes the resolved imports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataImportBind {
    pub data_offset: u64,
    pub import: usize,
    pub addend: i64,
}

/// A slot an unwinder reads a routine's address from: an import's, which
/// the loader binds, or one in the data-byte space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PointerSlot {
    Import(usize),
    Data(u64),
}

/// A linked Mach-O input's compact unwind entry at its `Build::text`
/// offset, with its personality routine's slot and its LSDA's data offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompactUnwind {
    pub text_offset: u64,
    pub encoding: u32,
    pub personality: Option<PointerSlot>,
    pub lsda: Option<u64>,
}

/// A linked Mach-O input's `__eh_frame`: the bytes, the fields the writer
/// fills, and each FDE's offset with its function's `Build::text` offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EhFrameBlock {
    pub bytes: Vec<u8>,
    pub fields: Vec<EhFrameField>,
    pub fdes: Vec<(u32, u64)>,
}

/// `width` (4 or 8) bytes at `offset` holding `target - field`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EhFrameField {
    pub offset: u32,
    pub width: u8,
    pub target: EhFrameTarget,
}

/// A text offset, a data offset attributed to the region of `anchor` (as
/// [`DataPcRelReloc`] does), or a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EhFrameTarget {
    Text(u64),
    Data { offset: u64, anchor: u64 },
    Slot(PointerSlot),
}

/// An input section the merge grouped by name across units (a C-identifier
/// name, or `.eh_frame`), for a writer that gives it an output section of
/// its own. `offset` is into `Build::data`, or into the zero-fill region
/// when `bss`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedSection {
    pub name: String,
    pub offset: u64,
    pub size: u64,
    pub align: u64,
    /// Zero-fill: no file bytes.
    pub bss: bool,
    /// Loader-writable, as the data and relro families are.
    pub write: bool,
    /// A literal section's constant size: 1 for strings, else 4, 8, or 16.
    pub literals: Option<u8>,
}

/// The `/EXPORT:` options past a plain export: `@ordinal`, the name's slot
/// in the export address table; `NONAME`, no entry in the name table;
/// `PRIVATE`, none in the import library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportForm {
    pub name: String,
    pub ordinal: Option<u16>,
    pub noname: bool,
    pub private: bool,
}

/// A map from PC to the native offset its code starts at, read as the
/// table the lowering fills: `usize::MAX` where a PC in range has none.
/// The lowering's PCs are dense, so its map is that table. A link's PCs are
/// offsets into the merged code, of which only the function entries and
/// the relocation targets are named, so its map holds those alone.
#[derive(Debug, Clone)]
pub(crate) enum PcMap {
    Table(Vec<usize>),
    Sparse {
        len: usize,
        at: crate::hash::HashMap<usize, usize>,
    },
}

impl Default for PcMap {
    fn default() -> Self {
        PcMap::Table(Vec::new())
    }
}

impl From<Vec<usize>> for PcMap {
    fn from(table: Vec<usize>) -> Self {
        PcMap::Table(table)
    }
}

impl FromIterator<usize> for PcMap {
    fn from_iter<I: IntoIterator<Item = usize>>(iter: I) -> Self {
        PcMap::Table(iter.into_iter().collect())
    }
}

impl PcMap {
    /// An empty map that holds only the entries set.
    pub(crate) fn sparse() -> Self {
        PcMap::Sparse {
            len: 0,
            at: crate::hash::HashMap::default(),
        }
    }

    pub(crate) fn len(&self) -> usize {
        match self {
            PcMap::Table(t) => t.len(),
            PcMap::Sparse { len, .. } => *len,
        }
    }

    pub(crate) fn get(&self, pc: usize) -> Option<&usize> {
        match self {
            PcMap::Table(t) => t.get(pc),
            PcMap::Sparse { len, at } => (pc < *len).then(|| at.get(&pc).unwrap_or(&usize::MAX)),
        }
    }

    pub(crate) fn last(&self) -> Option<&usize> {
        self.get(self.len().checked_sub(1)?)
    }

    /// Append an entry for the PC `len()`.
    pub(crate) fn push(&mut self, native: usize) {
        match self {
            PcMap::Table(t) => t.push(native),
            PcMap::Sparse { len, at } => {
                at.insert(*len, native);
                *len += 1;
            }
        }
    }

    /// Set `pc`'s entry, extending the map to hold it.
    pub(crate) fn set(&mut self, pc: usize, native: usize) {
        match self {
            PcMap::Table(t) => {
                if t.len() <= pc {
                    t.resize(pc + 1, usize::MAX);
                }
                t[pc] = native;
            }
            PcMap::Sparse { len, at } => {
                *len = (*len).max(pc + 1);
                at.insert(pc, native);
            }
        }
    }

    /// Extend the map to `len` PCs, the new ones without an entry.
    pub(crate) fn extend_to(&mut self, new_len: usize) {
        match self {
            PcMap::Table(t) if t.len() < new_len => t.resize(new_len, usize::MAX),
            PcMap::Sparse { len, .. } => *len = (*len).max(new_len),
            PcMap::Table(_) => {}
        }
    }
}

impl core::ops::Index<usize> for PcMap {
    type Output = usize;
    fn index(&self, pc: usize) -> &usize {
        self.get(pc).expect("a PC the map holds")
    }
}

/// A `.debug_line` row: the instruction whose first byte is at `at` in
/// `Build::text` belongs to `line` and `col` of file `file`, an index into
/// `Program::source_files`. `col` is 1-based, 0 where the frontend records
/// none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LineRow {
    pub at: usize,
    pub line: u32,
    pub col: u32,
    pub file: u32,
}

#[derive(Debug, Default)]
pub(crate) struct Build {
    /// What the lowering's sink reported, at the level each row
    /// resolved to. The caller prints them; a row that resolved to
    /// `Error` has already failed the lowering.
    pub diagnostics: Vec<crate::c5::diag::Diagnostic>,
    /// Machine code, ready to be placed in `__TEXT,__text`.
    pub text: Vec<u8>,
    /// Named data sections a writer can emit in their own right, as
    /// offsets in the data stream. Only the merged link path fills this.
    pub named_sections: Vec<NamedSection>,
    /// The exports an ordinal or `NONAME` shapes (PE).
    pub export_forms: Vec<ExportForm>,
    /// A PE name import's hint by its symbol, where an import library
    /// states one.
    pub import_hints: alloc::collections::BTreeMap<String, u16>,
    /// The prologue steps an asm function's `.seh_*` directives give it,
    /// keyed by its name.
    pub asm_unwind: Vec<(String, UnwindSteps)>,
    /// Named code sections, as offsets in `text`. Only the merged link path
    /// fills this. Each image writer gives each a header, and the link
    /// places them ahead of the other code; for PE each one starts on a
    /// multiple of the image's section alignment.
    pub named_code_sections: Vec<NamedSection>,
    /// The linked Mach-O inputs' unwind tables; only the merged link path
    /// fills them.
    pub compact_unwind: Vec<CompactUnwind>,
    pub eh_frame: Vec<EhFrameBlock>,
    /// Data slots naming an import, which the loader binds (Mach-O, ELF).
    pub data_import_binds: Vec<DataImportBind>,
    /// The same for `_Thread_local` template slots (`tls_data` offsets).
    pub tls_data_import_binds: Vec<DataImportBind>,
    /// Imports, ascending, whose call stub code takes as a value: an ELF
    /// executable publishes it as the import's address (a canonical PLT entry).
    pub canonical_imports: Vec<usize>,
    /// Imports, ascending, that name the image's own definitions.
    pub preemptible_imports: Vec<usize>,
    /// `--emit-relocs` records; empty unless the link requested them.
    pub emitted_relocs: Vec<EmittedFinalReloc>,
    /// Data-import copy relocations resolved against the merged symbol
    /// table (multi-TU link path). Each names a host data symbol to
    /// export at a local data/bss slot the image defines, bound with an
    /// `R_*_COPY` relocation. Empty on the single-TU and non-ELF paths.
    pub copy_relocs: Vec<CopyRelocReq>,
    /// Initialized data segment: string literals + zero-initialized
    /// globals. Copied into `__DATA,__data` by the writer; offsets
    /// into this buffer match the SSA emit's view of the data
    /// segment, so a `DataFixup { data_offset: K }` resolves to
    /// byte K of this `Vec`.
    pub data: Vec<u8>,
    /// Length of the read-only prefix of [`Self::data`]. Bytes below
    /// it are `const`-qualified storage with no relocated slot, so the
    /// image writers can place them in a section the loader maps
    /// without write permission; the rest stays writable. Zero when
    /// the producer segregated nothing.
    pub data_ro_len: usize,
    /// End of the relro region: `data[data_ro_len..data_relro_len]`
    /// is read-only storage with loader-written slots. The ELF image
    /// writer covers it by `PT_GNU_RELRO`; writers without such a
    /// mechanism keep it writable. Equals [`Self::data_ro_len`] when
    /// the producer segregated no such region.
    pub data_relro_len: usize,
    /// Base alignment `data` requires in the image, at least 8.
    /// Raised past 8 only by linked foreign sections with a larger
    /// sh_addralign (e.g. `.rodata.cst16`); the writers place the
    /// data section at a multiple of it.
    pub data_align: usize,
    /// Base alignment `text` requires in the image, at least 16.
    /// Raised past 16 only by an inline-asm alignment directive above
    /// the section default (`.p2align 6`) or a linked object with a
    /// larger `.text` sh_addralign; a raise makes every writer place
    /// `text[0]` at a multiple of it (relocatable ELF via sh_addralign,
    /// the image writers past their entry stub) so section-relative
    /// alignment padding holds absolutely. At the default 16 the
    /// writers keep their established placement byte-identically.
    pub text_align: usize,
    /// Bytes of zero-initialized data placed past the file image, in the
    /// `[data.len(), data.len() + bss_size)` offset range. Carries no file
    /// storage: the loader zero-fills it (ELF `p_memsz > p_filesz`, PE
    /// `VirtualSize > SizeOfRawData`, Mach-O `vmsize > filesize`). A data
    /// offset at or past `data.len()` names a byte in this region.
    pub bss_size: i64,
    /// `.init_array` / `.fini_array` placement in `data`. Consumed by the
    /// dynamic-ELF writer to emit DT_INIT_ARRAY / DT_FINI_ARRAY.
    pub init_fini_arrays: InitFiniArrays,
    /// Offset (within `text`) of the program's entry point. Becomes
    /// the entry address of `LC_MAIN`.
    pub entry_offset: usize,
    /// Each entry records a placeholder reference (adrp + ldr) the
    /// codegen left for the image writer to patch with the resolved
    /// address of the __got slot of import `import_index`.
    pub got_fixups: Vec<GotFixup>,
    /// Each entry records an `adrp + add` placeholder pair the codegen
    /// left for a load-of-data-address sequence. The writer patches it
    /// with the page-relative address of `__data + data_offset`.
    pub data_fixups: Vec<DataFixup>,
    /// Sites naming the GOT base (ELF) or `__ImageBase` (PE).
    pub base_fixups: Vec<BaseFixup>,
    /// Fields holding the distance between two image addresses; see [`ImageRelField`].
    pub image_rel_fields: Vec<ImageRelField>,
    /// Object-linked PC-relative fields that read an import's slot.
    /// Populated only by the multi-object synthesizer; see
    /// [`GotPcRelFixup`].
    pub got_pcrel_fixups: Vec<GotPcRelFixup>,
    /// Read-only data the emit produced (switch dispatch tables) with
    /// its code-reference and slot fixups. See [`RodataBuild`].
    pub rodata: RodataBuild,
    /// Object-link rel32 slots in the data stream targeting `.text`.
    /// Populated only by the multi-object synthesizer; see
    /// [`DataPcRelReloc`].
    pub data_pcrel_relocs: Vec<DataPcRelReloc>,
    /// Object-link pc-relative fields in `Build::text` targeting the
    /// data-byte space. Populated only by the multi-object
    /// synthesizer; see [`TextPcRelReloc`].
    pub text_pcrel_relocs: Vec<TextPcRelReloc>,
    /// Object-link absolute fields in `Build::text`. Populated only by
    /// the multi-object synthesizer, and only for an output format
    /// that rebases an executable section; see [`TextAbsReloc`].
    pub text_abs_relocs: Vec<TextAbsReloc>,
    /// Each entry records an `adrp + add` placeholder pair the codegen
    /// left for a function-pointer literal. The writer patches it with
    /// the page-relative address of `__text + target_native_offset`.
    pub func_fixups: Vec<FuncFixup>,
    /// Sparse map from SSA-tier PC (ent_pc / end_pc /
    /// block_start_pc / sentinel) to the byte offset within
    /// `Build::text` where that PC's emitted instructions start.
    /// `usize::MAX` for indices that aren't a recognized PC. The
    /// last entry is the total code length, so `[i+1] - [i]` gives
    /// the byte length covered between PCs `i` and `i+1`.
    pub pc_to_native: PcMap,
    /// `ent_pc` of every function the lowering emitted, in
    /// lowering (= emission) order. The DWARF builder iterates
    /// this to produce one `Subprog` per function.
    pub func_ent_pcs: Vec<usize>,
    /// Byte offset just past each function's last instruction, parallel to
    /// [`Self::func_ent_pcs`]. The next entry's start is not the same
    /// number under [`NativeOptions::min_function_alignment`], which puts
    /// fill between the two; a symbol's size and a DWARF subprogram's
    /// high PC take this instead. Empty for producers that record no ends
    /// (the linker's synthesized build, test fixtures), where the next
    /// function's start stands in as before.
    pub func_ends: Vec<usize>,
    /// `-fpatchable-function-entry` NOP areas, one per function that has
    /// one, in emission order.
    pub patchable_entries: Vec<EntryArea>,
    /// Byte offsets of the profiling call sites `-mrecord-mcount`
    /// records, in emission order.
    pub mcount_sites: Vec<usize>,
    /// The functions that return ahead of their frame, in emission order.
    pub early_returns: Vec<EarlyReturn>,
    /// The `__try` scope tables, in emission order.
    pub seh_rows: Vec<SehRow>,
    /// The text offset of the language handler an input defines, which the
    /// scope tables name instead of an imported one.
    pub seh_handler: Option<usize>,
    /// Source-level function names parallel to `func_ent_pcs`,
    /// populated from `FunctionSsa::name` during the per-arch
    /// emit loop. Empty entries surface for archive-reloaded
    /// units (the name doesn't round-trip yet) and for test-only
    /// fixtures. The symbol-table and DWARF emitters consult
    /// this column first, then fall back to a `fn_<ent_pc>`
    /// placeholder.
    pub func_names: Vec<String>,
    /// Per-arch call sites to external symbols recorded during
    /// the SSA emit pass, before PLT trampoline application.
    /// Final-image writers don't read this; the
    /// `OutputKind::Relocatable` writer surfaces each entry as
    /// an ELF `.rela.text` reloc against the import's symbol.
    #[allow(dead_code)] // consumed only by the std-only elf_reloc writer
    pub reloc_call_sites: Vec<RelocCallSite>,
    /// Cross-TU user-function call sites. Each entry pairs the
    /// byte offset of the BL / CALL placeholder with the callee's
    /// symbol name. The codegen redirects every `Inst::Call`
    /// whose `target_pc` matches a [`Program::extern_function_imports`]
    /// placeholder into this list, leaves the imm26 / disp32
    /// at zero, and skips the matching intra-unit `Fixup::Bl`
    /// resolution. The `OutputKind::Relocatable` writer emits one
    /// undefined-extern symbol per unique name plus one
    /// `R_AARCH64_CALL26` / `R_X86_64_PLT32` reloc per call site
    /// in `.rela.text`. The JIT refuses a build with entries here
    /// (`undefined reference`); final-image writers leave the
    /// field untouched.
    #[allow(dead_code)] // consumed only by the std-only elf_reloc writer
    pub user_extern_call_sites: Vec<UserExternCallSite>,
    /// Calls and tail branches to code of the unit beyond the branch's
    /// reach. The `OutputKind::Relocatable` writer leaves each one a
    /// relocation against the unit's text, which the link routes
    /// through a range-extension thunk.
    #[allow(dead_code)] // consumed only by the std-only elf_reloc writer
    pub far_branch_sites: Vec<FarBranchSite>,
    /// Cross-TU data references. Populated by the SSA emitters
    /// for every `Inst::ImmData(0)` whose value-id appears in
    /// `FunctionSsa::extern_imm_data_refs`. The
    /// `OutputKind::Relocatable` writer turns each entry into
    /// a named undefined-data symbol + a `.rela.text` pair
    /// (`R_AARCH64_ADR_PREL_PG_HI21 + ADD_ABS_LO12_NC` on
    /// aarch64, `R_X86_64_PC32` on x86_64). Final-image writers
    /// resolve them through the linker's merged symbol table.
    #[allow(dead_code)] // consumed only by the std-only elf_reloc writer
    pub user_extern_data_refs: Vec<UserExternDataRef>,
    /// SSA-side `.debug_line` rows, one each time the source position
    /// recorded for consecutive instructions changes. Empty for builds
    /// whose SSA has no source info attached.
    pub ssa_line_rows: Vec<LineRow>,
    /// Per-Build resolved import set. Built by lowering once it knows
    /// which libc ops the program uses; consumed by the wire-format
    /// writer to populate the IAT / dynsym / __got tables.
    /// `GotFixup::import_index` is an index into `imports.imports`.
    pub imports: ResolvedImports,
    /// ABI in effect for this build. Set by `lower_for` from the
    /// target. The wire-format writers read it for entry-stub
    /// register choices (which int-arg register holds argc /
    /// argv at `_start`, etc.) so the choice lives in one place
    /// rather than being re-derived from `Machine` per writer.
    pub abi: Abi,
    /// Thread-local data segment, byte-for-byte copy of
    /// `Program::tls_data`. The writer routes the first
    /// `tls_init_size` bytes to `.tdata` (initialized TLS image)
    /// and the remainder to `.tbss` (zero-fill TLS bss).
    pub tls_data: Vec<u8>,
    /// Number of `tls_data` bytes that are statically initialized.
    /// `tls_data.len() - tls_init_size` bytes are zero-fill.
    pub tls_init_size: usize,
    /// Zero-filled thread-local bytes past `tls_data`
    /// ([`Program::tls_zero_fill_len`]).
    pub tls_zero_fill_len: usize,
    /// Alignment of `tls_data`, at least 8: the ELF writer's `PT_TLS`
    /// `p_align`, and the rounding the thread-pointer-relative offsets
    /// take (variant II rounds the block size up to it, variant I the
    /// TCB reserve).
    pub tls_align: usize,
    /// A shared library's thread-local GOT entries, the text fields reading
    /// them, and whether an initial-exec one needs the static TLS block.
    pub tls_got: Vec<TlsGotEntry>,
    pub tls_got_fields: Vec<TlsGotField>,
    pub static_tls: bool,
    /// Win64 TLS-index fixups -- one entry per `Inst::TlsAddr`
    /// lowering site on a Win64 target. The writer reserves a
    /// 4-byte `_tls_index` slot in `.data`, builds the
    /// `IMAGE_TLS_DIRECTORY`, and patches each fixup with the
    /// displacement to the slot. Empty for non-Win64 targets and
    /// for Win64 programs with no `_Thread_local` globals.
    pub tls_index_fixups: Vec<TlsIndexFixup>,
    /// The data-byte offset of a link-defined `_tls_index` the TLS directory names.
    pub tls_index_slot: Option<u64>,
    /// The data-byte offset and size of the delay-load descriptor table.
    pub delay_import_table: Option<(u64, u64)>,
    /// macOS arm64 Thread-Local Variable fixups -- one entry per
    /// `Inst::TlsAddr` site on macOS. Each records an
    /// `adrp + add` pair to be patched with the address of the
    /// per-variable `__thread_vars` descriptor.
    pub macho_tlv_fixups: Vec<MachoTlvFixup>,
    /// macOS arm64 TLV descriptors. One entry per distinct TLS
    /// variable referenced by the program; each descriptor's
    /// `offset_in_block` is the byte offset within
    /// `Build::tls_data` (matching `Inst::TlsAddr`'s operand).
    /// The writer emits a 24-byte descriptor per entry into the
    /// `__DATA,__thread_vars` section: `[ __tlv_bootstrap | 0 |
    /// offset_in_block ]`. Empty unless the target is macOS arm64
    /// and the program declares `_Thread_local` globals.
    pub macho_tlv_descriptors: Vec<MachoTlvDescriptor>,
    /// Linux/x86_64 TLS access fixups -- one entry per `Inst::TlsAddr`
    /// site. The codegen emits `mov rd, fs:[0]; sub rd, imm32` with
    /// `imm32` left 0; the linker patches it with the variable's
    /// negative offset from the thread pointer once the units' TLS
    /// blocks are merged. Carries the access target (a cross-unit
    /// extern symbol, or this unit's own TLS at a byte offset) because
    /// the per-variable offset is only known after the merge. Empty for
    /// non-Linux/x86_64 targets and for programs with no TLS access.
    pub elf_tpoff_fixups: Vec<ElfTpoffFixup>,
    /// Address-of-global initializers (`int *p = &x;`). Each
    /// entry pairs a 8-byte slot in `data` with the data-
    /// segment offset of the variable being pointed at. Mirror
    /// of [`Program::data_relocs`]; `lower_for` clones it onto
    /// `Build` so the per-format writer doesn't have to plumb
    /// the program through alongside the build.
    pub data_relocs: Vec<crate::c5::program::DataReloc>,
    /// Pointer-to-extern-data initializers; mirror of
    /// [`Program::extern_data_relocs`]. The per-format writer emits a
    /// named relocation against the data symbol, resolved at link time.
    pub extern_data_relocs: Vec<crate::c5::program::ExternDataReloc>,
    /// Function-pointer initializers in the data segment. Mirror
    /// of [`Program::code_relocs`]. Each entry pairs a data-segment
    /// slot with the ent_pc of a function; the per-format
    /// writer translates the PC to the native code offset via
    /// `pc_to_native` and patches the slot to the runtime
    /// code address.
    pub code_relocs: Vec<crate::c5::program::CodeReloc>,
    /// Address-constant initializers of `_Thread_local` objects; mirrors of
    /// [`Program::tls_data_relocs`] / `tls_extern_data_relocs` /
    /// `tls_code_relocs`. Slots are `tls_data` offsets, so the per-format
    /// writer sites them against the TLS template rather than `.data`.
    pub tls_data_relocs: Vec<crate::c5::program::DataReloc>,
    pub tls_extern_data_relocs: Vec<crate::c5::program::ExternDataReloc>,
    pub tls_code_relocs: Vec<crate::c5::program::CodeReloc>,
    /// Data slots holding a `&&label` address, filled by native emit
    /// once each owning function's block layout is final.
    pub label_relocs: Vec<LabelReloc>,
    /// `.data` and `_Thread_local` template slots naming `__ImageBase`.
    pub image_base_slots: Vec<ImageBaseSlot>,
    pub tls_image_base_slots: Vec<ImageBaseSlot>,
    /// `#pragma export(<name>)`-declared functions. Mirror of
    /// [`Program::exports`]. Empty for executable output;
    /// populated for shared-library output, when the
    /// per-format writer turns each entry into a real export
    /// record.
    pub exports: Vec<crate::c5::program::ExportedFunction>,
    /// Defined global symbols carried as dynamic exports of an
    /// executable image. macOS links an executable so its
    /// default-visibility globals are exported, which lets a
    /// dynamically loaded module (`dlopen`) bind against the
    /// executable's symbols (an extension module resolving the host
    /// program's objects and functions). Populated only for executable
    /// Mach-O output; empty for shared libraries (which use
    /// `exports`) and on other targets, whose writers ignore it.
    pub dynamic_exports: Vec<DynamicExport>,
    /// A PE image's forwarded exports: `(name, "dll.export")`.
    pub forwarded_exports: Vec<(String, String)>,
    /// The exports of protected visibility, which an ELF image states as
    /// `STV_PROTECTED` in `.dynsym`.
    pub protected_exports: alloc::collections::BTreeSet<String>,
    /// The definitions bound `STB_GNU_UNIQUE`, which an ELF image states in
    /// both symbol tables and marks `ELFOSABI_GNU` for.
    pub unique_symbols: alloc::collections::BTreeSet<String>,
    /// A linked image's static symbol table past its import trampolines,
    /// locals first. Empty where no link produced the build.
    pub image_symbols: Vec<ImageSymbol>,
    /// Whether this build should produce an executable or a
    /// shared library (dylib / .so / DLL). Set from
    /// [`NativeOptions::output_kind`]. The writer dispatches
    /// on this to pick filetype, entry-point machinery, and
    /// export-table layout.
    pub output_kind: OutputKind,
    /// [`NativeOptions::pic`] or [`NativeOptions::pic_link`]. The
    /// relocatable writer reads it to place `const` storage whose
    /// initializer carries a relocation: `.rodata` without it (the
    /// relocation resolves at link time and nothing writes the storage
    /// afterwards), `.data.rel.ro` with it (the load-time fixup needs a
    /// writable page until the relocation is applied). Keeping the two
    /// apart lets `.rodata` stay pure, so the pure `const` objects of
    /// the same unit hold the read-only prefix.
    pub pic_link: bool,
    /// The executable's form. The ELF writer places an image of a
    /// placed form at its link address and adds the loader tables when
    /// it binds a shared-library symbol.
    pub exec_form: ExecForm,
    /// The container options a link asked for.
    pub elf: ElfImageOptions,
    /// Mirror of [`NativeOptions::code_model`]. The relocatable writer

    /// reads it to pick the external-address form; see [`CodeModel`].
    pub code_model: CodeModel,
    /// Mirror of [`NativeOptions::elf_class`]. Fixes the on-disk
    /// record widths and the relocation ABI of a `-c` object.
    pub elf_class: ElfClass,
    /// Mirror of [`NativeOptions::keep_local_labels`]. The relocatable
    /// writer keeps the assembler's local-label temporaries in `.symtab`
    /// when set.
    pub keep_local_labels: bool,
    /// The shared library's own name, recorded in the image so a
    /// consumer that links against it by name references the file it
    /// loads at runtime (PE export-directory Name, Mach-O
    /// `LC_ID_DYLIB` install name). `None` falls back to the
    /// per-format default. Set to the `-o` basename for `--shared`.
    pub shared_lib_name: Option<alloc::string::String>,
    /// Bytecode PC of a user-defined `DllMain`. Mirror of
    /// [`Program::dllmain_pc`]; only the PE writer reads it,
    /// and only for [`OutputKind::SharedLibrary`] output.
    /// `None` (no user DllMain) -> writer emits the
    /// boilerplate `mov eax, 1; ret` stub. `Some(pc)` -> writer
    /// suppresses the stub and points
    /// `IMAGE_OPTIONAL_HEADER64::AddressOfEntryPoint` at the
    /// user's body via `pc_to_native[pc]`.
    pub dllmain_pc: Option<usize>,
    /// Mirror of [`NativeOptions::debug_info`], assigned in
    /// `lower_for`. The per-format writers gate DWARF section
    /// emission on this -- when `false`, no `.debug_*` sections
    /// appear in the output image. `Build::default()` derives
    /// `false`.
    pub debug_info: bool,
    /// [`NativeOptions::unwind_tables`].
    pub unwind_tables: bool,
    /// Pre-baked merged DWARF byte streams. Set by the
    /// multi-TU link synthesizer (`synth_build.rs`) so the
    /// final-image writer consumes the linker-merged bytes
    /// instead of regenerating via `dwarf::emit`. `None`
    /// (the in-memory compile path) falls back to the on-the-fly
    /// emitter. Each tuple element is the matching standard
    /// section payload; relocs against runtime addresses
    /// (`DwarfReloc` entries from the producer) are still
    /// pending and need to be applied by the writer once it
    /// knows the final vmaddr layout.
    #[allow(dead_code)]
    pub merged_dwarf: Option<MergedDwarf>,
    /// The path a PE image's debug directory names for its program
    /// database; the PE writer then also writes the PDB.
    pub pdb_path: Option<String>,
    /// The compiled resource files (`.res`) a PE image carries in `.rsrc`.
    pub resources: Vec<Vec<u8>>,
    /// A PE image's form, see [`PeImageOptions`].
    pub pe: PeImageOptions,
    /// A Mach-O image's form, see [`MachOImageOptions`].
    pub mach_o: MachOImageOptions,
    /// Byte offset within `Build::text` of each import's PLT
    /// trampoline. Indexed by `ResolvedImports::imports` slot --
    /// `plt_trampoline_offsets[i]` is the local code address the
    /// per-format writer should expose as `imports[i].local_name`
    /// in the static symbol table. `None` for an import with no
    /// trampoline (a data import bound through the GOT/IAT); the
    /// writers must not synthesize a text symbol for those.
    ///
    /// Each trampoline is a tiny GOT/IAT-load + tail-jump (3
    /// instructions on aarch64 / 1 instruction on x86_64) that
    /// the per-arch lowering emits at the tail of the user code.
    /// Every `Inst::CallExt` / `Terminator::TailExt` lowering
    /// branches here via `bl` / `call rel32` instead of inlining
    /// the GOT load -- so a debugger's `b malloc` resolves
    /// against this in-image local symbol rather than getting
    /// lost in the dynamic linker's macro-expansion sites.
    pub plt_trampoline_offsets: Vec<Option<usize>>,
    /// What a [`LowerMode::DataLivenessProbe`] lowering stops at; `None` once one completes.
    pub data_liveness: Option<super::codegen::ssa::shadow::DataLiveness>,
    /// Set when [`LowerMode::DataLivenessProbe`] stopped the lowering at
    /// the report above. Every field but `data_liveness` is then unset,
    /// and only the compaction retry's caller may read it.
    pub stopped_at_data_liveness: bool,
    /// `--dump-ssa` text for this lowering, buffered rather than written
    /// straight to stderr: a build discarded by the compaction retry
    /// must not leave its dump behind next to the final one.
    pub ssa_dump: alloc::string::String,
    /// Per line of `ssa_dump`, the source position of what it shows.
    pub ssa_dump_lines: alloc::vec::Vec<crate::c5::ir::InstSrc>,
    /// Each instruction's text, under [`NativeOptions::listing`].
    #[cfg(feature = "listing")]
    pub listing: Option<listing::Listing>,
    /// Post-prologue native byte offset of each function, keyed by
    /// `ent_pc`. The SSA emit records `code.len()` right after the
    /// prologue; the DWARF CFI pass turns the value into the FDE's
    /// `DW_CFA_advance_loc` so the post-prologue CFA / saved-reg
    /// rule installs at the right PC. Keyed by the function's own
    /// `ent_pc` (unique per function) rather than a derived PC slot
    /// in `pc_to_native`, which a neighboring function's PC can
    /// alias when both are small.
    pub func_prologue_native: alloc::collections::BTreeMap<usize, usize>,
    /// Frame slots mem2reg promoted to registers, keyed by the
    /// function's `ent_pc`. The debug-info emitter drops the frame
    /// location for a local on one of these slots, since the slot no
    /// longer holds the value (a stale `DW_OP_fbreg` would make the
    /// debugger read uninitialised frame memory).
    pub promoted_local_slots: alloc::collections::BTreeMap<usize, alloc::vec::Vec<i64>>,
    /// Named sections accumulated from inline-asm `.pushsection` data
    /// directives. The relocatable ELF writer appends one section per
    /// entry; the executable writers do not map them (TODO: alloc
    /// sections in direct executables).
    pub asm_sections: Vec<crate::c5::asm::AsmSection>,
    /// Bytes the frame reserves between the frame base and the locals, by
    /// `ent_pc`: the stack-protector region and the Win64 x86_64 save block.
    /// Every local slot sits that much lower, so the debug-info emitter
    /// subtracts it from the slot's frame offset. Absent where it is 0.
    pub local_shift_bytes: alloc::collections::BTreeMap<usize, u32>,
    /// Frame-base-relative byte offset of each parameter's memory home,
    /// by `ent_pc`, indexed by parameter number, `None` for one the frame
    /// keeps no home for; the debug-info emitter places
    /// `DW_TAG_formal_parameter` locations with it. Absent for a function
    /// with no parameters and on the multi-TU link path.
    pub param_frame_offsets: alloc::collections::BTreeMap<usize, alloc::vec::Vec<Option<i64>>>,
    /// Where each over-aligned region member's storage is, by `ent_pc` and
    /// member slot: its frame-base-relative byte offset in a static region,
    /// or `None` past a realignment, which leaves it no frame-base offset.
    pub region_frame_offsets:
        alloc::collections::BTreeMap<usize, alloc::collections::BTreeMap<i64, Option<i64>>>,
    /// Where slot coalescing moved each function's original frame slots,
    /// by `ent_pc`. The pass compacts the frame regardless of debug info;
    /// the debug-info emitter consults this so a surviving local's
    /// `DW_OP_fbreg` location uses its post-coalesce offset, and a local on
    /// shared storage takes an empty location.
    pub coalesced_slot_remap: ssa::slot_coalesce::CoalesceDwarf,
    /// Per-function x86_64 unwind descriptors, in emission order. The
    /// PE writer turns each into a `RUNTIME_FUNCTION` + `UNWIND_INFO`
    /// pair so `RtlVirtualUnwind` can recover the caller's RIP/RSP/RBP
    /// at any body fault, and the DWARF `.debug_frame` builder installs
    /// its CFA rules at the recorded boundaries. Populated by the x86_64
    /// lowering (from the prologue layout it just emitted) and by the
    /// multi-TU linker (from the merged prologue bytes). Empty for
    /// non-x86_64 builds and for hand-built test `Build`s; the PE writer
    /// then falls back to the coarse whole-`.text` entry and the DWARF
    /// builder to the post-prologue rule.
    pub fn_unwind: Vec<FnUnwind>,
    /// The arm64 functions whose frames the linker decoded.
    pub a64_unwind: Vec<A64Unwind>,
    /// Functions the inputs' own unwind tables describe.
    pub pe_unwind: Vec<PeUnwindRange>,
    /// What a `--guard-cf` link collected for the image's guard table.
    pub guard_cf: Option<GuardCfLink>,
    /// Inline-asm main-stream references to labels defined in the template's
    /// pushed sections. The relocatable ELF writer emits one PC-relative
    /// reloc per entry against the target section's symbol.
    pub asm_section_text_refs: Vec<AsmSectionTextRef>,
    /// Inline-asm instructions taking a template-local label's address as an
    /// absolute immediate (`pushq $1f`). The relocatable ELF writer emits one
    /// `R_X86_64_32S` per entry against the `.text` symbol.
    pub asm_text_abs_refs: Vec<AsmTextAbsRef>,
    /// Absolute address fields of the x86-64 code; see [`AbsAddrRef`].
    pub abs_addr_refs: Vec<AbsAddrRef>,
    /// Named labels an inline-asm template defines in the main code stream.
    /// Each is a definition the unit owns, so the writers emit a local
    /// `.text` symbol and bind a C reference to the same name against it.
    pub asm_text_labels: Vec<AsmTextLabel>,
    /// Function-body inline-asm symbol-operand sites (aarch64). The
    /// relocatable writer emits one `R_AARCH64_*` row per entry; the
    /// single-image and JIT paths patch each site in place.
    pub asm_sym_fixups: Vec<AsmSymFixup>,
    /// Symbol directives inline-asm templates carried outside any section
    /// (`.globl` / `.local` / `.weak` / `.type` / `.size`). They scope to
    /// the unit; the writers apply each to the definition the unit
    /// holds, or emit an undefined symbol when it holds none.
    pub asm_sym_decls: Vec<crate::c5::asm::AsmSymDecl>,
    /// `(offset, len)` of every run of data placed in `text`, ascending: an
    /// aarch64 jump table, a function-body inline-asm data directive. The
    /// rest of the stream is instructions, so the AArch64 mapping symbols
    /// follow from this.
    pub text_data_ranges: Vec<(usize, usize)>,
    /// Lookups of [`Self::fn_unwind`], [`Self::a64_unwind`] and
    /// [`Self::early_returns`] by function.
    pub(crate) lookups: Lookups,
}

/// `list` by the text offset each record's function begins at. The first
/// record of an offset stands, as a search in list order finds it.
pub(crate) fn by_begin<T>(list: &[T], begin: impl Fn(&T) -> u32) -> crate::hash::HashMap<u32, &T> {
    let mut index = crate::hash::HashMap::with_capacity_and_hasher(list.len(), Default::default());
    for record in list {
        index.entry(begin(record)).or_insert(record);
    }
    index
}

/// A [`by_begin`] index of one of a [`Build`]'s lists, as positions, built
/// by the first lookup: the list is complete by then.
#[derive(Debug, Default)]
pub(crate) struct ByBegin(core::cell::OnceCell<(usize, crate::hash::HashMap<u32, u32>)>);

impl ByBegin {
    fn find<'a, T>(&self, list: &'a [T], at: usize, begin: impl Fn(&T) -> u32) -> Option<&'a T> {
        let (len, index) = self.0.get_or_init(|| {
            let mut index =
                crate::hash::HashMap::with_capacity_and_hasher(list.len(), Default::default());
            for (i, record) in list.iter().enumerate() {
                index.entry(begin(record)).or_insert(i as u32);
            }
            (list.len(), index)
        });
        assert_eq!(
            *len,
            list.len(),
            "a record list changed after its first lookup"
        );
        let at = u32::try_from(at).ok()?;
        index.get(&at).map(|&i| &list[i as usize])
    }
}

#[derive(Debug, Default)]
pub(crate) struct Lookups {
    fn_unwind: ByBegin,
    a64_unwind: ByBegin,
    early_returns: ByBegin,
}

impl Build {
    /// The x86-64 unwind record of the function that begins at text offset
    /// `at`.
    pub(crate) fn fn_unwind_at(&self, at: usize) -> Option<&FnUnwind> {
        (self.lookups.fn_unwind).find(&self.fn_unwind, at, |u| u.begin)
    }

    /// The arm64 unwind record of the function that begins at `at`.
    pub(crate) fn a64_unwind_at(&self, at: usize) -> Option<&A64Unwind> {
        (self.lookups.a64_unwind).find(&self.a64_unwind, at, |u| u.begin)
    }

    /// The early return of the function that begins at `at`.
    pub(crate) fn early_return_at(&self, at: usize) -> Option<&EarlyReturn> {
        (self.lookups.early_returns).find(&self.early_returns, at, |e| e.begin)
    }

    /// The size of the thread-local block: the template and the
    /// zero-filled storage past it.
    pub fn tls_len(&self) -> usize {
        self.tls_data.len() + self.tls_zero_fill_len
    }

    /// Byte offset just past function `i`'s last instruction. Read from
    /// [`Self::func_ends`] when the producer recorded one; otherwise the
    /// next function's entry offset stands in, which is the same number
    /// when nothing pads between them.
    pub(crate) fn func_code_end(&self, i: usize) -> usize {
        if let Some(&end) = self.func_ends.get(i) {
            return end;
        }
        self.func_ent_pcs
            .get(i + 1)
            .and_then(|&next| self.pc_to_native.get(next).copied())
            .unwrap_or(self.text.len())
    }

    /// The `text` offset of the code at `ent_pc`; `None` where none starts,
    /// including the final entry, which is the code length.
    pub(crate) fn native_entry(&self, ent_pc: usize) -> Option<usize> {
        let last = self.pc_to_native.len().checked_sub(1)?;
        (ent_pc < last)
            .then(|| self.pc_to_native[ent_pc])
            .filter(|&o| o != usize::MAX)
    }
}

/// A named label an inline-asm template defines in the emitted code stream
/// (`asm volatile ("some_label:\n\t...")`). Such a label is a
/// definition of the unit, so a reference from C binds to it instead of
/// leaving an undefined symbol.
#[derive(Debug, Clone)]
pub(crate) struct AsmTextLabel {
    pub name: alloc::string::String,
    /// Byte offset of the definition within `Build::text`.
    pub text_offset: usize,
}

/// x86_64 prologue unwind descriptor for one function.
///
/// `begin` / `end` are absolute byte offsets in [`Build::text`];
/// every `*_end` prologue boundary is relative to `begin` (the
/// `CodeOffset` domain a Win64 `UNWIND_CODE` uses). The PE writer
/// adds the entry-stub prologue length to `begin` / `end` to derive
/// RVAs and synthesizes the `UNWIND_CODE` array (Win64 ABI, x64
/// exception handling) from the recorded boundaries; the DWARF
/// `.debug_frame` builder installs its CFA rules at the same
/// boundaries.
///
/// The prologue's steps run in order; the return address is at `[rsp]`
/// on entry and at `[rbp + 8]` once rbp is set. Each step's offset is the
/// byte just past its instruction, which the unwind codes use as their
/// `CodeOffset` (the offset of the next instruction).
#[derive(Debug, Clone, Default)]
pub(crate) struct FnUnwind {
    /// Byte offset of the function's first instruction in `text`.
    pub begin: u32,
    /// Byte offset one past the function's last instruction in
    /// `text` (its `[begin, end)` extent).
    pub end: u32,
    /// `true` for a leaf-elided function with no standard frame
    /// (no `push rbp` / `mov rbp,rsp`): the `UNWIND_INFO` carries
    /// no codes and no frame register, and the unwinder treats it
    /// as a frameless body returning off the top-of-stack RA.
    pub leaf: bool,
    /// The described steps, each with its offset from `begin`.
    pub steps: alloc::vec::Vec<(u32, PrologueStep)>,
    /// The System V callee saves past the steps.
    pub saves: alloc::vec::Vec<X64Save>,
    /// The epilogues, which the DWARF frame tables describe.
    pub exits: alloc::vec::Vec<X64Exit>,
}

impl FnUnwind {
    /// For a frame with no pointer, rsp's distance below where `push rbp`
    /// would have put rbp once the prologue is done: what the steps move
    /// rsp, less those 8 bytes. `None` for a frame that sets rbp.
    pub(crate) fn sp_frame_base(&self) -> Option<i64> {
        let mut moved = 0i64;
        for &(_, step) in &self.steps {
            match step {
                PrologueStep::Push(_) => moved += 8,
                PrologueStep::Alloc(n) => moved += i64::from(n),
                PrologueStep::SaveXmm { .. } => {}
                PrologueStep::SetFrame(_) => return None,
            }
        }
        Some(moved - 8)
    }
}

/// A callee save after rbp is set: machine register `reg`, an xmm register
/// when `xmm`, `below_fp` bytes below rbp, stored by the instruction ending
/// at `at` bytes from [`FnUnwind::begin`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct X64Save {
    pub at: u32,
    pub reg: u8,
    pub xmm: bool,
    pub below_fp: u32,
}

/// An x86_64 epilogue: each instruction that reloads a saved register or
/// drops the frame, at the offset past it from [`FnUnwind::begin`], and the
/// offset past its `ret` or jump.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct X64Exit {
    pub steps: Vec<(u32, X64ExitStep)>,
    pub end: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum X64ExitStep {
    /// `pop r`; `pop rbp` drops the frame as `leave` does.
    Pop(u8),
    /// `leave`.
    Leave,
    /// `add rsp, n`, dropping a frame with no pointer.
    Dealloc(u32),
    /// `movups xmm, [...]`, the reload of a saved non-volatile xmm register.
    LoadXmm(u8),
}

/// One x86_64 prologue instruction an unwinder replays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PrologueStep {
    /// `push r`, r a register number.
    Push(u8),
    /// A single `sub rsp, n`.
    Alloc(u32),
    /// `movups [rsp + off], xmm`.
    SaveXmm { xmm: u8, off: u32 },
    /// `lea rbp, [rsp + off]`, or `mov rbp, rsp` for 0.
    SetFrame(u32),
}

/// An arm64 function's `[begin, end)` in `Build::text`, its prologue's
/// steps as the emitter recorded them, one per instruction from `begin`,
/// or from the frame path's start where an [`EarlyReturn`] precedes it,
/// its exits, and the callee saves past the steps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct A64Unwind {
    pub begin: u32,
    pub end: u32,
    pub steps: Vec<A64Step>,
    /// Empty for a frameless function, which states no prologue.
    pub exits: Vec<A64Exit>,
    pub saves: Vec<A64Save>,
}

impl A64Unwind {
    /// SP-relative byte offset of the virtual frame base in a pointerless
    /// AArch64 frame (`sp + moved`); `None` when the prologue sets `x29`.
    pub(crate) fn sp_frame_base(&self) -> Option<i64> {
        let mut moved = 0i64;
        for &step in &self.steps {
            match step {
                A64Step::Alloc(n) => moved += i64::from(n),
                A64Step::SaveReg {
                    pre: true, bytes, ..
                } => moved += i64::from(bytes),
                A64Step::SetFp | A64Step::AddFp(_) | A64Step::SaveFpLrX(_) => return None,
                A64Step::Nop
                | A64Step::PacSignLr
                | A64Step::SaveReg { pre: false, .. }
                | A64Step::SaveFpLr(_) => {}
            }
        }
        Some(moved)
    }
}

/// A callee save the prologue makes at the frame bottom, after the steps
/// end: `reg`, and `reg2` in the slot above it, x or (`fp`) d registers,
/// `below_fp` bytes below x29, stored by the instruction ending at `at`
/// bytes from [`A64Unwind::begin`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct A64Save {
    pub at: u32,
    pub fp: bool,
    pub reg: u8,
    pub reg2: Option<u8>,
    pub below_fp: u32,
}

/// An arm64 epilogue: the offset of its first instruction from
/// [`A64Unwind::begin`] and one step per instruction before its `ret`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct A64Exit {
    pub at: u32,
    pub steps: Vec<A64Step>,
}

/// One arm64 prologue instruction, or the epilogue instruction that
/// reverses it, as an unwinder replays it (Microsoft, "ARM64 exception
/// handling"): each takes one unwind code. The epilogue's forms follow the
/// prologue's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum A64Step {
    /// `bti c`, `nop`, an argument register's store into its home, or an
    /// epilogue instruction leaving sp, x29 and the saved registers alone.
    Nop,
    /// `paciasp`; `autiasp`.
    PacSignLr,
    /// `sub sp, sp, #n`; `add sp, sp, #n`.
    Alloc(u32),
    /// `stp x29, x30, [sp, #-n]!`; `ldp x29, x30, [sp], #n`.
    SaveFpLrX(u32),
    /// `mov x29, sp`; an epilogue's write of x29 to sp.
    SetFp,
    /// A store of `reg`, and of `reg2` for a pair, x or (`fp`) d registers,
    /// at `[sp, #bytes]` or (`pre`) pre-indexing `bytes`; the load, or
    /// post-indexing load, of the same.
    SaveReg {
        fp: bool,
        reg: u8,
        reg2: Option<u8>,
        pre: bool,
        bytes: u32,
    },
    /// `stp x29, x30, [sp, #off]`; `ldp x29, x30, [sp, #off]`.
    SaveFpLr(u32),
    /// `add x29, sp, #off`; an epilogue's write of `x29 - off` to sp.
    AddFp(u32),
}

/// A function's recorded unwind steps as an object's `.note.badc` carries
/// them to the link, keyed by its entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum UnwindSteps {
    /// [`FnUnwind::leaf`], [`FnUnwind::steps`], [`FnUnwind::saves`] and
    /// [`FnUnwind::exits`].
    X64 {
        leaf: bool,
        steps: Vec<(u32, PrologueStep)>,
        saves: Vec<X64Save>,
        exits: Vec<X64Exit>,
    },
    /// [`A64Unwind::steps`], [`A64Unwind::exits`] and [`A64Unwind::saves`];
    /// none for a frameless function.
    A64 {
        steps: Vec<A64Step>,
        exits: Vec<A64Exit>,
        saves: Vec<A64Save>,
    },
}

impl UnwindSteps {
    /// Append the record, 12-byte fields `[offset u32, tag u8, a u8, b u8,
    /// flags u8, value u32]`: its kind and counts, its steps, then an arm64
    /// record's exits (each a header and its steps) and saves, an x86_64
    /// record's saves and exits.
    pub(crate) fn encode(&self, out: &mut Vec<u8>) {
        let mut step = |offset: u32, tag: u8, a: u8, b: u8, flags: u8, value: u32| {
            out.extend(offset.to_le_bytes());
            out.extend([tag, a, b, flags]);
            out.extend(value.to_le_bytes());
        };
        match self {
            UnwindSteps::X64 {
                leaf,
                steps,
                saves,
                exits,
            } => {
                let (n_exits, n_saves) = (exits.len() as u32, saves.len() as u8);
                step(n_exits, u8::from(*leaf), n_saves, 0, 0, steps.len() as u32);
                for &(at, s) in steps {
                    match s {
                        PrologueStep::Push(r) => step(at, 0, r, 0, 0, 0),
                        PrologueStep::Alloc(n) => step(at, 1, 0, 0, 0, n),
                        PrologueStep::SaveXmm { xmm, off } => step(at, 2, xmm, 0, 0, off),
                        PrologueStep::SetFrame(off) => step(at, 3, 0, 0, 0, off),
                    }
                }
                for s in saves {
                    step(s.at, 11, s.reg, u8::from(s.xmm), 0, s.below_fp);
                }
                for e in exits {
                    step(e.end, 10, 0, 0, 0, e.steps.len() as u32);
                    for &(at, s) in &e.steps {
                        match s {
                            X64ExitStep::Pop(r) => step(at, 0, r, 0, 0, 0),
                            X64ExitStep::Leave => step(at, 1, 0, 0, 0, 0),
                            X64ExitStep::Dealloc(n) => step(at, 2, 0, 0, 0, n),
                            X64ExitStep::LoadXmm(x) => step(at, 3, x, 0, 0, 0),
                        }
                    }
                }
            }
            UnwindSteps::A64 {
                steps,
                exits,
                saves,
            } => {
                step(
                    exits.len() as u32,
                    2,
                    saves.len() as u8,
                    0,
                    0,
                    steps.len() as u32,
                );
                let exits = exits.iter().map(|e| (Some(e), &e.steps[..]));
                for (exit, steps) in core::iter::once((None, &steps[..])).chain(exits) {
                    if let Some(e) = exit {
                        step(e.at, 8, 0, 0, 0, e.steps.len() as u32);
                    }
                    for &s in steps {
                        let (tag, reg, reg2, flags, value) = match s {
                            A64Step::Nop => (0, 0, 0, 0, 0),
                            A64Step::PacSignLr => (1, 0, 0, 0, 0),
                            A64Step::Alloc(n) => (2, 0, 0, 0, n),
                            A64Step::SaveFpLrX(n) => (3, 0, 0, 0, n),
                            A64Step::SetFp => (4, 0, 0, 0, 0),
                            A64Step::SaveReg {
                                fp,
                                reg,
                                reg2,
                                pre,
                                bytes,
                            } => {
                                let pair = reg2.is_some();
                                let flags = u8::from(fp) | u8::from(pair) << 1 | u8::from(pre) << 2;
                                (5, reg, reg2.unwrap_or(0), flags, bytes)
                            }
                            A64Step::SaveFpLr(off) => (6, 0, 0, 0, off),
                            A64Step::AddFp(off) => (7, 0, 0, 0, off),
                        };
                        step(0, tag, reg, reg2, flags, value);
                    }
                }
                for s in saves {
                    let flags = u8::from(s.fp) | u8::from(s.reg2.is_some()) << 1;
                    step(s.at, 9, s.reg, s.reg2.unwrap_or(0), flags, s.below_fp);
                }
            }
        }
    }

    /// The record at the start of `bytes` and its length; `None` for a
    /// truncated or unknown one.
    pub(crate) fn decode(bytes: &[u8]) -> Option<(Self, usize)> {
        let field = |at: usize| -> Option<(u32, [u8; 4], u32)> {
            let b = bytes.get(at..at + 12)?;
            let word = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
            Some((word(0), [b[4], b[5], b[6], b[7]], word(8)))
        };
        let (exit_count, [kind, save_count, ..], count) = field(0)?;
        let records = (1..=count as usize).map(|i| field(12 * i));
        let mut len = 12 * (count as usize + 1);
        // `count` arm64 steps from record `first`.
        let a64 = |first: usize, count: u32| -> Option<Vec<A64Step>> {
            (first..first + count as usize)
                .map(|i| {
                    let (_, [tag, reg, reg2, flags], value) = field(12 * i)?;
                    Some(match tag {
                        0 => A64Step::Nop,
                        1 => A64Step::PacSignLr,
                        2 => A64Step::Alloc(value),
                        3 => A64Step::SaveFpLrX(value),
                        4 => A64Step::SetFp,
                        5 => A64Step::SaveReg {
                            fp: flags & 1 != 0,
                            reg,
                            reg2: (flags & 2 != 0).then_some(reg2),
                            pre: flags & 4 != 0,
                            bytes: value,
                        },
                        6 => A64Step::SaveFpLr(value),
                        7 => A64Step::AddFp(value),
                        _ => return None,
                    })
                })
                .collect()
        };
        let steps = match kind {
            0 | 1 => {
                let steps = records
                    .map(|r| {
                        let (at, [tag, a, ..], value) = r?;
                        Some((
                            at,
                            match tag {
                                0 => PrologueStep::Push(a),
                                1 => PrologueStep::Alloc(value),
                                2 => PrologueStep::SaveXmm { xmm: a, off: value },
                                3 => PrologueStep::SetFrame(value),
                                _ => return None,
                            },
                        ))
                    })
                    .collect::<Option<_>>()?;
                let mut saves = Vec::with_capacity(save_count.into());
                for _ in 0..save_count {
                    let (at, [tag, reg, xmm, _], below_fp) = field(len)?;
                    if tag != 11 {
                        return None;
                    }
                    saves.push(X64Save {
                        at,
                        reg,
                        xmm: xmm != 0,
                        below_fp,
                    });
                    len += 12;
                }
                let mut exits = Vec::new();
                for _ in 0..exit_count {
                    let (end, [tag, ..], n) = field(len)?;
                    if tag != 10 {
                        return None;
                    }
                    let steps = (1..=n as usize)
                        .map(|i| {
                            let (at, [tag, reg, ..], value) = field(len + 12 * i)?;
                            match tag {
                                0 => Some((at, X64ExitStep::Pop(reg))),
                                1 => Some((at, X64ExitStep::Leave)),
                                2 => Some((at, X64ExitStep::Dealloc(value))),
                                3 => Some((at, X64ExitStep::LoadXmm(reg))),
                                _ => None,
                            }
                        })
                        .collect::<Option<_>>()?;
                    exits.push(X64Exit { steps, end });
                    len += 12 * (n as usize + 1);
                }
                UnwindSteps::X64 {
                    leaf: kind == 1,
                    steps,
                    saves,
                    exits,
                }
            }
            2 => {
                let steps = a64(1, count)?;
                let mut exits = Vec::new();
                for _ in 0..exit_count {
                    let (at, [tag, ..], n) = field(len)?;
                    if tag != 8 {
                        return None;
                    }
                    exits.push(A64Exit {
                        at,
                        steps: a64(len / 12 + 1, n)?,
                    });
                    len += 12 * (n as usize + 1);
                }
                let mut saves = Vec::with_capacity(save_count.into());
                for _ in 0..save_count {
                    let (at, [tag, reg, reg2, flags], below_fp) = field(len)?;
                    if tag != 9 {
                        return None;
                    }
                    saves.push(A64Save {
                        at,
                        fp: flags & 1 != 0,
                        reg,
                        reg2: (flags & 2 != 0).then_some(reg2),
                        below_fp,
                    });
                    len += 12;
                }
                UnwindSteps::A64 {
                    steps,
                    exits,
                    saves,
                }
            }
            _ => return None,
        };
        Some((steps, len))
    }
}

/// An input's `RUNTIME_FUNCTION`: `[begin, end)` in `Build::text`, and its unwind data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PeUnwindRange {
    pub begin: u64,
    pub end: u64,
    pub data: PeUnwindRef,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PeUnwindRef {
    /// The `UNWIND_INFO` record at this data-byte offset.
    Info(u64),
    /// An arm64 packed unwind word.
    Packed(u32),
}

/// A function whose entry test branches to a return placed after the body,
/// ahead of the frame (`ssa::early_exit`). Offsets are from `begin`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct EarlyReturn {
    /// Byte offset of the function's first instruction in `text`.
    pub begin: u32,
    /// Where the frame path starts.
    pub frame: u32,
    /// Where the early return starts; it runs to the function's end.
    pub exit: u32,
}

/// A row of a function's `__try` scope table, for `__C_specific_handler`:
/// an exception raised in `[begin, end)` that the filter accepts enters
/// `target`, and one that unwinds a `__finally` region, which has no
/// target, runs its funclet. Byte offsets in `text`; a function's rows are
/// adjacent, innermost region first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct SehRow {
    /// The function's first instruction.
    pub func: u32,
    pub begin: u32,
    pub end: u32,
    pub target: Option<u32>,
    /// The filter or `__finally` funclet, `None` for the constant filter
    /// `EXCEPTION_EXECUTE_HANDLER`. Its `ent_pc` until the unit's lowering
    /// places it.
    pub handler: Option<u32>,
}

/// One macOS arm64 Thread-Local Variable. A 24-byte `__thread_vars`
/// descriptor is emitted per entry; the codegen's
/// [`MachoTlvFixup`]s reference these by index.
#[derive(Debug, Clone)]
pub(crate) struct MachoTlvDescriptor {
    /// Byte offset within this unit's TLS block where the variable
    /// starts. Mirrors `Inst::TlsAddr`'s operand. The linker rebases
    /// it by the unit's base in the merged TLS block; for a `symbol`
    /// descriptor it is overwritten with the resolved offset.
    pub offset_in_block: u64,
    /// Set for a cross-unit `extern _Thread_local` access: the
    /// referenced variable's name. The linker resolves it to the
    /// variable's offset in the merged TLS block. `None` for a
    /// unit-local definition (the `offset_in_block` path).
    pub symbol: Option<alloc::string::String>,
}

/// Refer-by-index relocation between a code site and a `__got` slot.
/// The codegen emits zero bytes where the adrp + ldr would go, then
/// records this so the Mach-O writer can fill them in once it knows
/// the data segment's final vmaddr.
/// Per-call-site placeholder the trampoline post-pass patches once the import
/// trampolines are laid out at the tail of `code`: a `CALL`/`JMP rel32`
/// (x86_64) or `BL`/`B` / `adrp+add` (aarch64) whose displacement resolves to
/// the import's shared stub. Shared by both backends.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PltCallFixup {
    /// Byte offset within `code` of the patched instruction.
    pub(crate) instr_offset: usize,
    /// Import slot the call reaches via its trampoline.
    pub(crate) import_index: usize,
    /// Tail jump (`JMP`/`B`) when true, else a call (`CALL`/`BL`).
    pub(crate) is_tail: bool,
    /// Address-materialization site (`LEA rip` / `adrp+add`) taking the
    /// import's address rather than transferring control; `is_tail` unused.
    pub(crate) is_addr: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct GotFixup {
    /// Byte offset within `Build::text` of the relocated instruction.
    pub instr_offset: usize,
    /// Fields of the reference this record covers.
    pub part: AddrPart,
    /// The import whose __got slot the reference loads.
    pub import_index: usize,
    /// True when the site is a data-import reference that must read
    /// the IAT slot's value rather than branch to a call thunk. On
    /// x86_64 the reference is a `lea reg, [rip+disp32]` the writer
    /// rewrites to `mov reg, [rip+disp32]` against the slot RVA; a
    /// data import emits no `jmp [IAT]` trampoline. On aarch64 the
    /// adrp + ldr form already loads the slot, so the flag is unused.
    pub is_data_load: bool,
}

/// A shared library's thread-local GOT entry: the dynamic TLS model it
/// serves (psABI TLS supplement, AAELF64) and the variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct TlsGotEntry {
    pub kind: TlsGotKind,
    pub target: TlsGotTarget,
}

/// A descriptor pair, a general-dynamic module index and offset, a
/// local-dynamic module index, or an initial-exec offset from the thread
/// pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum TlsGotKind {
    Descriptor,
    ModuleOffset,
    Module,
    TpOffset,
}

impl TlsGotKind {
    pub(crate) fn words(self) -> usize {
        match self {
            TlsGotKind::TpOffset => 1,
            _ => 2,
        }
    }
}

/// An offset into this module's block, or a thread-local import by index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum TlsGotTarget {
    Local(u64),
    Import(usize),
}

/// A text field addressing a TLS GOT entry: the x86-64 field or the
/// AArch64 instruction at `site_text_offset`, `addend` an x86-64 RIP bias.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TlsGotField {
    pub site_text_offset: u64,
    pub entry: usize,
    pub form: TlsGotForm,
    pub addend: i64,
}

/// A RIP-relative disp32 (`entry + addend - field`), an `adrp` to the
/// entry's page, or the `ldr` / `add` taking its offset in the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TlsGotForm {
    Pc32,
    A64Page,
    A64Lo12,
}

/// A site holding a link-defined base plus `offset`: the GOT base
/// `_GLOBAL_OFFSET_TABLE_` names, PE's `__ImageBase`, or an import's slot.
/// Same encoding shapes as [`DataFixup`]; the writer supplies the base's
/// address.
#[derive(Debug, Clone, Copy)]
pub(crate) struct BaseFixup {
    /// Byte offset within `Build::text` of the relocated instruction.
    pub instr_offset: usize,
    /// [`ImageAddr::GotBase`], [`ImageAddr::ImageBase`] or [`ImageAddr::ImportSlot`].
    pub base: ImageAddr,
    pub offset: i64,
    /// Fields of the reference this record covers.
    pub part: AddrPart,
}

/// A pointer-sized data slot holding PE's `__ImageBase` plus `addend`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ImageBaseSlot {
    pub data_offset: u64,
    pub addend: i64,
}

/// A 32-bit PC-relative field of an object-linked x86-64 instruction
/// that reads an import's slot (a GOTPCREL-family relocation): the field
/// takes `slot + addend - field`, whatever the instruction.
#[derive(Debug, Clone, Copy)]
pub(crate) struct GotPcRelFixup {
    /// Byte offset of the field within `Build::text`.
    pub site_text_offset: u64,
    /// Index into the image's imports.
    pub import_index: usize,
    pub addend: i64,
}

/// A field of an object-linked instruction holding `to + addend - from`: the
/// x86-64 medium and large PIC forms relative to `_GLOBAL_OFFSET_TABLE_`
/// (psABI 4.4.1), and PE's image-relative ones, from `__ImageBase`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ImageRelField {
    /// Byte offset of the field within `Build::text`.
    pub site_text_offset: u64,
    pub to: ImageAddr,
    pub from: ImageAddr,
    pub addend: i64,
    /// Field width in bytes: 4 or 8.
    pub width: u8,
}

/// An address the image writer places, named by what it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImageAddr {
    /// The relocated field itself.
    Site,
    /// The GOT base `_GLOBAL_OFFSET_TABLE_` names.
    GotBase,
    /// The image's base address, PE `__ImageBase`.
    ImageBase,
    /// A `Build::text` byte offset.
    Text(u64),
    /// A byte offset in the data-byte space, zero-fill tail included.
    Data(u64),
    /// The GOT slot of an import, by index into the image's imports.
    ImportSlot(usize),
    /// A link-time constant address: `S + A` of an unresolved weak
    /// reference, whose `S` is 0.
    Absolute(u64),
}

/// Relocation for `Inst::ImmData`: the codegen emits an
/// `adrp + add` placeholder pair to materialize the address into
/// the VM accumulator, and the writer patches it once it knows where
/// `__data` lands in vmaddr space.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DataFixup {
    /// Byte offset within `Build::text` of the relocated instruction.
    pub instr_offset: usize,
    /// Offset into `Build::data`.
    pub data_offset: u64,
    /// Displacement from the object's address: `S + A`.
    pub addend: i64,
    /// Fields of the reference this record covers.
    pub part: AddrPart,
}

/// Relocation for an inline-asm main-stream instruction that references a
/// label defined in one of the template's pushed sections (`jmp 6f` where
/// `6:` sits in a `.pushsection` block). The two land in different object
/// sections, so the reference is a relocation against the target section's
/// symbol, not an in-stream displacement. The writer resolves `section_index`
/// to that section's placement and emits one PC-relative reloc.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AsmSectionTextRef {
    /// Byte offset within `Build::text` of the relocated field (the branch
    /// displacement); the reloc's `r_offset`.
    pub instr_offset: usize,
    /// Index into `Build::asm_sections` of the section holding the label.
    pub section_index: usize,
    /// Byte offset of the label within that section's own bytes.
    pub section_offset: u32,
    /// Addend applied on top of the label's placed offset; -4 for a 4-byte
    /// PC-relative field, whose displacement is measured from its own end.
    pub addend: i64,
    /// The field holds the label's absolute address (a `$LABEL` immediate)
    /// rather than a PC-relative displacement. x86_64 only.
    pub absolute: bool,
    /// Field flavor: `Data` is the x86_64 rel32 / abs32 field; an aarch64
    /// branch or `adr` carries the instruction-field kind, which selects
    /// the `R_AARCH64_*` type and the in-place patch.
    pub kind: crate::c5::asm::AsmRelocKind,
}

/// Relocation for a function-body inline-asm instruction whose operand
/// names a symbol (`adrp x0, sym`, `ldr w0, [x0, :lo12:sym]`). One record
/// covers one instruction word in `Build::text`; `kind` is the section
/// encoder's field flavor, so the relocatable writer emits the same
/// `R_AARCH64_*` row for either path. The emitter resolves an
/// internal-linkage data name to its offset (`AsmSectionTarget::Data`) and
/// leaves every other name symbolic. aarch64-only; the x86_64 function-body
/// path records its RIP-relative symbol operands as [`UserExternDataRef`] /
/// [`DataFixup`].
#[derive(Debug, Clone)]
pub(crate) struct AsmSymFixup {
    /// Byte offset within `Build::text` of the instruction word.
    pub instr_offset: usize,
    pub kind: crate::c5::asm::AsmRelocKind,
    /// Only the `Data` and `Symbol` arms are produced.
    pub target: crate::c5::asm::AsmSectionTarget,
    pub addend: i64,
}

/// Relocation for an inline-asm instruction taking a template-local label's
/// address as an absolute immediate (`pushq $1f`). The label and the
/// referencing instruction share `.text`, but the address is a link-time
/// value, so the 32-bit immediate carries an `R_X86_64_32S` reloc against the
/// `.text` symbol with the label's text offset as addend.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AsmTextAbsRef {
    /// Byte offset within `Build::text` of the relocated 4-byte immediate.
    pub field_offset: usize,
    /// Byte offset within `Build::text` of the referenced label.
    pub target_offset: usize,
}

/// An x86-64 instruction field holding a link-time address as a
/// sign-extended 32-bit displacement: the table of a switch dispatch or the
/// base of an indexed access, `sym(,%index,scale)`. Only a relocatable
/// object for a static link carries one ([`NativeOptions::abs32_addrs`]);
/// the ELF writer emits an `R_X86_64_32S` per field.
#[derive(Debug, Clone)]
pub(crate) struct AbsAddrRef {
    /// Byte offset within `Build::text` of the 4-byte field.
    pub field_offset: usize,
    pub target: AbsAddrTarget,
    /// Signed addend applied to the resolved target (for `pc_rel`, includes
    /// `disp - 4 - trailing`).
    pub addend: i64,
    /// Emit `R_X86_64_PC32` when true, `R_X86_64_32S` when false.
    pub pc_rel: bool,
}

/// What an [`AbsAddrRef`] addresses.
#[derive(Debug, Clone)]
pub(crate) enum AbsAddrTarget {
    /// Offset into `Build::data`.
    Data(u64),
    /// A data symbol another unit defines.
    Extern(alloc::string::String),
    /// Offset into `RodataBuild::bytes`, a switch table.
    Rodata(u64),
}

/// Address-materialization site in `Build::text` reaching a byte of
/// `RodataBuild::bytes`: `lea reg, [rip+disp32]` on x86_64 (disp32 at
/// `code_offset + 3`) or any rip-relative operand's displacement
/// ([`AddrPart::Disp32`]), `adrp + add` on aarch64. Same patch shape as
/// [`DataFixup`], resolved against the read-only blob's base instead.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RodataAddrFixup {
    /// Byte offset within `Build::text` of the instruction (pair), or of
    /// the displacement for `Disp32`.
    pub code_offset: usize,
    /// Offset into `RodataBuild::bytes`.
    pub rodata_offset: u64,
    pub part: AddrPart,
}

/// 4-byte slot inside `RodataBuild::bytes` holding a text-relative
/// displacement: once layout is final the slot receives
/// `(text_base + text_offset) - (rodata_base + base_offset)` as a
/// little-endian i32. Switch dispatch reads the slot and adds the
/// table base back, so the stored difference keeps the image free of
/// absolute-address relocations. The relocatable writer emits each
/// slot as an `R_*_PC32`-class reloc against the `.text` section
/// symbol with `addend = text_offset + (slot_offset - base_offset)`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RodataRel32 {
    /// Slot position within `RodataBuild::bytes`.
    pub slot_offset: u64,
    /// Base the difference is taken against (the table start).
    pub base_offset: u64,
    /// Target byte offset within `Build::text`.
    pub text_offset: u64,
}

/// 8-byte slot inside `RodataBuild::bytes` holding the absolute
/// address of a `Build::text` byte. Only relocatable output uses this
/// form: the ET_REL writer emits one `R_*_64` against the `.text`
/// section symbol with `addend = text_offset`, the addend-names-the-
/// target shape jump-table discovery in unwind tooling requires. A
/// final image never carries these (its tables use [`RodataRel32`]
/// differences, keeping the image free of load-time relocations).
#[derive(Debug, Clone, Copy)]
pub(crate) struct RodataAbs64 {
    /// Slot position within `RodataBuild::bytes`.
    pub slot_offset: u64,
    /// Target byte offset within `Build::text`.
    pub text_offset: u64,
}

/// A data-image slot holding the address of a labeled code location
/// (GNU C `&&label` in a static initializer), resolved once the owning
/// function's block layout is final. The relocatable writers emit one
/// `R_*_64` against the `.text` section symbol with `addend =
/// text_offset`, the same shape a function-pointer initializer takes;
/// the final-image writers bake the address in and add a load-time
/// rebase entry where the format needs one.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LabelReloc {
    /// Byte offset in `Program::data` of the 8-byte slot.
    pub data_offset: u64,
    /// Target byte offset within `Build::text`.
    pub text_offset: u64,
}

/// Read-only data materialized during native emit: switch dispatch
/// tables and floating-point literals. Kept out of `Build::text` so the
/// code section holds only instructions, and out of `Build::data`
/// because data/bss offsets are fixed before lowering runs. Writers
/// place `bytes` in a read-only region at an 8-aligned address, resolve
/// `addr_fixups` sites, and fill each `rel32` slot; `abs64` slots
/// surface as relocations of the relocatable object.
#[derive(Debug, Default)]
pub(crate) struct RodataBuild {
    pub bytes: Vec<u8>,
    pub addr_fixups: Vec<RodataAddrFixup>,
    pub rel32: Vec<RodataRel32>,
    pub abs64: Vec<RodataAbs64>,
    /// Floating literals, placed after the tables by [`Self::place_literals`].
    pub literals: LiteralPool,
}

/// One slot per pattern and width, in a run of 8-byte and one of 4-byte slots.
#[derive(Debug, Default)]
pub(crate) struct LiteralPool {
    slots: alloc::collections::BTreeMap<(u64, u8), u64>,
    runs: [Vec<u8>; 3],
    /// `(code_offset, width, offset in run, part)` per load.
    loads: Vec<(usize, u8, u64, AddrPart)>,
    /// `(offset, len)` of each run in `RodataBuild::bytes` once placed.
    pub spans: [(u64, u64); 3],
}

impl LiteralPool {
    /// The widths of the runs, in placement order.
    pub(crate) const WIDTHS: [u8; 3] = [8, 4, 16];

    fn run(width: u8) -> usize {
        match width {
            4 => 1,
            16 => 2,
            _ => 0,
        }
    }

    /// The `adrp` + `ldr` pair at `code_offset` loads `width` bytes of `bits`.
    pub(crate) fn load(&mut self, code_offset: usize, bits: u64, width: u8) {
        self.load_part(code_offset, bits, width, AddrPart::Whole);
    }

    /// The rip-relative operand whose displacement is at `field` reads
    /// `width` bytes of `bits`; a 16-byte literal's upper half is zero.
    pub(crate) fn load_disp32(&mut self, field: usize, bits: u64, width: u8) {
        self.load_part(field, bits, width, AddrPart::Disp32);
    }

    fn load_part(&mut self, code_offset: usize, bits: u64, width: u8, part: AddrPart) {
        let run = &mut self.runs[Self::run(width)];
        let at = *self.slots.entry((bits, width)).or_insert_with(|| {
            let at = run.len() as u64;
            let mut bytes = [0u8; 16];
            bytes[..8].copy_from_slice(&bits.to_le_bytes());
            run.extend_from_slice(&bytes[..width.into()]);
            at
        });
        self.loads.push((code_offset, width, at, part));
    }
}

impl RodataBuild {
    /// Append the literal runs to `bytes` and their loads to `addr_fixups`;
    /// once, after the last function.
    pub(crate) fn place_literals(&mut self) {
        let pool = &mut self.literals;
        for (k, width) in LiteralPool::WIDTHS.into_iter().enumerate() {
            let width = usize::from(width);
            if pool.runs[k].is_empty() {
                continue;
            }
            let at = self.bytes.len().next_multiple_of(width);
            self.bytes.resize(at, 0);
            self.bytes.append(&mut pool.runs[k]);
            pool.spans[k] = (at as u64, (self.bytes.len() - at) as u64);
        }
        for (code_offset, width, at, part) in pool.loads.drain(..) {
            self.addr_fixups.push(RodataAddrFixup {
                code_offset,
                rodata_offset: pool.spans[LiteralPool::run(width)].0 + at,
                part,
            });
        }
    }

    /// Length of the part of `bytes` ahead of the literals: the tables.
    pub(crate) fn tables_len(&self) -> u64 {
        let spans = self.literals.spans.iter().filter(|s| s.1 > 0);
        spans.map(|s| s.0).min().unwrap_or(self.bytes.len() as u64)
    }
}

/// Object-link analogue of [`RodataRel32`]: a 4- or 8-byte slot
/// inside the merged data stream (reloc-bearing read-only sections
/// fold into it) whose final value is `target_vaddr - slot_vaddr`.
/// Produced by the linker from pc-relative relocations whose site
/// lives in a data-family section.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DataPcRelReloc {
    pub slot_data_offset: u64,
    /// Target byte offset: within `Build::text` when
    /// `target_in_data` is false, else within the data-byte space
    /// (writers map it like any data offset, zero-fill tail
    /// included).
    pub target_offset: u64,
    /// Offset of the symbol `target_offset` is measured from, before
    /// the relocation addend. An addend can place the target outside
    /// the data image (`sym - 8`), and the data-byte space maps to
    /// non-contiguous runtime regions, so writers attribute the region
    /// from the anchor and apply `target_offset - target_anchor` to the
    /// address it maps to. Equals `target_offset` for a zero addend.
    pub target_anchor: u64,
    pub target_in_data: bool,
    /// Slot width in bytes: 4 or 8.
    pub width: u8,
    /// The slot holds the RVA `target_vaddr - image base`, not a distance.
    pub image_relative: bool,
    /// The slot is an AArch64 branch word: the distance over 4 fills bits
    /// 25:0 and the word's other bits stay.
    pub branch26: bool,
}

/// Text-sited counterpart of [`DataPcRelReloc`]: a plain 4- or 8-byte
/// field inside `Build::text` (an assembler `value - .` record in a
/// pushed executable section) whose final value is
/// `target_vaddr - site_vaddr`, the target in the data-byte space.
/// Produced by the multi-object synthesizer from parked pc-relative
/// data-word relocations; text-target ones resolve during the merge.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TextPcRelReloc {
    /// Byte offset of the field within `Build::text`.
    pub site_text_offset: u64,
    /// Target byte offset within the data-byte space (zero-fill tail
    /// included), `S + A` of the source relocation.
    pub target_data_offset: u64,
    /// `S`: the region is taken from it.
    pub target_anchor: u64,
    /// Field width in bytes: 4 or 8.
    pub width: u8,
}

/// An absolute form inside `Build::text` holding `S + A` as a runtime
/// address: a plain N-byte field (`movq $sym, %rax` from an object
/// assembler, a `.quad sym` word in an executable section), or an
/// aarch64 MOVW group taking one 16-bit slice of it. The merge parks
/// these because only the writer knows where the image loads; the
/// writer stores the address and records whatever base relocation its
/// format needs so a slide keeps the field correct.
///
/// Produced by the multi-object synthesizer for a format that rebases
/// an executable section (a plain field) or for an image placed at its
/// link address (either form); a position-independent ELF or Mach-O
/// image has no value to write, and the synthesizer declines the
/// reference instead.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TextAbsReloc {
    /// Byte offset of the field within `Build::text`.
    pub site_text_offset: u64,
    /// Target byte offset: within `Build::text` when `target_in_text`
    /// is set, else within the data-byte space (zero-fill tail
    /// included). `S + A` of the source relocation.
    pub target_offset: u64,
    /// `S`: the region is taken from it.
    pub target_anchor: u64,
    pub target_in_text: bool,
    /// ELF relocation type of the source site. badc's relocatable
    /// format is ELF ET_REL on every target, so this names the field's
    /// width and overflow rule through the one relocation table.
    pub rtype: u32,
}

// TLS relocations don't need a writer-time fixup type for Linux:
// the per-target TLS offset (variant-1 TCB_HEAD + offset on
// aarch64, variant-2 -(tls_size - offset) on x86_64) only depends
// on the total TLS block size, which is known when the codegen
// lowers `Inst::TlsAddr`. The codegen materializes the final
// immediate inline; the writer just needs `Build::tls_data` /
// `Build::tls_init_size` to lay out `.tdata` / `.tbss`.
//
// Win64 is different: TLS access goes through `_tls_index`, a
// DWORD whose runtime value the loader writes when it processes
// the TLS directory. The codegen reads that value at every TLS
// access (so the same compiled image works regardless of which
// slot the loader picked). The address of `_tls_index` isn't
// known until the writer lays out the data segments, so each
// `Inst::TlsAddr` lowering site records a [`TlsIndexFixup`] for
// the writer to patch.

/// Relocation for a Win64 TLS access. Records a code site whose
/// instruction needs to be patched with the displacement to the
/// `_tls_index` DWORD slot. The PE writer reserves the slot in
/// `.data` and patches all such fixups once it knows the layout.
///
/// On x86_64 the fixup points at the start of the
/// `mov ecx, [rip+disp32]` instruction; the writer rewrites the
/// disp32 field. On aarch64 the fixup points at an `adrp + ldr`
/// pair (same encoding shape as [`DataFixup`]) that loads the
/// 32-bit `_tls_index` value.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TlsIndexFixup {
    /// Byte offset within `Build::text` of the instruction (or
    /// instruction pair) needing patching. See the per-arch
    /// docs above for the exact encoding shape.
    pub instr_offset: usize,
}

/// Relocation for a Win64 TLS access whose final per-variable
/// offset is too large to fit the inline `add` immediate. The
/// codegen records the offset; the writer patches a
/// movz/movk-style sequence. None of our current fixtures trip
/// this -- the `add rd, x16, #imm12` form covers TLS blocks
/// up to 4080 bytes -- but the type is here so larger TLS
/// programs surface a real error rather than silent
/// truncation.
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub(crate) struct TlsOffsetFixup {
    pub instr_offset: usize,
    pub var_offset: u64,
}

/// Relocation for a macOS arm64 Thread-Local Variable access.
/// The codegen emits an `adrp + add` pair that materializes the
/// address of the variable's `__thread_vars` descriptor (a
/// 24-byte triple of pointers); the Mach-O writer patches both
/// halves with the descriptor's vmaddr once the
/// `__DATA,__thread_vars` section is laid out. An object another
/// assembler wrote relocates each half on its own.
///
/// The descriptor is shared across every access to the same TLS
/// variable -- the walker dedups TlsLea offsets up front so each
/// variable gets a single descriptor with a stable
/// `descriptor_index` ordering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MachoTlvFixup {
    /// Byte offset within `Build::text` of the instruction `part` names:
    /// the `adrp` of a whole pair, whose `add` follows it.
    pub offset: usize,
    /// Index into [`Build::macho_tlv_descriptors`]. The writer
    /// resolves this to the descriptor's vmaddr at patch time.
    pub descriptor_index: usize,
    pub part: aarch64::patch::AddrPart,
}

impl MachoTlvFixup {
    /// The `NT_BADC_MACHO_TLV_FIXUP` record: the offset, then the index
    /// with the part in its top byte (0 whole, 1 page, 2 in-page).
    pub(crate) fn note_words(&self) -> [u64; 2] {
        use aarch64::patch::AddrPart;
        let part: u64 = match self.part {
            AddrPart::Page => 1,
            AddrPart::InPage => 2,
            AddrPart::Whole | AddrPart::Disp32 => 0,
        };
        [
            self.offset as u64,
            self.descriptor_index as u64 | part << 56,
        ]
    }

    /// The fixup a note record states; `None` for a part no record names.
    pub(crate) fn from_note_words([offset, word]: [u64; 2]) -> Option<Self> {
        use aarch64::patch::AddrPart;
        let part = match word >> 56 {
            0 => AddrPart::Whole,
            1 => AddrPart::Page,
            2 => AddrPart::InPage,
            _ => return None,
        };
        Some(MachoTlvFixup {
            offset: usize::try_from(offset).ok()?,
            descriptor_index: (word & ((1 << 56) - 1)) as usize,
            part,
        })
    }
}

/// A thread-local access whose operand the link supplies. The local-exec
/// shapes carry an immediate the linker resolves against the merged TLS
/// block once every unit's `.tdata` / `.tbss` is concatenated:
///   * Linux/x86_64 -- `mov rd, fs:[0]; add rd, imm32`: variant-2
///     places the block below the thread pointer, so `imm32 =
///     merged_offset - roundup(merged_size, align)`.
///   * Linux/aarch64 -- `mrs rd, tpidr_el0; add rd, rd, #hi12, lsl 12;
///     add rd, rd, #lo12`: variant-1 places the block above the thread
///     pointer after a 16-byte TCB reserve, so the pair adds
///     `roundup(16, align) + merged_offset`.
///   * Windows -- the TEB sequence ending in `lea rd, [r10 + disp32]` /
///     `add rd, x16, #imm12`: the register already holds the module's
///     TLS block base, so the field is `merged_offset`. This shape also
///     records a `TlsIndexFixup`, which is how the linker tells it apart
///     from the ELF shape on the same machine.
/// The codegen leaves the immediate at a single-unit default (or 0 for an
/// extern access); `target` selects how the linker finds `merged_offset`.
/// [`ElfTpoffTarget::InitialExec`] marks the initial-exec shape instead,
/// whose operand is a GOT slot.
#[derive(Debug, Clone)]
pub(crate) struct ElfTpoffFixup {
    /// Byte offset within `Build::text` of the field the linker rewrites:
    /// the x86_64 imm32 or disp32, the first aarch64 `add`, or the
    /// initial-exec `adrp`.
    pub imm_offset: usize,
    pub target: ElfTpoffTarget,
}

/// A `_Thread_local` access by symbol: local-exec when this unit defines it
/// (a weak definition), else the GOT, as another unit may be a library.
#[derive(Debug, Clone)]
pub(crate) struct TlsSymbolRef {
    pub name: alloc::string::String,
    pub defined_here: bool,
}

/// How the link resolves an [`ElfTpoffFixup`].
#[derive(Debug, Clone)]
pub(crate) enum ElfTpoffTarget {
    /// Cross-unit `extern _Thread_local` in the Windows TEB shape: the
    /// merged offset is the named symbol's entry in the merged TLS symbol
    /// table.
    Extern(String),
    /// Same-unit `_Thread_local`: the merged offset is this unit's
    /// base in the merged TLS block plus this byte offset within the
    /// unit's own block.
    Local(u64),
    /// A thread-local another ELF unit or a shared library defines, read
    /// initial-exec through the GOT slot holding its offset from the
    /// thread pointer (R_X86_64_GOTTPOFF, R_AARCH64_TLSIE_*); an executable
    /// link rewrites it to local-exec where it defines the variable.
    InitialExec(String),
    /// Linux `-fPIC`: the TLS descriptor sequence starting at the fixup,
    /// of the named variable, or of the module's block followed by this
    /// unit offset into it.
    Descriptor(String),
    ModuleDescriptor(u64),
}

/// Relocatable-object call site: the byte offset of the BL / B
/// (aarch64) or CALL / JMP (x86_64) placeholder that reaches an
/// external symbol via its PLT trampoline. The final-image
/// writer rewrites these in place after the trampoline pool is
/// laid out; the `OutputKind::Relocatable` writer surfaces them
/// as `R_AARCH64_CALL26` / `R_X86_64_PLT32` entries in
/// `.rela.text` against the import's external symbol.
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)] // consumed only by the std-only elf_reloc writer
pub(crate) struct RelocCallSite {
    /// Byte offset within `Build::text` of the call instruction.
    /// For aarch64 BL/B the imm26 occupies the low 26 bits of
    /// the 4-byte instruction; the ELF reloc applies at this
    /// offset directly. For x86_64 CALL/JMP rel32 the rel32
    /// operand starts at `instr_offset + 1`; the ELF reloc
    /// applies there.
    pub instr_offset: usize,
    /// Index into `Build::imports.imports` -- which external
    /// symbol the call reaches for.
    pub import_index: usize,
    /// `true` for tail-jumps (`b` / `jmp rel32`), `false` for
    /// calls (`bl` / `call rel32`). x86_64 uses `R_X86_64_PLT32`
    /// for both; aarch64 types the field `R_AARCH64_JUMP26` /
    /// `R_AARCH64_CALL26`, the AAELF64 relocations for `b` / `bl`.
    pub is_tail: bool,
    /// `true` for an address-of site (`lea` rip-relative on
    /// x86_64, `adrp + add` on aarch64) materializing the import's
    /// stub address (`Inst::ImmExtCode`). The relocatable writer
    /// emits a PC-relative data reloc (`R_X86_64_PC32` /
    /// `R_AARCH64_ADR_PREL_PG_HI21` + `R_AARCH64_ADD_ABS_LO12_NC`)
    /// against the import symbol rather than the call relocation.
    #[allow(dead_code)]
    pub is_addr: bool,
}

/// A call or tail branch to code of the unit that its displacement field
/// cannot reach: the AArch64 `b` / `bl` field reaches 128 MiB either way.
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)] // consumed only by the std-only elf_reloc writer
pub(crate) struct FarBranchSite {
    /// Byte offset within `Build::text` of the branch instruction.
    pub instr_offset: usize,
    /// Byte offset within `Build::text` of its target.
    pub target: usize,
    /// `true` for `b`, `false` for `bl`.
    pub is_tail: bool,
}

/// The error for a branch at `from` whose target at `to` lies beyond its
/// reach in an image the lowering lays out itself.
pub(crate) fn branch_beyond_reach(from: usize, to: usize) -> crate::c5::error::C5Error {
    crate::c5::error::C5Error::internal(alloc::format!(
        "a branch at .text+{from:#x} cannot reach its target at .text+{to:#x}"
    ))
}

/// Cross-TU user-function call site. Same shape as
/// [`RelocCallSite`] but the target is named directly --
/// `extern_function_imports` lives on `Program`, not on `Build`,
/// and a single `String` per call site is cheaper than threading
/// a second `Vec<String>` plus an index. Unique names get folded
/// into one undefined symbol each by the writer's strtab build.
#[derive(Debug, Clone)]
#[allow(dead_code)] // consumed only by the std-only elf_reloc writer
pub(crate) struct UserExternCallSite {
    /// Byte offset within `Build::text` of the call instruction.
    /// Same convention as [`RelocCallSite::instr_offset`].
    pub instr_offset: usize,
    /// Symbol name of the cross-TU callee. The writer interns
    /// this into the strtab and emits one undefined symbol per
    /// unique name.
    pub symbol_name: alloc::string::String,
    /// `true` for tail-jumps (`b` / `jmp rel32`), `false` for
    /// calls (`bl` / `call rel32`).
    pub is_tail: bool,
}

/// Cross-TU data reference. Same `adrp + add` (aarch64) or
/// `lea` rip-rel (x86_64) shape as [`DataFixup`], but the
/// target is a named symbol defined in another TU rather than
/// a local `.data` byte offset. The writer emits one undefined
/// `STT_NOTYPE STB_GLOBAL` symbol per unique name (untyped) and
/// one reloc per ref pointing at that symbol; the name also
/// enters the unit's `NT_BADC_EXTERN_DATA` note, which carries
/// what the symbol type no longer does. A cross-TU function
/// pointer rides this channel too -- materializing an address is
/// the same lowering -- so the note names functions as well as
/// data.
#[derive(Debug, Clone)]
#[allow(dead_code)] // consumed only by the std-only elf_reloc writer
pub(crate) struct UserExternDataRef {
    /// Byte offset within `Build::text` of the `adrp` /
    /// `lea`-prefix instruction. The writer pairs it with the
    /// follow-up `add` on aarch64 to emit both halves of the
    /// page-relative load. For a `direct_pcrel` entry the disp32
    /// starts at `instr_offset + 3` as for the GOT form.
    pub instr_offset: usize,
    /// Symbol name of the cross-TU data global.
    pub symbol_name: alloc::string::String,
    /// `None` for the default GOT-relaxable load. `Some(addend)` for a
    /// direct `R_X86_64_PC32` against the symbol (x86_64 only), the shape a
    /// segment-qualified inline-asm `%a` operand takes (`%%gs:sym(%rip)`):
    /// the access rides the symbol's link-time value, so a GOT indirection
    /// would be wrong. `addend` is the operand's constant offset less the
    /// 4-byte PC-relative end skew.
    pub direct_pcrel: Option<i64>,
    /// `symbol_name` is a dllimport entity's import-address slot
    /// `__imp_<name>`, which the reference reads instead of a GOT entry.
    pub import_slot: bool,
}

/// A PE image reaches a dllimport entity through its import-address slot
/// `__imp_<name>`: each address reference reads the slot. The address of a
/// header-bound import becomes such a reference too.
pub(crate) fn read_import_slots(
    program: &crate::c5::program::Program,
    imports: &ResolvedImports,
    call_sites: &mut Vec<RelocCallSite>,
    data_refs: &mut Vec<UserExternDataRef>,
) {
    use crate::c5::token::Token;
    let imported = |s: &&crate::c5::symbol::Symbol| s.dllimport && !s.defined_here;
    let named: alloc::collections::BTreeSet<&str> = (program.symbols.iter())
        .filter(|s| imported(s) && s.class != Token::Sys as i64)
        .map(|s| s.link_name())
        .collect();
    let bound: alloc::collections::BTreeSet<i64> = (program.symbols.iter())
        .filter(|s| imported(s) && s.class == Token::Sys as i64)
        .map(|s| s.val)
        .collect();
    for r in data_refs.iter_mut() {
        if r.direct_pcrel.is_none() && named.contains(r.symbol_name.as_str()) {
            r.symbol_name = alloc::format!("__imp_{}", r.symbol_name);
            r.import_slot = true;
        }
    }
    call_sites.retain(|s| {
        let import = &imports.imports[s.import_index];
        if !s.is_addr || !bound.contains(&import.binding_idx) {
            return true;
        }
        data_refs.push(UserExternDataRef {
            instr_offset: s.instr_offset,
            symbol_name: alloc::format!("__imp_{}", import.real_symbol),
            direct_pcrel: None,
            import_slot: true,
        });
        false
    });
}

/// Relocation for a function-pointer literal (`Inst::ImmCode`).
/// Same shape as [`DataFixup`], but the target is another position
/// inside `Build::text` rather than `Build::data`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FuncFixup {
    /// Byte offset within `Build::text` of the relocated instruction.
    pub instr_offset: usize,
    /// Byte offset within `Build::text` of the target function's first
    /// instruction. Resolved by the codegen during `lower()` so the
    /// writer doesn't need to consult `pc_to_native` for this entry.
    pub target_native_offset: usize,
    /// Displacement from the target's address: `S + A`.
    pub addend: i64,
    /// Fields of the reference this record covers.
    pub part: AddrPart,
}

/// A name's place in the unit's own image: a data or a text offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnitDef {
    Data(u64),
    Text(usize),
}

pub(crate) type UnitDefs = alloc::collections::BTreeMap<String, UnitDef>;

impl UnitDef {
    /// Record the fixup of `part` at `instr_offset` to this plus `addend`.
    pub(crate) fn bind(self, build: &mut Build, instr_offset: usize, part: AddrPart, addend: i64) {
        match self {
            UnitDef::Data(data_offset) => build.data_fixups.push(DataFixup {
                instr_offset,
                data_offset,
                addend,
                part,
            }),
            UnitDef::Text(target_native_offset) => build.func_fixups.push(FuncFixup {
                instr_offset,
                target_native_offset,
                addend,
                part,
            }),
        }
    }
}

/// Every data object and function a unit defines, which a by-name reference
/// binds to ahead of a `#pragma binding` when the unit is its own image.
pub(crate) fn unit_definitions(program: &Program, build: &Build) -> UnitDefs {
    use crate::c5::symbol::Linkage;
    use crate::c5::token::Token;
    let mut defs = alloc::collections::BTreeMap::new();
    for s in &program.symbols {
        if s.class == Token::Glo as i64
            && s.defined_here
            && !s.is_alias
            && !s.is_thread_local
            && !s.name.is_empty()
            && matches!(s.linkage, Linkage::External | Linkage::Internal)
        {
            defs.insert(
                s.link_name().to_string(),
                UnitDef::Data(s.val.max(0) as u64),
            );
        }
    }
    for (name, &pc) in build.func_names.iter().zip(&build.func_ent_pcs) {
        if let Some(&off) = build.pc_to_native.get(pc)
            && !name.is_empty()
        {
            defs.entry(name.clone()).or_insert(UnitDef::Text(off));
        }
    }
    // An alias is its target, perhaps through another alias.
    for s in &program.symbols {
        if s.is_alias && s.class == Token::Glo as i64 && s.defined_here && !s.name.is_empty() {
            defs.entry(s.link_name().to_string())
                .or_insert(UnitDef::Data(s.val.max(0) as u64));
        }
    }
    for _ in &program.function_aliases {
        for a in &program.function_aliases {
            if let Some(&UnitDef::Text(off)) = defs.get(a.target.as_str())
                && !defs.contains_key(a.name.as_str())
            {
                let off = off.wrapping_add_signed(a.addend as isize);
                defs.insert(a.name.clone(), UnitDef::Text(off));
            }
        }
    }
    defs
}

/// The start and end symbols a link defines for the section `name`: the
/// `__start_` / `__stop_` pair of a C identifier, and on Mach-O ld64's
/// `section$start$seg$sect` / `section$end$seg$sect` pair of a `seg,sect`.
pub(crate) fn section_bound_names(name: &str, target: Target) -> Option<[String; 2]> {
    if crate::c5::ident::is_c_identifier(name) {
        return Some([format!("__start_{name}"), format!("__stop_{name}")]);
    }
    let (seg, sect) = (crate::c5::mach_o_name::section_pair(name))
        .filter(|_| target.binary_format() == BinaryFormat::MachO)?;
    let raw = crate::c5::mach_o_name::RAW;
    Some([
        format!("{raw}section$start${seg}${sect}"),
        format!("{raw}section$end${seg}${sect}"),
    ])
}

/// The bounds of each section the unit's functions or objects name that a
/// link bounds, which its own image defines as a link does: the lowering
/// groups a section's functions and the layout its objects.
pub(crate) fn section_bounds(program: &Program, build: &Build) -> Vec<(String, UnitDef)> {
    use crate::c5::token::Token;
    fn named(s: &crate::c5::symbol::Symbol, target: Target) -> Option<&str> {
        (s.section_name.as_deref()).filter(|n| section_bound_names(n, target).is_some())
    }
    let functions =
        || (program.symbols.iter()).filter(|s| s.class == Token::Fun as i64 && s.defined_here);
    let section_of: alloc::collections::BTreeMap<&str, Option<&str>> = functions()
        .map(|s| (s.def_link_name(), named(s, program.target)))
        .collect();
    let mut text: alloc::collections::BTreeMap<&str, (usize, usize)> = Default::default();
    let mut current = None;
    for (k, (&pc, name)) in build.func_ent_pcs.iter().zip(&build.func_names).enumerate() {
        // A funclet, which no symbol names, follows its function.
        current = section_of.get(name.as_str()).copied().unwrap_or(current);
        let (Some(sec), Some(&start)) = (current, build.pc_to_native.get(pc)) else {
            continue;
        };
        let next = (build.func_ent_pcs.get(k + 1)).and_then(|&p| build.pc_to_native.get(p));
        let end = (build.func_ends.get(k).or(next).copied()).unwrap_or(build.text.len());
        let e = text.entry(sec).or_insert((start, end));
        *e = (e.0.min(start), e.1.max(end));
    }
    let mut data: alloc::collections::BTreeMap<&str, (u64, u64)> = Default::default();
    for s in &program.symbols {
        if s.class == Token::Glo as i64
            && s.defined_here
            && !s.is_thread_local
            && let Some(sec) = named(s, program.target).filter(|sec| !text.contains_key(sec))
        {
            let (start, end) = (
                s.val.max(0) as u64,
                (s.val + s.data_byte_size).max(0) as u64,
            );
            let e = data.entry(sec).or_insert((start, end));
            *e = (e.0.min(start), e.1.max(end));
        }
    }
    let pair = |sec: &str, a: UnitDef, b: UnitDef| {
        let [start, end] = section_bound_names(sec, program.target).unwrap_or_default();
        [(start, a), (end, b)]
    };
    (text.into_iter())
        .flat_map(|(sec, (a, b))| pair(sec, UnitDef::Text(a), UnitDef::Text(b)))
        .chain(
            (data.into_iter())
                .flat_map(|(sec, (a, b))| pair(sec, UnitDef::Data(a), UnitDef::Data(b))),
        )
        .collect()
}

/// Whether the RIP-relative field at `field` is the operand of a `lea`.
pub(crate) fn x86_64_lea_rip(code: &[u8], field: usize) -> bool {
    field >= 2 && code[field - 2] == 0x8D && code[field - 1] & 0xC7 == 0x05
}

/// The GOT slots through which a unit's own image reaches the imported
/// objects (`#pragma binding(data ...)`) it names, registered on first use.
pub(crate) struct DataImportSlots {
    hosts: alloc::collections::BTreeMap<String, (String, usize)>,
    slots: alloc::collections::BTreeMap<String, usize>,
    /// The loader looks each up by name alone, not in its binding's library.
    flat: bool,
    path: &'static str,
}

impl DataImportSlots {
    pub(crate) fn new(build: &Build, flat: bool, path: &'static str) -> Self {
        let hosts = (build.imports.data_bindings.iter())
            .map(|(local, host, dylib)| (local.clone(), (host.clone(), *dylib)))
            .collect();
        Self {
            hosts,
            slots: alloc::collections::BTreeMap::new(),
            flat,
            path,
        }
    }

    pub(crate) fn binds(&self, name: &str) -> bool {
        self.hosts.contains_key(name)
    }

    /// Take `name`, which nothing binds, as the loaded libraries' export
    /// `host`, as a dynamic linker's flat lookup finds it; false where the
    /// lookup is not flat.
    pub(crate) fn admit_flat(&mut self, name: &str, host: &str) -> bool {
        if self.flat {
            self.hosts.insert(name.into(), (host.into(), 0));
        }
        self.flat
    }

    /// Route `r` through its object's slot, which stands in for the address
    /// alone: an x86-64 asm `sym(%rip)` qualifies only as a `lea` operand.
    pub(crate) fn route_ref(
        &mut self,
        build: &mut Build,
        r: &UserExternDataRef,
    ) -> Result<(), C5Error> {
        if let Some(addend) = r.direct_pcrel
            && (addend != -4 || !x86_64_lea_rip(&build.text, r.instr_offset + 3))
        {
            return Err(self.used_in_place(&r.symbol_name));
        }
        let import_index = self.slot(build, &r.symbol_name);
        build.got_fixups.push(GotFixup {
            instr_offset: r.instr_offset,
            part: AddrPart::Whole,
            import_index,
            is_data_load: true,
        });
        Ok(())
    }

    /// The same for an aarch64 asm `adrp` or `add :lo12:` operand.
    pub(crate) fn route_asm_operand(
        &mut self,
        build: &mut Build,
        fx: &AsmSymFixup,
        name: &str,
    ) -> Result<(), C5Error> {
        use crate::c5::asm::AsmRelocKind;
        let part = match fx.kind {
            AsmRelocKind::A64AdrpPage21 | AsmRelocKind::A64GotPage21 if fx.addend == 0 => {
                AddrPart::Page
            }
            AsmRelocKind::A64AddLo12 | AsmRelocKind::A64GotLo12 if fx.addend == 0 => {
                AddrPart::InPage
            }
            _ => return Err(self.used_in_place(name)),
        };
        let import_index = self.slot(build, name);
        build.got_fixups.push(GotFixup {
            instr_offset: fx.instr_offset,
            part,
            import_index,
            is_data_load: true,
        });
        Ok(())
    }

    /// Bind the data slot `r` to its object at load; false when no binding names it.
    pub(crate) fn bind_slot(&mut self, build: &mut Build, r: &program::ExternDataReloc) -> bool {
        if !self.binds(&r.symbol_name) {
            return false;
        }
        let import = self.slot(build, &r.symbol_name);
        build.data_import_binds.push(DataImportBind {
            data_offset: r.data_offset,
            import,
            addend: r.addend,
        });
        true
    }

    fn slot(&mut self, build: &mut Build, name: &str) -> usize {
        if let Some(&i) = self.slots.get(name) {
            return i;
        }
        let (real_symbol, dylib_index) = self.hosts[name].clone();
        let i = build.imports.imports.len();
        // A data import has no call stub.
        if build.plt_trampoline_offsets.len() == i {
            build.plt_trampoline_offsets.push(None);
        }
        build.imports.imports.push(ResolvedImport {
            binding_idx: i as i64,
            local_name: name.into(),
            real_symbol,
            dylib_index,
            flat_lookup: self.flat,
            weak: false,
            ordinal: None,
            kind: if self.flat {
                ImportKind::Function
            } else {
                ImportKind::Object
            },
            is_variadic: false,
            prototyped: false,
            fixed_args: 0,
            return_type_tag: None,
        });
        self.slots.insert(name.into(), i);
        i
    }

    fn used_in_place(&self, name: &str) -> C5Error {
        C5Error::hard(
            Code::RELOCATION,
            format!(
                "inline asm uses the imported object `{name}` in place or at an offset; {} \
                 reaches it only through its GOT slot, which stands in for its address alone \
                 (`lea {name}(%rip)`, `adrp` + `add :lo12:{name}`)",
                self.path
            ),
        )
    }
}

/// Compiler-side speculative-execution mitigations, selected by the
/// gcc `-m` hardening flags and off in every field by default: with no
/// flag present the emitted code is byte-identical to an unhardened
/// build. Fields name the construct the backend changes rather than the
/// flag, so one field serves several spellings.
///
/// The x86_64 extern thunks are external by contract -- those flags
/// request a branch to a name the execution environment defines, so the
/// object carries an undefined symbol and a branch relocation, not a
/// generated thunk body. The inline form embeds the sequence at each
/// site and names nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Hardening {
    /// `-mindirect-branch=`: how an indirect call or jump transfers.
    pub indirect_branch: IndirectBranch,
    /// `-mfunction-return=thunk-extern`: a return transfers to
    /// `__x86_return_thunk` instead of executing `ret`.
    pub function_return_thunk: bool,
    /// `-mharden-sls=return`: a trapping instruction follows a `ret`,
    /// leaving no architectural successor to speculate into.
    pub sls_return: bool,
    /// `-mharden-sls=indirect-jmp`: the same trap after an indirect
    /// jump, including the jump that enters an indirect-branch thunk.
    pub sls_indirect_jmp: bool,
    /// `-mbranch-protection=bti`: AArch64 BTI landing pads at function
    /// entries and at indirect-branch targets (Arm ARM D24.2.2).
    pub bti: bool,
    /// `-mbranch-protection=pac-ret`: AArch64 return-address signing.
    /// A function that spills the link register signs it against sp on
    /// entry (`paciasp`) and authenticates it before `ret` (`autiasp`).
    pub pac_ret: bool,
    /// `-mbranch-protection=pac-ret+leaf`: a function that keeps its
    /// return address in the link register signs it as well.
    pub pac_ret_leaf: bool,
    /// The return address is signed with key B (`pacibsp` / `autibsp`), as
    /// on Windows, where unwind code `pac_sign_lr` names that key and MSVC
    /// signs with it; key A elsewhere.
    pub pac_b_key: bool,
    /// `-fcf-protection=branch`: x86_64 indirect-branch tracking. An
    /// `endbr64` opens every function and every indirect-branch target,
    /// which is the only instruction CET permits an indirect transfer to
    /// land on (Intel SDM Vol. 1, 18.3.1).
    pub cf_protection_branch: bool,
    /// `-mguard=cf`: a PE image's indirect call reaches its target through
    /// Control Flow Guard's check, as MSVC's `/guard:cf` makes it -- on
    /// x86-64 the call goes to `__guard_dispatch_icall_fptr` with the target
    /// in rax, on AArch64 `__guard_check_icall_fptr` takes it in x15 ahead
    /// of the `blr`.
    pub guard_cf: bool,
}

impl Hardening {
    /// Every mitigation off: the emitters keep their unhardened forms.
    pub const NONE: Self = Self {
        indirect_branch: IndirectBranch::Keep,
        function_return_thunk: false,
        sls_return: false,
        sls_indirect_jmp: false,
        bti: false,
        pac_ret: false,
        pac_ret_leaf: false,
        pac_b_key: false,
        cf_protection_branch: false,
        guard_cf: false,
    };
}

/// `-mindirect-branch=` lowering of an indirect call or jump (`thunk`,
/// which generates a comdat thunk body, is not implemented).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum IndirectBranch {
    /// `keep`: the plain `call *%reg` / `jmp *%reg` forms.
    #[default]
    Keep,
    /// `thunk-extern`: transfer through `__x86_indirect_thunk_<reg>`.
    ThunkExtern,
    /// `thunk-inline`: the retpoline sequence embedded at the site,
    /// for objects that may not reference external symbols (a vDSO).
    ThunkInline,
}

/// `-fstack-protector*`: which functions get a stack canary. The per-
/// function decision reads [`crate::c5::ir::SspFacts`], which the front
/// end records from the declared automatic objects.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StackProtector {
    /// `-fno-stack-protector`: no function is protected.
    #[default]
    Off,
    /// `-fstack-protector`: a function holding a character array of at
    /// least [`StackProtect::buffer_size`] bytes (directly or as an
    /// aggregate member), or one that calls `alloca` / declares a
    /// variable-length array.
    Basic,
    /// `-fstack-protector-strong`: the above, plus a function holding an
    /// array of any element type, an aggregate with an array member, or
    /// an automatic object whose address the body takes.
    Strong,
    /// `-fstack-protector-all`: every function that has a frame.
    All,
}

/// `-mstack-protector-guard=`: where the canary value is read from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StackGuard {
    /// The target's ABI: `%fs:0x28` on Linux/x86-64 (`%gs:0x28` under
    /// the kernel code model), the `__stack_chk_guard` object on every
    /// other target.
    #[default]
    Abi,
    /// `global`: the `__stack_chk_guard` object, or the
    /// `-mstack-protector-guard-symbol=` name when one is given.
    Global,
    /// `tls` (x86-64): thread storage reached through a segment
    /// register. With a guard symbol the reference is `%seg:sym(%rip)`;
    /// without one it is `%seg:offset`.
    Tls { seg: GuardSeg, offset: i32 },
    /// `sysreg` (aarch64): `mrs` the system register whose `mrs`/`msr`
    /// selector field is `sysreg`, then load `offset` bytes above the
    /// value it yields.
    Sysreg { sysreg: u16, offset: i32 },
}

/// Segment register a `tls` stack guard is read through
/// (`-mstack-protector-guard-reg=`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardSeg {
    /// `%fs`, the System V x86-64 thread pointer.
    Fs,
    /// `%gs`, the per-CPU base `swapgs` installs in kernel mode.
    Gs,
}

impl GuardSeg {
    /// The segment a guard is read through when none is named: `%gs`
    /// under the kernel code model, `%fs` otherwise.
    pub fn for_code_model(code_model: CodeModel) -> Self {
        match code_model {
            CodeModel::Kernel => GuardSeg::Gs,
            CodeModel::Small => GuardSeg::Fs,
        }
    }
}

/// Guard object name for `-mstack-protector-guard-symbol=`. Held inline
/// so [`NativeOptions`] stays `Copy` and const-constructible; a name
/// longer than [`Self::CAP`] is rejected by [`Self::new`] rather than
/// truncated.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct GuardSymbol {
    name: [u8; Self::CAP],
    len: u8,
}

impl Default for GuardSymbol {
    fn default() -> Self {
        Self::NONE
    }
}

impl GuardSymbol {
    /// Bytes a guard object name may occupy.
    pub const CAP: usize = 63;
    /// No name: the guard is reached by the form the mode implies.
    pub const NONE: Self = Self {
        name: [0; Self::CAP],
        len: 0,
    };

    /// `None` when `name` does not fit; the caller reports it.
    pub fn new(name: &str) -> Option<Self> {
        if name.is_empty() || name.len() > Self::CAP {
            return None;
        }
        let mut out = Self::NONE;
        out.name[..name.len()].copy_from_slice(name.as_bytes());
        out.len = name.len() as u8;
        Some(out)
    }

    /// The name, empty when none was given.
    pub fn as_str(&self) -> &str {
        // Only `new` writes the buffer, and it copies from a `&str`.
        core::str::from_utf8(&self.name[..self.len as usize]).unwrap_or("")
    }

    /// True when no name was given.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl core::fmt::Debug for GuardSymbol {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Debug::fmt(self.as_str(), f)
    }
}

/// The `-fstack-protector*` / `-mstack-protector-guard*` configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StackProtect {
    /// Which functions are protected.
    pub mode: StackProtector,
    /// `--param ssp-buffer-size=`: least character-array size, in bytes,
    /// that makes a function eligible under [`StackProtector::Basic`].
    /// The default is 8.
    pub buffer_size: u32,
    /// Where the canary value is read from.
    pub guard: StackGuard,
    /// `-mstack-protector-guard-symbol=`: the object holding the guard.
    /// Empty selects the plain offset form of [`StackGuard::Tls`] and
    /// `__stack_chk_guard` for [`StackGuard::Global`].
    pub guard_symbol: GuardSymbol,
}

impl Default for StackProtect {
    fn default() -> Self {
        Self::OFF
    }
}

impl StackProtect {
    /// Every function unprotected, which is what a build with no
    /// `-fstack-protector*` flag gets.
    pub const OFF: Self = Self {
        mode: StackProtector::Off,
        buffer_size: DEFAULT_SSP_BUFFER_SIZE,
        guard: StackGuard::Abi,
        guard_symbol: GuardSymbol::NONE,
    };

    /// Replace [`StackGuard::Abi`] with the target's own form, so the
    /// emitters see a concrete one. Linux/x86-64 keeps the canary at
    /// [`SYSV_TLS_GUARD_OFFSET`] from the base of the segment
    /// [`GuardSeg::for_code_model`] names; every other target reads the
    /// C library's `__stack_chk_guard` object.
    pub(crate) fn resolved_for(self, target: Target, code_model: CodeModel) -> Self {
        if self.guard != StackGuard::Abi {
            return self;
        }
        let guard = match target {
            Target::LinuxX64 => StackGuard::Tls {
                seg: GuardSeg::for_code_model(code_model),
                offset: SYSV_TLS_GUARD_OFFSET,
            },
            _ => StackGuard::Global,
        };
        Self { guard, ..self }
    }

    /// True when `facts` make the function eligible under the selected
    /// mode. `has_frame` is false for a function the lowering leaves
    /// frameless, which only [`StackProtector::All`] still protects.
    pub(crate) fn protects(&self, facts: crate::c5::ir::SspFacts, has_frame: bool) -> bool {
        match self.mode {
            StackProtector::Off => false,
            StackProtector::All => true,
            StackProtector::Strong => {
                has_frame
                    && (facts.has_array
                        || facts.addr_taken
                        || facts.dynamic_alloca
                        || facts.char_array_bytes >= self.buffer_size)
            }
            StackProtector::Basic => {
                has_frame && (facts.dynamic_alloca || facts.char_array_bytes >= self.buffer_size)
            }
        }
    }
}

/// `mrs` / `msr` selector field of the AArch64 system register `name`, for
/// `-mstack-protector-guard-reg=`. `None` when the architecture has no such
/// register, which the driver reports.
pub fn stack_guard_sysreg(name: &str) -> Option<u16> {
    aarch64::asm::sysreg_field(name)
}

/// Registers kept out of the allocator, one bit per architectural number:
/// `gpr` / `fpr` the general / floating-point ones `-ffixed-REG` names,
/// `frame` the GPRs the function's code keeps for itself
/// (`emit_common::fixed_for_function`). The ABI still passes arguments and
/// results through a reserved register; only the allocator's own choices,
/// the emitters' scratch picks and the inline-asm operand pools exclude it.
/// An asm statement that writes the realigned frame's base saves and
/// restores it, a `-ffixed-` register is the program's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FixedRegs {
    pub gpr: u32,
    pub fpr: u32,
    pub frame: u32,
}

impl FixedRegs {
    /// No register reserved.
    pub const NONE: Self = Self {
        gpr: 0,
        fpr: 0,
        frame: 0,
    };

    pub const fn has_gpr(self, r: u8) -> bool {
        r < 32 && self.kept_gpr() & (1 << r) != 0
    }

    /// Every GPR kept out: the `-ffixed-` ones and the frame's.
    pub const fn kept_gpr(self) -> u32 {
        self.gpr | self.frame
    }

    pub const fn has_fpr(self, r: u8) -> bool {
        r < 32 && self.fpr & (1 << r) != 0
    }

    pub fn is_empty(self) -> bool {
        self == Self::NONE
    }

    /// Add the register `reg` names.
    pub fn insert(&mut self, reg: FixedReg) {
        match reg {
            FixedReg::Gpr(r) => self.gpr |= 1 << r,
            FixedReg::Fpr(r) => self.fpr |= 1 << r,
        }
    }
}

/// A register `-ffixed-REG` may name, by file and architectural number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixedReg {
    Gpr(u8),
    Fpr(u8),
}

/// Resolve the operand of `-ffixed-REG` on `target`. Every architectural
/// spelling of a register names it: `x9` / `w9` and `q16` / `v16` / `d16`
/// / `s16` / `h16` / `b16` on AArch64, `rax` / `eax` / `ax` / `al` and
/// `r8` / `r8d` / `r8w` / `r8b` on x86-64. The stack and frame pointers,
/// the AArch64 link register and the registers the code generator keeps
/// as its own scratch are refused; an unknown name is reported by name.
pub fn fixed_register(target: Target, name: &str) -> Result<FixedReg, String> {
    let refuse = |what: &str| {
        Err(alloc::format!(
            "`-ffixed-{name}`: {what} cannot be reserved"
        ))
    };
    let unknown = || Err(alloc::format!("`-ffixed-{name}`: unknown register name"));
    if target.is_aarch64() {
        // gcc's `rN` alias and the `fp` / `lr` names spell x registers.
        let canonical: alloc::string::String = match name {
            "fp" => "x29".into(),
            "lr" => "x30".into(),
            _ => match name.strip_prefix('r') {
                Some(rest) if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) => {
                    alloc::format!("x{rest}")
                }
                _ => name.into(),
            },
        };
        if matches!(canonical.as_str(), "xzr" | "wzr") {
            return unknown();
        }
        let Some((is_fp, num)) = aarch64::asm::clobber_reg_name(&canonical) else {
            return unknown();
        };
        if is_fp {
            return Ok(FixedReg::Fpr(num));
        }
        match num {
            31 => refuse("the stack pointer"),
            29 => refuse("the frame pointer"),
            30 => refuse("the link register"),
            16 | 17 | 19 => refuse("the code generator's scratch register"),
            _ => Ok(FixedReg::Gpr(num)),
        }
    } else {
        use x86_64::asm::{XMM_BASE, YMM_BASE, high_byte_reg_by_name, reg_by_name};
        let num = match reg_by_name(name) {
            Some((r, _)) if r < 16 => r,
            Some((r, _)) if (XMM_BASE..XMM_BASE + 32).contains(&r) => {
                return Ok(FixedReg::Fpr(r - XMM_BASE));
            }
            Some((r, _)) if (YMM_BASE..YMM_BASE + 32).contains(&r) => {
                return Ok(FixedReg::Fpr(r - YMM_BASE));
            }
            _ => match high_byte_reg_by_name(name) {
                // The ModRM field of `ah`..`bh` is the register number plus 4.
                Some(field) => field - 4,
                None => return unknown(),
            },
        };
        match num {
            4 => refuse("the stack pointer"),
            5 => refuse("the frame pointer"),
            10 | 11 => refuse("the code generator's scratch register"),
            _ => Ok(FixedReg::Gpr(num)),
        }
    }
}

/// The `(gpr, fpr)` masks a clobber names, `None` where gcc and clang both refuse it or badc
/// never took a one-sided name; digits name gcc's register (base 10) and clang's (C literal).
pub(crate) fn clobber_registers(target: Target, name: &str) -> Option<(u32, u32)> {
    if target.is_wasm() {
        return None;
    }
    if !name.is_empty() && name.bytes().all(|b| b.is_ascii_digit()) {
        let gcc: u32 = name.parse().ok()?;
        let clang = match name.strip_prefix('0') {
            Some(rest) if !rest.is_empty() => u32::from_str_radix(rest, 8).ok()?,
            _ => gcc,
        };
        let numbered = if target.is_aarch64() {
            aarch64::asm::numbered_clobber
        } else {
            x86_64::asm::numbered_clobber
        };
        let ((g, f), (cg, cf)) = (numbered(gcc, false)?, numbered(clang, true)?);
        return Some((g | cg, f | cf));
    }
    if target.is_aarch64() {
        aarch64::asm::clobber_by_name(name)
    } else {
        x86_64::asm::clobber_by_name(name)
    }
}

pub(crate) fn clobber_index(digits: &str) -> Option<u32> {
    let plain = !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && (digits == "0" || !digits.starts_with('0'));
    plain.then(|| digits.parse().ok()).flatten()
}

/// gcc's `--param ssp-buffer-size=` default.
pub const DEFAULT_SSP_BUFFER_SIZE: u32 = 8;

/// Byte offset of the canary from the guard segment's base: its slot in
/// the System V x86-64 thread control block, which glibc and musl both
/// honor, and in the per-CPU area Linux reaches through `%gs`.
pub const SYSV_TLS_GUARD_OFFSET: i32 = 0x28;

/// The object a `global` stack guard is read from, and the name
/// `-mstack-protector-guard-symbol=` overrides.
pub(crate) const STACK_GUARD_SYMBOL: &str = "__stack_chk_guard";

/// The handler a failed canary check branches to (System V ABI).
pub(crate) const STACK_CHK_FAIL_SYMBOL: &str = "__stack_chk_fail";

/// Bytes the protected frame reserves above its locals for the canary.
/// One 8-byte slot at `fp - 8`, padded to the 16-byte frame granule so
/// every region below keeps its alignment.
pub(crate) const CANARY_REGION_BYTES: u32 = 16;

/// User-controllable knobs for the native lowering pass; the platform
/// ABI comes from the [`Target`]. Threaded through
/// [`crate::emit_native_with_options`] and [`crate::jit_run_with_options`];
/// the zero-arg public functions (`emit_native`, ...) construct
/// `NativeOptions::default()` and delegate.
#[derive(Debug, Clone)]
pub struct NativeOptions {
    /// Run the SSA optimization passes before register allocation:
    /// mem2reg promotion of address-free local slots, function
    /// inlining (bounded by `inline_cap`), rotate-idiom recognition,
    /// branch const-folding, and immediate deduplication. Off by
    /// default; the per-arch lowering runs these passes only when set.
    /// A build without the `optimizer` feature refuses the lowering.
    pub optimize: bool,
    /// Pick the kind of binary the writer should produce.
    /// Default is [`OutputKind::Executable`] -- a normal
    /// runnable program. [`OutputKind::SharedLibrary`] swaps
    /// the writer to dylib / .so / DLL output, drops the
    /// entry-point machinery, and promotes
    /// `Program::exports` to externally visible symbols.
    pub output_kind: OutputKind,
    /// Emit DWARF (`.debug_info` + `.debug_abbrev` + `.debug_line`
    /// + `.debug_str` + `.debug_frame`) into the output binary.
    ///
    /// Off by default. Enabling it via `-g` / `--debug` adds
    /// compile time (the type-catalog walk is non-trivial on big
    /// inputs) and artifact size (~10-30% on a large translation
    /// unit). The default keeps builds fast and binaries small;
    /// because the DWARF blob is the only output that varies with
    /// the source path, a no-DWARF build is also byte-identical
    /// across runs, useful for golden-hash bisection.
    pub debug_info: bool,
    /// `.eh_frame` in a Linux object, rules for every instruction of each
    /// function (`-fasynchronous-unwind-tables`); on by default.
    pub unwind_tables: bool,
    /// Print each SSA function's IR + allocator output to stderr
    /// before lowering. Off by default.
    pub dump_ssa: bool,
    /// Record each instruction's text for the assembly listing (`-S`) of a
    /// relocatable object. A build without the `listing` feature refuses
    /// the lowering.
    pub listing: bool,
    /// Check the SSA rules after each pass and stop at the first pass
    /// that breaks them. A debug build of badc always checks.
    pub verify_ssa: bool,
    /// Upper bound (in SSA `Inst` count) on a size-driven leaf function
    /// body that may be inlined at its call sites under `-O`. A body the
    /// source marked `inline` is measured against a multiple of it, and
    /// a mandatory (`always_inline`) request against no bound. The
    /// `--inline-cap=N` CLI flag drives this; 0 leaves only the
    /// mandatory requests. Default 64.
    pub inline_cap: u32,
    /// `-Wframe-larger-than=<n>`: report a function whose stack frame --
    /// what its prologue reserves below the return address, saved
    /// registers and frame record included, `alloca` and variable-length
    /// arrays excluded -- exceeds `n` bytes. `None` reports nothing.
    pub frame_larger_than: Option<u64>,
    /// The level each diagnostic the lowering reports resolves to, as
    /// the `-W` family left it. A lowering reports through a sink built
    /// from this and hands the results to its caller; a row this raised
    /// to an error fails the lowering. See [`emit_native_reporting`].
    ///
    /// [`emit_native_reporting`]: crate::emit_native_reporting
    pub diag: crate::c5::diag::Config,
    /// Segregate wholly-zero data objects into a no-file-backing
    /// `.bss` region instead of packing them into the file image.
    /// On by default; under the `codegen_test` feature
    /// `BADC_NO_BSS_SEGREGATE` forces it off.
    pub bss_segregate: bool,
    /// Whether an object whose initializer is all zeros takes zero-fill
    /// storage as an uninitialized one does. `-fno-zero-initialized-in-bss`
    /// clears it, which keeps such an object in `.data`.
    pub zero_init_in_bss: bool,
    /// Keep compiler-generated code off the floating-point / SIMD
    /// register file (`-mno-sse` on x86_64, `-mgeneral-regs-only` on
    /// aarch64). See [`Abi::no_fp_regs`], which this sets.
    pub no_fp_regs: bool,
    /// The x86 extensions `-m<ext>` and `-march=` select; under AVX the
    /// 32-byte vectors are values in ymm registers.
    pub x86_features: crate::c5::X86Features,
    /// Enable WebAssembly 128-bit SIMD (`-msimd128`).
    pub wasm_simd128: bool,
    /// Enable WebAssembly tail calls (`-mtail-call`): `return_call` and
    /// `return_call_indirect`.
    pub wasm_tail_call: bool,
    /// Enable WebAssembly exception handling (`-fwasm-exceptions`): `setjmp` and
    /// `longjmp` through `try_table` and `throw`.
    pub wasm_exceptions: bool,
    /// Enable WebAssembly threads and atomics (`-matomics`): the `0xFE` atomic
    /// instructions, shared memory and `$__tls_base`.
    pub wasm_atomics: bool,
    /// Keep every compiler-generated memory access naturally aligned for
    /// its width (`-mstrict-align`). Code that runs with the MMU off maps
    /// memory as Device type, where an unaligned access raises an
    /// alignment fault rather than being fixed up in hardware. The
    /// byte-moving lowerings (aggregate copy, by-value aggregate argument
    /// and return marshalling) then cap their transfer width at the
    /// alignment the operand types guarantee instead of using 8-byte
    /// units, and a register-passed eightbyte or HFA member composes
    /// from accesses of that width. See [`access_chunk`] and
    /// [`access_pieces`].
    pub strict_align: bool,
    /// Whether a switch may dispatch through a jump table
    /// (`-fno-jump-tables` clears it). Cleared, a dense switch lowers
    /// to the compare tree a sparse one gets, so no indirect branch is
    /// taken and no table reaches the image -- what a build under
    /// retpolines or indirect-branch tracking requires.
    pub jump_tables: bool,
    /// `-fconserve-stack`: the inliner refuses an optional splice that
    /// takes the caller's frame past 100 bytes and 400% growth over its
    /// own, gcc's `large-stack-frame` and `large-stack-frame-growth` under
    /// the option, in place of their defaults, 256 bytes and 1000%.
    pub conserve_stack: bool,
    /// Whether a call whose result the function returns unchanged may
    /// become a jump after the epilogue (`-foptimize-sibling-calls`;
    /// `-fno-optimize-sibling-calls` clears it). Cleared, every call
    /// returns into the frame that made it, which a frame-pointer unwinder
    /// walking the call chain relies on.
    pub sibling_calls: bool,
    /// `-fomit-frame-pointer` (`Some(true)`) or `-fno-omit-frame-pointer`
    /// (`Some(false)`); `None` omits it under `-O`. An x86-64 System V,
    /// Win64, or Linux AArch64 function whose body keeps the stack pointer
    /// fixed then addresses its frame from sp and keeps no frame record
    /// (`x86_64::emit::frame`, `aarch64::emit::frame`); macOS and Windows
    /// ARM64 keep the x29 frame record as those ABIs require.
    pub omit_frame_pointer: Option<bool>,
    /// `-mno-red-zone` (false): x86-64 code stores nothing below rsp, as
    /// code that runs where an interrupt or exception pushes onto the
    /// current stack must (System V AMD64 3.2.2 grants the 128 bytes below
    /// rsp to the function). A frame with no pointer then keeps what its
    /// lowerings borrow in slots of its own.
    pub red_zone: bool,
    /// `-fno-plt`: a call to a function the link resolves loads the
    /// callee's address from its GOT entry and calls through it, with no
    /// PLT stub between, in x86-64 ELF objects and in aarch64 ELF objects
    /// under `-fPIC`. PE and Mach-O have no PLT.
    pub no_plt: bool,
    /// `-funroll-loops` / `-fno-unroll-loops`: whether `-O` fully unrolls
    /// a constant-trip loop.
    pub unroll_loops: bool,
    /// `-ftree-loop-vectorize` / `-fno-tree-loop-vectorize` (and
    /// `-ftree-vectorize` / `-fno-tree-vectorize`): whether `-O` vectorizes
    /// counted loops.
    pub vectorize_loops: bool,
    /// `-ftree-slp-vectorize` / `-fno-tree-slp-vectorize` (and
    /// `-ftree-vectorize` / `-fno-tree-vectorize`): whether `-O` pairs
    /// isomorphic straight-line scalar lanes into SIMD operations.
    pub vectorize_slp: bool,
    /// Position-independent relocatable output (`-fPIC` / `-fpic`).
    /// A switch table then emits in the label-difference form the
    /// final images use -- no absolute relocation reaches the object,
    /// so a consumer that relocates it wholesale at load (or forbids
    /// absolute references outright) can take it. The default keeps
    /// the absolute 8-byte form whose relocations name the branch
    /// targets directly, which unwind-data discovery requires. The
    /// image's own form is the link's; see [`ExecForm`].
    pub pic: bool,
    /// `-fPIE` / `-fpie`: with [`Self::pic`], the code is for an
    /// executable, whose own definitions no other module preempts (System
    /// V gABI symbol resolution). They bind directly instead of through
    /// ELF symbol interposition, and a thread-local takes the executable
    /// TLS models (local-exec for the unit's own, initial-exec for
    /// another module's) instead of a TLS descriptor.
    pub pie: bool,
    /// The object is compiled for a link that applies its relocations
    /// after mapping, as a position-independent image does (ELF
    /// `ET_DYN`, PE base relocations, Mach-O dyld rebases). `const`
    /// storage carrying a relocation then goes to `.data.rel.ro`
    /// instead of `.rodata`, so the linker places only that storage in
    /// the re-protected region and leaves the unit's pure `const`
    /// objects in the read-only prefix. [`Self::pic`] implies it;
    /// unlike `pic` it does not change the switch-table form. A `-c`
    /// object for a link that resolves the relocation statically
    /// leaves it clear and keeps such storage in `.rodata`.
    pub pic_link: bool,
    /// Code model (`-mcmodel=`); see [`CodeModel`]. Like [`Self::pic`]
    /// it chooses the `-c` object's relocation shapes; final images are
    /// unaffected.
    pub code_model: CodeModel,
    /// Speculative-execution mitigations (the `-m` hardening flags).
    /// Default is every field off; see [`Hardening`].
    pub hardening: Hardening,
    /// Stack-canary configuration (`-fstack-protector*` /
    /// `-mstack-protector-guard*`); see [`StackProtect`].
    pub stack_protect: StackProtect,
    /// Registers `-ffixed-REG` keeps out of the allocator; see
    /// [`FixedRegs`].
    pub fixed_regs: FixedRegs,
    /// ELF class of a relocatable object (`-m32` / `-m16` on an
    /// assembly unit). An ELFCLASS32 x86 object is an i386 object:
    /// `EM_386`, `SHT_REL` relocation tables whose addend lives in
    /// the relocated field, and the `R_386_*` type numbers. Final
    /// images are unaffected.
    pub elf_class: ElfClass,
    /// `-Wa,-L` / `-Wa,--keep-locals`: keep the assembler's local-label
    /// temporaries (the `.L`-prefixed names) in a relocatable object's
    /// `.symtab`. Off by default. The relocations are the
    /// same either way -- a reference to one reduces to its section plus
    /// an addend regardless -- so this only changes what a symbol dump
    /// shows.
    pub keep_local_labels: bool,
    /// Least alignment every function's entry gets in `.text`
    /// (`-fmin-function-alignment=N` / `-falign-functions=N`). 1 is the
    /// default and pads nothing, which is what a function packed against
    /// its predecessor gets. A larger value fills the gap with the
    /// target's NOP encoding and raises [`Build::text_align`] to match,
    /// so the alignment holds absolutely once the section is placed.
    /// A symbol's `st_size`
    /// covers its code only; the fill belongs to no function.
    pub min_function_alignment: u32,
    /// x86-64 `-m[no-]branches-within-32B-boundaries`: function entries on
    /// 32 bytes, and no jump or fused compare-and-jump crossing or ending on
    /// a 32-byte boundary, everywhere or nowhere; unset, those of the blocks
    /// that run repeatedly under `-O` ([`Self::branch_padding`]).
    pub branches_within_32b: Option<bool>,
    /// Leave the program, the lowering and dead bodies unfreed to the process exit.
    pub freed_by_exit: bool,
    /// The executable's loading form, which a direct `Executable` emission
    /// takes from here as a link takes it from `ImageOptions::exec_form`.
    pub exec_form: ExecForm,
    /// A Mach-O image's container options, as `ImageOptions::mach_o`.
    pub mach_o: MachOImageOptions,
    /// `-fpatchable-function-entry=N,M`: the NOP area at every function
    /// entry. A function's own `patchable_function_entry` attribute
    /// replaces it.
    pub patchable_function_entry: PatchableEntry,
    /// `-pg` and its x86-64 modifiers.
    pub profiling: Profiling,
    /// The image runs in this process (`--jit`), whose code no function
    /// table describes to the unwinder (TODO #1860), so `setjmp` keeps a
    /// `longjmp` from unwinding.
    pub in_process: bool,
}

/// `-fpatchable-function-entry=N,M`: `nops` NOPs at a function's entry,
/// `before` of them ahead of the symbol. The function alignment applies
/// to the area's first byte; the symbol's size covers the NOPs after it,
/// which run ahead of the prologue and of any profiling call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PatchableEntry {
    pub nops: u32,
    pub before: u32,
}

impl PatchableEntry {
    pub const NONE: Self = Self { nops: 0, before: 0 };
}

/// `-pg`: a call to the profiling entry point in every function not
/// marked `no_instrument_function`. The modifiers are x86-64's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Profiling {
    pub enabled: bool,
    /// `-mfentry`: `call __fentry__` at the symbol, ahead of the
    /// prologue. Off, `call mcount` follows the prologue.
    pub fentry: bool,
    /// `-mrecord-mcount`: an `__mcount_loc` entry per call site.
    pub record_mcount: bool,
    /// `-mnop-mcount`: a NOP of the call's width in the call's place.
    pub nop_mcount: bool,
}

impl Profiling {
    pub const OFF: Self = Self {
        enabled: false,
        fentry: true,
        record_mcount: false,
        nop_mcount: false,
    };
}

/// A function's `-fpatchable-function-entry` NOP area: the index into
/// [`Build::func_ent_pcs`] and the area's first byte in [`Build::text`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryArea {
    pub func: usize,
    pub start: usize,
}

/// The profiling call a function takes under `-pg`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ProfileCall {
    /// `call mcount` after the prologue; off, `call __fentry__` at the
    /// symbol ahead of it.
    pub after_prologue: bool,
    /// A NOP of the call's width stands in the call's place.
    pub nop: bool,
}

impl ProfileCall {
    pub(crate) fn symbol(self) -> &'static str {
        if self.after_prologue {
            "mcount"
        } else {
            "__fentry__"
        }
    }
}

/// A function's entry sequence, resolved from the options and the
/// function's own attributes. The NOPs ahead of the symbol are the
/// emit loop's; the rest is emitted with the function.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct FunctionEntry {
    pub nops_before: u32,
    pub nops_after: u32,
    pub profile: Option<ProfileCall>,
}

impl FunctionEntry {
    pub(crate) fn of(func: &crate::c5::ir::FunctionSsa, native: &NativeOptions) -> Self {
        let (nops, before) = match func.patchable_entry {
            Some((n, m)) => (n, m),
            None => {
                let area = native.patchable_function_entry;
                (area.nops, area.before)
            }
        };
        let p = native.profiling;
        // A naked function's body is its own inline asm, with no frame
        // for `mcount` to read; the profiling call is not inserted.
        let profile = (p.enabled && !func.no_instrument && !func.is_naked).then_some(ProfileCall {
            after_prologue: !p.fentry,
            nop: p.nop_mcount,
        });
        Self {
            nops_before: before.min(nops),
            nops_after: nops - before.min(nops),
            profile,
        }
    }
}

/// Fill `code` with `nop` until `lead` more bytes end at a multiple of
/// `align`, for the gap ahead of a function entry under
/// [`NativeOptions::min_function_alignment`], `lead` the bytes the entry
/// is preceded by. `align` is a power of two and `nop.len()` divides it and
/// `lead`, so the fill is whole instructions: the gap is unreachable (the
/// preceding function returns) but decodes, which unwind-metadata
/// generators reading `.text` as an instruction stream require.
pub(crate) fn pad_to_alignment(
    code: &mut ssa::code_buf::CodeBuf,
    align: usize,
    lead: usize,
    nop: &[u8],
) {
    while !(code.len() + lead).is_multiple_of(align) {
        let at = code.len();
        code.extend_from_slice(nop);
        code.describe(at, || String::from("nop"));
    }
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

/// Widest transfer unit a byte-moving lowering may use over storage of
/// alignment `align`, capped at `max` bytes. Without `strict_align` the
/// full `max` applies: the targets fix unaligned accesses up in
/// hardware. With it, the unit is the largest power of two that both
/// divides `align` and does not exceed `max`, so every access the
/// sequence emits is naturally aligned.
pub(crate) fn access_chunk(align: u32, strict_align: bool, max: u32) -> u32 {
    debug_assert!(max.is_power_of_two());
    if !strict_align {
        return max;
    }
    pow2_align(align).min(max)
}

/// Largest power of two dividing `align` -- the only alignment a
/// non-power-of-two one guarantees (address 12 is 4-aligned, not
/// 8-aligned). Zero means nothing is guaranteed beyond a byte.
fn pow2_align(align: u32) -> u32 {
    if align == 0 {
        1
    } else {
        1u32 << align.trailing_zeros().min(31)
    }
}

/// Alignment storage that is `base`-aligned guarantees at byte offset
/// `off`: the largest power of two dividing both.
pub(crate) fn offset_align(base: u32, off: i64) -> u32 {
    let base = pow2_align(base);
    if off == 0 {
        return base;
    }
    base.min(1u32 << off.unsigned_abs().trailing_zeros().min(31))
}

/// Widest access a `width`-byte transfer at byte offset `off` into
/// storage of alignment `align` may use. Equals `width` whenever the
/// address already satisfies it, so a caller can test for narrowing
/// with `access_unit(..) < width`.
pub(crate) fn access_unit(off: u32, width: u32, align: u32, strict_align: bool) -> u32 {
    access_chunk(offset_align(align, off as i64), strict_align, width)
}

/// Offset and width of each naturally aligned access a `width`-byte
/// transfer at `off` decomposes into over storage of alignment `align`:
/// the widest power of two the bytes left hold and, under `strict_align`,
/// the alignment proven at its offset allows. A power-of-two transfer the
/// address satisfies is the single `(off, width)` access, so the unbounded
/// lowering is unchanged; any other width ends in narrower accesses rather
/// than reading past its last byte. Pieces run from least to most
/// significant byte.
pub(crate) fn access_pieces(
    off: u32,
    width: u32,
    align: u32,
    strict_align: bool,
) -> impl Iterator<Item = (u32, u32)> + Clone {
    let end = off + width;
    let mut at = off;
    core::iter::from_fn(move || {
        (at < end).then(|| {
            let fits = 1u32 << (31 - (end - at).leading_zeros());
            let w = access_chunk(offset_align(align, at as i64), strict_align, fits);
            at += w;
            (at - w, w)
        })
    })
}

/// Distinguishes "produce an executable" from "produce a
/// shared library" at the writer entry. Per format:
///
/// * **Mach-O**: `MH_EXECUTE` + `LC_MAIN` vs `MH_DYLIB` +
///   `LC_ID_DYLIB` + symbol-table N_EXT entries.
/// * **ELF**: an executable in the [`ExecForm`] the link picks vs
///   `ET_DYN` + `STB_GLOBAL` `STT_FUNC` exports in `.dynsym`.
/// * **PE**: regular console image vs `IMAGE_FILE_DLL`
///   characteristic + `IMAGE_DATA_DIRECTORY[0]` Export
///   Directory + DllMain stub.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OutputKind {
    #[default]
    Executable,
    /// Shared library: the writer emits a dylib (Mach-O), an
    /// `.so` (ELF), or a DLL (PE), exposing each
    /// [`Program::exports`] entry as an externally resolvable
    /// symbol. The program need not have a `main` function;
    /// every `#pragma export(<name>)` becomes a callable
    /// entry point.
    SharedLibrary,
    /// Relocatable native object (`.o` on ELF / Mach-O, `.obj` on
    /// PE). Each function emits with cross-TU references left
    /// as relocation entries against the unit's symbol table.
    /// Consumed by a system linker (`ld`, `lld`, `link.exe`) or by
    /// this compiler's `link_native_objects`. Locks the target at
    /// compile time -- a relocatable produced for one target can't
    /// be linked into a binary for a different one.
    Relocatable,
}

/// How an executable is loaded and entered.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ExecForm {
    /// Loaded at a base of the loader's choosing -- ELF `ET_DYN` with
    /// `R_*_RELATIVE` fixups, PE base relocations, Mach-O `MH_PIE` --
    /// and entered through the startup runtime.
    #[default]
    Pie,
    /// `-no-pie`: an ELF `ET_EXEC` loaded at its link address, so every
    /// address is final at link time; entered through the startup
    /// runtime.
    Placed,
    /// `--freestanding`: entered at the program's own entry, with no
    /// startup runtime. An ELF image is placed as [`Self::Placed`] is,
    /// since no code of its own applies load-time fixups.
    Freestanding,
}

impl ExecForm {
    /// Whether an ELF executable of this form is loaded at its link
    /// address.
    pub fn placed(self) -> bool {
        self != ExecForm::Pie
    }
}

/// `--build-id` styles: GNU ld's SHA-1, which lld also writes for `tree`,
/// and lld's `fast`, an XXH3-64. Each hashes the image with its
/// descriptor zero.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BuildId {
    #[default]
    None,
    Sha1,
    Fast,
}

impl BuildId {
    /// The style a `--build-id=` value names; `None` when none does.
    pub fn parse(style: &str) -> Option<BuildId> {
        match style {
            "none" => Some(Self::None),
            "sha1" | "tree" => Some(Self::Sha1),
            "fast" => Some(Self::Fast),
            _ => None,
        }
    }

    /// The descriptor's size in bytes.
    pub fn digest_len(self) -> usize {
        match self {
            Self::None => 0,
            Self::Sha1 => 20,
            Self::Fast => 8,
        }
    }

    /// The note's size: its 16-byte header and name, then the descriptor;
    /// nothing when no id is asked for.
    pub fn note_len(self) -> usize {
        match self {
            Self::None => 0,
            _ => 16 + self.digest_len(),
        }
    }

    /// `.note.gnu.build-id` with a zero descriptor.
    pub fn note(self) -> Vec<u8> {
        const NT_GNU_BUILD_ID: u32 = 3;
        let mut note = Vec::with_capacity(self.note_len());
        if self != Self::None {
            note.extend_from_slice(&4u32.to_le_bytes());
            note.extend_from_slice(&(self.digest_len() as u32).to_le_bytes());
            note.extend_from_slice(&NT_GNU_BUILD_ID.to_le_bytes());
            note.extend_from_slice(b"GNU\0");
            note.resize(self.note_len(), 0);
        }
        note
    }

    /// The id of `image`, whose descriptor bytes are still zero.
    #[cfg(feature = "native-emit")]
    pub(crate) fn digest(self, image: &[u8]) -> Vec<u8> {
        match self {
            Self::None => Vec::new(),
            Self::Sha1 => crate::c5::object::sha1::sha1(image).to_vec(),
            Self::Fast => crate::c5::object::xxh3::build_id_fast(image).to_vec(),
        }
    }
}

/// The link options an ELF image's container takes: `--build-id`, `-z
/// max-page-size=` (`None` keeps the target's), `-z
/// pack-relative-relocs`, `--no-apply-dynamic-relocs`, `-z execstack`, `-z
/// stack-size=` (`PT_GNU_STACK`'s `p_memsz`), `-Bsymbolic` (`DT_SYMBOLIC`
/// and `DF_SYMBOLIC`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ElfImageOptions {
    pub build_id: BuildId,
    pub max_page_size: Option<u64>,
    pub pack_relative_relocs: bool,
    pub no_apply_dynamic_relocs: bool,
    pub exec_stack: bool,
    pub stack_size: u64,
    pub symbolic: bool,
}

/// A PE image's form: `--stack` reserve and commit, link.exe's `/STACK`
/// (`None` keeps the default), and `--force-integrity`, link.exe's
/// `/INTEGRITYCHECK`, which sets `IMAGE_DLLCHARACTERISTICS_FORCE_INTEGRITY`:
/// the kernel registers a driver's process, thread and object callbacks only
/// for an image carrying it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PeImageOptions {
    pub stack: Option<(u64, u64)>,
    pub force_integrity: bool,
    /// `--guard-cf`, link.exe's `/guard:cf`: the image lists its valid
    /// indirect-call targets and claims `IMAGE_DLLCHARACTERISTICS_GUARD_CF`,
    /// so a process that requires Control Flow Guard loads it.
    pub guard_cf: bool,
}

/// Control Flow Guard's inputs from a PE link (`--guard-cf`): the merged
/// text offsets of the functions an indirect call may enter, the imports
/// whose address a reference other than a call takes, and the data slots
/// naming the symbols through which the load-config directory reads the
/// table. The image writer adds the entry point and fills the slots.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuardCfLink {
    pub targets: Vec<u64>,
    pub imports: Vec<String>,
    pub slots: Vec<GuardSlot>,
}

/// An 8-byte data slot holding `symbol + addend`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuardSlot {
    pub data_offset: u64,
    pub symbol: GuardTableSymbol,
    pub addend: i64,
}

/// The names link.exe defines for a `/guard:cf` image's load-config
/// directory (PE/COFF specification 6.11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardTableSymbol {
    /// `__guard_fids_table`: the address of the sorted RVA table.
    FidsTable,
    /// `__guard_fids_count`: its entry count.
    FidsCount,
    /// `__guard_flags`: the `IMAGE_GUARD_*` flags.
    Flags,
}

impl GuardTableSymbol {
    pub fn named(name: &str) -> Option<GuardTableSymbol> {
        match name {
            "__guard_fids_table" => Some(GuardTableSymbol::FidsTable),
            "__guard_fids_count" => Some(GuardTableSymbol::FidsCount),
            "__guard_flags" => Some(GuardTableSymbol::Flags),
            _ => None,
        }
    }
}

/// The image forms ld64 selects with `-bundle`, a Mach-O image that only
/// `dlopen` loads (`MH_BUNDLE`), and `-flat_namespace`, whose imports name
/// no library and resolve in every image loaded (no `MH_TWOLEVEL`), and
/// the SDK version `LC_BUILD_VERSION` records (`xxxx.yy.zz` in nibbles),
/// by which libSystem selects its linked-on-or-after behaviors; none
/// stamps the writer's default. `header_pad` (`-headerpad`) is the least
/// free space after the load commands, and `header_pad_max_install_names`
/// (`-headerpad_max_install_names`) reserves room for every dylib path to
/// grow to MAXPATHLEN, as `install_name_tool` rewrites them in place.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MachOImageOptions {
    pub bundle: bool,
    pub flat_namespace: bool,
    pub sdk: Option<u32>,
    /// The deployment target `LC_BUILD_VERSION` records as its minimum, in
    /// the same nibbles; none, or one before 11.0, records 11.0, the first
    /// macOS on arm64, as ld64 does.
    pub min_os: Option<u32>,
    pub header_pad: u64,
    pub header_pad_max_install_names: bool,
    /// `-stack_size`: the main thread's stack size `LC_MAIN` records;
    /// zero keeps the kernel's default.
    pub stack_size: u64,
}

impl MachOImageOptions {
    /// The size ld64's `-stack_size` takes: hexadecimal with or without
    /// `0x`, a multiple of the page, and on arm64 at most 512 MiB.
    pub fn parse_stack_size(size: &str) -> Result<u64, String> {
        let digits = size.strip_prefix("0x").unwrap_or(size);
        let n = u64::from_str_radix(digits, 16)
            .map_err(|_| format!("-stack_size `{size}` is not hexadecimal"))?;
        let page = crate::c5::layout::MACHO_PAGE_SIZE as u64;
        if n % page != 0 {
            return Err(format!(
                "-stack_size `{size}` is not a multiple of the {page:#x}-byte page"
            ));
        }
        if n > 0x2000_0000 {
            return Err(format!(
                "-stack_size `{size}` exceeds 512 MiB, the arm64 limit"
            ));
        }
        Ok(n)
    }
}

impl Default for NativeOptions {
    /// Defaults: executable output, DWARF off, optimizations off.
    fn default() -> Self {
        Self::new()
    }
}

impl NativeOptions {
    /// Whether an x86-64 instruction may carry a link-time address as a
    /// sign-extended 32-bit displacement: a relocatable LP64 object linked
    /// statically, where the kernel code model places every symbol in the
    /// top 2 GiB and the small one in the bottom 2 GiB. A position-
    /// independent link resolves no such field.
    pub(crate) fn abs32_addrs(&self, target: Target) -> bool {
        target == Target::LinuxX64
            && self.output_kind == OutputKind::Relocatable
            && !self.pic
            && !self.pic_link
            && self.elf_class == ElfClass::Elf64
    }

    /// As a toolchain builds its C library: no canary (its handler would
    /// recurse), `-pg` call, patchable entry, or `-W` row.
    pub fn for_embedded_sources(mut self) -> Self {
        self.stack_protect = StackProtect::OFF;
        self.profiling = Profiling::OFF;
        self.patchable_function_entry = PatchableEntry::NONE;
        self.diag = crate::c5::diag::Config::new();
        self
    }

    /// Convenience builder. `NativeOptions::new().with_optimize()`.
    pub const fn new() -> Self {
        Self {
            optimize: false,
            output_kind: OutputKind::Executable,
            debug_info: false,
            unwind_tables: true,
            dump_ssa: false,
            listing: false,
            verify_ssa: false,
            inline_cap: 64,
            frame_larger_than: None,
            diag: crate::c5::diag::Config::new(),
            bss_segregate: true,
            zero_init_in_bss: true,
            no_fp_regs: false,
            x86_features: crate::c5::X86Features::NONE,
            wasm_simd128: false,
            wasm_tail_call: false,
            wasm_exceptions: false,
            wasm_atomics: false,
            strict_align: false,
            jump_tables: true,
            conserve_stack: false,
            sibling_calls: true,
            omit_frame_pointer: None,
            red_zone: true,
            no_plt: false,
            unroll_loops: true,
            vectorize_loops: true,
            vectorize_slp: true,
            pic: false,
            pie: false,
            pic_link: false,
            code_model: CodeModel::Small,
            elf_class: ElfClass::Elf64,
            keep_local_labels: false,
            hardening: Hardening::NONE,
            stack_protect: StackProtect::OFF,
            fixed_regs: FixedRegs::NONE,
            min_function_alignment: 1,
            branches_within_32b: None,
            freed_by_exit: false,
            exec_form: ExecForm::Pie,
            mach_o: MachOImageOptions {
                bundle: false,
                flat_namespace: false,
                sdk: None,
                min_os: None,
                header_pad: 0,
                header_pad_max_install_names: false,
                stack_size: 0,
            },
            patchable_function_entry: PatchableEntry::NONE,
            profiling: Profiling::OFF,
            in_process: false,
        }
    }

    /// Set [`Self::inline_cap`] and return self.
    pub const fn with_inline_cap(mut self, cap: u32) -> Self {
        self.inline_cap = cap;
        self
    }

    /// Set [`Self::diag`] and return self.
    pub fn with_diag(mut self, config: crate::c5::diag::Config) -> Self {
        self.diag = config;
        self
    }

    /// Print the SSA IR + allocation for every function.
    pub const fn with_dump_ssa(mut self) -> Self {
        self.dump_ssa = true;
        self
    }

    /// Check the SSA rules after each pass, as a debug build always does.
    pub const fn with_verify_ssa(mut self) -> Self {
        self.verify_ssa = true;
        self
    }

    /// Set [`Self::optimize`] = true and return self.
    pub const fn with_optimize(mut self) -> Self {
        self.optimize = true;
        self
    }

    /// Enable or disable WebAssembly 128-bit SIMD (`-msimd128`).
    pub const fn with_wasm_simd128(mut self, on: bool) -> Self {
        self.wasm_simd128 = on;
        self
    }

    /// Enable or disable WebAssembly tail calls (`-mtail-call`).
    pub const fn with_wasm_tail_call(mut self, on: bool) -> Self {
        self.wasm_tail_call = on;
        self
    }

    /// Enable or disable WebAssembly exception handling (`-fwasm-exceptions`).
    pub const fn with_wasm_exceptions(mut self, on: bool) -> Self {
        self.wasm_exceptions = on;
        self
    }

    /// Enable or disable WebAssembly threads/atomics (`-matomics`).
    pub const fn with_wasm_atomics(mut self, on: bool) -> Self {
        self.wasm_atomics = on;
        self
    }

    /// Whether the lowering runs the optimizer: [`Self::optimize`], in a
    /// build with the `optimizer` feature.
    pub(crate) const fn optimizes(&self) -> bool {
        cfg!(feature = "optimizer") && self.optimize
    }

    pub(crate) const fn branch_padding(&self) -> BranchPadding {
        match self.branches_within_32b {
            Some(true) => BranchPadding::All,
            Some(false) => BranchPadding::Off,
            None if self.optimizes() => BranchPadding::Loops,
            None => BranchPadding::Off,
        }
    }

    /// Whether a function may keep no frame pointer: as
    /// [`Self::omit_frame_pointer`] says, else under `-O`.
    pub(crate) const fn omits_frame_pointer(&self) -> bool {
        match self.omit_frame_pointer {
            Some(on) => on,
            None => self.optimizes(),
        }
    }

    /// Set [`Self::output_kind`] = [`OutputKind::SharedLibrary`]
    /// and return self.
    pub const fn with_shared_library(mut self) -> Self {
        self.output_kind = OutputKind::SharedLibrary;
        self
    }

    /// Set [`Self::debug_info`] and return self. Pass `false`
    /// to skip DWARF emission -- the writer drops the
    /// debug sections entirely from the output image.
    pub const fn with_debug_info(mut self, on: bool) -> Self {
        self.debug_info = on;
        self
    }
}

/// Lower the program for `target`, returning the per-arch `Build`
/// without writing to any container. The emit driver goes through
/// [`lower_for_with_prebuilt`], picking its own [`LowerMode`]; this is
/// the writer tests' entry, which inspects the lowered bytes directly.
#[cfg(test)]
pub(crate) fn lower_for(
    program: &Program,
    target: Target,
    options: NativeOptions,
) -> Result<Build, C5Error> {
    lower_for_with_prebuilt(program, target, options, None, LowerMode::Full)
}

/// Lower `program` with the backend of `target`'s architecture, in a
/// build that carries what `options` asks for.
pub(crate) fn lower_arch(
    program: &Program,
    target: Target,
    options: NativeOptions,
    imports: &ResolvedImports,
    prebuilt: Option<ssa::shadow::PrebuiltSsa>,
    mode: LowerMode,
) -> Result<Build, C5Error> {
    if options.optimize && !options.optimizes() {
        return Err(C5Error::hard(
            Code::UNSUPPORTED,
            "this build of badc has no optimizer (the `optimizer` feature)",
        ));
    }
    if options.debug_info && !cfg!(feature = "debuginfo") {
        return Err(C5Error::hard(
            Code::UNSUPPORTED,
            "this build of badc writes no debug information (the `debuginfo` feature)",
        ));
    }
    if options.listing && !cfg!(feature = "listing") {
        return Err(C5Error::hard(
            Code::UNSUPPORTED,
            "this build of badc writes no assembly listing (the `listing` feature)",
        ));
    }
    match target {
        #[cfg(any(feature = "target-aarch64", target_arch = "aarch64"))]
        Target::MacOSAarch64 | Target::LinuxAarch64 | Target::WindowsAarch64 => {
            aarch64::lower(program, target, options, imports, prebuilt, mode)
        }
        #[cfg(any(feature = "target-x86_64", target_arch = "x86_64"))]
        Target::LinuxX64 | Target::WindowsX64 => {
            x86_64::lower(program, target, options, imports, prebuilt, mode)
        }
        #[allow(unreachable_patterns)]
        _ => Err(C5Error::hard(
            Code::UNSUPPORTED,
            alloc::format!(
                "this build of badc has no {} backend (the `target-{}` feature)",
                target.id_str(),
                if target.is_aarch64() {
                    "aarch64"
                } else if target.is_x86_64() {
                    "x86_64"
                } else {
                    "wasm"
                }
            ),
        )),
    }
}

/// How far a lowering runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum LowerMode {
    /// Run to completion and return the emitted image.
    Full,
    /// Stop at the post-inline data-liveness report. The caller compacts
    /// `.data` to the reported set and lowers the reported bodies against
    /// the new layout, discarding everything a backend run would have
    /// produced for the old one, so the probe does not produce it. The
    /// report is always `Some` in this mode: even a fully live program
    /// needs the repack, and the all-live set says so. Only a caller
    /// that can act on the report may ask for this mode; a stopped probe
    /// returns no image.
    DataLivenessProbe,
}

/// Write out a build's buffered `--dump-ssa` text, once the build is known
/// to be the one the caller keeps: the recompaction retry discards its
/// first build, whose dump describes a layout the object never gets.
#[cfg(feature = "std")]
pub(crate) fn emit_ssa_dump(build: &mut Build) {
    if !build.ssa_dump.is_empty() {
        eprint!("{}", core::mem::take(&mut build.ssa_dump));
    }
}

#[cfg(not(feature = "std"))]
pub(crate) fn emit_ssa_dump(build: &mut Build) {
    build.ssa_dump.clear();
}

/// Write out `--dump-ssa` text a caller kept until its build was final.
pub(crate) fn print_ssa_dump(dump: &str) {
    #[cfg(feature = "std")]
    eprint!("{dump}");
    #[cfg(not(feature = "std"))]
    let _ = dump;
}

/// `lower_for` with the SSA bodies supplied instead of walked. Used by
/// the compaction retry, whose bodies are the post-inline ones the
/// dropped-data report was derived from; the ASTs still describe the
/// pre-inline program and cannot be re-walked against the new `.data`.
pub(crate) fn lower_for_with_prebuilt(
    program: &Program,
    target: Target,
    options: NativeOptions,
    prebuilt: Option<ssa::shadow::PrebuiltSsa>,
    mode: LowerMode,
) -> Result<Build, C5Error> {
    // Prebuilt bodies replace the AST walk, so they -- not the ASTs --
    // decide which imports the object references.
    let mut imports = match &prebuilt {
        Some(p) => ResolvedImports::resolve_with(program, &p.funcs)?,
        None => ResolvedImports::resolve(program)?,
    };
    // A canary's failure branch names `__stack_chk_fail`, which only the
    // relocatable writer records a relocation for. Every path the driver
    // takes compiles to relocatable objects and links them; the single-TU
    // image writers and the JIT have no relocation to resolve, so refuse
    // rather than emit a call with a zero displacement.
    if options.stack_protect.mode != StackProtector::Off
        && options.output_kind != OutputKind::Relocatable
    {
        return Err(C5Error::hard(
            Code::UNSUPPORTED,
            alloc::format!(
                "`-fstack-protector*` needs relocatable output: the canary's              failure branch names `{STACK_CHK_FAIL_SYMBOL}`, which only a              relocatable object can relocate"
            ),
        ));
    }
    // The profiling call names `__fentry__` / `mcount` the same way.
    // TODO: the aarch64 `_mcount` form (`mov x0, x30; bl _mcount` after the
    // prologue) needs the argument registers kept across the call.
    if options.profiling.enabled {
        if options.output_kind != OutputKind::Relocatable {
            return Err(C5Error::hard(
                Code::UNSUPPORTED,
                alloc::string::String::from(
                    "`-pg` needs relocatable output: the profiling call names \
                 `__fentry__` / `mcount`, which only a relocatable object can relocate",
                ),
            ));
        }
        if target.is_aarch64() {
            return Err(C5Error::hard(
                Code::UNSUPPORTED,
                alloc::string::String::from(
                    "`-pg` is not implemented for aarch64; \
                 `-fpatchable-function-entry=` is",
                ),
            ));
        }
    }
    // The patchable-entry records are ELF sections. TODO: the PE and
    // Mach-O forms.
    if target.binary_format() != BinaryFormat::Elf
        && (options.patchable_function_entry.nops > 0
            || program
                .symbols
                .iter()
                .any(|s| s.defined_here && s.patchable_function_entry.is_some_and(|(n, _)| n > 0)))
    {
        return Err(C5Error::hard(
            Code::UNSUPPORTED,
            alloc::format!(
                "patchable function entries are not implemented for {}",
                target.binary_format().name()
            ),
        ));
    }
    let is_shared = options.output_kind == OutputKind::SharedLibrary;
    // C99 5.1.2.2.3: returning from `main` calls `exit`, which flushes
    // the streams (7.20.4.3p4). The ELF `_start` stub calls libc's `exit`
    // when an `exit` binding is in scope or the image binds the C library
    // already; an image with neither ends in `sys_exit_group` and has no
    // libc dependency.
    let exit_binding_in_scope = program
        .dylibs
        .iter()
        .flat_map(|d| d.bindings.iter())
        .any(|b| b.local_name == "exit");
    if !is_shared && matches!(target, Target::LinuxAarch64 | Target::LinuxX64) {
        if exit_binding_in_scope {
            imports.force_include_by_name("exit", program)?;
        } else if options.output_kind == OutputKind::Executable {
            imports.include_libc_exit(program);
        }
    }
    // macOS arm64 `_Thread_local`: each TLV descriptor's getter slot
    // is bound to libSystem's `__tlv_bootstrap` by dylib ordinal, so
    // the dylib list must carry libSystem even when the program calls
    // no libc function. A dylib entry needs no symbol binding in
    // scope, so this holds for sources that include no header at all;
    // relocatable objects record the list for the linker.
    if matches!(target, Target::MacOSAarch64) && program.tls_len() > 0 {
        imports.ensure_dylib("libSystem", program, target);
    }
    let mut build = lower_arch(program, target, options.clone(), &imports, prebuilt, mode)?;
    if build.stopped_at_data_liveness {
        return Ok(build);
    }
    build.imports = imports;
    if !build.seh_rows.is_empty() {
        build.imports.import_language_handler(target);
    }
    build.abi = target.abi();
    // The emitters build their per-function `Abi` from the same pair,
    // so the recorded one has to carry the mitigations too: the object
    // writer reads it to decide what the image may claim.
    build.abi.hardening = options.hardening;
    build.abi.stack_protect = options.stack_protect;
    build.data_relocs = program.data_relocs.clone();
    build.extern_data_relocs = program.extern_data_relocs.clone();
    (build.code_relocs, build.data_import_binds) =
        split_import_slots(program, &build.imports, &program.code_relocs)?;
    build.tls_data_relocs = program.tls_data_relocs.clone();
    build.tls_extern_data_relocs = program.tls_extern_data_relocs.clone();
    (build.tls_code_relocs, build.tls_data_import_binds) =
        split_import_slots(program, &build.imports, &program.tls_code_relocs)?;
    if options.output_kind != OutputKind::Relocatable {
        bind_code_reloc_aliases(program, &mut build.code_relocs);
        bind_code_reloc_aliases(program, &mut build.tls_code_relocs);
    }
    build.exports = program.exports.clone();
    build.output_kind = options.output_kind;
    build.dllmain_pc = program.dllmain_pc;
    build.debug_info = cfg!(feature = "debuginfo") && options.debug_info;
    build.unwind_tables = options.unwind_tables;
    Ok(build)
}

/// Assemble a file-scope inline-asm named section's instructions to bytes for
/// `target`, replacing each `Code` item with `CodeBytes`. The compile-time
/// validation and the object emission both run this so an instruction is
/// diagnosed and encoded the same way; the warnings are the validation's to
/// report.
pub(crate) fn encode_file_asm_section_code(
    blocks: &mut [crate::c5::asm::AsmSectionBlock],
    target: Target,
    class: ElfClass,
) -> Result<Vec<crate::c5::asm::AsmError>, crate::c5::asm::AsmErrors> {
    match target {
        Target::LinuxX64 | Target::WindowsX64 => {
            x86_64::emit::encode_x86_file_asm_section_code(blocks, class)
        }
        Target::MacOSAarch64 | Target::LinuxAarch64 | Target::WindowsAarch64 => {
            aarch64::emit::encode_a64_file_asm_section_code(blocks, target.binary_format())
                .map(|()| Vec::new())
        }
        Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => {
            Err(crate::c5::asm::AsmErrors::at(
                0,
                alloc::string::String::from("file-scope assembly is not supported for WebAssembly"),
            ))
        }
    }
}

/// Decides which direct-branch fixups must become by-name call
/// relocations because the callee is resolved at link time rather than
/// at emit time. Three reasons:
///
/// * The call site and the callee live in different object sections
///   (`__attribute__((section("name")))`). Sections are placed
///   independently at link time, so a relocatable object cannot bake a
///   relative displacement across them.
/// * The callee is `__attribute__((weak))`. A strong definition in a
///   sibling unit overrides it (ELF STB_WEAK), so the call must name
///   the symbol and let the linker pick the winner.
/// * The callee is interposable under [`Program::interposable_refs`]:
///   whether another component preempts it is the link's to decide.
///
/// Empty (never matches) for non-relocatable output, which has no link
/// step to defer to.
pub(crate) struct RelocCalleeCtx {
    /// (native start offset, per-func section id), ascending by start.
    starts: alloc::vec::Vec<(usize, u32)>,
    /// Function `ent_pc` -> (section id, name index).
    by_pc: alloc::collections::BTreeMap<usize, (u32, usize)>,
    /// Function names, indexed by the map above.
    names: alloc::vec::Vec<String>,
    /// `ent_pc` of every function defined here with weak linkage.
    weak: alloc::collections::BTreeSet<usize>,
    /// `ent_pc` of every interposable function defined here, under
    /// [`Program::interposable_refs`]: the link decides whether another
    /// component preempts it.
    interposable: alloc::collections::BTreeSet<usize>,
}

impl RelocCalleeCtx {
    /// The callee's name when the branch at `site_off` targeting
    /// function `target_pc` must go through a relocation; `None` when
    /// the branch resolves in place.
    pub(crate) fn reloc_callee(&self, site_off: usize, target_pc: usize) -> Option<&str> {
        let &(callee_sec, name_idx) = self.by_pc.get(&target_pc)?;
        if !self.weak.contains(&target_pc) && !self.interposable.contains(&target_pc) {
            let i = self.starts.partition_point(|&(s, _)| s <= site_off);
            let site_sec = if i == 0 { 0 } else { self.starts[i - 1].1 };
            if site_sec == callee_sec {
                return None;
            }
        }
        Some(self.names[name_idx].as_str())
    }

    /// The weak definition at `target_pc`, which a reference names as a call does.
    pub(crate) fn weak_target(&self, target_pc: usize) -> Option<&str> {
        let &(_, name_idx) = self.by_pc.get(&target_pc)?;
        self.weak
            .contains(&target_pc)
            .then(|| self.names[name_idx].as_str())
    }

    /// The interposable definition at `target_pc`, whose address a reference
    /// takes as it takes an undefined function's.
    pub(crate) fn interposable_target(&self, target_pc: usize) -> Option<&str> {
        let &(_, name_idx) = self.by_pc.get(&target_pc)?;
        self.interposable
            .contains(&target_pc)
            .then(|| self.names[name_idx].as_str())
    }
}

/// What [`reloc_callee_ctx`] reads of a function once its body is emitted
/// and dropped.
pub(crate) struct EmittedFunction {
    pub(crate) name: String,
    pub(crate) section: Option<String>,
    pub(crate) ent_pc: usize,
}

/// Build the [`RelocCalleeCtx`] for the just-emitted function layout.
/// `funcs` is the emission order; `pc_to_native` maps each `ent_pc` to
/// its native start offset.
pub(crate) fn reloc_callee_ctx(
    program: &Program,
    funcs: &[EmittedFunction],
    pc_to_native: &[usize],
    output_kind: OutputKind,
) -> RelocCalleeCtx {
    use crate::c5::token::Token;
    let empty = RelocCalleeCtx {
        starts: alloc::vec::Vec::new(),
        by_pc: alloc::collections::BTreeMap::new(),
        names: alloc::vec::Vec::new(),
        weak: alloc::collections::BTreeSet::new(),
        interposable: alloc::collections::BTreeSet::new(),
    };
    if output_kind != OutputKind::Relocatable {
        return empty;
    }
    let defined_funcs = || {
        program
            .symbols
            .iter()
            .filter(|s| s.class == Token::Fun as i64 && s.defined_here)
    };
    let section_of: alloc::collections::BTreeMap<&str, &str> = defined_funcs()
        .filter(|s| s.section_name.is_some())
        .map(|s| (s.def_link_name(), s.section_name.as_deref().unwrap_or("")))
        .collect();
    let weak_names: alloc::collections::BTreeSet<&str> = defined_funcs()
        .filter(|s| s.is_weak)
        .map(|s| s.def_link_name())
        .collect();
    let interposable_names: alloc::collections::BTreeSet<&str> = defined_funcs()
        .filter(|s| program.interposable_refs && s.is_interposable_definition())
        .map(|s| s.def_link_name())
        .collect();
    if section_of.is_empty() && weak_names.is_empty() && interposable_names.is_empty() {
        return empty;
    }
    // Intern the section names; id 0 is the default section.
    let mut sec_ids: alloc::collections::BTreeMap<&str, u32> = alloc::collections::BTreeMap::new();
    let mut ctx = empty;
    for f in funcs {
        // A funclet, which no symbol names, carries its function's section.
        let sec = match section_of
            .get(f.name.as_str())
            .copied()
            .or(f.section.as_deref())
        {
            Some(name) => {
                let next = sec_ids.len() as u32 + 1;
                *sec_ids.entry(name).or_insert(next)
            }
            None => 0,
        };
        let Some(&start) = pc_to_native.get(f.ent_pc) else {
            continue;
        };
        let name_idx = ctx.names.len();
        if weak_names.contains(f.name.as_str()) {
            ctx.weak.insert(f.ent_pc);
        }
        if interposable_names.contains(f.name.as_str()) {
            ctx.interposable.insert(f.ent_pc);
        }
        ctx.names.push(f.name.clone());
        ctx.by_pc.insert(f.ent_pc, (sec, name_idx));
        ctx.starts.push((start, sec));
    }
    ctx.starts.sort_unstable();
    ctx
}

/// `relocs` without the slots naming a C-library function the loader
/// binds, and those slots' import bindings, so every slot naming one holds
/// the import's own address (C99 6.5.9p6).
pub(crate) fn split_import_slots(
    program: &Program,
    imports: &ResolvedImports,
    relocs: &[crate::c5::program::CodeReloc],
) -> Result<(Vec<crate::c5::program::CodeReloc>, Vec<DataImportBind>), C5Error> {
    let mut kept = Vec::with_capacity(relocs.len());
    let mut binds = Vec::new();
    for r in relocs {
        let Some(binding) = program.bound_trampoline(r.target_ent_pc) else {
            kept.push(*r);
            continue;
        };
        let import = (imports.imports.iter())
            .position(|i| i.binding_idx == binding)
            .ok_or_else(|| {
                C5Error::internal(alloc::format!(
                    "a data slot names libc binding {binding}, which no import resolves"
                ))
            })?;
        binds.push(DataImportBind {
            data_offset: r.data_offset,
            import,
            addend: r.addend,
        });
    }
    Ok((kept, binds))
}

/// Bind data-slot function addresses carrying an import placeholder a
/// function alias of this unit resolves; see
/// [`ssa::shadow::alias_import_bindings`]. Final-image outputs only --
/// a relocatable object emits the by-name relocation instead.
pub(crate) fn bind_code_reloc_aliases(
    program: &Program,
    code_relocs: &mut [crate::c5::program::CodeReloc],
) {
    let map = ssa::shadow::alias_import_bindings(program);
    if map.is_empty() {
        return;
    }
    for r in code_relocs {
        if let Some(&t) = map.get(&(r.target_ent_pc as usize)) {
            r.target_ent_pc = t as u64;
        }
    }
}

/// Bind each final-image slot naming what the unit's C does not define as a
/// link does (C99 6.7.8p4): to the definition `defs` holds, else to what
/// `import` binds; an undefined weak name holds 0 plus the offset under
/// `weak_is_zero`, and is undefined otherwise (ld64).
pub(crate) fn bind_named_slots(
    program: &Program,
    build: &mut Build,
    defs: &UnitDefs,
    weak_is_zero: bool,
    import: &mut dyn FnMut(&mut Build, &program::ExternDataReloc) -> Result<bool, C5Error>,
) -> Result<(), C5Error> {
    use crate::c5::token::Token;
    let weak = |name: &str, function: bool| {
        (program.symbols.iter()).any(|s| {
            s.is_weak
                && s.link_name() == name
                && if function {
                    s.is_fun_entity()
                } else {
                    s.class == Token::Glo as i64
                }
        })
    };
    let undefined = |name: &str| {
        C5Error::hard(
            Code::UNDEFINED_SYMBOL,
            format!("undefined reference to `{name}`"),
        )
    };
    for r in core::mem::take(&mut build.extern_data_relocs) {
        let at = r.data_offset as usize;
        match defs.get(r.symbol_name.as_str()) {
            Some(&UnitDef::Data(off)) => build.data_relocs.push(program::DataReloc {
                data_offset: r.data_offset,
                target_offset: off.wrapping_add_signed(r.addend),
                target_anchor: off,
                target_sym: None,
            }),
            Some(&UnitDef::Text(off)) => build.label_relocs.push(LabelReloc {
                data_offset: r.data_offset,
                text_offset: (off as u64).wrapping_add_signed(r.addend),
            }),
            None if import(build, &r)? => {}
            None if weak_is_zero && weak(&r.symbol_name, false) => {
                let slot = build.data.get_mut(at..at + 8).ok_or_else(|| {
                    C5Error::internal(format!("extern data slot {at:#x} past its image"))
                })?;
                slot.copy_from_slice(&r.addend.to_le_bytes());
            }
            None => return Err(undefined(&r.symbol_name)),
        }
    }
    let names: alloc::collections::BTreeMap<u64, &str> = (program.extern_function_imports.iter())
        .map(|(pc, name)| (*pc as u64, name.as_str()))
        .collect();
    if names.is_empty() {
        return Ok(());
    }
    let label_of = |name: &str| match defs.get(name) {
        Some(&UnitDef::Text(off)) => Some(off as u64),
        _ => None,
    };
    for tls in [false, true] {
        let relocs = if tls {
            core::mem::take(&mut build.tls_code_relocs)
        } else {
            core::mem::take(&mut build.code_relocs)
        };
        let mut kept = Vec::with_capacity(relocs.len());
        for r in relocs {
            let Some(&name) = names.get(&r.target_ent_pc) else {
                kept.push(r);
                continue;
            };
            let at = r.data_offset as usize;
            let slot = || program::ExternDataReloc {
                data_offset: r.data_offset,
                symbol_name: name.into(),
                addend: r.addend,
            };
            match label_of(name) {
                Some(off) if !tls => build.label_relocs.push(LabelReloc {
                    data_offset: r.data_offset,
                    text_offset: off.wrapping_add_signed(r.addend),
                }),
                None if !tls && import(build, &slot())? => {}
                Some(_) => {
                    return Err(C5Error::hard(
                        Code::UNSUPPORTED,
                        format!(
                            "a `_Thread_local` initializer naming the assembler label `{name}` \
                             cannot be resolved in a single-file image; compile with `-c` and link"
                        ),
                    ));
                }
                None if weak_is_zero && weak(name, true) => {
                    let image = if tls {
                        &mut build.tls_data
                    } else {
                        &mut build.data
                    };
                    let slot = image.get_mut(at..at + 8).ok_or_else(|| {
                        C5Error::internal(format!("code reloc slot {at:#x} past its image"))
                    })?;
                    slot.copy_from_slice(&r.addend.to_le_bytes());
                }
                None => return Err(undefined(name)),
            }
        }
        if tls {
            build.tls_code_relocs = kept;
        } else {
            build.code_relocs = kept;
        }
    }
    Ok(())
}

/// Per-target ABI knobs that affect lowering, not just the final
/// Architecture flavor the lowering pass picks. Mirrors
/// [`Machine`] but lives next to [`Abi`] so the per-target table
/// can carry it directly without an extra cross-reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Arch {
    Aarch64,
    X86_64,
    Wasm32,
    Wasm64,
}

/// Per-target ABI description. Replaces the old free-form
/// `TargetOptions { variadic_on_stack, win64_abi }` with an
/// explicit catalog of every choice the lowering pass has to
/// make: which registers carry integer arguments, how much
/// shadow space the caller reserves, whether variadic calls go
/// through the macOS-flavoured stack-packing path, and whether
/// the System V `xor eax, eax` (zero XMM count) pre-call
/// instruction is required.
///
/// Each native backend reads only the fields it needs; adding a
/// target is one new row in [`Target::abi`]. Register lists are
/// raw `u8` codes (the same encoding `aarch64::Reg` /
/// `x86_64::Reg` use) so a single `Abi` struct can describe
/// both arches without a big sum type at the use site -- the
/// per-arch lowering wraps the bytes in its own `Reg`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Abi {
    /// Arch the lowering should produce instructions for. The
    /// `lower_for` dispatch already keys on this, but having it
    /// inside `Abi` lets ABI-aware helpers (entry stubs, fixup
    /// patchers) carry one struct around rather than two.
    #[allow(dead_code)]
    pub arch: Arch,
    /// Any args past the slice spill to the native stack at
    /// `[rsp + shadow_space + (i - regs.len()) * 8]`.
    ///
    /// AAPCS64 (Linux/macOS/Windows on aarch64): x0..x7.
    /// SysV x86_64: rdi, rsi, rdx, rcx, r8, r9.
    /// Win64 x86_64: rcx, rdx, r8, r9.
    pub int_arg_regs: &'static [u8],
    /// Bytes of caller-reserved "shadow space" at the start of
    /// the outgoing-args area. Win64 reserves 32 (4 register
    /// args' worth) so the callee may spill them to known
    /// offsets; SysV / AAPCS64 reserve none.
    pub shadow_space: u32,
    /// Variadic calls follow a non-register-only ABI on macOS
    /// arm64: variadic args spill to the native stack with
    /// 8-byte spacing rather than going through `int_arg_regs`.
    /// The lowering pre-allocates a scratch region before the
    /// call and packs args there. Linux AAPCS64 and SysV both
    /// pass variadic args identically to fixed args, so this
    /// flag is unset for them.
    pub variadic_on_stack: bool,
    /// Windows variadic ABI passes variadic args through the
    /// integer arg registers + the host stack, never through the
    /// FP arg registers. Microsoft's `va_arg(double)` reads the
    /// raw 8-byte bit pattern from the integer side (`__gr_top`
    /// on Aarch64, the saved-int area on x64), so an AAPCS64-
    /// or SysV-style FP-reg placement causes msvcrt's printf to
    /// see denormal garbage. Mutually exclusive with
    /// `variadic_on_stack` (Apple's all-stack flavor).
    pub variadic_int_only: bool,
    /// Win64 places each arg in the register at its argument
    /// position (arg 0 -> `int_arg_regs[0]` / xmm0, arg 1 ->
    /// `int_arg_regs[1]` / xmm1, ...) -- the type of arg 1 doesn't
    /// shift arg 2's register. SysV / AAPCS64 instead advance
    /// independent int and FP counters, so an FP arg in the
    /// middle of an int sequence doesn't burn an int reg slot.
    pub position_indexed_args: bool,
    /// AAPCS64 C.10: an argument with 16-byte alignment starts at an even
    /// general register. The Apple arm64 convention lets it start at an odd one.
    pub pair_align16_gprs: bool,
    /// Apple arm64: a named stack argument, and a homogeneous floating-point
    /// aggregate, takes its own size at its own alignment rather than a
    /// multiple of 8 bytes; the variadic part starts at the next multiple
    /// of 8 and takes 8-byte slots.
    pub packed_stack_args: bool,
    /// A composite argument is placed by its natural alignment (AAPCS64 B.6, C.14),
    /// which leaves out an `aligned(N)` on the aggregate itself.
    pub natural_composite_align: bool,
    /// SysV x86_64 requires `%al` to hold the count of XMM
    /// regs used at every variadic call site.
    pub variadic_zero_xmm_count: bool,
    /// Compiler-generated code must not touch the floating-point / SIMD
    /// register file. A freestanding x86_64 environment runs without
    /// CR4.OSFXSR, where any XMM access is #UD, and its callers do not
    /// maintain the System V `al` XMM-count convention; a freestanding
    /// aarch64 environment runs with CPACR_EL1.FPEN trapping, where any
    /// FP/SIMD access raises a synchronous exception. The variadic callee
    /// prologue skips the FP half of the register save area and
    /// `va_start` marks the FP area exhausted, so `va_arg` walks the
    /// general area then the overflow stack; the x86_64 zero fill keeps to
    /// integer stores and the aarch64 population count to the
    /// general-register sequence. A floating-point copy moves through a
    /// general register and any other floating-point value is refused
    /// (`passes::general_regs`).
    /// Per-run (from [`NativeOptions::no_fp_regs`]), not a `Target::abi`
    /// row property.
    pub no_fp_regs: bool,
    /// Every compiler-generated memory access must be naturally aligned
    /// for its width. Per-run (from [`NativeOptions::strict_align`]), not
    /// a `Target::abi` row property; see [`access_chunk`].
    pub strict_align: bool,
    /// Speculative-execution mitigations the emitters must honor.
    /// Per-run (from [`NativeOptions::hardening`]), not a `Target::abi`
    /// row property; see [`Hardening`].
    pub hardening: Hardening,
    /// Stack-canary configuration. Per-run (from
    /// [`NativeOptions::stack_protect`]), not a `Target::abi` row
    /// property; see [`StackProtect`].
    pub stack_protect: StackProtect,
    /// A frame in every function, for `-pg`'s `mcount` form: the callee
    /// reads the return address through rbp.
    pub mcount_frame: bool,
    /// A call whose result the function returns unchanged may become a
    /// jump. Per-run (from [`NativeOptions::sibling_calls`]).
    pub sibling_calls: bool,
    /// Code may store below rsp: the target grants a red zone, which
    /// Win64 does not, and [`NativeOptions::red_zone`] leaves it.
    pub red_zone: bool,
    /// Registers the emitters may not pick as scratch or inline-asm
    /// operands. Per-run (from [`NativeOptions::fixed_regs`]).
    pub fixed_regs: FixedRegs,
}

impl Abi {
    /// True when variadic c5 callees use the System V AMD64 host
    /// variadic ABI (Linux x86_64): the named and variadic arguments
    /// ride the standard integer + FP argument-register banks
    /// (System V AMD64 3.2.3) and the callee spills a register save
    /// area (3.5.7). System V is the x86_64 target with no shadow
    /// space, no by-position argument placement, and the `al`
    /// XMM-count convention; this distinguishes it from Win64
    /// (`position_indexed_args`, shadow space, no `al`) and from
    /// the aarch64 targets. The caller passes the real `fp_arg_mask`
    /// for such a callee so floating-point varargs land in xmm0..xmm7.
    pub(crate) fn sysv_host_variadic(self) -> bool {
        matches!(self.arch, Arch::X86_64)
            && self.shadow_space == 0
            && !self.position_indexed_args
            && self.variadic_zero_xmm_count
    }

    /// True when variadic c5 callees use the AAPCS64 host variadic ABI
    /// (Linux aarch64): the named and variadic arguments ride the
    /// standard integer + FP argument-register banks (AAPCS64 6.4.1)
    /// and the callee spills a general / vector register save area
    /// (AAPCS64 Appendix B). Among the aarch64 targets macOS sets
    /// `variadic_on_stack` (named in registers, variadic tail on the
    /// stack) and Windows sets `variadic_int_only` (one integer bank);
    /// the plain AAPCS64 target sets neither, so this gate selects
    /// Linux aarch64 alone. The caller passes the real `fp_arg_mask`
    /// for such a callee so floating-point varargs land in d0..d7.
    pub(crate) fn aarch64_host_variadic(self) -> bool {
        matches!(self.arch, Arch::Aarch64) && !self.variadic_on_stack && !self.variadic_int_only
    }

    /// True when a variadic callee follows the Microsoft ARM64 convention:
    /// named and variadic arguments alike ride x0..x7 then the stack, a
    /// floating-point one as its bits, a composite as if no SIMD and
    /// floating-point register existed.
    pub(crate) fn win_arm64_variadic(self) -> bool {
        matches!(self.arch, Arch::Aarch64) && self.variadic_int_only
    }

    /// True when the thread's stack bounds are the TEB's `NT_TIB`
    /// `StackBase` and `StackLimit`, which stack probes and unwinding check
    /// the stack pointer against: the Windows targets, the ones with a
    /// Win64 shadow space or the Microsoft ARM64 variadic convention.
    pub(crate) fn teb_stack_bounds(self) -> bool {
        self.shadow_space > 0 || self.win_arm64_variadic()
    }
}

impl Default for Abi {
    /// Picks `MacOSAarch64`'s row. Only the
    /// `#[derive(Default)]` on `Build` reaches this path; real
    /// call sites resolve through `Target::abi`. The choice of
    /// macOS-aarch64 mirrors `Target::default_target` on the
    /// macOS host (and is harmless on others, since
    /// `Build::default` outputs are never used by writers).
    fn default() -> Self {
        Target::MacOSAarch64.abi()
    }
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub(crate) enum CallConv {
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

impl Target {
    /// The target whose ABI row `conv` selects. Off x86_64 both
    /// attributes are inert, so the row stays this target's own; on
    /// x86_64 the two conventions are the two x86_64 targets' rows,
    /// which differ in exactly the argument placement, shadow space,
    /// variadic dialect and callee-saved register set the attributes
    /// choose. Only the ABI-shaped queries -- [`Self::abi`], the
    /// allocator's register banks, the callee-saved FP predicate --
    /// take the substituted row; nothing about the object format,
    /// relocation shapes or type widths changes.
    pub(crate) fn abi_row(self, conv: CallConv) -> Target {
        match (self, conv) {
            (Target::LinuxX64 | Target::WindowsX64, CallConv::Ms) => Target::WindowsX64,
            (Target::LinuxX64 | Target::WindowsX64, CallConv::SysV) => Target::LinuxX64,
            _ => self,
        }
    }

    /// [`Self::abi`] for a function or call site following `conv`.
    pub(crate) fn abi_for(self, conv: CallConv) -> Abi {
        self.abi_row(conv).abi()
    }

    /// ABI description for this target. Used by both the
    /// lowering pass and the entry-stub builders. Kept as a
    /// match against `Target` so adding a target is one row
    /// here.
    pub(crate) fn abi(self) -> Abi {
        // Register-number constants for the per-arch register
        // banks. These match `aarch64::Reg::X0`..`X7` and
        // `x86_64::Reg::RAX`..`R15`; spelled out as raw bytes
        // so this table compiles without depending on either
        // per-arch module.
        const X86_RAX: u8 = 0;
        const X86_RCX: u8 = 1;
        const X86_RDX: u8 = 2;
        const X86_RSI: u8 = 6;
        const X86_RDI: u8 = 7;
        const X86_R8: u8 = 8;
        const X86_R9: u8 = 9;
        let _ = X86_RAX; // intentional: kept for symmetry / future use
        const AARCH64_INT_ARGS: &[u8] = &[0, 1, 2, 3, 4, 5, 6, 7];
        const SYSV_INT_ARGS: &[u8] = &[X86_RDI, X86_RSI, X86_RDX, X86_RCX, X86_R8, X86_R9];
        const WIN64_INT_ARGS: &[u8] = &[X86_RCX, X86_RDX, X86_R8, X86_R9];

        match self {
            Target::MacOSAarch64 => Abi {
                arch: Arch::Aarch64,
                int_arg_regs: AARCH64_INT_ARGS,
                shadow_space: 0,
                variadic_on_stack: true,
                variadic_int_only: false,
                position_indexed_args: false,
                pair_align16_gprs: false,
                packed_stack_args: true,
                natural_composite_align: false,
                variadic_zero_xmm_count: false,
                no_fp_regs: false,
                strict_align: false,
                hardening: Hardening::NONE,
                stack_protect: StackProtect::OFF,
                mcount_frame: false,
                red_zone: true,
                sibling_calls: true,
                fixed_regs: FixedRegs::NONE,
            },
            Target::LinuxAarch64 => Abi {
                arch: Arch::Aarch64,
                int_arg_regs: AARCH64_INT_ARGS,
                shadow_space: 0,
                variadic_on_stack: false,
                variadic_int_only: false,
                position_indexed_args: false,
                pair_align16_gprs: true,
                packed_stack_args: false,
                natural_composite_align: true,
                variadic_zero_xmm_count: false,
                no_fp_regs: false,
                strict_align: false,
                hardening: Hardening::NONE,
                stack_protect: StackProtect::OFF,
                mcount_frame: false,
                red_zone: true,
                sibling_calls: true,
                fixed_regs: FixedRegs::NONE,
            },
            Target::LinuxX64 => Abi {
                arch: Arch::X86_64,
                int_arg_regs: SYSV_INT_ARGS,
                shadow_space: 0,
                variadic_on_stack: false,
                variadic_int_only: false,
                position_indexed_args: false,
                pair_align16_gprs: false,
                packed_stack_args: false,
                natural_composite_align: false,
                variadic_zero_xmm_count: true,
                no_fp_regs: false,
                strict_align: false,
                hardening: Hardening::NONE,
                stack_protect: StackProtect::OFF,
                mcount_frame: false,
                red_zone: true,
                sibling_calls: true,
                fixed_regs: FixedRegs::NONE,
            },
            Target::WindowsX64 => Abi {
                arch: Arch::X86_64,
                int_arg_regs: WIN64_INT_ARGS,
                shadow_space: 32,
                variadic_on_stack: false,
                variadic_int_only: true,
                position_indexed_args: true,
                pair_align16_gprs: false,
                packed_stack_args: false,
                natural_composite_align: false,
                variadic_zero_xmm_count: false,
                no_fp_regs: false,
                strict_align: false,
                hardening: Hardening::NONE,
                stack_protect: StackProtect::OFF,
                mcount_frame: false,
                red_zone: false,
                sibling_calls: true,
                fixed_regs: FixedRegs::NONE,
            },
            Target::WindowsAarch64 => Abi {
                arch: Arch::Aarch64,
                int_arg_regs: AARCH64_INT_ARGS,
                shadow_space: 0,
                variadic_on_stack: false,
                variadic_int_only: true,
                position_indexed_args: false,
                pair_align16_gprs: true,
                packed_stack_args: false,
                natural_composite_align: false,
                variadic_zero_xmm_count: false,
                no_fp_regs: false,
                strict_align: false,
                hardening: Hardening::NONE,
                stack_protect: StackProtect::OFF,
                mcount_frame: false,
                red_zone: true,
                sibling_calls: true,
                fixed_regs: FixedRegs::NONE,
            },
            Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => Abi {
                arch: if self.is_wasm64() {
                    Arch::Wasm64
                } else {
                    Arch::Wasm32
                },
                int_arg_regs: &[],
                shadow_space: 0,
                variadic_on_stack: true,
                variadic_int_only: false,
                position_indexed_args: false,
                pair_align16_gprs: false,
                packed_stack_args: false,
                natural_composite_align: false,
                variadic_zero_xmm_count: false,
                no_fp_regs: false,
                strict_align: false,
                hardening: Hardening::NONE,
                stack_protect: StackProtect::OFF,
                mcount_frame: false,
                red_zone: false,
                sibling_calls: false,
                fixed_regs: FixedRegs::NONE,
            },
        }
    }

    /// Width of `long` for this target, in bytes. LP64 (Linux,
    /// macOS) -- 8 bytes; LLP64 (Windows) and ILP32 (Wasm32) -- 4 bytes.
    /// Mirrors what `Compiler::size_of_type` returns for `Ty::Long`;
    /// hoisted onto `Target` so the codegen-side helpers can ask
    /// without dragging in the parser's type table.
    pub(crate) fn long_width_bytes(self) -> usize {
        match self {
            Target::WindowsX64 | Target::WindowsAarch64 | Target::Wasm32 | Target::Wasm32Wasi => 4,
            Target::MacOSAarch64
            | Target::LinuxAarch64
            | Target::LinuxX64
            | Target::Wasm64
            | Target::Wasm64Wasi => 8,
        }
    }
}

#[cfg(test)]
mod access_bound_tests {
    use super::{access_pieces, access_unit, offset_align};

    #[test]
    fn pieces_cover_the_transfer_at_the_proven_alignment() {
        let pieces = |off, width, align| -> alloc::vec::Vec<(u32, u32)> {
            access_pieces(off, width, align, true).collect()
        };
        assert_eq!(pieces(0, 8, 8), alloc::vec![(0, 8)]);
        assert_eq!(pieces(0, 8, 4), alloc::vec![(0, 4), (4, 4)]);
        assert_eq!(
            pieces(8, 8, 2),
            alloc::vec![(8, 2), (10, 2), (12, 2), (14, 2)]
        );
        assert_eq!(pieces(4, 4, 8), alloc::vec![(4, 4)]);
        // An 8-aligned base advanced by 4 guarantees only 4.
        assert_eq!(pieces(4, 8, 8).len(), 2);
        // A non-power-of-two alignment guarantees the power of two below.
        assert_eq!(access_unit(0, 8, 12, true), 4);
        // Without the flag the transfer stays whole whatever the offset.
        assert_eq!(
            access_pieces(1, 8, 1, false).collect::<alloc::vec::Vec<_>>(),
            alloc::vec![(1, 8)]
        );
        assert_eq!(offset_align(8, 0), 8);
        assert_eq!(offset_align(8, 12), 4);
        assert_eq!(offset_align(1, 8), 1);
        // A width no power of two ends in narrower accesses.
        let loose = |off, width| -> alloc::vec::Vec<(u32, u32)> {
            access_pieces(off, width, 8, false).collect()
        };
        assert_eq!(loose(0, 3), alloc::vec![(0, 2), (2, 1)]);
        assert_eq!(loose(8, 7), alloc::vec![(8, 4), (12, 2), (14, 1)]);
        assert_eq!(pieces(0, 6, 2), alloc::vec![(0, 2), (2, 2), (4, 2)]);
        assert_eq!(pieces(0, 6, 4), alloc::vec![(0, 4), (4, 2)]);
    }
}

#[cfg(test)]
mod abi_plan_tests {
    use super::abi_classify::{AggClass, RegClass};
    use super::{
        ArgAgg, ArgPlacement, CallPlan, ClassReg, Target, plan_call_args_aggs, plan_mirrored_call,
    };
    use crate::c5::ir::{ArgWidths, FpMask};

    // A register-passed aggregate that spills must exhaust the correct
    // register file: nothing on System V (only the aggregate goes to
    // memory), the matching file on AAPCS64 (NGRN for a GP composite,
    // NSRN for an HFA). Earlier code unconditionally pinned the integer
    // file, stranding trailing scalars at the FFI boundary.
    #[test]
    fn sysv_spilled_aggregate_keeps_int_reg_for_trailing_scalar() {
        let abi = Target::LinuxX64.abi();
        let gp = ArgAgg {
            class: AggClass::Regs(alloc::vec![RegClass::Integer, RegClass::Integer]),
            size: 16,
            align: 8,
            arg_align: 8,
            int32: false,
        };
        // five int scalars, a 2-eightbyte GP aggregate that can't fit the
        // one remaining int reg, then one int scalar.
        let aggs = [None, None, None, None, None, Some(gp), None];
        let plan = plan_call_args_aggs(
            7,
            7,
            &FpMask::EMPTY,
            abi,
            &aggs,
            false,
            ArgWidths::default(),
        );
        assert!(matches!(
            plan.placements[5],
            ArgPlacement::StructStack { .. }
        ));
        assert_eq!(
            plan.placements[6],
            ArgPlacement::IntReg(abi.int_arg_regs[5])
        );
    }

    #[test]
    fn aapcs64_spilled_hfa_exhausts_fp_not_int_file() {
        let abi = Target::LinuxAarch64.abi();
        let hfa = ArgAgg {
            class: AggClass::Regs(alloc::vec![RegClass::Sse; 4]),
            size: 16,
            align: 4,
            arg_align: 4,
            int32: false,
        };
        // five FP scalars, a 4-float HFA that can't fit the remaining FP
        // regs, then one int scalar that the integer file must still hold.
        let aggs = [None, None, None, None, None, Some(hfa), None];
        let plan = plan_call_args_aggs(
            7,
            7,
            &FpMask::from_bits(0b1_1111),
            abi,
            &aggs,
            false,
            ArgWidths::default(),
        );
        assert!(matches!(
            plan.placements[5],
            ArgPlacement::StructStack { .. }
        ));
        assert_eq!(
            plan.placements[6],
            ArgPlacement::IntReg(abi.int_arg_regs[0])
        );
    }

    /// AAPCS64 6.8.2 places a named SVE vector in z[NSRN], the count the
    /// floating-point arguments advance too, and a named predicate in
    /// p[NPRN] while p0-p3 last; any other passes as the address of the
    /// caller's copy, an integer argument, in x[NGRN] or on the stack.
    #[test]
    fn sve_arguments_take_z_and_p_registers_then_pass_by_reference() {
        let abi = Target::LinuxAarch64.abi();
        let (z, p) = (Some(ArgAgg::scalable(false)), Some(ArgAgg::scalable(true)));
        // double, z, p, int, double, z, p, p, p, p (fifth predicate by reference)
        let aggs = [
            None,
            z.clone(),
            p.clone(),
            None,
            None,
            z.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
        ];
        let plan = plan_call_args_aggs(
            10,
            10,
            &FpMask::from_bits(0b1_0001),
            abi,
            &aggs,
            false,
            ArgWidths::default(),
        );
        use ArgPlacement::{FpReg, IntReg, PredReg};
        assert_eq!(
            plan.placements,
            [
                FpReg(0),
                FpReg(1),
                PredReg(0),
                IntReg(0),
                FpReg(2),
                FpReg(3),
                PredReg(1),
                PredReg(2),
                PredReg(3),
                IntReg(1)
            ]
        );
        // Nine vectors: the ninth by reference; past x7 its address is on
        // the stack; an unnamed vector goes by reference as well.
        let mut aggs = alloc::vec![z.clone(); 9];
        aggs.extend(alloc::vec![None; 7]);
        aggs.extend([z.clone(), z.clone()]);
        let plan = plan_call_args_aggs(
            18,
            17,
            &FpMask::EMPTY,
            abi,
            &aggs,
            false,
            ArgWidths::default(),
        );
        assert_eq!(plan.placements[7], FpReg(7));
        assert_eq!(plan.placements[8], IntReg(0));
        assert_eq!(plan.placements[15], IntReg(7));
        assert_eq!(plan.placements[16], ArgPlacement::Stack(0));
        assert_eq!(plan.placements[17], ArgPlacement::Stack(8));
    }

    fn int128() -> ArgAgg {
        ArgAgg {
            class: AggClass::Regs(alloc::vec![RegClass::Integer; 2]),
            size: 16,
            align: 16,
            arg_align: 16,
            int32: false,
        }
    }

    fn gprs(plan: &super::CallPlan, i: usize) -> alloc::vec::Vec<u8> {
        match plan.placements[i] {
            ArgPlacement::StructRegs { regs, n, .. } => {
                regs[..n as usize].iter().map(|r| r.reg).collect()
            }
            ref p => panic!("argument {i} is placed at {p:?}"),
        }
    }

    #[test]
    fn align16_argument_starts_at_an_even_gpr_but_on_apple() {
        let aggs = [None, Some(int128()), None];
        for (target, pair, next) in [
            (Target::LinuxAarch64, [2, 3], 4),
            (Target::WindowsAarch64, [2, 3], 4),
            (Target::MacOSAarch64, [1, 2], 3),
        ] {
            let plan = plan_call_args_aggs(
                3,
                3,
                &FpMask::EMPTY,
                target.abi(),
                &aggs,
                false,
                ArgWidths::default(),
            );
            assert_eq!(gprs(&plan, 1), pair, "{target:?}");
            assert_eq!(plan.placements[2], ArgPlacement::IntReg(next), "{target:?}");
        }
    }

    #[test]
    fn align16_argument_after_odd_register_counts_reaches_the_stack() {
        let abi = Target::LinuxAarch64.abi();
        let mut aggs = alloc::vec![None; 7];
        aggs[5] = Some(int128());
        let plan = plan_call_args_aggs(
            7,
            7,
            &FpMask::EMPTY,
            abi,
            &aggs,
            false,
            ArgWidths::default(),
        );
        assert_eq!(gprs(&plan, 5), [6, 7]);
        assert_eq!(plan.placements[6], ArgPlacement::Stack(0));
        let mut aggs = alloc::vec![None; 9];
        aggs[7] = Some(int128());
        let plan = plan_call_args_aggs(
            9,
            9,
            &FpMask::EMPTY,
            abi,
            &aggs,
            false,
            ArgWidths::default(),
        );
        assert!(matches!(
            plan.placements[7],
            ArgPlacement::StructStack { off: 0, .. }
        ));
        assert_eq!(plan.placements[8], ArgPlacement::Stack(16));
        let mut aggs = alloc::vec![None; 11];
        aggs[9] = Some(int128());
        let plan = plan_call_args_aggs(
            11,
            11,
            &FpMask::EMPTY,
            abi,
            &aggs,
            false,
            ArgWidths::default(),
        );
        assert_eq!(plan.placements[8], ArgPlacement::Stack(0));
        assert!(matches!(
            plan.placements[9],
            ArgPlacement::StructStack { off: 16, .. }
        ));
        assert_eq!(plan.placements[10], ArgPlacement::Stack(32));
    }

    #[test]
    fn align16_variadic_argument_follows_each_convention() {
        let aggs = [None, Some(int128()), None];
        for target in [Target::LinuxAarch64, Target::WindowsAarch64] {
            let plan = plan_call_args_aggs(
                3,
                1,
                &FpMask::EMPTY,
                target.abi(),
                &aggs,
                false,
                ArgWidths::default(),
            );
            assert_eq!(gprs(&plan, 1), [2, 3], "{target:?}");
            assert_eq!(plan.placements[2], ArgPlacement::IntReg(4), "{target:?}");
        }
        let aggs = [None, None, Some(int128()), None];
        let plan = plan_call_args_aggs(
            4,
            1,
            &FpMask::EMPTY,
            Target::MacOSAarch64.abi(),
            &aggs,
            false,
            ArgWidths::default(),
        );
        assert_eq!(plan.placements[1], ArgPlacement::Stack(0));
        assert!(matches!(
            plan.placements[2],
            ArgPlacement::StructStack { off: 16, .. }
        ));
        assert_eq!(plan.placements[3], ArgPlacement::Stack(32));
    }

    /// Apple arm64 places a named stack argument at its own size and
    /// alignment, `(a0..a7 as long, char, short, int, char, long)` at 0, 2,
    /// 4, 8 and 16, a variadic tail in 8-byte slots from the next multiple
    /// of 8, and a spilled float HFA at its own alignment; AAPCS64 gives
    /// each scalar 8 bytes.
    #[test]
    fn apple_arm64_packs_named_stack_arguments() {
        let mut widths = ArgWidths::default();
        for (i, w) in [(8, 1), (9, 2), (10, 4), (11, 1)] {
            widths.set(i, w);
        }
        let stack = |target: Target, fixed| {
            let plan =
                plan_call_args_aggs(13, fixed, &FpMask::EMPTY, target.abi(), &[], false, widths);
            let offs: alloc::vec::Vec<u32> = plan.placements[8..]
                .iter()
                .map(|p| match p {
                    ArgPlacement::Stack(off) => *off,
                    _ => u32::MAX,
                })
                .collect();
            (offs, plan.stack_widths.bytes(9))
        };
        assert_eq!(
            stack(Target::MacOSAarch64, 13),
            (alloc::vec![0, 2, 4, 8, 16], 2)
        );
        assert_eq!(
            stack(Target::LinuxAarch64, 13),
            (alloc::vec![0, 8, 16, 24, 32], 8)
        );
        assert_eq!(
            stack(Target::MacOSAarch64, 10),
            (alloc::vec![0, 2, 8, 16, 24], 2)
        );
        let hfa = ArgAgg {
            class: AggClass::Regs(alloc::vec![RegClass::Sse; 2]),
            size: 8,
            align: 4,
            arg_align: 4,
            int32: false,
        };
        let mut fp = FpMask::EMPTY;
        for i in 0..11 {
            fp.set(i);
        }
        let mut aggs = alloc::vec![None; 11];
        aggs[9] = Some(hfa);
        let mut widths = ArgWidths::default();
        widths.set(8, 4);
        widths.set(10, 4);
        let abi = Target::MacOSAarch64.abi();
        let plan = plan_call_args_aggs(11, 11, &fp, abi, &aggs, false, widths);
        assert_eq!(plan.placements[8], ArgPlacement::Stack(0));
        assert!(matches!(
            plan.placements[9],
            ArgPlacement::StructStack {
                off: 4,
                size: 8,
                ..
            }
        ));
        assert_eq!(plan.placements[10], ArgPlacement::Stack(12));
    }

    #[test]
    fn windows_arm64_variadic_composite_splits_at_the_last_register() {
        let abi = Target::WindowsAarch64.abi();
        let mut aggs = alloc::vec![None; 9];
        aggs[7] = Some(ArgAgg {
            class: AggClass::Regs(alloc::vec![RegClass::Integer; 2]),
            size: 16,
            align: 8,
            arg_align: 8,
            int32: false,
        });
        let plan = plan_call_args_aggs(
            9,
            1,
            &FpMask::EMPTY,
            abi,
            &aggs,
            false,
            ArgWidths::default(),
        );
        let split = ArgPlacement::StructSplit {
            reg: 7,
            off: 0,
            size: 16,
            align: 8,
        };
        assert_eq!(plan.placements[7], split);
        assert_eq!(plan.placements[8], ArgPlacement::Stack(8));
        aggs[7] = Some(int128());
        let plan = plan_call_args_aggs(
            9,
            1,
            &FpMask::EMPTY,
            abi,
            &aggs,
            false,
            ArgWidths::default(),
        );
        assert!(matches!(
            plan.placements[7],
            ArgPlacement::StructStack { off: 0, .. }
        ));
        assert_eq!(plan.placements[8], ArgPlacement::Stack(16));
    }

    #[test]
    fn aggregate_attribute_alignment_is_placed_per_platform() {
        use super::abi_classify::{FlatField, ScalarKind};
        let half = |offset| FlatField {
            offset,
            size: 8,
            kind: ScalarKind::Int,
            align: 8,
            no_class: false,
        };
        let desc = crate::c5::ir::AggDesc {
            size: 16,
            align: 16,
            member_align: 8,
            fields: alloc::vec![half(0), half(8)],
            homogeneous: None,
            vector: false,
        };
        for (target, pair, slot) in [
            (Target::LinuxAarch64, [1, 2], 8),
            (Target::MacOSAarch64, [1, 2], 16),
            (Target::WindowsAarch64, [2, 3], 16),
        ] {
            let abi = target.abi();
            let plan = plan_call_args_aggs(
                2,
                2,
                &FpMask::EMPTY,
                abi,
                &[None, Some(ArgAgg::new(&desc, abi))],
                false,
                ArgWidths::default(),
            );
            assert_eq!(gprs(&plan, 1), pair, "{target:?}");
            let mut aggs = alloc::vec![None; 11];
            aggs[9] = Some(ArgAgg::new(&desc, abi));
            let plan = plan_call_args_aggs(
                11,
                11,
                &FpMask::EMPTY,
                abi,
                &aggs,
                false,
                ArgWidths::default(),
            );
            assert_eq!(plan.placements[8], ArgPlacement::Stack(0), "{target:?}");
            assert!(
                matches!(plan.placements[9], ArgPlacement::StructStack { off, .. } if off == slot),
                "{target:?}: {:?}",
                plan.placements[9]
            );
        }
        assert_eq!(ArgAgg::new(&desc, Target::LinuxX64.abi()).arg_align, 16);
    }

    #[test]
    fn fp_argument_past_position_32_takes_an_fp_register() {
        let abi = Target::LinuxAarch64.abi();
        for (count, fp_at) in [(40, 35), (70, 69)] {
            let mut mask = FpMask::EMPTY;
            mask.set(fp_at);
            let plan =
                plan_call_args_aggs(count, count, &mask, abi, &[], false, ArgWidths::default());
            assert_eq!(
                plan.placements[fp_at],
                ArgPlacement::FpReg(0),
                "{count} arguments"
            );
            assert_eq!(plan.placements[7], ArgPlacement::IntReg(7));
            assert_eq!(plan.placements[8], ArgPlacement::Stack(0));
        }
    }

    /// A Win64 call to a variadic or unprototyped callee places each
    /// argument by its position and copies each FP register argument into
    /// the integer register of that position; past the four register
    /// positions an argument takes its stack slot alone.
    #[test]
    fn mirrored_call_copies_fp_register_arguments_into_integer_registers() {
        let abi = Target::WindowsX64.abi();
        let plan = plan_mirrored_call(5, &FpMask::from_bits(0b11101), abi, &[]);
        let regs = abi.int_arg_regs;
        assert_eq!(
            plan.placements,
            [
                ArgPlacement::FpReg(0),
                ArgPlacement::IntReg(regs[1]),
                ArgPlacement::FpReg(2),
                ArgPlacement::FpReg(3),
                ArgPlacement::Stack(32),
            ]
        );
        assert_eq!(plan.fp_mirrors, [(0, regs[0]), (2, regs[2]), (3, regs[3])]);
    }

    /// The integer registers a plan fills: scalar, split, the integer
    /// slots of a register-passed aggregate, not its FP slots, and the
    /// integer copy of a mirrored FP argument.
    #[test]
    fn call_plan_names_the_integer_registers_it_fills() {
        let plan = CallPlan {
            fp_mirrors: alloc::vec![(3, 8)],
            placements: alloc::vec![
                ArgPlacement::IntReg(7),
                ArgPlacement::FpReg(0),
                ArgPlacement::StructSplit {
                    reg: 6,
                    off: 0,
                    size: 16,
                    align: 8,
                },
                ArgPlacement::StructRegs {
                    regs: [
                        ClassReg {
                            reg: 2,
                            is_fp: false
                        },
                        ClassReg {
                            reg: 1,
                            is_fp: true
                        },
                        ClassReg {
                            reg: 9,
                            is_fp: false
                        },
                        ClassReg {
                            reg: 9,
                            is_fp: false
                        },
                    ],
                    n: 2,
                    align: 8,
                },
                ArgPlacement::Stack(0),
            ],
            scratch_bytes: 0,
            next_gpr: 0,
            next_fpr: 0,
            stack_bytes: 0,
            stack_widths: ArgWidths::default(),
        };
        assert_eq!(
            plan.int_regs().collect::<alloc::vec::Vec<_>>(),
            [7, 6, 2, 8]
        );
    }

    #[test]
    fn fp_mask_positions_cross_the_word_boundary() {
        let mut mask = FpMask::from_bits(0b1011);
        mask.set(64);
        assert_eq!(alloc::format!("{mask:x}"), "1000000000000000b");
        assert_eq!(mask.count(), 4);
        let moved = mask.shifted(1);
        assert!(moved.has(1) && moved.has(2) && moved.has(4) && moved.has(65));
        assert!(!moved.has(0) && !moved.has(3) && !moved.has(64));
        assert_eq!(alloc::format!("{:x}", FpMask::EMPTY), "0");
        assert_eq!(alloc::format!("{:#x}", FpMask::EMPTY), "0x0");
        assert_eq!(alloc::format!("{:#x}", FpMask::from_bits(5)), "0x5");
    }
}
