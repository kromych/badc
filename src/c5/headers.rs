//! Embedded standard-style headers, served to the preprocessor's
//! `#include` machinery.
//!
//! Each entry is `include_str!`'d at build time, so the headers ship
//! inside the badc binary and the compiler doesn't need a filesystem
//! search path. The user writes `#include <stdio.h>` and the
//! preprocessor pulls the matching string out of [`embedded_header`].
//!
//! Each header `#ifdef`s on the target macros (`__APPLE__`, `__linux__`,
//! `_WIN32`) to pick the right `#pragma dylib(...)` and
//! `#pragma binding(...)`. Each entry also names the targets it is served
//! on: those whose C library, SDK or compiler ships the header, as
//! `libc/header-targets.txt` records them, without the ones
//! `SHORT_OF_REFERENCE` and with the ones `BEYOND_REFERENCE` gives a
//! reason for. On any other target the name is not found, as with the
//! system compilers, so `__has_include` and `#include` probes select the
//! target's own interfaces.
//!
//! Adding a header: drop the file under `libc/include/` (a header the
//! compiler provides rather than the C library, as `COMPILER_HEADERS` lists
//! them, under `libc/compiler/include/`), add an entry to
//! [`EMBEDDED_HEADERS`], document the symbols it binds at the top of the
//! file, and measure its targets with `scripts/measure_header_targets.py`.

use crate::badc_codegen::target::Target;
use crate::c5::preprocessor::Preprocessor;
use alloc::string::String;

/// A set of targets, one bit per [`Target`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TargetSet(u16);

impl TargetSet {
    const fn of(target: Target) -> TargetSet {
        TargetSet(match target {
            Target::MacOSAarch64 => 1,
            Target::LinuxAarch64 => 2,
            Target::LinuxX64 => 4,
            Target::WindowsX64 => 8,
            Target::WindowsAarch64 => 16,
            Target::Wasm32 => 32,
            Target::Wasm32Wasi => 64,
            Target::Wasm64 => 128,
            Target::Wasm64Wasi => 256,
            Target::CorgosAarch64 => 512,
            Target::CorgosX64 => 1024,
            Target::UefiAarch64 => 2048,
            Target::UefiX64 => 4096,
        })
    }

    pub(super) const fn or(self, other: TargetSet) -> TargetSet {
        TargetSet(self.0 | other.0)
    }

    pub fn contains(self, target: Target) -> bool {
        self.0 & TargetSet::of(target).0 != 0
    }
}

const MACOS: TargetSet = TargetSet::of(Target::MacOSAarch64);
const LINUX: TargetSet = TargetSet::of(Target::LinuxAarch64).or(TargetSet::of(Target::LinuxX64));
const WINDOWS: TargetSet =
    TargetSet::of(Target::WindowsX64).or(TargetSet::of(Target::WindowsAarch64));
const WASM: TargetSet = TargetSet::of(Target::Wasm32)
    .or(TargetSet::of(Target::Wasm32Wasi))
    .or(TargetSet::of(Target::Wasm64))
    .or(TargetSet::of(Target::Wasm64Wasi));
const WASI: TargetSet = TargetSet::of(Target::Wasm32Wasi).or(TargetSet::of(Target::Wasm64Wasi));
const POSIX: TargetSet = MACOS.or(LINUX);
const ALL: TargetSet = POSIX.or(WINDOWS);
const ALL_WASI: TargetSet = ALL.or(WASI);
const POSIX_WASI: TargetSet = POSIX.or(WASI);
const CORGOS: TargetSet = TargetSet::of(Target::CorgosAarch64).or(TargetSet::of(Target::CorgosX64));
const UEFI: TargetSet = TargetSet::of(Target::UefiAarch64).or(TargetSet::of(Target::UefiX64));
/// Every target, also those without a C library, for the headers of the compiler.
const COMPILER_ALL: TargetSet = ALL.or(WASM).or(CORGOS).or(UEFI);
/// A header only other bundled headers include: no reference toolchain ships
/// the name, so a program's `#include` does not find it.
const INTERNAL: TargetSet = TargetSet(0);
const X86_64: TargetSet = TargetSet::of(Target::LinuxX64)
    .or(TargetSet::of(Target::WindowsX64))
    .or(TargetSet::of(Target::CorgosX64))
    .or(TargetSet::of(Target::UefiX64));
const AARCH64: TargetSet = MACOS
    .or(TargetSet::of(Target::LinuxAarch64))
    .or(TargetSet::of(Target::WindowsAarch64))
    .or(TargetSet::of(Target::CorgosAarch64))
    .or(TargetSet::of(Target::UefiAarch64));

/// The registry entry spelled `name` between the `#include` delimiters
/// (`"sys/syscall.h"`), whichever targets it is served on.
fn registry_entry(name: &str) -> Option<&'static (&'static str, TargetSet, &'static str)> {
    EMBEDDED_HEADERS.iter().find(|&&(n, _, _)| n == name)
}

/// The in-binary body of `name` for an `#include` on `target`, or `None`
/// when the registry lacks it or does not serve it there. A bundled
/// header including another (`from_bundled`) reaches every entry: the
/// bundled headers are written against each other, and `<winsock2.h>`
/// builds on `<sys/socket.h>` where the program is not served the
/// latter. `own_header` consults it after the on-disk header roots
/// wherever the include search reaches the bundled set, for either
/// include form. A name no search step resolves is a hard error, B1010,
/// raised by `finish_include`.
pub(super) fn embedded_header(
    name: &str,
    target: Target,
    from_bundled: bool,
) -> Option<&'static str> {
    let &(_, ts, body) = registry_entry(name)?;
    (EMBEDDED && (from_bundled || ts.contains(target))).then_some(body)
}

/// Whether the registry carries `name` and does not serve it on `target`:
/// the program's `#include` of it is not part of the compiler's set
/// there, whichever header root holds a copy.
pub(super) fn withheld(name: &str, target: Target) -> bool {
    EMBEDDED && registry_entry(name).is_some_and(|&(_, ts, _)| !ts.contains(target))
}

/// The headers served on targets whose reference toolchain lacks them,
/// with those targets and the reason.
#[cfg(test)]
pub(super) const BEYOND_REFERENCE: &[(&str, TargetSet, &str)] = &[
    (
        "arm64_neon.h",
        TargetSet::of(Target::WindowsAarch64),
        "MSVC's NEON header, which its <intrin.h> includes as badc's includes <arm_neon.h>",
    ),
    (
        "msvc_compat.h",
        ALL,
        "badc's own; a no-op off Windows, so one `-include msvc_compat.h` serves every target",
    ),
    (
        "dlfcn.h",
        WINDOWS,
        "libc/lib/dlfcn_ext.c defines dlopen, dlsym, dlclose and dlerror over kernel32",
    ),
    (
        "uchar.h",
        MACOS,
        "libc/lib/uchar_ext.c defines mbrtoc16, c16rtomb, mbrtoc32 and c32rtomb over mbrtowc / wcrtomb",
    ),
    (
        "fnmatch.h",
        WINDOWS,
        "libc/lib/pattern.c defines fnmatch, which msvcrt lacks",
    ),
    (
        "regex.h",
        WINDOWS,
        "libc/lib/pattern.c defines regcomp, regexec, regerror and regfree",
    ),
];

/// The headers that a target's reference toolchain has and badc does not
/// serve there, with those targets and the reason.
#[cfg(test)]
const SHORT_OF_REFERENCE: &[(&str, TargetSet, &str)] = &[(
    "unwind.h",
    WINDOWS,
    "its functions are in gcc's runtime library; MSVC has no such header, and Windows unwinds by RtlVirtualUnwind",
)];

/// Extension headers the references ship only for inclusion behind
/// `<immintrin.h>` (an `#error` alone, the table's `f`); badc's include
/// `<x86intrin.h>`, so each also compiles alone. The reason covers the
/// x86-64 targets whose cell is `f`.
#[cfg(test)]
const UMBRELLA_ONLY: &[&str] = &[
    "avxintrin.h",
    "avx2intrin.h",
    "fmaintrin.h",
    "f16cintrin.h",
    "shaintrin.h",
    "vaesintrin.h",
    "vpclmulqdqintrin.h",
    "rdseedintrin.h",
    "bmiintrin.h",
    "bmi2intrin.h",
    "lzcntintrin.h",
    "adxintrin.h",
    "xsaveintrin.h",
    "clflushoptintrin.h",
    "clwbintrin.h",
    "prfchwintrin.h",
    "avx512fintrin.h",
    "avx512bwintrin.h",
    "avx512dqintrin.h",
    "avx512vlintrin.h",
    "avx512cdintrin.h",
    "avx512vnniintrin.h",
    "avx512vlbwintrin.h",
    "avx512vldqintrin.h",
    "ia32intrin.h",
];

/// The intrinsic wrappers, built on badc's own builtins and inline-asm
/// encoders. Another compiler's copy is written against that compiler's
/// builtins and can never compile here, so where a search directory
/// carries one (a foreign toolchain's `-print-file-name=include` on the
/// command line, or MSVC's include directory for `<intrin.h>`) the name
/// binds badc's copy at that position. Each is served on the architecture
/// whose instructions it wraps.
pub(super) const INTRINSIC_HEADERS: &[&str] = &[
    "arm_acle.h",
    "arm_neon.h",
    "__badc_neon_shifts.h",
    "__badc_neon_crypto.h",
    "__badc_neon_float.h",
    "__badc_neon_struct.h",
    "__badc_neon_lane.h",
    "arm_sve.h",
    "__badc_sve_compare.h",
    "__badc_sve_reinterpret.h",
    "arm64_neon.h",
    "intrin.h",
    "x86intrin.h",
    "immintrin.h",
    "mmintrin.h",
    "xmmintrin.h",
    "emmintrin.h",
    "pmmintrin.h",
    "tmmintrin.h",
    "smmintrin.h",
    "nmmintrin.h",
    "wmmintrin.h",
    "avxintrin.h",
    "avx2intrin.h",
    "fmaintrin.h",
    "f16cintrin.h",
    "shaintrin.h",
    "vaesintrin.h",
    "vpclmulqdqintrin.h",
    "rdseedintrin.h",
    "bmiintrin.h",
    "bmi2intrin.h",
    "lzcntintrin.h",
    "adxintrin.h",
    "xsaveintrin.h",
    "clflushoptintrin.h",
    "clwbintrin.h",
    "prfchwintrin.h",
    "avx512fintrin.h",
    "avx512bwintrin.h",
    "avx512dqintrin.h",
    "avx512vlintrin.h",
    "avx512cdintrin.h",
    "avx512vnniintrin.h",
    "avx512vlbwintrin.h",
    "avx512vldqintrin.h",
    "x86gprintrin.h",
    "ia32intrin.h",
];

/// The rest of the headers that live in the compiler's own include
/// directory rather than with the C library: C99 4p6's freestanding set,
/// C11's `<stdalign.h>`, `<stdnoreturn.h>` and `<stdatomic.h>`, C23's
/// `<stdckdint.h>`, `<mm_malloc.h>`, `<cpuid.h>`, `<unwind.h>`, and clang's `<ptrcheck.h>`. badc's `<tgmath.h>` and `<inttypes.h>`
/// are built on its `<math.h>` and `<stdlib.h>` and stay with the library.
const COMPILER_HEADERS: &[&str] = &[
    "float.h",
    "iso646.h",
    "limits.h",
    "stdalign.h",
    "stdarg.h",
    "stdatomic.h",
    "stdbool.h",
    "stddef.h",
    "stdint.h",
    "stdnoreturn.h",
    "stdckdint.h",
    "ptrcheck.h",
    "mm_malloc.h",
    "cpuid.h",
    "unwind.h",
];

/// Whether `name` is a C library header the registry carries, other than
/// `<features.h>`: on Linux each is entered after `<features.h>`, as the GNU
/// C library's headers include it first.
pub(crate) fn follows_features(name: &str) -> bool {
    name != "features.h"
        && !INTRINSIC_HEADERS.contains(&name)
        && !COMPILER_HEADERS.contains(&name)
        && registry_entry(name).is_some()
}

/// Whether `name` is an intrinsic header ([`INTRINSIC_HEADERS`]).
pub(crate) fn intrinsic_header(name: &str) -> bool {
    INTRINSIC_HEADERS.contains(&name)
}

/// Whether badc's copy of `name` takes the place of one a search directory
/// carries: an intrinsic header's, except an `<intrin.h>` in a `-I`
/// directory, which a project ships of its own over badc's builtins; MSVC's
/// sits in its toolset's directory, a system one.
pub(super) fn replaces_found_copy(name: &str, user_dir: bool) -> bool {
    intrinsic_header(name) && !(user_dir && name == "intrin.h")
}

/// Whether `name` is one of the compiler's own headers rather than the C
/// library's: `-nostdinc` drops them with the library, `-nostdlibinc`
/// keeps them, and the directory `-print-file-name=include` names serves
/// them.
pub(super) fn compiler_header(name: &str) -> bool {
    intrinsic_header(name) || COMPILER_HEADERS.contains(&name)
}

/// All bundled headers, as `(name, targets, body)`. Public so the CLI's
/// `--dump-headers` and `--install` can write the registry out, for every
/// target, without reaching into the preprocessor.
pub fn embedded_headers() -> &'static [(&'static str, TargetSet, &'static str)] {
    if EMBEDDED { EMBEDDED_HEADERS } else { &[] }
}

/// A registry entry: the name, the targets it is served on and the body
/// of `libc/include/<file>`, `<file>` being the name unless given, or of
/// `libc/compiler/include/<name>` for one of the compiler's own headers.
#[cfg(feature = "headers")]
macro_rules! header {
    ($name:literal, $targets:expr) => {
        header!($name => $name, $targets)
    };
    ($name:literal, $targets:expr, compiler) => {
        ($name, $targets, include_str!(concat!("../../libc/compiler/include/", $name)))
    };
    ($name:literal => $file:literal, $targets:expr) => {
        ($name, $targets, include_str!(concat!("../../libc/include/", $file)))
    };
}

/// Without the `headers` feature the registry keeps the names and targets
/// and no body: no header is embedded, and an `#include` searches the
/// include path alone.
#[cfg(not(feature = "headers"))]
macro_rules! header {
    ($name:literal, $targets:expr $(, compiler)?) => {
        ($name, $targets, "")
    };
    ($name:literal => $file:literal, $targets:expr) => {
        ($name, $targets, "")
    };
}

/// Whether the header bodies are embedded.
const EMBEDDED: bool = cfg!(feature = "headers");

/// Every header the registry knows about, with the targets it is served
/// on.
pub(super) static EMBEDDED_HEADERS: &[(&str, TargetSet, &str)] = &[
    header!("arm_acle.h", AARCH64, compiler),
    header!("arm_neon.h", AARCH64, compiler),
    header!("__badc_neon_shifts.h", INTERNAL, compiler),
    header!("__badc_neon_crypto.h", INTERNAL, compiler),
    header!("__badc_neon_float.h", INTERNAL, compiler),
    header!("__badc_neon_struct.h", INTERNAL, compiler),
    header!("__badc_neon_lane.h", INTERNAL, compiler),
    header!("arm_sve.h", AARCH64, compiler),
    header!("__badc_sve_compare.h", INTERNAL, compiler),
    header!("__badc_sve_reinterpret.h", INTERNAL, compiler),
    header!(
        "arm64_neon.h",
        TargetSet::of(Target::WindowsAarch64),
        compiler
    ),
    header!("x86intrin.h", X86_64, compiler),
    header!("immintrin.h", X86_64, compiler),
    header!("mmintrin.h", X86_64, compiler),
    header!("xmmintrin.h", X86_64, compiler),
    header!("emmintrin.h", X86_64, compiler),
    header!("pmmintrin.h", X86_64, compiler),
    header!("tmmintrin.h", X86_64, compiler),
    header!("smmintrin.h", X86_64, compiler),
    header!("nmmintrin.h", X86_64, compiler),
    header!("wmmintrin.h", X86_64, compiler),
    header!("avxintrin.h", X86_64, compiler),
    header!("avx2intrin.h", X86_64, compiler),
    header!("fmaintrin.h", X86_64, compiler),
    header!("f16cintrin.h", X86_64, compiler),
    header!("shaintrin.h", X86_64, compiler),
    header!("vaesintrin.h", X86_64, compiler),
    header!("vpclmulqdqintrin.h", X86_64, compiler),
    header!("rdseedintrin.h", X86_64, compiler),
    header!("bmiintrin.h", X86_64, compiler),
    header!("bmi2intrin.h", X86_64, compiler),
    header!("lzcntintrin.h", X86_64, compiler),
    header!("adxintrin.h", X86_64, compiler),
    header!("xsaveintrin.h", X86_64, compiler),
    header!("clflushoptintrin.h", X86_64, compiler),
    header!("clwbintrin.h", X86_64, compiler),
    header!("prfchwintrin.h", X86_64, compiler),
    header!("avx512fintrin.h", X86_64, compiler),
    header!("avx512bwintrin.h", X86_64, compiler),
    header!("avx512dqintrin.h", X86_64, compiler),
    header!("avx512vlintrin.h", X86_64, compiler),
    header!("avx512cdintrin.h", X86_64, compiler),
    header!("avx512vnniintrin.h", X86_64, compiler),
    header!("avx512vlbwintrin.h", X86_64, compiler),
    header!("avx512vldqintrin.h", X86_64, compiler),
    header!("x86gprintrin.h", X86_64, compiler),
    header!("ia32intrin.h", X86_64, compiler),
    header!(
        "mm_malloc.h",
        MACOS.or(TargetSet::of(Target::LinuxX64)).or(WINDOWS),
        compiler
    ),
    header!("stdalign.h", COMPILER_ALL, compiler),
    header!("stddef.h", COMPILER_ALL, compiler),
    header!("stdint.h", COMPILER_ALL, compiler),
    header!("inttypes.h", ALL_WASI),
    header!("setjmp.h", ALL.or(WASM)),
    header!("limits.h", COMPILER_ALL, compiler),
    header!("string.h", ALL_WASI),
    header!("sched.h", ALL_WASI),
    header!("spawn.h", POSIX),
    header!("stdio.h", ALL_WASI),
    header!("stdlib.h", ALL_WASI),
    header!("alloca.h", POSIX_WASI),
    header!("malloc.h", LINUX.or(WINDOWS).or(WASI)),
    header!("stdarg.h", COMPILER_ALL, compiler),
    header!("stdbool.h", COMPILER_ALL, compiler),
    header!("iso646.h", COMPILER_ALL, compiler),
    header!("stdnoreturn.h", COMPILER_ALL, compiler),
    header!("stdatomic.h", COMPILER_ALL, compiler),
    header!("stdckdint.h", COMPILER_ALL, compiler),
    header!("ptrcheck.h", MACOS, compiler),
    header!("ctype.h", ALL_WASI),
    header!("math.h", ALL_WASI),
    header!("tgmath.h", ALL_WASI),
    header!("float.h", COMPILER_ALL, compiler),
    header!("locale.h", ALL_WASI),
    header!("signal.h", ALL_WASI),
    header!("errno.h", ALL_WASI),
    header!("endian.h", LINUX.or(WASI)),
    header!("byteswap.h", LINUX.or(WASI)),
    header!("sys/endian.h", MACOS),
    header!("machine/endian.h", MACOS),
    header!("assert.h", ALL_WASI),
    header!("time.h", ALL_WASI),
    header!("uchar.h", ALL_WASI),
    header!("utime.h", ALL_WASI),
    header!("sys/utime.h", WINDOWS),
    header!("netdb.h", POSIX),
    header!("err.h", POSIX),
    header!("features.h", LINUX),
    header!("ucontext.h", POSIX),
    header!("sys/ucontext.h", POSIX),
    header!("sys/prctl.h", LINUX),
    header!("sys/epoll.h", LINUX),
    header!("sys/signalfd.h", LINUX),
    header!("sys/reboot.h", POSIX),
    header!("sys/inotify.h", LINUX),
    header!("sys/utsname.h", POSIX),
    header!("sys/sysinfo.h", LINUX),
    header!("grp.h", POSIX),
    header!("langinfo.h", POSIX),
    header!("iconv.h", POSIX),
    header!("netinet/in.h", POSIX),
    header!("netinet/tcp.h", POSIX),
    header!("arpa/inet.h", POSIX),
    header!("dirent.h", ALL_WASI),
    header!("ftw.h", ALL),
    header!("fts.h", POSIX),
    header!("pwd.h", POSIX),
    header!("shadow.h", LINUX),
    header!("unistd.h", ALL_WASI),
    header!("getopt.h", ALL_WASI),
    header!("fcntl.h", ALL_WASI),
    header!("syslog.h", POSIX),
    header!("execinfo.h", POSIX),
    header!("unwind.h", POSIX, compiler),
    header!("sys/types.h", ALL_WASI),
    header!("sys/uio.h", POSIX_WASI),
    header!("sys/ipc.h", POSIX),
    header!("sys/shm.h", POSIX),
    header!("sys/sem.h", POSIX),
    header!("sys/msg.h", POSIX),
    header!("sys/queue.h", POSIX),
    header!("sys/un.h", POSIX),
    header!("net/if.h", POSIX),
    header!("net/ethernet.h", POSIX),
    header!("sys/file.h", ALL),
    header!("sys/errno.h", POSIX_WASI),
    header!("sys/cdefs.h", ALL_WASI),
    header!("CoreFoundation/CoreFoundation.h", MACOS),
    header!("CommonCrypto/CommonCryptoError.h", MACOS),
    header!("CommonCrypto/CommonRandom.h", MACOS),
    header!("CoreVideo/CoreVideo.h", MACOS),
    header!("CoreVideo/CVBase.h", MACOS),
    header!("CoreVideo/CVReturn.h", MACOS),
    header!("CoreVideo/CVHostTime.h", MACOS),
    header!("SystemConfiguration/SCDynamicStoreCopySpecific.h", MACOS),
    header!("sys/attr.h", MACOS),
    header!("libkern/OSByteOrder.h", MACOS),
    header!("sys/paths.h", MACOS),
    header!("sys/param.h", ALL_WASI),
    header!("sys/syslimits.h", MACOS),
    header!("copyfile.h", MACOS),
    header!("mach/mach_time.h", MACOS),
    header!("mach/mach.h", MACOS),
    header!("mach/task.h", MACOS),
    header!("mach/vm_statistics.h", MACOS),
    header!("mach/machine.h", MACOS),
    header!("mach/vm_prot.h", MACOS),
    header!("mach/vm_region.h", MACOS),
    header!("mach/mach_vm.h", MACOS),
    header!("libproc.h", MACOS),
    header!("sys/proc.h", MACOS),
    header!("sysexits.h", POSIX),
    header!("sys/sys_domain.h", MACOS),
    header!("sys/sysctl.h", MACOS),
    header!("sys/event.h", MACOS),
    header!("mach-o/dyld.h", MACOS),
    header!("mach-o/getsect.h", MACOS),
    header!("mach-o/loader.h", MACOS),
    header!("mach-o/fat.h", MACOS),
    header!("mach-o/nlist.h", MACOS),
    header!("sys/stat.h", ALL_WASI),
    header!("sys/mman.h", POSIX),
    header!("sys/random.h", POSIX),
    header!("sys/syscall.h", POSIX),
    header!("asm/unistd.h", LINUX),
    header!("asm/types.h", LINUX),
    header!("linux/unistd.h", LINUX),
    header!("libintl.h", LINUX),
    header!("elf.h", LINUX),
    header!("link.h", LINUX),
    header!("linux/random.h", LINUX),
    header!("linux/auxvec.h", LINUX),
    header!("linux/fs.h", LINUX),
    header!("linux/sched.h", LINUX),
    header!("linux/wait.h", LINUX),
    header!("linux/memfd.h", LINUX),
    header!("linux/mman.h", LINUX),
    header!("linux/futex.h", LINUX),
    header!("linux/ioctl.h", LINUX),
    header!("linux/types.h", LINUX),
    header!("linux/limits.h", LINUX),
    header!("sys/auxv.h", LINUX),
    header!("sys/pidfd.h", LINUX),
    header!("pty.h", LINUX),
    header!("utmp.h", POSIX),
    header!("sys/timerfd.h", LINUX),
    header!("sys/sendfile.h", LINUX),
    header!("sys/eventfd.h", LINUX),
    header!("sys/sysmacros.h", LINUX),
    header!("sys/xattr.h", POSIX),
    header!("sys/mount.h", POSIX),
    header!("sys/statvfs.h", POSIX),
    header!("sys/vfs.h", LINUX),
    header!("sys/socket.h", POSIX),
    header!("sys/select.h", POSIX),
    header!("sys/wait.h", POSIX),
    header!("sys/resource.h", POSIX),
    header!("wctype.h", ALL_WASI),
    header!("sys/ioctl.h", POSIX),
    header!("sys/ioccom.h", MACOS),
    header!("sys/filio.h", MACOS),
    header!("sys/ttycom.h", MACOS),
    header!("asm/ioctls.h", LINUX),
    header!("sys/time.h", ALL_WASI),
    header!("sys/times.h", POSIX),
    header!("termios.h", POSIX),
    header!("poll.h", POSIX),
    header!("malloc/malloc.h", MACOS),
    header!("strings.h", ALL_WASI),
    header!("libgen.h", ALL_WASI),
    header!("util.h", MACOS),
    header!("glob.h", POSIX),
    header!("fnmatch.h", ALL_WASI),
    header!("regex.h", ALL_WASI),
    header!("pthread.h", ALL),
    header!("semaphore.h", ALL),
    header!("mqueue.h", LINUX),
    header!("aio.h", POSIX),
    header!("nl_types.h", POSIX),
    header!("monetary.h", POSIX),
    header!("wordexp.h", POSIX),
    header!("cpio.h", POSIX),
    header!("tar.h", POSIX),
    header!("fmtmsg.h", POSIX),
    header!("search.h", ALL_WASI),
    header!("ulimit.h", POSIX),
    header!("utmpx.h", POSIX),
    header!("ndbm.h", MACOS),
    header!("dlfcn.h", ALL),
    header!("fenv.h", ALL_WASI),
    header!("io.h", WINDOWS),
    header!("direct.h", WINDOWS),
    header!("intrin.h", WINDOWS, compiler),
    header!("bcrypt.h", WINDOWS),
    header!("TargetConditionals.h", MACOS),
    header!("AvailabilityMacros.h", MACOS),
    header!("os/log.h", MACOS),
    header!("os/lock.h", MACOS),
    header!("crt_externs.h", MACOS),
    header!("xlocale.h", MACOS),
    header!("windows.h", WINDOWS),
    header!("winbase.h", WINDOWS),
    header!("fileapi.h", WINDOWS),
    header!("sal.h", WINDOWS),
    header!("stringapiset.h", WINDOWS),
    header!("intsafe.h", WINDOWS),
    header!("share.h", WINDOWS),
    header!("corecrt.h", WINDOWS),
    header!("_timeval.h", WINDOWS),
    header!("__badc_timeval.h", INTERNAL),
    header!("__badc_off_t.h", INTERNAL),
    header!("__badc_crt.h", INTERNAL),
    header!("__badc_wstring.h", INTERNAL),
    header!("__badc_wstdlib.h", INTERNAL),
    header!("__badc_wstdio.h", INTERNAL),
    header!("__badc_ucrt_stdio.h", INTERNAL),
    header!("__badc_wio.h", INTERNAL),
    header!("__badc_wdirect.h", INTERNAL),
    header!("__badc_windows.h", INTERNAL),
    header!("__badc_wingdi_metafile.h", INTERNAL),
    header!("__badc_winbase.h", INTERNAL),
    header!("__badc_winnt_image.h", INTERNAL),
    header!("__badc_winuser.h", INTERNAL),
    header!("__badc_wprocess.h", INTERNAL),
    header!("__badc_wtime.h", INTERNAL),
    header!("__badc_wconio.h", INTERNAL),
    header!("__badc_wctype.h", INTERNAL),
    header!("__badc_in6.h", INTERNAL),
    header!("winioctl.h", WINDOWS),
    header!("pathcch.h", WINDOWS),
    header!("psapi.h", WINDOWS),
    header!("delayimp.h", WINDOWS),
    header!("fibersapi.h", WINDOWS),
    header!("versionhelpers.h", WINDOWS),
    header!("crtdbg.h", WINDOWS),
    header!("aclapi.h", WINDOWS),
    header!("lmcons.h", WINDOWS),
    header!("sddl.h", WINDOWS),
    header!("shlwapi.h", WINDOWS),
    header!("sys/locking.h", WINDOWS),
    header!("wincrypt.h", WINDOWS),
    header!("tchar.h", WINDOWS),
    header!("mbstring.h", WINDOWS),
    header!("mbctype.h", WINDOWS),
    header!("winapifamily.h", WINDOWS),
    header!("sdkddkver.h", WINDOWS),
    header!("cpuid.h", X86_64, compiler),
    header!("winerror.h", WINDOWS),
    header!("process.h", WINDOWS),
    header!("conio.h", WINDOWS),
    header!("winsock2.h", WINDOWS),
    header!("ws2tcpip.h", WINDOWS),
    header!("mstcpip.h", WINDOWS),
    header!("mswsock.h", WINDOWS),
    header!("iphlpapi.h", WINDOWS),
    header!("winhttp.h", WINDOWS),
    header!("ws2bth.h", WINDOWS),
    header!("Rpc.h" => "rpc.h", WINDOWS),
    header!("rpc.h", WINDOWS),
    header!("hvsocket.h", WINDOWS),
    header!("pshpack1.h", WINDOWS),
    header!("pshpack2.h", WINDOWS),
    header!("pshpack4.h", WINDOWS),
    header!("wingdi.h", WINDOWS),
    header!("poppack.h", WINDOWS),
    header!("winternl.h", WINDOWS),
    header!("excpt.h", WINDOWS),
    header!("wchar.h", ALL_WASI),
    header!("scsi/sg.h", LINUX),
    header!("linux/magic.h", LINUX),
    header!("linux/falloc.h", LINUX),
    header!("linux/ppdev.h", LINUX),
    header!("linux/parport.h", LINUX),
    header!("linux/vm_sockets.h", LINUX),
    header!("linux/time_types.h", LINUX),
    header!("linux/errqueue.h", LINUX),
    header!("linux/blkzoned.h", LINUX),
    header!("linux/cdrom.h", LINUX),
    header!("linux/dm-ioctl.h", LINUX),
    header!("linux/hdreg.h", LINUX),
    header!("linux/fd.h", LINUX),
    header!("linux/can.h", LINUX),
    header!("linux/can/raw.h", LINUX),
    header!("linux/can/j1939.h", LINUX),
    header!("netpacket/packet.h", LINUX),
    header!("linux/if_alg.h", LINUX),
    header!("linux/netlink.h", LINUX),
    header!("linux/tipc.h", LINUX),
    header!("linux/qrtr.h", LINUX),
    header!("linux/netfilter.h", LINUX),
    header!("linux/netfilter_ipv4.h", LINUX),
    header!("linux/can/bcm.h", LINUX),
    header!("linux/can/isotp.h", LINUX),
    header!("linux/prctl.h", LINUX),
    // The MinGW identity and the decorator no-ops a unit opts into with
    // `-include msvc_compat.h`; it is empty off Windows.
    header!("msvc_compat.h", ALL_WASI),
    // Legacy alias: <memory.h> predates POSIX's consolidation of
    // mem*/str* under <string.h>. The binding index leaves it out, so
    // the suggestion path names one header for a `mem*` symbol.
    header!("memory.h", ALL_WASI),
];

// Build-time-generated `&[(name, headers)]` sorted by name. Produced
// by `build.rs`'s `emit_binding_to_header_index`, which walks the
// bundled headers once per build and harvests every
// `#pragma binding(<dylib>::<name>, ...)` local symbol plus every
// file-scope function-prototype identifier. Each name's headers are
// in priority-then-lexicographic scan order.
include!(concat!(env!("OUT_DIR"), "/binding_to_header.rs"));

/// The header the B2022 hint names and the auto-include retry includes:
/// the first of the build-time index, which reads every target's
/// declarations at once, that `target` is served and declares `name` on.
pub(super) fn header_declaring(name: &str, target: Target) -> Option<&'static str> {
    first_declaring(name, target, |h| declarations(h, target).contains(name))
}

fn first_declaring(
    name: &str,
    target: Target,
    mut declares: impl FnMut(&'static str) -> bool,
) -> Option<&'static str> {
    let own = headers_declaring(name);
    let mut serves = |h: &'static str| !withheld(h, target) && declares(h);
    // A declaring header the target withholds may reach it through one it
    // serves: Windows has no <alloca.h>, and its <malloc.h> declares alloca.
    own.iter()
        .copied()
        .find(|&h| serves(h))
        .or_else(|| (own.iter().flat_map(|&h| header_includers(h)).copied()).find(|&h| serves(h)))
}

/// The macros spelling the specifiers of a definition `<header>` or a header
/// it includes holds; an includer defines one to take the definition.
pub(crate) fn definition_macros(header: &str) -> &'static [&'static str] {
    DEFINITION_MACROS
        .binary_search_by_key(&header, |&(n, _)| n)
        .ok()
        .map_or(&[], |i| DEFINITION_MACROS[i].1)
}

/// The bundled headers that `#include <header>`.
fn header_includers(header: &str) -> &'static [&'static str] {
    HEADER_INCLUDERS
        .binary_search_by_key(&header, |&(n, _)| n)
        .ok()
        .map_or(&[], |i| HEADER_INCLUDERS[i].1)
}

/// The macros, bindings and file-scope functions and objects of
/// `#include <header>` on `target`, `_GNU_SOURCE` widening glibc's.
fn declarations(header: &str, target: Target) -> alloc::collections::BTreeSet<String> {
    let src = alloc::format!("#define _GNU_SOURCE 1\n#include <{header}>\n");
    let mut pp = Preprocessor::new(target.id_str(), target, "0");
    let Ok(text) = pp.process_probe(&src) else {
        return Default::default();
    };
    let bindings = pp.dylibs.iter().flat_map(|d| d.bindings.iter());
    (pp.macro_names().map(String::from))
        .chain(bindings.map(|b| b.local_name.clone()))
        .chain(file_scope_names(&text).map(String::from))
        .collect()
}

/// The declarators at file scope of preprocessed `text` outside a
/// `typedef`: a name after a specifier, `*`, `)` or a list's `,`, before
/// `(` (a function) or `;`, `,`, `=`, `[` (an object).
fn file_scope_names(text: &str) -> impl Iterator<Item = &str> {
    let mut out = alloc::vec::Vec::new();
    let bytes = text.as_bytes();
    let (mut i, mut braces, mut parens) = (0, 0usize, 0usize);
    let (mut typedef, mut line_start) = (false, true);
    let mut prev: Result<&str, u8> = Err(b';');
    while i < bytes.len() {
        let c = bytes[i];
        if line_start && c == b'#' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        line_start = c == b'\n' || (line_start && c.is_ascii_whitespace());
        match c {
            _ if c.is_ascii_whitespace() => i += 1,
            b'"' | b'\'' => {
                i += 1;
                while i < bytes.len() && bytes[i] != c {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
                i += 1;
                prev = Err(c);
            }
            b'0'..=b'9' => {
                i = word_end(bytes, i);
                prev = Err(c);
            }
            b'_' | b'a'..=b'z' | b'A'..=b'Z' => {
                let start = i;
                i = word_end(bytes, i);
                let w = &text[start..i];
                if braces == 0 && w == "typedef" {
                    typedef = true;
                } else if braces == 0 && !typedef {
                    let next = text[i..].trim_start().bytes().next();
                    let after = matches!(prev, Ok(p) if p != "typedef")
                        || prev == Err(b'*')
                        || prev == Err(b')')
                        || (prev == Err(b',') && parens == 0);
                    let function = next == Some(b'(');
                    let object = parens == 0 && matches!(next, Some(b';' | b',' | b'=' | b'['));
                    if after && (function || object) {
                        out.push(w);
                    }
                }
                prev = Ok(w);
            }
            _ => {
                match c {
                    b'{' => braces += 1,
                    b'}' => braces = braces.saturating_sub(1),
                    b'(' if braces == 0 => parens += 1,
                    b')' if braces == 0 => parens = parens.saturating_sub(1),
                    b';' if braces == 0 => (typedef, parens) = (false, 0),
                    _ => {}
                }
                prev = Err(c);
                i += 1;
            }
        }
    }
    out.into_iter()
}

/// The end of the identifier or pp-number starting at `i`.
fn word_end(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && (bytes[i] == b'_' || bytes[i].is_ascii_alphanumeric()) {
        i += 1;
    }
    i
}

/// Every header declaring `name`, in scan order -- the conventional
/// home first. A name can be bound to different libraries in
/// different headers (`_exit` to msvcrt in `<stdlib.h>`, to the C
/// library in `<unistd.h>`), so a caller resolving a binding for one
/// target has to see them all.
pub(crate) fn headers_declaring(name: &str) -> &'static [&'static str] {
    BINDING_TO_HEADER
        .binary_search_by_key(&name, |&(n, _)| n)
        .ok()
        .map_or(&[], |i| BINDING_TO_HEADER[i].1)
}

/// Every header with a `#pragma binding` whose library symbol is `name`, or
/// whose Mach-O symbol `name` names, where that is not the local name.
pub(crate) fn headers_binding_symbol(name: &str) -> &'static [&'static str] {
    SYMBOL_TO_HEADER
        .binary_search_by_key(&name, |&(n, _)| n)
        .ok()
        .map_or(&[], |i| SYMBOL_TO_HEADER[i].1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The build-time index against the parse of the headers on every
    /// target, with and without `_UNICODE`, `_MBCS` and the Annex K and GNU
    /// extensions: each name the index lists for a header is a function or
    /// object the parse of the header declares, and each function the parse
    /// first declares in the header or a block it includes, through a
    /// declarator its file-scope text spells, is listed. A header a target
    /// withholds is parsed through the headers that include it. What a
    /// macro's expansion declares has no declarator in the text.
    /// Release-only: it parses each header up to fifteen times.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release builds run it")]
    fn the_header_index_lists_the_declarations_each_header_parses_to() {
        use crate::c5::token::Token;
        use alloc::collections::{BTreeMap, BTreeSet};
        use alloc::vec::Vec;
        let text = |h: &str| {
            embedded_headers()
                .iter()
                .find(|e| e.0 == h)
                .map_or("", |e| e.2)
        };
        let mut indexed: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for (name, hs) in BINDING_TO_HEADER {
            for h in *hs {
                indexed.entry(h).or_default().insert(name);
            }
        }
        let configs = ["", "#define _UNICODE 1\n", "#define _MBCS 1\n"];
        let mut wrong = Vec::new();
        for (&h, names) in &indexed {
            let mut files = alloc::vec![h];
            let mut i = 0;
            while i < files.len() {
                for inc in included_blocks(text(files[i])) {
                    if !files.contains(&inc) {
                        files.push(inc);
                    }
                }
                i += 1;
            }
            let spelled: BTreeSet<String> = files
                .iter()
                .flat_map(|f| declarator_words(text(f)))
                .collect();
            let (mut declared, mut listed) = (BTreeSet::new(), BTreeSet::new());
            for target in Target::ALL {
                let mut units = alloc::vec![h];
                let mut j = 0;
                while j < units.len() && withheld(units[j], target) {
                    for &u in header_includers(units[j]) {
                        if !units.contains(&u) {
                            units.push(u);
                        }
                    }
                    j += 1;
                }
                for unit in units.iter().filter(|u| !withheld(u, target)) {
                    for config in configs {
                        let src = alloc::format!(
                            "#define _GNU_SOURCE 1\n#define __STDC_WANT_LIB_EXT1__ 1\n{config}#include <{unit}>\n"
                        );
                        let opts = crate::CompileOptions::default().with_no_entry_point(true);
                        let program = crate::Compiler::with_options(src, target, opts).compile();
                        let Ok(p) = program else { continue };
                        for s in &p.symbols {
                            let function = s.is_fun_entity() || s.class == Token::Sys as i64;
                            if function || s.class == Token::Glo as i64 {
                                declared.insert(s.name.clone());
                            }
                            let file = p.source_files.get(s.binding.decl_file as usize);
                            let here = file.is_some_and(|f| files.contains(&f.as_str()));
                            if function && here && spelled.contains(&s.name) {
                                listed.insert(s.name.clone());
                            }
                        }
                    }
                }
            }
            let phantom = names.iter().filter(|n| !declared.contains(**n));
            let missing = listed.iter().filter(|n| !names.contains(n.as_str()));
            wrong.extend(phantom.map(|n| alloc::format!("{h}: {n} is listed")));
            wrong.extend(missing.map(|n| alloc::format!("{h}: {n} is not listed")));
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// The `__badc_*` blocks `body` includes.
    fn included_blocks(body: &str) -> impl Iterator<Item = &str> {
        body.lines().filter_map(|line| {
            let rest = line.trim_start().strip_prefix('#')?.trim_start();
            let rest = rest
                .strip_prefix("include")?
                .trim_start()
                .strip_prefix('<')?;
            rest.split_once('>')
                .map(|(name, _)| name)
                .filter(|n| n.starts_with("__badc_"))
        })
    }

    /// The identifiers a `(` follows in `body` at file scope, outside
    /// comments and directives.
    fn declarator_words(body: &str) -> alloc::vec::Vec<String> {
        let (mut code, mut in_comment, mut directive) = (String::new(), false, false);
        for line in body.lines() {
            // A directive runs on through its continuation lines.
            let skip = directive || (!in_comment && line.trim_start().starts_with('#'));
            directive = skip && line.ends_with('\\');
            if skip {
                continue;
            }
            let mut rest = line;
            while !rest.is_empty() {
                if in_comment {
                    let Some(end) = rest.find("*/") else { break };
                    (rest, in_comment) = (&rest[end + 2..], false);
                } else if let Some(start) = rest.find("/*") {
                    code.push_str(&rest[..start]);
                    (rest, in_comment) = (&rest[start + 2..], true);
                } else {
                    code.push_str(rest.split("//").next().unwrap_or(""));
                    break;
                }
            }
            code.push('\n');
        }
        let (bytes, mut out, mut i, mut braces) = (code.as_bytes(), alloc::vec::Vec::new(), 0, 0);
        while i < bytes.len() {
            match bytes[i] {
                b'{' => braces += 1,
                b'}' => braces -= 1,
                b'_' | b'a'..=b'z' | b'A'..=b'Z' => {
                    let end = word_end(bytes, i);
                    if braces == 0 && code[end..].trim_start().starts_with('(') {
                        out.push(String::from(&code[i..end]));
                    }
                    i = end;
                    continue;
                }
                _ => {}
            }
            i = word_end(bytes, i).max(i + 1);
        }
        out
    }

    #[test]
    fn every_compiler_header_is_in_the_registry() {
        for name in INTRINSIC_HEADERS.iter().chain(COMPILER_HEADERS) {
            assert!(registry_entry(name).is_some(), "{name}");
        }
    }

    /// The compiler's own headers are the files of `libc/compiler/include`,
    /// and no other file is kept there.
    #[test]
    fn the_compiler_headers_are_the_compiler_include_directory() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("libc/compiler/include");
        let mut on_disk: alloc::vec::Vec<String> = std::fs::read_dir(&dir)
            .expect("libc/compiler/include")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        on_disk.sort();
        let mut listed: alloc::vec::Vec<String> = INTRINSIC_HEADERS
            .iter()
            .chain(COMPILER_HEADERS)
            .map(|n| String::from(*n))
            .collect();
        listed.sort();
        assert_eq!(on_disk, listed);
    }

    #[cfg(feature = "headers")]
    #[test]
    fn header_declaring_finds_printf_in_stdio() {
        assert_eq!(
            header_declaring("printf", Target::LinuxX64),
            Some("stdio.h")
        );
    }

    #[cfg(feature = "headers")]
    #[test]
    fn header_declaring_finds_malloc_in_stdlib() {
        assert_eq!(
            header_declaring("malloc", Target::LinuxX64),
            Some("stdlib.h")
        );
    }

    #[cfg(feature = "headers")]
    #[test]
    fn header_declaring_finds_strlen_in_string() {
        assert_eq!(
            header_declaring("strlen", Target::LinuxX64),
            Some("string.h")
        );
    }

    /// A `__badc_*.h` block's names count for the headers that include it.
    /// A name whose declaring header a target withholds resolves through a
    /// served header that includes it: Windows ships no <alloca.h>, and its
    /// <malloc.h> declares `alloca` and `_alloca`.
    #[cfg(feature = "headers")]
    #[test]
    fn header_declaring_falls_back_to_a_served_includer() {
        for t in [Target::WindowsX64, Target::WindowsAarch64] {
            assert_eq!(header_declaring("alloca", t), Some("malloc.h"), "{t:?}");
            assert_eq!(header_declaring("_alloca", t), Some("malloc.h"), "{t:?}");
        }
        assert_eq!(
            header_declaring("alloca", Target::LinuxX64),
            Some("alloca.h")
        );
        assert_eq!(header_declaring("_alloca", Target::LinuxX64), None);
    }

    #[cfg(feature = "headers")]
    #[test]
    fn header_declaring_credits_a_block_to_its_includers() {
        assert_eq!(headers_declaring("_wcsrev"), ["string.h", "wchar.h"]);
        for t in [Target::WindowsX64, Target::WindowsAarch64] {
            assert_eq!(header_declaring("_wcsrev", t), Some("string.h"));
        }
        assert_eq!(header_declaring("_wcsrev", Target::LinuxX64), None);
    }

    #[cfg(feature = "headers")]
    #[test]
    fn header_declaring_finds_pthread_create() {
        assert_eq!(
            header_declaring("pthread_create", Target::LinuxX64),
            Some("pthread.h")
        );
    }

    #[cfg(feature = "headers")]
    #[test]
    fn header_declaring_finds_socket() {
        assert_eq!(
            header_declaring("socket", Target::LinuxX64),
            Some("sys/socket.h")
        );
    }

    #[cfg(feature = "headers")]
    #[test]
    fn header_declaring_finds_pread64() {
        // glibc large-file variants. Some code references them by name
        // (e.g. under a USE_PREAD64 build flag); without the prototype they
        // are implicitly declared and the address-of trampoline forwards no
        // arguments.
        assert_eq!(
            header_declaring("pread64", Target::LinuxX64),
            Some("unistd.h")
        );
        assert_eq!(
            header_declaring("pwrite64", Target::LinuxX64),
            Some("unistd.h")
        );
    }

    #[cfg(feature = "headers")]
    #[test]
    fn header_declaring_finds_functions_a_header_defines() {
        // A library function a header provides as a `static inline`
        // definition rather than a prototype is found the same way.
        assert_eq!(
            header_declaring("copysign", Target::LinuxX64),
            Some("math.h")
        );
        assert_eq!(
            header_declaring("strnlen", Target::LinuxX64),
            Some("string.h")
        );
        assert_eq!(
            header_declaring("imaxabs", Target::LinuxX64),
            Some("inttypes.h")
        );
    }

    #[test]
    fn header_declaring_returns_none_for_unknown() {
        assert_eq!(
            header_declaring("definitely_not_in_any_header", Target::LinuxX64),
            None
        );
    }

    #[test]
    fn header_declaring_doesnt_match_prefix() {
        // `print` is not declared anywhere; it's a prefix of
        // `printf` but the trailing `(` and the binding ` ::printf,`
        // pattern guard against false hits.
        assert_eq!(header_declaring("print", Target::LinuxX64), None);
    }

    /// `header`, then each name's address taken, or (`!declared`) the name
    /// defined anew, which conflicts with a declaration or macro of it.
    fn probe(header: &str, names: &[&str], declared: bool) -> alloc::string::String {
        let mut s = alloc::format!("#define _GNU_SOURCE 1\n#include <{header}>\n");
        for (k, n) in names.iter().enumerate() {
            s += &if declared {
                alloc::format!(
                    "#ifndef {n}\nvoid *__badc_probe_{k}(void) {{ return (void *)&{n}; }}\n#endif\n"
                )
            } else {
                alloc::format!(
                    "#ifdef {n}\n#error {n}\n#endif\nstruct __badc_probe_{k} {{ char c; }} {n};\n"
                )
            };
        }
        s
    }

    /// The names whose probe does not compile, found by halving.
    fn failing<'a>(
        target: Target,
        header: &str,
        names: &[&'a str],
        declared: bool,
    ) -> alloc::vec::Vec<&'a str> {
        use crate::{CompileOptions, Compiler};
        let opts = CompileOptions::default().with_no_entry_point(true);
        let src = probe(header, names, declared);
        if names.is_empty() || Compiler::with_options(src, target, opts).compile().is_ok() {
            return alloc::vec::Vec::new();
        }
        if names.len() == 1 {
            return names.to_vec();
        }
        let (a, b) = names.split_at(names.len() / 2);
        let mut out = failing(target, header, a, declared);
        out.extend(failing(target, header, b, declared));
        out
    }

    /// For every name of the build-time index and every target, the header
    /// the hint names declares the name there, and every served header the
    /// index lists ahead of it, or at all when no hint is given, does not,
    /// as the compiler's own declarations decide. The probes compile
    /// every served header, including intrinsic headers with inline asm.
    #[cfg(all(feature = "headers", feature = "inline-asm"))]
    #[test]
    fn include_hints_name_a_header_declaring_the_name_on_the_target() {
        use alloc::collections::BTreeMap;
        let mut failures = alloc::vec::Vec::new();
        for target in Target::ALL {
            let mut declaring: BTreeMap<&str, alloc::vec::Vec<&str>> = BTreeMap::new();
            let mut passed_over: BTreeMap<&str, alloc::vec::Vec<&str>> = BTreeMap::new();
            let mut seen = BTreeMap::new();
            for &(name, headers) in BINDING_TO_HEADER {
                let hint = first_declaring(name, target, |h| {
                    (seen.entry(h).or_insert_with(|| declarations(h, target))).contains(name)
                });
                for &h in headers.iter().filter(|h| !withheld(h, target)) {
                    if Some(h) == hint {
                        declaring.entry(h).or_default().push(name);
                        break;
                    }
                    passed_over.entry(h).or_default().push(name);
                }
            }
            for (h, names) in &declaring {
                for n in failing(target, h, names, true) {
                    failures.push(alloc::format!(
                        "{}: <{h}> hinted, not declaring {n}",
                        target.id_str()
                    ));
                }
            }
            // A type's name conflicts too, and has no address.
            for (h, names) in &passed_over {
                let conflicting = failing(target, h, names, false);
                for n in conflicting
                    .iter()
                    .filter(|n| failing(target, h, &[n], true).is_empty())
                {
                    failures.push(alloc::format!(
                        "{}: <{h}> passed over, declaring {n}",
                        target.id_str()
                    ));
                }
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    fn ids(set: TargetSet) -> alloc::vec::Vec<&'static str> {
        (Target::ALL.iter().filter(|t| set.contains(**t)))
            .map(|t| t.id_str())
            .collect()
    }

    /// Each entry is served on the targets whose reference toolchain ships
    /// it -- the `y` and `p` cells of `libc/header-targets.txt`, which
    /// `scripts/measure_header_targets.py` writes -- without those
    /// `SHORT_OF_REFERENCE` gives a reason for, and on those
    /// `BEYOND_REFERENCE` gives a reason for, which the reference lacks.
    #[cfg(feature = "headers")]
    #[test]
    fn target_sets_match_the_measured_reference() {
        const TABLE: &str = include_str!("../../libc/header-targets.txt");
        let columns: alloc::vec::Vec<Target> = (TABLE.lines())
            .find_map(|l| l.strip_prefix("# name\t"))
            .expect("the table names its columns")
            .split('\t')
            .map(|id| Target::parse(Some(id)).expect("a target id"))
            .collect();
        // Each header's targets with a cell among `cells`.
        let targets = |line: &str, cells: &[&str]| {
            (columns.iter().zip(line.split('\t').skip(1)))
                .filter(|(_, cell)| cells.contains(cell))
                .fold(TargetSet(0), |set, (t, _)| set.or(TargetSet::of(*t)))
        };
        let mut rows = alloc::collections::BTreeMap::new();
        for line in TABLE.lines().filter(|l| !l.starts_with('#')) {
            let name = line.split('\t').next().expect("a name");
            rows.insert(name, (targets(line, &["y", "p"]), targets(line, &["f"])));
        }
        let measured_mask = columns
            .iter()
            .fold(TargetSet(0), |set, t| set.or(TargetSet::of(*t)));
        let mut failures = alloc::vec::Vec::new();
        for &(name, targets, _) in embedded_headers() {
            let Some((measured, refused)) = rows.remove(name) else {
                failures.push(alloc::format!("{name}: no measurement"));
                continue;
            };
            let beyond = (BEYOND_REFERENCE.iter().filter(|e| e.0 == name))
                .fold(TargetSet(0), |set, e| set.or(e.1))
                .or(if UMBRELLA_ONLY.contains(&name) {
                    TargetSet(X86_64.0 & refused.0)
                } else {
                    TargetSet(0)
                });
            if beyond.0 & measured.0 != 0 {
                failures.push(alloc::format!(
                    "{name}: a reason recorded where the reference ships it"
                ));
            }
            let short = (SHORT_OF_REFERENCE.iter().filter(|e| e.0 == name))
                .fold(TargetSet(0), |set, e| set.or(e.1));
            if short.0 & !measured.0 != 0 {
                failures.push(alloc::format!(
                    "{name}: a reason recorded where the reference lacks it"
                ));
            }
            let checked = TargetSet(targets.0 & measured_mask.0);
            if checked != TargetSet(measured.0 & !short.0).or(beyond) {
                failures.push(alloc::format!(
                    "{name}: served on {:?}, measured {:?}, beyond the reference {:?}, \
                     short of it {:?}",
                    ids(checked),
                    ids(measured),
                    ids(beyond),
                    ids(short)
                ));
            }
        }
        failures.extend(
            rows.keys()
                .map(|n| alloc::format!("{n}: measured, not in the registry")),
        );
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// Every registry header compiles alone, with and without `_GNU_SOURCE`,
    /// on every target it is served on, and is not found on the others.
    #[cfg(all(feature = "headers", feature = "inline-asm"))]
    #[test]
    fn every_embedded_header_compiles_where_it_is_served() {
        use crate::{CompileOptions, Compiler, Target};
        let mut failures = alloc::vec::Vec::new();
        for target in Target::ALL {
            for &(name, targets, _) in embedded_headers() {
                for prefix in ["", "#define _GNU_SOURCE 1\n"] {
                    let src = alloc::format!("{prefix}#include <{name}>\n");
                    let opts = CompileOptions::default().with_no_entry_point(true);
                    let result = Compiler::with_options(src, target, opts).compile();
                    let fine = match &result {
                        Ok(_) => targets.contains(target),
                        Err(e) => {
                            !targets.contains(target) && alloc::format!("{e}").contains("[B1010]")
                        }
                    };
                    if !fine {
                        let msg = result
                            .err()
                            .map(|e| alloc::format!("{e}"))
                            .unwrap_or_default();
                        failures.push(alloc::format!(
                            "{} <{name}> {prefix:?}: {msg}",
                            target.id_str()
                        ));
                    }
                }
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// The Windows SDK's sal.h, concurrencysal.h, specstrings.h and
    /// driverspecs.h define these names as object-like macros, and under
    /// `--msvc` they precede the compiler's headers (winnt.h includes
    /// `<intrin.h>`), so no compiler header may use one as an identifier.
    #[cfg(all(feature = "headers", feature = "inline-asm"))]
    #[test]
    fn compiler_headers_compile_after_the_sdk_annotation_macros() {
        use crate::{CompileOptions, Compiler, Target};
        const SAL: &str = "\
            __allocator __analysis_noreturn __bound __callback __checkReturn __deref \
            __deref_in __deref_in_opt __deref_in_opt_out __deref_inout __deref_inout_nz \
            __deref_inout_nz_opt __deref_inout_opt __deref_inout_z __deref_inout_z_opt \
            __deref_nonvolatile __deref_opt_in __deref_opt_in_opt __deref_opt_inout \
            __deref_opt_inout_nz __deref_opt_inout_nz_opt __deref_opt_inout_opt \
            __deref_opt_inout_z __deref_opt_inout_z_opt __deref_opt_out __deref_opt_out_nz_opt \
            __deref_opt_out_opt __deref_opt_out_z __deref_opt_out_z_opt __deref_out \
            __deref_out_bound __deref_out_nz __deref_out_nz_opt __deref_out_opt __deref_out_z \
            __deref_out_z_opt __deref_volatile __drv_IoGetDmaAdapter __drv_KMDF __drv_NDIS \
            __drv_WDM __drv_acquiresCancelSpinLock __drv_acquiresCriticalRegion \
            __drv_acquiresPriorityRegion __drv_aliasesMem __drv_constant \
            __drv_dispatchType_other __drv_floatRestored __drv_floatSaved __drv_floatUsed \
            __drv_inTry __drv_interlocked __drv_isCancelIRQL __drv_isObjectPointer \
            __drv_mustHoldCancelSpinLock __drv_mustHoldCriticalRegion \
            __drv_mustHoldPriorityRegion __drv_neverHoldCancelSpinLock \
            __drv_neverHoldCriticalRegion __drv_neverHoldPriorityRegion __drv_nonConstant \
            __drv_notInTry __drv_notPointer __drv_raisesIRQL __drv_releasesCancelSpinLock \
            __drv_releasesCriticalRegion __drv_releasesPriorityRegion __drv_restoresIRQL \
            __drv_sameIRQL __drv_savesIRQL __drv_typeBitset __drv_typeCond __drv_typeConst \
            __drv_typeExpr __drv_useCancelIRQL __encoded_array __encoded_pointer __exceptthat \
            __fallthrough __field_encoded_array __field_encoded_pointer __field_nullterminated \
            __format_string __gdi_entry __in __in_bound __in_nz __in_nz_opt __in_opt __in_z \
            __in_z_opt __inner_allocator __inner_exceptthat __inout __inout_nz __inout_nz_opt \
            __inout_opt __inout_z __inout_z_opt __interlocked __internal_kernel_driver \
            __kernel_code __kernel_driver __kernel_entry __maybenull __maybevalid \
            __no_competing_thread __nonvolatile __nothrow __notnull __notvalid __null \
            __nullnullterminated __nullterminated __out __out_bound __out_nz __out_nz_opt \
            __out_opt __out_z __out_z_opt __override __possibly_notnullterminated __post \
            __post_deref_except_maybenull __post_except_maybenull __post_invalid \
            __post_nullnullterminated __pre __pre_deref_except_maybenull \
            __pre_except_maybenull __prefast_operator_new_null __prefast_operator_new_throws \
            __readonly __refparam __requires_no_locks_held __reserved __rpc_entry \
            __specstrings __useHeader __user_code __user_driver __valid __valueUndefined \
            __volatile";
        let sal: alloc::string::String = SAL
            .split_whitespace()
            .map(|n| alloc::format!("#define {n}\n"))
            .collect();
        let mut failures = alloc::vec::Vec::new();
        for target in Target::ALL.into_iter().filter(|t| t.is_windows()) {
            for &(name, targets, _) in embedded_headers() {
                if !compiler_header(name) || !targets.contains(target) {
                    continue;
                }
                let src = alloc::format!("{sal}#include <{name}>\n");
                let opts = CompileOptions::default()
                    .with_no_entry_point(true)
                    .with_msvc(true);
                if let Err(e) = Compiler::with_options(src, target, opts).compile() {
                    failures.push(alloc::format!("{} <{name}>: {e}", target.id_str()));
                }
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// The C99 library functions a target lacked a declaration for are
    /// declared on every target with the standard type (C99 7.12, 7.19.6.14).
    #[cfg(feature = "headers")]
    #[test]
    fn c99_functions_are_declared_on_every_target() {
        use crate::{CompileOptions, Compiler, Target};
        const DECLS: &[(&str, &str)] = &[
            ("sinhf", "float (*)(float)"),
            ("coshf", "float (*)(float)"),
            ("tanhf", "float (*)(float)"),
            ("log2f", "float (*)(float)"),
            ("exp2f", "float (*)(float)"),
            ("frexpf", "float (*)(float, int *)"),
            ("ldexpf", "float (*)(float, int)"),
            ("modff", "float (*)(float, float *)"),
            ("lrintf", "long (*)(float)"),
            ("llrintf", "long long (*)(float)"),
            ("lroundf", "long (*)(float)"),
            ("llroundf", "long long (*)(float)"),
            ("vsscanf", "int (*)(const char *, const char *, va_list)"),
        ];
        let mut src = alloc::string::String::from(
            "#include <math.h>\n#include <stdarg.h>\n#include <stdio.h>\n",
        );
        for (name, ty) in DECLS {
            src.push_str(&alloc::format!(
                "_Static_assert(_Generic(&{name}, {ty}: 1, default: 0), \"{name}\");\n"
            ));
        }
        for target in Target::NATIVE {
            let opts = CompileOptions::default().with_no_entry_point(true);
            if let Err(e) = Compiler::with_options(src.clone(), target, opts).compile() {
                panic!("{}: {e}", target.id_str());
            }
        }
    }

    /// The POSIX declarations take POSIX's types on the Linux and macOS
    /// targets, as glibc's and Darwin's headers give them.
    #[cfg(feature = "headers")]
    #[test]
    fn posix_declarations_take_posix_types() {
        use crate::{CompileOptions, Compiler, Target};
        const DECLS: &[(&str, &str)] = &[
            ("&dlopen", "void *(*)(const char *, int)"),
            ("&dlsym", "void *(*)(void *, const char *)"),
            ("&dlclose", "int (*)(void *)"),
            ("&truncate", "int (*)(const char *, off_t)"),
            ("&ftruncate", "int (*)(int, off_t)"),
            ("&umask", "mode_t (*)(mode_t)"),
            ("&chmod", "int (*)(const char *, mode_t)"),
            ("&fchmod", "int (*)(int, mode_t)"),
            ("&mkdir", "int (*)(const char *, mode_t)"),
            ("&usleep", "int (*)(useconds_t)"),
            ("(id_t)0", "unsigned int"),
            ("(useconds_t)0", "unsigned int"),
            ("(socklen_t)0", "unsigned int"),
        ];
        for (target, mode) in [
            (Target::LinuxX64, "unsigned int"),
            (Target::LinuxAarch64, "unsigned int"),
            (Target::MacOSAarch64, "unsigned short"),
        ] {
            let mut src = alloc::string::String::from(
                "#include <dlfcn.h>\n#include <sys/types.h>\n#include <unistd.h>\n",
            );
            let mode_row = [("(mode_t)0", mode)];
            for (expr, ty) in DECLS.iter().chain(&mode_row) {
                src.push_str(&alloc::format!(
                    "_Static_assert(_Generic({expr}, {ty}: 1, default: 0), \"{expr}\");\n"
                ));
            }
            let opts = CompileOptions::default().with_no_entry_point(true);
            if let Err(e) = Compiler::with_options(src, target, opts).compile() {
                panic!("{}: {e}", target.id_str());
            }
        }
    }

    /// The C99 and POSIX functions of no parameters are declared with a
    /// prototype, so a call passing an argument is diagnosed (C99
    /// 6.5.2.2p2), and the POSIX id functions return uid_t, gid_t and pid_t,
    /// the ids unsigned on Linux and macOS as their C libraries have them.
    #[cfg(feature = "headers")]
    #[test]
    fn parameterless_library_functions_are_prototyped() {
        use crate::{CompileOptions, Compiler, Target};
        let c99 = ["getchar", "rand", "clock", "errno_location", "abort"];
        let posix = [
            "getuid",
            "geteuid",
            "getgid",
            "getegid",
            "getpid",
            "getppid",
            "fork",
            "vfork",
            "sync",
            "dlerror",
            "pthread_self",
            "getpwent",
            "setpwent",
            "endpwent",
        ];
        let shadow = ["getspent", "setspent", "endspent"];
        for target in Target::NATIVE {
            let posix_target = !target.is_windows();
            let linux = matches!(target, Target::LinuxX64 | Target::LinuxAarch64);
            let mut src = alloc::string::String::from(
                "#include <errno.h>\n#include <stdio.h>\n#include <stdlib.h>\n#include <time.h>\n",
            );
            let mut names: alloc::vec::Vec<&str> = alloc::vec::Vec::new();
            if posix_target {
                src.push_str(
                    "#include <dlfcn.h>\n#include <pthread.h>\n#include <pwd.h>\n\
                     #include <unistd.h>\n\
                     _Static_assert((uid_t)-1 > 0 && (gid_t)-1 > 0, \"unsigned ids\");\n\
                     _Static_assert(_Generic(getuid(), uid_t: 1, default: 0)\n\
                       && _Generic(geteuid(), uid_t: 1, default: 0)\n\
                       && _Generic(getgid(), gid_t: 1, default: 0)\n\
                       && _Generic(getegid(), gid_t: 1, default: 0)\n\
                       && _Generic(getpid(), pid_t: 1, default: 0)\n\
                       && _Generic(fork(), pid_t: 1, default: 0), \"id types\");\n",
                );
                names.extend(posix);
            }
            if linux {
                src.push_str("#include <shadow.h>\n");
                names.extend(shadow);
            }
            names.extend(c99);
            let opts = || CompileOptions::default().with_no_entry_point(true);
            Compiler::with_options(src.clone(), target, opts())
                .compile()
                .unwrap_or_else(|e| panic!("{}: {e}\n{src}", target.id_str()));
            // A call with an argument too many violates C99 6.5.2.2p2 only
            // against a prototype, and the error ends the compile.
            for name in &names {
                let unit = alloc::format!("{src}void calls(void) {{ (void){name}(0); }}\n");
                let err = Compiler::with_options(unit, target, opts())
                    .compile()
                    .expect_err(name)
                    .to_string();
                let text =
                    alloc::format!("too many arguments to `{name}` (expected 0, got at least 1)");
                assert!(err.contains(&text), "{}: {name}: {err}", target.id_str());
            }
        }
    }

    /// mingw-w64's `<windows.h>` brings the x86 intrinsics on x86-64, through
    /// winnt.h's `<x86intrin.h>`; the SDK's, which `--msvc` follows, does not.
    #[cfg(all(feature = "headers", feature = "inline-asm"))]
    #[test]
    fn windows_h_brings_the_x86_intrinsics_as_mingw_does() {
        use crate::{CompileOptions, Compiler, Target};
        let src = "#include <windows.h>\n\
                   __attribute__((target(\"avx\"))) __m256 add8(__m256 a, __m256 b)\n\
                   { return _mm256_add_ps(a, b); }\n\
                   __m128i add4(__m128i a, __m128i b) { return _mm_add_epi32(a, b); }\n\
                   unsigned long long tsc(void) { return __rdtsc(); }\n";
        let compile = |msvc: bool| {
            let opts = CompileOptions::default()
                .with_no_entry_point(true)
                .with_msvc(msvc);
            Compiler::with_options(src.to_string(), Target::WindowsX64, opts).compile()
        };
        if let Err(e) = compile(false) {
            panic!("mingw-w64: {e}");
        }
        assert!(compile(true).is_err(), "the SDK's windows.h has no __m256");
    }

    /// `<windows.h>` alone declares what the SDK's and mingw-w64's bring:
    /// <ctype.h> and <string.h> always, <stdlib.h> unless
    /// WIN32_LEAN_AND_MEAN -- except through mingw-w64's x86-64
    /// `<x86intrin.h>`, whose <mm_malloc.h> includes it. A unit calling
    /// them needs no auto-included header, and none of the orders with
    /// those headers and msvc_compat.h collides.
    #[cfg(all(feature = "headers", feature = "inline-asm"))]
    #[test]
    fn windows_h_brings_the_c_runtime_headers_the_sdk_does() {
        use crate::{CompileOptions, Compiler, Target};
        let calls = "unsigned long long f(char *d, const char *s, const wchar_t *w) {\n\
                     memcpy(d, s, 4); memset(d, 0, 2);\n\
                     return strlen(s) + wcslen(w) + (unsigned)isalpha(*s); }\n";
        let stdlib = "void *g(void) { return malloc(8); }\n";
        let compile_as = |src: &str, t: Target, force: &[&str], msvc: bool| {
            let opts = CompileOptions::default()
                .with_no_entry_point(true)
                .with_msvc(msvc)
                .with_force_includes(force.iter().map(|s| (*s).into()).collect());
            Compiler::with_options(src.to_string(), t, opts).compile()
        };
        let compile = |src: &str, t: Target, force: &[&str]| compile_as(src, t, force, false);
        for t in [Target::WindowsX64, Target::WindowsAarch64] {
            let src = alloc::format!("#include <windows.h>\n{calls}{stdlib}");
            for force in [&[][..], &["msvc_compat.h"]] {
                let p = compile(&src, t, force).unwrap_or_else(|e| panic!("{t:?}: {e}"));
                assert!(
                    p.warnings.is_empty() && p.notes.is_empty(),
                    "{t:?} {force:?}: {:?} {:?}",
                    p.warnings,
                    p.notes
                );
            }
            let lean = alloc::format!("#define WIN32_LEAN_AND_MEAN\n#include <windows.h>\n{calls}");
            let p = compile(&lean, t, &[]).unwrap_or_else(|e| panic!("{t:?}: {e}"));
            assert!(p.notes.is_empty(), "{t:?}: {:?}", p.notes);
            let lean = alloc::format!("{lean}{stdlib}");
            for msvc in [false, true] {
                let p = compile_as(&lean, t, &[], msvc).unwrap_or_else(|e| panic!("{t:?}: {e}"));
                let sdk = msvc || t == Target::WindowsAarch64;
                let noted = p.notes.iter().any(|n| n.contains("<stdlib.h>"));
                assert_eq!(noted, sdk, "{t:?} msvc {msvc}: {:?}", p.notes);
            }
            let headers = [
                "<string.h>",
                "<stdlib.h>",
                "<ctype.h>",
                "<wchar.h>",
                "<intrin.h>",
            ];
            for first in [true, false] {
                let mut src = alloc::string::String::new();
                if first {
                    src += "#include <windows.h>\n";
                }
                for h in headers {
                    src += &alloc::format!("#include {h}\n");
                }
                if !first {
                    src += "#include <windows.h>\n";
                }
                src += calls;
                src += stdlib;
                for force in [&[][..], &["msvc_compat.h"]] {
                    let p = compile(&src, t, force).unwrap_or_else(|e| panic!("{t:?}: {e}\n{src}"));
                    assert!(
                        p.warnings.is_empty() && p.notes.is_empty(),
                        "{t:?} {force:?}: {:?} {:?}\n{src}",
                        p.warnings,
                        p.notes
                    );
                }
            }
        }
    }

    /// On the PE targets `wcstok` is C99's three-argument function, defined by
    /// the runtime rather than bound to msvcrt.dll's two-argument export; the
    /// two-argument form is `_wcstok`, and `wcstok` only under the UCRT's
    /// `_CRT_NON_CONFORMING_WCSTOK`, with <string.h> and <wchar.h> in either
    /// order.
    #[cfg(feature = "headers")]
    #[test]
    fn wcstok_is_c99s_and_the_two_argument_form_is_asked_for() {
        use crate::c5::token::Token;
        use crate::{CompileOptions, Compiler, Target};
        let compile = |src: &str, t: Target| {
            let opts = CompileOptions::default().with_no_entry_point(true);
            Compiler::with_options(src.to_string(), t, opts).compile()
        };
        for t in [Target::WindowsX64, Target::WindowsAarch64] {
            for headers in [
                "#include <string.h>\n#include <wchar.h>\n",
                "#include <wchar.h>\n#include <string.h>\n",
            ] {
                let c99 = alloc::format!(
                    "{headers}wchar_t *f(wchar_t *s, wchar_t **p) {{ return wcstok(s, L\" \", p); }}\n\
                     wchar_t *g(wchar_t *s) {{ return _wcstok(s, L\" \"); }}\n"
                );
                let program = compile(&c99, t).unwrap_or_else(|e| panic!("{t:?}: {e}"));
                assert!(program.warnings.is_empty(), "{t:?}: {:?}", program.warnings);
                for name in ["wcstok", "_wcstok"] {
                    let sym = program.symbols.iter().find(|s| s.name == name);
                    assert!(
                        sym.is_some_and(|s| s.class == Token::Fun as i64),
                        "{t:?}: `{name}` is no runtime function"
                    );
                }
                let two = alloc::format!(
                    "{headers}wchar_t *f(wchar_t *s) {{ return wcstok(s, L\" \"); }}\n"
                );
                let err = compile(&two, t).expect_err("two arguments to C99's wcstok");
                assert!(
                    err.to_string().contains("too few arguments"),
                    "{t:?}: {err}"
                );
                let legacy = alloc::format!("#define _CRT_NON_CONFORMING_WCSTOK\n{two}");
                let program = compile(&legacy, t).unwrap_or_else(|e| panic!("{t:?}: {e}"));
                assert!(program.warnings.is_empty(), "{t:?}: {:?}", program.warnings);
            }
        }
    }

    /// The Windows CRT block declares its entry points with the SDK's
    /// prototypes -- a call with one argument too many is an error against
    /// the declared count -- and msvcrt's `__argc`, `__argv` and `__wargv`
    /// as the objects they are, which a reference reads through the import.
    #[cfg(all(feature = "headers", feature = "inline-asm"))]
    #[test]
    fn windows_crt_declarations_are_prototypes() {
        use crate::{CompileOptions, Compiler, Target};
        const FNS: &[(&str, usize)] = &[
            ("localtime_s", 2),
            ("gmtime_s", 2),
            ("ctime_s", 3),
            ("asctime_s", 3),
            ("strerror_s", 3),
            ("_strdup", 1),
            ("_strnicmp", 3),
            ("_stricmp", 2),
            ("_get_errno", 1),
            ("_set_errno", 1),
            ("_errno", 0),
            ("__getmainargs", 5),
            ("_getch", 0),
            ("_kbhit", 0),
            ("_getpid", 0),
            ("__iob_func", 0),
            ("WSACleanup", 0),
        ];
        for target in [Target::WindowsX64, Target::WindowsAarch64] {
            let mut src = alloc::string::String::from(
                "#include <stdio.h>\n#include <string.h>\n#include <conio.h>\n\
                 #include <winsock2.h>\n\
                 _Static_assert(_Generic(&__argc, int *: 1, default: 0)\n\
                   && _Generic(&__argv, char ***: 1, default: 0)\n\
                   && _Generic(&__wargv, wchar_t ***: 1, default: 0), \"data exports\");\n\
                 void calls(void) {\n",
            );
            src.push_str("}\n");
            let opts = || CompileOptions::default().with_no_entry_point(true);
            Compiler::with_options(src.clone(), target, opts())
                .compile()
                .unwrap_or_else(|e| panic!("{}: {e}\n{src}", target.id_str()));
            for (name, n) in FNS {
                let args = alloc::vec!["0"; n + 1].join(", ");
                let unit = alloc::format!("{src}void more(void) {{ (void){name}({args}); }}\n");
                let err = Compiler::with_options(unit, target, opts())
                    .compile()
                    .expect_err(name)
                    .to_string();
                let text = alloc::format!(
                    "too many arguments to `{name}` (expected {n}, got at least {})",
                    n + 1
                );
                assert!(err.contains(&text), "{}: {name}: {err}", target.id_str());
            }
        }
    }

    /// <windows.h> defines the virtual-key codes, the mouse, IME, browser,
    /// media, OEM and gamepad ranges included.
    #[cfg(all(feature = "headers", feature = "inline-asm"))]
    #[test]
    fn windows_defines_the_virtual_key_codes() {
        use crate::{Compiler, Target};
        let src = "#include <windows.h>\n\
                   _Static_assert(VK_LBUTTON == 0x01 && VK_MENU == 0x12 && VK_HANGUL == 0x15\n\
                     && VK_APPS == 0x5D && VK_F24 == 0x87 && VK_LMENU == 0xA4\n\
                     && VK_BROWSER_BACK == 0xA6 && VK_OEM_1 == 0xBA && VK_GAMEPAD_A == 0xC3\n\
                     && VK_PACKET == 0xE7 && VK_OEM_CLEAR == 0xFE, \"virtual-key codes\");\n\
                   int main(void) { return 0; }\n";
        for target in [Target::WindowsX64, Target::WindowsAarch64] {
            if let Err(e) = Compiler::with_target(src.to_string(), target).compile() {
                panic!("{target:?}: {e}");
            }
        }
    }

    /// <linux/mman.h> gives the kernel's flags and agrees with <sys/mman.h>
    /// in either include order: no redefinition, the UAPI headers' values.
    #[cfg(feature = "headers")]
    #[test]
    fn linux_mman_agrees_with_sys_mman_in_either_order() {
        use crate::{CompileOptions, Compiler, Target};
        for (target, arch) in [
            (Target::LinuxX64, "MAP_32BIT == 0x40"),
            (Target::LinuxAarch64, "PROT_BTI == 0x10"),
        ] {
            for (first, second) in [
                ("sys/mman.h", "linux/mman.h"),
                ("linux/mman.h", "sys/mman.h"),
            ] {
                let src = alloc::format!(
                    "#include <{first}>\n#include <{second}>\n\
                     _Static_assert(MLOCK_ONFAULT == 1 && PROT_READ == 1 && MREMAP_MAYMOVE == 1\n\
                       && MAP_HUGE_2MB == (21U << 26) && sizeof(struct cachestat) == 40\n\
                       && {arch}, \"mman\");\n"
                );
                let opts = CompileOptions::default().with_no_entry_point(true);
                let program = Compiler::with_options(src, target, opts)
                    .compile()
                    .unwrap_or_else(|e| panic!("{target:?} {first} then {second}: {e}"));
                assert!(
                    program.warnings.is_empty(),
                    "{target:?}: {:?}",
                    program.warnings
                );
            }
        }
    }

    /// A program may repeat the C99 and POSIX prototypes after the bundled
    /// headers on every target with no redeclaration diagnostic.
    #[cfg(feature = "headers")]
    #[test]
    fn standard_redeclarations_compose_with_the_bundled_headers() {
        use crate::badc_codegen::diag::Code;
        use crate::{CompileOptions, Compiler, Target};
        const SRC: &str = include_str!("../../tests/fixtures/libc/standard_prototypes.h");
        let mut failures = alloc::vec::Vec::new();
        for target in Target::NATIVE {
            let opts = CompileOptions::default().with_no_entry_point(true);
            match Compiler::with_options(SRC.into(), target, opts).compile() {
                Err(err) => failures.push(alloc::format!("{}: {err}", target.id_str())),
                Ok(program) => failures.extend(
                    program
                        .warnings
                        .iter()
                        .filter(|w| w.code == Code::REDECLARATION_MISMATCH)
                        .map(|w| alloc::format!("{}: {w}", target.id_str())),
                ),
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// A program may repeat the Win32 prototypes after the bundled
    /// `<windows.h>` with the SDK's types, spelled through the SDK's
    /// typedefs or out in full, with no redeclaration
    /// diagnostic on either Windows target.
    #[cfg(all(feature = "headers", feature = "inline-asm"))]
    #[test]
    fn win32_redeclarations_compose_with_the_bundled_windows_h() {
        use crate::badc_codegen::diag::Code;
        use crate::{CompileOptions, Compiler, Target};
        const SRC: &str = include_str!("../../tests/fixtures/libc/win32_prototypes.h");
        let mut failures = alloc::vec::Vec::new();
        for target in [Target::WindowsX64, Target::WindowsAarch64] {
            let opts = CompileOptions::default().with_no_entry_point(true);
            match Compiler::with_options(SRC.into(), target, opts).compile() {
                Err(err) => failures.push(alloc::format!("{}: {err}", target.id_str())),
                Ok(program) => failures.extend(
                    program
                        .warnings
                        .iter()
                        .filter(|w| w.code == Code::REDECLARATION_MISMATCH)
                        .map(|w| alloc::format!("{}: {w}", target.id_str())),
                ),
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }
}
