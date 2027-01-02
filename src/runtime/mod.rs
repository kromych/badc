//! Embedded runtime C sources auto-linked into the native
//! link path.
//!
//! Mirrors `embedded_headers`: each entry is `include_str!`'d
//! at build time so the runtime ships inside the badc binary
//! and the link path doesn't need to read the filesystem. The
//! native-link driver compiles each `(name, body)` to a
//! native ELF ET_REL alongside the user's translation units.
//!
//! Single registry [`EMBEDDED_RUNTIME`]. Its one source
//! (`runtime.c`) gates its sections on the driver-defined
//! `__BADC_C5_START__` (an entry stub is emitted -- hosted executables
//! only), which selects the `environ` / `tzname` data and the
//! `__c5_exit` / `__c5_entry` startup. Passthrough-entry subsystems
//! (native / EFI), freestanding images and shared libraries leave it
//! undefined: no user-mode CRT import, and no `environ` definition (a
//! library inherits it from the host process). `__BADC_SHARED__` marks
//! a shared library that loads the user-mode CRT, whose unload runs its
//! exit handlers on Linux.

mod headers;
mod on_demand;
mod pool_index;
mod runtime_set;
#[cfg(feature = "target-wasm")]
mod wasm;

#[cfg(test)]
pub(crate) use headers::full_set;
pub use headers::{TargetCLibrary, c_library_table, library_bindings};
pub use on_demand::OnDemandSources;
pub use pool_index::source_definitions;
pub use runtime_set::{
    RuntimeSet, SOURCE_FINGERPRINT, embedded_runtime_set, generate_runtime_set, runtime_variants,
};
#[cfg(feature = "target-wasm")]
pub(crate) use wasm::BundledRuntime;
#[cfg(feature = "target-wasm")]
pub use wasm::{link_wasm_items, link_wasm_objects};

use alloc::vec::Vec;

/// Runtime sources compiled + linked alongside the user's
/// translation units on the native-link path.
pub fn embedded_runtime() -> &'static [(&'static str, &'static str)] {
    EMBEDDED_RUNTIME
}

pub(super) static EMBEDDED_RUNTIME: &[(&str, &str)] =
    &[("runtime.c", include_str!("../../libc/lib/runtime.c"))];

/// Compiler-runtime sources joined to the link on demand: each is
/// compiled and offered like an archive member, pulled in only when
/// it defines a symbol the link still leaves undefined. A pure-badc
/// image references none of these and carries none of their code.
pub fn embedded_compiler_rt() -> &'static [(&'static str, &'static str)] {
    EMBEDDED_COMPILER_RT
}

pub(super) static EMBEDDED_COMPILER_RT: &[(&str, &str)] = &[
    (
        "compiler_rt.c",
        include_str!("../../libc/lib/compiler_rt.c"),
    ),
    (
        "stack_protector.c",
        include_str!("../../libc/lib/stack_protector.c"),
    ),
    ("mem.c", include_str!("../../libc/lib/mem.c")),
    ("dso_handle.c", include_str!("../../libc/lib/dso_handle.c")),
    (
        "global_dtors.c",
        include_str!("../../libc/lib/global_dtors.c"),
    ),
    ("divti3.c", include_str!("../../libc/lib/divti3.c")),
    ("ti3.c", include_str!("../../libc/lib/ti3.c")),
    ("float16.c", include_str!("../../libc/lib/float16.c")),
    ("float128.c", include_str!("../../libc/lib/float128.c")),
    ("ubsan.c", include_str!("../../libc/lib/ubsan.c")),
    (
        "crash_report.c",
        include_str!("../../libc/lib/crash_report.c"),
    ),
    ("atomic.c", include_str!("../../libc/lib/atomic.c")),
    (
        "isa_available.c",
        include_str!("../../libc/lib/isa_available.c"),
    ),
    (
        "interlocked.c",
        include_str!("../../libc/lib/interlocked.c"),
    ),
    (
        "load_config.c",
        include_str!("../../libc/lib/load_config.c"),
    ),
];

/// The compiler-runtime sources that need no C library.
pub(crate) const FREESTANDING_RT: &[&str] = &[
    "compiler_rt.c",
    "mem.c",
    "divti3.c",
    "ti3.c",
    "float16.c",
    "float128.c",
    "atomic.c",
];

/// C-library sources joined to the link the same way, for entry points a
/// bundled header declares on a target whose platform library has no
/// definition to bind. Each source gates itself on the targets that need
/// it, so elsewhere it compiles to nothing.
pub fn embedded_libc() -> &'static [(&'static str, &'static str)] {
    EMBEDDED_LIBC
}

/// The libc sources' definitions that wrap the C runtime's function of the
/// same name, which they reach through its import slot: libc/lib/stdio_flush.c
/// brings memstream.c's streams up to date in fflush and fclose. A header
/// binding of the name is satisfied by the wrapper when the link holds it.
pub const CRT_INTERPOSERS: [&str; 2] = ["fclose", "fflush"];

/// The name an embedded source compiles under: its registry directory
/// (`runtime`, `compiler-rt` or `libc`) and file name, joined with the
/// target's path separator. Debug info and link maps show it.
pub fn embedded_source_label(
    dir: &str,
    name: &str,
    target: crate::badc_codegen::Target,
) -> alloc::string::String {
    let sep = if target.is_windows() { '\\' } else { '/' };
    alloc::format!("{dir}{sep}{name}")
}

/// The front-end options an embedded source compiles under at the link's
/// optimization level: those a C library is built with, no user `-I`, `-D`,
/// `-include` or language option.
pub fn embedded_unit_options(label: &str, optimize: bool) -> crate::c5::CompileOptions {
    crate::c5::CompileOptions::default()
        .with_optimize(optimize)
        .with_source_label(alloc::string::String::from(label))
        .with_own_source(true)
}

/// The emitter options of the runtime's own build at a level: code as a
/// shared library's is, position-independent with no symbol assumed local
/// to the image, so one build links into an executable, a position-
/// dependent one and a shared library alike, and debug information at
/// `-O0` only.
pub fn runtime_emit_options(
    optimize: bool,
    debug_info: bool,
) -> crate::badc_codegen::NativeOptions {
    let mut opts =
        crate::badc_codegen::NativeOptions::new().with_debug_info(debug_info && !optimize);
    if optimize {
        opts = opts.with_optimize();
    }
    opts.output_kind = crate::badc_codegen::OutputKind::Relocatable;
    opts.pic = true;
    opts.pie = false;
    opts.pic_link = true;
    opts.for_embedded_sources()
}

/// The emitter options that decide what the runtime's code may assume of
/// the image: a link whose options differ from the runtime build's in one
/// of these compiles the runtime under its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeAbi {
    no_fp_regs: bool,
    strict_align: bool,
    red_zone: bool,
    fixed_regs: crate::badc_codegen::FixedRegs,
    code_model: crate::badc_codegen::CodeModel,
    elf_class: crate::badc_codegen::ElfClass,
    hardening: crate::badc_codegen::Hardening,
    jump_tables: bool,
    unwind_tables: bool,
    omit_frame_pointer: Option<bool>,
    sibling_calls: Option<bool>,
    zero_init_in_bss: bool,
    bss_segregate: bool,
    no_plt: bool,
    verify_ssa: bool,
    freed_by_exit: bool,
    exec_form: crate::badc_codegen::ExecForm,
    mach_o: crate::badc_codegen::MachOImageOptions,
    in_process: bool,
}

impl RuntimeAbi {
    /// The ABI options of `opts`. Every field is named, so a new option
    /// is placed in one of the groups before this compiles.
    pub fn of(opts: &crate::badc_codegen::NativeOptions) -> RuntimeAbi {
        let crate::badc_codegen::NativeOptions {
            // The level selects the runtime's build.
            optimize: _,
            debug_info: _,
            // The runtime's build sets these itself.
            output_kind: _,
            pic: _,
            pie: _,
            pic_link: _,
            stack_protect: _,
            profiling: _,
            patchable_function_entry: _,
            diag: _,
            dump_ssa: _,
            listing: _,
            // Tuning: the runtime is built with the defaults. The x86
            // features extend a baseline its code already runs on.
            inline_cap: _,
            unroll_loops: _,
            vectorize_loops: _,
            vectorize_slp: _,
            min_function_alignment: _,
            branches_within_32b: _,
            conserve_stack: _,
            frame_larger_than: _,
            keep_local_labels: _,
            function_sections: _,
            data_sections: _,
            x86_features: _,
            // Wasm runtime objects use the default Wasm feature set.
            wasm_simd128: _,
            wasm_tail_call: _,
            wasm_exceptions: _,
            wasm_atomics: _,
            no_fp_regs,
            strict_align,
            red_zone,
            fixed_regs,
            code_model,
            elf_class,
            hardening,
            jump_tables,
            unwind_tables,
            omit_frame_pointer,
            sibling_calls,
            zero_init_in_bss,
            bss_segregate,
            no_plt,
            verify_ssa,
            freed_by_exit,
            exec_form,
            mach_o,
            in_process,
        } = opts;
        RuntimeAbi {
            no_fp_regs: *no_fp_regs,
            strict_align: *strict_align,
            red_zone: *red_zone,
            fixed_regs: *fixed_regs,
            code_model: *code_model,
            elf_class: *elf_class,
            hardening: *hardening,
            jump_tables: *jump_tables,
            unwind_tables: *unwind_tables,
            omit_frame_pointer: *omit_frame_pointer,
            sibling_calls: *sibling_calls,
            zero_init_in_bss: *zero_init_in_bss,
            bss_segregate: *bss_segregate,
            no_plt: *no_plt,
            verify_ssa: *verify_ssa,
            freed_by_exit: *freed_by_exit,
            exec_form: *exec_form,
            mach_o: *mach_o,
            in_process: *in_process,
        }
    }

    /// Whether the runtime's own build serves a link emitting under `opts`.
    pub fn serves(opts: &crate::badc_codegen::NativeOptions) -> bool {
        Self::of(opts) == Self::of(&runtime_emit_options(opts.optimize, false))
    }
}

/// The signature of the function an executable's entry stub calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EntryShape {
    /// `int main(int, char **, char **)`.
    Main,
    /// `int wmain(int, wchar_t **, wchar_t **)`.
    WideMain,
    /// `int WinMain(HINSTANCE, HINSTANCE, LPSTR, int)`.
    WinMain,
    /// `int wWinMain(HINSTANCE, HINSTANCE, LPWSTR, int)`.
    WideWinMain,
}

impl EntryShape {
    /// The shape the entry function's name selects on Windows, as
    /// link.exe infers it; `main` elsewhere.
    pub fn of(entry: &str, target: crate::badc_codegen::Target) -> EntryShape {
        match entry {
            _ if !target.is_windows() => EntryShape::Main,
            "WinMain" => EntryShape::WinMain,
            "wWinMain" => EntryShape::WideWinMain,
            "wmain" => EntryShape::WideMain,
            _ => EntryShape::Main,
        }
    }
}

/// The function an entry stub calls. The link binds it to the image's entry
/// ([`bind_runtime_entry`]), so one compiled stub serves every entry name.
pub const RUNTIME_ENTRY: &str = "__badc_entry";

/// Bind the call of `runtime`'s entry stub to `entry`, the function
/// `#pragma entrypoint` or `--entry` names, `main` by default.
pub fn bind_runtime_entry(runtime: &mut crate::badc_backend::NativeObject, entry: &str) {
    for s in &mut runtime.symbols {
        if s.name == RUNTIME_ENTRY && s.section == crate::badc_backend::NativeSymSection::Undef {
            s.name = entry.into();
        }
    }
}

/// The body of `runtime.c` an image links, which the macros of
/// [`RuntimeVariant::defines`] select.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct RuntimeVariant {
    /// The entry stub and the shape of the function it calls; `None` where
    /// the image writer emits no stub.
    pub start: Option<EntryShape>,
    /// A shared library that loads the user-mode CRT.
    pub shared: bool,
    /// The link's own libraries supply the UCRT.
    pub ucrt: bool,
    /// The link names the static VC runtime; set with an entry stub only.
    pub vcrt: bool,
}

impl RuntimeVariant {
    /// The macros `runtime.c` compiles under, its entry stub calling
    /// [`RUNTIME_ENTRY`].
    pub fn defines(&self) -> Vec<(alloc::string::String, alloc::string::String)> {
        let mut defines: Vec<(&str, &str)> = Vec::new();
        if let Some(shape) = self.start {
            defines.push(("__BADC_C5_START__", "1"));
            defines.push(("__BADC_ENTRY__", RUNTIME_ENTRY));
            match shape {
                EntryShape::Main => {}
                EntryShape::WideMain => defines.push(("__BADC_WIN_WIDE__", "1")),
                EntryShape::WinMain => defines.push(("__BADC_WIN_WINMAIN__", "1")),
                EntryShape::WideWinMain => {
                    defines.push(("__BADC_WIN_WINMAIN__", "1"));
                    defines.push(("__BADC_WIN_WIDE__", "1"));
                }
            }
        }
        if self.shared {
            defines.push(("__BADC_SHARED__", "1"));
        }
        if self.ucrt {
            defines.push(("__BADC_WIN_UCRT__", "1"));
        }
        if self.vcrt {
            defines.push(("__BADC_WIN_VCRT__", "1"));
        }
        (defines.into_iter())
            .map(|(k, v)| (k.into(), v.into()))
            .collect()
    }
}

pub(super) static EMBEDDED_LIBC: &[(&str, &str)] = &[
    ("ctype_ext.c", include_str!("../../libc/lib/ctype_ext.c")),
    ("delay_load.c", include_str!("../../libc/lib/delay_load.c")),
    ("dirent_ext.c", include_str!("../../libc/lib/dirent_ext.c")),
    ("dlfcn_ext.c", include_str!("../../libc/lib/dlfcn_ext.c")),
    ("fenv_ext.c", include_str!("../../libc/lib/fenv_ext.c")),
    (
        "fortify_mem.c",
        include_str!("../../libc/lib/fortify_mem.c"),
    ),
    (
        "fortify_printf.c",
        include_str!("../../libc/lib/fortify_printf.c"),
    ),
    (
        "fortify_str.c",
        include_str!("../../libc/lib/fortify_str.c"),
    ),
    ("ftw_ext.c", include_str!("../../libc/lib/ftw_ext.c")),
    #[cfg(feature = "fortran")]
    (
        "fortran_cond.c",
        include_str!("../../libc/lib/fortran_cond.c"),
    ),
    #[cfg(feature = "fortran")]
    (
        "fortran_fmt.c",
        include_str!("../../libc/lib/fortran_fmt.c"),
    ),
    #[cfg(feature = "fortran")]
    (
        "fortran_fmtcheck.c",
        include_str!("../../libc/lib/fortran_fmtcheck.c"),
    ),
    #[cfg(feature = "fortran")]
    (
        "fortran_ioerr.c",
        include_str!("../../libc/lib/fortran_ioerr.c"),
    ),
    #[cfg(feature = "fortran")]
    (
        "fortran_iomsg.c",
        include_str!("../../libc/lib/fortran_iomsg.c"),
    ),
    #[cfg(feature = "fortran")]
    (
        "fortran_rec.c",
        include_str!("../../libc/lib/fortran_rec.c"),
    ),
    #[cfg(feature = "fortran")]
    (
        "fortran_unit.c",
        include_str!("../../libc/lib/fortran_unit.c"),
    ),
    ("getopt_ext.c", include_str!("../../libc/lib/getopt_ext.c")),
    ("libgen_ext.c", include_str!("../../libc/lib/libgen_ext.c")),
    ("locale_ext.c", include_str!("../../libc/lib/locale_ext.c")),
    (
        "mbctype_ext.c",
        include_str!("../../libc/lib/mbctype_ext.c"),
    ),
    ("malloc_ext.c", include_str!("../../libc/lib/malloc_ext.c")),
    ("memstream.c", include_str!("../../libc/lib/memstream.c")),
    ("pattern.c", include_str!("../../libc/lib/pattern.c")),
    ("search_ext.c", include_str!("../../libc/lib/search_ext.c")),
    (
        "printf_common.c",
        include_str!("../../libc/lib/printf_common.c"),
    ),
    ("printf_ext.c", include_str!("../../libc/lib/printf_ext.c")),
    (
        "pthread_ext.c",
        include_str!("../../libc/lib/pthread_ext.c"),
    ),
    ("scanf_ext.c", include_str!("../../libc/lib/scanf_ext.c")),
    (
        "semaphore_ext.c",
        include_str!("../../libc/lib/semaphore_ext.c"),
    ),
    ("stdio_ext.c", include_str!("../../libc/lib/stdio_ext.c")),
    (
        "stdio_flush.c",
        include_str!("../../libc/lib/stdio_flush.c"),
    ),
    ("stdlib_ext.c", include_str!("../../libc/lib/stdlib_ext.c")),
    (
        "stream_lock.c",
        include_str!("../../libc/lib/stream_lock.c"),
    ),
    ("string_ext.c", include_str!("../../libc/lib/string_ext.c")),
    ("strtod_ext.c", include_str!("../../libc/lib/strtod_ext.c")),
    ("time_ext.c", include_str!("../../libc/lib/time_ext.c")),
    ("uchar_ext.c", include_str!("../../libc/lib/uchar_ext.c")),
    (
        "ucrt_locale.c",
        include_str!("../../libc/lib/ucrt_locale.c"),
    ),
    (
        "ucrt_printf.c",
        include_str!("../../libc/lib/ucrt_printf.c"),
    ),
    ("ucrt_iob.c", include_str!("../../libc/lib/ucrt_iob.c")),
    ("ucrt_stdio.c", include_str!("../../libc/lib/ucrt_stdio.c")),
    ("unistd_ext.c", include_str!("../../libc/lib/unistd_ext.c")),
    ("wctype_ext.c", include_str!("../../libc/lib/wctype_ext.c")),
    (
        "wprintf_ext.c",
        include_str!("../../libc/lib/wprintf_ext.c"),
    ),
    ("atoflt.c", include_str!("../../libc/lib/atoflt.c")),
    ("frexpf.c", include_str!("../../libc/lib/frexpf.c")),
    (
        "inttypes_defs.c",
        include_str!("../../libc/lib/inttypes_defs.c"),
    ),
    ("math_defs.c", include_str!("../../libc/lib/math_defs.c")),
    ("scalbn.c", include_str!("../../libc/lib/scalbn.c")),
    (
        "stdlib_defs.c",
        include_str!("../../libc/lib/stdlib_defs.c"),
    ),
    ("strtoimax.c", include_str!("../../libc/lib/strtoimax.c")),
    ("wchar_defs.c", include_str!("../../libc/lib/wchar_defs.c")),
    ("asctime.c", include_str!("../../libc/lib/asctime.c")),
    ("ctime.c", include_str!("../../libc/lib/ctime.c")),
    ("exp10.c", include_str!("../../libc/lib/exp10.c")),
    ("isnan.c", include_str!("../../libc/lib/isnan.c")),
    (
        "strings_ext.c",
        include_str!("../../libc/lib/strings_ext.c"),
    ),
    ("wasi_libc.c", include_str!("../../libc/lib/wasi_libc.c")),
    ("wasi_math.c", include_str!("../../libc/lib/wasi_math.c")),
    (
        "wasi_math_exp.c",
        include_str!("../../libc/lib/wasi_math_exp.c"),
    ),
    (
        "wasi_math_log.c",
        include_str!("../../libc/lib/wasi_math_log.c"),
    ),
    (
        "wasi_math_special.c",
        include_str!("../../libc/lib/wasi_math_special.c"),
    ),
    (
        "wasi_math_trig.c",
        include_str!("../../libc/lib/wasi_math_trig.c"),
    ),
    (
        "wasi_math_trigl.c",
        include_str!("../../libc/lib/wasi_math_trigl.c"),
    ),
    (
        "wasi_math_invtrigl.c",
        include_str!("../../libc/lib/wasi_math_invtrigl.c"),
    ),
    (
        "wasi_math_exp2l.c",
        include_str!("../../libc/lib/wasi_math_exp2l.c"),
    ),
    (
        "wasi_math_expl.c",
        include_str!("../../libc/lib/wasi_math_expl.c"),
    ),
    (
        "wasi_math_logl.c",
        include_str!("../../libc/lib/wasi_math_logl.c"),
    ),
    (
        "wasi_math_powl.c",
        include_str!("../../libc/lib/wasi_math_powl.c"),
    ),
    (
        "wasi_math_erfl.c",
        include_str!("../../libc/lib/wasi_math_erfl.c"),
    ),
    (
        "wasi_math_lgammal.c",
        include_str!("../../libc/lib/wasi_math_lgammal.c"),
    ),
    (
        "wasi_math_tgammal.c",
        include_str!("../../libc/lib/wasi_math_tgammal.c"),
    ),
    ("wasi_stdio.c", include_str!("../../libc/lib/wasi_stdio.c")),
    ("wasi_time.c", include_str!("../../libc/lib/wasi_time.c")),
];
