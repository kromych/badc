use std::collections::VecDeque;
use std::iter::Peekable;
use std::path::PathBuf;

use badc::Target;

use super::compile::tu_defines;
use super::deps::{DepKind, DepOptions};
use super::diag::{colorize_diagnostic, resolve_color};
use super::options::{AssemblerOption, Mode, SourceKind, accept_assembler_option, parse_c_integer};
use super::usage::USAGE;

mod codegen;
mod diagnostics;
mod finish;
mod frontend;
mod linker;
mod mode;
#[cfg(feature = "rust")]
mod rust;
use codegen::sanitize_option;
#[cfg(feature = "rust")]
pub(crate) use rust::RustOptions;

/// A rejected command line. `styled` routes the text through the
/// severity colorizer; the spellings that print it raw keep it clear.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ParseError {
    pub(crate) message: String,
    pub(crate) styled: bool,
    /// The line's `-fdiagnostics-color` choice as far as it was read.
    pub(crate) color: Option<bool>,
}

impl ParseError {
    /// Status every rejected command line exits with.
    pub(crate) const STATUS: i32 = 1;

    fn diag(message: impl core::fmt::Display) -> Self {
        Self {
            message: message.to_string(),
            styled: true,
            color: None,
        }
    }

    fn plain(message: impl core::fmt::Display) -> Self {
        Self {
            message: message.to_string(),
            styled: false,
            color: None,
        }
    }

    /// Print the diagnostic and exit.
    pub(crate) fn report(self) -> ! {
        if self.styled {
            eprintln!(
                "{}",
                colorize_diagnostic(&self.message, resolve_color(self.color))
            );
        } else {
            eprintln!("{}", self.message);
        }
        std::process::exit(Self::STATUS)
    }
}

/// The highest `-g<level>` / `-ggdb<level>` badc takes.
/// Every level above 0 selects the same debug information.
const DEBUG_LEVEL_MAX: u32 = 3;

/// The DWARF versions a `-gdwarf-<n>` may name: the versions the
/// standard defines that a compiler still emits. DWARF 1 is withdrawn;
/// a version outside this range is rejected.
const DWARF_VERSIONS: core::ops::RangeInclusive<u16> = 2..=5;

/// What the `-gdwarf` family asked the emitter for, with the spelling
/// that asked, so the report quotes what the user wrote. The last
/// spelling of each wins.
#[derive(Default)]
struct DwarfRequest {
    version: Option<(u16, String)>,
    format_bits: Option<(u8, String)>,
}

/// What the argument vector asked for.
pub(crate) enum Parsed {
    /// Options to compile, link or run with.
    Run(Box<Cli>),
    /// `-h` / `-v`: text for stdout, then exit 0.
    Print(&'static str),
    /// `--install [<dir>]` writes the embedded header and runtime tree
    /// and reads no target, so it is decided before target resolution.
    Install { dir: Option<PathBuf>, quiet: bool },
    /// `--list-diagnostics` / `--explain <sel>`: rendered catalog text
    /// for stdout, then exit 0. Neither reads a target or an input.
    Diagnostics(String),
    /// gcc's `-print-file-name=<name>`: print the path for `name`, then
    /// exit 0, whatever else the command line asks for.
    PrintFileName(String),
    /// `--emit-runtime-sets <dir>`: write the runtime's own build for every
    /// target and level under `<dir>`.
    EmitRuntimeSets(PathBuf),
    /// `--verify-runtime-sets`: generate the embedded sets again and
    /// compare.
    VerifyRuntimeSets,
}

/// Front-end options every translation unit preprocesses and compiles
/// under. The two path lists the driver fills after parsing are noted.
#[derive(Default, Clone)]
pub(crate) struct FrontEnd {
    /// Each input named while a `-x` language was in effect, with that
    /// language; any other input's comes from its file name.
    pub(crate) languages: std::collections::BTreeMap<String, SourceKind>,
    pub(crate) gnu: bool,
    /// `-fgnuc-version=`: the GNU C version `gnu` claims.
    pub(crate) gnuc_version: Option<[u32; 3]>,
    pub(crate) msvc: bool,
    pub(crate) gnu_dialect: bool,
    /// `-std=`'s edition.
    pub(crate) std: badc::CStd,
    /// `-std=` named an ISO dialect (`c*`, `iso9899:*`).
    pub(crate) iso_dialect: bool,
    /// `-trigraphs`, `-ftrigraphs` or `-fno-trigraphs`, the last one given.
    pub(crate) trigraphs: Option<bool>,
    /// `-fgnu89-inline` or `-fno-gnu89-inline`, the last one given.
    pub(crate) gnu89_inline: Option<bool>,
    pub(crate) strict_flex_arrays: u8,
    pub(crate) short_wchar: bool,
    /// The macOS deployment target, `xxxx.yy.zz` in nibbles.
    pub(crate) macos_min: Option<u32>,
    /// The AArch64 extensions `-march=` / `-mcpu=` select, `None` for the
    /// target's default.
    pub(crate) aarch64_features: Option<badc::Aarch64Features>,
    /// The CPU `-march=` names on x86-64 and `-mcpu=` on AArch64, unless it
    /// is `native`.
    pub(crate) cpu_name: Option<String>,
    /// An x86 extension option chose the extensions in place of the default.
    pub(crate) x86_isa_chosen: bool,
    /// `--dump-prototypes`: record each unit's function declarations.
    pub(crate) prototypes: bool,
    pub(crate) char_signed: Option<bool>,
    /// `-fwrapv` / `-fno-strict-overflow` against `-fno-wrapv` /
    /// `-fstrict-overflow`, the last one given winning.
    pub(crate) wrapv: bool,
    /// `-fsanitize=` and its `-trap` and `-recover` companions.
    pub(crate) sanitize: badc::Sanitize,
    pub(crate) auto_var_init: badc::AutoVarInit,
    pub(crate) fp_contract: badc::FpContract,
    /// `-fvisibility=`; `None` is default.
    pub(crate) default_visibility: Option<badc::SymVisibility>,
    pub(crate) nostdinc: bool,
    pub(crate) nostdlibinc: bool,
    /// The directory `-print-file-name=include` names.
    pub(crate) compiler_include_dir: Option<String>,
    /// `-P`: `-E` output without its line markers.
    pub(crate) no_line_markers: bool,
    /// `-dM`: `-E` prints the macro definitions in place of the text.
    pub(crate) dump_macros: bool,
    pub(crate) no_builtin: bool,
    pub(crate) no_builtin_fns: Vec<String>,
    /// gcc's `-finline-stringops[=fn,...]`, the last ones given applied in
    /// order; `-fno-inline-stringops[=fn,...]` takes functions out.
    pub(crate) inline_stringops: badc::InlineStringOps,
    pub(crate) lax_vectors: Option<badc::LaxVectors>,
    /// `-ffreestanding`, the compile flag; `--freestanding` is the link's.
    pub(crate) freestanding: bool,
    pub(crate) defines: Vec<(String, String)>,
    pub(crate) undefines: Vec<String>,
    pub(crate) include_paths: Vec<String>,
    pub(crate) framework_include_paths: Vec<String>,
    pub(crate) quote_include_paths: Vec<String>,
    pub(crate) embed_paths: Vec<String>,
    pub(crate) isystem_paths: Vec<String>,
    pub(crate) force_includes: Vec<String>,
    /// `-H` / `--show-includes`: print the resolved path of every
    /// `#include`, with leading dots marking nesting depth.
    pub(crate) show_includes: bool,
    /// The `-W` family's outcome: the level each diagnostic reports at
    /// before the pragmas in a translation unit apply.
    pub(crate) diag: badc::diag::Config,
    pub(crate) optimize: bool,
    /// `-Wvla-larger-than=`, in bytes.
    pub(crate) vla_larger_than: Option<u64>,
    /// The host's implicit system header directories, resolved against
    /// the target after parsing.
    pub(crate) system_include_paths: Vec<String>,
    /// On-disk copies of the bundled headers, resolved after parsing.
    pub(crate) own_header_roots: Vec<String>,
    /// The translation time every unit's `__DATE__` / `__TIME__`
    /// report, resolved by the driver from `SOURCE_DATE_EPOCH` or the
    /// clock once per invocation.
    pub(crate) translation_time: Option<i64>,
    #[cfg(feature = "modula2")]
    pub(crate) m2_dialect: badc::m2::Dialect,
    #[cfg(feature = "modula2")]
    pub(crate) m2_extended_opaque: bool,
    #[cfg(feature = "modula2")]
    pub(crate) m2_no_stdlib: bool,
    #[cfg(feature = "modula2")]
    pub(crate) m2_no_checks: bool,
    /// `--c3-no-stdlib`: disable bundled C3 stdlib auto-loading.
    #[cfg(feature = "c3")]
    pub(crate) c3_no_stdlib: bool,
    /// `--c3-stdlib=<dir>`: load an on-disk C3 standard library directory in place of the bundled stdlib.
    #[cfg(feature = "c3")]
    pub(crate) c3_stdlib: Option<String>,
    /// `--c3-lib=<path>`: attach a C3 library directory (`.c3l` with optional `manifest.json`).
    #[cfg(feature = "c3")]
    pub(crate) c3_libs: Vec<String>,
    /// `--c3-project=<path>`: build/run a C3 project described by `project.json`.
    #[cfg(feature = "c3")]
    pub(crate) c3_project: Option<String>,
    /// `--c3-target=<name>`: target entry inside `project.json` to select.
    #[cfg(feature = "c3")]
    pub(crate) c3_target: Option<String>,
    /// `--c3-no-checks`: disable C3 runtime bounds and assert checks.
    #[cfg(feature = "c3")]
    pub(crate) c3_no_checks: bool,
    /// `--c3-test`: synthesize a test runner `main` executing all `@test` functions.
    #[cfg(feature = "c3")]
    pub(crate) c3_test: bool,
    /// `--compiler-rt-module=<name>`: override the module prefix subject to `compiler-rt` restrictions.
    #[cfg(feature = "c3")]
    pub(crate) c3_compiler_rt_module: Option<String>,
    /// The `-D` options also define macros in sources of the build the C
    /// preprocessor runs over; the C3 driver fills it.
    #[cfg(feature = "c3")]
    pub(crate) c3_defines_reach_c: bool,
    /// `--zig-no-stdlib`: disable bundled Zig `std` library.
    #[cfg(feature = "zig")]
    pub(crate) zig_no_stdlib: bool,
    /// `--zig-std=<dir>`: load Zig `std` from `<dir>` instead of bundled `std`.
    #[cfg(feature = "zig")]
    pub(crate) zig_std: Option<String>,
    /// `--zig-module` and `--zig-dep`, in command-line order.
    #[cfg(feature = "zig")]
    pub(crate) zig_modules: Vec<ZigModuleArg>,
    /// `--zig-test`: synthesize a test runner `main` executing `test` declarations.
    #[cfg(feature = "zig")]
    pub(crate) zig_test: bool,
    /// `--zig-translate-c`: print each C source's declarations and macros
    /// as a Zig module.
    #[cfg(feature = "zig")]
    pub(crate) zig_translate_c: bool,
    /// `--zig-test-filter=<substr>`: run only tests whose name contains `<substr>`.
    #[cfg(feature = "zig")]
    pub(crate) zig_test_filter: Option<String>,
    /// `--zig-test-runner=<path>`: the root module of a `--zig-test` build.
    #[cfg(feature = "zig")]
    pub(crate) zig_test_runner: Option<String>,
    /// `--zig-mode=<debug|release-safe|release-fast|release-small>`: build mode exposed via `@import("builtin").mode`.
    #[cfg(feature = "zig")]
    pub(crate) zig_mode: Option<String>,
    /// `-lc`, which has a Zig translation take the C library's macros.
    #[cfg(feature = "zig")]
    pub(crate) zig_link_libc: bool,
    #[cfg(feature = "rust")]
    pub(crate) rust: RustOptions,
    /// Override Fortran source form (`-ffree-form`, `-ffixed-form`, `--fortran-form=...`).
    #[cfg(feature = "fortran")]
    pub(crate) fortran_form: Option<badc::fortran::SourceForm>,
    /// Fixed-form line-length override (`-ffixed-line-length-none` / `-ffixed-line-length-<N>`).
    #[cfg(feature = "fortran")]
    pub(crate) fortran_fixed_line_length: Option<usize>,
    /// Override Fortran C preprocessing (`-cpp` / `-nocpp`).
    #[cfg(feature = "fortran")]
    pub(crate) fortran_cpp: Option<bool>,
    /// Default REAL kind override (`-fdefault-real-8` / `-fdefault-double-8`).
    #[cfg(feature = "fortran")]
    pub(crate) fortran_default_real_kind: Option<u8>,
    /// Default INTEGER kind override (`-fdefault-integer-8`).
    #[cfg(feature = "fortran")]
    pub(crate) fortran_default_int_kind: Option<u8>,
    /// Force `IMPLICIT NONE` in all Fortran program units (`-fimplicit-none`).
    #[cfg(feature = "fortran")]
    pub(crate) fortran_implicit_none: bool,
    /// Directory for emitted and searched `.mod` files (`-J <dir>`).
    #[cfg(feature = "fortran")]
    pub(crate) fortran_mod_dir: Option<String>,
}

/// Code-generation options for the native emitters.
#[derive(Clone)]
pub(crate) struct Codegen {
    pub(crate) emit_debug_info: bool,
    pub(crate) inline_cap: u32,
    /// `-Wframe-larger-than=<n>`: the bound a function's stack frame is
    /// reported against; `None` reports nothing.
    pub(crate) frame_larger_than: Option<u64>,
    /// `-f[no-]asynchronous-unwind-tables` and `-f[no-]unwind-tables`: an
    /// object carries `.eh_frame` when either is on.
    pub(crate) async_unwind_tables: bool,
    pub(crate) unwind_tables: bool,
    pub(crate) dump_ssa: bool,
    pub(crate) verify_ssa: bool,
    pub(crate) no_fp_regs: bool,
    pub(crate) x86_features: badc::X86Features,
    pub(crate) wasm_simd128: bool,
    pub(crate) wasm_tail_call: bool,
    pub(crate) wasm_exceptions: bool,
    pub(crate) wasm_atomics: bool,
    pub(crate) strict_align: bool,
    /// `-ffunction-sections`.
    pub(crate) function_sections: bool,
    /// `-fdata-sections`.
    pub(crate) data_sections: bool,
    pub(crate) jump_tables: bool,
    pub(crate) conserve_stack: bool,
    pub(crate) zero_init_in_bss: bool,
    /// `-foptimize-sibling-calls` / `-fno-optimize-sibling-calls`.
    pub(crate) sibling_calls: Option<bool>,
    /// `-fomit-frame-pointer` / `-fno-omit-frame-pointer`, `None` for the
    /// default ([`badc::NativeOptions::omit_frame_pointer`]).
    pub(crate) omit_frame_pointer: Option<bool>,
    /// `-mred-zone` / `-mno-red-zone` ([`badc::NativeOptions::red_zone`]).
    pub(crate) red_zone: bool,
    pub(crate) no_plt: bool,
    pub(crate) unroll_loops: bool,
    pub(crate) vectorize_loops: bool,
    pub(crate) vectorize_slp: bool,
    pub(crate) keep_local_labels: bool,
    pub(crate) min_function_alignment: u32,
    pub(crate) align_functions: u32,
    pub(crate) branches_within_32b: Option<bool>,
    pub(crate) patchable_function_entry: badc::PatchableEntry,
    pub(crate) profiling: badc::Profiling,
    pub(crate) fpic: bool,
    /// The last of the PIC flags was `-fpie` / `-fPIE`.
    pub(crate) fpie: bool,
    /// 1 for `-fpic` / `-fpie`, 2 for `-fPIC` / `-fPIE`: the value of
    /// `__pic__` and `__pie__`.
    pub(crate) pic_level: u8,
    /// `-fno-pic` / `-fno-pie`, tracked apart from `fpic` because the
    /// absence of any PIC flag and an explicit opt-out choose different
    /// `const` placements in a `-c` object.
    pub(crate) fno_pic: bool,
    pub(crate) code_model: badc::CodeModel,
    pub(crate) hardening: badc::Hardening,
    pub(crate) stack_protect: badc::StackProtect,
    pub(crate) fixed_regs: badc::FixedRegs,
    pub(crate) elf_class: badc::ElfClass,
    /// `-m16` / `-m32` as the user spelled it. Its presence selects
    /// ELFCLASS32 for a `-c` object; the spelling is what the
    /// diagnostic for a `.c` source under it names.
    pub(crate) code_mode_flag: Option<String>,
}

impl Default for Codegen {
    fn default() -> Self {
        Self {
            emit_debug_info: false,
            inline_cap: 64,
            frame_larger_than: None,
            async_unwind_tables: true,
            unwind_tables: false,
            dump_ssa: false,
            verify_ssa: false,
            no_fp_regs: false,
            x86_features: badc::X86Features::NONE,
            wasm_simd128: false,
            wasm_tail_call: false,
            wasm_exceptions: false,
            wasm_atomics: false,
            strict_align: false,
            function_sections: false,
            data_sections: false,
            jump_tables: true,
            conserve_stack: false,
            zero_init_in_bss: true,
            sibling_calls: None,
            omit_frame_pointer: None,
            red_zone: true,
            no_plt: false,
            unroll_loops: true,
            vectorize_loops: true,
            vectorize_slp: true,
            keep_local_labels: false,
            min_function_alignment: 1,
            align_functions: 1,
            branches_within_32b: None,
            patchable_function_entry: badc::PatchableEntry::NONE,
            profiling: badc::Profiling::OFF,
            fpic: false,
            fpie: false,
            pic_level: 0,
            fno_pic: false,
            code_model: badc::CodeModel::Small,
            hardening: badc::Hardening::NONE,
            stack_protect: badc::StackProtect::OFF,
            fixed_regs: badc::FixedRegs::NONE,
            elf_class: badc::ElfClass::Elf64,
            code_mode_flag: None,
        }
    }
}

/// A link input list entry besides the positional files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum LinkMarker {
    /// `-l<name>`, or ld64's `-weak-l<name>`.
    Lib { name: String, is_weak: bool },
    /// `--start-group` / `-(` when true, `--end-group` / `-)` when false.
    Group(bool),
    /// `--whole-archive` when true, `--no-whole-archive` when false.
    WholeArchive(bool),
    /// `-framework <name>` or `-weak_framework <name>`: a Mach-O framework's
    /// library.
    Framework { name: String, is_weak: bool },
    /// `-weak_library <path>`.
    WeakPath(String),
}

/// Options that shape a link.
#[derive(Clone)]
pub(crate) struct Link {
    /// The `-l`, group and `--whole-archive` entries in command-line
    /// order, each with the index of the positional input it precedes.
    pub(crate) markers: Vec<(usize, LinkMarker)>,
    /// `--out-implib`: where a PE DLL link writes its import library.
    pub(crate) out_implib: Option<PathBuf>,
    /// `--stack` and `--force-integrity`, see [`badc::PeImageOptions`].
    pub(crate) pe: badc::PeImageOptions,
    /// `--delayload`, link.exe's `/DELAYLOAD`: DLLs loaded on first call.
    pub(crate) delay_load: Vec<String>,
    /// ld64's `-bundle` and `-flat_namespace`.
    pub(crate) mach_o: badc::MachOImageOptions,
    /// ld64's `-bundle_loader`: the executable a bundle binds its imports to.
    pub(crate) bundle_loader: Option<PathBuf>,
    pub(crate) library_paths: Vec<String>,
    /// `-F<dir>`: the directories `-framework` searches ahead of the
    /// sysroot's.
    pub(crate) framework_paths: Vec<String>,
    /// `-dead_strip_dylibs`: no load command for a library that nothing refers to.
    pub(crate) dead_strip_dylibs: bool,
    /// `-rpath`: the directories an ELF or Mach-O image names to its loader.
    pub(crate) rpath: Vec<String>,
    /// `-ObjC`: take the archive members with Objective-C classes or
    /// categories, or with Swift metadata, without a reference to them.
    pub(crate) objc_members: bool,
    /// `-T` / `--script`: switches to the per-input-section engine.
    pub(crate) script_path: Option<PathBuf>,
    pub(crate) orphan_handling: badc::OrphanHandling,
    pub(crate) build_id: badc::BuildId,
    pub(crate) apply_dynamic_relocs: bool,
    pub(crate) strip_debug: bool,
    pub(crate) discard_locals: bool,
    pub(crate) discard_none: bool,
    pub(crate) fix_cortex_a53_843419: bool,
    /// The `-z` keywords, `--no-undefined` as `-z defs`.
    pub(crate) z: badc::ZKeywords,
    /// The last of `--warn-execstack` / `--no-warn-execstack`.
    pub(crate) warn_execstack: Option<bool>,
    /// Cleared by `--no-warn-rwx-segments`.
    pub(crate) warn_rwx_segments: bool,
    /// `--fatal-warnings`: a link warning fails the link.
    pub(crate) fatal_warnings: bool,
    /// `-Bsymbolic`: a shared library binds its references to its own
    /// definitions.
    pub(crate) symbolic: bool,
    /// `-Bsymbolic-functions`; the later of it and `-Bsymbolic` holds.
    pub(crate) symbolic_functions: bool,
    /// `--emit-relocs`: keep the resolved relocations in the image.
    pub(crate) emit_relocs: bool,
    /// `--no-dynamic-linker`: a position-independent executable names no
    /// program interpreter.
    pub(crate) no_interp: bool,
    /// The last of GNU ld's `--gc-sections` / `--no-gc-sections` and
    /// ld64's `-dead_strip`, if any; [`Cli::gc_sections`] applies it.
    pub(crate) gc_sections: Option<bool>,
    /// `--export-all`: every non-static function joins the dynamic
    /// symbol table of native output.
    pub(crate) export_all: bool,
    /// `--export-data`: every defined non-static global joins an ELF
    /// executable's dynamic symbol table.
    pub(crate) export_data: bool,
    /// `--export=<name>`: explicitly export a WebAssembly symbol.
    pub(crate) wasm_exports: Vec<String>,
    /// `--no-entry`: omit default entry symbol export on WebAssembly.
    pub(crate) no_entry: bool,
    /// `--import-memory`: import `env.memory` instead of defining linear memory.
    pub(crate) import_memory: bool,
    /// `--initial-memory=<bytes>`: initial WebAssembly linear memory size.
    pub(crate) initial_memory: Option<u32>,
    /// `--max-memory=<bytes>`: maximum WebAssembly linear memory size.
    pub(crate) max_memory: Option<u32>,
    /// `--stack-size=<bytes>`: the Wasm shadow stack size, over `-z stack-size=`.
    pub(crate) stack_size: Option<u32>,
    /// `--allow-undefined`: turn unresolved Wasm references into host imports.
    pub(crate) allow_undefined: bool,
    /// `--entry=<sym>` / `--subsystem=<kind>` fix the image entry and
    /// the PE subsystem for a link of precompiled objects, and win over
    /// any per-translation-unit pragma.
    pub(crate) entry: Option<String>,
    pub(crate) subsystem: Option<badc::Subsystem>,
    pub(crate) map_path: Option<PathBuf>,
    pub(crate) print_map: bool,
    /// The last of `-pie` / `-no-pie`: whether an executable is
    /// position-independent. `None` keeps the link's default.
    pub(crate) pie: Option<bool>,
    /// ld64's `-undefined <treatment>`, the last one given.
    pub(crate) undefined: Option<Undefined>,
    /// gcc's and GNU ld's `-u <symbol>`: names the link treats as
    /// referenced, so an archive member defining one is pulled.
    pub(crate) required: Vec<String>,
    /// `-fcrash-report` / `-fno-crash-report`, the last one given; `None`
    /// leaves it to whether a `-fsanitize` check runs.
    pub(crate) crash_report: Option<bool>,
}

/// How a Mach-O link treats a reference no input defines, as ld64's
/// `-undefined` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Undefined {
    /// `error`, the default: the link fails.
    Error,
    /// `warning`: a warning names the reference, which the image looks
    /// up in the flat namespace at load time.
    Warning,
    /// `suppress`: the image looks the reference up in the flat
    /// namespace, with no diagnostic.
    Suppress,
    /// `dynamic_lookup`: as `suppress`.
    DynamicLookup,
}

impl Undefined {
    /// Whether the image looks an undefined reference up at load time.
    pub(crate) fn looks_up(self) -> bool {
        self != Undefined::Error
    }
}

impl Link {
    /// Take a directory for the loader. One that is there keeps its place, as
    /// under GNU ld and ld64.
    fn add_rpath(&mut self, dir: String) {
        if !self.rpath.contains(&dir) {
            self.rpath.push(dir);
        }
    }

    /// The `-l` names, in command-line order.
    pub(crate) fn lib_names(&self) -> impl Iterator<Item = &str> {
        self.markers.iter().filter_map(|(_, m)| match m {
            LinkMarker::Lib { name, .. } => Some(name.as_str()),
            _ => None,
        })
    }

    /// Whether the command names a library to link: `-l` or `-framework`.
    pub(crate) fn names_libraries(&self) -> bool {
        let is_library = |m: &LinkMarker| match m {
            LinkMarker::Lib { .. } | LinkMarker::Framework { .. } | LinkMarker::WeakPath(_) => true,
            LinkMarker::Group(_) | LinkMarker::WholeArchive(_) => false,
        };
        self.markers.iter().any(|(_, m)| is_library(m))
    }

    /// Whether an option of ld64 names a library that may be missing when
    /// the program starts.
    fn names_weak_libraries(&self) -> bool {
        self.markers.iter().any(|(_, m)| match m {
            LinkMarker::Lib { is_weak, .. } | LinkMarker::Framework { is_weak, .. } => *is_weak,
            LinkMarker::WeakPath(_) => true,
            LinkMarker::Group(_) | LinkMarker::WholeArchive(_) => false,
        })
    }

    /// Group bounds on the command line pair up without nesting; a group a
    /// linker script opens may sit inside one.
    fn check_groups(&self) -> Result<(), ParseError> {
        let mut open = false;
        for (_, m) in &self.markers {
            let msg = match m {
                LinkMarker::Group(true) if open => "--start-group may not be nested",
                LinkMarker::Group(false) if !open => "--end-group without --start-group",
                LinkMarker::Group(start) => {
                    open = *start;
                    continue;
                }
                _ => continue,
            };
            return Err(ParseError::diag(format!("badc: error: {msg}")));
        }
        if open {
            return Err(ParseError::diag(
                "badc: error: --start-group without --end-group",
            ));
        }
        Ok(())
    }
}

impl Default for Link {
    fn default() -> Self {
        Self {
            markers: Vec::new(),
            out_implib: None,
            pe: badc::PeImageOptions::default(),
            mach_o: badc::MachOImageOptions::default(),
            bundle_loader: None,
            library_paths: Vec::new(),
            framework_paths: Vec::new(),
            dead_strip_dylibs: false,
            rpath: Vec::new(),
            objc_members: false,
            script_path: None,
            orphan_handling: badc::OrphanHandling::Place,
            build_id: badc::BuildId::None,
            apply_dynamic_relocs: true,
            strip_debug: false,
            discard_locals: false,
            discard_none: false,
            fix_cortex_a53_843419: false,
            z: badc::ZKeywords::default(),
            warn_execstack: None,
            warn_rwx_segments: true,
            fatal_warnings: false,
            symbolic: false,
            symbolic_functions: false,
            emit_relocs: false,
            no_interp: false,
            gc_sections: None,
            export_all: false,
            export_data: false,
            wasm_exports: Vec::new(),
            no_entry: false,
            import_memory: false,
            initial_memory: None,
            max_memory: None,
            stack_size: None,
            allow_undefined: false,
            delay_load: Vec::new(),
            entry: None,
            subsystem: None,
            map_path: None,
            print_map: false,
            pie: None,
            undefined: None,
            required: Vec::new(),
            crash_report: None,
        }
    }
}

/// The command line, parsed and checked against the target.
pub(crate) struct Cli {
    pub(crate) mode: Mode,
    pub(crate) target: Target,
    pub(crate) output_path: Option<PathBuf>,
    pub(crate) compile_only: bool,
    /// `-S`: each unit compiled as for `-c`, its assembly listing written
    /// in place of the object.
    pub(crate) assembly: bool,
    /// `-fsyntax-only`: each unit through the front end, nothing written.
    pub(crate) syntax_only: bool,
    /// `--dump-records`: each unit through the front end, its tagged
    /// structures' and unions' layouts printed.
    pub(crate) dump_records: bool,
    /// `--dump-prototypes`: each unit through the front end, its function
    /// declarations' types printed.
    pub(crate) dump_prototypes: bool,
    /// `--dump-enumerators`: each unit through the front end, its
    /// enumeration constants' values printed.
    pub(crate) dump_enumerators: bool,
    /// `--freestanding`: no embedded startup runtime, and the program's
    /// own entry becomes the image entry.
    pub(crate) freestanding: bool,
    pub(crate) quiet: bool,
    /// `--badc-home=<dir>`: the installed header and runtime tree the
    /// build reads. The driver resolves the flag against `$BADC_HOME`
    /// after parsing; see `paths::declared_home`.
    pub(crate) badc_home: Option<PathBuf>,
    /// `--sysroot=<dir>`: the root of the target's own headers and
    /// libraries. The driver resolves the flag against `$SDKROOT` after
    /// parsing; see `paths::declared_sysroot`.
    pub(crate) sysroot: Option<PathBuf>,
    /// `--jobs N` / `-jN`; `None` leaves the host parallelism default.
    pub(crate) jobs: Option<usize>,
    /// `--backend-threads N`: a lowering's per-function work on at most N
    /// threads of the `--jobs` budget.
    pub(crate) backend_threads: Option<usize>,
    pub(crate) track_pointers: bool,
    pub(crate) trace: bool,
    pub(crate) deps: Option<DepOptions>,
    pub(crate) front: FrontEnd,
    pub(crate) codegen: Codegen,
    pub(crate) link: Link,
    /// Positional tokens in command-line order, `argv[0]` first.
    pub(crate) positional: Vec<String>,
    /// Where in `positional` a `--jit` / `--interp` program's arguments
    /// start: after `--`, or after the first input of the run.
    pub(crate) program_args_from: Option<usize>,
    /// Diagnostics the command line itself raised, rendered once the
    /// whole line was read. The driver prints them before any input is
    /// opened.
    pub(crate) diagnostics: Vec<String>,
    /// `-fdiagnostics-color`'s choice, `None` for auto.
    pub(crate) color: Option<bool>,
    /// `--max-gpr=` / `--max-fpr=` as (variable, value): the allocator
    /// reads them from the environment, which the driver sets before
    /// any compile starts.
    #[cfg(feature = "codegen_test")]
    pub(crate) pressure_caps: Vec<(&'static str, String)>,
}

/// The `-M` flag family's operands, assembled into [`DepOptions`] once
/// the output mode is known.
#[derive(Default)]
struct DepFlags {
    kind: Option<DepKind>,
    system: bool,
    file: Option<String>,
    targets: Vec<String>,
    phony: bool,
    target_from_output: bool,
}

impl Cli {
    /// The form of the executable a link writes; see [`badc::ExecForm`].
    pub(crate) fn exec_form(&self) -> badc::ExecForm {
        self.link.exec_form(self.freestanding)
    }

    /// How the hosted link shapes the image it writes; `exec_stack` is
    /// what [`badc::resolve_exec_stack`] decided from the options and the
    /// inputs.
    pub(crate) fn image_options(&self, exec_stack: bool) -> badc::ImageOptions {
        let link = &self.link;
        badc::ImageOptions {
            export_all: link.export_all || self.exports_definitions(),
            export_data: link.export_data || self.exports_definitions(),
            emit_relocs: link.emit_relocs,
            exec_form: self.exec_form(),
            strip_debug: link.strip_debug,
            discard_temporaries: link.discard_locals,
            pe: link.pe,
            mach_o: link.mach_o,
            elf: badc::ElfImageOptions {
                build_id: link.build_id,
                max_page_size: link.z.max_page_size(),
                pack_relative_relocs: link.z.pack_relative_relocs(),
                no_apply_dynamic_relocs: !link.apply_dynamic_relocs,
                exec_stack,
                stack_size: link.z.stack_size().unwrap_or(0),
                symbolic: link.symbolic && self.mode == Mode::SharedLibrary,
            },
        }
    }

    /// Whether the image exports each default-visibility definition: an ELF
    /// or Mach-O shared library does, a DLL only its `dllexport` ones.
    pub(crate) fn exports_definitions(&self) -> bool {
        self.mode == Mode::SharedLibrary
            && matches!(
                self.target.binary_format(),
                badc::BinaryFormat::Elf | badc::BinaryFormat::MachO
            )
    }

    /// Which of its own definitions the image binds through `.dynsym`.
    pub(crate) fn preemption(&self) -> badc::Preemption {
        let elf_library = self.mode == Mode::SharedLibrary
            && self.target.binary_format() == badc::BinaryFormat::Elf;
        if !elf_library || self.link.symbolic {
            badc::Preemption::None
        } else if self.link.symbolic_functions {
            badc::Preemption::Objects
        } else {
            badc::Preemption::All
        }
    }

    /// Whether a reference no input defines becomes a load-time import
    /// rather than a link error: in an ELF shared library unless `-z defs`;
    /// in a Mach-O image under an `-undefined` other
    /// than ld64's default `error`; never in a PE image.
    pub(crate) fn allows_undefined(&self) -> bool {
        match self.target.binary_format() {
            badc::BinaryFormat::Elf => {
                self.mode == Mode::SharedLibrary && self.link.z.defs() != Some(true)
            }
            badc::BinaryFormat::MachO => self.link.undefined.is_some_and(Undefined::looks_up),
            badc::BinaryFormat::Pe => false,
            badc::BinaryFormat::Wasm => self.link.allow_undefined,
        }
    }

    /// Whether the link drops the input sections, or a WebAssembly
    /// module's functions and data segments, the image does not reach: as
    /// the command line last asked, else only for WebAssembly, which
    /// wasm-ld collects by default.
    pub(crate) fn gc_sections(&self) -> bool {
        self.link.gc_sections.unwrap_or(self.target.is_wasm())
    }

    /// The first link option the link does not implement, by name, with
    /// what stands in its way: a `-T` link's engine or the image writer
    /// of the link without one. The `-z` keywords take the answers of the
    /// table the `--ld` persona shares ([`badc::ZKeyword::in_script_link`],
    /// [`badc::ZKeyword::in_hosted_link`]). The image without -T keeps
    /// every local symbol of its inputs (`--discard-none`).
    pub(crate) fn link_refusal(&self, script: bool) -> Option<(String, &'static str)> {
        let link = &self.link;
        let elf = self.target.binary_format() == badc::BinaryFormat::Elf;
        let shared = self.mode == Mode::SharedLibrary;
        let wasm = self.target.is_wasm();
        let elf_only = link.build_id != badc::BuildId::None
            || !link.apply_dynamic_relocs
            || (link.z.iter()).any(|kw| !wasm || !matches!(kw, badc::ZKeyword::StackSize(_)));
        let z_refusal = link.z.refusal(|kw| {
            if script {
                kw.in_script_link(shared)
            } else {
                kw.in_hosted_link(shared, !shared && self.exec_form().placed())
            }
        });
        let mach_o = self.target.binary_format() == badc::BinaryFormat::MachO;
        let wasm_only = !link.wasm_exports.is_empty()
            || link.no_entry
            || link.import_memory
            || link.initial_memory.is_some()
            || link.max_memory.is_some()
            || link.stack_size.is_some()
            || link.allow_undefined;
        let refusal = if !elf && elf_only {
            (String::from("-z / --build-id"), "it shapes an ELF image")
        } else if !wasm && wasm_only {
            (
                String::from(
                    "--export / --no-entry / --import-memory / --initial-memory / --max-memory / \
                     --stack-size / --allow-undefined",
                ),
                "it shapes a WebAssembly module",
            )
        } else if !mach_o && link.dead_strip_dylibs {
            (
                String::from("-dead_strip_dylibs"),
                "it is ld64's, for a Mach-O image",
            )
        } else if !mach_o && link.names_weak_libraries() {
            (
                String::from("-weak-l / -weak_library / -weak_framework"),
                "they are ld64's, for a Mach-O image",
            )
        } else if !mach_o && link.objc_members {
            (String::from("-ObjC"), "it is ld64's, for a Mach-O image")
        } else if !mach_o && link.undefined.is_some() {
            (
                String::from("-undefined"),
                "it is ld64's, for a Mach-O image",
            )
        } else if !mach_o && link.mach_o.stack_size != 0 {
            (
                String::from("-stack_size"),
                "it is ld64's, for a Mach-O image",
            )
        } else if !mach_o && (link.mach_o != Default::default() || link.bundle_loader.is_some()) {
            (
                String::from("-bundle / -bundle_loader / -flat_namespace"),
                "they are ld64's, for a Mach-O image",
            )
        } else if !elf && !mach_o && !link.rpath.is_empty() {
            (
                String::from("-rpath"),
                "only the loader of an ELF or Mach-O image has a search path",
            )
        } else if link.bundle_loader.is_some() && !link.mach_o.bundle {
            (
                String::from("-bundle_loader"),
                "it names a bundle's loader, and -bundle is absent",
            )
        } else if link.mach_o.stack_size != 0 && shared {
            (
                String::from("-stack_size"),
                "it sizes a main executable's stack",
            )
        } else if let Some((kw, why)) = z_refusal {
            (format!("-z {}", kw.name()), why)
        } else if script {
            if link.export_all || link.export_data {
                (
                    String::from("--export-all / --export-data"),
                    "it is not implemented under -T",
                )
            } else if link.lib_names().next().is_some() {
                (String::from("-l"), "a -T link takes its archives by path")
            } else if link.fix_cortex_a53_843419 && !matches!(self.target, Target::ElfAarch64(_)) {
                (
                    String::from("--fix-cortex-a53-843419"),
                    "it applies to AArch64 code",
                )
            } else {
                return None;
            }
        } else if link.no_interp {
            // TODO: a PIE with a startup that applies its own relocations.
            (
                String::from("--no-dynamic-linker"),
                "without -T only --freestanding makes a static image",
            )
        } else if link.orphan_handling != badc::OrphanHandling::Place {
            (
                String::from("--orphan-handling"),
                "without -T every input section is placed by its name",
            )
        } else if link.fix_cortex_a53_843419 {
            // TODO: the erratum scan on the link without -T.
            (
                String::from("--fix-cortex-a53-843419"),
                "the erratum veneers are generated under -T",
            )
        } else {
            return None;
        };
        Some(refusal)
    }
}

/// The arguments a run of `-Wl,<arg>[,<arg>...]` / `-Xlinker <arg>`
/// groups hands the linker, in order. The groups' arguments form one
/// list, so an option's operand may come from the next group.
struct LinkerArgs<'a, I: Iterator<Item = String>> {
    pieces: VecDeque<String>,
    rest: &'a mut Peekable<I>,
    /// An `-Xlinker` ended the command line.
    dangling: bool,
}

/// Whether `arg` opens a group of linker arguments.
fn linker_group(arg: &str) -> bool {
    arg.starts_with("-Wl,") || arg == "-Xlinker"
}

impl<I: Iterator<Item = String>> LinkerArgs<'_, I> {
    fn queue(&mut self, group: &str) {
        if let Some(list) = group.strip_prefix("-Wl,") {
            self.pieces.extend(list.split(',').map(String::from));
        } else if let Some(arg) = self.rest.next() {
            self.pieces.push_back(arg);
        } else {
            self.dangling = true;
        }
    }
}

impl<I: Iterator<Item = String>> Iterator for LinkerArgs<'_, I> {
    type Item = String;

    fn next(&mut self) -> Option<String> {
        while self.pieces.is_empty() && !self.dangling {
            let group = self.rest.next_if(|a| linker_group(a))?;
            self.queue(&group);
        }
        self.pieces.pop_front()
    }
}

/// Argument-vector state while the option loop runs. The fields only
/// the post-loop checks read stay here rather than in [`Cli`].
#[derive(Default)]
struct Parser {
    front: FrontEnd,
    codegen: Codegen,
    link: Link,
    output_path: Option<PathBuf>,
    compile_only: bool,
    assembly: bool,
    syntax_only: bool,
    dump_records: bool,
    dump_prototypes: bool,
    dump_enumerators: bool,
    freestanding: bool,
    quiet: bool,
    badc_home: Option<PathBuf>,
    sysroot: Option<PathBuf>,
    jobs: Option<usize>,
    backend_threads: Option<usize>,
    track_pointers: bool,
    trace: bool,
    /// An `-O` option named the optimization level.
    optimize_given: bool,
    positional: Vec<String>,
    /// The language the last `-x` gave the inputs after it; `None` before
    /// any and after `-x none`.
    language: Option<SourceKind>,
    #[cfg(feature = "modula2")]
    m2_dialect: Option<badc::m2::Dialect>,
    /// The mode-picking flag seen, with its spelling for the
    /// mutual-exclusion diagnostic.
    mode: Option<(Mode, &'static str)>,
    /// The index in `positional` where a `--jit` / `--interp` program's
    /// own arguments start.
    program_args_from: Option<usize>,
    /// `-h` / `-v` stop the loop with text for stdout.
    print: Option<&'static str>,
    color: Option<bool>,
    /// The `--explain` selector, resolved once the whole line is read.
    explain: Option<String>,
    /// The `-print-file-name=` operand.
    print_file_name: Option<String>,
    /// The `--emit-runtime-sets` directory.
    emit_runtime_sets: Option<PathBuf>,
    verify_runtime_sets: bool,
    target_spec: Option<String>,
    /// `-arch <name>`, checked against the target once it is known.
    arch: Option<String>,
    mcpu: Option<String>,
    /// `-v`, and the linker's `-v`, which reports its own version.
    verbose: bool,
    verbose_ld: bool,
    /// Options only the AArch64 targets take, checked once the target is known.
    aarch64_args: Vec<String>,
    /// Options only the WebAssembly targets take, checked once the target is known.
    wasm_args: Vec<String>,
    /// `-march=`, `-mtune=` and the x86 `-m<ext>` / `-mno-<ext>` options
    /// in command-line order, resolved once the target is known.
    isa_args: Vec<String>,
    dep: DepFlags,
    /// `-mcmodel=tiny`, which lowers as `small` and is checked against
    /// the target below.
    code_model_tiny: bool,
    fixed_reg_names: Vec<String>,
    /// The `-pg` modifiers seen, x86-64 options an aarch64 target rejects.
    mcount_modifiers: Vec<String>,
    /// The last `-mbranch-protection=`, an AArch64 option.
    branch_protection_flag: Option<String>,
    /// The last `-mmacosx-version-min=` or `-mmacos-version-min=`, a macOS
    /// option.
    macos_min_flag: Option<String>,
    /// The x86-64 mitigation flags seen, checked against the target.
    x86_mitigation_flags: Vec<String>,
    ssp_guard_kind: Option<&'static str>,
    ssp_guard_reg: Option<String>,
    ssp_guard_offset: Option<i32>,
    /// The `-gdwarf` family's request, checked against what the
    /// emitter produces once the whole line is read.
    dwarf: DwarfRequest,
    /// The `-W` / `-Werror=` spellings that turn on a warning another
    /// compiler defines and badc does not implement, reported once the
    /// whole line is read.
    unimplemented_warnings: Vec<String>,
    /// gcc options taken and not applied, each with the row that reports
    /// it and its text, reported once the whole line is read.
    unapplied: Vec<(badc::diag::Code, String)>,
    #[cfg(feature = "codegen_test")]
    pressure_caps: Vec<(&'static str, String)>,
}

type Args<'a> = dyn Iterator<Item = String> + 'a;

/// The operand of an option that takes a separate argument.
/// A `major[.minor[.patch]]` version, the omitted parts zero.
fn gnuc_version(spec: &str) -> Option<[u32; 3]> {
    let mut out = [0u32; 3];
    let parts: Vec<&str> = spec.split('.').collect();
    if parts.len() > 3 {
        return None;
    }
    for (slot, part) in out.iter_mut().zip(&parts) {
        *slot = part.parse().ok()?;
    }
    Some(out)
}

fn operand(iter: &mut Args<'_>, missing: &str) -> Result<String, ParseError> {
    iter.next().ok_or_else(|| ParseError::diag(missing))
}

/// A Zig module option. A module is named by its root file; the `Dep`s that
/// follow a `Module` are its dependencies, and those before any `Module`
/// are the root module's.
#[cfg(feature = "zig")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ZigModuleArg {
    /// `--zig-module=<name>=<path>`: the module `<name>` rooted at `<path>`.
    Module(String, String),
    /// `--zig-dep=<name>=<path>`: `@import("<name>")` is the module rooted
    /// at `<path>`.
    Dep(String, String),
}

#[cfg(feature = "zig")]
impl ZigModuleArg {
    fn parse(flag: &str, spec: &str) -> Result<Self, ParseError> {
        let Some((name, path)) = spec
            .split_once('=')
            .filter(|(n, p)| !n.is_empty() && !p.is_empty())
        else {
            let msg = format!("badc: error: {flag} expects <name>=<path>, got `{spec}`");
            return Err(ParseError::diag(msg));
        };
        if badc::zig::is_global_module(name) {
            let msg = format!("badc: error: {flag}: every Zig file imports `{name}` already");
            return Err(ParseError::diag(msg));
        }
        let (name, path) = (name.to_string(), path.to_string());
        Ok(match flag {
            "--zig-module" => Self::Module(name, path),
            _ => Self::Dep(name, path),
        })
    }
}

/// A byte count: a decimal integer with an optional unit, decimal (`kB`,
/// `MB`, `GB`, `TB`, `PB`, `EB`) or binary (`KiB`, `MiB`, `GiB`, `TiB`,
/// `PiB`, `EiB`).
fn byte_size(spec: &str) -> Option<u64> {
    let digits = spec.bytes().take_while(u8::is_ascii_digit).count();
    let (number, unit) = spec.split_at(digits);
    let scale: u64 = match unit {
        "" => 1,
        "kB" | "KB" => 1000,
        "KiB" => 1 << 10,
        "MB" => 1000_u64.pow(2),
        "MiB" => 1 << 20,
        "GB" => 1000_u64.pow(3),
        "GiB" => 1 << 30,
        "TB" => 1000_u64.pow(4),
        "TiB" => 1 << 40,
        "PB" => 1000_u64.pow(5),
        "PiB" => 1 << 50,
        "EB" => 1000_u64.pow(6),
        "EiB" => 1 << 60,
        _ => return None,
    };
    number.parse::<u64>().ok()?.checked_mul(scale)
}

/// Read the argument vector, which is the whole input. Every
/// diagnostic is returned rather than printed, so the caller decides
/// what to write and what to exit with.
/// Whether `arg` names an object, archive or shared library by its
/// extension.
fn names_link_input(arg: &str) -> bool {
    let ext = std::path::Path::new(arg)
        .extension()
        .and_then(|s| s.to_str());
    !arg.starts_with('-')
        && matches!(
            ext,
            Some("o" | "obj" | "a" | "lib" | "so" | "dylib" | "tbd" | "dll")
        )
}

impl Link {
    /// The form of the executable these options link; see [`badc::ExecForm`].
    pub(crate) fn exec_form(&self, freestanding: bool) -> badc::ExecForm {
        if freestanding {
            badc::ExecForm::Freestanding
        } else if self.pie == Some(false) {
            badc::ExecForm::Placed
        } else {
            badc::ExecForm::Pie
        }
    }
}

/// The form of the executable this driver links from `args`, the link
/// options the Hare driver passes through to it.
#[cfg(feature = "hare")]
pub(crate) fn link_args_exec_form(args: &[String]) -> badc::ExecForm {
    let mut p = Parser::default();
    let mut iter = args.iter().cloned();
    while let Some(arg) = iter.next() {
        let _ = p.link_option(&arg, &mut iter);
    }
    p.link.exec_form(false)
}

/// The color that `-fdiagnostics-color[=...]` or its negation asks for, `None` for
/// what the terminal takes.
pub(crate) fn color_choice(arg: &str) -> Result<Option<bool>, String> {
    match arg.split_once('=').unwrap_or((arg, "")) {
        ("-fno-diagnostics-color", "") | (_, "never") => Ok(Some(false)),
        ("-fdiagnostics-color", "" | "always") => Ok(Some(true)),
        (_, "auto") => Ok(None),
        _ => Err(format!("`{arg}` takes `always`, `never` or `auto`")),
    }
}

/// How many arguments, `arg` and operands from `rest`, the driver takes as
/// a link option or a `-Wl,` / `-Xlinker` group; `None` when `arg` is
/// neither. The Hare driver passes them to the link it runs through this one.
#[cfg(feature = "hare")]
pub(crate) fn link_option_len(arg: &str, rest: &[String]) -> Option<usize> {
    if arg.starts_with("-Wl,") {
        return Some(1);
    }
    if arg == "-Xlinker" {
        return (!rest.is_empty()).then_some(2);
    }
    let mut iter = rest.iter().cloned();
    match Parser::default().link_option(arg, &mut iter) {
        Ok(true) => Some(1 + rest.len() - iter.len()),
        _ => None,
    }
}

pub(crate) fn parse_args(argv: Vec<String>) -> Result<Parsed, ParseError> {
    let mut p = Parser::default();
    let read = read_args(&mut p, argv);
    let color = p.color;
    match read {
        Ok(Some(parsed)) => Ok(parsed),
        Ok(None) => p.finish(),
        Err(e) => Err(e),
    }
    .map_err(|e| ParseError { color, ..e })
}

/// Read `argv` into `p`; `Some` for a line answered before it is checked.
fn read_args(p: &mut Parser, argv: Vec<String>) -> Result<Option<Parsed>, ParseError> {
    #[cfg(feature = "modula2")]
    let is_m2_arg = |a: &str| !a.starts_with('-') && super::m2::is_modula2_path(a);
    #[cfg(feature = "modula2")]
    let is_m2_lang = |s: &str| {
        matches!(
            s,
            "modula2" | "m2" | "modula2-iso" | "modula2-pim" | "m2-pim"
        )
    };
    #[cfg(feature = "modula2")]
    let is_non_m2_input_ext = |a: &str| {
        matches!(
            std::path::Path::new(a).extension().and_then(|s| s.to_str()),
            Some(
                "c" | "i"
                    | "s"
                    | "S"
                    | "sx"
                    | "o"
                    | "obj"
                    | "a"
                    | "lib"
                    | "so"
                    | "dylib"
                    | "tbd"
                    | "dll"
            )
        )
    };
    #[cfg(feature = "modula2")]
    let has_m2_input = {
        let before_dd: Vec<&str> = argv
            .iter()
            .skip(1)
            .map(String::as_str)
            .take_while(|&a| a != "--")
            .collect();
        let mut x_is_m2: Option<bool> = None;
        let mut saw_positional = false;
        let mut found = false;
        let mut idx = 0usize;
        while idx < before_dd.len() {
            let a = before_dd[idx];
            if a == "-x" {
                if saw_positional {
                    break;
                }
                if let Some(&lang) = before_dd.get(idx + 1) {
                    x_is_m2 = if lang == "none" {
                        None
                    } else {
                        Some(is_m2_lang(lang))
                    };
                    idx += 2;
                    continue;
                }
                break;
            }
            if let Some(lang) = a.strip_prefix("-x") {
                if saw_positional {
                    break;
                }
                x_is_m2 = if lang == "none" {
                    None
                } else {
                    Some(is_m2_lang(lang))
                };
                idx += 1;
                continue;
            }
            if a.starts_with('-') && a != "-" {
                let is_link = linker_group(a)
                    || a.starts_with("-l")
                    || a.starts_with("-L")
                    || a.starts_with("-F")
                    || a.starts_with("-weak")
                    || matches!(a, "-framework" | "-rpath");
                if saw_positional && !is_link {
                    break;
                }
                if matches!(
                    a,
                    "-o" | "-I"
                        | "-isystem"
                        | "-idirafter"
                        | "-iquote"
                        | "-include"
                        | "-imacros"
                        | "-D"
                        | "-U"
                        | "-L"
                        | "-l"
                        | "-F"
                        | "-framework"
                        | "-weak_framework"
                        | "-weak_library"
                        | "-rpath"
                        | "-u"
                        | "-T"
                        | "-e"
                        | "-MF"
                        | "-MT"
                        | "-MQ"
                        | "--target"
                        | "--sysroot"
                        | "-Xlinker"
                        | "-J"
                ) {
                    idx += 2;
                } else {
                    idx += 1;
                }
                continue;
            }
            match x_is_m2 {
                Some(true) => {
                    found = true;
                    break;
                }
                Some(false) => {
                    saw_positional = true;
                }
                None => {
                    let is_m2 = if saw_positional {
                        is_m2_arg(a) && super::m2::is_modula2_source_file(a)
                    } else {
                        is_m2_arg(a)
                    };
                    if is_m2 {
                        found = true;
                        break;
                    }
                    if !is_non_m2_input_ext(a) && a != "-" {
                        break;
                    }
                    saw_positional = true;
                }
            }
            idx += 1;
        }
        found
    };
    let mut iter = argv.into_iter().peekable();
    p.positional.push(iter.next().unwrap_or_default());
    while let Some(arg) = iter.next() {
        // A `--jit` / `--interp` program takes everything after its input,
        // as `tcc -run` does, and `--` ends badc's arguments in any mode.
        // Under `--jit` the object, archive and library files right after
        // the input link with it, and the program's arguments follow them.
        let runs = matches!(p.mode, Some((Mode::Jit | Mode::Interp, _)));
        let links = matches!(p.mode, Some((Mode::Jit, _))) && names_link_input(&arg);
        #[cfg(feature = "modula2")]
        let more_m2_input = has_m2_input && {
            let is_link_flag = matches!(p.mode, Some((Mode::Jit, _)))
                && (linker_group(&arg)
                    || (arg.starts_with("-l") && (arg.len() > 2 || iter.peek().is_some()))
                    || (arg.starts_with("-L") && (arg.len() > 2 || iter.peek().is_some())));
            let is_input_file = !arg.starts_with('-')
                && ((p.language.is_none_or(|k| k.is_modula2()) && is_m2_arg(&arg))
                    || is_non_m2_input_ext(&arg));
            is_link_flag || is_input_file
        };
        #[cfg(not(feature = "modula2"))]
        let more_m2_input = false;
        if arg == "--" || (runs && p.positional.len() > 1 && !links && !more_m2_input) {
            if arg != "--" {
                p.program_args_from = Some(p.positional.len());
                p.positional.push(arg);
            } else {
                if p.positional.len() == 1
                    && let Some(input) = iter.next()
                {
                    p.positional.push(input);
                }
                p.program_args_from = Some(p.positional.len());
            }
            p.positional.extend(iter);
            break;
        }
        if linker_group(&arg) {
            p.linker_args(&arg, &mut iter)?;
            continue;
        }
        if p.option(&arg, &mut iter)? {
            if let Some(text) = p.print {
                return Ok(Some(Parsed::Print(text)));
            }
            continue;
        }
        // An unrecognized dash-prefixed token is an unknown option, not
        // a source file. Without this guard it falls through to the
        // positionals and is classified by extension, becoming a phantom
        // input path. `-` alone is the stdin source.
        if arg.starts_with('-') && arg != "-" {
            #[cfg(feature = "rust")]
            let help = rust::own_name_of(&arg, iter.peek().map(String::as_str));
            #[cfg(not(feature = "rust"))]
            let help: Option<&str> = None;
            let help = help.map_or(String::new(), |own| {
                format!("; rustc's option is {own} here")
            });
            return Err(ParseError::diag(format!(
                "badc: error: unknown option `{arg}`{help}"
            )));
        }
        if let Some(kind) = p.language {
            p.front.languages.insert(arg.clone(), kind);
        }
        p.positional.push(arg);
    }
    Ok(None)
}

/// `-march=<cpu>`'s extensions; `native` reads the host's.
fn march(cpu: &str) -> Result<badc::X86Features, ParseError> {
    if cpu == "native" {
        return native_x86_features().ok_or_else(|| {
            ParseError::diag("badc: error: `-march=native` names the host CPU, which is not x86")
        });
    }
    badc::X86Features::for_cpu(cpu)
        .ok_or_else(|| ParseError::diag(format!("badc: error: unknown CPU `{cpu}` (-march=)")))
}

/// Whether the host CPU has the x86 extension of option name `ext`; `None`
/// for a name the map does not know.
#[cfg(target_arch = "x86_64")]
fn host_x86_ext(ext: &str) -> Option<bool> {
    use std::arch::is_x86_feature_detected as has;
    Some(match ext {
        "sse3" => has!("sse3"),
        "ssse3" => has!("ssse3"),
        "sse4.1" => has!("sse4.1"),
        "sse4.2" | "crc32" => has!("sse4.2"),
        "popcnt" => has!("popcnt"),
        "avx" => has!("avx"),
        "avx2" => has!("avx2"),
        "fma" => has!("fma"),
        "f16c" => has!("f16c"),
        "aes" => has!("aes"),
        "pclmul" => has!("pclmulqdq"),
        "sha" => has!("sha"),
        "vaes" => has!("vaes"),
        "vpclmulqdq" => has!("vpclmulqdq"),
        "rdrnd" => has!("rdrand"),
        "rdseed" => has!("rdseed"),
        "bmi" => has!("bmi1"),
        "bmi2" => has!("bmi2"),
        "lzcnt" => has!("lzcnt"),
        "adx" => has!("adx"),
        "xsave" => has!("xsave"),
        "cx16" => has!("cmpxchg16b"),
        "sahf" => host_has_lahf_sahf(),
        _ => return None,
    })
}

/// LAHF and SAHF in 64-bit mode: CPUID leaf 0x80000001, ECX bit 0.
#[cfg(target_arch = "x86_64")]
#[allow(unused_unsafe)]
fn host_has_lahf_sahf() -> bool {
    use std::arch::x86_64::__cpuid;
    let max = unsafe { __cpuid(0x8000_0000) }.eax;
    max >= 0x8000_0001 && unsafe { __cpuid(0x8000_0001) }.ecx & 1 != 0
}

#[cfg(target_arch = "x86_64")]
fn native_x86_features() -> Option<badc::X86Features> {
    Some(badc::X86Features::for_host(|ext| {
        host_x86_ext(ext).unwrap_or(false)
    }))
}

#[cfg(not(target_arch = "x86_64"))]
fn native_x86_features() -> Option<badc::X86Features> {
    None
}

#[cfg(target_arch = "aarch64")]
fn native_aarch64_features() -> Option<badc::Aarch64Features> {
    use std::arch::is_aarch64_feature_detected as has;
    Some(badc::Aarch64Features::for_host(|ext| match ext {
        "fp" => has!("fp"),
        "simd" => has!("asimd"),
        "crc" => has!("crc"),
        "lse" => has!("lse"),
        "rdma" => has!("rdm"),
        "rcpc" => has!("rcpc"),
        "rcpc2" => has!("rcpc2"),
        "jscvt" => has!("jsconv"),
        "fcma" => has!("fcma"),
        "pauth" => has!("paca") && has!("pacg"),
        "dotprod" => has!("dotprod"),
        "fp16" => has!("fp16"),
        "fp16fml" => has!("fhm"),
        "aes" => has!("aes"),
        "sha2" => has!("sha2"),
        "sha3" => has!("sha3"),
        "sm4" => has!("sm4"),
        "frintts" => has!("frintts"),
        "i8mm" => has!("i8mm"),
        "bf16" => has!("bf16"),
        "rng" => has!("rand"),
        "flagm" => has!("flagm"),
        "ssbs" => has!("ssbs"),
        "sb" => has!("sb"),
        "memtag" => has!("mte"),
        "sve" => has!("sve"),
        "sve2" => has!("sve2"),
        "sve2-aes" => has!("sve2-aes"),
        "sve2-bitperm" => has!("sve2-bitperm"),
        "sve2-sha3" => has!("sve2-sha3"),
        "sve2-sm4" => has!("sve2-sm4"),
        "f32mm" => has!("f32mm"),
        "f64mm" => has!("f64mm"),
        "tme" => has!("tme"),
        "bti" => has!("bti"),
        _ => false,
    }))
}

#[cfg(not(target_arch = "aarch64"))]
fn native_aarch64_features() -> Option<badc::Aarch64Features> {
    None
}

/// The language an `-x` name selects, `None` for `none`: the
/// languages badc translates.
fn source_language(name: &str) -> Result<Option<SourceKind>, ParseError> {
    // Keep each -x spelling visible in every build. Only the expression
    // constructing the corresponding source kind needs its frontend.
    macro_rules! frontend {
        ($feature:literal, $driver:literal, $kind:expr) => {{
            #[cfg(feature = $feature)]
            {
                $kind
            }
            #[cfg(not(feature = $feature))]
            return Err(ParseError::diag(format!(
                "badc: error: this build cannot compile `-x {name}`. Use `{}` or `badx`.",
                $driver
            )));
        }};
    }
    Ok(Some(match name {
        "none" => return Ok(None),
        "c" => SourceKind::C {
            preprocessed: false,
        },
        "cpp-output" => SourceKind::C { preprocessed: true },
        "assembler" => SourceKind::Asm { preprocess: false },
        "assembler-with-cpp" => SourceKind::Asm { preprocess: true },
        "modula2" | "m2" | "modula2-iso" | "modula2-pim" | "m2-pim" => frontend!(
            "modula2",
            "badm2",
            SourceKind::Modula2 {
                dialect: match name {
                    "modula2-iso" => Some(badc::m2::Dialect::Iso),
                    "modula2-pim" | "m2-pim" => Some(badc::m2::Dialect::Pim),
                    _ => None,
                },
            }
        ),
        "hare" => frontend!("hare", "badh", SourceKind::Hare),
        "c3" | "c3i" => frontend!(
            "c3",
            "badc3",
            SourceKind::C3 {
                interface: name == "c3i"
            }
        ),
        "zig" => frontend!("zig", "badz", SourceKind::Zig),
        "fortran" | "f90" | "f95" | "f03" | "f08" | "fortran-free" | "f90-cpp-input"
        | "f95-cpp-input" | "f03-cpp-input" | "f08-cpp-input" | "fortran-cpp-input" => frontend!(
            "fortran",
            "badf",
            SourceKind::Fortran {
                form: badc::fortran::SourceForm::Free,
                cpp: name.ends_with("-cpp-input"),
            }
        ),
        "f77" | "fortran-fixed" | "f77-cpp-input" | "fortran-fixed-cpp-input" => frontend!(
            "fortran",
            "badf",
            SourceKind::Fortran {
                form: badc::fortran::SourceForm::Fixed { line_length: 72 },
                cpp: name.ends_with("-cpp-input"),
            }
        ),
        "rust" | "rs" => frontend!("rust", "badr", SourceKind::Rust),
        _ => {
            return Err(ParseError::diag(format!(
                "badc: error: language `{name}` not recognized"
            )));
        }
    }))
}

impl Parser {
    /// Handle one argument, or report that it is a positional. The
    /// families are consulted in the order the spellings were written
    /// in: no family's prefix match covers a spelling a later family
    /// takes exactly.
    fn option(&mut self, arg: &str, iter: &mut Args<'_>) -> Result<bool, ParseError> {
        Ok(self.gcc_option(arg)?
            || self.mode_option(arg, iter)?
            || self.fortran_option(arg, iter)?
            || self.c3_option(arg, iter)?
            || self.zig_option(arg, iter)?
            || self.rust_option(arg, iter)?
            || self.preprocess_option(arg, iter)?
            || self.assembler_option(arg, iter)?
            || self.codegen_option(arg)?
            || self.hardening_option(arg, iter)?
            || self.link_option(arg, iter)?
            || self.debug_option(arg)?
            || self.diagnostic_option(arg)?)
    }
}

/// A `--jobs` / `-j` value: a positive integer.
fn parse_jobs(s: &str) -> Result<usize, ParseError> {
    positive("--jobs (-j)", s)
}

/// The positive integer `option` takes.
fn positive(option: &str, s: &str) -> Result<usize, ParseError> {
    match s.parse::<usize>() {
        Ok(n) if n >= 1 => Ok(n),
        _ => Err(ParseError::diag(format!(
            "badc: error: {option} requires a positive integer, got `{s}`"
        ))),
    }
}

impl FrontEnd {
    /// The language and search-path options one unit preprocesses and
    /// compiles under, the `-O` predefines included so every phase
    /// resolves conditional inclusion the same way. Each phase adds
    /// what it decides on top: include tracking, the assembler flag,
    /// and the ELF class and code model a relocatable emit carries.
    pub(crate) fn compile_options(&self, label: &str) -> badc::CompileOptions {
        let opts = badc::CompileOptions::default()
            .with_gnu(self.gnu)
            .with_gnuc_version(self.gnuc_version)
            .with_msvc(self.msvc)
            .with_gnu89_inline(self.gnu89_inline.unwrap_or(self.std.gnu89_inline()))
            .with_strict_flex_arrays(self.strict_flex_arrays)
            .with_short_wchar(self.short_wchar)
            .with_macos_min(self.macos_min)
            .with_aarch64_features(self.aarch64_features)
            .with_cpu_choice(self.cpu_name.clone(), self.x86_isa_chosen)
            .with_prototypes(self.prototypes)
            .with_char_signed(self.char_signed)
            .with_wrapv(self.wrapv)
            .with_sanitize(self.sanitize)
            .with_fp_contract(self.fp_contract)
            .with_default_visibility(self.default_visibility)
            .with_auto_var_init(self.auto_var_init)
            .with_nostdinc(self.nostdinc)
            .with_nostdlibinc(self.nostdlibinc)
            .with_compiler_include_dir(self.compiler_include_dir.clone())
            .with_no_builtin(self.no_builtin)
            .with_no_builtin_fns(self.no_builtin_fns.clone())
            .with_inline_stringops(self.inline_stringops)
            .with_lax_vectors(self.lax_vectors)
            .with_freestanding(self.freestanding)
            .with_gnu_dialect(self.gnu_dialect)
            .with_std(self.std)
            .with_trigraphs(
                self.trigraphs
                    .unwrap_or(self.iso_dialect && !self.std.c23_keywords()),
            )
            .with_optimize(self.optimize)
            .with_vla_larger_than(self.vla_larger_than)
            .with_defines(tu_defines(self.source_kind(label), &self.defines))
            .with_undefines(self.undefines.clone())
            .with_include_paths(self.include_paths.clone())
            .with_framework_paths(self.framework_include_paths.clone())
            .with_quote_include_paths(self.quote_include_paths.clone())
            .with_embed_paths(self.embed_paths.clone())
            .with_isystem_paths(self.isystem_paths.clone())
            .with_system_include_paths(self.system_include_paths.clone())
            .with_own_header_roots(self.own_header_roots.clone())
            .with_force_includes(self.force_includes.clone())
            .with_translation_time(self.translation_time)
            .with_source_label(label.to_string())
            .with_diag(self.diag.clone())
            .with_preprocessed(self.source_kind(label).is_preprocessed());
        #[cfg(feature = "zig")]
        let opts =
            opts.with_zig_translate(self.zig_translate_c)
                .with_aro_args(badc::c5::aro::Args {
                    mode: self.zig_translate_mode(),
                    link_libc: self.zig_link_libc,
                    iso: self.iso_dialect,
                });
        opts
    }

    /// The mode a Zig translation takes: `--zig-mode`'s, else release-fast
    /// under `-O`, else debug.
    #[cfg(feature = "zig")]
    fn zig_translate_mode(&self) -> badc::c5::aro::Mode {
        use badc::c5::aro::Mode;
        match self.zig_mode.as_deref() {
            Some("release-safe" | "ReleaseSafe") => Mode::ReleaseSafe,
            Some("release-fast" | "ReleaseFast") => Mode::ReleaseFast,
            Some("release-small" | "ReleaseSmall") => Mode::ReleaseSmall,
            Some(_) => Mode::Debug,
            None if self.optimize => Mode::ReleaseFast,
            None => Mode::Debug,
        }
    }

    /// The language `path` is translated as: its `-x` language, or the one
    /// its suffix selects.
    pub(crate) fn source_kind(&self, path: &str) -> SourceKind {
        (self.languages.get(path).copied()).unwrap_or_else(|| SourceKind::of(path))
    }
}

impl Codegen {
    /// The emitter options for a relocatable object. `pic_link` states
    /// whether the consuming link applies data relocations after
    /// mapping; see [`badc::NativeOptions::pic_link`].
    pub(crate) fn relocatable_options(
        &self,
        optimize: bool,
        pic_link: bool,
        diag: &badc::diag::Config,
    ) -> badc::NativeOptions {
        let mut opts = badc::NativeOptions::new()
            .with_debug_info(self.emit_debug_info)
            .with_inline_cap(self.inline_cap)
            .with_diag(diag.clone());
        opts.no_fp_regs = self.no_fp_regs;
        opts.x86_features = self.x86_features;
        opts.wasm_simd128 = self.wasm_simd128;
        opts.wasm_tail_call = self.wasm_tail_call;
        opts.wasm_exceptions = self.wasm_exceptions;
        opts.wasm_atomics = self.wasm_atomics;
        opts.frame_larger_than = self.frame_larger_than;
        opts.strict_align = self.strict_align;
        opts.function_sections = self.function_sections;
        opts.data_sections = self.data_sections;
        opts.jump_tables = self.jump_tables;
        opts.conserve_stack = self.conserve_stack;
        opts.zero_init_in_bss = self.zero_init_in_bss;
        opts.sibling_calls = self.sibling_calls;
        opts.omit_frame_pointer = self.omit_frame_pointer;
        opts.red_zone = self.red_zone;
        opts.no_plt = self.no_plt;
        opts.unroll_loops = self.unroll_loops;
        opts.vectorize_loops = self.vectorize_loops;
        opts.vectorize_slp = self.vectorize_slp;
        opts.min_function_alignment = self.min_function_alignment.max(self.align_functions);
        opts.branches_within_32b = self.branches_within_32b;
        opts.patchable_function_entry = self.patchable_function_entry;
        opts.profiling = self.profiling;
        opts.pic = self.fpic;
        opts.pie = self.fpie;
        opts.pic_link = pic_link;
        opts.code_model = self.code_model;
        opts.hardening = self.hardening;
        opts.stack_protect = self.stack_protect;
        opts.fixed_regs = self.fixed_regs;
        opts.elf_class = self.elf_class;
        opts.keep_local_labels = self.keep_local_labels;
        opts.unwind_tables = self.async_unwind_tables || self.unwind_tables;
        if optimize {
            opts = opts.with_optimize();
        }
        if self.dump_ssa {
            opts = opts.with_dump_ssa();
        }
        if self.verify_ssa {
            opts = opts.with_verify_ssa();
        }
        opts.output_kind = badc::OutputKind::Relocatable;
        opts
    }
}

/// `reserve[,commit]` in bytes, decimal or `0x` hexadecimal; the commit
/// defaults to one page and may not exceed the reserve.
fn parse_stack(value: &str) -> Result<(u64, u64), ParseError> {
    let number = |s: &str| match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(hex) => u64::from_str_radix(hex, 16).ok(),
        None => s.parse::<u64>().ok(),
    };
    let (reserve, commit) = match value.split_once(',') {
        Some((r, c)) => (number(r), number(c)),
        None => (number(value), Some(0x1000)),
    };
    match (reserve, commit) {
        (Some(r), Some(c)) if r > 0 && c <= r => Ok((r, c)),
        _ => Err(ParseError::diag(format!(
            "badc: error: --stack takes reserve[,commit] in bytes, got `{value}`"
        ))),
    }
}

/// Parse an unsigned 32-bit byte size (decimal or `0x` hexadecimal) for
/// WebAssembly linker options (`--initial-memory`, `--max-memory`, `--stack-size`).
fn parse_wasm_u32(flag: &str, value: &str) -> Result<u32, ParseError> {
    let parsed = match value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => value.parse::<u32>().ok(),
    };
    parsed.ok_or_else(|| {
        ParseError::diag(format!(
            "badc: error: {flag} takes a 32-bit byte size, got `{value}`"
        ))
    })
}

#[cfg(test)]
mod tests;
